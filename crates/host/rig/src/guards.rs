use crate::Rig;
use crate::server::Agent;
use hopper_fake_engine::{Script, Step};
use std::path::PathBuf;

/// An Operator changes only its own copy, and may use temporary folders. Nothing refuses a Foreman, whose prompt says
/// that it changes no files.
pub fn guards(rig: &Rig) {
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    for agent in [&floor, &job] {
        agent.reaches(&["idle", "done"]);
    }
    let copy = job.folder();
    let temporary = rig.folder.join("t");
    let own = rig.floor_folder().expect("a checkout");
    let writes = |agent: &Agent<'_>, path: PathBuf| {
        let went_on = format!("went on from {}", path.display());
        agent.tell(&Script::then_say([Step::Write(path.clone())], &went_on));
        agent.said_once(&went_on);
        path.exists()
    };
    assert!(writes(&floor, own.join("by-the-floor.txt")));
    assert!(!writes(&job, rig.repository.join("by-the-job.txt")));
    assert!(!writes(&job, own.join("by-the-job.txt")));
    assert!(writes(&job, copy.join("by-the-job.txt")));
    assert!(writes(&job, temporary.join("by-the-job.txt")));
}
