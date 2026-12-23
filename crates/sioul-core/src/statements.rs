// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What you say about now, in the card « Maintenant » (docs/pauses.md, "What
//! you say, and what comes first"): « Je travaille » for a length, « Temps
//! libre », « Travail fini pour aujourd'hui », and the way back to the plan.
//! The meal's own statements are `needs` (`Needs::eat_now`, `done_eating`);
//! « C'est trop » is `pause` (`start_pause`).
//!
//! One rule decides what comes first, and it is said once in the card:
//! **what you say comes before the plan; what you say last replaces what you
//! said before; a meal you start fits inside it, and what you were doing
//! comes back after it; the night and « C'est trop » come before
//! everything.** Each statement here clears what it replaces as it is
//! written, so that `quiet::mode`'s fixed order only settles two statements
//! said at once on two devices. Two exceptions keep the rule of the lengths
//! (the redesign's choice 5): « Je travaille » for an hour, two or until
//! tonight stops at a usual meal and a time for you, which show, and comes
//! back after them; « Je travaille » until the end of this time goes over
//! them. Free time over a day closed comes back to the day closed.
//!
//! Nothing stored changes shape: the same keys of `quiet.toml`, so that a
//! device on an older Sioul reads every statement as before.
//!
//! What is offered now (`offers`) is what the window's card shows and what an
//! agent may say through `say_now` (docs/mcp.md): the same function decides
//! both, so an agent never writes what the window would not offer.

use crate::areas::Time;
use crate::i18n::Translator;
use crate::needs::Kept;
use crate::pause::{self, Evening};
use crate::quiet::{self, Blocks, Mode, Overrides, Reason};
use jiff::Zoned;

/// How long « Je travaille » lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkFor {
    /// Until the time it is said in ends (`quiet::work_now_until`), midnight
    /// at the latest: it goes over a usual meal and a time for you. Stored as
    /// `work_now`.
    ThisTime,
    /// So many minutes from now: it stops at a usual meal and a time for you,
    /// which show, and comes back after them. Stored as `work_until`.
    Minutes(u32),
    /// Until the night begins (`tonight`): as `Minutes`.
    Tonight,
}

impl WorkFor {
    /// "this-time", "60", "tonight": as the window and agents name it.
    pub fn id(self) -> String {
        match self {
            WorkFor::ThisTime => "this-time".into(),
            WorkFor::Minutes(minutes) => minutes.to_string(),
            WorkFor::Tonight => "tonight".into(),
        }
    }

    /// Read back from `id`; a number of minutes from 1 to 12 hours.
    pub fn parse(word: &str) -> Option<WorkFor> {
        match word.trim() {
            "this-time" => Some(WorkFor::ThisTime),
            "tonight" => Some(WorkFor::Tonight),
            minutes => minutes.parse::<u32>().ok().filter(|m| (1..=12 * 60).contains(m)).map(WorkFor::Minutes),
        }
    }
}

/// The lengths of minutes the card offers beside the end of this time and tonight.
pub const LENGTHS: [u32; 2] = [60, 120];

/// Why a statement cannot be said now; nothing was changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotNow {
    /// « C'est trop » holds: only « Revenir » ends it.
    TooMuch,
    /// The night or a nap: they come first.
    Asleep,
    /// A meal you started goes on: « Je travaille » waits for « J'ai fini »
    /// (pressed then, it used to change nothing: the redesign's 1.4, point 1).
    Eating,
    /// Said already.
    Already,
    /// Not offered now (work's hours already, nothing to go back to…).
    NotOffered,
}

impl NotNow {
    pub fn id(self) -> &'static str {
        match self {
            NotNow::TooMuch => "too-much",
            NotNow::Asleep => "asleep",
            NotNow::Eating => "eating",
            NotNow::Already => "already",
            NotNow::NotOffered => "not-offered",
        }
    }
}

/// The way back from what you said, in the card's first row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    /// « Revenir du temps libre ».
    FreeTime,
    /// « Revenir aux heures habituelles »: « Je travaille » ends.
    UsualHours,
    /// « Reprendre le plan du jour »: the day closed today opens again.
    TodaysPlan,
}

impl Back {
    pub fn id(self) -> &'static str {
        match self {
            Back::FreeTime => "free-time",
            Back::UsualHours => "usual-hours",
            Back::TodaysPlan => "todays-plan",
        }
    }
}

/// What the card offers now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offers {
    /// « Je travaille », each length with where it ends (Unix seconds), the
    /// end of this time first; empty when it is not offered.
    pub work: Vec<(WorkFor, i64)>,
    /// A length of minutes may be said (the window offers `LENGTHS`; an agent any from 1 minute to 12 hours).
    pub lengths: bool,
    /// « Je travaille » goes over a time for you: « Je travaille, sur ce temps pour vous ».
    pub over_for_you: bool,
    /// « Temps libre ».
    pub free: bool,
    /// Said now, Free time begins when the meal you started ends (Unix seconds): « après le repas ».
    pub free_after: Option<i64>,
    /// « Travail fini pour aujourd'hui ».
    pub done: bool,
    /// The way back from what you said.
    pub back: Option<Back>,
    /// What now is for was said by you (« à votre demande »), not the plan (« comme prévu »).
    pub by_you: bool,
}

/// When the night begins next, outside the night: the end of « Je travaille jusqu'à ce soir ».
pub fn tonight(blocks: &Blocks, stamp: i64) -> Option<i64> {
    if blocks.at(stamp, &["sleep"]).is_some() {
        return None;
    }
    blocks.kept.iter().filter(|k| k.kind == "sleep" && k.start > stamp).map(|k| k.start).min()
}

/// The overrides once what « Je travaille » replaces is gone: Free time
/// ended, the day closed opened again, an earlier « Je travaille » taken away.
fn cleared(overrides: &Overrides, stamp: i64) -> Overrides {
    let mut out = overrides.clone();
    if out.free_from().is_some() {
        out.free_ended = Some(stamp);
    }
    out.rest_until = None;
    out.work_now = None;
    out.work_until = None;
    out
}

/// Whether Free time said at `since` still holds at `stamp` (the night ends it).
fn free_holds(overrides: &Overrides, blocks: &Blocks, now: &Zoned) -> bool {
    let stamp = now.timestamp().as_second();
    overrides.free_from().is_some_and(|since| pause::free_until(since, blocks, now.time_zone()) > stamp)
}

/// What the card offers now, from the overrides, Health's blocks and the
/// moment they make (`moment`, `quiet::mode` over these overrides).
pub fn offers(overrides: &Overrides, blocks: &Blocks, now: &Zoned, moment: impl Fn(&Overrides) -> Mode) -> Offers {
    let stamp = now.timestamp().as_second();
    let mode = moment(overrides);
    let eating = blocks.eating(stamp);
    let held = mode.paused() || mode.sleeps();
    let free = free_holds(overrides, blocks, now);
    let mut out = Offers {
        by_you: matches!(mode.reason, Reason::WorkNow | Reason::WorkingLate | Reason::FreeTime | Reason::DoneForTheDay | Reason::Paused) || eating.is_some(),
        ..Offers::default()
    };
    if mode.paused() {
        return out;
    }
    // The way back from the statement in force, a meal you started laid over it or not.
    let later = |at: Option<i64>| at.is_some_and(|at| at > stamp);
    out.back = if free {
        Some(Back::FreeTime)
    } else if later(overrides.work_now) || later(overrides.work_until) {
        Some(Back::UsualHours)
    } else if later(overrides.rest_until) && overrides.closed_today(now) {
        Some(Back::TodaysPlan)
    } else {
        None
    };
    if held {
        return out;
    }
    out.free = !free;
    out.free_after = eating.map(|k| k.end);
    out.done = eating.is_none()
        && !free
        && mode.reason != Reason::DoneForTheDay
        && (mode.time.works() || matches!(mode.time, Time::Admin | Time::Several(_)) || matches!(mode.reason, Reason::WorkNow | Reason::WorkingLate | Reason::Extended));
    if eating.is_some() {
        return out;
    }
    // « Je travaille »: what now would be once what it replaces is gone.
    let after = moment(&cleared(overrides, stamp));
    if after.quiet && !after.sleeps() && !after.paused() {
        if let Some(end) = quiet::work_now_until(&after, now) {
            out.work.push((WorkFor::ThisTime, end));
        }
        out.over_for_you = after.reason == Reason::ForYou;
        // A usual meal or a time for you holds: a length would wait behind it, and change nothing now.
        out.lengths = !(after.time == Time::Meals || after.reason == Reason::ForYou);
        if out.lengths {
            // Each end once; none past the night's start, which comes first.
            let night = tonight(blocks, stamp);
            for minutes in LENGTHS {
                let end = stamp + i64::from(minutes) * 60;
                if !out.work.iter().any(|(_, e)| *e == end) && night.is_none_or(|night| end < night) {
                    out.work.push((WorkFor::Minutes(minutes), end));
                }
            }
            if let Some(night) = night.filter(|night| !out.work.iter().any(|(_, e)| e == night)) {
                out.work.push((WorkFor::Tonight, night));
            }
        }
    } else if free && !after.quiet {
        // Free time in work's hours: « Je travaille » ends it, and the hours say until when.
        if let Some(end) = after.until.as_ref().map(|u| u.timestamp().as_second()) {
            out.work.push((WorkFor::ThisTime, end));
        }
    }
    out
}

/// « Je travaille » for `length`, said at `now` (`evening`: today's hours and
/// Health's blocks, for Free time's end of work, `moves` as its setting
/// says): Free time ends as coming back from it does (its working time
/// counted, the end of work moved), a day closed opens again, an earlier
/// « Je travaille » is replaced. Not while a meal you started goes on, nor
/// asleep, nor during « C'est trop »; only the lengths the card offers now
/// (any number of minutes from 1 to 12 hours when lengths are). Answers the
/// end of work Free time moved, to say as coming back says it.
pub fn say_work(overrides: &mut Overrides, length: WorkFor, evening: &Evening, moves: bool, now: &Zoned, moment: impl Fn(&Overrides) -> Mode) -> Result<Option<i64>, NotNow> {
    let stamp = now.timestamp().as_second();
    let mode = moment(overrides);
    if mode.paused() {
        return Err(NotNow::TooMuch);
    }
    if mode.sleeps() {
        return Err(NotNow::Asleep);
    }
    if evening.blocks.eating(stamp).is_some() {
        return Err(NotNow::Eating);
    }
    let offered = offers(overrides, evening.blocks, now, &moment);
    let end = match length {
        WorkFor::Minutes(minutes) if offered.lengths && (1..=12 * 60).contains(&minutes) => stamp + i64::from(minutes) * 60,
        other => offered.work.iter().find(|(l, _)| *l == other).map(|(_, end)| *end).ok_or(NotNow::NotOffered)?,
    };
    let quiet_after = moment(&cleared(overrides, stamp)).quiet;
    let moved = if overrides.free_from().is_some() { pause::end_free(overrides, evening, now, moves) } else { None };
    overrides.rest_until = None;
    match length {
        // Work's hours once Free time ended: they carry it, nothing to keep.
        WorkFor::ThisTime if !quiet_after => {
            overrides.work_now = None;
            overrides.work_until = None;
        }
        WorkFor::ThisTime => {
            overrides.work_now = Some(end);
            overrides.work_until = None;
        }
        _ => {
            overrides.work_until = Some(end);
            overrides.work_now = None;
        }
    }
    Ok(moved)
}

/// « Temps libre » said at `now`: what you said before ends (`pause::start_free`).
/// While a meal you started goes on, it begins when the meal ends: that end
/// is answered, for « après le repas ».
pub fn say_free(overrides: &mut Overrides, blocks: &Blocks, now: &Zoned, moment: impl Fn(&Overrides) -> Mode) -> Result<Option<i64>, NotNow> {
    let stamp = now.timestamp().as_second();
    let mode = moment(overrides);
    if mode.paused() {
        return Err(NotNow::TooMuch);
    }
    if mode.sleeps() {
        return Err(NotNow::Asleep);
    }
    if free_holds(overrides, blocks, now) {
        return Err(NotNow::Already);
    }
    pause::start_free(overrides, stamp);
    Ok(blocks.eating(stamp).map(|k| k.end))
}

/// « Travail fini pour aujourd'hui » said at `now`, as an agent says it (the
/// window's goes through the day's review, then `pause::close_day`): leisure
/// until work comes back (`back`, Unix seconds); « Je travaille » ends.
pub fn say_done(overrides: &mut Overrides, blocks: &Blocks, back: i64, now: &Zoned, moment: impl Fn(&Overrides) -> Mode) -> Result<(), NotNow> {
    let offered = offers(overrides, blocks, now, &moment);
    if moment(overrides).paused() {
        return Err(NotNow::TooMuch);
    }
    if !offered.done {
        return Err(if moment(overrides).reason == Reason::DoneForTheDay { NotNow::Already } else { NotNow::NotOffered });
    }
    pause::close_day(overrides, back, now.timestamp().as_second());
    Ok(())
}

/// « Revenir aux heures habituelles » or « Reprendre le plan du jour »: what
/// you said of work ends, the hours as usual.
pub fn back_to_plan(overrides: &mut Overrides) {
    overrides.work_until = None;
    overrides.rest_until = None;
    overrides.work_now = None;
}

// ---------------------------------------------------------------- the bar's line

/// What now is for in a few words, for the bar's door (the redesign's 2.1):
/// `short`, never cut, and `then`, the same with the meal, nap or night that
/// begins where this time ends ("Work until 12:30, then lunch"); `kind`
/// names the time for its icon.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub short: String,
    pub then: String,
    pub kind: &'static str,
}

/// The kind of time `mode` is, as the bar names it.
pub fn kind_of(mode: &Mode) -> &'static str {
    match mode.reason {
        Reason::Paused => "hold",
        Reason::FreeTime => "free",
        Reason::Meal => "meal",
        Reason::Nap => "nap",
        Reason::Sleep | Reason::WindingDown => "night",
        Reason::ForYou => "for-you",
        Reason::TimeOff => "time-off",
        Reason::AdminTime => "admin",
        Reason::HouseholdTime => "household",
        Reason::Evening | Reason::DayOff | Reason::DoneForTheDay => "leisure",
        Reason::NoHours => "any",
        Reason::Working if mode.time == Time::Admin => "admin",
        Reason::Working | Reason::WorkingLate | Reason::WorkNow | Reason::Extended => "work",
    }
}

/// The bar's line for `mode` at `now`: `name` says a meal's name (the
/// person's own in the window, the usual one for agents).
pub fn line(tr: &Translator, mode: &Mode, blocks: &Blocks, now: &Zoned, name: &dyn Fn(&Kept) -> String) -> Line {
    let kind = kind_of(mode);
    let until = mode.until.as_ref().map(|u| quiet::until_text(tr, u, now)).unwrap_or_default();
    let mut args = crate::i18n::args();
    args.set("until", until.clone());
    args.set("label", if mode.label.trim().is_empty() { "none".to_string() } else { mode.label.trim().to_string() });
    let short = match kind {
        // Free time has no end to watch (GP4); « C'est trop » none either; no hours: now.
        "free" | "hold" | "any" => tr.text(&format!("now-short-{kind}"), None),
        _ if until.is_empty() => tr.text(&format!("now-short-{kind}-open"), Some(&args)),
        _ => tr.text(&format!("now-short-{kind}"), Some(&args)),
    };
    // The need that begins where this time ends, when this time is not that need already.
    let need = mode.until.as_ref().and_then(|u| blocks.need_from(u.timestamp().as_second())).filter(|k| match k.kind {
        "meal" => kind != "meal",
        "nap" => kind != "nap",
        _ => kind != "night" && kind != "nap",
    });
    let then = match need {
        Some(k) => {
            let words = match k.kind {
                "meal" => lower_first(&name(k)),
                "nap" => tr.text("now-need-nap", None),
                _ => tr.text("now-need-night", None),
            };
            let mut args = crate::i18n::args();
            args.set("line", short.clone());
            args.set("need", words);
            tr.text("now-then", Some(&args))
        }
        None => short.clone(),
    };
    Line { short, then, kind }
}

/// "Lunch" → "lunch", inside a sentence.
fn lower_first(text: &str) -> String {
    let mut chars = text.trim().chars();
    chars.next().map(|first| first.to_lowercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
#[path = "statements_tests.rs"]
mod tests;
