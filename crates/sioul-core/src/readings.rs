// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The readings of the body's charge (« relevés », docs/health.md, « Your
//! watch's readings »): one entry a day, as a watch's service gave it through
//! an extension (`brings = ["readings"]`, docs/extensions.md). Brand-free: the
//! core names no watch nor service, only what was read and which extension
//! read it (`source`), so that another watch can plug in.
//!
//! What a day keeps: the morning's highest charge (`morning`, 0 to 100, the
//! value the day's weather is weighed by), what the night charged, what the
//! day drained so far, its lowest and highest, whether the night was covered
//! (worn, with no long gap), when it was read and when the watch last synced;
//! and the night that ended that morning as the watch measured it, when it is
//! plausible: asleep, woke, how long slept. Nothing else: no series, no
//! stages, no score, no goal.
//!
//! One file a year, `readings/<year>.toml` of Sioul's own data, its own
//! format number (`FORMAT`), readable and editable by hand: one table per
//! day (`[day."2026-12-28"]`). The sharing carries it field by field in the
//! health part (`sioul_sync::share::READINGS`), once every device says it
//! reads the store (`devices::Entry::reads["readings"]`, `share::all_read`),
//! so that an older Sioul never holds a record it would keep waiting.
//!
//! **Who writes**: the extension's refresh (`record_in`), which never changes
//! a day the person corrected (`kept`) or deleted (`gone`); the person or an
//! agent at their word (`change_in`, `delete_in`), each with Undo
//! (`put_back_if`). **What reads it**: the Health page's numbers, agents with
//! the person's own health open, and the preset « Votre montre allège la
//! journée » (`today::Today::lighten`, docs/rules.md, J.4), which weighs the
//! morning by the watch maker's own zones (`zone_of`) once a morning, only
//! to lower a day, never above the person's own choice; and, for a night the
//! person said nothing of (the night said in Sioul always has the last word),
//! the presets « La journée commence à votre vrai réveil » (`start_day`, J.5)
//! and « Une nuit courte est dite » (`short_night`, J.6), and the offer of the
//! watch's times in « Sommeil noté » (`sleep::offers`). Never the budgets.

use crate::today::Weather;
use jiff::Zoned;
use jiff::civil::{Date, Time};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The record's format: 1 from its first version. A file written by a later
/// version says a higher one and is never written into.
pub const FORMAT: u32 = 1;

/// The highest a charge reads.
pub const MOST: u8 = 100;

/// A morning read at this hour or later weighs nothing on the day: the
/// morning is over (design « Mornings only »).
pub const NOON: Time = Time::constant(12, 0, 0, 0);

/// What a person reads first in a year's file.
const HEADER: &str = "# The readings of your watch, one a day (Sioul, Health).\n# The morning's highest charge and what the night charged, as read; nothing else.\n\n";

/// The fields of an entry, by their names in the file and for agents.
pub const FIELDS: &[&str] = &["morning", "charged", "drained", "lowest", "highest", "covered", "read", "synced", "asleep", "woke", "slept", "source", "struck", "kept"];

/// One day's reading, as its table holds it (`[day."<day>"]`). A value not
/// read is absent; a time not known is "".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    /// The morning's highest charge, 0 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morning: Option<u8>,
    /// What the night charged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charged: Option<u8>,
    /// What the day drained since waking, as far as it was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drained: Option<u8>,
    /// The day's lowest and highest charge, as far as it was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lowest: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highest: Option<u8>,
    /// The night before was covered: worn, with no gap longer than an hour.
    /// An uncovered night's morning weighs nothing on the day.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub covered: bool,
    /// When it was read, an instant with its offset (`2026-12-28T07:42:00+01:00`); "" unknown.
    /// A hand edit may write it bare, as TOML's own date-time: read as text.
    #[serde(default, skip_serializing_if = "String::is_empty", deserialize_with = "text")]
    pub read: String,
    /// When the watch last gave its service its data, as the service said; "" unknown.
    #[serde(default, skip_serializing_if = "String::is_empty", deserialize_with = "text")]
    pub synced: String,
    /// The night that ended that morning as measured: falling asleep and waking, instants with their
    /// offset; "" unknown. Both, or neither, and used only when plausible (`Reading::night`).
    #[serde(default, skip_serializing_if = "String::is_empty", deserialize_with = "text")]
    pub asleep: String,
    #[serde(default, skip_serializing_if = "String::is_empty", deserialize_with = "text")]
    pub woke: String,
    /// The minutes slept that night, as measured (the times awake left out).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slept: Option<u32>,
    /// What read it: the extension's id.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The person said this reading is wrong: it is shown struck and weighs nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub struck: bool,
    /// Set or changed in the record itself (the person, an agent at their
    /// word): a later read of that day never changes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// Deleted by the person: hidden everywhere, never read again for that
    /// day; a mark that travels, so that another device's copy does not
    /// bring it back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// What a later version writes in an entry, kept as it is.
    #[serde(flatten)]
    pub later: toml::Table,
}

impl Stored {
    /// Nothing left to keep: the table goes.
    fn is_empty(&self) -> bool {
        *self == Stored::default()
    }
}

/// A date-time as the file holds it, TOML's own or a string, as text.
fn text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match toml::Value::deserialize(d)? {
        toml::Value::Datetime(when) => Ok(when.to_string()),
        toml::Value::String(when) => Ok(when),
        other => Err(serde::de::Error::custom(format!("a date-time expected, not {other}"))),
    }
}

/// One day's reading, with its day.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// The day, `2026-12-28`.
    pub day: String,
    pub stored: Stored,
}

/// The shortest and the longest night taken as plausible, in minutes: a watch
/// whose detection fails gives nights of a whole day.
pub const NIGHT_SHORTEST: i64 = 2 * 60;
pub const NIGHT_LONGEST: i64 = 14 * 60;
/// The least minutes slept taken as measured: below, a service that says 0 for « not known ».
pub const SLEPT_LEAST: u32 = 30;

/// The night a reading holds, as measured and plausible (`Reading::night`).
#[derive(Debug, Clone, PartialEq)]
pub struct Night {
    /// The evening it begins on, as the days' file and the record of sleep name it.
    pub evening: Date,
    pub asleep: Zoned,
    pub woke: Zoned,
    /// The minutes slept: as measured, never more than from falling asleep to waking.
    pub slept: i64,
}

impl Reading {
    /// The night that ended on the reading's morning, in `zone`: none when
    /// struck or deleted, when a time is missing, when it does not end on
    /// that day, begins before the noon before or after noon of the day, or
    /// is not of a plausible length.
    pub fn night(&self, zone: &jiff::tz::TimeZone) -> Option<Night> {
        let s = &self.stored;
        if s.struck || s.gone {
            return None;
        }
        let day: Date = self.day.parse().ok()?;
        let at = |when: &str| when.parse::<jiff::Timestamp>().ok().map(|t| t.to_zoned(zone.clone()));
        let (asleep, woke) = (at(&s.asleep)?, at(&s.woke)?);
        let minutes = (woke.timestamp().as_second() - asleep.timestamp().as_second()) / 60;
        let evening = if asleep.hour() < 12 { asleep.date().yesterday().ok()? } else { asleep.date() };
        if !(NIGHT_SHORTEST..=NIGHT_LONGEST).contains(&minutes) || woke.date() != day || evening != day.yesterday().ok()? {
            return None;
        }
        let slept = s.slept.filter(|m| *m >= SLEPT_LEAST).map_or(minutes, i64::from).min(minutes);
        Some(Night { evening, asleep, woke, slept })
    }
}

/// What one write did to day `day`: its table before and after it (none:
/// no table), for an Undo that puts it back only while the day still holds
/// what that write left (`put_back_if`).
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub day: String,
    pub before: Option<Stored>,
    pub after: Option<Stored>,
}

/// A year's file.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Year {
    /// `FORMAT` as written; 0 when a hand-made file says none.
    #[serde(default)]
    format: u32,
    /// Each day's reading by its day.
    #[serde(default, rename = "day")]
    days: BTreeMap<String, Stored>,
    /// What a later version writes in the file, kept as it is.
    #[serde(flatten)]
    later: toml::Table,
}

/// The record's folder in Sioul's own data.
pub fn folder() -> PathBuf {
    crate::config::data_dir().join("readings")
}

/// The year file a day's reading lives in; refused for what is not a day.
fn path_of(dir: &Path, day: &str) -> Result<PathBuf, String> {
    day.parse::<Date>().map_err(|_| format!("{day}: not a day, 2026-12-28"))?;
    Ok(dir.join(format!("{}.toml", &day[..4])))
}

fn read_year(path: &Path) -> Option<Year> {
    toml::from_str::<Year>(&crate::files::read_to_string(path).ok()?).ok()
}

/// A year's file as it reads, none when it is not there; an error when it is there and does not read.
fn year_there(path: &Path) -> Result<Option<Year>, String> {
    match crate::files::read_to_string(path) {
        Ok(text) => toml::from_str(&text).map(Some).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// A year's file written whole (`files::write_whole`): beside its place,
/// private from its creation, put on the disk, then moved over it.
fn write_year(path: &Path, year: &mut Year) -> Result<(), String> {
    year.format = FORMAT;
    let text = toml::to_string(&*year).map_err(|e| e.to_string())?;
    let temporary = path.with_extension("toml.new");
    crate::files::write_whole(path, &temporary, format!("{HEADER}{text}")).map_err(|e| format!("{}: {e}", path.display()))
}

/// The days of `day`'s year changed by `change`, under that file's lock;
/// written only when something changed. A file there that does not read is
/// moved aside whole first, then the change written over an empty one; one a
/// newer Sioul wrote (`FORMAT` higher) is never written into.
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
        let before = year.days.clone();
        let out = change(&mut year.days);
        year.days.retain(|_, stored| !stored.is_empty());
        if year.days != before {
            write_year(&path, &mut year)?;
        }
        Ok(out)
    })
}

/// Every reading kept, oldest first, a deleted one left out.
pub fn all_in(dir: &Path) -> Vec<Reading> {
    let Ok(read) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    paths.sort();
    paths.iter().filter_map(|p| read_year(p)).flat_map(|y| y.days.into_iter()).filter(|(_, s)| !s.gone).map(|(day, stored)| Reading { day, stored }).collect()
}

/// Day `day`'s reading, none when absent or deleted.
pub fn get_in(dir: &Path, day: &str) -> Option<Reading> {
    let year = read_year(&path_of(dir, day).ok()?)?;
    year.days.get(day).filter(|s| !s.gone).map(|stored| Reading { day: day.to_string(), stored: stored.clone() })
}

/// The readings of the days from `from` to `to`, both included.
pub fn between(readings: &[Reading], from: Date, to: Date) -> Vec<Reading> {
    readings.iter().filter(|r| r.day.parse::<Date>().is_ok_and(|d| d >= from && d <= to)).cloned().collect()
}

/// A reading as a reader brings it, bounded: charges within 0 to 100, the
/// times as instants. What does not read is refused whole.
pub fn checked(reading: &Reading) -> Result<(), String> {
    path_of(Path::new(""), &reading.day)?;
    let s = &reading.stored;
    for (name, value) in [("morning", s.morning), ("charged", s.charged), ("drained", s.drained), ("lowest", s.lowest), ("highest", s.highest)] {
        if value.is_some_and(|v| v > MOST) {
            return Err(format!("{name}: a charge reads from 0 to {MOST}"));
        }
    }
    if s.slept.is_some_and(|m| i64::from(m) > NIGHT_LONGEST) {
        return Err(format!("slept: a night's minutes, {NIGHT_LONGEST} at most"));
    }
    for (name, value) in [("read", &s.read), ("synced", &s.synced), ("asleep", &s.asleep), ("woke", &s.woke)] {
        if !value.is_empty() && value.parse::<jiff::Timestamp>().is_err() {
            return Err(format!("{name}: an instant with its offset, 2026-12-28T07:42:00+01:00"));
        }
    }
    Ok(())
}

/// A day's reading as its reader (an extension) brought it: written over
/// what an earlier read of the same day left, the person's marks kept
/// (`struck`); never over a day the person corrected (`kept`) or deleted
/// (`gone`). Whether it changed anything.
pub fn record_in(dir: &Path, reading: &Reading) -> Result<bool, String> {
    checked(reading)?;
    change_year(dir, &reading.day, |days| {
        let was = days.get(&reading.day).cloned().unwrap_or_default();
        if was.kept || was.gone {
            return false;
        }
        let now = Stored { struck: was.struck, kept: false, gone: false, later: was.later.clone(), ..reading.stored.clone() };
        if now == was {
            return false;
        }
        days.insert(reading.day.clone(), now);
        true
    })
}

/// Entry `before` with `field` set to `value` as typed: a charge as a whole
/// number from 0 to 100 ("" clears it), a mark as true or false, a time as an
/// instant with its offset ("" clears it), the source as text. Kept as set
/// (`kept`), but for the marks `struck` and `kept` themselves.
pub fn changed(before: &Stored, field: &str, value: &str) -> Result<Stored, String> {
    let value = value.trim();
    let mut after = before.clone();
    let charge = |value: &str| -> Result<Option<u8>, String> {
        if value.is_empty() {
            return Ok(None);
        }
        value.parse::<u8>().ok().filter(|v| *v <= MOST).map(Some).ok_or_else(|| format!("{value}: a charge reads from 0 to {MOST}"))
    };
    let mark = |value: &str| -> Result<bool, String> {
        match value {
            "true" => Ok(true),
            "false" => Ok(false),
            other => Err(format!("{other}: true or false")),
        }
    };
    let instant = |value: &str| -> Result<String, String> {
        if value.is_empty() || value.parse::<jiff::Timestamp>().is_ok() { Ok(value.to_string()) } else { Err(format!("{value}: an instant with its offset, 2026-12-28T07:42:00+01:00")) }
    };
    match field {
        "morning" => after.morning = charge(value)?,
        "charged" => after.charged = charge(value)?,
        "drained" => after.drained = charge(value)?,
        "lowest" => after.lowest = charge(value)?,
        "highest" => after.highest = charge(value)?,
        "covered" => after.covered = mark(value)?,
        "read" => after.read = instant(value)?,
        "synced" => after.synced = instant(value)?,
        "asleep" => after.asleep = instant(value)?,
        "woke" => after.woke = instant(value)?,
        "slept" => {
            after.slept = if value.is_empty() { None } else { Some(value.parse::<u32>().ok().filter(|m| i64::from(*m) <= NIGHT_LONGEST).ok_or_else(|| format!("{value}: a night's minutes, {NIGHT_LONGEST} at most"))?) }
        }
        "source" => after.source = value.chars().filter(|c| !c.is_control()).take(64).collect(),
        "struck" => after.struck = mark(value)?,
        "kept" => {
            after.kept = mark(value)?;
            return Ok(after);
        }
        other => return Err(format!("{other}: a reading's fields are {}", FIELDS.join(", "))),
    }
    if field != "struck" {
        after.kept = true;
    }
    Ok(after)
}

/// One field of day `day` changed (`changed`): the person's correction or an
/// agent's, asked. A day not read yet gets a table of its own. What it did,
/// for Undo.
pub fn change_in(dir: &Path, day: &str, field: &str, value: &str) -> Result<Done, String> {
    let before = read_year(&path_of(dir, day)?).and_then(|y| y.days.get(day).cloned()).filter(|s| !s.gone).unwrap_or_default();
    let after = changed(&before, field, value)?;
    change_year(dir, day, |days| {
        let was = days.get(day).cloned();
        let base = was.clone().filter(|s| !s.gone).unwrap_or_default();
        let after = changed(&base, field, value).unwrap_or(after);
        days.insert(day.to_string(), after.clone());
        Done { day: day.to_string(), before: was, after: Some(after) }
    })
}

/// Day `day`'s reading deleted: marked so in the record (`gone`, its values
/// cleared), never read again for that day. What it did, for Undo; none when
/// there was nothing to delete.
pub fn delete_in(dir: &Path, day: &str) -> Result<Option<Done>, String> {
    change_year(dir, day, |days| {
        let was = days.get(day).filter(|s| !s.gone).cloned()?;
        let after = Stored { gone: true, later: was.later.clone(), ..Stored::default() };
        days.insert(day.to_string(), after.clone());
        Some(Done { day: day.to_string(), before: Some(was), after: Some(after) })
    })
}

/// An Undo that compares: day `done.day` put back as it was before only while
/// it still holds what that write left; else nothing changes (a new read, a
/// correction or another device's word came since, and stays). Whether it
/// was put back.
pub fn put_back_if(dir: &Path, done: &Done) -> Result<bool, String> {
    change_year(dir, &done.day, |days| {
        if days.get(&done.day) != done.after.as_ref() {
            return false;
        }
        match &done.before {
            Some(before) => days.insert(done.day.clone(), before.clone()),
            None => days.remove(&done.day),
        };
        true
    })
}

/// The watch maker's own zones of a charge (the owner's decision of 28 December
/// 2026, Garmin's bands: 0–25 low, 26–50 medium, 51–75 high, 76–100 very
/// high): "low", "medium", "high" or "very-high".
pub fn zone_of(charge: u8) -> &'static str {
    match charge {
        0..=25 => "low",
        26..=50 => "medium",
        51..=75 => "high",
        _ => "very-high",
    }
}

/// The weather a morning's charge gives the day by its zone: fog in the low
/// zone, haze in the medium one, nothing above. Only ever lower.
pub fn weather_of(charge: u8) -> Option<Weather> {
    match zone_of(charge) {
        "low" => Some(Weather::Fog),
        "medium" => Some(Weather::Haze),
        _ => None,
    }
}

/// What the morning's reading says of today (`now`'s day), once weighed:
/// `Some(None)` it was weighed and gives nothing (a high morning), `Some(w)`
/// the weather it gives; `None` there is nothing to weigh yet or any more:
/// no reading of today, one struck, a night not covered, no morning value,
/// a reading made on another day, or the morning over (`NOON`).
pub fn morning_word(reading: Option<&Reading>, now: &Zoned) -> Option<Option<Weather>> {
    let reading = reading?;
    let today = now.date();
    if reading.day != today.to_string() || now.time() >= NOON {
        return None;
    }
    let s = &reading.stored;
    if s.struck || s.gone || !s.covered {
        return None;
    }
    let morning = s.morning?;
    // Read today, in the person's zone: a reading of yesterday's file carried over is not this morning's.
    let read = s.read.parse::<jiff::Timestamp>().ok()?.to_zoned(now.time_zone().clone());
    if read.date() != today {
        return None;
    }
    Some(weather_of(morning))
}

/// The preset « Votre montre allège la journée » (docs/rules.md, J.4): run
/// by this module on every device (`weigh`), on unless the person turns it
/// off in the Rules page (`[presets.reading-lightens-day] on`).
pub const LIGHTENS_DAY: &str = "reading-lightens-day";

/// Its choice « Le dire seulement »: `[presets.reading-lightens-day.params]
/// say_only = "true"`, the weather then only offered in words, never set.
pub const SAY_ONLY: &str = "say_only";

/// Whether the preset is on, and whether it sets the weather (false: « Le
/// dire seulement »), as the settings say; read once by the caller.
pub fn preset_of(config: &crate::config::Config) -> (bool, bool) {
    use crate::wiring::call::{preset_on, preset_settings};
    let say_only = preset_settings(config, LIGHTENS_DAY).params.get(SAY_ONLY).is_some_and(|v| v.trim() == "true");
    (preset_on(config, LIGHTENS_DAY), !say_only)
}

/// The preset run: today's reading in `dir` weighed on `today` at `now`, as
/// `preset` (`preset_of`) says. Nothing read once today was weighed or the
/// person chose. Whether `today` changed: the caller saves it, under the
/// file's lock (`Today::save`). Called where today's plan is made and where
/// an extension's readings are taken in, never on the window's thread.
pub fn weigh(today: &mut crate::today::Today, dir: &Path, preset: (bool, bool), now: &Zoned) -> bool {
    let (on, set) = preset;
    if !on || today.weighed() || today.chosen_by_person() || today.date != now.date().to_string() {
        return false;
    }
    let reading = get_in(dir, &now.date().to_string());
    match morning_word(reading.as_ref(), now) {
        Some(gave) => today.lighten(gave, set),
        None => false,
    }
}

/// The preset « La journée commence à votre vrai réveil » (docs/rules.md, J.5):
/// run by this module on every device (`start_day`), on unless turned off.
pub const STARTS_DAY: &str = "reading-starts-day";

/// The preset « Une nuit courte est dite » (docs/rules.md, J.6): run by this
/// module on every device (`short_night`), on unless turned off.
pub const SHORT_NIGHT: &str = "short-night-said";

/// The last corrected waking this device read in each record's folder: its day, its moment
/// (Unix seconds). What tells a correction taken back from one not there yet (`start_day`).
/// Kept on this device too (`corrected_path`): a correction may be undone while Sioul is stopped.
static CORRECTED: std::sync::Mutex<BTreeMap<PathBuf, (String, i64)>> = std::sync::Mutex::new(BTreeMap::new());

/// Where the last corrected waking read in `dir` is kept: beside the folder, never in it, whose
/// files your devices share. One line, its day and its moment.
fn corrected_path(dir: &Path) -> PathBuf {
    dir.with_extension("corrected")
}

/// The last corrected waking this device read in `dir`; none when it read none.
fn corrected(dir: &Path) -> Option<(String, i64)> {
    let mut seen = CORRECTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(known) = seen.get(dir) {
        return Some(known.clone());
    }
    let text = crate::files::read_to_string(corrected_path(dir)).ok()?;
    let (day, at) = text.trim().split_once(' ')?;
    let known = (day.to_string(), at.parse().ok()?);
    seen.insert(dir.to_path_buf(), known.clone());
    Some(known)
}

/// `known` is the last corrected waking read in `dir`.
fn note_corrected(dir: &Path, known: (String, i64)) {
    if corrected(dir).as_ref() == Some(&known) {
        return;
    }
    if let Err(e) = crate::filelock::replace(&corrected_path(dir), format!("{} {}\n", known.0, known.1).as_bytes()) {
        eprintln!("sioul: a corrected waking is known until Sioul stops only: {e}");
    }
    CORRECTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(dir.to_path_buf(), known);
}

/// Last night's waking as measured, put on the night's block of the days'
/// file at `path` (`DayBlock::woke`), from which the day then starts
/// (`Needs::night_of`): only before noon, once the waking the plan expected
/// is past (a watch that ends a night too early never wakes anyone), never a
/// waking before that one (it would lay breakfast and its doses in the hours
/// gone by), and only while the person said nothing of that night: what is said there wins,
/// now or later. Taken off for good (`needs::NOT_WOKEN`) when the preset is off
/// or the reading was struck or deleted here.
///
/// Every device runs it, each with its own readings, time zone and news of the
/// plan, and what they write merges: so that no two write against each other,
/// each change goes one way only. A waking there gives its place to a later
/// one alone, `woke_past` to a later one alone, `NOT_WOKEN` to nothing; a
/// reading that has no night yet changes nothing. A reading the person
/// corrected (`Stored::kept`) wins both ways, an earlier waking too, and says
/// so there (`woke_kept`): no reading nobody corrected writes over it, and the
/// correction travels with the readings, so that every device ends on it. One
/// corrected to before the expected waking gives the night back its planned
/// end. **A correction taken back** (its Undo, `kept` set back to false) goes
/// from the night too: this device saw the reading corrected (`corrected`)
/// and reads it so no more, or corrected to another waking, where a device the
/// correction has not reached yet never saw it. A year's file that is there
/// and does not read says nothing of it: the night is left. The night then follows the reading as it is again, at any
/// hour of the day. Whether the file changed.
/// Never on the window's thread.
pub fn start_day(path: &Path, dir: &Path, needs: &crate::needs::Needs, on: bool, now: &Zoned) -> Result<bool, String> {
    let today = now.date();
    let Ok(evening) = today.yesterday() else { return Ok(false) };
    let zone = now.time_zone();
    // As kept, one deleted too. No reading here: another device may have one, and its word stays.
    let Ok(year) = path_of(dir, &today.to_string()).map(|p| year_there(&p)) else { return Ok(false) };
    // There and not read: what it says is not known, and the night stays as it is.
    let Ok(year) = year else { return Ok(false) };
    let reading = year.and_then(|mut y| y.days.remove(&today.to_string())).map(|stored| Reading { day: today.to_string(), stored });
    let off = !on || reading.as_ref().is_some_and(|r| r.stored.struck || r.stored.gone);
    let kept = reading.as_ref().is_some_and(|r| r.stored.kept);
    let woke = reading.and_then(|r| r.night(zone)).map(|night| night.woke).filter(|woke| *woke <= *now);
    let correct = woke.as_ref().filter(|_| kept).map(|woke| (today.to_string(), woke.timestamp().as_second()));
    // Corrected when this device last looked, and no more, or to another waking: that one is to leave the night.
    let taken_back = corrected(dir).filter(|seen| seen.0 == today.to_string() && Some(seen) != correct.as_ref()).map(|(_, at)| at);
    let noted = || {
        if let Some(correct) = &correct {
            note_corrected(dir, correct.clone());
        }
    };
    let morning = now.time() < NOON;
    if taken_back.is_none() && (!morning || (!off && woke.is_none())) {
        noted();
        return Ok(false);
    }
    let instant = |t: jiff::Timestamp| t.to_zoned(zone.clone()).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let second = |when: &str| when.parse::<jiff::Timestamp>().ok().map(|t| t.as_second());
    // What the night's block should say (`woke`, `woke_past`, `woke_kept`), where that differs from what it says.
    let wanted = |days: &crate::needs::Days| -> Option<(String, String, bool)> {
        let there = days.get(evening, "sleep").map_or(("", "", false), |b| (b.woke.as_str(), b.woke_past.as_str(), b.woke_kept));
        let undone = there.2 && taken_back.is_some() && second(there.0) == taken_back;
        if there.0 == crate::needs::NOT_WOKEN || !(morning || undone) {
            return None;
        }
        if off {
            return (!there.0.is_empty()).then(|| (crate::needs::NOT_WOKEN.to_string(), String::new(), false));
        }
        let there = if undone { ("", "", false) } else { there };
        let as_read = || {
            let woke = woke.as_ref()?;
            let past = needs.expected_waking(evening, zone, days).filter(|at| *at <= now.timestamp().as_second())?;
            if days.night_said(evening) {
                return None;
            }
            let (at, was) = (woke.timestamp().as_second(), second(there.0));
            // Before the expected waking: nothing to move, but a later waking the person corrected.
            if at < past && (!kept || was.is_none()) {
                return None;
            }
            let put = if kept { was != Some(at) || !there.2 } else { !there.2 && was.is_none_or(|was| was < at) };
            let moved = second(there.1).is_none_or(|at| at < past);
            (put || moved).then(|| (if put { instant(woke.timestamp()) } else { there.0.to_string() }, if moved { jiff::Timestamp::from_second(past).map(instant).unwrap_or_default() } else { there.1.to_string() }, if put { kept } else { there.2 }))
        };
        as_read().or_else(|| undone.then(|| (String::new(), String::new(), false)))
    };
    // Looked at first without the lock: most passes write nothing.
    if wanted(&crate::needs::Days::load(path)).is_none() {
        noted();
        return Ok(false);
    }
    let changed = crate::needs::Days::change_file(path, today, |days| {
        let Some((woke, past, kept)) = wanted(days) else { return false };
        days.change(evening, "sleep", |b| (b.woke, b.woke_past, b.woke_kept) = (woke, past, kept));
        true
    })?;
    // Once the night says it: a write that failed is made again, the one before still known.
    noted();
    Ok(changed)
}

/// A last night shorter than this many minutes slept is a short one, and so
/// are two of the last three shorter than `SHORT_OF_THREE`
/// (docs/research/wearables.md §7.1, R3).
const SHORT_LAST: i64 = 6 * 60;
const SHORT_OF_THREE: i64 = 6 * 60 + 30;

/// Whether the nights the watch measured before `now` were short, before
/// noon: last night, or two of the last three. A night said in Sioul (`days`)
/// is the person's: the watch says nothing of it; without last night's
/// measure, nothing is said.
pub fn short_night(readings: &[Reading], days: &crate::needs::Days, now: &Zoned) -> bool {
    if now.time() >= NOON {
        return false;
    }
    let slept = |back: i64| -> Option<i64> {
        let day = now.date().checked_sub(jiff::Span::new().days(back)).ok()?;
        let night = readings.iter().find(|r| r.day == day.to_string())?.night(now.time_zone())?;
        (!days.night_said(night.evening) && night.woke <= *now).then_some(night.slept)
    };
    let Some(last) = slept(0) else { return false };
    last < SHORT_LAST || [Some(last), slept(1), slept(2)].into_iter().flatten().filter(|m| *m < SHORT_OF_THREE).count() >= 2
}

/// What the watch says of today in the weather's line, in words, never a
/// number: the morning's reading (`Today::reading_note`), else a short night
/// (J.6) with the tap that keeps less for today, while the day is clear and
/// the person chose nothing.
pub fn day_note(today: &crate::today::Today, config: &crate::config::Config, tr: &crate::i18n::Translator, now: &Zoned) -> Option<String> {
    if let Some(note) = today.reading_note(tr) {
        return Some(note);
    }
    if today.chosen_by_person() || today.weather_now() != Weather::Clear || now.time() >= NOON || !crate::wiring::call::preset_on(config, SHORT_NIGHT) {
        return None;
    }
    let from = now.date().checked_sub(jiff::Span::new().days(2)).unwrap_or(now.date());
    let lately = between(&all_in(&folder()), from, now.date());
    let days = crate::needs::Days::load(&crate::needs::Days::default_path());
    short_night(&lately, &days, now).then(|| tr.text("task-weather-short-night", None))
}

/// The usual mornings of the last `days` days before `day`, for the Health
/// page's one plain line: the morning values in order, struck ones left out.
pub fn mornings(readings: &[Reading], day: Date, days: i64) -> Vec<(String, u8)> {
    let from = day.checked_sub(jiff::Span::new().days(days)).unwrap_or(day);
    between(readings, from, day).into_iter().filter(|r| !r.stored.struck).filter_map(|r| r.stored.morning.map(|m| (r.day, m))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-readings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn reading(day: &str, morning: u8) -> Reading {
        Reading { day: day.into(), stored: Stored { morning: Some(morning), charged: Some(40), covered: true, read: format!("{day}T07:42:00+01:00"), source: "watch".into(), ..Stored::default() } }
    }

    /// A read is kept by its day; a second read of the day replaces the
    /// first; a day corrected by the person or deleted is never written over
    /// by a read; struck stays struck through a read.
    #[test]
    fn a_read_never_writes_over_the_person_s_word() {
        let dir = dir("record");
        assert!(record_in(&dir, &reading("2026-12-28", 34)).unwrap());
        assert!(!record_in(&dir, &reading("2026-12-28", 34)).unwrap(), "the same read changes nothing");
        assert!(record_in(&dir, &reading("2026-12-28", 37)).unwrap());
        assert_eq!(get_in(&dir, "2026-12-28").unwrap().stored.morning, Some(37));
        change_in(&dir, "2026-12-28", "struck", "true").unwrap();
        record_in(&dir, &reading("2026-12-28", 40)).unwrap();
        let read = get_in(&dir, "2026-12-28").unwrap().stored;
        assert_eq!((read.morning, read.struck, read.kept), (Some(40), true, false), "struck stays through a read");
        change_in(&dir, "2026-12-28", "morning", "55").unwrap();
        assert!(!record_in(&dir, &reading("2026-12-28", 20)).unwrap(), "a day corrected is the person's");
        assert_eq!(get_in(&dir, "2026-12-28").unwrap().stored.morning, Some(55));
        delete_in(&dir, "2026-12-27").unwrap();
        record_in(&dir, &reading("2026-12-27", 20)).unwrap();
        let done = delete_in(&dir, "2026-12-27").unwrap().unwrap();
        assert!(get_in(&dir, "2026-12-27").is_none());
        assert!(!record_in(&dir, &reading("2026-12-27", 22)).unwrap(), "a day deleted is never read again");
        assert!(put_back_if(&dir, &done).unwrap(), "its Undo");
        assert_eq!(get_in(&dir, "2026-12-27").unwrap().stored.morning, Some(20));
        assert_eq!(all_in(&dir).iter().map(|r| r.day.as_str()).collect::<Vec<_>>(), ["2026-12-27", "2026-12-28"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Out of bounds, refused whole: a charge above 100, a time that is not
    /// an instant, a day that is not one; a field that does not exist.
    #[test]
    fn what_does_not_read_is_refused() {
        let dir = dir("bounds");
        let mut wrong = reading("2026-12-28", 30);
        wrong.stored.highest = Some(101);
        assert!(record_in(&dir, &wrong).is_err());
        let mut wrong = reading("2026-12-28", 30);
        wrong.stored.synced = "yesterday".into();
        assert!(record_in(&dir, &wrong).is_err());
        assert!(record_in(&dir, &reading("2026-13-01", 30)).is_err());
        assert!(change_in(&dir, "2026-12-28", "morning", "-3").is_err());
        assert!(change_in(&dir, "2026-12-28", "mood", "3").is_err());
        assert!(all_in(&dir).is_empty(), "nothing written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Undo of a change puts the day back only while it holds what the
    /// change left: a later read or correction stays.
    #[test]
    fn an_undo_leaves_a_later_word() {
        let dir = dir("undo");
        record_in(&dir, &reading("2026-12-28", 30)).unwrap();
        let done = change_in(&dir, "2026-12-28", "morning", "60").unwrap();
        change_in(&dir, "2026-12-28", "charged", "10").unwrap();
        assert!(!put_back_if(&dir, &done).unwrap(), "changed since: left");
        let done = change_in(&dir, "2026-12-28", "morning", "61").unwrap();
        assert!(put_back_if(&dir, &done).unwrap());
        assert_eq!(get_in(&dir, "2026-12-28").unwrap().stored.morning, Some(60));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn night(day: &str, asleep: &str, woke: &str, slept: Option<u32>) -> Reading {
        Reading { day: day.into(), stored: Stored { asleep: asleep.into(), woke: woke.into(), slept, ..Stored::default() } }
    }

    fn paris(when: &str) -> Zoned {
        when.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::get("Europe/Paris").unwrap()).unwrap()
    }

    /// A night is taken only when plausible: both times, 2 to 14 hours,
    /// ended on its day, begun that evening or after midnight; never struck.
    #[test]
    fn only_a_plausible_night_is_taken() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let evening = |r: &Reading| r.night(&zone).map(|n| (n.evening.to_string(), n.slept));
        let good = night("2026-12-28", "2026-12-27T22:40:00Z", "2026-12-28T06:10:00Z", Some(420));
        assert_eq!(evening(&good), Some(("2026-12-27".to_string(), 420)));
        let late = night("2026-12-28", "2026-12-28T00:30:00+01:00", "2026-12-28T07:00:00+01:00", None);
        assert_eq!(evening(&late), Some(("2026-12-27".to_string(), 390)), "begun after midnight: the evening before");
        for (asleep, woke) in [
            ("2026-12-27T06:00:00+01:00", "2026-12-28T07:00:00+01:00"),
            ("2026-12-28T06:00:00+01:00", "2026-12-28T07:00:00+01:00"),
            ("", "2026-12-28T07:00:00+01:00"),
            ("2026-12-26T23:00:00+01:00", "2026-12-27T07:00:00+01:00"),
            ("2026-12-28T13:00:00+01:00", "2026-12-28T19:00:00+01:00"),
        ] {
            assert_eq!(evening(&night("2026-12-28", asleep, woke, None)), None, "{asleep} {woke}");
        }
        let mut struck = good;
        struck.stored.struck = true;
        assert_eq!(evening(&struck), None);
    }

    /// The day starts at the measured waking, once the expected one is past,
    /// only for a night nobody said; what is said later wins; struck or
    /// turned off, it is taken off; after noon nothing moves.
    #[test]
    fn the_day_starts_at_the_measured_waking_unless_said() {
        use crate::needs::{Days, Needs, Sleep};
        let base = dir("start");
        let (dir, path) = (base.join("readings"), base.join("days.toml"));
        std::fs::create_dir_all(&base).unwrap();
        let needs = Needs { sleep_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), ..Sleep::default() }, ..Needs::default() };
        let evening: Date = "2026-12-27".parse().unwrap();
        let read = night("2026-12-28", "2026-12-27T23:30:00+01:00", "2026-12-28T08:40:00+01:00", None);
        record_in(&dir, &read).unwrap();
        let now = paris("2026-12-28T09:00:00");
        assert!(start_day(&path, &dir, &needs, true, &now).unwrap());
        assert!(!start_day(&path, &dir, &needs, true, &now).unwrap(), "once");
        let days = Days::load(&path);
        assert_eq!(days.get(evening, "sleep").unwrap().woke, "2026-12-28T08:40:00+01:00");
        assert!(!days.night_said(evening), "measured is not said");
        assert_eq!(needs.chain_on(now.date(), now.time_zone(), &days, &[], &crate::needs::ChainRules::shipped()).night_end, Some(paris("2026-12-28T08:40:00").timestamp().as_second()));
        // Said since: the word wins.
        let mut said = days.clone();
        said.change(evening, "sleep", |b| b.up = "08:00".into());
        assert_eq!(needs.chain_on(now.date(), now.time_zone(), &said, &[], &crate::needs::ChainRules::shipped()).night_end, Some(paris("2026-12-28T08:00:00").timestamp().as_second()));
        // Turned off, it goes.
        assert!(start_day(&path, &dir, &needs, false, &now).unwrap());
        assert_eq!(Days::load(&path).get(evening, "sleep").unwrap().woke, crate::needs::NOT_WOKEN);
        assert_eq!(needs.chain_on(now.date(), now.time_zone(), &Days::load(&path), &[], &crate::needs::ChainRules::shipped()).night_end, Some(paris("2026-12-28T07:00:00").timestamp().as_second()), "as planned");
        assert!(!start_day(&path, &dir, &needs, true, &now).unwrap(), "no other device writes it again");
        assert!(!start_day(&path, &dir, &needs, true, &paris("2026-12-28T12:30:00")).unwrap(), "the morning over");
        // A night said is never written on; one that ends before its expected waking waits for it.
        Days::change_file(&path, now.date(), |days| days.change(evening, "sleep", |b| b.down = "23:10".into())).unwrap();
        assert!(!start_day(&path, &dir, &needs, true, &now).unwrap(), "bed said");
        std::fs::remove_file(&path).unwrap();
        change_in(&dir, "2026-12-28", "woke", "2026-12-28T04:00:00+01:00").unwrap();
        assert!(!start_day(&path, &dir, &needs, true, &paris("2026-12-28T04:30:00")).unwrap(), "before the expected waking: nobody is woken");
        assert!(!start_day(&path, &dir, &needs, true, &paris("2026-12-28T07:10:00")).unwrap(), "past it: a waking before it has nothing left to move");
        change_in(&dir, "2026-12-28", "woke", "2026-12-28T07:05:00+01:00").unwrap();
        assert!(start_day(&path, &dir, &needs, true, &paris("2026-12-28T07:10:00")).unwrap());
        change_in(&dir, "2026-12-28", "struck", "true").unwrap();
        assert!(start_day(&path, &dir, &needs, true, &paris("2026-12-28T07:20:00")).unwrap(), "struck: taken off");
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// Two devices, each with its readings, its time zone and its news of the
    /// plan: neither undoes what the other wrote, and a waking checked against
    /// a plan moved since on another device never ends the night early.
    #[test]
    fn two_devices_never_write_the_waking_against_each_other() {
        use crate::needs::{Days, Needs, Sleep};
        let base = dir("two");
        let (desk, phone, path) = (base.join("desk"), base.join("phone"), base.join("days.toml"));
        std::fs::create_dir_all(&base).unwrap();
        let needs = Needs { sleep_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), ..Sleep::default() }, ..Needs::default() };
        let evening: Date = "2026-12-27".parse().unwrap();
        let read = |woke: &str| night("2026-12-28", "2026-12-27T23:30:00+01:00", woke, None);
        record_in(&desk, &read("2026-12-28T08:40:00+01:00")).unwrap();
        record_in(&phone, &read("")).unwrap();
        let now = paris("2026-12-28T09:10:00");
        let london = now.with_time_zone(jiff::tz::TimeZone::get("Europe/London").unwrap());
        assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
        assert!(!start_day(&path, &phone, &needs, true, &now).unwrap(), "a reading with no night yet takes nothing off");
        // In London the usual 07:00 is an hour later: said once, then neither device writes.
        start_day(&path, &desk, &needs, true, &london).unwrap();
        assert!(!start_day(&path, &desk, &needs, true, &now).unwrap());
        assert!(!start_day(&path, &desk, &needs, true, &london).unwrap());
        // A waking read later on one device wins on both.
        record_in(&phone, &read("2026-12-28T09:05:00+01:00")).unwrap();
        assert!(start_day(&path, &phone, &needs, true, &now).unwrap());
        assert!(!start_day(&path, &desk, &needs, true, &now).unwrap());
        // The night's end moved to 09:30 on another device: not over, whatever was measured before.
        let end = |days: &Days| needs.chain_on(now.date(), now.time_zone(), days, &[], &crate::needs::ChainRules::shipped()).night_end;
        Days::change_file(&path, now.date(), |days| days.change(evening, "sleep", |b| b.wake = "09:30".into())).unwrap();
        assert_eq!(end(&Days::load(&path)), Some(paris("2026-12-28T09:30:00").timestamp().as_second()));
        assert!(!start_day(&path, &desk, &needs, true, &now).unwrap(), "its new end is not past");
        let later = paris("2026-12-28T09:40:00");
        assert!(!start_day(&path, &desk, &needs, true, &later).unwrap(), "past, and later than every waking measured");
        assert_eq!(end(&Days::load(&path)), Some(paris("2026-12-28T09:30:00").timestamp().as_second()), "never before its planned end");
        record_in(&desk, &read("2026-12-28T09:35:00+01:00")).unwrap();
        assert!(start_day(&path, &desk, &needs, true, &later).unwrap());
        assert_eq!(end(&Days::load(&path)), Some(paris("2026-12-28T09:35:00").timestamp().as_second()));
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A waking measured before the expected one, known once that one is past: breakfast and the
    /// dose with it stay where the day had them, the dose is reminded at its time, breakfast keeps
    /// its notice, and « I'm getting up » is still offered. The same where another device, an older
    /// Sioul, wrote that waking in the day.
    #[test]
    fn an_early_measured_waking_moves_no_breakfast_nor_its_dose() {
        use crate::dosemeals::laid_around;
        use crate::health::{Health, HealthState};
        use crate::medicine_extras::{Extra, Extras, TakeTie, WITH};
        use crate::needs::{ChainRules, Days, Needs, Sleep};
        let base = dir("early");
        let (dir, path) = (base.join("readings"), base.join("days.toml"));
        std::fs::create_dir_all(&base).unwrap();
        let mut needs = Needs { sleep_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), ..Sleep::default() }, meals_on: true, ..Needs::default() };
        needs.meals[0].at = "07:30".into();
        let meal = needs.meal_ids()[0].clone();
        let evening: Date = "2026-12-27".parse().unwrap();
        record_in(&dir, &night("2026-12-28", "2026-12-27T23:00:00+01:00", "2026-12-28T05:30:00+01:00", None)).unwrap();
        assert!(!start_day(&path, &dir, &needs, true, &paris("2026-12-28T07:05:00")).unwrap());
        let now = paris("2026-12-28T07:30:00");
        let medicine: Health = toml::from_str("[[medicine]]\nid = \"demo\"\nname = \"Demo\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"07:30\"]\n").unwrap();
        let tie = TakeTie { meal, when: WITH.into(), ..TakeTie::default() };
        let extras = Extras { medicine: [("demo".to_string(), Extra { take: [("07:30".to_string(), tie)].into(), ..Extra::default() })].into(), ..Extras::default() };
        let due = |days: &Days| -> Vec<i64> {
            let health = medicine.clone().with_meals(extras.clone(), || laid_around(&needs, days, &|_| Vec::new(), &ChainRules::shipped(), &now));
            HealthState::default().to_remind(&health, &now, 30).iter().map(|d| d.at.timestamp().as_second()).collect()
        };
        assert_eq!(due(&Days::load(&path)), [now.timestamp().as_second()]);
        // The day as a Sioul that wrote such a waking left it.
        let mut days = Days::default();
        days.change(evening, "sleep", |b| (b.woke, b.woke_past) = ("2026-12-28T03:20:00+01:00".into(), "2026-12-28T07:00:00+01:00".into()));
        assert_eq!(due(&days), [now.timestamp().as_second()]);
        assert_eq!(needs.night_to_end(&paris("2026-12-28T08:00:00"), &days), Some(evening), "getting up is still offered");
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A reading the person corrected wins both ways, on every device, and settles: a reading
    /// nobody corrected never writes over it, there or not yet there. Corrected to before the
    /// expected waking, the night ends as planned.
    #[test]
    fn a_corrected_waking_wins_both_ways() {
        use crate::needs::{Days, Needs, Sleep};
        let base = dir("corrected");
        let (desk, phone, path) = (base.join("desk"), base.join("phone"), base.join("days.toml"));
        std::fs::create_dir_all(&base).unwrap();
        let needs = Needs { sleep_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), ..Sleep::default() }, ..Needs::default() };
        let now = paris("2026-12-28T09:30:00");
        let end = || needs.chain_on(now.date(), now.time_zone(), &Days::load(&path), &[], &crate::needs::ChainRules::shipped()).night_end;
        let at = |when: &str| Some(paris(when).timestamp().as_second());
        for device in [&desk, &phone] {
            record_in(device, &night("2026-12-28", "2026-12-27T23:00:00+01:00", "2026-12-28T09:10:00+01:00", None)).unwrap();
        }
        assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
        assert_eq!(end(), at("2026-12-28T09:10:00"));
        change_in(&desk, "2026-12-28", "woke", "2026-12-28T07:05:00+01:00").unwrap();
        assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
        assert_eq!(end(), at("2026-12-28T07:05:00"));
        assert!(!start_day(&path, &phone, &needs, true, &now).unwrap(), "the correction not there yet: nothing written against it");
        change_in(&phone, "2026-12-28", "woke", "2026-12-28T07:05:00+01:00").unwrap();
        assert!(!start_day(&path, &phone, &needs, true, &now).unwrap() && !start_day(&path, &desk, &needs, true, &now).unwrap(), "settled");
        change_in(&desk, "2026-12-28", "woke", "2026-12-28T06:30:00+01:00").unwrap();
        assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
        assert_eq!(end(), at("2026-12-28T07:00:00"), "as planned");
        assert!(!start_day(&path, &desk, &needs, true, &now).unwrap());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A corrected waking taken back leaves the night: it ends as the watch measured it, or as
    /// planned with no measure; a device the correction has not reached never takes it off.
    #[test]
    fn a_corrected_waking_taken_back_leaves_the_night() {
        use crate::needs::{Days, Needs, Sleep};
        let base = dir("taken-back");
        let (desk, phone, path) = (base.join("desk"), base.join("phone"), base.join("days.toml"));
        std::fs::create_dir_all(&base).unwrap();
        let needs = Needs { sleep_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), ..Sleep::default() }, ..Needs::default() };
        let now = paris("2026-12-28T11:30:00");
        let woke = || Days::load(&path).get("2026-12-27".parse().unwrap(), "sleep").map(|b| (b.woke.clone(), b.woke_kept));
        for device in [&desk, &phone] {
            record_in(device, &night("2026-12-28", "2026-12-27T23:00:00+01:00", "2026-12-28T07:10:00+01:00", None)).unwrap();
        }
        start_day(&path, &desk, &needs, true, &now).unwrap();
        for (undone_at, field) in [("2026-12-28T11:35:00", "undo"), ("2026-12-28T12:20:00", "undo"), ("2026-12-28T11:50:00", "kept")] {
            let done = change_in(&desk, "2026-12-28", "woke", "2026-12-28T11:00:00+01:00").unwrap();
            assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
            assert_eq!(woke(), Some(("2026-12-28T11:00:00+01:00".to_string(), true)));
            assert!(!start_day(&path, &phone, &needs, true, &now).unwrap(), "the correction not there yet: left");
            if field == "undo" {
                assert!(put_back_if(&desk, &done).unwrap());
            } else {
                change_in(&desk, "2026-12-28", "woke", "2026-12-28T07:10:00+01:00").unwrap();
                change_in(&desk, "2026-12-28", "kept", "false").unwrap();
            }
            let later = paris(undone_at);
            assert!(start_day(&path, &desk, &needs, true, &later).unwrap(), "{undone_at}");
            assert_eq!(woke(), Some(("2026-12-28T07:10:00+01:00".to_string(), false)), "the watch's again, {undone_at}");
            assert!(!start_day(&path, &desk, &needs, true, &later).unwrap() && !start_day(&path, &phone, &needs, true, &later).unwrap(), "settled");
        }
        // No reading before the correction: nothing is left of it, the night ends as planned.
        std::fs::remove_file(&path).unwrap();
        let alone = base.join("alone");
        record_in(&alone, &night("2026-12-28", "2026-12-27T23:00:00+01:00", "2026-12-28T11:00:00+01:00", None)).unwrap();
        change_in(&alone, "2026-12-28", "kept", "true").unwrap();
        assert!(start_day(&path, &alone, &needs, true, &now).unwrap() && woke().is_some());
        std::fs::remove_dir_all(&alone).unwrap();
        assert!(start_day(&path, &alone, &needs, true, &now).unwrap());
        assert_eq!(woke(), None);
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// Two corrections, the second taken back after noon: the night is the first's. Sioul stopped
    /// between a correction and its Undo: the next start takes it off. A year's file that does not
    /// read takes nothing off.
    #[test]
    fn a_correction_taken_back_is_known_after_another_and_after_a_stop() {
        use crate::needs::{Days, Needs, Sleep};
        let base = dir("taken-back-twice");
        let (desk, path) = (base.join("desk"), base.join("days.toml"));
        std::fs::create_dir_all(&base).unwrap();
        let needs = Needs { sleep_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), ..Sleep::default() }, ..Needs::default() };
        let (now, later) = (paris("2026-12-28T11:30:00"), paris("2026-12-28T12:20:00"));
        let woke = || Days::load(&path).get("2026-12-27".parse().unwrap(), "sleep").map(|b| (b.woke.clone(), b.woke_kept));
        let said = |at: &str, kept: bool| Some((format!("2026-12-28T{at}:00+01:00"), kept));
        record_in(&desk, &night("2026-12-28", "2026-12-27T23:00:00+01:00", "2026-12-28T07:10:00+01:00", None)).unwrap();
        change_in(&desk, "2026-12-28", "woke", "2026-12-28T08:00:00+01:00").unwrap();
        assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
        let second = change_in(&desk, "2026-12-28", "woke", "2026-12-28T11:00:00+01:00").unwrap();
        assert!(start_day(&path, &desk, &needs, true, &now).unwrap());
        assert_eq!(woke(), said("11:00", true));
        assert!(put_back_if(&desk, &second).unwrap());
        assert!(start_day(&path, &desk, &needs, true, &later).unwrap());
        assert_eq!(woke(), said("08:00", true));
        assert!(!start_day(&path, &desk, &needs, true, &later).unwrap(), "settled");
        // Sioul stops, and the correction is undone meanwhile.
        CORRECTED.lock().unwrap().remove(&desk);
        change_in(&desk, "2026-12-28", "woke", "2026-12-28T07:10:00+01:00").unwrap();
        change_in(&desk, "2026-12-28", "kept", "false").unwrap();
        // The year's file does not read at one look: nothing is taken off.
        let file = path_of(&desk, "2026-12-28").unwrap();
        let text = std::fs::read(&file).unwrap();
        std::fs::write(&file, "format = [").unwrap();
        assert!(!start_day(&path, &desk, &needs, true, &later).unwrap());
        assert_eq!(woke(), said("08:00", true));
        std::fs::write(&file, text).unwrap();
        assert!(start_day(&path, &desk, &needs, true, &later).unwrap());
        assert_eq!(woke(), said("07:10", false));
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A short night: under 6 hours, or two of the last three under 6 h 30;
    /// never one the person said, never without last night's measure.
    #[test]
    fn a_short_night_is_known_by_its_length() {
        let days = crate::needs::Days::default();
        let now = paris("2026-12-28T09:00:00");
        let of = |minutes: [Option<u32>; 3]| -> Vec<Reading> {
            minutes.iter().zip(26..).filter_map(|(m, d)| m.map(|m| night(&format!("2026-12-{d}"), &format!("2026-12-{}T23:00:00+01:00", d - 1), &format!("2026-12-{d}T07:30:00+01:00"), Some(m)))).collect()
        };
        assert!(short_night(&of([None, None, Some(350)]), &days, &now));
        assert!(!short_night(&of([None, None, Some(380)]), &days, &now));
        assert!(short_night(&of([Some(385), None, Some(380)]), &days, &now), "two of three");
        assert!(!short_night(&of([Some(300), Some(300), None]), &days, &now), "last night not measured");
        assert!(!short_night(&of([None, None, Some(350)]), &days, &paris("2026-12-28T12:10:00")));
        let mut said = crate::needs::Days::default();
        said.change("2026-12-27".parse().unwrap(), "sleep", |b| b.up = "07:00".into());
        assert!(!short_night(&of([None, None, Some(350)]), &said, &now), "a night said is the person's");
    }

    /// The watch maker's zones: 25 is low, 26 medium, 50 medium, 51 high,
    /// 76 very high; low gives fog, medium haze, nothing above.
    #[test]
    fn the_zones_give_the_weather() {
        assert_eq!([0, 25, 26, 50, 51, 75, 76, 100].map(zone_of), ["low", "low", "medium", "medium", "high", "high", "very-high", "very-high"]);
        assert_eq!([10, 40, 60, 90].map(weather_of), [Some(Weather::Fog), Some(Weather::Haze), None, None]);
    }

    /// The morning weighs only today's reading, read today, after a covered
    /// night, not struck, before noon in the person's zone.
    #[test]
    fn only_this_morning_weighs() {
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(1));
        let at = |when: &str| when.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let low = reading("2026-12-28", 20);
        assert_eq!(morning_word(Some(&low), &at("2026-12-28T08:00")), Some(Some(Weather::Fog)));
        assert_eq!(morning_word(Some(&reading("2026-12-28", 40)), &at("2026-12-28T08:00")), Some(Some(Weather::Haze)));
        assert_eq!(morning_word(Some(&reading("2026-12-28", 80)), &at("2026-12-28T08:00")), Some(None), "a good morning: weighed, nothing");
        assert_eq!(morning_word(Some(&low), &at("2026-12-28T12:00")), None, "after noon");
        assert_eq!(morning_word(Some(&low), &at("2026-12-29T08:00")), None, "yesterday's");
        assert_eq!(morning_word(None, &at("2026-12-28T08:00")), None);
        let uncovered = Reading { stored: Stored { covered: false, ..low.stored.clone() }, ..low.clone() };
        assert_eq!(morning_word(Some(&uncovered), &at("2026-12-28T08:00")), None, "a night not covered");
        let struck = Reading { stored: Stored { struck: true, ..low.stored.clone() }, ..low.clone() };
        assert_eq!(morning_word(Some(&struck), &at("2026-12-28T08:00")), None, "struck");
        // Read the evening before, in the person's zone: not this morning's.
        let early = Reading { stored: Stored { read: "2026-12-27T22:30:00+00:00".into(), ..low.stored.clone() }, ..low.clone() };
        assert_eq!(morning_word(Some(&early), &at("2026-12-28T08:00")), None, "read yesterday");
        // 23:30 UTC is already the 28th at UTC+1: the day boundary in the person's zone.
        let midnight = Reading { stored: Stored { read: "2026-12-27T23:30:00+00:00".into(), ..low.stored.clone() }, ..low };
        assert_eq!(morning_word(Some(&midnight), &at("2026-12-28T08:00")), Some(Some(Weather::Fog)), "the person's day");
    }

    /// The preset as the settings say it: on unless turned off, setting unless
    /// « Le dire seulement »; weighed from the file, once, on today's day only.
    #[test]
    fn the_preset_weighs_today_s_reading() {
        use crate::today::Today;
        let config = |text: &str| toml::from_str::<crate::config::Config>(text).unwrap();
        assert_eq!(preset_of(&config("")), (true, true), "on, setting, as shipped");
        assert!(!preset_of(&config("[presets.reading-lightens-day]\non = false\n")).0);
        assert_eq!(preset_of(&config("[presets.reading-lightens-day.params]\nsay_only = \"true\"\n")), (true, false));
        let dir = dir("weigh");
        record_in(&dir, &reading("2026-12-28", 40)).unwrap();
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(1));
        let now = "2026-12-28T08:10".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone).unwrap();
        let mut today = Today { date: "2026-12-28".into(), ..Today::default() };
        assert!(!weigh(&mut today, &dir, (false, true), &now), "off: nothing");
        assert!(weigh(&mut today, &dir, (true, true), &now));
        assert_eq!((today.weather_now(), today.tapped), (Weather::Haze, Weather::Clear), "the reading's leaf, never the tap");
        assert!(!weigh(&mut today, &dir, (true, true), &now), "once");
        let mut yesterday = Today { date: "2026-12-27".into(), ..Today::default() };
        assert!(!weigh(&mut yesterday, &dir, (true, true), &now), "another day's file");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file written by a newer Sioul is never written into; a later
    /// version's keys stay through a read.
    #[test]
    fn a_newer_file_is_left_alone() {
        let dir = dir("newer");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("2026.toml"), "format = 2\n").unwrap();
        assert!(record_in(&dir, &reading("2026-12-28", 30)).is_err());
        std::fs::write(dir.join("2026.toml"), "format = 1\n[day.\"2026-12-28\"]\nmorning = 30\nlater_key = \"kept\"\n").unwrap();
        record_in(&dir, &reading("2026-12-28", 31)).unwrap();
        assert!(std::fs::read_to_string(dir.join("2026.toml")).unwrap().contains("later_key = \"kept\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
