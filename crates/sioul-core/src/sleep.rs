// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The record of sleep (docs/health.md, « Sleep noted »): the nights and the
//! naps as the person said them, two times each, lying down and getting up.
//! Hours in bed, never hours slept; nothing else is kept: no length stored,
//! no quality, no score, no count, no goal.
//!
//! One file a year, `sleep/<year>.toml` of Sioul's own data (the year of the
//! entry's day), its own format number (`FORMAT`), readable and editable by
//! hand. An entry is named by its day and its block (`id_of`:
//! "2026-12-22-night", "2026-12-23-nap-0"), the same on every device, so that
//! a bedtime said on the phone and a waking said on the computer are one
//! entry once the sharing brings them together (`sioul_sync::share::SLEEP`,
//! the health part, each entry by its id).
//!
//! Written with the statement, right after the days' file, on the
//! statement's own thread, under the year file's lock (`write_said_in`).
//! `keep_in` also fills what is missing from the days' file at each exchange
//! and each reading of the view: it only adds an entry or an empty time,
//! never changes one, so that a crash between the two writes loses nothing
//! and a time corrected in the record is never written over. A deletion
//! (`delete_in`) takes the entry out and clears its times in the days' file
//! in the same act, so that `keep_in` never brings it back.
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
/// a higher one; what this version does not know of it is kept as it is.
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
/// is empty: never filled by the plan nor guessed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Its day and its block (`id_of`).
    pub id: String,
    /// `NIGHT` or `NAP`.
    pub kind: String,
    /// The day it belongs to (a night: the evening it begins on, as the days'
    /// file names it), `2026-12-22`; a bare TOML date in the file.
    #[serde(serialize_with = "as_datetime", deserialize_with = "text")]
    pub day: String,
    /// Lying down, said; "" not said.
    #[serde(default, skip_serializing_if = "String::is_empty", serialize_with = "as_datetime", deserialize_with = "text")]
    pub down: String,
    /// Getting up, said; "" not said.
    #[serde(default, skip_serializing_if = "String::is_empty", serialize_with = "as_datetime", deserialize_with = "text")]
    pub up: String,
    /// What a later version writes in an entry, kept as it is.
    #[serde(flatten)]
    pub later: toml::Table,
}

/// A date or a date-time as the file holds it, TOML's own or a string, as text.
fn text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match toml::Value::deserialize(d)? {
        toml::Value::Datetime(when) => Ok(when.to_string()),
        toml::Value::String(when) => Ok(when),
        other => Err(serde::de::Error::custom(format!("a date or a time expected, not {other}"))),
    }
}

/// A date or a date-time written bare, as TOML writes them (`day = 2026-12-22`); one
/// that does not read as such, as a string.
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
    #[serde(default, rename = "sleep")]
    entries: Vec<Entry>,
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
    let rest = id.get(11..)?;
    let key = if rest == NIGHT {
        "sleep".to_string()
    } else if let Some(n) = rest.strip_prefix("nap-") {
        format!("nap:{n}")
    } else {
        rest.to_string()
    };
    Some((day, key))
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

/// An instant as the record writes it: its date and time on the clock, and its offset.
fn moment(when: &Zoned) -> String {
    when.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// A time on the clock placed for an entry of `day`: lying down (`after`
/// none) the night's before noon the next morning's, a nap's on its day;
/// getting up, the first such time after `after` (its lying down), else after
/// the evening for a night, the day's start for a nap.
fn placed(day: Date, night: bool, time: Time, after: Option<&Zoned>, zone: &TimeZone) -> Option<Zoned> {
    let at = |on: Date| on.to_datetime(time).to_zoned(zone.clone()).ok();
    let Some(after) = after else {
        return if night && time.hour() < 12 { at(day.tomorrow().ok()?) } else { at(day) };
    };
    let base = after.timestamp();
    [Some(day), day.tomorrow().ok(), day.tomorrow().ok().and_then(|d| d.tomorrow().ok())].into_iter().flatten().filter_map(at).find(|z| z.timestamp() > base)
}

/// The entry a block of the days' file makes from the times said on it
/// (`down`, `up`, "HH:MM"), placed in `zone`: none for a meal or a block
/// with neither said.
pub fn entry_of(day: Date, key: &str, block: &DayBlock, zone: &TimeZone) -> Option<Entry> {
    let kind = kind_of(key, block)?;
    let night = kind == NIGHT;
    let down = clock_of(&block.down).and_then(|t| placed(day, night, t, None, zone));
    let evening = day.to_datetime(Time::new(if night { 18 } else { 0 }, 0, 0, 0).unwrap_or(Time::midnight())).to_zoned(zone.clone()).ok();
    let from = down.clone().or_else(|| evening.and_then(|e| e.checked_sub(jiff::Span::new().seconds(1)).ok()));
    let up = clock_of(&block.up).and_then(|t| placed(day, night, t, from.as_ref(), zone));
    if down.is_none() && up.is_none() {
        return None;
    }
    Some(Entry { id: id_of(day, key), kind: kind.to_string(), day: day.to_string(), down: down.as_ref().map(moment).unwrap_or_default(), up: up.as_ref().map(moment).unwrap_or_default(), later: toml::Table::new() })
}

/// The year file an entry of `day` lives in.
fn path_of(dir: &Path, day: &str) -> Result<PathBuf, String> {
    let year = day.get(..4).filter(|y| y.chars().all(|c| c.is_ascii_digit())).ok_or_else(|| format!("{day}: not a day"))?;
    Ok(dir.join(format!("{year}.toml")))
}

/// A year's file, to show: none there, or one that does not read, reads empty
/// (a writer refuses it: `change_year`).
fn read_year(path: &Path) -> Option<Year> {
    toml::from_str::<Year>(&crate::files::read_to_string(path).ok()?).ok()
}

/// A year's file written whole beside its place, kept private (health), then
/// moved: never half a file. Its entries by day, the night first.
fn write_year(path: &Path, year: &mut Year) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    year.format = FORMAT;
    year.entries.sort_by(|a, b| (a.day.as_str(), a.kind != NIGHT, a.id.as_str()).cmp(&(b.day.as_str(), b.kind != NIGHT, b.id.as_str())));
    let text = toml::to_string(&*year).map_err(|e| e.to_string())?;
    let temporary = path.with_extension("toml.new");
    crate::files::write(&temporary, format!("{HEADER}{text}")).map_err(fail)?;
    crate::health::keep_private(&temporary);
    crate::files::rename(&temporary, path).map_err(fail)
}

/// The entries of `day`'s year changed by `change`, under that file's lock;
/// written only when something changed. A file there that does not read (a
/// hand edit cut short) is an error and left byte for byte
/// (`filelock::load_to_write`); one a newer Sioul wrote (`FORMAT` higher) is
/// never written into. What `change` returns.
fn change_year<R>(dir: &Path, day: &str, change: impl FnOnce(&mut Vec<Entry>) -> R) -> Result<R, String> {
    let path = path_of(dir, day)?;
    crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    crate::filelock::with_lock(&path, || -> Result<R, String> {
        let mut year: Year = crate::filelock::load_to_write(&path)?;
        if year.format > FORMAT {
            return Err(format!("{}: written by a newer Sioul (format {}): nothing was written", path.display(), year.format));
        }
        let before = year.entries.clone();
        let out = change(&mut year.entries);
        if year.entries != before {
            write_year(&path, &mut year)?;
        }
        Ok(out)
    })
}

/// What a statement said, put in the record (« Je vais me coucher », « Je me
/// lève », a nap begun or ended, a time typed afterwards): `fields` ("down",
/// "up") of entry `said` as the days' file says them now, an empty one
/// clearing the record's (back to bed the same night: the night goes on).
/// The other time stays as the record holds it (corrected there, perhaps).
/// The entry as it was before, for Undo (`put_back_in`); none: there was none.
pub fn write_said_in(dir: &Path, said: &Entry, fields: &[&str]) -> Result<Option<Entry>, String> {
    change_year(dir, &said.day, |entries| {
        let was = entries.iter().find(|e| e.id == said.id).cloned();
        let mut entry = was.clone().unwrap_or_else(|| Entry { up: String::new(), down: String::new(), ..said.clone() });
        for field in fields {
            match *field {
                "down" => entry.down = said.down.clone(),
                "up" => entry.up = said.up.clone(),
                _ => {}
            }
        }
        entries.retain(|e| e.id != said.id);
        if !(entry.down.is_empty() && entry.up.is_empty()) {
            entries.push(entry);
        }
        was
    })
}

/// What a change of the days' file said of block `key` on `day` (`was`
/// before, `wrote` after; none: not there), put in the record
/// (`write_said_in`): the times that changed, a cleared one cleared. Every
/// writer of a night or a nap calls it right after the days' file, on its own
/// thread: a statement, a time typed on the night's card, an agent's, a
/// phone's press. Nothing for a meal or when no time changed. The id and
/// the entry as it was before, for Undo (`put_back_in`).
pub fn said_from(dir: &Path, day: Date, key: &str, was: Option<&DayBlock>, wrote: Option<&DayBlock>, zone: &TimeZone) -> Result<Option<(String, Option<Entry>)>, String> {
    let empty = DayBlock::default();
    let (before, after) = (was.unwrap_or(&empty), wrote.unwrap_or(&empty));
    let Some(kind) = kind_of(key, after).or_else(|| kind_of(key, before)) else { return Ok(None) };
    let fields: Vec<&str> = [("down", before.down != after.down), ("up", before.up != after.up)].into_iter().filter(|(_, changed)| *changed).map(|(f, _)| f).collect();
    if fields.is_empty() {
        return Ok(None);
    }
    let said = entry_of(day, key, after, zone).unwrap_or_else(|| Entry { id: id_of(day, key), kind: kind.to_string(), day: day.to_string(), ..Entry::default() });
    let back = write_said_in(dir, &said, &fields)?;
    Ok(Some((said.id, back)))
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

/// Entry `id` put back as it was (`was`; none: taken out), under its year
/// file's lock: the Undo of a statement, a change or a deletion.
pub fn put_back_in(dir: &Path, id: &str, was: Option<&Entry>) -> Result<(), String> {
    let (day, _) = key_of(id).ok_or_else(|| format!("{id}: not an entry of the record"))?;
    change_year(dir, &day.to_string(), |entries| {
        entries.retain(|e| e.id != id);
        if let Some(was) = was {
            entries.push(was.clone());
        }
    })
}

/// What is missing from the record, filled from the days' file (each night
/// and nap with a time said there, `entry_of`): an entry added, or an empty
/// time filled. Never a time changed, nor a deleted entry brought back (its
/// deletion cleared its times in the days' file). How many entries changed.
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
                match entries.iter_mut().find(|e| e.id == entry.id) {
                    Some(kept) => {
                        let mut filled = false;
                        if kept.down.is_empty() && !entry.down.is_empty() {
                            kept.down = entry.down;
                            filled = true;
                        }
                        if kept.up.is_empty() && !entry.up.is_empty() {
                            kept.up = entry.up;
                            filled = true;
                        }
                        n += usize::from(filled);
                    }
                    None => {
                        entries.push(entry);
                        n += 1;
                    }
                }
            }
            n
        })?;
    }
    Ok(changed)
}

/// Entry `id` deleted from its year's file, and its times cleared in the
/// days' file (`days_path`, under its own lock) in the same act, so that
/// `keep_in` never brings it back; the removal of a keyed entry, which the
/// sharing carries. Nothing else goes: no note, no other file. The entry as
/// it was, for Undo; none: there was none.
pub fn delete_in(dir: &Path, days_path: &Path, id: &str, today: Date) -> Result<Option<Entry>, String> {
    let (day, key) = key_of(id).ok_or_else(|| format!("{id}: not an entry of the record"))?;
    let gone = change_year(dir, &day.to_string(), |entries| {
        let at = entries.iter().position(|e| e.id == id)?;
        Some(entries.remove(at))
    })?;
    if gone.is_some() {
        Days::change_file(days_path, today, |days| {
            if days.get(day, &key).is_some_and(|b| !b.down.is_empty() || !b.up.is_empty()) {
                days.change(day, &key, |b| {
                    b.down.clear();
                    b.up.clear();
                });
            }
        })?;
    }
    Ok(gone)
}

/// An instant typed for entry `entry`'s `field` ("down", "up"): a whole one
/// with its offset (`2026-12-22T23:10:00+01:00`) as it is, or a time on the
/// clock ("23:10") placed as a statement places it (`entry_of`: lying down
/// the night's before noon the next morning's; getting up the first such
/// time after lying down), in `zone`; "" clears it.
pub fn typed(entry: &Entry, field: &str, value: &str, zone: &TimeZone) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.len() > 5 {
        return value.parse::<jiff::Timestamp>().map(|_| value.to_string()).map_err(|_| format!("{value}: a time as 23:10, or 2026-12-22T23:10:00+01:00"));
    }
    let time = clock_of(value).ok_or_else(|| format!("{value}: a time as 23:10"))?;
    let day: Date = entry.day.parse().map_err(|_| format!("{}: not a day", entry.day))?;
    let night = entry.kind == NIGHT;
    let placed_at = if field == "up" {
        let down = entry.down.parse::<jiff::Timestamp>().ok().map(|t| t.to_zoned(zone.clone()));
        let evening = day.to_datetime(Time::new(if night { 18 } else { 0 }, 0, 0, 0).unwrap_or(Time::midnight())).to_zoned(zone.clone()).ok().and_then(|e| e.checked_sub(jiff::Span::new().seconds(1)).ok());
        placed(day, night, time, down.or(evening).as_ref(), zone)
    } else {
        placed(day, night, time, None, zone)
    };
    placed_at.as_ref().map(moment).ok_or_else(|| format!("{value}: no such time that day"))
}

/// One time of entry `id` changed (`field` "down" or "up"; `value` as
/// `typed` gives it, "" clearing it): the person's correction in the record's view or
/// an agent's, asked. Refused: another field, a time that does not read, a
/// getting up before its lying down, an entry left with no time (that is a
/// deletion). The entry before and after.
pub fn change_in(dir: &Path, id: &str, field: &str, value: &str) -> Result<(Entry, Entry), String> {
    if !matches!(field, "down" | "up") {
        return Err(format!("{field}: an entry's times are “down” and “up”"));
    }
    if !value.is_empty() && value.parse::<jiff::Timestamp>().is_err() {
        return Err(format!("{value}: an instant with its offset, as 2026-12-22T23:10:00+01:00"));
    }
    let (day, _) = key_of(id).ok_or_else(|| format!("{id}: not an entry of the record"))?;
    change_year(dir, &day.to_string(), |entries| -> Result<(Entry, Entry), String> {
        let entry = entries.iter_mut().find(|e| e.id == id).ok_or_else(|| format!("{id}: no such entry"))?;
        let before = entry.clone();
        let mut after = entry.clone();
        if field == "down" {
            after.down = value.to_string();
        } else {
            after.up = value.to_string();
        }
        if after.down.is_empty() && after.up.is_empty() {
            return Err("An entry keeps one time at least: Delete takes it out.".to_string());
        }
        if let (Ok(down), Ok(up)) = (after.down.parse::<jiff::Timestamp>(), after.up.parse::<jiff::Timestamp>())
            && up <= down
        {
            return Err("Getting up comes after lying down.".to_string());
        }
        *entry = after.clone();
        Ok((before, after))
    })?
}

/// A night or a nap added whole (an agent's, asked: one said afterwards):
/// its id made from its day and block, refused when one is there already.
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
        && u <= d
    {
        return Err("Getting up comes after lying down.".to_string());
    }
    let entry = Entry { id: id_of(day, key), kind: kind.to_string(), day: day.to_string(), down: down.to_string(), up: up.to_string(), later: toml::Table::new() };
    change_year(dir, &entry.day, |entries| -> Result<(), String> {
        if entries.iter().any(|e| e.id == entry.id) {
            return Err(format!("{}: there is one already; change its times instead", entry.id));
        }
        entries.push(entry.clone());
        Ok(())
    })??;
    Ok(entry)
}

/// Every entry kept in `dir`, by day; a year's file that does not read is
/// passed over (copied aside by `read_year`).
pub fn all_in(dir: &Path) -> Vec<Entry> {
    let Ok(read) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    paths.sort();
    let mut out: Vec<Entry> = paths.iter().filter_map(|p| read_year(p)).flat_map(|y| y.entries).collect();
    out.sort_by(|a, b| (a.day.as_str(), a.kind != NIGHT, a.id.as_str()).cmp(&(b.day.as_str(), b.kind != NIGHT, b.id.as_str())));
    out
}

/// Entry `id`, as kept.
pub fn get_in(dir: &Path, id: &str) -> Option<Entry> {
    let (day, _) = key_of(id)?;
    read_year(&path_of(dir, &day.to_string()).ok()?)?.entries.into_iter().find(|e| e.id == id)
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

/// `Lines` of `entries` (one period's).
pub fn lines(entries: &[Entry]) -> Lines {
    let nights: Vec<&Entry> = entries.iter().filter(|e| e.kind == NIGHT).collect();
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

    /// The design's file: a night from its evening to the next morning, a nap of its
    /// day; instants with their offsets; the header and the format first.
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
        // Written: the header, the format, a bare date and instants.
        let dir = folder("file");
        write_said_in(&dir, &night, &["down", "up"]).unwrap();
        let text = crate::files::read_to_string(dir.join("2026.toml")).unwrap();
        assert!(text.starts_with(HEADER), "{text}");
        assert!(text.contains("format = 1") && text.contains("day = 2026-12-22\n") && text.contains("down = 2026-12-22T23:10:00+01:00"), "{text}");
        assert_eq!(all_in(&dir), vec![night]);
        assert_eq!(key_of("2026-12-23-nap-0"), Some((day("2026-12-23"), "nap:0".to_string())));
        assert_eq!(key_of("2026-12-22-night"), Some((day("2026-12-22"), "sleep".to_string())));
    }

    /// A crash between the days' file and the record: `keep_in` mends it from the days'
    /// file; it only adds, never changes a time (one corrected in the record stays).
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
        assert_eq!((kept.down.as_str(), kept.up.as_str()), ("2026-12-22T22:50:00+01:00", "2026-12-23T07:05:00+01:00"), "the correction kept");
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 0, "nothing more");
        // A later version's field stays.
        let path = dir.join("2026.toml");
        let text = crate::files::read_to_string(&path).unwrap().replace("kind = \"night\"", "kind = \"night\"\nawake = 2");
        crate::files::write(&path, text).unwrap();
        keep_in(&dir, &days, &zone()).unwrap();
        change_in(&dir, "2026-12-22-night", "up", "2026-12-23T07:20:00+01:00").unwrap();
        assert!(crate::files::read_to_string(&path).unwrap().contains("awake = 2"));
    }

    /// A statement writes the times it said, and only those; Undo puts the entry back.
    #[test]
    fn a_statement_writes_what_it_said_and_undo_puts_it_back() {
        let dir = folder("said");
        let bed = entry_of(day("2026-12-22"), "sleep", &night("23:10", ""), &zone()).unwrap();
        assert_eq!(write_said_in(&dir, &bed, &["down"]).unwrap(), None);
        change_in(&dir, &bed.id, "down", "2026-12-22T22:55:00+01:00").unwrap();
        let up = entry_of(day("2026-12-22"), "sleep", &night("23:10", "07:05"), &zone()).unwrap();
        let was = write_said_in(&dir, &up, &["up"]).unwrap().unwrap();
        let now = get_in(&dir, &bed.id).unwrap();
        assert_eq!((now.down.as_str(), now.up.as_str()), ("2026-12-22T22:55:00+01:00", "2026-12-23T07:05:00+01:00"), "the bedtime corrected stays");
        // Back to bed: the waking cleared.
        write_said_in(&dir, &entry_of(day("2026-12-22"), "sleep", &night("23:10", ""), &zone()).unwrap(), &["up"]).unwrap();
        assert_eq!(get_in(&dir, &bed.id).unwrap().up, "");
        put_back_in(&dir, &bed.id, Some(&was)).unwrap();
        assert_eq!(get_in(&dir, &bed.id).unwrap(), was);
        put_back_in(&dir, &bed.id, None).unwrap();
        assert_eq!(get_in(&dir, &bed.id), None, "the first statement undone: no entry");
    }

    /// A deletion takes the entry out and clears its times in the days' file, so that
    /// `keep_in` does not bring it back; nothing else of the day changes.
    #[test]
    fn a_deletion_does_not_come_back() {
        let dir = folder("delete");
        let days_path = dir.join("health-days.toml");
        let today = day("2026-12-23");
        Days::change_file(&days_path, today, |days| {
            days.change(day("2026-12-22"), "sleep", |b| {
                b.down = "23:10".into();
                b.up = "07:05".into();
                b.wake = "07:30".into();
            });
        })
        .unwrap();
        keep_in(&dir, &Days::load(&days_path), &zone()).unwrap();
        let gone = delete_in(&dir, &days_path, "2026-12-22-night", today).unwrap();
        assert!(gone.is_some());
        let days = Days::load(&days_path);
        let block = days.get(day("2026-12-22"), "sleep").unwrap();
        assert_eq!((block.down.as_str(), block.up.as_str(), block.wake.as_str()), ("", "", "07:30"), "its times only");
        assert_eq!(keep_in(&dir, &days, &zone()).unwrap(), 0);
        assert!(all_in(&dir).is_empty(), "not brought back");
        assert_eq!(delete_in(&dir, &days_path, "2026-12-22-night", today).unwrap(), None, "gone already: nothing");
        put_back_in(&dir, "2026-12-22-night", gone.as_ref()).unwrap();
        assert_eq!(all_in(&dir).len(), 1, "Undo puts it back");
    }

    /// A file that does not read, or a newer Sioul's, is never written over: an error,
    /// the file left byte for byte.
    #[test]
    fn a_file_that_does_not_read_is_never_written_over() {
        let dir = folder("broken");
        let path = dir.join("2026.toml");
        crate::files::write(&path, "[[sleep]\nbroken").unwrap();
        let bed = entry_of(day("2026-12-22"), "sleep", &night("23:10", ""), &zone()).unwrap();
        assert!(write_said_in(&dir, &bed, &["down"]).is_err());
        assert_eq!(crate::files::read_to_string(&path).unwrap(), "[[sleep]\nbroken");
        assert!(all_in(&dir).is_empty());
        crate::filelock::assert_left_whole(&path, || write_said_in(&dir, &bed, &["down"]));
        crate::files::write(&path, "format = 2\n").unwrap();
        assert!(write_said_in(&dir, &bed, &["down"]).is_err_and(|e| e.contains("newer")));
        assert_eq!(crate::files::read_to_string(&path).unwrap(), "format = 2\n");
        crate::files::remove_file(&path).unwrap();
        assert_eq!(write_said_in(&dir, &bed, &["down"]), Ok(None), "a missing file is empty, and written");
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
        assert_eq!(added.id, "2026-12-20-night");
        assert!(add_in(&dir, day("2026-12-20"), "sleep", NIGHT, "2026-12-20T23:30:00+01:00", "").is_err(), "one there already");
        assert!(add_in(&dir, day("2026-12-20"), "nap:0", NIGHT, "2026-12-20T14:00:00+01:00", "").is_err(), "a nap's block is no night");
        assert!(change_in(&dir, &added.id, "up", "2026-12-20T22:00:00+01:00").is_err(), "before lying down");
        assert!(change_in(&dir, &added.id, "down", "").is_err(), "no time left: a deletion");
        assert!(change_in(&dir, &added.id, "quality", "good").is_err());
        assert_eq!(typed(&added, "up", "07:15", &zone()).unwrap(), "2026-12-21T07:15:00+01:00");
        assert_eq!(typed(&added, "down", "00:40", &zone()).unwrap(), "2026-12-21T00:40:00+01:00");
        assert!(typed(&added, "up", "7h", &zone()).is_err());
    }

    /// The four lines: the middle value and the two ends; a bedtime after midnight
    /// later than one before; no average.
    #[test]
    fn the_period_s_lines_are_middles_and_ends() {
        let entry = |id: &str, kind: &str, down: &str, up: &str| Entry { id: id.into(), kind: kind.into(), day: id[..10].into(), down: down.into(), up: up.into(), later: toml::Table::new() };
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

    /// Invariant 11: the plan, the chain, the notices and the reviews never open the
    /// record: no other module of the core names it.
    #[test]
    fn nothing_else_reads_the_record() {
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
