//! Hides keys in a text before it is kept or shown: those that are known, those of a known form, and values beside a
//! name that says what they are. One of an unknown form with no such name beside it gets through.

/// What stands in the place of a key.
pub const HIDDEN: &str = "[hidden]";

/// How keys of well-known services begin.
const BEGINNINGS: [&str; 22] = [
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "whsec_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxs-",
    "AKIA",
    "ASIA",
    "AIza",
    "npm_",
    "hf_",
];
/// As short as a key of a known form may be, its beginning included.
const SHORTEST: usize = 16;

/// Wherever one of these stands in a name, its value is a key, and nothing else in the name changes that. `auth` and
/// `cred` are strong too, and have a rule of their own, since `author` and `credit` say nothing of a key.
const STRONG: [&str; 7] = [
    "secret",
    "password",
    "passwd",
    "passphrase",
    "pwd",
    "token",
    "private",
];
/// A word of a name that is one of these, or ends with one, says that the value is a key.
const WEAK: [&str; 4] = ["key", "keys", "pass", "pw"];
/// The same, for what is too short to look for at the end of a word.
const WEAK_ALONE: [&str; 3] = ["pat", "psk", "jwt"];
/// Words that end like a weak one and are none.
const OTHERS: [&str; 7] = [
    "bypass", "compass", "monkey", "hotkey", "turkey", "hockey", "donkey",
];
/// What a name with a weak word ends with when its value is no key, such as `SSH_KEY_PATH`.
const ABOUT: [&str; 18] = [
    "count", "limit", "length", "size", "total", "used", "usage", "file", "path", "dir", "type",
    "name", "id", "ttl", "timeout", "expires", "expiry", "columns",
];

/// Whether the name of a variable, a field or an option says that its value is a key. It is a guess that leans one way:
/// a value that is hidden for nothing costs less than a key that is shown.
pub fn names_a_key(name: &str) -> bool {
    // The folders of a shell. Hidden wherever they turn up, they would take the paths out of a whole record.
    if name == "PWD" || name == "OLDPWD" {
        return false;
    }
    let words = words(name);
    let is_strong = |word: &String| {
        STRONG.iter().any(|strong| word.contains(strong))
            || word
                .replace("authoriz", "auth")
                .replace("author", "")
                .contains("auth")
            || word.contains("credential")
            || word.ends_with("cred")
            || word.ends_with("creds")
    };
    let is_weak = |word: &String| {
        let word = word.as_str();
        WEAK_ALONE.contains(&word)
            || WEAK.iter().any(|weak| word.ends_with(weak)) && !OTHERS.contains(&word)
    };
    let is_about = words
        .last()
        .is_some_and(|last| ABOUT.contains(&last.as_str()));
    words.iter().any(is_strong) || !is_about && words.iter().any(is_weak)
}

/// Whether `value` is a key, going by the name it has. A number is left alone, such as a count of tokens, or of tests
/// that passed. Nothing is counted in passwords and secrets, so a number there is one.
pub fn is_a_key(name: &str, value: &str) -> bool {
    let is_number = value.chars().all(is_digit);
    let never_counts = |word: &String| {
        ["password", "passwd", "passphrase", "secret", "pwd"]
            .iter()
            .any(|one| word.contains(one))
    };
    names_a_key(name) && (!is_number || words(name).iter().any(never_counts))
}

/// `openaiApiKey`, `OPENAI_API_KEY` and `openai-api-key` have the same words.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut was_small = false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() || (c.is_ascii_uppercase() && was_small) {
            words.push(String::new());
        }
        if c.is_ascii_alphanumeric() {
            words
                .last_mut()
                .expect("one word")
                .push(c.to_ascii_lowercase());
        }
        was_small = c.is_ascii_lowercase() || c.is_ascii_digit();
    }
    words.retain(|word| !word.is_empty());
    words
}

/// `known` are values that are keys whatever they look like.
pub fn hide(text: &str, known: &[String]) -> String {
    let mut text = text.to_owned();
    let mut known: Vec<&String> = known.iter().filter(|value| value.len() >= 8).collect();
    // One may begin with another.
    known.sort_by_key(|value| std::cmp::Reverse(value.len()));
    for value in known {
        text = text.replace(value.as_str(), HIDDEN);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut before = None;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        // A key starts where a word does.
        let found = match before {
            Some(b) if is_of_name(b) => None,
            _ => key_block(rest)
                .or_else(|| known_form(rest))
                .or_else(|| named(rest)),
        };
        let found = found.or_else(|| in_address(rest));
        if let Some((kept, hidden)) = found.filter(|(_, hidden)| *hidden > 0) {
            out.push_str(&rest[..kept]);
            out.push_str(HIDDEN);
            at += kept + hidden;
            before = None;
        } else {
            out.push(c);
            at += c.len_utf8();
            before = Some(c);
        }
    }
    out
}

/// How much to keep, and how much after it to hide.
type Found = Option<(usize, usize)>;

fn is_of_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_of_key(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_-.+/=~".contains(c)
}

fn length(text: &str, is_in: impl Fn(char) -> bool) -> usize {
    text.find(|c| !is_in(c)).unwrap_or(text.len())
}

/// A private key as files hold it. One whose end was cut off is hidden up to the end of the text.
fn key_block(text: &str) -> Found {
    let head = text.strip_prefix("-----BEGIN ")?;
    let (name, _) = head.split_once("-----")?;
    if !name.ends_with("PRIVATE KEY") && !name.ends_with("PRIVATE KEY BLOCK") {
        return None;
    }
    let end = format!("-----END {name}-----");
    let whole = text.find(&end).map_or(text.len(), |at| at + end.len());
    Some((0, whole))
}

fn known_form(text: &str) -> Found {
    let begins = BEGINNINGS.iter().any(|start| text.starts_with(start));
    if begins || text.starts_with("eyJ") {
        let whole = length(text, |c| is_of_key(c) && c != '/' && c != '=');
        // A web token has three parts, and the first is JSON.
        let is_key = begins || text[..whole].matches('.').count() == 2;
        return (is_key && whole >= SHORTEST).then_some((0, whole));
    }
    for scheme in ["Bearer ", "bearer ", "Basic "] {
        if let Some(rest) = text.strip_prefix(scheme) {
            let long = length(rest, is_of_key);
            let is_key = long >= SHORTEST || (long >= 8 && rest[..long].contains(is_digit));
            return is_key.then_some((scheme.len(), long));
        }
    }
    None
}

/// The password in `https://name:password@host`.
fn in_address(text: &str) -> Found {
    let rest = text.strip_prefix("://")?;
    let end = length(rest, |c| !c.is_whitespace() && !"/\"'`<>".contains(c));
    let (person, _) = rest[..end].rsplit_once('@')?;
    let (name, password) = person.split_once(':')?;
    let is_variable = password.starts_with(['$', '{']);
    (!is_variable).then_some((3 + name.len() + 1, password.len()))
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// How long a value is whose quote opened behind so many escapes. Behind more of them, a quote is part of the value.
fn quoted(text: &str, mark: char, escapes: usize) -> usize {
    let mut before = 0;
    for (at, c) in text.char_indices() {
        match c {
            '\n' => return at,
            '\\' => before += 1,
            c if c == mark && before <= escapes => return at - before,
            _ => before = 0,
        }
    }
    text.len()
}

/// `NAME=value`, `name: value`, `"name": "value"` and `--name value`, where the name says that it is a key.
fn named(text: &str) -> Found {
    // A long line of dashes is not looked through again from each of them.
    if text.starts_with("---") {
        return None;
    }
    let is_option = text.starts_with("--");
    let start = if is_option { 2 } else { 0 };
    let name = &text[start..][..length(&text[start..], |c| is_of_name(c) || c == '-')];
    if name.starts_with('-') || !names_a_key(name) {
        return None;
    }
    let mut at = start + name.len();
    // Quotes may be escaped, once or more often, in a text inside another.
    let quotes = |text: &str| {
        let escapes = length(text, |c| c == '\\');
        text[escapes..]
            .starts_with(['"', '\'', '`'])
            .then_some(escapes + 1)
    };
    at += quotes(&text[at..]).unwrap_or(0);
    let gap = length(&text[at..], |c| c == ' ' || c == '\t');
    let sign = text[at + gap..].chars().next();
    let is_shell = gap == 0 && sign == Some('=');
    match sign {
        Some(':' | '=') => at += gap + 1,
        _ if is_option && gap > 0 => {}
        _ => return None,
    }
    at += length(&text[at..], |c| c == ' ' || c == '\t');
    // What comes after a scheme is the key.
    for scheme in ["Bearer ", "bearer ", "Basic ", "Token ", "token "] {
        if text[at..].starts_with(scheme) {
            at += scheme.len();
        }
    }
    let rest = &text[at..];
    if let Some(quote) = quotes(rest) {
        let inner = &rest[quote..];
        let end = quoted(inner, rest[..quote].chars().last()?, quote - 1);
        let is_variable = inner.starts_with(['$', '{']);
        let is_key = end >= 4 && !is_variable && is_a_key(name, &inner[..end]);
        return is_key.then_some((at + quote, end));
    }
    // A variable as a shell sets it, or as `env` prints it, where anything but a space may be in the value.
    if is_shell && name.chars().all(|c| !c.is_ascii_lowercase()) {
        let end = length(rest, |c| !c.is_whitespace() && !"\"'`\\".contains(c));
        let is_key = end > 0 && !rest.starts_with('$') && is_a_key(name, &rest[..end]);
        return is_key.then_some((at, end));
    }
    let end = length(rest, |c| {
        !c.is_whitespace() && !"\"'`,;&|<>()[]{}\\$".contains(c)
    });
    let value = &rest[..end];
    // In code a name is followed by a type or another name as often as by a key.
    let is_key = end >= 4 && value.contains(is_digit)
        || is_option && end >= 4
        || end >= 8 && !value.contains("::") && !rest[end..].starts_with(['(', '<']);
    (is_key && is_a_key(name, value)).then_some((at, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None of these is a real key. They are put together here, so that no scanner takes this file for a leak.
    fn made_up(start: &str) -> String {
        format!("{start}{}", "Zq7".repeat(8))
    }

    fn is_hidden(text: &str, key: &str) {
        let said = hide(text, &[]);
        assert!(
            !said.contains(key) && said.contains(HIDDEN),
            "{text} -> {said}"
        );
    }

    #[test]
    fn keys_of_a_known_form_are_hidden_wherever_they_stand() {
        for start in BEGINNINGS {
            let key = made_up(start);
            for text in [
                key.clone(),
                format!("curl -u {key}: x"),
                format!("it is \"{key}\"."),
                format!("https://{key}@example.org/a"),
                format!("é={key}\nnext"),
            ] {
                is_hidden(&text, &key);
            }
        }
        let web = format!("eyJhbGciOi.{}.{}", made_up("eyJ"), made_up("x"));
        is_hidden(&format!("got {web} back"), &web);
        is_hidden(
            "-H 'Authorization: Bearer abcdefgh12345678'",
            "abcdefgh12345678",
        );
        is_hidden("Bearer abcdefgh1", "abcdefgh1");
        is_hidden("postgres://me:pass-word@host/db", "pass-word");
    }

    #[test]
    fn a_private_key_is_hidden_whole_also_without_its_end() {
        let kind = "OPENSSH PRIVATE KEY";
        let block = format!("-----BEGIN {kind}-----\nabc\ndef\n-----END {kind}-----");
        assert_eq!(hide(&format!("a\n{block}\nb"), &[]), "a\n[hidden]\nb");
        assert_eq!(hide(&block[..block.len() - 30], &[]), HIDDEN);
        let open = "-----BEGIN PUBLIC KEY-----\nabc";
        assert_eq!(hide(open, &[]), open);
    }

    #[test]
    fn a_value_beside_a_telling_name_is_hidden() {
        for (text, expected) in [
            ("X_TOKEN=abc make", "X_TOKEN=[hidden] make"),
            ("apiKey: qwertyuiop", "apiKey: [hidden]"),
            ("  api_key : \"a b c\"", "  api_key : \"[hidden]\""),
            (
                r#"{"apiKey":"abcd","a":1}"#,
                r#"{"apiKey":"[hidden]","a":1}"#,
            ),
            (r#"{\"apiKey\": \"abcd\"}"#, r#"{\"apiKey\": \"[hidden]\"}"#),
            ("password: hunter2", "password: [hidden]"),
            ("tool --token abcdef x", "tool --token [hidden] x"),
            ("?access_token=abcd1234&b=1", "?access_token=[hidden]&b=1"),
            (
                "Authorization: Basic YWJjZA==",
                "Authorization: Basic [hidden]",
            ),
        ] {
            assert_eq!(hide(text, &[]), expected);
        }
    }

    #[test]
    fn a_name_that_may_be_of_a_key_counts_as_one() {
        // A strong word hides wherever it stands, and a weak one as a word or at the end of one.
        let strong = "\
            VAULT_SECRET_ID secret_id API_TOKENS_PROD DOCKER_AUTH_CONFIG _auth \
            _authToken PGPASSWORD PASSWORD_FILE PASSWORD_2 PASSWORD_SALT \
            SECRET_KEY_BASE MYSQL_PWD MYSQLPWD OLD_PWD pwd UPLOAD_URL_SECRET \
            NAME_COM_API_TOKEN TOKEN_COUNT MAX_TOKENS tokens accessToken authtoken \
            client-secret TS_AUTHKEY NPM_AUTH oauth Authorization DB_CREDS GCP_CRED \
            CREDENTIALS_JSON SSH_PRIVATE_KEY_PATH privateKey AWS_SECRETKEY \
            SSH_AUTH_SOCK";
        let weak = "\
            key KEYS PASS DB_PW LDAP_BIND_PW dbpass accesskey DB_PASS SSHPASS \
            API_KEYS OPENAI_API_KEY OPENAI_KEY_PROD openaiApiKey x-api-key \
            FILE_ENCRYPTION_KEY URL_SIGNING_KEY MASTERKEY WIFI_PSK SESSION_JWT \
            GH_PAT";
        let neither = "\
            PWD OLDPWD SSH_KEY_PATH AWS_ACCESS_KEY_ID primary_key_columns KEYBOARD \
            monkey compass BYPASS HOTKEY author GIT_AUTHOR_NAME XAUTHORITY credit \
            HOPPER_REQUIRE_CORE PATH";
        for name in strong.split_whitespace().chain(weak.split_whitespace()) {
            assert!(names_a_key(name), "{name}");
            let said = hide(&format!("{name}=correct-horse-1 x"), &[]);
            assert_eq!(said, format!("{name}=[hidden] x"));
        }
        for name in neither.split_whitespace() {
            assert!(!names_a_key(name), "{name}");
        }
    }

    #[test]
    fn a_number_is_left_alone_but_for_a_password() {
        for text in [
            "MAX_TOKENS=4096",
            "tokens: 1234567890",
            "\"token_count\": \"4096\"",
            "PASS: 1234",
        ] {
            assert_eq!(hide(text, &[]), text);
        }
        assert_eq!(hide("DB_PASSWORD=12345678", &[]), "DB_PASSWORD=[hidden]");
        assert!(is_a_key("MYSQL_PWD", "1234") && !is_a_key("MAX_TOKENS", "4096"));
    }

    #[test]
    fn a_value_is_hidden_up_to_its_end() {
        for (text, expected) in [
            (
                r#"{"password": "first\"rest-99"} x"#,
                r#"{"password": "[hidden]"} x"#,
            ),
            (
                r#"{\"password\": \"first\\\"rest-99\"} x"#,
                r#"{\"password\": \"[hidden]\"} x"#,
            ),
            ("API_KEYS=one-1,two;(3)$4 make", "API_KEYS=[hidden] make"),
            (
                "PGPASSWORD=correct-horse\nPWD=/work/repo",
                "PGPASSWORD=[hidden]\nPWD=/work/repo",
            ),
        ] {
            assert_eq!(hide(text, &[]), expected);
        }
    }

    #[test]
    fn what_is_known_is_hidden_whatever_it_looks_like() {
        let known = [
            "correct horse".to_owned(),
            "correct horse battery".to_owned(),
            "yes".to_owned(),
        ];
        let said = hide("correct horse battery, correct horse, yes", &known);
        assert_eq!(said, "[hidden], [hidden], yes");
    }

    #[test]
    fn ordinary_work_stays_readable() {
        for text in [
            "",
            "let token = next();",
            "fn key(name: &str) -> Option<Key>",
            "token: String,",
            "X_TOKEN=$OTHER curl -H \"Authorization: Bearer $X_TOKEN\"",
            "max_tokens: 4096",
            "key: value",
            "git diff 1d89dfa c815234 --stat",
            "cargo test -p hopper-domain task-token",
            "see https://example.org:8080/a@b",
            "the bearer of bad news",
            "é ü 你好",
        ] {
            assert_eq!(hide(text, &[]), text);
        }
    }
}
