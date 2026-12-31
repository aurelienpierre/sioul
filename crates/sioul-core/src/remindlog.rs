// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What was said of a reminder, on every device (docs/reminders.md, "What
//! was said of a reminder").
//!
//! A reminder is computed from its object on every device (`reminders`);
//! what is stored is what was *said* of one of its instances: told (a device
//! posted it where a person could see it), done (a person, an agent or a
//! rule said it needs no more attention), later (it comes due again at a
//! moment), and again (the earlier words taken back: Undo, an agent's "tell
//! it again").
//!
//! **The log** is built as the Porch's (`notices`): one append-only file per
//! device, `reminders/<device>.jsonl` in the notices' folder, which only
//! that device writes and the sharing carries with the notices' words:
//!
//! ```text
//! {"v":1,"at":<ms>,"ids":["<digest of an instance's id>"],"word":"told"}
//! {"v":1,"at":<ms>,"ids":["…"],"word":"later","until":<ms>,"by":"person"}
//! {"v":1,"at":<ms>,"ids":["…"],"word":"done","by":"agent"}
//! {"v":1,"at":<ms>,"ids":["…"],"word":"again"}
//! ```
//!
//! - **Ids are digests** (`notices::digest`), as in the told log: the file
//!   says nothing of what a reminder is about.
//! - **The newest word wins**, with one exception: a device's `told` never
//!   undoes a person's (or an agent's, or a rule's) `done`, nor a `later`
//!   whose moment has not come yet, whatever the clocks say (`Said::of`).
//! - **A line of an unknown version or an unknown word is skipped**, never
//!   fatal: a newer Sioul's words wait for this one to learn them.
//! - **Forgotten**: a device's own lines a week after the end of the
//!   instance they speak of (`ends`), else sixty days after they were said,
//!   as the older `reminded/` marks were (`say` forgets as it writes).
//! - **An older Sioul** never reads this folder: it keeps its own
//!   `reminded/` marks, and drops its copy of a notice told elsewhere
//!   through the told log, as before.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The log's folder, in the notices' folder (`notices::FOLDER`), so that it
/// travels with the notices' words.
pub const FOLDER: &str = "reminders";
/// The version of a line this Sioul writes and reads.
pub const VERSION: u32 = 1;
/// A line is forgotten this long after the end of its instance (ms).
const KEPT_AFTER_END_MS: i64 = 7 * 86_400_000;
/// A line whose instance's end is not known is forgotten this long after it was said (ms).
const KEPT_MS: i64 = 60 * 86_400_000;
/// How far ahead another device's clock is still followed by a word said
/// here after it (`Log::after_theirs`, ms).
const CLOCKS_APART_MS: i64 = 86_400_000;

/// A word said of an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Word {
    /// A device posted it where a person could see it.
    Told,
    /// It comes due again at a moment (`Line::until`).
    Later,
    /// It needs no more attention.
    Done,
    /// The earlier words taken back.
    Again,
}

impl Word {
    pub fn as_str(self) -> &'static str {
        match self {
            Word::Told => "told",
            Word::Later => "later",
            Word::Done => "done",
            Word::Again => "again",
        }
    }

    pub fn parse(word: &str) -> Option<Word> {
        [Word::Told, Word::Later, Word::Done, Word::Again].into_iter().find(|w| w.as_str() == word)
    }
}

/// Who said it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// The device itself: a notice posted, or no longer worth telling.
    #[default]
    Device,
    /// The person, in the window or on a notice.
    Person,
    /// An AI agent, through MCP.
    Agent,
    /// One of the person's rules.
    Rule,
}

impl By {
    pub fn as_str(self) -> &'static str {
        match self {
            By::Device => "device",
            By::Person => "person",
            By::Agent => "agent",
            By::Rule => "rule",
        }
    }
}

/// One line of a device's log, as read: its word as text, so that an
/// unknown one is skipped rather than failing the line's neighbours.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Line {
    v: u32,
    at: i64,
    ids: Vec<String>,
    word: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<By>,
    /// The end of the instance it speaks of (ms), for forgetting it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ends: Option<i64>,
}

/// The id an instance goes by in the log: a digest of its id.
pub fn digest(id: &str) -> String {
    crate::notices::digest(&format!("reminder:{id}"))
}

/// The log of this device, and where every device's lies: the handle a
/// writer and a reader are given (never a path read at use).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log {
    /// The log's folder: `<notices>/reminders`.
    pub folder: PathBuf,
    /// This device's name in the sharing ("this-device" before it shares).
    pub device: String,
}

impl Log {
    /// The log in the notices' folder `notices`, written as `device`.
    pub fn new(notices: &Path, device: &str) -> Log {
        Log { folder: notices.join(FOLDER), device: device.to_string() }
    }

    /// This device's own file.
    pub fn own_file(&self) -> PathBuf {
        self.folder.join(format!("{}.jsonl", crate::calls::file_safe(&self.device)))
    }

    /// A word said here of the instances `ids` (their ids, not yet
    /// digested), at `now_ms`: one line at the end of this device's file,
    /// its forgotten lines taken out first. `until` is a `later`'s moment
    /// (ms); `ends` the end of the instances (ms), for forgetting. Returns
    /// the line's time, to take it back (`unsay`): `now_ms`, or just after
    /// what the other devices said of them (`after_theirs`).
    pub fn say(&self, ids: &[String], word: Word, until: Option<i64>, by: By, ends: Option<i64>, now_ms: i64) -> Result<i64, String> {
        self.say_at(ids, word, until, by, ends, now_ms, now_ms)
    }

    /// The same, its line dated `at`, after another device's word dated ahead
    /// (`told`): what is old enough to be forgotten is still told by `now_ms`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn say_at(&self, ids: &[String], word: Word, until: Option<i64>, by: By, ends: Option<i64>, at: i64, now_ms: i64) -> Result<i64, String> {
        if ids.is_empty() {
            return Ok(0);
        }
        let at = if word == Word::Told { at } else { self.after_theirs(ids, at) };
        let path = self.own_file();
        crate::calls::rewrite_lines(&path, |kept| serde_json::from_str::<Line>(kept).is_ok_and(|l| forgotten(&l, now_ms)))?;
        let line = Line { v: VERSION, at, ids: ids.iter().map(|id| digest(id)).collect(), word: word.as_str().to_string(), until: until.filter(|_| word == Word::Later), by: (by != By::Device).then_some(by), ends };
        let text = serde_json::to_string(&line).map_err(|e| e.to_string())? + "\n";
        crate::filelock::with_lock(&path, || crate::calls::append_private(&path, &text))?;
        Ok(at)
    }

    /// When a word said now is written: now, or just after the newest word
    /// already here of these instances, from a device whose clock is ahead
    /// (a day at most). "Tell it again" said after a phone's `told` would
    /// else come before it, and change nothing.
    fn after_theirs(&self, ids: &[String], now_ms: i64) -> i64 {
        let said = self.read();
        let newest = ids.iter().filter_map(|id| said.by.get(&digest(id))).flatten().map(|state| state.at).filter(|at| *at - now_ms <= CLOCKS_APART_MS).max();
        newest.map_or(now_ms, |at| now_ms.max(at + 1))
    }

    /// This device's line said at `at` taken back (Undo of an agent's or a
    /// person's word). Whether a line went.
    pub fn unsay(&self, at: i64) -> Result<bool, String> {
        if at == 0 {
            return Ok(false);
        }
        Ok(crate::calls::rewrite_lines(&self.own_file(), |line| serde_json::from_str::<Line>(line).is_ok_and(|l| l.at == at))? > 0)
    }

    /// Every device's words, read together.
    pub fn read(&self) -> Said {
        Said::read(&self.folder)
    }
}

/// Whether a line is past keeping at `now_ms`.
fn forgotten(line: &Line, now_ms: i64) -> bool {
    match line.ends {
        Some(ends) => now_ms - ends > KEPT_AFTER_END_MS && now_ms - line.at > KEPT_AFTER_END_MS,
        None => now_ms - line.at > KEPT_MS,
    }
}

/// What was last said of one instance that still holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub word: Word,
    /// When it was said (ms).
    pub at: i64,
    /// A `later`'s moment (ms).
    pub until: Option<i64>,
    pub by: By,
    /// The device that said it.
    pub device: String,
}

/// Every device's words, by instance (its digest).
#[derive(Debug, Clone, Default)]
pub struct Said {
    by: BTreeMap<String, Vec<State>>,
}

impl Said {
    /// Every device's file in `folder`.
    pub fn read(folder: &Path) -> Said {
        let mut said = Said::default();
        for (device, path) in crate::calls::device_files(folder) {
            for line in crate::calls::read_lines::<Line>(&path) {
                let Some(word) = Word::parse(&line.word).filter(|_| line.v == VERSION) else { continue };
                for id in line.ids {
                    said.by.entry(id).or_default().push(State { word, at: line.at, until: line.until, by: line.by.unwrap_or_default(), device: device.clone() });
                }
            }
        }
        for words in said.by.values_mut() {
            words.sort_by_key(|s| s.at);
        }
        said
    }

    /// What holds of the instance `id` (its id, not digested): the words in
    /// the order they were said, the newest winning, except that a device's
    /// `told` never undoes a `done`, nor a `later` said for a moment the
    /// `told` came before. `again` takes the earlier words back, and is
    /// itself what holds until another word: a word was said, so an older
    /// mark of a device (`reminded/`) no longer counts. None: nothing said.
    pub fn of(&self, id: &str) -> Option<&State> {
        let mut holds: Option<&State> = None;
        for state in self.by.get(&digest(id)).into_iter().flatten() {
            holds = match (state.word, holds) {
                (Word::Told, Some(kept)) if kept.word == Word::Done => Some(kept),
                (Word::Told, Some(kept)) if kept.word == Word::Later && kept.until.is_none_or(|until| state.at < until) => Some(kept),
                _ => Some(state),
            };
        }
        holds
    }

    /// Whether the instance `id` should not come now (`now_ms`): told, done,
    /// or put off until a moment still to come. A `later` whose moment came
    /// lets it come once more.
    pub fn quiet(&self, id: &str, now_ms: i64) -> bool {
        self.of(id).is_some_and(|s| match s.word {
            Word::Told | Word::Done => true,
            Word::Later => s.until.is_some_and(|until| now_ms < until),
            Word::Again => false,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.by.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-remindlog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    const MIN: i64 = 60_000;
    const NOW: i64 = 1_800_000_000_000;

    /// The newest word wins, `again` clears, and a device's `told` never
    /// undoes a person's `done` or a `later` not come yet, with the two
    /// devices' clocks ten minutes apart both ways.
    #[test]
    fn the_newest_word_wins_but_told_never_undoes_done_or_later() {
        for skew in [-10 * MIN, 10 * MIN] {
            let dir = folder(&format!("words{}", skew.signum() + 1));
            let (desk, phone) = (Log::new(&dir, "desk"), Log::new(&dir, "phone"));
            let id = "asked:task-1:2026-12-20".to_string();
            assert!(desk.read().of(&id).is_none(), "nothing said");
            desk.say(std::slice::from_ref(&id), Word::Done, None, By::Person, None, NOW).unwrap();
            phone.say(std::slice::from_ref(&id), Word::Told, None, By::Device, None, NOW + skew).unwrap();
            let said = desk.read();
            assert_eq!(said.of(&id).map(|s| (s.word, s.by)), Some((Word::Done, By::Person)), "skew {skew}");
            assert!(said.quiet(&id, NOW));
            // Later, then told on another device before its moment: later holds.
            let id2 = "before:yoga:1".to_string();
            desk.say(std::slice::from_ref(&id2), Word::Later, Some(NOW + 10 * MIN), By::Person, None, NOW).unwrap();
            phone.say(std::slice::from_ref(&id2), Word::Told, None, By::Device, None, NOW + skew.min(5 * MIN)).unwrap();
            let said = desk.read();
            assert_eq!(said.of(&id2).map(|s| s.word), Some(Word::Later), "skew {skew}");
            assert!(said.quiet(&id2, NOW + 9 * MIN), "not yet");
            assert!(!said.quiet(&id2, NOW + 10 * MIN), "its moment came: once more");
            // Told after its moment: told.
            phone.say(std::slice::from_ref(&id2), Word::Told, None, By::Device, None, NOW + 11 * MIN).unwrap();
            assert_eq!(phone.read().of(&id2).map(|s| s.word), Some(Word::Told));
            // Again clears every earlier word, whoever said them.
            desk.say(std::slice::from_ref(&id), Word::Again, None, By::Agent, None, NOW + 20 * MIN).unwrap();
            assert_eq!(phone.read().of(&id).map(|s| s.word), Some(Word::Again));
            assert!(!phone.read().quiet(&id, NOW + 20 * MIN));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// "Tell it again" said after a word of a device whose clock is ahead
    /// takes that word back; a clock a week ahead is not followed.
    #[test]
    fn a_word_said_after_another_s_comes_after_it_whatever_their_clocks() {
        let dir = folder("clocks");
        let (desk, phone) = (Log::new(&dir, "desk"), Log::new(&dir, "phone"));
        let id = "asked:task-1:2026-12-20".to_string();
        phone.say(std::slice::from_ref(&id), Word::Told, None, By::Device, None, NOW + 10 * MIN).unwrap();
        let at = desk.say(std::slice::from_ref(&id), Word::Again, None, By::Agent, None, NOW).unwrap();
        assert_eq!(at, NOW + 10 * MIN + 1);
        assert_eq!(desk.read().of(&id).map(|s| s.word), Some(Word::Again));
        assert!(desk.unsay(at).unwrap());
        assert_eq!(desk.read().of(&id).map(|s| s.word), Some(Word::Told), "taken back by its time");
        let far = "asked:task-2:2026-12-20".to_string();
        phone.say(std::slice::from_ref(&far), Word::Told, None, By::Device, None, NOW + 7 * 86_400_000).unwrap();
        assert_eq!(desk.say(std::slice::from_ref(&far), Word::Done, None, By::Person, None, NOW).unwrap(), NOW);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// "Tell it again" and "later" said after a word of a device whose clock is hours ahead: told
    /// once each, never again at every look until the clock catches up.
    #[test]
    fn told_once_after_a_word_dated_ahead() {
        let dir = folder("ahead");
        let (desk, phone) = (Log::new(&dir, "desk"), Log::new(&dir, "phone"));
        let marks = dir.join("marks");
        let tells = |id: &String, now_ms: i64| crate::reminders::mark_told(&marks, &desk, id, None, now_ms / 1000);
        for (n, word) in [Word::Again, Word::Later].into_iter().enumerate() {
            let id = format!("asked:task-{n}:2026-12-20");
            phone.say(std::slice::from_ref(&id), Word::Told, None, By::Device, None, NOW + 120 * MIN).unwrap();
            desk.say(std::slice::from_ref(&id), word, Some(NOW + 10 * MIN), By::Person, None, NOW).unwrap();
            let told = (0..180).filter(|minute| tells(&id, NOW + minute * MIN)).count();
            assert_eq!(told, 1, "{word:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A line of an unknown version or an unknown word is skipped, its
    /// neighbours read; each device writes its own file alone; the file
    /// holds digests, never an id's words.
    #[test]
    fn unknown_lines_are_skipped_and_each_device_writes_its_own_file() {
        let dir = folder("unknown");
        let log = Log::new(&dir, "desk");
        let id = "wait:secret-task:1".to_string();
        log.say(std::slice::from_ref(&id), Word::Told, None, By::Device, None, NOW).unwrap();
        let file = log.own_file();
        let mut text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("secret-task"), "{text}");
        text.push_str(&format!("{{\"v\":2,\"at\":{},\"ids\":[\"{}\"],\"word\":\"done\"}}\n", NOW + 1, digest(&id)));
        text.push_str(&format!("{{\"v\":1,\"at\":{},\"ids\":[\"{}\"],\"word\":\"snoozed\"}}\n", NOW + 2, digest(&id)));
        text.push_str("not json\n");
        std::fs::write(&file, text).unwrap();
        assert_eq!(log.read().of(&id).map(|s| s.word), Some(Word::Told));
        Log::new(&dir, "phone").say(std::slice::from_ref(&id), Word::Done, None, By::Person, None, NOW + 3).unwrap();
        let names: Vec<String> = crate::calls::device_files(&log.folder).into_iter().map(|(d, _)| d).collect();
        assert_eq!(names, ["desk", "phone"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Lines are forgotten a week after their instance's end, else sixty
    /// days after they were said, as the next word is written; Undo takes
    /// one line back.
    #[test]
    fn lines_are_forgotten_after_their_end_and_undo_takes_one_back() {
        let dir = folder("forget");
        let log = Log::new(&dir, "desk");
        let (old, kept, unknown) = ("a".to_string(), "b".to_string(), "c".to_string());
        log.say(std::slice::from_ref(&old), Word::Told, None, By::Device, Some(NOW), NOW).unwrap();
        log.say(std::slice::from_ref(&kept), Word::Told, None, By::Device, Some(NOW + 30 * 86_400_000), NOW).unwrap();
        log.say(std::slice::from_ref(&unknown), Word::Told, None, By::Device, None, NOW).unwrap();
        let later = NOW + 8 * 86_400_000;
        let at = log.say(&["d".to_string()], Word::Done, None, By::Agent, None, later).unwrap();
        let said = log.read();
        assert!(said.of(&old).is_none(), "a week after its end");
        assert!(said.of(&kept).is_some() && said.of(&unknown).is_some());
        assert!(log.unsay(at).unwrap());
        assert!(log.read().of("d").is_none());
        log.say(&["e".to_string()], Word::Told, None, By::Device, None, NOW + 61 * 86_400_000).unwrap();
        assert!(log.read().of(&unknown).is_none(), "sixty days");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
