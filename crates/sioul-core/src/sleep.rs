// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The record of sleep (docs/health.md, « Sleep noted »): the nights and
//! naps as the person said them, two times each, lying down and getting up.
//! Hours in bed, never hours slept; nothing else is kept: no length stored,
//! no quality, no score, no count, no goal.
//!
//! One file a year, `sleep/<year>.toml` of Sioul's own data (the year of the
//! entry's day), its own format number (`FORMAT`), readable and editable by
//! hand: one table per entry, named by its day and its block (`id_of`:
//! `[entry."2026-12-22-night"]`, `[entry."2026-12-23-nap-0"]`), its kind and
//! its day read from that name. The sharing carries it field by field
//! (`sioul_sync::share::SLEEP`, the health part, plain rules as the days'
//! file), so that a bedtime said on the phone and a waking said on the
//! computer are one entry, and a time corrected on one device and a waking
//! filled on another both stay (review 92 R92-1).
//!
//! Written with the statement, right after the days' file, on the
//! statement's own thread, under the year file's lock (`write_said_in`).
//! `keep_in` also fills what is missing from the days' file at each exchange
//! and each reading of the view: it only adds an entry or an empty time,
//! never changes one, never fills a time set or cleared in the record itself
//! (`down_kept`, `up_kept`, R92-6) and never brings back an entry deleted, so
//! that a crash between the two writes loses nothing and a correction is
//! never written over. A deletion marks the entry deleted in the record
//! itself (`gone`, its times cleared), a mark that travels: it touches no
//! other file, the days' file least of all (the owner's rule: a Delete
//! removes only the object's own record; R92-3). A new statement for that
//! night or nap takes the mark off.
//!
//! A year's file that does not read (a hand edit cut short) is moved aside
//! whole by the first writer that meets it, as the days' file is
//! (`filelock::set_aside_if_unreadable`, review 40 R40-3), then written new;
//! the view and the agents say the copy set aside (`set_aside_in`, R92-5).
//!
//! **What reads it**: the record's view, « Montrer à un médecin », and
//! agents with the person's own health open. Never the plan, the chain, the
//! notices nor the reviews (the design's invariant 11): no other module of
//! this crate names it (`nothing_else_reads_the_record`).

use crate::needs::{DayBlock, Days};
use jiff::Zoned;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The record's format: 1 from 0.6.1. A file written by a later version says
/// a higher one and is never written into.
pub const FORMAT: u32 = 1;

/// An entry's kind: the night that begins on its day's evening.
pub const NIGHT: &str = "night";
/// An entry's kind: a nap of its day.
pub const NAP: &str = "nap";

/// What a person reads first in a year's file.
const HEADER: &str = "# Your nights and naps, as you said them (Sioul, Health ▸ Sleep noted).\n# Hours in bed, not hours slept. Nothing else is kept.\n\n";

/// One night or one nap, as said: the instants of lying down and getting up,
/// each with its offset (RFC 3339, `2026-12-22T23:10:00+01:00`), so that a
/// length reads right through a change of hour or a journey. A time not said
/// is empty: never filled by the plan nor guessed. Its kind and its day are
/// those its id names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// Its day and its block (`id_of`).
    pub id: String,
    /// `NIGHT` or `NAP`.
    pub kind: String,
    /// The day it belongs to (a night: the evening it begins on), `2026-12-22`.
    pub day: String,
    /// Lying down, said; "" not said.
    pub down: String,
    /// Getting up, said; "" not said.
    pub up: String,
    /// Lying down set or cleared in the record itself (its view, an agent): the
    /// days' file never fills it again (`keep_in`).
    pub down_kept: bool,
    /// The same for getting up.
    pub up_kept: bool,
    /// Its times are a watch's, taken from its offer (`take_offer`), not said by the person.
    pub measured: bool,
    /// What a later version writes in an entry, kept as it is.
    pub later: toml::Table,
}

/// An entry as its year's file holds it, under its id: each field a value of
/// its own, so that the sharing carries each apart (R92-1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    #[serde(default, skip_serializing_if = "String::is_empty", serialize_with = "as_datetime", deserialize_with = "text")]
    pub down: String,
    #[serde(default, skip_serializing_if = "String::is_empty", serialize_with = "as_datetime", deserialize_with = "text")]
    pub up: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub down_kept: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub up_kept: bool,
    /// Its times are a watch's, taken at its offer (`take_offer`); off again once the person says or changes one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub measured: bool,
    /// Deleted by the person: hidden everywhere, never filled again from the days'
    /// file, its times cleared (R92-3). A new statement for it takes the mark off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// A watch's night left out at its offer (`answer_offer`): never offered again, and nothing
    /// more. It hides no word of the person, one said on another device meanwhile included,
    /// which `gone` would.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
    /// What a later version writes in an entry, kept as it is.
    #[serde(flatten)]
    pub later: toml::Table,
}

impl Stored {
    /// Nothing left to keep: the table goes.
    fn is_empty(&self) -> bool {
        self.down.is_empty() && self.up.is_empty() && !self.gone && !self.left && !self.down_kept && !self.up_kept && self.later.is_empty()
    }

    /// Nothing to show: deleted, or only an offer left out.
    fn hidden(&self) -> bool {
        self.gone || (self.left && self.down.is_empty() && self.up.is_empty())
    }

    /// Whether a time in it is a watch's: `measured`, but where both times were set in the record
    /// (an offer taken here while the night was added whole on another device).
    fn by_watch(&self) -> bool {
        self.measured && !(self.down_kept && self.up_kept)
    }

    /// The watch's times taken out, those set in the record itself kept: the person's word takes their place.
    fn unmeasured(&mut self) {
        if !self.down_kept {
            self.down.clear();
        }
        if !self.up_kept {
            self.up.clear();
        }
        self.measured = false;
    }
}

/// An entry as it was before a change, for Undo (`put_back_in`): its table, or none.
pub type Before = Option<Stored>;

/// What one write did to entry `id`: its table before and after it (none:
/// no table), for an Undo that puts it back only while the entry still holds
/// what that write left (`put_back_if`; review 94 R94-4: an Undo runs on a
/// thread of its own, and a new statement may have come since).
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub id: String,
    pub before: Before,
    pub after: Before,
}

/// A date or a date-time as the file holds it, TOML's own or a string, as text.
fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match toml::Value::deserialize(d)? {
        toml::Value::Datetime(when) => Ok(when.to_string()),
        toml::Value::String(when) => Ok(when),
        other => Err(serde::de::Error::custom(format!("a date or a time expected, not {other}"))),
    }
}

/// A date-time written bare, as TOML writes it; one that does not read as such, as a string.
fn as_datetime<S: Serializer>(when: &str, s: S) -> Result<S::Ok, S::Error> {
    match when.parse::<toml::value::Datetime>() {
        Ok(datetime) => datetime.serialize(s),
        Err(_) => s.serialize_str(when),
    }
}

/// One year's file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Year {
    /// `FORMAT` as written; 0 when a hand-made file says none.
    #[serde(default)]
    format: u32,
    /// Each entry by its id.
    #[serde(default, rename = "entry")]
    entries: BTreeMap<String, Stored>,
    /// What a later version writes in the file, kept as it is.
    #[serde(flatten)]
    later: toml::Table,
}

/// Sioul's folder of the record.
pub fn folder() -> PathBuf {
    crate::config::data_dir().join("sleep")
}

/// The id of the entry of the days' file's block `key` on `day`: the day,
/// then "night" for the night (`sleep`), the nap's key with a dash
/// ("2026-12-23-nap-0"), or the key of a nap added that day.
pub fn id_of(day: Date, key: &str) -> String {
    if key == "sleep" { format!("{day}-{NIGHT}") } else { format!("{day}-{}", key.replace(':', "-")) }
}

/// The day and the days' file's key an id names (`id_of` read back).
fn key_of(id: &str) -> Option<(Date, String)> {
    let day: Date = id.get(..10)?.parse().ok()?;
    let rest = id.get(11..).filter(|r| !r.is_empty() && id.as_bytes().get(10) == Some(&b'-'))?;
    let key = if rest == NIGHT {
        "sleep".to_string()
    } else if let Some(n) = rest.strip_prefix("nap-") {
        format!("nap:{n}")
    } else {
        rest.to_string()
    };
    Some((day, key))
}

/// The entry an id and its table make; none for an entry deleted or an id that does not read.
fn entry_from(id: &str, stored: &Stored) -> Option<Entry> {
    if stored.hidden() {
        return None;
    }
    let (day, key) = key_of(id)?;
    Some(Entry {
        id: id.to_string(),
        kind: if key == "sleep" { NIGHT } else { NAP }.to_string(),
        day: day.to_string(),
        down: stored.down.clone(),
        up: if key == "sleep" { stored.up.clone() } else { nap_end(&stored.down, &stored.up) },
        down_kept: stored.down_kept,
        up_kept: stored.up_kept,
        measured: stored.by_watch(),
        later: stored.later.clone(),
    })
}

/// The kind of entry a block of the days' file makes: the night, a nap
/// (usual, or added that day); none for a meal.
fn kind_of(key: &str, block: &DayBlock) -> Option<&'static str> {
    if key == "sleep" {
        Some(NIGHT)
    } else if key.starts_with("nap:") || block.kind == NAP {
        Some(NAP)
    } else {
        None
    }
}

/// "23:10" as a time on the clock.
fn clock_of(text: &str) -> Option<Time> {
    let (h, m) = text.trim().split_once(':')?;
    Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok()
}

/// The end of a nap that began at `down`, as `up` says it: no nap lasts a day, so one a day or more
/// after (an earlier Sioul put the end of a nap ended in the minute it began on the next day) is
/// that hour of the day it began.
fn nap_end(down: &str, up: &str) -> String {
    let (Ok(from), Ok(to)) = (down.parse::<jiff::Timestamp>(), up.parse::<jiff::Timestamp>()) else { return up.to_string() };
    let days = (to.as_second() - from.as_second()) / 86_400;
    let offset = jiff::fmt::temporal::Pieces::parse(up).ok().and_then(|p| p.to_numeric_offset());
    match offset {
        Some(offset) if days > 0 => jiff::Timestamp::from_second(to.as_second() - days * 86_400).map_or_else(|_| up.to_string(), |at| moment(&at.to_zoned(offset.to_time_zone()))),
        _ => up.to_string(),
    }
}

/// An instant as the record writes it: its date and time on the clock, and its offset.
fn moment(when: &Zoned) -> String {
    when.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// A time on the clock placed for an entry of `day`: lying down (`after`
/// none) the night's before noon the next morning's, a nap's on its day;
/// getting up, the first such time from the minute of `after` on (its lying down), else after
/// the evening for a night, the day's start for a nap.
fn placed(day: Date, night: bool, time: Time, after: Option<&Zoned>, zone: &TimeZone) -> Option<Zoned> {
    let at = |on: Date| on.to_datetime(time).to_zoned(zone.clone()).ok();
    let Some(after) = after else {
        return if night && time.hour() < 12 { at(day.tomorrow().ok()?) } else { at(day) };
    };
    let base = after.timestamp().as_second().div_euclid(60) * 60;
    [Some(day), day.tomorrow().ok(), day.tomorrow().ok().and_then(|d| d.tomorrow().ok())].into_iter().flatten().filter_map(at).find(|z| z.timestamp().as_second() >= base)
}

/// The instant before which a waking with no bedtime said is never placed: a
/// night's evening, a nap's day's start.
fn waking_floor(day: Date, night: bool, zone: &TimeZone) -> Option<Zoned> {
    day.to_datetime(Time::new(if night { 18 } else { 0 }, 0, 0, 0).unwrap_or(Time::midnight())).to_zoned(zone.clone()).ok()
}

/// The entry a block of the days' file makes from the times said on it
/// (`down`, `up`, "HH:MM"), placed in `zone`: none for a meal or a block
/// with neither said.
pub fn entry_of(day: Date, key: &str, block: &DayBlock, zone: &TimeZone) -> Option<Entry> {
    let kind = kind_of(key, block)?;
    let night = kind == NIGHT;
    let down = clock_of(&block.down).and_then(|t| placed(day, night, t, None, zone));
    let from = down.clone().or_else(|| waking_floor(day, night, zone));
    let up = clock_of(&block.up).and_then(|t| placed(day, night, t, from.as_ref(), zone));
    if down.is_none() && up.is_none() {
        return None;
    }
    Some(Entry { id: id_of(day, key), kind: kind.to_string(), day: day.to_string(), down: down.as_ref().map(moment).unwrap_or_default(), up: up.as_ref().map(moment).unwrap_or_default(), ..Entry::default() })
}

/// The year file an entry of `day` lives in.
fn path_of(dir: &Path, day: &str) -> Result<PathBuf, String> {
    let year = day.get(..4).filter(|y| y.chars().all(|c| c.is_ascii_digit())).ok_or_else(|| format!("{day}: not a day"))?;
    Ok(dir.join(format!("{year}.toml")))
}

/// A year's file, to show: none there, or one that does not read, reads empty
/// (its first writer sets it aside: `change_year`).
fn read_year(path: &Path) -> Option<Year> {
    toml::from_str::<Year>(&crate::files::read_to_string(path).ok()?).ok()
}

/// Whether a year file's `text` reads as one (empty reads as none). One that
/// does not is set aside whole by its next writer (`change_year`), which then
/// starts the year empty: an agent's Undo of that change starts from no file,
/// never from the text set aside, which its copy keeps (review 92 R92-18).
pub fn year_reads(text: &str) -> bool {
    let text = text.trim_start_matches('\u{feff}');
    text.trim().is_empty() || toml::from_str::<Year>(text).is_ok()
}

/// A year's file written whole (`files::write_whole`): beside its place,
/// private (0600) from its creation, put on the disk, then moved over it, the
/// folder's entry put on the disk too; in a sealed store, one write whole or
/// none. Never half a file, nor an empty one after a power cut (review 92
/// R92-17). Its entries by id.
fn write_year(path: &Path, year: &mut Year) -> Result<(), String> {
    year.format = FORMAT;
    let text = toml::to_string(&*year).map_err(|e| e.to_string())?;
    let temporary = path.with_extension("toml.new");
    crate::files::write_whole(path, &temporary, format!("{HEADER}{text}")).map_err(|e| format!("{}: {e}", path.display()))
}

/// The entries of `day`'s year changed by `change`, under that file's lock;
/// written only when something changed. A file there that does not read (a
/// hand edit cut short) is moved aside whole first (`<year>.toml.broken-<time>`,
/// said in the log, and by `set_aside_in` to the view and to agents), then the
/// change written over an empty one, as the days' file does (R92-5); one a
/// newer Sioul wrote (`FORMAT` higher) is never written into. What `change`
/// returns.
fn change_year<R>(dir: &Path, day: &str, change: impl FnOnce(&mut BTreeMap<String, Stored>) -> R) -> Result<R, String> {
    let path = path_of(dir, day)?;
    crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    crate::filelock::with_lock(&path, || -> Result<R, String> {
        let mut year: Year = match crate::filelock::load_to_write(&path) {
            Ok(year) => year,
            Err(why) => match crate::filelock::set_aside_if_unreadable::<Year>(&path, crate::filelock::Form::Toml)? {
                Some(_) => Year::default(),
                None => return Err(why),
            },
        };
        if year.format > FORMAT {
            return Err(format!("{}: written by a newer Sioul (format {}): nothing was written", path.display(), year.format));
        }
        let before = year.entries.clone();
        let out = change(&mut year.entries);
        year.entries.retain(|_, stored| !stored.is_empty());
        if year.entries != before {
            write_year(&path, &mut year)?;
        }
        Ok(out)
    })
}

/// The copies of year files that did not read, set aside (`change_year`), by
/// their names: said in the view and to agents until the person mends or
/// removes them.
pub fn set_aside_in(dir: &Path) -> Vec<String> {
    let Ok(read) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = read.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.contains(".toml.broken")).collect();
    names.sort();
    names
}

/// What a statement said, put in the record (« Je vais me coucher », « Je me
/// lève », a nap begun or ended, a time typed afterwards): `fields` ("down",
/// "up") of entry `said` as the days' file says them now, an empty one
/// clearing the record's (back to bed the same night: the night goes on).
/// The other time stays as the record holds it (corrected there, perhaps). A
/// statement is new: it takes off the mark of a deletion (the other time then
/// starts empty) and the mark of a time set in the record for the times it
/// says. The entry's table as it was before, for Undo (`put_back_in`).
pub fn write_said_in(dir: &Path, said: &Entry, fields: &[&str]) -> Result<Before, String> {
    write_said_seen(dir, said, fields).map(|done| done.before)
}

/// `write_said_in`, the entry before and after it (`Done`).
pub fn write_said_seen(dir: &Path, said: &Entry, fields: &[&str]) -> Result<Done, String> {
    change_year(dir, &said.day, |entries| {
        let before = entries.get(&said.id).cloned();
        let stored = entries.entry(said.id.clone()).or_default();
        if stored.gone {
            *stored = Stored { later: std::mem::take(&mut stored.later), ..Stored::default() };
        }
        if said.kind == NAP {
            stored.up = nap_end(&stored.down, &stored.up);
        }
        // What is said takes the place of what a watch measured: its other time goes too.
        if stored.measured {
            stored.unmeasured();
        }
        for field in fields {
            match *field {
                "down" => (stored.down, stored.down_kept) = (said.down.clone(), false),
                "up" => (stored.up, stored.up_kept) = (said.up.clone(), false),
                _ => {}
            }
        }
        // As the file keeps it: an entry left with nothing goes (`change_year`).
        let after = Some(stored.clone()).filter(|s| !s.is_empty());
        Done { id: said.id.clone(), before, after }
    })
}

/// What a change of the days' file said of block `key` on `day` (`was`
/// before, `wrote` after; none: not there), put in the record
/// (`write_said_in`): the times that changed, a cleared one cleared. Every
/// writer of a night or a nap calls it right after the days' file, on its own
/// thread: a statement, a time typed on the night's card, an agent's, a
/// phone's press. Nothing for a meal or when no time changed. The id and
/// the entry as it was before, for Undo (`put_back_in`).
pub fn said_from(dir: &Path, day: Date, key: &str, was: Option<&DayBlock>, wrote: Option<&DayBlock>, zone: &TimeZone) -> Result<Option<(String, Before)>, String> {
    said_from_seen(dir, day, key, was, wrote, zone).map(|done| done.map(|done| (done.id, done.before)))
}

/// `said_from`, the entry before and after the write (`Done`), for an Undo that compares (`put_back_if`).
pub fn said_from_seen(dir: &Path, day: Date, key: &str, was: Option<&DayBlock>, wrote: Option<&DayBlock>, zone: &TimeZone) -> Result<Option<Done>, String> {
    let empty = DayBlock::default();
    let (before, after) = (was.unwrap_or(&empty), wrote.unwrap_or(&empty));
    let Some(kind) = kind_of(key, after).or_else(|| kind_of(key, before)) else { return Ok(None) };
    let fields: Vec<&str> = [("down", before.down != after.down), ("up", before.up != after.up)].into_iter().filter(|(_, changed)| *changed).map(|(f, _)| f).collect();
    if fields.is_empty() {
        return Ok(None);
    }
    let said = entry_of(day, key, after, zone).unwrap_or_else(|| Entry { id: id_of(day, key), kind: kind.to_string(), day: day.to_string(), ..Entry::default() });
    write_said_seen(dir, &said, &fields).map(Some)
}

/// `said_from` for every night and nap a change of the days' file touched
/// (`before`, `after`: the whole file then): an agent's change, whose block
/// and day the writer does not name beforehand. The ids written.
pub fn said_between(dir: &Path, before: &Days, after: &Days, zone: &TimeZone) -> Result<Vec<String>, String> {
    let mut touched: Vec<(Date, String)> = Vec::new();
    for days in [before, after] {
        for (day, blocks) in &days.0 {
            for key in blocks.keys() {
                if !touched.iter().any(|(d, k)| d == day && k == key) {
                    touched.push((*day, key.clone()));
                }
            }
        }
    }
    let mut written = Vec::new();
    for (day, key) in touched {
        if let Some((id, _)) = said_from(dir, day, &key, before.get(day, &key), after.get(day, &key), zone)? {
            written.push(id);
        }
    }
    Ok(written)
}

/// Entry `id` put back as it was (`before`; none: taken out), under its year
/// file's lock: the Undo of a statement, a change or a deletion.
pub fn put_back_in(dir: &Path, id: &str, before: Option<&Stored>) -> Result<(), String> {
    let (day, _) = key_of(id).ok_or_else(|| format!("{id}: not an entry of the record"))?;
    change_year(dir, &day.to_string(), |entries| match before {
        Some(before) => {
            entries.insert(id.to_string(), before.clone());
        }
        None => {
            entries.remove(id);
        }
    })
}

/// An Undo that compares (review 94 R94-4): entry `done.id` put back as it
/// was before (`done.before`) only while it still holds what that write left
/// (`done.after`), under its year file's lock; else nothing changes (a new
/// statement, a correction or another device's word came since, and stays).
/// Whether it was put back.
pub fn put_back_if(dir: &Path, done: &Done) -> Result<bool, String> {
    let (day, _) = key_of(&done.id).ok_or_else(|| format!("{}: not an entry of the record", done.id))?;
    change_year(dir, &day.to_string(), |entries| {
        if entries.get(&done.id) != done.after.as_ref() {
            return false;
        }
        match &done.before {
            Some(before) => {
                entries.insert(done.id.clone(), before.clone());
            }
            None => {
                entries.remove(&done.id);
            }
        }
        true
    })
}

/// Entry `before` as `change_in` leaves it: `field` ("down", "up") set to `value`, kept as set. One time of a
/// watch's night corrected, the other stays the watch's, and the night is said so (`Stored::by_watch`).
pub fn changed(before: &Stored, field: &str, value: &str) -> Stored {
    let mut after = before.clone();
    if field == "down" {
        (after.down, after.down_kept) = (value.to_string(), true);
    } else {
        (after.up, after.up_kept) = (value.to_string(), true);
    }
    after.measured = after.by_watch();
    after
}

/// Entry `before` as `delete_in` leaves it: marked deleted, its times cleared, a later version's keys kept.
pub fn deleted(before: &Stored) -> Stored {
    Stored { gone: true, later: before.later.clone(), ..Stored::default() }
}

/// What is missing from the record, filled from the days' file (each night
/// and nap with a time said there, `entry_of`): an entry added, or an empty
/// time filled. Never a time changed, never one set or cleared in the record
/// itself (`down_kept`, `up_kept`), never an entry deleted (`gone`). How many
/// entries changed.
pub fn keep_in(dir: &Path, days: &Days, zone: &TimeZone) -> Result<usize, String> {
    let mut by_year: BTreeMap<PathBuf, Vec<Entry>> = BTreeMap::new();
    for (day, blocks) in &days.0 {
        for (key, block) in blocks {
            if let Some(entry) = entry_of(*day, key, block, zone) {
                by_year.entry(path_of(dir, &entry.day)?).or_default().push(entry);
            }
        }
    }
    let mut changed = 0;
    for said in by_year.into_values() {
        let day = said[0].day.clone();
        changed += change_year(dir, &day, |entries| {
            let mut n = 0;
            for entry in said {
                let stored = entries.entry(entry.id.clone()).or_default();
                if stored.gone {
                    continue;
                }
                // Said since: what a watch measured gives its place.
                if stored.measured {
                    stored.unmeasured();
                }
                let mut filled = false;
                if stored.down.is_empty() && !stored.down_kept && !entry.down.is_empty() {
                    stored.down = entry.down;
                    filled = true;
                }
                if stored.up.is_empty() && !stored.up_kept && !entry.up.is_empty() {
                    stored.up = entry.up;
                    filled = true;
                }
                n += usize::from(filled);
            }
            n
        })?;
    }
    Ok(changed)
}

/// Entry `id` deleted by the person: marked deleted in the record itself, its
/// times cleared (`gone`), a mark that travels and that `keep_in` respects.
/// Nothing else is touched: no other file, the days' file least of all (the
/// owner's rule: a Delete removes only the object's own record, R92-3). Its
/// table as it was, for Undo (`put_back_in`); none: no such entry.
pub fn delete_in(dir: &Path, id: &str) -> Result<Option<Stored>, String> {
    let (day, _) = key_of(id).ok_or_else(|| format!("{id}: not an entry of the record"))?;
    change_year(dir, &day.to_string(), |entries| {
        let stored = entries.get_mut(id).filter(|s| !s.hidden())?;
        let before = stored.clone();
        *stored = deleted(&before);
        Some(before)
    })
}

/// An instant typed for entry `entry`'s `field` ("down", "up"): a whole one
/// with its offset (`2026-12-22T23:10:00+01:00`) as it is, or a time on the
/// clock ("23:10") placed as a statement places it (`entry_of`: lying down
/// the night's before noon the next morning; getting up the first such
/// time after lying down), in `zone`; "" clears it.
pub fn typed(entry: &Entry, field: &str, value: &str, zone: &TimeZone) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() > 5 {
        return value.parse::<jiff::Timestamp>().map(|_| value.to_string()).map_err(|_| format!("{value}: a time as 23:10, or 2026-12-22T23:10:00+01:00"));
    }
    let time = crate::zone::hour_typed(value).ok_or_else(|| format!("{value}: a time as 23:10"))?;
    let day: Date = entry.day.parse().map_err(|_| format!("{}: not a day", entry.day))?;
    let night = entry.kind == NIGHT;
    let placed_at = if field == "up" {
        let down = entry.down.parse::<jiff::Timestamp>().ok().map(|t| t.to_zoned(zone.clone()));
        placed(day, night, time, down.or_else(|| waking_floor(day, night, zone)).as_ref(), zone)
    } else {
        placed(day, night, time, None, zone)
    };
    placed_at.as_ref().map(moment).ok_or_else(|| format!("{value}: no such time that day"))
}

/// One time of entry `id` changed (`field` "down" or "up"; `value` as
/// `typed` gives it, "" clearing it): the person's correction in the
/// record's view or an agent's, asked. Kept as set (`down_kept`, `up_kept`):
/// the days' file never fills it again, a cleared time included (R92-6).
/// Refused: another field, a time that does not read, a getting up before
/// its lying down, an entry left with no time (that is a deletion). The
/// entry's table before, and the entry after.
pub fn change_in(dir: &Path, id: &str, field: &str, value: &str) -> Result<(Stored, Entry), String> {
    if !matches!(field, "down" | "up") {
        return Err(format!("{field}: an entry's times are “down” and “up”"));
    }
    if !value.is_empty() && value.parse::<jiff::Timestamp>().is_err() {
        return Err(format!("{value}: an instant with its offset, as 2026-12-22T23:10:00+01:00"));
    }
    let (day, key) = key_of(id).ok_or_else(|| format!("{id}: not an entry of the record"))?;
    change_year(dir, &day.to_string(), |entries| -> Result<(Stored, Entry), String> {
        let stored = entries.get_mut(id).filter(|s| !s.hidden()).ok_or_else(|| format!("{id}: no such entry"))?;
        let before = stored.clone();
        let mut from = before.clone();
        if key != "sleep" {
            from.up = nap_end(&from.down, &from.up);
        }
        let after = changed(&from, field, value);
        if after.down.is_empty() && after.up.is_empty() {
            return Err("An entry keeps one time at least: Delete takes it out.".to_string());
        }
        if let (Ok(down), Ok(up)) = (after.down.parse::<jiff::Timestamp>(), after.up.parse::<jiff::Timestamp>())
            && up < down
        {
            return Err("Getting up comes after lying down.".to_string());
        }
        *stored = after.clone();
        let entry = entry_from(id, &after).ok_or_else(|| format!("{id}: not an entry of the record"))?;
        Ok((before, entry))
    })?
}

/// A night or a nap added whole (an agent's, asked: one said afterwards):
/// its id made from its day and block, refused when one is there already
/// (one deleted may be added again); its times kept as set.
pub fn add_in(dir: &Path, day: Date, key: &str, kind: &str, down: &str, up: &str) -> Result<Entry, String> {
    if !matches!(kind, NIGHT | NAP) {
        return Err(format!("{kind}: a “night” or a “nap”"));
    }
    if (key == "sleep") != (kind == NIGHT) {
        return Err(format!("{key}: the night's block is “sleep”, a nap's “nap:0”…"));
    }
    for when in [down, up].into_iter().filter(|w| !w.is_empty()) {
        when.parse::<jiff::Timestamp>().map_err(|_| format!("{when}: an instant with its offset, as 2026-12-22T23:10:00+01:00"))?;
    }
    if down.is_empty() && up.is_empty() {
        return Err("An entry keeps one time at least.".to_string());
    }
    if let (Ok(d), Ok(u)) = (down.parse::<jiff::Timestamp>(), up.parse::<jiff::Timestamp>())
        && u < d
    {
        return Err("Getting up comes after lying down.".to_string());
    }
    let id = id_of(day, key);
    let stored = Stored { down: down.to_string(), up: up.to_string(), down_kept: !down.is_empty(), up_kept: !up.is_empty(), ..Stored::default() };
    change_year(dir, &day.to_string(), |entries| -> Result<(), String> {
        if entries.get(&id).is_some_and(|s| !s.hidden()) {
            return Err(format!("{id}: there is one already; change its times instead"));
        }
        entries.insert(id.clone(), stored.clone());
        Ok(())
    })??;
    entry_from(&id, &stored).ok_or_else(|| format!("{id}: not an entry of the record"))
}

/// A night a watch measured that nobody said, offered for the record (`offers`).
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// The entry it would make (`id_of`).
    pub id: String,
    pub day: String,
    /// Falling asleep and waking, as the record writes them.
    pub down: String,
    pub up: String,
}

/// How many nights back a watch's night is offered for.
pub const OFFERED_NIGHTS: i64 = 7;

/// The nights of the last week a watch measured, plausible (`Reading::night`),
/// that nobody said: no entry in the record, none deleted there, nothing said
/// on the days' file. Newest first. Offered, never written by itself.
pub fn offers(dir: &Path, readings: &[crate::readings::Reading], days: &Days, today: Date, zone: &TimeZone) -> Vec<Offer> {
    let from = today.checked_sub(jiff::Span::new().days(OFFERED_NIGHTS - 1)).unwrap_or(today);
    crate::readings::between(readings, from, today)
        .iter()
        .rev()
        .filter_map(|r| r.night(zone))
        .filter(|night| !days.night_said(night.evening))
        .map(|night| Offer { id: id_of(night.evening, "sleep"), day: night.evening.to_string(), down: moment(&night.asleep), up: moment(&night.woke) })
        .filter(|offer| path_of(dir, &offer.day).ok().and_then(|p| read_year(&p)).is_none_or(|y| !y.entries.contains_key(&offer.id)))
        .collect()
}

/// An offer answered: taken (`take`), its times kept as the watch's
/// (`measured`), or left, marked so that it is never offered again (`left`).
/// Refused once there is something for that night. What it did, for Undo.
pub fn answer_offer(dir: &Path, offer: &Offer, take: bool) -> Result<Done, String> {
    change_year(dir, &offer.day, |entries| {
        if entries.contains_key(&offer.id) {
            return Err(format!("{}: there is one already", offer.id));
        }
        let after = if take { Stored { down: offer.down.clone(), up: offer.up.clone(), measured: true, ..Stored::default() } } else { Stored { left: true, ..Stored::default() } };
        entries.insert(offer.id.clone(), after.clone());
        Ok(Done { id: offer.id.clone(), before: None, after: Some(after) })
    })?
}

/// Every entry kept in `dir`, by day, those deleted left out; a year's file
/// that does not read is passed over here (its first writer sets it aside:
/// `set_aside_in` then says it).
pub fn all_in(dir: &Path) -> Vec<Entry> {
    let Ok(read) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    paths.sort();
    let mut out: Vec<Entry> = paths.iter().filter_map(|p| read_year(p)).flat_map(|y| y.entries.into_iter().filter_map(|(id, stored)| entry_from(&id, &stored)).collect::<Vec<_>>()).collect();
    out.sort_by(|a, b| (a.day.as_str(), a.kind != NIGHT, a.id.as_str()).cmp(&(b.day.as_str(), b.kind != NIGHT, b.id.as_str())));
    out
}

/// Entry `id`, as kept; none when deleted or not there.
pub fn get_in(dir: &Path, id: &str) -> Option<Entry> {
    let (day, _) = key_of(id)?;
    let year = read_year(&path_of(dir, &day.to_string()).ok()?)?;
    entry_from(id, year.entries.get(id)?)
}

/// The entries whose day is from `from` to `to`, both included.
pub fn between(entries: &[Entry], from: Date, to: Date) -> Vec<Entry> {
    entries.iter().filter(|e| e.day.parse::<Date>().is_ok_and(|d| d >= from && d <= to)).cloned().collect()
}

/// One of an entry's two instants as the person said it: its time on the
/// clock where it was said ("23:10"), and the instant.
pub fn said_at(when: &str) -> Option<(String, jiff::Timestamp)> {
    let at = when.parse::<jiff::Timestamp>().ok()?;
    let clock = when.split_once('T')?.1.get(..5)?.to_string();
    Some((clock, at))
}

/// Minutes in bed of an entry with both times said.
pub fn in_bed(entry: &Entry) -> Option<i64> {
    let (_, down) = said_at(&entry.down)?;
    let (_, up) = said_at(&entry.up)?;
    let minutes = (up.as_second() - down.as_second()) / 60;
    (minutes > 0).then_some(minutes)
}

/// The middle value, and the two ends, of `values` (none when empty): never an average.
fn middle(mut values: Vec<i64>) -> Option<(i64, i64, i64)> {
    values.sort_unstable();
    let (first, last) = (*values.first()?, *values.last()?);
    Some((values[values.len() / 2], first, last))
}

/// The four plain lines of a period, as numbers (design §10.4): the usual
/// bedtime and its range, the usual rising and its range (minutes after
/// midnight; a bedtime after midnight past 24:00, so that 01:30 is later than
/// 23:00), the usual time in bed (minutes), the naps said and their usual
/// length. The middle value and the two ends; no average, no trend.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Lines {
    pub bed: Option<(i64, i64, i64)>,
    pub up: Option<(i64, i64, i64)>,
    pub in_bed: Option<i64>,
    pub naps: usize,
    pub nap_minutes: Option<i64>,
}

/// Minutes after midnight of a time on the clock ("01:30" → 90).
fn minutes_of(clock: &str) -> Option<i64> {
    let (h, m) = clock.split_once(':')?;
    Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?)
}

/// `Lines` of `entries` (one period's), of what was said alone: a watch's night (`measured`) is not hours in bed.
pub fn lines(entries: &[Entry]) -> Lines {
    let nights: Vec<&Entry> = entries.iter().filter(|e| e.kind == NIGHT && !e.measured).collect();
    let naps: Vec<&Entry> = entries.iter().filter(|e| e.kind == NAP).collect();
    let clock = |when: &str| said_at(when).and_then(|(c, _)| minutes_of(&c));
    Lines {
        bed: middle(nights.iter().filter_map(|e| clock(&e.down)).map(|m| if m < 12 * 60 { m + 24 * 60 } else { m }).collect()),
        up: middle(nights.iter().filter_map(|e| clock(&e.up)).collect()),
        in_bed: middle(nights.iter().filter_map(|e| in_bed(e)).collect()).map(|(m, _, _)| m),
        naps: naps.iter().filter(|e| !e.down.is_empty() || !e.up.is_empty()).count(),
        nap_minutes: middle(naps.iter().filter_map(|e| in_bed(e)).collect()).map(|(m, _, _)| m),
    }
}

/// One bar of the diary's line: minutes from the line's noon (0 to 1440),
/// `from` or `to` none when that time was not said (its end left open).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bar {
    pub id: String,
    pub kind: String,
    pub from: Option<i64>,
    pub to: Option<i64>,
}

/// The diary's line of `day` (noon to the next noon, so that no night is
/// cut): the bars of the entries that begin in it, placed in `zone`.
pub fn bars_of(entries: &[Entry], day: Date, zone: &TimeZone) -> Vec<Bar> {
    let Ok(noon) = day.to_datetime(Time::new(12, 0, 0, 0).unwrap_or(Time::midnight())).to_zoned(zone.clone()) else { return Vec::new() };
    let start = noon.timestamp().as_second();
    let end = noon.checked_add(jiff::Span::new().days(1)).map_or(start + 86_400, |z| z.timestamp().as_second());
    let place = |when: &str| said_at(when).map(|(_, at)| ((at.as_second() - start) / 60).clamp(0, (end - start) / 60));
    entries
        .iter()
        .filter(|e| {
            let first = said_at(&e.down).or_else(|| said_at(&e.up)).map(|(_, at)| at.as_second());
            first.is_some_and(|at| at >= start && at < end)
        })
        .map(|e| Bar { id: e.id.clone(), kind: e.kind.clone(), from: place(&e.down), to: place(&e.up) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        crate::config::stand_ins_only();
        let dir = crate::config::cache_dir().join(format!("sleep-tests-{name}-{}", std::process::id()));
        let _ = crate::files::remove_dir_all(&dir);
        crate::files::create_dir_all(&dir).unwrap();
        dir
    }

    fn night(down: &str, up: &str) -> DayBlock {
        DayBlock { down: down.into(), up: up.into(), ..DayBlock::default() }
    }

    /// The design's entries: a night from its evening to the next morning, a nap of its day;
    /// instants with their offsets; the file one table per entry by its id (R92-1), its kind
    /// and day read from the id, the header and the format first.
    #[test]
    fn an_entry_reads_as_the_days_file_said_it() {
        let night = entry_of(day("2026-12-22"), "sleep", &night("23:10", "07:05"), &zone()).unwrap();
        assert_eq!((night.id.as_str(), night.kind.as_str(), night.down.as_str(), night.up.as_str()), ("2026-12-22-night", NIGHT, "2026-12-22T23:10:00+01:00", "2026-12-23T07:05:00+01:00"));
        let late = entry_of(day("2026-12-22"), "sleep", &self::night("01:30", "09:10"), &zone()).unwrap();
        assert_eq!((late.down.as_str(), late.up.as_str()), ("2026-12-23T01:30:00+01:00", "2026-12-23T09:10:00+01:00"), "before noon: the next morning");
        let back = entry_of(day("2026-12-22"), "sleep", &self::night("22:00", "23:50"), &zone()).unwrap();
        assert_eq!(back.up, "2026-12-22T23:50:00+01:00", "up the same evening, after lying down");
        let nap = entry_of(day("2026-12-23"), "nap:0", &self::night("14:20", ""), &zone()).unwrap();
        assert_eq!((nap.id.as_str(), nap.kind.as_str(), nap.down.as_str(), nap.up.as_str()), ("2026-12-23-nap-0", NAP, "2026-12-23T14:20:00+01:00", ""));
        let added = DayBlock { kind: "nap".into(), down: "15:00".into(), ..DayBlock::default() };
        assert_eq!(entry_of(day("2026-12-23"), "added-1", &added, &zone()).unwrap().id, "2026-12-23-added-1");
        assert_eq!(entry_of(day("2026-12-23"), "meal:1", &self::night("12:00", "12:30"), &zone()), None, "nothing of meals");
        assert_eq!(entry_of(day("2026-12-23"), "sleep", &DayBlock { at: "23:00".into(), ..DayBlock::default() }, &zone()), None, "nothing said: no line");
        let dir = folder("file");
        write_said_in(&dir, &night, &["down", "up"]).unwrap();
        write_said_in(&dir, &nap, &["down"]).unwrap();
        let text = crate::files::read_to_string(dir.join("2026.toml")).unwrap();
        assert!(text.starts_with(HEADER), "{text}");
        // Written whole beside, then moved; private from its creation (review 92 R92-17).
        assert!(!dir.join("2026.toml.new").exists(), "nothing left beside");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(dir.join("2026.toml")).unwrap().permissions().mode() & 0o777, 0o600, "the year's file is the person's alone");
        }
        assert!(text.contains("format = 1") && text.contains("[entry.") && text.contains("2026-12-22-night") && text.contains("down = 2026-12-22T23:10:00+01:00"), "one table per entry: {text}");
        assert!(!text.contains("kind") && !text.contains("day ="), "its kind and day read from its id: {text}");
        assert_eq!(all_in(&dir), vec![night, nap]);
        assert_eq!(key_of("2026-12-23-nap-0"), Some((day("2026-12-23"), "nap:0".to_string())));
        assert_eq!(key_of("2026-12-22-night"), Some((day("2026-12-22"), "sleep".to_string())));
        assert_eq!(key_of("2026-12-22night"), None);
        assert_eq!(key_of("../x"), None);
    }

    /// A crash between the days' file and the record: `keep_in` mends it from the days'
    /// file; it only adds, never changes a time, never fills one set or cleared in the
    /// record (R92-6), and keeps a later version's fields.
    #[test]
    fn keep_adds_and_never_changes() {
        let dir = folder("keep");
        let mut days = Days::default();
        days.change(day("2026-12-22"), "sleep", |b| b.down = "23:10".into());
        days.change(day("2026-12-23"), "meal:1", |b| b.at = "12:40".into());
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 1, "the night said, written by none: added");
        assert_eq!(all_in(&dir).len(), 1, "nothing of meals");
        // Corrected in the record; the days' file then says its waking.
        change_in(&dir, "2026-12-22-night", "down", "2026-12-22T22:50:00+01:00").unwrap();
        days.change(day("2026-12-22"), "sleep", |b| b.up = "07:05".into());
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 1, "the empty time filled");
        let kept = get_in(&dir, "2026-12-22-night").unwrap();
        assert_eq!((kept.down.as_str(), kept.up.as_str(), kept.down_kept, kept.up_kept), ("2026-12-22T22:50:00+01:00", "2026-12-23T07:05:00+01:00", true, false), "the correction kept");
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 0, "nothing more");
        // A waking cleared in the record stays cleared: the days' file still says 07:05.
        change_in(&dir, "2026-12-22-night", "up", "").unwrap();
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 0);
        assert_eq!(get_in(&dir, "2026-12-22-night").unwrap().up, "", "a cleared time is never filled again");
        // A later version's field stays.
        let path = dir.join("2026.toml");
        let text = crate::files::read_to_string(&path).unwrap().replace("down_kept = true", "down_kept = true\nawake = 2");
        crate::files::write(&path, text).unwrap();
        change_in(&dir, "2026-12-22-night", "up", "2026-12-23T07:20:00+01:00").unwrap();
        assert!(crate::files::read_to_string(&path).unwrap().contains("awake = 2"));
        assert_eq!(get_in(&dir, "2026-12-22-night").unwrap().later.get("awake").and_then(toml::Value::as_integer), Some(2));
    }

    /// A statement writes the times it said, and only those; Undo puts the entry back.
    #[test]
    fn a_statement_writes_what_it_said_and_undo_puts_it_back() {
        let dir = folder("said");
        let bed = entry_of(day("2026-12-22"), "sleep", &night("23:10", ""), &zone()).unwrap();
        assert_eq!(write_said_in(&dir, &bed, &["down"]).unwrap(), None);
        change_in(&dir, &bed.id, "down", "2026-12-22T22:55:00+01:00").unwrap();
        let up = entry_of(day("2026-12-22"), "sleep", &night("23:10", "07:05"), &zone()).unwrap();
        let was = write_said_in(&dir, &up, &["up"]).unwrap();
        let now = get_in(&dir, &bed.id).unwrap();
        assert_eq!((now.down.as_str(), now.up.as_str()), ("2026-12-22T22:55:00+01:00", "2026-12-23T07:05:00+01:00"), "the bedtime corrected stays");
        // Back to bed: the waking cleared.
        write_said_in(&dir, &entry_of(day("2026-12-22"), "sleep", &night("23:10", ""), &zone()).unwrap(), &["up"]).unwrap();
        assert_eq!(get_in(&dir, &bed.id).unwrap().up, "");
        put_back_in(&dir, &bed.id, was.as_ref()).unwrap();
        assert_eq!(get_in(&dir, &bed.id).unwrap().down, "2026-12-22T22:55:00+01:00");
        put_back_in(&dir, &bed.id, None).unwrap();
        assert_eq!(get_in(&dir, &bed.id), None, "the first statement undone: no entry");
        // An Undo that compares (review 94 R94-4): put back only while the entry holds what its write left.
        let first = write_said_seen(&dir, &bed, &["down"]).unwrap();
        assert_eq!((first.before.clone(), first.after.as_ref().map(|s| s.down.clone())), (None, Some(bed.down.clone())));
        let later = entry_of(day("2026-12-22"), "sleep", &night("23:40", ""), &zone()).unwrap();
        write_said_in(&dir, &later, &["down"]).unwrap();
        assert_eq!(put_back_if(&dir, &first), Ok(false), "a newer statement came since: too late");
        assert_eq!(get_in(&dir, &bed.id).unwrap().down, later.down, "the newer one stays");
        let newest = write_said_seen(&dir, &bed, &["down"]).unwrap();
        assert_eq!(put_back_if(&dir, &newest), Ok(true));
        assert_eq!(get_in(&dir, &bed.id).unwrap().down, later.down, "its own write undone, the one before back");
        // A correction and a deletion, as the line's card makes them, compared the same way.
        let before = change_in(&dir, &bed.id, "down", "2026-12-22T22:30:00+01:00").unwrap().0;
        let corrected = Done { id: bed.id.clone(), before: Some(before.clone()), after: Some(changed(&before, "down", "2026-12-22T22:30:00+01:00")) };
        let gone = delete_in(&dir, &bed.id).unwrap().unwrap();
        assert_eq!(put_back_if(&dir, &corrected), Ok(false), "deleted since: the correction's Undo leaves it");
        assert_eq!(put_back_if(&dir, &Done { id: bed.id.clone(), before: Some(gone.clone()), after: Some(deleted(&gone)) }), Ok(true));
        assert_eq!(put_back_if(&dir, &corrected), Ok(true), "the deletion undone: the correction's Undo now holds");
        assert_eq!(get_in(&dir, &bed.id).unwrap().down, later.down);
    }

    /// A nap ended in the minute it began lasts nothing, never a day; its start corrected, it lasts
    /// what was said. One an earlier Sioul wrote a day too long reads right, its start corrected too.
    #[test]
    fn a_nap_never_lasts_a_day() {
        let dir = folder("short-nap");
        let nap = DayBlock { kind: NAP.into(), ..night("14:13", "14:13") };
        let said = entry_of(day("2026-12-22"), "nap:0", &nap, &zone()).unwrap();
        assert_eq!((said.down.as_str(), said.up.as_str()), ("2026-12-22T14:13:00+01:00", "2026-12-22T14:13:00+01:00"));
        assert_eq!(in_bed(&said), None);
        write_said_in(&dir, &said, &["down", "up"]).unwrap();
        let start = typed(&said, "down", "13:40", &zone()).unwrap();
        assert_eq!(in_bed(&change_in(&dir, &said.id, "down", &start).unwrap().1), Some(33));
        // As an earlier Sioul wrote it.
        for (start, minutes) in [("13:40", 33), ("14:00", 13)] {
            write_said_in(&dir, &Entry { up: "2026-12-23T14:13:00+01:00".into(), ..said.clone() }, &["down", "up"]).unwrap();
            assert_eq!(in_bed(&get_in(&dir, &said.id).unwrap()), None);
            let start = typed(&said, "down", start, &zone()).unwrap();
            assert_eq!(in_bed(&change_in(&dir, &said.id, "down", &start).unwrap().1), Some(minutes));
        }
        // Past midnight, it still ends the next day; a night a minute long is not a day either.
        let late = DayBlock { kind: NAP.into(), ..night("23:50", "00:20") };
        assert_eq!(in_bed(&entry_of(day("2026-12-22"), "nap:0", &late, &zone()).unwrap()), Some(30));
        assert_eq!(in_bed(&entry_of(day("2026-12-22"), "sleep", &night("23:10", "23:10"), &zone()).unwrap()), None);
        assert_eq!(in_bed(&entry_of(day("2026-12-22"), "sleep", &night("23:10", "23:05"), &zone()).unwrap()), Some(23 * 60 + 55));
    }

    /// A deletion marks the entry in the record alone (R92-3): hidden, its times cleared,
    /// `keep_in` never brings it back, the days' file untouched; Undo puts it back whole;
    /// a new statement for that night takes the mark off.
    #[test]
    fn a_deletion_does_not_come_back() {
        let dir = folder("delete");
        let mut days = Days::default();
        days.change(day("2026-12-22"), "sleep", |b| {
            b.down = "23:10".into();
            b.up = "07:05".into();
        });
        keep_in(&dir, &days, &zone()).unwrap();
        let before = delete_in(&dir, "2026-12-22-night").unwrap().expect("there");
        assert!(all_in(&dir).is_empty() && get_in(&dir, "2026-12-22-night").is_none(), "hidden");
        let text = crate::files::read_to_string(dir.join("2026.toml")).unwrap();
        assert!(text.contains("gone = true") && !text.contains("down ="), "a mark in the record, its times cleared: {text}");
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 0);
        assert!(all_in(&dir).is_empty(), "not brought back from the days' file");
        assert_eq!(delete_in(&dir, "2026-12-22-night").unwrap(), None, "gone already: nothing");
        put_back_in(&dir, "2026-12-22-night", Some(&before)).unwrap();
        assert_eq!(get_in(&dir, "2026-12-22-night").unwrap().up, "2026-12-23T07:05:00+01:00", "Undo puts it back whole");
        delete_in(&dir, "2026-12-22-night").unwrap();
        let again = entry_of(day("2026-12-22"), "sleep", &night("23:40", ""), &zone()).unwrap();
        assert_eq!(write_said_in(&dir, &again, &["down"]).unwrap().map(|s| s.gone), Some(true));
        let back = get_in(&dir, "2026-12-22-night").unwrap();
        assert_eq!((back.down.as_str(), back.up.as_str()), ("2026-12-22T23:40:00+01:00", ""), "a new statement: the mark off, the old times gone");
    }

    /// A year's file that does not read is moved aside whole and written new, said by
    /// `set_aside_in` (R92-5); a newer Sioul's is never written into.
    #[test]
    fn a_file_that_does_not_read_is_set_aside() {
        let dir = folder("broken");
        let path = dir.join("2026.toml");
        crate::files::write(&path, "[[sleep]\nbroken").unwrap();
        // What an agent's Undo asks before a change (R92-18): this one is set aside, none read.
        assert!(!year_reads("[[sleep]\nbroken") && year_reads("") && year_reads("format = 1\n") && year_reads("\u{feff}format = 2\n"));
        assert!(all_in(&dir).is_empty(), "passed over while read");
        let bed = entry_of(day("2026-12-22"), "sleep", &night("23:10", ""), &zone()).unwrap();
        assert_eq!(write_said_in(&dir, &bed, &["down"]), Ok(None), "written over an empty one");
        assert_eq!(all_in(&dir), vec![bed.clone()]);
        let aside = set_aside_in(&dir);
        assert_eq!(aside.len(), 1, "{aside:?}");
        assert_eq!(crate::files::read_to_string(dir.join(&aside[0])).unwrap(), "[[sleep]\nbroken", "moved aside whole, byte for byte");
        crate::files::write(&path, "format = 2\n").unwrap();
        assert!(write_said_in(&dir, &bed, &["down"]).is_err_and(|e| e.contains("newer")));
        assert_eq!(crate::files::read_to_string(&path).unwrap(), "format = 2\n");
    }

    /// Every writer of the days' file hands what it changed: the times that changed
    /// go to the record, a meal or a change of no time nothing.
    #[test]
    fn what_a_day_s_change_said_goes_to_the_record() {
        let dir = folder("from");
        let wrote = night("23:10", "");
        let (id, back) = said_from(&dir, day("2026-12-22"), "sleep", None, Some(&wrote), &zone()).unwrap().unwrap();
        assert_eq!((id.as_str(), back), ("2026-12-22-night", None));
        let up = night("23:10", "07:05");
        assert!(said_from(&dir, day("2026-12-22"), "sleep", Some(&wrote), Some(&up), &zone()).unwrap().is_some());
        assert_eq!(get_in(&dir, "2026-12-22-night").unwrap().up, "2026-12-23T07:05:00+01:00");
        let moved = DayBlock { wake: "08:00".into(), ..up.clone() };
        assert_eq!(said_from(&dir, day("2026-12-22"), "sleep", Some(&up), Some(&moved), &zone()).unwrap(), None, "no time said changed");
        assert_eq!(said_from(&dir, day("2026-12-22"), "meal:1", None, Some(&DayBlock { at: "12:40".into(), taken: true, ..DayBlock::default() }), &zone()).unwrap(), None);
        // A change of the whole file (an agent's): the nights and naps it touched, each once.
        let mut before = Days::default();
        before.change(day("2026-12-23"), "nap:0", |b| b.down = "14:00".into());
        let mut after = before.clone();
        after.change(day("2026-12-23"), "nap:0", |b| b.up = "14:30".into());
        after.change(day("2026-12-23"), "meal:1", |b| b.taken = true);
        assert_eq!(said_between(&dir, &before, &after, &zone()).unwrap(), vec!["2026-12-23-nap-0".to_string()]);
        assert_eq!(get_in(&dir, "2026-12-23-nap-0").unwrap().up, "2026-12-23T14:30:00+01:00");
        // Both cleared (a statement undone in the days' file): the entry goes.
        said_from(&dir, day("2026-12-22"), "sleep", Some(&up), None, &zone()).unwrap();
        assert_eq!(get_in(&dir, "2026-12-22-night"), None);
    }

    /// Changes and additions refuse what does not read, and never make a getting up
    /// before its lying down; times typed on the clock are placed as statements place them.
    #[test]
    fn changes_are_checked() {
        let dir = folder("change");
        let added = add_in(&dir, day("2026-12-20"), "sleep", NIGHT, "2026-12-20T23:00:00+01:00", "").unwrap();
        assert_eq!((added.id.as_str(), added.down_kept, added.up_kept), ("2026-12-20-night", true, false));
        assert!(add_in(&dir, day("2026-12-20"), "sleep", NIGHT, "2026-12-20T23:30:00+01:00", "").is_err(), "one there already");
        assert!(add_in(&dir, day("2026-12-20"), "nap:0", NIGHT, "2026-12-20T14:00:00+01:00", "").is_err(), "a nap's block is no night");
        assert!(change_in(&dir, &added.id, "up", "2026-12-20T22:00:00+01:00").is_err(), "before lying down");
        assert!(change_in(&dir, &added.id, "down", "").is_err(), "no time left: a deletion");
        assert!(change_in(&dir, &added.id, "quality", "good").is_err());
        assert_eq!(typed(&added, "up", "07:15", &zone()).unwrap(), "2026-12-21T07:15:00+01:00");
        assert_eq!(typed(&added, "down", "00:40", &zone()).unwrap(), "2026-12-21T00:40:00+01:00");
        for hour in ["7h", "20:4", "20:", "20"] {
            assert!(typed(&added, "up", hour, &zone()).is_err(), "{hour}");
        }
        delete_in(&dir, &added.id).unwrap();
        assert!(change_in(&dir, &added.id, "up", "2026-12-21T07:00:00+01:00").is_err(), "a deleted entry is not changed");
        assert!(add_in(&dir, day("2026-12-20"), "sleep", NIGHT, "2026-12-20T23:30:00+01:00", "").is_ok(), "one deleted may be added again");
    }

    /// The four lines: the middle value and the two ends; a bedtime after midnight
    /// later than one before; no average.
    #[test]
    fn the_period_s_lines_are_middles_and_ends() {
        let entry = |id: &str, kind: &str, down: &str, up: &str| Entry { id: id.into(), kind: kind.into(), day: id[..10].into(), down: down.into(), up: up.into(), ..Entry::default() };
        let entries = vec![
            entry("2026-12-20-night", NIGHT, "2026-12-20T22:50:00+01:00", "2026-12-21T06:50:00+01:00"),
            entry("2026-12-21-night", NIGHT, "2026-12-22T01:30:00+01:00", "2026-12-22T09:10:00+01:00"),
            entry("2026-12-22-night", NIGHT, "2026-12-22T23:35:00+01:00", ""),
            entry("2026-12-21-nap-0", NAP, "2026-12-21T14:00:00+01:00", "2026-12-21T14:25:00+01:00"),
        ];
        let read = lines(&entries);
        assert_eq!(read.bed, Some((23 * 60 + 35, 22 * 60 + 50, 25 * 60 + 30)));
        assert_eq!(read.up, Some((9 * 60 + 10, 6 * 60 + 50, 9 * 60 + 10)));
        assert_eq!(read.in_bed, Some(480));
        assert_eq!((read.naps, read.nap_minutes), (1, Some(25)));
        assert_eq!(lines(&[]), Lines::default(), "an empty period says nothing");
        let bars = bars_of(&entries, day("2026-12-21"), &zone());
        assert_eq!(bars.iter().map(|b| (b.id.as_str(), b.from, b.to)).collect::<Vec<_>>(), vec![("2026-12-21-night", Some(13 * 60 + 30), Some(1270)), ("2026-12-21-nap-0", Some(120), Some(145))]);
        let open = bars_of(&entries, day("2026-12-22"), &zone());
        assert_eq!(open.iter().map(|b| (b.from, b.to)).collect::<Vec<_>>(), vec![(Some(11 * 60 + 35), None)], "its end left open");
    }

    /// A watch's night is offered only for a night nobody said, taken as the
    /// watch's or left for good, each undone; what the person says of it later
    /// takes its place whole.
    #[test]
    fn a_watch_s_night_is_offered_for_a_night_nobody_said() {
        use crate::readings::{Reading, Stored as Read};
        let dir = folder("offers");
        let read = |d: &str, asleep: &str, woke: &str| Reading { day: d.into(), stored: Read { asleep: asleep.into(), woke: woke.into(), ..Read::default() } };
        let readings = vec![read("2026-12-21", "2026-12-20T23:00:00+01:00", "2026-12-21T07:00:00+01:00"), read("2026-12-22", "2026-12-21T22:30:00Z", "2026-12-22T06:00:00Z"), read("2026-12-23", "2026-12-21T06:00:00Z", "2026-12-23T07:00:00Z")];
        let mut days = Days::default();
        let ids = |days: &Days| offers(&dir, &readings, days, day("2026-12-23"), &zone()).into_iter().map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(ids(&days), ["2026-12-21-night", "2026-12-20-night"], "the night of two days is no night");
        let first = offers(&dir, &readings, &days, day("2026-12-23"), &zone()).remove(0);
        assert_eq!(first.down, "2026-12-21T23:30:00+01:00", "on the clock here");
        let done = answer_offer(&dir, &first, true).unwrap();
        assert!(get_in(&dir, &first.id).unwrap().measured);
        assert_eq!(lines(&all_in(&dir)).in_bed, None, "never counted as hours in bed");
        assert!(answer_offer(&dir, &first, true).is_err(), "once");
        assert!(put_back_if(&dir, &done).unwrap());
        let left = answer_offer(&dir, &first, false).unwrap();
        assert_eq!(ids(&days), ["2026-12-20-night"], "left: never offered again");
        assert!(get_in(&dir, &first.id).is_none() && all_in(&dir).is_empty(), "nothing to show");
        // The night said on another device, not read here when it was left out.
        let mut elsewhere = Days::default();
        elsewhere.change(day("2026-12-21"), "sleep", |b| b.up = "07:20".into());
        assert_eq!(keep_in(&dir, &elsewhere, &zone()).unwrap(), 1, "an offer left out hides no word");
        assert_eq!(get_in(&dir, &first.id).unwrap().up, "2026-12-22T07:20:00+01:00");
        put_back_in(&dir, &first.id, left.after.as_ref()).unwrap();
        assert!(put_back_if(&dir, &left).unwrap());
        answer_offer(&dir, &first, true).unwrap();
        // One time corrected: the other is still the watch's, and is said so; both, the night is the person's.
        let (before, corrected) = change_in(&dir, &first.id, "up", "2026-12-22T07:10:00+01:00").unwrap();
        assert!(corrected.measured && corrected.down == first.down);
        let (_, both) = change_in(&dir, &first.id, "down", "2026-12-21T23:50:00+01:00").unwrap();
        assert!(!both.measured && lines(&all_in(&dir)).in_bed.is_some(), "counted as said");
        // Taken here while added whole elsewhere: both writes merged, the night is the person's.
        assert!(!entry_from(&first.id, &Stored { down_kept: true, up_kept: true, ..before.clone() }).unwrap().measured);
        put_back_in(&dir, &first.id, Some(&before)).unwrap();
        days.change(day("2026-12-21"), "sleep", |b| b.up = "07:20".into());
        said_from(&dir, day("2026-12-21"), "sleep", None, days.get(day("2026-12-21"), "sleep"), &zone()).unwrap();
        let said = get_in(&dir, &first.id).unwrap();
        assert_eq!((said.measured, said.down.as_str(), said.up.as_str()), (false, "", "2026-12-22T07:20:00+01:00"), "the word takes its place");
        days.change(day("2026-12-20"), "sleep", |b| b.down = "23:40".into());
        assert!(ids(&days).is_empty(), "said on the days' file");
        let _ = crate::files::remove_dir_all(&dir);
    }

    /// Invariant 11: the plan, the chain, the notices and the reviews never open the
    /// record: no other module of the core names it.
    #[test]
    fn nothing_else_reads_the_record() {
        assert!(!include_str!("readings.rs").contains("crate::sleep"), "the readings never read the record");
        for (name, code) in [
            ("plan.rs", include_str!("plan.rs")),
            ("needs.rs", include_str!("needs.rs")),
            ("capacity.rs", include_str!("capacity.rs")),
            ("days.rs", include_str!("days.rs")),
            ("dayview.rs", include_str!("dayview.rs")),
            ("quiet.rs", include_str!("quiet.rs")),
            ("statements.rs", include_str!("statements.rs")),
            ("notice.rs", include_str!("notice.rs")),
        ] {
            assert!(!code.contains("crate::sleep") && !code.contains("sleep::folder") && !code.contains("sleep::all_in"), "{name} reads the record");
        }
    }
}
