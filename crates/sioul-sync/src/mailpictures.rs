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
//! written to disk.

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

/// HTTPS only, redirects included: a picture cannot send Sioul to a plain
/// address, nor to a device of your network (a router's page has no certificate to show).
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).https_only(true).build().into()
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
    let address = asked(url)?;
    let mut answer = agent.get(&address).header("User-Agent", AGENT).header("Accept", "image/png,image/jpeg,image/gif,image/webp;q=0.9,*/*;q=0.1").call().ok()?;
    if !answer.status().is_success() {
        return None;
    }
    let most = u64::try_from(sioul_core::reading::LARGEST_PICTURE.min(left.load(Ordering::Relaxed))).unwrap_or(0);
    let bytes = answer.body_mut().with_config().limit(most).read_to_vec().ok()?;
    sioul_core::notes::picture_type(&bytes)?;
    // What is left for the others; a picture past it is not kept.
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
            scope.spawn(|| {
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

    #[test]
    fn nothing_asked_brings_nothing() {
        assert!(fetch(&[]).is_empty());
        // Not an address of the web: nothing is asked.
        assert!(fetch(&["file:///etc/passwd".to_string()]).is_empty());
    }
}
