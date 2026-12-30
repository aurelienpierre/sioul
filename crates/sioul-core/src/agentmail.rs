// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an AI agent asked of mail through `sioul mcp` (step 7 of the field
//! plan of 12 December 2026; docs/mcp.md, "Mail"): a message marked read or
//! unread, flagged or not, moved, archived, put in the trash, said spam or
//! not, given a topic; a draft deleted. An agent never does these itself:
//! they reach the person's mail servers, and every mail program that reads
//! them. Each ask is one line here, which Sioul's window takes and does as
//! it does the person's own act, through its own path
//! (`sioul_sync::mailbox::act`, `Draft::discard`, the topics' log), said
//! with Undo for ten seconds first. Never an unsubscribe: an agent's Spam
//! leaves no list, since unsubscribing is sending. Never a message gone for
//! good unless the ask says that door was open to agents (`Ask::Message`'s
//! `gone_for_good`).
//!
//! One line per ask in `$XDG_STATE_HOME/sioul/mcp/mail.jsonl`, this
//! computer's alone, never shared; stamped as the agents' journal is
//! (`changes::stamp_journal_in`), so that the window hears it at once. The
//! time of the newest ask the window took is kept beside (`mail.seen`), so
//! that what an agent asked while the window was closed is done, with Undo,
//! at its next start. Taken out after 30 days, as the agents' journal.

#[allow(unused_imports)]
use crate::files::Probe as _;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A message's state as agents read and change it (the table `message` of
/// `fields`): what the window's menu and buttons change of a message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageEdit {
    /// Read: its copy marked read (`\Seen`), as the menu's Mark read or unread.
    #[serde(default)]
    pub read: bool,
    /// Flagged to follow up (`\Flagged`), as the menu's Flag.
    #[serde(default)]
    pub flagged: bool,
    /// The folder its copy lies in, by its server's name ("INBOX", "Archive"); changed, the message moves there.
    #[serde(default)]
    pub folder: String,
    /// Said spam: in its address's junk folder, or flagged spam where it lies, as the window's Spam and Not spam say it.
    #[serde(default)]
    pub junk: bool,
    /// Legitimate, usurped or spam: three exclusive states of one message, as the card's one control says and changes them (`standing`).
    #[serde(default)]
    pub standing: String,
    /// Its topic, by its id ("" for none): the person's word on it, as the window's Topic… gives it.
    #[serde(default)]
    pub topic_id: String,
}

/// One act asked of a message, in the window's own words (`mail::act`):
/// read, unread, flag, unflag, archive, trash, junk, not-junk, not-spam,
/// move (into `target`, a folder's server name); forged (into `target`, the
/// address's folder for usurped mail, the word "It is forged"); genuine
/// (the word "It is genuine", out of that folder back to the inbox); topic
/// (`target` its id, "" for none).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    pub act: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
}

impl Act {
    pub fn of(act: &str, target: &str) -> Act {
        Act { act: act.to_string(), target: target.to_string() }
    }

    /// Whether it takes the message out of its folder (a move, the archive,
    /// the trash, the junk and back): done last, after its marks.
    pub fn moves(&self) -> bool {
        matches!(self.act.as_str(), "archive" | "trash" | "junk" | "not-junk" | "not-spam" | "move" | "forged" | "genuine")
    }
}

/// The acts the window takes from an agent, by their words.
pub const ACTS: &[&str] = &["read", "unread", "flag", "unflag", "archive", "trash", "junk", "not-junk", "not-spam", "move", "forged", "genuine", "topic"];

/// What an agent asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Ask {
    /// Acts on one message: its address's account, its file as the agent
    /// found it (the window finds it again by `uri` when it moved since),
    /// its address, the acts in the order they are done.
    Message {
        account: String,
        file: PathBuf,
        uri: String,
        acts: Vec<Act>,
        /// A message in the trash deleted for good: asked only where the
        /// person opened that door to agents; else "trash" on a message in
        /// the trash does nothing.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        gone_for_good: bool,
    },
    /// A draft deleted, by its id, as the window's Delete does it.
    Discard { draft: String },
    /// The person taken off the mailing list a message came from, as the
    /// Reader's "Unsubscribe" does it (one click, RFC 8058, or a message to
    /// the list, said with Undo for ten seconds first): asked only while the
    /// person gave agents the special permission "Unsubscribe from lists"
    /// (`agents::Protection::Unsubscribe`), which the window asks again
    /// before it does anything. Its message as in `Message`.
    Unsubscribe { account: String, file: PathBuf, uri: String },
    /// « Refresh everything », as its button does it (`app::refresh`), or one
    /// extension, by its id, as its card's Refresh does ("" everything):
    /// asked by an agent, or by `sioul refresh` and `sioul extensions
    /// refresh`. Not a mail's act, but asked and taken on the same line.
    /// Dropped when no window was there to take it: it asks everything again
    /// at its start.
    Refresh {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        extension: String,
    },
}

/// Two refreshes asked are this far apart at least (ms): each asks every server.
pub const REFRESH_APART_MS: i64 = 60_000;

/// One line: when it was asked (ms), the line the window says, what is asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub at: i64,
    pub line: String,
    pub ask: Ask,
}

/// Kept this long, then taken out by the window, as the agents' journal.
pub const KEPT_MS: i64 = crate::agentwrites::KEPT_MS;

pub fn path() -> PathBuf {
    crate::config::state_dir().join("mcp").join("mail.jsonl")
}

/// Where the window keeps the time of the newest ask it took.
pub fn seen_path() -> PathBuf {
    crate::config::state_dir().join("mcp").join("mail.seen")
}

/// An ask written, for the window to take: its line, then the agents'
/// journal's stamp (`changes::JOURNAL`), which the window's watcher hears.
pub fn note(asked: &Asked) -> Result<(), String> {
    note_in(&path(), &crate::changes::stamps_dir(), asked)
}

/// `note`, into the file `path`, stamping in `stamps`.
pub fn note_in(path: &Path, stamps: &Path, asked: &Asked) -> Result<(), String> {
    let line = serde_json::to_string(asked).map_err(|e| e.to_string())? + "\n";
    crate::filelock::with_lock(path, || crate::calls::append_private(path, &line))?;
    crate::changes::stamp_journal_in(stamps).map_err(|e| e.to_string())
}

/// A refresh asked of the window (`Ask::Refresh`) at `now_ms`; false, and
/// nothing asked, when the same was asked less than `REFRESH_APART_MS` ago.
pub fn ask_refresh(extension: &str, line: &str, now_ms: i64) -> Result<bool, String> {
    ask_refresh_in(&path(), &crate::changes::stamps_dir(), extension, line, now_ms)
}

/// `ask_refresh`, into the file `path`, stamping in `stamps`.
pub fn ask_refresh_in(path: &Path, stamps: &Path, extension: &str, line: &str, now_ms: i64) -> Result<bool, String> {
    let ask = Ask::Refresh { extension: extension.to_string() };
    if unseen(path, now_ms - REFRESH_APART_MS).iter().any(|a| a.ask == ask && a.at <= now_ms) {
        return Ok(false);
    }
    note_in(path, stamps, &Asked { at: now_ms, line: line.to_string(), ask }).map(|()| true)
}

/// What was asked since `offset` bytes, and the new offset; from the start
/// when the file is shorter (taken out meanwhile).
pub fn since(offset: u64) -> (Vec<Asked>, u64) {
    since_in(&path(), offset)
}

/// `since`, in the file `path`.
pub fn since_in(path: &Path, offset: u64) -> (Vec<Asked>, u64) {
    let Ok(text) = crate::files::read_to_string(path) else { return (Vec::new(), 0) };
    let len = text.len() as u64;
    let from = if offset > len { 0 } else { offset as usize };
    let added = text.get(from..).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    (added, len)
}

/// The asks of `journal` newer than `seen` (ms), oldest first: what an
/// agent asked while the window was not there to take it.
pub fn unseen(journal: &Path, seen: i64) -> Vec<Asked> {
    let Ok(text) = crate::files::read_to_string(journal) else { return Vec::new() };
    text.lines().filter_map(|l| serde_json::from_str::<Asked>(l).ok()).filter(|a| a.at > seen).collect()
}

/// What is older than `KEPT_MS` taken out; how many went.
pub fn trim(now_ms: i64) -> Result<usize, String> {
    crate::calls::rewrite_lines(&path(), |line| serde_json::from_str::<Asked>(line).is_ok_and(|a| now_ms - a.at > KEPT_MS))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ask written is read back as it was, from where the window stopped;
    /// what came while the window was closed is found from the newest it
    /// took; a line that does not read (cut, or a later Sioul's) is left out.
    #[test]
    fn an_ask_is_written_and_taken_once() {
        let dir = std::env::temp_dir().join(format!("sioul-agentmail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (journal, stamps) = (dir.join("mcp").join("mail.jsonl"), dir.join("changes"));
        let message = Asked {
            at: 1_000,
            line: "An AI agent changed “Lunch”: marked read, archived.".into(),
            ask: Ask::Message { account: "home".into(), file: PathBuf::from("/mail/home/cur/1.sioul:2,"), uri: "mid:lunch@example.org".into(), acts: vec![Act::of("read", ""), Act::of("archive", "")], gone_for_good: false },
        };
        note_in(&journal, &stamps, &message).unwrap();
        assert!(stamps.join(crate::changes::JOURNAL).exists(), "the window is told");
        let (first, offset) = since_in(&journal, 0);
        assert_eq!(first, [message.clone()]);
        let text = std::fs::read_to_string(&journal).unwrap();
        assert!(!text.contains("gone_for_good"), "said only when it is so: {text}");
        let discard = Asked { at: 2_000, line: "An AI agent deleted the draft “Hello”.".into(), ask: Ask::Discard { draft: "d1".into() } };
        note_in(&journal, &stamps, &discard).unwrap();
        std::fs::OpenOptions::new().append(true).open(&journal).and_then(|mut f| std::io::Write::write_all(&mut f, b"{\"at\":3000,\"cut")).unwrap();
        let (then, _) = since_in(&journal, offset);
        assert_eq!(then, [discard.clone()], "from where it stopped, the cut line left out");
        assert_eq!(unseen(&journal, 1_000), [discard], "what came after the newest taken");
        assert_eq!(since_in(&journal, u64::MAX).0.len(), 2, "a file shorter than the offset: read from its start");
        assert!(Act::of("move", "Banque").moves() && !Act::of("read", "").moves() && !Act::of("topic", "choir").moves());
        assert!(ACTS.iter().all(|a| !a.is_empty()));
        // Leaving a list (rule 4 of 15 December 2026): written and read back as asked, by its kind.
        let leave = Asked { at: 4_000, line: "An AI agent asked to take you off the list Choir news.".into(), ask: Ask::Unsubscribe { account: "home".into(), file: PathBuf::from("/mail/home/cur/5.sioul:2,S"), uri: "mid:list-1@example.org".into() } };
        note_in(&journal, &stamps, &leave).unwrap();
        assert!(std::fs::read_to_string(&journal).unwrap().contains("\"kind\":\"unsubscribe\""));
        assert_eq!(unseen(&journal, 2_000), [leave]);
        // A refresh: asked once a minute at most, each extension its own.
        let ask = |extension: &str, at: i64| ask_refresh_in(&journal, &stamps, extension, "Refreshing.", at).unwrap();
        assert!(ask("", 100_000) && !ask("", 130_000) && ask("school", 130_000) && !ask("school", 131_000) && ask("", 160_001));
        assert_eq!(unseen(&journal, 129_999).into_iter().map(|a| a.ask).collect::<Vec<_>>(), [Ask::Refresh { extension: "school".into() }, Ask::Refresh { extension: String::new() }]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
