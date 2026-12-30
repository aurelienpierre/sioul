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
use std::path::{Path, PathBuf};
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
/// (S4): what the sorting runs can run here (`runs`, H1 of the second
/// review: `runs_here`); when a rule sends an automatic reply (`replies`),
/// an outgoing server for the account (`smtp`) and no reply that failed to
/// go from here within the hour (`failed_lately`). Pure.
fn can_sort(runs: bool, replies: bool, smtp: bool, failed_lately: bool) -> bool {
    runs && (!replies || (smtp && !failed_lately))
}

/// Whether what the sorting runs can run on this device (H1 of the second
/// review of phone-sorts): your spam filter's table reads when the filter
/// moves or flags anything (`needs_table`, `table`), and your rules run
/// here (`rules_run`). A table of another format (a newer Sioul trained it,
/// and the one before it too) or a list of rules a newer Sioul wrote makes
/// this device give the sorting to one that can, rather than pass over that
/// mail with nothing judged nor filed.
fn runs_here(needs_table: bool, table: &Path, rules: &Path) -> bool {
    (!needs_table || sioul_core::spam::table::Table::cached(table).is_some()) && rules_run(rules)
}

/// Whether your rules run here, as far as the sorting needs them: their
/// list reads (none there: no rules), is not of a newer format
/// (`Rules::read_only`: nothing in it runs here, Mail's filters included),
/// and holds no rule that is on, acts on a message as it arrives, and that
/// this Sioul does not know (`Rule::unknown`, kept and never run): a newer
/// Sioul's act on the server, or a known act on a condition this one cannot
/// read.
fn rules_run(path: &Path) -> bool {
    use sioul_core::wiring::{declare, store::Rules};
    let Ok(rules) = Rules::load(path) else { return false };
    let unknown_on_arrival = |r: &sioul_core::wiring::store::Rule| {
        r.on && !r.unknown.is_empty() && r.when.kind == "message" && r.when.event == "arrives" && r.then.kind == "message" && (declare::at_fetch(&r.then.kind, &r.then.action) || declare::of("message").is_none_or(|kind| kind.action(&r.then.action).is_none()))
    };
    !rules.read_only() && !rules.rules.iter().any(unknown_on_arrival)
}

/// `runs_here` with this device's spam filter and rules, as `config` sets them.
fn runs_here_now(config: &Config) -> bool {
    let filter = sioul_core::spam::Filter::of(config);
    runs_here(!filter.actions.idle(), &filter.table, &sioul_core::wiring::store::path())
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
    let runs = runs_here_now(config);
    let replies = replies(config);
    let mut able = BTreeMap::new();
    for account in config.accounts.iter().filter(|a| a.syncs()) {
        let failed = send_failed.get(&account.id).is_some_and(|at| now - at < SEND_FAILED_FOR);
        let sorts = can_sort(runs, replies, account.smtp_host.is_some(), failed);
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
    if here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).said(&account.id, &who).is_some() {
        eprintln!("sioul: sorting: an account's mail is sorted {}", if who.is_empty() { "on this device" } else { "by another device" });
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
    /// The forged mail moved into its folder, for the window's line with Undo (`spam::forged_back`),
    /// and whether some stayed for want of the other devices' words, which the window says (`ForgedFetched::moved_or_said`).
    pub(crate) forged: crate::spam::ForgedFetched,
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
/// the server is the sorter's alone, as the spam filter's is. Forged mail
/// held for want of the words, sorting or not, is offered again at each
/// round within two days (`spam::forged_held_after_fetch`, M1 of the second
/// review): the mark passed over it.
pub(crate) fn after_fetch(here: &Mutex<Here>, account: &Account, new: &[PathBuf], first: bool, active: i64, read_words: impl FnOnce() -> bool) -> Sorted {
    let marks = Marks::path(&state_dir());
    if first {
        let top = sioul_sync::filters::inbox_files(account).iter().filter_map(|f| Kept::of(f)).max_by_key(|k| (k.validity, k.uid));
        if let Some(top) = top
            && let Err(e) = Marks::raise(&marks, &account.id, (top.validity, top.uid))
        {
            eprintln!("sioul: sorting: an account: {e}");
        }
        return Sorted { filtered: crate::filters::after_fetch(account, new, true), ..Sorted::default() };
    }
    // One process of this device at a time, from the decision to the mark (L1): the other's round covers this one's.
    let _held = match sioul_sync::sorting::hold(&state_dir(), &account.id) {
        sioul_sync::sorting::Hold::Here(file) => file,
        sioul_sync::sorting::Hold::Busy => {
            eprintln!("sioul: sorting: an account: sorted now by another process of this device; left to it");
            return Sorted::default();
        }
    };
    let config = load_config();
    let decided = decision(here, &config, account, new, active);
    // Sorting what nobody lists, with a table or rules this device cannot run (H1): its mark stays, so
    // that a device that can sorts that mail when it takes over, not only what comes after.
    let mark = if decided.sorts && !runs_here_now(&config) { None } else { decided.mark };
    let sorted = if decided.sorts {
        let forged = crate::spam::forged_held_after_fetch(account, &decided.files, read_words);
        let moved = forged.moved.len() + crate::spam::after_fetch(account, &decided.files, false);
        let filtered = crate::filters::after_fetch(account, &decided.files, false);
        if filtered.replies_failed > 0 {
            here.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_failed.insert(account.id.clone(), jiff::Timestamp::now().as_second());
        }
        Sorted { moved, forged, filtered }
    } else {
        // Never the new arrivals: the device that sorts them does, forged mail included. What this device owes, retries
        // or held goes on: forged mail held here for want of the words (M1), the spam filter's failed moves, the filters'.
        let forged = crate::spam::forged_held_after_fetch(account, &[], read_words);
        let moved = forged.moved.len() + crate::spam::after_fetch(account, &[], false);
        Sorted { moved, forged, filtered: crate::filters::after_fetch(account, &[], false) }
    };
    // Raised once sorted: a process stopped before this line sorts it again at its next fetch.
    if let Some(mark) = mark
        && let Err(e) = Marks::raise(&marks, &account.id, mark)
    {
        eprintln!("sioul: sorting: an account: {e}");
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
        // One process of this device at a time (L1): the lock taken before the decision.
        assert!(body.find("sorting::hold(").unwrap() < body.find("decision(here").unwrap(), "{body}");
        // From the decision on: an account's first fetch sorts nothing and returns before it.
        let decided = &body[body.find("if decided.sorts {").expect("the sorting's branch")..];
        let (sorts, elsewhere) = decided.split_once("} else {").unwrap();
        let (forged, spam, filters) = (sorts.find("spam::forged_held_after_fetch(account, &decided.files,").unwrap(), sorts.find("spam::after_fetch(").unwrap(), sorts.find("filters::after_fetch(").unwrap());
        assert!(forged < spam && spam < filters, "{sorts}");
        assert!(!elsewhere.contains("forged_after_fetch"), "a device that does not sort moves no forged mail of this round");
        assert!(elsewhere.contains("spam::forged_held_after_fetch(account, &[],"), "only what it held before (M1)");
        for path in ["src/backend.rs", "src/steps.rs"] {
            assert!(!code(path).contains("forged_after_fetch("), "{path} moves forged mail outside the sorting");
        }
    }

    /// The phone's background switch says that it sorts your mail on the
    /// server (L3 of the second review of phone-sorts): unticking it is the
    /// way to keep the phone from sorting, and nothing said so. Each
    /// catalog read as written, in its own language.
    #[test]
    fn the_background_switch_says_the_phone_sorts_the_mail() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sioul-core/locales");
        for (language, words) in [("en", "sorts your mail on the server"), ("fr", "trie aussi vos courriels sur le serveur")] {
            let catalog = std::fs::read_to_string(root.join(language).join("sioul.ftl")).unwrap();
            let help = catalog.lines().find(|l| l.starts_with("set-dnd-background-help =")).unwrap();
            assert!(help.contains(words), "{language}: {help}");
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
    /// done (S4): what the sorting runs runs here (H1: `runs_here`); an
    /// outgoing server, and no reply failed within the hour, when a rule
    /// replies.
    #[test]
    fn an_account_is_claimed_only_where_it_can_be_sorted() {
        assert!(can_sort(true, false, false, false), "nothing more asked");
        assert!(!can_sort(false, false, true, false), "the spam table or the rules cannot run here");
        assert!(!can_sort(true, true, false, false), "a rule replies, no outgoing server");
        assert!(!can_sort(true, true, true, true), "a reply failed from here within the hour");
        assert!(can_sort(true, true, true, false));
    }

    /// A folder of this test's own, fresh.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-sorting-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A device whose spam table is there but does not read (made by a
    /// Sioul of another format, the one before it too, or damaged) cannot
    /// sort while the spam filter moves or flags (H1 of the second review:
    /// the file being there was enough before, and the mark then passed
    /// over that mail with nothing judged). A table that reads is enough;
    /// with the filter idle, none is needed.
    #[test]
    fn a_spam_table_that_does_not_read_gives_the_sorting_away() {
        let dir = scratch("table");
        let (table, rules) = (dir.join("table.bin"), dir.join("rules.toml"));
        assert!(!runs_here(true, &table, &rules), "no table");
        std::fs::write(&table, b"SIOULSPM made by a newer Sioul, not this one's format").unwrap();
        assert!(table.exists(), "there, as the review's phone had it");
        assert!(!runs_here(true, &table, &rules), "there, but refused");
        std::fs::write(sioul_core::spam::table::previous(&table), b"another table of that format").unwrap();
        assert!(!runs_here(true, &table, &rules), "the one before it refused too");
        assert!(runs_here(false, &table, &rules), "the spam filter does nothing: no table needed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A device whose rules a newer Sioul wrote (a newer format: nothing
    /// runs here, Mail's filters included), or that holds a rule on arrival
    /// it does not know, cannot sort (H1); a rule it does not know that is
    /// off, or that acts elsewhere than on mail, is no reason; no rules
    /// file, no rules.
    #[test]
    fn rules_a_newer_sioul_wrote_give_the_sorting_away() {
        let dir = scratch("rules");
        let rules = dir.join("rules.toml");
        assert!(rules_run(&rules), "no file: no rules");
        let rule = |on: bool, action: &str, field: &str| format!("[[rule]]\nid = \"r\"\non = {on}\nsince = 1795000000\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [ {{ field = \"{field}\", test = \"has-words\", value = [\"x\"] }} ]\nthen.type = \"message\"\nthen.action = \"{action}\"\nthen.with.folder = \"INBOX.Shop\"\n");
        std::fs::write(&rules, format!("version = 1\n\n{}", rule(true, "move-to-folder", "subject"))).unwrap();
        assert!(rules_run(&rules), "a rule this Sioul knows");
        std::fs::write(&rules, format!("version = {}\n\n{}", sioul_core::wiring::store::FORMAT + 1, rule(true, "move-to-folder", "subject"))).unwrap();
        assert!(!rules_run(&rules), "a newer format: nothing runs here");
        std::fs::write(&rules, format!("version = 1\n\n{}", rule(true, "move-to-a-newer-place", "subject"))).unwrap();
        assert!(!rules_run(&rules), "an act this Sioul does not know");
        std::fs::write(&rules, format!("version = 1\n\n{}", rule(true, "move-to-folder", "a-newer-field"))).unwrap();
        assert!(!rules_run(&rules), "a move on a condition this Sioul cannot read");
        std::fs::write(&rules, format!("version = 1\n\n{}", rule(false, "move-to-a-newer-place", "subject"))).unwrap();
        assert!(rules_run(&rules), "off: it asks nothing");
        std::fs::write(&rules, "version = 1\n\n[[rule]]\nid = \"r\"\non = true\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [ { field = \"subject\", test = \"has-words\", value = [\"x\"] } ]\nthen.type = \"a-newer-type\"\nthen.action = \"make\"\n").unwrap();
        assert!(rules_run(&rules), "unknown, but nothing done to the message");
        std::fs::write(&rules, "this is not [ a list of rules").unwrap();
        assert!(!rules_run(&rules), "a list that does not read");
        let _ = std::fs::remove_dir_all(&dir);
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
        let usual = can_sort(runs_here_now(&config), false, false, false);
        assert_eq!(renewal.able.get("home"), Some(&usual));
        assert_eq!(renewal.able.get("work"), Some(&false));
        assert_eq!(renewal.able.get("club"), if usual { None } else { Some(&false) }, "not fetched yet: the claim says");
        assert_eq!(renewal.active, 42);
        assert_eq!(renewal.phone, cfg!(target_os = "android"));
    }
}
