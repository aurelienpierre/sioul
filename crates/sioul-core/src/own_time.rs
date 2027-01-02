// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Your own time around a meeting with others (the unified agenda's decision
//! 18, part 4): the time kept before and after it, what it costs and gives
//! back, your reminder for it, whether it counts as time for you
//! (`for_you`), and your categories for it (any event that may not take
//! them, `event_categories`), kept in a file of yours by the event's
//! UID (`$XDG_DATA_HOME/sioul/own-time.toml`), never in the meeting's own
//! file: its server tells every guest of any change to it (RFC 6638), so no
//! writer of Sioul's writes into it any more (`agenda::may_change`).
//!
//! Read in the one expander of every event (`agenda::file_occurrences_as`),
//! so the plan, quiet time, the reminders, the home card, the agenda and
//! "Leave at" all follow it; for an event it has, this file wins over the
//! lines an older Sioul wrote into the meeting (read until then). Read with a
//! default: no file, or one that does not read, changes nothing. The file
//! travels with the sharing's time part as a store of its own (sync
//! share.rs), each event's entry whole; a Sioul that does not know the
//! store keeps its changes waiting, writes nothing and takes nothing out.
//! Whole means that two devices changing two fields of one entry, or saying
//! words for two times of one series, before they exchange keep the later
//! entry alone (review 39 R39-10): on one device every write changes its
//! field on the entry as the file holds it under its lock (`update`).

use crate::demands::{Demands, Margins};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The file's name, in Sioul's data folder.
pub const FILE: &str = "own-time.toml";

/// Your own time around one meeting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    /// Minutes kept before and after it.
    #[serde(default)]
    pub before: u32,
    #[serde(default)]
    pub after: u32,
    /// What it costs and gives back, as you rate them; none unsaid.
    #[serde(default, skip_serializing_if = "is_unsaid")]
    pub demands: Demands,
    /// Your reminder before it, as `reminders::REMIND` says it: "" as usual, "NONE", "15".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub remind: String,
    /// It counts as time for you (`for_you`, the owner's decision of 13
    /// December 2026): kept here for a meeting with others, never written
    /// into the meeting. An older Sioul passes it over, and writes this
    /// meeting's entry again without it when it changes the time kept around
    /// it: the mark is then lost for that meeting, on every device.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_you: bool,
    /// Your usual reminder rings (« Sonner », `HOW=RING` on `X-SIOUL-REMIND`),
    /// kept here since the meeting's own line is never written into it. An
    /// older Sioul passes it over, and drops it when it writes this entry again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remind_rings: bool,
    /// Your further reminders on it, each as its line says it
    /// (`X-SIOUL-ALSO-REMIND;HOW=TELL:PT1H`, `ownremind`), kept here for the
    /// same reason; a line not understood is kept as it is. An older Sioul
    /// passes them over, as `remind_rings`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Your categories for it (`event_categories`, the event card's part 8):
    /// for a meeting with others, an event of a calendar you only read, or a
    /// Google calendar's, never written into the event. Read over the
    /// event's own. An older Sioul passes them over, and drops them when it
    /// writes this entry again (the time kept around that same meeting).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// What it is for, said on its card (16u, 22 December 2026): "work",
    /// "admin", "leisure" or several ("admin+leisure", `areas::Area::id`);
    /// "" as its agenda says. Kept here for any event, yours too: what an
    /// event is for is your own word, never written into the event, which
    /// others sharing its agenda read. A Sioul older than 0.6.0 passes it
    /// over, and writes the whole file back without it whenever it writes
    /// any entry (the time kept around any meeting, any event's categories):
    /// every event then loses its own area, and the sharing carries the loss.
    /// Until every device (and any MCP server still running an older
    /// program) runs 0.6.0, it may be lost so; from 0.6.0 on, `other` keeps
    /// what a later version adds.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub area: String,
    /// What it needs (« Ce qu'il faut », shared supplies B1), each as its
    /// line says it (« 250 g Beurre doux »): for an event that may not be
    /// written (a meeting with others, a calendar only read, a Google
    /// calendar), never in the event. Read over the event's own. A Sioul of
    /// 0.6.0 without it keeps it as it is (`other`); an older one drops it
    /// when it writes the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// What there is to pay for it (« À payer », `pay`), each as its line says
    /// it (`X-SIOUL-PAY;…:2.10`): kept here as its needs are, and for the same
    /// events. A line not understood is kept as it is; a Sioul without it
    /// keeps it too (`other`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pays: Vec<String>,
    /// Self-care or chore (« Corvée ou soin de soi », card-unity step 7, 24
    /// December 2026): "care", "chore", "" unsaid; for an event that does not
    /// repeat. Kept here for any event, as its area: your own word, never
    /// written into the event, which others sharing its agenda read. It
    /// binds nothing: « Soin de soi » does not make the event time for you
    /// (`for_you`); a rule can. A Sioul of 0.6.0 without it keeps it as it is
    /// (`other`); an older one drops it when it writes the file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub meaning: String,
    /// A repeating event's word for each of its times said (`Occurrence::rid`),
    /// as a task that comes back says it for one turn: a time not said has
    /// none. `meaning_on = { "20261110T100000Z" = "care" }`. Kept and dropped
    /// as `meaning`; a shape this version does not read is kept as it is.
    #[serde(default, skip_serializing_if = "MeaningOn::is_empty")]
    pub meaning_on: MeaningOn,
    /// What a later version of Sioul writes in an entry, kept as it is and
    /// written back unchanged (`later::Later`, review 6 R6-1).
    #[serde(flatten)]
    pub other: crate::later::Later,
}

/// A repeating event's self-care or chore by its times (`Own::meaning_on`, review 38 R38-2
/// and R38-5): each time's word by its rid, as `Occurrence::rid` says it ("20261110T100000Z",
/// "20261110"), so that saying one time's word never takes another's. Read leniently, never
/// failing the file: a time whose word is not text, or a shape a later Sioul writes, is kept
/// as it is and written back; the first builds' `{ rid, meaning }` reads as that one time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeaningOn {
    /// "care" or "chore", by the time's rid.
    pub times: BTreeMap<String, String>,
    /// What does not read as a time's word, kept as it was.
    other: Option<toml::Value>,
}

// `Own` compares whole (`Eq`): as `later::Later`, only another program would write a float
// that is not a number there.
impl Eq for MeaningOn {}

impl MeaningOn {
    pub fn is_empty(&self) -> bool {
        self.times.is_empty() && self.other.is_none()
    }

    /// The times said, each with its word.
    pub fn of(times: BTreeMap<String, String>) -> MeaningOn {
        MeaningOn { times, other: None }
    }

    fn read(value: toml::Value) -> MeaningOn {
        let toml::Value::Table(table) = value else { return MeaningOn { times: BTreeMap::new(), other: Some(value) } };
        // The first builds of 0.6.0 kept one time: `{ rid = "…", meaning = "…" }`.
        if let (2, Some(toml::Value::String(rid)), Some(toml::Value::String(word))) = (table.len(), table.get("rid"), table.get("meaning")) {
            return MeaningOn::of(BTreeMap::from([(rid.clone(), word.clone())]));
        }
        let (mut times, mut other) = (BTreeMap::new(), toml::Table::new());
        for (rid, word) in table {
            match word {
                toml::Value::String(word) => {
                    times.insert(rid, word);
                }
                kept => {
                    other.insert(rid, kept);
                }
            }
        }
        MeaningOn { times, other: (!other.is_empty()).then_some(toml::Value::Table(other)) }
    }

    fn value(&self) -> toml::Value {
        match &self.other {
            Some(toml::Value::Table(kept)) => {
                let mut table = kept.clone();
                table.extend(self.times.iter().map(|(rid, word)| (rid.clone(), toml::Value::String(word.clone()))));
                toml::Value::Table(table)
            }
            Some(kept) if self.times.is_empty() => kept.clone(),
            _ => toml::Value::Table(self.times.iter().map(|(rid, word)| (rid.clone(), toml::Value::String(word.clone()))).collect()),
        }
    }
}

impl Serialize for MeaningOn {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.value().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for MeaningOn {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<MeaningOn, D::Error> {
        toml::Value::deserialize(deserializer).map(MeaningOn::read)
    }
}

/// A meaning as written: "care", "chore", or "" for anything else (unsaid).
pub fn meaning_word(word: &str) -> &'static str {
    crate::tasks::Meaning::parse(word).word()
}

fn is_unsaid(demands: &Demands) -> bool {
    *demands == Demands::default()
}

impl Own {
    /// Your own time around a meeting as its form says it (`edit`); your own
    /// reminders the form does not say (`None`: an older window, an agent)
    /// kept as `kept`, the entry it had, holds them.
    pub fn of_edit(edit: &crate::agenda::EventEdit, kept: Option<&Own>) -> Own {
        Own {
            before: edit.margins.before,
            after: edit.margins.after,
            demands: edit.demands,
            remind: edit.remind.clone(),
            for_you: edit.for_you,
            remind_rings: edit.remind_rings.or_else(|| kept.map(|k| k.remind_rings)).unwrap_or_default(),
            also: match &edit.also_remind {
                Some(list) => list.iter().filter_map(|own| own.bounded()).map(|own| own.line()).collect(),
                None => kept.map(|k| k.also.clone()).unwrap_or_default(),
            },
            // The form does not say them: those kept stay.
            categories: kept.map(|k| k.categories.clone()).unwrap_or_default(),
            area: kept.map(|k| k.area.clone()).unwrap_or_default(),
            needs: kept.map(|k| k.needs.clone()).unwrap_or_default(),
            pays: kept.map(|k| k.pays.clone()).unwrap_or_default(),
            meaning: kept.map(|k| k.meaning.clone()).unwrap_or_default(),
            meaning_on: kept.map(|k| k.meaning_on.clone()).unwrap_or_default(),
            other: kept.map(|k| k.other.clone()).unwrap_or_default(),
        }
    }

    /// Self-care or chore for one time of the event (`rid`, "" for an event that
    /// does not repeat): a repeating event's said for that time alone, else unsaid.
    pub fn meaning_for(&self, recurring: bool, rid: &str) -> &'static str {
        if !recurring {
            return meaning_word(&self.meaning);
        }
        if rid.is_empty() {
            return "";
        }
        self.meaning_on.times.get(rid).map_or("", |word| meaning_word(word))
    }

    /// The entry with self-care or chore said for one time (`rid`) of a repeating
    /// event, or for the event itself (`recurring` false); "" takes it away, a later
    /// Sioul's word for that time too. The other times' words stay as they are (review
    /// 38 R38-5). A repeating event whose times a later Sioul wrote in a shape this one
    /// does not know (not a table) is refused, `LATER_MEANING`: saying one time here
    /// would replace them all (review 39 R39-1).
    pub fn with_meaning(&self, recurring: bool, rid: &str, word: &str) -> Result<Own, String> {
        let word = meaning_word(word).to_string();
        let mut next = self.clone();
        if recurring {
            if rid.is_empty() {
                return Ok(next);
            }
            if next.meaning_on.other.as_ref().is_some_and(|kept| !kept.is_table()) {
                return Err(LATER_MEANING.into());
            }
            if word.is_empty() {
                next.meaning_on.times.remove(rid);
                if let Some(toml::Value::Table(kept)) = next.meaning_on.other.as_mut() {
                    kept.remove(rid);
                    if kept.is_empty() {
                        next.meaning_on.other = None;
                    }
                }
            } else {
                next.meaning_on.times.insert(rid.to_string(), word);
            }
        } else {
            next.meaning = word;
        }
        Ok(next)
    }

    /// Whether it holds your categories or your area alone (or what a later
    /// version keeps): no time of yours said around it.
    pub fn categories_only(&self) -> bool {
        Own { categories: Vec::new(), area: String::new(), needs: Vec::new(), pays: Vec::new(), meaning: String::new(), meaning_on: MeaningOn::default(), other: crate::later::Later::default(), ..self.clone() } == Own::default()
    }

    /// What there is to pay for it, each line that reads.
    pub fn to_pay(&self) -> Vec<crate::pay::Pay> {
        self.pays.iter().filter_map(|line| crate::pay::of_line(line)).collect()
    }

    /// The entry with these sums, a line a later Sioul wrote kept as it is.
    #[must_use]
    pub fn with_pays(mut self, pays: &[crate::pay::Pay]) -> Own {
        self.pays.retain(|line| crate::pay::of_line(line).is_none());
        self.pays.extend(crate::pay::all_cleaned(pays).iter().map(crate::pay::Pay::line));
        self
    }

    pub fn margins(&self) -> Margins {
        Margins { before: self.before, after: self.after }
    }
}

/// What `Own::with_meaning` answers for a repeating event whose times a later Sioul wrote in
/// another shape: nothing written (review 39 R39-1).
pub const LATER_MEANING: &str = "A later version of Sioul wrote this event's self-care or chore in a form this one does not read: nothing was written. Say it on the device that runs the later version.";

/// The whole file: each meeting's own time by its UID.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnTime {
    #[serde(default, rename = "event")]
    pub events: BTreeMap<String, Own>,
    /// What a later version writes beside the entries, kept as it is.
    #[serde(flatten)]
    pub other: crate::later::Later,
}

/// Where it is kept.
pub fn default_path() -> PathBuf {
    crate::config::data_dir().join(FILE)
}

/// The file as it is; empty when there is none, or it does not read. A reader's: a
/// writer reads it with `load_to_write`, which never takes a file it cannot read for none.
pub fn load(path: &Path) -> OwnTime {
    crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
}

/// The file as it is, for a write over it: empty when there is none; an error when it is
/// there and does not read (or cannot be read), so that the write that follows never
/// replaces every other event's entry with one (review 38 R38-2; `filelock::load_to_write`).
fn load_to_write(path: &Path) -> Result<OwnTime, String> {
    crate::filelock::load_to_write(path)
}

/// Whether the file may be written now: missing, or reading (`load_to_write`), for a caller
/// that writes something else first and must refuse before it (MCP's `update_event`, which
/// writes the event's file, then this one: review 39 R39-3).
pub fn writable(path: &Path) -> Result<(), String> {
    load_to_write(path).map(drop)
}

/// This process's writes of the file (`set`): a write here is never read stale.
static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What says the file changed: this process's writes, and the file's time (to
/// the nanosecond), size and identity (`filelock::identity`: its inode and
/// change time; on Windows its file number and change time, where it had
/// none until 6 December 2026). Each write replaces the file, a new one: two
/// writes by another program within one tick of the clock still differ
/// (review of part 4, later 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    writes: u64,
    modified: Option<std::time::SystemTime>,
    len: u64,
    identity: (u64, i128),
}

fn stamp_of(path: &Path, meta: Option<&crate::files::Metadata>) -> Stamp {
    let identity = meta.map_or((0, 0), |meta| crate::filelock::identity(path, meta));
    Stamp { writes: WRITES.load(std::sync::atomic::Ordering::SeqCst), modified: meta.and_then(|m| m.modified().ok()), len: meta.map_or(0, crate::files::Metadata::len), identity }
}

/// Each event's own needs (`EventRef::own_needs`) and sums to pay (`own_pays`) from the person's own file
/// as it is now, read here (a loader's thread): what a card shows without
/// reading a file (review 27 R27-8).
pub fn fill_own_needs(events: &mut [crate::agenda::EventRef]) {
    let own = load(&default_path());
    for event in events.iter_mut() {
        event.own_pays = own.events.get(&event.uid).map(Own::to_pay).unwrap_or_default();
        event.own_needs = own.events.get(&event.uid).map(|mine| mine.needs.iter().filter_map(|n| crate::supplyneeds::parse(n)).collect()).unwrap_or_default();
    }
}

/// The file as it is now, read again only when it changed (`Stamp`): the
/// expander asks it once per calendar file, a stat each time.
pub fn current() -> Arc<OwnTime> {
    current_at(&default_path())
}

fn current_at(path: &Path) -> Arc<OwnTime> {
    type Seen = Option<(PathBuf, Stamp, Arc<OwnTime>)>;
    static SEEN: Mutex<Seen> = Mutex::new(None);
    let meta = crate::files::metadata(path).ok();
    let stamp = stamp_of(path, meta.as_ref());
    let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((was, at, own)) = seen.as_ref()
        && was == path
        && *at == stamp
    {
        return Arc::clone(own);
    }
    let own = Arc::new(if meta.is_some() { load(path) } else { OwnTime::default() });
    *seen = Some((path.to_path_buf(), stamp, Arc::clone(&own)));
    own
}

/// `uid`'s own time set to `own` (None takes it out), under the file's lock,
/// over the file as it is then; written only when it changes, its bytes on
/// the disk before its name; never over a file that does not read (an error,
/// nothing written). Returns whether it changed.
pub fn set(path: &Path, uid: &str, own: Option<Own>) -> Result<bool, String> {
    update(path, uid, |_| own).map(|(_, written)| written)
}

/// `uid`'s own time changed by `change` from the entry as the file holds it under its lock
/// (None: it has none; `change` returning None takes it out), so that a change of one field
/// never puts back another field as an earlier read had it (review 38 R38-9): written as
/// `set` writes. Returns the entry as it was, and whether it changed.
pub fn update(path: &Path, uid: &str, change: impl FnOnce(Option<&Own>) -> Option<Own>) -> Result<(Option<Own>, bool), String> {
    try_update(path, uid, |was| Ok(change(was)))
}

/// `update` whose change may refuse (`Err`): nothing written then, its error given back
/// (a later Sioul's word, `Own::with_meaning`).
pub fn try_update(path: &Path, uid: &str, change: impl FnOnce(Option<&Own>) -> Result<Option<Own>, String>) -> Result<(Option<Own>, bool), String> {
    let (was, written) = set_locked(path, uid, change)?;
    // The agenda's expander and the plan read this file, and the meeting's card
    // shows it: said as a calendar's item, the meeting named (an agent's
    // `update_event` of a meeting's own time wrote nothing else, and nothing
    // showed it: the review of live-refresh-2, 14 December 2026).
    if written {
        crate::changes::said_of(crate::changes::Kind::Calendars, &[uid.to_string()]);
    }
    Ok((was, written))
}

/// `update`'s write, under the file's lock: the entry as it was, and whether it changed.
fn set_locked(path: &Path, uid: &str, change: impl FnOnce(Option<&Own>) -> Result<Option<Own>, String>) -> Result<(Option<Own>, bool), String> {
    crate::filelock::with_lock(path, || {
        let mut all = load_to_write(path)?;
        let before = all.clone();
        let was = all.events.get(uid).cloned();
        match change(was.as_ref())? {
            Some(own) => {
                all.events.insert(uid.to_string(), own);
            }
            None => {
                all.events.remove(uid);
            }
        }
        if all == before {
            return Ok((was, false));
        }
        let text = toml::to_string(&all).map_err(|e| e.to_string())?;
        if let Some(folder) = path.parent() {
            crate::files::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let bytes = format!("# Your own time around meetings with others, by their UID (docs/client.md): kept here, never in the meeting.\n{text}");
        crate::filelock::replace(path, bytes.as_bytes()).map_err(|e| e.to_string())?;
        WRITES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok((was, true))
    })
}

/// Each occurrence of a meeting with others whose event this file has: its
/// margins, its costs and gain, and your reminder, as you set them here (this
/// file wins). An event that is no meeting (its guests taken out elsewhere)
/// reads its own lines again, which its form writes (review of part 4, later 4).
pub fn apply(occurrences: &mut [crate::agenda::Occurrence], own: &OwnTime) {
    if own.events.is_empty() {
        return;
    }
    for o in occurrences.iter_mut() {
        let Some(mine) = own.events.get(&o.uid) else { continue };
        // Your categories, over the event's, whatever the event (`event_categories`).
        if !mine.categories.is_empty() {
            o.categories = mine.categories.clone();
        }
        // Your area for it, over its agenda's (16u): for work alone, it follows the work hours.
        if let Some(area) = crate::areas::Area::parse(&mine.area).filter(|a| !a.is_empty()) {
            o.area = area.id();
            o.work = area == crate::areas::Area::WORK;
            // An agenda kept outside work says so of its events; one said for
            // work (alone or with more) no longer is (review 6, R6-10).
            o.outside_work &= !area.work;
        }
        // Self-care or chore, your own word for it (card-unity step 7): for its time, when it repeats.
        o.meaning = mine.meaning_for(o.recurring, &o.rid).to_string();
        // What there is to pay for it, yours where the event may not say it.
        if !mine.pays.is_empty() {
            o.to_pay = mine.to_pay();
        }
        // An entry of categories alone says nothing of the time around it.
        if o.with_others && !mine.categories_only() {
            o.margins = mine.margins();
            o.demands = mine.demands;
            o.remind = mine.remind.clone();
            o.for_you = mine.for_you;
            // Your own reminders on it, kept here: never in the meeting's file.
            o.remind_rings = mine.remind_rings;
            o.also = mine.also.iter().filter_map(|line| crate::ownremind::from_line(line)).collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Set, read back, written only when it changes, taken out; a file that
    /// does not read is none.
    #[test]
    fn own_time_is_kept_by_uid_and_written_only_when_it_changes() {
        let dir = std::env::temp_dir().join(format!("sioul-own-time-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE);
        let own = Own { before: 15, after: 10, remind: "30".into(), ..Own::default() };
        assert!(set(&path, "board-1", Some(own.clone())).unwrap());
        assert!(!set(&path, "board-1", Some(own.clone())).unwrap(), "the same again: nothing written");
        assert_eq!(load(&path).events.get("board-1"), Some(&own));
        let meeting = |uid: &str| crate::agenda::Occurrence { uid: uid.into(), margins: Margins { before: 5, after: 0 }, remind: "NONE".into(), with_others: true, ..Default::default() };
        let mut seen = vec![meeting("board-1"), meeting("other"), crate::agenda::Occurrence { with_others: false, ..meeting("board-1") }];
        apply(&mut seen, &load(&path));
        assert_eq!((seen[0].margins, seen[0].remind.as_str()), (Margins { before: 15, after: 10 }, "30"), "this file wins");
        assert_eq!(seen[1].margins, Margins { before: 5, after: 0 }, "the others as their files say");
        assert_eq!((seen[2].margins, seen[2].remind.as_str()), (Margins { before: 5, after: 0 }, "NONE"), "no meeting any more: its own lines (later 4)");
        // Counting as time for you: kept here, read over the meeting's (13 December 2026).
        assert!(!seen[0].for_you);
        assert!(set(&path, "board-1", Some(Own { for_you: true, ..own.clone() })).unwrap());
        assert!(std::fs::read_to_string(&path).unwrap().contains("for_you = true"));
        let mut seen = vec![meeting("board-1"), meeting("other")];
        apply(&mut seen, &load(&path));
        assert!(seen[0].for_you && !seen[1].for_you);
        // An older Sioul's file, without the mark: none, and nothing else lost.
        assert_eq!(toml::from_str::<OwnTime>("[event.old]\nbefore = 10\n").unwrap().events["old"], Own { before: 10, ..Own::default() });
        assert!(set(&path, "board-1", None).unwrap());
        assert!(load(&path).events.is_empty());
        std::fs::write(&path, "not toml = [").unwrap();
        assert!(load(&path).events.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An event's area said on its card (16u): read over its agenda's, for any
    /// event, a meeting's time around it left as its own file says; work alone
    /// follows the work hours; an area alone is no time of yours; older files read.
    #[test]
    fn an_events_own_area_is_read_over_its_agendas() {
        use crate::agenda::Occurrence;
        let mut own = OwnTime::default();
        own.events.insert("dentist".into(), Own { area: "admin".into(), ..Own::default() });
        own.events.insert("standup".into(), Own { area: "travail".into(), ..Own::default() });
        own.events.insert("board".into(), Own { area: "leisure".into(), ..Own::default() });
        let mut found = vec![
            Occurrence { uid: "dentist".into(), work: true, ..Occurrence::default() },
            Occurrence { uid: "standup".into(), ..Occurrence::default() },
            Occurrence { uid: "board".into(), with_others: true, margins: crate::demands::Margins { before: 10, after: 0 }, ..Occurrence::default() },
            Occurrence { uid: "plain".into(), work: true, ..Occurrence::default() },
        ];
        apply(&mut found, &own);
        let said: Vec<(&str, bool)> = found.iter().map(|o| (o.area.as_str(), o.work)).collect();
        assert_eq!(said, [("admin", false), ("work", true), ("leisure", false), ("", true)], "its own, else its agenda's");
        assert_eq!(found[2].margins.before, 10, "an area alone says nothing of a meeting's time around it");
        assert!(Own { area: "admin".into(), ..Own::default() }.categories_only());
        assert_eq!(toml::from_str::<OwnTime>("[event.old]\nbefore = 10\n").unwrap().events["old"].area, "", "an older file reads");
        // The form keeps it, as it keeps the categories it does not say.
        let kept = Own { area: "admin".into(), ..Own::default() };
        assert_eq!(Own::of_edit(&crate::agenda::EventEdit::default(), Some(&kept)).area, "admin");
        // An agenda kept outside work: an event of it said for work is no longer (R6-10).
        let mut own = OwnTime::default();
        own.events.insert("late".into(), Own { area: "work+admin".into(), ..Own::default() });
        own.events.insert("still".into(), Own { area: "leisure".into(), ..Own::default() });
        let mut found = vec![Occurrence { uid: "late".into(), outside_work: true, ..Occurrence::default() }, Occurrence { uid: "still".into(), outside_work: true, ..Occurrence::default() }];
        apply(&mut found, &own);
        assert_eq!((found[0].outside_work, found[1].outside_work), (false, true));
    }

    /// Self-care or chore said on an event's card (card-unity step 7): kept in
    /// the person's own file, read back, left out while unsaid; a repeating
    /// event's said for one time does not reach the next; an older file reads;
    /// an entry of it alone says nothing of a meeting's time around it.
    #[test]
    fn an_events_meaning_is_kept_for_it_or_for_one_time() {
        use crate::agenda::Occurrence;
        let dir = std::env::temp_dir().join(format!("sioul-own-time-meaning-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE);
        let once = Own::default().with_meaning(false, "", "self-care").unwrap();
        assert_eq!(once.meaning, "care", "said as Sioul writes it");
        assert!(set(&path, "swim", Some(once.clone())).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("meaning = \"care\"") && !text.contains("meaning_on"), "{text}");
        assert_eq!(load(&path).events["swim"], once, "read back");
        assert!(Own::default().with_meaning(false, "", "chore").unwrap().with_meaning(false, "", "").unwrap() == Own::default(), "unsaid: nothing kept");
        // A repeating event: one time says it, the next does not hear of it.
        let weekly = Own::default().with_meaning(true, "20261110T100000Z", "care").unwrap();
        assert_eq!((weekly.meaning_for(true, "20261110T100000Z"), weekly.meaning_for(true, "20261117T100000Z"), weekly.meaning.as_str()), ("care", "", ""));
        assert!(set(&path, "yoga", Some(weekly.clone())).unwrap());
        let mut seen = vec![
            Occurrence { uid: "yoga".into(), recurring: true, rid: "20261110T100000Z".into(), ..Occurrence::default() },
            Occurrence { uid: "yoga".into(), recurring: true, rid: "20261117T100000Z".into(), ..Occurrence::default() },
            Occurrence { uid: "swim".into(), ..Occurrence::default() },
            Occurrence { uid: "board".into(), with_others: true, margins: Margins { before: 10, after: 0 }, ..Occurrence::default() },
        ];
        assert!(set(&path, "board", Some(Own::default().with_meaning(false, "", "chore").unwrap())).unwrap());
        apply(&mut seen, &load(&path));
        let said: Vec<&str> = seen.iter().map(|o| o.meaning.as_str()).collect();
        assert_eq!(said, ["care", "", "care", "chore"]);
        assert_eq!(seen[3].margins.before, 10, "a meaning alone says nothing of a meeting's time around it");
        assert!(!seen[2].for_you, "« Soin de soi » binds nothing: not time for you");
        // Another time said, then taken away: the first time's word stays (review 38 R38-5:
        // a second time said no longer takes the first's).
        let other = weekly.with_meaning(true, "20261117T100000Z", "").unwrap();
        assert_eq!(other.meaning_on, weekly.meaning_on);
        let both = weekly.with_meaning(true, "20261117T100000Z", "chore").unwrap();
        assert_eq!((both.meaning_for(true, "20261110T100000Z"), both.meaning_for(true, "20261117T100000Z")), ("care", "chore"));
        assert_eq!(both.with_meaning(true, "20261117T100000Z", "").unwrap().meaning_on, weekly.meaning_on);
        assert!(weekly.with_meaning(true, "20261110T100000Z", "").unwrap().meaning_on.is_empty());
        assert_eq!(weekly.with_meaning(true, "", "chore").unwrap(), weekly, "no time: nothing said");
        assert!(set(&path, "yoga", Some(both.clone())).unwrap());
        assert!(std::fs::read_to_string(&path).unwrap().contains("20261117T100000Z = \"chore\""), "a map by rid");
        assert_eq!(load(&path).events["yoga"], both);
        assert!(set(&path, "yoga", Some(weekly.clone())).unwrap());
        // The form keeps it, as it keeps the area.
        assert_eq!(Own::of_edit(&crate::agenda::EventEdit::default(), Some(&weekly)).meaning_on, weekly.meaning_on);
        // An older file reads; a file with it reads in a version that keeps what it does not know.
        assert_eq!(toml::from_str::<OwnTime>("[event.old]\nbefore = 10\n").unwrap().events["old"].meaning, "");
        let later = toml::from_str::<OwnTime>("[event.yoga]\nmeaning_on = { 20261110 = \"chore\" }\nmood = \"calm\"\n").unwrap();
        assert_eq!(later.events["yoga"].meaning_for(true, "20261110"), "chore");
        assert!(later.events["yoga"].other.0.contains_key("mood"));
        // The first builds' one time, `{ rid, meaning }`, reads as that time.
        let first = toml::from_str::<OwnTime>("[event.yoga]\nmeaning_on = { rid = \"20261110\", meaning = \"chore\" }\n").unwrap();
        assert_eq!(first.events["yoga"].meaning_for(true, "20261110"), "chore");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 38 R38-2: a file that does not read is never written over (every other
    /// event's entry was lost: `load` read it as none, and the write put back one entry);
    /// the write says so and writes nothing. A `meaning_on` of a shape this version does not
    /// know (a later Sioul's list, a time's word that is not text) reads, and is written back
    /// as it was beside a time said here. `update` changes the entry the file holds under its
    /// lock, never one read before (R38-9).
    #[test]
    fn a_file_that_does_not_read_is_never_written_over() {
        let dir = std::env::temp_dir().join(format!("sioul-own-time-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        let broken = "[event.board]\nbefore = 10\n\n[event.dentist]\nbefore = \"ten\"\n";
        std::fs::write(&path, broken).unwrap();
        let refused = set(&path, "swim", Some(Own { before: 5, ..Own::default() }));
        assert!(refused.as_ref().is_err_and(|e| e.contains("nothing was written")), "{refused:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "byte for byte");
        assert!(set(&path, "board", None).is_err(), "nor taken out of it");
        // No file: the first entry is written.
        let fresh = dir.join("fresh.toml");
        assert!(set(&fresh, "swim", Some(Own { before: 5, ..Own::default() })).unwrap());
        // Shapes this version does not know, kept and written back.
        std::fs::write(&path, "[event.yoga]\nmeaning_on = [\"20261110\", \"care\"]\n\n[event.choir]\nmeaning_on = { 20261110 = \"care\", 20261117 = { word = \"chore\", by = \"phone\" } }\n").unwrap();
        let read = load(&path);
        assert!(!read.events["yoga"].meaning_on.is_empty() && read.events["yoga"].meaning_for(true, "20261110").is_empty(), "a list: kept, not read as a time");
        assert_eq!(read.events["choir"].meaning_for(true, "20261110"), "care");
        assert!(set(&path, "choir", Some(read.events["choir"].with_meaning(true, "20261124", "chore").unwrap())).unwrap());
        assert!(set(&path, "swim", Some(Own { before: 5, ..Own::default() })).unwrap());
        let again = load(&path);
        assert_eq!(again.events["yoga"], read.events["yoga"], "the list written back as it was");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("by = \"phone\"") && text.contains("20261124 = \"chore\"") && text.contains("20261110 = \"care\""), "{text}");
        // `update`: the entry as the file holds it, one field changed, the other kept.
        assert!(set(&path, "swim", Some(Own { before: 5, area: "leisure".into(), ..Own::default() })).unwrap());
        let (was, written) = update(&path, "swim", |own| Some(own.cloned().unwrap_or_default().with_meaning(false, "", "care").unwrap())).unwrap();
        assert!(written && was.is_some_and(|w| w.area == "leisure"));
        assert_eq!((load(&path).events["swim"].area.as_str(), load(&path).events["swim"].meaning.as_str()), ("leisure", "care"));
        // Review 39 R39-1: a later Sioul's list is never replaced by one time said here: refused,
        // the list still in the file; a later word for a time taken away with this one's.
        let refused = try_update(&path, "yoga", |own| own.cloned().unwrap_or_default().with_meaning(true, "20261117", "chore").map(Some));
        assert_eq!(refused.err().as_deref(), Some(LATER_MEANING));
        assert_eq!(load(&path).events["yoga"], read.events["yoga"], "the later list kept");
        let choir = load(&path).events["choir"].clone();
        let taken = choir.with_meaning(true, "20261117", "").unwrap();
        assert!(taken.meaning_on.is_empty() || !toml::to_string(&taken).unwrap().contains("20261117"), "the later word for that time gone too: {taken:?}");
        assert_eq!(taken.meaning_for(true, "20261110"), "care", "another time's kept");
        assert!(writable(&path).is_ok());
        std::fs::write(&path, broken).unwrap();
        assert!(writable(&path).is_err_and(|e| e.contains("nothing was written")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a later version wrote (an entry's key, a key beside the entries)
    /// survives this version's writes of any entry, the form's included
    /// (review 6, R6-1): an older Sioul's write of one entry no longer drops
    /// a newer field of every other.
    #[test]
    fn a_later_version_s_fields_survive_this_one_s_writes() {
        let dir = std::env::temp_dir().join(format!("sioul-own-time-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        std::fs::write(&path, "kept_by = \"later\"\n\n[event.board]\nbefore = 10\nfeeling = \"calm\"\n\n[event.dentist]\narea = \"admin\"\nfeeling = \"tense\"\n").unwrap();
        assert!(set(&path, "board", Some(Own { before: 20, ..load(&path).events["board"].clone() })).unwrap());
        let kept = load(&path).events["dentist"].clone();
        // The form's own write (a margin changed): what it does not say is kept. The same
        // entry written again is no write at all (`set`: only when it changes).
        assert!(!set(&path, "dentist", Some(Own::of_edit(&crate::agenda::EventEdit::default(), Some(&kept)))).unwrap(), "nothing changed: nothing written");
        let edit = crate::agenda::EventEdit { margins: crate::demands::Margins { before: 5, after: 0 }, ..crate::agenda::EventEdit::default() };
        assert!(set(&path, "dentist", Some(Own::of_edit(&edit, Some(&kept)))).unwrap());
        assert!(set(&path, "new", Some(Own { before: 5, ..Own::default() })).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("kept_by = \"later\""), "{text}");
        let all = load(&path);
        let feeling = |uid: &str| all.events[uid].other.0.get("feeling").and_then(toml::Value::as_str).map(str::to_string);
        assert_eq!((feeling("board"), feeling("dentist"), feeling("new")), (Some("calm".into()), Some("tense".into()), None));
        assert_eq!((all.events["board"].before, all.events["dentist"].area.as_str()), (20, "admin"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two writes of the same size within one tick of the clock: the second
    /// is read, never the first kept (later 15).
    #[test]
    fn the_file_read_again_after_each_write() {
        let dir = std::env::temp_dir().join(format!("sioul-own-time-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(FILE);
        set(&path, "a", Some(Own { before: 15, ..Own::default() })).unwrap();
        let first = std::fs::metadata(&path).unwrap();
        assert_eq!(current_at(&path).events.get("a").map(|o| o.before), Some(15));
        set(&path, "a", Some(Own { before: 25, ..Own::default() })).unwrap();
        // The same size, and its time set back to the first one's, as within one tick.
        assert_eq!(std::fs::metadata(&path).unwrap().len(), first.len());
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(first.modified().unwrap()).unwrap();
        assert_eq!(current_at(&path).events.get("a").map(|o| o.before), Some(25), "never stale");
        // Another program's write (the sharing's writer, a phone's background process: no
        // count of this one's): a new file renamed over it, the same size, its time set back
        // (re-check of 857c39e, §3.6).
        let other = dir.join("own-time.toml.new");
        std::fs::write(&other, std::fs::read_to_string(&path).unwrap().replace("before = 25", "before = 35")).unwrap();
        std::fs::File::options().write(true).open(&other).unwrap().set_modified(first.modified().unwrap()).unwrap();
        std::fs::rename(&other, &path).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), first.len());
        assert_eq!(current_at(&path).events.get("a").map(|o| o.before), Some(35), "another program's write read too");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
