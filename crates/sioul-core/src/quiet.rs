// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The time now, and what comes then (docs/areas.md). Five times: work and
//! admin, the hours you set; meals and sleep, from Health; and leisure,
//! every other time: evenings, days without hours, time off, a day closed
//! early. Sleep first, then meals, then the hours. Two overrides, each until
//! a time, kept in `$XDG_STATE_HOME/sioul/quiet.toml`: working late keeps
//! work in view; done for the day brings leisure early, until work comes
//! back. Outside work, work rests (quiet time); during sleep nothing
//! disturbs, as usual: no notification but the doses you asked for. Two
//! pauses come above them (docs/pauses.md, `pause`): the pause holds
//! everything, whatever the time; Free time is leisure whatever the hour,
//! sleep first, and may move the end of today's work later.
//!
//! What reaches you when, who and what, is one matrix (`attention`,
//! docs/attention.md): its columns are these times, the pauses and two
//! layers above them; the Porch's mail is shown as it says (`Attention::mail`).
//!
//! Detachment from work in the evening is what recovery needs most
//! (Sonnentag & Fritz 2007, 2015); work cues in off-hours keep it from
//! happening. Codes from verified senders still come at once: they are asked for.

use crate::areas::{Area, Here, Lines, TaskAreas, Time, Week};
use crate::vacations::DaysOff;
use crate::window::{self, AdminWindow};
use jiff::civil::Date;
use jiff::{Span, Zoned};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Why the time is what it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// Within working hours.
    Working,
    /// No working or admin hours are set: everything comes.
    NoHours,
    /// Working past the usual hours, by choice.
    WorkingLate,
    /// Work shown now, by choice, until you say otherwise or the next working day is over.
    WorkNow,
    /// After or before the day's hours.
    Evening,
    /// A day without working hours.
    DayOff,
    /// Holidays, sick leave.
    TimeOff,
    /// Stopped early, by choice.
    DoneForTheDay,
    /// Hours set for your own admin.
    AdminTime,
    /// Hours set for « Ménage » (M2): the home's chores and leisure come.
    HouseholdTime,
    /// A meal, from getting it ready to its end.
    Meal,
    /// The night, from bedtime to waking.
    Sleep,
    /// The night's first hour, winding down before bed: sleep's already.
    WindingDown,
    /// A nap, and the minutes to come back after it.
    Nap,
    /// Free time ("Temps libre"): leisure whatever the hour, by choice (docs/pauses.md).
    FreeTime,
    /// The pause ("En pause"): everything Sioul shows held, whatever the time (docs/pauses.md).
    Paused,
    /// After the usual end, while today's end of work moved by free time (docs/pauses.md).
    Extended,
    /// A time for you (`for_you`): leisure Sioul defends, set by the person,
    /// or an event that counts as time for you. Work and admin wait.
    ForYou,
}

/// What now is for, and until when.
#[derive(Debug, Clone, PartialEq)]
pub struct Mode {
    /// Work rests: these are not work's hours (leisure, meals, sleep, admin).
    pub quiet: bool,
    /// What now is for (docs/areas.md).
    pub time: Time,
    /// Which times your week holds.
    pub week: Week,
    pub reason: Reason,
    /// When this time changes: its hours end, a meal or the night begins, you wake.
    pub until: Option<Zoned>,
    /// When work comes back, for what waits for it (a thought noted now): as
    /// the hours stand, meals and sleep aside.
    pub back: Option<Zoned>,
    /// The time off's word, when it is time off.
    pub label: String,
    /// This device among the others, by what each is for (docs/areas.md,
    /// "What each device is for"): what it shows and tells now is what
    /// comes forward on it (`brings`). As `mode` makes it, a device nobody
    /// said anything of, which narrows nothing: the person's own week, for
    /// the plan and for agents (`on` gives it this device's line).
    pub here: Here,
}

impl Mode {
    /// The same time on this device, by what the person said each device is
    /// for (`lines`: this device's line and those of the others that count).
    pub fn on(mut self, lines: &Lines) -> Mode {
        self.here = lines.here(self.week);
        self
    }

    /// Whether something for `area` comes forward on this device now: its
    /// area meets this device's cell for the time (`Here::brings`). With
    /// nothing said of this device, the hours' own answer (`areas::in_view`).
    pub fn brings(&self, area: Area) -> bool {
        self.here.brings(area, self.time, self.week)
    }

    /// Whether this device, and not the hour, keeps something for `area`
    /// back now: for the words that say why.
    pub fn keeps_back(&self, area: Area) -> bool {
        self.here.keeps_back(area, self.time, self.week)
    }

    /// Whether something for `area` is another device's: this device keeps
    /// it back now, or is for it at no time of the week (`Here::is_for`).
    /// Opened here all the same, through a door, it is read here only, and
    /// "Done for now" does not close it for that device (docs/areas.md,
    /// "Opened elsewhere"; review of phase 2, M5). Never with nothing said
    /// of this device.
    pub fn for_another(&self, area: Area) -> bool {
        self.keeps_back(area) || !self.here.is_for(area, self.week)
    }

    /// The areas that the hours bring now and this device does not, since it
    /// is not for them: they wait on the other devices. None with nothing
    /// said of this device.
    pub fn elsewhere(&self) -> Area {
        // « Ménage » without hours of its own is no area of its own: what is for it reads as every
        // area (`Week::effective`), so it is never said to wait as one (review 40 R40-1).
        let kinds = if self.week.household_hours { Area::ALL } else { Area::ALL.but(Area::HOUSEHOLD) };
        kinds.each().filter(|one| self.keeps_back(*one)).fold(Area::default(), Area::with)
    }

    /// Asleep: the night from winding down to waking, or a nap. Nothing
    /// disturbs, as usual (`notify`); tasks, projects and time wait behind a sentence.
    pub fn sleeps(&self) -> bool {
        self.time == Time::Sleep
    }

    /// The pause: everything Sioul shows held (docs/pauses.md).
    pub fn paused(&self) -> bool {
        self.reason == Reason::Paused
    }

    /// Free time: leisure whatever the hour (docs/pauses.md).
    pub fn free(&self) -> bool {
        self.reason == Reason::FreeTime
    }
}

/// The overrides, each until a time (Unix seconds).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Overrides {
    /// The file as it was read: saved, only what changed since is written (`filelock::save_merged`).
    #[serde(skip)]
    pub read: crate::filelock::Read,
    /// Work stays in view until then.
    #[serde(default)]
    pub work_until: Option<i64>,
    /// Quiet until then: done for the day.
    #[serde(default)]
    pub rest_until: Option<i64>,
    /// "Work now" (the test report of 30 November 2026): work at once, over a meal,
    /// Free time, leisure or admin's hours, until then: the end of the time it
    /// was pressed in, at midnight at the latest (`work_now_until`); never over
    /// sleep or a pause. Ended by hand with "Back to the usual hours". An
    /// older Sioul reads it as work too, after meals and Free time (its
    /// `by_hours`); an older one still wrote here the end of the next working day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_now: Option<i64>,
    /// When the day was closed: "back to today's plan" stays offered that day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_from: Option<i64>,
    /// The plan's first step when work comes back, in words, and its task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_step: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_step_task: Option<String>,
    /// The day it is for; it is not shown after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_step_day: Option<Date>,
    /// Free time ("Temps libre"), pressed then; on while later than
    /// `free_ended` (docs/pauses.md). Stamps, never a key taken away: the
    /// sharing merges key by key, and a pause is never half on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_since: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_ended: Option<i64>,
    /// "Nothing at all" for this free time; unsaid, as set up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_nothing: Option<bool>,
    /// The day free time took working time on, and how much, in minutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_day: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_lost: Option<u32>,
    /// Where the end of work moved to on `free_day` (Unix seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extended_until: Option<i64>,
    /// "Keep my usual end": the day nothing moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_end_on: Option<Date>,
    /// The pause ("En pause"), pressed then; on while later than `paused_ended`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_since: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_ended: Option<i64>,
    /// The latest press of do-not-disturb's switch the device knew of as it
    /// pressed the pause (milliseconds, the switch's hybrid clock): the pause
    /// ends a Reachable it knew of, even from a clock behind (review of part
    /// 3 of "What reaches you", L2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause_saw: Option<i64>,
    /// Days held lighter after a pause: the bad-day level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lighter: Vec<Date>,
    /// After a pause, the Porch rests until then, unless opened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub porch_rests_until: Option<i64>,
    /// The times for you changed for one day (`for_you::stamp`), by their
    /// id: one value each, "2026-12-12 20:00-21:30" or "2026-12-12 off",
    /// for that date alone. The sharing merges them key by key; an older
    /// Sioul keeps the table and reads nothing of it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub for_you: std::collections::BTreeMap<String, String>,
}

impl Overrides {
    /// An act undone (closing the day, a pause ended): over these (the file
    /// as it is now, read: its `read` kept, so that saving writes what
    /// differs), each field the act changed (from `previous` to `after`) put
    /// back as it was while it still holds what the act set (one another
    /// device changed since stays), the others as they are now; the lighter
    /// days with what the act added taken out and what it took out put back,
    /// another device's kept (`settings::rebased`).
    pub fn put_back(&self, previous: &Overrides, after: &Overrides) -> Overrides {
        let table = |o: &Overrides| match toml::Value::try_from(o) {
            Ok(toml::Value::Table(table)) => table,
            _ => toml::Table::new(),
        };
        let (was, act, now) = (table(previous), table(after), table(self));
        let mut out = now.clone();
        let keys: std::collections::BTreeSet<&String> = was.keys().chain(act.keys()).collect();
        let no_list = Vec::new();
        for key in keys {
            match (was.get(key), act.get(key)) {
                (before, done) if before == done => {}
                (before @ (Some(toml::Value::Array(_)) | None), done @ (Some(toml::Value::Array(_)) | None)) => {
                    let list = |v: Option<&toml::Value>| v.and_then(toml::Value::as_array).cloned().unwrap_or_default();
                    let back = crate::settings::rebased(&list(done), &list(before), now.get(key).and_then(toml::Value::as_array).unwrap_or(&no_list));
                    if back.is_empty() {
                        out.remove(key);
                    } else {
                        out.insert(key.clone(), toml::Value::Array(back));
                    }
                }
                // Changed again since, by another device: left as it is now.
                (_, done) if now.get(key) != done => {}
                (Some(before), _) => {
                    out.insert(key.clone(), before.clone());
                }
                (None, _) => {
                    out.remove(key);
                }
            }
        }
        let mut back: Overrides = toml::Value::Table(out).try_into().unwrap_or_else(|_| self.clone());
        back.read = self.read.clone();
        back
    }

    /// The first step to show now: on the day it is for, in work time.
    pub fn first_step_on(&self, today: Date) -> Option<(&str, &str)> {
        let step = self.first_step.as_deref().filter(|s| !s.trim().is_empty())?;
        self.first_step_day.is_none_or(|d| d == today).then(|| (step, self.first_step_task.as_deref().unwrap_or("")))
    }

    /// Whether the day was closed today, so today's plan can be taken back.
    pub fn closed_today(&self, now: &Zoned) -> bool {
        self.rest_from.and_then(|t| jiff::Timestamp::from_second(t).ok()).is_some_and(|t| t.to_zoned(now.time_zone().clone()).date() == now.date())
    }
}

impl Overrides {
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("quiet.toml")
    }

    pub fn load(path: &Path) -> Overrides {
        let text = crate::files::read_to_string(path).unwrap_or_default();
        let mut overrides: Overrides = toml::from_str(&text).unwrap_or_default();
        overrides.read = crate::filelock::Read::of(&text);
        overrides
    }

    /// Written under the file's lock, which the sharing takes too: only what
    /// changed since it was read, over what the file holds now. Sioul's own
    /// state: a file that will never parse is moved aside, and `Ok(Some(copy))`
    /// says where (`filelock::save_state_merged`).
    pub fn save(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        crate::filelock::save_state_merged(path, &self.read, self)
    }
}

/// When working hours next open after `now`, past any day off; None without hours.
pub fn next_work(windows: &[AdminWindow], days_off: &DaysOff, now: &Zoned) -> Option<Zoned> {
    let mut from = now.clone();
    for _ in 0..60 {
        let opening = window::next_opening(windows, &from)?;
        match days_off.on(opening.date()) {
            None => return Some(opening),
            // Within time off: from the day after it ends.
            Some(off) => {
                let after = off.until.checked_add(Span::new().days(1)).ok()?;
                from = after.to_zoned(now.time_zone().clone()).ok()?.checked_sub(Span::new().seconds(1)).ok()?;
            }
        }
    }
    None
}

/// When work comes back once you are done for today: the next working hours
/// after today, past any time off; without hours, tomorrow at `morning`.
pub fn after_today(windows: &[AdminWindow], days_off: &DaysOff, now: &Zoned, morning: i8) -> Zoned {
    let Some(tomorrow) = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()) else {
        return now.clone();
    };
    // `morning` comes from the settings: an hour that is none is midnight.
    let at_morning = jiff::civil::Time::new(morning, 0, 0, 0).ok().and_then(|t| tomorrow.date().to_datetime(t).to_zoned(now.time_zone().clone()).ok());
    next_work(windows, days_off, &tomorrow).unwrap_or_else(|| at_morning.unwrap_or(tomorrow))
}

/// When "Work now" ends: once the next working day is over, today's while
/// its working hours are not; past any time off. Without working hours, at
/// midnight. `work` are the working hours only.
pub fn end_of_next_workday(work: &[AdminWindow], days_off: &DaysOff, now: &Zoned) -> Zoned {
    let zone = now.time_zone();
    if days_off.on(now.date()).is_none()
        && let Some((_, closing)) = window::hours_on(work, now.date(), zone).filter(|(_, closing)| closing.timestamp() > now.timestamp())
    {
        return closing;
    }
    if let Some(opening) = next_work(work, days_off, now)
        && let Some((_, closing)) = window::hours_on(work, opening.date(), zone)
    {
        return closing;
    }
    now.date().tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).unwrap_or_else(|| now.clone())
}

/// What each moment is for, from `now` until `horizon`, frame by frame,
/// given ahead (the home screen's card, the agenda's head line), by the
/// week's hours (`hours`): a frame ends where the moment may change: its own
/// end, midnight, the start, the getting ready or the end of a meal, a nap
/// or the night, the opening and closing of `opens` (the Porch's windows for
/// the card), or one of `ends` (what the caller knows more of). At most
/// `most` frames.
#[allow(clippy::too_many_arguments)]
pub fn frames(hours: &[AdminWindow], days_off: &DaysOff, overrides: &Overrides, blocks: &Blocks, opens: &[AdminWindow], now: &Zoned, horizon: &Zoned, ends: &[Zoned], most: usize) -> Vec<(Zoned, Zoned, Mode)> {
    let zone = now.time_zone().clone();
    let instant = |seconds: i64| jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()));
    let kept: Vec<Zoned> = blocks.kept.iter().flat_map(|k| [k.start, k.at, k.end]).filter_map(instant).collect();
    let midnight_after = |at: &Zoned| at.date().tomorrow().ok().and_then(|d| d.to_zoned(at.time_zone().clone()).ok());
    let mut out = Vec::new();
    let mut at = now.clone();
    while at.timestamp() < horizon.timestamp() && out.len() < most {
        let moment = mode(hours, days_off, overrides, blocks, &at);
        let mut stops = vec![horizon.clone()];
        stops.extend(midnight_after(&at));
        stops.extend(moment.until.clone());
        stops.extend(kept.iter().cloned());
        stops.extend(window::current(opens, &at).map(|(_, closing)| closing));
        stops.extend(window::next_opening(opens, &at));
        stops.extend(ends.iter().cloned());
        let end = stops
            .into_iter()
            .filter(|e| e.timestamp() > at.timestamp())
            .min_by_key(Zoned::timestamp)
            .unwrap_or_else(|| at.checked_add(Span::new().minutes(1)).unwrap_or_else(|_| horizon.clone()));
        out.push((at.clone(), end.clone(), moment));
        at = end;
    }
    out
}

/// The status line's sentence during a time for you (`Reason::ForYou`,
/// docs/areas.md): its words if any, else "work waits"; the hour it ends
/// only when something else begins then (work, admin, a meal, the night),
/// none when leisure follows: the end is then only where the protection
/// stops, and no stop for the person (KT3). `after` is the time at its end.
pub fn for_you_line(tr: &crate::i18n::Translator, mode: &Mode, after: Option<&Mode>, now: &Zoned) -> String {
    let leisure_follows = after.is_some_and(|next| next.time == Time::Leisure && !next.paused());
    let until = mode.until.as_ref().filter(|_| !leisure_follows).map(|u| until_text(tr, u, now));
    let name = mode.label.trim();
    let mut args = crate::i18n::args();
    args.set("name", name.to_string());
    let id = match (&until, name.is_empty()) {
        (Some(until), unnamed) => {
            args.set("until", until.clone());
            if unnamed { "mode-for-you-until" } else { "mode-for-you-until-name" }
        }
        (None, true) => "mode-for-you",
        (None, false) => "mode-for-you-name",
    };
    tr.text(id, Some(&args))
}

/// "17:00", "tomorrow at 9:00", "Monday 5 October at 09:00".
pub fn until_text(tr: &crate::i18n::Translator, until: &Zoned, now: &Zoned) -> String {
    let mut args = crate::i18n::args();
    args.set("time", until.strftime("%H:%M").to_string());
    if until.date() == now.date() {
        until.strftime("%H:%M").to_string()
    } else if now.date().tomorrow().is_ok_and(|d| d == until.date()) {
        tr.text("until-tomorrow", Some(&args))
    } else {
        tr.date(until, false)
    }
}

/// What Health keeps free around now (docs/health.md, "Meals, rest and
/// sleep"): the meals, naps and nights of today and tomorrow, each day's
/// changes applied, and which of them are set at all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Blocks {
    /// In order: a meal from getting it ready to its end, a nap with its
    /// minutes after, a night from winding down to waking.
    pub kept: Vec<crate::needs::Kept>,
    /// Some times are meals.
    pub meals: bool,
    /// Some times are sleep: the night or naps.
    pub sleep: bool,
    /// The night is set: without it, nights are leisure, and nothing keeps
    /// notifications away while you sleep.
    pub night: bool,
}

impl Blocks {
    /// From Health's needs and each day's changes (`days`), the meals pushed
    /// past `held` (events with their margins, `plan::event_spans`).
    pub fn of(needs: &crate::needs::Needs, days: &crate::needs::Days, held: &[(i64, i64)], now: &Zoned) -> Blocks {
        Blocks::made(needs, needs.kept_around(now, days, held))
    }

    /// The same with the nights as planned and no chain
    /// (`Needs::kept_around_planned`): what the doses read of sleep, which
    /// nothing said of a night changes (docs/health.md, « Doses during sleep »).
    pub fn planned(needs: &crate::needs::Needs, days: &crate::needs::Days, held: &[(i64, i64)], now: &Zoned) -> Blocks {
        Blocks::made(needs, needs.kept_around_planned(now, days, held))
    }

    fn made(needs: &crate::needs::Needs, kept: Vec<crate::needs::Kept>) -> Blocks {
        let meals = (needs.meals_on && needs.meals.iter().any(|m| m.on)) || kept.iter().any(|k| k.kind == "meal");
        let naps = (needs.naps_on && needs.naps.iter().any(|n| n.on)) || kept.iter().any(|k| k.kind == "nap");
        Blocks { kept, meals, sleep: needs.sleep_on || naps, night: needs.sleep_on }
    }

    /// Read from Health's files, the meals pushed past `events`; the times
    /// for you of the settings with their day's changes, and those of
    /// `events` that count as time for you.
    pub fn read(now: &Zoned, events: &[crate::agenda::Occurrence]) -> Blocks {
        // The settings' `[[for_you]]` alone, as the default profile's file says it.
        Blocks::read_with(now, events, &crate::for_you::read(&crate::config::default_path()))
    }

    /// The same with the times for you of the settings read already (`list`:
    /// an agent's server reads its own configuration, maybe another file).
    pub fn read_with(now: &Zoned, events: &[crate::agenda::Occurrence], list: &[crate::for_you::ForYou]) -> Blocks {
        // Health's `[needs]` alone: no medicine read here (an agent's `now`, docs/mcp.md).
        // The day's chain as the settings say it (`needs::ChainRules::of`).
        let needs = crate::needs::Needs::read(&crate::health::Health::default_path()).with_chain(crate::config::Config::load(&crate::config::default_path()).map_or_else(|_| crate::needs::ChainRules::shipped(), |config| crate::needs::ChainRules::of(&config)));
        let days = crate::needs::Days::load(&crate::needs::Days::default_path());
        // The day's changes in quiet.toml.
        let changes = Overrides::load(&Overrides::default_path()).for_you;
        Blocks::of(&needs, &days, &crate::plan::event_spans(events, 0), now).with_for_you(list, &changes, &crate::for_you::of_events(events), now)
    }

    /// The same blocks with the times for you around `now` (`for_you`):
    /// `list` as the settings say them, each day's `changes` applied, and
    /// `marked`, the events that count as time for you (`for_you::of_events`).
    /// No event moves a time for you: an event laid over one holds, and what
    /// is left of the time for you stays kept.
    pub fn with_for_you(mut self, list: &[crate::for_you::ForYou], changes: &std::collections::BTreeMap<String, String>, marked: &[crate::needs::Kept], now: &Zoned) -> Blocks {
        self.kept.extend(crate::for_you::kept_around(list, changes, now));
        self.kept.extend(marked.iter().cloned());
        self.kept.sort_by_key(|k| k.start);
        self
    }

    /// The time for you going on at `stamp`, if any, and when the time for
    /// you ends there: its end, or the end of another that joins or overlaps
    /// it (a marked event running into a time of the settings), whichever is later.
    pub fn for_you_at(&self, stamp: i64) -> Option<(&crate::needs::Kept, i64)> {
        let block = self.at(stamp, &[crate::for_you::KIND])?;
        let mut end = block.end;
        loop {
            let further = self.kept.iter().filter(|k| k.kind == crate::for_you::KIND && k.start <= end && k.end > end).map(|k| k.end).max();
            match further {
                Some(later) => end = later,
                None => return Some((block, end)),
            }
        }
    }

    /// When the next time for you begins after `stamp`.
    pub fn next_for_you(&self, stamp: i64) -> Option<i64> {
        self.kept.iter().filter(|k| k.kind == crate::for_you::KIND).map(|k| k.start).filter(|start| *start > stamp).min()
    }

    /// The same, today's events read first.
    pub fn read_now(now: &Zoned) -> Blocks {
        Blocks::read_now_with(now, &crate::for_you::read(&crate::config::default_path()))
    }

    /// `read_now` with the times for you of the settings read already.
    pub fn read_now_with(now: &Zoned, list: &[crate::for_you::ForYou]) -> Blocks {
        let midnight = now.date().to_zoned(now.time_zone().clone()).map_or_else(|_| now.timestamp().as_second(), |z| z.timestamp().as_second());
        Blocks::read_with(now, &crate::agenda::occurrences(midnight - 86_400, midnight + 2 * 86_400), list)
    }

    /// The block of one of `kinds` going on at `stamp` (Unix seconds).
    pub fn at(&self, stamp: i64, kinds: &[&str]) -> Option<&crate::needs::Kept> {
        self.kept.iter().find(|k| kinds.contains(&k.kind) && k.start <= stamp && stamp < k.end)
    }

    /// The meal started by hand ("I'm eating now", `Kept::taken`) going on at
    /// `stamp`: it fits inside whatever you said, which comes back after it
    /// (docs/pauses.md, "What you say, and what comes first").
    pub fn eating(&self, stamp: i64) -> Option<&crate::needs::Kept> {
        self.kept.iter().find(|k| k.kind == "meal" && k.taken && k.start <= stamp && stamp < k.end)
    }

    /// The meal, nap or night that begins at `stamp` exactly: the need a time
    /// ending then leads to ("Work until 12:30, then lunch").
    pub fn need_from(&self, stamp: i64) -> Option<&crate::needs::Kept> {
        self.kept.iter().find(|k| matches!(k.kind, "meal" | "nap" | "sleep") && k.start == stamp)
    }

    /// When the next block begins after `stamp`.
    fn next_start(&self, stamp: i64) -> Option<i64> {
        self.kept.iter().map(|k| k.start).filter(|start| *start > stamp).min()
    }
}

/// What the hours alone say, meals and sleep aside.
struct ByHours {
    time: Time,
    reason: Reason,
    until: Option<Zoned>,
    label: String,
}

/// The time by the hours, the overrides and time off: the hours of work and
/// admin, leisure outside them. Meals and sleep come after (`mode`).
fn by_hours(windows: &[AdminWindow], days_off: &DaysOff, overrides: &Overrides, now: &Zoned) -> ByHours {
    let of = |kind: &str| -> Vec<AdminWindow> { windows.iter().filter(|w| w.kind() == kind).cloned().collect() };
    let (work, admin, household) = (of("work"), of("admin"), of("household"));
    let at = |seconds: i64| jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(now.time_zone().clone()));
    let made = |time: Time, reason: Reason, until: Option<Zoned>| ByHours { time, reason, until, label: String::new() };
    let stamp = now.timestamp().as_second();
    if let Some(rest) = overrides.rest_until.filter(|r| *r > stamp) {
        return made(Time::Leisure, Reason::DoneForTheDay, at(rest));
    }
    if let Some(late) = overrides.work_until.filter(|w| *w > stamp) {
        return made(Time::Work, Reason::WorkingLate, at(late));
    }
    if let Some(until) = overrides.work_now.filter(|w| *w > stamp) {
        return made(Time::Work, Reason::WorkNow, at(until));
    }
    if windows.is_empty() && days_off.is_empty() {
        return made(Time::Any, Reason::NoHours, None);
    }
    if let Some(off) = days_off.on(now.date()) {
        return ByHours { time: Time::Leisure, reason: Reason::TimeOff, until: next_work(windows, days_off, now), label: off.label.clone() };
    }
    if windows.is_empty() {
        return made(Time::Any, Reason::NoHours, None);
    }
    // Working, admin and « Ménage » hours open now; several at once bring all they bring, until the
    // first of them closes (the hours of « Ménage » come only beside work's or admin's: `Config::day_hours`).
    let (at_work, at_admin, at_household) = (window::current(&work, now), window::current(&admin, now), window::current(&household, now));
    let closing = [&at_work, &at_admin, &at_household].into_iter().flatten().map(|(_, c)| c.clone()).min_by_key(Zoned::timestamp);
    match Time::of(Area { work: at_work.is_some(), admin: at_admin.is_some(), leisure: false, household: at_household.is_some() }) {
        Time::Admin => made(Time::Admin, Reason::AdminTime, closing),
        Time::Household => made(Time::Household, Reason::HouseholdTime, closing),
        Time::Several(open) if !open.work => made(Time::Several(open), if open.admin { Reason::AdminTime } else { Reason::HouseholdTime }, closing),
        Time::Leisure => {
            // Today's end of work moved by free time (docs/pauses.md): work from
            // the usual end until then; Sioul ends it.
            if let Some(end) = overrides.moved_end(now.date()).filter(|end| *end > stamp)
                && window::hours_on(&work, now.date(), now.time_zone()).is_some_and(|(_, closing)| closing.timestamp().as_second() <= stamp)
            {
                return made(Time::Work, Reason::Extended, at(end));
            }
            let reason = if window::open_day(&work, now.date()) { Reason::Evening } else { Reason::DayOff };
            // Until the next hours of either kind.
            made(Time::Leisure, reason, next_work(windows, days_off, now))
        }
        // Work, or work and admin at once.
        open => made(open, Reason::Working, closing),
    }
}

/// The earlier of two times.
fn earliest(a: Option<Zoned>, b: Option<Zoned>) -> Option<Zoned> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.timestamp() < a.timestamp() { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// What now is for, and until when (docs/areas.md; the rule of precedence is
/// docs/pauses.md, "What you say, and what comes first"): « C'est trop » (the
/// pause) and sleep first (the night from winding down to waking, a nap),
/// then a meal started by hand ("I'm eating now"), which fits inside what you
/// said, then what you said ("Work now", Free time: each statement clears
/// what it replaces, `statements`, so that this order only settles two said
/// at once on two devices), then meals, then a time for
/// you (`for_you`: leisure, work coming back after it), then the hours:
/// "Done for today" is leisure, "A little longer" and "Work now" are work,
/// time off is leisure, then working and admin hours; every other time is
/// leisure. No working or admin hours at all: everything comes (`Time::Any`),
/// meals and sleep aside. `windows` are the week's hours of work and admin
/// (`Config::week_hours`): an older Sioul's free time is left aside.
pub fn mode(windows: &[AdminWindow], days_off: &DaysOff, overrides: &Overrides, blocks: &Blocks, now: &Zoned) -> Mode {
    let windows: Vec<AdminWindow> = windows.iter().filter(|w| w.kind() != "leisure").cloned().collect();
    let week = Week { work_hours: windows.iter().any(|w| w.kind() == "work"), admin_hours: windows.iter().any(|w| w.kind() == "admin"), meals: blocks.meals, sleep: blocks.sleep, household_hours: windows.iter().any(|w| w.kind() == "household") };
    let at = |seconds: i64| jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(now.time_zone().clone()));
    let stamp = now.timestamp().as_second();
    let hours = by_hours(&windows, days_off, overrides, now);
    // The pause holds everything Sioul shows, whatever the time (docs/pauses.md).
    if overrides.paused_from().is_some() {
        return Mode { quiet: true, time: Time::Sleep, week, reason: Reason::Paused, until: None, back: hours.until.clone(), label: String::new(), here: Here::default() };
    }
    // Work comes back when the block ends if these are work's hours; else as the hours say.
    let back_after = |end: i64| if hours.time.works() { at(end) } else { hours.until.clone() };
    // Health's times hold whatever the hours and the overrides say: "Work now" may span a night.
    if let Some(block) = blocks.at(stamp, &["sleep", "nap"]) {
        let reason = if block.kind == "nap" {
            Reason::Nap
        } else if stamp < block.at {
            Reason::WindingDown
        } else {
            Reason::Sleep
        };
        return Mode { quiet: true, time: Time::Sleep, week, reason, until: at(block.end), back: back_after(block.end), label: String::new(), here: Here::default() };
    }
    // A meal started by hand ("I'm eating now"): the meal, over "Work now" and Free time,
    // pressed after them; sleep comes first.
    if let Some(block) = blocks.eating(stamp) {
        return Mode { quiet: true, time: Time::Meals, week, reason: Reason::Meal, until: at(block.end), back: back_after(block.end), label: String::new(), here: Here::default() };
    }
    // "Work now": work at once, over Free time, a meal, leisure or admin, until its end; sleep comes first.
    if let Some(until) = overrides.work_now.filter(|w| *w > stamp) {
        return Mode { quiet: false, time: Time::Work, week, reason: Reason::WorkNow, until: at(until), back: None, label: String::new(), here: Here::default() };
    }
    // Free time: leisure whatever the hour, sleep first; the night's start ends it (docs/pauses.md).
    if let Some(since) = overrides.free_from().filter(|since| *since <= stamp) {
        let end = crate::pause::free_until(since, blocks, now.time_zone());
        if stamp < end {
            return Mode { quiet: true, time: Time::Leisure, week, reason: Reason::FreeTime, until: at(end), back: None, label: String::new(), here: Here::default() };
        }
    }
    if let Some(block) = blocks.at(stamp, &["meal"]) {
        return Mode { quiet: true, time: Time::Meals, week, reason: Reason::Meal, until: at(block.end), back: back_after(block.end), label: String::new(), here: Here::default() };
    }
    // A time for you (docs/areas.md, "Time for you"): leisure Sioul defends, above
    // the hours' own overrides ("Work an hour more" holds its rank below it, as
    // below a meal), work coming back after it; its words, if any, as its label.
    if let Some((block, end)) = blocks.for_you_at(stamp) {
        return Mode { quiet: true, time: Time::Leisure, week, reason: Reason::ForYou, until: at(end), back: back_after(end), label: block.name.clone(), here: Here::default() };
    }
    // The hours' own end, or the next meal or night when it comes first; an
    // override and time off say their own time; working late stops where a
    // time for you begins, which then shows.
    let cut = matches!(hours.reason, Reason::Working | Reason::AdminTime | Reason::HouseholdTime | Reason::Evening | Reason::DayOff | Reason::NoHours | Reason::Extended);
    let until = if cut {
        earliest(hours.until.clone(), blocks.next_start(stamp).and_then(at))
    } else if hours.reason == Reason::WorkingLate {
        earliest(hours.until.clone(), blocks.next_for_you(stamp).and_then(at))
    } else {
        hours.until.clone()
    };
    Mode { quiet: !(hours.time.works() || hours.time == Time::Any), time: hours.time, week, reason: hours.reason, until, back: hours.until, label: hours.label, here: Here::default() }
}

/// When "Work now" pressed in `mode` ends (Unix seconds): with the time it was
/// pressed in, a meal's end, Free time's, the evening's or admin's hours' (a
/// meal or the night that comes first ends it, `mode.until`), at midnight at
/// the latest. None when it is not offered: work's hours already (or no hours
/// at all), "Work now" already, sleep, a pause.
pub fn work_now_until(mode: &Mode, now: &Zoned) -> Option<i64> {
    if !mode.quiet || mode.sleeps() || mode.reason == Reason::Paused || mode.reason == Reason::WorkNow {
        return None;
    }
    let stamp = now.timestamp().as_second();
    let midnight = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()).map_or(stamp + 86_400, |z| z.timestamp().as_second());
    let end = mode.until.as_ref().map_or(midnight, |u| u.timestamp().as_second().min(midnight));
    (end > stamp).then_some(end)
}

/// What the task pages need of the moment: whether work rests, whether
/// offices are open, the days without room for tasks.
pub struct Situation {
    pub mode: Mode,
    pub offices: crate::taskview::Offices,
    /// Time off, and today when you are done for the day.
    pub closed: std::collections::BTreeSet<Date>,
    /// The weekdays offices open, Monday first.
    pub office_days: [bool; 7],
    /// What quiet time keeps of the tasks.
    pub quiet_tasks: QuietTasks,
}

/// What the task pages keep now (docs/areas.md): what the time is for, by
/// each task's area (its own, else its categories and projects). A call to an
/// office fits work and admin hours, never leisure: offices keep business
/// hours. In leisure (holidays, a day closed, evenings) and during a meal:
/// only what is yours to enjoy, and what is yours either way (health).
/// During sleep: no task at all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuietTasks {
    pub time: Time,
    pub week: Week,
    pub areas: TaskAreas,
    /// In free time with movement off (energy-limiting illness): movement and
    /// exercise are not offered (docs/pauses.md, GP8).
    pub no_movement: bool,
    /// This device among the others (`Mode::here`): a task stays in view on
    /// the devices that are for it.
    pub here: Here,
}

impl QuietTasks {
    /// Whether a task stays in view now.
    pub fn keeps(&self, task: &crate::tasks::Task) -> bool {
        self.keeps_area(self.areas.of(task), task)
    }

    /// Why it does not, if it does not (`possible`): this device is not for
    /// it, now or ever, or the hours are not; None when it stays in view.
    pub fn held(&self, task: &crate::tasks::Task) -> Option<crate::possible::Held> {
        let area = self.areas.of(task);
        if self.keeps_area(area, task) {
            return None;
        }
        let by_device = self.here.narrows() && (!self.here.is_for(area, self.week) || QuietTasks { time: self.time, week: self.week, no_movement: self.no_movement, ..QuietTasks::default() }.keeps_area(area, task));
        Some(if by_device { crate::possible::Held::Elsewhere } else { crate::possible::Held::Hours })
    }

    /// Whether a task of `area` stays in view in another moment of the same
    /// device (`frames`): movement is held back in free time alone.
    pub fn at(&self, mode: &Mode, area: Area, task: &crate::tasks::Task) -> bool {
        QuietTasks { time: mode.time, week: mode.week, no_movement: self.no_movement && mode.free(), here: self.here, ..QuietTasks::default() }.keeps_area(area, task)
    }

    /// `keeps`, the task's area read already.
    fn keeps_area(&self, area: Area, task: &crate::tasks::Task) -> bool {
        if self.time == Time::Sleep || (self.no_movement && crate::pause::is_movement(task)) {
            return false;
        }
        if task.office_hours && area.admin && !area.work {
            return self.time.offices() && self.office_here();
        }
        // A call to an office that says nothing counts as every area (B67, 4 December 2026):
        // wherever the hour's cell holds anything, or where an office call would come, but an
        // office still keeps its hours.
        if task.office_hours && area == crate::areas::Area::ALL {
            return self.time.offices() && (self.here.brings(area, self.time, self.week) || self.office_here());
        }
        self.here.brings(area, self.time, self.week)
    }

    /// A call to an office keeps office hours, work's or admin's, whatever
    /// admin's own hours, which no cell says: on a device that narrows, it
    /// stays in view where the cell for now holds admin, or, the cell left
    /// as the device's areas say, where the device is for admin (or no
    /// device is). With nothing said of the device, always.
    fn office_here(&self) -> bool {
        let here = &self.here;
        // What the device is for read as everywhere else: « Ménage » alone while it has no hours of
        // its own is every area (`Line::is_for_in`, review 41 R41-6).
        !here.narrows() || here.cell(self.time, self.week).admin || (here.line.changed(self.time).is_none() && (here.line.is_for_in(self.week).admin || here.unheld.admin))
    }
}

/// When a task the hours hide now comes back into view: the start of the
/// first of `frames` (`frames`, from now on) whose time keeps it; none
/// within them (decided 3 November 2026: the line a task made in quiet time says).
pub fn back_for(quiet: &QuietTasks, task: &crate::tasks::Task, frames: &[(Zoned, Zoned, Mode)]) -> Option<Zoned> {
    let area = quiet.areas.of(task);
    frames.iter().find(|(_, _, mode)| quiet.at(mode, area, task)).map(|(start, _, _)| start.clone())
}

impl Situation {
    /// The moment `now`: its mode, whether offices are open, the days off;
    /// `cards`, the offices' cards with hours (`opening::Cards::of` the
    /// contacts), which the tasks that involve them follow.
    pub fn now(config: &crate::config::Config, overrides: &Overrides, blocks: &Blocks, now: &Zoned, tr: &crate::i18n::Translator, projects: &[crate::projects::Project], cards: &crate::opening::Cards) -> Situation {
        let days_off = DaysOff::of(config);
        let mode = mode(&config.day_hours(), &days_off, overrides, blocks, now);
        let office = config.office_hours();
        // Offices are closed on the public holidays Sioul knows, from yesterday (a night's window) to the plan's year.
        let holidays = crate::opening::public_holidays(config, now.time_zone(), now.date().yesterday().unwrap_or(now.date()), now.date().checked_add(Span::new().days(400)).unwrap_or(now.date()));
        let open = crate::opening::open_until(&office, true, &holidays, now).is_some();
        let next = if open { String::new() } else { crate::opening::next_opening(&office, true, &holidays, now).map(|z| tr.when(&z)).unwrap_or_default() };
        let mut office_days = [false; 7];
        for w in &office {
            if let Some(day) = w.weekday() {
                office_days[day.to_monday_zero_offset() as usize] = true;
            }
        }
        // Time off within the coming year, and today once done for it.
        let today = now.date();
        let horizon = today.checked_add(Span::new().days(400)).unwrap_or(today);
        let mut closed = days_off.days(today, horizon);
        if mode.reason == Reason::DoneForTheDay {
            closed.insert(today);
        }
        let no_movement = mode.free() && !config.free_time.movement(&config.planning);
        let quiet_tasks = QuietTasks { time: mode.time, week: mode.week, areas: TaskAreas::of_config(config, projects), no_movement, here: mode.here };
        Situation { mode, offices: crate::taskview::Offices { open, next, now: Some(now.clone()), cards: cards.clone(), usual: office, holidays, sky: crate::conditions::Sky::default(), here: crate::whereabouts::Here::default() }, closed, office_days, quiet_tasks }
    }

    /// The same moment on this device, by what the person said each device
    /// is for (`Mode::on`): the task pages keep what comes forward on it.
    /// Without it, the person's own week (the plan, agents).
    pub fn on(mut self, lines: &Lines) -> Situation {
        self.mode = self.mode.on(lines);
        self.quiet_tasks.here = self.mode.here;
        self
    }

    /// The task filter, by what the time is for; none when no hours are set,
    /// but on a device the person said something of, which then keeps what
    /// it is for.
    pub fn quiet_tasks(&self) -> Option<QuietTasks> {
        (self.mode.time != Time::Any || self.mode.here.narrows()).then(|| self.quiet_tasks.clone())
    }
}

/// Whether a task is yours, outside work: one of its categories is among
/// `personal` (case and accents aside), or one of its cases is marked as yours.
pub fn personal_task(task: &crate::tasks::Task, personal: &[String], personal_projects: &[String]) -> bool {
    let fold = |s: &str| crate::text::fold(s.trim()).into_iter().collect::<String>();
    let wanted: Vec<String> = personal.iter().map(|p| fold(p)).collect();
    task.categories.iter().any(|c| wanted.contains(&fold(c))) || task.projects.iter().any(|c| personal_projects.contains(c))
}

#[cfg(test)]
mod tests {

    /// An undo puts back only what the act changed: a field another device
    /// changed meanwhile stays; a lighter day the act added goes, another
    /// device's stays (fourth review).
    #[test]
    fn an_undo_puts_back_only_what_the_act_changed() {
        let day = |d: &str| d.parse::<Date>().unwrap();
        let previous = Overrides { work_until: Some(5), lighter: vec![day("2026-10-12")], ..Overrides::default() };
        let after = Overrides { rest_until: Some(100), lighter: vec![day("2026-10-12"), day("2026-10-13")], ..Overrides::default() };
        let now = Overrides { rest_until: Some(100), paused_since: Some(7), lighter: vec![day("2026-10-12"), day("2026-10-13"), day("2026-10-14")], ..Overrides::default() };
        let back = now.put_back(&previous, &after);
        assert_eq!((back.work_until, back.rest_until, back.paused_since), (Some(5), None, Some(7)));
        assert_eq!(back.lighter, [day("2026-10-12"), day("2026-10-14")]);
        // A field the act set, changed again since by another device: left as it is now.
        let now = Overrides { rest_until: Some(200), ..now };
        assert_eq!(now.put_back(&previous, &after).rest_until, Some(200));
    }
    use super::*;
    use crate::areas::{Line, in_view};
    use crate::needs::{Days, Needs};

    fn at(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    fn week() -> Vec<AdminWindow> {
        ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect()
    }

    fn none() -> Blocks {
        Blocks::default()
    }

    /// Three meals, a nap and a night, as Health first sets them: breakfast
    /// 07:50–08:20, lunch 12:10–13:00, a nap 14:00–14:35, dinner 19:00–20:00,
    /// the night from 22:00 (bed at 23:00) to 07:00.
    fn health() -> Needs {
        Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() }
    }

    #[test]
    fn work_rests_outside_its_hours() {
        let none = Overrides::default();
        // 2 October 2026 is a Friday.
        let friday_noon = at("2026-10-02T12:00[Europe/Paris]");
        let m = mode(&week(), &crate::vacations::DaysOff::default(), &none, &self::none(), &friday_noon);
        assert_eq!((m.quiet, m.reason.clone(), m.time), (false, Reason::Working, Time::Work));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-02T17:00:00");
        let friday_evening = at("2026-10-02T19:00[Europe/Paris]");
        let m = mode(&week(), &crate::vacations::DaysOff::default(), &none, &self::none(), &friday_evening);
        assert_eq!((m.quiet, m.reason.clone(), m.time), (true, Reason::Evening, Time::Leisure), "the evening is leisure");
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-05T09:00:00", "until Monday morning");
        let saturday = at("2026-10-03T11:00[Europe/Paris]");
        assert_eq!(mode(&week(), &crate::vacations::DaysOff::default(), &none, &self::none(), &saturday).reason, Reason::DayOff);
        // Holidays the next week: leisure until the Monday after.
        let off = vec![crate::config::TimeOff { id: String::new(), from: "2026-10-05".parse().unwrap(), until: "2026-10-09".parse().unwrap(), label: "Holidays".into(), kind: String::new() }];
        let m = mode(&week(), &crate::vacations::DaysOff::typed(&off), &none, &self::none(), &saturday);
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-12T09:00:00");
        let m = mode(&week(), &crate::vacations::DaysOff::typed(&off), &none, &self::none(), &at("2026-10-06T10:00[Europe/Paris]"));
        assert_eq!((m.quiet, m.reason, m.label.as_str(), m.time), (true, Reason::TimeOff, "Holidays", Time::Leisure));
        // Done for the day at noon: leisure; working late in the evening: work.
        let rest = Overrides { rest_until: Some(at("2026-10-05T09:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let m = mode(&week(), &crate::vacations::DaysOff::default(), &rest, &self::none(), &friday_noon);
        assert_eq!((m.reason, m.time), (Reason::DoneForTheDay, Time::Leisure));
        let late = Overrides { work_until: Some(at("2026-10-02T20:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let m = mode(&week(), &crate::vacations::DaysOff::default(), &late, &self::none(), &friday_evening);
        assert_eq!((m.quiet, m.reason, m.time), (false, Reason::WorkingLate, Time::Work));
        assert_eq!(mode(&[], &crate::vacations::DaysOff::default(), &none, &self::none(), &saturday).reason, Reason::NoHours);
        // Stopping on Friday at noon: work comes back on Monday; without hours, tomorrow morning.
        assert_eq!(after_today(&week(), &crate::vacations::DaysOff::default(), &friday_noon, 7).datetime().to_string(), "2026-10-05T09:00:00");
        assert_eq!(after_today(&[], &crate::vacations::DaysOff::default(), &friday_noon, 7).datetime().to_string(), "2026-10-03T07:00:00");
        assert_eq!(after_today(&[], &crate::vacations::DaysOff::default(), &friday_noon, 30).datetime().to_string(), "2026-10-03T00:00:00", "a morning hour that is none");
        let tr = crate::i18n::Translator::new("en");
        assert_eq!(until_text(&tr, &at("2026-10-02T17:00[Europe/Paris]"), &friday_noon), "17:00");
        assert_eq!(until_text(&tr, &at("2026-10-03T09:00[Europe/Paris]"), &friday_noon), "tomorrow at 09:00");
        assert_eq!(until_text(&tr, &at("2026-10-05T09:00[Europe/Paris]"), &friday_noon), "Monday 5 October at 09:00");
    }

    #[test]
    fn work_now_until_the_next_working_day_is_over() {
        // Friday 2 October 2026 at 19:00, Saturday at 11:00, Friday at noon.
        let (friday_evening, saturday, friday_noon) = (at("2026-10-02T19:00[Europe/Paris]"), at("2026-10-03T11:00[Europe/Paris]"), at("2026-10-02T12:00[Europe/Paris]"));
        assert_eq!(end_of_next_workday(&week(), &crate::vacations::DaysOff::default(), &saturday).datetime().to_string(), "2026-10-05T17:00:00", "Monday's end");
        assert_eq!(end_of_next_workday(&week(), &crate::vacations::DaysOff::default(), &friday_evening).datetime().to_string(), "2026-10-05T17:00:00");
        assert_eq!(end_of_next_workday(&week(), &crate::vacations::DaysOff::default(), &friday_noon).datetime().to_string(), "2026-10-02T17:00:00", "today's, not over yet");
        // Two spans a day: the day is over at the last one's end.
        let mut split = week();
        split.push(AdminWindow { day: "monday".into(), start: "19:00".into(), end: Some("20:00".into()), minutes: 0, kind: None, place: None });
        assert_eq!(end_of_next_workday(&split, &crate::vacations::DaysOff::default(), &saturday).datetime().to_string(), "2026-10-05T20:00:00");
        // Holidays the next week: the Monday after; no working hours: midnight.
        let off = vec![crate::config::TimeOff { id: String::new(), from: "2026-10-05".parse().unwrap(), until: "2026-10-09".parse().unwrap(), label: "Holidays".into(), kind: String::new() }];
        assert_eq!(end_of_next_workday(&week(), &crate::vacations::DaysOff::typed(&off), &saturday).datetime().to_string(), "2026-10-12T17:00:00");
        assert_eq!(end_of_next_workday(&[], &crate::vacations::DaysOff::default(), &saturday).datetime().to_string(), "2026-10-04T00:00:00");
        // Ticked on Saturday: work shown, as work, until then.
        let now = Overrides { work_now: Some(end_of_next_workday(&week(), &crate::vacations::DaysOff::default(), &saturday).timestamp().as_second()), ..Overrides::default() };
        let m = mode(&week(), &crate::vacations::DaysOff::default(), &now, &none(), &saturday);
        assert_eq!((m.time, m.reason, m.quiet), (Time::Work, Reason::WorkNow, false));
        assert_eq!(mode(&week(), &crate::vacations::DaysOff::default(), &now, &none(), &at("2026-10-05T17:30[Europe/Paris]")).reason, Reason::Evening, "over with Monday");
    }

    #[test]
    fn work_and_admin_at_once() {
        let none = Overrides::default();
        let mut hours = week();
        hours.push(AdminWindow { day: "friday".into(), start: "16:00".into(), end: Some("18:00".into()), minutes: 0, kind: Some("admin".into()), place: None });
        // Friday 2 October at 16:30: both are open; until 17:00, when work's close.
        let m = mode(&hours, &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T16:30[Europe/Paris]"));
        assert_eq!((m.time, m.quiet), (Time::Several(Area::MIXED), false));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-02T17:00:00");
        assert!(in_view(Area::ADMIN, m.time, m.week) && in_view(Area::WORK, m.time, m.week) && !in_view(Area::LEISURE, m.time, m.week));
        // At 17:30, admin alone.
        let m = mode(&hours, &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T17:30[Europe/Paris]"));
        assert_eq!((m.time, m.reason, m.quiet), (Time::Admin, Reason::AdminTime, true));
    }

    /// A time for you (docs/areas.md, "Time for you"): leisure with a reason
    /// of its own while it lasts, its words as its label; at work, work until
    /// it begins; "Work an hour more" holds its rank below it, stops where it
    /// begins and comes back after it; "Work now" and a meal go over it; the
    /// matrix's layer of Time for you is on; an event that counts as time for
    /// you is kept the same way while it lasts.
    #[test]
    fn a_time_for_you_is_kept_from_work() {
        use crate::for_you::ForYou;
        let list = vec![ForYou { id: "m".into(), name: "Music".into(), from: "16:00".into(), to: "17:30".into(), ..ForYou::default() }];
        let blocks = |now: &Zoned| Blocks::default().with_for_you(&list, &std::collections::BTreeMap::new(), &[], now);
        let off = crate::vacations::DaysOff::default();
        let none = Overrides::default();
        let stamp = |text: &str| at(text).timestamp().as_second();
        // Friday 2 October 2026, work 09:00–17:00.
        let during = at("2026-10-02T16:30[Europe/Paris]");
        let m = mode(&week(), &off, &none, &blocks(&during), &during);
        assert_eq!((m.time, m.reason.clone(), m.quiet, m.label.as_str()), (Time::Leisure, Reason::ForYou, true, "Music"));
        assert_eq!(m.until.as_ref().unwrap().datetime().to_string(), "2026-10-02T17:30:00");
        let now = crate::attention::Now::of(&m);
        assert!(now.slot && now.is(crate::attention::Column::Leisure), "what reaches you is what reaches you in Time for you");
        let before = at("2026-10-02T15:00[Europe/Paris]");
        let m = mode(&week(), &off, &none, &blocks(&before), &before);
        assert_eq!((m.reason.clone(), m.until.unwrap().datetime().to_string()), (Reason::Working, "2026-10-02T16:00:00".to_string()), "work until it begins");
        // "Work an hour more" until 18:30, pressed at 15:30: work until 16:00, then the time for you, then work again.
        let late = Overrides { work_until: Some(stamp("2026-10-02T18:30[Europe/Paris]")), ..Overrides::default() };
        let pressed = at("2026-10-02T15:30[Europe/Paris]");
        let m = mode(&week(), &off, &late, &blocks(&pressed), &pressed);
        assert_eq!((m.reason.clone(), m.until.unwrap().datetime().to_string()), (Reason::WorkingLate, "2026-10-02T16:00:00".to_string()), "it stops where the time for you begins");
        assert_eq!(mode(&week(), &off, &late, &blocks(&during), &during).reason, Reason::ForYou);
        let after = at("2026-10-02T17:45[Europe/Paris]");
        assert_eq!(mode(&week(), &off, &late, &blocks(&after), &after).reason, Reason::WorkingLate, "work comes back after it");
        // "Work now" is the one press that goes over it, until it ends.
        let over = Overrides { work_now: Some(stamp("2026-10-02T17:30[Europe/Paris]")), ..Overrides::default() };
        assert_eq!(mode(&week(), &off, &over, &blocks(&during), &during).reason, Reason::WorkNow);
        let m = mode(&week(), &off, &none, &blocks(&during), &during);
        assert_eq!(work_now_until(&m, &during), Some(stamp("2026-10-02T17:30[Europe/Paris]")), "offered until it ends");
        // A meal comes first: Health's needs keep their rank.
        let mut with_meal = blocks(&during);
        with_meal.kept.push(crate::needs::Kept { key: "meal:2".into(), kind: "meal", start: stamp("2026-10-02T16:20[Europe/Paris]"), at: stamp("2026-10-02T16:20[Europe/Paris]"), end: stamp("2026-10-02T16:50[Europe/Paris]"), ..Default::default() });
        assert_eq!(mode(&week(), &off, &none, &with_meal, &during).reason, Reason::Meal);
        // Not on a day it is not ticked: Saturdays off.
        let weekdays = vec![ForYou { days: [true, true, true, true, true, false, false], ..list[0].clone() }];
        let saturday = at("2026-10-03T16:30[Europe/Paris]");
        let on_saturday = Blocks::default().with_for_you(&weekdays, &std::collections::BTreeMap::new(), &[], &saturday);
        assert_eq!(mode(&week(), &off, &none, &on_saturday, &saturday).reason, Reason::DayOff);
        // An event that counts as time for you: kept while it lasts, its own title its label, an appointment all the same.
        let meditation = crate::agenda::Occurrence { uid: "med".into(), summary: "Guided meditation".into(), start: stamp("2026-10-02T11:00[Europe/Paris]"), end: stamp("2026-10-02T11:45[Europe/Paris]"), for_you: true, ..Default::default() };
        let morning = at("2026-10-02T11:15[Europe/Paris]");
        let marked = Blocks::default().with_for_you(&[], &std::collections::BTreeMap::new(), &crate::for_you::of_events(std::slice::from_ref(&meditation)), &morning);
        let m = mode(&week(), &off, &none, &marked, &morning);
        assert_eq!((m.reason.clone(), m.label.as_str(), m.until.unwrap().datetime().to_string()), (Reason::ForYou, "Guided meditation", "2026-10-02T11:45:00".to_string()));
        assert_eq!(mode(&week(), &off, &none, &marked, &at("2026-10-02T11:50[Europe/Paris]")).reason, Reason::Working, "work again after it");
        // The status line: its end said only when something else begins then.
        let tr = crate::i18n::Translator::new("en");
        let line = |m: &Mode, at_end: &Zoned, now: &Zoned| for_you_line(&tr, m, Some(&mode(&week(), &off, &none, &blocks(at_end), at_end)), now);
        let m = mode(&week(), &off, &none, &blocks(&during), &during);
        assert_eq!(line(&m, &at("2026-10-02T17:30[Europe/Paris]"), &during), "Time for you: Music.", "leisure follows: no hour");
        let noon_list = vec![ForYou { id: "n".into(), from: "12:00".into(), to: "13:00".into(), ..ForYou::default() }];
        let noon = at("2026-10-02T12:15[Europe/Paris]");
        let m = mode(&week(), &off, &none, &Blocks::default().with_for_you(&noon_list, &std::collections::BTreeMap::new(), &[], &noon), &noon);
        let back = at("2026-10-02T13:00[Europe/Paris]");
        assert_eq!(for_you_line(&tr, &m, Some(&mode(&week(), &off, &none, &Blocks::default(), &back)), &noon), "Time for you until 13:00: work waits.", "work follows: its hour");
    }

    /// The day's changes to the times for you travel in `quiet.toml` as one
    /// value each, by id, and an older file without them reads as before.
    #[test]
    fn the_day_s_changes_are_kept_in_the_overrides() {
        let changes = Overrides { for_you: std::collections::BTreeMap::from([("m".to_string(), "2026-10-02 off".to_string())]), ..Overrides::default() };
        let text = toml::to_string(&changes).unwrap();
        assert!(text.contains("[for_you]") && text.contains("m = \"2026-10-02 off\""), "{text}");
        assert_eq!(toml::from_str::<Overrides>(&text).unwrap().for_you, changes.for_you);
        assert!(toml::from_str::<Overrides>("work_until = 5\n").unwrap().for_you.is_empty(), "an older file");
        assert!(!toml::to_string(&Overrides::default()).unwrap().contains("for_you"), "none written while none");
    }

    /// « Ménage »'s hours (M2, journeys-chores B3): a time of their own beside
    /// work's, bringing what is for the home and leisure, work and admin
    /// waiting; overlapping work's, both; outside them chores wait; with no
    /// such hours, chores come at any hour, as before; with no hours of work
    /// or admin at all, nothing changes either (`Config::day_hours`).
    #[test]
    fn the_hours_of_household_chores_are_a_time_of_their_own() {
        let config: crate::config::Config = toml::from_str(
            "[[window]]\nday = \"friday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n[[household_window]]\nday = \"friday\"\nstart = \"16:00\"\nend = \"19:30\"\n",
        )
        .unwrap();
        assert!(config.household_hours() && config.week_hours().len() == 1, "never among the week's working hours");
        let (none, off) = (Overrides::default(), crate::vacations::DaysOff::default());
        let at_ = |when: &str| mode(&config.day_hours(), &off, &none, &self::none(), &at(when));
        let evening = at_("2026-10-02T18:00[Europe/Paris]");
        assert_eq!((evening.time, evening.reason.clone(), evening.week.household_hours), (Time::Household, Reason::HouseholdTime, true));
        assert_eq!(evening.until.as_ref().map(|u| u.time().to_string()), Some("19:30:00".to_string()));
        assert!(evening.brings(Area::HOUSEHOLD) && evening.brings(Area::LEISURE) && !evening.brings(Area::WORK) && !evening.brings(Area::ADMIN));
        let both = at_("2026-10-02T16:30[Europe/Paris]");
        assert_eq!((both.time, both.reason.clone()), (Time::Several(Area::WORK.with(Area::HOUSEHOLD)), Reason::Working));
        assert!(both.brings(Area::HOUSEHOLD) && both.brings(Area::WORK));
        let morning = at_("2026-10-02T10:00[Europe/Paris]");
        assert!(morning.brings(Area::WORK) && !morning.brings(Area::HOUSEHOLD), "chores wait outside their hours");
        let late = at_("2026-10-02T21:00[Europe/Paris]");
        assert!(late.time == Time::Leisure && !late.brings(Area::HOUSEHOLD));
        assert_eq!(Time::parse("ménage"), Some(Time::Household));
        assert_eq!((Time::Household.id(), Time::Several(Area::WORK.with(Area::HOUSEHOLD)).id(), Time::Several(Area::MIXED).id()), ("household", "work+household", "work+admin"));
        // No such hours: no time brings « Ménage » itself, but what is for it reads as every area
        // (`Week::effective`), which comes at any hour (the owner's decision of 24 December 2026).
        let before: crate::config::Config = toml::from_str("[[window]]\nday = \"friday\"\nstart = \"09:00\"\nend = \"17:00\"\n").unwrap();
        let work = mode(&before.day_hours(), &off, &none, &self::none(), &at("2026-10-02T10:00[Europe/Paris]"));
        assert!(work.brings(Area::HOUSEHOLD) && work.brings(Area::ALL) && !work.week.household_hours);
        assert!(!crate::areas::brought(Time::Work, work.week).household, "no time brings it itself");
        // Chores' hours alone, no hours of work or admin: every time open to everything, as before.
        let alone: crate::config::Config = toml::from_str("[[household_window]]\nday = \"friday\"\nstart = \"16:00\"\nend = \"19:30\"\n").unwrap();
        assert!(!alone.household_hours() && alone.day_hours().is_empty());
        assert_eq!(mode(&alone.day_hours(), &off, &none, &self::none(), &at("2026-10-02T18:00[Europe/Paris]")).time, Time::Any);
    }

    #[test]
    fn old_leisure_windows_read_and_left_aside() {
        // An older Sioul's free time on Saturdays: read without a word, kept in the file, never a time.
        let config: crate::config::Config = toml::from_str(
            "[[window]]\nday = \"friday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n[[window]]\nday = \"saturday\"\nstart = \"10:00\"\nend = \"18:00\"\nkind = \"leisure\"\n\n[[window]]\nday = \"friday\"\nstart = \"18:00\"\nend = \"19:00\"\nkind = \"admin\"\n",
        )
        .unwrap();
        assert_eq!(config.windows.len(), 3, "kept");
        assert_eq!(config.week_hours().iter().map(|w| w.kind()).collect::<Vec<_>>(), ["work", "admin"]);
        let none = Overrides::default();
        let saturday = at("2026-10-03T11:00[Europe/Paris]");
        let m = mode(&config.day_hours(), &crate::vacations::DaysOff::default(), &none, &self::none(), &saturday);
        assert_eq!((m.time, m.reason), (Time::Leisure, Reason::DayOff));
        // Given all the same, they change nothing.
        let m = mode(&config.windows, &crate::vacations::DaysOff::default(), &none, &self::none(), &saturday);
        assert_eq!((m.time, m.reason, m.week.work_hours, m.week.admin_hours), (Time::Leisure, Reason::DayOff, true, true));
        // Friday at 20:00, after admin's hour: leisure until Monday... none on Monday here: the next Friday.
        let m = mode(&config.windows, &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T20:00[Europe/Paris]"));
        assert_eq!((m.time, m.reason.clone()), (Time::Leisure, Reason::Evening));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-09T09:00:00", "never Saturday's old free time");
    }

    /// What now is for says a meal or a nap by its kind and its end, never by
    /// its name: all an agent's `now` gives of health (docs/mcp.md).
    #[test]
    fn a_meal_now_is_said_by_its_kind_never_its_name() {
        let mut needs = health();
        needs.meals[1].name = "Marrowbake".into();
        needs.naps[0].name = "Dozewell".into();
        let tr = crate::i18n::Translator::new("en");
        for (time, id, end) in [("12:30", "mode-meal", "13:00"), ("14:10", "mode-nap", "14:35")] {
            let now = at(&format!("2026-10-02T{time}[Europe/Paris]"));
            let m = mode(&week(), &crate::vacations::DaysOff::default(), &Overrides::default(), &Blocks::of(&needs, &Days::default(), &[], &now), &now);
            assert!(matches!(m.reason, Reason::Meal | Reason::Nap) && m.label.is_empty(), "{m:?}");
            let mut args = crate::i18n::args();
            args.set("until", until_text(&tr, m.until.as_ref().unwrap(), &now));
            let said = tr.text(id, Some(&args));
            assert!(said.contains(end) && !said.contains("Marrowbake") && !said.contains("Dozewell"), "{said}");
        }
    }

    /// "I'm eating now" (12 December 2026): a lunch started by hand at 15:10,
    /// long after its time, is what now is for until 15:40, over "Work now"
    /// and Free time pressed before it, which come back after it; a pause and
    /// sleep still come first. A usual meal still gives way to "Work now".
    #[test]
    fn a_meal_started_by_hand_comes_before_work_now_and_free_time() {
        let friday = |time: &str| at(&format!("2026-10-02T{time}[Europe/Paris]"));
        let pressed = friday("15:10");
        let mut days = Days::default();
        let now = crate::needs::DayEdit { key: "meal:1".into(), action: "now".into(), ..crate::needs::DayEdit::default() };
        assert_eq!(health().change_day(&mut days, pressed.date(), &now, &pressed, &[]), Ok(()));
        let mode_at = |time: &str, overrides: &Overrides| {
            let now = friday(time);
            mode(&week(), &crate::vacations::DaysOff::default(), overrides, &Blocks::of(&health(), &days, &[], &now), &now)
        };
        let none = Overrides::default();
        let m = mode_at("15:15", &none);
        assert_eq!((m.time, m.reason.clone(), m.quiet), (Time::Meals, Reason::Meal, true));
        assert_eq!((m.until.unwrap().datetime().to_string(), m.back.unwrap().datetime().to_string()), ("2026-10-02T15:40:00".into(), "2026-10-02T15:40:00".into()));
        assert_eq!(mode_at("15:45", &none).reason, Reason::Working, "work again after it");
        assert_eq!(mode_at("12:30", &none).reason, Reason::Working, "its usual time is work's now");
        let work_now = Overrides { work_now: Some(friday("23:59").timestamp().as_second()), ..Overrides::default() };
        assert_eq!(mode_at("15:15", &work_now).reason, Reason::Meal, "over Work now");
        assert_eq!(mode_at("15:45", &work_now).reason, Reason::WorkNow, "Work now again after it");
        let free = Overrides { free_since: Some(friday("15:00").timestamp().as_second()), ..Overrides::default() };
        assert_eq!(mode_at("15:15", &free).reason, Reason::Meal, "over Free time");
        assert_eq!(mode_at("15:45", &free).reason, Reason::FreeTime, "Free time again after it");
        let paused = Overrides { paused_since: Some(friday("15:00").timestamp().as_second()), ..Overrides::default() };
        assert_eq!(mode_at("15:15", &paused).reason, Reason::Paused, "the pause first");
        // A usual dinner, not started by hand, still gives way to Work now.
        assert_eq!(mode_at("19:40", &work_now).reason, Reason::WorkNow);
        assert_eq!(mode_at("19:40", &none).reason, Reason::Meal);
    }

    #[test]
    fn sleep_then_meals_then_the_hours() {
        let none = Overrides::default();
        let friday = |time: &str| at(&format!("2026-10-02T{time}[Europe/Paris]"));
        let blocks = |now: &Zoned| Blocks::of(&health(), &Days::default(), &[], now);
        let mode_at = |time: &str, overrides: &Overrides| {
            let now = if let Some(next) = time.strip_prefix('+') { at(&format!("2026-10-03T{next}[Europe/Paris]")) } else { friday(time) };
            mode(&week(), &crate::vacations::DaysOff::default(), overrides, &blocks(&now), &now)
        };
        // Work, until lunch is got ready.
        let m = mode_at("10:00", &none);
        assert_eq!((m.time, m.reason.clone(), m.quiet), (Time::Work, Reason::Working, false));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-02T12:10:00");
        // A meal within working hours is a meal while it lasts; work comes back after it.
        let m = mode_at("12:30", &none);
        assert_eq!((m.time, m.reason.clone(), m.quiet), (Time::Meals, Reason::Meal, true));
        assert_eq!((m.until.unwrap().datetime().to_string(), m.back.unwrap().datetime().to_string()), ("2026-10-02T13:00:00".into(), "2026-10-02T13:00:00".into()));
        assert!(m.week.meals && m.week.sleep);
        // A nap, and its minutes to come back.
        let m = mode_at("14:10", &none);
        assert_eq!((m.time, m.reason.clone()), (Time::Sleep, Reason::Nap));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-02T14:35:00");
        // The evening: leisure until the night begins, winding down, then the night until waking.
        let m = mode_at("20:30", &none);
        assert_eq!((m.time, m.reason.clone(), m.until.unwrap().datetime().to_string()), (Time::Leisure, Reason::Evening, "2026-10-02T22:00:00".into()));
        assert_eq!(m.back.unwrap().datetime().to_string(), "2026-10-05T09:00:00", "work comes back on Monday");
        let m = mode_at("22:30", &none);
        assert!(m.sleeps() && m.quiet);
        assert_eq!((m.time, m.reason.clone(), m.until.unwrap().datetime().to_string()), (Time::Sleep, Reason::WindingDown, "2026-10-03T07:00:00".into()));
        assert_eq!(mode_at("23:30", &none).reason, Reason::Sleep);
        assert_eq!((mode_at("+06:00", &none).time, mode_at("+06:00", &none).reason), (Time::Sleep, Reason::Sleep), "the night ending this morning");
        // Sleep comes first, whatever the overrides; "Work now" goes over a meal (the test report of 30 November 2026).
        let work_now = Overrides { work_now: Some(friday("23:59").timestamp().as_second() + 86_400 * 3), ..Overrides::default() };
        assert_eq!(mode_at("23:30", &work_now).time, Time::Sleep);
        assert_eq!((mode_at("12:30", &work_now).time, mode_at("12:30", &work_now).reason), (Time::Work, Reason::WorkNow));
        assert_eq!(mode_at("10:00", &work_now).reason, Reason::WorkNow);
        // "Work now" pressed: until the time it is pressed in ends, at midnight at the latest;
        // over a meal, the evening, Free time; never offered asleep, nor in work's hours.
        let pressed = |time: &str, overrides: &Overrides| work_now_until(&mode_at(time, overrides), &friday(time)).map(|end| jiff::Timestamp::from_second(end).unwrap().to_zoned(friday(time).time_zone().clone()).datetime().to_string());
        assert_eq!(pressed("12:30", &none).as_deref(), Some("2026-10-02T13:00:00"), "lunch's end");
        assert_eq!(pressed("20:30", &none).as_deref(), Some("2026-10-02T22:00:00"), "the evening, until the night begins");
        assert_eq!(pressed("10:00", &none), None, "work's hours already");
        assert_eq!(pressed("23:30", &none), None, "asleep");
        let free = Overrides { free_since: Some(friday("15:00").timestamp().as_second()), ..Overrides::default() };
        assert_eq!(mode_at("15:30", &free).reason, Reason::FreeTime);
        let until = work_now_until(&mode_at("15:30", &free), &friday("15:30")).expect("offered in Free time");
        let both = Overrides { work_now: Some(until), ..free.clone() };
        assert_eq!((mode_at("15:30", &both).time, mode_at("15:30", &both).reason), (Time::Work, Reason::WorkNow), "work over Free time");
        assert_eq!(mode_at("15:30", &both).until.unwrap().timestamp().as_second(), until);
        assert_eq!(work_now_until(&mode_at("15:30", &both), &friday("15:30")), None, "pressed already");
        // Ended by itself: what the time was, again; "Work now" is never written in the hours.
        let lunch = Overrides { work_now: Some(friday("13:00").timestamp().as_second()), ..Overrides::default() };
        assert_eq!(mode_at("12:30", &lunch).reason, Reason::WorkNow);
        assert_eq!(mode_at("13:00", &lunch).reason, Reason::Working, "back to the hours at the meal's end");
        let done = Overrides { rest_until: Some(friday("23:59").timestamp().as_second()), ..Overrides::default() };
        assert_eq!(mode_at("12:30", &done).time, Time::Meals);
        assert_eq!(mode_at("11:00", &done).reason, Reason::DoneForTheDay);
        // No working or admin hours at all: everything, but meals and sleep keep their time.
        let now = friday("12:30");
        assert_eq!(mode(&[], &crate::vacations::DaysOff::default(), &none, &blocks(&now), &now).time, Time::Meals);
        let now = friday("10:00");
        let m = mode(&[], &crate::vacations::DaysOff::default(), &none, &blocks(&now), &now);
        assert_eq!((m.time, m.quiet), (Time::Any, false));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-02T12:10:00");
        // Lunch off today: work goes on; lunch quiet today (no notice): still a meal.
        let mut days = Days::default();
        days.change(now.date(), "meal:1", |b| b.off = true);
        let noon = friday("12:30");
        assert_eq!(mode(&week(), &crate::vacations::DaysOff::default(), &none, &Blocks::of(&health(), &days, &[], &noon), &noon).time, Time::Work);
        let mut days = Days::default();
        days.change(now.date(), "meal:1", |b| b.quiet = true);
        assert_eq!(mode(&week(), &crate::vacations::DaysOff::default(), &none, &Blocks::of(&health(), &days, &[], &noon), &noon).time, Time::Meals);
        // Without a night, nights are leisure: nothing keeps notifications away.
        let no_night = Needs { sleep_on: false, ..health() };
        let late = friday("23:30");
        let blocks = Blocks::of(&no_night, &Days::default(), &[], &late);
        assert!(!blocks.night && blocks.sleep, "naps still");
        assert_eq!(mode(&week(), &crate::vacations::DaysOff::default(), &none, &blocks, &late).time, Time::Leisure);
    }

    #[test]
    fn the_first_step_on_its_day() {
        let monday: Date = "2026-10-05".parse().unwrap();
        let overrides = Overrides { first_step: Some("Open the renewal form (15 min)".into()), first_step_task: Some("renewal".into()), first_step_day: Some(monday), ..Overrides::default() };
        assert_eq!(overrides.first_step_on(monday), Some(("Open the renewal form (15 min)", "renewal")));
        assert_eq!(overrides.first_step_on("2026-10-06".parse().unwrap()), None, "never the day after");
        let closed = Overrides { rest_from: Some(at("2026-10-02T12:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        assert!(closed.closed_today(&at("2026-10-02T19:00[Europe/Paris]")));
        assert!(!closed.closed_today(&at("2026-10-03T09:00[Europe/Paris]")), "today's plan is taken back the same day only");
    }

    /// On a device the person said something of, the task pages keep what
    /// comes forward on it, and the time says which areas wait on the other
    /// devices; with nothing said, as the hours say.
    #[test]
    fn the_task_pages_keep_what_this_device_is_for() {
        let task = |cats: &[&str]| crate::tasks::Task { categories: cats.iter().map(|s| s.to_string()).collect(), ..crate::tasks::Task::default() };
        let office = |cats: &[&str]| crate::tasks::Task { office_hours: true, ..task(cats) };
        let areas = TaskAreas { work_categories: vec!["travail".into()], ..TaskAreas::usual() };
        let week = Week { work_hours: true, admin_hours: true, ..Week::default() };
        let (computer, phone) = (Line::for_area(Area::WORK), Line::for_area(Area::PERSONAL));
        let at = |time: Time, mine: Line, other: Line| QuietTasks { time, week, areas: areas.clone(), no_movement: false, here: Lines::of(mine, &[other]).here(week) };
        let unsaid = |time: Time| QuietTasks { time, week, areas: areas.clone(), no_movement: false, here: Here::default() };
        // Work's task in working hours: on the computer, not on the phone.
        let (on_computer, on_phone) = (at(Time::Work, computer, phone), at(Time::Work, phone, computer));
        assert!(on_computer.keeps(&task(&["Travail"])) && !on_phone.keeps(&task(&["Travail"])) && unsaid(Time::Work).keeps(&task(&["Travail"])));
        // A call to an office in working hours, admin having its own: on the device that is for admin.
        assert!(unsaid(Time::Work).keeps(&office(&["admin"])) && on_phone.keeps(&office(&["admin"])) && !on_computer.keeps(&office(&["admin"])));
        // One that says nothing counts as every area (B67, 4 December 2026): on both devices.
        assert!(on_phone.keeps(&office(&[])) && on_computer.keeps(&office(&[])));
        // Nothing during work on the phone, by its cell: the call waits there too.
        let silent = at(Time::Work, phone.with_cell(Time::Work, Some(Area::default())), computer);
        assert!(!silent.keeps(&office(&[])));
        // What is yours in the evening: on the phone.
        let (on_computer, on_phone) = (at(Time::Leisure, computer, phone), at(Time::Leisure, phone, computer));
        assert!(on_phone.keeps(&task(&["joy"])) && !on_computer.keeps(&task(&["joy"])));
        // Asleep: no task at all, whatever the device.
        let asleep = at(Time::Sleep, phone, computer);
        assert!(!asleep.keeps(&task(&["joy"])));
        // The time on a device: Friday evening on the work computer, leisure waits elsewhere; at noon, admin does
        // (it comes in working hours while it has none of its own); with nothing said, nothing does.
        let lines = Lines::of(computer, &[phone]);
        let evening = mode(&self::week(), &crate::vacations::DaysOff::default(), &Overrides::default(), &none(), &self::at("2026-10-02T19:00[Europe/Paris]"));
        assert_eq!((evening.elsewhere(), evening.clone().on(&lines).elsewhere()), (Area::default(), Area::LEISURE));
        let noon = mode(&self::week(), &crate::vacations::DaysOff::default(), &Overrides::default(), &none(), &self::at("2026-10-02T12:00[Europe/Paris]")).on(&lines);
        assert_eq!(noon.elsewhere(), Area::ADMIN);
        assert!(noon.brings(Area::WORK) && !noon.brings(Area::ADMIN) && noon.keeps_back(Area::ADMIN) && !noon.keeps_back(Area::LEISURE));
        // The situation of the task pages on this device.
        let config = crate::config::Config { windows: self::week(), ..crate::config::Config::default() };
        let tr = crate::i18n::Translator::new("en");
        let here = Situation::now(&config, &Overrides::default(), &none(), &self::at("2026-10-02T19:00[Europe/Paris]"), &tr, &[], &crate::opening::Cards::default());
        assert!(here.quiet_tasks.keeps(&task(&["joy"])));
        assert!(!here.on(&lines).quiet_tasks.keeps(&task(&["joy"])));
    }

    /// Review 41 R41-6: a device set to « Ménage » alone, while « Ménage » has no hours of its
    /// own, reads as every area for a call to an office too: kept in view in working hours
    /// outside its cell, as on a device for every area. Once « Ménage » has hours, the device
    /// is for « Ménage » alone, and the call waits for the device that is for admin.
    #[test]
    fn an_office_call_on_a_device_for_household_alone_reads_as_every_area() {
        let office = crate::tasks::Task { categories: vec!["admin".into()], office_hours: true, ..crate::tasks::Task::default() };
        let areas = TaskAreas { work_categories: vec!["travail".into()], ..TaskAreas::usual() };
        let week = Week { work_hours: true, admin_hours: true, ..Week::default() };
        let (chores, phone) = (Line::for_area(Area::HOUSEHOLD), Line::for_area(Area::PERSONAL));
        let at = |week: Week| QuietTasks { time: Time::Work, week, areas: areas.clone(), no_movement: false, here: Lines::of(chores, &[phone]).here(week) };
        assert!(at(week).keeps(&office), "« Ménage » without hours: every area, the office call in view");
        assert!(!at(Week { household_hours: true, ..week }).keeps(&office), "« Ménage » with hours: for it alone");
    }

    #[test]
    fn what_is_yours() {
        let task = |cats: &[&str], projects: &[&str]| crate::tasks::Task { categories: cats.iter().map(|s| s.to_string()).collect(), projects: projects.iter().map(|s| s.to_string()).collect(), ..crate::tasks::Task::default() };
        let personal = vec!["Famille".to_string(), "joy".into()];
        assert!(personal_task(&task(&["famille"], &[]), &personal, &[]));
        assert!(personal_task(&task(&[], &["garden"]), &personal, &["garden".into()]));
        assert!(!personal_task(&task(&["you"], &["taxes"]), &personal, &["garden".into()]));
        let areas = TaskAreas { work_categories: vec!["travail".into()], projects: vec![("client-x".into(), Area::WORK)], ..TaskAreas::usual() };
        let week = Week { work_hours: true, ..Week::default() };
        // Asleep: no task at all, yours neither.
        let night = QuietTasks { time: Time::Sleep, week, areas: areas.clone(), no_movement: false, here: Here::default() };
        assert!(!night.keeps(&task(&[], &["taxes"])) && !night.keeps(&task(&["joy"], &[])) && !night.keeps(&task(&["Travail"], &[])));
        // In leisure (holidays, a day closed, the evening) and during a meal: only what is yours.
        for time in [Time::Leisure, Time::Meals] {
            let free = QuietTasks { time, ..night.clone() };
            assert!(!free.keeps(&task(&["admin"], &["taxes"])) && free.keeps(&task(&["joy"], &[])) && free.keeps(&task(&["santé"], &[])));
            // A task that says nothing counts as every area (B67, 4 December 2026): yours too.
            assert!(free.keeps(&task(&[], &["taxes"])));
            assert!(!free.keeps(&crate::tasks::Task { office_hours: true, ..task(&[], &["taxes"]) }), "offices keep business hours");
        }
        // Working hours without admin hours of its own: admin comes then, as it always did.
        let working = QuietTasks { time: Time::Work, ..night.clone() };
        assert!(working.keeps(&task(&[], &["taxes"])) && working.keeps(&task(&["Travail"], &[])) && !working.keeps(&task(&["joy"], &[])));
        // Admin with hours of its own: it waits for them; a call to an office still fits the working day.
        let set = QuietTasks { time: Time::Work, week: Week { admin_hours: true, ..week }, areas, no_movement: false, here: Here::default() };
        // In free time with movement off: no exercise offered.
        let free = QuietTasks { time: Time::Leisure, no_movement: true, ..set.clone() };
        assert!(!free.keeps(&task(&["joy", "Yoga"], &[])) && free.keeps(&task(&["joy"], &[])));
        assert!(!set.keeps(&task(&["admin"], &["taxes"])));
        assert!(set.keeps(&crate::tasks::Task { office_hours: true, ..task(&["admin"], &["taxes"]) }));
        // One that says nothing counts as every area (B67): it comes in working hours too.
        assert!(set.keeps(&task(&[], &["taxes"])) && set.keeps(&crate::tasks::Task { office_hours: true, ..task(&[], &["taxes"]) }));
    }

    #[test]
    fn hours_for_admin() {
        let none = Overrides::default();
        let mut hours = week();
        hours.push(AdminWindow { day: "friday".into(), start: "18:00".into(), end: Some("19:00".into()), minutes: 0, kind: Some("admin".into()), place: None });
        let m = mode(&hours, &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T18:30[Europe/Paris]"));
        assert_eq!((m.time, m.reason.clone(), m.quiet), (Time::Admin, Reason::AdminTime, true));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-02T19:00:00");
        // After every hours set: leisure, until the next hours of either kind.
        let m = mode(&hours, &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T20:00[Europe/Paris]"));
        assert_eq!((m.time, m.reason.clone()), (Time::Leisure, Reason::Evening));
        assert_eq!(m.until.unwrap().datetime().to_string(), "2026-10-05T09:00:00");
        assert_eq!(mode(&hours, &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T10:00[Europe/Paris]")).time, Time::Work);
        assert!(m.week.work_hours && m.week.admin_hours && !m.week.meals && !m.week.sleep);
        assert_eq!(mode(&[], &crate::vacations::DaysOff::default(), &none, &self::none(), &at("2026-10-02T10:00[Europe/Paris]")).time, Time::Any);
    }

    #[test]
    fn nothing_disturbs_but_doses() {
        use crate::attention::{Attention, Column, Kind, Level, Now, Row};
        let sleeping = Mode { quiet: true, time: Time::Sleep, week: Week::default(), reason: Reason::Sleep, until: None, back: None, label: String::new(), here: Here::default() };
        let awake = Mode { time: Time::Leisure, reason: Reason::Evening, ..sleeping.clone() };
        // As the matrix of what reaches you has it as usual (`attention`).
        let usual = Attention::usual();
        let comes = |matrix: &Attention, kind: Kind, mode: &Mode| matrix.level(Row::Own(kind), &Now::of(mode)) == Level::Now;
        assert!(!comes(&usual, Kind::Move, &sleeping) && !comes(&usual, Kind::Dates, &sleeping), "no notification during sleep");
        assert!(comes(&usual, Kind::Doses, &sleeping), "a dose comes: you set its time");
        let mut silent = Attention::usual();
        silent.set(Row::Own(Kind::Doses), Column::Sleep, Level::Later).unwrap();
        assert!(!comes(&silent, Kind::Doses, &sleeping), "unless doses stay silent then");
        assert!(comes(&silent, Kind::Move, &awake) && comes(&silent, Kind::Doses, &awake));
        let winding = Mode { reason: Reason::WindingDown, ..sleeping };
        assert!(winding.sleeps() && !comes(&usual, Kind::Move, &winding));
    }
}
