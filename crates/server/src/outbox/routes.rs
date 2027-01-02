//! The outbox for the web app: what waits for the person, and what they do with it. The store tells whoever sends that
//! something changed, so nothing here starts a command.

use crate::answer::{ApiError, Asked, Body, Number};
use crate::sign_in::Human;
use crate::{App, now};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{MethodRouter, get, patch, post};
use hopper_domain::WorksiteKey;
use hopper_domain::outbox::OutboxNumber;
use hopper_domain::tickets::TicketNumber;
use hopper_protocol::{
    ActOnText, EditComment, KeepTextComment, OutboxDetail, OutboxResponse, TextComment,
};
use hopper_store::OutboxFilter;
use serde::Deserialize;

type Answer<T> = Result<Json<T>, ApiError>;

pub(crate) fn routes() -> [(&'static str, MethodRouter<App>); 5] {
    [
        ("/outbox", get(list)),
        ("/outbox/{number}", get(one)),
        ("/outbox/{number}/act", post(act)),
        ("/outbox/{number}/comments", post(keep)),
        (
            "/outbox/{number}/comments/{comment}",
            patch(edit).delete(take_back),
        ),
    ]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    worksite: Option<WorksiteKey>,
    ticket: Option<TicketNumber>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InWorksite {
    worksite: WorksiteKey,
}

async fn list(
    State(app): State<App>,
    Human(who): Human,
    Asked(asked): Asked<Which>,
) -> Answer<OutboxResponse> {
    let filter = OutboxFilter {
        worksite: asked.worksite,
        ticket: asked.ticket,
        limit: asked.limit,
    };
    app.store(move |store| store.outbox(&who.caller, &filter, now()))
        .await
        .map(Json)
}

async fn one(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<OutboxNumber>,
    Asked(asked): Asked<InWorksite>,
) -> Answer<OutboxDetail> {
    app.store(move |store| store.outbox_text(&who.caller, &asked.worksite, number, now()))
        .await
        .map(Json)
}

async fn act(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<OutboxNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<ActOnText>,
) -> Answer<OutboxDetail> {
    app.store(move |store| store.act_on_text(&who.caller, &asked.worksite, number, &wanted, now()))
        .await
        .map(Json)
}

async fn keep(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<OutboxNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<KeepTextComment>,
) -> Answer<TextComment> {
    app.store(move |store| {
        store.write_text_comment(&who.caller, &asked.worksite, number, &wanted, now())
    })
    .await
    .map(Json)
}

async fn edit(
    State(app): State<App>,
    Human(who): Human,
    Number(which): Number<(OutboxNumber, u32)>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<EditComment>,
) -> Answer<TextComment> {
    app.store(move |store| {
        store.edit_text_comment(&who.caller, &asked.worksite, which, &wanted.text, now())
    })
    .await
    .map(Json)
}

async fn take_back(
    State(app): State<App>,
    Human(who): Human,
    Number(which): Number<(OutboxNumber, u32)>,
    Asked(asked): Asked<InWorksite>,
) -> Result<StatusCode, ApiError> {
    app.store(move |store| {
        store.take_back_text_comment(&who.caller, &asked.worksite, which, now())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
