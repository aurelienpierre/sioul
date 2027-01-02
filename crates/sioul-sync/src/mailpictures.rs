// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The pictures of the network that a message shows, brought when its reader
//! asks for them (docs/client.md, "Pictures"): never by the window's rich
//! text, which would ask the network itself, and never a tracking picture,
//! which the reading leaves out before anything is asked
//! (`sioul_core::reading::Pictures`). Each picture is asked of its own
//! address, over HTTPS only (a plain `http:` address is asked over HTTPS:
//! nobody on the network sees which pictures a message holds), with no
//! cookie, no referrer and nothing of the message, a few at once. Only a PNG,
//! a JPEG, a GIF or a WebP of up to 8 MB is kept, in memory: nothing is
//! written to disk. Only the public web is asked (review S4): never an
//! address written as numbers, a name of your network (`.local`, `.lan`…),
//! a name without a dot, an address carrying a user or a password, nor a
//! name that resolves to a device of your network, checked after the name
//! is resolved and again at each redirect, which are followed one by one.

use crate::http::{Policy, Said};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// At most this many pictures asked for one message.
pub const MOST: usize = 48;
/// At most this many bytes brought for one message, every picture together.
const TOTAL: usize = 32 * 1024 * 1024;
/// Asked at once.
const AT_ONCE: usize = 6;
/// The words a browser sends: a picture server learns no program's name.
const AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0";

/// Redirects followed for one picture, at most.
const REDIRECTS: usize = 5;

/// HTTPS only; every name resolved to public addresses alone
/// (`stalls::public_agent`, which also stops a name answering otherwise a
/// second time); redirects followed here, one at a time (`allowed`).
fn agent() -> ureq::Agent {
    crate::http::agent(Said::new("mail-pictures"), Policy::new().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).https_only(true).max_redirects(0).public_only())
}

/// An address a picture may be asked at: HTTPS, no user nor password, a
/// public name (`favicon::public_name`): no address written as numbers, no
/// name of a local network, no name without a dot.
fn allowed(url: &str) -> bool {
    let Some(rest) = url.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).map(|_| &url[8..]) else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') {
        return false;
    }
    let host = if authority.starts_with('[') { authority } else { authority.split(':').next().unwrap_or("") };
    crate::favicon::public_name(host)
}

/// The address asked: a plain `http:` one over HTTPS.
fn asked(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") {
        Some(url.to_string())
    } else if lower.starts_with("http://") {
        Some(format!("https://{}", &url["http://".len()..]))
    } else {
        None
    }
}

/// One picture's bytes, when it is one of the four kinds and not too large.
fn one(agent: &ureq::Agent, url: &str, left: &AtomicUsize) -> Option<Vec<u8>> {
    let mut address = asked(url)?;
    let mut steps = 0;
    let mut answer = loop {
        if !allowed(&address) {
            return None;
        }
        let answer = agent.get(&address).header("User-Agent", AGENT).header("Accept", "image/png,image/jpeg,image/gif,image/webp;q=0.9,*/*;q=0.1").call().ok()?;
        let location = answer.headers().get("location").and_then(|v| v.to_str().ok()).map(str::to_string);
        match location {
            Some(to) if answer.status().is_redirection() && steps < REDIRECTS => {
                address = crate::favicon::join(&address, &to);
                steps += 1;
            }
            _ => break answer,
        }
    };
    if !answer.status().is_success() {
        return None;
    }
    let most = u64::try_from(sioul_core::reading::LARGEST_PICTURE.min(left.load(Ordering::Relaxed))).unwrap_or(0);
    let bytes = answer.body_mut().with_config().limit(most).read_to_vec().ok()?;
    sioul_core::notes::picture_type(&bytes)?;
    // What is left for the others; a picture past it is not kept.
    // `try_update`, its newer name, asks for a Rust newer than the workspace's `rust-version`.
    #[allow(deprecated)]
    left.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |l| l.checked_sub(bytes.len())).ok()?;
    Some(bytes)
}

/// The pictures at `urls` (the first `MOST`), by address as given; those that
/// could not be brought are left out, and the reader still counts them.
pub fn fetch(urls: &[String]) -> HashMap<String, Vec<u8>> {
    let agent = agent();
    let left = AtomicUsize::new(TOTAL);
    let next = AtomicUsize::new(0);
    let wanted = &urls[..urls.len().min(MOST)];
    let found = Mutex::new(HashMap::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(wanted.len()) {
            sioul_core::thread_names::spawn_scoped(scope, "mail-pictures", || {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(url) = wanted.get(at) else { break };
                    if let Some(bytes) = one(&agent, url, &left)
                        && let Ok(mut found) = found.lock()
                    {
                        found.insert(url.clone(), bytes);
                    }
                }
            });
        }
    });
    found.into_inner().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_address_is_asked_over_https() {
        assert_eq!(asked("http://news.example.org/a.png").as_deref(), Some("https://news.example.org/a.png"));
        assert_eq!(asked("HTTPS://news.example.org/a.png").as_deref(), Some("HTTPS://news.example.org/a.png"));
        assert_eq!(asked("ftp://news.example.org/a.png"), None);
        assert_eq!(asked("cid:logo@example.org"), None);
    }

    /// Only the public web (review S4).
    #[test]
    fn only_the_public_web_is_asked() {
        assert!(allowed("https://news.example.org/a.png"));
        assert!(allowed("HTTPS://cdn.example.com:8443/a.png?x=1"));
        for refused in [
            "http://news.example.org/a.png",
            "https://192.168.1.10/a.png",
            "https://127.0.0.1:6379/",
            "https://[::1]:631/",
            "https://8.8.8.8/a.png",
            "https://printer.local/a.png",
            "https://nas.lan/a.png",
            "https://box.home.arpa/a.png",
            "https://intranet/a.png",
            "https://user:pass@news.example.org/a.png",
            "https://news.example.org@evil.example.com/a.png",
            "https:///a.png",
        ] {
            assert!(!allowed(refused), "{refused}");
        }
        // An address of this device is never reached.
        assert!(fetch(&["https://127.0.0.1/a.png".to_string(), "http://localhost/a.png".to_string()]).is_empty());
    }

    #[test]
    fn nothing_asked_brings_nothing() {
        assert!(fetch(&[]).is_empty());
        // Not an address of the web: nothing is asked.
        assert!(fetch(&["file:///etc/passwd".to_string()]).is_empty());
    }
}
