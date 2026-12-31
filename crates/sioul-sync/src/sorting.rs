// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One device sorts each mail account's new mail on the server, a phone
//! first (docs/client.md, "Filters"; docs/android.md, "In the background"):
//! your own spam filter's moves into the Junk folder, and your mail filters
//! and the rules that act on the server (`filters`), on what a fetch brings.
//!
//! A phone's background steps fetch every quarter of an hour, all day, and
//! every hour at night, whatever reaches you; while one does, your computers
//! fetch and show mail as before but leave its sorting to it. Who sorts is a
//! lease (`lease`, the part `sorting`): each device that sorts claims it,
//! saying whether it is a phone's background service (`Claim::phone`) and
//! which accounts it can sort (`Claim::accounts`: those whose last fetch
//! there went through and whose every act it can do). For each account,
//! among the live claims that list it, the computer you are using keeps it
//! (touched within `lease::IN_USE`), else a phone (the one claiming longest
//! without a break), else the computer used most recently
//! (`lease::Rule::PhoneFirst`). On one device, one process at a time sorts
//! an account (`hold`). Nobody lists an account: whoever fetches it
//! sorts it, as before this lease. A phone's claim lives an hour and a half
//! after its last renewal and is written at every step of the night
//! (`lease::PHONE_ALIVE`, `PHONE_RENEWED_EVERY`: its steps come every
//! quarter of an hour, Android may stretch them past half an hour, a sync app
//! may bring the claim 25 minutes late), a computer's half an hour
//! (`lease::ALIVE`): a phone that stops (off, out of battery, its service
//! stopped by Android) leaves the sorting to a computer within that hour and
//! a half and the sync's delay; one whose fetch fails lists that account no
//! more at its next step; one whose background steps are turned off says so
//! at once (`close`).
//!
//! **How far each account is sorted** (the review of phone-sorts, S1 and
//! S2): each device keeps, per account, the inbox's UIDVALIDITY and the
//! highest UID sorted (`Marks`, in its state folder), raised only once the
//! sorting returned, and says it in its claim (`Claim::sorted`). The device
//! that sorts sorts, at each fetch, the unread messages of the inbox above
//! the highest mark any device says for that inbox (`decide`): what a fetch
//! brought, what a round stopped before sorting (the process killed between
//! the fetch and the sort), and, taking the sorting over, what came since
//! the previous sorter's mark, never what it sorted already. A device that
//! does not sort raises its own mark to the sorter's.
//!
//! The lease makes one device sort in the usual run; what keeps a message to
//! one act always is the server's own mark (`rules::FILTERED`,
//! `$SioulFiltered`, set with CONDSTORE before a filter acts; `$SioulReplied`
//! before an automatic reply): for the length of a hand-over, while a claim
//! has not reached the other device yet, both may sort, and the mark gives
//! each message to one of them. The spam filter's move has no such mark: a
//! hand-over may judge a message on two devices.

use crate::lease::{self, Claim, Renewal, Rule};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The leases' part of the sorting: `leases/sorting/<device>.lease`.
pub const PART: &str = "sorting";

/// How far back the unread messages above the mark are sorted (seconds):
/// two days. What a fetch brought is sorted whatever its age, as before.
pub const BACKLOG: i64 = 2 * 86_400;

/// The claim that sorts `account` now among `claims` (the part's, every
/// device's): among the live ones that list it, a phone's first; none when
/// nobody lists it.
pub fn sorter<'a>(claims: &'a [Claim], account: &str, now: i64) -> Option<&'a Claim> {
    lease::choose_among(claims.iter().filter(|c| c.accounts.contains(account)), Rule::PhoneFirst, now)
}

/// Whether `device` sorts `account` now: it keeps it, or nobody does
/// (whoever fetches it sorts it, as before the lease).
pub fn sorts_here(claims: &[Claim], account: &str, device: &str, now: i64) -> bool {
    sorter(claims, account, now).is_none_or(|c| c.computer == device)
}

/// The accounts a device's claim lists: among those it fetches (`syncing`),
/// each it can sort now (`able`, true: its last fetch in this process went
/// through and it can do every act its rules and its spam filter ask for),
/// and each not said yet in this process that its claim listed already
/// (`before`): a process just begun keeps the sorting until its first fetch
/// says otherwise, rather than handing it away and back.
pub fn listed(syncing: &BTreeSet<String>, able: &BTreeMap<String, bool>, before: Option<&BTreeSet<String>>) -> BTreeSet<String> {
    syncing.iter().filter(|account| able.get(*account).copied().unwrap_or_else(|| before.is_some_and(|b| b.contains(*account)))).cloned().collect()
}

/// What a device says when it renews its claim on the sorting.
#[derive(Debug, Clone, Default)]
pub struct Renewing {
    /// Now (Unix seconds).
    pub now: i64,
    /// When you were last at it (Unix seconds): among computers, the one used most recently sorts.
    pub active: i64,
    /// It is a phone's background service, whose steps fetch all day.
    pub phone: bool,
    /// The mail accounts it fetches, by id.
    pub syncing: BTreeSet<String>,
    /// Whether it can sort each account now (`listed`); one not said keeps what the claim said.
    pub able: BTreeMap<String, bool>,
    /// How far it sorted each account (`Marks`).
    pub sorted: BTreeMap<String, (u32, u32)>,
}

/// This device's claim on the sorting renewed (`lease::renew_and_read`:
/// written every ten minutes on a computer and fourteen on a phone, or at
/// once when it says something new: a phone now, an account listed or no
/// longer), and every device's claim as they read then. Its marks go with
/// each write, never forcing one.
pub fn renew(folder: &Path, key: &[u8; 32], device: &str, renewing: &Renewing) -> Result<Vec<Claim>, String> {
    let said = lease::claims(folder, key, PART);
    let follows = renewing.syncing.iter().filter(|account| sorter(&said, account, renewing.now).is_some_and(|c| c.computer != device)).cloned().collect();
    let before = said.into_iter().find(|c| c.computer == device && !c.closed).map(|c| c.accounts);
    let accounts = listed(&renewing.syncing, &renewing.able, before.as_ref());
    let renewal = Renewal { now: renewing.now, active: renewing.active, rule: Rule::PhoneFirst, phone: renewing.phone, accounts: Some(accounts), sorted: Some(renewing.sorted.clone()), follows: Some(follows), ..Renewal::default() };
    lease::renew_and_read(folder, key, PART, device, renewal)
}

/// This device's claim on the sorting given back: its background steps
/// turned off on a phone, Sioul quitting on a computer. The others sort at
/// once, not up to an hour later; its marks stay said.
pub fn close(folder: &Path, key: &[u8; 32], device: &str, now: i64) -> Result<(), String> {
    lease::close(folder, key, PART, device, now, None)
}

/// How far this device sorted each account: the inbox's UIDVALIDITY and
/// the highest UID sorted, `$XDG_STATE_HOME/sioul/sorting/marks.toml`, said
/// to the others only through its claim. Every process of the device writes
/// it under its lock, and only raises it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    #[serde(default)]
    pub marks: BTreeMap<String, (u32, u32)>,
}

impl Marks {
    /// Where they are kept under a state folder.
    pub fn path(state: &Path) -> PathBuf {
        state.join("sorting").join("marks.toml")
    }

    /// As kept; none when missing or unreadable (the next fetch sorts what it brings, as before).
    pub fn load(path: &Path) -> Marks {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// `account`'s mark set to `to`, under the file's lock: raised within one
    /// UIDVALIDITY, never lowered; another UIDVALIDITY (the server renumbered
    /// the inbox) replaces it.
    pub fn raise(path: &Path, account: &str, to: (u32, u32)) -> Result<(), String> {
        sioul_core::filelock::with_lock(path, || {
            let mut kept = Marks::load(path);
            let was = kept.marks.get(account).copied();
            let raised = match was {
                Some((validity, uid)) if validity == to.0 => (validity, uid.max(to.1)),
                _ => to,
            };
            if was == Some(raised) {
                return Ok(());
            }
            kept.marks.insert(account.to_string(), raised);
            let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
            crate::share::write_atomically(path, text.as_bytes())
        })
    }
}

/// Whether this process may sort an account now (`hold`; L1 of the second
/// review of phone-sorts): two processes of one device read one marks file
/// (Sioul's window and `sioul watch` on a computer, the window and the
/// background service on a phone), and two threads of one may fetch at once;
/// one could sort a message the other is sorting, its mark not raised yet.
#[derive(Debug)]
pub enum Hold {
    /// This process sorts it, the lock held until this is dropped; none
    /// where the lock file could not be made or locked (a folder that
    /// refuses it): it sorts as before the lock.
    Here(Option<crate::files::File>),
    /// Another process or thread of this device is sorting it now: this one
    /// leaves it, and what lies above the mark is sorted at the next round.
    Busy,
}

/// This device's lock on sorting `account`, from the decision to the mark's
/// raise: `sorting/<account>.lock` in the state folder `state`, never shared.
pub fn hold(state: &Path, account: &str) -> Hold {
    let dir = state.join("sorting");
    let name: String = account.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let opened = crate::files::create_dir_all(&dir).and_then(|()| crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(format!("{name}.lock"))));
    let Ok(file) = opened else { return Hold::Here(None) };
    match file.try_lock() {
        Ok(()) => Hold::Here(Some(file)),
        Err(crate::files::TryLockError::WouldBlock) => Hold::Busy,
        Err(crate::files::TryLockError::Error(_)) => Hold::Here(None),
    }
}

/// A message of an account's inbox kept here, as the sorting reads it from
/// its file's name: where the server keeps it, and whether it is unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub file: PathBuf,
    pub validity: u32,
    pub uid: u32,
    pub unread: bool,
}

impl Kept {
    /// A file of the inbox, by its name; none for a file without its place on the server.
    pub fn of(file: &Path) -> Option<Kept> {
        let origin = sioul_core::maildir::origin_of(file)?;
        Some(Kept { file: file.to_path_buf(), validity: origin.validity, uid: origin.uid, unread: !sioul_core::maildir::flags_of(file).contains('S') })
    }
}

/// What a device looks at to decide, after a fetch of an account.
#[derive(Debug, Clone, Copy)]
pub struct Looked<'a> {
    /// Every device's claim on the sorting, this one's renewed.
    pub claims: &'a [Claim],
    pub account: &'a str,
    /// This device's id in the sharing.
    pub device: &'a str,
    pub now: i64,
    /// This device's mark for the account (`Marks`).
    pub own: Option<(u32, u32)>,
    /// The inbox as kept here now (`Kept`).
    pub inbox: &'a [Kept],
    /// What this fetch brought.
    pub new: &'a [PathBuf],
}

/// What a device does with an account after a fetch (`decide`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decision {
    /// This device sorts the account now.
    pub sorts: bool,
    /// Another device sorts it: its name, for the log.
    pub elsewhere: Option<String>,
    /// What it sorts now, oldest first.
    pub files: Vec<PathBuf>,
    /// This device's mark once that is sorted, or, not sorting, the
    /// sorter's: raised by the caller after the sorting returned (`Marks::raise`).
    pub mark: Option<(u32, u32)>,
}

/// Whether this device sorts an account now, and what: pure.
///
/// Sorting: with no mark known for the inbox's UIDVALIDITY (a first sort,
/// an older Sioul's claims, the server renumbered), what this fetch brought,
/// as before the marks; else what lies above the highest mark any device
/// says (`Claim::sorted`) or this one keeps (`own`): what this fetch
/// brought, and the unread messages kept here that came within `BACKLOG`
/// (`stored`: when its file came here, Unix seconds). Its mark then: the
/// highest UID of the inbox, what it passed over included (read, older).
///
/// Not sorting: nothing, and its mark follows the highest said, never
/// lowered, so that a takeover starts where the last sorter stopped.
pub fn decide(looked: &Looked, stored: impl Fn(&Path) -> i64) -> Decision {
    let Looked { claims, account, device, now, own, inbox, new } = *looked;
    let sorter = sorter(claims, account, now);
    let sorts = sorter.is_none_or(|c| c.computer == device);
    let elsewhere = sorter.filter(|c| c.computer != device).map(|c| c.name.clone());
    let arrived: Vec<Kept> = new.iter().filter_map(|f| Kept::of(f)).collect();
    // The inbox's UIDVALIDITY now: the newest arrival's, else the highest kept.
    let Some(validity) = arrived.last().or_else(|| inbox.iter().max_by_key(|k| (k.validity, k.uid))).map(|k| k.validity) else {
        return Decision { sorts, elsewhere, files: if sorts { new.to_vec() } else { Vec::new() }, mark: own };
    };
    let said = claims.iter().filter_map(|c| c.sorted.get(account)).chain(own.as_ref()).filter(|(v, _)| *v == validity).map(|(_, uid)| *uid).max();
    if !sorts {
        return Decision { sorts, elsewhere, files: Vec::new(), mark: said.map(|uid| (validity, uid)).or(own) };
    }
    let top = arrived.iter().chain(inbox).filter(|k| k.validity == validity).map(|k| k.uid).max();
    let mark = said.max(top).map(|uid| (validity, uid));
    let Some(said) = said else { return Decision { sorts, elsewhere, files: new.to_vec(), mark } };
    let mut above: Vec<&Kept> = inbox.iter().filter(|k| k.validity == validity && k.uid > said && k.unread && !new.contains(&k.file) && now - stored(&k.file) <= BACKLOG).collect();
    above.sort_by_key(|k| k.uid);
    let mut files: Vec<PathBuf> = above.into_iter().map(|k| k.file.clone()).collect();
    // What this fetch brought, unless another device's mark says it was sorted there already: one
    // above this device's own mark (its claim come first), or that of a device that stopped
    // sorting. At or below its own, it is a message the server gave late, which the mark passed
    // when a newer one came first; the devices that follow this one, live or gone, only repeat its
    // mark (`Claim::follows`). One sorted elsewhere all the same is acted on once: its server
    // carries the mark of it (`$SioulFiltered`).
    let mine = own.filter(|(v, _)| *v == validity).map_or(0, |(_, uid)| uid);
    let sorted_there = |uid: u32| claims.iter().filter(|c| c.computer != device && (uid > mine || (c.until <= now && !c.follows.contains(account)))).filter_map(|c| c.sorted.get(account)).any(|(v, last)| *v == validity && uid <= *last);
    files.extend(new.iter().filter(|f| Kept::of(f).is_none_or(|k| k.validity != validity || !sorted_there(k.uid))).cloned());
    Decision { sorts, elsewhere, files, mark }
}

#[cfg(test)]
#[path = "sorting_tests.rs"]
mod tests;
