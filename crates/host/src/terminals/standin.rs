//! A stand-in for the core: enough of its protocol to test against, and it can be told to misbehave.

use super::{Limits, OWNER, SESSION, Terminals};
use crate::below::Patience;
use crate::handover::{FROM, fetch};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Default)]
pub(super) struct Core {
    pub(super) terminals: Vec<Value>,
    /// Every request but `hello`, in order.
    pub(super) asked: Vec<(String, Value)>,
    /// Refuses a method with this kind.
    pub(super) refuse: BTreeMap<&'static str, &'static str>,
    /// Never answers this method.
    pub(super) mute: Option<&'static str>,
    pub(super) seq: u64,
    /// Somebody else starts this session just before the next start.
    pub(super) race: Option<String>,
    /// What each new terminal fetches, as the launcher does.
    pub(super) fetching: Vec<JoinHandle<io::Result<BTreeMap<String, String>>>>,
    /// Its terminals start and fetch nothing.
    pub(super) asks_nothing: bool,
    feeds: Vec<UnixStream>,
}

pub(super) struct Standin {
    folder: PathBuf,
    pub(super) core: Arc<Mutex<Core>>,
}

impl Standin {
    pub(super) fn start() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        // A socket's path may have 103 bytes on macOS, where the temporary folder is long already.
        let folder = std::env::temp_dir().join(format!(
            "ht{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        let listener = UnixListener::bind(folder.join("s")).unwrap();
        let core = Arc::new(Mutex::new(Core::default()));
        let shared = Arc::clone(&core);
        thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let core = Arc::clone(&shared);
                thread::spawn(move || serve(stream, &core));
            }
        });
        Self { folder, core }
    }

    pub(super) fn terminals(&self) -> Terminals {
        let short = Duration::from_millis(300);
        Terminals {
            limits: Limits {
                answer: short,
                ending: short,
                leaving: Patience {
                    by_itself: short,
                    asked: short,
                    killed: Duration::from_secs(10),
                },
                asking: short,
                silence: Duration::from_secs(2),
                retry: Duration::from_millis(10),
                longest_retry: Duration::from_millis(40),
                away: short,
            },
            ..Terminals::new(self.folder.join("s"), "me", vec!["/hold".into()])
        }
    }

    /// Puts a terminal there, as if this server had started it before.
    pub(super) fn has(&self, address: &str, session: &str, more: Value) {
        let mut terminal = json!({
            "address": address, "state": "live", "created_ms": 5,
            "labels": { OWNER: "me", SESSION: session },
        });
        let more = more.as_object().unwrap().clone();
        terminal.as_object_mut().unwrap().extend(more);
        self.core.lock().unwrap().terminals.push(terminal);
    }

    pub(super) fn event(&self, terminal: &str, kind: &str, data: Value) {
        let mut core = self.core.lock().unwrap();
        core.seq += 1;
        let event = json!({ "seq": core.seq, "terminal": terminal, "type": kind, "data": data });
        core.notify("event", &event);
    }

    pub(super) fn notify(&self, method: &str, params: &Value) {
        self.core.lock().unwrap().notify(method, params);
    }

    /// Ends every feed, as a restart of the core does.
    pub(super) fn hang_up(&self) {
        for feed in self.core.lock().unwrap().feeds.drain(..) {
            let _ = feed.shutdown(std::net::Shutdown::Both);
        }
    }

    pub(super) fn feeds(&self) -> usize {
        self.core.lock().unwrap().feeds.len()
    }

    pub(super) fn asked(&self, method: &str) -> Vec<Value> {
        let core = self.core.lock().unwrap();
        let of_it = core.asked.iter().filter(|(name, _)| name == method);
        of_it.map(|(_, params)| params.clone()).collect()
    }
}

impl Drop for Standin {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Core {
    fn notify(&mut self, method: &str, params: &Value) {
        let line = json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string();
        self.feeds
            .retain_mut(|feed| feed.write_all(format!("{line}\n").as_bytes()).is_ok());
    }

    fn matching(&self, labels: &Value) -> Vec<Value> {
        let wanted = labels.as_object().cloned().unwrap_or_default();
        let fits = |t: &&Value| wanted.iter().all(|(k, v)| t["labels"][k] == *v);
        self.terminals.iter().filter(fits).cloned().collect()
    }

    fn answer(&mut self, method: &str, params: &Value) -> Result<Value, &'static str> {
        if let Some(kind) = self.refuse.get(method) {
            return Err(kind);
        }
        let at = |core: &Self| {
            let address = &params["terminal"];
            core.terminals
                .iter()
                .position(|t| t["address"] == *address)
                .ok_or("not_found")
        };
        match method {
            "hello" => Ok(json!({ "generation": 1 })),
            "terminal.list" => Ok(json!({ "terminals": self.matching(&params["labels"]) })),
            "events.subscribe" => {
                Ok(json!({ "seq": self.seq, "terminals": self.matching(&params["labels"]) }))
            }
            "terminal.run" => {
                if let Some(session) = self.race.take() {
                    self.terminals.push(json!({
                        "address": "t0", "state": "live", "name": params["name"],
                        "labels": { OWNER: "me", SESSION: session },
                    }));
                }
                let is_live = |t: &&Value| t["state"] == "live";
                let mut live = self.terminals.iter().filter(is_live);
                if live.any(|t| t["name"] == params["name"]) {
                    return Err("name_taken");
                }
                if !self.asks_nothing {
                    let from = params["env"][FROM].as_str().unwrap().to_owned();
                    let fetching = thread::spawn(move || fetch(from.as_ref()));
                    self.fetching.push(fetching);
                }
                let mut terminal = params.clone();
                terminal["address"] = json!(format!("t{}", self.terminals.len() + 1));
                terminal["state"] = json!("live");
                self.terminals.push(terminal.clone());
                Ok(terminal)
            }
            "terminal.kill" => {
                let at = at(self)?;
                self.terminals[at]["state"] = json!("finished");
                Ok(self.terminals[at].clone())
            }
            "terminal.rm" => {
                let at = at(self)?;
                self.terminals.remove(at);
                Ok(json!({}))
            }
            "terminal.read" => Ok(json!({ "text": self.terminals[at(self)?]["screen"] })),
            "terminal.keys" => at(self).map(|_| json!({ "turn": 0 })),
            _ => Err("unknown_method"),
        }
    }
}

fn serve(mut stream: UnixStream, core: &Mutex<Core>) {
    let reader = BufReader::new(stream.try_clone().unwrap());
    for line in reader.lines().map_while(Result::ok) {
        let request: Value = serde_json::from_str(&line).unwrap();
        let (method, params) = (request["method"].as_str().unwrap(), &request["params"]);
        let mut core = core.lock().unwrap();
        if method != "hello" {
            core.asked.push((method.into(), params.clone()));
        }
        if core.mute == Some(method) {
            continue;
        }
        let answer = match core.answer(method, params) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": request["id"], "result": result }),
            Err(kind) => json!({ "jsonrpc": "2.0", "id": request["id"],
                "error": { "code": -32000, "message": "no", "data": { "kind": kind } } }),
        };
        if stream.write_all(format!("{answer}\n").as_bytes()).is_err() {
            return;
        }
        if method == "events.subscribe" {
            core.feeds.push(stream.try_clone().unwrap());
        }
    }
}
