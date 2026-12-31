//! Which running agents a Restart would change. A session notes on its own command line what it was started with, so
//! the store keeps nothing of it, and a server that starts again after an upgrade finds it there.

use super::{Crew, lock};
use hopper_domain::SessionId;
use hopper_domain::fleet::{self, HandedOut};
use hopper_engine::{Engine, Role, tools};
use hopper_host::terminals::Carries;
use hopper_host::unpack;

/// The name for what an agent of this role takes with it when it starts now.
pub(super) fn mark(engine: &dyn Engine, role: Role) -> String {
    let carried = engine.carried(role);
    let tools = serde_json::to_vec(&tools::of(role)).unwrap_or_default();
    let files = carried.files.iter().map(|f| (f.path, f.contents));
    let start = carried.start.iter().map(|word| ("start", word.as_bytes()));
    let all: Vec<(&str, &[u8])> = files.chain(start).chain([("tools", &tools[..])]).collect();
    unpack::name(&all)
}

impl Crew {
    /// What every engine of this program would start an agent of this role with.
    fn handed_out(&self, role: Role) -> &HandedOut {
        let [foreman, operator] = self.handed_out.get_or_init(|| {
            [Role::Foreman, Role::Operator].map(|role| {
                let names = self.machine.engines();
                let engines: Vec<_> = names
                    .iter()
                    .filter_map(|name| self.machine.engine_unasked(name))
                    .collect();
                HandedOut {
                    marks: engines.iter().map(|e| mark(e.as_ref(), role)).collect(),
                    folders: engines
                        .iter()
                        .map(|engine| {
                            let files = engine.files();
                            let files: Vec<_> =
                                files.iter().map(|f| (f.path, f.contents)).collect();
                            unpack::name(&files)
                        })
                        .collect(),
                }
            })
        });
        match role {
            Role::Foreman => foreman,
            Role::Operator => operator,
        }
    }

    /// What is noted on a command line never changes, so it is kept once found. Before the server has heard of a
    /// session, and when its command line cannot be read, nothing is known and nobody is named. A line with neither a
    /// mark nor an engine's folder can still be that of whoever started the program. In each of these cases it is read
    /// again the next time.
    fn carries(&self, session: &SessionId) -> Option<Carries> {
        let known = lock(&self.carries).get(session).cloned();
        if known.is_some() {
            return known;
        }
        let pid = lock(&self.sight).of(session).and_then(|seen| seen.pid)?;
        let found = self.machine.carries(pid)?;
        if found != Carries::default() {
            lock(&self.carries).insert(session.clone(), found.clone());
        }
        Some(found)
    }

    pub(super) fn is_outdated(&self, session: &SessionId, role: Role) -> bool {
        let Some(carries) = self.carries(session) else {
            return false;
        };
        let (mark, files) = (carries.mark.as_deref(), carries.files.as_deref());
        fleet::is_outdated(mark, files, self.handed_out(role))
    }
}
