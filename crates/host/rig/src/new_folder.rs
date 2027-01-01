use crate::server::Agent;
use crate::{Rig, Server, until};
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::path::Path;

const READY: &[&str] = &["idle", "done"];
const CHANGE: &str = "/api/v1/worksites/folder";

impl Agent<'_> {
    fn session(&self) -> Value {
        self.server.get(&self.path("/terminal"))["session"].clone()
    }

    /// Waits until it runs in another session than this one.
    fn is_back(&self, before: &Value) {
        until("another session", || {
            let now = self.session();
            (!now.is_null() && now != *before).then_some(())
        });
        self.reaches(READY);
    }
}

/// What agents are told of it.
fn told(agent: &Agent<'_>) -> String {
    let line = agent.line();
    let texts = line.iter().filter_map(|post| post["text"].as_str());
    let told: Vec<_> = texts
        .filter(|text| text.contains("changed the folder"))
        .collect();
    assert_eq!(told.len(), 1, "{line:#?}");
    told[0].to_owned()
}

fn commits(rig: &Rig, folder: &Path, name: &str) -> String {
    std::fs::write(folder.join(name), "new\n").expect("a file");
    rig.git(folder, &["add", name]);
    rig.git(folder, &["commit", "-q", "-m", name]);
    let commit = rig.git(folder, &["rev-parse", "HEAD"]);
    commit.trim().to_owned()
}

fn worksites(server: &Server) -> Value {
    server.get("/api/v1/worksites")["worksites"].clone()
}

/// The person renames the repository while a foreman and a job work in it, and then says where it is.
pub fn renamed(rig: &Rig) {
    let old = &rig.repository;
    let new = rig.folder.join("renamed");
    rig.set("setup", &json!({old.display().to_string(): "true"}));
    let server = rig.serve();
    let floor = server.open_floor(old);
    floor.reaches(READY);
    let job = server.open_job(old, "avocet");
    job.reaches(READY);
    floor.answers("the foreman before");
    job.answers("the job before");
    let ticket = json!({"worksite": old, "title": "Stays", "body": "Do it."});
    server.post("/api/v1/tickets", &ticket);
    let folders = [rig.floor_folder().expect("a checkout"), job.folder()];

    std::fs::rename(old, &new).expect("renamed");
    let wanted = json!({"worksite": old, "folder": new});
    let look = server.post(&format!("{CHANGE}/look"), &wanted);
    assert_eq!(look["restarts"].as_array().map(Vec::len), Some(2), "{look}");
    let before = [floor.session(), job.session()];
    let changed = server.post(CHANGE, &wanted);
    assert_eq!(changed["key"], json!(new));
    assert_eq!(changed["former"], json!([old]));
    floor.is_back(&before[0]);
    job.is_back(&before[1]);

    for (folder, name) in folders.iter().zip(["foreman.txt", "job.txt"]) {
        assert_eq!(rig.git(folder, &["status", "--porcelain"]), "");
        let commit = commits(rig, folder, name);
        assert_eq!(rig.git(&new, &["cat-file", "-t", &commit]), "commit\n");
    }
    assert_eq!(rig.floor_folder().as_ref(), Some(&folders[0]));
    assert_eq!(job.folder(), folders[1]);
    floor.answers("the foreman after");
    job.answers("the job after");
    // In the conversations that they had.
    floor.said_once("the foreman before");
    job.said_once("the job before");
    for agent in [&floor, &job] {
        assert!(told(agent).contains(&new.display().to_string()));
    }

    let in_new = format!("?worksite={}", new.display());
    let ticket = server.get(&format!("/api/v1/tickets/1{in_new}"));
    assert_eq!(ticket["title"], "Stays", "{ticket}");
    let set = server.get("/api/v1/settings")["setup"].clone();
    assert_eq!(set, json!({new.display().to_string(): "true"}));
    assert!(!old.exists(), "something was made at the old place");
    server.open_job(&new, "bittern").reaches(READY);
}

/// The project went on in another repository, which has no commit in common with the first one.
pub fn another_repository(rig: &Rig) {
    let old = &rig.repository;
    let new = rig.folder.join("another");
    rig.set("setup", &json!({old.display().to_string(): "true"}));
    let server = rig.serve();
    let floor = server.open_floor(old);
    floor.reaches(READY);
    let call = |tool: &str, arguments: Value| Step::Call {
        tool: tool.to_owned(),
        arguments,
    };
    let note = call("write_note", json!({"text": "Blue is the colour."}));
    let wanted = json!({
        "name": "look", "words": "Look at the board.", "channel": "general",
        "days": ["friday"], "time": "08:00",
    });
    floor.tell(&Script::then_say(
        [note, call("set_routine", wanted)],
        "noted",
    ));
    floor.said_once("noted");
    let ideas = json!({"worksite": old, "name": "ideas"});
    server.post("/api/v1/channels", &ideas);
    let ticket = json!({"worksite": old, "title": "Stays", "body": "Do it."});
    server.post("/api/v1/tickets", &ticket);
    let job = server.open_job(old, "avocet");
    job.reaches(READY);

    rig.git(&rig.folder, &["init", "-q", "-b", "main", "another"]);
    commits(rig, &new, "begun.txt");
    let wanted = json!({"worksite": old, "folder": new});
    for path in [format!("{CHANGE}/look"), CHANGE.to_owned()] {
        let refused = server.ask("POST", &path, Some(&wanted));
        assert_eq!(refused.status, 409, "{}", refused.body);
        let why = refused.body["message"].as_str().expect("words");
        assert!(why.contains("in that folder: avocet. Close"), "{why}");
    }
    assert_eq!(worksites(&server)[0]["key"], json!(old));

    job.act("/close");
    job.reaches(&["closed"]);
    let first = rig.floor_folder().expect("a checkout");
    let look = server.post(&format!("{CHANGE}/look"), &wanted);
    assert_eq!(look["new_checkout"], true, "{look}");
    let before = floor.session();
    server.post(CHANGE, &wanted);
    floor.is_back(&before);

    let name = first.file_name().expect("a name");
    let second = rig.home.join("state/copies/another").join(name);
    assert!(second.join("begun.txt").is_file());
    let commit = commits(rig, &second, "new.txt");
    assert_eq!(rig.git(&new, &["cat-file", "-t", &commit]), "commit\n");
    // What it may have left in the first one is still there.
    assert_eq!(rig.git(&first, &["status", "--porcelain"]), "");
    assert!(told(&floor).contains(&first.display().to_string()));

    let in_new = format!("?worksite={}", new.display());
    let ticket = server.get(&format!("/api/v1/tickets/1{in_new}"));
    assert_eq!(ticket["title"], "Stays", "{ticket}");
    let channels = server
        .get(&format!("/api/v1/conversations{in_new}"))
        .to_string();
    assert!(channels.contains("ideas"), "{channels}");
    let routines = server.get(&format!("/api/v1/routines{in_new}"));
    assert_eq!(routines["routines"][0]["name"], "look", "{routines}");
    let notes = server.get(&floor.path("/scratchpad"));
    assert!(notes.to_string().contains("Blue is the colour."), "{notes}");
    let set = server.get("/api/v1/settings")["setup"].clone();
    assert_eq!(set, json!({new.display().to_string(): "true"}));
    floor.answers("goes on");
    server.open_job(&new, "bittern").reaches(READY);
}
