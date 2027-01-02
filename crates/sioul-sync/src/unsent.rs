// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The ways out of what did not reach its server (`sioul_core::refused`)
//! that change this device's copies, its sync states or the log, each under
//! its account's sync lock, so that no sync meets one half done. None asks
//! anything of a server, and none deletes anything there: what they change
//! goes at the next sync, which the window asks for at once.
//!
//! - `retry`: its wait let go, and "kept here only" with it.
//! - `retry_all`: every item's wait let go ("Refresh everything"), those kept
//!   here only left so.
//! - `keep_here`: never sent while said so; said again, sent again.
//! - `keep_mine`: its change sent over the server's present version at the
//!   next sync (`dav::send_known`, its ETag read first).
//! - `take_theirs`: its sync state forgets what its server last agreed, so
//!   the next sync brings the server's version; this device's is set aside
//!   then as any item changed on both sides (`dav::store`), never lost.
//! - `renew`: a new item given a fresh file name, so a fresh address on its
//!   server, and a fresh UID when its server may still hold the old one
//!   (`refused::renews_uid`); `unrenew` puts it back while it has not
//!   reached its server.
//! - `remove_here`: a new item, which its server never had, taken out of
//!   this device; `put_back` undoes it.

use sioul_core::config::state_dir;
use sioul_core::refused::{self, Entry, Log, Place, Tried};
use sioul_core::vdir::{self, Kind, State};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a way out waits for a sync of its account under way.
const WAIT: Duration = Duration::from_secs(5);

/// Why a way out was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Its line left the log meanwhile (taken by its server, or gone).
    Gone,
    /// A sync of its account is under way: tried again in a moment.
    Busy,
    /// This way does not apply to it (`refused::ways`).
    NotHere,
    /// It reached its server meanwhile: undoing would remove it there.
    Late,
    /// What went wrong on this device.
    Disk(String),
    /// Undone, but this many files that named its old UID were changed since
    /// and keep the fresh one (shared ties A2's Undo; review 25 R25-8).
    RenamedLeft(usize),
}

impl From<String> for Refused {
    fn from(e: String) -> Self {
        Refused::Disk(e)
    }
}

/// The log of this device.
pub fn log_path() -> PathBuf {
    Log::path(&state_dir())
}

fn kind_of(place: Place) -> Option<Kind> {
    match place {
        Place::Calendars => Some(Kind::Calendars),
        Place::Contacts => Some(Kind::Contacts),
        Place::Files => None,
    }
}

/// The item's file on this device; none for plain files (their folder is the caller's).
pub fn file_of(entry: &Entry) -> Option<PathBuf> {
    kind_of(entry.place).map(|kind| kind.root().join(&entry.account).join(&entry.collection).join(&entry.file))
}

/// An account's sync lock held (`hold_sync`): no sync of its calendars and
/// lists runs while it is kept; let go when it goes.
pub struct SyncHeld(#[allow(dead_code)] crate::files::File);

/// `account`'s sync lock, taken within `wait`; none while its sync runs (a
/// list being pulled, its sync record not written yet: review 30 R30-5).
pub fn hold_sync(account: &str, wait: Duration) -> Option<SyncHeld> {
    let lock = state_dir().join("dav").join(format!("{account}.lock"));
    crate::fetch::lock_within(&lock, wait).map(SyncHeld)
}

/// `f` under the account's sync lock (a calendar's or an address book's),
/// or at once for plain files (their step reads the log once, at its start).
fn locked<T>(entry: &Entry, f: impl FnOnce() -> Result<T, Refused>) -> Result<T, Refused> {
    if kind_of(entry.place).is_none() {
        return f();
    }
    let lock = state_dir().join("dav").join(format!("{}.lock", entry.account));
    let Some(_held) = crate::fetch::lock_within(&lock, WAIT) else { return Err(Refused::Busy) };
    f()
}

/// The entry of `key` changed in the log, under its account's lock; what it was before.
fn change_entry(key: &str, f: impl FnOnce(&mut Entry)) -> Result<Entry, Refused> {
    let entry = Log::load(&log_path()).get(key).cloned().ok_or(Refused::Gone)?;
    locked(&entry, || {
        refused::change(&log_path(), |log| {
            let Some(entry) = log.get_mut(key) else { return Err(Refused::Gone) };
            let before = entry.clone();
            f(entry);
            Ok(before)
        })?
    })
}

/// Tried again at the next sync: its wait let go, and "kept here only".
pub fn retry(key: &str) -> Result<Entry, Refused> {
    change_entry(key, |e| {
        e.next = 0;
        e.same = 0;
        e.held = false;
    })
}

/// Every item that waits tried at the next sync, whatever its type and account
/// ("Refresh everything"); those kept on this device only stay so. How many.
/// Under the log's own lock alone, never an account's: a sync under way reads
/// the log at each collection and writes only what it met, so it is never met
/// half done, and none is passed over because it is busy.
pub fn retry_all() -> Result<usize, Refused> {
    Ok(refused::change(&log_path(), Log::try_again)?)
}

/// Kept on this device only (`on`), or sent again.
pub fn keep_here(key: &str, on: bool) -> Result<Entry, Refused> {
    change_entry(key, |e| {
        e.held = on;
        if !on {
            e.next = 0;
        }
    })
}

/// "Keep mine": its change sent over the server's present version at the next sync.
pub fn keep_mine(key: &str) -> Result<Entry, Refused> {
    let entry = Log::load(&log_path()).get(key).cloned().ok_or(Refused::Gone)?;
    if !refused::ways(&entry).contains(&refused::Way::KeepMine) {
        return Err(Refused::NotHere);
    }
    change_entry(key, |e| {
        e.mine = true;
        e.next = 0;
        e.held = false;
    })
}

/// "Take the server's version": its sync state forgets what its server last
/// agreed (its ETag and hash) and the calendar's marks, so the next sync
/// brings the server's version whole; this device's is set aside then.
pub fn take_theirs(key: &str) -> Result<Entry, Refused> {
    let entry = Log::load(&log_path()).get(key).cloned().ok_or(Refused::Gone)?;
    let Some(kind) = kind_of(entry.place) else { return Err(Refused::NotHere) };
    if !refused::ways(&entry).contains(&refused::Way::TakeTheirs) {
        return Err(Refused::NotHere);
    }
    locked(&entry, || {
        let path = vdir::state_path(&entry.account, kind, &entry.collection);
        let mut state = State::load(&path);
        let Some(item) = state.items.iter_mut().find(|i| i.file == entry.file) else { return Err(Refused::Gone) };
        item.etag.clear();
        item.hash.clear();
        (item.size, item.mtime) = (0, 0);
        // Listed whole at the next sync, even a calendar its server says unchanged.
        state.ctag = None;
        state.save(&path)?;
        refused::change(&log_path(), |log| {
            if let Some(e) = log.get_mut(key) {
                (e.next, e.held) = (0, false);
            }
        })?;
        Ok(entry.clone())
    })
}

/// A new item sent as new again: what `renew` did, to say it and undo it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renewed {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Its UID before, when a fresh one was given; "" when it kept its own.
    pub uid_was: String,
    pub text_was: String,
    /// What named the old UID on this device, rewritten to name the new one
    /// (shared ties A2, `uidrename`): each file as it was and as written, for Undo.
    pub renamed: Vec<sioul_core::agentwrites::FileChange>,
}

/// "Send it as a new item": a new item (never on its server) given a fresh
/// file name, so a fresh address there, and a fresh UID when its server may
/// still hold the old one (`refused::renews_uid`); its line follows it,
/// tried at the next sync, counted as sent as new once more.
pub fn renew(key: &str) -> Result<Renewed, Refused> {
    let entry = Log::load(&log_path()).get(key).cloned().ok_or(Refused::Gone)?;
    let (Some(kind), Some(from)) = (kind_of(entry.place), file_of(&entry)) else { return Err(Refused::NotHere) };
    if entry.tried != Tried::Send {
        return Err(Refused::NotHere);
    }
    locked(&entry, || {
        let state = State::load(&vdir::state_path(&entry.account, kind, &entry.collection));
        if state.items.iter().any(|i| i.file == entry.file) {
            return Err(Refused::Late);
        }
        let text = crate::files::read_to_string(&from).map_err(|e| Refused::Disk(format!("{}: {e}", from.display())))?;
        let fresh = refused::renews_uid(&entry);
        let new_uid = vdir::new_name();
        let written = if fresh { with_uid(&text, &new_uid) } else { text.clone() };
        let file = format!("{}.{}", vdir::new_name(), kind.extension());
        let to = from.with_file_name(&file);
        vdir::write_item(&to, &written)?;
        vdir::remove_item(&from)?;
        refused::change(&log_path(), |log| {
            log.went(key);
            log.entries.push(Entry { file: file.clone(), uid: if fresh { new_uid.clone() } else { entry.uid.clone() }, renewed: entry.renewed + 1, next: 0, same: 0, held: false, mine: false, ..entry.clone() });
        })?;
        // A fresh UID: what named the old one here names the new one, in the same change (A2).
        let renamed = if fresh { sioul_core::uidrename::rename(&sioul_core::uidrename::Places::here(), &entry.uid, &new_uid) } else { Vec::new() };
        if fresh {
            follow_clients(&entry.uid, &new_uid);
        }
        Ok(Renewed { from: from.clone(), to, uid_was: if fresh { entry.uid.clone() } else { String::new() }, text_was: text, renamed })
    })
}

/// `renew` undone while the new file has not reached its server: the item
/// back under its own name and UID, its line with it.
pub fn unrenew(renewed: &Renewed) -> Result<(), Refused> {
    let (Some(account), Some(collection), Some(file)) = (component(&renewed.to, 2), component(&renewed.to, 1), component(&renewed.to, 0)) else { return Err(Refused::Gone) };
    let kind = if renewed.to.starts_with(Kind::Contacts.root()) { Kind::Contacts } else { Kind::Calendars };
    let place = if kind == Kind::Contacts { Place::Contacts } else { Place::Calendars };
    let key = refused::key(place, &account, &collection, &file);
    let probe = Entry { account: account.clone(), place, ..Entry::default() };
    locked(&probe, || {
        let state = State::load(&vdir::state_path(&account, kind, &collection));
        if state.items.iter().any(|i| i.file == file) {
            return Err(Refused::Late);
        }
        vdir::write_item(&renewed.from, &renewed.text_was)?;
        vdir::remove_item(&renewed.to)?;
        // What named it names the old UID again, each file while it is as the rename left it (A2);
        // one changed since keeps the fresh UID, and the Undo says so (review 25 R25-8).
        // Each through its own writer: a record under its lock, the health state through its own (review 26 R26-2).
        let left = renewed.renamed.iter().filter(|f| !sioul_core::uidrename::put_back(f)).count();
        if !renewed.uid_was.is_empty()
            && let Some(entry) = Log::load(&log_path()).get(&key)
        {
            follow_clients(&entry.uid, &renewed.uid_was);
        }
        let old = component(&renewed.from, 0).unwrap_or_default();
        refused::change(&log_path(), |log| {
            if let Some(e) = log.get_mut(&key) {
                e.file = old.clone();
                e.renewed = e.renewed.saturating_sub(1);
                if !renewed.uid_was.is_empty() {
                    e.uid = renewed.uid_was.clone();
                }
            }
        })?;
        if left > 0 { Err(Refused::RenamedLeft(left)) } else { Ok(()) }
    })
}

/// The clients' own ties to an item (`clients::linked`) following it to its new UID.
fn follow_clients(old: &str, new: &str) {
    let Ok(door) = sioul_core::clients::door::opened() else { return };
    let moved = [sioul_core::links::task_uri, sioul_core::links::event_uri].map(|uri| (uri(old), uri(new)));
    if let Err(e) = sioul_core::clients::linked::follow(door.as_ref(), &moved) {
        eprintln!("sioul: clients: the ties to an item sent again keep its old name: {e}");
    }
}

/// A path's component `back` steps from its end (0: its file name).
fn component(path: &Path, back: usize) -> Option<String> {
    path.iter().rev().nth(back).map(|c| c.to_string_lossy().into_owned())
}

/// `text` with its first UID line (and its folded rest) replaced by `uid`.
fn with_uid(text: &str, uid: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let (mut done, mut skipping) = (false, false);
    for line in text.split(newline) {
        if skipping && (line.starts_with(' ') || line.starts_with('\t')) {
            continue;
        }
        skipping = false;
        let name = line.split([':', ';']).next().unwrap_or_default();
        if !done && name.eq_ignore_ascii_case("UID") {
            out.push(format!("UID:{uid}"));
            (done, skipping) = (true, true);
            continue;
        }
        out.push(line.to_string());
    }
    out.join(newline)
}

/// "Remove it here": a new item, which its server never had, taken out of
/// this device only; its text returned, for `put_back`.
pub fn remove_here(key: &str) -> Result<(PathBuf, String), Refused> {
    let entry = Log::load(&log_path()).get(key).cloned().ok_or(Refused::Gone)?;
    let (Some(kind), Some(path)) = (kind_of(entry.place), file_of(&entry)) else { return Err(Refused::NotHere) };
    if entry.tried != Tried::Send {
        return Err(Refused::NotHere);
    }
    locked(&entry, || {
        // Its server has it by now: removing it here would be sent as its deletion.
        let state = State::load(&vdir::state_path(&entry.account, kind, &entry.collection));
        if state.items.iter().any(|i| i.file == entry.file) {
            return Err(Refused::Late);
        }
        let text = crate::files::read_to_string(&path).map_err(|e| Refused::Disk(format!("{}: {e}", path.display())))?;
        vdir::remove_item(&path)?;
        refused::change(&log_path(), |log| {
            log.went(key);
        })?;
        Ok((path.clone(), text))
    })
}

/// `remove_here` undone: the item back, as it was; its line comes back at the next refusal.
pub fn put_back(path: &Path, text: &str) -> Result<(), Refused> {
    if crate::files::metadata(path).is_ok() {
        return Ok(());
    }
    Ok(vdir::write_item(path, text)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_uid_replaces_the_first_one_and_its_folded_rest() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:old-one-that-is\r\n long\r\nSUMMARY:Laundry\r\nRELATED-TO;UID=x:old\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let out = with_uid(text, "fresh");
        assert_eq!(out, "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:fresh\r\nSUMMARY:Laundry\r\nRELATED-TO;UID=x:old\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        assert_eq!(with_uid("BEGIN:VCARD\nUID:a\nFN:B\nEND:VCARD\n", "c"), "BEGIN:VCARD\nUID:c\nFN:B\nEND:VCARD\n");
    }
}
