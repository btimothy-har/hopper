//! The server: the API, sign-in, the live feed and the web app, on one local address.
//!
//! Nothing is decided here. A handler works out who is asking, hands the request to the store and answers with what it
//! says.

mod agents;
mod answer;
mod attachments;
mod backups;
mod channel_summaries;
mod checks;
mod clock;
mod crew;
mod engines;
mod feed;
mod folders;
mod history;
mod hosts;
mod leftovers;
mod log;
mod machine;
mod moving;
mod outbox;
mod records;
mod routes;
mod settings;
mod sign_in;
mod summaries;
mod waits;
mod walkthroughs;
mod web;

pub use backups::{Kept, kept};
pub use clock::now;
pub use engines::{Engines, MakeEngine};
pub use folders::{Folders, Running};
pub use hosts::name_to_allow;
pub use settings::Settings;

use answer::ApiError;
use hopper_domain::TokenId;
use hopper_store::{NewToken, Store, StoreError};
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::watch;

/// How long requests may take to finish once the server has been told to stop.
const GRACE: Duration = Duration::from_secs(5);

/// The first argument that makes the binary hold an engine in its terminal, instead of doing anything else.
pub const HOLD: &str = "hold-engine";
/// The subcommand that git's hooks call in a session, with the words for [`hopper_host::git::record`].
pub const RECORD: &str = "record-git";

/// What every handler can reach.
#[derive(Clone)]
struct App {
    store: Arc<Store>,
    log: Arc<log::Log>,
    crew: Arc<crew::Crew>,
    settings: Arc<settings::SettingsFile>,
    calls: Arc<agents::Calls>,
    attachments: Arc<attachments::Attachments>,
    moving: Arc<moving::Moving>,
    /// Goes up with every change in the store. A feed that sees it move reads the store again.
    changed: watch::Sender<u64>,
    /// Goes up when a sign-in was ended, so that its feeds end too.
    signed_out: watch::Sender<u64>,
    stopping: watch::Receiver<bool>,
}

impl App {
    /// Runs work on the store away from the threads that serve requests, since a write waits for the disk.
    async fn store<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, ApiError> {
        self.work(move |store| work(store).map_err(ApiError::from))
            .await
    }

    /// The same for work that also needs the disk.
    async fn work<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let store = Arc::clone(&self.store);
        blocking(move || work(&store)).await
    }
}

/// Runs work that waits for the disk or the machine away from the threads that serve requests.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ApiError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ApiError::internal("a request panicked"))?
}

/// 32 random bytes in hex.
fn secret() -> String {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).expect("the operating system has random bits");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn random() -> u64 {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).expect("the operating system has random bits");
    u64::from_ne_bytes(bytes)
}

/// Serves until `stop` is done. Says on standard output where it can be reached.
pub async fn serve(
    folders: &Folders,
    settings: &Settings,
    engines: Engines,
    stop: impl Future<Output = ()>,
) -> Result<(), String> {
    let running = folders.lock()?;
    let file = Arc::new(settings::SettingsFile::new(
        folders.settings_file(),
        settings.clone(),
        engines.names().map(str::to_owned).collect(),
    ));
    let database = folders.database();
    let is_new = !database.exists();
    let key = folders.key()?;
    let store = Store::open(&database).map_err(|e| e.to_string())?;
    let token = NewToken {
        id: TokenId::mint(random()),
        secret: &key,
    };
    store
        .set_key(&token, now())
        .map_err(|e| format!("keep the key: {e}"))?;
    // Before anything can start an agent. Cut off in between, the next start does it again.
    let owed = store.has_unwritten_engines().map_err(|e| e.to_string())?;
    if owed {
        // The inactive ones too, since they can be made active again.
        let mut all = store.worksites().map_err(|e| e.to_string())?;
        all.extend(store.inactive_worksites().map_err(|e| e.to_string())?);
        let all: Vec<_> = all.into_iter().map(|worksite| worksite.key).collect();
        file.name_engines(engines.earlier(), &all)?;
        store.engines_are_written().map_err(|e| e.to_string())?;
    } else {
        file.name_engines(engines.first(), &[])?;
    }

    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, settings.port));
    let listener = TcpListener::bind(address).await.map_err(|e| {
        format!(
            "listen on {address}: {e}. Another program may use that port: set another one in {}",
            folders.settings_file().display()
        )
    })?;
    let address = listener
        .local_addr()
        .map_err(|e| format!("read the address: {e}"))?;
    running.announce(address)?;

    let log = Arc::new(log::Log::open(folders.logs(), {
        let settings = Arc::clone(&file);
        move || settings.now().log_days
    }));
    let how = if is_new { "a new store" } else { "the store" };
    println!("hopper: serving {how} in {}", folders.state().display());
    println!("hopper: listening on http://{address}");
    log.start(address, is_new);

    let changed = watch::Sender::new(0);
    let signed_out = watch::Sender::new(0);
    let (stopping, stopped) = watch::channel(false);
    let store = Arc::new(store);
    store.on_change({
        let changed = changed.clone();
        move || changed.send_modify(|n| *n += 1)
    });
    let machine = {
        let stopped = stopped.clone();
        machine::RealMachine::new(folders, Arc::clone(&file), engines, stopped)?
    };
    let crew = crew::Crew::new(
        Arc::clone(&store),
        Arc::new(machine),
        format!("http://{address}"),
        records::Records::new(folders.records()),
    )
    .map_err(|e| format!("take up what the last server left: {e}"))?;
    let sending = outbox::sending::Sending::new(
        &store,
        Arc::clone(&crew.machine),
        Arc::clone(&log),
        stopped.clone(),
        Arc::new(now),
    )
    .map_err(|e| format!("take up the texts that the last server was sending: {e}"))?;
    // Otherwise they stay until the next change, and count for nobody until then.
    if let Err(why) = crew.tidy_settings(&file) {
        eprintln!(
            "hopper: old settings of a worksite stay for now: {}",
            why.told().0
        );
    }
    let following = std::thread::spawn({
        let (crew, stopped) = (Arc::clone(&crew), stopped.clone());
        move || crew.follow(&stopped)
    });
    let [clearing, folding, summing] = std::array::from_fn(|_| Arc::downgrade(&crew));
    let [to_fold, to_sum, to_send] = [(); 3].map(|()| changed.subscribe());
    let attachments = Arc::new(attachments::Attachments::new(folders.attachments()));
    let records = Arc::clone(&crew.records);
    let app = App {
        crew,
        attachments: Arc::clone(&attachments),
        moving: Arc::new(moving::Moving::new(folders.moving())?),
        settings: Arc::clone(&file),
        calls: Arc::default(),
        store: Arc::clone(&store),
        log: Arc::clone(&log),
        changed,
        signed_out,
        stopping: stopped.clone(),
    };
    let upkeep = tokio::spawn(backups::keep_up(
        Arc::clone(&store),
        folders.backups(),
        (attachments, records),
        Arc::clone(&file),
        Arc::clone(&log),
        stopped.clone(),
    ));

    leftovers::keep_clearing(clearing, file, Arc::clone(&log), stopped.clone());
    summaries::keep_folding(folding, Arc::clone(&log), to_fold, stopped.clone());
    channel_summaries::keep_summing(summing, Arc::clone(&log), to_sum, stopped.clone());
    outbox::sending::keep_sending(sending, to_send, stopped.clone());

    let mut told = stopped;
    let serving = axum::serve(listener, routes::router(app)).with_graceful_shutdown(async move {
        let _ = told.wait_for(|stop| *stop).await;
    });
    let mut serving = tokio::spawn(async move { serving.await });
    let result = tokio::select! {
        result = &mut serving => result,
        () = stop => {
            stopping.send_replace(true);
            match tokio::time::timeout(GRACE, &mut serving).await {
                Ok(result) => result,
                // A client that never finishes its request does not keep the server from stopping.
                Err(_) => Ok(Ok(())),
            }
        }
    };
    stopping.send_replace(true);
    let _ = upkeep.await;
    let _ = tokio::task::spawn_blocking(move || following.join()).await;
    log.stop();
    drop(running);
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("serve: {e}")),
        Err(e) => Err(format!("serve: {e}")),
    }
}
