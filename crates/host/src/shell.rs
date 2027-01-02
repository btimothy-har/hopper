//! The environment that the person's own shell sets up.
//!
//! A server that starts at login knows little more than `HOME`. The tools an agent needs are on the `PATH` that the
//! person's shell files build, so the shell is run once to ask for it. Agents then start without a shell, and nothing in
//! those files can hold one up.

use crate::git::without_recording;
use crate::run::{CommandRunner, RunOptions};
use hopper_domain::printable_line;
use std::time::Duration;

/// Slow shell files take a second or two. One that waits for an answer never ends.
const LIMIT: Duration = Duration::from_secs(20);

/// Shell files may print whatever they like, so the environment is what stands between two of these.
const MARK: &str = "---hopper-environment---";

/// Asks `shell`, which is the person's `SHELL`, as a login shell and an interactive one: people set their `PATH` in the
/// files of either.
///
/// The error says why there is no answer, in words for the person.
pub fn environment(
    runner: &dyn CommandRunner,
    shell: &str,
) -> Result<Vec<(String, String)>, String> {
    environment_within(runner, shell, LIMIT)
}

fn environment_within(
    runner: &dyn CommandRunner,
    shell: &str,
    limit: Duration,
) -> Result<Vec<(String, String)>, String> {
    // Every shell in use reads this alike, fish included.
    let script = format!("echo; echo {MARK}; /usr/bin/env -0; echo {MARK}");
    let options = RunOptions {
        timeout: Some(limit),
        ..Default::default()
    };
    let out = runner.run(shell, &["-l", "-i", "-c", &script], options);
    // Between the first mark and the last, since a variable may hold one too. The exit code says nothing: it can come
    // from the person's files.
    let found = out.stdout.split_once(MARK);
    let Some((found, _)) = found.and_then(|(_, rest)| rest.rsplit_once(MARK)) else {
        let said = out
            .stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty());
        let said: String = printable_line(said.unwrap_or("it said nothing"))
            .chars()
            .take(200)
            .collect();
        return Err(format!(
            "{} did not tell its environment (exit {}): {said}. Check that `{} -l -i -c true` ends by itself",
            printable_line(shell),
            out.code,
            printable_line(shell)
        ));
    };
    let env = found
        .trim_start_matches(['\r', '\n'])
        .split('\0')
        .filter_map(|entry| entry.split_once('='))
        .filter(|(name, _)| belongs_to_the_person(name))
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    Ok(without_recording(env.collect()))
}

/// Whether a variable is the person's, and not about the shell that was asked, a terminal, or Hopper itself.
fn belongs_to_the_person(name: &str) -> bool {
    let of_the_shell = ["_", "PWD", "OLDPWD", "SHLVL", "GIT_TERMINAL_PROMPT"];
    let of_a_terminal = ["TERM", "COLORTERM", "LINES", "COLUMNS"];
    !name.is_empty()
        && !of_the_shell.contains(&name)
        && !of_a_terminal.contains(&name)
        && !name.starts_with("TERM_")
        && !name.starts_with("HC_")
        && !name.starts_with("HOPPER_")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::SystemRunner;
    use crate::test_folder::Folder;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    /// A shell that reads `files` first, as a real one reads the person's.
    fn shell(folder: &Folder, files: &str) -> String {
        let path = folder.0.join("shell");
        let text = format!("#!/bin/sh\n{files}\nshift 3\neval \"$1\"\n");
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_owned()
    }

    fn get<'a>(env: &'a [(String, String)], name: &str) -> Option<&'a str> {
        let found = env.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    #[test]
    fn what_the_shell_files_set_is_found_whatever_they_print() {
        let folder = Folder::new("shell");
        let files = "echo Welcome=back; printf 'no newline'; export TOOLS=/opt/tools\n\
                     export LINES_OF='one\ntwo=2'; export HOPPER_KEY=k TERM=dumb HC_PANE=1";
        let env = environment(&SystemRunner, &shell(&folder, files)).unwrap();
        assert_eq!(get(&env, "TOOLS"), Some("/opt/tools"));
        assert_eq!(get(&env, "LINES_OF"), Some("one\ntwo=2"));
        assert!(get(&env, "PATH").is_some());
        for name in ["Welcome", "HOPPER_KEY", "TERM", "HC_PANE", "PWD", "_"] {
            assert_eq!(get(&env, name), None, "{name}");
        }
    }

    /// The server has them when a session started it.
    #[test]
    fn what_has_git_record_a_session_is_left_out_and_the_persons_own_settings_stay() {
        let set = |settings: &[(&str, &str)]| {
            let count = format!("export GIT_CONFIG_COUNT={}\n", settings.len());
            let each = (0..).zip(settings).map(|(at, (key, value))| {
                format!("export GIT_CONFIG_KEY_{at}={key} GIT_CONFIG_VALUE_{at}={value}\n")
            });
            count + &each.collect::<String>()
        };
        let ours = ("hook.hopper-post-checkout.command", "record");
        let event = ("hook.hopper-post-checkout.event", "post-checkout");
        let theirs = ("user.name", "Nora");
        for (settings, expected) in [
            (&[theirs, ours, event][..], &[theirs][..]),
            (&[ours, theirs, event], &[theirs]),
            (&[ours, event], &[]),
            (&[theirs], &[theirs]),
        ] {
            let folder = Folder::new("shell-recording");
            let env = environment(&SystemRunner, &shell(&folder, &set(settings))).unwrap();
            let count = (!expected.is_empty()).then(|| expected.len().to_string());
            assert_eq!(get(&env, "GIT_CONFIG_COUNT"), count.as_deref());
            let names = env
                .iter()
                .filter(|(name, _)| name.starts_with("GIT_CONFIG_"));
            assert_eq!(
                names.count(),
                2 * expected.len() + usize::from(count.is_some())
            );
            for (at, (key, value)) in expected.iter().enumerate() {
                assert_eq!(get(&env, &format!("GIT_CONFIG_KEY_{at}")), Some(*key));
                assert_eq!(get(&env, &format!("GIT_CONFIG_VALUE_{at}")), Some(*value));
            }
        }
    }

    /// dash exports `_`, the last word of the command before, and that is the mark.
    #[test]
    fn a_variable_that_holds_the_mark_cuts_nothing_off() {
        let folder = Folder::new("shell-mark");
        let files = format!("export AN_EARLY_ONE={MARK} ZZ_LATE=there A_THIRD={MARK}");
        let env = environment(&SystemRunner, &shell(&folder, &files)).unwrap();
        assert_eq!(get(&env, "AN_EARLY_ONE"), Some(MARK));
        assert_eq!(get(&env, "A_THIRD"), Some(MARK));
        assert_eq!(get(&env, "ZZ_LATE"), Some("there"));
        assert!(get(&env, "PATH").is_some());
    }

    #[test]
    fn a_shell_that_waits_or_fails_is_named() {
        let folder = Folder::new("shell-bad");
        let limit = Duration::from_millis(300);
        let waits = environment_within(&SystemRunner, &shell(&folder, "sleep 30"), limit);
        assert!(waits.unwrap_err().contains("timed out after 300 ms"));
        let fails = shell(&folder, "echo broken >&2; exit 4");
        let error = environment(&SystemRunner, &fails).unwrap_err();
        assert!(error.contains("(exit 4): broken"), "{error}");
        let missing = environment(&SystemRunner, "/no/such/shell").unwrap_err();
        assert!(missing.contains("(exit 127)"), "{missing}");
    }

    #[test]
    fn the_shells_on_this_machine_answer() {
        for shell in [
            "/bin/sh",
            "/bin/dash",
            "/bin/bash",
            "/bin/zsh",
            "/usr/bin/fish",
        ] {
            if fs::exists(shell).unwrap() {
                let env = environment(&SystemRunner, shell).unwrap();
                assert!(get(&env, "PATH").is_some(), "{shell}");
            }
        }
    }
}
