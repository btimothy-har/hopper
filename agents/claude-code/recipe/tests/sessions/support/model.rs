//! Stands in for a model: speaks as Anthropic's Messages API does, and plays the script in the newest post.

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
        let body = serde_json::from_str::<Value>(&request.body).unwrap_or_default();
        if !request.path.starts_with("/v1/messages?") || !body["messages"].is_array() {
            let _ = http::answer(stream, 404, "application/json", "{}");
            return;
        }
        let number = self.requests.add(&body);
        let refusal = *self.refusal.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(status) = refusal {
            let error = json!({"type": "invalid_request_error", "message": "no"});
            let error = json!({"type": "error", "error": error});
            let _ = http::answer(stream, status, "application/json", &error.to_string());
            return;
        }
        let (block, reason) = match play(&body) {
            Play::Call(name, input) => (
                json!({"type": "tool_use", "id": format!("toolu_{number}"), "name": name, "input": input}),
                "tool_use",
            ),
            Play::Say(words) => (json!({"type": "text", "text": words}), "end_turn"),
        };
        let usage = json!({"input_tokens": 100, "output_tokens": 10});
        let mut message = json!({
            "id": format!("msg_{number}"), "type": "message", "role": "assistant",
            "model": body["model"], "content": [block], "stop_reason": reason,
            "stop_sequence": null, "usage": usage,
        });
        if body["stream"] != true {
            let _ = http::answer(stream, 200, "application/json", &message.to_string());
            return;
        }
        let (empty, delta) = if reason == "tool_use" {
            let mut empty = block.clone();
            empty["input"] = json!({});
            let input = block["input"].to_string();
            (
                empty,
                json!({"type": "input_json_delta", "partial_json": input}),
            )
        } else {
            (
                json!({"type": "text", "text": ""}),
                json!({"type": "text_delta", "text": block["text"]}),
            )
        };
        message["content"] = json!([]);
        message["stop_reason"] = Value::Null;
        let events: String = [
            json!({"type": "message_start", "message": message}),
            json!({"type": "content_block_start", "index": 0, "content_block": empty}),
            json!({"type": "content_block_delta", "index": 0, "delta": delta}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({
                "type": "message_delta",
                "delta": {"stop_reason": reason, "stop_sequence": null}, "usage": usage,
            }),
            json!({"type": "message_stop"}),
        ]
        .iter()
        .map(|event| {
            let name = event["type"].as_str().unwrap_or_default();
            format!("event: {name}\ndata: {event}\n\n")
        })
        .collect();
        let _ = http::answer(stream, 200, "text/event-stream", &events);
    }
}

enum Play {
    Call(String, Value),
    Say(String),
}

/// The words of a message, and of what the tools in it returned.
pub fn words(message: &Value) -> String {
    match &message["content"] {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .map(|block| match &block["text"] {
                Value::String(text) => text.clone(),
                _ => words(block),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn newest_in(text: &str) -> Option<Script> {
    text.lines().rev().find_map(Script::find)
}

/// In a script, the id of what was last started in the background. Nobody knows it when the script is written.
pub const THE_LAST: &str = "THE LAST";

fn with_ids(arguments: &Value, messages: &[Value]) -> Value {
    if arguments["task_id"] != THE_LAST {
        return arguments.clone();
    }
    let said: Vec<String> = messages.iter().map(words).collect();
    let said = said.join("\n");
    let last = said.rsplit_once("running in background with ID: ");
    let id = last.and_then(|(_, rest)| rest.split('.').next());
    json!({"task_id": id})
}

/// What the stand-in says of a broken code rule.
pub const BROKEN: &str = "rs-discarded-error: the error of save is lost";

/// Whether a request asks if an edit goes against the code rules.
pub fn is_judge(request: &Value) -> bool {
    words(&json!({"content": request["system"]})).contains("evaluating a hook")
}

/// The newest script counts, from where the calls since then have come. Of several that came together the last does.
fn play(body: &Value) -> Play {
    // It finds a broken rule in every edit that throws something away.
    if is_judge(body) {
        let is_broken = words(&body["messages"][0]).contains("let _ =");
        let reason = if is_broken { BROKEN } else { "" };
        return Play::Say(json!({"ok": !is_broken, "reason": reason}).to_string());
    }
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let newest = messages.iter().enumerate().rev().find_map(|(at, message)| {
        let script = (message["role"] != "assistant").then(|| newest_in(&words(message)))??;
        Some((at, script))
    });
    let Some((at, script)) = newest else {
        return Play::Say("There is no script.".to_owned());
    };
    let calls = |message: &Value| {
        let blocks = message["content"].as_array().into_iter().flatten();
        blocks
            .filter(|block| block["type"] == "tool_use")
            .cloned()
            .collect::<Vec<_>>()
    };
    let done: Vec<Value> = messages[at..].iter().flat_map(calls).collect();
    let said = script.say.unwrap_or_default();
    let offered = |name: &str| {
        let tools = body["tools"].as_array().into_iter().flatten();
        tools.into_iter().any(|tool| tool["name"] == name)
    };
    match script.steps.get(done.len()) {
        Some(Step::Wait(ms)) => {
            let command = format!("perl -e 'select(undef, undef, undef, {ms} / 1000)'");
            Play::Call("Bash".to_owned(), json!({"command": command}))
        }
        Some(Step::Until(path)) => {
            Play::Call("Bash".to_owned(), json!({"command": Step::until(path)}))
        }
        Some(Step::Call { tool, arguments }) => {
            let ours = format!("mcp__hopper__{tool}");
            let name = if offered(&ours) { ours } else { tool.clone() };
            Play::Call(name, with_ids(arguments, &messages))
        }
        Some(Step::Write(path)) => Play::Call(
            "Write".to_owned(),
            json!({"file_path": path, "content": "written\n"}),
        ),
        Some(Step::Leave) => panic!("only the scripted engine leaves a command by itself"),
        Some(Step::Delegate { tool, arguments }) => {
            let step = Step::Call {
                tool: tool.clone(),
                arguments: arguments.clone(),
            };
            let task = json!({
                "description": "A test",
                "prompt": Script::then_say([step], "Done.").words(),
                "subagent_type": "general-purpose",
            });
            Play::Call("Agent".to_owned(), task)
        }
        // A run that owes an answer in a schema hands it over with a tool.
        None if offered("StructuredOutput") && done.len() < script.steps.len() + 9 => {
            let data = serde_json::from_str(&said).unwrap_or(Value::Null);
            let is_in = done.iter().any(|call| call["name"] == "StructuredOutput");
            if is_in && !words(&messages[messages.len() - 1]).contains("schema") {
                Play::Say("Done.".to_owned())
            } else {
                Play::Call("StructuredOutput".to_owned(), data)
            }
        }
        None => Play::Say(said),
    }
}
