//! A step is handed in with a call that stays open until its check is over.

use super::Running;
use crate::answer::ApiError;
use crate::waits::Given;
use crate::{App, blocking, now};
use hopper_domain::Caller;
use hopper_domain::blueprints::came_of;
use hopper_engine::tools::StepResult;
use hopper_engine::wire::ToolResult;
use std::sync::Arc;

/// Answers with what came of the step. A check can take an hour, so nothing but this task waits for it, and the store
/// is asked again whenever something changed. A server that stops hangs up, and the session asks the next one.
pub(super) async fn end_step(
    app: App,
    running: Running,
    call: String,
    StepResult { step, result }: StepResult,
) -> Result<ToolResult, ApiError> {
    // Watching starts before reading, so a result in between is seen by one of the two.
    let mut changed = app.changed.subscribe();
    let mut signed_out = app.signed_out.subscribe();
    let mut stopping = app.stopping.clone();
    let Caller::Operator { agent, .. } = &running.caller else {
        return Err(ApiError::internal("a step of nobody"));
    };
    let wait = app.crew.waits.begin(
        agent,
        Given {
            session: running.token.clone(),
            call,
        },
    );
    let (crew, caller) = (Arc::clone(&app.crew), running.caller.clone());
    let handed_in = blocking(move || match crew.end_step(&caller, step, &result) {
        Ok(blueprint) => Ok(Ok(blueprint)),
        // For the agent, as with any other tool.
        Err(error) => error.into_words().map(Err),
    });
    let mut blueprint = match handed_in.await? {
        Ok(blueprint) => blueprint,
        Err(text) => return Ok(ToolResult { text, failed: true }),
    };
    loop {
        if let Some(text) = came_of(&blueprint.blueprint, step) {
            wait.answered();
            return Ok(ToolResult {
                text,
                failed: false,
            });
        }
        let (caller, token, id) = (running.caller.clone(), running.token.clone(), blueprint.id);
        tokio::select! {
            _ = stopping.wait_for(|stop| *stop) => {
                return Err(ApiError::unavailable("Hopper is stopping: ask again"));
            }
            _ = changed.changed() => {}
            _ = signed_out.changed() => {}
        }
        let now = app.store(move |store| {
            let is_valid = store.still_valid(&token, now())?;
            is_valid.then(|| store.blueprint(&caller, id)).transpose()
        });
        blueprint = now
            .await?
            .ok_or_else(|| ApiError::unauthorized("this session was ended"))?;
    }
}
