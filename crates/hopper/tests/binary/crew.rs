//! The built server starting agents by itself, on a machine where nothing answers for the terminals. The fake engine,
//! git and the login shell are there. What agents do in real terminals is tested where those are known.

use crate::machine::{Home, Server, until};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(folder: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.net"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("run git");
    assert!(done.status.success(), "{args:?}: {done:?}");
    String::from_utf8(done.stdout).expect("text")
}

fn repository(home: &Home) -> PathBuf {
    let folder = home.path("repo");
    std::fs::create_dir(&folder).expect("a folder");
    git(&folder, &["init", "-q", "-b", "main"]);
    git(&folder, &["commit", "-q", "--allow-empty", "-m", "first"]);
    folder
}

fn path(agent: &Value, what: &str) -> String {
    let id = agent["person"]["agent_id"].as_str().expect("an id");
    format!("/api/v1/agents/{id}{what}")
}

/// Why its start failed.
fn ended(server: &Server, agent: &Value) -> String {
    until("the end", || {
        let now = server.get(&path(agent, ""));
        now["why"].as_str().map(str::to_owned)
    })
}

#[test]
fn an_agent_that_cannot_start_says_why_and_can_be_tried_again() {
    let home = Home::with_agents();
    let repository = repository(&home);
    let server = home.serve();
    let worksite = json!({"worksite": repository});
    server.post("/api/v1/worksites", &json!({"key": repository}));
    let job = json!({"worksite": repository, "name": "kestrel"});
    let early = server.ask("POST", "/api/v1/jobs", Some(&job));
    early.refused(409, "conflict");

    let floor = server.post("/api/v1/foremen", &worksite);
    assert_eq!(floor["person"]["kind"], "foreman");
    assert!(ended(&server, &floor).ends_with("not in a test"));
    let same = server.post("/api/v1/foremen", &worksite);
    assert_eq!(same["person"], floor["person"]);

    let job = server.post("/api/v1/jobs", &job);
    assert!(ended(&server, &job).ends_with("not in a test"));
    let copy = server.get(&path(&job, ""))["copy"].clone();
    let branch = copy["branch"].as_str().expect("a branch");
    assert!(branch.starts_with("job/"), "{branch}");
    let folder = Path::new(copy["path"].as_str().expect("a path"));
    assert_eq!(git(folder, &["branch", "--show-current"]).trim(), branch);

    let all = server.get("/api/v1/agents");
    let all: Vec<&Value> = all["agents"].as_array().expect("a list").iter().collect();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0]["person"], floor["person"]);
    let none = server.get("/api/v1/agents?worksite=%2Felsewhere");
    assert_eq!(none, json!({"agents": []}));

    // Nothing runs, so there is no turn to stop and no key to press. What cannot be known is not made up.
    let ask = |method, what, body: Option<&Value>| server.ask(method, &path(&job, what), body);
    ask("POST", "/stop", None).refused(409, "conflict");
    ask("POST", "/keys", Some(&json!({"key": "up"}))).refused(409, "conflict");
    ask("POST", "/keys", Some(&json!({"key": "f1"}))).refused(400, "invalid");
    ask("GET", "/screen", None).refused(409, "conflict");
    let transcript = json!({"entries": [], "next": "", "fresh": true});
    assert_eq!(server.get(&path(&job, "/transcript")), transcript);

    // It is tried again for as often as the person likes, in the same working copy.
    server.post(&path(&job, "/restart"), &json!({}));
    assert!(ended(&server, &job).ends_with("not in a test"));
    assert!(folder.is_dir());
    let still = server.ask("POST", &path(&floor, "/close"), None);
    still.refused(409, "conflict");
    // It never had a terminal, so closing it needs none.
    let closed = server.post(&path(&job, "/close"), &json!({}));
    assert_eq!(closed["state"], "closed");
    assert!(!folder.exists());
    let nobody = server.ask("GET", "/api/v1/agents/nobody", None);
    nobody.refused(404, "not_found");
    let stranger = server.plain("GET", "/api/v1/agents", &[]);
    stranger.refused(401, "unauthorized");
}

#[test]
fn agents_start_while_the_remote_is_away_and_are_told_so_once() {
    let home = Home::with_agents();
    let (origin, repository) = (home.path("origin.git"), home.path("repo"));
    let text = |path: &Path| path.display().to_string();
    git(
        home.folder(),
        &["init", "-q", "--bare", "-b", "main", "origin.git"],
    );
    git(home.folder(), &["clone", "-q", &text(&origin), "repo"]);
    git(&repository, &["switch", "-qC", "main"]);
    git(
        &repository,
        &["commit", "-q", "--allow-empty", "-m", "first"],
    );
    git(&repository, &["push", "-q", "origin", "main"]);
    git(&repository, &["remote", "set-head", "origin", "main"]);
    let known = git(&repository, &["rev-parse", "HEAD"]);
    git(
        &repository,
        &["commit", "-q", "--allow-empty", "-m", "not pushed"],
    );
    let away = home.path("away.git");
    std::fs::rename(&origin, &away).expect("moves");

    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": repository}));
    let floor = server.post("/api/v1/foremen", &json!({"worksite": repository}));
    let open = |server: &Server, name: &str| {
        let job = json!({"worksite": repository, "name": name});
        server.post("/api/v1/jobs", &job)
    };
    let job = open(&server, "kestrel");
    // As far as an agent gets here: nothing answers for the terminals.
    let starts = |server: &Server, agent: &Value| {
        assert!(ended(server, agent).ends_with("not in a test"));
    };
    let told = |server: &Server, agent: &Value| -> Vec<String> {
        let line = &agent["conversation_id"];
        let posts = server.get(&format!("/api/v1/conversations/{line}/posts"));
        let posts = posts["posts"].as_array().expect("a list").iter();
        let texts = posts.map(|post| post["text"].as_str().expect("text").to_owned());
        texts
            .filter(|text| text.contains("may be behind"))
            .collect()
    };
    starts(&server, &floor);
    starts(&server, &job);
    let copy = server.get(&path(&job, ""))["copy"]["path"].clone();
    let copy = Path::new(copy.as_str().expect("a path"));
    assert_eq!(git(copy, &["rev-parse", "HEAD"]), known);
    let words = told(&server, &job);
    assert_eq!(words.len(), 1, "{words:?}");
    assert!(words[0].starts_with("Your working copy may be behind: the remote `origin`"));
    assert!(words[0].contains("run `git fetch origin` and merge"));
    let of_floor = told(&server, &floor);
    assert_eq!(of_floor.len(), 1, "{of_floor:?}");
    assert!(of_floor[0].starts_with("Your folder may be behind: the remote `origin`"));

    // Each start takes seconds, so they go side by side.
    std::fs::rename(&away, &origin).expect("moves");
    assert!(server.stop());
    let server = home.serve();
    for agent in [&job, &floor] {
        server.post(&path(agent, "/restart"), &json!({}));
    }
    let later = open(&server, "swift");
    for (agent, words) in [(&job, words), (&floor, of_floor), (&later, vec![])] {
        starts(&server, agent);
        assert_eq!(told(&server, agent), words);
    }
}

#[test]
fn a_folder_outside_git_has_a_foreman_and_refuses_jobs_in_words() {
    let home = Home::with_agents();
    let folder = home.path("notes");
    std::fs::create_dir(&folder).expect("a folder");
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": folder}));
    // As far as a foreman of any other worksite gets here: nothing answers for the terminals.
    let floor = server.post("/api/v1/foremen", &json!({"worksite": folder}));
    assert!(ended(&server, &floor).ends_with("not in a test"));

    let job = json!({"worksite": folder, "name": "kestrel"});
    let job = server.post("/api/v1/jobs", &job);
    let why = ended(&server, &job);
    assert!(
        why.contains("is not in a git repository") && why.contains("git init"),
        "{why}"
    );
    assert_eq!(server.get(&path(&job, ""))["copy"], Value::Null);
    // Nobody has told it anything, so there is nothing for it to act on before it is given work.
    let line = &job["conversation_id"];
    let posts = server.get(&format!("/api/v1/conversations/{line}/posts"));
    assert_eq!(posts["posts"], json!([]));
}

#[test]
fn before_the_first_commit_a_foreman_starts_and_a_job_is_told_what_is_missing() {
    let home = Home::with_agents();
    let folder = home.path("fresh");
    std::fs::create_dir(&folder).expect("a folder");
    git(&folder, &["init", "-q", "-b", "main"]);
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": folder}));
    let floor = server.post("/api/v1/foremen", &json!({"worksite": folder}));
    let job = json!({"worksite": folder, "name": "kestrel"});
    let job = server.post("/api/v1/jobs", &job);
    // As far as an agent gets here: nothing answers for the terminals.
    assert!(ended(&server, &floor).ends_with("not in a test"));
    let why = ended(&server, &job);
    assert!(why.contains("has no commit yet"), "{why}");

    git(&folder, &["commit", "-q", "--allow-empty", "-m", "first"]);
    server.post(&path(&job, "/restart"), &json!({}));
    assert!(ended(&server, &job).ends_with("not in a test"));
}
