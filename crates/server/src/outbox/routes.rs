//! The outbox for the web app: what waits for the person, and what they do with it. The store tells whoever sends that
//! something changed, so nothing here starts a command.

use crate::answer::{ApiError, Asked, Body, Number};
use crate::sign_in::Human;
use crate::{App, now};
use axum::Json;
use axum::extract::State;
use axum::routing::{MethodRouter, get, post};
use hopper_domain::WorksiteKey;
use hopper_domain::outbox::OutboxNumber;
use hopper_domain::tickets::TicketNumber;
use hopper_protocol::{ActOnText, OutboxDetail, OutboxResponse};
use hopper_store::OutboxFilter;
use serde::Deserialize;

type Answer<T> = Result<Json<T>, ApiError>;

pub(crate) fn routes() -> [(&'static str, MethodRouter<App>); 3] {
    [
        ("/outbox", get(list)),
        ("/outbox/{number}", get(one)),
        ("/outbox/{number}/act", post(act)),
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
