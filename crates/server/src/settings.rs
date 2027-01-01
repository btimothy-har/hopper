use crate::answer::ApiError;
use crate::folders::replace_file;
use hopper_domain::{Refusal, WorksiteKey, printable_line};
use hopper_protocol::{
    CopiesChoice, EditSettings, EngineChoice, ModelChoice, ModelsChoice, SettingsResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a person can set, in `settings.json`. Every field may be left out.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub port: u16,
    /// Names besides this machine's own that the server may be reached under, for example through a proxy on a private
    /// network.
    pub hosts: Vec<String>,
    /// How many daily backups to keep. 0 makes none.
    pub backups: u32,
    /// How many days of the request log to keep.
    pub log_days: u32,
    /// What to run in every new working copy of a worksite, such as `pnpm install`.
    pub setup: BTreeMap<WorksiteKey, String>,
    /// Where a worksite's working copies go and what is in them, such as
    /// `{"/work/shop": {"folder": "/big/copies", "only": ["libs/shared"]}}`.
    pub copies: BTreeMap<WorksiteKey, CopiesChoice>,
    /// How long the check of a Blueprint's step may take, in minutes.
    pub check_minutes: u64,
    /// Which engine works as a foreman, as an operator and as a checker, such as `{"operator": "NAME"}`, in a worksite
    /// that is added from now on. An agent that has begun stays with its engine.
    pub engines: EngineChoice,
    /// The engines of each worksite, which it was given when it was added.
    pub worksite_engines: BTreeMap<WorksiteKey, EngineChoice>,
    /// The model and effort of each role, by engine, such as
    /// `{"NAME": {"foreman": {"model": "M", "effort": "high"}}}`. Whatever is left out the engine decides, but a job of
    /// level high or low takes what is set for the default one, and a summary what is set for the foreman.
    pub models: BTreeMap<String, ModelsChoice>,
    /// The same for single worksites, which goes before what is set for all.
    pub worksite_models: BTreeMap<WorksiteKey, BTreeMap<String, ModelsChoice>>,
    /// How many days a branch or worktree that an agent made stays after it was last used. 0 keeps them all.
    pub leftover_days: u32,
}

/// Why this cannot be what is set about the copies of a worksite.
fn wrong_copies(set: &CopiesChoice) -> Option<String> {
    if let Some(folder) = set.folder.iter().find(|folder| !folder.starts_with('/')) {
        return Some(format!("\"{folder}\" has to be a full path, from / on"));
    }
    let plain = |path: &str| {
        let mut parts = path.trim_end_matches('/').split('/');
        !path.starts_with('-') && parts.all(|part| !matches!(part, "" | "." | ".."))
    };
    let bad = set.only.iter().flatten().find(|path| !plain(path))?;
    Some(format!(
        "\"{bad}\" has to be a folder by its path in the repository, such as \"libs/shared\""
    ))
}

/// Why this cannot be a new set-up command. One that the file has already is not asked, so that a file written by hand
/// stays as it is.
fn wrong_setup(command: &str) -> Option<&'static str> {
    if command.trim().is_empty() {
        return Some("a set-up command cannot be blank. Leave the worksite out to run nothing");
    }
    command
        .contains('\0')
        .then_some("a set-up command cannot hold a NUL character. Take it out")
}

/// A word that an engine is given as it is. One that starts with `-` would be read as an option.
fn wrong_word(set: &ModelsChoice) -> Option<String> {
    let every = [
        &set.foreman,
        &set.job_high,
        &set.job_default,
        &set.job_low,
        &set.checker,
        &set.summary,
        &set.subagents,
    ];
    let words = |set: &ModelChoice| [set.model.clone(), set.effort.clone()];
    let is_word = |word: &str| {
        let plain = |c: char| !c.is_whitespace() && !c.is_control();
        (1..=200).contains(&word.len()) && !word.starts_with('-') && word.chars().all(plain)
    };
    let mut all = every.into_iter().flat_map(words).flatten();
    let bad = all.find(|word| !is_word(word))?;
    Some(format!(
        "\"{}\" has to be one word, as the engine names it. Leave it out for the engine's own",
        printable_line(&bad)
    ))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: 7430,
            hosts: Vec::new(),
            backups: 7,
            log_days: 7,
            setup: BTreeMap::new(),
            copies: BTreeMap::new(),
            check_minutes: 60,
            engines: EngineChoice::default(),
            worksite_engines: BTreeMap::new(),
            models: BTreeMap::new(),
            worksite_models: BTreeMap::new(),
            leftover_days: 30,
        }
    }
}

impl Settings {
    pub fn read(path: &Path) -> Result<Self, String> {
        Self::parse(path, raw(path)?.as_deref())
    }

    /// `raw` is `None` while there is no file.
    fn parse(path: &Path, raw: Option<&str>) -> Result<Self, String> {
        let wrong = |e: &dyn std::fmt::Display| format!("read {}: {e}", path.display());
        let Some(raw) = raw else {
            return Ok(Self::default());
        };
        let settings: Self = serde_json::from_str(raw).map_err(|e| wrong(&e))?;
        if let Some(bad) = settings.hosts.iter().find(|h| !crate::hosts::is_name(h)) {
            return Err(wrong(&format!(
                "\"{bad}\" is not a host name: leave out the scheme, the port and the path"
            )));
        }
        if let Some(why) = settings.copies.values().find_map(wrong_copies) {
            return Err(wrong(&format!("copies: {why}")));
        }
        let here = settings.worksite_models.values().flat_map(BTreeMap::values);
        if let Some(why) = settings.models.values().chain(here).find_map(wrong_word) {
            return Err(wrong(&format!("models: {why}")));
        }
        Ok(settings)
    }
}

fn raw(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(raw) => Ok(Some(raw)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

/// The person's file, which is the one place where settings are. It is read whenever one is needed, so a change counts
/// from then on, whoever made it. Only the port of the server is what it was at its start.
pub(crate) struct SettingsFile {
    path: PathBuf,
    started: Settings,
    /// The names of the engines that this Hopper has, the default first.
    known_engines: Vec<String>,
    /// What it said when it could last be read. Held while the file is changed.
    last: Mutex<Settings>,
}

/// The settings of one worksite that go along when it moves to another machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Along {
    pub engines: EngineChoice,
    pub models: BTreeMap<String, ModelsChoice>,
    pub only: Option<Vec<String>>,
    pub setup: Option<String>,
    /// The folder for copies itself stays, being one of the old machine.
    pub had_copies_folder: bool,
}

impl Along {
    /// Which of these cannot be set, in words that repeat nothing of it: it may have come from outside.
    pub fn wrong(&self) -> Option<&'static str> {
        let copies = CopiesChoice {
            only: self.only.clone(),
            ..CopiesChoice::default()
        };
        if wrong_copies(&copies).is_some() {
            return Some("a folder that working copies have");
        }
        if self.models.values().any(|set| wrong_word(set).is_some()) {
            return Some("a model or an effort");
        }
        let setup = self.setup.as_deref()?;
        if wrong_setup(setup).is_some() {
            return Some("the set-up command, which is blank or has a NUL character,");
        }
        let hides = |line: &str| printable_line(line) != line.replace('\t', " ");
        setup
            .split('\n')
            .any(hides)
            .then_some("the set-up command, which has characters that do not show,")
    }
}

/// Everything in the file that is set by worksite, which is each field of [`Settings`] with a [`WorksiteKey`] in it.
const BY_WORKSITE: [&str; 4] = ["setup", "copies", "worksite_engines", "worksite_models"];

/// What the file was before a worksite's settings came, and which one that made of it.
pub(crate) struct Before {
    raw: Option<String>,
    after: String,
}

impl SettingsFile {
    pub fn new(path: PathBuf, started: Settings, known_engines: Vec<String>) -> Self {
        Self {
            path,
            last: Mutex::new(started.clone()),
            started,
            known_engines,
        }
    }

    /// What holds now. A file that cannot be read, such as one that somebody is writing, changes nothing.
    pub fn now(&self) -> Settings {
        let mut last = self.lock();
        if let Ok(settings) = Settings::read(&self.path) {
            *last = settings;
        }
        last.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The engine that does what nothing says.
    pub fn first_engine(&self) -> &str {
        self.known_engines.first().map_or("", String::as_str)
    }

    pub fn show(&self) -> SettingsResponse {
        self.look(&mut self.lock())
    }

    fn look(&self, last: &mut Settings) -> SettingsResponse {
        let raw = raw(&self.path);
        let version = version(raw.as_ref().ok().and_then(Option::as_deref));
        let read = raw.and_then(|raw| Settings::parse(&self.path, raw.as_deref()));
        let problem = match read {
            Ok(settings) => {
                *last = settings;
                None
            }
            Err(why) => Some(why),
        };
        let now = last.clone();
        let waits = [("port", now.port != self.started.port)];
        let waits = waits.into_iter().filter(|(_, differs)| *differs);
        SettingsResponse {
            file: self.path.display().to_string(),
            version,
            problem,
            waits_for_restart: waits.map(|(name, _)| name.to_owned()).collect(),
            known_engines: self.known_engines.clone(),
            engines: now.engines,
            worksite_engines: now.worksite_engines,
            models: now.models,
            worksite_models: now.worksite_models,
            copies: now.copies,
            check_minutes: now.check_minutes,
            leftover_days: now.leftover_days,
            backups: now.backups,
            log_days: now.log_days,
            port: now.port,
            hosts: now.hosts,
            setup: now.setup,
        }
    }

    /// Writes what the person changed in a browser, and leaves everything else in the file as it is.
    pub fn edit(&self, edit: EditSettings) -> Result<SettingsResponse, ApiError> {
        let mut last = self.lock();
        let raw = raw(&self.path).map_err(ApiError::unavailable)?;
        if version(raw.as_deref()) != edit.version {
            return Err(Refusal::conflict(
                "the settings were changed meanwhile: look at them again, then make your change",
            )
            .into());
        }
        let fix_first = |why| Refusal::conflict(format!("{why}. Put that right in the file first"));
        let before = Settings::parse(&self.path, raw.as_deref()).map_err(fix_first)?;
        if edit.check_minutes == Some(0) {
            return Err(ApiError::invalid("a check needs at least one minute"));
        }
        let new = edit.setup.iter().flatten();
        let mut new = new.filter(|(worksite, command)| before.setup.get(worksite) != Some(command));
        if let Some(why) = new.find_map(|(_, command)| wrong_setup(command)) {
            return Err(ApiError::invalid(why));
        }
        let mut all: Map<String, Value> = match raw.as_deref() {
            Some(raw) => serde_json::from_str(raw).map_err(|e| fix_first(e.to_string()))?,
            None => Map::new(),
        };
        let mut put = |name: &str, value: Option<Value>, before: Value| {
            if let Some(value) = value.map(tidy).filter(|value| *value != tidy(before)) {
                all.insert(name.to_owned(), value);
            }
        };
        put(
            "engines",
            edit.engines.map(|v| json!(v)),
            json!(before.engines),
        );
        put(
            "worksite_engines",
            edit.worksite_engines.map(|v| json!(v)),
            json!(before.worksite_engines),
        );
        put(
            "models",
            edit.models.map(|v| json!(v)),
            json!(before.models),
        );
        put(
            "worksite_models",
            edit.worksite_models.map(|v| json!(v)),
            json!(before.worksite_models),
        );
        put(
            "copies",
            edit.copies.map(|v| json!(v)),
            json!(before.copies),
        );
        put("setup", edit.setup.map(|v| json!(v)), json!(before.setup));
        put("hosts", edit.hosts.map(|v| json!(v)), json!(before.hosts));
        put(
            "check_minutes",
            edit.check_minutes.map(|v| json!(v)),
            json!(before.check_minutes),
        );
        put(
            "leftover_days",
            edit.leftover_days.map(|v| json!(v)),
            json!(before.leftover_days),
        );
        put(
            "backups",
            edit.backups.map(|v| json!(v)),
            json!(before.backups),
        );
        put(
            "log_days",
            edit.log_days.map(|v| json!(v)),
            json!(before.log_days),
        );

        let mut text = serde_json::to_string_pretty(&all)
            .map_err(|e| ApiError::internal(format!("write the settings: {e}")))?;
        text.push('\n');
        // What the server would not start with never gets into the file.
        Settings::parse(&self.path, Some(&text)).map_err(ApiError::invalid)?;
        replace_file(&self.path, &text).map_err(ApiError::unavailable)?;
        Ok(self.look(&mut last))
    }

    /// What goes along with a worksite.
    pub fn of(&self, worksite: &WorksiteKey) -> Along {
        let now = self.now();
        let copies = now.copies.get(worksite).cloned().unwrap_or_default();
        Along {
            engines: now
                .worksite_engines
                .get(worksite)
                .cloned()
                .unwrap_or_default(),
            models: now
                .worksite_models
                .get(worksite)
                .cloned()
                .unwrap_or_default(),
            only: copies.only,
            setup: now.setup.get(worksite).cloned(),
            had_copies_folder: copies.folder.is_some(),
        }
    }

    /// Sets what came with a worksite, as if the person had set it here. What the file says nothing of stays.
    pub fn put(
        &self,
        worksite: &WorksiteKey,
        along: Along,
        with_setup: bool,
    ) -> Result<Before, ApiError> {
        let shown = self.show();
        let raw = raw(&self.path).map_err(ApiError::unavailable)?;
        let mut edit = EditSettings {
            version: shown.version,
            ..EditSettings::default()
        };
        if along.engines != EngineChoice::default() {
            let mut all = shown.worksite_engines;
            all.insert(worksite.clone(), along.engines);
            edit.worksite_engines = Some(all);
        }
        if !along.models.is_empty() {
            let mut all = shown.worksite_models;
            all.insert(worksite.clone(), along.models);
            edit.worksite_models = Some(all);
        }
        if along.only.is_some() {
            let mut all = shown.copies;
            all.entry(worksite.clone()).or_default().only = along.only;
            edit.copies = Some(all);
        }
        if let Some(setup) = along.setup.filter(|_| with_setup) {
            let mut all = shown.setup;
            all.insert(worksite.clone(), setup);
            edit.setup = Some(all);
        }
        let says_something = edit
            != EditSettings {
                version: edit.version.clone(),
                ..EditSettings::default()
            };
        let after = match says_something {
            true => self.edit(edit)?.version,
            false => edit.version,
        };
        Ok(Before { raw, after })
    }

    /// Sets for a worksite's new folder what is set for the old one, which keeps it until [`Self::forget`].
    pub fn take_over(&self, old: &WorksiteKey, new: &WorksiteKey) -> Result<Before, ApiError> {
        self.rewrite(|set| {
            if let Some(its) = set.get(old.as_str()).cloned() {
                set.insert(new.to_string(), its);
            }
        })
    }

    /// Takes away what is set for a folder that is no worksite any more.
    pub fn forget(&self, folder: &WorksiteKey) -> Result<(), ApiError> {
        self.rewrite(|set| drop(set.remove(folder.as_str())))?;
        Ok(())
    }

    /// Changes all that is set by worksite. The commands and names in it are not looked at again, since the file has
    /// them already.
    fn rewrite(&self, change: impl Fn(&mut Map<String, Value>)) -> Result<Before, ApiError> {
        let mut last = self.lock();
        let raw = raw(&self.path).map_err(ApiError::unavailable)?;
        let read = Settings::parse(&self.path, raw.as_deref());
        read.map_err(|why| Refusal::conflict(format!("{why}. Put that right in the file first")))?;
        let broken = |e| ApiError::internal(format!("write the settings: {e}"));
        let mut all: Map<String, Value> = match raw.as_deref() {
            Some(raw) => serde_json::from_str(raw).map_err(broken)?,
            None => Map::new(),
        };
        let before = all.clone();
        for name in BY_WORKSITE {
            if let Some(Value::Object(set)) = all.get_mut(name) {
                change(set);
            }
        }
        if all == before {
            let after = version(raw.as_deref());
            return Ok(Before { raw, after });
        }
        let mut text = serde_json::to_string_pretty(&all).map_err(broken)?;
        text.push('\n');
        replace_file(&self.path, &text).map_err(ApiError::unavailable)?;
        let after = self.look(&mut last).version;
        Ok(Before { raw, after })
    }

    /// Takes that back, unless somebody changed the file since.
    pub fn put_back(&self, before: Before) -> Result<(), String> {
        let _last = self.lock();
        let now = raw(&self.path)?;
        if now == before.raw || version(now.as_deref()) != before.after {
            return Ok(());
        }
        match before.raw {
            Some(text) => replace_file(&self.path, &text),
            None => std::fs::remove_file(&self.path)
                .map_err(|e| format!("remove {}: {e}", self.path.display())),
        }
    }
}

fn version(raw: Option<&str>) -> String {
    let mut hasher = DefaultHasher::new();
    raw.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Leaves out what says nothing: what is not set, and a worksite with nothing set.
fn tidy(value: Value) -> Value {
    let Value::Object(all) = value else {
        return value;
    };
    let kept = all.into_iter().map(|(name, value)| (name, tidy(value)));
    let says_nothing =
        |value: &Value| value.is_null() || value.as_object().is_some_and(Map::is_empty);
    Value::Object(kept.filter(|(_, value)| !says_nothing(value)).collect())
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
