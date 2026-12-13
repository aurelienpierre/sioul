// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Time for you (docs/areas.md, "Time for you"; the research in
//! docs/research/protected-time.md): stretches of the week the person keeps
//! for what they enjoy, from an hour to an hour on the days ticked, with a few
//! words of their own if they want. Sioul keeps the time and says nothing
//! about the activity: the plan lays nothing in it (`plan::Settings::with_for_you`),
//! work and admin wait (`quiet::mode`, `quiet::Reason::ForYou`), and what
//! reaches the person is what reaches them in Time for you (the matrix's
//! layer, `attention::Now::of`). Nothing is recorded: no start to keep, no
//! tick, no timer, no count, and no word when it passes unused (KT13, KT14).
//!
//! Kept in the settings as a list of its own (`[[for_you]]`, `Config::for_you`),
//! which an older Sioul passes over and keeps in its file, and which the
//! sharing carries whole as one entry. A day's change (moved, or taken out
//! of that day) is one value in `quiet.toml` (`[for_you]`, by id,
//! `Overrides::for_you`), for that date only: it lapses by itself, and
//! nothing is carried to the next day (KT22).
//!
//! An event may count as time for you too (`agenda::Occurrence::for_you`,
//! its own line `X-SIOUL-FOR-YOU`, or the person's own file for a meeting
//! with others, `own_time::Own::for_you`). It stays an appointment in every
//! way (the agenda, its reminders, its guests, its server untouched); while
//! it lasts, it is kept as time for you (`of_events`), and it never moves a
//! time for you of the settings.

use crate::needs::Kept;
use jiff::Zoned;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The kind of a kept block that is a time for you (`needs::Kept::kind`).
pub const KIND: &str = "for-you";

/// The line an event carries when it counts as time for you: Sioul's own,
/// which other clients keep as they keep every `X-` line (RFC 5545 §3.8.8.2).
pub const EVENT_LINE: &str = "X-SIOUL-FOR-YOU";

/// Whether an event's own line says it counts as time for you: "TRUE" (any
/// case); anything else, or no line, does not.
pub fn marked(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("TRUE")
}

/// The key's prefix of a time for you of the settings (`ForYou::key`).
pub const KEY_PREFIX: &str = "for-you:";

/// The key's prefix of an event that counts as time for you (`of_events`).
pub const EVENT_PREFIX: &str = "event:";

fn yes() -> bool {
    true
}

fn every_day() -> [bool; 7] {
    [true; 7]
}

/// One time for you, as the person set it (Settings ▸ Hours ▸ Time for
/// you). It holds what the person set and nothing about what they did: no
/// minutes done, no goal, no count, no last time used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForYou {
    /// A stable name, for the day's changes (`quiet.toml`); made when added.
    #[serde(default)]
    pub id: String,
    /// The person's own words, if they want ("Music"); none by default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// From, to: hours on the clock ("18:00", "19:30"). `to` at or before
    /// `from` passes midnight.
    pub from: String,
    pub to: String,
    /// The weekdays it comes, Monday first, by the day it begins.
    #[serde(default = "every_day")]
    pub days: [bool; 7],
    /// The one notice about the work, a quarter of an hour before it, while
    /// work or admin is what now is for ("No new big task"); on by default.
    #[serde(default = "yes")]
    pub before: bool,
    /// A quiet notice at its opening, no sound ("Time for you."); off by default.
    #[serde(default)]
    pub opening: bool,
    /// An address in Sioul its words open (a note, a project, a task, a
    /// sequence); none by default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub open: String,
}

impl Default for ForYou {
    fn default() -> ForYou {
        ForYou { id: String::new(), name: String::new(), from: String::new(), to: String::new(), days: every_day(), before: true, opening: false, open: String::new() }
    }
}

impl ForYou {
    /// Its key among the day's kept blocks: "for-you:<id>".
    pub fn key(&self) -> String {
        format!("{KEY_PREFIX}{}", self.id)
    }

    /// Its hours on the clock, when both read.
    pub fn times(&self) -> Option<(Time, Time)> {
        Some((time_of(&self.from)?, time_of(&self.to)?))
    }

    /// Whether it says enough to be kept: both hours read, and they differ.
    pub fn valid(&self) -> bool {
        self.times().is_some_and(|(from, to)| from != to)
    }
}

/// The settings' list, read leniently: an entry that does not read (a
/// newer Sioul's, or a hand edit cut short) is passed over, the rest read;
/// a key that is no list is none. Never the whole configuration refused.
pub fn lenient<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<ForYou>, D::Error> {
    let value = toml::Value::deserialize(deserializer)?;
    let toml::Value::Array(entries) = value else { return Ok(Vec::new()) };
    Ok(entries.into_iter().filter_map(|entry| entry.try_into::<ForYou>().ok()).collect())
}

/// The list as the settings' file says it (`config.toml`'s `[[for_you]]`
/// alone, read leniently): for whatever reads the time without the whole
/// configuration (`quiet::Blocks::read`, a phone's background step, an
/// agent's server). None when the file is missing or does not read.
pub fn read(path: &Path) -> Vec<ForYou> {
    #[derive(Deserialize)]
    struct Only {
        #[serde(default, rename = "for_you", deserialize_with = "lenient")]
        list: Vec<ForYou>,
    }
    crate::files::read_to_string(path).ok().and_then(|text| toml::from_str::<Only>(&text).ok()).map(|only| only.list).unwrap_or_default()
}

/// One day's change of a time for you.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Moved that day: from, to on the clock.
    Moved(Time, Time),
    /// Taken out of that day ("Remove from today").
    Off,
}

/// A day's change as it is written in `quiet.toml`, one value: "2026-12-12
/// 20:00-21:30", "2026-12-12 off". One value, never a table: the sharing
/// merges that file key by key, and a change in three fields could arrive
/// in halves from two devices.
pub fn stamp(date: Date, change: Change) -> String {
    match change {
        Change::Moved(from, to) => format!("{date} {}-{}", hh_mm(from), hh_mm(to)),
        Change::Off => format!("{date} off"),
    }
}

/// A day's change read back (`stamp`); none when it does not read.
pub fn change_of(stamp: &str) -> Option<(Date, Change)> {
    let (date, what) = stamp.trim().split_once(' ')?;
    let date: Date = date.trim().parse().ok()?;
    let what = what.trim();
    if what.eq_ignore_ascii_case("off") {
        return Some((date, Change::Off));
    }
    let (from, to) = what.split_once('-')?;
    let (from, to) = (time_of(from)?, time_of(to)?);
    (from != to).then_some((date, Change::Moved(from, to)))
}

/// "18:30" → 18:30; "8:5" too.
fn time_of(text: &str) -> Option<Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    Time::new(hour.trim().parse().ok()?, minute.trim().parse().ok()?, 0, 0).ok()
}

/// 18:30 → "18:30".
pub fn hh_mm(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// `date` at `time` in `zone`, Unix seconds (a time skipped by a change of hour, after it).
fn at(date: Date, time: Time, zone: &TimeZone) -> Option<i64> {
    date.to_datetime(time).to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// From and to on `date`, Unix seconds: `to` at or before `from` ends the next day.
fn span(date: Date, from: Time, to: Time, zone: &TimeZone) -> Option<(i64, i64)> {
    let start = at(date, from, zone)?;
    let end_date = if to <= from { date.tomorrow().ok()? } else { date };
    let end = at(end_date, to, zone)?;
    (end > start).then_some((start, end))
}

/// The times for you that begin on `date`, each as that day has it (moved,
/// or taken out: not there), in order of start. `changes` are the day's
/// changes by id (`Overrides::for_you`); a change for another date is none.
pub fn kept_on(list: &[ForYou], changes: &BTreeMap<String, String>, date: Date, zone: &TimeZone) -> Vec<Kept> {
    let weekday = date.weekday().to_monday_zero_offset() as usize;
    let mut out = Vec::new();
    for (index, one) in list.iter().enumerate().filter(|(_, one)| one.days[weekday] && one.valid()) {
        let change = changes.get(&one.id).and_then(|s| change_of(s)).filter(|(day, _)| *day == date && !one.id.is_empty()).map(|(_, change)| change);
        let (from, to) = match (change, one.times()) {
            (Some(Change::Off), _) | (_, None) => continue,
            (Some(Change::Moved(from, to)), _) => (from, to),
            (None, Some(times)) => times,
        };
        let Some((start, end)) = span(date, from, to, zone) else { continue };
        out.push(Kept { key: one.key(), kind: KIND, index, name: one.name.clone(), start, at: start, end, notices: one.before, opening: one.opening, taken: false });
    }
    out.sort_by_key(|k| k.start);
    out
}

/// The times for you touching `date` (one from the evening before running
/// past midnight among them), as (start, end), Unix seconds.
pub fn spans_touching(list: &[ForYou], changes: &BTreeMap<String, String>, date: Date, zone: &TimeZone) -> Vec<(i64, i64)> {
    if list.is_empty() {
        return Vec::new();
    }
    let midnight = at(date, Time::midnight(), zone).unwrap_or(0);
    let next = date.tomorrow().ok().and_then(|d| at(d, Time::midnight(), zone)).unwrap_or(midnight + 86_400);
    [date.yesterday().ok(), Some(date)].into_iter().flatten().flat_map(|d| kept_on(list, changes, d, zone)).filter(|k| k.end > midnight && k.start < next).map(|k| (k.start, k.end)).collect()
}

/// The times for you around `now`: those that began yesterday (one past
/// midnight still going on), today's and tomorrow's, in order of start.
pub fn kept_around(list: &[ForYou], changes: &BTreeMap<String, String>, now: &Zoned) -> Vec<Kept> {
    if list.is_empty() {
        return Vec::new();
    }
    let today = now.date();
    let mut out: Vec<Kept> = [today.yesterday().ok(), Some(today), today.tomorrow().ok()].into_iter().flatten().flat_map(|date| kept_on(list, changes, date, now.time_zone())).collect();
    out.sort_by_key(|k| k.start);
    out
}

/// The events that count as time for you (`Occurrence::for_you`), as kept
/// blocks, from their start to their end (the time kept to get there and
/// back is the appointment's, not time for you): never one cancelled,
/// declined, of a whole day, or another person's. No notice of their own
/// here: an event reminds as its own reminders say.
pub fn of_events(events: &[crate::agenda::Occurrence]) -> Vec<Kept> {
    events
        .iter()
        .filter(|e| e.for_you && !e.cancelled && !e.declined && !e.all_day && !e.another_persons() && e.end > e.start)
        .map(|e| Kept { key: format!("{EVENT_PREFIX}{}", e.uid), kind: KIND, index: 0, name: e.summary.clone(), start: e.start, at: e.start, end: e.end, notices: false, opening: false, taken: false })
        .collect()
}

/// Whether a kept block is an event that counts as time for you (`of_events`),
/// not a time for you of the settings.
pub fn is_event(kept: &Kept) -> bool {
    kept.kind == KIND && kept.key.starts_with(EVENT_PREFIX)
}

/// The time for you of the settings an event laid from `start` to `end`
/// (Unix seconds) falls in, on the day it begins and the day before (one
/// past midnight): (from, to), Unix seconds, as that day has it. What the
/// line where the hours are typed says once ("This falls in your time for
/// you (18:00 to 19:30)."); nothing is asked, and the event holds that day.
pub fn falls_in(list: &[ForYou], changes: &BTreeMap<String, String>, start: i64, end: i64, zone: &TimeZone) -> Option<(i64, i64)> {
    let date = jiff::Timestamp::from_second(start).ok()?.to_zoned(zone.clone()).date();
    [date.yesterday().ok(), Some(date)].into_iter().flatten().flat_map(|d| kept_on(list, changes, d, zone)).find(|k| k.start < end.max(start + 60) && start < k.end).map(|k| (k.start, k.end))
}

/// The line said once where an event's hours are typed (the event form) or
/// on an invitation's card, when they fall in a time for you of the
/// settings: "This falls in your time for you (18:00 to 19:30)." Nothing to
/// confirm, nothing after: that day the event holds, and what is left of the
/// time for you stays kept (KT9). "" when they fall in none. `start` and
/// `end` are a form's ("2026-12-12T18:30"), on `own`'s clock; the time for
/// you is said on `zone`'s, the one shown.
#[allow(clippy::too_many_arguments)]
pub fn falls_line(list: &[ForYou], changes: &BTreeMap<String, String>, start: &str, end: &str, own: &TimeZone, zone: &TimeZone, tr: &crate::i18n::Translator) -> String {
    let read = |wall: &str| wall.trim().parse::<jiff::civil::DateTime>().ok().filter(|_| wall.trim().len() > 10).and_then(|w| w.to_zoned(own.clone()).ok()).map(|z| z.timestamp().as_second());
    let (Some(from), Some(until)) = (read(start), read(end)) else { return String::new() };
    match falls_in(list, changes, from, until, zone) {
        Some((kept_from, kept_to)) => said_falls(kept_from, kept_to, zone, tr),
        None => String::new(),
    }
}

/// "This falls in your time for you (18:00 to 19:30).", its hours on `zone`'s clock.
pub fn said_falls(from: i64, to: i64, zone: &TimeZone, tr: &crate::i18n::Translator) -> String {
    let clock = |at: i64| jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let mut args = crate::i18n::args();
    args.set("from", clock(from));
    args.set("to", clock(to));
    tr.text("for-you-event-falls", Some(&args))
}

/// A new id for a time for you: short, unique enough for one person's list.
pub fn new_id() -> String {
    crate::ids::new()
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

    fn music() -> ForYou {
        ForYou { id: "m1".into(), name: "Music".into(), from: "18:00".into(), to: "19:30".into(), days: [true, true, true, true, true, false, false], ..ForYou::default() }
    }

    fn clock(stamp: i64) -> String {
        jiff::Timestamp::from_second(stamp).unwrap().to_zoned(zone()).strftime("%Y-%m-%d %H:%M").to_string()
    }

    /// On its days at its hours, its words and switches carried; not on a
    /// day not ticked; one that passes midnight ends the next morning.
    #[test]
    fn kept_on_its_days_at_its_hours() {
        // Friday 11 December 2026, Saturday the 12th.
        let kept = kept_on(&[music()], &BTreeMap::new(), day("2026-12-11"), &zone());
        assert_eq!(kept.len(), 1);
        let k = &kept[0];
        assert_eq!((k.kind, k.key.as_str(), k.name.as_str(), clock(k.start), clock(k.end), k.notices, k.opening), (KIND, "for-you:m1", "Music", "2026-12-11 18:00".to_string(), "2026-12-11 19:30".to_string(), true, false));
        assert!(kept_on(&[music()], &BTreeMap::new(), day("2026-12-12"), &zone()).is_empty(), "not on Saturdays");
        let late = ForYou { id: "n".into(), from: "23:00".into(), to: "00:30".into(), ..ForYou::default() };
        let k = &kept_on(&[late.clone()], &BTreeMap::new(), day("2026-12-12"), &zone())[0];
        assert_eq!((clock(k.start), clock(k.end)), ("2026-12-12 23:00".to_string(), "2026-12-13 00:30".to_string()));
        // Around a quarter past midnight: yesterday's, still going on, is there.
        let now: Zoned = "2026-12-13T00:15[Europe/Paris]".parse().unwrap();
        assert!(kept_around(&[late], &BTreeMap::new(), &now).iter().any(|k| k.start <= now.timestamp().as_second() && now.timestamp().as_second() < k.end));
        // Hours that do not read, or the same twice: never kept.
        let broken = ForYou { id: "b".into(), from: "soon".into(), to: "19:00".into(), ..ForYou::default() };
        let same = ForYou { id: "s".into(), from: "19:00".into(), to: "19:00".into(), ..ForYou::default() };
        assert!(kept_on(&[broken, same], &BTreeMap::new(), day("2026-12-11"), &zone()).is_empty());
    }

    /// A day's change: moved that day, or taken out of it; for its date
    /// alone, so that the next day is as usual (KT22).
    #[test]
    fn a_day_s_change_is_for_its_date_alone() {
        let moved = BTreeMap::from([("m1".to_string(), stamp(day("2026-12-11"), Change::Moved(Time::constant(20, 0, 0, 0), Time::constant(21, 30, 0, 0))))]);
        assert_eq!(moved["m1"], "2026-12-11 20:00-21:30");
        let k = &kept_on(&[music()], &moved, day("2026-12-11"), &zone())[0];
        assert_eq!((clock(k.start), clock(k.end)), ("2026-12-11 20:00".to_string(), "2026-12-11 21:30".to_string()));
        let k = &kept_on(&[music()], &moved, day("2026-12-14"), &zone())[0];
        assert_eq!(clock(k.start), "2026-12-14 18:00", "the next day as usual");
        let off = BTreeMap::from([("m1".to_string(), stamp(day("2026-12-11"), Change::Off))]);
        assert_eq!(off["m1"], "2026-12-11 off");
        assert!(kept_on(&[music()], &off, day("2026-12-11"), &zone()).is_empty());
        assert_eq!(kept_on(&[music()], &off, day("2026-12-14"), &zone()).len(), 1, "nothing owed, nothing carried");
        assert_eq!(change_of("2026-12-11 off"), Some((day("2026-12-11"), Change::Off)));
        assert_eq!(change_of("nonsense"), None);
        assert_eq!(change_of("2026-12-11 20:00-20:00"), None);
    }

    /// The settings' list read leniently: one entry that does not read is
    /// passed over, the others kept; no list, none.
    #[test]
    fn the_list_reads_leniently() {
        #[derive(Deserialize)]
        struct Only {
            #[serde(default, rename = "for_you", deserialize_with = "lenient")]
            list: Vec<ForYou>,
        }
        let text = "[[for_you]]\nid = \"a\"\nfrom = \"18:00\"\nto = \"19:00\"\n\n[[for_you]]\nid = \"b\"\nfrom = 18\n\n[[for_you]]\nid = \"c\"\nname = \"Walk\"\nfrom = \"07:00\"\nto = \"08:00\"\ndays = [true, false, true, false, true, false, false]\nbefore = false\nopening = true\nnewer = \"kept by the file, passed over here\"\n";
        let read: Only = toml::from_str(text).unwrap();
        assert_eq!(read.list.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert!(read.list[0].before && !read.list[0].opening && read.list[0].days == [true; 7], "the defaults");
        assert!(!read.list[1].before && read.list[1].opening && read.list[1].name == "Walk");
        let none: Only = toml::from_str("for_you = 3\n").unwrap();
        assert!(none.list.is_empty());
    }

    /// An event marked as time for you is kept from its start to its end;
    /// one cancelled, declined, of a whole day or unmarked is not.
    #[test]
    fn marked_events_are_kept_while_they_last() {
        let event = |uid: &str, for_you: bool| crate::agenda::Occurrence { uid: uid.into(), summary: "Guided meditation".into(), start: 1000, end: 4600, for_you, ..Default::default() };
        let events = [event("a", true), event("b", false), crate::agenda::Occurrence { cancelled: true, ..event("c", true) }, crate::agenda::Occurrence { all_day: true, ..event("d", true) }];
        let kept = of_events(&events);
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].key.as_str(), kept[0].start, kept[0].end, kept[0].notices), ("event:a", 1000, 4600, false));
        assert!(is_event(&kept[0]));
        assert!(!is_event(&kept_on(&[music()], &BTreeMap::new(), day("2026-12-11"), &zone())[0]));
    }

    /// An event laid over a time for you is said once where its hours are
    /// typed: the time for you it falls in, as that day has it; none outside.
    #[test]
    fn an_event_laid_over_it_is_said() {
        let at = |text: &str| text.parse::<Zoned>().unwrap().timestamp().as_second();
        let falls = falls_in(&[music()], &BTreeMap::new(), at("2026-12-11T18:30[Europe/Paris]"), at("2026-12-11T19:00[Europe/Paris]"), &zone()).unwrap();
        assert_eq!((clock(falls.0), clock(falls.1)), ("2026-12-11 18:00".to_string(), "2026-12-11 19:30".to_string()));
        assert!(falls_in(&[music()], &BTreeMap::new(), at("2026-12-11T16:00[Europe/Paris]"), at("2026-12-11T17:00[Europe/Paris]"), &zone()).is_none());
        assert!(falls_in(&[music()], &BTreeMap::new(), at("2026-12-11T19:30[Europe/Paris]"), at("2026-12-11T20:00[Europe/Paris]"), &zone()).is_none(), "touching its end is outside");
        // The form's line, on its own clock, said on the clock shown.
        let tr = crate::i18n::Translator::new("en");
        assert_eq!(falls_line(&[music()], &BTreeMap::new(), "2026-12-11T18:30", "2026-12-11T19:00", &zone(), &zone(), &tr), "This falls in your time for you (18:00 to 19:30).");
        assert_eq!(falls_line(&[music()], &BTreeMap::new(), "2026-12-11T17:30", "2026-12-11T18:00", &TimeZone::UTC, &zone(), &tr), "This falls in your time for you (18:00 to 19:30).", "17:30 UTC is 18:30 here");
        assert_eq!(falls_line(&[music()], &BTreeMap::new(), "2026-12-11T16:00", "2026-12-11T17:00", &zone(), &zone(), &tr), "");
        assert_eq!(falls_line(&[music()], &BTreeMap::new(), "2026-12-11", "2026-12-12", &zone(), &zone(), &tr), "", "a whole day: no line");
    }
}
