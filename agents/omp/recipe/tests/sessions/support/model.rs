//! Stands in for a model: speaks as OpenAI's chat completions do, and plays the script in the newest post.

use hopper_fake_engine::real::Requests;
use hopper_fake_engine::{Script, Step, http};
use serde_json::{Value, json};
use std::net::TcpStream;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Default)]
pub struct Model {
    requests: Requests,
    /// What it answers instead of playing a script.
    refusal: Arc<Mutex<Option<u16>>>,
}

impl Model {
    /// Answers with the model and the port it listens on.
    pub fn start() -> (Self, u16) {
        let model = Self::default();
        let serving = model.clone();
        let address = http::listen(move |stream| serving.serve(stream));
        (model, address.port())
    }

    /// Refuses everybody with this status from now on, or no longer.
    pub fn refuse(&self, status: Option<u16>) {
        *self.refusal.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }

    /// Everything it was asked, oldest first.
    pub fn requests(&self) -> Vec<Value> {
        self.requests.all()
    }

    fn serve(&self, stream: &TcpStream) {
        let Ok(request) = http::receive(stream) else {
            return;
        };
        let Ok(body) = serde_json::from_str::<Value>(&request.body) else {
            let _ = http::answer(stream, 404, "application/json", "{}");
            return;
        };
        let id = format!("call_{}", self.requests.add(&body));
        let refusal = *self.refusal.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(status) = refusal {
            let error = json!({"error": {"message": "your sign-in ran out", "code": status}});
            let _ = http::answer(stream, status, "application/json", &error.to_string());
            return;
        }
        let (delta, reason) = match play(&body) {
            Play::Call(name, arguments) => {
                let function = json!({"name": name, "arguments": arguments.to_string()});
                let call = json!({"index": 0, "id": id, "type": "function", "function": function});
                (
                    json!({"role": "assistant", "tool_calls": [call]}),
                    "tool_calls",
                )
            }
            Play::Say(words) => (json!({"role": "assistant", "content": words}), "stop"),
        };
        let chunk = |delta: Value, reason: Value| {
            let choice = json!({"index": 0, "delta": delta, "finish_reason": reason});
            let chunk = json!({
                "id": "x", "object": "chat.completion.chunk", "created": 1, "model": "m",
                "choices": [choice],
                "usage": {"prompt_tokens": 100, "completion_tokens": 10, "total_tokens": 110},
            });
            format!("data: {chunk}\n\n")
        };
        let events =
            chunk(delta, Value::Null) + &chunk(json!({}), json!(reason)) + "data: [DONE]\n\n";
        let _ = http::answer(stream, 200, "text/event-stream", &events);
    }
}

#[derive(Debug, PartialEq)]
enum Play {
    Call(String, Value),
    Say(String),
}

pub fn words(message: &Value) -> String {
    match &message["content"] {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect(),
        _ => String::new(),
    }
}

/// The newest script counts, from where the calls since then have come. Without a tool to call it is not the agent who
/// asks, but omp with a question of its own, such as for a summary of the conversation. A script may be in there too.
fn play(body: &Value) -> Play {
    if body["tools"].as_array().is_none_or(Vec::is_empty) {
        return Play::Say("A summary.".to_owned());
    }
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let newest = messages.iter().enumerate().rev().find_map(|(at, message)| {
        let script = (message["role"] == "user").then(|| Script::find(&words(message)))??;
        Some((at, script))
    });
    let Some((at, script)) = newest else {
        return Play::Say("There is no script.".to_owned());
    };
    let done = messages[at..]
        .iter()
        .filter(|message| message["tool_calls"].is_array())
        .count();
    let said = script.say.unwrap_or_default();
    let tool = |name: &str| {
        let tools = body["tools"].as_array()?;
        tools
            .iter()
            .map(|tool| &tool["function"])
            .find(|tool| tool["name"] == name)
    };
    match script.steps.get(done) {
        Some(Step::Wait(ms)) => {
            let command = format!("sleep {}", *ms as f64 / 1000.0);
            Play::Call("bash".to_owned(), json!({"command": command}))
        }
        Some(Step::Until(path)) => {
            Play::Call("bash".to_owned(), json!({"command": Step::until(path)}))
        }
        Some(Step::Call { tool, arguments }) => Play::Call(tool.clone(), arguments.clone()),
        Some(Step::Leave) => panic!("only the scripted engine leaves a command by itself"),
        Some(Step::Write(path)) => Play::Call(
            "write".to_owned(),
            json!({"path": path, "content": "written\n"}),
        ),
        Some(Step::Delegate {
            tool: name,
            arguments,
        }) => {
            let step = Step::Call {
                tool: name.clone(),
                arguments: arguments.clone(),
            };
            let task = json!({
                "agent": "task",
                "task": Script::then_say([step], "Done.").words(),
                "solutionSpace": "One call.",
            });
            let batch = tool("task")
                .is_some_and(|task| !task["parameters"]["properties"]["tasks"].is_null());
            let arguments = if batch {
                json!({"context": "A test.", "tasks": [task]})
            } else {
                task
            };
            Play::Call("task".to_owned(), arguments)
        }
        // A run that owes a result hands it over with a tool.
        None if tool("yield").is_some() => {
            let data = serde_json::from_str(&said).unwrap_or(Value::String(said));
            Play::Call("yield".to_owned(), json!({"data": data}))
        }
        None => Play::Say(said),
    }
}

#[test]
fn a_script_is_played_only_where_there_are_tools() {
    let step = Step::Call {
        tool: "bash".to_owned(),
        arguments: json!({"command": "true"}),
    };
    let post = json!({"role": "user", "content": Script::then_say([step], "Done.").words()});
    let bash = json!({"type": "function", "function": {"name": "bash"}});
    let call = Play::Call("bash".to_owned(), json!({"command": "true"}));
    let summary = || Play::Say("A summary.".to_owned());
    for (tools, answer) in [
        (json!([bash]), call),
        (json!([]), summary()),
        (Value::Null, summary()),
    ] {
        assert_eq!(play(&json!({"messages": [post], "tools": tools})), answer);
    }
}
