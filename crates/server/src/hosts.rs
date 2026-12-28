//! Which names the server answers to. A page on another site can make a browser ask this server under that site's own
//! name, so a name nobody allowed is refused before anything else happens.

use crate::answer::ApiError;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};

/// What a browser is shown under a name that is not allowed. The web app is refused too, so this page stands alone.
const REFUSED: &str = "<!doctype html>
<html lang=\"en\">
<meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width\">
<title>Hopper does not answer to this name</title>
<h1>Hopper does not answer to this name</h1>
<p>Allow the name in this page's address first, in one of two ways:</p>
<ul>
<li>On the machine that Hopper runs on, run <code>hopper link ADDRESS</code>, with this page's address as ADDRESS,
such as <code>https://box.example.net</code>. It allows the name and prints a link that signs this browser in.</li>
<li>In a browser that Hopper already answers, open Settings, then Upkeep, and add the name there.</li>
</ul>
<p>Then load this page again.</p>
</html>
";

/// The names that count without anybody allowing them.
const OWN: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

/// Whether a text is a bare host name or address.
pub(crate) fn is_name(raw: &str) -> bool {
    !raw.is_empty()
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

/// The name in a `Host` header or an origin's authority, without the port, in lower case.
fn name(authority: &str) -> Option<String> {
    let (name, port) = match authority.strip_prefix('[') {
        Some(rest) => {
            let (name, port) = rest.split_once(']')?;
            (name, port)
        }
        None => match authority.find(':') {
            Some(at) => authority.split_at(at),
            None => (authority, ""),
        },
    };
    let port_is_fine = port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()));
    port_is_fine.then(|| name.trim_end_matches('.').to_ascii_lowercase())
}

fn counts(name: &str, listed: &[String]) -> bool {
    OWN.contains(&name)
        || listed
            .iter()
            .any(|h| h.trim_end_matches('.').eq_ignore_ascii_case(name))
}

/// Refuses a request under a name that is neither this machine's own nor listed.
pub(crate) fn check(headers: &HeaderMap, listed: &[String]) -> Result<(), ApiError> {
    let mut hosts = headers.get_all(header::HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return Err(ApiError::invalid("a request names one host"));
    };
    match host.to_str().ok().and_then(name) {
        Some(name) if counts(&name, listed) => Ok(()),
        _ => Err(ApiError::forbidden(
            "this server does not answer to that host name: add it on Hopper's settings page, or run \
             `hopper link ADDRESS` on the machine",
        )),
    }
}

/// The refusal as whoever asked can read it: a page for a browser that asks for one, and otherwise the error.
pub(crate) fn refusal(headers: &HeaderMap, refused: ApiError) -> Response {
    let wants_page = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("text/html"));
    if wants_page && refused.status() == StatusCode::FORBIDDEN {
        return (StatusCode::FORBIDDEN, Html(REFUSED)).into_response();
    }
    refused.into_response()
}

/// The name to add to `listed`, so that requests for `address` are answered. `None` when they are already.
pub fn name_to_allow(address: &str, listed: &[String]) -> Result<Option<String>, String> {
    let authority = address
        .split_once("://")
        .map_or(address, |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    match name(authority) {
        Some(name) if counts(&name, listed) => Ok(None),
        Some(name) if is_name(&name) => Ok(Some(name)),
        _ => Err(format!(
            "Hopper cannot be reached under {address}: give the address with a host name, such as \
             https://box.example.net"
        )),
    }
}

/// Refuses a write that a browser sends for another site. The cookie alone does not show which page asked.
///
/// A browser that says how the page's address relates to the one it asks has seen both itself, and no page can set that
/// header. So it decides alone, whatever a proxy made of the host. Browsers leave it out over plain HTTP to another
/// machine. Then the page's address has to be the one that was asked, which a proxy that changes the host breaks. A page
/// that points its own name here passes that, and is refused by its name, in [`Hosts::check`].
pub(crate) fn check_same_origin(headers: &HeaderMap) -> Result<(), ApiError> {
    let mut sites = headers.get_all("sec-fetch-site").iter().peekable();
    let is_own = if sites.peek().is_some() {
        sites.all(|site| site.as_bytes() == b"same-origin")
    } else {
        let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
        // The scheme may differ from ours, since a proxy in front may speak HTTPS.
        let page = text(header::ORIGIN).and_then(|origin| origin.split_once("://"));
        page.zip(text(header::HOST))
            .is_some_and(|((_, page), host)| page.eq_ignore_ascii_case(host))
    };
    if is_own {
        return Ok(());
    }
    Err(ApiError::forbidden(
        "a write from a browser has to come from Hopper's own page",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.append(*name, HeaderValue::from_str(value).expect("a value"));
        }
        headers
    }

    #[test]
    fn only_local_and_allowed_names_are_answered() {
        let listed = ["Box.Example.net".to_owned()];
        let ok = |host: &str| check(&headers(&[("host", host)]), &listed).is_ok();
        for host in [
            "localhost",
            "LOCALHOST:7430",
            "127.0.0.1:1",
            "[::1]:7430",
            "[::1]",
            "box.example.net",
            "box.example.net.:443",
        ] {
            assert!(ok(host), "{host}");
        }
        for host in [
            "",
            "example.net",
            "evil.box.example.net",
            "localhost.example.net",
            "127.0.0.1.example.net",
            "localhost:80@example.net",
            "[::1",
            "10.0.0.1",
        ] {
            assert!(!ok(host), "{host}");
        }
        assert!(check(&headers(&[]), &listed).is_err());
        let two = headers(&[("host", "localhost"), ("host", "example.net")]);
        assert!(check(&two, &listed).is_err());
    }

    #[test]
    fn a_browser_write_comes_from_our_own_page() {
        let host = ("host", "box.example.net");
        for (sent, expected) in [
            (vec![("origin", "http://box.example.net")], true),
            (vec![("origin", "https://box.example.net")], true),
            (vec![("sec-fetch-site", "same-origin")], true),
            (vec![], false),
            (vec![("origin", "null")], false),
            (vec![("origin", "http://box.example.net:81")], false),
            (vec![("origin", "https://example.net")], false),
            (
                vec![
                    ("origin", "https://box.example.net"),
                    ("sec-fetch-site", "same-site"),
                ],
                false,
            ),
        ] {
            let all: Vec<_> = sent.iter().copied().chain([host]).collect();
            let answer = check_same_origin(&headers(&all)).is_ok();
            assert_eq!(answer, expected, "{sent:?}");
        }
    }

    #[test]
    fn a_proxy_may_change_the_host_and_another_site_still_cannot_write() {
        let page = "https://box.example.net:8443";
        for (proxy, host) in [
            ("keeps the host", "box.example.net:8443"),
            ("rewrites the host", "127.0.0.1:7430"),
            ("drops the port", "box.example.net"),
            ("adds a port", "box.example.net:443"),
        ] {
            for (origin, site, expected) in [
                (page, Some("same-origin"), true),
                // The same site on another port or under another name, and a site of somebody else.
                ("https://box.example.net:9000", Some("same-site"), false),
                ("https://other.example.net", Some("same-site"), false),
                ("https://evil.example", Some("cross-site"), false),
                ("null", Some("cross-site"), false),
                (page, Some("none"), false),
                (page, Some("same-origin, cross-site"), false),
                // A browser says no site over plain HTTP, also to a page that points its own name here.
                ("http://evil.example", None, false),
                ("https://box.example.net:9000", None, false),
            ] {
                let mut sent = vec![("host", host), ("origin", origin)];
                sent.extend(site.map(|site| ("sec-fetch-site", site)));
                let answer = check_same_origin(&headers(&sent)).is_ok();
                assert_eq!(answer, expected, "a proxy that {proxy}: {sent:?}");
            }
        }
        let twice = [
            ("host", "127.0.0.1:7430"),
            ("sec-fetch-site", "same-origin"),
            ("sec-fetch-site", "cross-site"),
        ];
        assert!(check_same_origin(&headers(&twice)).is_err());
    }

    #[test]
    fn a_setting_is_a_bare_name() {
        assert!(is_name("box.example.net") && is_name("100.64.0.1"));
        for bad in ["", "https://box", "box:443", "box/path", "a b"] {
            assert!(!is_name(bad), "{bad}");
        }
    }
}
