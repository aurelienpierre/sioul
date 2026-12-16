// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An invoice's file fetched by Sioul's host itself, not through the
//! extension (docs/extensions.md, "What it hands back: invoices"): a
//! service's link to a PDF lasts minutes (Pennylane's, 30), and a file of
//! megabytes would cross the sandbox's memory twice as text. So the host
//! fetches it at once, in the same refresh, under rules of its own:
//!
//! - the address is `https`, on a host the manifest names, exactly;
//! - each redirect is followed by hand, `MOST_HOPS` at most, each new host
//!   checked against the manifest's before it is asked (a relative one stays
//!   on its host); never plain `http`;
//! - public addresses only, no proxy (`stalls::public_agent`), a minute;
//! - `MOST_BYTES` at most once unpacked, and the file must begin with `%PDF-`.
//!
//! The caller hashes it and keeps it sealed beside its record
//! (`sioul_core::invoice::external`). A fetch that fails keeps the record
//! without its file, and the next refresh asks the extension again
//! (`Call::Refresh::wanted_files`).

use std::collections::BTreeSet;
use std::io::Read;
use std::time::Duration;

/// The most a file weighs, once unpacked.
pub const MOST_BYTES: usize = 10 << 20;
/// The most redirects followed.
pub const MOST_HOPS: usize = 5;
/// What a PDF begins with.
const PDF: &[u8] = b"%PDF-";

/// One answer to a request of the fetch: its body, the address it sends on
/// to (`Location`, as given), or another status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hop {
    Body(Vec<u8>),
    SendsTo(String),
    Status(u16),
}

/// Why a file was not fetched: said in the extension's log, never its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Not `https`, or not an address at all.
    NotHttps,
    /// A host the manifest does not name (the first, or one a redirect sends to).
    Host(String),
    /// A private address, or a name that points to one.
    Address,
    /// Larger than `MOST_BYTES`.
    TooLarge,
    /// Not a PDF: it does not begin with `%PDF-`.
    NotPdf,
    /// The service answered another status (an expired link: 403 or 404).
    Status(u16),
    /// More redirects than `MOST_HOPS`, or one without a place.
    Hops,
    /// The network failed, in its own words.
    Network(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotHttps => write!(f, "not an https address"),
            Self::Host(host) => write!(f, "a host its manifest does not name: {}", host.chars().take(80).collect::<String>()),
            Self::Address => write!(f, "not a public address"),
            Self::TooLarge => write!(f, "larger than {} MiB", MOST_BYTES >> 20),
            Self::NotPdf => write!(f, "not a PDF"),
            Self::Status(status) => write!(f, "the service answered {status}"),
            Self::Hops => write!(f, "too many redirects, or one that says nowhere"),
            Self::Network(why) => write!(f, "the network: {why}"),
        }
    }
}

/// The host of an `https` address, in lower case: the default port alone,
/// no user name, no space; none otherwise.
fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains(['@', '\\']) || url.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control()) {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, "443")) => host,
        Some(_) => return None,
        None => authority,
    };
    sioul_core::extensions::manifest::host_name(host).then(|| host.to_ascii_lowercase())
}

/// Where a redirect sends: an `https` address as it is, a path on the same
/// host made whole; anything else (plain `http`, a path relative to the
/// page, `//elsewhere`) none.
fn sent_to(from: &str, location: &str) -> Option<String> {
    let location = location.trim();
    // Whole: checked as the first address is (plain `http` refused there).
    if location.starts_with("https://") || location.starts_with("http://") {
        return Some(location.to_string());
    }
    if location.starts_with('/') && !location.starts_with("//") {
        let host = host_of(from)?;
        return Some(format!("https://{host}{location}"));
    }
    None
}

/// The file at `url`, under the rules above, each request made by `ask` (the
/// tests give their own server): its bytes, a PDF of `MOST_BYTES` at most.
pub fn fetch_by(url: &str, hosts: &BTreeSet<String>, ask: &mut dyn FnMut(&str) -> Result<Hop, Refusal>) -> Result<Vec<u8>, Refusal> {
    let mut at = url.to_string();
    for _ in 0..=MOST_HOPS {
        let host = host_of(&at).ok_or(Refusal::NotHttps)?;
        if !hosts.contains(&host) {
            return Err(Refusal::Host(host));
        }
        match ask(&at)? {
            Hop::Body(bytes) if bytes.len() > MOST_BYTES => return Err(Refusal::TooLarge),
            Hop::Body(bytes) if !bytes.starts_with(PDF) => return Err(Refusal::NotPdf),
            Hop::Body(bytes) => return Ok(bytes),
            Hop::SendsTo(location) => at = sent_to(&at, &location).ok_or(Refusal::Hops)?,
            Hop::Status(status) => return Err(Refusal::Status(status)),
        }
    }
    Err(Refusal::Hops)
}

/// The file at `url`, fetched for real: `hosts` are the manifest's.
pub fn fetch(url: &str, hosts: &BTreeSet<String>) -> Result<Vec<u8>, Refusal> {
    fetch_by(url, hosts, &mut ask_once)
}

/// A network error as a refusal: a private address said as such.
fn refusal_of(error: &ureq::Error) -> Refusal {
    match error {
        ureq::Error::Io(io) if io.to_string().contains("not a public address") => Refusal::Address,
        ureq::Error::BodyExceedsLimit(_) => Refusal::TooLarge,
        other => Refusal::Network(other.to_string().chars().filter(|c| !c.is_control()).take(200).collect()),
    }
}

/// One request, no redirect followed, no proxy, public addresses only, a minute.
fn ask_once(url: &str) -> Result<Hop, Refusal> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(concat!("Sioul/", env!("CARGO_PKG_VERSION")))
        .proxy(None)
        .build();
    let agent = crate::stalls::public_agent(config);
    let mut answer = agent.get(url).call().map_err(|e| refusal_of(&e))?;
    let status = answer.status().as_u16();
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
        return match answer.headers().get("location").and_then(|v| v.to_str().ok()) {
            Some(to) => Ok(Hop::SendsTo(to.to_string())),
            None => Err(Refusal::Hops),
        };
    }
    if status != 200 {
        return Ok(Hop::Status(status));
    }
    let most = MOST_BYTES as u64;
    let mut bytes = Vec::new();
    answer.body_mut().with_config().limit(most + 1).reader().take(most + 1).read_to_end(&mut bytes).map_err(|e| if e.to_string().contains("limit") { Refusal::TooLarge } else { Refusal::Network(e.to_string()) })?;
    Ok(Hop::Body(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosts(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|h| h.to_string()).collect()
    }

    const PDF_BYTES: &[u8] = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n1 0 obj";

    /// A file on the manifest's host comes; a redirect to another of its
    /// hosts is followed, a path on the same host too.
    #[test]
    fn a_file_comes_from_the_manifest_s_hosts_alone() {
        let named = hosts(&["app.example.org", "files.example.org"]);
        let mut asked = Vec::new();
        let got = fetch_by("https://app.example.org/inv/1.pdf?sig=x", &named, &mut |url| {
            asked.push(url.to_string());
            Ok(match url {
                "https://app.example.org/inv/1.pdf?sig=x" => Hop::SendsTo("/signed/1.pdf".into()),
                "https://app.example.org/signed/1.pdf" => Hop::SendsTo("https://files.example.org/b/1.pdf?x=1".into()),
                _ => Hop::Body(PDF_BYTES.to_vec()),
            })
        });
        assert_eq!(got, Ok(PDF_BYTES.to_vec()));
        assert_eq!(asked.len(), 3, "{asked:?}");
    }

    /// Every rule, each refusal its own: nothing is asked of a host the
    /// manifest does not name, first or sent to.
    #[test]
    fn a_file_out_of_the_rules_is_refused() {
        let named = hosts(&["app.example.org"]);
        let refused = |url: &str, hop: Hop| {
            let mut asked = Vec::new();
            let got = fetch_by(url, &named, &mut |at| {
                asked.push(at.to_string());
                Ok(if at.contains("app.example.org") { hop.clone() } else { Hop::Body(PDF_BYTES.to_vec()) })
            });
            (got, asked)
        };
        let (got, asked) = refused("https://elsewhere.example.com/1.pdf", Hop::Body(PDF_BYTES.to_vec()));
        assert_eq!((got, asked.len()), (Err(Refusal::Host("elsewhere.example.com".into())), 0), "a host outside the manifest");
        let (got, asked) = refused("https://app.example.org/1.pdf", Hop::SendsTo("https://bucket.elsewhere.example.com/1.pdf".into()));
        assert_eq!((got, asked.len()), (Err(Refusal::Host("bucket.elsewhere.example.com".into())), 1), "a redirect to a foreign host: never asked");
        assert_eq!(refused("https://app.example.org/1.pdf", Hop::SendsTo("http://app.example.org/1.pdf".into())).0, Err(Refusal::NotHttps), "a redirect to plain http");
        assert_eq!(refused("https://app.example.org/1.pdf", Hop::SendsTo("//elsewhere.example.com/1.pdf".into())).0, Err(Refusal::Hops));
        assert_eq!(refused("https://app.example.org/1.pdf", Hop::SendsTo("2.pdf".into())).0, Err(Refusal::Hops), "a path relative to the page");
        assert_eq!(refused("http://app.example.org/1.pdf", Hop::Body(PDF_BYTES.to_vec())).0, Err(Refusal::NotHttps));
        assert_eq!(refused("https://user@app.example.org/1.pdf", Hop::Body(PDF_BYTES.to_vec())).0, Err(Refusal::NotHttps));
        assert_eq!(refused("https://app.example.org:8443/1.pdf", Hop::Body(PDF_BYTES.to_vec())).0, Err(Refusal::NotHttps));
        assert_eq!(refused("https://app.example.org/1.pdf", Hop::Body(b"<html>expired</html>".to_vec())).0, Err(Refusal::NotPdf));
        assert_eq!(refused("https://app.example.org/1.pdf", Hop::Status(403)).0, Err(Refusal::Status(403)), "an expired link");
        let mut big = PDF_BYTES.to_vec();
        big.resize(MOST_BYTES + 1, b' ');
        assert_eq!(refused("https://app.example.org/1.pdf", Hop::Body(big)).0, Err(Refusal::TooLarge));
        let mut at_bound = PDF_BYTES.to_vec();
        at_bound.resize(MOST_BYTES, b' ');
        assert!(refused("https://app.example.org/1.pdf", Hop::Body(at_bound)).0.is_ok());
        // A loop of redirects ends.
        let (got, asked) = refused("https://app.example.org/1.pdf", Hop::SendsTo("/1.pdf".into()));
        assert_eq!((got, asked.len()), (Err(Refusal::Hops), MOST_HOPS + 1));
        // A private address, as the network says it: its own refusal, and no address in the words.
        assert_eq!(fetch_by("https://app.example.org/1.pdf", &named, &mut |_| Err(Refusal::Address)), Err(Refusal::Address));
        assert_eq!(Refusal::Address.to_string(), "not a public address");
        assert!(!Refusal::Status(403).to_string().contains("example"));
    }
}
