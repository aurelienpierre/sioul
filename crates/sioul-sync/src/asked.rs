// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The commands that read or change a folder's messages, each done only
//! once the server's own answer to it says OK (RFC 9051 §7.1).
//!
//! async-imap 0.12 reads the answers to UID FETCH, UID SEARCH, UID STORE,
//! UID EXPUNGE and LIST up to the tagged one, whose status it drops, and
//! takes a connection closed by the server for the end of the answers. A
//! refusal, or a server that restarts, then reads as « nothing there »: what
//! is here and « no longer there » would go. Here a refusal is
//! `SyncError::Server`, and an end without the tagged answer is
//! `SyncError::Network`. No other file of this crate calls async-imap's own
//! five commands (`no_command_goes_around`).
//!
//! A long set of UIDs is sent in pieces: written whole, it runs past the
//! longest line a server reads (64 KB for Dovecot) on an old folder.

use crate::imap::{self, COMMAND};
use crate::SyncError;
use async_imap::Session;
use async_imap::imap_proto::{AttributeValue, MailboxDatum, MessageSection, NameAttribute, RequestId, Response, SectionPath, Status};
use async_imap::types::Flag;
use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

/// The longest set written in one command: a server reads a line of 8 000 bytes at least (RFC 2683
/// §3.2.1.5), the command's own words beside it.
const LONGEST: usize = 7000;

/// A set of UIDs cut at its commas, each piece `LONGEST` bytes at most.
fn pieces(set: &str) -> VecDeque<String> {
    let mut out: VecDeque<String> = VecDeque::new();
    for part in set.split(',').filter(|p| !p.is_empty()) {
        match out.back_mut() {
            Some(last) if last.len() + part.len() < LONGEST => {
                last.push(',');
                last.push_str(part);
            }
            _ => out.push_back(part.to_string()),
        }
    }
    out
}

/// A message's data in the answer to a FETCH (or a STORE).
#[derive(Debug, Default)]
pub(crate) struct Given {
    pub uid: Option<u32>,
    pub size: Option<u32>,
    pub modseq: Option<u64>,
    /// Its flags; none when they were not said.
    marks: Option<Vec<Flag<'static>>>,
    /// `BODY[HEADER]`, or the fields asked of it.
    pub header: Option<Vec<u8>>,
    /// The whole message.
    pub body: Option<Vec<u8>>,
    /// When the server received it, in Unix seconds (`INTERNALDATE`).
    pub received: Option<i64>,
    /// `BODYSTRUCTURE`: the kind and the file name of each part (`search::parts_of`).
    pub parts: Option<Vec<(String, String)>>,
}

impl Given {
    /// `response` when it is a message's data.
    fn of(response: &Response<'_>) -> Option<Given> {
        let Response::Fetch(_, attributes) = response else { return None };
        let mut given = Given::default();
        for attribute in attributes {
            match attribute {
                AttributeValue::Uid(n) => given.uid = Some(*n),
                AttributeValue::Rfc822Size(n) => given.size = Some(*n),
                AttributeValue::ModSeq(n) => given.modseq = Some(*n),
                AttributeValue::Flags(flags) => given.marks = Some(flags.iter().map(|f| Flag::from(f.to_string())).collect()),
                AttributeValue::BodySection { section: Some(SectionPath::Full(MessageSection::Header)), data: Some(data), .. } | AttributeValue::Rfc822Header(Some(data)) => given.header = Some(data.to_vec()),
                AttributeValue::BodySection { section: None, data: Some(data), .. } | AttributeValue::Rfc822(Some(data)) => given.body = Some(data.to_vec()),
                AttributeValue::InternalDate(said) => given.received = jiff::fmt::strtime::parse("%d-%b-%Y %H:%M:%S %z", said.trim()).ok().and_then(|t| t.to_timestamp().ok()).map(jiff::Timestamp::as_second),
                AttributeValue::BodyStructure(structure) => {
                    let mut parts = Vec::new();
                    crate::search::parts_of(structure, &mut parts);
                    given.parts = Some(parts);
                }
                _ => {}
            }
        }
        Some(given)
    }

    pub fn flags(&self) -> impl Iterator<Item = Flag<'static>> {
        self.marks.iter().flatten().cloned()
    }

    /// Whether its flags were said at all.
    pub fn says_flags(&self) -> bool {
        self.marks.is_some()
    }
}

/// The answer to one command: what `read` makes of each response before the tagged one, one at a
/// time; none once that one said OK.
async fn answer<T, R>(session: &mut Session<T>, tag: &RequestId, limit: Duration, read: impl Fn(&Response<'_>) -> R) -> Result<Option<R>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let response = imap::within(limit, session.read_response()).await?.map_err(|e| SyncError::Network(e.to_string()))?;
    let Some(response) = response else { return Err(SyncError::Network("the server closed the connection before the end of its answer".into())) };
    if let Response::Done { tag: done, status, outcome } = response.parsed()
        && done == tag
    {
        let words = || outcome.information.as_deref().unwrap_or("refused, no reason given").to_string();
        return match status {
            Status::Ok => Ok(None),
            Status::No => Err(imap::server(async_imap::error::Error::No(words()))),
            _ => Err(imap::server(async_imap::error::Error::Bad(words()))),
        };
    }
    // `* BYE` says that the server ends the session: nothing it did not say yet will come.
    if let Response::Data { status: Status::Bye, outcome } = response.parsed() {
        return Err(SyncError::Network(format!("the server ended the session: {}", crate::server_words(outcome.information.as_deref().unwrap_or_default()))));
    }
    Ok(Some(read(response.parsed())))
}

async fn send<T>(session: &mut Session<T>, command: &str) -> Result<RequestId, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    imap::within(COMMAND, session.run_command(command)).await?.map_err(imap::server)
}

/// The messages a `fetch` gives, one at a time (`next`), to be read to their end.
pub(crate) struct Messages<'a, T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send> {
    session: &'a mut Session<T>,
    left: VecDeque<String>,
    query: String,
    limit: Duration,
    tag: Option<RequestId>,
}

impl<T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send> Messages<'_, T> {
    /// The next message; none only once the server said OK to every piece of the set.
    pub async fn next(&mut self) -> Result<Option<Given>, SyncError> {
        loop {
            let tag = match self.tag.take() {
                Some(tag) => tag,
                None => match self.left.pop_front() {
                    None => return Ok(None),
                    Some(set) => send(self.session, &format!("UID FETCH {set} {}", self.query)).await?,
                },
            };
            if let Some(given) = answer(self.session, &tag, self.limit, Given::of).await? {
                self.tag = Some(tag);
                if given.is_some() {
                    return Ok(given);
                }
            }
        }
    }
}

/// `UID FETCH <set> <query>`.
pub(crate) fn fetch<'a, T>(session: &'a mut Session<T>, set: &str, query: &str) -> Messages<'a, T>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    Messages { session, left: pieces(set), query: query.to_string(), limit: COMMAND, tag: None }
}

/// `fetch`, each message waited for up to `limit`: whole messages, on a slow connection.
pub(crate) fn fetch_within<'a, T>(limit: Duration, session: &'a mut Session<T>, set: &str, query: &str) -> Messages<'a, T>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    Messages { limit, ..fetch(session, set, query) }
}

/// `UID SEARCH <query>`: the UIDs found; an empty set is the server's own word.
pub(crate) async fn search<T>(session: &mut Session<T>, query: &str) -> Result<BTreeSet<u32>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let tag = send(session, &format!("UID SEARCH {query}")).await?;
    let mut found = BTreeSet::new();
    let uids = |response: &Response<'_>| if let Response::MailboxData(MailboxDatum::Search(uids)) = response { uids.clone() } else { Vec::new() };
    while let Some(uids) = answer(session, &tag, COMMAND, uids).await? {
        found.extend(uids);
    }
    Ok(found)
}

/// Those of `set` the folder still holds (`UID SEARCH UID <set>`).
pub(crate) async fn held<T>(session: &mut Session<T>, set: &str) -> Result<BTreeSet<u32>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let mut found = BTreeSet::new();
    for piece in pieces(set) {
        found.extend(search(session, &format!("UID {piece}")).await?);
    }
    Ok(found)
}

async fn done<T>(session: &mut Session<T>, command: &str) -> Result<(), SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let tag = send(session, command).await?;
    while answer(session, &tag, COMMAND, |_| ()).await?.is_some() {}
    Ok(())
}

/// `UID STORE <set> <change>`, made.
pub(crate) async fn store<T>(session: &mut Session<T>, set: &str, change: &str) -> Result<(), SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    for piece in pieces(set) {
        done(session, &format!("UID STORE {piece} {change}")).await?;
    }
    Ok(())
}

/// `UID EXPUNGE <set>`, made (UIDPLUS).
pub(crate) async fn expunge<T>(session: &mut Session<T>, set: &str) -> Result<(), SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    for piece in pieces(set) {
        done(session, &format!("UID EXPUNGE {piece}")).await?;
    }
    Ok(())
}

/// A folder as `LIST` names it.
pub(crate) struct Listed {
    pub attributes: Vec<NameAttribute<'static>>,
    pub delimiter: Option<String>,
    pub name: String,
}

/// `LIST "" "*"`: every folder.
pub(crate) async fn list<T>(session: &mut Session<T>) -> Result<Vec<Listed>, SyncError>
where
    T: AsyncRead + AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let tag = send(session, "LIST \"\" \"*\"").await?;
    let mut found = Vec::new();
    let folder = |response: &Response<'_>| {
        let Response::MailboxData(MailboxDatum::List(listed)) = response else { return None };
        Some(Listed {
            attributes: listed.name_attributes.iter().map(|a| a.clone().into_owned()).collect(),
            delimiter: listed.delimiter.as_deref().map(str::to_string),
            name: listed.name.to_string(),
        })
    };
    while let Some(listed) = answer(session, &tag, COMMAND, folder).await? {
        found.extend(listed);
    }
    Ok(found)
}

#[cfg(test)]
#[path = "asked_tests.rs"]
pub(crate) mod tests;
