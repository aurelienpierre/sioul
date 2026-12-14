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
//! lease (`lease`, the part `sorting`): each device that fetches mail claims
//! it, saying whether it is a phone (`Claim::phone`) and which accounts it
//! fetches and sorts (`Claim::accounts`: those whose last fetch there went
//! through). For each account, among the live claims that list it, a phone
//! keeps it (the one claiming longest without a break), else the computer
//! used most recently (`lease::Rule::PhoneFirst`). Nobody lists an account:
//! whoever fetches it sorts it, as before this lease. A phone's claim lives
//! an hour after its last renewal (`lease::PHONE_ALIVE`: its steps come
//! every quarter of an hour, Android may stretch them past half an hour), a
//! computer's half an hour (`lease::ALIVE`): a phone that stops (off, out
//! of battery, its service stopped by Android) leaves the sorting to a
//! computer within that hour and the sync's delay; one whose fetch fails (no
//! password there, no network) lists that account no more at its next
//! step; one whose background steps are turned off says so at once
//! (`close`).
//!
//! The lease makes one device sort in the usual run; what keeps a message to
//! one act always is the server's own mark (`rules::FILTERED`,
//! `$SioulFiltered`, set with CONDSTORE before a filter acts; `$SioulReplied`
//! before an automatic reply): for the length of a hand-over, while a claim
//! has not reached the other device yet, both may sort, and the mark gives
//! each message to one of them.
//!
//! A device that does not sort an account keeps what it fetched of it
//! (`Left`), so that, taking the sorting over later (the phone stopped
//! between two of its rounds), it sorts what came meanwhile: the phone's
//! last round may be an hour old at night when its claim lapses.

use crate::lease::{self, Claim, Renewal, Rule};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The leases' part of the sorting: `leases/sorting/<device>.lease`.
pub const PART: &str = "sorting";

/// How long a device keeps what it fetched while another sorted it
/// (`Left`), for a takeover (seconds): a phone's night round an hour old,
/// the hour its claim lives, and the sync's delay.
pub const LEFT_FOR: i64 = 3 * 3600;

/// At most so many messages kept per account (`Left`): the newest.
pub const LEFT_AT_MOST: usize = 500;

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
/// each whose last fetch in this process went through (`fetched`, true), and
/// each not fetched yet in this process that its claim listed already
/// (`before`): a process just begun (a phone's service started again by
/// Android, a window opened) keeps the sorting until its first fetch says
/// otherwise, rather than handing it away and back.
pub fn listed(syncing: &BTreeSet<String>, fetched: &BTreeMap<String, bool>, before: Option<&BTreeSet<String>>) -> BTreeSet<String> {
    syncing.iter().filter(|account| fetched.get(*account).copied().unwrap_or_else(|| before.is_some_and(|b| b.contains(*account)))).cloned().collect()
}

/// What a device says when it renews its claim on the sorting.
#[derive(Debug, Clone, Default)]
pub struct Renewing {
    /// Now (Unix seconds).
    pub now: i64,
    /// When you were last at it (Unix seconds): among computers, the one used most recently sorts.
    pub active: i64,
    /// It is a phone, whose background steps fetch all day.
    pub phone: bool,
    /// The mail accounts it fetches, by id.
    pub syncing: BTreeSet<String>,
    /// Whether each account's last fetch in this process went through.
    pub fetched: BTreeMap<String, bool>,
}

/// This device's claim on the sorting renewed (`lease::renew_and_read`:
/// written every ten minutes, or at once when it says something new: a
/// phone now, an account fetched or no longer), and every device's claim as
/// they read then.
pub fn renew(folder: &Path, key: &[u8; 32], device: &str, renewing: &Renewing) -> Result<Vec<Claim>, String> {
    let before = lease::claims(folder, key, PART).into_iter().find(|c| c.computer == device && !c.closed).map(|c| c.accounts);
    let accounts = listed(&renewing.syncing, &renewing.fetched, before.as_ref());
    let renewal = Renewal { now: renewing.now, active: renewing.active, rule: Rule::PhoneFirst, phone: renewing.phone, accounts: Some(accounts), ..Renewal::default() };
    lease::renew_and_read(folder, key, PART, device, renewal)
}

/// This device's claim on the sorting given back: its background steps
/// turned off on a phone, Sioul quitting on a computer. The others sort at
/// once, not half an hour later.
pub fn close(folder: &Path, key: &[u8; 32], device: &str, now: i64) -> Result<(), String> {
    lease::close(folder, key, PART, device, now, None)
}

/// What a device fetched of an account another device sorted, kept for a
/// while (`LEFT_FOR`, `LEFT_AT_MOST`): taking the sorting over, it sorts
/// what is still there with what it fetches then. In this process only.
#[derive(Debug, Clone, Default)]
pub struct Left {
    by: BTreeMap<String, Vec<(PathBuf, i64)>>,
}

impl Left {
    /// Nothing kept yet.
    pub const fn new() -> Left {
        Left { by: BTreeMap::new() }
    }

    /// `files` of `account`, fetched at `now` and left to the device that sorts it.
    pub fn keep(&mut self, account: &str, files: &[PathBuf], now: i64) {
        if files.is_empty() {
            return;
        }
        let kept = self.by.entry(account.to_string()).or_default();
        for file in files {
            if !kept.iter().any(|(f, _)| f == file) {
                kept.push((file.clone(), now));
            }
        }
        kept.retain(|(_, at)| now - *at < LEFT_FOR);
        let over = kept.len().saturating_sub(LEFT_AT_MOST);
        kept.drain(..over);
    }

    /// Whether something of `account` is kept: a takeover has it to sort,
    /// new mail or not (the phone stopped, and nothing came since).
    pub fn holds(&self, account: &str) -> bool {
        self.by.get(account).is_some_and(|kept| !kept.is_empty())
    }

    /// What was left of `account` within `LEFT_FOR`, taken: to sort now,
    /// this device sorting it again. The filters and the spam filter look
    /// at each again as the server and the inbox hold it now: one moved,
    /// read or marked meanwhile is left alone.
    pub fn take(&mut self, account: &str, now: i64) -> Vec<PathBuf> {
        self.by.remove(account).unwrap_or_default().into_iter().filter(|(_, at)| now - *at < LEFT_FOR).map(|(file, _)| file).collect()
    }
}

#[cfg(test)]
#[path = "sorting_tests.rs"]
mod tests;
