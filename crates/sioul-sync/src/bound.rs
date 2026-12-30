// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each stored secret goes only to the servers it was given for
//! (docs/servers.md, "Where a secret goes").
//!
//! A mail account's password is bound to the receiving and sending servers
//! (and a calendars' address) it was saved with, and to the address it was
//! saved for; Bitwarden's master password and its remembered second step, to
//! the vault's server and its e-mail, under one name per device (`VAULT`).
//! Whoever changes one of those afterwards (the person by hand, an AI agent
//! through the settings, another device through the sharing), nothing is
//! sent to the new one until the person confirms it in the window: the
//! password typed again in the account's sign-in dialog, which names what it
//! goes to, or the vault's unlock dialog naming its new server once. A
//! sending server Sioul finds itself from the bound address (an account's
//! first message) is bound as it is found.
//!
//! The migration runs once per device, at the start of the first process of
//! this version (`migrate`: the window, a `sioul` command, the agents'
//! server; at the first check otherwise): every secret the settings name
//! then is bound to the servers they name (names only, no keyring read), and
//! the file is marked, beside it too. After it, a secret never bound is
//! refused and named, and only the person binds it (`secret::save`, the
//! vault's confirmation). A file lost or unreadable after the mark, or one
//! a later Sioul wrote, fails closed: what it does not say is refused.
//!
//! Kept in `$XDG_STATE_HOME/sioul/bound.toml`, this device's alone (never
//! shared, as the keyring), names of servers only, never a secret. A device
//! of an older version neither reads nor writes it.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::SyncError;
use serde::{Deserialize, Serialize};
use sioul_core::config::{Account, Config};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file's shape: raised with a migration if it changes.
const VERSION: u32 = 1;

/// The vault's one name on this device, whatever its e-mail says (its
/// e-mail is bound as `address`: an e-mail changed is never a new secret).
pub const VAULT: &str = "bitwarden";

/// Every secret's servers, by the secret's name in the keyring.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Bound {
    #[serde(default)]
    version: u32,
    /// The migration ran on this device (`migrate`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    migrated: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    secret: BTreeMap<String, Given>,
}

/// What one secret was given for.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Given {
    /// The servers' names it may go to, lower case.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// One address it was saved for, as the first files of 0.6.1 kept it:
    /// read into `addresses`, never written again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// The addresses it was saved for, lower case: a mail account's (its
    /// domain is where calendars are looked for and a sending server found),
    /// the vault's e-mails. Several when accounts of one login on one server
    /// (one keyring entry) have addresses on several domains: joined like
    /// the servers, so that each one's confirmation never undoes another's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<String>,
}

impl Given {
    /// Given for `hosts` and `address` ("" for none).
    pub fn of(hosts: Vec<String>, address: &str) -> Given {
        let mut given = Given { hosts, ..Given::default() };
        given.add_address(address);
        given
    }

    /// Every address it was given for, the first files' one among them.
    pub fn all_addresses(&self) -> Vec<String> {
        let mut all = self.addresses.clone();
        if !self.address.is_empty() && !all.contains(&self.address) {
            all.push(self.address.clone());
        }
        all.sort();
        all
    }

    /// `hosts` joined to its own.
    fn add_hosts(&mut self, hosts: impl IntoIterator<Item = String>) {
        for host in hosts {
            if !host.is_empty() && !self.hosts.contains(&host) {
                self.hosts.push(host);
            }
        }
        self.hosts.sort();
    }

    /// `address` joined to its own ("" adds none), kept in `addresses` alone.
    fn add_address(&mut self, address: &str) {
        let mut all = self.all_addresses();
        if !address.is_empty() && !all.iter().any(|a| a == address) {
            all.push(address.to_string());
            all.sort();
        }
        self.addresses = all;
        self.address.clear();
    }

    /// Whether it was given for nothing yet.
    fn is_empty(&self) -> bool {
        self.hosts.is_empty() && self.addresses.is_empty() && self.address.is_empty()
    }
}

/// Where this device keeps them.
pub fn path() -> PathBuf {
    sioul_core::config::state_dir().join("bound.toml")
}

/// The mark that the migration ran, beside the file: a file lost after it
/// fails closed rather than migrating again.
fn mark_of(path: &Path) -> PathBuf {
    path.with_file_name("bound-migrated")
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

/// The domain of an address (`jane@Example.org` gives `example.org`).
fn domain_of(address: &str) -> String {
    name(address.rsplit_once('@').map_or(address, |(_, domain)| domain))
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

/// The vault's server's name, as `bitwarden.server` says it.
pub fn vault_host(config: &Config) -> String {
    name_of_url(&crate::bitwarden::Server::of(config.bitwarden.server.as_deref().unwrap_or("")).vault)
}

/// The file as kept, and whether it may be written. None there: nothing
/// bound yet, migrated if the mark is there (a file lost after the
/// migration: every secret refused). One there that does not read now (the
/// store closed, the disk): an error, never "nothing bound". One whose text
/// does not parse, or a later Sioul's: what its `secret` table says, as
/// migrated (anything else refused); a later Sioul's is never written over.
fn load(path: &Path) -> Result<(Bound, bool), SyncError> {
    let marked = mark_of(path).present_file();
    if !path.present_file() {
        return Ok((Bound { migrated: marked, ..Bound::default() }, true));
    }
    let text = crate::files::read_to_string(path).map_err(|e| SyncError::Disk(e.to_string()))?;
    match toml::from_str::<Bound>(&text) {
        Ok(bound) if bound.version <= VERSION => Ok((Bound { migrated: bound.migrated || marked, ..bound }, true)),
        _ => {
            let table: toml::Table = text.parse().unwrap_or_default();
            let later = table.get("version").and_then(toml::Value::as_integer).is_some_and(|v| v > i64::from(VERSION));
            let secret = table.get("secret").cloned().and_then(|s| s.try_into::<BTreeMap<String, Given>>().ok()).unwrap_or_default();
            Ok((Bound { version: VERSION, migrated: true, secret }, !later))
        }
    }
}

fn save(path: &Path, bound: &Bound) -> Result<(), SyncError> {
    let disk = |e: std::io::Error| SyncError::Disk(e.to_string());
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(disk)?;
    }
    let text = format!("# Sioul: the servers each secret of this device was given for (names only, never shared).\n{}", toml::to_string(&Bound { version: VERSION, ..bound.clone() }).unwrap_or_default());
    let temporary = path.with_extension("toml.new");
    // Whole or nothing, private from its creation and put on the disk: a power cut never leaves half a list.
    crate::files::write_whole(path, &temporary, text).map_err(disk)?;
    if bound.migrated && !mark_of(path).present_file() {
        let mark = mark_of(path);
        crate::files::write_whole(&mark, &mark.with_extension("new"), "Sioul bound every secret to its servers on this device once (bound.toml).\n").map_err(disk)?;
    }
    Ok(())
}

/// `edit` over the file in `path`, under its lock (the window, `sioul sync`
/// and a phone's service share it); written when it changed. A later
/// Sioul's file is never written over: a change to it is refused, said
/// (`said::BOUND_LATER`), so that a confirmation never silently does nothing.
fn change_in<T>(path: &Path, edit: impl FnOnce(&mut Bound) -> T) -> Result<T, SyncError> {
    let held: Result<Result<T, SyncError>, String> = sioul_core::filelock::with_lock(path, || {
        let (mut bound, writable) = match load(path) {
            Ok(loaded) => loaded,
            Err(e) => return Ok(Err(e)),
        };
        let before = bound.clone();
        let out = edit(&mut bound);
        let saved = match (bound != before, writable) {
            (true, true) => save(path, &bound),
            (true, false) => Err(SyncError::Said(crate::said::BOUND_LATER, String::new())),
            (false, _) => Ok(()),
        };
        Ok(saved.map(|()| out))
    });
    held.map_err(SyncError::Disk)?
}

/// What the secret `secret` was given for, if it was bound (`path`'s file).
pub fn given_in(path: &Path, secret: &str) -> Option<Given> {
    load(path).ok()?.0.secret.get(secret).cloned()
}

/// Whether the migration ran for `path`'s file.
pub fn migrated_in(path: &Path) -> Result<bool, SyncError> {
    load(path).map(|(bound, _)| bound.migrated)
}

/// The secrets the settings `config` name, each with what it goes to: every
/// account that signs in with a password, switched on or not (those that
/// share one keyring entry together), and the vault under `VAULT`.
pub fn named_by(config: &Config) -> Vec<(String, Given)> {
    let mut out: BTreeMap<String, Given> = BTreeMap::new();
    for account in config.every_account().filter(|a| a.auth.is_none()) {
        let Ok(secret) = crate::secret::user_of(account) else { continue };
        let given = out.entry(secret).or_default();
        given.add_hosts(hosts_of(account));
        given.add_address(&address_of(account));
    }
    if let Some(email) = config.bitwarden.email.as_deref().map(name).filter(|e| !e.is_empty()) {
        out.insert(VAULT.to_string(), Given::of(vec![vault_host(config)], &email));
    }
    out.into_iter().collect()
}

/// The migration, once (`named`: `named_by` the settings at that moment):
/// each secret bound to what it names, the file marked. Nothing when it ran
/// already. Returns whether it ran now.
pub fn migrate_in(path: &Path, named: Vec<(String, Given)>) -> Result<bool, SyncError> {
    change_in(path, |bound| {
        if bound.migrated {
            return false;
        }
        for (secret, given) in named {
            let kept = bound.secret.entry(secret).or_default();
            kept.add_hosts(given.hosts.iter().cloned());
            for address in given.all_addresses() {
                kept.add_address(&address);
            }
        }
        bound.migrated = true;
        true
    })
}

/// The migration of this device (`migrate_in` of its file), from `config`.
pub fn migrate(config: &Config) -> Result<bool, SyncError> {
    migrate_in(&path(), named_by(config))
}

/// The settings to migrate from, in `config_path`: none there is a new
/// profile, nothing to bind; one there that does not read now is an error,
/// and nothing is migrated nor marked: it waits for settings that read.
fn readable(config_path: &Path) -> Result<Config, SyncError> {
    if !config_path.present_file() {
        return Ok(Config::default());
    }
    Config::load(config_path).map_err(SyncError::Disk)
}

/// The migration of this device from the settings in `config_path`, as each
/// process of Sioul starts, before anything reads a secret (the window's
/// start, every `sioul` command and the agents' server): nothing when they
/// do not read now (`readable`).
pub fn migrate_at(config_path: &Path) -> Result<bool, SyncError> {
    if migrated_in(&path())? {
        return Ok(false);
    }
    migrate(&readable(config_path)?)
}

/// The migration, from the settings as they are now, when no process start
/// ran it yet on this device (a path that does not call `migrate_at`).
fn ensure_migrated() -> Result<(), SyncError> {
    migrate_at(&sioul_core::config::default_path()).map(drop)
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
        given.add_hosts(hosts);
        given.add_address(&address);
    })
}

/// A secret forgotten (its account removed): its servers too.
pub fn forget_in(path: &Path, secret: &str) -> Result<(), SyncError> {
    change_in(path, |bound| {
        bound.secret.remove(secret);
    })
}

/// Whether `address` is among those `given` was bound with: the vault's
/// e-mail whole; an account's domain (where calendars are looked for and a
/// sending server found). The name to say when it is not.
fn address_unconfirmed(secret: &str, given: &Given, address: &str) -> Option<String> {
    if address.is_empty() {
        return None;
    }
    let all = given.all_addresses();
    if secret == VAULT {
        return (!all.iter().any(|a| a == address)).then(|| address.to_string());
    }
    let domain = domain_of(address);
    (!all.iter().any(|a| domain_of(a) == domain)).then_some(domain)
}

/// Everything among `hosts` and `address` that `secret` was not given for,
/// each by its name (a server's, an address's domain, the vault's e-mail):
/// none when it was given for all. A secret never bound is given for none.
/// Binds nothing.
pub fn unconfirmed_all_in(path: &Path, secret: &str, hosts: &[String], address: &str) -> Result<Vec<String>, SyncError> {
    let (bound, _) = load(path)?;
    let hosts: Vec<String> = hosts.iter().map(|h| name(h)).filter(|h| !h.is_empty()).collect();
    let address = name(address);
    let empty = Given::default();
    let given = bound.secret.get(secret).unwrap_or(&empty);
    let mut out: Vec<String> = hosts.into_iter().filter(|h| !given.hosts.contains(h)).collect();
    // Never bound: its address's domain is named too (where calendars are looked for), the vault's e-mail whole.
    let never = given.is_empty();
    out.extend(if never { (!address.is_empty()).then(|| if secret == VAULT { address.clone() } else { domain_of(&address) }) } else { address_unconfirmed(secret, given, &address) });
    if out.is_empty() && !bound.secret.contains_key(secret) {
        // Never bound and naming nothing: still the person's to give.
        out.push(secret.to_string());
    }
    out.dedup();
    Ok(out)
}

/// The first of `unconfirmed_all_in`: none when `secret` was given for all.
pub fn unconfirmed_in(path: &Path, secret: &str, hosts: &[String], address: &str) -> Result<Option<String>, SyncError> {
    unconfirmed_all_in(path, secret, hosts, address).map(|all| all.into_iter().next())
}

/// Whether `secret` may go to `host`, a sending server Sioul found itself
/// from `address` (an account's first message, its settings naming none):
/// given for it already, or found from the very address the secret was
/// given for, and then bound to it as well. Never for a secret never bound.
pub fn may_take_found_in(path: &Path, secret: &str, host: &str, address: &str) -> Result<bool, SyncError> {
    let (host, address) = (name(host), name(address));
    change_in(path, |bound| match bound.secret.get_mut(secret) {
        Some(given) if given.hosts.contains(&host) => true,
        Some(given) if !address.is_empty() && given.all_addresses().contains(&address) => {
            given.add_hosts([host.clone()]);
            true
        }
        _ => false,
    })
}

/// The error that stops a secret before a server it was not given for: its
/// password asked again in the window, naming that server.
pub fn unconfirmed_error(host: &str) -> SyncError {
    SyncError::Said(crate::said::SERVER_UNCONFIRMED, host.to_string())
}

/// `account`'s password checked against what its settings name now
/// (`hosts_of`, `address_of`): an error naming the first it was not given for.
pub fn check(account: &Account) -> Result<(), SyncError> {
    check_named(&crate::secret::user_of(account)?, account, &[])
}

/// `check`, the secret named `secret` in the keyring, about to go to `more` as well.
pub(crate) fn check_named(secret: &str, account: &Account, more: &[&str]) -> Result<(), SyncError> {
    ensure_migrated()?;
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
    ensure_migrated()?;
    let secret = crate::secret::user_of(account)?;
    if may_take_found_in(&path(), &secret, host, &address_of(account))? { Ok(()) } else { Err(unconfirmed_error(host)) }
}

/// What `account`'s password was not given for among what its settings name
/// now, each by its name (`unconfirmed_all_in`), for the sign-in dialog to
/// name; empty for an account that takes no password. Binds nothing.
pub fn pending(account: &Account) -> Result<Vec<String>, SyncError> {
    if account.auth.is_some() {
        return Ok(Vec::new());
    }
    let Ok(secret) = crate::secret::user_of(account) else { return Ok(Vec::new()) };
    ensure_migrated()?;
    unconfirmed_all_in(&path(), &secret, &hosts_of(account), &address_of(account))
}

/// The first of `pending` that the person did not confirm (`confirmed`, what
/// the dialog named): none when the password may be kept and bound now.
pub fn not_confirmed(account: &Account, confirmed: &[String]) -> Result<Option<String>, SyncError> {
    let confirmed: Vec<String> = confirmed.iter().map(|c| name(c)).collect();
    Ok(pending(account)?.into_iter().find(|p| !confirmed.contains(&name(p))))
}

/// `account`'s password given by the person: bound to the servers its
/// settings name now, and its address (`secret::save`).
pub fn bind(account: &Account) -> Result<(), SyncError> {
    bind_in(&path(), &crate::secret::user_of(account)?, &hosts_of(account), &address_of(account))
}

/// The vault's server `host` and e-mail `email`, as the settings name them,
/// before anything goes there: the name to say when the master password was
/// not given for them (the server, else the e-mail), none when it was.
/// `confirmed`: what the unlock dialog named, which binds both first when it
/// is still what would be named.
pub fn vault_unconfirmed(host: &str, email: &str, confirmed: Option<&str>) -> Result<Option<String>, SyncError> {
    ensure_migrated()?;
    let path = path();
    let first = unconfirmed_in(&path, VAULT, &[host.to_string()], email)?;
    match (first, confirmed) {
        (Some(named), Some(said)) if name(said) == name(&named) => {
            bind_in(&path, VAULT, &[host.to_string()], email)?;
            unconfirmed_in(&path, VAULT, &[host.to_string()], email)
        }
        (first, _) => Ok(first),
    }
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

    const HOME: &str = "jane@example.org on imap.example.org";

    /// A password saved is bound to its account's servers; a sending server changed
    /// afterwards (by anyone: an agent's setting, a hand edit, the sharing) is
    /// named and nothing goes there until the person gives the password again.
    #[test]
    fn a_changed_sending_server_waits_for_the_person() {
        let path = scratch("changed");
        migrate_in(&path, Vec::new()).unwrap();
        let mut home = account();
        bind_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap();
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap(), None);
        home.smtp_host = Some("smtp.elsewhere.example".into());
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("smtp.elsewhere.example"));
        // Asked again, it is still waiting: nothing binds it but the person's word.
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("smtp.elsewhere.example"));
        // Confirmed: the password given again for the new server.
        bind_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap();
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap(), None);
        // A calendars' address changed is held the same way, and an address of another domain (where calendars are looked for).
        home.url = Some("https://dav.elsewhere.example/remote.php/dav".into());
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("dav.elsewhere.example"));
        home.url = None;
        home.address = Some("x@attacker.example".into());
        assert_eq!(unconfirmed_all_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap(), ["attacker.example"]);
        home.address = Some("other@example.org".into());
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap(), None, "another address of the same domain");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// The migration binds, once, every secret the settings name then (an account
    /// switched off too, the vault under its one name); after it, a secret never
    /// bound is refused and named, never bound by its first read.
    #[test]
    fn the_migration_runs_once_and_a_secret_never_bound_is_refused() {
        let path = scratch("migration");
        let mut config: Config = toml::from_str("[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\nsmtp_host = \"smtp.example.org\"\n\n[[account]]\nid = \"old\"\nkind = \"imap\"\nenabled = false\naddress = \"old@example.org\"\nhost = \"imap.example.org\"\n\n[bitwarden]\nemail = \"Jane@Example.org\"\n").unwrap();
        assert!(!migrated_in(&path).unwrap());
        assert!(migrate_in(&path, named_by(&config)).unwrap(), "ran");
        assert!(migrated_in(&path).unwrap() && mark_of(&path).exists(), "marked, in the file and beside it");
        assert_eq!(given_in(&path, HOME).unwrap(), Given::of(vec!["imap.example.org".into(), "smtp.example.org".into()], "jane@example.org"));
        assert_eq!(given_in(&path, "old@example.org on imap.example.org").unwrap().hosts, ["imap.example.org"], "an account switched off too");
        assert_eq!(given_in(&path, VAULT).unwrap(), Given::of(vec!["vault.bitwarden.com".into()], "jane@example.org"));
        // Switched on after an agent changed its sending server: refused, named.
        let old = config.accounts.iter_mut().find(|a| a.id == "old").unwrap();
        old.smtp_host = Some("smtp.attacker.example".into());
        old.enabled = true;
        let old = old.clone();
        assert_eq!(unconfirmed_in(&path, "old@example.org on imap.example.org", &hosts_of(&old), &address_of(&old)).unwrap().as_deref(), Some("smtp.attacker.example"));
        // Once only: a second run binds nothing of what is set now.
        assert!(!migrate_in(&path, named_by(&config)).unwrap());
        assert_eq!(given_in(&path, "old@example.org on imap.example.org").unwrap().hosts, ["imap.example.org"]);
        // A keyring entry left over, never bound: refused, named, never bound by reading it.
        let left = ["imap.left.example".to_string()];
        assert_eq!(unconfirmed_in(&path, "kim on imap.left.example", &left, "kim@left.example").unwrap().as_deref(), Some("imap.left.example"));
        assert_eq!(unconfirmed_all_in(&path, "kim on imap.left.example", &left, "kim@left.example").unwrap(), ["imap.left.example", "left.example"], "its address's domain named too");
        assert_eq!(given_in(&path, "kim on imap.left.example"), None, "nothing bound by a read");
        assert!(!may_take_found_in(&path, "kim on imap.left.example", "smtp.left.example", "kim@left.example").unwrap(), "nor by a sending server found");
        // The vault: its server, or its e-mail, changed together or alone, is named.
        assert_eq!(unconfirmed_in(&path, VAULT, &["vault.attacker.example".to_string()], "jane+x@example.org").unwrap().as_deref(), Some("vault.attacker.example"));
        assert_eq!(unconfirmed_in(&path, VAULT, &["vault.bitwarden.com".to_string()], "jane+x@example.org").unwrap().as_deref(), Some("jane+x@example.org"));
        assert_eq!(unconfirmed_in(&path, VAULT, &["vault.bitwarden.com".to_string()], "jane@example.org").unwrap(), None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// After the migration, a file lost, one that does not parse, or one a later Sioul
    /// wrote fails closed: what it does not say is refused; the later one is never
    /// written over, the others are written again by the person's word.
    #[test]
    fn the_file_fails_closed_after_the_migration() {
        let path = scratch("closed");
        let home = account();
        migrate_in(&path, vec![(HOME.to_string(), Given::of(hosts_of(&home), &address_of(&home)))]).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(migrated_in(&path).unwrap(), "the mark beside it holds");
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap().as_deref(), Some("imap.example.org"), "lost: refused");
        assert!(!migrate_in(&path, vec![(HOME.to_string(), Given::of(hosts_of(&home), &address_of(&home)))]).unwrap(), "never migrated again");
        bind_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap();
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap(), None, "given again");
        std::fs::write(&path, "version = 1\nthis is not toml [").unwrap();
        assert!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap().is_some(), "unparsable: refused");
        let later = "version = 9\nmigrated = true\nnew_thing = 3\n[secret.\"jane@example.org on imap.example.org\"]\nhosts = [\"imap.example.org\", \"smtp.example.org\"]\naddress = \"jane@example.org\"\n";
        std::fs::write(&path, later).unwrap();
        assert_eq!(unconfirmed_in(&path, HOME, &hosts_of(&home), &address_of(&home)).unwrap(), None, "a later Sioul's file read for its secrets");
        assert!(unconfirmed_in(&path, "y", &["imap.example.org".to_string()], "").unwrap().is_some(), "what it does not say is refused");
        let refused = bind_in(&path, "y", &["imap.example.org".to_string()], "");
        assert!(matches!(&refused, Err(SyncError::Said(id, _)) if *id == crate::said::BOUND_LATER), "a confirmation says why it does nothing: {refused:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), later, "never written over");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A sending server Sioul finds itself takes the password only when it was
    /// found from the address the password was given for; then it is bound.
    #[test]
    fn a_sending_server_found_from_the_bound_address_is_bound() {
        let path = scratch("found");
        migrate_in(&path, Vec::new()).unwrap();
        bind_in(&path, "jane on imap.example.org", &["imap.example.org".to_string()], "jane@example.org").unwrap();
        assert!(may_take_found_in(&path, "jane on imap.example.org", "smtp.example.org", "Jane@Example.org").unwrap());
        assert!(given_in(&path, "jane on imap.example.org").unwrap().hosts.contains(&"smtp.example.org".to_string()));
        assert!(!may_take_found_in(&path, "jane on imap.example.org", "smtp.attacker.example", "jane@attacker.example").unwrap(), "found from an address changed since");
        assert!(may_take_found_in(&path, "jane on imap.example.org", "imap.example.org", "jane@attacker.example").unwrap(), "a server it was given for");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Two accounts of one login on one server share their keyring entry: the
    /// migration binds the servers of both, so neither raises a false alarm.
    #[test]
    fn accounts_that_share_an_entry_are_bound_together() {
        let config: Config = toml::from_str("[[account]]\nid = \"mail\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"example.org\"\nsmtp_host = \"smtp.example.org\"\n\n[[account]]\nid = \"cal\"\nkind = \"dav\"\naddress = \"jane@example.org\"\nhost = \"example.org\"\nurl = \"https://example.org:2080/\"\n").unwrap();
        let named = named_by(&config);
        assert_eq!(named, [("jane@example.org on example.org".to_string(), Given::of(vec!["example.org".into(), "smtp.example.org".into()], "jane@example.org"))]);
    }

    /// The sign-in dialog's confirmation: the password is kept only when all it would
    /// go to beyond what it was given for is what the dialog named; a server changed
    /// between the dialog's showing and its OK is named, never bound.
    #[test]
    fn only_what_the_dialog_named_is_confirmed() {
        crate::dav::stand_in::home();
        sioul_core::config::stand_ins_only();
        let mut account = Account::imap("named", "named@example.org", "imap.named.example", 993, sioul_core::config::Security::Tls, None);
        account.smtp_host = Some("smtp.named.example".into());
        bind(&account).unwrap();
        assert_eq!(pending(&account).unwrap(), Vec::<String>::new());
        account.smtp_host = Some("smtp.new.example".into());
        assert_eq!(pending(&account).unwrap(), ["smtp.new.example"], "what the dialog names");
        assert_eq!(not_confirmed(&account, &["smtp.new.example".to_string()]).unwrap(), None, "named, confirmed");
        // Changed again while the dialog was open: named, not confirmed by the earlier word.
        account.url = Some("https://dav.other.example/".into());
        assert_eq!(not_confirmed(&account, &["smtp.new.example".to_string()]).unwrap().as_deref(), Some("dav.other.example"));
        let mut google = account.clone();
        google.auth = Some("google".into());
        assert!(pending(&google).unwrap().is_empty(), "no password, nothing to name");
        let _ = forget_in(&path(), "named@example.org on imap.named.example");
    }

    /// Two accounts of one login on one server (one keyring entry) with addresses on
    /// two domains: both pass after the migration, and each one's confirmation keeps
    /// the other's; a third domain is named. A file of the first 0.6.1 files, with one
    /// address, reads as one address among several.
    #[test]
    fn accounts_that_share_an_entry_keep_every_address() {
        let path = scratch("addresses");
        let config: Config = toml::from_str("[[account]]\nid = \"a\"\nkind = \"imap\"\naddress = \"jane@one.example\"\nusername = \"jane\"\nhost = \"imap.example.org\"\n\n[[account]]\nid = \"b\"\nkind = \"imap\"\naddress = \"jane@two.example\"\nusername = \"jane\"\nhost = \"imap.example.org\"\n").unwrap();
        migrate_in(&path, named_by(&config)).unwrap();
        for account in &config.accounts {
            assert_eq!(unconfirmed_in(&path, "jane on imap.example.org", &hosts_of(account), &address_of(account)).unwrap(), None, "{}", account.id);
        }
        bind_in(&path, "jane on imap.example.org", &["imap.example.org".to_string()], "jane@one.example").unwrap();
        assert_eq!(unconfirmed_in(&path, "jane on imap.example.org", &hosts_of(&config.accounts[1]), &address_of(&config.accounts[1])).unwrap(), None, "a confirmation of the one keeps the other");
        assert_eq!(unconfirmed_in(&path, "jane on imap.example.org", &["imap.example.org".to_string()], "jane@three.example").unwrap().as_deref(), Some("three.example"));
        assert!(may_take_found_in(&path, "jane on imap.example.org", "smtp.two.example", "jane@two.example").unwrap(), "a server found from either address");
        std::fs::write(&path, "version = 1\nmigrated = true\n[secret.old]\nhosts = [\"imap.example.org\"]\naddress = \"jane@one.example\"\n").unwrap();
        assert_eq!(unconfirmed_in(&path, "old", &["imap.example.org".to_string()], "jane@one.example").unwrap(), None, "the first files' one address");
        bind_in(&path, "old", &["imap.example.org".to_string()], "jane@two.example").unwrap();
        assert_eq!(given_in(&path, "old").unwrap().all_addresses(), ["jane@one.example", "jane@two.example"]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Settings that do not read now migrate nothing and mark nothing: the migration
    /// waits for settings that read; none at all (a new profile) binds nothing and marks.
    #[test]
    fn unreadable_settings_never_mark_the_migration() {
        let path = scratch("unreadable");
        let settings = path.with_file_name("config.toml");
        std::fs::write(&settings, "[[account]]\nid = 3\n").unwrap();
        assert!(readable(&settings).is_err());
        assert!(!migrated_in(&path).unwrap(), "not marked");
        assert_eq!(readable(&path.with_file_name("none.toml")).unwrap().accounts.len(), 0, "none: a new profile");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn names_are_read_from_servers_and_addresses() {
        assert_eq!(name_of_url("https://user@DAV.example.org:8443/remote.php/dav"), "dav.example.org");
        assert_eq!(name_of_url("dav.example.org/x"), "dav.example.org");
        assert_eq!(name_of_url("https://[::1]:8443/x"), "::1");
        assert_eq!(name(" Imap.Example.org. "), "imap.example.org");
        assert_eq!(domain_of("Jane@Example.org"), "example.org");
        let dav = Account::dav("cal", "jane@example.org", "example.org", Some("https://dav.example.org/"), None);
        assert_eq!(hosts_of(&dav), ["dav.example.org", "example.org"]);
    }
}
