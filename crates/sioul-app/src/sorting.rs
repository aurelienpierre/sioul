// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sorting of new mail on the server, the same on every device
//! (docs/client.md, "Filters"; `sioul_sync::sorting`): what your own spam
//! filter moves into the Junk folder (`spam::after_fetch`), and what your
//! mail filters and the rules that act on the server do (`filters::after_fetch`).
//! The window's watchers (`backend::sort_on_server`, on a computer, and on a
//! phone while Sioul is on its screen) and the phone's background step
//! (`steps::fetch_mail`) call `after_fetch` here after each fetch.
//!
//! One device sorts each account, a phone first (the lease part
//! `sorting`): this device's claim is renewed before it decides, saying
//! whether it is a phone whose background steps run, and which accounts it
//! fetched lately. A device that does not sort an account still fetches and
//! shows its mail, ties it to projects and runs the rules that write here
//! (`arrivals`), judges its topics and tells what reaches you; it keeps what
//! it fetched (`Left`), to sort it should it take the sorting over, and
//! still passes your filters with nothing new: its own retries, the
//! automatic replies it owes, and its word in the logbook of claims, which
//! the device that sorts waits for before it answers anyone.

use crate::backend::load_config;
use sioul_core::config::{Account, Config};
use sioul_sync::sorting::{Left, Renewing};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// What one process knows of its own fetches, for the sorting: the
/// window's (`backend::Shared::sorting`), the phone's background step's (`steps`).
#[derive(Debug, Default)]
pub(crate) struct Here {
    /// Whether each account's last fetch in this process went through.
    fetched: BTreeMap<String, bool>,
    /// What it fetched of accounts another device sorted.
    left: Left,
    /// Who sorted each account at this process's last decision: the other
    /// device's name, "" for this one; its change said in the log (`said`).
    sorted_by: BTreeMap<String, String>,
}

impl Here {
    pub(crate) const fn new() -> Here {
        Here { fetched: BTreeMap::new(), left: Left::new(), sorted_by: BTreeMap::new() }
    }

    /// Who sorts `account` now (`who`: another device's name, "" for this
    /// one): the log's line when it changed since this process last decided,
    /// for a person checking a phone (docs/android.md, "Checking the sorting
    /// on a phone"); none when it is as it was.
    fn said(&mut self, account: &str, who: &str) -> Option<String> {
        if self.sorted_by.get(account).is_some_and(|was| was == who) {
            return None;
        }
        self.sorted_by.insert(account.to_string(), who.to_string());
        Some(if who.is_empty() { format!("{account}: sorted on this device") } else { format!("{account}: sorted by {who}") })
    }
}

/// An account's fetch here went through or not: an account this device
/// cannot fetch (no password here, the network down) is listed no more in
/// its claim, and another device sorts it.
pub(crate) fn fetched(here: &Mutex<Here>, account: &str, ok: bool) {
    here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).fetched.insert(account.to_string(), ok);
}

/// Whether this device's claim says "a phone": a phone whose background
/// steps run (`[dnd] background`), which fetch all day. A phone whose steps
/// are off fetches only while Sioul is on its screen: it claims as a
/// computer does.
fn phone(config: &Config) -> bool {
    cfg!(target_os = "android") && config.dnd.background
}

/// This device's renewal: now, when you were last at it (`active`), whether
/// it is a phone, the accounts it fetches, and how its fetches went.
fn renewing(here: &Mutex<Here>, config: &Config, active: i64) -> Renewing {
    let fetched = here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).fetched.clone();
    let syncing = config.accounts.iter().filter(|a| a.syncs()).map(|a| a.id.clone()).collect();
    Renewing { now: jiff::Timestamp::now().as_second(), active, phone: phone(config), syncing, fetched }
}

/// This device's claim on the sorting renewed now, a fetch or not: the
/// phone's background step at its start, so that the step's send carries
/// it (each step, every quarter of an hour, a round of mail or not).
pub(crate) fn renew(here: &Mutex<Here>, active: i64) {
    let _ = crate::share::sorting_claims(&renewing(here, &load_config(), active));
}

/// This device's claim given back: its background steps turned off on a
/// phone, Sioul quitting on a computer. The others sort at once.
pub(crate) fn close() {
    crate::share::sorting_closed();
}

/// Whether this device sorts `account` now, its claim renewed first
/// (`sioul_sync::sorting::sorts_here`). Sharing off, or its key not read
/// here: it sorts what it fetches, as before the lease; the server's mark
/// keeps each message to one device.
fn sorts(here: &Mutex<Here>, config: &Config, account: &str, active: i64) -> bool {
    let renewing = renewing(here, config, active);
    let elsewhere = crate::share::sorting_claims(&renewing).and_then(|(own, claims)| sioul_sync::sorting::sorter(&claims, account, renewing.now).filter(|c| c.computer != own).map(|c| c.name.clone()));
    let who = elsewhere.clone().unwrap_or_default();
    if let Some(line) = here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).said(account, &who) {
        eprintln!("sioul: sorting: {line}");
    }
    elsewhere.is_none()
}

/// Whether this device has what it kept of `account` to sort now: it
/// kept some while another device sorted it, and it sorts it now (that
/// device stopped). Asked at a fetch that brought nothing, so that what came
/// meanwhile is sorted without waiting for new mail, which may be hours away.
pub(crate) fn takes_over(here: &Mutex<Here>, account: &Account, active: i64) -> bool {
    let held = here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).left.holds(&account.id);
    held && sorts(here, &load_config(), &account.id, active)
}

/// What the sorting did after a fetch.
#[derive(Debug, Default)]
pub(crate) struct Sorted {
    /// Moved into the Junk folder by your own spam filter.
    pub(crate) moved: usize,
    /// What your mail filters did, could not do, and what is to be told all the same.
    pub(crate) filtered: crate::filters::Filtered,
    /// This device sorted this account's new mail.
    pub(crate) here: bool,
}

/// After a fetch of `account` (`new`: its inbox's arrivals, maybe none;
/// `first`: its first fetch here, nothing sorted then), on a thread that
/// may wait for the server: sorted here when this device sorts the account
/// now (`sorts`), what it left before taken along (a takeover: the phone
/// stopped between two of its rounds); else the arrivals kept for later,
/// and your filters passed with nothing new.
pub(crate) fn after_fetch(here: &Mutex<Here>, account: &Account, new: &[PathBuf], first: bool, active: i64) -> Sorted {
    if first {
        return Sorted { filtered: crate::filters::after_fetch(account, new, true), here: true, ..Sorted::default() };
    }
    let config = load_config();
    let now = jiff::Timestamp::now().as_second();
    if sorts(here, &config, &account.id, active) {
        let files = with_left(here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).left.take(&account.id, now), new, |file| crate::files::metadata(file).is_ok());
        let moved = crate::spam::after_fetch(account, &files, false);
        let filtered = crate::filters::after_fetch(account, &files, false);
        return Sorted { moved, filtered, here: true };
    }
    here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).left.keep(&account.id, new, now);
    // Never the new arrivals: the device that sorts them does. What this device owes or retries goes on.
    Sorted { filtered: crate::filters::after_fetch(account, &[], false), ..Sorted::default() }
}

/// What a takeover sorts: what was left before and is still in its place
/// (`present`: a message read since has moved to another file, and is no
/// arrival to sort any more), oldest first, then the new arrivals, each once.
fn with_left(left: Vec<PathBuf>, new: &[PathBuf], present: impl Fn(&PathBuf) -> bool) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = left.into_iter().filter(|f| !new.contains(f) && present(f)).collect();
    files.extend(new.iter().cloned());
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A takeover sorts what was left first, then what just came, each once;
    /// a message whose file moved since (read, so no arrival any more) is
    /// left out.
    #[test]
    fn a_takeover_sorts_what_was_left_then_what_came() {
        let file = |n: &str| PathBuf::from(format!("/inbox/new/{n}"));
        let left = vec![file("a"), file("b"), file("c")];
        let new = vec![file("c"), file("d")];
        let sorted = with_left(left, &new, |f| *f != file("b"));
        assert_eq!(sorted, vec![file("a"), file("c"), file("d")]);
        assert_eq!(with_left(Vec::new(), &new, |_| true), new, "nothing left: the arrivals alone");
    }

    /// Who sorts an account is said in the log when it changes, once: a
    /// person checking a phone reads the hand-over there.
    #[test]
    fn who_sorts_is_said_when_it_changes() {
        let mut here = Here::new();
        assert_eq!(here.said("home", "").as_deref(), Some("home: sorted on this device"));
        assert_eq!(here.said("home", ""), None, "as it was");
        assert_eq!(here.said("home", "Phone").as_deref(), Some("home: sorted by Phone"));
        assert_eq!(here.said("work", "Phone").as_deref(), Some("work: sorted by Phone"), "each account its own");
        assert_eq!(here.said("home", "").as_deref(), Some("home: sorted on this device"), "taken over");
    }

    /// A phone claims as a phone only while its background steps run; a
    /// computer never does.
    #[test]
    fn a_phone_claims_as_one_only_while_its_steps_run() {
        let on: Config = toml::from_str("[dnd]\nbackground = true\n").unwrap();
        let off: Config = toml::from_str("[dnd]\nbackground = false\n").unwrap();
        assert_eq!(phone(&on), cfg!(target_os = "android"));
        assert!(!phone(&off), "steps off: Sioul fetches only while on the screen, as a computer's");
    }

    /// The claim lists the accounts that sync here, each as its last fetch
    /// went in this process; one not fetched yet keeps what the claim said.
    #[test]
    fn the_renewal_says_how_the_fetches_went() {
        let config: Config = toml::from_str("[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"jane@work.example\"\nhost = \"imap.work.example\"\n[[account]]\nid = \"cards\"\nkind = \"dav\"\naddress = \"jane@example.org\"\nhost = \"dav.example.org\"\n").unwrap();
        let here = Mutex::new(Here::new());
        fetched(&here, "home", true);
        fetched(&here, "work", false);
        let renewal = renewing(&here, &config, 42);
        assert_eq!(renewal.syncing.iter().map(String::as_str).collect::<Vec<_>>(), ["home", "work"], "mail accounts only");
        assert_eq!(renewal.fetched.get("home"), Some(&true));
        assert_eq!(renewal.fetched.get("work"), Some(&false));
        assert_eq!(renewal.active, 42);
        assert_eq!(sioul_sync::sorting::listed(&renewal.syncing, &renewal.fetched, None).into_iter().collect::<Vec<_>>(), ["home"]);
    }
}
