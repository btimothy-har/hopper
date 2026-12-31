//! What an upgrade ends with: the agents that still run the old version.

use crate::client;
use hopper_protocol::{Agent, AgentState, AgentsResponse, Person};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long a server that has just started may take to hear how its agents are.
const HEARING: Duration = Duration::from_secs(5);

/// Prints the agents that the server at `address` says a restart would change, and nothing when there are none. A
/// server that cannot be asked is no reason to fail an upgrade that is done.
pub(crate) fn tell(address: &str, key: &str) {
    match ask(address, key) {
        Ok(agents) => lines(&agents).iter().for_each(|line| println!("{line}")),
        Err(why) => println!(
            "Which agents still run the old version could not be asked ({why}). The web app marks them."
        ),
    }
}

/// The agents, once the server can say of each how it is, or after [`HEARING`].
fn ask(address: &str, key: &str) -> Result<Vec<Agent>, String> {
    let end = Instant::now() + HEARING;
    loop {
        let answer = client::request(address, "GET", "/api/v1/agents", Some(key), "")?;
        let all: AgentsResponse = serde_json::from_slice(&answer).map_err(|e| e.to_string())?;
        // Before it has heard of an agent's session, it cannot say what that started with.
        let is_unheard = |agent: &Agent| {
            matches!(
                agent.state,
                AgentState::Unknown | AgentState::Starting { .. }
            )
        };
        if !all.agents.iter().any(is_unheard) || Instant::now() >= end {
            return Ok(all.agents);
        }
        sleep(Duration::from_millis(200));
    }
}

fn lines(agents: &[Agent]) -> Vec<String> {
    let named: Vec<String> = agents
        .iter()
        .filter(|agent| agent.outdated)
        .map(|agent| {
            let worksite = agent.worksite.folder_name();
            match &agent.person {
                Person::Operator { job, .. } => {
                    // Whoever opened the job chose its name.
                    let name: String = job.name.chars().filter(|c| !c.is_control()).collect();
                    format!("  {name}, a Job of {worksite}")
                }
                _ => format!("  the Foreman of {worksite}"),
            }
        })
        .collect();
    if named.is_empty() {
        return named;
    }
    let head = "Still on the old version. Restart each in the web app, in the list of agents or on its page:";
    std::iter::once(head.to_owned()).chain(named).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn agent(person: Value, outdated: bool) -> Agent {
        serde_json::from_value(json!({
            "person": person, "worksite": "/work/repo", "conversation_id": 1, "state": "idle",
            "since": null, "holds": [], "copy": null, "level": null, "checking": null,
            "outdated": outdated,
        }))
        .expect("an agent")
    }

    fn job(name: &str) -> Value {
        json!({"kind": "operator", "agent_id": "ag_0000000000000002",
            "floor_id": "fl_0000000000000001",
            "job": {"id": "jb_0000000000000001", "name": name}})
    }

    fn foreman() -> Value {
        json!({"kind": "foreman", "agent_id": "ag_0000000000000001",
            "floor_id": "fl_0000000000000001"})
    }

    #[test]
    fn each_is_named_as_the_person_knows_it_and_told_where_to_restart() {
        let agents = [
            agent(foreman(), true),
            agent(job("kestrel"), true),
            agent(job("avocet"), false),
        ];
        assert_eq!(
            lines(&agents),
            [
                "Still on the old version. Restart each in the web app, in the list of agents or on its page:",
                "  the Foreman of repo",
                "  kestrel, a Job of repo",
            ]
        );
    }

    #[test]
    fn with_none_nothing_is_said() {
        assert!(lines(&[agent(foreman(), false)]).is_empty());
        assert!(lines(&[]).is_empty());
    }
}
