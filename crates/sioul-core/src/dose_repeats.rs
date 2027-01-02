//! A dose reminded again until it is answered (docs/health.md, "Medicines").
//!
//! Once a dose's first reminder is known shown on any device, and while the
//! dose is open, it is reminded again every `repeat` minutes (15, 30, or
//! never: `medicine_extras`), counted from that first reminder: the same
//! clock on every device, since the first reminder's moment travels with the
//! doses' state. A repeat is never a first reminder: it says when the dose
//! was first reminded and that it is not marked yet; it never wakes anyone,
//! and it writes nothing that is shared.
//!
//! `decide` is the whole rule, pure. Each device remembers its own last
//! repeat of each dose in a file of its own, never shared
//! (`$XDG_STATE_HOME/sioul/dose-repeats.toml`), so that a slot is tried once
//! on it; lost, the device repeats one slot early at most.

use crate::dose_reminders::DoseReminders;
use crate::doses::{Answered, DoseRecords};
use crate::health::{Dose, Health, HealthState, REMIND_LATE};
use jiff::{Span, Zoned};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How long after it fell due a dose is still reminded again: twelve hours,
/// the span the Porch keeps a dose in view.
pub const CEILING: i64 = 12 * 3600;

/// When a dose's notice goes by itself, unanswered (Unix seconds): twelve
/// hours after it was `shown` on this device, or after the dose fell `due` if
/// that is later (its meal moved after its reminder). Sleep, a pause or a wait
/// for the others' news may hold a reminder for most of twelve hours: counted
/// from the dose's time, its notice would go minutes after waking.
pub fn notice_ends(due: i64, shown: i64) -> i64 {
    due.max(shown) + CEILING
}

/// The local file's name, in the state folder.
pub const FILE: &str = "dose-repeats.toml";

/// How long a dose's last repeat is remembered: two days.
pub const KEPT: i64 = 2 * 86_400;

/// How far around now a dose is looked for by its key (`of_key`): the
/// ceiling, and a day and a half more each way for a take its meal moved. As
/// far back as a dose may be reminded again, so that no notice of one marked
/// or gone outlasts it (`answered_lately`, `reminded_lately`).
pub const AROUND: i64 = CEILING + 36 * 3600;

/// What to do about one dose now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Nothing before this moment (Unix seconds): the next slot, or the
    /// moment a held repeat may go (`held`).
    Wait(i64),
    /// Remind it again now, in a repeat's words; then note it (`Repeats::note`).
    Repeat,
    /// No repeat again, and why.
    Over(Stop),
}

/// Why a dose is not reminded again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// Marked taken, said not taken, or its answers differ (asked on the
    /// Porch), on any device read here: a notice of it still shown is taken away.
    Answered,
    /// The next dose of the same medicine fell due: that one is reminded, as
    /// a first; this one's notice is taken away once it is (`next_told`).
    NextDose,
    /// Twelve hours after it fell due, or after it may be taken (`Look::from`).
    Ceiling,
    /// Its medicine is never reminded again (`repeat` 0).
    Off,
    /// Its medicine is paused or taken out, or the dose left the schedule.
    Gone,
}

/// Whether the dose is reminded again at `now` (all times Unix seconds):
///
/// - `first`: when its first reminder was shown, on any device (`first_shown`);
///   none, it is never repeated: there is nothing to repeat;
/// - `every`: its medicine's minutes between two reminders, 0 for never;
/// - `last_here`: this device's last repeat of it (`Repeats::last`), 0 for none;
/// - `due`: when it fell due; `next_due`: when the next dose of the same
///   medicine falls due, if one is known;
/// - `answered`: it is no longer open; `in_schedule`: its medicine still has it.
///
/// The slots are `first + n × every`: the one `now` is in is tried once
/// (`last_here` before it), late if need be (the device was asleep, or
/// closed), and the ones passed over meanwhile are not made up for. A dose
/// whose meal moved later after its reminder is not asked for before its new
/// time: it waits for the later of its next repeat and `due`. A repeat made
/// away from its slot's start (at `due`, at waking, late) never has the next
/// one on its heels: see `slot_after`.
#[allow(clippy::too_many_arguments)]
pub fn decide(first: Option<i64>, every: u32, last_here: i64, due: i64, next_due: Option<i64>, answered: bool, in_schedule: bool, now: i64) -> Decision {
    if answered {
        return Decision::Over(Stop::Answered);
    }
    if !in_schedule {
        return Decision::Over(Stop::Gone);
    }
    if every == 0 {
        return Decision::Over(Stop::Off);
    }
    if next_due.is_some_and(|next| next <= now) {
        return Decision::Over(Stop::NextDose);
    }
    let end = due + CEILING;
    if now >= end {
        return Decision::Over(Stop::Ceiling);
    }
    // Never known shown: no repeat; looked at again when the first reminder may have been.
    let Some(first) = first else { return Decision::Wait(end) };
    let step = i64::from(every) * 60;
    let passed = (now - first).div_euclid(step);
    if passed < 1 {
        return Decision::Wait((first + step).max(due));
    }
    // Repeated in this slot, or so late in the one before that this one is passed over. A repeat noted
    // more than an interval ahead is a clock's that was set back since: it holds none of those to come.
    let next = slot_after(first, step, last_here);
    if last_here > first && last_here <= now + step && next > now {
        return Decision::Wait(next.max(due));
    }
    if now < due {
        return Decision::Wait(due);
    }
    Decision::Repeat
}

/// The slot a dose repeated at `repeated` is repeated at next: the one after it, or, when that one
/// comes less than half of `step` later, the one after that. The slots are counted from the first
/// reminder, while a repeat may go at another moment (when the dose may be taken, at waking, an
/// alarm delivered late): the same dose would ring twice within a minute. Never later than one
/// step and a half on.
fn slot_after(first: i64, step: i64, repeated: i64) -> i64 {
    let next = first + ((repeated - first).div_euclid(step) + 1) * step;
    if next - repeated < step / 2 { next + step } else { next }
}

/// `decision` while the person sleeps (a night or a nap as lived) or a pause
/// holds the doses, until `until` (Unix seconds; none: neither): a repeat
/// waits for it, whatever « Doses during sleep » says, since that setting is
/// about the first reminder and a repeat never wakes anyone. Whatever ends
/// the repeats still ends them.
pub fn held(decision: Decision, until: Option<i64>) -> Decision {
    match (decision, until) {
        (Decision::Repeat, Some(until)) => Decision::Wait(until),
        (Decision::Wait(at), Some(until)) => Decision::Wait(at.max(until)),
        (other, _) => other,
    }
}

/// When a phone's alarm looks at a dose again after `decision` at `now`: a
/// wait's moment, never further than `most` seconds on, so that a mark made
/// on another device takes the notice away within that time; after a repeat,
/// its next slot, the same way; 0 when the repeats are over.
pub fn again_at(decision: Decision, first: Option<i64>, every: u32, now: i64, most: i64) -> i64 {
    match decision {
        Decision::Wait(at) => at.min(now + most),
        Decision::Repeat => match (first, every) {
            (Some(first), 1..) => slot_after(first, i64::from(every) * 60, now).min(now + most),
            _ => now + most,
        },
        Decision::Over(_) => 0,
    }
}

/// The time a reminded dose is listed at for a phone's alarm clock, Unix seconds; none: not
/// listed. Waiting: the repeat waited for. Its repeat due now and not tried on this device yet:
/// that repeat's own time, already past, never the one after it, nor before `due`, when the dose
/// falls due (its meal moved later). An alarm armed for it that
/// Android delivers late is then kept as it is (`DoseAlarms.Plan`: same key, same time), where a
/// list at the following repeat would move it on at every hand, so that it might never ring; with
/// no alarm armed, it is armed for that past time and rings at once. Its answer notes the repeat
/// tried (`Repeats::note`), and the next hand lists the one after. One never reminded again but for
/// the time it may be taken (`look`) is listed by the half hour from there, as a repeat would be.
pub fn listed_at(decision: Decision, first: Option<i64>, every: u32, due: i64, now: i64) -> Option<i64> {
    match (decision, first, every) {
        (Decision::Over(_), _, _) => None,
        (Decision::Repeat, Some(first), 1..) if now >= first => {
            let step = i64::from(every) * 60;
            Some((first + (now - first).div_euclid(step) * step).max(due))
        }
        (Decision::Repeat, _, 0) => Some(due + (now - due).max(0).div_euclid(1800) * 1800),
        _ => Some(again_at(decision, first, every, now, i64::MAX / 2)).filter(|at| *at > now),
    }
}

/// When the first reminder of the dose `key` was shown, on any device read
/// here: as the doses' state says (`HealthState::reminded`, which travels,
/// while that reminder stands), else the earliest a device recorded shown
/// (`dose_reminders`). None: not known shown anywhere.
pub fn first_shown(key: &str, state: &HealthState, reminders: Option<&DoseReminders>) -> Option<i64> {
    if state.reminded_now(key) {
        return state.reminded.get(key).copied();
    }
    reminders.and_then(|all| all.dose.get(key)).and_then(|devices| devices.values().map(|tried| tried.shown).filter(|shown| *shown > 0).min())
}

/// One dose and what to do about it now (`of_key`, `reminded_around`, `reminded_open_around`).
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub dose: Dose,
    /// When its first reminder was shown; none: never known shown.
    pub first: Option<i64>,
    /// Its medicine's minutes between two reminders.
    pub every: u32,
    /// When its repeats begin, and the twelve hours they last: when it falls due; or, for a medicine
    /// taken every few hours whose last take was said after this reminder, when it may be taken.
    pub from: i64,
    pub decision: Decision,
}

fn look(dose: Dose, all: &[Dose], state: &HealthState, records: &DoseRecords, reminders: Option<&DoseReminders>, memory: &Repeats, health: &Health, now: i64) -> Look {
    let due = dose.at.timestamp().as_second();
    let next_due = all.iter().filter(|d| d.medicine == dose.medicine && d.key != dose.key).map(|d| d.at.timestamp().as_second()).filter(|at| *at > due).min();
    let answered = !matches!(crate::doses::answered(&dose.key, state, records), Answered::Open);
    let first = first_shown(&dose.key, state, reminders);
    let every = health.extras.repeat_of(&dose.medicine);
    let last_here = memory.last(&dose.key);
    // An earlier dose taken late, for a medicine taken every few hours: no sooner than its interval,
    // and the twelve hours count from there, or they would end before the dose may be taken.
    let last = state.taken.iter().filter(|(key, at)| **at <= now && key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == dose.medicine)).map(|(_, at)| *at).max();
    let allowed = last.zip(health.step_of(&dose.key)).map(|(at, step)| at + step).filter(|at| first.is_some_and(|first| *at > first));
    let from = allowed.map_or(due, |at| at.max(due));
    let decision = match allowed.zip(first) {
        // Never reminded again: its first reminder came half an hour or more before it may be taken,
        // too early to be of use; once then.
        Some((at, first)) if every == 0 && at >= first + REMIND_LATE => match decide(Some(first), 1, 0, from, next_due, answered, true, now) {
            Decision::Repeat if last_here >= from => Decision::Over(Stop::Off),
            other => other,
        },
        _ => decide(first, every, last_here, from, next_due, answered, true, now),
    };
    Look { dose, first, every, from, decision }
}

fn around(health: &Health, now: &Zoned) -> Vec<Dose> {
    let (Ok(start), Ok(end)) = (now.checked_sub(Span::new().seconds(AROUND)), now.checked_add(Span::new().seconds(AROUND))) else { return Vec::new() };
    health.doses(&start, &end)
}

/// What to do now about the dose `key`, as a phone's alarm asks for the one
/// dose it rings for: the dose as the health file has it (`health`, the
/// medicines' settings and the days' meals attached), and its decision.
/// None: the schedule no longer has it (`Stop::Gone`: its medicine paused or
/// taken out, its take changed).
pub fn of_key(key: &str, health: &Health, state: &HealthState, records: &DoseRecords, reminders: Option<&DoseReminders>, memory: &Repeats, now: &Zoned) -> Option<Look> {
    let all = around(health, now);
    let dose = all.iter().find(|d| d.key == key)?.clone();
    Some(look(dose, &all, state, records, reminders, memory, health, now.timestamp().as_second()))
}

/// Whether a later dose of `dose`'s medicine, already due at `now`, was
/// reminded or answered: the notice of `dose` may then go (`Stop::NextDose`).
/// Due and neither, it is held (« Doses during sleep », a wait for the other
/// devices' news), and the notice of `dose` is the only word of the medicine.
pub fn next_told(dose: &Dose, health: &Health, state: &HealthState, records: &DoseRecords, reminders: Option<&DoseReminders>, now: &Zoned) -> bool {
    around(health, now)
        .iter()
        .filter(|d| d.medicine == dose.medicine && d.at > dose.at && d.at <= *now)
        .any(|d| first_shown(&d.key, state, reminders).is_some() || !matches!(crate::doses::answered(&d.key, state, records), Answered::Open))
}

/// Whether the dose `key` was due within `AROUND` before `now` or later.
fn due_lately(key: &str, now: i64) -> bool {
    key.rsplit_once('@').and_then(|(_, due)| due.parse::<i64>().ok()).is_some_and(|due| due > now - AROUND)
}

/// The doses marked taken or said not taken that may still show a notice on a phone, each with
/// when it was last reminded (0 never): due since as far back as one may be reminded again.
pub fn answered_lately(state: &HealthState, now: i64) -> Vec<(String, i64)> {
    state.taken.keys().chain(state.not_taken.keys()).filter(|key| due_lately(key, now)).map(|key| (key.clone(), state.reminded.get(key).copied().unwrap_or(0))).collect()
}

/// The doses reminded, neither marked nor said not taken, that may still show a notice, as far
/// back, each with when it was; never one whose reminder a hand took away already.
pub fn reminded_lately(state: &HealthState, now: i64) -> Vec<(String, i64)> {
    let open = |key: &String| !state.taken.contains_key(key) && !state.not_taken.contains_key(key);
    state.reminded.iter().filter(|(key, at)| now - **at < AROUND && due_lately(key, now) && open(key) && state.taken_away.get(*key) != Some(*at)).map(|(key, at)| (key.clone(), *at)).collect()
}

/// Every dose whose first reminder is known shown and that fell due within
/// the last twelve hours and a day and a half, each with its decision at
/// `now`: what a computer's minute goes through after its first reminders.
/// `Repeat`: remind it again, once, then `Repeats::note`. `Over` for
/// `Stop::Answered`, or `Stop::NextDose` once `next_told`: take away a notice
/// of it still shown. Those past the ceiling are listed as `Over(Stop::Ceiling)`.
pub fn reminded_around(health: &Health, state: &HealthState, records: &DoseRecords, reminders: Option<&DoseReminders>, memory: &Repeats, now: &Zoned) -> Vec<Look> {
    let all = around(health, now);
    let stamp = now.timestamp().as_second();
    all.iter().filter(|d| d.at.timestamp().as_second() <= stamp).map(|d| look(d.clone(), &all, state, records, reminders, memory, health, stamp)).filter(|l| l.first.is_some()).collect()
}

/// `reminded_around` without its "already due" filter: every dose whose
/// first reminder is known shown, those that fell due as there and those
/// reminded and due later too (within the next day and a half and twelve
/// hours: a take whose meal was moved later after its reminder, or one
/// another device reminded before it heard of the move), each with its
/// decision at `now`. What a phone lists to keep its alarms: a dose left out
/// of that list has its alarm cancelled, so one reminded and due later must
/// be in it, at the later of its next repeat and its new time (`decide`), as
/// `of_key` says of it.
pub fn reminded_open_around(health: &Health, state: &HealthState, records: &DoseRecords, reminders: Option<&DoseReminders>, memory: &Repeats, now: &Zoned) -> Vec<Look> {
    let all = around(health, now);
    let stamp = now.timestamp().as_second();
    all.iter().map(|d| look(d.clone(), &all, state, records, reminders, memory, health, stamp)).filter(|l| l.first.is_some()).collect()
}

/// A repeat's body: « 08:00 · reminded at 08:00, not marked yet. » where
/// nothing leaves a doubt (`doubt` empty); else the dose's time, the doubt
/// as a reminder says it (« Sioul can't tell whether it was taken: … »),
/// then « Reminded at 08:00. ». `time` and `first` are the dose's time and
/// its first reminder's, as the clock says them.
pub fn body(tr: &crate::i18n::Translator, time: &str, first: &str, doubt: &str) -> String {
    let mut args = crate::i18n::args();
    args.set("first", first.to_string());
    if doubt.trim().is_empty() {
        let said = tr.text("dose-repeat-body", Some(&args));
        let mut letters = said.chars();
        let lowered: String = letters.next().map(|c| c.to_lowercase().chain(letters).collect()).unwrap_or_default();
        return format!("{time} · {lowered}");
    }
    format!("{time}. {} {}", doubt.trim(), tr.text("dose-repeat-first", Some(&args)))
}

/// A repeat tried by this process whose note could not be written.
#[derive(Debug, Clone, Copy)]
struct Unwritten {
    at: i64,
    /// What the file said of the dose then (0: nothing): this note stands while the file says that
    /// still, also when that is later (a clock set back since); another word was written after it.
    over: i64,
}

/// The repeats tried by this process whose note could not be written (a full
/// disk), by file: `Repeats::load` sets them over what the file says, so that a
/// slot is tried once all the same, not at every minute.
static UNWRITTEN: std::sync::Mutex<BTreeMap<PathBuf, BTreeMap<String, Unwritten>>> = std::sync::Mutex::new(BTreeMap::new());

/// This device's last repeat of each dose, by the dose's key (Unix seconds).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Repeats {
    #[serde(default)]
    pub last: BTreeMap<String, i64>,
}

impl Repeats {
    /// `$XDG_STATE_HOME/sioul/dose-repeats.toml`: this device's own, never shared.
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join(FILE)
    }

    /// The file as it reads; none there, or one that does not read: nothing
    /// remembered, and each dose's current slot is tried once more. With
    /// those this process tried and could not write.
    pub fn load(path: &Path) -> Repeats {
        let mut all = Repeats::written(path);
        let unwritten = UNWRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (key, mine) in unwritten.get(path).into_iter().flatten() {
            let said = all.last(key);
            all.last.insert(key.clone(), if said == mine.over { mine.at } else { said.max(mine.at) });
        }
        all
    }

    /// The file alone, as it reads.
    fn written(path: &Path) -> Repeats {
        crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    /// This device's last repeat of `key`; 0 for none.
    pub fn last(&self, key: &str) -> i64 {
        self.last.get(key).copied().unwrap_or(0)
    }

    /// A repeat of `key` tried at `now`, shown or not, written at `path`
    /// under its lock: its slot is not tried again. Entries two days old go.
    /// Not written: kept in this process's memory until a write goes through.
    pub fn note(path: &Path, key: &str, now: i64) -> Result<(), String> {
        let over = Repeats::written(path).last(key);
        let written = Repeats::write(path, key, now);
        let mut unwritten = UNWRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match &written {
            // The write held them too (`load`).
            Ok(()) => {
                unwritten.remove(path);
            }
            Err(_) => {
                let kept = unwritten.entry(path.to_path_buf()).or_default();
                kept.insert(key.to_string(), Unwritten { at: now, over });
                kept.retain(|_, mine| mine.at > now - KEPT);
            }
        }
        written
    }

    fn write(path: &Path, key: &str, now: i64) -> Result<(), String> {
        crate::filelock::with_lock(path, || {
            let mut all = Repeats::load(path);
            all.last.insert(key.to_string(), now);
            all.last.retain(|_, at| *at > now - KEPT);
            let text = toml::to_string(&all).map_err(|e| e.to_string())?;
            if let Some(parent) = path.parent() {
                crate::files::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            crate::filelock::replace(path, text.as_bytes()).map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
#[path = "dose_repeats_tests.rs"]
mod tests;
