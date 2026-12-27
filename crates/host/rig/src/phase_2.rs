use crate::server::Agent;
use crate::{Rig, Server, kill, programs_in, until};
use hopper_fake_engine::{Script, Step};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

const NAMES: [&str; 5] = ["avocet", "bittern", "curlew", "dunlin", "eider"];
const READY: &[&str] = &["idle", "done"];

/// Phase 2's test in docs/plan.md: starts five agents at once in one repository, kills one, restarts the server and takes
/// the rest back, and closes one with unsaved work.
pub fn phase_2(rig: &Rig) {
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(READY);
    let jobs: Vec<Agent<'_>> = thread::scope(|scope| {
        let server = &server;
        let open = |name| scope.spawn(move || server.open_job(&rig.repository, name));
        let opening = NAMES.map(open);
        opening.map(|job| job.join().expect("a job")).into()
    });
    let ids: Vec<String> = jobs.iter().map(|job| job.id.clone()).collect();
    for job in &jobs {
        job.reaches(READY);
    }
    let folders: Vec<PathBuf> = jobs.iter().map(Agent::folder).collect();
    assert_eq!(folders.iter().collect::<BTreeSet<_>>().len(), 5);
    let hello = |n: usize| format!("hello from {}", NAMES[n]);
    thread::scope(|scope| {
        for (n, job) in jobs.iter().enumerate() {
            scope.spawn(move || job.answers(&hello(n)));
        }
    });
    let running: Vec<_> = folders.iter().map(|f| rig.lasting_programs(f)).collect();
    assert!(
        running.iter().all(|its| !its.staying.is_empty()),
        "{running:?}"
    );

    // The first has work that nobody saved, the second dies, and the third is busy when the server dies.
    let unsaved = Step::Write(folders[0].join("unsaved.txt"));
    jobs[0].tell(&Script::then_say([unsaved], "written"));
    jobs[0].said_once("written");
    kill(&running[1].all);
    let ended = until("the end", || {
        let now = jobs[1].now();
        now["why"].as_str().map(str::to_owned)
    });
    assert!(!ended.is_empty());
    let busy = jobs[2].tell(&Script::then_say([Step::Wait(3000)], "worked through"));
    jobs[2].progress(busy, "taken");
    server.kill();
    // The fourth dies while nobody looks.
    kill(&running[3].all);
    // Long enough for the turn to end with nobody there to hear it.
    thread::sleep(Duration::from_secs(4));

    let server = rig.serve();
    let jobs: Vec<Agent<'_>> = ids.iter().map(|id| server.agent(id)).collect();
    jobs[2].said_once("worked through");
    until("the end of the fourth", || {
        (jobs[3].now()["state"] == "ended").then_some(())
    });
    for n in [0, 2, 4] {
        jobs[n].reaches(READY);
        let now = rig.lasting_programs(&folders[n]);
        assert_eq!(now.staying, running[n].staying, "it was left alone");
        jobs[n].answers(&format!("still here, {}", NAMES[n]));
    }
    server.agent(&floor_id(&server)).answers("the floor too");

    // Both that died go on where they were.
    for n in [1, 3] {
        jobs[n].act("/restart");
        jobs[n].reaches(READY);
        assert_eq!(jobs[n].folder(), folders[n]);
        jobs[n].answers(&format!("back again, {}", NAMES[n]));
        let whole = serde_json::to_string(&jobs[n].transcript()).expect("JSON");
        assert!(whole.contains(&hello(n)), "{whole}");
    }

    close_with_unsaved_work(rig, &jobs[0], &folders[0]);
    jobs[4].answers("nobody else noticed");
    for job in &jobs[1..] {
        assert_eq!(job.act("/close")["state"], "closed");
    }
    let of_the_floor = rig.floor_folder().expect("the floor's checkout");
    assert!(!programs_in(&of_the_floor).is_empty(), "it works there");
    let floor = server.agent(&floor_id(&server));
    floor.act("/restart");
    floor.reaches(READY);
    assert_eq!(rig.floor_folder().as_ref(), Some(&of_the_floor));
    floor.answers("in the same folder");
    std::fs::write(rig.repository.join("merged.txt"), "new").expect("a file");
    rig.git(&rig.repository, &["add", "merged.txt"]);
    rig.git(&rig.repository, &["commit", "-q", "-m", "merged"]);
    floor.answers("its checkout follows");
    until("the new commit", || {
        of_the_floor.join("merged.txt").exists().then_some(())
    });
    floor.act("/close");
    assert_eq!(rig.floor_folder(), None);
    for folder in folders.iter().chain([&rig.repository, &of_the_floor]) {
        assert_eq!(programs_in(folder), Vec::<u32>::new());
    }
}

fn floor_id(server: &Server) -> String {
    let all = server.get("/api/v1/agents");
    let floor = &all["agents"][0]["person"];
    assert_eq!(floor["kind"], "foreman");
    floor["agent_id"].as_str().expect("an id").to_owned()
}

fn close_with_unsaved_work(rig: &Rig, job: &Agent<'_>, folder: &std::path::Path) {
    let branch = job.now()["copy"]["branch"].clone();
    let closed = job.act("/close");
    assert_eq!(closed["state"], "closed", "{closed}");
    let note = closed["note"].as_str().expect("a note");
    let patch = folder.with_extension("patch");
    assert!(note.contains(&patch.display().to_string()), "{note}");
    let patch = std::fs::read_to_string(patch).expect("the patch");
    assert!(patch.contains("unsaved.txt"), "{patch}");
    assert!(!folder.exists());
    let branch = branch.as_str().expect("a branch");
    // It had no commit of its own, so nothing of it is missing on the default branch.
    assert!(note.contains(&format!("{branch} was deleted")), "{note}");
    assert_eq!(rig.git(&rig.repository, &["branch", "--list", branch]), "");
}
