// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What now is for, as the window asks it (docs/areas.md): work, admin,
//! leisure, a meal, sleep, the pauses; and what reaches you then, as the one
//! matrix says (`attention_now`, `comes`; the model is
//! `sioul_core::attention`, docs/attention.md). One place for the pages and
//! the notifications; the rule itself is `sioul_core::quiet::mode`. Health's
//! meals, naps and nights are read again when its files change, the times
//! for you when the settings or the day's changes do, today's events at most
//! every five minutes, today's slots of time for you when their file
//! changes: this is asked often (every list of sites, every notification).

use crate::backend::load_config;
use jiff::Zoned;
use sioul_core::attention::{Attention, Column, Kind, Level, Now, Row, Slots};
use sioul_core::quiet::{self, Blocks, Mode, Overrides};
use sioul_core::reminders::Holds;
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

/// When a file last changed, with its length; none when it is not there.
/// The length too, since a file's time may not move between two writes
/// close together (Windows' and the store's coarse clocks).
fn changed(path: &Path) -> Option<(SystemTime, u64)> {
    crate::files::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

/// Today's events as the time they hold (their margins counted), read again
/// every five minutes at most, and on a new day. Read off the window's
/// thread (`OffWindow`, docs/store.md, "Threads"): a reader on it is given
/// what was last read (nothing before the first read, at the start) while a
/// thread reads them again; any other thread reads them at once.
/// With them, those of today's events that count as time for you
/// (`for_you::of_events`), read with them.
fn held(now: &Zoned) -> (Vec<(i64, i64)>, Vec<sioul_core::needs::Kept>) {
    type Read = (Vec<(i64, i64)>, Vec<sioul_core::needs::Kept>);
    static KEPT: sioul_core::sealed::OffWindow<(i64, jiff::civil::Date), Read> = sioul_core::sealed::OffWindow::new();
    let (stamp, day) = (now.timestamp().as_second(), now.date());
    let at = now.clone();
    let held = KEPT.get(
        |(read, read_day)| *read_day == day && (0..300).contains(&(stamp - read)),
        move || {
            let midnight = at.date().to_zoned(at.time_zone().clone()).map_or(stamp, |z| z.timestamp().as_second());
            // From yesterday (a meeting past midnight) to tomorrow night.
            let events = sioul_core::agenda::occurrences(midnight - 86_400, midnight + 2 * 86_400);
            ((stamp, at.date()), (sioul_core::plan::event_spans(&events, 0), sioul_core::for_you::of_events(&events)))
        },
    );
    // On the window's thread while they are read again: as last read (spans in time, right across midnight).
    held.unwrap_or_default()
}

/// Health's meals, naps and nights around now, each day's changes applied
/// and the meals pushed past events, as the Health page has them; the times
/// for you of the settings with their day's changes, and today's events that
/// count as time for you (docs/areas.md, "Time for you").
pub(crate) fn blocks(now: &Zoned) -> Blocks {
    type Key = (i64, [Option<(SystemTime, u64)>; 4]);
    static KEPT: Mutex<Option<(Key, Blocks)>> = Mutex::new(None);
    let (health, days) = (sioul_core::health::Health::default_path(), sioul_core::needs::Days::default_path());
    let (config_path, quiet_path) = (sioul_core::config::default_path(), Overrides::default_path());
    let key = (now.timestamp().as_second() / 60, [changed(&health), changed(&days), changed(&config_path), changed(&quiet_path)]);
    if let Some((known, blocks)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *known == key
    {
        return blocks.clone();
    }
    // As the doses read it (`health::needs`): its last read when it does not
    // read here, so that "Doses during sleep: stay silent" holds then too
    // (review of 36002ea's check, low 21).
    let needs = crate::health::needs();
    let (spans, marked) = held(now);
    let changes = Overrides::load(&quiet_path).for_you;
    let blocks = Blocks::of(&needs, &sioul_core::needs::Days::load(&days), &spans, now).with_for_you(&load_config().for_you, &changes, &marked, now);
    *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, blocks.clone()));
    blocks
}

/// What now is for, and until when, by the hours alone: the person's week,
/// the same on every device, nothing said of any device read. The doses,
/// Health, calls and texts read this (`attention_now`, `level`, `waking`),
/// never what a device is for (docs/areas.md, "What a device's areas never
/// keep back"; review of phase 2, L1).
pub(crate) fn hours_mode_at(now: &Zoned) -> Mode {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    quiet::mode(&config.week_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &blocks(now), now)
}

/// What now is for by the hours, the overrides and time off alone, meals and
/// sleep aside (a lunch on a working day is still the working day's): what
/// presets a new task's domain (`areas::new_task_area`).
pub(crate) fn time_without_breaks(now: &Zoned) -> sioul_core::areas::Time {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    quiet::mode(&config.week_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &Blocks::default(), now).time
}

/// What now is for, and until when, on this device: the time as the hours
/// say, with what the person said each device is for (`dispatch::lines`), so
/// that everything the window shows or tells now reads this device's cell
/// (docs/areas.md, "What each device is for"). The plan reads the hours
/// alone (`sioul_core::plan`).
pub(crate) fn mode_at(now: &Zoned) -> Mode {
    hours_mode_at(now).on(&crate::dispatch::lines())
}

pub(crate) fn mode_now() -> Mode {
    mode_at(&sioul_core::zone::now())
}

/// Today's slots of time for you (docs/capacity.md, G18b), as the window
/// that laid out the day wrote them (`state/slots.toml`, `capacity::dress`):
/// every process of this device reads the same, so that Time for you holds
/// everywhere. Read again when the file changes.
pub(crate) fn slots() -> Slots {
    static KEPT: Mutex<Option<(Option<(SystemTime, u64)>, Slots)>> = Mutex::new(None);
    let path = Slots::default_path();
    let stamp = changed(&path);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((known, slots)) = kept.as_ref()
        && *known == stamp
        && stamp.is_some()
    {
        return slots.clone();
    }
    let slots = Slots::load(&path);
    *kept = Some((stamp, slots.clone()));
    slots
}

/// Whether `at` is in one of today's slots of time for you: a layer of the
/// matrix, which says what waits there (as usual, new mail's telling, the
/// sites' notifications, other apps' automatons, the pause to move).
pub(crate) fn in_slot(at: &Zoned) -> bool {
    slots().at(at)
}

/// The same, now.
pub(crate) fn quiet_slot() -> bool {
    in_slot(&sioul_core::zone::now())
}

/// The matrix as set (Settings ▸ What reaches you).
pub(crate) fn attention() -> Attention {
    Attention::of(&load_config())
}

/// The moment as the matrix reads it at `now`, in `mode`: the time, a slot
/// of time for you, do-not-disturb from its switch or a focus session
/// (docs/do-not-disturb.md), Free time's "Nothing at all", the Porch
/// resting after a pause, Reachable.
pub(crate) fn attention_at(mode: &Mode, now: &Zoned) -> Now {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    let mut moment = Now::of(mode).layers(in_slot(now), crate::everywhere::holds_others());
    moment.nothing = mode.free() && sioul_core::pause::nothing_now(&overrides, &config.free_time);
    // Reachable (part 3 of "What reaches you"): everyone not blocked at once, whatever the time.
    moment.reachable = reachable_at(now);
    moment.holds.porch_rests = overrides.porch_rests(now.timestamp().as_second());
    moment
}

/// Whether you are Reachable at `now`: everyone not blocked comes at once,
/// and no device keeps anything back (docs/areas.md, "What a device's areas
/// never keep back").
pub(crate) fn reachable_at(now: &Zoned) -> bool {
    crate::everywhere::reachable().is_some_and(|r| r.until.is_none_or(|u| now.timestamp().as_second() < u))
}

/// The moment now, by the hours alone (`hours_mode_at`): what the doses,
/// Health, calls and texts read; nothing a device is for in it.
pub(crate) fn attention_now() -> Now {
    let now = sioul_core::zone::now();
    attention_at(&hours_mode_at(&now), &now)
}

/// The moment now on this device (`mode_at`): what a site's or another
/// app's notification reads, which a device may keep back.
pub(crate) fn attention_here() -> Now {
    let now = sioul_core::zone::now();
    attention_at(&mode_at(&now), &now)
}

/// What the matrix says now of one kind of Sioul's own.
pub(crate) fn level(kind: Kind) -> Level {
    attention().level(Row::Own(kind), &attention_now())
}

/// Whether one kind comes now, at once.
pub(crate) fn comes(kind: Kind) -> bool {
    level(kind) == Level::Now
}

/// Reminders' holds (`reminders::gather`) with this process's layers, the
/// do-not-disturb it keeps a few seconds rather than reading its files again,
/// on this device (`Holds::on`): a task's reminder comes on the computers
/// for its task's area (a phone tells no date reminder, so it holds none).
pub(crate) fn with_layers(mut holds: Holds) -> Holds {
    holds.now.slot = quiet_slot();
    holds.now.dnd = crate::everywhere::holds_others();
    holds.on(&crate::dispatch::lines_for_dates())
}

/// Whether a dose's reminder waits now: the matrix's doses row, whose only
/// cells that may hold it are sleep's and the pause's, your choice. Never
/// without it: a dose at 05:00 is meant to wake you.
pub(crate) fn doses_silent() -> bool {
    !comes(Kind::Doses)
}

/// When this sleep ends (Unix seconds), while asleep: waking, or a nap's end;
/// while paused, in five minutes: the pause ends when you come back.
pub(crate) fn waking() -> Option<i64> {
    let mode = hours_mode_at(&sioul_core::zone::now());
    if mode.paused() {
        return Some(sioul_core::zone::now().timestamp().as_second() + 5 * 60);
    }
    let sleeps = mode.sleeps();
    mode.until.filter(|_| sleeps).map(|until| until.timestamp().as_second())
}

/// When the sleep that ended within the last half hour began (Unix seconds),
/// when doses stay silent during sleep: the doses due since then waited for
/// waking, and are reminded now; the same for a pause holding doses, at
/// coming back (docs/pauses.md). None otherwise.
pub(crate) fn woke_from() -> Option<i64> {
    woken().map(|(from, _)| from)
}

/// The same sleep (or pause): when it began, the earliest, and when it
/// ended, the latest (Unix seconds). A phone's alarm held by it waits for a
/// computer's news from then (`health::alarm_decide`).
pub(crate) fn woken() -> Option<(i64, i64)> {
    let attention = attention();
    let held_in = |column: Column| attention.cell(Row::Own(Kind::Doses), column) != Level::Now;
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let overrides = Overrides::load(&Overrides::default_path());
    let paused = overrides.paused_since.zip(overrides.paused_ended).filter(|(since, ended)| held_in(Column::Pause) && ended > since && *ended <= stamp && stamp - ended < 30 * 60);
    if !held_in(Column::Sleep) {
        return paused;
    }
    let blocks = blocks(&now);
    // Not while a next one goes on (a nap right after the night).
    if blocks.at(stamp, &["sleep", "nap"]).is_some() {
        return None;
    }
    blocks.kept.iter().filter(|k| (k.kind == "sleep" || k.kind == "nap") && k.end <= stamp && stamp - k.end < 30 * 60).map(|k| (k.start, k.end)).chain(paused).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// Whether a night is set (Health): without one, nothing keeps notifications away at night.
pub(crate) fn night_set() -> bool {
    blocks(&sioul_core::zone::now()).night
}
