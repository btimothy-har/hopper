//! Putting Hopper on a machine, bringing it up to date, and taking it off again.
//!
//! The program that is being installed does the work, also when an older one is there: only the new one knows what the
//! new store looks like. Until its server answers, everything it replaced can be put back.

use crate::backup::{self, Taken};
use crate::{client, restart_due};
use hopper_domain::last_words;
use hopper_host::run::SystemRunner;
use hopper_host::service::{Mark, Program, Service};
use hopper_host::shell;
use hopper_host::terminals::{
    Session, State, TerminalError, Terminals, Window, can_start_core, core_socket,
};
use hopper_server::{Engines, Folders, HOLD, Running, Settings};
use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

const NAME: &str = "hopper";
/// How long the server may take to stop.
const STOPPING: Duration = Duration::from_secs(30);
/// How long it may take to answer once it was started. Its store is up to date by then.
const STARTING: Duration = Duration::from_secs(15);
/// What a server that the system starts would not know otherwise, and needs to find the same files, the same terminals
/// and git.
const PASSED_ON: [&str; 9] = [
    "HOPPER_HOME",
    "HOME",
    "PATH",
    "SHELL",
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
    "XDG_RUNTIME_DIR",
    "HC_SOCKET",
    "HC_SESSION",
];

/// Brings the store at a path up to this version.
pub type UpgradeStore = fn(&Path) -> Result<(), String>;

pub fn upgrade_store(path: &Path) -> Result<(), String> {
    hopper_store::Store::open(path)
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Fetches the newest release, which then installs itself. A person's first install runs the same script.
pub fn upgrade() -> Result<(), String> {
    let done = Command::new("/bin/sh")
        .args(["-c", include_str!("../../../scripts/install.sh"), "sh"])
        .arg(env!("CARGO_PKG_VERSION"))
        .status()
        .map_err(|e| format!("run the installer: {e}"))?;
    if done.success() {
        Ok(())
    } else {
        Err("nothing was upgraded".to_owned())
    }
}

/// Where everything of one Hopper is.
pub(crate) struct Place {
    pub(crate) folders: Folders,
    program: PathBuf,
    service: Service,
    /// Everything is in `HOPPER_HOME`.
    is_apart: bool,
}

impl Place {
    pub(crate) fn find() -> Result<Self, String> {
        let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        let folders = Folders::from_env()?;
        if let Some(home) = var("HOPPER_HOME").map(PathBuf::from) {
            // Its own name, so that it lives beside the usual one.
            let name = format!(
                "{NAME}-{:016x}",
                fingerprint(home.as_os_str().as_encoded_bytes())
            );
            return Ok(Self {
                folders,
                program: home.join("bin").join(NAME),
                service: Service::in_folder(&name, &home.join("service")),
                is_apart: true,
            });
        }
        let home = PathBuf::from(var("HOME").ok_or("set HOME")?);
        Ok(Self {
            folders,
            program: home.join(".local/bin").join(NAME),
            service: Service::of_user(NAME, &home),
            is_apart: false,
        })
    }

    fn beside_program(&self, name: &str) -> PathBuf {
        self.program.with_file_name(name)
    }

    fn log(&self) -> PathBuf {
        self.folders.state().join("logs/server.log")
    }

    /// Stops the server and takes the state folder, so that no other one can start.
    fn stop(&self) -> Result<Running, String> {
        self.service.stop(&SystemRunner)?;
        let end = Instant::now() + STOPPING;
        loop {
            match self.folders.lock() {
                Err(_) if self.service.is_installed() && Instant::now() < end => {
                    sleep(Duration::from_millis(100));
                }
                done => return done,
            }
        }
    }

    /// The address of a server that answers.
    pub(crate) fn address(&self) -> Result<String, String> {
        let address = self.folders.address()?;
        client::request(&address, "GET", "/api/v1/health", None, "").map(|_| address)
    }

    pub(crate) fn is_installed(&self) -> bool {
        self.service.is_installed()
    }

    /// Starts the server and waits until it answers.
    pub(crate) fn start(&self) -> Result<String, String> {
        let mark = self.service.mark(&self.log());
        self.service.start(&SystemRunner)?;
        let end = Instant::now() + STARTING;
        loop {
            match self.address() {
                Ok(address) => return Ok(address),
                Err(_) if Instant::now() < end => sleep(Duration::from_millis(100)),
                // What `address` says is for a server that nobody has started.
                Err(_) => return Err(self.why_not_started(mark)),
            }
        }
    }

    /// In the server's own words, and where the rest of them are.
    fn why_not_started(&self, mark: Mark) -> String {
        let log = self.log();
        let printed = self.service.printed_since(&SystemRunner, mark, &log);
        let rest = self.service.where_printed(&log);
        match last_words(&printed) {
            Some(words) => format!(
                "the server did not start. The last thing it said: {}. The rest is in {rest}",
                words.trim_end_matches('.')
            ),
            None => format!(
                "the server did not start, and no reason of its own was found. Look in {rest}"
            ),
        }
    }

    fn terminals(&self) -> Result<Terminals, String> {
        let socket = core_socket(|name| std::env::var_os(name)).ok_or("set HOME")?;
        Ok(self.terminals_at(socket))
    }

    /// The terminal of the app that this program runs in, if it is one.
    pub(crate) fn window(&self) -> Option<Window> {
        let owner = self.folders.state().display().to_string();
        Window::around(&owner, |name| std::env::var_os(name))
    }

    /// The terminals of this Hopper in the core that listens there.
    pub(crate) fn terminals_at(&self, socket: PathBuf) -> Terminals {
        let launcher = vec![self.program.display().to_string(), HOLD.to_owned()];
        Terminals::new(
            socket,
            &self.folders.state().display().to_string(),
            launcher,
        )
    }

    /// The agents that run now. Without the core there are none, since it is what they run in.
    fn agents(&self) -> Result<Vec<Session>, String> {
        match self.terminals()?.list() {
            Ok(all) => {
                let runs = |session: &Session| !matches!(session.state, State::Gone(_));
                Ok(all.into_iter().filter(runs).collect())
            }
            Err(TerminalError::NoCore | TerminalError::CoreUnreachable(_)) => Ok(Vec::new()),
            Err(why) => Err(format!("look for running agents: {why}")),
        }
    }
}

/// What was there before, for as long as it may have to come back.
struct Before {
    program: Option<PathBuf>,
    service: Option<Vec<u8>>,
    /// A copy of the store's files, exactly as they were.
    store: Option<Taken>,
}

/// Installs this program, or brings an older one up to date.
pub fn install(engines: &Engines, upgrade_store: UpgradeStore) -> Result<(), String> {
    let place = Place::find()?;
    // Everything that can be wrong beforehand, while the old server still runs.
    let settings = Settings::read(&place.folders.settings_file())?;
    place.service.check(&SystemRunner)?;
    let staged = place.beside_program(".hopper.new");
    stage(&staged)?;
    let done = replace(&place, &staged, upgrade_store);
    let _ = fs::remove_file(&staged);
    let (address, is_upgrade) = done?;
    // The new server may have written into them at its start.
    let settings = Settings::read(&place.folders.settings_file()).unwrap_or(settings);

    let version = env!("CARGO_PKG_VERSION");
    let what = if is_upgrade {
        "is up to date"
    } else {
        "is installed"
    };
    say!("Hopper {version} {what} and runs at {address}");
    if has_screen() {
        say!("Sign a browser in with `hopper web`.");
    } else {
        print_way_in(&address);
    }
    say!("Talk to a Foreman with `hopper open`, in the folder it is to work on.");
    let folder = place.program.parent().unwrap_or(Path::new("/"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|known| known == folder) {
        say!("It is in {}, which is not on your PATH.", folder.display());
    }
    if place.is_apart && cfg!(target_os = "macos") {
        say!("HOPPER_HOME is set, so it runs now but does not start at login.");
    }
    if let Err(why) = ready_for_agents(&place, &settings, engines) {
        say!("Agents cannot start yet: {why}");
    }
    stay_up(&place);
    // Last, since it is what the person has to act on.
    if is_upgrade {
        match place.folders.read_key() {
            Ok(key) => restart_due::tell(&address, &key),
            Err(why) => {
                say!("Which agents still run the old version could not be asked: {why}")
            }
        }
    }
    Ok(())
}

/// A Mac has one. Linux without a display is reached over the network, also when it has a screen that nobody sits at.
fn has_screen() -> bool {
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    cfg!(target_os = "macos") || is_set("DISPLAY") || is_set("WAYLAND_DISPLAY")
}

fn print_way_in(address: &str) {
    say!("This machine has no screen, and Hopper answers only here. From another device:");
    say!(
        "  1. Put something in front that passes an HTTPS address on to {address}, such as `tailscale serve`."
    );
    say!(
        "  2. Run `hopper link ADDRESS` here, with that HTTPS address. Hopper then answers to it, and prints a"
    );
    say!("     link that signs the other device in.");
    say!(
        "  3. Or open the address there, and type the code that `hopper code` prints here instead of the link."
    );
}

/// Sees to it that the server goes on with nobody logged in, and says what is left to do where that was not possible.
/// Also with `HOPPER_HOME` set, which may well be a person's real Hopper.
fn stay_up(place: &Place) {
    if place.service.linger(&SystemRunner) != Some(false) {
        return;
    }
    say!(
        "It stops when you log out and does not start after a reboot, and you may not change that \
         yourself here. This does, with an administrator's right:"
    );
    say!("  {}", place.service.linger_command(&SystemRunner));
}

fn ready_for_agents(place: &Place, settings: &Settings, engines: &Engines) -> Result<(), String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned());
    let env = shell::environment(&SystemRunner, &shell)?;
    let missing = |name: &str| match engines.make(name, &env) {
        Ok(engine) => engine.installed().err().map(|e| e.to_string()),
        Err(why) => Some(why),
    };
    let used = settings.engines_in_use(engines.first());
    let faults: Vec<String> = used.iter().filter_map(|name| missing(name)).collect();
    if !faults.is_empty() {
        let mut why = faults.join(" ");
        let others = engines.names().filter(|name| !used.contains(name));
        for ready in others.filter(|name| missing(name).is_none()) {
            why.push_str(&format!(
                " Or choose {ready} under Settings in the web app, for all and for each worksite: it \
                 is ready."
            ));
        }
        return Err(why);
    }
    match place.terminals()?.list() {
        // The server starts it when an agent needs it.
        Err(TerminalError::NoCore) => can_start_core(&SystemRunner, &env),
        other => other.map(drop).map_err(|e| e.to_string()),
    }
}

/// Puts a copy of this program where it can be moved into place in one step.
fn stage(staged: &Path) -> Result<(), String> {
    make_folder(staged.parent().unwrap_or(Path::new("/")))?;
    let me = std::env::current_exe().map_err(|e| format!("find this program: {e}"))?;
    let wrong = |e| format!("write {}: {e}", staged.display());
    remove_file(staged)?;
    fs::copy(&me, staged).map_err(wrong)?;
    fs::set_permissions(staged, PermissionsExt::from_mode(0o755)).map_err(wrong)?;
    fs::File::open(staged)
        .and_then(|file| file.sync_all())
        .map_err(wrong)
}

/// Answers with the server's address, and whether there was a Hopper before.
fn replace(
    place: &Place,
    staged: &Path,
    upgrade_store: UpgradeStore,
) -> Result<(String, bool), String> {
    let running = place.stop()?;
    let before = match keep(place) {
        Ok(before) => before,
        // Nothing has changed yet, so there is nothing to put back.
        Err(why) => {
            // The second name of the old program, if it got that far.
            let _ = remove_file(&place.beside_program(".hopper.old"));
            drop(running);
            if place.service.is_installed() {
                place.start()?;
            }
            return Err(why);
        }
    };
    let done = put(place, staged, upgrade_store).and_then(|()| {
        drop(running);
        place.start()
    });
    let is_upgrade = before.program.is_some() && before.service.is_some();
    match done {
        Ok(address) => {
            // Hopper runs already, so a second name that stays is said, and is no reason to fail.
            if let Some(old) = &before.program
                && let Err(why) = remove_file(old)
            {
                say_err!("Hopper runs, but its old program was not removed: {why}.");
            }
            // Hopper runs, so this is no reason to say that it was not installed.
            if let Some(taken) = &before.store
                && let Err(why) = taken.keep()
            {
                say_err!(
                    "The store from before is in {}, since it could not be moved: {why}.",
                    taken.copy().display()
                );
            }
            Ok((address, is_upgrade))
        }
        Err(why) => Err(match put_back(place, &before) {
            Ok(()) => {
                // The store is as it was, so the copy of it says nothing that the store does not. If it stays, the next
                // attempt keeps it aside.
                if let Some(taken) = &before.store {
                    let _ = taken.discard();
                }
                if is_upgrade {
                    format!(
                        "{why}.\nThe version that was here is back, with everything it knew. Once that is put \
                         right, run `hopper upgrade` again."
                    )
                } else {
                    format!("{why}.\nNothing was installed.")
                }
            }
            Err(worse) => format!(
                "{why}.\nPutting back what was here failed too: {worse}.\nThe store from before is in {}",
                before
                    .store
                    .map_or_else(|| place.folders.state().to_owned(), |taken| taken.copy())
                    .display()
            ),
        }),
    }
}

/// Notes down what is there now. Changes nothing that was there.
fn keep(place: &Place) -> Result<Before, String> {
    let mut before = Before {
        program: None,
        service: None,
        store: None,
    };
    let file = place.service.file();
    if place.service.is_installed() {
        let text = fs::read(file).map_err(|e| format!("read {}: {e}", file.display()))?;
        before.service = Some(text);
    }
    if place.program.exists() {
        let old = place.beside_program(".hopper.old");
        remove_file(&old)?;
        // A second name for the same file, so that there is never a moment without a program.
        fs::hard_link(&place.program, &old).map_err(|e| format!("keep the old program: {e}"))?;
        before.program = Some(old);
    }
    // Last, so that nothing can fail once there is a copy of it.
    let store = place.folders.database();
    if store.exists() {
        let taken = backup::take(&store, &place.folders.backups())?;
        if let Some(aside) = &taken.cut_off {
            say!(
                "An attempt before this one was cut off. The store as it was before that one is in {}.",
                aside.display()
            );
        }
        before.store = Some(taken);
    }
    Ok(before)
}

fn put(place: &Place, staged: &Path, upgrade_store: UpgradeStore) -> Result<(), String> {
    let store = place.folders.database();
    if store.exists() {
        upgrade_store(&store)?;
    }
    fs::rename(staged, &place.program)
        .map_err(|e| format!("write {}: {e}", place.program.display()))?;
    make_folder(&place.folders.state().join("logs"))?;
    let env: Vec<(String, String)> = PASSED_ON
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    let text = place.service.describe(&Program {
        path: &place.program,
        args: &["serve"],
        env: &env,
        log: &place.log(),
    })?;
    write_service(&place.service, text.as_bytes())
}

fn put_back(place: &Place, before: &Before) -> Result<(), String> {
    let running = place.stop()?;
    if let Some(taken) = &before.store {
        for (to, from) in backup::store_files(&place.folders.database(), &taken.copy()) {
            remove_file(&to)?;
            if from.exists() {
                copy(&from, &to)?;
            }
        }
    }
    if let Some(old) = &before.program {
        fs::rename(old, &place.program).map_err(|e| format!("put the old program back: {e}"))?;
    } else {
        remove_file(&place.program)?;
    }
    let Some(service) = &before.service else {
        return place.service.remove(&SystemRunner);
    };
    write_service(&place.service, service)?;
    drop(running);
    place.start().map(drop)
}

/// Takes Hopper off this machine, apart from what the person and the agents made.
pub fn uninstall(stop_agents: bool) -> Result<(), String> {
    let place = Place::find()?;
    let agents = place.agents()?.len();
    if agents > 0 && !stop_agents {
        let (are, them) = if agents == 1 {
            ("agent is", "it")
        } else {
            ("agents are", "them")
        };
        return Err(format!(
            "{agents} {are} running. Stop {them} in the browser first, or let \
             `hopper uninstall --stop-agents` do it. What was not committed stays in the working copies"
        ));
    }
    let running = place.stop()?;
    if stop_agents {
        let terminals = place.terminals()?;
        for agent in place.agents()? {
            terminals
                .end(&agent.id)
                .map_err(|e| format!("stop an agent: {e}"))?;
        }
    }
    place.service.remove(&SystemRunner)?;
    let state = place.folders.state();
    for folder in ["engines", "logs"] {
        match fs::remove_dir_all(state.join(folder)) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(format!("remove {}: {e}", state.join(folder).display()));
            }
            _ => {}
        }
    }
    running.end_for_good();
    remove_file(&place.program)?;
    let settings = place.folders.settings_file();
    say!("Hopper is gone from this machine. What stays is yours:");
    say!(
        "  {}  tickets, conversations and their files, backups and working copies",
        state.display()
    );
    say!(
        "  {}  your key and settings",
        settings.parent().unwrap_or(&settings).display()
    );
    if place.service.lingers(&SystemRunner) == Some(true) {
        say!(
            "Lingering stays on, since other services of yours may need it. \
             `loginctl disable-linger` turns it off."
        );
    }
    Ok(())
}

/// Starts the installed server.
pub fn on() -> Result<(), String> {
    let place = Place::find()?;
    if !place.service.is_installed() {
        return Err("Hopper is not installed: run `hopper install`".to_owned());
    }
    say!("running at {}", place.start()?);
    Ok(())
}

/// Stops it until the next login or `on`. The agents go on.
pub fn off() -> Result<(), String> {
    let place = Place::find()?;
    if !place.service.is_installed() {
        return Err("Hopper is not installed, so stop it where it was started".to_owned());
    }
    place.stop().map(drop)?;
    say!("stopped. Agents go on, and `hopper on` starts the server again");
    Ok(())
}

fn write_service(service: &Service, text: &[u8]) -> Result<(), String> {
    let file = service.file();
    make_folder(file.parent().unwrap_or(Path::new("/")))?;
    let staged = file.with_extension("part");
    fs::write(&staged, text)
        .and_then(|()| fs::rename(&staged, file))
        .map_err(|e| format!("write {}: {e}", file.display()))
}

pub(crate) fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to)
        .and_then(|_| fs::File::open(to)?.sync_all())
        .map_err(|e| format!("copy {} to {}: {e}", from.display(), to.display()))
}

pub(crate) fn remove_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("remove {}: {e}", path.display())),
        _ => Ok(()),
    }
}

pub(crate) fn make_folder(path: &Path) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|e| format!("make {}: {e}", path.display()))
}

/// FNV-1a. It only has to tell two folders apart.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
