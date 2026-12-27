// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each stored secret goes only to the servers it was given for
//! (docs/servers.md, "Where a secret goes").
//!
//! A mail account's password is bound to the receiving and sending servers
//! (and a calendars' address) it was saved with, and to the address it was
//! saved for; Bitwarden's master password and its remembered second step, to
//! the vault's server. Whoever changes one of those servers afterwards (the
//! person by hand, an AI agent through the settings, another device through
//! the sharing), nothing is sent to the new one until the person confirms it
//! in the window: the password typed again in the account's sign-in dialog,
//! which names the new server, or the vault's unlock dialog naming its new
//! server once. A sending server Sioul finds itself from the bound address
//! (an account's first message) is bound as it is found.
//!
//! A secret saved before this existed is bound to the servers its account
//! names when it is first read (the migration). Kept in
//! `$XDG_STATE_HOME/sioul/bound.toml`, this device's alone (never shared, as
//! the keyring), names of servers only, never a secret. A device of an older
//! version neither reads nor writes it.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::SyncError;
use serde::{Deserialize, Serialize};
use sioul_core::config::Account;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file's shape: raised with a migration if it changes.
const VERSION: u32 = 1;

/// Every secret's servers, by the secret's name in the keyring.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Bound {
    #[serde(default)]
    version: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    secret: BTreeMap<String, Given>,
}

/// What one secret was given for.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    /// The servers' names it may go to, lower case.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// The address it was saved for, lower case ("" for none): a sending
    /// server found from that address is bound as it is found.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
}

/// Where this device keeps them.
pub fn path() -> PathBuf {
    sioul_core::config::state_dir().join("bound.toml")
}

/// A server's name as bound: trimmed, without its final dot, lower case.
pub fn name(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// The name in an address (`https://dav.example.org:8443/x` gives `dav.example.org`).
pub fn name_of_url(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    name(host)
}

/// The servers `account`'s password goes to as its settings name them now:
/// its receiving server, its sending server once known, its calendars' and
/// contacts' address. Sorted, each once.
pub fn hosts_of(account: &Account) -> Vec<String> {
    let mut hosts: Vec<String> = [account.host.as_deref(), account.smtp_host.as_deref()].into_iter().flatten().map(name).collect();
    hosts.extend(account.url.as_deref().map(name_of_url));
    hosts.retain(|h| !h.is_empty());
    hosts.sort();
    hosts.dedup();
    hosts
}

/// The address `account` is bound with.
pub fn address_of(account: &Account) -> String {
    account.address.as_deref().map(name).unwrap_or_default()
}

/// The file as kept: none there is nothing bound yet; one there that does not
/// read now (the store closed, the disk) is an error, never "nothing bound",
/// which would bind whatever the settings name at that moment; one whose
/// text does not parse is read as nothing bound.
fn load(path: &Path) -> Result<Bound, SyncError> {
    if !path.present_file() {
        return Ok(Bound::default());
    }
    let text = crate::files::read_to_string(path).map_err(|e| SyncError::Disk(e.to_string()))?;
    let bound: Bound = toml::from_str(&text).unwrap_or_default();
    // A later shape this version does not know: nothing it holds is taken as given, and nothing is written over it.
    Ok(if bound.version > VERSION { Bound { version: bound.version, ..Bound::default() } } else { bound })
}

fn save(path: &Path, bound: &Bound) -> Result<(), SyncError> {
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| SyncError::Disk(e.to_string()))?;
    }
    let text = format!("# Sioul: the servers each secret of this device was given for (names only, never shared).\n{}", toml::to_string(&Bound { version: VERSION, ..bound.clone() }).unwrap_or_default());
    let temporary = path.with_extension("toml.new");
    crate::files::write(&temporary, text).and_then(|()| crate::files::rename(&temporary, path)).map_err(|e| SyncError::Disk(e.to_string()))
}

/// `edit` over the file in `path`, under its lock (the window, `sioul sync`
/// and a phone's service share it); written when it changed. A file of a
/// later version is never written over.
fn change_in<T>(path: &Path, edit: impl FnOnce(&mut Bound) -> T) -> Result<T, SyncError> {
    let held: Result<Result<T, SyncError>, String> = sioul_core::filelock::with_lock(path, || {
        let mut bound = match load(path) {
            Ok(bound) => bound,
            Err(e) => return Ok(Err(e)),
        };
        let later = bound.version > VERSION;
        let before = bound.clone();
        let out = edit(&mut bound);
        let saved = if bound != before && !later { save(path, &bound) } else { Ok(()) };
        Ok(saved.map(|()| out))
    });
    held.map_err(SyncError::Disk)?
}

/// What the secret `secret` was given for, if it was bound (`path`'s file).
pub fn given_in(path: &Path, secret: &str) -> Option<Given> {
    load(path).ok()?.secret.get(secret).cloned()
}

/// The person gave `secret` for `hosts` (and `address`): bound to them as
/// well as to those it was given for before (two accounts of one login on
/// one server share their keyring entry, and each confirmed its own). Saving
/// a password, confirming a server.
pub fn bind_in(path: &Path, secret: &str, hosts: &[String], address: &str) -> Result<(), SyncError> {
    let hosts: Vec<String> = hosts.iter().map(|h| name(h)).filter(|h| !h.is_empty()).collect();
    let address = name(address);
    change_in(path, |bound| {
        let given = bound.secret.entry(secret.to_string()).or_default();
        for host in hosts {
            if !given.hosts.contains(&host) {
                given.hosts.push(host);
            }
        }
        given.hosts.sort();
        given.address = address;
    })
}

/// A secret forgotten (its account removed): its servers too.
pub fn forget_in(path: &Path, secret: &str) -> Result<(), SyncError> {
    change_in(path, |bound| {
        bound.secret.remove(secret);
    })
}

/// The first of `hosts` that `secret` was not given for: none when it was
/// given for every one. A secret never bound (kept before this existed) is
/// bound to `hosts` now, at its first read, and none is said.
pub fn unconfirmed_in(path: &Path, secret: &str, hosts: &[String], address: &str) -> Result<Option<String>, SyncError> {
    let hosts: Vec<String> = hosts.iter().map(|h| name(h)).filter(|h| !h.is_empty()).collect();
    let address = name(address);
    change_in(path, |bound| match bound.secret.get(secret) {
        Some(given) => hosts.iter().find(|h| !given.hosts.contains(h)).cloned(),
        None => {
            bound.secret.insert(secret.to_string(), Given { hosts: hosts.clone(), address: address.clone() });
            None
        }
    })
}

/// Whether `secret` may go to `host`, a sending server Sioul found itself
/// from `address` (an account's first message, its settings naming none):
/// given for it already, or found from the very address the secret was
/// given for, and then bound to it as well. Its first read binds it with
/// the account's servers `hosts`, as `unconfirmed_in` does.
pub fn may_take_found_in(path: &Path, secret: &str, hosts: &[String], host: &str, address: &str) -> Result<bool, SyncError> {
    let (host, address) = (name(host), name(address));
    let mut first: Vec<String> = hosts.iter().map(|h| name(h)).filter(|h| !h.is_empty()).collect();
    first.push(host.clone());
    first.sort();
    first.dedup();
    change_in(path, |bound| match bound.secret.get_mut(secret) {
        Some(given) if given.hosts.contains(&host) => true,
        Some(given) if !address.is_empty() && given.address == address => {
            given.hosts.push(host.clone());
            true
        }
        Some(_) => false,
        None => {
            bound.secret.insert(secret.to_string(), Given { hosts: first, address: address.clone() });
            true
        }
    })
}

/// The error that stops a secret before a server it was not given for: its
/// password asked again in the window, naming that server.
pub fn unconfirmed_error(host: &str) -> SyncError {
    SyncError::Said(crate::said::SERVER_UNCONFIRMED, host.to_string())
}

/// `account`'s password checked against the servers its settings name now
/// (`hosts_of`): an error naming the first it was not given for. Its first
/// read binds it (`unconfirmed_in`).
pub fn check(account: &Account) -> Result<(), SyncError> {
    check_named(&crate::secret::user_of(account)?, account, &[])
}

/// `check`, the secret named `secret` in the keyring, about to go to `more` as well.
pub(crate) fn check_named(secret: &str, account: &Account, more: &[&str]) -> Result<(), SyncError> {
    let mut hosts = hosts_of(account);
    hosts.extend(more.iter().map(|h| name(h)));
    match unconfirmed_in(&path(), secret, &hosts, &address_of(account))? {
        Some(host) => Err(unconfirmed_error(&host)),
        None => Ok(()),
    }
}

/// `account`'s password, about to go to the sending server `host`: refused
/// unless it was given for it (`check`).
pub fn check_sending(account: &Account, host: &str) -> Result<(), SyncError> {
    check_named(&crate::secret::user_of(account)?, account, &[host])
}

/// A sending server Sioul found itself for `account` (its settings name
/// none): taken, and bound, when found from the address its password was
/// given for (`may_take_found_in`); else refused, named.
pub fn found_sending(account: &Account, host: &str) -> Result<(), SyncError> {
    let secret = crate::secret::user_of(account)?;
    if may_take_found_in(&path(), &secret, &hosts_of(account), host, &address_of(account))? { Ok(()) } else { Err(unconfirmed_error(host)) }
}

/// `account`'s password given by the person: bound to the servers its
/// settings name now, and its address (`secret::save`).
pub fn bind(account: &Account) -> Result<(), SyncError> {
    bind_in(&path(), &crate::secret::user_of(account)?, &hosts_of(account), &address_of(account))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-bound-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("bound.toml")
    }

    fn account() -> Account {
        let mut account = Account::imap("home", "jane@example.org", "imap.example.org", 993, sioul_core::config::Security::Tls, None);
        account.smtp_host = Some("smtp.example.org".into());
        account
    }

    /// A password saved is bound to its account's servers; a sending server changed
    /// afterwards (by anyone: an agent's setting, a hand edit, the sharing) is
    /// named and nothing goes there until the person gives the password again.
    #[test]
    fn a_changed_sending_server_waits_for_the_person() {
        let path = scratch("changed");
        let mut home = account();
        bind_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap();
        assert_eq!(unconfirmed_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap(), None);
        home.smtp_host = Some("smtp.elsewhere.example".into());
        assert_eq!(unconfirmed_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("smtp.elsewhere.example"));
        // Asked again, it is still waiting: nothing binds it but the person's word.
        assert_eq!(unconfirmed_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("smtp.elsewhere.example"));
        // Confirmed: the password given again for the new server.
        bind_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap();
        assert_eq!(unconfirmed_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap(), None);
        // A calendars' address changed is held the same way.
        home.url = Some("https://dav.elsewhere.example/remote.php/dav".into());
        assert_eq!(unconfirmed_in(&path, "jane@example.org on imap.example.org", &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("dav.elsewhere.example"));
        let _ = std::fs::remove_file(&path);
    }

    /// A password kept before this existed is bound to the servers its account
    /// names at its first read; the next change waits for the person.
    #[test]
    fn a_secret_kept_before_is_bound_at_its_first_read() {
        let path = scratch("migration");
        let mut home = account();
        assert_eq!(given_in(&path, "old"), None);
        assert_eq!(unconfirmed_in(&path, "old", &hosts_of(&home), &address_of(&home)).unwrap(), None, "bound, nothing asked");
        assert_eq!(given_in(&path, "old").unwrap(), Given { hosts: vec!["imap.example.org".into(), "smtp.example.org".into()], address: "jane@example.org".into() });
        home.smtp_host = Some("SMTP.Example.org.".into());
        assert_eq!(unconfirmed_in(&path, "old", &hosts_of(&home), &address_of(&home)).unwrap(), None, "the same name, written otherwise");
        home.smtp_host = Some("mail.attacker.example".into());
        assert_eq!(unconfirmed_in(&path, "old", &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("mail.attacker.example"));
        forget_in(&path, "old").unwrap();
        assert_eq!(given_in(&path, "old"), None);
        let _ = std::fs::remove_file(&path);
    }

    /// A sending server Sioul finds itself takes the password only when it was
    /// found from the address the password was given for; then it is bound.
    #[test]
    fn a_sending_server_found_from_the_bound_address_is_bound() {
        let path = scratch("found");
        let imap = ["imap.example.org".to_string()];
        bind_in(&path, "jane on imap.example.org", &imap, "jane@example.org").unwrap();
        assert!(may_take_found_in(&path, "jane on imap.example.org", &imap, "smtp.example.org", "Jane@Example.org").unwrap());
        assert!(given_in(&path, "jane on imap.example.org").unwrap().hosts.contains(&"smtp.example.org".to_string()));
        assert!(!may_take_found_in(&path, "jane on imap.example.org", &imap, "smtp.attacker.example", "jane@attacker.example").unwrap(), "found from an address changed since");
        assert!(may_take_found_in(&path, "jane on imap.example.org", &imap, "imap.example.org", "jane@attacker.example").unwrap(), "a server it was given for");
        // Never bound before (kept before this existed): bound with the account's servers and the one found.
        assert!(may_take_found_in(&path, "old", &imap, "smtp.example.org", "jane@example.org").unwrap());
        assert_eq!(given_in(&path, "old").unwrap().hosts, ["imap.example.org", "smtp.example.org"]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn names_are_read_from_servers_and_addresses() {
        assert_eq!(name_of_url("https://user@DAV.example.org:8443/remote.php/dav"), "dav.example.org");
        assert_eq!(name_of_url("dav.example.org/x"), "dav.example.org");
        assert_eq!(name_of_url("https://[::1]:8443/x"), "::1");
        assert_eq!(name(" Imap.Example.org. "), "imap.example.org");
        let mut dav = Account::dav("cal", "jane@example.org", "example.org", Some("https://dav.example.org/"), None);
        dav.smtp_host = None;
        assert_eq!(hosts_of(&dav), ["dav.example.org", "example.org"]);
    }

    /// A file a later Sioul wrote is never written over, and binds nothing here.
    #[test]
    fn a_later_file_is_left_as_it_is() {
        let path = scratch("later");
        std::fs::write(&path, "version = 9\n[secret.x]\nhosts = [\"imap.example.org\"]\n").unwrap();
        assert_eq!(unconfirmed_in(&path, "y", &["imap.example.org".to_string()], "").unwrap(), None);
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("version = 9"));
        let _ = std::fs::remove_file(&path);
    }
}
