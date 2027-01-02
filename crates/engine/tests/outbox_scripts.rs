//! The scripts that send a text, played against a stand-in for `gh` that keeps what was published in a folder of the
//! test. What it can answer was seen on GitHub itself (decision 140).

use hopper_engine::skills::OUTBOX_SCRIPTS;
use hopper_rig::Apart;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `$there` has the draft or review in `review`, its remarks and answers in `said`, and the comments and the release as
/// they are. `$breaks` is the call that gets no answer, and with `-done` it did its work before that.
const GH: &str = r##"#!/bin/sh
all="$*"
out() { case $breaks in "$1") echo "unexpected EOF" >&2; exit 1 ;; esac; }
late() { out "$1-done"; }
# What `--jq` would do with the answer.
answer() {
  filter=.
  while [ $# -gt 0 ]; do [ "$1" = --jq ] && filter=$2; shift; done
  jq -r "$filter"
}
file() {
  while [ $# -gt 0 ]; do [ "$1" = --input ] && cat "$2"; [ "$1" = --notes-file ] && cat "$2"; shift; done
}
echo "$all" >> "$there/calls"
[ "$breaks" = offline ] && { echo "connection refused" >&2; exit 1; }
[ -e "$there/cut" ] && { echo "connection refused" >&2; exit 1; }
case $all in
  *"-X DELETE"*) rm "$there/review" "$there/said" ;;
  *graphql*)
    out answer
    cat > "$there/one"
    jq -e '.variables.to == "gone"' "$there/one" > /dev/null && { echo "Could not resolve (HTTP 200)" >&2; exit 1; }
    jq -c '{to: .variables.to, body: .variables.text}' "$there/one" >> "$there/said" ;;
  *"/events"*)
    out submit
    [ "$breaks" = submit-cut ] && { touch "$there/cut"; exit 1; }
    event=${all##*event=}; event=${event%% *}
    case $event in APPROVE) state=APPROVED ;; *) state=${event}ED ;; esac
    jq -c --arg state "$state" '.state = $state' "$there/review" > "$there/new" && mv "$there/new" "$there/review"
    late submit
    echo '{"html_url": "https://git.example/review"}' | answer "$@" ;;
  *"/comments?per_page"*) jq -s . "$there/said" ;;
  *"/reviews --input"*)
    file "$@" > "$there/wanted"
    jq -e '.comments[]? | select(.path == "gone")' "$there/wanted" > /dev/null &&
      { echo '{"message": "Line could not be resolved"}'; echo "HTTP 422" >&2; exit 1; }
    jq -c '{id: 7, node_id: "D_7", state: "PENDING", body}' "$there/wanted" > "$there/review"
    jq -c '.comments[]?' "$there/wanted" > "$there/said"
    jq -c .commit_id "$there/wanted" > "$there/commit"
    cat "$there/review" ;;
  *"/reviews --jq"*) { [ -e "$there/review" ] && cat "$there/review"; } | jq -s . | answer "$@" ;;
  *"/reviews/7 --jq"*) answer "$@" < "$there/review" ;;
  "api user"*) echo '{"login": "sam"}' | answer "$@" ;;
  *"body=@text.md"*)
    out comment
    [ "$breaks" = refused ] && { echo "gh: Not Found (HTTP 404)" >&2; exit 1; }
    jq -nc --rawfile body text.md '{user: {login: "sam"}, body: $body}' >> "$there/comments"
    late comment
    echo '{"html_url": "https://git.example/comment"}' | answer "$@" ;;
  *"/comments?since"*) cat "$there/comments" 2> /dev/null | jq -s . ;;
  "release create"*)
    out release
    [ -e "$there/release" ] && { echo "a release with the same tag name already exists" >&2; exit 1; }
    file "$@" > "$there/release"
    late release
    echo https://git.example/release ;;
  "release view"*)
    [ -e "$there/release" ] || { echo "release not found" >&2; exit 1; }
    jq -n --rawfile body "$there/release" '{body: $body}' | answer "$@" ;;
  *) echo "the stand-in does not know: $all" >&2; exit 9 ;;
esac
"##;

/// A folder for one test, with the stand-in and what it keeps.
struct Host {
    folder: PathBuf,
    apart: Apart,
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Host {
    fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("scripts-{}-{n}", std::process::id()));
        for name in ["bin", "there"] {
            fs::create_dir_all(folder.join(name)).expect("a folder");
        }
        let gh = folder.join("bin/gh");
        fs::write(&gh, GH).expect("write");
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).expect("can be run");
        // Nobody has to wait for a stand-in.
        let sleep = folder.join("bin/sleep");
        fs::write(&sleep, "#!/bin/sh\n").expect("write");
        fs::set_permissions(&sleep, fs::Permissions::from_mode(0o755)).expect("can be run");
        let apart = Apart::new(&[&folder], &folder.join("hopper"), &[]);
        let path = format!("{}:{}", folder.join("bin").display(), apart.vars()["PATH"]);
        let there = folder.join("there").display().to_string();
        let apart = apart.with(&[("PATH", &path), ("there", &there)]);
        Self { folder, apart }
    }

    /// Sends a text with one of the scripts, as the server would. Answers with its exit code and all that it printed.
    fn sends(&self, name: &str, first: &str, input: &str, breaks: &str) -> (i32, String) {
        let script = OUTBOX_SCRIPTS.iter().find(|(one, _)| *one == name);
        let command = format!("{first}\n{}", script.expect("a script").1);
        let work = self.folder.join("work");
        fs::create_dir(&work).expect("an empty folder");
        let mut shell = self.apart.command("/bin/sh");
        let shell = shell.args(["-c", &command]).env("breaks", breaks);
        let shell = shell.current_dir(&work).stdin(Stdio::piped());
        let started = shell.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let mut started = started.expect("starts");
        let mut to = started.stdin.take().expect("its input");
        to.write_all(input.as_bytes()).expect("write");
        drop(to);
        let ended = started.wait_with_output().expect("ends");
        fs::remove_dir_all(&work).expect("remove");
        let _ = fs::remove_file(self.folder.join("there/cut"));
        let said = [ended.stdout, ended.stderr].concat();
        let said = String::from_utf8(said).expect("text");
        assert!(!said.contains("does not know"), "{said}");
        (ended.status.code().expect("a code"), said)
    }

    /// What is there now, one value to a line.
    fn there(&self, name: &str) -> Vec<Value> {
        let text = fs::read_to_string(self.folder.join("there").join(name)).unwrap_or_default();
        let lines = text.lines();
        lines
            .map(|line| serde_json::from_str(line).expect("JSON"))
            .collect()
    }

    fn published(&self) -> bool {
        self.there("review")
            .iter()
            .any(|one| one["state"] != "PENDING")
    }
}

const PULL: &str = "pull=repos/o/r/pulls/63 event=COMMENT";

fn review() -> String {
    json!({"commit": "abc", "text": "Thanks.", "remarks": [
        {"path": "a.py", "side": "now", "first": 3, "last": 5, "text": "Why?"},
        {"path": "a.py", "side": "before", "first": 9, "last": 9, "text": "Good."},
        {"answers": "PRRT_1", "text": "It's \"done\"\nnow."},
    ]})
    .to_string()
}

#[test]
fn a_review_with_answers_goes_out_as_one() {
    let host = Host::new();
    let (code, said) = host.sends("github-review.sh", PULL, &review(), "");
    assert_eq!((code, said.trim()), (0, "https://git.example/review"));
    assert!(host.published());
    assert_eq!(host.there("review")[0]["body"], "Thanks.");
    assert_eq!(host.there("commit"), [json!("abc")]);
    assert_eq!(
        host.there("said"),
        [
            json!({"path": "a.py", "side": "RIGHT", "line": 5, "body": "Why?", "start_side": "RIGHT", "start_line": 3}),
            json!({"path": "a.py", "side": "LEFT", "line": 9, "body": "Good."}),
            json!({"to": "PRRT_1", "body": "It's \"done\"\nnow."}),
        ]
    );
}

#[test]
fn a_review_without_remarks_comes_as_plain_text() {
    let host = Host::new();
    let first = "pull=repos/o/r/pulls/63 event=APPROVE";
    let (code, said) = host.sends("github-review.sh", first, "Fine by me.\n\nThanks.", "");
    assert_eq!(code, 0, "{said}");
    let review = &host.there("review")[0];
    assert_eq!(review["body"], "Fine by me.\n\nThanks.");
    assert_eq!(review["state"], "APPROVED");
}

#[test]
fn a_review_says_truly_whether_it_went_out() {
    for (breaks, code, is_there) in [
        ("offline", 1, false),
        ("answer", 1, false),
        ("submit", 1, false),
        ("submit-done", 0, true),
        ("submit-cut", 75, false),
    ] {
        let host = Host::new();
        let (ended, said) = host.sends("github-review.sh", PULL, &review(), breaks);
        assert_eq!(
            (ended, host.published()),
            (code, is_there),
            "{breaks}: {said}"
        );
        // What was left behind is no hindrance when it is sent again.
        if !is_there {
            let (ended, said) = host.sends("github-review.sh", PULL, &review(), "");
            assert_eq!((ended, host.published()), (0, true), "{breaks}: {said}");
            assert_eq!(host.there("said").len(), 3);
        }
    }
    for wrong in [
        json!({"path": "gone", "side": "now", "first": 1, "last": 1, "text": "x"}),
        json!({"answers": "gone", "text": "x"}),
    ] {
        let host = Host::new();
        let input = json!({"commit": "abc", "text": "", "remarks": [wrong]}).to_string();
        let (ended, said) = host.sends("github-review.sh", PULL, &input, "");
        assert_eq!((ended, host.there("review").len()), (1, 0), "{said}");
    }
}

#[test]
fn a_draft_of_the_persons_own_stays() {
    let host = Host::new();
    let draft = json!({"id": 7, "node_id": "D_7", "state": "PENDING", "body": "My own."});
    fs::write(host.folder.join("there/review"), draft.to_string()).expect("write");
    fs::write(host.folder.join("there/said"), "").expect("write");
    let (code, said) = host.sends("github-review.sh", PULL, &review(), "");
    assert!(
        code == 1 && said.contains("You have begun a review there yourself"),
        "{said}"
    );
    assert_eq!(host.there("review"), [draft]);
}

#[test]
fn a_comment_says_truly_whether_it_went_out() {
    let first = "comments=repos/o/r/issues/57/comments";
    for (breaks, code, count) in [
        ("", 0, 1),
        ("comment-done", 0, 1),
        ("comment", 75, 0),
        ("refused", 1, 0),
        ("offline", 1, 0),
    ] {
        let host = Host::new();
        let (ended, said) = host.sends("github-comment.sh", first, "It's \"fixed\".", breaks);
        let there = host.there("comments");
        assert_eq!((ended, there.len()), (code, count), "{breaks}: {said}");
        assert!(there.iter().all(|one| one["body"] == "It's \"fixed\"."));
    }
}

#[test]
fn a_release_says_truly_whether_it_went_out() {
    let first = "repo=o/r tag=v1.2.0 title='1.2.0'";
    let notes = "Reminders come once.\n\nThanks.";
    let path = |host: &Host| host.folder.join("there/release");
    for (breaks, code, is_there) in [
        ("", 0, true),
        ("release-done", 0, true),
        ("release", 1, false),
        ("offline", 75, false),
    ] {
        let host = Host::new();
        let (ended, said) = host.sends("github-release.sh", first, notes, breaks);
        assert_eq!(
            (ended, path(&host).exists()),
            (code, is_there),
            "{breaks}: {said}"
        );
    }
    let host = Host::new();
    fs::write(path(&host), "Older notes.").expect("write");
    let (code, said) = host.sends("github-release.sh", first, notes, "");
    assert!(
        code == 1 && said.contains("already, with other notes"),
        "{said}"
    );
}
