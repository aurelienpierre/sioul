// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Refresh everything » (the button, F5, and the phone's; docs/client.md,
//! "Refresh everything"): everything asked of every server, both ways, at once.
//!
//! - **What it reaches** (`everything`): the mail of each account and its
//!   drafts, calendars, tasks and contacts, the notes, papers and letters kept
//!   as plain files, the calendars by their address, the sharing between
//!   devices, the extensions.
//! - **What waited goes too**: the items a server refused, whose next try was
//!   hours away (`unsent::retry_all`), before any sync starts, which would
//!   pass over them; the drafts and the shared files that failed. What a
//!   server itself asked (come back later: `hostclock`) stays, and so does an
//!   item kept on this device only.
//! - **The button turns until all have answered** (`Refresh`): each part
//!   started is waited for, by its account's report or by its own end (`Part`),
//!   `MOST` at most: what still runs then is said, and goes on by itself.
//! - **What was left out is said** at the end: items refused again, a calendar
//!   by its address that could not be read, an extension not signed in.

use crate::backend::{QtThread, Shared, load_config, offline, say, set_status, tell, tr};
use sioul_core::config::Account;
use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long the button turns at most.
pub(crate) const MOST: Duration = Duration::from_secs(120);

/// One thing a refresh waits for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Of {
    /// An account's mail.
    Mail(String),
    /// An account's calendars, tasks and contacts.
    Dav(String),
    /// Notes, papers and letters as plain files (`plainsync`).
    Files,
    /// The calendars by their address (`subscriptions`).
    Subscriptions,
    /// The sharing between devices (`share`).
    Sharing,
    Extensions,
}

impl Of {
    /// Its name, as said.
    fn said(&self) -> String {
        match self {
            Of::Mail(account) | Of::Dav(account) => account.clone(),
            Of::Files => say("refresh-part-files", &[]),
            Of::Subscriptions => say("refresh-part-subscriptions", &[]),
            Of::Sharing => say("refresh-part-sharing", &[]),
            Of::Extensions => say("refresh-part-extensions", &[]),
        }
    }
}

/// The refresh under way, the last one asked: what it still waits for, and
/// what it has to say. Memory alone, the window's (`Shared::refresh`).
#[derive(Default)]
pub(crate) struct Refresh {
    kept: Mutex<Kept>,
    changed: Condvar,
}

#[derive(Default)]
struct Kept {
    /// Which refresh: another press begins another, and the one before says nothing more.
    press: u64,
    waiting: BTreeSet<Of>,
    /// The problems already said while it ran: said again before `left_out`, which would cover them.
    problems: Vec<String>,
    /// What was not refreshed, and why.
    left_out: Vec<String>,
}

/// How a refresh ended: what still runs, and what it has to say.
#[derive(Debug, Default, PartialEq, Eq)]
struct Ended {
    still: Vec<Of>,
    problems: Vec<String>,
    left_out: Vec<String>,
}

impl Refresh {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A refresh of `parts` begins, in place of the one before.
    fn begin(&self, parts: BTreeSet<Of>) -> u64 {
        let mut kept = self.kept();
        *kept = Kept { press: kept.press + 1, waiting: parts, ..Kept::default() };
        self.changed.notify_all();
        kept.press
    }

    /// An account's side reported (`backend::reported`, `pim::reported`), whoever asked its sync.
    pub(crate) fn answered(&self, of: &Of) {
        if self.kept().waiting.remove(of) {
            self.changed.notify_all();
        }
    }

    /// A problem said on the status line while a refresh runs.
    pub(crate) fn problem(&self, line: &str) {
        let mut kept = self.kept();
        if !kept.waiting.is_empty() && !kept.problems.iter().any(|p| p == line) {
            kept.problems.push(line.to_string());
        }
    }

    /// Waits until everything `press` started has answered, `most` at most;
    /// none once another press took its place.
    fn wait(&self, press: u64, most: Duration) -> Option<Ended> {
        let until = Instant::now() + most;
        let mut kept = self.kept();
        while kept.press == press && !kept.waiting.is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            kept = self.changed.wait_timeout(kept, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        (kept.press == press).then(|| Ended { still: std::mem::take(&mut kept.waiting).into_iter().collect(), problems: std::mem::take(&mut kept.problems), left_out: std::mem::take(&mut kept.left_out) })
    }
}

/// A part of a refresh handed to what does it: answered as it is dropped, at
/// its end, or as its thread unwinds from a panic.
pub(crate) struct Part {
    shared: Arc<Shared>,
    press: u64,
    of: Of,
}

impl Part {
    /// What it could not refresh, said at the end.
    pub(crate) fn left_out(&self, line: String) {
        let mut kept = self.shared.refresh.kept();
        if kept.press == self.press {
            kept.left_out.push(line);
        }
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let mut kept = self.shared.refresh.kept();
        // An earlier press's part ends nothing of the one that took its place.
        if kept.press == self.press && kept.waiting.remove(&self.of) {
            self.shared.refresh.changed.notify_all();
        }
    }
}

/// The button turns until this goes, unless another press took its place meanwhile.
struct Turning {
    qt: QtThread,
    shared: Arc<Shared>,
    press: u64,
}

impl Drop for Turning {
    fn drop(&mut self) {
        if self.shared.refresh.kept().press == self.press {
            let _ = self.qt.queue(|mut sioul| sioul.as_mut().set_busy(false));
        }
    }
}

/// Everything there is to refresh here; nothing in a demo off the network.
fn parts(config: &sioul_core::config::Config) -> BTreeSet<Of> {
    let mut parts = BTreeSet::new();
    if offline() {
        return parts;
    }
    parts.extend(config.accounts.iter().filter(|a| a.syncs()).map(|a| Of::Mail(a.id.clone())));
    parts.extend(config.accounts.iter().filter(|a| a.is_dav()).map(|a| Of::Dav(a.id.clone())));
    // Plain files go to an account of calendars and contacts.
    if config.accounts.iter().any(Account::is_dav) {
        parts.insert(Of::Files);
    }
    if !config.agenda.subscriptions.is_empty() {
        parts.insert(Of::Subscriptions);
    }
    if crate::share::configured() {
        parts.insert(Of::Sharing);
    }
    if crate::extensions::any_enabled() {
        parts.insert(Of::Extensions);
    }
    parts
}

/// One refresh, start to end, on a thread of its own (`Sioul::sync_now`).
pub(crate) fn everything(qt: &QtThread, shared: &Arc<Shared>) {
    let parts = parts(&load_config());
    let press = shared.refresh.begin(parts.clone());
    let _turning = Turning { qt: qt.clone(), shared: Arc::clone(shared), press };
    let part = |of: Of| parts.contains(&of).then(|| Part { shared: Arc::clone(shared), press, of });
    let began = jiff::Timestamp::now().as_second();
    // First of all: a sync that starts before passes over what still waits.
    if let Err(refused) = sioul_sync::unsent::retry_all() {
        shared.refresh.problem(&crate::refused::refused_line(&refused));
    }
    // The others' news pulled now, not at a computer's pace at rest; a password the
    // sharing's server refused may go once more; a phone's sync app asked to look too.
    crate::share::asked_now(part(Of::Sharing));
    crate::share::exchange(qt, shared);
    crate::share::nudge(qt, shared, 60, true);
    if parts.is_empty() {
        set_status(qt, tr().text("sync-nothing", None));
        return;
    }
    if let Some(files) = part(Of::Files) {
        crate::plainsync::asked(qt, shared, files);
    }
    if let Some(subscriptions) = part(Of::Subscriptions) {
        crate::subscriptions::refresh_all(qt, shared, subscriptions);
    }
    // Each said to run at the person's word (`Asked::Person`): a bank's feed reads
    // past its own six hours then (the owner's choice of 28 December 2026).
    if let Some(extensions) = part(Of::Extensions) {
        crate::extensions::refresh_all(qt, extensions);
    }
    crate::pim::start_dav_watchers(qt, shared);
    crate::backend::start_watchers(qt, shared);
    let Some(ended) = shared.refresh.wait(press, MOST) else { return };
    let log = sioul_core::refused::Log::load(&sioul_sync::unsent::log_path());
    let again = log.entries.iter().filter(|e| !e.held && e.last >= began).count();
    let accounts = parts.iter().any(|p| matches!(p, Of::Mail(_) | Of::Dav(_)));
    if let Some(line) = closing(ended, again, accounts) {
        tell(qt, shared, line);
    }
}

/// What a refresh says at its end: what was left out (`again`: the items
/// refused again), after the problems said meanwhile; else that it is done,
/// where no account says so itself.
fn closing(ended: Ended, again: usize, accounts: bool) -> Option<String> {
    let Ended { still, problems, mut left_out } = ended;
    if again > 0 {
        left_out.insert(0, say("refresh-refused-again", &[("n", again.to_string())]));
    }
    if !still.is_empty() {
        // An account's mail and its calendars: named once.
        let mut names: Vec<String> = Vec::new();
        for name in still.iter().map(Of::said) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        left_out.push(say("refresh-still", &[("names", names.join(", "))]));
    }
    if !left_out.is_empty() {
        return Some(problems.into_iter().chain(left_out).collect::<Vec<_>>().join(" "));
    }
    (!accounts && problems.is_empty()).then(|| say("refresh-done", &[("time", sioul_core::zone::now().strftime("%H:%M").to_string())]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(parts: &[Of]) -> BTreeSet<Of> {
        parts.iter().cloned().collect()
    }

    const LONG: Duration = Duration::from_secs(60);

    /// The button turns until the last part has answered, calendars alone too
    /// (with no mail account it turned until Sioul was closed, 30 December
    /// 2026), and never past its limit: what still runs is then named.
    #[test]
    fn a_refresh_ends_once_every_part_has_answered() {
        let shared = Arc::new(Shared::default());
        let dav = Of::Dav("cloud".into());
        let press = shared.refresh.begin(set(&[dav.clone(), Of::Files]));
        shared.refresh.answered(&Of::Mail("cloud".into()));
        shared.refresh.answered(&dav);
        assert_eq!(shared.refresh.wait(press, Duration::ZERO).unwrap().still, [Of::Files], "one still runs");
        let press = shared.refresh.begin(set(&[dav.clone(), Of::Files]));
        let files = Part { shared: Arc::clone(&shared), press, of: Of::Files };
        let other = Arc::clone(&shared);
        let answers = crate::spawn_named("test", move || {
            other.refresh.answered(&dav);
            files.left_out("Not read.".into());
            drop(files);
        });
        assert_eq!(shared.refresh.wait(press, LONG), Some(Ended { left_out: vec!["Not read.".into()], ..Ended::default() }));
        answers.join().unwrap();
        // A part whose thread panics has answered.
        let press = shared.refresh.begin(set(&[Of::Extensions]));
        let part = Part { shared: Arc::clone(&shared), press, of: Of::Extensions };
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _part = part;
            panic!("an extension");
        }))
        .is_err());
        assert_eq!(shared.refresh.wait(press, LONG), Some(Ended::default()));
    }

    /// Pressed again (F5): the first refresh says nothing more, and its parts
    /// end nothing of the second.
    #[test]
    fn a_second_press_takes_the_first_one_s_place() {
        let shared = Arc::new(Shared::default());
        let first = shared.refresh.begin(set(&[Of::Files]));
        let part = Part { shared: Arc::clone(&shared), press: first, of: Of::Files };
        let second = shared.refresh.begin(set(&[Of::Files]));
        part.left_out("Old.".into());
        drop(part);
        assert_eq!(shared.refresh.wait(first, LONG), None);
        assert_eq!(shared.refresh.wait(second, Duration::ZERO), Some(Ended { still: vec![Of::Files], ..Ended::default() }));
    }

    /// What it says at its end: nothing where the accounts said it; done
    /// where there is none; what was left out after the problems it covers.
    #[test]
    fn a_refresh_says_what_it_left_out() {
        assert_eq!(closing(Ended::default(), 0, true), None);
        assert!(closing(Ended::default(), 0, false).is_some());
        let problem = || Ended { problems: vec!["cloud: offline.".into()], ..Ended::default() };
        assert_eq!(closing(problem(), 0, true), None, "said already, and nothing covers it");
        assert_eq!(closing(problem(), 2, true).unwrap(), format!("cloud: offline. {}", say("refresh-refused-again", &[("n", "2".into())])));
        let still = Ended { still: vec![Of::Mail("home".into()), Of::Dav("home".into()), Of::Sharing], ..Ended::default() };
        assert_eq!(closing(still, 0, true).unwrap(), say("refresh-still", &[("names", format!("home, {}", say("refresh-part-sharing", &[])))]));
    }

    /// Each source is asked, and the waits are let go before any sync starts.
    #[test]
    fn refreshing_asks_every_source_once_the_waits_are_let_go() {
        let source = include_str!("refresh.rs");
        let body = source.split("\npub(crate) fn everything(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let cleared = body.find("unsent::retry_all()").expect("the refused items");
        for ask in ["share::asked_now(part(Of::Sharing))", "share::exchange(", "share::nudge(", "plainsync::asked(", "subscriptions::refresh_all(", "extensions::refresh_all(", "pim::start_dav_watchers(", "backend::start_watchers("] {
            assert!(body.find(ask).unwrap_or_else(|| panic!("{ask}")) > cleared, "{ask} after the waits are let go");
        }
    }
}
