//! The live feed. Each connection reads the store from its own cursor and only learns from the rest of the server that
//! there is something to read. So nothing is skipped or sent out of order, however writes and reads fall.

use crate::answer::{ApiError, Asked};
use crate::sign_in::Human;
use crate::{App, log::FeedLine, now};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use axum::response::sse::{Event, Sse};
use futures_util::stream::unfold;
use hopper_domain::TokenId;
use hopper_protocol::{Change, FeedPosition};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::watch;

const HEARTBEAT: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct From {
    after: Option<String>,
}

struct Feed {
    app: App,
    token: TokenId,
    cursor: i64,
    waiting: VecDeque<Change>,
    /// What to say before any change.
    first: Option<Event>,
    changed: watch::Receiver<u64>,
    signed_out: watch::Receiver<u64>,
    stopping: watch::Receiver<bool>,
    beat: tokio::time::Interval,
    /// Notes in the log when the connection ends, however it ends.
    _line: FeedLine,
}

pub(crate) async fn changes(
    State(app): State<App>,
    Human(credential): Human,
    headers: HeaderMap,
    Asked(from): Asked<From>,
) -> Result<impl IntoResponse, ApiError> {
    let sent = match headers.get("last-event-id") {
        Some(id) => Some(id.to_str().unwrap_or_default().to_owned()),
        None => from.after,
    };
    // Something that is no cursor of ours gets the same answer as one that is too old.
    let sent = sent.map(|raw| raw.trim().parse::<i64>().unwrap_or(-1));
    // Watching starts before reading, so a change in between is seen by one of the two.
    let changed = app.changed.subscribe();
    let signed_out = app.signed_out.subscribe();
    let start = app.store(move |store| store.changes_after(sent)).await?;
    let cursor = if start.resync {
        start.cursor
    } else {
        sent.unwrap_or(start.cursor)
    };
    let name = if start.resync { "resync" } else { "ready" };
    let mut beat = tokio::time::interval(HEARTBEAT);
    beat.reset();
    let feed = Feed {
        token: credential.token,
        cursor: start.cursor,
        waiting: start.changes.into(),
        first: Some(event(name, cursor, &FeedPosition { cursor })),
        changed,
        signed_out,
        stopping: app.stopping.clone(),
        beat,
        _line: app.log.feed(),
        app,
    };
    let events = unfold(feed, |mut feed| async move {
        let event = feed.next().await?;
        Some((Ok::<_, Infallible>(event), feed))
    });
    // Some proxies hold an answer back until there is enough of it, unless it says this.
    Ok(([("x-accel-buffering", "no")], Sse::new(events)))
}

fn event(name: &str, id: i64, data: &impl Serialize) -> Event {
    let data = serde_json::to_string(data).expect("the wire shapes write as JSON");
    Event::default().event(name).id(id.to_string()).data(data)
}

impl Feed {
    /// The next thing to say. `None` ends the connection, and the client finds out why when it connects again.
    async fn next(&mut self) -> Option<Event> {
        if let Some(first) = self.first.take() {
            return Some(first);
        }
        loop {
            if let Some(change) = self.waiting.pop_front() {
                return Some(event("change", change.id, &change));
            }
            self.changed.borrow_and_update();
            let cursor = self.cursor;
            let read = self
                .app
                .store(move |store| store.changes_after(Some(cursor)))
                .await
                .ok()?;
            self.cursor = read.cursor;
            if read.resync {
                let cursor = read.cursor;
                return Some(event("resync", cursor, &FeedPosition { cursor }));
            }
            if !read.changes.is_empty() {
                self.waiting = read.changes.into();
                continue;
            }
            let beat = tokio::select! {
                _ = self.stopping.wait_for(|stop| *stop) => return None,
                seen = self.changed.changed() => {
                    seen.ok()?;
                    continue;
                }
                seen = self.signed_out.changed() => {
                    seen.ok()?;
                    false
                }
                _ = self.beat.tick() => true,
            };
            self.still_signed_in().await?;
            if beat {
                return Some(Event::default().comment(""));
            }
        }
    }

    async fn still_signed_in(&self) -> Option<()> {
        let token = self.token.clone();
        self.app
            .store(move |store| store.still_valid(&token, now()))
            .await
            .ok()?
            .then_some(())
    }
}
