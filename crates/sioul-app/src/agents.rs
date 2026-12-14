// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an AI agent changed through `sioul mcp`, said in the window (25
//! October 2026; `sioul_core::agentwrites`): each change its line in the
//! status line, with Undo, which puts its files back while they are still
//! as the agent left them. The journal is read when its stamp moves beside
//! the kinds' (`changes::watch`, `changes::JOURNAL`), never on a clock: what
//! the change shows reaches the views through the kinds and items the agent's
//! writes said (`changes::arrived_came`), and the journal serves Undo alone.

use crate::backend::{QtThread, Shared, tr};
use crate::mail;
use sioul_core::agentwrites;
use std::path::PathBuf;
use std::sync::Arc;

/// Where the window is in the agents' journal: the bytes it read, and the
/// file that keeps the time of the newest change it said.
pub(crate) struct Journal {
    offset: u64,
    seen_file: PathBuf,
}

impl Journal {
    /// The journal as the window starts: what is older than a month taken
    /// out, what an agent changed while the window was closed said with Undo
    /// (then one line says how many), and the end of the journal kept as
    /// the place to read from. The first start with the journal kept says
    /// nothing of the past (no time kept yet).
    pub(crate) fn open(qt: &QtThread, shared: &Arc<Shared>) -> Journal {
        let now = jiff::Timestamp::now().as_millisecond();
        let _ = agentwrites::trim(now);
        let seen_file = agentwrites::seen_path();
        let unseen = agentwrites::seen(&seen_file).map(|seen| agentwrites::unseen(&agentwrites::path(), seen)).unwrap_or_default();
        let (_, offset) = agentwrites::since(u64::MAX);
        let _ = agentwrites::mark_seen(&seen_file, unseen.last().map_or(now, |s| s.at.max(now)));
        if !unseen.is_empty() {
            let count = unseen.len();
            for said in unseen {
                heard_from_agent(qt, shared, said);
            }
            crate::backend::tell(qt, shared, tr().text("agent-changes-while-closed", Some(&tr().counted(count))));
        }
        Journal { offset, seen_file }
    }

    /// The journal's stamp moved: each change added since said with Undo.
    pub(crate) fn heard(&mut self, qt: &QtThread, shared: &Arc<Shared>) {
        let (added, now) = agentwrites::since(self.offset);
        self.offset = now;
        for said in added {
            let at = said.at;
            heard_from_agent(qt, shared, said);
            let _ = agentwrites::mark_seen(&self.seen_file, at);
        }
    }
}

/// An agent's change said with Undo, quietly: no view is made again for it
/// here, since its writes said their kinds and items to the window already
/// (`changes::arrived_came`). Its calendars' and address books' accounts are
/// asked to sync, so that the server has it soon. Undo puts its files back and
/// tells the kinds they hold (`put_back`): rare, and asked.
pub(crate) fn heard_from_agent(qt: &QtThread, shared: &Arc<Shared>, said: agentwrites::Said) {
    let accounts = accounts_of(&said);
    for account in &accounts {
        crate::pim::nudge(shared, account);
    }
    let line = said.line.clone();
    mail::offer_back_quietly(qt, shared, line, move |qt, shared| put_back(qt, shared, &said, &accounts));
}

/// One change said, with Undo; the pages read again. The window's own
/// changes of several files say themselves so (`work`, composed tasks).
pub(crate) fn say(qt: &QtThread, shared: &Arc<Shared>, said: agentwrites::Said) {
    let accounts = accounts_of(&said);
    for account in &accounts {
        crate::pim::nudge(shared, account);
    }
    refresh(qt, shared);
    let line = said.line.clone();
    mail::offer_back(qt, shared, line, move |qt, shared| put_back(qt, shared, &said, &accounts));
}

/// The calendars' and address books' accounts whose files a change wrote.
fn accounts_of(said: &agentwrites::Said) -> std::collections::BTreeSet<String> {
    said.files.iter().filter_map(|f| crate::pim::account_of(&f.path)).collect()
}

/// Undo: the files put back while they are as the change left them, their
/// accounts asked to sync, and the kinds they hold told as if they came from
/// elsewhere (`changes::arrived`: a setting's own values and pages too, a theme
/// an agent set taken back; before, the agenda, contacts and tasks alone were
/// made again); "" once done, else why not.
fn put_back(qt: &QtThread, shared: &Arc<Shared>, said: &agentwrites::Said, accounts: &std::collections::BTreeSet<String>) -> String {
    let kinds = said.kinds();
    if !said.put_back() {
        return tr().text("undo-too-late", None);
    }
    for account in accounts {
        crate::pim::nudge(shared, account);
    }
    crate::changes::arrived(qt, shared, &kinds);
    String::new()
}

fn refresh(qt: &QtThread, shared: &Arc<Shared>) {
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    crate::pim::show_pim(qt, shared);
    crate::work::show_work(qt, shared);
}
