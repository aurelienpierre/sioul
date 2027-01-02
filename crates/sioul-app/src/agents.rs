// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an AI agent changed through `sioul mcp`, said in the window (25
//! October 2026; `sioul_core::agentwrites`): each change its line in the
//! status line, with Undo, which puts its files back while they are still
//! as the agent left them. The journal is read when its stamp moves beside
//! the kinds' (`changes::watch`, `changes::JOURNAL`), never on a clock: what
//! the change shows reaches the views through the kinds and items the agent's
//! writes said (`changes::arrived_came`), and the journal serves Undo alone.
//!
//! What an agent asked of mail (`sioul_core::agentmail`: a message marked,
//! moved, said spam or given a topic, a draft deleted) has a journal of its
//! own beside, heard by the same stamp: each ask is done by the window as
//! the person's own act is, with Undo for ten seconds first (`mail::agent_asked`).

use crate::backend::{QtThread, Shared, tr};
use crate::mail;
use sioul_core::{agentmail, agentwrites};
use std::path::PathBuf;
use std::sync::Arc;

/// Where the window is in the agents' journal: the bytes it read, and the
/// file that keeps the time of the newest change it said.
pub(crate) struct Journal {
    offset: u64,
    seen_file: PathBuf,
    /// The same in what agents asked of mail (`agentmail`), with its own seen file.
    mail_offset: u64,
    mail_seen: PathBuf,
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
        // What agents asked of mail meanwhile: done now, each with its Undo.
        let _ = agentmail::trim(now);
        let mail_seen = agentmail::seen_path();
        let mut asked = agentwrites::seen(&mail_seen).map(|seen| agentmail::unseen(&agentmail::path(), seen)).unwrap_or_default();
        // A refresh asked of no window: this start asks everything again already.
        asked.retain(|a| !matches!(a.ask, agentmail::Ask::Refresh { .. }));
        let (_, mail_offset) = agentmail::since(u64::MAX);
        let _ = agentwrites::mark_seen(&mail_seen, asked.last().map_or(now, |a| a.at.max(now)));
        let count = unseen.len() + asked.len();
        for said in unseen {
            heard_from_agent(qt, shared, said);
        }
        for ask in asked {
            mail::agent_asked(qt, shared, ask);
        }
        if count > 0 {
            crate::backend::tell(qt, shared, tr().text("agent-changes-while-closed", Some(&tr().counted(count))));
        }
        Journal { offset, seen_file, mail_offset, mail_seen }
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
        let (asked, now) = agentmail::since(self.mail_offset);
        self.mail_offset = now;
        for ask in asked {
            let at = ask.at;
            mail::agent_asked(qt, shared, ask);
            let _ = agentwrites::mark_seen(&self.mail_seen, at);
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
    // A change no Undo takes back (a note moved, a written letter marked as sent): said without one.
    if said.files.is_empty() {
        // Where the person said they are, among them.
        crate::work::place_moved(qt, shared);
        return crate::backend::tell(qt, shared, line);
    }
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
/// made again); "" once done, else why not, or what is not done yet of a draft letter.
fn put_back(qt: &QtThread, shared: &Arc<Shared>, said: &agentwrites::Said, accounts: &std::collections::BTreeSet<String>) -> String {
    let kinds = said.kinds();
    let undone = said.undo();
    if undone == agentwrites::Undone::Not {
        return tr().text("undo-too-late", None);
    }
    for account in accounts {
        crate::pim::nudge(shared, account);
    }
    crate::changes::arrived(qt, shared, &kinds);
    // The settings put back (a server an agent changed): the mail accounts that stopped on it sync again.
    if said.files.iter().any(|f| f.path == crate::backend::config_path()) {
        crate::backend::restart_cleared_watchers(qt, shared);
    }
    if undone == agentwrites::Undone::LetterBehind { tr().text("agent-changes-letter-behind", None) } else { String::new() }
}

/// What agents changed these 30 days, for Settings ▸ AI agents
/// (AgentChangesPopup.qml), the latest first: `[{at, line, when, undo}]`.
pub(crate) fn changes_json() -> String {
    let now = sioul_core::zone::now();
    let asked = agentmail::since(0).0.into_iter().filter(|a| !matches!(a.ask, agentmail::Ask::Refresh { .. })).map(|a| (a.at, a.line)).collect();
    let rows: Vec<serde_json::Value> = agentwrites::dated(&agentwrites::since(0).0, asked, now.timestamp().as_millisecond())
        .into_iter()
        .map(|d| {
            let when = jiff::Timestamp::from_millisecond(d.at).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
            serde_json::json!({ "at": d.at, "line": d.line, "when": when, "undo": d.undo })
        })
        .collect();
    serde_json::Value::Array(rows).to_string()
}

/// One of them undone from that list, found again by when it was made and
/// its line: "" once done, else why not.
pub(crate) fn undo_listed(qt: &QtThread, shared: &Arc<Shared>, at: i64, line: &str) -> String {
    match agentwrites::since(0).0.into_iter().find(|s| s.at == at && s.line == line && !s.files.is_empty()) {
        Some(said) => put_back(qt, shared, &said, &accounts_of(&said)),
        None => tr().text("undo-too-late", None),
    }
}

fn refresh(qt: &QtThread, shared: &Arc<Shared>) {
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    crate::pim::show_pim(qt, shared);
    crate::work::show_work(qt, shared);
}

#[cfg(test)]
mod tests {
    /// An agent's change of the settings put back (a server it set, undone) starts
    /// again the mail accounts that stopped on it, once their servers are those their
    /// password was given for, off the window's thread: the card stops asking for the
    /// password without « Sync now ».
    #[test]
    fn settings_put_back_restart_the_accounts_they_stopped() {
        let source = include_str!("agents.rs");
        let body = &source[source.find("fn put_back(qt: &QtThread").unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        let restarted = body.find("crate::backend::restart_cleared_watchers(qt, shared);").expect("restarted");
        assert!(body.find("said.undo()").expect("put back") < restarted, "after the files are put back");
        let backend = include_str!("backend.rs");
        let restart = &backend[backend.find("pub(crate) fn restart_cleared_watchers(").unwrap()..];
        let restart = &restart[..restart.find("\n}\n").unwrap()];
        assert!(restart.contains("sioul_sync::bound::check(&account).is_ok()") && restart.contains("crate::spawn_named(\"backend\""), "only those their servers allow, off the window's thread");
    }
}
