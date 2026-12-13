// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The mark an automatic reply leaves on the message it answers, on the
//! mail server, before it goes: the keyword `$SioulReplied`
//! (`rules::REPLIED`; docs/rules.md, "Claims on objects").
//!
//! The logbook of claims (`claims`) keeps two devices from answering one
//! person twice while the sharing's folder carries their pages. When that
//! folder is down while mail works, or a device stops between its send and
//! its page, another device takes the reply over once the first one's claim
//! lapsed, and could send it again (N5 of the filter claims' review, 11
//! December 2026). The mail server is the one place every device that sends
//! from that address reaches when it sends: the device that marks the
//! message first sends, and a device that finds it marked sends nothing
//! (`Mark::Taken`).
//!
//! **How**: one more connection per reply (`mark`), and a few round trips
//! (`mark_in`). The folder the message was last known in is selected (its
//! place carried from the fetch, `Place`, sealed with the reply when another
//! device may take it over; then INBOX), the message found by its place and
//! by its Message-ID (`UID SEARCH HEADER Message-ID`: a copy moved without
//! COPYUID, a folder renumbered), its flags read, then the mark stored:
//! - **With CONDSTORE** (RFC 7162), set only if nothing changed the message
//!   since its flags were read:
//!   `UID STORE <uid> (UNCHANGEDSINCE <modseq>) +FLAGS.SILENT ($SioulReplied)`.
//!   Of two devices marking it in the same instant, one store is made; the
//!   other comes back `[MODIFIED]`, reads the flags again, finds the mark
//!   and sends nothing. Whether a store
//!   was made is read from its tagged answer alone
//!   (`mailbox::store_if_unchanged`). A store refused for another change
//!   (the message read meanwhile on a phone) is tried again on the new
//!   mod-sequence, three times in all (`TRIES`); past that the reply is not
//!   sent, and said as failed.
//! - **Without CONDSTORE**, or in a folder that keeps no mod-sequences
//!   (NOMODSEQ, no HIGHESTMODSEQ said at SELECT): the flags are read, then
//!   the mark added, as `$SioulFiltered` is there. Two devices would both
//!   send only if both read the flags within the same round trip, before
//!   either mark; a takeover comes 45 minutes at least after the claim it
//!   takes over (`claims::LAPSE`), so the case this mark is for is never
//!   that close. Two devices answering a message at the same second with
//!   their logbook broken both ways would both send there.
//!
//! **What it leaves to the logbook**: a message no longer found (deleted, or
//! moved by hand to a folder other than its last known one and INBOX) has
//! no place to mark, and the reply goes on the logbook's word alone
//! (`Mark::Missing`), as before; so does one in a folder that keeps no
//! keywords (`Mark::Unkept`; on a server that keeps none at all no automatic
//! reply goes, `filters::run_in`). The server not reached, or refusing the
//! mark: the reply is not sent and is said as failed (`Mark::Failed`), lost
//! rather than sent twice, as the logbook's "done" before a send already
//! chooses. Two messages of one person are two marks: the one reply per
//! person per period stays the logbook's and the record of acts'.
//!
//! **Older devices**: a Sioul before this one never reads the keyword. Its
//! filters look for `$SioulFiltered` and `\Seen` alone (`filters::found`),
//! its copies keep only `$Junk` and `$NotJunk` (`maildir::KEYWORDS`), so the
//! message reads, files and syncs there as before. The mark changes the
//! message's mod-sequence: an older device's conditional store on it fails
//! once and it looks at the message again at its next pass, as after any
//! change. An older device that takes a reply over does not look for the
//! mark, and may still answer twice in the case above until it runs this
//! version (`replymark_tests::the_mark_is_harmless_to_an_older_device`).

use crate::SyncError;
use crate::imap::{self, COMMAND};
use crate::mailbox;
use async_imap::Session;
use async_imap::types::Flag;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sioul_core::config::Account;
use sioul_core::rules;
use std::collections::{BTreeMap, BTreeSet};
use tokio::io::{AsyncRead, AsyncWrite};

/// Where the message an automatic reply answers was last known on its
/// server: in the inbox as fetched, or where a rule moved it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// The folder, as its server names it ("INBOX", "INBOX.Banque").
    pub folder: String,
    /// The folder's UIDVALIDITY and the message's UID there; 0 when the
    /// server did not say where a move put it (no COPYUID).
    #[serde(default)]
    pub validity: u32,
    #[serde(default)]
    pub uid: u32,
}

/// The message an automatic reply answers, as its mark looks for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marking {
    pub place: Option<Place>,
    /// Its Message-ID, in angle brackets (`rules::Reply::in_reply_to`).
    pub message_id: Option<String>,
}

/// What the mail server said when this device marked a message before its
/// automatic reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// Marked here, first: the reply goes.
    Won,
    /// Marked already: another device answered it (or a try of this one
    /// whose send was then not known to go). Nothing goes.
    Taken,
    /// Found nowhere it was looked for: nothing to mark; the reply goes on
    /// the logbook's word.
    Missing,
    /// Its folder keeps no keywords: the same.
    Unkept,
    /// The server not reached, or refusing the mark: the reply does not go,
    /// said as failed.
    Failed(SyncError),
}

/// How many times a mark is stored, when another change to the message
/// (read, flagged) made the server refuse the conditional store.
pub const TRIES: usize = 3;

/// `marking`'s message marked on `account`'s server, on a connection of its
/// own, before its automatic reply goes (`password`: the account's).
pub fn mark(account: &Account, password: &str, marking: &Marking) -> Mark {
    let server = match imap::Server::of(account) {
        Ok(server) => server,
        Err(e) => return Mark::Failed(e),
    };
    crate::fetch::block_on(async {
        let mut session = imap::open(&server, password).await?;
        let mark = mark_in(&mut session, marking).await;
        let _ = session.logout().await;
        Ok(mark)
    })
    .unwrap_or_else(Mark::Failed)
}

/// `mark` on a session open already: its folder last known first, then INBOX.
pub(crate) async fn mark_in<T>(session: &mut Session<T>, marking: &Marking) -> Mark
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let condstore = match imap::within(COMMAND, session.capabilities()).await {
        Ok(Ok(capabilities)) => capabilities.has_str("CONDSTORE"),
        Ok(Err(e)) => return Mark::Failed(imap::server(e)),
        Err(e) => return Mark::Failed(e),
    };
    let mut folders: Vec<&str> = marking.place.iter().map(|p| p.folder.as_str()).collect();
    if !folders.iter().any(|f| f.eq_ignore_ascii_case("INBOX")) {
        folders.push("INBOX");
    }
    for folder in folders {
        match in_folder(session, folder, marking, condstore).await {
            Ok(Some(mark)) => return mark,
            Ok(None) => {}
            Err(e) => return Mark::Failed(e),
        }
    }
    Mark::Missing
}

/// The mark in `folder`: none when the message is not there (nor the folder).
async fn in_folder<T>(session: &mut Session<T>, folder: &str, marking: &Marking, condstore: bool) -> Result<Option<Mark>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let selected = if condstore { imap::within(COMMAND, session.select_condstore(folder)).await? } else { imap::within(COMMAND, session.select(folder)).await? };
    let selected = match selected {
        Ok(selected) => selected,
        // No such folder (any more): looked for elsewhere.
        Err(async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_)) => return Ok(None),
        Err(e) => return Err(imap::server(e)),
    };
    // A folder that keeps no mod-sequences (NOMODSEQ) says no HIGHESTMODSEQ, and refuses UNCHANGEDSINCE.
    let condstore = condstore && selected.highest_modseq.is_some();
    let validity = selected.uid_validity.unwrap_or(0);
    let mut uids: BTreeSet<u32> = BTreeSet::new();
    if let Some(place) = marking.place.as_ref().filter(|p| p.folder == folder && p.uid != 0 && p.validity == validity) {
        uids.insert(place.uid);
    }
    if let Some(query) = marking.message_id.as_deref().and_then(search_of) {
        match imap::within(COMMAND, session.uid_search(&query)).await? {
            Ok(found) => uids.extend(found),
            // A server that cannot search its headers: the place alone.
            Err(async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_)) => {}
            Err(e) => return Err(imap::server(e)),
        }
    }
    if uids.is_empty() {
        return Ok(None);
    }
    let keeps = selected.permanent_flags.iter().any(|f| matches!(f, Flag::MayCreate) || matches!(f, Flag::Custom(k) if k.eq_ignore_ascii_case(rules::REPLIED)));
    let add = format!("+FLAGS.SILENT ({})", rules::REPLIED);
    for _ in 0..TRIES {
        let flags = flags_of(session, &uids, condstore).await?;
        // Marked on any copy of it (a server may keep two): answered.
        if flags.values().any(|(marked, _)| *marked) {
            return Ok(Some(Mark::Taken));
        }
        // The lowest UID: every device that finds these copies marks the same one.
        let Some((&uid, &(_, modseq))) = flags.iter().next() else { return Ok(None) };
        if !keeps {
            return Ok(Some(Mark::Unkept));
        }
        match modseq.filter(|_| condstore) {
            Some(modseq) => {
                if mailbox::store_if_unchanged(session, uid, modseq, &add).await?.is_some() {
                    return Ok(Some(Mark::Won));
                }
                // Changed since its flags were read: read again; marked by then, another device was first.
            }
            None => {
                mailbox::store(session, &uid.to_string(), &add).await?;
                return Ok(Some(Mark::Won));
            }
        }
    }
    Err(SyncError::Server(format!("the message changed {TRIES} times while it was being marked before its automatic reply")))
}

/// Each of `uids` the folder holds: whether it carries the mark, and its
/// mod-sequence where the server counts changes (`condstore`).
async fn flags_of<T>(session: &mut Session<T>, uids: &BTreeSet<u32>, condstore: bool) -> Result<BTreeMap<u32, (bool, Option<u64>)>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let query = if condstore { "(UID FLAGS MODSEQ)" } else { "(UID FLAGS)" };
    let mut found = BTreeMap::new();
    let mut fetches = imap::within(COMMAND, session.uid_fetch(mailbox::ranges(uids), query)).await?.map_err(imap::server)?;
    while let Some(fetch) = fetches.next().await {
        let fetch = fetch.map_err(imap::server)?;
        // An unsolicited answer about another message is not this one's.
        let Some(uid) = fetch.uid.filter(|uid| uids.contains(uid)) else { continue };
        let marked = fetch.flags().any(|f| matches!(&f, Flag::Custom(k) if k.eq_ignore_ascii_case(rules::REPLIED)));
        found.insert(uid, (marked, fetch.modseq));
    }
    Ok(found)
}

/// `UID SEARCH`'s criterion for a Message-ID, as a quoted string (RFC 3501
/// §4.3); none for one a quoted string cannot carry (a control character, a
/// character past ASCII, which would need a literal and a charset).
fn search_of(id: &str) -> Option<String> {
    let id = id.trim();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        return None;
    }
    Some(format!("HEADER Message-ID \"{}\"", id.replace('\\', "\\\\").replace('"', "\\\"")))
}

#[cfg(test)]
#[path = "replymark_tests.rs"]
pub(crate) mod tests;
