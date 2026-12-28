use crate::{Rig, until};
use serde_json::{Value, json};

const READY: &[&str] = &["idle", "done"];

/// Two engines in one server. The other one runs a foreman and the fake an operator, side by side. Both stay
/// where they are when the settings are turned round, and an engine that is not there stops nobody else.
pub fn two_engines(rig: &Rig, other: &str) {
    rig.set("engines", &json!({"foreman": other, "operator": "fake"}));
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    for (agent, words) in [(&floor, "from the floor"), (&job, "from the job")] {
        agent.reaches(READY);
        agent.answers(words);
    }
    let ids = [floor.id.clone(), job.id.clone()];
    server.kill();

    rig.set("engines", &json!({"foreman": "fake", "operator": other}));
    let worksite = rig.repository.display().to_string();
    rig.set(
        "worksite_engines",
        &json!({worksite: {"operator": "nowhere"}}),
    );
    let server = rig.serve();
    let agents = ids.map(|id| server.agent(&id));
    for (agent, before) in agents.iter().zip(["from the floor", "from the job"]) {
        agent.act("/restart");
        agent.reaches(READY);
        agent.answers("on we go");
        let said = |entry: &Value| entry.to_string().contains(before);
        assert!(agent.transcript().iter().any(said), "the same conversation");
    }
    let stuck = server.open_job(&rig.repository, "bittern");
    let why = until("the reason", || {
        stuck.now()["why"].as_str().map(str::to_owned)
    });
    assert!(why.contains("no engine called \"nowhere\""), "{why}");
    agents[0].answers("nobody else minds");
}
