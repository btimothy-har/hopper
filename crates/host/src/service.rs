//! Keeps a program running from login on, through launchd on macOS and systemd on Linux. Where systemd lets the user's
//! services linger, they also start at boot and go on after a logout.

use crate::run::{CommandRunner, RunOptions};
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Long enough for a server that finishes its requests first.
const STOPPING: Duration = Duration::from_secs(30);

/// What to keep running.
#[derive(Debug, Clone, Copy)]
pub struct Program<'a> {
    pub path: &'a Path,
    pub args: &'a [&'a str],
    /// All that it gets besides the few variables the system sets.
    pub env: &'a [(String, String)],
    /// Where what it prints goes. systemd keeps that itself.
    pub log: &'a Path,
}

/// A moment in what a service prints, to read on from.
#[derive(Debug, Clone, Copy)]
pub struct Mark {
    /// How long its log was.
    length: u64,
    /// When it was, for the journal.
    time: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    Launchd { user: u32 },
    Systemd,
}

/// One program that is kept running, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    system: System,
    name: String,
    file: PathBuf,
}

impl Service {
    /// The service `name` of this user, whose files are below `home`.
    pub fn of_user(name: &str, home: &Path) -> Self {
        let (system, folder) = if cfg!(target_os = "macos") {
            let system = System::Launchd { user: user() };
            (system, home.join("Library/LaunchAgents"))
        } else {
            (System::Systemd, home.join(".config/systemd/user"))
        };
        Self::at(system, name, &folder)
    }

    /// One whose file is in `folder` instead, for a throwaway. launchd starts it now but not at the next login.
    pub fn in_folder(name: &str, folder: &Path) -> Self {
        let system = if cfg!(target_os = "macos") {
            System::Launchd { user: user() }
        } else {
            System::Systemd
        };
        Self::at(system, name, folder)
    }

    fn at(system: System, name: &str, folder: &Path) -> Self {
        let ending = match system {
            System::Launchd { .. } => "plist",
            System::Systemd => "service",
        };
        Self {
            system,
            name: name.to_owned(),
            file: folder.join(format!("{name}.{ending}")),
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn is_installed(&self) -> bool {
        self.file.exists()
    }

    /// Whether this machine can keep a program running at all. The error is for the person.
    pub fn check(&self, runner: &impl CommandRunner) -> Result<(), String> {
        match self.system {
            System::Launchd { user } => ask(runner, "launchctl", &["print", &format!("gui/{user}")])
                .map(drop)
                .map_err(|why| format!("launchd has no session for you: log in on this Mac's screen first ({why})")),
            System::Systemd => ask(runner, "systemctl", &["--user", "show-environment"])
                .map(drop)
                .map_err(|why| {
                    format!("systemd does not run for your user, so nothing can keep the server running ({why})")
                }),
        }
    }

    /// Whether the user's services run with nobody logged in, which systemd calls lingering. `None` where the system
    /// has no such setting. What cannot be read counts as off.
    pub fn lingers(&self, runner: &impl CommandRunner) -> Option<bool> {
        match self.system {
            System::Launchd { .. } => None,
            System::Systemd => {
                let uid = user().to_string();
                let args = ["show-user", &uid, "--property=Linger", "--value"];
                Some(ask(runner, "loginctl", &args).is_ok_and(|said| said.trim() == "yes"))
            }
        }
    }

    /// Turns lingering on where the person may do that themselves, and answers as [`Self::lingers`] does. It never asks
    /// for a password.
    pub fn linger(&self, runner: &impl CommandRunner) -> Option<bool> {
        if self.lingers(runner)? {
            return Some(true);
        }
        let uid = user().to_string();
        // A refusal shows in what is asked next.
        let _ = ask(
            runner,
            "loginctl",
            &["--no-ask-password", "enable-linger", &uid],
        );
        self.lingers(runner)
    }

    /// What an administrator runs to turn lingering on for this user.
    pub fn linger_command(&self, runner: &impl CommandRunner) -> String {
        let name = ask(runner, "id", &["-un"]).map(|name| name.trim().to_owned());
        let name = name.unwrap_or_else(|_| user().to_string());
        format!("sudo loginctl enable-linger {name}")
    }

    /// The file that describes it to the system.
    pub fn describe(&self, program: &Program<'_>) -> Result<String, String> {
        let texts = program.env.iter().flat_map(|(name, value)| [name, value]);
        if texts
            .into_iter()
            .any(|text| text.contains(['\n', '\r', '\0']))
        {
            return Err("a variable for the server has a line break in it".to_owned());
        }
        Ok(match self.system {
            System::Launchd { .. } => plist(&self.name, program),
            System::Systemd => unit(program),
        })
    }

    /// Starts it, and from now on at every login. Its file has to be there.
    pub fn start(&self, runner: &impl CommandRunner) -> Result<(), String> {
        let file = self.file.display().to_string();
        match self.system {
            System::Launchd { user } => {
                let domain = format!("gui/{user}");
                let end = Instant::now() + Duration::from_secs(5);
                loop {
                    // launchd refuses for a moment after the last one of this name has gone.
                    match ask(runner, "launchctl", &["bootstrap", &domain, &file]) {
                        Err(_) if self.is_loaded(runner) => return Ok(()),
                        Err(_) if Instant::now() < end => sleep(Duration::from_millis(200)),
                        done => return done.map(drop),
                    }
                }
            }
            System::Systemd => {
                let unit = self.unit();
                ask(runner, "systemctl", &["--user", "daemon-reload"])?;
                ask(runner, "systemctl", &["--user", "enable", &file])?;
                // Fails when there is nothing to forget.
                let _ = ask(runner, "systemctl", &["--user", "reset-failed", &unit]);
                ask(runner, "systemctl", &["--user", "start", &unit]).map(drop)
            }
        }
    }

    /// This moment in what it prints. `log` is the [`Program`]'s.
    pub fn mark(&self, log: &Path) -> Mark {
        Mark {
            length: fs::metadata(log).map_or(0, |about| about.len()),
            time: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default(),
        }
    }

    /// What it has printed since then. Empty where that cannot be read.
    pub fn printed_since(&self, runner: &impl CommandRunner, mark: Mark, log: &Path) -> String {
        match self.system {
            System::Launchd { .. } => read_from(log, mark.length).unwrap_or_default(),
            System::Systemd => {
                let since = format!(
                    "--since=@{}.{:06}",
                    mark.time.as_secs(),
                    mark.time.subsec_micros()
                );
                let unit = self.unit();
                let args = ["--user", "-u", &unit, &since, "-o", "cat", "-q"];
                ask(runner, "journalctl", &args).unwrap_or_default()
            }
        }
    }

    /// Where the person finds all that it printed: the file, or the command that shows it.
    pub fn where_printed(&self, log: &Path) -> String {
        match self.system {
            System::Launchd { .. } => log.display().to_string(),
            System::Systemd => format!("journalctl --user -u {}", self.unit()),
        }
    }

    /// Stops it and waits until it is gone. One that does not run is no error.
    pub fn stop(&self, runner: &impl CommandRunner) -> Result<(), String> {
        if !self.is_loaded(runner) {
            return Ok(());
        }
        match self.system {
            System::Launchd { .. } => {
                let stopped = ask(runner, "launchctl", &["bootout", &self.target()]);
                let end = Instant::now() + STOPPING;
                while self.is_loaded(runner) {
                    if Instant::now() > end {
                        return Err(stopped
                            .err()
                            .unwrap_or_else(|| "it does not stop".to_owned()));
                    }
                    sleep(Duration::from_millis(100));
                }
                Ok(())
            }
            System::Systemd => {
                ask(runner, "systemctl", &["--user", "stop", &self.unit()]).map(drop)
            }
        }
    }

    /// Stops it and makes the system forget it.
    pub fn remove(&self, runner: &impl CommandRunner) -> Result<(), String> {
        self.stop(runner)?;
        if self.system == System::Systemd && self.is_installed() {
            ask(runner, "systemctl", &["--user", "disable", &self.unit()])?;
        }
        match fs::remove_file(&self.file) {
            Err(e) if e.kind() != ErrorKind::NotFound => {
                return Err(format!("remove {}: {e}", self.file.display()));
            }
            _ => {}
        }
        if self.system == System::Systemd {
            ask(runner, "systemctl", &["--user", "daemon-reload"])?;
        }
        Ok(())
    }

    fn is_loaded(&self, runner: &impl CommandRunner) -> bool {
        match self.system {
            System::Launchd { .. } => ask(runner, "launchctl", &["print", &self.target()]).is_ok(),
            System::Systemd => {
                let known = ask(
                    runner,
                    "systemctl",
                    &["--user", "show", "-P", "ActiveState", &self.unit()],
                );
                known.is_ok_and(|state| state.trim() != "inactive")
            }
        }
    }

    fn unit(&self) -> String {
        format!("{}.service", self.name)
    }

    fn target(&self) -> String {
        match self.system {
            System::Launchd { user } => format!("gui/{user}/{}", self.name),
            System::Systemd => self.unit(),
        }
    }
}

/// What a file holds behind its first `length` bytes, and all of it when it is shorter by now.
fn read_from(path: &Path, length: u64) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let start = if file.metadata()?.len() < length {
        0
    } else {
        length
    };
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[allow(unsafe_code)]
fn user() -> u32 {
    // SAFETY: `getuid` takes nothing, always succeeds and touches no memory.
    unsafe { libc::getuid() }
}

fn ask(runner: &impl CommandRunner, program: &str, args: &[&str]) -> Result<String, String> {
    let options = RunOptions {
        timeout: Some(STOPPING),
        ..Default::default()
    };
    let out = runner.run(program, args, options);
    if out.code == 0 {
        return Ok(out.stdout);
    }
    let said = [out.stderr.trim(), out.stdout.trim()]
        .into_iter()
        .find(|text| !text.is_empty());
    let said = said.map_or_else(|| format!("exit {}", out.code), str::to_owned);
    Err(format!("{program} {}: {said}", args.join(" ")))
}

fn plist(name: &str, program: &Program<'_>) -> String {
    let text = |value: &str| {
        let value = value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        format!("<string>{value}</string>")
    };
    let path = program.path.display().to_string();
    let args: String = std::iter::once(path.as_str())
        .chain(program.args.iter().copied())
        .map(|arg| format!("\t\t{}\n", text(arg)))
        .collect();
    let env: String = program
        .env
        .iter()
        .map(|(name, value)| format!("\t\t<key>{name}</key>\n\t\t{}\n", text(value)))
        .collect();
    let (name, log) = (text(name), text(&program.log.display().to_string()));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>Label</key>\n\t{name}\n\
         \t<key>ProgramArguments</key>\n\t<array>\n{args}\t</array>\n\
         \t<key>EnvironmentVariables</key>\n\t<dict>\n{env}\t</dict>\n\
         \t<key>RunAtLoad</key>\n\t<true/>\n\
         \t<key>KeepAlive</key>\n\t<true/>\n\
         \t<key>ThrottleInterval</key>\n\t<integer>2</integer>\n\
         \t<key>StandardOutPath</key>\n\t{log}\n\
         \t<key>StandardErrorPath</key>\n\t{log}\n\
         </dict>\n</plist>\n"
    )
}

fn unit(program: &Program<'_>) -> String {
    let quote = |value: &str| {
        let value = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%");
        format!("\"{value}\"")
    };
    let env: String = program
        .env
        .iter()
        .map(|(name, value)| format!("Environment={}\n", quote(&format!("{name}={value}"))))
        .collect();
    let path = program.path.display().to_string();
    let command: Vec<String> = std::iter::once(path.as_str())
        .chain(program.args.iter().copied())
        // A dollar would be read as a variable here, and only here.
        .map(|arg| quote(arg).replace('$', "$$"))
        .collect();
    format!(
        "[Unit]\nDescription=Hopper\n\n\
         [Service]\nExecStart={}\n{env}Restart=always\nRestartSec=2\n\n\
         [Install]\nWantedBy=default.target\n",
        command.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::CommandOutput;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn program(env: &[(String, String)]) -> Program<'_> {
        Program {
            path: Path::new("/home/a b/bin/it"),
            args: &["serve"],
            env,
            log: Path::new("/home/a b/log"),
        }
    }

    fn service(system: System) -> Service {
        Service::at(system, "it", Path::new("/x"))
    }

    #[test]
    fn odd_characters_reach_the_program_as_they_are() {
        let env = [("PATH".to_owned(), "/a&b:/c%d:/e\"f\\g:$h".to_owned())];
        let plist = service(System::Launchd { user: 1 })
            .describe(&program(&env))
            .unwrap();
        assert!(
            plist.contains("<string>/a&amp;b:/c%d:/e\"f\\g:$h</string>"),
            "{plist}"
        );
        assert!(plist.contains("<string>/home/a b/bin/it</string>\n\t\t<string>serve</string>"));
        let unit = service(System::Systemd).describe(&program(&env)).unwrap();
        assert!(
            unit.contains(r#"Environment="PATH=/a&b:/c%%d:/e\"f\\g:$h""#),
            "{unit}"
        );
        assert!(
            unit.contains(r#"ExecStart="/home/a b/bin/it" "serve""#),
            "{unit}"
        );
    }

    #[test]
    fn a_line_break_cannot_add_a_line_to_the_file() {
        let env = [("A".to_owned(), "b\nExecStart=/bin/other".to_owned())];
        for system in [System::Launchd { user: 1 }, System::Systemd] {
            assert!(service(system).describe(&program(&env)).is_err());
        }
    }

    /// A logind that lingers or not, and lets the person turn it on or not.
    struct Logind {
        is_on: AtomicBool,
        is_allowed: bool,
        asked: Mutex<Vec<String>>,
    }

    impl Logind {
        fn new(is_on: bool, is_allowed: bool) -> Self {
            Self {
                is_on: AtomicBool::new(is_on),
                is_allowed,
                asked: Mutex::default(),
            }
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl CommandRunner for Logind {
        fn run(&self, program: &str, args: &[&str], _: RunOptions<'_>) -> CommandOutput {
            let call = format!("{program} {}", args.join(" "));
            self.asked.lock().unwrap().push(call.clone());
            let mut out = CommandOutput {
                code: 0,
                stdout: String::new(),
                stderr: String::new(),
            };
            if program == "id" {
                out.stdout = "ada\n".to_owned();
            } else if args.contains(&"enable-linger") {
                if self.is_allowed {
                    self.is_on.store(true, Ordering::SeqCst);
                } else {
                    out.code = 1;
                    out.stderr = "Access denied".to_owned();
                }
            } else {
                let is_on = self.is_on.load(Ordering::SeqCst);
                out.stdout = if is_on { "yes\n" } else { "no\n" }.to_owned();
            }
            out
        }
    }

    #[test]
    fn lingering_is_turned_on_without_a_password_prompt() {
        let logind = Logind::new(false, true);
        assert_eq!(service(System::Systemd).linger(&logind), Some(true));
        let enable = format!("loginctl --no-ask-password enable-linger {}", user());
        assert!(logind.asked().contains(&enable), "{:?}", logind.asked());
    }

    #[test]
    fn lingering_that_is_on_is_not_asked_for_again() {
        let logind = Logind::new(true, false);
        assert_eq!(service(System::Systemd).linger(&logind), Some(true));
        assert!(!logind.asked().iter().any(|c| c.contains("enable-linger")));
    }

    #[test]
    fn a_refusal_leaves_lingering_off_and_names_the_command_for_an_administrator() {
        let logind = Logind::new(false, false);
        let service = service(System::Systemd);
        assert_eq!(service.linger(&logind), Some(false));
        assert_eq!(
            service.linger_command(&logind),
            "sudo loginctl enable-linger ada"
        );
    }

    #[test]
    fn launchd_has_no_lingering_and_runs_nothing_for_it() {
        let logind = Logind::new(false, true);
        let service = service(System::Launchd { user: 1 });
        assert_eq!(service.linger(&logind), None);
        assert_eq!(service.lingers(&logind), None);
        assert!(logind.asked().is_empty());
    }

    #[test]
    fn each_system_has_its_own_file() {
        let launchd = service(System::Launchd { user: 1 });
        assert_eq!(launchd.file(), Path::new("/x/it.plist"));
        assert_eq!(launchd.target(), "gui/1/it");
        assert_eq!(service(System::Systemd).file(), Path::new("/x/it.service"));
    }
}
