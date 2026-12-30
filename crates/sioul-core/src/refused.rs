// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What did not reach its server, item by item (docs/client.md, "What did
//! not reach its server"; 10 December 2026: one task refused by its server
//! at every sync, said only as a sentence on its list's row, with no way
//! out).
//!
//! - **One log for every synced type**: events, tasks and contacts on a
//!   CalDAV or CardDAV server, notes, papers and letters kept as plain files
//!   on a WebDAV server, in one shape and one list (`Entry`), never one per
//!   type. Each entry names the item (its type, title and file), where it
//!   lives (its account, and its calendar, list, address book or folder),
//!   what Sioul tried (to send it as new, to send a change, to remove it),
//!   the server's answer (its status, and its own words when it gives any),
//!   when it was first seen and last tried, and how many tries.
//! - **Kept on this device** (`<state>/refused.toml`), read and written
//!   whole under its lock (`change`): it survives a restart. It is not
//!   shared: each device sends its own changes, and each one's refusals are
//!   its own.
//! - **A resolved entry leaves by itself**: the item taken by its server
//!   (`Log::went`), or gone from this device (`Log::settle`).
//! - **Retrying costs less without hiding** (`wait_after`): after
//!   `PATIENCE` identical refusals in a row, the item is tried again at a
//!   longer interval, up to once a day; it is never dropped, and its entry
//!   says when it is tried next. A sync that skips it says its refusal all
//!   the same. A busy server (429, 503) is the exception: it paces Sioul
//!   itself (Retry-After), so its refusals are noted without a longer wait.
//! - **Tried again when something changed on this side**: "Refresh
//!   everything" lets every wait go (`Log::try_again`), and so does a newer
//!   Sioul, which may send what the older one could not: an entry keeps the
//!   version that last tried it (`Entry::by`), and a newer one tries it once
//!   more, then waits as usual if it is refused again (`Entry::waits`).
//! - **Kept on this device only** (`Entry::held`): never sent again while
//!   said so; the item stays, its entry with it, marked.
//! - **What it means** (`cause`) and **the ways out that apply** (`ways`),
//!   read from the status and from what was tried, for the card that
//!   offers them.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The log's format. An older Sioul never reads it (it is new in this
/// version); a newer one reads its fields by name, each unknown one skipped.
pub const FORMAT: u32 = 1;

/// The same refusal this many times in a row, and the item is tried at a
/// longer interval (`wait_after`).
pub const PATIENCE: u32 = 3;

/// What Sioul tried with the item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tried {
    /// To send it as a new item.
    #[default]
    Send,
    /// To send a change made here.
    Change,
    /// To remove it there, as it was removed here.
    Remove,
}

/// Where the item lives: a calendar or a list of tasks, an address book,
/// or a folder kept as plain files (notes, papers, letters).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    #[default]
    Calendars,
    Contacts,
    Files,
}

impl Place {
    /// Its word in a key.
    pub fn word(self) -> &'static str {
        match self {
            Place::Calendars => "calendars",
            Place::Contacts => "contacts",
            Place::Files => "files",
        }
    }
}

/// One item that did not reach its server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Its account's id (a folder of plain files: the folder's name, "notes").
    pub account: String,
    pub place: Place,
    /// Its calendar's, list's or address book's folder id; for plain files, the folder's name.
    pub collection: String,
    /// Its file in that folder (for plain files, its path in the folder).
    pub file: String,
    /// Its UID, when it has one: its card finds its line by it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uid: String,
    /// Its type, one word: "event", "task", "contact", "note", "paper", "letter".
    pub what: String,
    pub title: String,
    pub tried: Tried,
    /// The server's status; 0 when no answer came (the network).
    #[serde(default)]
    pub status: u16,
    /// The server's own words, short; "" when it gave none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// The request, as `PUT <address>`: the small print.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub request: String,
    /// When it was first refused, and last tried (Unix seconds).
    pub first: i64,
    pub last: i64,
    /// How many times it was tried and refused.
    pub tries: u32,
    /// How many of those, the last ones, were the same answer.
    #[serde(default)]
    pub same: u32,
    /// Not tried again before this time (Unix seconds); 0, at each sync.
    #[serde(default)]
    pub next: i64,
    /// Kept on this device only: never sent while this holds.
    #[serde(default)]
    pub held: bool,
    /// How many times it was sent as a new item (`Way::AsNew`).
    #[serde(default)]
    pub renewed: u32,
    /// "Keep mine": a change sent again over the server's present version.
    #[serde(default)]
    pub mine: bool,
    /// The version of Sioul that last tried it (`VERSION`); "" before 0.8.0.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

/// This Sioul's version, as an entry keeps it (`Entry::by`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Whether version `a` is newer than `b`, compared number by number (0.10.0
/// comes after 0.9.0); none noted ("") is older than any.
fn newer(a: &str, b: &str) -> bool {
    let numbers = |v: &str| -> [u64; 3] {
        let mut parts = v.split('.').map(|part| part.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0));
        std::array::from_fn(|_| parts.next().unwrap_or(0))
    };
    !a.is_empty() && (b.is_empty() || numbers(a) > numbers(b))
}

impl Entry {
    /// Its key, one per item: its place, account, folder and file.
    pub fn key(&self) -> String {
        key(self.place, &self.account, &self.collection, &self.file)
    }

    /// Whether it may be tried now: not kept here only, its wait over.
    pub fn due(&self, now: i64) -> bool {
        !self.held && !self.waits(now)
    }

    /// Whether its wait still runs: its time not come, and no newer Sioul
    /// here than the one that last tried it. A newer one alone, never merely
    /// another: two versions on one device would try it in turn at every sync.
    pub fn waits(&self, now: i64) -> bool {
        self.waits_for(now, VERSION)
    }

    /// `waits`, for a Sioul of `version`.
    fn waits_for(&self, now: i64, version: &str) -> bool {
        now < self.next && !newer(version, &self.by)
    }

    /// Whether it is a new item, never on its server.
    pub fn new_item(&self) -> bool {
        self.tried == Tried::Send
    }
}

/// An item's key in the log.
pub fn key(place: Place, account: &str, collection: &str, file: &str) -> String {
    format!("{}/{account}/{collection}/{file}", place.word())
}

/// One refusal, as the sync met it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refusal {
    pub account: String,
    pub place: Place,
    pub collection: String,
    pub file: String,
    pub uid: String,
    pub what: String,
    pub title: String,
    pub tried: Tried,
    pub status: u16,
    pub words: String,
    pub request: String,
}

impl Refusal {
    fn key(&self) -> String {
        key(self.place, &self.account, &self.collection, &self.file)
    }
}

/// The wait before the next try after `same` identical refusals in a row
/// (seconds): none until `PATIENCE`, then an hour, four, twelve, and a day
/// at most. A server error that lasts is met every sync otherwise (every
/// quarter of an hour, for weeks: the case of 10 December 2026).
pub fn wait_after(same: u32) -> i64 {
    match same.saturating_sub(PATIENCE - 1) {
        0 => 0,
        1 => 3600,
        2 => 4 * 3600,
        3 => 12 * 3600,
        _ => 24 * 3600,
    }
}

/// The log of this device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    #[serde(default)]
    pub format: u32,
    #[serde(default, rename = "entry")]
    pub entries: Vec<Entry>,
}

impl Log {
    /// Where it is kept: `<state>/refused.toml`.
    pub fn path(state: &Path) -> PathBuf {
        state.join("refused.toml")
    }

    /// As kept; none, or unreadable, an empty log (it is rebuilt by the next syncs).
    pub fn load(path: &Path) -> Log {
        crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let text = toml::to_string(&Log { format: FORMAT, entries: self.entries.clone() }).map_err(|e| e.to_string())?;
        crate::filelock::replace(path, text.as_bytes()).map_err(fail)
    }

    /// The entry of an item, by its key.
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key() == key)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.key() == key)
    }

    /// A refusal noted: a new entry, or the item's own counted once more.
    /// The same status and words as the last time count towards the longer
    /// wait (`wait_after`); another answer starts the count again.
    pub fn refused(&mut self, refusal: Refusal, now: i64) -> &Entry {
        let key = refusal.key();
        let at = match self.entries.iter().position(|e| e.key() == key) {
            Some(at) => at,
            None => {
                self.entries.push(Entry { first: now, ..Entry::default() });
                self.entries.len() - 1
            }
        };
        let entry = &mut self.entries[at];
        let same = entry.tries > 0 && entry.status == refusal.status && entry.words == refusal.words && entry.tried == refusal.tried;
        entry.same = if same { entry.same + 1 } else { 1 };
        entry.tries += 1;
        entry.last = now;
        // A busy server (429, 503) sets its own pace through the sync's wait
        // (Retry-After): its refusals are noted, never lengthened here, so the
        // item goes as soon as the server takes work again.
        entry.next = if matches!(refusal.status, 429 | 503) { now } else { now + wait_after(entry.same) };
        entry.by = VERSION.to_string();
        // "Keep mine" goes once: refused again, it is asked again.
        entry.mine = false;
        let Refusal { account, place, collection, file, uid, what, title, tried, status, words, request } = refusal;
        (entry.account, entry.place, entry.collection, entry.file) = (account, place, collection, file);
        if !uid.is_empty() {
            entry.uid = uid;
        }
        if !title.is_empty() {
            entry.title = title;
        }
        (entry.what, entry.tried, entry.status, entry.words, entry.request) = (what, tried, status, words, request);
        &self.entries[at]
    }

    /// Every wait let go, so that each item is tried at the next sync ("Refresh
    /// everything"), of every type and account; those kept on this device only
    /// stay so. How many waited.
    pub fn try_again(&mut self) -> usize {
        let waiting = self.entries.iter_mut().filter(|e| !e.held && (e.next, e.same) != (0, 0));
        waiting.map(|e| (e.next, e.same) = (0, 0)).count()
    }

    /// An item taken by its server: its entry goes. Whether there was one.
    pub fn went(&mut self, key: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.key() != key);
        self.entries.len() != before
    }

    /// The entries of one folder kept only while `pending` says the item is
    /// still waiting (its file here, not yet agreed with its server): a
    /// resolved one leaves by itself. Whether any went.
    pub fn settle(&mut self, place: Place, account: &str, collection: &str, pending: impl Fn(&Entry) -> bool) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.place != place || e.account != account || e.collection != collection || pending(e));
        self.entries.len() != before
    }

    /// The entries of an account, or of one of its folders, or all ("").
    /// `filter`: `""`, `"<account>"`, or `"<account>/<folder>"`.
    pub fn of(&self, filter: &str) -> Vec<&Entry> {
        let (account, collection) = filter.split_once('/').map_or((filter, None), |(a, c)| (a, Some(c)));
        self.entries.iter().filter(|e| account.is_empty() || (e.account == account && collection.is_none_or(|c| e.collection == c))).collect()
    }
}

/// The log changed under its lock, read and written whole; written only
/// when it changed. A lock refused: nothing changes, said.
pub fn change<T>(path: &Path, f: impl FnOnce(&mut Log) -> T) -> Result<T, String> {
    if let Some(parent) = path.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    crate::filelock::with_lock(path, || -> Result<T, String> {
        let mut log = Log::load(path);
        let before = log.clone();
        let out = f(&mut log);
        if log != before {
            log.save(path)?;
        }
        Ok(out)
    })
}

/// What an answer most likely means, read from its status and from what
/// was tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// 403: the calendar, list, book or folder is read only for this account.
    ReadOnly,
    /// 409 or 412: the server holds another version of it.
    OtherVersion,
    /// 409 at a new item: its server already holds an item of that UID, a
    /// live one or, as Nextcloud may, one in its trash bin. Since a task made
    /// an appointment keeps its UID (shared ties A1), a round trip across two
    /// collections meets it (review 25 R25-6): « Envoyer comme nouvel élément »
    /// gives it a fresh UID, what named the old one following (`uidrename`).
    UidHeld,
    /// 413: the item is too large for its server.
    TooLarge,
    /// 507, or a quota said in the server's words: the account is full.
    Full,
    /// 404: its calendar, list, book or folder is gone from its server.
    Gone,
    /// A server error at a new item: the server may still hold its address
    /// or its UID (Nextcloud keeps a deleted item in its trash bin for 30 days).
    ServerErrorNew,
    /// A server error (5xx).
    ServerError,
    /// 429 or 503: its server is busy and asked Sioul to wait; every request
    /// to it waits until the time it gave (`sioul_sync::hostclock`).
    Busy,
    /// No answer: the network.
    Network,
    /// Any other refusal: what the item holds (the server's words say why).
    Refused,
}

impl Cause {
    /// Its word: its sentence is `refused-cause-<word>`.
    pub fn word(self) -> &'static str {
        match self {
            Cause::ReadOnly => "read-only",
            Cause::OtherVersion => "other-version",
            Cause::UidHeld => "uid-held",
            Cause::TooLarge => "too-large",
            Cause::Full => "full",
            Cause::Gone => "gone",
            Cause::ServerErrorNew => "server-error-new",
            Cause::ServerError => "server-error",
            Cause::Busy => "busy",
            Cause::Network => "network",
            Cause::Refused => "refused",
        }
    }
}

/// The cause of an entry's refusal.
pub fn cause(entry: &Entry) -> Cause {
    let quota = {
        let words = entry.words.to_lowercase();
        words.contains("quota") || words.contains("insufficient storage") || words.contains("not enough space")
    };
    match entry.status {
        0 => Cause::Network,
        507 => Cause::Full,
        _ if quota => Cause::Full,
        403 => Cause::ReadOnly,
        409 if entry.new_item() => Cause::UidHeld,
        409 | 412 => Cause::OtherVersion,
        413 => Cause::TooLarge,
        404 | 410 => Cause::Gone,
        429 | 503 => Cause::Busy,
        500..=599 if entry.new_item() => Cause::ServerErrorNew,
        500..=599 => Cause::ServerError,
        _ => Cause::Refused,
    }
}

/// A way out the card offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Try again now: its wait, and "kept here only", let go.
    Retry,
    /// Send it as a new item: a fresh address, and a fresh UID when its
    /// server may still hold the old one (`renews_uid`).
    AsNew,
    /// Move it to another calendar or list (the usual chooser).
    Move,
    /// Keep it on this device only: never sent while said so.
    KeepHere,
    /// Take the server's version: this device's is set aside, never lost.
    TakeTheirs,
    /// Keep mine and send it again, over the server's present version.
    KeepMine,
    /// Open the item.
    Open,
    /// Remove it here: this device only, nothing asked of the server.
    RemoveHere,
}

impl Way {
    /// Its word, as the window asks for it.
    pub fn word(self) -> &'static str {
        match self {
            Way::Retry => "retry",
            Way::AsNew => "as-new",
            Way::Move => "move",
            Way::KeepHere => "keep-here",
            Way::TakeTheirs => "take-theirs",
            Way::KeepMine => "keep-mine",
            Way::Open => "open",
            Way::RemoveHere => "remove-here",
        }
    }

    pub fn of(word: &str) -> Option<Way> {
        [Way::Retry, Way::AsNew, Way::Move, Way::KeepHere, Way::TakeTheirs, Way::KeepMine, Way::Open, Way::RemoveHere].into_iter().find(|w| w.word() == word)
    }
}

/// The ways out that apply to an entry, the likeliest first, "Open" and
/// "Remove it here" last. "Keep it on this device only" is not offered
/// again to an item kept so ("Try again now" sends it again). "Remove it
/// here" only for a new item, which its server never had: removing an item
/// it holds would be sent as a deletion. Moving, for events and tasks alone.
/// Plain files: try again, keep here only, open (their own conflicts are
/// kept both, the sharing's way).
pub fn ways(entry: &Entry) -> Vec<Way> {
    let mut ways = vec![Way::Retry];
    let dav = entry.place != Place::Files;
    let calendar = entry.place == Place::Calendars;
    let new = entry.new_item();
    match cause(entry) {
        Cause::OtherVersion if dav && !new => ways.extend([Way::TakeTheirs, Way::KeepMine]),
        Cause::OtherVersion if dav => ways.push(Way::AsNew),
        Cause::ReadOnly if dav && !new => ways.push(Way::TakeTheirs),
        Cause::ServerErrorNew | Cause::UidHeld | Cause::Refused if dav && new => ways.push(Way::AsNew),
        _ => {}
    }
    if calendar && matches!(cause(entry), Cause::ReadOnly | Cause::Gone | Cause::Full | Cause::TooLarge | Cause::ServerErrorNew | Cause::UidHeld | Cause::ServerError | Cause::Refused) && entry.tried != Tried::Remove {
        ways.push(Way::Move);
    }
    if !entry.held && entry.tried != Tried::Remove {
        ways.push(Way::KeepHere);
    }
    if entry.tried != Tried::Remove {
        ways.push(Way::Open);
    }
    if dav && new {
        ways.push(Way::RemoveHere);
    }
    ways
}

/// Whether "Send it as a new item" gives a fresh UID too: at a server error
/// on a new item (its server may still hold its UID, a deleted copy in its
/// trash bin), or once a fresh address alone was refused the same way.
pub fn renews_uid(entry: &Entry) -> bool {
    matches!(cause(entry), Cause::ServerErrorNew | Cause::UidHeld) || entry.renewed > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-refused-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Log::path(&dir)
    }

    fn task(status: u16) -> Refusal {
        Refusal {
            account: "cloud".into(),
            place: Place::Calendars,
            collection: "plan".into(),
            file: "a.ics".into(),
            uid: "uid-a".into(),
            what: "task".into(),
            title: "Laundry".into(),
            tried: Tried::Send,
            status,
            words: String::new(),
            request: "PUT https://cloud.example.org/cal/plan/a.ics".into(),
        }
    }

    /// The log keeps an entry on disk, counts each try, waits longer after
    /// identical refusals (never dropping the item), starts the count again
    /// on another answer, and lets the entry go once its item is taken.
    #[test]
    fn the_log_keeps_updates_and_clears_its_entries() {
        let path = scratch("keeps");
        for at in [100, 200] {
            change(&path, |log| {
                log.refused(task(500), at);
            })
            .unwrap();
        }
        let log = Log::load(&path);
        let [entry] = log.entries.as_slice() else { panic!("{log:?}") };
        assert_eq!((entry.first, entry.last, entry.tries, entry.same, entry.next), (100, 200, 2, 2, 200), "{entry:?}");
        assert_eq!(entry.key(), "calendars/cloud/plan/a.ics");
        assert!(entry.due(200));
        // A third identical refusal: tried again in an hour, said, never dropped.
        change(&path, |log| {
            log.refused(task(500), 300);
        })
        .unwrap();
        let entry = Log::load(&path).entries[0].clone();
        assert_eq!((entry.tries, entry.same, entry.next), (3, 3, 300 + 3600));
        assert!(!entry.due(301) && entry.due(300 + 3600));
        for at in [400, 500, 600, 700] {
            change(&path, |log| {
                log.refused(task(500), at);
            })
            .unwrap();
        }
        let entry = Log::load(&path).entries[0].clone();
        assert_eq!((entry.tries, entry.next - entry.last), (7, 24 * 3600), "a day at most");
        // Another answer: counted from one again, tried at the next sync.
        change(&path, |log| {
            log.refused(task(507), 800);
        })
        .unwrap();
        let entry = Log::load(&path).entries[0].clone();
        assert_eq!((entry.tries, entry.same, entry.next, entry.status), (8, 1, 800, 507));
        // Kept here only: not due, whatever the time.
        change(&path, |log| log.get_mut(&entry.key()).unwrap().held = true).unwrap();
        assert!(!Log::load(&path).entries[0].due(i64::MAX));
        // Taken by its server: gone from the log.
        assert!(change(&path, |log| log.went("calendars/cloud/plan/a.ics")).unwrap());
        assert!(Log::load(&path).entries.is_empty());
    }

    /// A newer Sioul tries a waiting item once more: not the same version, nor
    /// an older one; versions compared as numbers; an entry of before the
    /// version was kept counts as older. Refused again, it waits as usual;
    /// kept here only, it is never tried.
    #[test]
    fn a_newer_sioul_tries_a_waiting_item_once() {
        let waiting = |by: &str| Entry { same: 3, next: 4000, by: by.into(), ..Entry::default() };
        for (version, by, waits) in [("0.8.0", "0.7.1", false), ("0.8.0", "0.8.0", true), ("0.8.0", "0.9.0", true), ("0.10.0", "0.9.0", false), ("0.9.0", "0.10.0", true), ("0.8.0", "", false)] {
            assert_eq!(waiting(by).waits_for(300, version), waits, "{version} after {by:?}");
            assert!(!waiting(by).waits_for(4000, version), "its time come");
        }
        assert!(!Entry { held: true, ..waiting("") }.due(300), "kept here only");
        // Refused three times by an older Sioul, whose file names no version.
        let mut log = Log::default();
        for at in [100, 200, 300] {
            log.refused(task(500), at);
        }
        log.entries[0].by.clear();
        let text = toml::to_string(&log).unwrap();
        assert!(!text.contains("by ="), "{text}");
        let mut log: Log = toml::from_str(&text).unwrap();
        assert!(log.entries[0].due(301), "this Sioul tries it");
        let entry = log.refused(task(500), 301);
        assert_eq!((entry.by.as_str(), entry.next), (VERSION, 301 + 4 * 3600));
        assert!(!entry.due(302), "once: refused again, it waits");
    }

    /// "Refresh everything": every wait let go, of each type and account; an
    /// item kept on this device only stays so.
    #[test]
    fn refreshing_lets_every_wait_go_but_not_what_is_kept_here() {
        let mut log = Log::default();
        let all = [task(500), Refusal { account: "other".into(), place: Place::Contacts, ..task(403) }, Refusal { account: "notes".into(), place: Place::Files, ..task(409) }, Refusal { file: "held.ics".into(), ..task(500) }];
        for refusal in all {
            for at in [100, 200, 300] {
                log.refused(refusal.clone(), at);
            }
        }
        log.entries[3].held = true;
        let held = log.entries[3].clone();
        assert_eq!(log.try_again(), 3);
        assert!(log.entries[..3].iter().all(|e| e.due(301) && e.tries == 3), "{log:?}");
        assert_eq!(log.entries[3], held);
        assert_eq!(log.try_again(), 0, "nothing waits any more");
    }

    /// A resolved entry leaves by itself: its file gone from this device;
    /// another folder's entries are left as they are.
    #[test]
    fn an_entry_whose_item_is_gone_leaves_by_itself() {
        let path = scratch("settles");
        change(&path, |log| {
            log.refused(task(500), 1);
            log.refused(Refusal { collection: "home".into(), ..task(500) }, 1);
        })
        .unwrap();
        change(&path, |log| log.settle(Place::Calendars, "cloud", "plan", |_| false)).unwrap();
        let log = Log::load(&path);
        assert_eq!(log.entries.iter().map(|e| e.collection.as_str()).collect::<Vec<_>>(), ["home"]);
        assert_eq!(log.of("cloud").len(), 1);
        assert_eq!(log.of("cloud/plan").len(), 0);
        assert_eq!(log.of("other").len(), 0);
        assert_eq!(log.of("").len(), 1);
    }

    /// Two writers at once (two accounts' syncs, a sync and the window's
    /// card): each change goes under the log's lock, read, changed and
    /// written whole, so that neither loses the other's entries.
    #[test]
    fn two_writers_at_once_lose_nothing() {
        let path = scratch("two-writers");
        std::thread::scope(|scope| {
            for account in ["one", "two"] {
                let path = &path;
                scope.spawn(move || {
                    for n in 0..25 {
                        change(path, |log| {
                            log.refused(Refusal { account: account.into(), file: format!("{n}.ics"), ..task(500) }, n);
                        })
                        .unwrap();
                    }
                });
            }
        });
        let log = Log::load(&path);
        assert_eq!((log.of("one").len(), log.of("two").len()), (25, 25));
    }

    /// Each status maps to its cause and its ways out.
    #[test]
    fn each_status_maps_to_its_cause_and_its_ways_out() {
        let entry = |status: u16, tried: Tried| Entry { place: Place::Calendars, tried, status, ..Entry::default() };
        use Way::*;
        let cases: &[(u16, Tried, Cause, &[Way])] = &[
            (403, Tried::Change, Cause::ReadOnly, &[Retry, TakeTheirs, Move, KeepHere, Open]),
            (403, Tried::Send, Cause::ReadOnly, &[Retry, Move, KeepHere, Open, RemoveHere]),
            (409, Tried::Change, Cause::OtherVersion, &[Retry, TakeTheirs, KeepMine, KeepHere, Open]),
            (412, Tried::Send, Cause::OtherVersion, &[Retry, AsNew, KeepHere, Open, RemoveHere]),
            // A new item whose UID its server holds already (review 25 R25-6): a fresh UID offered.
            (409, Tried::Send, Cause::UidHeld, &[Retry, AsNew, Move, KeepHere, Open, RemoveHere]),
            (413, Tried::Send, Cause::TooLarge, &[Retry, Move, KeepHere, Open, RemoveHere]),
            (507, Tried::Change, Cause::Full, &[Retry, Move, KeepHere, Open]),
            (500, Tried::Send, Cause::ServerErrorNew, &[Retry, AsNew, Move, KeepHere, Open, RemoveHere]),
            (502, Tried::Change, Cause::ServerError, &[Retry, Move, KeepHere, Open]),
            (0, Tried::Change, Cause::Network, &[Retry, KeepHere, Open]),
            (503, Tried::Send, Cause::Busy, &[Retry, KeepHere, Open, RemoveHere]),
            (429, Tried::Change, Cause::Busy, &[Retry, KeepHere, Open]),
            (404, Tried::Change, Cause::Gone, &[Retry, Move, KeepHere, Open]),
            (422, Tried::Send, Cause::Refused, &[Retry, AsNew, Move, KeepHere, Open, RemoveHere]),
            (403, Tried::Remove, Cause::ReadOnly, &[Retry, TakeTheirs]),
        ];
        for (status, tried, want, ways_out) in cases {
            let entry = entry(*status, *tried);
            assert_eq!(cause(&entry), *want, "{status} {tried:?}");
            assert_eq!(ways(&entry), ways_out.to_vec(), "{status} {tried:?}");
        }
        // A quota said in the server's words is a full account, whatever the status.
        assert_eq!(cause(&Entry { status: 403, words: "Quota exceeded".into(), ..Entry::default() }), Cause::Full);
        // Kept here only: not offered again. A contact moves nowhere; a plain file has its few ways.
        assert!(!ways(&Entry { held: true, ..entry(500, Tried::Send) }).contains(&KeepHere));
        assert!(!ways(&Entry { place: Place::Contacts, ..entry(500, Tried::Send) }).contains(&Move));
        assert_eq!(ways(&Entry { place: Place::Files, ..entry(500, Tried::Send) }), [Retry, KeepHere, Open]);
        // A fresh UID at a server error on a new item, or once a fresh address alone did not do.
        assert!(renews_uid(&entry(500, Tried::Send)));
        assert!(renews_uid(&entry(409, Tried::Send)), "a UID its server holds: a fresh one");
        assert!(!renews_uid(&entry(422, Tried::Send)));
        assert!(renews_uid(&Entry { renewed: 1, ..entry(422, Tried::Send) }));
        for way in [Retry, AsNew, Move, KeepHere, TakeTheirs, KeepMine, Open, RemoveHere] {
            assert_eq!(Way::of(way.word()), Some(way));
        }
    }
}
