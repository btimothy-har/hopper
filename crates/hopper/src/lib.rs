//! Everything the one binary does, for whichever engine it is given.

/// A line for the person. It is not an error when nobody reads it any more (`| head -1`), so a failed write does not
/// stop the work that is left, as `println!` would by panicking.
macro_rules! say {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}

/// The same for a line on the error output.
macro_rules! say_err {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod backup;
mod client;
mod install;
mod restart_due;
mod terminal;

pub use install::{UpgradeStore, upgrade_store};

use hopper_protocol::{CodeResponse, EditSettings, LinkResponse, SettingsResponse};
use hopper_server::{Engines, Folders, HOLD, RECORD, Settings, kept, name_to_allow, now, serve};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const HELP: &str = "\
Hopper runs a crew of coding agents on your repositories.

  hopper open [JOB]        Talk to the Foreman of the repository you are in, or of this folder,
                           or to the Operator of a Job. Starts whatever is missing. In the app
                           that holds your terminals it opens a tab, with the Jobs listed below
  hopper jobs              List the Jobs
                           Ctrl+\\ leaves a Foreman or an Operator, who goes on without you
  hopper install           Put this program in place and keep its server running from login on.
                           Brings an older one up to date, and puts it back if that fails
  hopper upgrade           Download the newest release and install it
  hopper uninstall         Remove everything but your data. Refuses while agents run, unless
                           you add --stop-agents
  hopper on                Start the installed server
  hopper off               Stop it. Agents go on
  hopper web               Sign a browser on this machine in
  hopper code              Print a code to type on the sign-in page of any other browser, for
                           example on a phone. It works once, for five minutes
  hopper link [ADDRESS]    Print a sign-in link, for example for a phone. ADDRESS is what the
                           other device calls this server, such as https://box.example.net,
                           and its name is allowed from then on
  hopper status            Say whether the server runs, and where
  hopper restore           List the backups
  hopper restore DAY|FILE  Put a backup in place of the store. The server has to be stopped
  hopper serve             Run the server here until it is told to stop
  hopper version           Say which version this is
";

/// `engines` are made with the environment of the person's login shell.
pub fn run(engines: Engines) -> ExitCode {
    run_with(engines, upgrade_store)
}

/// The same, for tests of an upgrade that fails.
pub fn run_with(engines: Engines, upgrade_store: UpgradeStore) -> ExitCode {
    // First, because this process stands between a terminal and an engine and must do nothing else.
    let mut raw = std::env::args_os().skip(1);
    if raw.next().is_some_and(|first| first == HOLD) {
        return hopper_host::hold::hold(&raw.collect::<Vec<_>>());
    }
    let mut raw = std::env::args_os().skip(1);
    if raw.next().is_some_and(|first| first == RECORD) {
        hopper_host::git::record(&raw.collect::<Vec<_>>());
        return ExitCode::SUCCESS;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args.as_slice() {
        ["install"] => install::install(&engines, upgrade_store),
        ["upgrade"] => install::upgrade(),
        ["uninstall"] => install::uninstall(false),
        ["uninstall", "--stop-agents"] => install::uninstall(true),
        ["on"] => install::on(),
        ["off"] => install::off(),
        ["open"] => terminal::open(None),
        ["open", job] => terminal::open(Some(job)),
        [terminal::VIEW, agent] => terminal::view(agent),
        ["jobs"] => terminal::jobs(),
        ["serve"] => run_server(engines),
        ["web"] => web(),
        ["code"] => code(),
        ["link"] => link(None).map(|link| println!("{link}")),
        ["link", address] => link(Some(address)).map(|link| println!("{link}")),
        ["status"] => status(),
        ["restore"] => list_backups(),
        ["restore", from] => restore(from),
        ["version" | "--version" | "-V"] => {
            println!("hopper {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["help" | "--help" | "-h"] => {
            print!("{HELP}");
            Ok(())
        }
        _ => {
            eprint!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            say_err!("hopper: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run_server(engines: Engines) -> Result<(), String> {
    let folders = Folders::from_env()?;
    let settings = Settings::read(&folders.settings_file())?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("start: {e}"))?
        .block_on(async {
            use tokio::signal::unix::{SignalKind, signal};
            let listen = |kind| signal(kind).map_err(|e| format!("listen for signals: {e}"));
            let mut terminate = listen(SignalKind::terminate())?;
            let mut interrupt = listen(SignalKind::interrupt())?;
            let stop = async {
                tokio::select! {
                    _ = terminate.recv() => {}
                    _ = interrupt.recv() => {}
                }
            };
            serve(&folders, &settings, engines, stop).await
        })
}

fn link(address: Option<&str>) -> Result<String, String> {
    if address.is_some_and(|a| !a.starts_with("https://") && !a.starts_with("http://")) {
        return Err("an address starts with https:// or http://".to_owned());
    }
    let folders = Folders::from_env()?;
    let own = folders.address()?;
    let key = folders.read_key()?;
    if let Some(address) = address {
        allow(&own, &key, address)?;
    }
    let body = client::request(&own, "POST", "/api/v1/sign-in-links", Some(&key), "")?;
    let link: LinkResponse =
        serde_json::from_slice(&body).map_err(|e| format!("read the server's answer: {e}"))?;
    let address = address.unwrap_or(&own).trim_end_matches('/');
    Ok(format!("{address}{}", link.path))
}

/// Has the server answer to the name in `address`, so that the link works there. Said on standard error, since the
/// link is alone on standard output.
fn allow(own: &str, key: &str, address: &str) -> Result<(), String> {
    const SETTINGS: &str = "/api/v1/settings";
    let body = client::request(own, "GET", SETTINGS, Some(key), "")?;
    let held: SettingsResponse =
        serde_json::from_slice(&body).map_err(|e| format!("read the server's answer: {e}"))?;
    let Some(name) = name_to_allow(address, &held.hosts)? else {
        return Ok(());
    };
    let mut hosts = held.hosts;
    hosts.push(name.clone());
    let change = EditSettings {
        version: held.version,
        hosts: Some(hosts),
        ..EditSettings::default()
    };
    let change = serde_json::to_string(&change).map_err(|e| format!("write the change: {e}"))?;
    client::request(own, "PATCH", SETTINGS, Some(key), &change)?;
    eprintln!("Hopper now answers to {name}.");
    Ok(())
}

/// The digits are alone on standard output, so that they can be piped to what copies them.
fn code() -> Result<(), String> {
    let folders = Folders::from_env()?;
    let own = folders.address()?;
    let key = folders.read_key()?;
    let body = client::request(&own, "POST", "/api/v1/sign-in-codes", Some(&key), "")?;
    let made: CodeResponse =
        serde_json::from_slice(&body).map_err(|e| format!("read the server's answer: {e}"))?;
    println!("{}", made.code.as_str());
    eprintln!("Type it on Hopper's sign-in page. It works once, for five minutes.");
    Ok(())
}

fn web() -> Result<(), String> {
    let link = link(None)?;
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let opened = Command::new(opener)
        .arg(&link)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !opened {
        println!(
            "No browser opened. Follow this link, which works once and for ten minutes:\n{link}"
        );
    }
    Ok(())
}

fn status() -> Result<(), String> {
    let address = Folders::from_env()?.address()?;
    client::request(&address, "GET", "/api/v1/health", None, "")?;
    println!("running at {address}");
    Ok(())
}

fn list_backups() -> Result<(), String> {
    let folder = Folders::from_env()?.backups();
    let found = kept(&folder);
    if found.is_empty() {
        return Err(format!("there are no backups in {}", folder.display()));
    }
    for backup in found {
        println!("{}", backup.day);
    }
    Ok(())
}

fn restore(from: &str) -> Result<(), String> {
    let folders = Folders::from_env()?;
    let _running = folders.lock()?;
    let backup: PathBuf = kept(&folders.backups())
        .into_iter()
        .find(|kept| kept.day == from)
        .map_or_else(|| Path::new(from).to_owned(), |kept| kept.path);
    if !backup.is_file() {
        return Err(format!(
            "there is no backup {}: `hopper restore` lists them",
            backup.display()
        ));
    }
    let done =
        hopper_store::restore(&backup, &folders.database(), now()).map_err(|e| e.to_string())?;
    println!(
        "Restored {}. Sign in again after starting the server.",
        backup.display()
    );
    if let Some(replaced) = done.replaced {
        println!("The store it replaced is kept as {}", replaced.display());
    }
    Ok(())
}
