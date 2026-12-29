// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A site kept in Sioul asked once from Sioul's own network door, when its
//! view refuses it (docs/sites.md, "A site that refuses the view"): the same
//! address, from the same connection, through the HTTP door (`http::agent`,
//! where the connection log writes its line), without the web engine. A site
//! that answers here while its view is refused refuses the engine (its
//! version, its network signature), not the connection. Only the address's
//! scheme, host, port and path go: never its query nor its fragment, never
//! the web engine's version; the answer's status and the protection service
//! that answered are read, its body never.

use crate::SyncError;
use crate::http::{Policy, Said};
use std::time::Duration;

/// What the site answered Sioul.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Checked {
    /// The answer's HTTP status: 200, 403…
    pub status: u16,
    /// The protection service that answered, when its marks name one
    /// (`service_of`), else "".
    pub service: String,
}

/// The agent of the check: HTTPS only, at a redirect too (plain HTTP to the
/// tests' stand-ins alone, as the places'); five redirects at most, as a
/// site's address often goes to its sign-in page; 15 s. An answer of 400 or
/// more is an answer to read, never an error. A user agent of its own, which
/// names no engine.
pub(crate) fn agent() -> ureq::Agent {
    crate::http::agent(Said::new("site-check"), Policy::new().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).https_only(!cfg!(test)).max_redirects(5).user_agent("Sioul"))
}

/// The address asked for a site's: its scheme, host, port and path, without
/// its query and its fragment; `None` for what is not an http(s) address.
pub fn asked_address(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let kept = rest.split(['?', '#']).next().unwrap_or_default();
    let host = kept.split('/').next().unwrap_or_default();
    if host.is_empty() || host.contains(char::is_whitespace) {
        return None;
    }
    Some(format!("{}://{kept}", scheme.to_ascii_lowercase()))
}

/// The protection service an answer's headers name: Cloudflare (its `server`
/// header, or its `cf-mitigated` mark on a challenge); "" for any other, whose
/// name stays unsaid rather than guessed.
pub fn service_of(server: Option<&str>, cf_mitigated: bool) -> &'static str {
    if cf_mitigated || server.is_some_and(|s| s.trim().eq_ignore_ascii_case("cloudflare")) { "Cloudflare" } else { "" }
}

/// The site's address asked once, as `asked_address` keeps it: its status and
/// the service that answered. A network that fails is `SyncError::Network`; an
/// address that is none, `SyncError::BadAddress`.
pub fn check(url: &str) -> Result<Checked, SyncError> {
    let address = asked_address(url).ok_or(SyncError::BadAddress)?;
    let response = agent().get(&address).call().map_err(|e| SyncError::Network(e.to_string()))?;
    let headers = response.headers();
    let server = headers.get("server").and_then(|v| v.to_str().ok());
    let service = service_of(server, headers.contains_key("cf-mitigated"));
    Ok(Checked { status: response.status().as_u16(), service: service.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// A stand-in for a site: answers `head` (status line and headers) once,
    /// and gives back the request it read.
    fn stand_in(head: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/app/room?token=secret#part", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut request = vec![0u8; 8192];
            let n = stream.read(&mut request).unwrap();
            let body = "<html>refused</html>";
            write!(stream, "{head}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&request[..n]).to_string()
        });
        (url, served)
    }

    /// A site refused by its protection service answers 403 with
    /// `server: cloudflare`: the check says the status and the service,
    /// through the HTTP door's agent, which never takes a 403 for an error;
    /// what it asked holds no query and names no engine.
    #[test]
    fn the_check_goes_through_the_http_door_and_says_the_status() {
        let (url, served) = stand_in("HTTP/1.1 403 Forbidden\r\nServer: cloudflare");
        let checked = check(&url).unwrap();
        assert_eq!(checked, Checked { status: 403, service: "Cloudflare".into() });
        let request = served.join().unwrap();
        assert!(request.starts_with("GET /app/room HTTP/1.1\r\n"), "{request}");
        assert!(!request.contains("token") && !request.contains("secret"), "{request}");
        assert!(request.contains("user-agent: Sioul\r\n") || request.contains("User-Agent: Sioul\r\n"), "{request}");
        assert!(!request.contains("Chrome") && !request.contains("QtWebEngine"), "{request}");
        // The door's agent: an answer of 400 or more read, HTTPS only outside the tests.
        assert!(!agent().config().http_status_as_error());
        assert_eq!(agent().config().max_redirects(), 5);
    }

    /// The same site answering here: 200, no service named (its `server` is
    /// the site's own); a challenge's mark alone names Cloudflare.
    #[test]
    fn a_site_that_answers_here_says_its_status_alone() {
        let (url, served) = stand_in("HTTP/1.1 200 OK\r\nServer: nginx");
        assert_eq!(check(&url).unwrap(), Checked { status: 200, service: String::new() });
        served.join().unwrap();
        let (url, served) = stand_in("HTTP/1.1 403 Forbidden\r\ncf-mitigated: challenge");
        assert_eq!(check(&url).unwrap(), Checked { status: 403, service: "Cloudflare".into() });
        served.join().unwrap();
    }

    /// Only an http(s) address is asked, without its query and fragment; a
    /// network that refuses the connection is a network error, never a status.
    #[test]
    fn the_address_asked_keeps_its_path_alone() {
        assert_eq!(asked_address("https://Discord.example/app?x=1#y").as_deref(), Some("https://Discord.example/app"));
        assert_eq!(asked_address("HTTPS://chat.example").as_deref(), Some("https://chat.example"));
        assert_eq!(asked_address("https://chat.example:8443/a/b#c").as_deref(), Some("https://chat.example:8443/a/b"));
        assert_eq!(asked_address("ftp://files.example/"), None);
        assert_eq!(asked_address("not an address"), None);
        assert_eq!(asked_address("https://"), None);
        assert!(matches!(check("mailto:someone@example.org"), Err(SyncError::BadAddress)));
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        assert!(matches!(check(&format!("http://127.0.0.1:{port}/")), Err(SyncError::Network(_))));
    }
}
