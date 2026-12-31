//! Where Hopper keeps its files, and the lock that lets one server at a time have them.

use crate::secret;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{ErrorKind, Write};
use std::net::SocketAddr;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long what a killed server left may have its lock.
///
/// To start a program, a server forks, and the fork has the lock too until it becomes that program. One whose server is
/// killed just then lives on for a moment, on a slow Mac for up to a tenth of a second. A living server never lets go.
///
/// A person can meet it: launchd starts a server that crashed again at once if it had run for two seconds, and so may
/// somebody who types `hopper serve`. systemd waits for two seconds first.
const LET_GO: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// The person's key and settings.
    config: PathBuf,
    /// The store, its backups and the logs.
    state: PathBuf,
}

impl Folders {
    /// `HOPPER_HOME` puts everything into one folder, for a throwaway store. Otherwise the usual places of the
    /// person's account hold them.
    pub fn from_env() -> Result<Self, String> {
        Self::find(|name| std::env::var_os(name).map(PathBuf::from))
    }

    fn find(var: impl Fn(&str) -> Option<PathBuf>) -> Result<Self, String> {
        let var = |name: &str| var(name).filter(|path| !path.as_os_str().is_empty());
        let folders = if let Some(home) = var("HOPPER_HOME") {
            Self {
                config: home.join("config"),
                state: home.join("state"),
            }
        } else {
            let under = |name: &str, usual: &str| {
                var(name)
                    .or_else(|| var("HOME").map(|home| home.join(usual)))
                    .map(|folder| folder.join("hopper"))
                    .ok_or_else(|| "set HOME or HOPPER_HOME".to_owned())
            };
            Self {
                config: under("XDG_CONFIG_HOME", ".config")?,
                state: under("XDG_STATE_HOME", ".local/state")?,
            }
        };
        if !folders.config.is_absolute() || !folders.state.is_absolute() {
            return Err("the folders for Hopper have to be absolute paths".to_owned());
        }
        Ok(folders)
    }

    pub fn state(&self) -> &Path {
        &self.state
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    fn key_file(&self) -> PathBuf {
        self.config.join("key")
    }

    pub fn database(&self) -> PathBuf {
        self.state.join("hopper.db")
    }

    pub fn backups(&self) -> PathBuf {
        self.state.join("backups")
    }

    /// The files that came with posts.
    pub(crate) fn attachments(&self) -> PathBuf {
        self.state.join("attachments")
    }

    /// Worksites on their way to or from another machine. Whatever is in it goes when the server starts.
    pub(crate) fn moving(&self) -> PathBuf {
        self.state.join("moving")
    }

    /// What the checkers did.
    pub(crate) fn records(&self) -> PathBuf {
        self.state.join("checks")
    }

    pub(crate) fn logs(&self) -> PathBuf {
        self.state.join("logs")
    }

    fn address_file(&self) -> PathBuf {
        self.state.join("server.url")
    }

    /// Takes the state folder for this process. Refused while another server or a restore has it.
    pub fn lock(&self) -> Result<Running, String> {
        make_folder(&self.state)?;
        let path = self.state.join("server.lock");
        let end = Instant::now() + LET_GO;
        let file = loop {
            let file = OpenOptions::new()
                .read(true)
                .append(true)
                .create(true)
                .mode(0o600)
                .open(&path)
                .map_err(|e| format!("open {}: {e}", path.display()))?;
            match file.try_lock() {
                Ok(()) if is_at(&file, &path) => break file,
                // Whoever had it deleted the file, and a lock on that one would keep nobody out.
                Ok(()) => {}
                Err(TryLockError::WouldBlock) if Instant::now() < end => sleep(LOOK_AGAIN),
                Err(TryLockError::WouldBlock) => {
                    return Err(format!(
                        "Hopper is already running on {}: stop it first",
                        self.state.display()
                    ));
                }
                Err(TryLockError::Error(e)) => {
                    return Err(format!("lock {}: {e}", path.display()));
                }
            }
        };
        let address = self.address_file();
        // Left behind by a server that was killed.
        let _ = fs::remove_file(&address);
        Ok(Running {
            address,
            path,
            is_last: false,
            _lock: file,
        })
    }

    /// The person's key. Made when there is none.
    pub(crate) fn key(&self) -> Result<String, String> {
        make_folder(&self.config)?;
        let path = self.key_file();
        match self.read_key() {
            Err(_) if !path.exists() => {
                let key = secret();
                write_private(&path, format!("{key}\n").as_bytes())?;
                Ok(key)
            }
            other => other,
        }
    }

    /// The person's key, for the command line.
    pub fn read_key(&self) -> Result<String, String> {
        let path = self.key_file();
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("read the key in {}: {e}", path.display()))?;
        fs::set_permissions(&path, Permissions::from_mode(0o600))
            .map_err(|e| format!("protect {}: {e}", path.display()))?;
        let key = raw.trim();
        let is_plain = key.bytes().all(|b| b.is_ascii_graphic());
        if key.len() < 32 || !is_plain {
            return Err(format!(
                "the key in {} is not one: delete the file and restart to get a new one",
                path.display()
            ));
        }
        Ok(key.to_owned())
    }

    /// Where the running server can be reached from this machine, as `http://127.0.0.1:7430`.
    pub fn address(&self) -> Result<String, String> {
        match fs::read_to_string(self.address_file()) {
            Ok(address) => Ok(address.trim().to_owned()),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                Err("Hopper is not running: start it with `hopper serve`".to_owned())
            }
            Err(e) => Err(format!("read {}: {e}", self.address_file().display())),
        }
    }
}

/// Holds the state folder until it is dropped.
#[derive(Debug)]
pub struct Running {
    address: PathBuf,
    path: PathBuf,
    is_last: bool,
    _lock: File,
}

impl Running {
    pub(crate) fn announce(&self, address: SocketAddr) -> Result<(), String> {
        write_private(&self.address, format!("http://{address}\n").as_bytes())
    }

    /// Lets go and leaves no lock file behind, for a Hopper that is taken off the machine.
    pub fn end_for_good(mut self) {
        self.is_last = true;
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Before the lock goes, so that this never removes what the next server wrote.
        let _ = fs::remove_file(&self.address);
        // While it is still locked, so that nobody has the next lock on a file that then goes.
        if self.is_last {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Whether this open file is the one that the path leads to now.
fn is_at(file: &File, path: &Path) -> bool {
    let id = |about: fs::Metadata| (about.dev(), about.ino());
    match (file.metadata(), fs::metadata(path)) {
        (Ok(ours), Ok(there)) => id(ours) == id(there),
        _ => false,
    }
}

/// Makes a folder that only its owner can look into. One that is there already keeps its permissions.
pub(crate) fn make_folder(path: &Path) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|e| format!("make {}: {e}", path.display()))
}

/// Writes a file that only its owner can read. It appears whole or not at all.
pub(crate) fn write_private(path: &Path, content: &[u8]) -> Result<(), String> {
    write_whole(path, content, Permissions::from_mode(0o600))
}

/// Writes a file that may be the person's own work: one that is there keeps its permissions, and a link to it stays.
pub(crate) fn replace_file(path: &Path, text: &str) -> Result<(), String> {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mode = fs::metadata(&real).map_or(Permissions::from_mode(0o600), |file| file.permissions());
    write_whole(&real, text.as_bytes(), mode)
}

fn write_whole(path: &Path, content: &[u8], permissions: Permissions) -> Result<(), String> {
    let staged = path.with_extension("part");
    let _ = fs::remove_file(&staged);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged)
        .and_then(|mut file| {
            file.write_all(content)?;
            file.set_permissions(permissions)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&staged, path))
        .map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(vars: &[(&str, &str)]) -> Result<Folders, String> {
        Folders::find(|name| {
            let found = vars.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| PathBuf::from(value))
        })
    }

    #[test]
    fn everything_has_a_place_of_its_own() {
        let usual = find(&[("HOME", "/home/me")]).expect("folders");
        assert_eq!(
            usual.database(),
            Path::new("/home/me/.local/state/hopper/hopper.db")
        );
        assert_eq!(usual.key_file(), Path::new("/home/me/.config/hopper/key"));
        let xdg = find(&[("HOME", "/home/me"), ("XDG_STATE_HOME", "/var/me")]).expect("folders");
        assert_eq!(xdg.state(), Path::new("/var/me/hopper"));
        let one = find(&[("HOME", "/home/me"), ("HOPPER_HOME", "/tmp/x")]).expect("folders");
        assert_eq!(
            one.settings_file(),
            Path::new("/tmp/x/config/settings.json")
        );
        assert!(find(&[]).is_err());
        assert!(find(&[("HOPPER_HOME", "here")]).is_err());
    }
}
