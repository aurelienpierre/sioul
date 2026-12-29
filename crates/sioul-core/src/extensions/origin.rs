// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Where the extensions' list may come from (docs/extensions.md, "The
//! origin: exactly what is checked"). The list is trusted by its origin, not
//! by a signature: the extensions' repository on GitHub, read over HTTPS from
//! its one fixed address, every address it is sent to on the way one of
//! GitHub's own hosts; or an address the person set on this device and said
//! once that they trust (`state::State::source`), read from there alone.
//! Each extension's file is then held to the SHA-256 the list names, and the
//! list's serial never goes back (`state::State::accept`).
//!
//! Only the decision lives here, with no network: the fetch that follows it,
//! answer by answer, is `sioul_sync::extensions::read_manifest`.

use crate::config::EXTENSIONS_MANIFEST;

/// GitHub's own hosts, the only ones the repository's list may be read from
/// or sent to: its raw files, its pages (a repository renamed or moved sends
/// there first), and where its releases' files are kept.
pub const GITHUB_HOSTS: [&str; 4] = ["raw.githubusercontent.com", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];

/// Where a list's address may lead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The extensions' repository (`EXTENSIONS_MANIFEST`): GitHub's hosts alone.
    Repository,
    /// An `https` address the person trusts: its own host alone, on port 443.
    Address(String),
    /// A file on this device the person trusts (a path, or `file://`).
    Device,
}

/// Why a list's address is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Neither the repository's address nor the one the person trusts.
    NotTrusted,
    /// Not an `https` address that names a host plainly (no user, no other
    /// port, nothing but letters, digits, dots and dashes in its name).
    NotHttps,
    /// It sent Sioul to a host its origin does not cover.
    Elsewhere(String),
    /// More than `MOST_HOPS` sendings on.
    TooManyHops,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotTrusted => write!(f, "the list's origin: an address this device has not been told to trust"),
            Self::NotHttps => write!(f, "the list's origin: not a plain https address"),
            Self::Elsewhere(host) => write!(f, "the list's origin: it sent Sioul to another host ({host})"),
            Self::TooManyHops => write!(f, "the list's origin: sent on too many times"),
        }
    }
}

/// The most times a list's address may send Sioul on.
pub const MOST_HOPS: usize = 5;

/// Whether `address` is the extensions' repository's own.
pub fn is_repository(address: &str) -> bool {
    address.trim() == EXTENSIONS_MANIFEST
}

/// A file on this device: a `file://` address, or an absolute path.
pub fn is_local(address: &str) -> bool {
    address.starts_with("file://") || std::path::Path::new(address).is_absolute()
}

/// The host of a plain `https` address, in lower case: `https://`, a host
/// of letters, digits, dots and dashes (so that every program reads the same
/// host from it), port 443 or none, then a path, a query or nothing. Any
/// user, other port, `\`, `%` or other character in the host: none.
pub fn https_host(address: &str) -> Option<String> {
    let rest = address.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).map(|_| &address[8..])?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    let plain = !host.is_empty() && host.len() <= 253 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') && !host.starts_with(['.', '-']) && !host.ends_with(['.', '-']) && !host.contains("..");
    plain.then(|| host.to_ascii_lowercase())
}

/// The origin of the list at `address`, given the one address other than the
/// repository's that this device trusts (`state::State::source`, empty when
/// none): refused when it is neither.
pub fn of(address: &str, trusted: &str) -> Result<Origin, Refusal> {
    let address = address.trim();
    if is_repository(address) {
        return Ok(Origin::Repository);
    }
    if trusted.is_empty() || address != trusted.trim() {
        return Err(Refusal::NotTrusted);
    }
    if is_local(address) {
        return Ok(Origin::Device);
    }
    https_host(address).map(Origin::Address).ok_or(Refusal::NotHttps)
}

impl Origin {
    /// Whether the list may be read from `address`, the first or one it was
    /// sent to: `https`, on a host this origin covers.
    pub fn allows(&self, address: &str) -> Result<(), Refusal> {
        let host = https_host(address).ok_or(Refusal::NotHttps)?;
        let covered = match self {
            Self::Repository => GITHUB_HOSTS.contains(&host.as_str()),
            Self::Address(own) => host == *own,
            Self::Device => false,
        };
        if covered { Ok(()) } else { Err(Refusal::Elsewhere(host)) }
    }
}

/// The main list's address as this device keeps it (`[extensions] manifest`,
/// Settings ▸ Extensions ▸ "Another list…", `edit_config`), from what was
/// typed: empty, or the repository's own address, is "" (the key taken out:
/// Sioul's list again); a plain `https` address (`https_host`), or a file on
/// this device given by its whole path (an absolute path in the system's
/// form, or a `file://` address, as `is_local` reads them), is kept, trimmed;
/// anything else (plain `http`, a user or another port, a relative path) is
/// refused in `tr`'s words. Setting an address reads nothing: the list is
/// read from it only once the person trusted it on the page (`of`,
/// `state::State::source`).
pub fn main_address(typed: &str, tr: &crate::i18n::Translator) -> Result<String, String> {
    let typed = typed.trim();
    if typed.is_empty() || is_repository(typed) {
        return Ok(String::new());
    }
    let fits = match typed.strip_prefix("file://") {
        Some(path) => !path.trim().is_empty(),
        None => std::path::Path::new(typed).is_absolute() || https_host(typed).is_some(),
    };
    if fits { Ok(typed.to_string()) } else { Err(tr.text("extensions-list-refused-address", None)) }
}

/// Where an answer that sends on (`Location`) leads from `from`: an absolute
/// `https` address, one that begins with `//` (the same scheme), or a path
/// from the root (the same host). Anything else (a relative path, another
/// scheme): none, refused.
pub fn sent_to(from: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if location.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://")) {
        return Some(location.to_string());
    }
    if let Some(rest) = location.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }
    if location.starts_with('/') {
        let host = https_host(from)?;
        return Some(format!("https://{host}{location}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repository_s_list_comes_from_github_alone() {
        assert_eq!(of(EXTENSIONS_MANIFEST, ""), Ok(Origin::Repository));
        assert_eq!(of(&format!("  {EXTENSIONS_MANIFEST} "), "anything"), Ok(Origin::Repository));
        let repository = Origin::Repository;
        assert_eq!(repository.allows(EXTENSIONS_MANIFEST), Ok(()));
        assert_eq!(repository.allows("https://github.com/aurelienpierre/sioul-extensions/raw/main/manifest.toml"), Ok(()));
        assert_eq!(repository.allows("https://RAW.githubusercontent.com:443/x"), Ok(()));
        // Another host, one that only looks like GitHub's, plain http, a user, another port.
        assert_eq!(repository.allows("https://example.org/manifest.toml"), Err(Refusal::Elsewhere("example.org".into())));
        assert_eq!(repository.allows("https://raw.githubusercontent.com.example.org/x"), Err(Refusal::Elsewhere("raw.githubusercontent.com.example.org".into())));
        assert_eq!(repository.allows("https://evil-github.com/x"), Err(Refusal::Elsewhere("evil-github.com".into())));
        assert_eq!(repository.allows("http://raw.githubusercontent.com/x"), Err(Refusal::NotHttps));
        assert_eq!(repository.allows("https://raw.githubusercontent.com@example.org/x"), Err(Refusal::NotHttps));
        assert_eq!(repository.allows("https://raw.githubusercontent.com:8443/x"), Err(Refusal::NotHttps));
        assert_eq!(repository.allows("https://raw.githubusercontent.com\\@example.org/x"), Err(Refusal::NotHttps));
        assert_eq!(repository.allows("https://raw%2Egithubusercontent.com/x"), Err(Refusal::NotHttps));
        assert_eq!(repository.allows("https://raw.githubusercontent.com./x"), Err(Refusal::NotHttps));
        assert_eq!(repository.allows("https://"), Err(Refusal::NotHttps));
    }

    #[test]
    fn another_address_is_read_only_once_trusted_and_from_its_own_host() {
        let mine = "https://lists.example.org/sioul/manifest.toml";
        assert_eq!(of(mine, ""), Err(Refusal::NotTrusted), "never asked: not read");
        assert_eq!(of(mine, "https://other.example.org/manifest.toml"), Err(Refusal::NotTrusted), "another address trusted");
        let origin = of(mine, mine).unwrap();
        assert_eq!(origin, Origin::Address("lists.example.org".into()));
        assert_eq!(origin.allows("https://lists.example.org/elsewhere/manifest.toml"), Ok(()));
        assert_eq!(origin.allows("https://raw.githubusercontent.com/x"), Err(Refusal::Elsewhere("raw.githubusercontent.com".into())));
        assert_eq!(of("http://lists.example.org/manifest.toml", "http://lists.example.org/manifest.toml"), Err(Refusal::NotHttps));
        // A file on this device, trusted the same way; it is read from the disk, never sent on.
        // An absolute path in the system's own form: `/home/…` is not one on Windows.
        let here = if cfg!(windows) { r"C:\x\manifest.toml" } else { "/home/x/manifest.toml" };
        assert_eq!(of(here, ""), Err(Refusal::NotTrusted));
        assert_eq!(of(here, here), Ok(Origin::Device));
        assert_eq!(of("file:///home/x/manifest.toml", "file:///home/x/manifest.toml"), Ok(Origin::Device));
        assert!(Origin::Device.allows("https://raw.githubusercontent.com/x").is_err());
    }

    /// "Another list…" and `edit_config` keep an address the list can be read
    /// from once trusted, and nothing else: the repository's own, or nothing,
    /// takes the key out (Sioul's list again); plain `http`, a user, another
    /// port or a relative path is refused in the window's words.
    #[test]
    fn another_list_s_address_is_kept_only_when_it_can_be_read() {
        let tr = crate::i18n::Translator::new("en");
        let here = if cfg!(windows) { r"C:\x\trial\manifest.toml" } else { "/home/x/trial/manifest.toml" };
        assert_eq!(main_address(&format!(" {here} "), &tr).as_deref(), Ok(here));
        assert_eq!(main_address("file:///home/x/manifest.toml", &tr).as_deref(), Ok("file:///home/x/manifest.toml"));
        assert_eq!(main_address("https://lists.example.org/manifest.toml", &tr).as_deref(), Ok("https://lists.example.org/manifest.toml"));
        assert_eq!(main_address("", &tr).as_deref(), Ok(""), "nothing: Sioul's list");
        assert_eq!(main_address(&format!(" {EXTENSIONS_MANIFEST}"), &tr).as_deref(), Ok(""), "the repository's own: Sioul's list");
        let refused = tr.text("extensions-list-refused-address", None);
        for wrong in ["http://lists.example.org/manifest.toml", "https://me@lists.example.org/m.toml", "https://lists.example.org:8443/m.toml", "trial/manifest.toml", "file://"] {
            assert_eq!(main_address(wrong, &tr), Err(refused.clone()), "{wrong}");
        }
    }

    #[test]
    fn where_an_answer_sends_on_is_read_one_way() {
        let from = "https://raw.githubusercontent.com/a/b/main/manifest.toml";
        assert_eq!(sent_to(from, "https://github.com/x").as_deref(), Some("https://github.com/x"));
        assert_eq!(sent_to(from, "//example.org/x").as_deref(), Some("https://example.org/x"));
        assert_eq!(sent_to(from, "/c/d/main/manifest.toml").as_deref(), Some("https://raw.githubusercontent.com/c/d/main/manifest.toml"));
        assert_eq!(sent_to(from, "manifest.toml"), None);
        assert_eq!(sent_to(from, "http://raw.githubusercontent.com/x"), None);
        assert_eq!(sent_to(from, "ftp://example.org/x"), None);
    }
}
