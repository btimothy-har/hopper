//! Every route. `references/api.md` describes them.

use crate::answer::{ApiError, Asked, Body, Number, Reason, Which};
use crate::crew::Crew;
use crate::log::Line;
use crate::sign_in::{self, Human, Who};
use crate::{
    App, agents, attachments, blocking, feed, hosts, moving, now, outbox, random, walkthroughs, web,
};
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::Response;
use axum::routing::{MethodRouter, get, patch, post};
use axum::{Json, Router};
use hopper_domain::attachments::MAX_SIZE;
use hopper_domain::tickets::{TicketNumber, TicketState};
use hopper_domain::{AgentId, Refusal, WorksiteKey};
use hopper_host::terminals::Key;
use hopper_protocol::{
    ActOnBlueprint, ActOnTicket, ActOnWorksite, AddWorksite, Agent, AgentTerminal, AgentsResponse,
    AssignResponse, AssignTicket, Blueprint, BlueprintsResponse, ChangeFolder,
    ChannelSummaryResponse, CheckAccount, Conversation, ConversationsResponse, EditChannel,
    EditRoutine, EditSettings, EditTicket, EnginesResponse, EntriesResponse, FileTicket,
    FolderLook, FolderResponse, LabelsResponse, LookAtFolder, MarkRead, OpenChannel, OpenJob,
    Person, Post, PostsResponse, PressKey, RenameWorksite, Routine, RoutinesResponse, Screen,
    SettingsResponse, StartForeman, TerminalKey, Ticket, TicketDetail, TicketsResponse,
    TranscriptResponse, WaitingResponse, Worksite, WorksitesResponse, WritePost,
};
use hopper_store::{StoreError, TicketFilter};
use serde::Deserialize;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const MAX_REQUEST: usize = 256 * 1024;

type Answer<T> = Result<Json<T>, ApiError>;

pub(crate) fn router(app: App) -> Router {
    let api: &[(&str, MethodRouter<App>)] = &[
        ("/health", get(health)),
        ("/me", get(sign_in::me)),
        ("/sign-in-links", post(sign_in::make_link)),
        ("/sign-in-codes", post(sign_in::make_code)),
        ("/sign-in", post(sign_in::use_code)),
        ("/sign-in-by-link", post(sign_in::use_link)),
        ("/sign-out", post(sign_in::sign_out)),
        (
            "/worksites",
            get(worksites).post(add_worksite).patch(rename_worksite),
        ),
        ("/worksites/folder", get(folder).post(change_folder)),
        ("/worksites/folder/look", post(look_at_folder)),
        ("/worksites/act", post(act_on_worksite)),
        ("/exports", post(moving::export)),
        ("/exports/{id}", get(moving::fetch)),
        // Whoever reads the body counts it.
        (
            "/imports",
            post(moving::arrive).layer(DefaultBodyLimit::disable()),
        ),
        ("/imports/{id}", post(moving::take_in)),
        ("/routines", get(routines)),
        ("/routines/{id}", patch(edit_routine).delete(remove_routine)),
        ("/tickets", get(tickets).post(file_ticket)),
        ("/tickets/{number}", get(ticket).patch(edit_ticket)),
        ("/tickets/{number}/act", post(act_on_ticket)),
        ("/tickets/{number}/assign", post(assign_ticket)),
        ("/tickets/{number}/withdraw", post(withdraw_assignment)),
        ("/labels", get(labels)),
        ("/conversations", get(conversations)),
        ("/channels", post(open_channel)),
        ("/channels/{id}", patch(edit_channel)),
        ("/channels/{id}/summary", get(channel_summary)),
        ("/conversations/{id}/posts", get(posts).post(write_post)),
        ("/conversations/{id}/read", post(mark_read)),
        (
            "/attachments",
            post(attachments::send).layer(DefaultBodyLimit::max(MAX_SIZE)),
        ),
        ("/attachments/{id}", get(attachments::read)),
        ("/changes", get(feed::changes)),
        ("/agents", get(agents_in)),
        ("/agents/{id}", get(agent)),
        ("/waiting", get(waiting)),
        ("/settings", get(settings).patch(edit_settings)),
        ("/engines", get(engines)),
        ("/blueprints", get(blueprints)),
        ("/blueprints/{id}", get(blueprint)),
        ("/blueprints/{id}/act", post(act_on_blueprint)),
        (
            "/blueprints/{id}/steps/{step}/checks/{run}/record",
            get(record_of_check),
        ),
        (
            "/blueprints/{id}/steps/{step}/checks/{run}/account",
            get(account_of_check),
        ),
        ("/foremen", post(start_foreman)),
        ("/jobs", post(open_job)),
        ("/agents/{id}/stop", post(stop_agent)),
        ("/agents/{id}/restart", post(restart_agent)),
        ("/agents/{id}/terminal", get(terminal)),
        ("/agents/{id}/close", post(close_agent)),
        ("/agents/{id}/screen", get(screen)),
        ("/agents/{id}/keys", post(press_key)),
        ("/agents/{id}/transcript", get(transcript)),
        ("/agents/{id}/scratchpad", get(scratchpad)),
    ];
    api.iter()
        .chain(&walkthroughs::routes())
        .chain(&outbox::routes::routes())
        .fold(Router::new(), |router, (path, methods)| {
            router.route(&format!("/api/v1{path}"), methods.clone())
        })
        .merge(
            agents::routes()
                .into_iter()
                .fold(Router::new(), |router, (path, methods)| {
                    router.route(path, methods)
                }),
        )
        .fallback(web::serve)
        .method_not_allowed_fallback(|| async { ApiError::wrong_method() })
        .layer(DefaultBodyLimit::max(MAX_REQUEST))
        .layer(from_fn_with_state(app.clone(), around))
        .with_state(app)
}

/// What happens around every request: the host is checked, the answer gets its headers, and the log its line.
async fn around(State(app): State<App>, mut request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let who = Who::default();
    request.extensions_mut().insert(who.clone());

    // Read each time, so that a name that was just added or taken away counts.
    let listed = app.settings.now().hosts;
    let mut response = match hosts::check(request.headers(), &listed) {
        Ok(()) => next.run(request).await,
        Err(refused) => hosts::refusal(request.headers(), refused),
    };

    let headers = response.headers_mut();
    let fixed = [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
    ];
    for (name, value) in fixed {
        headers.insert(name, HeaderValue::from_static(value));
    }
    // The live feed asks for `no-cache` by itself, and nothing the API says may be kept.
    if path.starts_with("/api/")
        || path.starts_with("/agent/")
        || !headers.contains_key(header::CACHE_CONTROL)
    {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }

    // Every session asks this again and again, whether or not there is anything.
    if path == hopper_engine::wire::NEXT && response.status() == StatusCode::OK {
        return response;
    }
    app.log.request(&Line {
        method: method.as_str(),
        path: &path,
        status: response.status().as_u16(),
        started,
        who: who.0.get().map(String::as_str),
        reason: response.extensions().get::<Reason>().map(|r| r.0.as_str()),
    });
    response
}

async fn health(State(app): State<App>) -> Result<StatusCode, ApiError> {
    app.store(|store| store.changes_after(None)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InWorksite {
    worksite: WorksiteKey,
}

async fn worksites(State(app): State<App>, Human(_): Human) -> Answer<WorksitesResponse> {
    app.store(|store| {
        Ok(WorksitesResponse {
            worksites: store.worksites()?,
            inactive: store.inactive_worksites()?,
        })
    })
    .await
    .map(Json)
}

async fn act_on_worksite(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<ActOnWorksite>,
) -> Result<StatusCode, ApiError> {
    crew(app, move |crew| {
        crew.act_on_worksite(&who.caller, &wanted.worksite, wanted.action)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn add_worksite(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<AddWorksite>,
) -> Answer<Worksite> {
    crew(app.clone(), move |crew| {
        crew.placing(&app.settings, || {
            let (mut before, mut refused) = (None, None);
            // The settings are written before the worksite is committed, so that one that is there has its engines.
            let last = || match app.settings.name_engines_of(&wanted.key) {
                Ok(it) => {
                    before = it;
                    Ok(())
                }
                Err(why) => {
                    refused = Some(why);
                    Err(StoreError::Broken("the settings were not written".into()))
                }
            };
            let added = crew
                .store
                .add_worksite_then(&who.caller, &wanted, now(), last);
            if added.is_err()
                && let Some(before) = before
            {
                app.settings.put_back(before).map_err(ApiError::internal)?;
            }
            added.map_err(|why| refused.unwrap_or_else(|| why.into()))
        })
    })
    .await
    .map(Json)
}

async fn rename_worksite(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<RenameWorksite>,
) -> Answer<Worksite> {
    let RenameWorksite { worksite, label } = wanted;
    app.store(move |store| store.rename_worksite(&who.caller, &worksite, &label, now()))
        .await
        .map(Json)
}

async fn folder(
    State(app): State<App>,
    Human(_): Human,
    Asked(asked): Asked<InWorksite>,
) -> Answer<FolderResponse> {
    app.work(move |store| {
        let all = [store.worksites()?, store.inactive_worksites()?];
        if !all.iter().flatten().any(|one| one.key == asked.worksite) {
            return Err(ApiError::not_found("there is no such worksite"));
        }
        let is_there = Path::new(asked.worksite.as_str()).is_dir();
        Ok(Json(FolderResponse { is_there }))
    })
    .await
}

async fn look_at_folder(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<LookAtFolder>,
) -> Answer<FolderLook> {
    crew(app.clone(), move |crew| {
        let asked = (&wanted.worksite, &wanted.folder);
        crew.look_at_folder(&who.caller, asked, &app.settings)
    })
    .await
    .map(Json)
}

async fn change_folder(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<ChangeFolder>,
) -> Answer<Worksite> {
    crew(app.clone(), move |crew| {
        crew.change_folder(&who.caller, &wanted, &app.settings)
    })
    .await
    .map(Json)
}

async fn routines(
    State(app): State<App>,
    Human(who): Human,
    Asked(asked): Asked<InWorksite>,
) -> Answer<RoutinesResponse> {
    app.store(move |store| store.routines(&who.caller, &asked.worksite))
        .await
        .map(Json)
}

async fn edit_routine(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
    Body(wanted): Body<EditRoutine>,
) -> Answer<Routine> {
    let machine = Arc::clone(&app.crew.machine);
    app.store(move |store| store.switch_routine(&who.caller, id, wanted.on, machine.zones(), now()))
        .await
        .map(Json)
}

async fn remove_routine(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
) -> Result<StatusCode, ApiError> {
    app.store(move |store| store.remove_routine(&who.caller, id, now()))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichTickets {
    worksite: Option<WorksiteKey>,
    state: Option<String>,
    label: Option<String>,
    limit: Option<usize>,
}

async fn tickets(
    State(app): State<App>,
    Human(who): Human,
    Asked(asked): Asked<WhichTickets>,
) -> Answer<TicketsResponse> {
    let states = match asked.state.as_deref() {
        None | Some("") => Vec::new(),
        Some(states) => states
            .split(',')
            .map(TicketState::parse)
            .collect::<Option<_>>()
            .ok_or_else(|| {
                let known: Vec<&str> = TicketState::ALL.iter().map(|s| s.as_str()).collect();
                ApiError::invalid(format!("a state is one of {}", known.join(", ")))
            })?,
    };
    let filter = TicketFilter {
        worksite: asked.worksite,
        states,
        label: asked.label,
        limit: asked.limit,
    };
    app.store(move |store| store.tickets(&who.caller, &filter))
        .await
        .map(Json)
}

async fn file_ticket(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<FileTicket>,
) -> Answer<Ticket> {
    app.store(move |store| store.file_ticket(&who.caller, &wanted, random(), now()))
        .await
        .map(Json)
}

async fn ticket(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<TicketNumber>,
    Asked(asked): Asked<InWorksite>,
) -> Answer<TicketDetail> {
    app.store(move |store| store.ticket(&who.caller, &asked.worksite, number))
        .await
        .map(Json)
}

async fn edit_ticket(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<TicketNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<EditTicket>,
) -> Answer<TicketDetail> {
    app.store(move |store| {
        store.edit_ticket(
            &who.caller,
            &asked.worksite,
            number,
            &wanted,
            random(),
            now(),
        )
    })
    .await
    .map(Json)
}

async fn act_on_ticket(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<TicketNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<ActOnTicket>,
) -> Answer<Ticket> {
    app.store(move |store| {
        store.act_on_ticket(&who.caller, &asked.worksite, number, &wanted, now())
    })
    .await
    .map(Json)
}

async fn assign_ticket(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<TicketNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<AssignTicket>,
) -> Answer<AssignResponse> {
    let crew = std::sync::Arc::clone(&app.crew);
    app.work(move |store| {
        let hand_in = crew.hand_in(&asked.worksite)?;
        let worksite = &asked.worksite;
        Ok(store.assign_ticket(&who.caller, worksite, number, &wanted, hand_in, now())?)
    })
    .await
    .map(|assigned| Json(assigned.response))
}

async fn withdraw_assignment(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<TicketNumber>,
    Asked(asked): Asked<InWorksite>,
) -> Answer<Ticket> {
    app.store(move |store| store.withdraw_assignment(&who.caller, &asked.worksite, number, now()))
        .await
        .map(Json)
}

async fn labels(
    State(app): State<App>,
    Human(who): Human,
    Asked(asked): Asked<InWorksite>,
) -> Answer<LabelsResponse> {
    let labels = app
        .store(move |store| store.labels(&who.caller, &asked.worksite))
        .await?;
    Ok(Json(LabelsResponse { labels }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichConversations {
    worksite: Option<WorksiteKey>,
    #[serde(default)]
    archived: bool,
}

async fn conversations(
    State(app): State<App>,
    Human(who): Human,
    Asked(asked): Asked<WhichConversations>,
) -> Answer<ConversationsResponse> {
    let conversations = app
        .store(move |store| {
            store.conversations(&who.caller, asked.worksite.as_ref(), asked.archived)
        })
        .await?;
    Ok(Json(ConversationsResponse { conversations }))
}

async fn open_channel(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<OpenChannel>,
) -> Answer<Conversation> {
    app.store(move |store| store.open_channel(&who.caller, &wanted, now()))
        .await
        .map(Json)
}

async fn edit_channel(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
    Body(wanted): Body<EditChannel>,
) -> Answer<Conversation> {
    app.store(move |store| store.edit_channel(&who.caller, id, &wanted, now()))
        .await
        .map(Json)
}

async fn channel_summary(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
) -> Answer<ChannelSummaryResponse> {
    app.store(move |store| store.channel_summary(&who.caller, id))
        .await
        .map(Json)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichPosts {
    before: Option<i64>,
    limit: Option<usize>,
}

async fn posts(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
    Asked(asked): Asked<WhichPosts>,
) -> Answer<PostsResponse> {
    app.store(move |store| store.posts(&who.caller, id, asked.before, asked.limit))
        .await
        .map(Json)
}

async fn write_post(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
    Body(wanted): Body<WritePost>,
) -> Answer<Post> {
    app.store(move |store| store.write_post(&who.caller, id, &wanted, now()))
        .await
        .map(Json)
}

async fn mark_read(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
    Body(wanted): Body<MarkRead>,
) -> Result<StatusCode, ApiError> {
    app.store(move |store| store.mark_read(&who.caller, id, wanted.through, now()))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Runs work on the crew, which waits for the machine.
async fn crew<T: Send + 'static>(
    app: App,
    work: impl FnOnce(&Arc<Crew>) -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    blocking(move || work(&app.crew)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichAgents {
    worksite: Option<WorksiteKey>,
    #[serde(default)]
    closed: bool,
}

async fn agents_in(
    State(app): State<App>,
    Human(_): Human,
    Asked(asked): Asked<WhichAgents>,
) -> Answer<AgentsResponse> {
    let agents = crew(app, move |crew| {
        crew.agents(asked.worksite.as_ref(), asked.closed)
    })
    .await?;
    Ok(Json(AgentsResponse { agents }))
}

async fn settings(State(app): State<App>, Human(_): Human) -> Answer<SettingsResponse> {
    blocking(move || Ok(app.settings.show())).await.map(Json)
}

async fn edit_settings(
    State(app): State<App>,
    Human(_): Human,
    Body(edit): Body<EditSettings>,
) -> Answer<SettingsResponse> {
    blocking(move || app.settings.edit(edit)).await.map(Json)
}

/// Starts each engine's program to ask for its version, so this may take a while.
async fn engines(State(app): State<App>, Human(_): Human) -> Answer<EnginesResponse> {
    let engines = crew(app, |crew| Ok(crew.engines())).await?;
    Ok(Json(EnginesResponse { engines }))
}

async fn waiting(State(app): State<App>, Human(_): Human) -> Answer<WaitingResponse> {
    crew(app, |crew| crew.waiting()).await.map(Json)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichBlueprints {
    worksite: Option<WorksiteKey>,
    agent: Option<AgentId>,
    #[serde(default)]
    over: bool,
}

async fn blueprints(
    State(app): State<App>,
    Human(_): Human,
    Asked(asked): Asked<WhichBlueprints>,
) -> Answer<BlueprintsResponse> {
    let blueprints = app
        .store(move |store| {
            store.blueprints(asked.worksite.as_ref(), asked.agent.as_ref(), asked.over)
        })
        .await?;
    Ok(Json(BlueprintsResponse { blueprints }))
}

async fn blueprint(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
) -> Answer<Blueprint> {
    app.store(move |store| store.blueprint(&who.caller, id))
        .await
        .map(Json)
}

async fn record_of_check(
    State(app): State<App>,
    Human(who): Human,
    Number(which): Number<(i64, usize, usize)>,
    Asked(asked): Asked<FromWhere>,
) -> Answer<TranscriptResponse> {
    crew(app, move |crew| {
        crew.record_of_check(&who.caller, which, asked.from.as_deref())
    })
    .await
    .map(Json)
}

async fn account_of_check(
    State(app): State<App>,
    Human(who): Human,
    Number(which): Number<(i64, usize, usize)>,
) -> Answer<CheckAccount> {
    crew(app, move |crew| crew.account_of_check(&who.caller, which))
        .await
        .map(Json)
}

async fn act_on_blueprint(
    State(app): State<App>,
    Human(who): Human,
    Number(id): Number<i64>,
    Body(wanted): Body<ActOnBlueprint>,
) -> Answer<Blueprint> {
    crew(app, move |crew| {
        crew.act_on_blueprint(&who.caller, id, &wanted)
    })
    .await
    .map(Json)
}

async fn agent(State(app): State<App>, Human(_): Human, Which(id): Which) -> Answer<Agent> {
    crew(app, move |crew| crew.agent(&id)).await.map(Json)
}

async fn start_foreman(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<StartForeman>,
) -> Answer<Agent> {
    crew(app, move |crew| {
        crew.open_floor(&who.caller, &wanted.worksite)
    })
    .await
    .map(Json)
}

async fn open_job(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<OpenJob>,
) -> Answer<Agent> {
    crew(app, move |crew| crew.open_job(&who.caller, &wanted))
        .await
        .map(Json)
}

async fn stop_agent(State(app): State<App>, Human(who): Human, Which(id): Which) -> Answer<Agent> {
    crew(app, move |crew| crew.stop(&who.caller, &id))
        .await
        .map(Json)
}

async fn restart_agent(
    State(app): State<App>,
    Human(who): Human,
    Which(id): Which,
) -> Answer<Agent> {
    crew(app, move |crew| crew.restart(&who.caller, &id))
        .await
        .map(Json)
}

async fn close_agent(State(app): State<App>, Human(who): Human, Which(id): Which) -> Answer<Agent> {
    crew(app, move |crew| crew.close(&who.caller, &id))
        .await
        .map(Json)
}

async fn terminal(
    State(app): State<App>,
    Human(_): Human,
    Which(id): Which,
) -> Answer<AgentTerminal> {
    crew(app, move |crew| crew.terminal(&id)).await.map(Json)
}

async fn screen(State(app): State<App>, Human(_): Human, Which(id): Which) -> Answer<Screen> {
    let text = crew(app, move |crew| crew.screen(&id)).await?;
    Ok(Json(Screen { text }))
}

async fn press_key(
    State(app): State<App>,
    Human(_): Human,
    Which(id): Which,
    Body(wanted): Body<PressKey>,
) -> Result<StatusCode, ApiError> {
    let key = match wanted.key {
        TerminalKey::Enter => Key::Enter,
        TerminalKey::Escape => Key::Escape,
        TerminalKey::Up => Key::Up,
        TerminalKey::Down => Key::Down,
        TerminalKey::Left => Key::Left,
        TerminalKey::Right => Key::Right,
    };
    crew(app, move |crew| crew.press(&id, key)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FromWhere {
    from: Option<String>,
}

async fn transcript(
    State(app): State<App>,
    Human(_): Human,
    Which(id): Which,
    Asked(asked): Asked<FromWhere>,
) -> Answer<TranscriptResponse> {
    crew(app, move |crew| crew.transcript(&id, asked.from.as_deref()))
        .await
        .map(Json)
}

async fn scratchpad(
    State(app): State<App>,
    Human(who): Human,
    Which(id): Which,
) -> Answer<EntriesResponse> {
    app.store(move |store| match store.agent(&id)?.person {
        Person::Foreman { floor_id, .. } => store.all_entries(&who.caller, &floor_id),
        _ => Err(Refusal::conflict("only a Foreman has a scratchpad").into()),
    })
    .await
    .map(Json)
}
