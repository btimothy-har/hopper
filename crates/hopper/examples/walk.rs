//! Writes a walkthrough, and answers to comments, into the store of a test's own server. Agents have no tool for them
//! yet, and a browser cannot do it. An example never ships.
//!
//! `walk make <folder> <changes>` makes one of ticket 1 from a folder with `walkthrough.json` and its files, and a file
//! with what git said of the change. `walk answer <comment> <words>` answers a comment on W1.

use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{File, Place, WalkthroughNumber};
use hopper_domain::{AgentId, FloorId, JobId};
use hopper_protocol::{KeepComment, read_draft};
use hopper_server::now;
use hopper_store::{NewWalkthrough, Store};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs};

const PAYLOAD: &str = "walkthrough.json";

fn main() -> Result<(), Box<dyn Error>> {
    let home = env::var_os("HOPPER_HOME").ok_or("HOPPER_HOME does not name the test's home")?;
    let store = Store::open(&PathBuf::from(home).join("state/hopper.db"))?;
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["make", folder, changes] => make(&store, Path::new(folder), Path::new(changes)),
        ["answer", comment, words] => answer(&store, comment.parse()?, words),
        _ => Err("make <folder> <changes>, or answer <comment> <words>".into()),
    }
}

/// An Operator named kestrel, who exists once `make` has run.
fn operator() -> AgentId {
    AgentId::mint(4)
}

fn make(store: &Store, folder: &Path, changes: &Path) -> Result<(), Box<dyn Error>> {
    let worksites = store.worksites()?;
    let worksite = &worksites.first().ok_or("there is no worksite")?.key;
    let floor = FloorId::mint(1);
    store.record_floor(&floor, worksite, &AgentId::mint(2), now())?;
    store.record_job(&JobId::mint(3), &floor, "kestrel", &operator(), now())?;
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|_| "an odd name")?;
        if entry.file_type()?.is_file() && name != PAYLOAD {
            let content = fs::read(entry.path())?;
            files.push(File { name, content });
        }
    }
    let new = NewWalkthrough {
        ticket: TicketNumber(1),
        draft: &read_draft(&fs::read_to_string(folder.join(PAYLOAD))?)?,
        files: &files,
        changes: serde_json::from_slice(&fs::read(changes)?)?,
        key: None,
    };
    store.make_walkthrough(&store.caller_for_agent(&operator())?, new, now())?;
    Ok(())
}

fn answer(store: &Store, number: u32, words: &str) -> Result<(), Box<dyn Error>> {
    let worksites = store.worksites()?;
    let worksite = &worksites.first().ok_or("there is no worksite")?.key;
    let wanted = KeepComment {
        place: Place::Comment { number },
        text: words.into(),
        key: None,
    };
    let by = store.caller_for_agent(&operator())?;
    store.write_comment(&by, worksite, WalkthroughNumber(1), &wanted, now())?;
    Ok(())
}
