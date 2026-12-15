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
//! `sorting`). Who decides and how is `sioul_sync::sorting::decide`, pure:
//! this module reads what it needs (the claims, renewed here first, this
//! device's marks, the inbox as kept here), sorts what it says, then raises
//! this device's mark. Only a computer's window and a phone's background
//! service claim; Sioul's window on a phone reads the claims and sorts
//! when they say so, without claiming (the review of phone-sorts, S5: a
//! phone whose service Android stopped would otherwise claim as a phone
//! each time its window opens, and nobody would sort once it is put away).
//!
//! A device that does not sort an account still fetches and shows its mail,
//! ties it to projects and runs the rules that write here (`arrivals`),
//! judges its topics and tells what reaches you; it raises its mark to the
//! sorter's, and still passes your filters with nothing new: its own
//! retries, the automatic replies it owes, its word in the logbook of
//! claims, which the device that sorts waits for before it answers anyone,
//! and your spam filter's moves that failed here before (`spam::after_fetch`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::load_config;
use sioul_core::config::{Account, Config, state_dir};
use sioul_sync::sorting::{Decision, Kept, Looked, Marks, Renewing};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// How long an account is not claimed after an automatic reply could not
/// be sent from it here (seconds): the network may keep this device from
/// sending (a mobile network that blocks submission), and another device
/// sends meanwhile (S4).
pub(crate) const SEND_FAILED_FOR: i64 = 60 * 60;

/// What one process knows of its own fetches, for the sorting: the
/// window's (`backend::Shared::sorting`), the phone's background step's (`steps`).
#[derive(Debug, Default)]
pub(crate) struct Here {
    /// Whether each account's last fetch in this process went through.
    fetched: BTreeMap<String, bool>,
    /// When an automatic reply of each account last failed to go from here (Unix seconds).
    send_failed: BTreeMap<String, i64>,
    /// Who sorted each account at this process's last decision: the other
    /// device's name, "" for this one; its change said in the log (`said`).
    sorted_by: BTreeMap<String, String>,
}

impl Here {
    pub(crate) const fn new() -> Here {
        Here { fetched: BTreeMap::new(), send_failed: BTreeMap::new(), sorted_by: BTreeMap::new() }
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

/// Whether this process claims the sorting: a computer's, and a phone's
/// background service, whose steps fetch all day (S5). Sioul's window on a
/// phone only reads the claims.
fn claims_here(phone: bool, service: bool) -> bool {
    !phone || service
}

/// Whether this device can do every act the sorting of an account may ask
/// (S4): a table for your spam filter when it moves or flags anything
/// (`needs_table`, `table`); when a rule sends an automatic reply
/// (`replies`), an outgoing server for the account (`smtp`) and no reply
/// that failed to go from here within the hour (`failed_lately`). Pure.
fn can_sort(needs_table: bool, table: bool, replies: bool, smtp: bool, failed_lately: bool) -> bool {
    (!needs_table || table) && (!replies || (smtp && !failed_lately))
}

/// Whether a rule that acts on the server sends an automatic reply.
fn replies(config: &Config) -> bool {
    use sioul_core::wiring::fetch;
    fetch::server_rules_here(config).iter().any(|rule| rule.then.action == fetch::REPLY)
}

/// This device's renewal: now, when you were last at it (`active`), whether
/// it is a phone's service, the accounts it fetches, which of them it can
/// sort now (its last fetch here went through, and every act asked of it
/// it can do), and how far it sorted each.
fn renewing(here: &Mutex<Here>, config: &Config, active: i64) -> Renewing {
    let now = jiff::Timestamp::now().as_second();
    let (fetched, send_failed) = {
        let here = here.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (here.fetched.clone(), here.send_failed.clone())
    };
    let filter = sioul_core::spam::Filter::of(config);
    let (needs_table, table) = (!filter.actions.idle(), filter.table.present());
    let replies = replies(config);
    let mut able = BTreeMap::new();
    for account in config.accounts.iter().filter(|a| a.syncs()) {
        let failed = send_failed.get(&account.id).is_some_and(|at| now - at < SEND_FAILED_FOR);
        let sorts = can_sort(needs_table, table, replies, account.smtp_host.is_some(), failed);
        // Its last fetch said, or, unable now, said so; else what the claim said (a process just begun).
        match fetched.get(&account.id) {
            Some(ok) => able.insert(account.id.clone(), *ok && sorts),
            None if !sorts => able.insert(account.id.clone(), false),
            None => None,
        };
    }
    let syncing = config.accounts.iter().filter(|a| a.syncs()).map(|a| a.id.clone()).collect();
    let sorted = Marks::load(&Marks::path(&state_dir())).marks;
    Renewing { now, active, phone: cfg!(target_os = "android"), syncing, able, sorted }
}

/// This device's claim on the sorting renewed now, a fetch or not: the
/// phone's background step at its start, so that the step's send carries
/// it (each step, a round of mail or not). Nothing from a phone's window.
pub(crate) fn renew(here: &Mutex<Here>, active: i64) {
    if claims_here(cfg!(target_os = "android"), crate::steps::in_service()) {
        let _ = crate::share::sorting_claims(&renewing(here, &load_config(), active));
    }
}

/// This device's claim given back: its background steps turned off on a
/// phone, Sioul quitting on a computer. The others sort at once.
pub(crate) fn close() {
    crate::share::sorting_closed();
}

/// Every device's claim on the sorting as it reads now, this process's
/// renewed first when it claims (`claims_here`), with this device's id;
/// sharing off, or its key not read: none, and this device sorts what it
/// fetches, as before the lease.
fn view(here: &Mutex<Here>, config: &Config, active: i64) -> (String, Vec<sioul_sync::lease::Claim>) {
    let seen = if claims_here(cfg!(target_os = "android"), crate::steps::in_service()) { crate::share::sorting_claims(&renewing(here, config, active)) } else { crate::share::sorting_claims_read() };
    seen.unwrap_or_default()
}

/// What this device does with `account` after a fetch (`new`), as
/// `sioul_sync::sorting::decide` says from the claims, this device's mark
/// and the inbox as kept here; who sorts said in the log when it changed.
fn decision(here: &Mutex<Here>, config: &Config, account: &Account, new: &[PathBuf], active: i64) -> Decision {
    let (device, claims) = view(here, config, active);
    let own = Marks::load(&Marks::path(&state_dir())).marks.get(&account.id).copied();
    let inbox: Vec<Kept> = sioul_sync::filters::inbox_files(account).iter().filter_map(|f| Kept::of(f)).collect();
    let now = jiff::Timestamp::now().as_second();
    let looked = Looked { claims: &claims, account: &account.id, device: &device, now, own, inbox: &inbox, new };
    let decided = sioul_sync::sorting::decide(&looked, sioul_core::mailnote::arrived_at);
    let who = decided.elsewhere.clone().unwrap_or_default();
    if let Some(line) = here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).said(&account.id, &who) {
        eprintln!("sioul: sorting: {line}");
    }
    decided
}

/// Whether this device has something of `account` to sort now with nothing
/// new fetched: what lies above the last sorter's mark while this device
/// sorts (it took the sorting over, or a round of its stopped before its
/// sort), so that it is sorted without waiting for new mail, which may be
/// hours away.
pub(crate) fn takes_over(here: &Mutex<Here>, account: &Account, active: i64) -> bool {
    let decided = decision(here, &load_config(), account, &[], active);
    decided.sorts && !decided.files.is_empty()
}

/// What the sorting did after a fetch.
#[derive(Debug, Default)]
pub(crate) struct Sorted {
    /// Moved by your own spam filter into the Junk folder, and forged mail into its folder.
    pub(crate) moved: usize,
    /// The forged mail moved into its folder, for the window's line with Undo (`spam::forged_back`).
    pub(crate) forged: Vec<sioul_core::forged::Moved>,
    /// What your mail filters did, could not do, and what is to be told all the same.
    pub(crate) filtered: crate::filters::Filtered,
}

/// After a fetch of `account` (`new`: its inbox's arrivals, maybe none;
/// `first`: its first fetch here, nothing sorted then, its mark set to the
/// inbox's highest UID), on a thread that may wait for the server: sorted
/// here when this device sorts the account now, what lies above the last
/// sorter's mark (`decision`), and this device's mark raised once sorted;
/// else its mark raised to the sorter's, and your filters and your spam
/// filter passed with nothing new. Sorting, forged mail goes first into its
/// folder when the account says so (`spam::forged_after_fetch`: only once
/// `read_words` read every device's latest words, docs/porch.md, "Forged
/// mail"), then what your spam filter moves, then your filters: a move on
/// the server is the sorter's alone, as the spam filter's is.
pub(crate) fn after_fetch(here: &Mutex<Here>, account: &Account, new: &[PathBuf], first: bool, active: i64, read_words: impl FnOnce() -> bool) -> Sorted {
    let marks = Marks::path(&state_dir());
    if first {
        let top = sioul_sync::filters::inbox_files(account).iter().filter_map(|f| Kept::of(f)).max_by_key(|k| (k.validity, k.uid));
        if let Some(top) = top
            && let Err(e) = Marks::raise(&marks, &account.id, (top.validity, top.uid))
        {
            eprintln!("sioul: sorting: {}: {e}", account.id);
        }
        return Sorted { filtered: crate::filters::after_fetch(account, new, true), ..Sorted::default() };
    }
    let config = load_config();
    let decided = decision(here, &config, account, new, active);
    let sorted = if decided.sorts {
        let forged = crate::spam::forged_after_fetch(account, &decided.files, false, read_words);
        let moved = forged.len() + crate::spam::after_fetch(account, &decided.files, false);
        let filtered = crate::filters::after_fetch(account, &decided.files, false);
        if filtered.replies_failed > 0 {
            here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_failed.insert(account.id.clone(), jiff::Timestamp::now().as_second());
        }
        Sorted { moved, forged, filtered }
    } else {
        // Never the new arrivals: the device that sorts them does, forged mail included. What this device owes or retries goes on.
        Sorted { moved: crate::spam::after_fetch(account, &[], false), filtered: crate::filters::after_fetch(account, &[], false), ..Sorted::default() }
    };
    // Raised once sorted: a process stopped before this line sorts it again at its next fetch.
    if let Some(mark) = decided.mark
        && let Err(e) = Marks::raise(&marks, &account.id, mark)
    {
        eprintln!("sioul: sorting: {}: {e}", account.id);
    }
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Forged mail moves into its folder only where the account is sorted now,
    /// before the spam filter, through this module's one function: the window
    /// and the phone's step never move it themselves (the merge of next-0.5.5
    /// into phone-sorts: each called `spam::forged_after_fetch` on its own
    /// arrivals before). Read from the sources, comments left out.
    #[test]
    fn forged_mail_moves_only_where_the_account_is_sorted() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let code = |path: &str| std::fs::read_to_string(root.join(path)).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let sorting = code("src/sorting.rs");
        let body = sorting.split("pub(crate) fn after_fetch(").nth(1).unwrap().split("\n}\n").next().unwrap();
        // From the decision on: an account's first fetch sorts nothing and returns before it.
        let decided = &body[body.find("if decided.sorts {").expect("the sorting's branch")..];
        let (sorts, elsewhere) = decided.split_once("} else {").unwrap();
        let (forged, spam, filters) = (sorts.find("spam::forged_after_fetch(").unwrap(), sorts.find("spam::after_fetch(").unwrap(), sorts.find("filters::after_fetch(").unwrap());
        assert!(forged < spam && spam < filters, "{sorts}");
        assert!(!elsewhere.contains("forged_after_fetch"), "a device that does not sort moves no forged mail");
        for path in ["src/backend.rs", "src/steps.rs"] {
            assert!(!code(path).contains("forged_after_fetch("), "{path} moves forged mail outside the sorting");
        }
    }

    /// Only a computer and a phone's background service claim (S5): Sioul's
    /// window on a phone reads the claims, whatever its setting says.
    #[test]
    fn only_a_computer_or_a_phones_service_claims() {
        assert!(claims_here(false, false), "a computer's window");
        assert!(claims_here(true, true), "a phone's background service");
        assert!(!claims_here(true, false), "a phone's window: reads only");
    }

    /// An account is listed only where every act its sorting may ask can be
    /// done (S4): a spam table when the spam filter moves or flags; an
    /// outgoing server, and no reply failed within the hour, when a rule
    /// replies.
    #[test]
    fn an_account_is_claimed_only_where_it_can_be_sorted() {
        assert!(can_sort(false, false, false, false, false), "nothing asked");
        assert!(!can_sort(true, false, false, true, false), "the spam filter acts, no table here yet");
        assert!(can_sort(true, true, false, false, false));
        assert!(!can_sort(false, false, true, false, false), "a rule replies, no outgoing server");
        assert!(!can_sort(false, false, true, true, true), "a reply failed from here within the hour");
        assert!(can_sort(true, true, true, true, false));
    }

    /// The renewal lists the mail accounts that sync here, each as its last
    /// fetch went in this process, an account unable to be sorted here said
    /// so whether fetched or not; one not fetched yet keeps what the claim said.
    #[test]
    fn the_renewal_says_what_this_device_can_sort() {
        let config: Config = toml::from_str("[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"jane@example.org\"\nhost = \"imap.example.org\"\n[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"jane@work.example\"\nhost = \"imap.work.example\"\n[[account]]\nid = \"club\"\nkind = \"imap\"\naddress = \"jane@club.example\"\nhost = \"imap.club.example\"\n[[account]]\nid = \"cards\"\nkind = \"dav\"\naddress = \"jane@example.org\"\nhost = \"dav.example.org\"\n").unwrap();
        let here = Mutex::new(Here::new());
        fetched(&here, "home", true);
        fetched(&here, "work", false);
        let renewal = renewing(&here, &config, 42);
        assert_eq!(renewal.syncing.iter().map(String::as_str).collect::<Vec<_>>(), ["club", "home", "work"], "mail accounts only");
        // With the usual spam settings and no rule replying, as in these stand-in folders.
        let usual = can_sort(!sioul_core::spam::Filter::of(&config).actions.idle(), false, false, false, false);
        assert_eq!(renewal.able.get("home"), Some(&usual));
        assert_eq!(renewal.able.get("work"), Some(&false));
        assert_eq!(renewal.able.get("club"), if usual { None } else { Some(&false) }, "not fetched yet: the claim says");
        assert_eq!(renewal.active, 42);
        assert_eq!(renewal.phone, cfg!(target_os = "android"));
    }
}
