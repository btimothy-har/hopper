//! A worksite's file on its way out of this machine or into it. Decision 129 has the reasons.
//!
//! What waits here is in a folder of its own, is made or sent by the person, and goes after an hour.

use crate::answer::{ApiError, Body};
use crate::attachments::{Attachments, named};
use crate::clock::now;
use crate::folders::make_folder;
use crate::settings::{Along, SettingsFile};
use crate::sign_in::Human;
use crate::{App, blocking, random};
use axum::Json;
use axum::body::{Body as Stream, Bytes};
use axum::extract::{Path as InPath, Request, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, stream};
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{Export, ExportWorksite, Import, TakeIn, Worksite};
use hopper_store::{MAX_MOVED, Store, StoreError, Unpacked};
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, BufWriter, ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc;

const HOPPER: &str = env!("CARGO_PKG_VERSION");
const WAITS: Duration = Duration::from_secs(60 * 60);
const CHUNK: usize = 256 * 1024;

/// A folder that goes with whatever is in it.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Temporary {
    fn file(&self) -> PathBuf {
        self.0.join("worksite.hopper")
    }

    /// Where what is in the file is unpacked.
    fn inside(&self) -> PathBuf {
        self.0.join("inside")
    }

    /// Reads the file, and holds everything in it against what an import takes.
    fn read(&self) -> Result<(Unpacked, Along), ApiError> {
        let file = File::open(self.file())
            .map_err(|e| ApiError::internal(format!("read a worksite's file: {e}")))?;
        make_folder(&self.inside()).map_err(ApiError::internal)?;
        let unpacked = Store::unpack(BufReader::new(file), &self.inside(), now())?;
        let along: Along = serde_json::from_value(unpacked.head.settings.clone()).map_err(|_| {
            ApiError::invalid(
                "this Hopper cannot read the settings in this file: upgrade it to the version of the other machine",
            )
        })?;
        if let Some(what) = along.wrong() {
            return Err(ApiError::invalid(format!(
                "{what} cannot be used as it is set for this worksite: put that right in the settings of the Hopper \
                 that has this worksite, and then export it again"
            )));
        }
        Ok((unpacked, along))
    }

    fn create(&self) -> Result<File, ApiError> {
        let path = self.file();
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| ApiError::internal(format!("make {}: {e}", path.display())))
    }
}

struct Ready {
    id: String,
    /// What the browser saves it as.
    name: String,
    size: u64,
    folder: Temporary,
}

struct Arrived {
    id: String,
    along: Along,
    // Before its folder, so that the store is closed when that goes.
    unpacked: Unpacked,
    _folder: Temporary,
}

/// The one file that waits to be fetched and the one that waits to be taken in. A newer one takes its place.
pub(crate) struct Moving {
    folder: PathBuf,
    ready: Mutex<Option<Arc<Ready>>>,
    arrived: Mutex<Option<Arrived>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn gone() -> ApiError {
    ApiError::not_found("that file is not here any more: choose it again")
}

impl Moving {
    /// Takes away what the last server left.
    pub fn new(folder: PathBuf) -> Result<Self, String> {
        match fs::remove_dir_all(&folder) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(format!("empty {}: {e}", folder.display()));
            }
            _ => {}
        }
        Ok(Self {
            folder,
            ready: Mutex::default(),
            arrived: Mutex::default(),
        })
    }

    fn temporary(&self) -> Result<(String, Temporary), ApiError> {
        let id = format!("{:016x}", random());
        let path = self.folder.join(&id);
        make_folder(&path).map_err(ApiError::internal)?;
        Ok((id, Temporary(path)))
    }

    fn forget(&self, id: &str) {
        let mut ready = lock(&self.ready);
        if ready.as_ref().is_some_and(|it| it.id == id) {
            *ready = None;
        }
        let mut arrived = lock(&self.arrived);
        if arrived.as_ref().is_some_and(|it| it.id == id) {
            *arrived = None;
        }
    }

    fn write_out(
        &self,
        store: &Store,
        (settings, attachments): (&SettingsFile, &Attachments),
        caller: &Caller,
        worksite: &WorksiteKey,
    ) -> Result<Export, ApiError> {
        let label = store
            .worksites()?
            .into_iter()
            .find(|it| it.key == *worksite);
        let label = label
            .ok_or_else(|| ApiError::not_found("there is no such worksite"))?
            .label;
        let (id, folder) = self.temporary()?;
        let along = serde_json::to_value(settings.of(worksite))
            .map_err(|e| ApiError::internal(format!("write the settings: {e}")))?;
        let bytes = |file: &_| attachments.bytes(file);
        let out = BufWriter::new(folder.create()?);
        store.export(caller, worksite, (HOPPER, along), bytes, out, now())?;
        // What no import would take is said here, where nothing is lost yet, and such a file is never given out.
        let (unpacked, _) = folder.read()?;
        let open_jobs = unpacked.contents.open_jobs.clone();
        drop(unpacked);
        fs::remove_dir_all(folder.inside())
            .map_err(|e| ApiError::internal(format!("clear up after a worksite's file: {e}")))?;
        let size = fs::metadata(folder.file())
            .map_err(|e| ApiError::internal(format!("look at a worksite's file: {e}")))?
            .len();
        let export = Export {
            id: id.clone(),
            size,
            open_jobs,
        };
        *lock(&self.ready) = Some(Arc::new(Ready {
            id,
            name: format!("{label}.hopper"),
            size,
            folder,
        }));
        Ok(export)
    }

    /// Reads the file that arrived in `folder`, and keeps what is in it until the person says yes.
    fn look_into(&self, id: String, folder: Temporary) -> Result<Import, ApiError> {
        let (unpacked, along) = folder.read()?;
        // All of it is in the other folder now.
        fs::remove_file(folder.file())
            .map_err(|e| ApiError::internal(format!("clear up a worksite's file: {e}")))?;
        let head = &unpacked.head;
        let contents = &unpacked.contents;
        let shown = hopper_domain::printable_line;
        let import = Import {
            id: id.clone(),
            name: shown(&head.name),
            folder: shown(&head.folder),
            made_at: head.made_at,
            channels: contents.channels,
            tickets: contents.tickets,
            posts: contents.posts,
            notes: contents.notes,
            routines: contents.routines,
            open_jobs: contents.open_jobs.clone(),
            setup: along.setup.clone(),
            had_copies_folder: along.had_copies_folder,
        };
        *lock(&self.arrived) = Some(Arrived {
            id,
            along,
            unpacked,
            _folder: folder,
        });
        Ok(import)
    }

    /// The files first, then the rows in one transaction, and the settings right before its commit. Whatever fails, the
    /// rest is taken back.
    fn take_in(
        &self,
        store: &Store,
        (settings, attachments): (&SettingsFile, &Attachments),
        caller: &Caller,
        id: &str,
        wanted: &TakeIn,
    ) -> Result<Worksite, ApiError> {
        let mut waiting = lock(&self.arrived);
        let arrived = waiting.as_ref().filter(|it| it.id == id).ok_or_else(gone)?;
        // Before a file is written: those of a worksite that is here have the same names.
        store.check_can_take_in(&arrived.unpacked, &wanted.folder)?;
        let mut put = Vec::new();
        let mut before = None;
        let mut refused = None;
        let taken = attachments
            .put(&arrived.unpacked.files()?, &mut put)
            .map_err(ApiError::internal)
            .and_then(|()| {
                let last = || {
                    let mut along = arrived.along.clone();
                    along.engines = settings.engines_for_new(&along.engines);
                    match settings.put(&wanted.folder, along, wanted.with_setup) {
                        Ok(it) => {
                            before = Some(it);
                            Ok(())
                        }
                        Err(why) => {
                            refused = Some(why);
                            Err(StoreError::Broken("the settings were not written".into()))
                        }
                    }
                };
                store
                    .take_in(caller, &arrived.unpacked, &wanted.folder, last, now())
                    .map_err(ApiError::from)
            });
        match taken {
            Ok(worksite) => {
                *waiting = None;
                Ok(worksite)
            }
            Err(why) => {
                for path in put {
                    let _ = fs::remove_file(path);
                }
                if let Some(before) = before {
                    settings.put_back(before).map_err(ApiError::internal)?;
                }
                Err(refused.unwrap_or(why))
            }
        }
    }
}

/// Whatever waits under this id goes after an hour.
fn forget_later(moving: &Arc<Moving>, id: &str) {
    let (moving, id) = (Arc::downgrade(moving), id.to_owned());
    tokio::spawn(async move {
        tokio::time::sleep(WAITS).await;
        if let Some(moving) = moving.upgrade() {
            let _ = tokio::task::spawn_blocking(move || moving.forget(&id)).await;
        }
    });
}

pub(crate) async fn export(
    State(app): State<App>,
    Human(who): Human,
    Body(wanted): Body<ExportWorksite>,
) -> Result<Json<Export>, ApiError> {
    let (moving, settings) = (Arc::clone(&app.moving), Arc::clone(&app.settings));
    let attachments = Arc::clone(&app.attachments);
    let export = app
        .work(move |store| {
            moving.write_out(
                store,
                (&settings, &attachments),
                &who.caller,
                &wanted.worksite,
            )
        })
        .await?;
    forget_later(&app.moving, &export.id);
    Ok(Json(export))
}

pub(crate) async fn fetch(
    State(app): State<App>,
    Human(_): Human,
    InPath(id): InPath<String>,
) -> Result<Response, ApiError> {
    let ready = lock(&app.moving.ready).clone();
    let ready = ready.filter(|it| it.id == id).ok_or_else(|| {
        ApiError::not_found("that file is not here any more: export the worksite again")
    })?;
    let file = File::open(ready.folder.file())
        .map_err(|e| ApiError::internal(format!("read a worksite's file: {e}")))?;
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/octet-stream"),
        ),
        (header::CONTENT_LENGTH, HeaderValue::from(ready.size)),
        (
            header::CONTENT_DISPOSITION,
            named("attachment", &ready.name)?,
        ),
    ];
    // It holds the file until it has gone out, also when that takes longer than an hour.
    let chunks = stream::try_unfold((file, ready), |(mut file, ready)| async move {
        tokio::task::spawn_blocking(move || {
            let mut chunk = Vec::with_capacity(CHUNK);
            let read = (&mut file).take(CHUNK as u64).read_to_end(&mut chunk)?;
            Ok::<_, std::io::Error>((read > 0).then(|| (Bytes::from(chunk), (file, ready))))
        })
        .await
        .map_err(std::io::Error::other)?
    });
    Ok((headers, Stream::from_stream(chunks)).into_response())
}

/// Who is asking comes first, so that nothing is read from a stranger. The file goes to the disk as it comes.
pub(crate) async fn arrive(
    State(app): State<App>,
    Human(_): Human,
    request: Request,
) -> Result<Json<Import>, ApiError> {
    let length = request.headers().get(header::CONTENT_LENGTH);
    let length = length.and_then(|it| it.to_str().ok()?.parse::<u64>().ok());
    if length.is_some_and(|length| length > MAX_MOVED) {
        return Err(too_large());
    }
    let moving = Arc::clone(&app.moving);
    let (id, folder, file) = blocking(move || {
        let (id, folder) = moving.temporary()?;
        let file = folder.create()?;
        Ok((id, folder, file))
    })
    .await?;
    receive(request, file, MAX_MOVED).await?;
    let moving = Arc::clone(&app.moving);
    let import = blocking(move || moving.look_into(id, folder)).await?;
    forget_later(&app.moving, &import.id);
    Ok(Json(import))
}

fn too_large() -> ApiError {
    ApiError::too_large(
        "that file is larger than one that Hopper writes: choose the file that Export gave you",
    )
}

async fn receive(request: Request, file: File, most: u64) -> Result<(), ApiError> {
    let (send, mut chunks) = mpsc::channel::<Bytes>(16);
    let writing = tokio::task::spawn_blocking(move || {
        let mut file = file;
        while let Some(chunk) = chunks.blocking_recv() {
            file.write_all(&chunk)?;
        }
        Ok::<_, std::io::Error>(())
    });
    let mut body = request.into_body().into_data_stream();
    let mut all = 0;
    let mut received = Ok(());
    while let Some(chunk) = body.next().await {
        let Ok(chunk) = chunk else {
            received = Err(ApiError::invalid(
                "the file did not arrive whole: send it again",
            ));
            break;
        };
        all += chunk.len() as u64;
        if all > most {
            received = Err(too_large());
            break;
        }
        // Whoever writes has stopped, and says below why.
        if send.send(chunk).await.is_err() {
            break;
        }
    }
    drop(send);
    let written = writing
        .await
        .map_err(|_| ApiError::internal("a request panicked"))?;
    written.map_err(|e| {
        let told = format!("the file could not be kept on the machine that Hopper runs on: {e}");
        ApiError::unavailable(told)
    })?;
    received
}

pub(crate) async fn take_in(
    State(app): State<App>,
    Human(who): Human,
    InPath(id): InPath<String>,
    Body(wanted): Body<TakeIn>,
) -> Result<Json<Worksite>, ApiError> {
    let (moving, settings) = (Arc::clone(&app.moving), Arc::clone(&app.settings));
    let (attachments, crew) = (Arc::clone(&app.attachments), Arc::clone(&app.crew));
    app.work(move |store| {
        crew.machine
            .repository(&wanted.folder)
            .map_err(Refusal::invalid)?;
        crew.placing(&settings, || {
            moving.take_in(store, (&settings, &attachments), &who.caller, &id, &wanted)
        })
    })
    .await
    .map(Json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_host::PrivateFolder;

    #[tokio::test]
    async fn a_file_that_does_not_say_how_large_it_is_stops_at_the_ceiling() {
        let folder = PrivateFolder::new().expect("a folder");
        for (most, is_kept) in [(30, true), (29, false)] {
            let path = folder.path().join(most.to_string());
            let chunks = [[b'a'; 10]; 3].map(|chunk| Ok::<_, std::io::Error>(chunk.to_vec()));
            let request = Request::new(Stream::from_stream(stream::iter(chunks)));
            let file = File::create(&path).expect("a file");
            let received = receive(request, file, most).await;
            assert_eq!(received.is_ok(), is_kept, "{received:?}");
            assert!(fs::metadata(&path).expect("there").len() <= most);
        }
    }

    #[test]
    fn what_waits_goes_after_its_hour_and_when_the_server_starts() {
        let folder = PrivateFolder::new().expect("a folder");
        let moving = Moving::new(folder.path().join("moving")).expect("starts");
        let (id, waits) = moving.temporary().expect("a folder");
        let path = waits.0.clone();
        *lock(&moving.ready) = Some(Arc::new(Ready {
            id: id.clone(),
            name: "a.hopper".into(),
            size: 1,
            folder: waits,
        }));
        moving.forget("another");
        assert!(path.exists());
        moving.forget(&id);
        assert!(!path.exists());

        let (_, left) = moving.temporary().expect("a folder");
        let path = left.0.clone();
        std::mem::forget(left);
        Moving::new(folder.path().join("moving")).expect("starts again");
        assert!(!path.exists());
    }
}
