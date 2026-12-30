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
//!
//! What is kept between two asks lives in a handle (`Hours`), never in a
//! static or a thread-local: the window's is `Shared::hours`; the phone's
//! processes without a window (the background service, the listener, the
//! alarms' receivers) each hold their own, made by Java's side once per
//! process (`sioul_hours_new`) and handed to every call into Rust. Every
//! function here takes it; each cache is read and compared under its lock,
//! and made outside it (copy, then release).

use crate::backend::load_config;
use jiff::Zoned;
use sioul_core::attention::{Attention, Column, Kind, Level, Now, Row, Slots};
use sioul_core::quiet::{self, Blocks, Mode, Overrides};
use sioul_core::reminders::Holds;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Today's events as time held, with those that count as time for you, and
/// when and for which day they were read.
type HeldRead = (Vec<(i64, i64)>, Vec<sioul_core::needs::Kept>);
/// The minute and the four files' stamps that `blocks` was made under.
type BlocksKey = (i64, [Option<(SystemTime, u64)>; 4]);

/// What the hours keep between two asks (`blocks`, `slots`, today's events):
/// a handle, cloned as one, shared by the threads of whoever owns it (the
/// window's `Shared`, a phone process's Java side), never a static.
#[derive(Clone, Default)]
pub(crate) struct Hours(Arc<Kept>);

#[derive(Default)]
struct Kept {
    blocks: Mutex<Option<(BlocksKey, Blocks)>>,
    slots: Mutex<Option<(Option<(SystemTime, u64)>, Slots)>>,
    held: Arc<sioul_core::sealed::OffWindow<(i64, jiff::civil::Date), HeldRead>>,
    /// The subscribed calendars' rounds (`subscriptions::Rounds`): carried
    /// here as this is the one handle a phone's process holds and hands to
    /// each call (its background step's included).
    rounds: crate::subscriptions::Rounds,
}

impl Hours {
    /// The subscribed calendars' rounds of this handle's program: one round
    /// at a time, the window's opening read once, the calendars held back.
    pub(crate) fn rounds(&self) -> &crate::subscriptions::Rounds {
        &self.0.rounds
    }

    /// Whether two handles are the same one (the same caches).
    #[cfg(test)]
    pub(crate) fn same(&self, other: &Hours) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// A handle for a process of the phone's that calls into Rust without a
/// window (the background service, the listener, the alarms' receivers):
/// made once by Java's `SioulApp` for its process, kept there, handed to each
/// call (android/main.cpp), and given back by `sioul_hours_free`.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub extern "C" fn sioul_hours_new() -> *mut std::ffi::c_void {
    Box::into_raw(Box::new(Hours::default())).cast()
}

/// A handle made by `sioul_hours_new` given back.
///
/// # Safety
/// `hours` is null, or a handle `sioul_hours_new` made and not given back
/// yet, which no call uses any more.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_hours_free(hours: *mut std::ffi::c_void) {
    if !hours.is_null() {
        // SAFETY: made by `Box::into_raw` in `sioul_hours_new`, given back once, as the contract says.
        drop(unsafe { Box::from_raw(hours.cast::<Hours>()) });
    }
}

/// The handle Java handed to an entry, as this call's own (the same caches);
/// a fresh one when Java handed none (null: a caller older than the handle).
///
/// # Safety
/// `hours` is null, or a handle `sioul_hours_new` made and not given back.
pub(crate) unsafe fn handed(hours: *const std::ffi::c_void) -> Hours {
    if hours.is_null() {
        return Hours::default();
    }
    // SAFETY: a live handle of `sioul_hours_new`, as the contract says.
    unsafe { (*hours.cast::<Hours>()).clone() }
}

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
fn held(hours: &Hours, now: &Zoned) -> HeldRead {
    let (stamp, day) = (now.timestamp().as_second(), now.date());
    let at = now.clone();
    let held = hours.0.held.get_owned(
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
pub(crate) fn blocks(hours: &Hours, now: &Zoned) -> Blocks {
    let (health, days) = (sioul_core::health::Health::default_path(), sioul_core::needs::Days::default_path());
    let (config_path, quiet_path) = (sioul_core::config::default_path(), Overrides::default_path());
    let key = (now.timestamp().as_second() / 60, [changed(&health), changed(&days), changed(&config_path), changed(&quiet_path)]);
    // Compared under the lock, copied, let go: made below with no lock held.
    if let Some((known, blocks)) = hours.0.blocks.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *known == key
    {
        return blocks.clone();
    }
    // As the doses read it (`health::needs`): its last read when it does not
    // read here, so that "Doses during sleep: stay silent" holds then too
    // (review of 36002ea's check, low 21).
    let config = load_config();
    // The day's chain as the settings' presets say it (docs/health.md, « The day that follows »).
    let needs = crate::health::needs().with_chain(sioul_core::needs::ChainRules::of(&config));
    let (spans, marked) = held(hours, now);
    let changes = Overrides::load(&quiet_path).for_you;
    let blocks = Blocks::of(&needs, &sioul_core::needs::Days::load(&days), &spans, now).with_for_you(&config.for_you, &changes, &marked, now);
    *hours.0.blocks.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, blocks.clone()));
    blocks
}

/// What now is for, and until when, by the hours alone: the person's week,
/// the same on every device, nothing said of any device read. The doses,
/// Health, calls and texts read this (`attention_now`, `level`, `waking`),
/// never what a device is for (docs/areas.md, "What a device's areas never
/// keep back"; review of phase 2, L1).
pub(crate) fn hours_mode_at(hours: &Hours, now: &Zoned) -> Mode {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &blocks(hours, now), now)
}

/// What now is for by the hours, the overrides and time off alone, meals and
/// sleep aside (a lunch on a working day is still the working day's): what
/// presets a new task's domain (`areas::new_task_area`).
pub(crate) fn time_without_breaks(now: &Zoned) -> sioul_core::areas::Time {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &Blocks::default(), now).time
}

/// What now is for, and until when, on this device: the time as the hours
/// say, with what the person said each device is for (`dispatch::lines`), so
/// that everything the window shows or tells now reads this device's cell
/// (docs/areas.md, "What each device is for"). The plan reads the hours
/// alone (`sioul_core::plan`).
pub(crate) fn mode_at(hours: &Hours, now: &Zoned) -> Mode {
    hours_mode_at(hours, now).on(&crate::dispatch::lines())
}

pub(crate) fn mode_now(hours: &Hours) -> Mode {
    mode_at(hours, &sioul_core::zone::now())
}

/// Today's slots of time for you (docs/capacity.md, G18b), as the window
/// that laid out the day wrote them (`state/slots.toml`, `capacity::dress`):
/// every process of this device reads the same, so that Time for you holds
/// everywhere. Read again when the file changes.
pub(crate) fn slots(hours: &Hours) -> Slots {
    let path = Slots::default_path();
    let stamp = changed(&path);
    // Compared under the lock, copied, let go: read below with no lock held.
    if let Some((known, slots)) = hours.0.slots.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *known == stamp
        && stamp.is_some()
    {
        return slots.clone();
    }
    let slots = Slots::load(&path);
    *hours.0.slots.lock().unwrap_or_else(|e| e.into_inner()) = Some((stamp, slots.clone()));
    slots
}

/// Whether `at` is in one of today's slots of time for you: a layer of the
/// matrix, which says what waits there (as usual, new mail's telling, the
/// sites' notifications, other apps' automatons, the pause to move).
pub(crate) fn in_slot(hours: &Hours, at: &Zoned) -> bool {
    slots(hours).at(at)
}

/// The same, now.
pub(crate) fn quiet_slot(hours: &Hours) -> bool {
    in_slot(hours, &sioul_core::zone::now())
}

/// The matrix as set (Settings ▸ What reaches you).
pub(crate) fn attention() -> Attention {
    Attention::of(&load_config())
}

/// The moment as the matrix reads it at `now`, in `mode`: the time, a slot
/// of time for you, do-not-disturb from its switch or a focus session
/// (docs/do-not-disturb.md), Free time's "Nothing at all", the Porch
/// resting after a pause, Reachable.
pub(crate) fn attention_at(hours: &Hours, mode: &Mode, now: &Zoned) -> Now {
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    let mut moment = Now::of(mode).layers(in_slot(hours, now), crate::everywhere::holds_others(hours));
    moment.nothing = mode.free() && sioul_core::pause::nothing_now(&overrides, &config.free_time);
    // Reachable (part 3 of "What reaches you"): everyone not blocked at once, whatever the time.
    moment.reachable = reachable_at(hours, now);
    moment.holds.porch_rests = overrides.porch_rests(now.timestamp().as_second());
    moment
}

/// Whether you are Reachable at `now`: everyone not blocked comes at once,
/// and no device keeps anything back (docs/areas.md, "What a device's areas
/// never keep back").
pub(crate) fn reachable_at(hours: &Hours, now: &Zoned) -> bool {
    crate::everywhere::reachable(hours).is_some_and(|r| r.until.is_none_or(|u| now.timestamp().as_second() < u))
}

/// The moment now, by the hours alone (`hours_mode_at`): what the doses,
/// Health, calls and texts read; nothing a device is for in it.
pub(crate) fn attention_now(hours: &Hours) -> Now {
    let now = sioul_core::zone::now();
    attention_at(hours, &hours_mode_at(hours, &now), &now)
}

/// The moment now on this device (`mode_at`): what a site's or another
/// app's notification reads, which a device may keep back.
pub(crate) fn attention_here(hours: &Hours) -> Now {
    let now = sioul_core::zone::now();
    attention_at(hours, &mode_at(hours, &now), &now)
}

/// What the matrix says now of one kind of Sioul's own.
pub(crate) fn level(hours: &Hours, kind: Kind) -> Level {
    attention().level(Row::Own(kind), &attention_now(hours))
}

/// Whether one kind comes now, at once.
pub(crate) fn comes(hours: &Hours, kind: Kind) -> bool {
    level(hours, kind) == Level::Now
}

/// Reminders' holds (`reminders::gather`) with this process's layers, the
/// do-not-disturb it keeps a few seconds rather than reading its files again,
/// on this device (`Holds::on`): a task's reminder comes on the computers
/// for its task's area (a phone tells no date reminder, so it holds none).
pub(crate) fn with_layers(hours: &Hours, mut holds: Holds) -> Holds {
    holds.now.slot = quiet_slot(hours);
    holds.now.dnd = crate::everywhere::holds_others(hours);
    holds.on(&crate::dispatch::lines_for_dates())
}

/// Whether a dose's reminder waits now: the matrix's doses row, whose only
/// cells that may hold it are sleep's and the pause's, your choice. Never
/// without it: a dose at 05:00 is meant to wake you.
///
/// The night as lived (`blocks`): what was said of it (« I'm going to bed » late, « I'm getting
/// up ») moves the doses' silence and their « at waking » with it, as the owner decided on 23
/// December 2026 (« a dose taken in the morning is often tied to a meal, so move it with the
/// night »; review 35 R35-1 reversed). The alarm never moves: it reads the night as planned
/// (`needs::Needs::alarm_of`), never this.
pub(crate) fn doses_silent(hours: &Hours) -> bool {
    doses_silent_at(hours, &attention(), &sioul_core::zone::now())
}

/// `doses_silent` at `now`, by the matrix `attention` (what `comes` reads).
fn doses_silent_at(hours: &Hours, attention: &Attention, now: &Zoned) -> bool {
    attention.level(Row::Own(Kind::Doses), &attention_at(hours, &hours_mode_at(hours, now), now)) != Level::Now
}

/// When this sleep ends (Unix seconds), while asleep: waking, or a nap's end;
/// while paused, in five minutes: the pause ends when you come back. The
/// night as lived (`hours_mode_at`), as the doses read it (`doses_silent`).
pub(crate) fn waking(hours: &Hours) -> Option<i64> {
    waking_at(hours, &sioul_core::zone::now())
}

/// `waking` at `now`.
fn waking_at(hours: &Hours, now: &Zoned) -> Option<i64> {
    let mode = hours_mode_at(hours, now);
    if mode.paused() {
        return Some(now.timestamp().as_second() + 5 * 60);
    }
    let sleeps = mode.sleeps();
    mode.until.filter(|_| sleeps).map(|until| until.timestamp().as_second())
}

/// Until when a dose's repeat waits now (Unix seconds): waking, while you
/// sleep (a night or a nap as lived), whatever « Doses during sleep » says,
/// since that choice is the first reminder's and a repeat never wakes
/// anyone; in five minutes, while a pause holds the doses (it ends when you
/// come back, as `waking` says it); none otherwise. Never before a minute
/// from now.
pub(crate) fn repeats_wait(hours: &Hours) -> Option<i64> {
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let mode = hours_mode_at(hours, &now);
    if mode.sleeps() {
        return Some(mode.until.as_ref().map_or(stamp + 5 * 60, |until| until.timestamp().as_second()).max(stamp + 60));
    }
    (mode.paused() && doses_silent_at(hours, &attention(), &now)).then_some(stamp + 5 * 60)
}

/// When the sleep that ended within the last half hour began (Unix seconds),
/// when doses stay silent during sleep: the doses due since then waited for
/// waking, and are reminded now; the same for a pause holding doses, at
/// coming back (docs/pauses.md). None otherwise.
pub(crate) fn woke_from(hours: &Hours) -> Option<i64> {
    woken(hours).map(|(from, _)| from)
}

/// The same sleep (or pause): when it began, the earliest, and when it
/// ended, the latest (Unix seconds). A phone's alarm held by it waits for a
/// computer's news from then (`health::alarm_decide`).
pub(crate) fn woken(hours: &Hours) -> Option<(i64, i64)> {
    let attention = attention();
    let held_in = |column: Column| attention.cell(Row::Own(Kind::Doses), column) != Level::Now;
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let overrides = Overrides::load(&Overrides::default_path());
    let paused = overrides.paused_since.zip(overrides.paused_ended).filter(|(since, ended)| held_in(Column::Pause) && ended > since && *ended <= stamp && stamp - ended < 30 * 60);
    if !held_in(Column::Sleep) {
        return paused;
    }
    // The nights as lived, as `doses_silent` reads them.
    let blocks = blocks(hours, &now);
    // Not while a next one goes on (a nap right after the night).
    if blocks.at(stamp, &["sleep", "nap"]).is_some() {
        return None;
    }
    blocks.kept.iter().filter(|k| (k.kind == "sleep" || k.kind == "nap") && k.end <= stamp && stamp - k.end < 30 * 60).map(|k| (k.start, k.end)).chain(paused).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// Whether a night is set (Health): without one, nothing keeps notifications away at night.
pub(crate) fn night_set(hours: &Hours) -> bool {
    blocks(hours, &sioul_core::zone::now()).night
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `blocks` as it was made before the handle, on a miss: every file read
    /// whole, nothing kept anywhere (no handle, no static), off the window's
    /// thread: the "before" of the dose functions' equality.
    fn blocks_read_whole(now: &Zoned) -> Blocks {
        let needs = crate::health::needs().with_chain(sioul_core::needs::ChainRules::of(&load_config()));
        let stamp = now.timestamp().as_second();
        let midnight = now.date().to_zoned(now.time_zone().clone()).map_or(stamp, |z| z.timestamp().as_second());
        let events = sioul_core::agenda::occurrences(midnight - 86_400, midnight + 2 * 86_400);
        let (spans, marked) = (sioul_core::plan::event_spans(&events, 0), sioul_core::for_you::of_events(&events));
        let changes = Overrides::load(&Overrides::default_path()).for_you;
        Blocks::of(&needs, &sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path()), &spans, now).with_for_you(&load_config().for_you, &changes, &marked, now)
    }

    /// What the dose paths read of the hours, at one instant: `doses_silent`,
    /// `waking`, `woken`, `woke_from`, `night_set`, and the blocks
    /// `needs_alarms` and the nights' alarms read.
    fn dose_reads(hours: &Hours, now: &Zoned) -> (bool, Option<i64>, Option<(i64, i64)>, Option<i64>, bool, Blocks) {
        (doses_silent(hours), waking(hours), woken(hours), woke_from(hours), night_set(hours), blocks(hours, now))
    }

    /// Runs `read` until it starts and ends within one minute (the dose
    /// functions read the clock themselves; a minute turning between two
    /// reads would make them differ for the clock's sake, not the handle's).
    fn within_a_minute<T>(read: impl Fn() -> T) -> T {
        loop {
            let before = sioul_core::zone::now().timestamp().as_second() / 60;
            let read = read();
            if sioul_core::zone::now().timestamp().as_second() / 60 == before {
                return read;
            }
        }
    }

    /// The owner's word of 23 December 2026 (review 35 R35-1 reversed): with « Doses during sleep:
    /// stay silent », the doses follow the night as lived. Planned 23:00–07:00, no alarm. To bed
    /// at 01:30 and up at 09:30 said: the morning's doses stay silent until 09:30 and « at
    /// waking » is 09:30. « Je me lève » at 06:10: a 06:15 dose rings. Nothing said: every
    /// reading is the night as planned, as before health in the plan.
    #[test]
    fn the_doses_follow_the_night_as_lived() {
        sioul_core::config::stand_ins_only();
        let _health = crate::health::health_files_held();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nsleep_on = true\n[needs.sleep]\nbed = \"23:00\"\nwake = \"07:00\"\n").unwrap();
        let days = sioul_core::needs::Days::default_path();
        let _ = std::fs::remove_file(&days);
        // « Doses during sleep: stay silent » (the stand-in settings let them ring).
        let silent = Attention::of(&toml::from_str::<sioul_core::config::Config>("[attention]\ndoses = [\"sleep:later\"]\n").unwrap());
        let zone = sioul_core::zone::current();
        let today = sioul_core::zone::now().date();
        let night = today.yesterday().unwrap();
        let at = |h: i8, m: i8| today.at(h, m, 0, 0).to_zoned(zone.clone()).unwrap();
        let instants = [at(6, 0), at(6, 15), at(7, 30), at(9, 0), at(9, 45)];
        let silences = || instants.iter().map(|t| doses_silent_at(&Hours::default(), &silent, t)).collect::<Vec<bool>>();
        let said = |down: &str, up: &str| {
            let mut said = sioul_core::needs::Days::default();
            said.change(night, "sleep", |b| {
                b.down = down.into();
                b.up = up.into();
            });
            said.save(&days, today).unwrap();
        };
        // Nothing said: the night as planned, read as before health in the plan (`Blocks::planned`, no chain).
        let before = |now: &Zoned| {
            let (spans, marked) = held(&Hours::default(), now);
            let blocks = Blocks::planned(&crate::health::needs(), &sioul_core::needs::Days::load(&days), &spans, now).with_for_you(&load_config().for_you, &Overrides::load(&Overrides::default_path()).for_you, &marked, now);
            let config = load_config();
            let mode = quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &Overrides::load(&Overrides::default_path()), &blocks, now);
            let sleeps = mode.sleeps();
            (silent.level(Row::Own(Kind::Doses), &attention_at(&Hours::default(), &mode, now)) != Level::Now, mode.until.clone().filter(|_| sleeps).map(|u| u.timestamp().as_second()))
        };
        for t in &instants {
            assert_eq!((doses_silent_at(&Hours::default(), &silent, t), waking_at(&Hours::default(), t)), before(t), "nothing said, at {t}: as before");
        }
        assert_eq!(silences(), [true, true, false, false, false], "nothing said: silent until 07:00");
        // To bed at 01:30, up at 09:30: silent until 09:30, « at waking » 09:30.
        said("01:30", "09:30");
        assert_eq!(silences(), [true, true, true, true, false], "to bed 01:30, up 09:30");
        assert_eq!(waking_at(&Hours::default(), &at(7, 30)), Some(at(9, 30).timestamp().as_second()), "the dose « at waking » comes at 09:30");
        // Up at 06:10: a 06:15 dose rings.
        said("", "06:10");
        assert_eq!(silences(), [true, false, false, false, false], "up at 06:10");
        assert_eq!(waking_at(&Hours::default(), &at(6, 15)), None, "awake");
        let _ = std::fs::remove_file(&days);
    }

    /// Review 36 R36-1, decided in the owner's place by « move it with the night »: the doses
    /// follow the day as it is laid and lived, its naps too. A nap at 14:00 under an event
    /// 13:30–14:15 is laid at 14:15: with « Doses during sleep: stay silent », a dose at 14:05
    /// (the event) comes, one at 14:30 (the nap as laid) waits, and « at waking » is its end.
    #[test]
    fn the_doses_follow_a_nap_moved_past_an_event() {
        sioul_core::config::stand_ins_only();
        let _health = crate::health::health_files_held();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nsleep_on = true\nnaps_on = true\n[needs.sleep]\nbed = \"23:00\"\nwake = \"07:00\"\n\n[[needs.naps]]\nname = \"Nap\"\nat = \"14:00\"\nminutes = 30\n").unwrap();
        let days = sioul_core::needs::Days::default_path();
        let _ = std::fs::remove_file(&days);
        let silent = Attention::of(&toml::from_str::<sioul_core::config::Config>("[attention]\ndoses = [\"sleep:later\"]\n").unwrap());
        let zone = sioul_core::zone::current();
        let today = sioul_core::zone::now().date();
        let at = |h: i8, m: i8| today.at(h, m, 0, 0).to_zoned(zone.clone()).unwrap();
        let utc = |z: Zoned| z.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string();
        let calendar = sioul_core::vdir::prepare(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "zz-nap-event", "Zz nap event", None).unwrap();
        let event = calendar.join("zz-nap-event.ics");
        std::fs::write(&event, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\nUID:zz-nap-event\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Zz meeting\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(at(13, 30)), utc(at(14, 15)))).unwrap();
        let silences: Vec<bool> = [at(14, 5), at(14, 30)].iter().map(|t| doses_silent_at(&Hours::default(), &silent, t)).collect();
        let waking = waking_at(&Hours::default(), &at(14, 30));
        let _ = std::fs::remove_dir_all(&calendar);
        assert_eq!(silences, [false, true], "the event's time comes; the nap as laid waits");
        assert_eq!(waking, Some(at(14, 45).timestamp().as_second()), "« at waking »: the nap's end as laid");
    }

    /// The rule of 16 December 2026 ("make it thread-safe, avoid global
    /// states"): the dose paths read exactly what they read before the
    /// caches moved into a handle. For the same files, a fresh handle, the
    /// same handle warm (every cache hit) and another handle give the same
    /// answers, and the blocks equal those read whole with nothing kept.
    #[test]
    fn the_dose_functions_read_the_same_with_any_handle_as_with_none() {
        sioul_core::config::stand_ins_only();
        let _health = crate::health::health_files_held();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Meals set, so that the blocks hold something to compare.
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nmeals_on = true\n").unwrap();
        let (fresh, warm, other) = (Hours::default(), Hours::default(), Hours::default());
        let (first, again, elsewhere, whole) = within_a_minute(|| {
            let now = sioul_core::zone::now();
            let _ = dose_reads(&warm, &now);
            (dose_reads(&fresh, &now), dose_reads(&warm, &now), dose_reads(&other, &now), blocks_read_whole(&now))
        });
        assert_eq!(first, again, "a warm handle answers as a fresh one");
        assert_eq!(first, elsewhere, "another handle answers the same");
        assert_eq!(first.5, whole, "the blocks are those read whole, nothing kept");
        let _ = std::fs::remove_file(&health);
    }

    /// Each handle keeps its own: a clone is the same caches, another handle
    /// is not, and a value kept by one is never what another is given.
    #[test]
    fn each_handle_keeps_its_own_and_a_clone_shares_it() {
        sioul_core::config::stand_ins_only();
        let _health = crate::health::health_files_held();
        let (one, two) = (Hours::default(), Hours::default());
        assert!(one.same(&one.clone()) && !one.same(&two));
        let now = sioul_core::zone::now();
        let made = blocks(&one, &now);
        // Something only `one` could have kept, put by hand under the key `two` would ask with.
        let key = one.0.blocks.lock().unwrap().as_ref().map(|(key, _)| key.clone()).unwrap();
        let mut marked = made.clone();
        marked.night = !made.night;
        *one.0.blocks.lock().unwrap() = Some((key, marked.clone()));
        assert_eq!(blocks(&one, &now).night, marked.night, "`one` gives what it keeps");
        assert_eq!(blocks(&two, &now).night, made.night, "`two` reads for itself");
    }

    /// One handle read from many threads at once gives each the same blocks
    /// (the caches are compared under their locks, made outside them).
    #[test]
    fn one_handle_read_from_many_threads_gives_each_the_same() {
        sioul_core::config::stand_ins_only();
        let _health = crate::health::health_files_held();
        let hours = Hours::default();
        let read = within_a_minute(|| {
            let now = sioul_core::zone::now();
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    let (hours, now) = (hours.clone(), now.clone());
                    std::thread::spawn(move || (blocks(&hours, &now), slots(&hours).slots.len()))
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect::<Vec<_>>()
        });
        assert!(read.windows(2).all(|w| w[0] == w[1]), "every thread reads the same");
    }

    /// No static and no thread-local keeps what the hours read (the rules of
    /// 6 and 16 December 2026): read from the source.
    #[test]
    fn the_hours_keep_nothing_in_a_static() {
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hours.rs")).unwrap();
        let code = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        assert!(!code.contains("static KEPT") && !code.contains("thread_local!"), "a cache in a static or a thread-local");
        assert!(!code.lines().any(|l| l.trim_start().starts_with("static ")), "a static in hours.rs");
    }
}
