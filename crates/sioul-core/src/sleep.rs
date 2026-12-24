// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sleep noted (health in the plan, design §10): the bedtimes and wakings
//! of nights and naps as the person said them (« I'm going to bed », « I'm
//! getting up », « I'm having a nap », or typed afterwards on the night's
//! card): hours in bed, never hours slept, and nothing of meals. Made from
//! each day's changes (`needs::Days`, their `down` and `up`), which the
//! sharing carries to the person's devices: each device keeps its own copy,
//! made from the same file (`Record::note`), so they hold the same lines
//! without the record travelling itself. A line follows its day's file
//! while that day is kept there (a time corrected on the night's card is
//! the line's too), then stays as it was; a line the person deletes is gone
//! for good (`Record::gone`: a day's file that still holds it does not bring
//! it back). The plan, the chain and every reader of what now is for never
//! read it (design §10.3): it is the person's record, to look at or to show.
//! A night or a nap where nothing was said has no line.
//!
//! Not written by anything yet (23 December 2026): its switch (`[sleep]
//! noted`), its view in Health and « Show to a doctor », and its MCP tools
//! come with it in 0.6.1, before any line is kept (docs/health.md).

use crate::needs::Days;
use jiff::civil::{Date, Time};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The record's format: a Sioul that reads a newer one writes nothing into it.
pub const FORMAT: u32 = 1;

/// What a person reads first in the file.
const HEADER: &str = "# Your nights and naps, as you said them (Sioul, Health).\n# Hours in bed, not hours slept. Nothing else is kept.\n";

/// One night or one nap, as said.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The day's block it was said of: "2026-10-06/sleep" (the night
    /// starting that evening), "2026-10-07/nap:0", "2026-10-07/added-…".
    pub id: String,
    /// "night" or "nap".
    pub kind: String,
    /// The day it is kept under: a night's evening, a nap's day.
    pub day: Date,
    /// Bed, as said, on the clock: "2026-10-07T01:30"; "" when not said.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub down: String,
    /// Up, as said: "2026-10-07T09:40"; "" when not said.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub up: String,
}

/// The whole record (`$XDG_DATA_HOME/sioul/sleep-noted.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    #[serde(default)]
    pub format: u32,
    /// Its lines, in the order of their days.
    #[serde(default, rename = "entry", skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<Entry>,
    /// The lines the person deleted, by id: never made again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<String>,
}

/// `text` ("01:30") said of `date`'s night or nap, on the clock: a night's
/// before noon is the next morning's, as the day's file keeps it. "" for no time.
fn said_time(date: Date, night: bool, text: &str) -> String {
    let Some((hour, minute)) = text.split_once(':') else { return String::new() };
    let (Ok(hour), Ok(minute)) = (hour.trim().parse::<i8>(), minute.trim().parse::<i8>()) else { return String::new() };
    let Ok(time) = Time::new(hour, minute, 0, 0) else { return String::new() };
    let day = if night && hour < 12 { date.tomorrow().unwrap_or(date) } else { date };
    day.to_datetime(time).strftime("%Y-%m-%dT%H:%M").to_string()
}

/// `text` said as the waking of `date`'s night or nap: a nap's, that day; a night's, the first
/// such time after its bedtime noted (`down`, as `said_time` gives it), else the next day's, as
/// `needs::lived` reads it (review 35 R35-6: a waking at noon or later fell on the evening's own
/// day, before the bedtime). "" for no time.
fn said_waking(date: Date, night: bool, text: &str, down: &str) -> String {
    let same = said_time(date, false, text);
    if !night || same.is_empty() {
        return same;
    }
    // On the clock, "2026-10-06T23:30": compared as text, in order.
    if !down.is_empty() && same.as_str() > down {
        return same;
    }
    said_time(date.tomorrow().unwrap_or(date), false, text)
}

impl Record {
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join("sleep-noted.toml")
    }

    /// The record; none when there is no file. One that no longer reads is
    /// copied aside first (`sleep-noted.toml.unreadable`): writing over it
    /// then loses nothing.
    pub fn load(path: &Path) -> Record {
        match crate::files::read_to_string(path).map(|text| toml::from_str::<Record>(&text)) {
            Ok(Ok(record)) => record,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Record::default(),
            _ => {
                let _ = crate::files::copy(path, path.with_extension("toml.unreadable"));
                Record::default()
            }
        }
    }

    /// The lines `days` holds (a night's or a nap's `down` or `up`): one not
    /// noted yet added, one noted given the times its day says now (a time
    /// cleared there stays as it was noted); one the person deleted never
    /// made again. Whether anything changed.
    pub fn keep(&mut self, days: &Days) -> bool {
        let mut changed = false;
        for (date, blocks) in &days.0 {
            for (key, block) in blocks {
                if block.down.is_empty() && block.up.is_empty() {
                    continue;
                }
                let kind = if key == "sleep" {
                    "night"
                } else if key.starts_with("nap:") || block.kind == "nap" {
                    "nap"
                } else {
                    continue;
                };
                let id = format!("{date}/{key}");
                if self.gone.contains(&id) {
                    continue;
                }
                let night = kind == "night";
                let down = said_time(*date, night, &block.down);
                let up = said_waking(*date, night, &block.up, &down);
                match self.entries.iter_mut().find(|e| e.id == id) {
                    Some(entry) => {
                        for (noted, said) in [(&mut entry.down, down), (&mut entry.up, up)] {
                            if !said.is_empty() && *noted != said {
                                *noted = said;
                                changed = true;
                            }
                        }
                    }
                    None => {
                        self.entries.push(Entry { id, kind: kind.to_string(), day: *date, down, up });
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.entries.sort_by(|a, b| (a.day, &a.id).cmp(&(b.day, &b.id)));
        }
        changed
    }

    /// The line `id` deleted by the person, for good. Whether it was there.
    pub fn delete(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        let deleted = self.entries.len() != before;
        if deleted && !self.gone.iter().any(|g| g == id) {
            self.gone.push(id.to_string());
        }
        deleted
    }

    /// Written next to its place, then moved: never half a file. Kept private.
    fn write(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let text = format!("{HEADER}\n{}", toml::to_string(self).map_err(|e| e.to_string())?);
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, text).map_err(fail)?;
        crate::health::keep_private(&temporary);
        crate::files::rename(&temporary, path).map_err(fail)
    }

    /// `days` noted in the record at `path`, under its lock (`keep`): written
    /// only when a line changed, never into a newer format's file, nor over
    /// one that does not read (an error: `filelock::load_to_write`). Whether it was written.
    pub fn note(path: &Path, days: &Days) -> Result<bool, String> {
        crate::filelock::with_lock(path, || {
            let mut record: Record = crate::filelock::load_to_write(path)?;
            if record.format > FORMAT || !record.keep(days) {
                return Ok(false);
            }
            record.format = FORMAT;
            record.write(path).map(|()| true)
        })
    }

    /// The line `id` deleted in the record at `path`, under its lock. Whether it was there.
    pub fn delete_at(path: &Path, id: &str) -> Result<bool, String> {
        crate::filelock::with_lock(path, || {
            let mut record: Record = crate::filelock::load_to_write(path)?;
            if record.format > FORMAT || !record.delete(id) {
                return Ok(false);
            }
            record.format = FORMAT;
            record.write(path).map(|()| true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(days: &mut Days, date: Date, key: &str, down: &str, up: &str) {
        days.change(date, key, |b| {
            b.down = down.into();
            b.up = up.into();
        });
    }

    /// A night and a nap said become two lines, on the clock (a night's
    /// morning the next day); a meal, a block with nothing said, none; a
    /// time corrected follows; a time cleared (back to bed) stays as noted
    /// until the next is said; nothing changed, nothing written.
    #[test]
    fn the_nights_and_naps_said_are_noted() {
        let (night, day) = (jiff::civil::date(2026, 10, 6), jiff::civil::date(2026, 10, 7));
        let mut days = Days::default();
        said(&mut days, night, "sleep", "23:10", "07:05");
        said(&mut days, day, "nap:0", "14:05", "14:30");
        days.change(day, "meal:1", |b| b.taken = true);
        days.change(day, "sleep", |b| b.quiet = true);
        let mut record = Record::default();
        assert!(record.keep(&days));
        let lines: Vec<(&str, &str, &str, &str)> = record.entries.iter().map(|e| (e.id.as_str(), e.kind.as_str(), e.down.as_str(), e.up.as_str())).collect();
        assert_eq!(lines, [("2026-10-06/sleep", "night", "2026-10-06T23:10", "2026-10-07T07:05"), ("2026-10-07/nap:0", "nap", "2026-10-07T14:05", "2026-10-07T14:30")]);
        assert!(!record.keep(&days), "nothing new: nothing changed");
        said(&mut days, night, "sleep", "23:40", "");
        assert!(record.keep(&days));
        assert_eq!((record.entries[0].down.as_str(), record.entries[0].up.as_str()), ("2026-10-06T23:40", "2026-10-07T07:05"), "corrected follows; cleared stays");
        // Review 35 R35-6: a night's waking at noon or later is the next day's; one after a bed
        // said the same evening, that evening's.
        let mut late = Days::default();
        said(&mut late, night, "sleep", "", "12:15");
        said(&mut late, day, "sleep", "22:00", "23:30");
        let mut record = Record::default();
        assert!(record.keep(&late));
        let ups: Vec<&str> = record.entries.iter().map(|e| e.up.as_str()).collect();
        assert_eq!(ups, ["2026-10-07T12:15", "2026-10-07T23:30"]);
    }

    /// A line deleted is gone for good: the day's file that still holds it
    /// does not bring it back, on this device or on one noting the same file.
    #[test]
    fn a_line_deleted_does_not_come_back() {
        sioul_test_folder("deleted", |path| {
            let night = jiff::civil::date(2026, 10, 6);
            let mut days = Days::default();
            said(&mut days, night, "sleep", "01:30", "09:40");
            assert_eq!(Record::note(path, &days), Ok(true));
            assert_eq!(Record::note(path, &days), Ok(false), "noted already: not written again");
            assert_eq!(Record::load(path).entries[0].down, "2026-10-07T01:30", "after midnight: the next morning");
            assert_eq!(Record::delete_at(path, "2026-10-06/sleep"), Ok(true));
            assert_eq!(Record::note(path, &days), Ok(false));
            assert!(Record::load(path).entries.is_empty());
            assert_eq!(Record::load(path).format, FORMAT);
        });
    }

    /// A newer format's record is never written into; one that no longer
    /// reads is never written over, by a note or a deletion: an error, the
    /// file left byte for byte (the audit of 24 December 2026; it was copied
    /// aside and written over).
    #[test]
    fn a_newer_or_unreadable_record_is_kept() {
        sioul_test_folder("newer", |path| {
            let mut days = Days::default();
            said(&mut days, jiff::civil::date(2026, 10, 6), "sleep", "23:00", "");
            crate::files::write(path, "format = 2\n").unwrap();
            assert_eq!(Record::note(path, &days), Ok(false));
            assert_eq!(crate::files::read_to_string(path).unwrap(), "format = 2\n");
            crate::files::write(path, "entry = 3\n").unwrap();
            assert!(Record::note(path, &days).is_err_and(|e| e.contains("nothing was written")));
            assert_eq!(crate::files::read_to_string(path).unwrap(), "entry = 3\n", "left as it was");
            crate::filelock::assert_left_whole(path, || Record::note(path, &days));
            crate::filelock::assert_left_whole(path, || Record::delete_at(path, "x"));
            assert_eq!(Record::note(path, &days), Ok(true), "a missing file is empty, and written");
        });
    }

    /// `f` given a record's path in a folder of the test's own, under the stand-in data folder.
    fn sioul_test_folder(name: &str, f: impl FnOnce(&Path)) {
        crate::config::stand_ins_only();
        let folder = crate::config::data_dir().join(format!("sleep-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("sleep-noted.toml");
        f(&path);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
