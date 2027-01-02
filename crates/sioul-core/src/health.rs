// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Health and well-being: prescriptions, when to fetch their medicines and
//! when to renew them; medicines and when to take them; a pause to move during
//! long focus; a daily limit on chats. Sent nowhere, except sealed to your
//! other devices when you share with them (docs/database.md).
//!
//! Nothing here counts what was missed. A dose not marked taken is simply not
//! marked; the next one comes as planned. Two kinds of medicines: those taken
//! at set times of the day keep their times (being ready for something);
//! those taken every few hours keep the hours between two doses, which the
//! body (the liver, the kidneys) needs to clear one before the next: each dose
//! taken, early or late, sets the next one that many hours after it.

#[allow(unused_imports)]
use crate::files::Probe as _;
use jiff::civil::{Date, Time};
use jiff::{Span, Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Everything the health page keeps: `$XDG_DATA_HOME/sioul/health.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Health {
    #[serde(rename = "prescription", default)]
    pub prescriptions: Vec<Prescription>,
    #[serde(rename = "medicine", default)]
    pub medicines: Vec<Medicine>,
    #[serde(default)]
    pub movement: Movement,
    #[serde(default)]
    pub chats: ChatLimit,
    /// Where the pharmacy and the renewals go as tasks: a list on your server
    /// ("account/id"), so your phone has them; "" for your usual list.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub errands_list: String,
    // `watch_folder` and `watch_offers`, which Sioul wrote until 8 October 2026
    // (a Garmin watch's files, taken out: docs/health.md), are read and left
    // aside (`RETIRED`); any other key it does not know is kept (`other`).
    /// Meals, naps and the night: times kept free, set first (`needs`).
    #[serde(default)]
    pub needs: crate::needs::Needs,
    /// Medicines you took out in Sioul, by id, and when (Unix seconds); kept
    /// a week (`mark_removed`). Their marks travel with the file: the
    /// sharing takes such a removal everywhere, never held as a file emptied
    /// by a device or a hand (the check of 1b6795e, H5). An older Sioul
    /// leaves the table aside, as any key it does not know.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub removed: BTreeMap<String, i64>,
    /// What a later version writes at the file's top, kept as it is and
    /// written back unchanged (TODO, "An older Sioul drops the new fields"),
    /// as `needs::DayBlock::other`: this version's writes never drop it. The
    /// watch's old keys (`RETIRED`) leave at the first read.
    #[serde(flatten)]
    pub other: toml::Table,
    /// The medicines' settings kept beside this file (`medicine_extras`),
    /// attached by whoever read both (`with_meals`): never part of this
    /// file, never compared. Unset (`Health::read` alone): no take follows a
    /// meal, every dose falls due at its clock time.
    #[serde(skip)]
    pub extras: crate::dosemeals::Beside<crate::medicine_extras::Extras>,
    /// The meals of the days around now as each day has them
    /// (`dosemeals::laid_around`), attached with `extras`: what a take tied
    /// to a meal falls due by. Never part of this file, never compared.
    #[serde(skip)]
    pub laid: crate::dosemeals::Beside<crate::dosemeals::MealsLaid>,
}

/// Keys Sioul wrote at the health file's top and no longer reads: a Garmin
/// watch's folder and offers, until 8 October 2026 (docs/health.md). Read
/// and left aside, never kept among a later version's (`Health::other`).
const RETIRED: [&str; 2] = ["watch_folder", "watch_offers"];

/// A prescription: what it is for, who wrote it, until when it is valid,
/// and how often the pharmacy gives its medicines.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Prescription {
    pub id: String,
    /// "Vitamin D 1000 IU".
    pub title: String,
    #[serde(default)]
    pub prescriber: String,
    /// Its last valid day: renewed before it.
    #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    /// The pharmacy gives this many days at a time (28, 30, 90).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refill_days: Option<u32>,
    /// The last time it was fetched at the pharmacy.
    #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
    pub last_refill: Option<Date>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Its scanned paper, by its id in the wallet (`papers::Paper::id`): its
    /// form chooses it, its line opens it. "" none. It stays on the device
    /// that tied it (the sharing's `HEALTH_RULES`): a Sioul before it
    /// (0.1.0, c16b0c4f) writes this file without it at every dose marked,
    /// and its prescriptions, sent whole, would untie it everywhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub paper: String,
    /// What a later version writes in a prescription (a pharmacy, say), kept
    /// as it is and written back by this version's writes (data-loss brief
    /// 8a), as `papers::Paper`'s.
    #[serde(flatten)]
    pub other: crate::later::Later,
}

/// A medicine to take, and when.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Medicine {
    pub id: String,
    /// Its brand name, or your own word for it: what reminders say. Never
    /// empty once saved (its generic name stands in), as Sioul 0.0.3 reads it.
    pub name: String,
    /// "1000 IU", "1 tablet".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dose: String,
    pub schedule: Schedule,
    /// The prescription it comes with, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescription: Option<String>,
    /// The last day it is taken; none for as long as it goes.
    #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    /// Stopped for now: no reminder.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
    /// The generic name of its molecule, as typed (the INN, "levothyroxine"):
    /// what a doctor or a pharmacist reads, whatever the brand. Written only
    /// when given; Sioul 0.0.3 drops it at its next save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub generic: String,
    /// Its strength ("75 µg", "500 mg per tablet"), apart from a take's
    /// amount ("1 tablet"). Written only when given, as `generic`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub strength: String,
    /// The day it was first taken, when known: how long it has been taken.
    /// Written only when given, as `generic`.
    #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
    pub since: Option<Date>,
    /// What a later version writes in a medicine, kept as it is and written
    /// back by this version's writes, as `Prescription::other`.
    #[serde(flatten)]
    pub other: crate::later::Later,
}

/// When a medicine is taken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "every", rename_all = "kebab-case")]
pub enum Schedule {
    /// At these times each day: "12:00", "18:00", each a take.
    Day {
        times: Vec<String>,
        /// Each take's own amount, by its time ("20:00" = "2 tablets"), only
        /// when the takes' amounts differ: then it holds every take's, and the
        /// medicine's `dose` holds them all in one line for an older Sioul,
        /// which reads the times alone (`Medicine::set_takes`). Empty: every
        /// take is the medicine's `dose`, and the file reads as before.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        amounts: BTreeMap<String, String>,
    },
    /// Every `days` days at `time`, counted from `from` ("every other day from tomorrow").
    Days {
        days: u32,
        time: String,
        #[serde(deserialize_with = "crate::budget::dates::required")]
        from: Date,
    },
    /// Every `hours` hours from `from`, Unix seconds ("every 6 hours from now"):
    /// each dose taken sets the next one that many hours after it (`Health::taken_at`).
    Hours { hours: u32, from: i64 },
}

/// "18:00" → 18:00.
fn time_of(text: &str) -> Option<Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    Time::new(hour.trim().parse().ok()?, minute.trim().parse().ok()?, 0, 0).ok()
}

/// "8:00" → "08:00": a take's time as `amounts` keys it; none when it does not read.
pub fn hhmm(text: &str) -> Option<String> {
    time_of(text).map(|t| format!("{:02}:{:02}", t.hour(), t.minute()))
}

impl Schedule {
    /// The doses from `start` (included) to `end` (excluded), in order.
    pub fn doses(&self, start: &Zoned, end: &Zoned) -> Vec<Zoned> {
        self.timed(start, end).into_iter().map(|(at, _)| at).collect()
    }

    /// The same, each with the time of day it is set for, at set times each
    /// day (its take: a change of hour can move the dose itself, 02:30 to
    /// 03:30); none for the others.
    fn timed(&self, start: &Zoned, end: &Zoned) -> Vec<(Zoned, Option<Time>)> {
        let zone = start.time_zone().clone();
        let mut out = Vec::new();
        match self {
            Schedule::Day { times, .. } => {
                let mut times: Vec<Time> = times.iter().filter_map(|t| time_of(t)).collect();
                times.sort();
                let mut day = start.date();
                while day <= end.date() {
                    for time in &times {
                        if let Ok(at) = day.to_datetime(*time).to_zoned(zone.clone())
                            && &at >= start
                            && &at < end
                        {
                            out.push((at, Some(*time)));
                        }
                    }
                    let Ok(next) = day.tomorrow() else { break };
                    day = next;
                }
            }
            Schedule::Days { days, time, from } => {
                let (Some(time), true) = (time_of(time), *days > 0) else { return out };
                let mut day = *from;
                // The first turn on or after the start.
                if day < start.date()
                    && let Ok(behind) = start.date().since(day)
                {
                    let turns = i64::from(behind.get_days()) / i64::from(*days);
                    day = day.checked_add(Span::new().days(turns * i64::from(*days))).unwrap_or(day);
                }
                while day <= end.date() {
                    if let Ok(at) = day.to_datetime(time).to_zoned(zone.clone())
                        && &at >= start
                        && &at < end
                    {
                        out.push((at, None));
                    }
                    let Ok(next) = day.checked_add(Span::new().days(i64::from(*days))) else { break };
                    day = next;
                }
            }
            Schedule::Hours { hours, from } => {
                if *hours == 0 {
                    return out;
                }
                let step = i64::from(*hours) * 3600;
                let first = start.timestamp().as_second();
                let mut at = *from;
                if at < first {
                    at += (first - at + step - 1) / step * step;
                }
                while at < end.timestamp().as_second() {
                    if let Ok(t) = Timestamp::from_second(at) {
                        out.push((t.to_zoned(zone.clone()), None));
                    }
                    at += step;
                }
            }
        }
        out
    }
}

/// A take of a medicine at set times each day: its time ("08:00") and its
/// amount ("1 tablet"; "" when none is said).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
    pub time: String,
    #[serde(default)]
    pub amount: String,
}

/// A medicine's times or amounts changed in a form and, not alike, in the file while the form was
/// open (`Medicine::set_plan_from_form`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChangedMeanwhile;

/// Why takes could not be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeProblem {
    /// No take at all: a medicine at set times would never fall due.
    None,
    /// A time that does not read, as written.
    Unreadable(String),
    /// Two takes at the same time: one dose, whose amount would be lost.
    Twice(String),
}

impl Medicine {
    /// What reminders, the day's list and a phone's card call it: its name,
    /// else (a file written by hand) its generic name.
    pub fn short_name(&self) -> String {
        if self.name.trim().is_empty() { self.generic.trim().to_string() } else { self.name.trim().to_string() }
    }

    /// What it is, precisely, for whoever prescribes or hands it out: its
    /// name, then its generic name and strength ("Thyrolan — levothyroxine
    /// 75 µg"); the generic name alone when it is the name ("levothyroxine
    /// 75 µg"); the name and strength without a generic name.
    pub fn precise(&self) -> String {
        let (name, generic, strength) = (self.name.trim(), self.generic.trim(), self.strength.trim());
        let molecule = [generic, strength].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        if generic.is_empty() {
            [name, strength].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
        } else if name.is_empty() || name.to_lowercase() == generic.to_lowercase() {
            molecule
        } else {
            format!("{name} — {molecule}")
        }
    }

    /// When its doses are set for, by the clock (Unix seconds), from `start` (included) to `end`
    /// (excluded), paused or not: its meals and its marks not looked at.
    pub fn clocks(&self, start: &Zoned, end: &Zoned) -> Vec<i64> {
        self.schedule.doses(start, end).into_iter().filter(|at| self.until.is_none_or(|until| at.date() <= until)).map(|at| at.timestamp().as_second()).collect()
    }

    /// The amount said with a dose set for `time` of the day: the take's own
    /// when the takes differ (none when that take has none), else the
    /// medicine's dose.
    pub fn amount_at(&self, time: Time) -> String {
        match &self.schedule {
            Schedule::Day { amounts, .. } if !amounts.is_empty() => amounts.iter().find(|(at, _)| time_of(at) == Some(time)).map(|(_, amount)| amount.clone()).unwrap_or_default(),
            _ => self.dose.clone(),
        }
    }

    /// Its takes, at set times each day, in time order, each with its amount
    /// (`amount_at`); a time that does not read is left out, as it never falls
    /// due. None for the other kinds.
    pub fn takes(&self) -> Vec<Take> {
        let Schedule::Day { times, .. } = &self.schedule else { return Vec::new() };
        let mut set: Vec<Time> = times.iter().filter_map(|t| time_of(t)).collect();
        set.sort();
        set.dedup();
        set.into_iter().map(|time| Take { time: format!("{:02}:{:02}", time.hour(), time.minute()), amount: self.amount_at(time) }).collect()
    }

    /// The amount most of its takes have, the earliest first on a tie: what
    /// its form shows as its dose, each take saying its own only when it
    /// differs. Its dose when the takes do not differ.
    pub fn usual(&self) -> String {
        let takes = self.takes();
        if !matches!(&self.schedule, Schedule::Day { amounts, .. } if !amounts.is_empty()) || takes.is_empty() {
            return self.dose.clone();
        }
        let count = |amount: &str| takes.iter().filter(|t| t.amount == amount).count();
        let most = takes.iter().map(|t| count(&t.amount)).max().unwrap_or(0);
        takes.iter().find(|t| count(&t.amount) == most).map(|t| t.amount.clone()).unwrap_or_default()
    }

    /// Its takes in a line, in time order: "08:00 · 1 tablet, 20:00 · 2
    /// tablets" ("12:00" alone for a take with no amount). What an older
    /// Sioul says with each dose when the takes differ (`set_takes`).
    pub fn takes_line(&self) -> String {
        self.takes().into_iter().map(|t| if t.amount.is_empty() { t.time } else { format!("{} · {}", t.time, t.amount) }).collect::<Vec<_>>().join(", ")
    }

    /// Takes it at set times each day: `takes`, each with its own amount, or
    /// `usual` when it says none. The same amount for all: that is its dose,
    /// and `amounts` stays empty (the file as an older Sioul writes it).
    /// Amounts that differ: `amounts` holds every take's, and its dose is the
    /// whole line (`takes_line`), so that an older Sioul, which reads the
    /// times alone, says every take's amount with each dose rather than one
    /// that is wrong for some. The times are what they say, whatever the amounts.
    pub fn set_takes(&mut self, usual: &str, takes: &[Take]) -> Result<(), TakeProblem> {
        let mut set: Vec<(Time, String)> = Vec::new();
        for take in takes {
            let time = crate::zone::hour_typed(&take.time).ok_or_else(|| TakeProblem::Unreadable(take.time.trim().to_string()))?;
            if set.iter().any(|(t, _)| *t == time) {
                return Err(TakeProblem::Twice(format!("{:02}:{:02}", time.hour(), time.minute())));
            }
            let own = take.amount.trim();
            set.push((time, if own.is_empty() { usual.trim() } else { own }.to_string()));
        }
        if set.is_empty() {
            return Err(TakeProblem::None);
        }
        set.sort();
        let times: Vec<String> = set.iter().map(|(t, _)| format!("{:02}:{:02}", t.hour(), t.minute())).collect();
        if set.iter().all(|(_, amount)| *amount == set[0].1) {
            self.dose = set[0].1.clone();
            self.schedule = Schedule::Day { times, amounts: BTreeMap::new() };
        } else {
            let amounts = times.iter().zip(&set).filter(|(_, (_, amount))| !amount.is_empty()).map(|(time, (_, amount))| (time.clone(), amount.clone())).collect();
            self.schedule = Schedule::Day { times, amounts };
            self.dose = self.takes_line();
        }
        Ok(())
    }

    /// The schedule and the amounts of a form set over this medicine, the file's as it is now:
    /// `was` is the form as it was filled when it opened, `wanted` as it is saved. What the form
    /// left as found stays as the file has it, changed meanwhile on another device or not; what the
    /// form alone changed is set. **Both changed, and not alike: refused** (`ChangedMeanwhile`),
    /// nothing set: neither word is dropped in silence.
    ///
    /// The times and the amount are two things while every take has the same amount; one as soon
    /// as some take has its own, here, in the form or before it. The start of a medicine taken
    /// every few hours, which each take marked moves, is the form's only when the form changed
    /// it. Its interval alone changed: the rhythm goes on from the last dose due until `now` (Unix
    /// seconds), the next one a new interval after it (`Schedule::next_with`). `rhythm`: what is
    /// known of its last take and of its intervals (`HealthState::rhythm`). `typed`: the first
    /// time was typed in the form, even the same: it is the start, as it says.
    pub fn set_plan_from_form(&mut self, was: &Medicine, wanted: &Medicine, now: i64, rhythm: &Rhythm, typed: bool) -> Result<(), ChangedMeanwhile> {
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let split = |m: &Medicine| matches!(&m.schedule, Schedule::Day { amounts, .. } if !amounts.is_empty());
        let one = [&*self, was, wanted].into_iter().any(split);
        let times = |m: &Medicine| match &m.schedule {
            Schedule::Day { .. } => format!("day {}", m.takes().into_iter().map(|t| t.time).collect::<Vec<_>>().join(" ")),
            Schedule::Days { days, time, from } => format!("days {days} {from} {}", hhmm(time).unwrap_or_else(|| words(time))),
            Schedule::Hours { hours, .. } => format!("hours {hours}"),
        };
        let amounts = |m: &Medicine| match &m.schedule {
            Schedule::Day { .. } if one => m.takes().into_iter().map(|t| words(&t.amount)).collect(),
            _ => vec![words(&m.dose)],
        };
        let start = |m: &Medicine| if let Schedule::Hours { from, .. } = m.schedule { Some(from) } else { None };
        let set = |slot: &mut Medicine| {
            let kept = match wanted.schedule {
                Schedule::Hours { hours, from } if !typed && start(was) == Some(from) => slot.schedule.next_with(hours, now, rhythm),
                _ => None,
            };
            slot.schedule = wanted.schedule.clone();
            if let (Some(kept), Schedule::Hours { from, .. }) = (kept, &mut slot.schedule) {
                *from = kept;
            }
        };
        // No time that reads in the file: the form showed one, and gives it whole.
        if matches!(self.schedule, Schedule::Day { .. }) && self.takes().is_empty() {
            self.dose = wanted.dose.clone();
            set(self);
            return Ok(());
        }
        let (form_times, form_amounts) = (times(wanted) != times(was) || start(wanted) != start(was), amounts(wanted) != amounts(was));
        let (file_times, file_amounts) = (times(self) != times(was), amounts(self) != amounts(was));
        let (same_times, same_amounts) = (times(self) == times(wanted), amounts(self) == amounts(wanted));
        if one {
            if !(form_times || form_amounts) || (same_times && same_amounts) {
                return Ok(());
            }
            if file_times || file_amounts {
                return Err(ChangedMeanwhile);
            }
            self.dose = wanted.dose.clone();
            set(self);
            return Ok(());
        }
        if (form_times && file_times && !same_times) || (form_amounts && file_amounts && !same_amounts) {
            return Err(ChangedMeanwhile);
        }
        if form_times {
            set(self);
        }
        if form_amounts {
            self.dose = wanted.dose.clone();
        }
        Ok(())
    }
}

/// What is known of a medicine taken every few hours when its interval changes
/// (`HealthState::rhythm`). Nothing known: no take marked, no change, no reminder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rhythm {
    /// When its last take still marked that its start follows was (Unix seconds), and where the
    /// doses start after it.
    pub took: Option<(i64, i64)>,
    /// When its interval last changed (`DoseBacks::changed`).
    pub changed: Option<i64>,
    /// Its doses reminded, or maybe, and not marked, by when they were due: each may have been taken.
    pub reminded: Vec<i64>,
    /// Its doses said not taken, by when they were due.
    pub refused: Vec<i64>,
    /// Whether the doses of `reminded` are all those that were due: no other time of its schedule
    /// was, a mark having moved them (`HealthState::start_set`).
    pub told: bool,
}

impl Rhythm {
    /// Whether the dose due at `due`, of a schedule that starts at `from`, fell due before `now`: it
    /// was reminded, or came after the last change of interval, or the half hour it is reminded in
    /// ended since that change. Any other was only put in the past by the change, but for a start of
    /// before it, which the change left there.
    fn fell_due(&self, due: i64, from: i64, now: i64) -> bool {
        let held = |at: i64| due > at || (due == from && due != at) || (due + REMIND_LATE >= at && now > due + REMIND_LATE);
        self.reminded.contains(&due) || (!self.told && due < now && self.changed.is_none_or(held))
    }
}

/// Whether a move that ends at `after` counts a whole number of hours from a take at `taken`, to
/// the minute: its interval of then. Else one of the two was said again since.
fn whole_hours(taken: i64, after: i64) -> bool {
    after > taken && ((after - taken + HOUR / 2).rem_euclid(HOUR) - HOUR / 2).abs() <= 60
}

impl Schedule {
    /// Where a medicine taken every few hours starts once its interval is `hours`:
    ///
    /// - **The last dose that fell due or was reminded, and is not answered**: it may have been
    ///   taken. It stays open, and the next one comes a new interval after it. Nothing is due at
    ///   once.
    /// - None since the last take marked: a new interval after that take; past already, it is due
    ///   now, and reminded at once.
    /// - A start still to come that no take moved there is a first dose, and stays. With doses said
    ///   not taken alone, the last of them.
    ///
    /// A dose that only a change of interval put in the past, due now since then included, is none
    /// that fell due (`Rhythm::fell_due`); a start of before that change is. The same interval:
    /// its start as it is. None for another kind of schedule.
    pub fn next_with(&self, hours: u32, now: i64, rhythm: &Rhythm) -> Option<i64> {
        let Schedule::Hours { hours: old, from: written } = *self else { return None };
        let (step, new) = (i64::from(old.max(1)) * 3600, i64::from(hours.max(1)) * 3600);
        if step == new {
            return Some(written);
        }
        let from = rhythm.took.map_or(written, |(_, start)| start);
        let fell: Vec<i64> = (0..=(now - from).div_euclid(step)).rev().map(|n| from + n * step).filter(|due| rhythm.fell_due(*due, from, now) && rhythm.took.is_none_or(|(taken, _)| *due > taken)).collect();
        // Reminded since, by a device that had another schedule too.
        let since = rhythm.took.map_or(from, |(taken, _)| taken);
        let rang = rhythm.reminded.iter().filter(|due| **due > since && **due <= now);
        if let Some(open) = fell.iter().chain(rang).filter(|due| !rhythm.refused.contains(due)).max() {
            return Some(*open);
        }
        Some(match rhythm.took {
            // A mark said earlier than its move counts: after the later of the two.
            Some((taken, _)) => (if from <= now || whole_hours(taken, from) { taken } else { taken.max(from - step) } + new).max(now),
            None => fell.first().copied().unwrap_or(from),
        })
    }
}

/// Where a medicine taken every few hours starts once a mark is taken back
/// (`HealthState::take_back`), to say to every device (`DoseBacks::put_back`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    pub start: i64,
    /// The starts that go back to it: where the move of that mark ended; for a dose that stays,
    /// where it began too.
    pub leads: Vec<i64>,
    /// It is a dose left open, where the doses stay: nothing said before leads away from it.
    pub stays: bool,
}

/// An hour, in seconds.
const HOUR: i64 = 3600;

/// How long after its time a dose is still reminded (seconds): half an hour, as the window's minute
/// and a phone's alarms have it.
pub const REMIND_LATE: i64 = 30 * 60;

/// The pause to move: while a focus session runs, after this many minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Movement {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "forty_five")]
    pub minutes: u32,
    /// What a later version writes in `[movement]`, kept and written back (data-loss brief 8a).
    #[serde(flatten)]
    pub other: crate::later::Later,
}

impl Default for Movement {
    fn default() -> Movement {
        Movement { enabled: true, minutes: 45, other: crate::later::Later::default() }
    }
}

fn yes() -> bool {
    true
}

fn forty_five() -> u32 {
    45
}

/// Chats, a limit a day: after `minutes` of use they are covered, silent
/// and muted, for `locked_minutes`; then they come back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatLimit {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub minutes: u32,
    #[serde(default)]
    pub locked_minutes: u32,
    /// What a later version writes in `[chats]` (its days, say), kept and written back (data-loss brief 8a).
    #[serde(flatten)]
    pub other: crate::later::Later,
}

/// The chats' limit a day, in minutes, while none was chosen: what the window shows then.
pub const CHAT_MINUTES: u32 = 60;
/// How long the chats stay covered, in minutes, while no length was chosen: what the window shows then.
pub const CHAT_LOCKED_MINUTES: u32 = 30;

impl ChatLimit {
    /// The minutes of chats a day before they are covered: the number
    /// chosen, or the one the window shows when the limit was turned on
    /// with its numbers left as they were (kept as 0).
    pub fn after(&self) -> u32 {
        if self.minutes == 0 { CHAT_MINUTES } else { self.minutes }
    }

    /// The minutes the chats stay covered: the number chosen, or the one the window shows.
    pub fn cover(&self) -> u32 {
        if self.locked_minutes == 0 { CHAT_LOCKED_MINUTES } else { self.locked_minutes }
    }
}

impl Health {
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join("health.toml")
    }

    /// The health file; empty when there is none. One that no longer reads
    /// (edited by hand, written by a newer Sioul on another computer) is
    /// copied aside first, as `health.toml.unreadable`: saving over it then
    /// loses no medicine.
    pub fn load(path: &Path) -> Health {
        match Health::read(path) {
            Ok(health) => health,
            // Lost (of no bytes, or gone though written here): nothing to copy aside.
            Err(Unsound::Lost) => Health::default(),
            Err(Unsound::Unreadable) => {
                let _ = crate::files::copy(path, path.with_extension("toml.unreadable"));
                Health::default()
            }
        }
    }

    /// What `change` answers when the file does not read: nothing was written.
    /// The window says it in your words.
    pub const UNREADABLE: &'static str = "health.toml does not read: nothing written over it";

    /// The health file as it reads, or why not: empty when there is none;
    /// `Unsound::Unreadable` when it is there and does not read, which the
    /// window says rather than read it as no medicines (`health::load_said`).
    /// Nothing copied aside here (`load` does).
    pub fn read(path: &Path) -> Result<Health, Unsound> {
        Health::read_bytes(path).map(|(health, _)| health)
    }

    /// `read`, with the very bytes that read: what is kept as its last read
    /// (`health::keep_last_read` in the window), never a second look at the
    /// file. The doses' records' rule (review of 36002ea's check, A2): Sioul
    /// never writes it empty (its tables are always written), so a file of no
    /// bytes, or one gone though written here before (`witnessed`), was lost
    /// (a crash before its bytes reached the disk, a full disk, a folder
    /// wiped), never read as no medicines.
    pub fn read_bytes(path: &Path) -> Result<(Health, Vec<u8>), Unsound> {
        match crate::files::read(path) {
            Ok(bytes) if bytes.iter().all(u8::is_ascii_whitespace) => Err(Unsound::Lost),
            Ok(bytes) => std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| toml::from_str::<Health>(text).ok())
                .map(|mut health| {
                    health.other.retain(|key, _| !RETIRED.contains(&key));
                    (health, bytes)
                })
                .ok_or(Unsound::Unreadable),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if witnessed(path) {
                    Err(Unsound::Lost)
                } else {
                    Ok((Health::default(), Vec::new()))
                }
            }
            Err(_) => Err(Unsound::Unreadable),
        }
    }

    /// Where the file's last good read is kept, beside it (the window keeps
    /// it: `health.toml.last-read`).
    pub fn last_read_path(path: &Path) -> PathBuf {
        path.with_extension("toml.last-read")
    }

    /// The meals, naps and night as the file says them; when it does not
    /// read (lost, of no bytes, broken), as its last good read said them;
    /// none kept either: none (the check of 1b6795e, M1: never the usual
    /// needs without a night, which would cancel the waking alarm).
    pub fn needs_known(path: &Path) -> Option<crate::needs::Needs> {
        crate::needs::Needs::known(path)
    }

    /// Written as the doses' records are (`write_witnessed`): next to its
    /// place, its bytes on the disk before it takes the name, then its
    /// witnesses made, so that a crash after a save leaves a file lost, said,
    /// never one of no bytes read as no medicines (review of 36002ea's check,
    /// A2). Yours alone. Under the file's lock, which the sharing takes too.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        crate::filelock::with_lock(path, || write_witnessed(path, toml::to_string(self).map_err(|e| e.to_string())?.as_bytes()))
    }

    /// Read, changed by `change` and written back, all under the file's lock,
    /// which the sharing takes too: a change is set over the file as it is
    /// then, never over a copy read earlier. Returns what `change` returns. A
    /// file that does not read is never written over (`Health::UNREADABLE`): written
    /// empty, the sharing would take every medicine out on every device
    /// (review of 36002ea, can-wait 2); it is copied aside (`load`) and left.
    pub fn change<R>(path: &Path, change: impl FnOnce(&mut Health) -> Result<R, String>) -> Result<R, String> {
        crate::filelock::with_lock(path, || {
            let Ok(mut health) = Health::read(path) else {
                let _ = Health::load(path);
                return Err(Self::UNREADABLE.to_string());
            };
            let out = change(&mut health)?;
            health.save(path)?;
            Ok(out)
        })
    }

    /// Medicines taken out in Sioul (`ids`, those here before), marked so at
    /// `now` (`removed`); marks past a week, and those of a medicine here
    /// again, dropped.
    pub fn mark_removed(&mut self, ids: &[String], now: i64) {
        for id in ids {
            self.removed.insert(id.clone(), now);
        }
        let here: std::collections::BTreeSet<&str> = self.medicines.iter().map(|m| m.id.as_str()).collect();
        self.removed.retain(|id, at| !here.contains(id.as_str()) && *at >= now - 7 * 86_400);
    }

    /// A new id among the others, from a name.
    pub fn new_id(&self, name: &str) -> String {
        let taken: Vec<String> = self.prescriptions.iter().map(|p| p.id.clone()).chain(self.medicines.iter().map(|m| m.id.clone())).collect();
        crate::projects::new_id(name, &taken)
    }

    /// The same file, the medicines' settings and the days' meals attached
    /// (`extras`, `laid`): from then on a take tied to a meal falls due by
    /// its meal (`doses`). `laid` is asked for only when some take is tied,
    /// so that whoever has no such take lays no day for it.
    pub fn with_meals(mut self, extras: crate::medicine_extras::Extras, laid: impl FnOnce() -> crate::dosemeals::MealsLaid) -> Health {
        self.laid = crate::dosemeals::Beside(if extras.any_tie() { laid() } else { crate::dosemeals::MealsLaid::default() });
        self.extras = crate::dosemeals::Beside(extras);
        self
    }

    /// Every dose from `start` to `end`, of the medicines taken then, each
    /// with its take's amount (`Medicine::amount_at`).
    ///
    /// A take tied to a meal (`extras`, with the days' meals in `laid`)
    /// falls due by its meal (`dosemeals::MealsLaid::due_at`): its key keeps
    /// the take's clock time (`Dose::set`), and it is listed when the moment
    /// it falls due is in the span, which two days more on each side are
    /// read for: its meal is the nearest to its clock time among three days'
    /// (half a day away at most as usual), and a day may move that meal
    /// anywhere in itself. With nothing attached, every dose is at its clock time.
    pub fn doses(&self, start: &Zoned, end: &Zoned) -> Vec<Dose> {
        let follows = self.laid.known() && self.extras.any_tie();
        let mut out: Vec<Dose> = self
            .medicines
            .iter()
            .filter(|m| !m.paused)
            .flat_map(|m| {
                let tied = follows && self.extras.medicine.get(&m.id).is_some_and(|e| e.take.values().any(crate::medicine_extras::TakeTie::known));
                let wider = Span::new().hours(48);
                let (from, to) = match (tied, start.checked_sub(wider), end.checked_add(wider)) {
                    (true, Ok(from), Ok(to)) => (from, to),
                    _ => (start.clone(), end.clone()),
                };
                let once = match &m.schedule {
                    Schedule::Days { time, .. } => time_of(time),
                    _ => None,
                };
                m.schedule
                    .timed(&from, &to)
                    .into_iter()
                    .filter(|(at, _)| m.until.is_none_or(|until| at.date() <= until))
                    .map(move |(at, set)| {
                        let mut dose = Dose {
                            key: format!("{}@{}", m.id, at.timestamp().as_second()),
                            medicine: m.id.clone(),
                            name: m.short_name(),
                            dose: set.map_or_else(|| m.dose.clone(), |time| m.amount_at(time)),
                            at,
                            set: None,
                            meal: None,
                        };
                        let take = set.or(once).map(|t| format!("{:02}:{:02}", t.hour(), t.minute()));
                        if tied
                            && let Some(tie) = take.and_then(|time| self.extras.tie_of(&m.id, &time))
                            && let Some(due) = self.laid.due_at(&dose.at, tie)
                        {
                            let clock = dose.at.timestamp().as_second();
                            if due.at != clock
                                && let Ok(moved) = Timestamp::from_second(due.at)
                            {
                                dose.set = Some(clock);
                                dose.at = moved.to_zoned(dose.at.time_zone().clone());
                            }
                            dose.meal = Some(due.meal);
                        }
                        dose
                    })
                    .filter(move |dose| !tied || (&dose.at >= start && &dose.at < end))
                    .collect::<Vec<Dose>>()
            })
            .collect();
        out.sort_by(|a, b| a.at.cmp(&b.at).then(a.name.cmp(&b.name)));
        out
    }

    /// The amount of the dose `key` (`<medicine>@<Unix seconds>`), as its
    /// reminder said it: its take's, found at its time; else (a dose the
    /// schedule no longer has, moved or changed since) the amount at its time
    /// of day on this clock. None for a medicine no longer here.
    pub fn amount_of(&self, key: &str, zone: &jiff::tz::TimeZone) -> Option<String> {
        let (id, due) = key.rsplit_once('@')?;
        let due = Timestamp::from_second(due.parse().ok()?).ok()?.to_zoned(zone.clone());
        let medicine = self.medicines.iter().find(|m| m.id == id)?;
        let end = due.checked_add(Span::new().seconds(1)).ok()?;
        match medicine.schedule.timed(&due, &end).into_iter().next() {
            Some((_, Some(time))) => Some(medicine.amount_at(time)),
            Some((_, None)) => Some(medicine.dose.clone()),
            None => Some(match medicine.schedule {
                Schedule::Day { .. } => medicine.amount_at(Time::new(due.hour(), due.minute(), 0, 0).ok()?),
                _ => medicine.dose.clone(),
            }),
        }
    }

    /// A dose taken at `at` (Unix seconds): for a medicine taken every few
    /// hours, the next doses come that many hours after it, early or late, so
    /// that the hours between two doses are kept. Medicines at set times keep
    /// theirs. Returns where the doses started before and after they moved,
    /// to put them back if the mark is taken back; none when nothing moved.
    pub fn taken_at(&mut self, key: &str, at: i64) -> Option<(i64, i64)> {
        let (id, due) = key.rsplit_once('@')?;
        let due: i64 = due.parse().ok()?;
        let medicine = self.medicines.iter_mut().find(|m| m.id == id)?;
        let Schedule::Hours { hours, from } = &mut medicine.schedule else { return None };
        let step = i64::from(*hours) * 3600;
        if step == 0 || at == due {
            return None;
        }
        // Only a dose the schedule still has moves the next ones: once moved, a
        // dose taken earlier is no longer one of them, and taking it again (a
        // late time typed after its Taken) never moves them a second time
        // (review of 36002ea, can-wait 1).
        if due < *from || (due - *from) % step != 0 {
            return None;
        }
        let before = *from;
        *from = at + step;
        Some((before, *from))
    }

    /// A dose just marked, taken at `at`: `taken_at`; and for one the schedule no longer has (the
    /// dose of before, its reminder answered late), the next doses come no sooner than the
    /// interval after it. Returns the move to keep with its mark.
    ///
    /// A later dose already reminded, answered or asked about at `now` (`open_after`) is never moved
    /// by it: the doses stay as they are, and what is kept with the mark, from that dose to itself,
    /// says that this take moved nothing.
    pub fn take(&mut self, key: &str, at: i64, state: &HealthState, now: i64) -> Option<(i64, i64)> {
        if let Some(later) = self.open_after(key, at, state, now) {
            return Some((later, later));
        }
        if let Some(moved) = self.taken_at(key, at) {
            return Some(moved);
        }
        let step = self.step_of(key)?;
        let (id, due) = key.rsplit_once('@')?;
        let due: i64 = due.parse().ok()?;
        let medicine = self.medicines.iter_mut().find(|m| m.id == id)?;
        let Schedule::Hours { from, .. } = &mut medicine.schedule else { return None };
        if due >= *from && (due - *from) % step == 0 {
            return None;
        }
        let (before, after) = (*from, at + step);
        if after <= before {
            return Some((due, after));
        }
        *from = after;
        Some((before, after))
    }

    /// The last dose due by `now` of the medicine of `key`, later than that dose and than its take
    /// at `at`, that the person has met already: reminded, maybe shown, answered, or past by more
    /// than the half hour it is reminded in, and so asked about. It was taken, or may have been.
    /// Moved, it would be reminded a second time, or lost. None for a medicine at set times.
    pub fn open_after(&self, key: &str, at: i64, state: &HealthState, now: i64) -> Option<i64> {
        let step = self.step_of(key)?;
        let (id, due) = key.rsplit_once('@')?;
        let Schedule::Hours { from, .. } = self.medicines.iter().find(|m| m.id == id)?.schedule else { return None };
        let after = due.parse::<i64>().ok()?.max(at);
        let last = from + (now - from).div_euclid(step) * step;
        let doses = std::iter::successors(Some(last), |due| Some(due - step)).take_while(|due| *due > after && *due >= from);
        doses.take(1_000).find(|due| state.answered(id, *due) || state.rang(id, *due) || now > due + REMIND_LATE)
    }

    /// The moves of medicines taken every few hours, mended: a dose taken
    /// late moves the next ones (`taken_at`), inside the medicine, which
    /// travels whole between devices; changed meanwhile on another device (its
    /// note, its dose's text), the medicine there, its start as it was, can win
    /// everywhere, and the next dose would come early, the hours between doses
    /// broken (review of 5 October 2026, F23). Each move is kept with its mark
    /// (`HealthState::moved`), which travels apart: a medicine whose start is
    /// one a mark moved it from goes again where that mark moved it, its
    /// other changes kept. Two moves from one start (the second marked on a
    /// device the first had not reached yet): the latest mark's, by when it
    /// was taken (review of 10 October 2026, R10). A start to put back
    /// (`DoseBacks`: a mark taken back, a time corrected later) goes back
    /// where it was, unless a move still marked ends there: the latest word
    /// about the start is that move's, never undone by another dose's take
    /// back (the check of 1b6795e, H3); then on from there, as the moves say.
    /// Followed until it stands still; then never before the end of a move
    /// still marked: two devices that each moved it, neither knowing of the
    /// other, leave the medicine of the one written last everywhere, maybe
    /// the earlier end, and a dose would come before the interval after the
    /// other take (the floor of the check of 1b6795e, H2; the A3 dose model).
    /// Each move as the interval of now has it (`HealthState::move_now`): a dose marked on a
    /// device that had not read a new interval is followed by the next one a new interval after it.
    /// At `now`: a dose reminded since and not answered stays (`HealthState::stands`).
    /// Returns whether one moved.
    pub fn mend_shifts(&mut self, state: &HealthState, backs: &crate::dose_backs::DoseBacks, now: i64) -> bool {
        let mut mended = false;
        for medicine in &mut self.medicines {
            let Schedule::Hours { hours, from } = medicine.schedule else { continue };
            let (stands, _) = state.stands(&medicine.id, i64::from(hours) * 3600, from, backs, now);
            mended |= stands != from;
            medicine.schedule = Schedule::Hours { hours, from: stands };
        }
        mended
    }

    /// A dose's move replaced by a time corrected later (the check of
    /// 1b6795e, H2): the medicine's start, where that move left it
    /// (`replaced`), set to `after`. Moved again since by another dose: left.
    /// Returns whether it moved.
    pub fn moved_on(&mut self, key: &str, replaced: i64, after: i64) -> bool {
        let Some((id, _)) = key.rsplit_once('@') else { return false };
        let Some(medicine) = self.medicines.iter_mut().find(|m| m.id == id) else { return false };
        match &mut medicine.schedule {
            Schedule::Hours { from, .. } if *from == replaced && replaced != after => {
                *from = after;
                true
            }
            _ => false,
        }
    }

    /// The hours between two doses of a dose's medicine (`key`), in seconds:
    /// none for a medicine at set times, or one not here.
    pub fn step_of(&self, key: &str) -> Option<i64> {
        let (id, _) = key.rsplit_once('@')?;
        match self.medicines.iter().find(|m| m.id == id)?.schedule {
            Schedule::Hours { hours, .. } if hours > 0 => Some(i64::from(hours) * 3600),
            _ => None,
        }
    }

    /// A mark taken back: the doses it moved go back where they were, unless
    /// they moved again since. Returns whether they did.
    pub fn taken_back(&mut self, key: &str, before: i64, after: i64) -> bool {
        let Some((id, _)) = key.rsplit_once('@') else { return false };
        let Some(medicine) = self.medicines.iter_mut().find(|m| m.id == id) else { return false };
        match &mut medicine.schedule {
            Schedule::Hours { from, .. } if *from == after => {
                *from = before;
                true
            }
            _ => false,
        }
    }

    /// What a mark taken back leaves (`HealthState::take_back`), made here: a start it leads away
    /// from goes where it says. Returns whether it did.
    pub fn put_back(&mut self, key: &str, back: &Back) -> bool {
        back.leads.iter().any(|after| self.taken_back(key, back.start, *after))
    }

    /// The pharmacy and the doctor, as errands: when a prescription's
    /// medicines run out (two days before) and when it ends (two weeks before).
    pub fn errands(&self) -> Vec<Errand> {
        let mut out = Vec::new();
        for p in &self.prescriptions {
            if let (Some(days), Some(last)) = (p.refill_days, p.last_refill)
                && let Ok(out_of) = last.checked_add(Span::new().days(i64::from(days)))
                && p.until.is_none_or(|until| out_of <= until)
            {
                let day = out_of.checked_sub(Span::new().days(2)).unwrap_or(out_of);
                out.push(Errand { key: format!("refill:{}:{}", p.id, out_of), prescription: p.id.clone(), kind: ErrandKind::Refill, day, title: p.title.clone(), ..Errand::default() });
            }
            if let Some(until) = p.until {
                let day = until.checked_sub(Span::new().days(14)).unwrap_or(until);
                out.push(Errand { key: format!("renew:{}:{until}", p.id), prescription: p.id.clone(), kind: ErrandKind::Renew, day, title: p.title.clone(), ..Errand::default() });
            }
        }
        out.sort_by_key(|e| e.day);
        out
    }
}

/// Another device sharing with this one, as known here, for the doses
/// (docs/health.md, "Knowing"): what it last said of itself in the sharing
/// folder (its entry in the devices' registry, `said`), and, for an older
/// Sioul that writes none, what its claims said (until when everything it
/// wrote is read here, whether it said it closed, how late its news comes).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    /// Its name, to say where: the host's; a phone's is said "the phone".
    pub name: String,
    /// From its claims (an older Sioul): everything it wrote until then (Unix
    /// seconds) is read here; 0: never sure.
    #[serde(default)]
    pub known_until: i64,
    /// From its claims: at `known_until`, it said it closed (quit, or put away
    /// on a phone): it marks nothing until it says otherwise.
    #[serde(default)]
    pub closed: bool,
    /// From its claims: the longest its news took to come here lately, in
    /// seconds; none measured yet.
    #[serde(default)]
    pub delay: Option<i64>,
    /// When a line it wrote was found unreadable here: what it said is lost.
    #[serde(default)]
    pub broken: Option<i64>,
    /// When it was last heard at all.
    #[serde(default)]
    pub heard: i64,
    /// Its id in the sharing; "" for a device whose claim does not read here.
    #[serde(default)]
    pub id: String,
    /// What it last said of itself in the folder, as read here; none from an
    /// older Sioul, which says nothing of the kind, or before it is read.
    #[serde(default)]
    pub said: Option<Said>,
    /// Everything it wrote up to its last export (`Said::exported`) is read here.
    #[serde(default)]
    pub complete: bool,
    /// When this device last saw its entry change: this device's clock (Unix seconds).
    #[serde(default)]
    pub seen: i64,
    /// How far its clock is ahead of this device's, at least, in seconds:
    /// measured here (`Said::exported` against when it was seen), 0 when not
    /// seen ahead. A clock behind only makes Sioul wait longer.
    #[serde(default)]
    pub ahead: i64,
    /// You said it is off: not counted until it shows life again.
    #[serde(default)]
    pub off: bool,
    /// How late the news of its opening comes here: the longest a start of
    /// its was seen after it began, of its last starts seen while this device
    /// looked (seconds, this device's clock, its clock's lead taken off);
    /// none measured yet. A device closed before a dose may open around it to
    /// mark it: known closed only once that while went by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake: Option<i64>,
    /// When its claim on the doses was last renewed while open, as read here
    /// (its clock; 0 none): a computer whose entry says it closed but whose
    /// claim came later is open, its entry not here yet (a sync app carrying
    /// files one by one: the sixth review's R1d).
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub claimed: i64,
    /// You forgot it here (it left the list of your devices): it owes this
    /// device no word on its openings (`off` counts it out of the doses too).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forgotten: bool,
    /// The opening of it (its entry's `started`) this device said it read, in
    /// its own sealed entry (`devices::Entry::acked`; a phone's word on a
    /// computer); 0 none. A phone takes that computer's "closed" as its word
    /// only for this opening or a later one it read (the seventh review's M1).
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub acknowledged: i64,
    /// The latest opening of it ever read here (its entry's `started`), never
    /// lowered: an older copy of its entry put back cannot make a phone's word
    /// on it go back (the eighth review's N3).
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub latest_opening: i64,
    /// Its entry read now is dated more than ten minutes ahead of this
    /// device's clock (sioul-app's `FUTURE`): set aside while it reads so (a
    /// copy read later, or arriving late, within ten minutes by then, is
    /// taken). Nothing it says counts, nor a word it gives; its doubt says
    /// why (`Doubt::Ahead`), never "an older Sioul" (the final review before
    /// 0.0.6, F1H and its words; the re-check's LOW-1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub set_aside: bool,
}

fn is_zero_i64(n: &i64) -> bool {
    *n == 0
}

/// What a device says of itself in the sharing folder: its entry in the
/// devices' registry (`sioul_sync::devices`), its times on its own clock (Unix seconds).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// Its last start: Sioul opened; on a phone, Sioul back on the screen, or
    /// one of its reminders handled while it was not.
    pub started: i64,
    /// Its last clean close, after its last export; 0 never.
    pub closed: i64,
    /// From its start until the last step of a clean close: a crash leaves it so.
    pub working: bool,
    /// When its files were last read for an export: every answer captured
    /// there before is in its records (read here when `Peer::complete`).
    pub exported: i64,
    /// When it last read the others.
    pub imported: i64,
    /// It shares the health part: the answers it captures travel.
    pub doses: bool,
    /// It stopped sharing: it counts no more.
    pub left: bool,
    /// Its system rings the doses' alarms (Android), so that it may be
    /// opened by its own alarm after a dose (`ALARM_AFTER`); else a computer.
    /// Said "the phone" unless `tablet`.
    pub phone: bool,
    /// Its kind says it is not carried (Settings ▸ This device: a tablet, by
    /// its screen's width or as set, or a computer), though its system rings
    /// the doses' alarms: named by its name, as a computer is, never "the
    /// phone", and never counted among the phones that decide that word. Its
    /// alarm is still counted (`phone`): Android rings it whatever the kind,
    /// and a device that may be opened by it must never be taken as known
    /// closed before then. Unsaid (false) from an older Sioul: as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tablet: bool,
}

impl Said {
    /// Carried: a phone whose kind says so, the one said "the phone".
    pub fn carried(&self) -> bool {
        self.phone && !self.tablet
    }
}

/// A device a doubt names: its id (for "This device is off"), its name, a phone or not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    pub name: String,
    pub phone: bool,
}

/// Why a dose is not known here: whether it was taken, Sioul cannot tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doubt {
    /// This device's record of doses could not be read, or was lost, then.
    Record { since: i64 },
    /// An older Sioul, which writes no entry in the registry, may have marked
    /// it: everything it wrote is known until then (0: never), and it was open
    /// or closed then.
    Unheard { device: Named, until: i64, closed: bool },
    /// A line another device wrote could not be read here.
    Broken { device: Named },
    /// In use, and it has not shared since the dose was due, or not lately:
    /// `shared`, when it last did (its clock); `quiet`, not seen changing for
    /// over an hour (`QUIET`): it may have stopped without closing.
    Working { device: Named, shared: i64, quiet: bool },
    /// What it last shared, then (`shared`), has not all come here yet.
    Coming { device: Named, shared: i64 },
    /// It does not share its doses (its Health part switched off), and it was
    /// not closed before the dose was due.
    Apart { device: Named },
    /// Its clock runs more than ten minutes ahead of this device's: what it
    /// says is set aside here (`Peer::set_aside`), so nothing of it is known.
    Ahead { device: Named },
}

/// The longest a closed computer's news may take to come here for it to count
/// as closed, for an older Sioul known by its claims only: had it opened
/// again, it would be known by now.
pub const NEWS_IN: i64 = 3 * 60;

/// How long a device in use stays known after its last export, as of now:
/// within it, an answer it captured is one you have just given. Beyond it,
/// what it captured since may still be on its way.
pub const FRESH: i64 = 5 * 60;

/// How far apart two devices' clocks are taken to be, beyond what is measured
/// here (`Peer::ahead`): a guess; devices set their clocks from the network,
/// to within seconds.
pub const SKEW: i64 = 2 * 60;

/// How long after a dose's time a phone's alarm rings when a computer keeps
/// the doses (its wait for news, sioul-app's `WAIT_FOR_NEWS`): a phone put
/// away is opened then by its own alarm (docs/health.md, "On a phone").
pub const ALARM_AFTER: i64 = 10 * 60;

/// When a phone put away before a dose may last have been opened for it, at
/// `now`: by its own alarm (`ALARM_AFTER`) once that rang, else at the dose's
/// time (picked up to mark it); a computer's opening is the dose's time.
fn opened_for(due: i64, now: i64, phone: bool) -> i64 {
    if phone && now >= due + ALARM_AFTER { due + ALARM_AFTER } else { due }
}

/// A device in use not seen changing for this long may have stopped without
/// closing (a crash): said so. Only the words change.
pub const QUIET: i64 = 60 * 60;

/// How long before a dose's time a line lost from another device's records
/// may have held its answer (a dose marked ahead of its time), in seconds.
pub const BROKEN_SPAN: i64 = 12 * 3600;

/// A device silent this long stops counting for the doses, and Settings ▸ Your
/// folder and sharing offers to forget it: a guess (a computer away for a long
/// weekend comes back within it).
pub const SILENT_DAYS: i64 = 7;

/// How many phones count among `peers` at `now` (`counts`).
fn phones_counted(peers: &[Peer], now: i64) -> usize {
    peers.iter().filter(|p| counts(p, now) && p.said.as_ref().is_some_and(Said::carried)).count()
}

/// A device as a doubt names it: "the phone" only when it is the one phone
/// among `phones` counted; two or more, each by its name; a tablet always by
/// its name (`Said::tablet`). Words only: what a phone does (its alarm) is
/// read from `Said::phone` itself (review of battery part C, the fifth
/// review's C1).
fn named(peer: &Peer, phones: usize) -> Named {
    Named { id: peer.id.clone(), name: peer.name.clone(), phone: peer.said.as_ref().is_some_and(Said::carried) && phones == 1 }
}

/// Whether `peer` counts for the doses at `now`: not said off by you, still
/// sharing, and heard within `SILENT_DAYS`, by this device's clock (its entry
/// seen changing) or its own (its last export).
pub fn counts(peer: &Peer, now: i64) -> bool {
    if peer.off {
        return false;
    }
    let silent = SILENT_DAYS * 86_400;
    match &peer.said {
        Some(said) if said.left => false,
        Some(said) => now - peer.seen <= silent || now - said.exported <= silent,
        None => now - peer.heard < silent,
    }
}

/// Why a dose due at `due` (Unix seconds), not answered here, may have been
/// answered on another device, as of `now`; none when it is known not taken
/// (docs/health.md, "Knowing"). This device's record must read, and each
/// other device that counts (`counts`) be one of:
/// - closed cleanly (`working` down, `closed` after `started`, both on its
///   own clock), everything it wrote up to its last export read here: closed
///   after the dose, or before it and not started since. Its last export holds
///   every answer it captured, and it captures none until it starts again;
/// - in use, having exported after the dose (its clock, allowing `SKEW` and
///   how far ahead its clock was seen) and lately (seen changing here within
///   `FRESH`, and dated within it), everything read: an answer captured since
///   goes out at once and comes within the sync's time;
/// - an older Sioul, which writes no registry: as its claims say, heard in
///   full after the dose and within `FRESH`, or its last word, read in full,
///   that it closed, its news quick (`NEWS_IN`). Never closed for want of a word.
///
/// Otherwise the doubt names it. One rule for reminders, near the dose's time,
/// and for what stays in view hours after it (the Porch, the Health page, a
/// phone's home screen). A dose taken twice can harm: what is not known is
/// said, never guessed.
/// The end of the day the record was found lost on (`since`, Unix seconds),
/// where this device is: a dose due before it may have been marked before
/// the loss, whatever its time.
fn record_day_end(since: i64) -> i64 {
    let zone = jiff::tz::TimeZone::system();
    Timestamp::from_second(since).ok().and_then(|t| t.to_zoned(zone.clone()).date().tomorrow().ok()).and_then(|d| d.to_zoned(zone).ok()).map_or(since + 86_400, |z| z.timestamp().as_second())
}

pub fn doubts_now(due: i64, now: i64, record_lost: Option<i64>, peers: &[Peer]) -> Vec<Doubt> {
    doubts_at(due, due, now, record_lost, peers)
}

/// `doubts_now` for a dose whose take has the time `clock` on the clock and that its meal makes
/// due at `due` (`Dose::clock`, `Dose::at`): a device that does not know its meal moved reminds at
/// the clock's time, and may have taken the answer then; one that knows it, at its meal's.
/// Known only when neither leaves a doubt. The same two times: `doubts_now`.
pub fn doubts_tied(clock: i64, due: i64, now: i64, record_lost: Option<i64>, peers: &[Peer]) -> Vec<Doubt> {
    let out = doubts_at(clock.min(due), due, now, record_lost, peers);
    if out.is_empty() && clock < due { doubts_now(due, now, record_lost, peers) } else { out }
}

/// `doubts_now` for a dose that waited for `waking` (sleep or a pause held
/// it: its time, else): what looks back counts from the dose's time (a
/// record lost after it, a device apart closed before it, a line lost
/// around it, a device closed or exported after it), and only the moment a
/// device may have been opened for it counts from waking (picked up then,
/// or its alarm, held until waking, rung after: review of battery part C,
/// the sixth review's M1).
pub fn doubts_at(due: i64, waking: i64, now: i64, record_lost: Option<i64>, peers: &[Peer]) -> Vec<Doubt> {
    let mut out = Vec::new();
    // Doses due before the record was found broken or gone, in the day before;
    // and the rest of that day's: a dose of today is marked at any hour of
    // today (`health::may_answer` in the window), so a mark for it may have
    // been in what was lost, as `BROKEN_SPAN` holds for another device's lost line.
    if let Some(since) = record_lost.filter(|since| (due <= *since && *since - due < 86_400) || (due > *since && due < record_day_end(*since))) {
        out.push(Doubt::Record { since });
    }
    let phones = phones_counted(peers, now);
    for peer in peers.iter().filter(|p| counts(p, now)) {
        let device = named(peer, phones);
        // Its entry set aside, its clock far ahead of this one's: nothing it says is known.
        if peer.set_aside {
            out.push(Doubt::Ahead { device });
            continue;
        }
        // A line lost from around the dose's time may have been its answer:
        // one written before it, or within `BROKEN_SPAN` after (a dose marked
        // ahead of its time). The line is dated by its own time, never by when
        // it was found (a round read again finds an old one again).
        if peer.broken.is_some_and(|at| at >= due - BROKEN_SPAN) {
            out.push(Doubt::Broken { device });
            continue;
        }
        // Closed before the dose, it may open again around it to mark it: the
        // news of its opening comes after a while, as measured on its last
        // openings (`Peer::wake`), and it is known closed only once that while
        // went by, and `SKEW` more (a lead of its clock measured here is that
        // lead less the quickest news seen: its openings timed short by as
        // much; review of 10 October 2026, R8). None measured yet: as before,
        // at once. A phone put away is opened by its own alarm too, after the
        // dose (`ALARM_AFTER`): from then on, counted from its alarm, never
        // from the dose's time (review of battery part C, H2).
        let phone = peer.said.as_ref().is_some_and(|s| s.phone);
        let woke = peer.wake.is_none_or(|wake| now - opened_for(waking, now, phone) >= wake + SKEW);
        let Some(said) = &peer.said else {
            let closed = peer.closed && peer.heard <= peer.known_until;
            let quiet = closed && peer.delay.is_some_and(|d| d <= NEWS_IN) && (peer.known_until >= due + SKEW || woke);
            let fresh = peer.known_until >= due && now - peer.known_until <= FRESH;
            if !quiet && !fresh {
                out.push(Doubt::Unheard { device, until: peer.known_until, closed });
            }
            continue;
        };
        // Its entry came ahead of its records: what it last shared may hold the answer.
        if !peer.complete {
            out.push(Doubt::Coming { device, shared: said.exported });
            continue;
        }
        let closed = !said.working && said.closed >= said.started;
        let margin = SKEW + peer.ahead.max(0);
        if !said.doses {
            // Its answers never travel: known only if it was closed before the
            // dose was due, its clock maybe `SKEW` behind this one's, and the
            // news of an opening since had the time to come.
            if !(closed && said.closed + SKEW < due) {
                out.push(Doubt::Apart { device });
            } else if !woke {
                out.push(Doubt::Unheard { device, until: said.closed, closed: true });
            }
            continue;
        }
        if closed {
            // Closed after the dose (its clock, allowing `SKEW` and its lead):
            // its last export holds every answer it captured until then. Closed
            // before: it may have opened again since to mark it (a phone picked
            // up for that, its sync slow to wake: review of 5 October 2026, F21),
            // known only once the news of an opening had the time to come.
            if said.closed < due + margin && !woke {
                out.push(Doubt::Unheard { device, until: said.closed, closed: true });
            }
            continue;
        }
        let after = said.exported >= due + margin;
        let fresh = now - peer.seen <= FRESH && now - said.exported <= FRESH + margin;
        if !(after && fresh) {
            out.push(Doubt::Working { device, shared: said.exported, quiet: now - peer.seen > QUIET });
        }
    }
    out
}

/// The same, as a dose's reminder asks it, near its time: one rule, kept by
/// its name for its callers.
pub fn doubts(due: i64, now: i64, record_lost: Option<i64>, peers: &[Peer]) -> Vec<Doubt> {
    doubts_now(due, now, record_lost, peers)
}

/// `doubts_now`, at a phone's alarm whose own pull did not go through since
/// it began (`since`, Unix seconds): failed, or too slow, the sync app asked
/// instead. Of the devices in `heard`, an entry or a health claim saying more
/// came since: what they say is as fresh as the sync app makes it. Any other known
/// only by what it said before then, closed (or an older Sioul whose claims
/// say so), may have opened since and answered: said in doubt, as it was last
/// heard, never known (docs/health.md, "Knowing"). One in use stays as `FRESH`
/// has it: known only while its news is minutes old, which the alarm's own
/// wait already spends.
pub fn doubts_unread(due: i64, now: i64, record_lost: Option<i64>, peers: &[Peer], since: i64, heard: &std::collections::BTreeSet<String>) -> Vec<Doubt> {
    doubts_unread_at(due, due, now, record_lost, peers, since, heard)
}

/// `doubts_unread` for a dose that waited for `waking` (`doubts_at`).
pub fn doubts_unread_at(due: i64, waking: i64, now: i64, record_lost: Option<i64>, peers: &[Peer], since: i64, heard: &std::collections::BTreeSet<String>) -> Vec<Doubt> {
    let mut out = doubts_at(due, waking, now, record_lost, peers);
    let phones = phones_counted(peers, now);
    for peer in peers.iter().filter(|p| counts(p, now) && !heard.contains(&p.id)) {
        let device = named(peer, phones);
        let names = |doubt: &Doubt| match doubt {
            Doubt::Unheard { device: d, .. } | Doubt::Broken { device: d } | Doubt::Working { device: d, .. } | Doubt::Coming { device: d, .. } | Doubt::Apart { device: d } | Doubt::Ahead { device: d } => *d == device,
            Doubt::Record { .. } => false,
        };
        if out.iter().any(names) {
            continue;
        }
        let until = match &peer.said {
            Some(said) if said.working => continue,
            Some(said) => said.closed,
            None if peer.closed => peer.known_until,
            None => continue,
        };
        out.push(Doubt::Unheard { device, until: until.clamp(1, since.max(1)), closed: true });
    }
    out
}

/// One line per doubt said, for the sync's measures (the redesign's phase 0
/// baseline, a log only): the reason as its words name it
/// (`dose-doubt-<reason>`: record, never, closed, open, broken, working,
/// quiet, coming, apart, ahead), the device's id cut to its first eight
/// characters ("this" for this device's own record, "?" for a device whose
/// claim does not read), and how many minutes ago this device last heard it
/// (`Peer::seen` for a device with an entry, else `Peer::heard`; "never"), or
/// since its record was lost. Nothing of the dose: no name, no time, no
/// health content, nor the device's name.
pub fn doubt_lines(doubts: &[Doubt], peers: &[Peer], now: i64) -> Vec<String> {
    let minutes = |at: i64| if at <= 0 { "never".to_string() } else { ((now - at).max(0) / 60).to_string() };
    doubts
        .iter()
        .map(|doubt| {
            let (reason, device) = match doubt {
                Doubt::Record { since } => return format!("reason=record device=this age={}", minutes(*since)),
                Doubt::Unheard { device, until: 0, .. } => ("never", device),
                Doubt::Unheard { device, closed: true, .. } => ("closed", device),
                Doubt::Unheard { device, closed: false, .. } => ("open", device),
                Doubt::Broken { device } => ("broken", device),
                Doubt::Working { device, quiet: false, .. } => ("working", device),
                Doubt::Working { device, quiet: true, .. } => ("quiet", device),
                Doubt::Coming { device, .. } => ("coming", device),
                Doubt::Apart { device } => ("apart", device),
                Doubt::Ahead { device } => ("ahead", device),
            };
            let heard = peers.iter().find(|p| !device.id.is_empty() && p.id == device.id).map_or(0, |p| if p.said.is_some() && p.seen > 0 { p.seen } else { p.heard });
            let id: String = device.id.chars().take(8).collect();
            format!("reason={reason} device={} age={}", if id.is_empty() { "?" } else { id.as_str() }, minutes(heard))
        })
        .collect()
}

/// The first moment from `from` on, before `until`, at which a dose due at
/// `due` is known not taken (`doubts_now`) while nothing new is read: a
/// device closed before it becomes known so once the news of an opening had
/// the time to come (`Peer::wake`), a device in use only goes stale. None when
/// it is not known by `until`. For what is shown ahead of time (a phone's home
/// screen card): "check" until then.
pub fn known_from(due: i64, from: i64, until: i64, record_lost: Option<i64>, peers: &[Peer]) -> Option<i64> {
    known_from_at(due, due, from, until, record_lost, peers)
}

/// `known_from` for a dose its meal makes due at another time than its take's (`doubts_tied`).
pub fn known_from_tied(clock: i64, due: i64, from: i64, until: i64, record_lost: Option<i64>, peers: &[Peer]) -> Option<i64> {
    known_when(due, from, until, peers, |at| doubts_tied(clock, due, at, record_lost, peers).is_empty())
}

/// `known_from` for a dose that waited for `waking` (`doubts_at`).
pub fn known_from_at(due: i64, waking: i64, from: i64, until: i64, record_lost: Option<i64>, peers: &[Peer]) -> Option<i64> {
    known_when(waking, from, until, peers, |at| doubts_at(due, waking, at, record_lost, peers).is_empty())
}

/// The first moment from `from` on, before `until`, `known`: at `from`, or once the news of an
/// opening around `waking`, or by the alarm then, had the time to come.
fn known_when(waking: i64, from: i64, until: i64, peers: &[Peer], known: impl Fn(i64) -> bool) -> Option<i64> {
    let phone = |p: &Peer| p.said.as_ref().is_some_and(|s| s.phone);
    let after_alarm = peers.iter().filter(|p| phone(p)).filter_map(|p| p.wake).map(|w| waking + ALARM_AFTER + w + SKEW);
    let mut moments: Vec<i64> = std::iter::once(from).chain(peers.iter().filter_map(|p| p.wake).map(|w| waking + w + SKEW)).chain(after_alarm).filter(|t| *t >= from && *t < until).collect();
    moments.sort_unstable();
    moments.dedup();
    moments.into_iter().find(|t| known(*t))
}

/// Until when a dose due at `due`, known not taken at `from` (`doubts_now`),
/// stays known while nothing new is read (a device in use goes stale after
/// `FRESH`): the first moment it is not, else `until`; 0 when it is not known
/// at `from`. For what is shown ahead of time (a phone's home screen card).
pub fn known_until(due: i64, from: i64, until: i64, record_lost: Option<i64>, peers: &[Peer]) -> i64 {
    known_until_tied(due, due, from, until, record_lost, peers)
}

/// `known_until` for a dose its meal makes due at another time than its take's (`doubts_tied`).
pub fn known_until_tied(clock: i64, due: i64, from: i64, until: i64, record_lost: Option<i64>, peers: &[Peer]) -> i64 {
    let doubted = |at: i64| !doubts_tied(clock, due, at, record_lost, peers).is_empty();
    if doubted(from) {
        return 0;
    }
    let mut ends: Vec<i64> = Vec::new();
    for peer in peers {
        match &peer.said {
            Some(said) => {
                let margin = SKEW + peer.ahead.max(0);
                ends.push(peer.seen + FRESH + 1);
                ends.push(said.exported + FRESH + margin + 1);
                // A phone put away, opened by its alarm: unknown again from then.
                if said.phone && peer.wake.is_some() {
                    ends.extend([clock.min(due) + ALARM_AFTER, due + ALARM_AFTER]);
                }
            }
            None => ends.push(peer.known_until + FRESH + 1),
        }
    }
    ends.retain(|t| *t > from && *t < until);
    ends.sort_unstable();
    ends.dedup();
    ends.into_iter().find(|t| doubted(*t)).unwrap_or(until)
}

/// What the body's files hold is yours alone: on Unix, readable by you only
/// (0600), whatever the system's default for new files.
pub(crate) fn keep_private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = crate::files::set_permissions(path, crate::files::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// The witnesses of a record of the doses (the marks, `health-state.toml`;
/// each dose's record, `health-doses.toml`), made the first time it is
/// written: gone, or of no bytes, with a witness there, it was lost, not
/// never written. One beside it; one apart, in the data folder with the
/// medicines, for a record in its usual place, the state folder: a state
/// folder wiped whole (a reset, a backup put back without it) takes the
/// record and the witness beside it, never that one (review of 5 October
/// 2026, F22).
pub(crate) fn witnesses(path: &Path) -> Vec<PathBuf> {
    let name = path.file_name().map(|n| format!(".{}.written", n.to_string_lossy())).unwrap_or_default();
    let mut all = vec![path.with_file_name(&name)];
    #[cfg(test)]
    let apart = APART.with(|apart| apart.borrow().as_ref().map(|dir| dir.join(&name)));
    // Kept in the other folder too: a record of the state folder's in the data
    // folder's, the health file of the data folder's in the state folder's.
    #[cfg(not(test))]
    let apart = if path.parent() == Some(crate::config::state_dir().as_path()) {
        Some(crate::config::data_dir().join(&name))
    } else if path.parent() == Some(crate::config::data_dir().as_path()) {
        Some(crate::config::state_dir().join(&name))
    } else {
        None
    };
    all.extend(apart.filter(|apart| !all.contains(apart)));
    all
}

#[cfg(test)]
thread_local! {
    /// Where the witness apart is kept, in this test's thread (else none).
    pub(crate) static APART: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Whether a record of the doses was written here before (`witnesses`).
pub fn witnessed(path: &Path) -> bool {
    witnesses(path).iter().any(|witness| witness.present())
}

/// A record of the doses written next to its place, its bytes on the disk
/// before it takes its name (a phone's file system may keep the name of a
/// file whose bytes a crash lost: a record of no bytes), then its folder's
/// change made to last; its witnesses made when missing.
pub fn write_witnessed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_synced(path, bytes)?;
    // Once the bytes have the name, made when missing: a witness that could
    // not be made (a full disk) never says the write failed, which it did not
    // (review of 36002ea's check, low 23: a mark written, its move put back).
    witness(path);
    Ok(())
}

/// The witnesses of a file written here (`witnesses`), made when missing:
/// from then on, the file gone or emptied reads as lost (`witnessed`), never
/// as a store that was never written. A witness that cannot be made is let go.
pub fn witness(path: &Path) {
    for witness in witnesses(path) {
        if !witness.present() {
            if let Some(folder) = witness.parent() {
                let _ = crate::files::create_dir_all(folder);
            }
            let _ = crate::files::write(&witness, "");
        }
    }
}

/// Written next to its place, its bytes on the disk before it takes the
/// name, then its folder's change made to last: never half a file, never a
/// name over bytes a crash lost. Yours alone.
pub fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let parent = path.parent().unwrap_or(Path::new("."));
    crate::files::create_dir_all(parent).map_err(fail)?;
    // Next to its place, then moved: a dose marked is never lost to half a file.
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let temporary = path.with_file_name(format!("{name}.new"));
    let mut file = crate::files::File::create(&temporary).map_err(fail)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(fail)?;
    drop(file);
    keep_private(&temporary);
    crate::files::rename(&temporary, path).map_err(fail)?;
    #[cfg(unix)]
    let _ = crate::files::File::open(parent).and_then(|dir| dir.sync_all());
    Ok(())
}

/// One dose to take.
#[derive(Debug, Clone, PartialEq)]
pub struct Dose {
    /// `<medicine>@<Unix seconds>`: what marks it taken.
    pub key: String,
    pub medicine: String,
    pub name: String,
    pub dose: String,
    /// When it falls due: its take's time on the clock, or, for a take tied
    /// to a meal, the moment its meal gives it that day (`dosemeals`).
    pub at: Zoned,
    /// Its take's time on the clock (Unix seconds, the one in `key`) when
    /// `at` differs from it: a take tied to a meal, moved by its meal.
    pub set: Option<i64>,
    /// The meal it follows, for its words; none for a take not tied.
    pub meal: Option<crate::dosemeals::DoseMeal>,
}

/// How many minutes back a dose its meal made due is looked for, to be reminded at its clock
/// time (`HealthState::to_remind`): twelve hours, the span the Porch keeps a dose in view.
const TO_REMIND_BACK: i64 = 12 * 60;

impl Dose {
    /// The moment its first reminder counts from at `now` (Unix seconds): when it falls due; or
    /// its take's time on the clock, once come, when its meal put it more than `minutes` before now.
    pub fn remind_from(&self, now: i64, minutes: i64) -> i64 {
        let at = self.at.timestamp().as_second();
        if at < now - minutes * 60 && self.clock() > at && self.clock() <= now { self.clock() } else { at }
    }

    /// Its take's time on the clock (Unix seconds): the one in its key, its
    /// record's `due`, whatever its meal made of `at`.
    pub fn clock(&self) -> i64 {
        self.set.unwrap_or_else(|| self.at.timestamp().as_second())
    }

    /// What `doubts_at` is given for it, `waking` being the waking this
    /// device waited for before it reminded (the moment it fell due here
    /// when it waited for none): the earliest moment it could be answered
    /// anywhere (a device that does not know its meal moved reminds at the
    /// clock time), and the moment from which this device may have been
    /// opened for it. The doubt's rule itself is not changed.
    pub fn doubt_times(&self, waking: i64) -> (i64, i64) {
        let at = self.at.timestamp().as_second();
        (at.min(self.clock()), at.max(waking))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrandKind {
    /// Fetch the medicines at the pharmacy.
    Refill,
    /// See the doctor for a new prescription.
    Renew,
}

/// Something to do for a prescription, from a day on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    /// Unique to its turn: the task made for it is made once.
    pub key: String,
    pub prescription: String,
    pub kind: ErrandKind,
    /// From when the task can start.
    pub day: Date,
    /// The prescription's title; a medicine's name for one bought freely
    /// (`prescription` is then empty).
    pub title: String,
    /// What the task's note says: the usual order (« 3 boxes »), or each
    /// medicine running low, one a line. "" none.
    pub note: String,
    /// An errand by stock: the supply whose stock ends (the first of them). "" by date.
    pub supply: String,
    /// The other keys this one task stands for (several medicines of one
    /// prescription running low together): recorded with `key` once made.
    pub also: Vec<String>,
}

impl Default for Errand {
    fn default() -> Errand {
        Errand { key: String::new(), prescription: String::new(), kind: ErrandKind::Refill, day: Date::constant(1970, 1, 1), title: String::new(), note: String::new(), supply: String::new(), also: Vec::new() }
    }
}

/// What an errand's task is titled, in each language Sioul writes: its
/// title's words around the prescription's ("Pharmacy: …", "Doctor: renew
/// the prescription for …"). Only what the agenda calls an errand by
/// (`errand_kind_of_title`): what makes a task an errand is Sioul's own mark
/// on it or the record (`is_errand`), never a word.
struct ErrandWords {
    /// The words around a prescription's title in an errand's title, and which errand they make.
    titles: Vec<(String, String, ErrandKind)>,
}

fn errand_words() -> &'static ErrandWords {
    static WORDS: std::sync::OnceLock<ErrandWords> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        // Where the prescription's title goes: a character no title holds.
        const MARK: &str = "\u{1}";
        let mut words = ErrandWords { titles: Vec::new() };
        for (language, _) in crate::i18n::LANGUAGES {
            let tr = crate::i18n::Translator::new(language);
            for (id, kind) in [("health-errand-refill", ErrandKind::Refill), ("health-errand-renew", ErrandKind::Renew)] {
                let mut args = crate::i18n::args();
                args.set("title", MARK);
                // Words around it, never the title alone: that would be every task.
                if let Some((before, after)) = tr.text(id, Some(&args)).split_once(MARK).filter(|(before, after)| !before.trim().is_empty() || !after.trim().is_empty()) {
                    words.titles.push((before.to_string(), after.to_string(), kind));
                }
            }
        }
        words
    })
}

/// The mark Sioul writes on the task it makes for an errand:
/// `X-SIOUL-ERRAND:REFILL` or `X-SIOUL-ERRAND:RENEW`. It travels with the
/// task to every device and server that keeps a task's own lines (CalDAV,
/// the files of a local list), so that a device whose record is lost still
/// knows the errand (docs/health.md, "Errands").
pub const ERRAND: &str = "X-SIOUL-ERRAND";

/// The mark's line for an errand of this kind ("refill", "renew").
pub fn errand_line(kind: &str) -> String {
    format!("{ERRAND}:{}", kind.trim().to_ascii_uppercase())
}

/// The kind a mark's value says, as a task keeps it ("refill", "renew");
/// another value, from a later Sioul, still marks an errand: "refill" then,
/// the plainer of the two.
pub fn errand_marker_of(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "" => String::new(),
        "renew" => "renew".into(),
        _ => "refill".into(),
    }
}

/// A form's or a tool's word for the mark (`TaskEdit::errand`): "refill" or
/// "renew" sets it, "" or "none" takes it away; another word changes nothing.
pub fn errand_edit_of(word: &str) -> Option<String> {
    match word.trim().to_ascii_lowercase().as_str() {
        "refill" => Some("refill".into()),
        "renew" => Some("renew".into()),
        "" | "none" => Some(String::new()),
        _ => None,
    }
}

impl ErrandKind {
    /// Its word in the mark and in a task's `errand` ("refill", "renew").
    pub fn word(self) -> &'static str {
        match self {
            ErrandKind::Refill => "refill",
            ErrandKind::Renew => "renew",
        }
    }
}

/// Whether a task is a pharmacy or renewal errand Sioul made
/// (`Health::errands`): by Sioul's own mark on it (`ERRAND`, `Task::errand`)
/// or by its UID among the errands' tasks the record keeps (`recorded`:
/// `HealthState::errand_uids`, which also holds the ids a list that keeps no
/// line of Sioul's gave them: Google Tasks). Never by a category nor a title:
/// a task the person tags "health" or titles "Pharmacy: …" is their own task,
/// named by its own title and treated as any other (12 December 2026).
pub fn is_errand(task: &crate::tasks::Task, recorded: &std::collections::BTreeSet<String>) -> bool {
    !task.errand.is_empty() || recorded.contains(&task.uid)
}

/// The errands' tasks the record keeps (`HealthState::errands`, by key)
/// that do not carry Sioul's mark yet, with the kind their key says: those
/// made before the mark existed (12 December 2026), whose mark is written
/// once from the record (the window's health minute, through its own writes
/// with Undo), so that other devices and a lost record still know them.
/// Only a task that keeps lines of Sioul's: one that can be written and kept
/// the category Sioul gave it (a Google list keeps neither, and is known by
/// the record's id there). Nothing for a task already marked: written once.
pub fn unmarked_errands(record: &BTreeMap<String, String>, tasks: &[crate::tasks::Task]) -> Vec<(String, ErrandKind)> {
    record
        .iter()
        .filter(|(key, _)| !key.ends_with(ELSEWHERE))
        .filter_map(|(key, uid)| {
            let task = tasks.iter().find(|t| &t.uid == uid && t.errand.is_empty() && !t.read_only && !t.categories.is_empty())?;
            Some((task.uid.clone(), if key.starts_with("renew:") { ErrandKind::Renew } else { ErrandKind::Refill }))
        })
        .collect()
}

/// Which errand a title is, in any language Sioul writes ("Pharmacy: …",
/// "Doctor: renew the prescription for …"): a pharmacy's or a renewal's;
/// what the agenda names an errand's things by, never by its prescription
/// (the unified agenda, decision 7). Read only for what is already an
/// errand (`is_errand`): a title never makes one.
pub fn errand_kind_of_title(title: &str) -> Option<ErrandKind> {
    let title = title.trim();
    // Anywhere in the title: after "Prepare: " (a task on its appointment),
    // after a date (a note made from it), the prescription's title after the
    // words, and something there (the check of ef8c0ca, item 2).
    errand_words()
        .titles
        .iter()
        .find(|(before, after, _)| {
            title.match_indices(before.as_str()).any(|(at, _)| {
                let rest = &title[at + before.len()..];
                rest.len() > after.len() && rest.ends_with(after.as_str()) && !rest[..rest.len() - after.len()].trim().is_empty()
            })
        })
        .map(|(_, _, kind)| *kind)
}

/// What is marked of the doses and done of the errands, kept apart from the
/// health file: `$XDG_STATE_HOME/sioul/health-state.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HealthState {
    /// Doses marked taken, by key, when (Unix seconds); kept a week.
    #[serde(default)]
    pub taken: BTreeMap<String, i64>,
    /// Doses already reminded, by key; kept a week.
    #[serde(default)]
    pub reminded: BTreeMap<String, i64>,
    /// Reminders a phone took away because their dose had left the schedule
    /// (moved by a correction or a late Taken elsewhere, its medicine changed
    /// or paused), by dose key: the reminded stamp they had then. A dose held
    /// again and unmarked whose stamp here is still its `reminded` one counts
    /// as not reminded (`reminded_now`): armed, rung and reminded again, as
    /// any dose not reminded (the A4 check, #8: until then nothing reminded
    /// it again once its move was undone). Kept while it is that stamp.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub taken_away: BTreeMap<String, i64>,
    /// Doses whose reminder was not shown, or not known shown, while Sioul
    /// ran, by key, when it was tried; kept a week. Not a reminder: such a
    /// dose is still asked about afterwards, under its own heading, since
    /// Sioul ran (`unanswered`), and another device reminds it (a phone's
    /// alarm). What each device did, and whether it may have shown, is in
    /// each dose's reminders (`dose_reminders`, a file of its own); this table
    /// says it to an older Sioul (0.0.4, 0.0.5), which reads it as a reminder
    /// not shown, never as one given: its alarm reminds the dose, plainly, as
    /// it always did. 0.0.3 knows no such table: the dose is not reminded
    /// there either. Written only when there is one: an older Sioul's file
    /// stays as it was.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unshown: BTreeMap<String, i64>,
    /// Doses answered "not taken" when asked afterwards, by key; kept a week.
    #[serde(default)]
    pub not_taken: BTreeMap<String, i64>,
    /// Doses whose take moved the next ones, by key: where they started
    /// before and after (`Health::taken_at`); kept with the mark.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub moved: BTreeMap<String, [i64; 2]>,
    /// Errands whose task was made, by key.
    #[serde(default)]
    pub errands: BTreeMap<String, String>,
    /// Chats: the day counted, the minutes used that day, and covered until when.
    #[serde(default, deserialize_with = "crate::budget::dates::optional")]
    pub chat_day: Option<Date>,
    /// Never written while 0, as none: a record started again after a repair
    /// holds no minutes of its own, so it sends none over what the others'
    /// records hold (the day's chat minutes reset on every device after a
    /// repair: review of 15 October 2026, RV-P4 and RF-J). Read as before, 0
    /// when missing; an older Sioul reads it the same.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub chat_minutes: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chats_locked_until: Option<i64>,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// Why the doses' record cannot be trusted: what it held is not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsound {
    /// It does not read: half written, broken by hand, or by a disk.
    Unreadable,
    /// It is gone, though it was written here before (its witness says so).
    Lost,
}

/// A change to the doses' record that could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The record cannot be trusted: nothing is written over it.
    Unsound(Unsound),
    /// It could not be written (a full disk): what it says.
    Write(String),
}

impl From<crate::filelock::LockRefused> for Problem {
    fn from(refused: crate::filelock::LockRefused) -> Problem {
        Problem::Write(refused.to_string())
    }
}

/// What follows an errand's key in the record where the id a list that
/// keeps no UID gave its task is kept (`HealthState::note_elsewhere`).
pub const ELSEWHERE: &str = "#elsewhere";

impl HealthState {
    /// The dose of the medicine `id` whose take, still marked, moved its start to `from`.
    pub fn start_moved(&self, id: &str, from: i64) -> Option<&str> {
        let mine = |key: &str| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id);
        self.moved.iter().filter(|(key, [before, after])| mine(key) && *after == from && after != before && self.taken.contains_key(*key)).max_by_key(|(key, _)| self.taken.get(*key).copied()).map(|(key, _)| key.as_str())
    }

    /// The last take marked of the medicine `id` that its start `from` follows, doses `step`
    /// seconds apart: its dose, when it was taken, and where the doses start after it. It moved
    /// the start there; or it moved nothing, taken at its very time, or marked before a first time
    /// was typed: the doses go on as the schedule has them.
    fn last_take(&self, id: &str, from: i64, step: i64) -> Option<(&str, i64, i64)> {
        let moved = self.start_moved(id, from).and_then(|key| Some((key, *self.taken.get(key)?, from)));
        let on_time = self.taken.iter().filter_map(|(key, at)| {
            let due: i64 = key.rsplit_once('@').filter(|(medicine, _)| *medicine == id)?.1.parse().ok()?;
            let held = step > 0 && due >= from && (due - from) % step == 0;
            let moves = self.moved.get(key).is_some_and(|[before, after]| before != after);
            (held && !moves).then_some((key.as_str(), *at, if (at - due).abs() <= 60 || self.moved.contains_key(key) { due } else { due.max(*at) } + step))
        });
        moved.into_iter().chain(on_time).max_by_key(|(_, _, start)| *start)
    }

    /// Whether the dose of the medicine `id` due at `due` was reminded, or maybe, and is not
    /// answered: it may have been taken.
    fn rang(&self, id: &str, due: i64) -> bool {
        let key = format!("{id}@{due}");
        (self.reminded.contains_key(&key) || self.unshown.contains_key(&key)) && !self.taken.contains_key(&key) && !self.not_taken.contains_key(&key)
    }

    /// Whether the person was told of the dose of the medicine `id` due at `due`, or answered it
    /// not taken; not marked taken.
    fn met(&self, id: &str, due: i64) -> bool {
        let key = format!("{id}@{due}");
        self.rang(id, due) || (self.not_taken.contains_key(&key) && !self.taken.contains_key(&key))
    }

    /// Whether a dose of the medicine `id` later than a take at `taken`, from the one its move led
    /// to, at `after`, was reminded, maybe, or said not taken, under whichever interval, marked since or
    /// not: the doses stay as they are, whatever time the take is corrected to.
    pub fn met_from(&self, id: &str, taken: i64, after: i64) -> bool {
        let due = |key: &String| key.rsplit_once('@').filter(|(medicine, _)| *medicine == id).and_then(|(_, due)| due.parse::<i64>().ok());
        self.reminded.keys().chain(self.unshown.keys()).chain(self.not_taken.keys()).filter_map(due).any(|due| due > taken && due >= after)
    }

    /// Whether the dose of the medicine `id` due at `due` is marked taken, or said not taken.
    fn answered(&self, id: &str, due: i64) -> bool {
        let key = format!("{id}@{due}");
        self.taken.contains_key(&key) || self.not_taken.contains_key(&key)
    }

    /// What a change of interval counts from (`Schedule::next_with`).
    pub fn rhythm(&self, medicine: &Medicine, backs: &crate::dose_backs::DoseBacks) -> Rhythm {
        let Schedule::Hours { hours, from } = medicine.schedule else { return Rhythm::default() };
        self.rhythm_from(&medicine.id, from, i64::from(hours) * HOUR, backs.changed(&medicine.id))
    }

    /// The same for the medicine `id`, its doses `step` seconds apart from `from`, its interval last
    /// changed at `changed`.
    fn rhythm_from(&self, medicine: &str, from: i64, step: i64, changed: Option<i64>) -> Rhythm {
        let due = |key: &String| key.rsplit_once('@').filter(|(id, _)| *id == medicine)?.1.parse::<i64>().ok();
        Rhythm {
            took: self.last_take(medicine, from, step).map(|(_, taken, start)| (taken, start)),
            changed,
            reminded: self.reminded.keys().chain(self.unshown.keys()).filter(|key| !self.taken.contains_key(*key)).filter_map(due).collect(),
            refused: self.not_taken.keys().filter_map(due).collect(),
            told: false,
        }
    }

    /// Whether the start `from` of the medicine `id` is a first time typed, by an earlier Sioul too,
    /// which notes nothing: later than every take marked and than where their moves end, and nothing
    /// known leads there. No move, no take back, no take `step` seconds before it; nor a mark since
    /// gone, which a change of interval said `step` seconds before it or later could have been of.
    /// Nor does a take back count where a mark's move kept from that start to itself says that it
    /// was typed there. It stays, and no take moves it.
    fn typed(&self, id: &str, step: i64, from: i64, backs: &crate::dose_backs::DoseBacks) -> bool {
        let mine = |key: &str| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id);
        self.taken.iter().all(|(key, at)| !mine(key) || (*at < from && at + step != from))
            && self.moved.iter().all(|(key, [before, after])| !mine(key) || before == after || (from != *before && from != *after && (from > *after || !self.taken.contains_key(key))))
            && (self.moved.iter().any(|(key, ends)| mine(key) && *ends == [from, from] && self.taken.contains_key(key)) || backs.of(id).all(|[before, after, _]| from != before && from != after))
            && backs.changed(id).is_none_or(|at| at + step < from)
    }

    /// Where the medicine `id` starts at `now`, its doses `step` seconds apart from `from` in its file,
    /// and the move to keep with a mark when one holds it there: where its marks lead (`by_marks`).
    ///
    /// But **the last dose reminded and not answered is never left out by a start before it**: a
    /// device that had not read the others reminded it by another schedule, and it may have been
    /// taken. The doses go on from it, and the next one comes a whole interval after it. Later than
    /// every take marked and than every dose said not taken, that is; none later than `now`, as a
    /// clock far ahead would have it; none due before a first time was last typed
    /// (`DoseBacks::typed_at`), which stands. Nor one whose next dose is past by more than the half
    /// hour in which it is reminded: the marks lead then, and what comes is later still. And with no take marked nothing could
    /// keep the move, for an older Sioul to follow it: the doses go on as the marks leave them.
    fn stands(&self, id: &str, step: i64, from: i64, backs: &crate::dose_backs::DoseBacks, now: i64) -> (i64, Option<(String, [i64; 2])>) {
        let (start, held) = self.by_marks(id, step, from, backs);
        let due = |key: &String| key.rsplit_once('@').filter(|(medicine, _)| *medicine == id).and_then(|(_, due)| due.parse::<i64>().ok());
        let Some((key, at)) = self.taken.iter().filter(|(key, _)| due(key).is_some()).max_by_key(|(_, at)| **at) else { return (start, held) };
        let after = self.not_taken.keys().filter_map(due).chain([*at]).chain(backs.typed_at(id)).chain([start]).max().unwrap_or(start);
        let told = self.reminded.keys().chain(self.unshown.keys()).filter_map(due).filter(|due| *due > after && *due <= now && self.rang(id, *due)).max();
        match told {
            Some(told) if step > 0 && (told - start) % step != 0 && now <= told + step + REMIND_LATE && self.moved.get(key) != Some(&[start, start]) && !self.typed(id, step, from, backs) => (told, Some((key.clone(), [start, told]))),
            _ => (start, held),
        }
    }

    /// Where the medicine `id` starts by its marks alone (`led_to`), its last take marked where the interval of now was
    /// not read yet included: a later dose had been reminded there, which that mark left where it was
    /// (`Health::take`), and which the schedule of now does not hold. The last dose reminded since
    /// and not answered stays; none, the doses come no sooner than the interval of now after that take.
    fn by_marks(&self, id: &str, step: i64, from: i64, backs: &crate::dose_backs::DoseBacks) -> (i64, Option<(String, [i64; 2])>) {
        let (start, held) = self.led_to(id, step, from, backs);
        let mine = |key: &String| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id);
        let last = self.taken.iter().filter(|(key, _)| mine(key)).max_by_key(|(_, at)| **at);
        let Some((key, at, stays)) = last.and_then(|(key, at)| self.moved.get(key).filter(|[before, after]| before == after).map(|[stays, _]| (key, *at, *stays))) else { return (start, held) };
        if step <= 0 || stays <= start || (stays - start) % step == 0 || start > at || backs.changed(id).is_none() || backs.of(id).any(|[_, after, _]| after == stays) || self.typed(id, step, from, backs) {
            return (start, held);
        }
        let told = self.reminded.keys().chain(self.unshown.keys()).filter(|key| mine(key)).filter_map(|key| key.rsplit_once('@')?.1.parse::<i64>().ok()).filter(|due| *due >= stays && self.rang(id, *due)).max();
        let end = told.unwrap_or(at + step);
        (end, Some((key.clone(), [start, end])))
    }

    /// Where the medicine `id`, its doses `step` seconds apart, starts by every move and every
    /// take back known, from the start `from` its file has (`Health::mend_shifts`); and, when a
    /// dose marked without a move is what holds it there, the move to keep with that mark.
    ///
    /// Two devices can each have said a start that the other's word leads away from: the moves and
    /// the restores then go round. The latest of those words is where it stands, wherever the
    /// round was entered, however many times this is asked.
    fn led_to(&self, id: &str, step: i64, from: i64, backs: &crate::dose_backs::DoseBacks) -> (i64, Option<(String, [i64; 2])>) {
        if self.typed(id, step, from, backs) {
            return (from, None);
        }
        let mine = |key: &str| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id);
        struct Move<'a> {
            key: &'a str,
            before: i64,
            after: i64,
            /// Where it ended under an older interval.
            then: i64,
            /// When its mark was taken; none known: the earliest.
            taken: i64,
            marked: bool,
        }
        let moves: Vec<Move> = self
            .moved
            .iter()
            .filter(|(key, _)| mine(key) && self.taken_back_at(key, backs).is_none())
            .map(|(key, moved)| {
                let [before, after] = self.move_now(key, step, backs).unwrap_or(*moved);
                Move { key, before, after, then: moved[1], taken: self.taken.get(key).copied().unwrap_or(i64::MIN), marked: self.taken.contains_key(key) }
            })
            .filter(|m| m.before != m.after)
            .collect();
        // The moves that only a dose since said not taken held (`move_now`): each leads back to its dose.
        let gone: Vec<(i64, i64)> = self.moved.iter().filter(|(key, [before, after])| mine(key) && before != after && self.taken.contains_key(*key)).filter_map(|(key, [_, then])| self.move_now(key, step, backs).filter(|[before, after]| before == after).map(|[before, _]| (*then, before))).collect();
        // What was taken back; a move written elsewhere meanwhile goes with its mark.
        let over = self.moved.iter().filter(|(key, _)| mine(key)).filter_map(|(key, [before, after])| self.taken_back_at(key, backs).filter(|_| !backs.says(key, *after)).map(|at| [*before, *after, at]));
        let restores: Vec<[i64; 3]> = backs.of(id).chain(over).filter(|[before, after, _]| before != after).collect();
        // Whether a take still marked moved the doses there.
        let ended = |start: i64| moves.iter().any(|m| m.marked && m.after == start);
        // Where a start leads, and when that was said.
        let next = |start: i64| -> Option<(i64, i64)> {
            if let Some(m) = moves.iter().find(|m| m.then == start && m.after != start) {
                return Some((m.after, i64::MIN));
            }
            if let Some((_, before)) = gone.iter().find(|(then, before)| *then == start && *before != start) {
                return Some((*before, i64::MIN));
            }
            // Moved from there since: the latest mark's.
            if let Some(m) = moves.iter().filter(|m| m.before == start).max_by_key(|m| (m.taken, m.after)) {
                return Some((m.after, m.taken));
            }
            // Put back where it was, unless a move still marked ends there.
            if ended(start) {
                return None;
            }
            restores.iter().filter(|[_, after, _]| *after == start).max_by_key(|[before, _, at]| (*at, *before)).map(|[before, _, at]| (*before, *at))
        };
        let led = |from: i64| -> i64 {
            let mut way: Vec<(i64, i64, i64)> = Vec::new();
            let mut stands = from;
            while let Some((to, at)) = next(stands) {
                if let Some(round) = way.iter().position(|(start, _, _)| *start == stands) {
                    return way[round..].iter().max_by_key(|(_, to, at)| (*at, *to)).map_or(stands, |(_, to, _)| *to);
                }
                way.push((stands, to, at));
                stands = to;
            }
            stands
        };
        // Never before the end of a move still marked; and where that leads, as the next minute would.
        let floor = moves.iter().filter(|m| m.marked).map(|m| m.after).max();
        let mut stands = led(from);
        if let Some(floor) = floor.filter(|floor| *floor > stands) {
            stands = led(floor).max(floor);
        }
        // A start after that take, reminded and not answered, or that the last change of interval
        // found due: a dose left open.
        let changed = backs.changed(id);
        let holds = |at: i64| stands > at && (self.rang(id, stands) || changed.is_some_and(|change| stands < change));
        // Nor sooner than the interval after a dose taken since at its very time, which moved
        // nothing, on a device whose schedule was not this one; or whose move went with a take
        // back that another device wrote before it read this take.
        let alone = || {
            let of = |(key, at): (&'_ String, &i64)| Some((key.clone(), *at, key.rsplit_once('@').filter(|(medicine, _)| *medicine == id)?.1.parse::<i64>().ok()?));
            self.taken.iter().filter(|(key, _)| !self.moved.contains_key(*key)).filter_map(of).filter(|(key, at, due)| (at - due).abs() <= 60 || backs.of_dose(key).is_some())
        };
        if step <= 0 {
            return (stands, None);
        }
        // An earlier take's move ends after the last one's, made under a longer interval elsewhere;
        // or the interval was changed by a device that had not read the last take: that take has its
        // own interval all the same.
        if let Some(last) = moves.iter().filter(|m| m.marked).max_by_key(|m| m.taken)
            && alone().all(|(_, at, _)| at <= last.taken)
            && !holds(last.taken)
            && stands < last.taken + step
            && (floor.is_some_and(|floor| floor > last.after && floor == stands) || (changed.is_some() && stands > last.taken && stands != last.after))
        {
            return (last.taken + step, Some((last.key.to_string(), [last.before, last.taken + step])));
        }
        let since = moves.iter().filter(|m| m.marked).map(|m| m.taken).max().unwrap_or(i64::MIN);
        if !ended(stands) && let Some((key, _, due)) = alone().max_by_key(|(_, at, _)| *at).filter(|(_, at, _)| *at > since && at + step == stands) {
            // The file says it already.
            return (stands, Some((key, [floor.unwrap_or(due), stands])));
        }
        let held = |due: i64| due >= stands && (due - stands) % step == 0;
        // Where the doses go on after the last of this schedule taken.
        let follows = alone().filter(|(_, _, due)| held(*due)).map(|(_, _, due)| due + step).max().unwrap_or(stands);
        match alone().filter(|(_, at, due)| *at > since && !holds(*at) && at + step > follows && !(held(*due) && at - due <= 60)).max_by_key(|(_, at, _)| *at) {
            Some((key, at, _)) => (at + step, Some((key, [stands, at + step]))),
            None => (stands, None),
        }
    }

    /// The move the dose `key`'s take made, as the interval its medicine has now (`step`, seconds)
    /// has it:
    ///
    /// - It ended by the last change of interval (`DoseBacks::changed`): the dose it led to was due
    ///   then, and stays where it is.
    /// - It ends after it, made under another interval, here or on a device that had not read the
    ///   change yet: the interval of now after that take, never before the change.
    ///
    /// - It was there only for a dose reminded elsewhere (`stands`), and that dose was said not taken
    ///   since: it ends the interval after its take, as before; or, taken at its very time, it moves
    ///   nothing any more.
    ///
    /// What it was moved from is then the dose itself, as it is for a move made under another
    /// interval whose schedule of now, counted from there, does not hold it: taken back, the dose
    /// is open again and the next one a whole interval after it.
    pub fn move_now(&self, key: &str, step: i64, backs: &crate::dose_backs::DoseBacks) -> Option<[i64; 2]> {
        let [before, after] = *self.moved.get(key)?;
        let (Some(taken), Some((id, due))) = (self.taken.get(key), key.rsplit_once('@').and_then(|(id, due)| Some((id, due.parse::<i64>().ok()?)))) else { return Some([before, after]) };
        if before == after || step <= 0 {
            return Some([before, after]);
        }
        let changed = backs.changed(id);
        if changed.is_none() && self.not_taken.contains_key(&format!("{id}@{after}")) {
            // Sooner than the interval after that take: a time corrected to an earlier one ends later.
            if (taken - due).abs() <= 60 && after - taken + 60 < step {
                return Some([before, before]);
            }
            if before == taken + step && due != before {
                return Some([due, before]);
            }
        }
        let due_then = after > *taken && changed.is_some_and(|at| after < at);
        // No whole number of hours after its mark: one of the two was written last by another device,
        // or the mark's time was corrected. Only the last take has its interval, never sooner; and
        // not once a dose after it was reminded or answered, which stays (`Health::open_after`).
        let last = || self.taken.iter().filter(|(key, _)| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id)).all(|(_, at)| at <= taken);
        let again = !due_then && if changed == Some(after) { taken + step > after && !self.rang(id, after) && !self.taken.contains_key(&format!("{id}@{after}")) } else { !self.met_from(id, *taken, after) && if whole_hours(*taken, after) { changed.is_some() && (after - taken - step).abs() > 60 } else { after - taken + 60 < step && last() } };
        let other = (after - taken - step).abs() > 60 && (due - before) % step != 0;
        let from = if before < due && (again || other) { due } else { before };
        // Only the last take's next dose can be due now since the change.
        let end = if again { (taken + step).max(changed.filter(|_| last()).unwrap_or(i64::MIN)) } else { after };
        // Ending where it began, it would say nothing of the take: it began at the dose.
        Some([if from == end { due } else { from }, end])
    }

    /// When the mark of the dose `key` was taken back, where its move is still here: written by a
    /// device that had not read the take back.
    fn taken_back_at(&self, key: &str, backs: &crate::dose_backs::DoseBacks) -> Option<i64> {
        if self.taken.contains_key(key) { None } else { backs.of_dose(key) }
    }

    /// The moves of the medicines taken every few hours set as their intervals of now have them
    /// (`move_now`), and one given to a dose taken at its very time when the start must follow it
    /// (`stands`), kept so that a device that knows no interval's change follows them. Returns
    /// those that end elsewhere: the dose, where its move ended, where the start goes now, and when
    /// that was said: `at`, the time of asking, or that of the take back a move goes with.
    pub fn paced(&mut self, health: &Health, backs: &crate::dose_backs::DoseBacks, at: i64) -> Vec<(String, i64, i64, i64)> {
        let typed: Vec<&str> = health.medicines.iter().filter(|m| matches!(m.schedule, Schedule::Hours { hours, from } if self.typed(&m.id, i64::from(hours) * HOUR, from, backs))).map(|m| m.id.as_str()).collect();
        let follows = |key: &&String| key.rsplit_once('@').is_some_and(|(id, _)| !typed.contains(&id));
        let now: Vec<(String, [i64; 2])> = self.moved.keys().filter(follows).filter_map(|key| Some((key.clone(), self.move_now(key, health.step_of(key)?, backs)?))).collect();
        let held: Vec<(String, [i64; 2])> = health
            .medicines
            .iter()
            .filter_map(|m| match m.schedule {
                Schedule::Hours { hours, from } => self.stands(&m.id, i64::from(hours) * 3600, from, backs, at).1,
                _ => None,
            })
            .collect();
        let mut ends = Vec::new();
        for (key, moved) in now {
            let Some(was) = self.moved.get_mut(&key).filter(|was| **was != moved) else { continue };
            if was[1] != moved[1] {
                ends.push((key.clone(), was[1], moved[1], at));
            }
            *was = moved;
            // It moves nothing any more: kept, it would win over a time corrected on another device.
            if moved[0] == moved[1] {
                self.moved.remove(&key);
            }
        }
        self.moved.extend(held);
        // A move whose mark was taken back elsewhere meanwhile goes with it: an older Sioul would follow it.
        let over: Vec<(String, i64)> = self.moved.keys().filter_map(|key| Some((key.clone(), self.taken_back_at(key, backs)?))).collect();
        for (key, said) in over {
            if let Some([before, after]) = self.moved.remove(&key).filter(|[_, after]| !backs.says(&key, *after)) {
                ends.push((key, after, before, said));
            }
        }
        ends
    }

    /// The start of the medicine `id` set in its form at `now`, from `old` to `new`, its doses
    /// `step` seconds apart until then, `new_step` after. `typed`: its first time itself was typed:
    /// no take marked before moves it any more, nor its mark taken back. Not typed, its interval
    /// changed: the move of the take the new start follows (`Schedule::next_with`) ends there, and
    /// what each marked dose was moved from is the dose itself, never a start counted by the
    /// interval of before; the last take's, where the change would have put the start had it not
    /// been marked. `changed`: when its interval last changed before (`DoseBacks::changed`); `said`:
    /// when the mark of a dose was made, where its record says (`doses::DoseRecords::marked_at`).
    ///
    /// Returns the dose whose move ended elsewhere, and where: to put back on every device
    /// (`DoseBacks::restore`).
    pub fn start_set(&mut self, id: &str, (old, new): (i64, i64), (step, new_step): (i64, i64), typed: bool, (changed, said): (Option<i64>, &dyn Fn(&str) -> Option<i64>), now: i64) -> Option<(String, i64)> {
        if typed {
            let was = self.start_moved(id, old).map(|key| (key.to_string(), old));
            let mine: Vec<String> = self.moved.keys().chain(self.taken.keys()).filter(|key| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id)).cloned().collect();
            self.moved.extend(mine.into_iter().map(|key| (key, [new, new])));
            return was.filter(|_| old != new);
        }
        let last = self.last_take(id, old, step).map(|(key, taken, start)| (key.to_string(), taken, start));
        // Where the change would have put the start, had the last take not been marked; and the moves
        // of the takes before it, as they would then be: each goes on from the one before.
        let unmarked = self.taken.iter().filter(|(key, _)| key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id)).max_by_key(|(_, at)| **at).and_then(|(key, taken)| {
            let [began, after] = *self.moved.get(key).filter(|[before, after]| before != after)?;
            let mut without = self.clone();
            without.taken.remove(key);
            without.moved.remove(key);
            let schedule = Schedule::Hours { hours: u32::try_from(step / HOUR).ok()?, from: began };
            // The mark moved the doses: of those that its schedule holds without it, the ones reminded
            // were due, its own, and those that came before the mark was made. At the others' times none was.
            let known = without.rhythm_from(id, began, step, changed);
            let own = key.rsplit_once('@').and_then(|(_, due)| due.parse::<i64>().ok());
            let past = (0..=(now - began).div_euclid(step)).rev().take(1_000).map(|n| began + n * step).filter(|due| (Some(*due) == own || *due < said(key).unwrap_or(*taken)) && known.fell_due(*due, began, now) && !without.taken.contains_key(&format!("{id}@{due}")));
            let rhythm = Rhythm { told: true, reminded: known.reminded.iter().copied().chain(past).collect(), ..known.clone() };
            let start = schedule.next_with(u32::try_from(new_step / HOUR).ok()?, now, &rhythm)?;
            (start < after.max(new) && start != new).then(|| {
                without.start_set(id, (began, start), (step, new_step), false, (changed, said), now);
                (key.clone(), start, without.moved)
            })
        });
        for (key, moved) in &mut self.moved {
            let Some(due) = key.rsplit_once('@').filter(|(medicine, _)| *medicine == id).and_then(|(_, due)| due.parse::<i64>().ok()) else { continue };
            // Nor the new start itself: nothing moves it from there.
            let open = unmarked.as_ref().filter(|(last, _, _)| last == key).map(|(_, start, _)| *start);
            if moved[0] != moved[1] && self.taken.contains_key(key) && ((moved[0] < due && due < moved[1]) || (moved[0] == new && due != new) || open.is_some()) {
                moved[0] = open.unwrap_or(due);
            }
        }
        self.moved.extend(unmarked.into_iter().flat_map(|(_, _, before)| before));
        // A start already past is a dose left open: the move ends where it did, or there.
        let (key, taken, start) = last?;
        let end = if new >= now || start <= taken { new } else { start.min(new) };
        let due: i64 = key.rsplit_once('@')?.1.parse().ok()?;
        let was = self.moved.get(&key).copied().filter(|[before, after]| before != after);
        self.moved.insert(key.clone(), [was.map_or(due, |[before, _]| before), end]);
        was.map(|[_, after]| after).filter(|after| *after != end).map(|after| (key, after))
    }

    /// The mark of the dose `key` taken back at `now`: its mark and its move go. Returns where the
    /// doses start then, to say to every device (`DoseBacks::put_back`); none: nothing moves.
    ///
    /// **The start goes back where it was before the move** (`start_before`), as if the dose had
    /// never been marked, as long as it still holds the last dose that fell due or was reminded and
    /// is not answered (`open_without`), or answers it: that dose may have been taken. **Else the
    /// doses start at that dose**, which stays open, and the next one comes a whole interval after
    /// it. The dose whose mark goes is then open no more: a later one has come since.
    ///
    /// `said`: when that mark was made, as its record has it (`doses::DoseRecords::marked_at`). A
    /// dose it put in the past at once, never reminded, goes with it.
    pub fn take_back(&mut self, key: &str, health: Option<&Health>, backs: &crate::dose_backs::DoseBacks, said: Option<i64>, now: i64) -> Option<Back> {
        let at = self.taken.remove(key);
        // Made at its take, when not known otherwise: what fell due since may have been asked about.
        let said = said.or(at).unwrap_or(i64::MIN);
        let moved = self.moved.remove(key);
        let (id, due) = key.rsplit_once('@')?;
        let due: i64 = due.parse().ok()?;
        let every = health.and_then(|h| h.medicines.iter().find(|m| m.id == id)).and_then(|m| if let Schedule::Hours { hours, from } = m.schedule { Some((from, i64::from(hours) * HOUR)) } else { None }).filter(|(_, step)| *step > 0);
        let mut then = self.clone();
        let before = then.start_before(id, due, at, moved, every, now);
        let back = before.map(|[start, after]| Back { start, leads: vec![after], stays: false });
        let Some((from, step)) = every else {
            // No schedule read here: the dose its move led to stays, once reminded.
            return match moved {
                Some([before, after]) if before != after && self.rang(id, after) => Some(Back { start: after, leads: vec![before], stays: true }),
                _ => back,
            };
        };
        let mut all = backs.clone();
        if let Some(back) = &back {
            all.put_back(key, back, now);
        }
        // By the marks alone: a dose reminded that it leaves out is said to every device (`open_without`).
        let (start, _) = then.by_marks(id, step, before.filter(|[_, after]| *after == from).map_or(from, |[start, _]| start), &all);
        let Some(open) = self.open_without(id, due, (from, step), before.map(|[start, _]| start), start, (backs.changed(id), said), now) else {
            *self = then;
            return back;
        };
        let mut leads: Vec<i64> = moved.into_iter().flatten().chain([from]).filter(|after| *after != open).collect();
        // An earlier dose said taken late, still marked, whose move ends within an interval after the
        // dose left open, which was reminded: it ends at that dose, never reminded twice. Its repeats
        // wait for the interval after that take.
        if self.rang(id, open) {
            for (key, ends) in &mut self.moved {
                if self.taken.get(key).is_some_and(|at| *at < open) && key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id) && ends[0] != ends[1] && ends[1] > open && ends[1] < open + step {
                    leads.push(ends[1]);
                    ends[1] = open;
                }
            }
        }
        leads.sort_unstable();
        leads.dedup();
        Some(Back { start: open, leads, stays: true })
    }

    /// The dose the medicine `id` must start at, its doses `step` seconds apart from `from` until
    /// now, once the mark of its dose due at `due` is gone: the last one not answered, later than
    /// every take still marked, that was reminded, or that fell due since that mark was `said` and
    /// more than half an hour ago, and so is asked about. The dose whose mark goes is such a one
    /// where the start its move began from (`began`) holds it; and that start is one.
    ///
    /// None where `start`, the one it all goes back to, holds it. One said not taken is passed, with
    /// those before it; but `start` never reminds the same dose again under another time, less than
    /// half an interval from it, nor one sooner than the interval after a dose reminded and not
    /// answered.
    fn open_without(&self, id: &str, due: i64, (from, step): (i64, i64), began: Option<i64>, start: i64, (changed, said): (Option<i64>, i64), now: i64) -> Option<i64> {
        let mine = |key: &String| key.rsplit_once('@').filter(|(medicine, _)| *medicine == id)?.1.parse::<i64>().ok();
        let last = self.taken.iter().filter(|(key, _)| mine(key).is_some()).map(|(_, at)| *at).max().unwrap_or(i64::MIN);
        let rhythm = Rhythm { changed, reminded: self.reminded.keys().chain(self.unshown.keys()).filter_map(mine).collect(), ..Rhythm::default() };
        let taken = |due: i64| self.taken.contains_key(&format!("{id}@{due}"));
        // One said not taken left those before it behind.
        let refused = self.not_taken.keys().filter_map(mine).filter(|due| *due <= now).max().unwrap_or(i64::MIN);
        let scheduled = (0..=(now - from).div_euclid(step)).rev().take(1_000).map(|n| from + n * step).filter(|due| *due > said && *due + REMIND_LATE < now && rhythm.fell_due(*due, from, now));
        let itself = Some(due).filter(|due| *due + REMIND_LATE < now && [Some(from), began].into_iter().flatten().find(|start| *due >= *start && (*due - start) % step == 0).is_some_and(|start| rhythm.fell_due(*due, start, now)));
        // One open already when the interval last changed: the doses were counted from it since.
        let told = |due: i64, at: i64| { let key = format!("{id}@{due}"); [&self.reminded, &self.unshown].iter().any(|all| all.get(&key).is_some_and(|when| *when >= at)) };
        let holds = |due: i64| due == start || (due > start && (due - start) % step == 0 && rhythm.changed.is_none_or(|at| at <= start || due > at || told(due, at)));
        let open = scheduled.chain(rhythm.reminded.iter().copied()).chain(itself).chain(began.filter(|began| *began != due && *began + REMIND_LATE < now)).filter(|due| *due <= now && *due > last && *due > refused && !taken(*due)).max();
        if let Some(open) = open.filter(|open| !holds(*open)) {
            return Some(open);
        }
        // The first dose that `start` would remind from now on.
        let first = now - REMIND_LATE;
        let next = if start >= first { start } else { start + (first - start + step - 1) / step * step };
        if self.met(id, next) || taken(next) {
            return None;
        }
        // Left behind, and reminded all the same: never sooner than the interval after it.
        let rang = rhythm.reminded.iter().copied().filter(|due| *due <= now && *due > last && self.rang(id, *due)).max();
        let passed = Some(refused).filter(|due| *due > last && !holds(*due) && (next - due).abs() < step / 2);
        rang.filter(|due| next < due + step).or(passed)
    }

    /// Where the start of the medicine `id` was before the take at `at` of its dose due at `due`
    /// moved it (`moved`), and where that move ended; none, it moved nothing.
    ///
    /// A later dose marked holds the start where it is (`stands`), until it is taken back too:
    /// whichever goes first, the earlier dose is open again once both are. One taken at its very
    /// time moved nothing, and is given its move here (`every`: the doses' start and interval), so
    /// that what this returns never brings the next dose sooner than its interval. The mark taken
    /// back may be such a one: another device can have given it its move meanwhile.
    ///
    /// A start still to come, counted under a shorter interval than the one of now, goes back no
    /// sooner than the interval of now after the last take left: that take's move ends there.
    fn start_before(&mut self, id: &str, due: i64, at: Option<i64>, moved: Option<[i64; 2]>, every: Option<(i64, i64)>, now: i64) -> Option<[i64; 2]> {
        let Some(mut moved) = moved else {
            let ((from, step), at) = (every?, at?);
            return Some([from, at + step]).filter(|_| (at - due).abs() <= 60 && at + step > from);
        };
        if let Some((from, step)) = every
            && let Some((later, start)) = self.last_take(id, from, step).map(|(later, _, start)| (later.to_string(), start))
            && start != from
            // One that left a later dose where it is needs none where the doses still hold it.
            && !(self.moved.get(&later).is_some_and(|[before, after]| before == after) && start >= moved[0] && (start - moved[0]) % step == 0)
        {
            self.moved.insert(later, [from, start]);
        }
        if let Some((_, step)) = every
            && moved[0] > now
        {
            let left = self.moved.iter_mut().filter(|(key, [before, after])| before != after && key.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id)).filter_map(|(key, ends)| Some((*self.taken.get(key)?, ends)));
            if let Some((taken, ends)) = left.max_by_key(|(taken, _)| *taken)
                && ends[1] <= moved[0]
                && taken + step > moved[0]
            {
                moved[0] = taken + step;
                ends[1] = moved[0];
            }
        }
        Some(moved).filter(|[before, after]| before != after)
    }

    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("health-state.toml")
    }

    /// The UIDs of the tasks made for errands (`errands`), alone: what keeps
    /// them from agents (`is_errand`); with them, the ids a list that keeps
    /// no UID gave them (`ELSEWHERE`). Nothing else of the record is kept,
    /// the errands' keys either (they name prescriptions). None, never an
    /// empty set, when the record does not read or was lost: the doubt is
    /// said (review of 36002ea, can-wait 10); nothing set aside or repaired here.
    pub fn errand_uids(path: &Path) -> Option<std::collections::BTreeSet<String>> {
        #[derive(Deserialize)]
        struct Errands {
            #[serde(default)]
            errands: BTreeMap<String, String>,
        }
        match crate::files::read_to_string(path) {
            Ok(text) if text.trim().is_empty() && witnessed(path) => None,
            Ok(text) => toml::from_str::<Errands>(&text).ok().map(|e| e.errands.into_values().collect()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (!witnessed(path)).then(std::collections::BTreeSet::new),
            Err(_) => None,
        }
    }

    /// The errands' tasks as a list that keeps no UID knows them (Google
    /// Tasks: its own id, `ids` by Sioul's UID), recorded beside each errand
    /// under its key and `ELSEWHERE`, so that a device that knows the task by
    /// that id alone keeps it from agents too (`errand_uids`; review of
    /// 36002ea, can-wait 10). Written only when one is new; nothing when the
    /// record does not read. An older Sioul reads such a key as no errand of
    /// its own, and the id among the errands' UIDs.
    pub fn note_elsewhere(path: &Path, now: i64, ids: &BTreeMap<String, String>) -> Result<(), Problem> {
        let new = |state: &HealthState| -> Vec<(String, String)> {
            state
                .errands
                .iter()
                .filter(|(key, _)| !key.ends_with(ELSEWHERE))
                .filter_map(|(key, uid)| Some((format!("{key}{ELSEWHERE}"), ids.get(uid)?.clone())))
                .filter(|(key, id)| state.errands.get(key) != Some(id))
                .collect()
        };
        if new(&HealthState::read(path).map_err(Problem::Unsound)?).is_empty() {
            return Ok(());
        }
        HealthState::update(path, now, |state| {
            for (key, id) in new(state) {
                state.errands.insert(key, id);
            }
        })
    }

    /// The doses' record as written, or why it cannot be trusted. Never an
    /// empty record in place of one that does not read: a dose taken would
    /// look not taken, and written back empty, the sharing would take every
    /// mark out on your other devices too. Of no bytes at all, or gone,
    /// though written before (`witnessed`): lost (a crash after a write that
    /// had not reached the disk, a full disk, a state folder wiped).
    pub fn read(path: &Path) -> Result<HealthState, Unsound> {
        match crate::files::read_to_string(path) {
            Ok(text) if text.trim().is_empty() && witnessed(path) => Err(Unsound::Lost),
            Ok(text) => toml::from_str(&text).map_err(|_| Unsound::Unreadable),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if witnessed(path) {
                    Err(Unsound::Lost)
                } else {
                    Ok(HealthState::default())
                }
            }
            Err(_) => Err(Unsound::Unreadable),
        }
    }

    /// The record changed by `change`, one writer at a time (the window, the
    /// sharing: `filelock`): read again, changed, written, under the lock, so
    /// that no change made meanwhile is written over.
    pub fn update<T>(path: &Path, now: i64, change: impl FnOnce(&mut HealthState) -> T) -> Result<T, Problem> {
        crate::filelock::with_lock(path, || {
            let mut state = HealthState::read(path).map_err(Problem::Unsound)?;
            let out = change(&mut state);
            state.save(path, now).map_err(Problem::Write)?;
            Ok(out)
        })
    }

    /// A record that cannot be trusted, kept aside as `<name>.unreadable-<time>`
    /// for whoever wants to look, with its witness: a new one can start. Only
    /// once nothing it held can be taken out elsewhere (`share::rebuild`).
    pub fn set_aside(path: &Path, now: i64) -> Result<Option<PathBuf>, String> {
        crate::filelock::with_lock(path, || {
            for witness in witnesses(path) {
                let _ = crate::files::remove_file(witness);
            }
            if !path.present() {
                return Ok(None);
            }
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let aside = path.with_file_name(format!("{name}.unreadable-{now}"));
            crate::files::rename(path, &aside).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(Some(aside))
        })
    }

    /// Saved, its marks older than a week dropped; nothing written when the file holds just
    /// that already. Use `update`: it holds the lock.
    pub fn save(&mut self, path: &Path, now: i64) -> Result<(), String> {
        let week = now - 7 * 86_400;
        self.taken.retain(|_, at| *at >= week);
        self.reminded.retain(|_, at| *at >= week);
        self.unshown.retain(|_, at| *at >= week);
        self.not_taken.retain(|_, at| *at >= week);
        self.moved.retain(|key, _| self.taken.contains_key(key));
        let reminded = &self.reminded;
        self.taken_away.retain(|key, at| reminded.get(key) == Some(at));
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        // Already what the file holds: not written again. The window's minute saves whatever it
        // did, and each write, the same words at a new time, woke the sharing for nothing.
        // Its witnesses are looked at all the same: one gone is made again.
        if crate::files::read_to_string(path).is_ok_and(|held| !held.is_empty() && held == text) {
            witness(path);
            return Ok(());
        }
        write_witnessed(path, text.as_bytes())
    }

    /// Whether a dose is reminded, here or elsewhere, and its reminder still
    /// stands: never one a phone took away as gone since (`taken_away`), whose
    /// dose came back.
    pub fn reminded_now(&self, key: &str) -> bool {
        self.reminded.get(key).is_some_and(|at| self.taken_away.get(key) != Some(at))
    }

    /// The doses to remind now: due in the last `minutes`, not taken, not reminded yet
    /// (`reminded_now`). A take tied to a meal that something moved into the past, so that it went
    /// from « to come » to long past between two looks, is reminded at its clock time instead
    /// (`Dose::remind_from`). One put back to its usual time, more than `minutes` ago (a meal's
    /// move taken back), is not among them: it is on the Porch and in the day's list, and among
    /// those asked about afterwards (`unanswered`).
    pub fn to_remind(&self, health: &Health, now: &Zoned, minutes: i64) -> Vec<Dose> {
        let stamp = now.timestamp().as_second();
        let start = now.checked_sub(Span::new().minutes(minutes.max(TO_REMIND_BACK))).unwrap_or_else(|_| now.clone());
        let end = now.checked_add(Span::new().seconds(1)).unwrap_or_else(|_| now.clone());
        let lately = |d: &Dose| d.remind_from(stamp, minutes) >= stamp - minutes * 60;
        health.doses(&start, &end).into_iter().filter(|d| lately(d) && !self.taken.contains_key(&d.key) && !self.reminded_now(&d.key)).collect()
    }

    /// The doses of the last `hours`, past their time by `grace` minutes,
    /// neither marked nor reminded: due while Sioul ran nowhere, or while it
    /// ran but could not show their reminder (`unshown`, `reminder_unshown`).
    /// Asked about afterwards, as a question on the past; never reminded to
    /// take now.
    pub fn unanswered(&self, health: &Health, now: &Zoned, hours: i64, grace: i64) -> Vec<Dose> {
        let start = now.checked_sub(Span::new().hours(hours)).unwrap_or_else(|_| now.clone());
        let end = now.checked_sub(Span::new().minutes(grace)).unwrap_or_else(|_| now.clone());
        // A take its meal made due earlier than its clock time is not asked about as due while closed
        // before that clock time is itself past by the grace: until then it is among the doses to take.
        let settled = end.timestamp().as_second();
        health.doses(&start, &end).into_iter().filter(|d| !self.taken.contains_key(&d.key) && !self.reminded_now(&d.key) && !self.not_taken.contains_key(&d.key) && d.set.is_none_or(|set| set < settled) && self.may_ask(health, d, now.timestamp().as_second(), grace)).collect()
    }

    /// Whether a dose past its time may be asked about (`Extras::asked`): one due before its
    /// medicine was added, restarted or given its times never is, unless it was reminded.
    fn may_ask(&self, health: &Health, dose: &Dose, now: i64, grace: i64) -> bool {
        self.reminded_now(&dose.key) || health.extras.asked(&dose.medicine, (dose.clock(), dose.at.timestamp().as_second()), now, grace * 60)
    }

    /// Whether Sioul ran when `key` fell due but did not show its reminder,
    /// or did not know it shown (no notification server, no connection, no
    /// answer in time), here or on another device that shares its doses: its
    /// question then says so, never "while Sioul was closed" (which of the
    /// two: `dose_reminders`).
    pub fn reminder_unshown(&self, key: &str) -> bool {
        self.unshown.contains_key(key) && !self.reminded.contains_key(key)
    }

    /// Today's doses from their time on, not marked yet (taken, or said not
    /// taken), for the Porch: reminded or not, since a reminder can go unseen;
    /// until marked, until the day ends, or `hours` after their time (as far
    /// back as a dose is asked about). Those due while Sioul ran nowhere
    /// (`unanswered`) are asked about apart, and left out here; those due before
    /// their medicine was added or given these times are in neither (`may_ask`).
    pub fn due_today(&self, health: &Health, now: &Zoned, hours: i64, grace: i64) -> Vec<Dose> {
        let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
        let back = now.checked_sub(Span::new().hours(hours)).unwrap_or_else(|_| now.clone());
        let start = if back > midnight { back } else { midnight };
        let end = now.checked_add(Span::new().seconds(1)).unwrap_or_else(|_| now.clone());
        let apart: Vec<String> = self.unanswered(health, now, hours, grace).into_iter().map(|d| d.key).collect();
        health.doses(&start, &end).into_iter().filter(|d| !self.taken.contains_key(&d.key) && !self.not_taken.contains_key(&d.key) && !apart.contains(&d.key) && self.may_ask(health, d, now.timestamp().as_second(), grace)).collect()
    }

    /// One more minute of chats today; covered once the day's limit is reached.
    /// Returns whether chats are covered now.
    pub fn chat_minute(&mut self, limit: &ChatLimit, now: &Zoned) -> bool {
        if self.chat_day != Some(now.date()) {
            self.chat_day = Some(now.date());
            self.chat_minutes = 0;
        }
        if self.chats_covered(now) {
            return true;
        }
        self.chat_minutes += 1;
        if limit.enabled && self.chat_minutes >= limit.after() {
            self.chats_locked_until = Some(now.timestamp().as_second() + i64::from(limit.cover()) * 60);
            self.chat_minutes = 0;
            return true;
        }
        false
    }

    /// Whether chats are covered now.
    pub fn chats_covered(&self, now: &Zoned) -> bool {
        self.chats_locked_until.is_some_and(|until| until > now.timestamp().as_second())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    #[test]
    fn doses_by_the_day_the_days_and_the_hours() {
        let noon_and_six = Schedule::Day { times: vec!["18:00".into(), "12:00".into()], amounts: BTreeMap::new() };
        let doses = noon_and_six.doses(&at("2026-10-03T13:00[Europe/Paris]"), &at("2026-10-05T00:00[Europe/Paris]"));
        let shown: Vec<String> = doses.iter().map(|z| z.strftime("%d %H:%M").to_string()).collect();
        assert_eq!(shown, vec!["03 18:00", "04 12:00", "04 18:00"]);
        // Every other day from tomorrow.
        let other = Schedule::Days { days: 2, time: "08:00".into(), from: "2026-10-04".parse().unwrap() };
        let shown: Vec<String> = other.doses(&at("2026-10-03T09:00[Europe/Paris]"), &at("2026-10-09T00:00[Europe/Paris]")).iter().map(|z| z.strftime("%d").to_string()).collect();
        assert_eq!(shown, vec!["04", "06", "08"]);
        // Every six hours from 18:30.
        let six = Schedule::Hours { hours: 6, from: at("2026-10-03T18:30[Europe/Paris]").timestamp().as_second() };
        let shown: Vec<String> = six.doses(&at("2026-10-04T00:00[Europe/Paris]"), &at("2026-10-04T13:00[Europe/Paris]")).iter().map(|z| z.strftime("%H:%M").to_string()).collect();
        assert_eq!(shown, vec!["00:30", "06:30", "12:30"]);
    }

    #[test]
    fn every_few_hours_the_hours_between_doses_are_kept() {
        let eight = || Health {
            medicines: vec![Medicine { id: "antibiotic".into(), name: "Antibiotic".into(), dose: String::new(), schedule: Schedule::Hours { hours: 8, from: at("2026-10-05T08:00[Europe/Paris]").timestamp().as_second() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() }],
            ..Health::default()
        };
        let times = |health: &Health| -> Vec<String> { health.doses(&at("2026-10-05T12:00[Europe/Paris]"), &at("2026-10-06T12:00[Europe/Paris]")).iter().map(|d| d.at.strftime("%H:%M").to_string()).collect() };
        let key = format!("antibiotic@{}", at("2026-10-05T08:00[Europe/Paris]").timestamp().as_second());
        // Taken an hour and a half late: the next ones too, always.
        let mut health = eight();
        let (before, after) = health.taken_at(&key, at("2026-10-05T09:30[Europe/Paris]").timestamp().as_second()).unwrap();
        assert_eq!(times(&health), ["17:30", "01:30", "09:30"]);
        // The mark taken back: where they were.
        assert!(health.taken_back(&key, before, after));
        assert_eq!(times(&health), ["16:00", "00:00", "08:00"]);
        // Early: the next ones earlier, never closer than eight hours after it.
        health.taken_at(&key, at("2026-10-05T07:00[Europe/Paris]").timestamp().as_second()).unwrap();
        assert_eq!(times(&health), ["15:00", "23:00", "07:00"]);
        // Moved again since: a mark taken back later leaves them.
        let mut health = eight();
        let (before, after) = health.taken_at(&key, at("2026-10-05T09:30[Europe/Paris]").timestamp().as_second()).unwrap();
        let later = format!("antibiotic@{}", at("2026-10-05T17:30[Europe/Paris]").timestamp().as_second());
        health.taken_at(&later, at("2026-10-05T18:00[Europe/Paris]").timestamp().as_second()).unwrap();
        assert!(!health.taken_back(&key, before, after));
        assert_eq!(times(&health), ["02:00", "10:00"]);
        // On time to the second: nothing to move.
        assert_eq!(eight().taken_at(&key, at("2026-10-05T08:00[Europe/Paris]").timestamp().as_second()), None);
        // Medicines at set times keep them: being ready for something.
        let mut daily = Health { medicines: vec![Medicine { schedule: Schedule::Day { times: vec!["08:00".into()], amounts: BTreeMap::new() }, ..eight().medicines[0].clone() }], ..Health::default() };
        assert_eq!(daily.taken_at(&key, at("2026-10-05T09:30[Europe/Paris]").timestamp().as_second()), None);
    }

    /// A minute that changes nothing writes nothing: the record keeps its
    /// time and its place on the disk; a change, or a mark a week old, is
    /// written; a witness gone comes back.
    #[test]
    fn a_minute_that_changes_nothing_writes_no_record() {
        let dir = std::env::temp_dir().join(format!("sioul-health-same-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-state.toml");
        let now = 1_770_000_000;
        HealthState::update(&path, now, |state| {
            state.taken.insert("a@1".into(), now);
        })
        .unwrap();
        // A time of its own, that any write would change.
        let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(long_ago).unwrap();
        let when = || std::fs::metadata(&path).unwrap().modified().unwrap();
        for witness in witnesses(&path) {
            std::fs::remove_file(witness).unwrap();
        }
        HealthState::update(&path, now + 60, |_| ()).unwrap();
        assert_eq!(when(), long_ago, "nothing changed: not written");
        assert!(witnesses(&path).iter().all(|w| w.is_file()), "its witnesses are there");
        HealthState::update(&path, now + 120, |state| {
            state.reminded.insert("a@1".into(), now + 120);
        })
        .unwrap();
        assert_ne!(when(), long_ago, "a change is written");
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(long_ago).unwrap();
        HealthState::update(&path, now + 8 * 86_400, |_| ()).unwrap();
        assert_ne!(when(), long_ago, "a mark a week old goes");
        assert_eq!(HealthState::read(&path).unwrap(), HealthState::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_record_that_cannot_be_trusted_is_never_taken_for_empty() {
        let dir = std::env::temp_dir().join(format!("sioul-health-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-state.toml");
        // Never written: an empty record, honestly.
        assert_eq!(HealthState::read(&path), Ok(HealthState::default()));
        HealthState::update(&path, 1_000, |s| s.taken.insert("d@1".into(), 1_000)).unwrap();
        assert!(HealthState::read(&path).unwrap().taken.contains_key("d@1"));
        // Broken: not empty, unreadable; and nothing is written over it.
        std::fs::write(&path, "taken = { \"d@1\" = ").unwrap();
        assert_eq!(HealthState::read(&path), Err(Unsound::Unreadable));
        assert_eq!(HealthState::update(&path, 1_060, |s| s.taken.clear()), Err(Problem::Unsound(Unsound::Unreadable)));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "taken = { \"d@1\" = ", "left as it was");
        // Gone after being written: lost, not new.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(HealthState::read(&path), Err(Unsound::Lost));
        // Set aside (here, nothing left to keep), a new record can start.
        assert_eq!(HealthState::set_aside(&path, 1_120), Ok(None));
        assert_eq!(HealthState::read(&path), Ok(HealthState::default()));
        // A broken one is kept aside for whoever wants to look.
        std::fs::write(&path, "nonsense = [").unwrap();
        let aside = HealthState::set_aside(&path, 1_180).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "nonsense = [");
        assert_eq!(HealthState::read(&path), Ok(HealthState::default()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An older Sioul, which writes no entry in the devices' registry, is known
    /// as its claims say, as before: heard in full after the dose and lately,
    /// or its last word, read in full, that it closed, its news quick. Never
    /// closed for want of a word.
    #[test]
    fn an_older_sioul_is_known_as_its_claims_say() {
        let due = 1_800_000_000;
        let peer = |known_until: i64, closed: bool, delay: Option<i64>| Peer { name: "laptop".into(), id: "laptop-id".into(), known_until, closed, delay, broken: None, heard: known_until.max(due - 3_600), ..Peer::default() };
        let laptop = Named { id: "laptop-id".into(), name: "laptop".into(), phone: false };
        // Alone, with a record that reads: known.
        assert!(doubts(due, due + 60, None, &[]).is_empty());
        // Heard in full after the dose was due, a minute ago: known.
        assert!(doubts(due, due + 180, None, &[peer(due + 120, false, Some(30))]).is_empty());
        // Last heard before the dose, open: it may have marked it.
        assert_eq!(doubts(due, due + 600, None, &[peer(due - 300, false, Some(30))]), vec![Doubt::Unheard { device: laptop.clone(), until: due - 300, closed: false }]);
        // Closed before, and its news comes within minutes: known.
        assert!(doubts(due, due + 600, None, &[peer(due - 3_600, true, Some(60))]).is_empty());
        // Closed before, its news slow (a phone's sync) or never measured: not known, as before.
        assert_eq!(doubts(due, due + 600, None, &[peer(due - 3_600, true, Some(1_800))]).len(), 1);
        assert_eq!(doubts(due, due + 600, None, &[peer(due - 3_600, true, None)]).len(), 1);
        // Never said how far it wrote: not known.
        assert_eq!(doubts(due, due + 600, None, &[Peer { name: "phone".into(), heard: due, ..Peer::default() }]).len(), 1);
        // A line of it lost around the dose's time: not known, whatever else.
        let broken = Peer { broken: Some(due - 60), ..peer(due + 120, false, Some(30)) };
        assert_eq!(doubts(due, due + 180, None, &[broken]), vec![Doubt::Broken { device: laptop.clone() }]);
        // Silent for over a week: no longer counted (`SILENT_DAYS`).
        let gone = Peer { heard: due - 8 * 86_400, ..peer(0, false, None) };
        assert!(doubts(due, due + 600, None, &[gone]).is_empty());
        // This device's record was found broken after the dose was due: not known; nor are the
        // doses due after it that day (one may have been marked before it); the next day's are.
        assert_eq!(doubts(due, due + 600, Some(due + 300), &[]), vec![Doubt::Record { since: due + 300 }]);
        assert_eq!(doubts(due + 900, due + 1_000, Some(due + 300), &[]), vec![Doubt::Record { since: due + 300 }]);
        let next_day = record_day_end(due + 300) + 900;
        assert!(doubts(next_day, next_day + 100, Some(due + 300), &[]).is_empty());
        // Heard in full just after the dose, not since (its sync slow, or stopped): known then, not an hour later.
        let then = peer(due + 60, false, Some(40));
        assert!(doubts_now(due, due + 120, None, std::slice::from_ref(&then)).is_empty());
        assert_eq!(doubts_now(due, due + 3_600, None, std::slice::from_ref(&then)), vec![Doubt::Unheard { device: laptop.clone(), until: due + 60, closed: false }]);
        // Closed, then spoke again, what it wrote not read here yet: it may have marked it.
        let back = Peer { heard: due + 3_000, ..peer(due - 600, true, Some(60)) };
        assert_eq!(doubts_now(due, due + 3_600, None, &[back]), vec![Doubt::Unheard { device: laptop, until: due - 600, closed: false }]);
    }

    /// The dose of the scenarios below: 08:00, Unix seconds.
    const DUE: i64 = 1_800_000_000;

    /// The phone, as this device knows it: its entry in the registry (a phone
    /// sharing its doses), seen changing here at `seen`, all it wrote read.
    fn phone(said: Said, seen: i64) -> Peer {
        Peer { name: "phone".into(), id: "phone-id".into(), heard: said.exported, said: Some(Said { phone: true, doses: true, ..said }), complete: true, seen, ..Peer::default() }
    }

    /// The sync's baseline (phase 0): one line per doubt said, its reason as
    /// its words name it, the device's id cut to eight characters, the
    /// minutes since this device last heard it; nothing of the dose, nor the
    /// device's name.
    #[test]
    fn each_doubt_said_is_one_line_without_the_dose() {
        let now = 1_800_000_000;
        let phone = Peer { id: "0123456789abcdef".into(), name: "Pixel".into(), heard: now - 5, seen: now - 17 * 60 - 30, said: Some(Said { phone: true, ..Said::default() }), ..Peer::default() };
        let older = Peer { id: "fedcba98".into(), name: "desk".into(), heard: now - 3_600, seen: now - 30, ..Peer::default() };
        let of = |p: &Peer| Named { id: p.id.clone(), name: p.name.clone(), phone: false };
        let doubts = vec![
            Doubt::Record { since: now - 150 },
            Doubt::Working { device: of(&phone), shared: now - 9_999, quiet: false },
            Doubt::Working { device: of(&phone), shared: 5, quiet: true },
            Doubt::Unheard { device: of(&older), until: 0, closed: false },
            Doubt::Unheard { device: of(&older), until: now - 50, closed: true },
            Doubt::Unheard { device: of(&older), until: now - 50, closed: false },
            Doubt::Broken { device: of(&phone) },
            Doubt::Coming { device: of(&phone), shared: now },
            Doubt::Apart { device: of(&phone) },
            Doubt::Ahead { device: Named { id: "gone-device".into(), name: "x".into(), phone: false } },
            Doubt::Apart { device: Named::default() },
        ];
        let lines = doubt_lines(&doubts, &[phone.clone(), older.clone()], now);
        let expected = [
            "reason=record device=this age=2",
            "reason=working device=01234567 age=17",
            "reason=quiet device=01234567 age=17",
            "reason=never device=fedcba98 age=60",
            "reason=closed device=fedcba98 age=60",
            "reason=open device=fedcba98 age=60",
            "reason=broken device=01234567 age=17",
            "reason=coming device=01234567 age=17",
            "reason=apart device=01234567 age=17",
            "reason=ahead device=gone-dev age=never",
            "reason=apart device=? age=never",
        ];
        assert_eq!(lines, expected);
        assert!(lines.iter().all(|line| !line.contains("Pixel") && !line.contains("desk")), "no device's name");
        // A device heard ahead of this one's clock: 0 minutes, never negative.
        let ahead = Peer { seen: now + 600, ..phone.clone() };
        assert_eq!(doubt_lines(&[Doubt::Apart { device: of(&ahead) }], &[ahead], now), ["reason=apart device=01234567 age=0"]);
        // What the rule says gives as many lines as doubts.
        let silent = Peer { id: "laptop-id-long".into(), name: "laptop".into(), heard: now - 7_200, seen: now - 7_200, said: Some(Said { started: now - 9_000, working: true, exported: now - 7_200, doses: true, ..Said::default() }), complete: true, ..Peer::default() };
        let said = doubts_now(now - 600, now, Some(now - 60), std::slice::from_ref(&silent));
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(doubt_lines(&said, std::slice::from_ref(&silent), now), ["reason=record device=this age=1", "reason=quiet device=laptop-i age=120"]);
    }

    fn the_phone() -> Named {
        Named { id: "phone-id".into(), name: "phone".into(), phone: true }
    }

    /// A take at noon that follows a lunch moved to 13:30: a device that does not know the move may
    /// have taken its answer at noon, one that knows it may open for it at 13:30. Both doubts are said.
    #[test]
    fn a_dose_moved_by_its_meal_is_doubted_from_both_its_times() {
        let (noon, lunch) = (DUE, DUE + 5_400);
        let now = lunch + 1_200;
        let closed = Said { started: noon - 3_600, closed: noon + 1_200, working: false, exported: noon + 1_195, ..Said::default() };
        // A computer that does not share its doses, closed at 12:20.
        let apart = Peer { id: "desk".into(), name: "desk".into(), complete: true, seen: noon + 1_230, heard: noon + 1_195, said: Some(Said { doses: false, ..closed.clone() }), ..Peer::default() };
        assert!(doubts_now(lunch, now, None, std::slice::from_ref(&apart)).is_empty(), "from the meal's time alone, nothing is seen");
        assert!(matches!(&doubts_tied(noon, lunch, now, None, std::slice::from_ref(&apart))[..], [Doubt::Apart { .. }]));
        assert_eq!(known_from_tied(noon, lunch, now, now + 3_600, None, std::slice::from_ref(&apart)), None);
        assert_eq!(known_until_tied(noon, lunch, now, now + 3_600, None, std::slice::from_ref(&apart)), 0);
        // One that shares them, closed at 12:20, all read: noon is known, 13:30 only once an opening's news had the time to come.
        let shares = Peer { wake: Some(240), ..Peer { said: Some(Said { doses: true, ..closed }), ..apart } };
        let peers = std::slice::from_ref(&shares);
        assert!(doubts_at(noon, lunch, lunch + 60, None, peers).is_empty());
        assert_eq!(doubts_tied(noon, lunch, lunch + 60, None, peers).len(), 1);
        assert_eq!(known_from_tied(noon, lunch, lunch, now, None, peers), Some(lunch + 240 + SKEW));
        assert_eq!(doubts_tied(lunch, lunch, lunch + 60, None, peers), doubts_now(lunch, lunch + 60, None, peers), "one time: the same rule");
    }

    #[test]
    fn the_phone_closed_cleanly_before_the_dose_is_known() {
        // Put away at 07:00, after its last export, read here in full; not started since.
        let p = phone(Said { started: DUE - 7_200, closed: DUE - 3_600, working: false, exported: DUE - 3_605, imported: DUE - 3_605, ..Said::default() }, DUE - 3_500);
        // At the dose, an hour later, half a day later: known not taken, with no wait for news.
        for now in [DUE, DUE + 3_600, DUE + 12 * 3_600] {
            assert!(doubts_now(DUE, now, None, std::slice::from_ref(&p)).is_empty(), "{now}");
        }
        assert_eq!(known_until(DUE, DUE + 60, DUE + 86_400, None, &[p]), DUE + 86_400, "nothing ends it but the day");
    }

    /// F21 of the review of 5 October 2026: a device closed before the dose
    /// may be picked up at its time to mark it, its sync slow to wake; how
    /// late the news of its opening comes here is measured on its last
    /// openings (`Peer::wake`): known closed only once that while went by
    /// after the dose, and `SKEW` more (R8 of the review of 10 October 2026);
    /// closed after the dose, at once; none measured, as before.
    #[test]
    fn a_device_closed_before_the_dose_is_known_once_its_opening_could_have_come() {
        let closed = phone(Said { started: DUE - 7_200, closed: DUE - 3_600, working: false, exported: DUE - 3_605, ..Said::default() }, DUE - 3_500);
        let doubt = vec![Doubt::Unheard { device: the_phone(), until: DUE - 3_600, closed: true }];
        assert!(doubts_now(DUE, DUE + 10, None, std::slice::from_ref(&closed)).is_empty(), "none measured: as before");
        // Its openings came here within 40 s lately: known 40 s and `SKEW` after the dose, not before.
        let quick = Peer { wake: Some(40), ..closed.clone() };
        assert_eq!(doubts_now(DUE, DUE + 10, None, std::slice::from_ref(&quick)), doubt);
        assert_eq!(doubts_now(DUE, DUE + 40 + SKEW - 1, None, std::slice::from_ref(&quick)), doubt);
        assert!(doubts_now(DUE, DUE + 40 + SKEW, None, std::slice::from_ref(&quick)).is_empty());
        // A phone whose sync woke four minutes late once: four minutes, and `SKEW`.
        let slow = Peer { wake: Some(240), ..closed.clone() };
        assert_eq!(doubts_now(DUE, DUE + 240, None, std::slice::from_ref(&slow)), doubt);
        assert!(doubts_now(DUE, DUE + 240 + SKEW, None, std::slice::from_ref(&slow)).is_empty());
        assert_eq!(known_from(DUE, DUE - 600, DUE + 86_400, None, std::slice::from_ref(&slow)), Some(DUE + 240 + SKEW), "a dose seen ahead: known from then");
        // Then its own alarm opens it (`ALARM_AFTER`): unknown again until the news of that opening had the time to come.
        assert_eq!(known_until(DUE, DUE + 240 + SKEW, DUE + 86_400, None, std::slice::from_ref(&slow)), DUE + ALARM_AFTER);
        assert_eq!(known_from(DUE, DUE + ALARM_AFTER, DUE + 86_400, None, std::slice::from_ref(&slow)), Some(DUE + ALARM_AFTER + 240 + SKEW));
        // Closed after the dose, all it wrote read: its last export holds its answer, at once.
        let after = Peer { wake: Some(240), ..phone(Said { started: DUE - 600, closed: DUE + 600, working: false, exported: DUE + 595, ..Said::default() }, DUE + 620) };
        assert!(doubts_now(DUE, DUE + 630, None, &[after]).is_empty());
        // An older Sioul known by its claims, closed before, its steady news quick: the same wait.
        let older = Peer { name: "laptop".into(), id: "laptop-id".into(), known_until: DUE - 3_600, closed: true, delay: Some(30), heard: DUE - 3_600, wake: Some(120), ..Peer::default() };
        assert_eq!(doubts_now(DUE, DUE + 60, None, std::slice::from_ref(&older)).len(), 1);
        assert!(doubts_now(DUE, DUE + 120 + SKEW, None, std::slice::from_ref(&older)).is_empty());
        // Not sharing its doses, closed before: the same wait, then known.
        let apart = Peer { said: slow.said.clone().map(|s| Said { doses: false, ..s }), ..slow };
        assert_eq!(doubts_now(DUE, DUE + 60, None, std::slice::from_ref(&apart)), doubt);
        assert!(doubts_now(DUE, DUE + 240 + SKEW, None, &[apart]).is_empty());
    }

    /// A phone put away before the dose is opened by its own alarm when a
    /// computer keeps the doses, `ALARM_AFTER` after the dose: it may mark the
    /// dose then, or remind it. Known closed from the dose's time until then
    /// (once the news of an opening at the dose had the time to come), then
    /// known again only once the news of its alarm's opening had the time to
    /// come: never from the dose's time (review of battery part C, H2: the
    /// computer, a minute after the phone's alarm, took the phone as known
    /// and reminded the dose plainly a second time). None measured: as before.
    #[test]
    fn a_phone_put_away_is_known_from_its_alarm_once_that_rang() {
        let put_away = Peer { wake: Some(30), ..phone(Said { started: DUE - 7_200, closed: DUE - 3_600, working: false, exported: DUE - 3_600, imported: DUE - 3_600, ..Said::default() }, DUE - 3_600) };
        let doubt = vec![Doubt::Unheard { device: the_phone(), until: DUE - 3_600, closed: true }];
        let at = |now: i64| doubts_now(DUE, now, None, std::slice::from_ref(&put_away));
        assert_eq!(at(DUE + 60), doubt, "picked up at the dose: its news not come yet");
        assert!(at(DUE + 30 + SKEW).is_empty(), "known before its alarm");
        assert_eq!(at(DUE + ALARM_AFTER), doubt, "its alarm rang");
        assert_eq!(at(DUE + ALARM_AFTER + 60), doubt, "a minute after its alarm: the review's moment");
        assert!(at(DUE + ALARM_AFTER + 30 + SKEW).is_empty(), "the news of its alarm's opening had the time to come");
        assert_eq!(known_until(DUE, DUE + 200, DUE + 86_400, None, std::slice::from_ref(&put_away)), DUE + ALARM_AFTER);
        assert_eq!(known_from(DUE, DUE + ALARM_AFTER, DUE + 86_400, None, std::slice::from_ref(&put_away)), Some(DUE + ALARM_AFTER + 30 + SKEW));
        // A computer put away has no alarm: as before.
        let laptop = Peer { name: "laptop".into(), id: "laptop-id".into(), said: put_away.said.clone().map(|s| Said { phone: false, ..s }), ..put_away.clone() };
        assert!(doubts_now(DUE, DUE + ALARM_AFTER + 60, None, &[laptop]).is_empty());
        // None measured yet: at once, its alarm or not.
        let unmeasured = Peer { wake: None, ..put_away };
        assert!(doubts_now(DUE, DUE + ALARM_AFTER + 1, None, &[unmeasured]).is_empty());
    }

    #[test]
    fn the_phone_closed_cleanly_after_the_dose_without_marking_is_known() {
        // In use from 07:50, closed at 08:20 after its last export (08:19:55), nothing marked there.
        let p = phone(Said { started: DUE - 600, closed: DUE + 1_200, working: false, exported: DUE + 1_195, ..Said::default() }, DUE + 1_260);
        assert!(doubts_now(DUE, DUE + 1_300, None, std::slice::from_ref(&p)).is_empty());
        // Its entry here, but its records not all read yet (a sync that brought one file first): it may hold the answer.
        let behind = Peer { complete: false, ..p };
        assert_eq!(doubts_now(DUE, DUE + 1_300, None, &[behind]), vec![Doubt::Coming { device: the_phone(), shared: DUE + 1_195 }]);
    }

    /// No news of a device read since a phone's alarm began (its pull failed,
    /// its sync app brought nothing of that device): known closed by what it
    /// said before, it is said in doubt, as last heard, never known; its own
    /// entry come since, it is as it says; one in use and fresh stays as
    /// `FRESH` has it; a doubt said already is not said twice.
    #[test]
    fn with_no_news_since_the_alarm_a_device_known_closed_is_a_doubt() {
        let closed = phone(Said { started: DUE - 7_200, closed: DUE - 3_600, working: false, exported: DUE - 3_605, imported: DUE - 3_605, ..Said::default() }, DUE - 3_500);
        assert!(doubts_now(DUE, DUE + 60, None, std::slice::from_ref(&closed)).is_empty(), "closed before the dose, its news read: known");
        let none = std::collections::BTreeSet::new();
        let unread = doubts_unread(DUE, DUE + 60, None, std::slice::from_ref(&closed), DUE + 30, &none);
        assert_eq!(unread, vec![Doubt::Unheard { device: the_phone(), until: DUE - 3_600, closed: true }], "nothing of it read since the alarm: it may have opened since");
        let heard: std::collections::BTreeSet<String> = ["phone-id".to_string()].into();
        assert!(doubts_unread(DUE, DUE + 60, None, std::slice::from_ref(&closed), DUE + 30, &heard).is_empty(), "its own entry came since the alarm: as it says");
        let working = phone(Said { started: DUE - 600, closed: DUE - 7_200, working: true, exported: DUE + 180, ..Said::default() }, DUE + 200);
        assert_eq!(doubts_unread(DUE, DUE + 240, None, std::slice::from_ref(&working), DUE + 230, &none), doubts_now(DUE, DUE + 240, None, std::slice::from_ref(&working)), "in use: as FRESH has it");
        let stale = phone(Said { started: DUE - 3_600, working: true, exported: DUE - 900, ..Said::default() }, DUE - 870);
        assert_eq!(doubts_unread(DUE, DUE + 60, None, std::slice::from_ref(&stale), DUE + 30, &none).len(), 1, "doubted already: once");
    }

    #[test]
    fn the_phone_in_use_and_exported_after_the_dose_is_known() {
        // In use since 07:50, sharing each minute: its 08:03 export seen here at 08:03:20, nothing marked.
        let p = phone(Said { started: DUE - 600, closed: DUE - 7_200, working: true, exported: DUE + 180, ..Said::default() }, DUE + 200);
        assert!(doubts_now(DUE, DUE + 240, None, std::slice::from_ref(&p)).is_empty());
        // Known while that export is fresh: five minutes on with nothing newer, no longer.
        assert_eq!(known_until(DUE, DUE + 240, DUE + 86_400, None, std::slice::from_ref(&p)), DUE + 200 + FRESH + 1);
        assert_eq!(doubts_now(DUE, DUE + 200 + FRESH + 1, None, &[p]), vec![Doubt::Working { device: the_phone(), shared: DUE + 180, quiet: false }]);
    }

    #[test]
    fn the_phone_in_use_not_exported_since_the_dose_is_uncertain_naming_it() {
        // In use; its last export at 07:45, seen at 07:45:30; the dose at 08:00.
        let p = phone(Said { started: DUE - 3_600, closed: DUE - 7_200, working: true, exported: DUE - 900, ..Said::default() }, DUE - 870);
        assert_eq!(doubts_now(DUE, DUE + 60, None, std::slice::from_ref(&p)), vec![Doubt::Working { device: the_phone(), shared: DUE - 900, quiet: false }]);
        let said = p.said.clone().unwrap();
        // An export dated 08:01, within the margin for clocks: not after the dose for sure.
        let early = phone(Said { exported: DUE + 60, ..said.clone() }, DUE + 70);
        assert_eq!(doubts_now(DUE, DUE + 80, None, &[early]).len(), 1);
        // Its 08:03 export comes: known; the doubt lifted by itself.
        let later = phone(Said { exported: DUE + 180, ..said }, DUE + 190);
        assert!(doubts_now(DUE, DUE + 200, None, &[later]).is_empty());
    }

    #[test]
    fn the_phone_that_crashed_is_uncertain_until_it_starts_again_or_is_said_off() {
        // In use from 07:30, last export at 07:45, then nothing: working still up, no close after its start.
        let crashed = phone(Said { started: DUE - 1_800, closed: DUE - 86_400, working: true, exported: DUE - 900, ..Said::default() }, DUE - 880);
        assert_eq!(doubts_now(DUE, DUE + 600, None, std::slice::from_ref(&crashed)), vec![Doubt::Working { device: the_phone(), shared: DUE - 900, quiet: false }]);
        // Hours later, still nothing: it may have stopped without closing, said so; never known.
        assert_eq!(doubts_now(DUE, DUE + 4 * 3_600, None, std::slice::from_ref(&crashed)), vec![Doubt::Working { device: the_phone(), shared: DUE - 900, quiet: true }]);
        // You say it is off: not counted; the dose known not taken, never answered for you.
        let off = Peer { off: true, ..crashed };
        assert!(doubts_now(DUE, DUE + 4 * 3_600, None, &[off]).is_empty());
        // It starts again, in use, exporting: counted again, and known once it exported after the dose.
        let back = phone(Said { started: DUE + 4 * 3_600, closed: DUE - 86_400, working: true, exported: DUE + 4 * 3_600 + 60, ..Said::default() }, DUE + 4 * 3_600 + 70);
        assert!(doubts_now(DUE, DUE + 4 * 3_600 + 90, None, &[back]).is_empty());
    }

    #[test]
    fn clocks_a_few_minutes_apart_either_way() {
        // The phone's clock 3 minutes ahead, as seen here (`ahead`). Its export at 07:59 real
        // time is dated 08:02: not after the dose for sure.
        let early = Peer { ahead: 180, ..phone(Said { started: DUE - 3_600, working: true, exported: DUE + 120, ..Said::default() }, DUE - 60) };
        assert_eq!(doubts_now(DUE, DUE, None, &[early]).len(), 1, "its 08:02 is 07:59 here");
        // Its export at 08:03 real time, dated 08:06: past the dose and the margin; known.
        let later = Peer { ahead: 180, ..phone(Said { started: DUE - 3_600, working: true, exported: DUE + 360, ..Said::default() }, DUE + 190) };
        assert!(doubts_now(DUE, DUE + 200, None, &[later]).is_empty());
        // Its clock 3 minutes behind: the export at 08:04 real time is dated 08:01: Sioul waits longer, never less.
        let behind = phone(Said { started: DUE - 3_600, working: true, exported: DUE + 60, ..Said::default() }, DUE + 250);
        assert_eq!(doubts_now(DUE, DUE + 260, None, &[behind]).len(), 1);
        let behind_later = phone(Said { started: DUE - 3_600, working: true, exported: DUE + 300, ..Said::default() }, DUE + 490);
        assert!(doubts_now(DUE, DUE + 500, None, &[behind_later]).is_empty());
        // Closed, whatever its clock: started and closed are both on its own clock.
        let closed = Peer { ahead: 600, ..phone(Said { started: DUE + 900, closed: DUE + 1_500, working: false, exported: DUE + 1_490, ..Said::default() }, DUE + 300) };
        assert!(doubts_now(DUE, DUE + 400, None, &[closed]).is_empty());
    }

    #[test]
    fn a_device_silent_for_a_week_no_longer_counts() {
        // Stopped without closing eight days ago, by its clock and as seen here: not counted.
        let gone = phone(Said { started: DUE - 10 * 86_400, working: true, exported: DUE - 8 * 86_400, ..Said::default() }, DUE - 8 * 86_400 + 30);
        assert!(doubts_now(DUE, DUE + 60, None, &[gone.clone()]).is_empty());
        // Six days: still counted, its doubt said.
        let six = phone(Said { started: DUE - 7 * 86_400, working: true, exported: DUE - 6 * 86_400, ..Said::default() }, DUE - 6 * 86_400 + 30);
        assert_eq!(doubts_now(DUE, DUE + 60, None, &[six]).len(), 1);
        // First seen here today (this device just joined), silent a month by its own date: counted a
        // week from now, never dropped for a date on another clock.
        let first = Peer { seen: DUE - 60, ..gone };
        assert_eq!(doubts_now(DUE, DUE + 60, None, std::slice::from_ref(&first)).len(), 1);
        assert!(!counts(&first, DUE + 8 * 86_400));
        // A device that stopped sharing counts no more.
        let left = phone(Said { started: DUE - 600, working: false, closed: DUE - 60, exported: DUE - 61, left: true, ..Said::default() }, DUE - 30);
        assert!(!counts(&left, DUE));
    }

    #[test]
    fn a_device_that_does_not_share_its_doses_is_known_only_closed_before() {
        let tablet = |said: Said| Peer { name: "tablet".into(), id: "tablet-id".into(), said: Some(Said { doses: false, ..said }), complete: true, seen: DUE + 310, ..Peer::default() };
        let named = Named { id: "tablet-id".into(), name: "tablet".into(), phone: false };
        // Health switched off there: what it marks never comes. In use: never known.
        let working = tablet(Said { started: DUE - 600, working: true, exported: DUE + 300, ..Said::default() });
        assert_eq!(doubts_now(DUE, DUE + 320, None, &[working]), vec![Doubt::Apart { device: named }]);
        // Closed before the dose: it could not have marked it.
        assert!(doubts_now(DUE, DUE + 320, None, &[tablet(Said { started: DUE - 7_200, closed: DUE - 3_600, exported: DUE - 3_605, ..Said::default() })]).is_empty());
        // Closed after it: it may have.
        assert_eq!(doubts_now(DUE, DUE + 700, None, &[tablet(Said { started: DUE - 600, closed: DUE + 600, exported: DUE + 595, ..Said::default() })]).len(), 1);
    }

    /// TODO 30, decided on 26 November 2026: a tablet counts as a computer
    /// for the doses unless its kind is set to phone. In the words: named by
    /// its name, and never one of the phones that decide "the phone", so the
    /// one phone beside it is still "the phone". Its alarm still counts: the
    /// system rings it whatever the kind, so a tablet put away is known closed
    /// only once its alarm's opening could have been heard, as a phone's.
    #[test]
    fn a_tablet_is_named_as_a_computer_and_its_alarm_still_counts() {
        let busy = Said { started: DUE - 3_600, working: true, exported: DUE - 900, ..Said::default() };
        let tablet = Peer { name: "tablet".into(), id: "tablet-id".into(), said: Some(Said { tablet: true, ..phone(busy.clone(), DUE - 880).said.unwrap() }), ..phone(busy.clone(), DUE - 880) };
        let doubts = doubts_now(DUE, DUE + 60, None, &[tablet.clone(), phone(busy.clone(), DUE - 880)]);
        let names: Vec<Named> = doubts.iter().filter_map(|d| match d {
            Doubt::Working { device, .. } => Some(device.clone()),
            _ => None,
        }).collect();
        assert_eq!(names, vec![Named { id: "tablet-id".into(), name: "tablet".into(), phone: false }, the_phone()], "the phone still \"the phone\" beside a tablet");
        // Put away before the dose, its opening measured: unknown until its alarm's opening could be heard.
        let away = Said { started: DUE - 7_200, closed: DUE - 3_600, working: false, exported: DUE - 3_605, imported: DUE - 3_605, ..Said::default() };
        let put_away = |tablet: bool| Peer { wake: Some(30), said: Some(Said { tablet, ..phone(away.clone(), DUE - 3_500).said.unwrap() }), ..phone(away.clone(), DUE - 3_500) };
        for at in [DUE + 60, DUE + ALARM_AFTER + 10] {
            assert_eq!(doubts_now(DUE, at, None, &[put_away(true)]).is_empty(), doubts_now(DUE, at, None, &[put_away(false)]).is_empty(), "the same as a phone at {at}");
        }
        assert!(!doubts_now(DUE, DUE + ALARM_AFTER + 10, None, &[put_away(true)]).is_empty(), "its alarm may have opened it");
    }

    #[test]
    fn each_device_said_apart() {
        // The desktop closed, the phone in use and behind, an older laptop never heard in full: two doubts, each named.
        let desktop = Peer { name: "desk".into(), id: "desk-id".into(), said: Some(Said { started: DUE - 9_000, closed: DUE - 3_600, exported: DUE - 3_601, doses: true, ..Said::default() }), complete: true, seen: DUE - 3_500, ..Peer::default() };
        let p = phone(Said { started: DUE - 3_600, working: true, exported: DUE - 900, ..Said::default() }, DUE - 880);
        let older = Peer { name: "laptop".into(), id: "laptop-id".into(), heard: DUE - 60, ..Peer::default() };
        let doubts = doubts_now(DUE, DUE + 60, None, &[desktop, p, older]);
        assert_eq!(doubts.len(), 2, "{doubts:?}");
        assert!(matches!(&doubts[0], Doubt::Working { device, .. } if device.id == "phone-id"));
        assert!(matches!(&doubts[1], Doubt::Unheard { device, until: 0, .. } if device.id == "laptop-id"));
    }

    #[test]
    fn reminded_once_never_counted() {
        let health = Health {
            medicines: vec![Medicine { id: "vitamin-d".into(), name: "Vitamin D".into(), dose: "1000 IU".into(), schedule: Schedule::Day { times: vec!["12:00".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() }],
            ..Health::default()
        };
        let mut state = HealthState::default();
        let now = at("2026-10-03T12:03[Europe/Paris]");
        let due = state.to_remind(&health, &now, 10);
        assert_eq!(due.len(), 1);
        state.reminded.insert(due[0].key.clone(), now.timestamp().as_second());
        assert!(state.to_remind(&health, &now, 10).is_empty(), "reminded once");
        assert!(state.to_remind(&health, &at("2026-10-03T13:00[Europe/Paris]"), 10).is_empty(), "past its window, no second reminder");
    }

    /// A dose held by sleep (due 05:00, waking 07:00): what looks back counts
    /// from the dose's time, the opening for it from waking (the sixth
    /// review's M1, R4): a record lost at 06:00 and a device apart closed at
    /// 06:00 leave it not known, as at its time; a phone put away before the
    /// sleep is known only once the news of an opening at waking had the time to come.
    #[test]
    /// A record found lost at 06:00 doubts every dose of its day, those due
    /// after it too: an 08:00 dose may have been marked at 05:30, in what was
    /// lost (today's doses are marked at any hour of today). It doubts the
    /// day before's as before, and nothing of the next day.
    fn a_lost_record_doubts_the_rest_of_its_day() {
        let zone = jiff::tz::TimeZone::system();
        let day = Timestamp::now().to_zoned(zone.clone()).date();
        let at = |d: Date, h: i8| d.at(h, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let lost = Some(at(day, 6));
        let record = |due: i64| doubts_now(due, due + 600, lost, &[]).contains(&Doubt::Record { since: at(day, 6) });
        assert!(record(at(day, 8)), "an 08:00 dose, maybe marked before 06:00");
        assert!(record(at(day, 23)), "the evening's");
        assert!(record(at(day, 5)), "before the loss, as before");
        assert!(!record(at(day.tomorrow().unwrap(), 8)), "the next day's could not be marked before it");
        assert!(known_from(at(day, 8), at(day, 8), at(day, 8) + 3600, lost, &[]).is_none(), "never known not marked that day");
    }

    #[test]
    fn at_waking_what_looks_back_counts_from_the_doses_time() {
        let (due, waking) = (1_800_018_000, 1_800_025_200);
        let now = waking + 30;
        // This device's record found broken at 06:00, the dose due before it: counted from the
        // dose's time, never from waking. The next day's dose at waking: nothing of the loss.
        assert_eq!(doubts_at(due, waking, now, Some(due + 3_600), &[]), [Doubt::Record { since: due + 3_600 }]);
        let next = record_day_end(due + 3_600) + (waking - due);
        assert_eq!(doubts_at(next, next, next + 30, Some(due + 3_600), &[]), [], "the day after the loss");
        // A computer that does not share its doses, open at 05:00, closed at 06:00.
        let apart = Peer {
            name: "desk".into(),
            id: "desk-id".into(),
            said: Some(Said { started: due - 600, closed: due + 3_600, working: false, exported: due + 3_600, imported: due + 3_600, doses: false, left: false, phone: false, tablet: false }),
            complete: true,
            seen: due + 3_600,
            heard: due + 3_600,
            ..Peer::default()
        };
        assert!(matches!(&doubts_at(due, waking, now, None, std::slice::from_ref(&apart))[..], [Doubt::Apart { .. }]));
        // A phone put away at 22:30, its openings' news within 30 s: known from waking + 30 s + SKEW, not from its alarm at 05:10.
        let phone = Peer {
            name: "phone".into(),
            id: "phone-id".into(),
            said: Some(Said { started: due - 30_000, closed: due - 23_400, working: false, exported: due - 23_400, imported: due - 23_400, doses: true, left: false, phone: true, tablet: false }),
            complete: true,
            seen: due - 23_400,
            heard: due - 23_400,
            wake: Some(30),
            ..Peer::default()
        };
        assert!(!doubts_at(due, waking, now, None, std::slice::from_ref(&phone)).is_empty());
        assert!(doubts_at(due, waking, waking + 30 + SKEW, None, std::slice::from_ref(&phone)).is_empty());
        assert!(doubts_now(due, now, None, std::slice::from_ref(&phone)).is_empty(), "from the dose's time, it would be known by its alarm long rung");
    }

    /// A reminder not known shown is written in `unshown` for an older Sioul
    /// (0.0.4, 0.0.5), which reads it as a dose not reminded: its alarm
    /// reminds it, its question asks about it, never "reminded"; written back
    /// by it, `unshown` stays. 0.0.3, which knows no such table, does not read
    /// it reminded either. What each device did travels in a file of its own
    /// (`dose_reminders`), which no older Sioul rewrites.
    #[test]
    fn an_older_sioul_reads_a_reminder_that_may_have_shown_as_one_to_give() {
        /// The record's tables as 0.0.5 knows them.
        #[derive(Debug, Default, Serialize, Deserialize)]
        struct Older {
            #[serde(default)]
            taken: BTreeMap<String, i64>,
            #[serde(default)]
            reminded: BTreeMap<String, i64>,
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            unshown: BTreeMap<String, i64>,
            #[serde(default)]
            not_taken: BTreeMap<String, i64>,
        }
        let key = "levo@1791360000".to_string();
        let mut new = HealthState::default();
        new.unshown.insert(key.clone(), 1_791_360_004);
        let text = toml::to_string(&new).unwrap();
        assert!(text.contains("[unshown]") && !text.contains("maybe"));
        let older: Older = toml::from_str(&text).unwrap();
        assert!(!older.reminded.contains_key(&key) && older.unshown.contains_key(&key), "to remind and to ask about, never reminded");
        let rewritten: HealthState = toml::from_str(&toml::to_string(&older).unwrap()).unwrap();
        assert!(rewritten.unshown.contains_key(&key) && rewritten.reminder_unshown(&key), "its rewrite keeps unshown");
        /// The record's tables as 0.0.3 knows them.
        #[derive(Debug, Default, Deserialize)]
        struct Oldest {
            #[serde(default)]
            reminded: BTreeMap<String, i64>,
        }
        let oldest: Oldest = toml::from_str(&text).unwrap();
        assert!(!oldest.reminded.contains_key(&key), "0.0.3: to remind, never reminded");
        // A file of 6c952fc's, with its `maybe` table: read, the table left out.
        let earlier: HealthState = toml::from_str("[unshown]\n\"levo@1791360000\" = 1791360004\n[maybe]\n\"levo@1791360000\" = 1791360002\n").unwrap();
        assert!(earlier.reminder_unshown(&key) && !toml::to_string(&earlier).unwrap().contains("maybe"));
    }

    /// A reminder that could not be shown (no notification server) is no
    /// reminder: the dose is still asked about afterwards, and told apart from
    /// one due while Sioul was closed; the record keeps it a week, and a file
    /// without it (an older Sioul's) reads and is written as before.
    #[test]
    fn a_reminder_not_shown_is_still_asked_about_and_told_apart() {
        let health = Health {
            medicines: vec![Medicine { id: "demo-pill".into(), name: "Demo pill".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["08:00".into(), "09:00".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() }],
            ..Health::default()
        };
        let now = at("2026-10-03T12:00[Europe/Paris]");
        let key = |when: &str| format!("demo-pill@{}", at(when).timestamp().as_second());
        let mut state = HealthState::default();
        // 08:00: Sioul ran, its reminder failed; 09:00: Sioul ran nowhere.
        state.unshown.insert(key("2026-10-03T08:00[Europe/Paris]"), at("2026-10-03T08:01[Europe/Paris]").timestamp().as_second());
        let asked: Vec<String> = state.unanswered(&health, &now, 12, 30).into_iter().map(|d| d.key).collect();
        assert_eq!(asked, [key("2026-10-03T08:00[Europe/Paris]"), key("2026-10-03T09:00[Europe/Paris]")], "both still asked about");
        assert!(state.reminder_unshown(&key("2026-10-03T08:00[Europe/Paris]")));
        assert!(!state.reminder_unshown(&key("2026-10-03T09:00[Europe/Paris]")));
        // Reminded later (another device, or a notification server back): a reminder, not asked.
        let mut later = state.clone();
        later.reminded.insert(key("2026-10-03T08:00[Europe/Paris]"), at("2026-10-03T08:05[Europe/Paris]").timestamp().as_second());
        assert!(!later.reminder_unshown(&key("2026-10-03T08:00[Europe/Paris]")));
        assert_eq!(later.unanswered(&health, &now, 12, 30).len(), 1);
        // Sent, not known shown (written in `unshown` too): asked about; a late answer makes it a reminder.
        let mut sent = HealthState::default();
        let nine = key("2026-10-03T09:00[Europe/Paris]");
        sent.unshown.insert(nine.clone(), at("2026-10-03T09:00[Europe/Paris]").timestamp().as_second() + 4);
        assert!(sent.reminder_unshown(&nine));
        assert!(sent.unanswered(&health, &now, 12, 30).iter().any(|d| d.key == nine), "asked about");
        let mut answered_late = sent.clone();
        answered_late.reminded.insert(nine.clone(), at("2026-10-03T09:01[Europe/Paris]").timestamp().as_second());
        assert!(!answered_late.reminder_unshown(&nine));
        // Kept as written, a week; an older Sioul's file has no table, and gets none.
        let dir = std::env::temp_dir().join(format!("sioul-unshown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("health-state.toml");
        state.save(&path, now.timestamp().as_second()).unwrap();
        let read = HealthState::read(&path).unwrap();
        assert!(read.reminder_unshown(&key("2026-10-03T08:00[Europe/Paris]")));
        let mut old = read.clone();
        old.save(&path, now.timestamp().as_second() + 8 * 86_400).unwrap();
        assert!(HealthState::read(&path).unwrap().unshown.is_empty(), "dropped after a week");
        std::fs::write(&path, "[taken]\n[reminded]\n").unwrap();
        let mut older = HealthState::read(&path).unwrap();
        assert!(older.unshown.is_empty());
        older.save(&path, now.timestamp().as_second()).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("unshown"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pharmacy_and_doctor_errands() {
        let health = Health {
            prescriptions: vec![Prescription {
                id: "vitamin-d".into(),
                title: "Vitamin D 1000 IU".into(),
                until: Some("2026-12-31".parse().unwrap()),
                refill_days: Some(28),
                last_refill: Some("2026-10-01".parse().unwrap()),
                ..Prescription::default()
            }],
            ..Health::default()
        };
        let errands: Vec<(ErrandKind, String)> = health.errands().into_iter().map(|e| (e.kind, e.day.to_string())).collect();
        assert_eq!(errands, vec![(ErrandKind::Refill, "2026-10-27".to_string()), (ErrandKind::Renew, "2026-12-17".to_string())]);
    }

    /// An errand is known by what Sioul wrote when it made it: its own mark
    /// on the task (`ERRAND`) or the record's UID (which holds a Google
    /// list's id too). Never by a word: a task the person tags "health" or
    /// « Santé », or titles as Sioul titles an errand, is their own task
    /// (regression of 12 December 2026: a letter to a health insurer, tagged
    /// "health", showed in the day planner as "Pharmacy").
    #[test]
    fn an_errand_is_known_by_its_mark_or_its_record_never_by_a_word() {
        use crate::tasks::Task;
        let titled = |language: &str, id: &str| {
            let mut args = crate::i18n::args();
            args.set("title", "Vitamin D 1000 IU");
            crate::i18n::Translator::new(language).text(id, Some(&args))
        };
        let task = |uid: &str, title: &str, categories: &[&str]| Task { uid: uid.into(), title: title.into(), categories: categories.iter().map(|c| c.to_string()).collect(), ..Task::default() };
        let marked = |uid: &str, kind: &str| Task { errand: kind.into(), ..task(uid, "Collect the order", &[]) };
        let recorded: std::collections::BTreeSet<String> = ["renamed".to_string(), "google-1".to_string()].into();
        for errand in [marked("refill", "refill"), marked("renew", "renew"), task("renamed", "Collect the order", &[]), task("google-1", "Anything", &[])] {
            assert!(is_errand(&errand, &recorded), "{errand:?}");
        }
        for own in [
            task("insurer", "Send the letter to the health insurer", &["health"]),
            task("fr", "Écrire à la mutuelle", &["Santé"]),
            task("typed-en", &titled("en", "health-errand-refill"), &[]),
            task("typed-fr", &titled("fr", "health-errand-renew"), &["santé"]),
            task("call", "Call the pharmacy", &[]),
            task("bread", "Buy bread", &["shopping"]),
        ] {
            assert!(!is_errand(&own, &recorded), "{own:?}");
        }
        // The record's errands made before the mark: marked once, by the kind their key says;
        // never one already marked, one a Google list holds (no category kept), nor a task of the person's.
        let record: BTreeMap<String, String> = [
            ("refill:d:2026-10-27".to_string(), "old-refill".to_string()),
            ("renew:d:2027-01-01".to_string(), "old-renew".to_string()),
            (format!("renew:d:2027-01-01{ELSEWHERE}"), "google-1".to_string()),
            ("refill:d:2026-11-27".to_string(), "refill".to_string()),
            ("refill:d:2026-12-27".to_string(), "on-google".to_string()),
        ]
        .into();
        let tasks = [task("old-refill", "Pharmacy: D", &["health"]), task("old-renew", "Doctor: D", &["santé"]), task("google-1", "Doctor: D", &[]), marked("refill", "refill"), task("on-google", "Pharmacy: D", &[]), task("insurer", "Health insurer", &["health"])];
        assert_eq!(unmarked_errands(&record, &tasks), vec![("old-refill".to_string(), ErrandKind::Refill), ("old-renew".to_string(), ErrandKind::Renew)]);
        // The mark's words: read whatever their case, written in capitals.
        assert_eq!(errand_line("renew"), "X-SIOUL-ERRAND:RENEW");
        assert_eq!([errand_marker_of("RENEW"), errand_marker_of(" refill "), errand_marker_of("LATER-KIND"), errand_marker_of("")], ["renew", "refill", "refill", ""]);
        assert_eq!([errand_edit_of("Renew"), errand_edit_of("none"), errand_edit_of(""), errand_edit_of("health")], [Some(String::from("renew")), Some(String::new()), Some(String::new()), None]);
        // The record's UIDs alone: its keys (they name prescriptions) and its marks are not kept.
        let dir = std::env::temp_dir().join(format!("sioul-errand-uids-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-state.toml");
        std::fs::write(&path, "[taken]\n\"vitamin-d@1790000000\" = 1790000000\n\n[errands]\n\"refill:vitamin-d:2026-10-27\" = \"uid-1\"\n").unwrap();
        assert_eq!(HealthState::errand_uids(&path), Some(["uid-1".to_string()].into()));
        // Its id on a list that keeps no UID, recorded beside it once, read with it (can-wait 10).
        let ids: BTreeMap<String, String> = [("uid-1".to_string(), "google-1".to_string())].into();
        HealthState::note_elsewhere(&path, 1_790_000_000, &ids).unwrap();
        assert_eq!(HealthState::errand_uids(&path), Some(["uid-1".to_string(), "google-1".to_string()].into()));
        let written = std::fs::read(&path).unwrap();
        HealthState::note_elsewhere(&path, 1_790_000_100, &ids).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), written, "nothing new: nothing written");
        // A record that does not read: not known, never none.
        std::fs::write(&path, "not toml [[").unwrap();
        assert_eq!(HealthState::errand_uids(&path), None);
        assert!(HealthState::note_elsewhere(&path, 1_790_000_200, &ids).is_err());
        let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(names.iter().all(|n| !n.contains("unreadable") && !n.contains("lost")), "nothing set aside: {names:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not toml [[", "nor written over");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(HealthState::errand_uids(&path), None, "lost: written here before");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_as_written_by_hand_and_by_sioul() {
        let by_hand = "[[prescription]]\nid = \"d\"\ntitle = \"Vitamin D\"\nuntil = 2026-12-31\n\n[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"days\"\ndays = 2\ntime = \"12:00\"\nfrom = 2026-10-03\n";
        let health: Health = toml::from_str(by_hand).unwrap();
        assert_eq!(health.prescriptions[0].until, Some("2026-12-31".parse().unwrap()));
        let again: Health = toml::from_str(&toml::to_string(&health).unwrap()).unwrap();
        assert_eq!(again, health);
    }

    #[test]
    fn the_watch_s_old_keys_are_read_and_left_aside() {
        // As Sioul wrote it while it read a Garmin watch's files (until 8 October 2026).
        let dir = std::env::temp_dir().join(format!("sioul-health-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let older = "errands_list = \"local/errands\"\nwatch_folder = \"~/Garmin\"\nwatch_offers = false\n\n[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n";
        std::fs::write(&path, older).unwrap();
        let health = Health::load(&path);
        assert_eq!((health.errands_list.as_str(), health.medicines.len()), ("local/errands", 1), "read as before");
        assert!(!dir.join("health.toml.unreadable").exists(), "never taken for a file that does not read");
        health.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("watch"), "{written}");
        assert_eq!(Health::load(&path), health);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A later version's fields, at the file's top and in a meal or a nap,
    /// survive this version's read and write of its own change; the watch's
    /// old keys still leave (TODO, "An older Sioul drops the new fields").
    #[test]
    fn a_later_version_s_fields_survive_a_write() {
        let dir = std::env::temp_dir().join(format!("sioul-health-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let later = "errands_list = \"local/errands\"\nwatch_folder = \"~/Garmin\"\nlater_top = \"kept\"\n\n[[prescription]]\nid = \"dr\"\ntitle = \"Thyroid\"\nlater_pharmacy = \"the one on the corner\"\n\n[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n\n[movement]\nenabled = true\nminutes = 45\nlater_move = \"stretch\"\n\n[chats]\nenabled = true\nminutes = 30\nlater_days = [\"sat\", \"sun\"]\n\n[needs]\nmeals_on = true\nnaps_on = true\n\n[[needs.meals]]\nat = \"12:30\"\nminutes = 30\nlater_meal = 3\n\n[[needs.naps]]\nat = \"14:00\"\nminutes = 20\nlater_nap = { sound = \"birds\" }\n\n[later_table]\nwhat = 1\n";
        std::fs::write(&path, later).unwrap();
        let mut health = Health::load(&path);
        assert!(!dir.join("health.toml.unreadable").exists(), "read as a file that reads");
        assert_eq!(health.other.get("later_top").and_then(|v| v.as_str()), Some("kept"));
        assert!(!health.other.contains_key("watch_folder"), "the watch's old key left aside");
        assert_eq!(health.needs.meals[0].other.get("later_meal").and_then(|v| v.as_integer()), Some(3));
        // A change of this version's own, written whole.
        health.errands_list = "local/other".into();
        health.needs.naps[0].minutes = 25;
        health.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        // A prescription's, the pause's and the chats' too (data-loss brief 8a).
        assert_eq!(health.prescriptions[0].other.0.get("later_pharmacy").and_then(|v| v.as_str()), Some("the one on the corner"));
        assert!(health.movement.other.0.contains_key("later_move") && health.chats.other.0.contains_key("later_days"));
        for kept in ["later_top", "later_meal", "birds", "later_table", "later_pharmacy", "the one on the corner", "later_move", "later_days"] {
            assert!(written.contains(kept), "{kept}: {written}");
        }
        assert!(!written.contains("watch"), "{written}");
        let again = Health::load(&path);
        assert_eq!(again, health);
        assert_eq!((again.needs.naps[0].minutes, again.errands_list.as_str()), (25, "local/other"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A key and a table a later version wrote in a medicine stay through this
    /// version's writes: another medicine changed, its own plan and words, the
    /// next dose a take moves. A file without any is written byte for byte as before.
    #[test]
    fn what_a_later_version_wrote_in_a_medicine_is_written_back() {
        let dir = std::env::temp_dir().join(format!("sioul-health-later-medicine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let corvan = "[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\ndose = \"1 g\"\n";
        let schedule = "\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = 1800000000\n";
        std::fs::write(&path, format!("{corvan}later_form = \"drops\"\n{schedule}\n[medicine.later_course]\nweeks = 3\n")).unwrap();
        let kept = || {
            let written = std::fs::read_to_string(&path).unwrap();
            let table: toml::Table = toml::from_str(&written).unwrap();
            let medicine = table["medicine"][0].clone();
            assert_eq!((medicine["later_form"].as_str(), medicine["later_course"]["weeks"].as_integer()), (Some("drops"), Some(3)), "{written}");
            medicine
        };
        Health::change(&path, |health| {
            health.medicines.push(at_set_times("iron", "Iron"));
            health.medicines[0].dose = "2 g".into();
            Ok(())
        })
        .unwrap();
        assert_eq!(kept()["dose"].as_str(), Some("2 g"));
        Health::change(&path, |health| Ok(health.taken_at("corvan@1800000000", 1_800_003_600))).unwrap();
        assert_eq!(kept()["schedule"]["from"].as_integer(), Some(1_800_003_600 + 6 * 3600));
        Health::change(&path, |health| {
            let was = health.medicines[0].clone();
            let wanted = Medicine { schedule: Schedule::Hours { hours: 8, from: 1_800_003_600 }, other: Default::default(), ..was.clone() };
            health.medicines[0].set_plan_from_form(&was, &wanted, 1_800_003_600, &Rhythm::default(), true).unwrap();
            health.medicines[0].set_takes("1 g", &[take("08:00", "")]).unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(kept()["schedule"]["every"].as_str(), Some("day"));

        // Without any: the same bytes as a medicine that kept nothing.
        std::fs::write(&path, format!("{corvan}{schedule}")).unwrap();
        Health::change(&path, |_| Ok(())).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("{corvan}{schedule}")), "{written}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_no_longer_reads_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("sioul-health-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        assert_eq!(Health::load(&path), Health::default(), "none yet");
        let broken = "[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"fortnight\"\n";
        std::fs::write(&path, broken).unwrap();
        assert_eq!(Health::load(&path), Health::default());
        Health::default().save(&path).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("health.toml.unreadable")).unwrap(), broken, "what was there is kept");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Porch's doses at a desktop: due now, Sioul running (shown, reminded
    /// or not); due earlier today, reminded but not answered (shown, until
    /// marked, twelve hours after, or the day's end); due while Sioul ran
    /// nowhere (asked apart, not here); marked either way (gone).
    #[test]
    fn todays_doses_until_marked() {
        let health = Health {
            medicines: vec![
                Medicine { id: "levo".into(), name: "Levothyroxine".into(), dose: "75 µg".into(), schedule: Schedule::Day { times: vec!["07:30".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() },
                Medicine { id: "iron".into(), name: "Iron".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["12:00".into(), "21:00".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() },
                Medicine { id: "zinc".into(), name: "Zinc".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["09:00".into(), "23:50".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() },
            ],
            ..Health::default()
        };
        let key = |id: &str, when: &str| format!("{id}@{}", at(when).timestamp().as_second());
        let keys = |doses: Vec<Dose>| doses.into_iter().map(|d| d.key).collect::<Vec<_>>();
        let mut state = HealthState::default();
        // 07:30 reminded while Sioul ran, never answered; 09:00 due while Sioul ran nowhere.
        state.reminded.insert(key("levo", "2026-10-06T07:30[Europe/Paris]"), at("2026-10-06T07:31[Europe/Paris]").timestamp().as_second());
        let noon = at("2026-10-06T12:00:30[Europe/Paris]");
        assert_eq!(keys(state.due_today(&health, &noon, 12, 30)), [key("levo", "2026-10-06T07:30[Europe/Paris]"), key("iron", "2026-10-06T12:00[Europe/Paris]")]);
        assert_eq!(keys(state.unanswered(&health, &noon, 12, 30)), [key("zinc", "2026-10-06T09:00[Europe/Paris]")]);
        // Before its time, a dose is not due; at its minute, it is.
        assert_eq!(keys(state.due_today(&health, &at("2026-10-06T11:59[Europe/Paris]"), 12, 30)), [key("levo", "2026-10-06T07:30[Europe/Paris]")]);
        // Within its half hour and not reminded (the reminder waits for news): shown all the same.
        let mut waiting = state.clone();
        waiting.reminded.clear();
        assert_eq!(keys(waiting.due_today(&health, &at("2026-10-06T07:45[Europe/Paris]"), 12, 30)), [key("levo", "2026-10-06T07:30[Europe/Paris]")]);
        // Past its half hour without a reminder anywhere: the question on doses due while closed instead.
        assert!(waiting.due_today(&health, &at("2026-10-06T08:10[Europe/Paris]"), 12, 30).is_empty());
        // Marked taken, or said not taken: gone.
        state.taken.insert(key("iron", "2026-10-06T12:00[Europe/Paris]"), noon.timestamp().as_second());
        state.not_taken.insert(key("zinc", "2026-10-06T09:00[Europe/Paris]"), noon.timestamp().as_second());
        assert_eq!(keys(state.due_today(&health, &noon, 12, 30)), [key("levo", "2026-10-06T07:30[Europe/Paris]")]);
        // Twelve hours after its time: no longer shown; the evening's iron instead.
        let evening = at("2026-10-06T21:05[Europe/Paris]");
        state.reminded.insert(key("iron", "2026-10-06T21:00[Europe/Paris]"), evening.timestamp().as_second());
        assert_eq!(keys(state.due_today(&health, &evening, 12, 30)), [key("iron", "2026-10-06T21:00[Europe/Paris]")]);
        // The day ends: yesterday's are not today's, even within twelve hours.
        let night = at("2026-10-07T00:30[Europe/Paris]");
        assert!(state.due_today(&health, &night, 12, 30).is_empty());
        // Yesterday's 23:50 zinc, reminded nowhere, past its half hour: the question's.
        assert_eq!(keys(state.unanswered(&health, &night, 12, 30)), [key("zinc", "2026-10-06T23:50[Europe/Paris]")]);
    }

    #[test]
    fn chats_covered_after_their_time() {
        let limit = ChatLimit { enabled: true, minutes: 2, locked_minutes: 30, ..ChatLimit::default() };
        let mut state = HealthState::default();
        let now = at("2026-10-03T20:00[Europe/Paris]");
        assert!(!state.chat_minute(&limit, &now));
        assert!(state.chat_minute(&limit, &now), "the second minute reaches the limit");
        assert!(state.chats_covered(&at("2026-10-03T20:29[Europe/Paris]")));
        assert!(!state.chats_covered(&at("2026-10-03T20:31[Europe/Paris]")), "back after the time chosen");
    }

    /// Turned on with its numbers left as the window shows them (kept as
    /// 0), the limit is the one shown: 60 minutes a day, covered for 30.
    #[test]
    fn a_limit_turned_on_without_its_numbers_is_the_one_shown() {
        let limit = ChatLimit { enabled: true, minutes: 0, locked_minutes: 0, ..ChatLimit::default() };
        assert_eq!((limit.after(), limit.cover()), (CHAT_MINUTES, CHAT_LOCKED_MINUTES));
        let mut state = HealthState::default();
        let now = at("2026-10-03T20:00[Europe/Paris]");
        for minute in 1..CHAT_MINUTES {
            assert!(!state.chat_minute(&limit, &now), "minute {minute} is under the limit");
        }
        assert!(state.chat_minute(&limit, &now), "the sixtieth minute reaches the limit shown");
        assert!(state.chats_covered(&at("2026-10-03T20:29[Europe/Paris]")));
        assert!(!state.chats_covered(&at("2026-10-03T20:31[Europe/Paris]")), "back after the thirty minutes shown");
        let off = ChatLimit { enabled: false, minutes: 0, locked_minutes: 0, ..ChatLimit::default() };
        let mut state = HealthState::default();
        for _ in 0..200 {
            assert!(!state.chat_minute(&off, &now), "a limit turned off covers nothing");
        }
    }

    /// A medicine as Sioul 0.0.3 reads and writes it, before takes had
    /// amounts of their own: the fields it knows, the others dropped at its
    /// next save.
    mod older {
        use jiff::civil::Date;
        use serde::{Deserialize, Serialize};

        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub struct Health {
            #[serde(rename = "medicine", default)]
            pub medicines: Vec<Medicine>,
        }

        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        pub struct Medicine {
            pub id: String,
            pub name: String,
            #[serde(default, skip_serializing_if = "String::is_empty")]
            pub dose: String,
            pub schedule: Schedule,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub prescription: Option<String>,
            #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
            pub until: Option<Date>,
            #[serde(default, skip_serializing_if = "std::ops::Not::not")]
            pub paused: bool,
        }

        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(tag = "every", rename_all = "kebab-case")]
        pub enum Schedule {
            Day {
                times: Vec<String>,
            },
            Days {
                days: u32,
                time: String,
                #[serde(deserialize_with = "crate::budget::dates::required")]
                from: Date,
            },
            Hours {
                hours: u32,
                from: i64,
            },
        }
    }

    fn take(time: &str, amount: &str) -> Take {
        Take { time: time.into(), amount: amount.into() }
    }

    fn at_set_times(id: &str, name: &str) -> Medicine {
        Medicine { id: id.into(), name: name.into(), dose: String::new(), schedule: Schedule::Day { times: Vec::new(), amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() }
    }

    /// The doses of a day: time, name and amount, in order.
    fn day_of(health: &Health, day: &str) -> Vec<(String, String, String)> {
        let start = at(&format!("{day}T00:00[Europe/Paris]"));
        let end = start.checked_add(Span::new().days(1)).unwrap();
        health.doses(&start, &end).into_iter().map(|d| (d.at.strftime("%H:%M").to_string(), d.name, d.dose)).collect()
    }

    fn said(rows: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        rows.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect()
    }

    #[test]
    fn each_take_its_time_and_its_own_amount() {
        // The same amount at every take: the medicine's dose, the file as before.
        let mut same = at_set_times("zinc", "Zinc");
        same.set_takes("1 tablet", &[take("20:00", ""), take("8:00", "1 tablet")]).unwrap();
        assert_eq!(same.dose, "1 tablet");
        assert_eq!(same.schedule, Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: BTreeMap::new() });
        assert!(!toml::to_string(&Health { medicines: vec![same.clone()], ..Health::default() }).unwrap().contains("amounts"));
        // 1 tablet at 08:00, 2 at 20:00: each take its own; the form's dose, the most usual.
        let mut iron = at_set_times("iron", "Iron");
        iron.set_takes("1 tablet", &[take("08:00", ""), take("20:00", "2 tablets")]).unwrap();
        assert_eq!(iron.takes(), [take("08:00", "1 tablet"), take("20:00", "2 tablets")]);
        assert_eq!(iron.usual(), "1 tablet");
        assert_eq!(iron.takes_line(), "08:00 · 1 tablet, 20:00 · 2 tablets");
        assert_eq!(iron.dose, iron.takes_line(), "what an older Sioul says with each dose");
        let health = Health { medicines: vec![iron.clone(), same], ..Health::default() };
        assert_eq!(day_of(&health, "2026-10-08"), said(&[("08:00", "Iron", "1 tablet"), ("08:00", "Zinc", "1 tablet"), ("20:00", "Iron", "2 tablets"), ("20:00", "Zinc", "1 tablet")]));
        // The doses fall due as they would with one amount for all: the same keys, the same times.
        let plain = Health { medicines: vec![Medicine { schedule: Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: BTreeMap::new() }, ..iron.clone() }], ..Health::default() };
        let keys = |h: &Health| h.doses(&at("2026-10-08T00:00[Europe/Paris]"), &at("2026-10-10T00:00[Europe/Paris]")).into_iter().filter(|d| d.medicine == "iron").map(|d| (d.key, d.at)).collect::<Vec<_>>();
        assert_eq!(keys(&health), keys(&plain));
        // A take with no amount among others: none said for it, never another's.
        let mut some = at_set_times("d", "Vitamin D");
        some.set_takes("", &[take("08:00", ""), take("20:00", "2 drops")]).unwrap();
        assert_eq!(some.takes(), [take("08:00", ""), take("20:00", "2 drops")]);
        assert_eq!(some.dose, "08:00, 20:00 · 2 drops");
        assert_eq!(some.usual(), "", "the earliest on a tie");
        // What cannot be set: no take, a time that does not read, two takes at one time.
        assert_eq!(at_set_times("x", "X").set_takes("", &[]), Err(TakeProblem::None));
        assert_eq!(at_set_times("x", "X").set_takes("", &[take(" 8h ", "")]), Err(TakeProblem::Unreadable("8h".into())));
        assert_eq!(at_set_times("x", "X").set_takes("", &[take("08:00", "1"), take("8:00", "2")]), Err(TakeProblem::Twice("08:00".into())));
        // Set again alike: the amounts go, the dose is the one amount again.
        iron.set_takes("2 tablets", &[take("08:00", ""), take("20:00", "")]).unwrap();
        assert_eq!((iron.dose.as_str(), iron.takes()), ("2 tablets", vec![take("08:00", "2 tablets"), take("20:00", "2 tablets")]));
    }

    #[test]
    fn a_prescription_with_three_medicines_and_several_takes_each() {
        let mut levo = at_set_times("levo", "Levothyroxine");
        levo.set_takes("75 µg", &[take("07:30", "")]).unwrap();
        let mut iron = at_set_times("iron", "Iron");
        iron.set_takes("1 tablet", &[take("08:00", ""), take("13:00", ""), take("20:00", "2 tablets")]).unwrap();
        let mut magnesium = at_set_times("magnesium", "Magnesium");
        magnesium.set_takes("300 mg", &[take("12:30", "150 mg"), take("21:30", "")]).unwrap();
        let mut health = Health {
            prescriptions: vec![Prescription { id: "dr".into(), title: "Thyroid and iron".into(), refill_days: Some(30), last_refill: Some("2026-10-01".parse().unwrap()), ..Prescription::default() }],
            medicines: vec![levo, iron, magnesium],
            ..Health::default()
        };
        for medicine in &mut health.medicines {
            medicine.prescription = Some("dr".into());
        }
        assert_eq!(
            day_of(&health, "2026-10-08"),
            said(&[("07:30", "Levothyroxine", "75 µg"), ("08:00", "Iron", "1 tablet"), ("12:30", "Magnesium", "150 mg"), ("13:00", "Iron", "1 tablet"), ("20:00", "Iron", "2 tablets"), ("21:30", "Magnesium", "300 mg")])
        );
        // Written and read again: the same.
        let again: Health = toml::from_str(&toml::to_string(&health).unwrap()).unwrap();
        assert_eq!(again, health);
        // One taken out: the others fall due as before.
        health.medicines.retain(|m| m.id != "iron");
        assert_eq!(day_of(&health, "2026-10-08"), said(&[("07:30", "Levothyroxine", "75 µg"), ("12:30", "Magnesium", "150 mg"), ("21:30", "Magnesium", "300 mg")]));
        assert_eq!(health.errands().len(), 1, "its pharmacy, as before");
    }

    #[test]
    fn an_older_file_reads_as_before() {
        // As Sioul 0.0.3 writes a medicine: no amounts.
        let text = "[[medicine]]\nid = \"iron\"\nname = \"Iron\"\ndose = \"1 tablet\"\n\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"20:00\"]\n";
        let health: Health = toml::from_str(text).unwrap();
        assert_eq!(health.medicines[0].takes(), [take("08:00", "1 tablet"), take("20:00", "1 tablet")]);
        assert_eq!(day_of(&health, "2026-10-08"), said(&[("08:00", "Iron", "1 tablet"), ("20:00", "Iron", "1 tablet")]));
        // Written again by this Sioul: what 0.0.3 reads, field for field.
        let written = toml::to_string(&health).unwrap();
        assert!(!written.contains("amounts"), "{written}");
        assert_eq!(toml::from_str::<older::Health>(&written).unwrap(), toml::from_str::<older::Health>(text).unwrap());
    }

    #[test]
    fn an_older_sioul_reads_the_times_and_says_every_amount() {
        let mut iron = at_set_times("iron", "Iron");
        iron.set_takes("1 tablet", &[take("08:00", ""), take("20:00", "2 tablets")]).unwrap();
        let health = Health { medicines: vec![iron], ..Health::default() };
        let written = toml::to_string(&health).unwrap();
        // Sioul 0.0.3 reads the file: the same times, and the whole line as the dose of each.
        let old: older::Health = toml::from_str(&written).unwrap();
        assert_eq!(old.medicines[0].schedule, older::Schedule::Day { times: vec!["08:00".into(), "20:00".into()] });
        assert_eq!(old.medicines[0].dose, "08:00 · 1 tablet, 20:00 · 2 tablets");
        // It saves it again, dropping the amounts: the doses fall due as they did, each saying the whole line.
        let back: Health = toml::from_str(&toml::to_string(&old).unwrap()).unwrap();
        assert_eq!(back.medicines[0].schedule, Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: BTreeMap::new() });
        let (start, end) = (at("2026-10-08T00:00[Europe/Paris]"), at("2026-10-10T00:00[Europe/Paris]"));
        let due = |h: &Health| h.doses(&start, &end).into_iter().map(|d| (d.key, d.at)).collect::<Vec<_>>();
        assert_eq!(due(&back), due(&health));
        assert!(back.doses(&start, &end).iter().all(|d| d.dose == "08:00 · 1 tablet, 20:00 · 2 tablets"));
    }

    #[test]
    fn a_take_moved_by_the_change_of_hour_keeps_its_amount() {
        // 02:30 does not exist in Paris on 29 March 2026: the dose comes at 03:30, its amount with it.
        let mut night = at_set_times("night", "Night drops");
        night.set_takes("1 drop", &[take("02:30", "3 drops"), take("08:00", "")]).unwrap();
        let health = Health { medicines: vec![night], ..Health::default() };
        assert_eq!(day_of(&health, "2026-03-29"), said(&[("03:30", "Night drops", "3 drops"), ("08:00", "Night drops", "1 drop")]));
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let doses = health.doses(&at("2026-03-29T00:00[Europe/Paris]"), &at("2026-03-30T00:00[Europe/Paris]"));
        assert_eq!(health.amount_of(&doses[0].key, &zone).as_deref(), Some("3 drops"));
        assert_eq!(health.amount_of(&doses[1].key, &zone).as_deref(), Some("1 drop"));
        // A dose the schedule no longer has: the amount at its time of day; a medicine gone: none.
        assert_eq!(health.amount_of(&format!("night@{}", at("2026-03-30T02:30[Europe/Paris]").timestamp().as_second() + 60), &zone).as_deref(), Some(""));
        assert_eq!(health.amount_of("gone@1800000000", &zone), None);
    }

    /// A medicine's generic name, strength and first day: written only when
    /// given, read back, said precisely for a professional; reminders keep
    /// the short name. Sioul 0.0.3 reads the file, its doses the same.
    #[test]
    fn generic_name_and_strength_written_only_when_given() {
        let mut levo = at_set_times("levo", "Thyrolan");
        levo.set_takes("1 tablet", &[take("07:30", "")]).unwrap();
        // None given: the file as before.
        let plain = toml::to_string(&Health { medicines: vec![levo.clone()], ..Health::default() }).unwrap();
        assert!(!plain.contains("generic") && !plain.contains("strength") && !plain.contains("since"), "{plain}");
        assert_eq!(levo.precise(), "Thyrolan");
        levo.generic = "levothyroxine".into();
        levo.strength = "75 µg".into();
        levo.since = Some("2026-03-02".parse().unwrap());
        let health = Health { medicines: vec![levo.clone()], ..Health::default() };
        let written = toml::to_string(&health).unwrap();
        let again: Health = toml::from_str(&written).unwrap();
        assert_eq!(again, health, "read back as written");
        assert_eq!(levo.precise(), "Thyrolan — levothyroxine 75 µg");
        assert_eq!(levo.short_name(), "Thyrolan");
        // The name is the generic name: said once.
        assert_eq!(Medicine { name: "Levothyroxine".into(), ..levo.clone() }.precise(), "levothyroxine 75 µg");
        // Reminders, the day's list, the card: the short name, the take's amount.
        assert_eq!(day_of(&health, "2026-10-08"), said(&[("07:30", "Thyrolan", "1 tablet")]));
        // Sioul 0.0.3 reads it: the same name and times; the new fields dropped at its save, the doses the same.
        let old: older::Health = toml::from_str(&written).unwrap();
        assert_eq!((old.medicines[0].name.as_str(), old.medicines[0].dose.as_str()), ("Thyrolan", "1 tablet"));
        let back: Health = toml::from_str(&toml::to_string(&old).unwrap()).unwrap();
        assert_eq!((back.medicines[0].generic.as_str(), back.medicines[0].strength.as_str(), back.medicines[0].since), ("", "", None));
        let (start, end) = (at("2026-10-08T00:00[Europe/Paris]"), at("2026-10-10T00:00[Europe/Paris]"));
        let due = |h: &Health| h.doses(&start, &end).into_iter().map(|d| (d.key, d.at, d.name, d.dose)).collect::<Vec<_>>();
        assert_eq!(due(&back), due(&health));
        // Written by hand with a generic name and no name: the generic name stands in.
        let by_hand = "[[medicine]]\nid = \"m\"\nname = \"\"\ngeneric = \"metformin\"\nstrength = \"500 mg\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n";
        let hand: Health = toml::from_str(by_hand).unwrap();
        assert_eq!((hand.medicines[0].short_name().as_str(), hand.medicines[0].precise().as_str()), ("metformin", "metformin 500 mg"));
        assert_eq!(day_of(&hand, "2026-10-08")[0].1, "metformin");
    }

    /// The review of 5 October 2026, F10 and F22: a record of no bytes (a
    /// crash after a write that had not reached a phone's disk, a full disk)
    /// read as lost, never as a sound empty one, the doses due before then in
    /// doubt; the same once the state folder is wiped whole, its witness with
    /// it, the one kept apart in the data folder telling. Each dose's records
    /// alike.
    #[test]
    fn a_record_of_no_bytes_or_gone_with_its_folder_is_lost_never_empty() {
        let dir = std::env::temp_dir().join(format!("sioul-record-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (state, data) = (dir.join("state"), dir.join("data"));
        APART.with(|apart| *apart.borrow_mut() = Some(data.clone()));
        let path = state.join("health-state.toml");
        assert_eq!(HealthState::read(&path), Ok(HealthState::default()), "never written: nothing lost");
        HealthState::update(&path, DUE, |s| {
            s.taken.insert("iron@1800000000".into(), DUE);
        })
        .unwrap();
        std::fs::write(&path, "").unwrap();
        assert_eq!(HealthState::read(&path), Err(Unsound::Lost), "of no bytes, written before");
        std::fs::remove_dir_all(&state).unwrap();
        assert_eq!(HealthState::read(&path), Err(Unsound::Lost), "the state folder wiped, the witness apart kept");
        HealthState::set_aside(&path, DUE).unwrap();
        assert_eq!(HealthState::read(&path), Ok(HealthState::default()), "set aside: a new record starts");
        let records = state.join("health-doses.toml");
        crate::doses::DoseRecords::update(&records, DUE, |r| r.open("iron@1800000000", "desk-id", DUE)).unwrap();
        std::fs::write(&records, "").unwrap();
        assert_eq!(crate::doses::DoseRecords::read(&records), Err(Unsound::Lost));
        std::fs::remove_dir_all(&state).unwrap();
        assert_eq!(crate::doses::DoseRecords::read(&records), Err(Unsound::Lost));
        APART.with(|apart| *apart.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The check of 36002ea, A2: a health file of no bytes, or gone though
    /// written here, was lost (Sioul never writes it empty): never read as no
    /// medicines, never written over; a move taken back (`DoseBacks`)
    /// puts the start back on every device, unless it moved again since; a
    /// witness that cannot be made never says the write failed.
    #[test]
    fn a_health_file_of_no_bytes_is_lost_and_a_move_taken_back_comes_back() {
        let dir = std::env::temp_dir().join(format!("sioul-health-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("health.toml");
        let start = at("2026-10-05T08:00[Europe/Paris]").timestamp().as_second();
        let medicine = |from: i64| Medicine { id: "antibiotic".into(), name: "Antibiotic".into(), dose: "1 tablet".into(), schedule: Schedule::Hours { hours: 8, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        Health { medicines: vec![medicine(start)], ..Health::default() }.save(&path).unwrap();
        assert!(witnessed(&path), "its witness made");
        assert_eq!(Health::read(&path).unwrap().medicines.len(), 1);
        std::fs::write(&path, "").unwrap();
        assert!(matches!(Health::read(&path), Err(Unsound::Lost)), "of no bytes: lost");
        assert!(matches!(Health::read_bytes(&path), Err(Unsound::Lost)));
        assert!(Health::change(&path, |h| Ok(h.medicines.clear())).is_err(), "never written over");
        assert_eq!(std::fs::read(&path).unwrap(), b"");
        assert!(!path.with_extension("toml.unreadable").exists(), "nothing to copy aside");
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(Health::read(&path), Err(Unsound::Lost)), "gone though written here");
        // A move taken back: the start put back, where it is where the take had moved it.
        let late = start + 90 * 60;
        let after = late + 8 * 3600;
        let mut health = Health { medicines: vec![medicine(after)], ..Health::default() };
        let mut state = HealthState::default();
        let mut backs = crate::dose_backs::DoseBacks::default();
        backs.restore(&format!("antibiotic@{start}"), start, after, late + 600);
        assert!(health.mend_shifts(&state, &backs, i64::MAX));
        assert!(matches!(health.medicines[0].schedule, Schedule::Hours { from, .. } if from == start), "put back");
        assert!(!health.mend_shifts(&state, &backs, i64::MAX), "once");
        // Moved again since (the next dose taken late, its move recorded): left where that move put it.
        let mut health = Health { medicines: vec![medicine(after)], ..Health::default() };
        let next = after + 3600 + 8 * 3600;
        state.moved.insert(format!("antibiotic@{after}"), [after, next]);
        state.taken.insert(format!("antibiotic@{after}"), after + 3600);
        assert!(health.mend_shifts(&state, &backs, i64::MAX));
        assert!(matches!(health.medicines[0].schedule, Schedule::Hours { from, .. } if from == next), "the later move holds");
        // Kept a week, in a file of its own.
        let backs_path = dir.join(crate::dose_backs::FILE);
        crate::dose_backs::DoseBacks::update(&backs_path, late, |b| b.restore("antibiotic@1", 1, 2, late)).unwrap();
        assert_eq!(crate::dose_backs::DoseBacks::read(&backs_path).unwrap().back.len(), 1);
        crate::dose_backs::DoseBacks::update(&backs_path, late + 8 * 86_400, |_| ()).unwrap();
        assert!(crate::dose_backs::DoseBacks::read(&backs_path).unwrap().back.is_empty(), "a week, then gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// H3 of the check of 1b6795e: two doses of one medicine taken late at
    /// the same minute move its start to the same place; the first taken
    /// back, its restore never undoes the second's move, still marked: the
    /// next dose comes the hours after its take, on every device, whatever
    /// its start was; and a time corrected later replaces its dose's move,
    /// the start it had moved to put back first, then moved on, and taken
    /// back all the same.
    #[test]
    fn a_take_back_never_undoes_another_dose_s_move() {
        let medicine = |from: i64| Medicine { id: "corvan".into(), name: "Corvan".into(), dose: "1 g".into(), schedule: Schedule::Hours { hours: 6, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let from_of = |health: &Health| match health.medicines[0].schedule { Schedule::Hours { from, .. } => from, _ => 0 };
        let day = at("2026-10-05T00:00[Europe/Paris]").timestamp().as_second();
        let (h20, h02, h08, h10, h16) = (day - 4 * 3600, day + 2 * 3600, day + 8 * 3600, day + 10 * 3600, day + 16 * 3600);
        let mut state = HealthState::default();
        let mut backs = crate::dose_backs::DoseBacks::default();
        // 02:00 marked at 10:00 by mistake, then taken back; 08:00 marked at 10:00.
        backs.restore(&format!("corvan@{h02}"), h20, h16, h10 + 60);
        state.taken.insert(format!("corvan@{h08}"), h10);
        state.moved.insert(format!("corvan@{h08}"), [h20, h16]);
        for start in [h16, h20] {
            let mut health = Health { medicines: vec![medicine(start)], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(from_of(&health), h16, "from {start}: the 08:00 dose's move holds");
            assert!(!health.mend_shifts(&state, &backs, i64::MAX), "stands still");
        }
        // The 08:00 dose's time corrected to 11:30: its move replaced, the start it had moved to put back first.
        let h1730 = day + 17 * 3600 + 1800;
        state.taken.insert(format!("corvan@{h08}"), h10 + 5400);
        state.moved.insert(format!("corvan@{h08}"), [h20, h1730]);
        backs.restore(&format!("corvan@{h08}"), h20, h16, h10 + 600);
        for start in [h16, h20, h1730] {
            let mut health = Health { medicines: vec![medicine(start)], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(from_of(&health), h1730, "from {start}: moved from the corrected time");
        }
        // Then taken back: where it was, from either start a device holds.
        state.taken.remove(&format!("corvan@{h08}"));
        state.moved.remove(&format!("corvan@{h08}"));
        backs.restore(&format!("corvan@{h08}"), h20, h1730, h10 + 900);
        for start in [h16, h1730] {
            let mut health = Health { medicines: vec![medicine(start)], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(from_of(&health), h20, "from {start}: put back");
        }
        // Taken anew: what was to be put back of that dose is passed.
        backs.passed(&format!("corvan@{h08}"));
        assert!(backs.back.keys().all(|name| !name.starts_with(&format!("corvan@{h08}~"))));
    }

    /// Two devices moved the start from one dose time, neither knowing of
    /// the other: the desk marks the 14:00 dose at 14:00, the phone the 08:00
    /// dose at 08:30, said late, and the phone's medicine is written last.
    /// Whichever version a device holds, the start is never before the end of
    /// a move still marked: no dose before the interval after a take (the A3
    /// dose model). The 14:00 dose taken back: the phone's move alone holds.
    #[test]
    fn no_start_before_a_marked_take_s_interval_whichever_version_won() {
        let medicine = |from: i64| Medicine { id: "corvan".into(), name: "Corvan".into(), dose: "1 g".into(), schedule: Schedule::Hours { hours: 6, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let from_of = |health: &Health| match health.medicines[0].schedule { Schedule::Hours { from, .. } => from, _ => 0 };
        let day = at("2026-10-05T00:00[Europe/Paris]").timestamp().as_second();
        let (h08, h0830, h14, h1430, h20) = (day + 8 * 3600, day + 8 * 3600 + 1800, day + 14 * 3600, day + 14 * 3600 + 1800, day + 20 * 3600);
        let mut state = HealthState::default();
        let mut backs = crate::dose_backs::DoseBacks::default();
        state.taken.insert(format!("corvan@{h14}"), h14);
        state.moved.insert(format!("corvan@{h14}"), [h08, h20]);
        state.taken.insert(format!("corvan@{h08}"), h0830);
        state.moved.insert(format!("corvan@{h08}"), [h08, h1430]);
        for start in [h08, h1430, h20] {
            let mut health = Health { medicines: vec![medicine(start)], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(from_of(&health), h20, "from {start}: six hours after the latest take");
            assert!(!health.mend_shifts(&state, &backs, i64::MAX), "stands still");
        }
        // The 14:00 dose taken back: its move put back; the phone's take of 08:30 alone moves it.
        state.taken.remove(&format!("corvan@{h14}"));
        state.moved.remove(&format!("corvan@{h14}"));
        backs.restore(&format!("corvan@{h14}"), h08, h20, h14 + 600);
        for start in [h1430, h20] {
            let mut health = Health { medicines: vec![medicine(start)], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(from_of(&health), h1430, "from {start}: six hours after the take that holds");
        }
    }

    /// F23: a medicine's start, moved by a dose taken late, put back by an
    /// edit made elsewhere meanwhile: moved again where the mark said, its
    /// edit kept; twice moved, both; nothing to mend, nothing changed.
    #[test]
    fn a_move_lost_to_an_edit_elsewhere_is_mended() {
        let start = at("2026-10-05T08:00[Europe/Paris]").timestamp().as_second();
        let mut health = Health {
            medicines: vec![Medicine { id: "antibiotic".into(), name: "Antibiotic".into(), dose: "1 tablet, with food".into(), schedule: Schedule::Hours { hours: 8, from: start }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() }],
            ..Health::default()
        };
        let mut state = HealthState::default();
        let late = start + 90 * 60;
        state.moved.insert(format!("antibiotic@{start}"), [start, late + 8 * 3600]);
        assert!(health.mend_shifts(&state, &crate::dose_backs::DoseBacks::default(), i64::MAX));
        assert!(matches!(health.medicines[0].schedule, Schedule::Hours { from, .. } if from == late + 8 * 3600));
        assert_eq!(health.medicines[0].dose, "1 tablet, with food", "its other changes kept");
        assert!(!health.mend_shifts(&state, &crate::dose_backs::DoseBacks::default(), i64::MAX), "mended once");
        let next = late + 8 * 3600;
        state.moved.insert(format!("antibiotic@{next}"), [next, next + 3600 + 8 * 3600]);
        health.medicines[0].schedule = Schedule::Hours { hours: 8, from: start };
        assert!(health.mend_shifts(&state, &crate::dose_backs::DoseBacks::default(), i64::MAX));
        assert!(matches!(health.medicines[0].schedule, Schedule::Hours { from, .. } if from == next + 3600 + 8 * 3600), "both moves");
    }

    /// R10 of the review of 10 October 2026: two moves from one start (the
    /// second dose marked on a device the first move had not reached): the
    /// mend goes where the latest mark moved it, whatever the keys' order.
    #[test]
    fn two_moves_from_one_start_mend_to_the_latest_mark() {
        let start = at("2026-10-05T08:00[Europe/Paris]").timestamp().as_second();
        let medicine = Medicine { id: "antibiotic".into(), name: "Antibiotic".into(), dose: "1 tablet".into(), schedule: Schedule::Hours { hours: 8, from: start }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let mut state = HealthState::default();
        // The dose of 08:00 taken at 09:30 on the phone; the one of 16:00 taken at 16:45 on the desk, which still had 08:00 as its start.
        let (first, second) = (format!("antibiotic@{start}"), format!("antibiotic@{}", start + 8 * 3600));
        state.moved.insert(first.clone(), [start, start + 90 * 60 + 8 * 3600]);
        state.moved.insert(second.clone(), [start, start + 8 * 3600 + 45 * 60 + 8 * 3600]);
        state.taken.insert(first, start + 90 * 60);
        state.taken.insert(second, start + 8 * 3600 + 45 * 60);
        let mut health = Health { medicines: vec![medicine.clone()], ..Health::default() };
        assert!(health.mend_shifts(&state, &crate::dose_backs::DoseBacks::default(), i64::MAX));
        assert!(matches!(health.medicines[0].schedule, Schedule::Hours { from, .. } if from == start + 8 * 3600 + 45 * 60 + 8 * 3600), "the latest mark's move");
        // Marked in the other order, each move its own take's: the same, whatever the keys' order.
        let (one, two) = (state.taken.keys().next().unwrap().clone(), state.taken.keys().nth(1).unwrap().clone());
        let (taken_one, taken_two) = (state.taken[&one], state.taken[&two]);
        let (moved_one, moved_two) = (state.moved[&one], state.moved[&two]);
        state.taken.insert(one.clone(), taken_two);
        state.taken.insert(two.clone(), taken_one);
        state.moved.insert(one, moved_two);
        state.moved.insert(two, moved_one);
        let mut health = Health { medicines: vec![medicine], ..Health::default() };
        assert!(health.mend_shifts(&state, &crate::dose_backs::DoseBacks::default(), i64::MAX));
        assert!(matches!(health.medicines[0].schedule, Schedule::Hours { from, .. } if from == start + 8 * 3600 + 45 * 60 + 8 * 3600), "the latest mark's move, whatever its key");
    }

    /// A form open while another device changes the medicine: what it left as found stays the
    /// file's, what it alone changed is set, and what both changed is refused, nothing set.
    #[test]
    fn a_form_sets_only_what_it_changed_of_the_plan() {
        let daily = |dose: &str, takes: &[(&str, &str)]| {
            let mut m = Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Day { times: Vec::new(), amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
            m.set_takes(dose, &takes.iter().map(|(time, amount)| Take { time: (*time).into(), amount: (*amount).into() }).collect::<Vec<_>>()).unwrap();
            m
        };
        let saved = |file: &Medicine, was: &Medicine, wanted: &Medicine| {
            let mut slot = file.clone();
            slot.set_plan_from_form(was, wanted, 40_000, &Rhythm::default(), false).map(|()| slot)
        };
        let was = daily("2 tablets", &[("08:00", "")]);
        // Lowered elsewhere, nothing of the plan touched here; or the time alone.
        let lowered = daily("1 tablet", &[("08:00", "")]);
        assert_eq!(saved(&lowered, &was, &was).unwrap(), lowered);
        assert_eq!(saved(&lowered, &was, &daily("2 tablets", &[("09:00", "")])).unwrap(), daily("1 tablet", &[("09:00", "")]));
        assert_eq!(saved(&daily("2 tablets", &[("09:00", "")]), &was, &lowered).unwrap(), daily("1 tablet", &[("09:00", "")]));
        // The same thing changed twice: refused when not alike.
        assert_eq!(saved(&lowered, &was, &daily("3 tablets", &[("08:00", "")])), Err(ChangedMeanwhile));
        assert_eq!(saved(&lowered, &was, &lowered).unwrap(), lowered);
        // Takes of their own amounts: times and amounts are one thing.
        let split = daily("1 tablet", &[("08:00", ""), ("20:00", "2 tablets")]);
        assert_eq!(saved(&split, &was, &was).unwrap(), split);
        assert_eq!(saved(&split, &was, &daily("2 tablets", &[("09:00", "")])), Err(ChangedMeanwhile));
        assert_eq!(saved(&split, &split, &was).unwrap(), was, "the form alone changed them");
        assert_eq!(saved(&was, &was, &split).unwrap(), split);
        // Every few hours: the start stays the file's, moved by a take since, unless the form changed it.
        let hours = |hours: u32, from: i64| Medicine { schedule: Schedule::Hours { hours, from }, ..was.clone() };
        assert_eq!(saved(&hours(8, 900), &hours(8, 0), &hours(8, 0)).unwrap(), hours(8, 900));
        assert_eq!(saved(&hours(8, 900), &hours(8, 0), &hours(6, 0)).unwrap(), hours(6, 29_700), "from its last dose due");
        assert_eq!(saved(&hours(8, 900), &hours(8, 0), &hours(8, 300)).unwrap(), hours(8, 300));
        assert_eq!(saved(&hours(8, 0), &hours(8, 0), &was).unwrap(), was, "another kind of schedule");
        // A file whose times do not read: the form's are given whole.
        let mut none = was.clone();
        none.schedule = Schedule::Day { times: vec!["morning".into()], amounts: BTreeMap::new() };
        assert_eq!(saved(&none, &was, &was).unwrap(), was);
    }

    /// The interval changed: the next dose comes a new interval after the last one due, or
    /// after the take that moved it, never on a count from the old start.
    #[test]
    fn a_new_interval_counts_from_the_last_dose() {
        let secs = |text: &str| at(text).timestamp().as_second();
        let every = |hours: u32, from: i64| Schedule::Hours { hours, from };
        let now = secs("2026-10-22T09:00[UTC]");
        let taken = (secs("2026-10-22T08:40[UTC]"), secs("2026-10-22T16:40[UTC]"));
        let next = |schedule: &Schedule, hours: u32, moved: bool| schedule.next_with(hours, now, &Rhythm { took: moved.then_some(taken), ..Rhythm::default() }).unwrap();
        let old = every(8, secs("2026-10-03T08:00[UTC]"));
        assert_eq!(next(&old, 10, false), secs("2026-10-22T08:00[UTC]"), "then at 18:00");
        assert_eq!(next(&old, 6, false), secs("2026-10-22T08:00[UTC]"));
        assert_eq!(next(&old, 8, false), secs("2026-10-03T08:00[UTC]"));
        // Taken at 08:40, marked: the start moved to 16:40.
        let moved = every(8, secs("2026-10-22T16:40[UTC]"));
        assert_eq!(next(&moved, 10, true), secs("2026-10-22T18:40[UTC]"));
        assert_eq!(next(&moved, 6, true), secs("2026-10-22T14:40[UTC]"));
        assert_eq!(next(&moved, 10, false), secs("2026-10-22T16:40[UTC]"), "a first dose still to come");
        // The record follows: neither the mend nor an older copy of the file puts the old start back.
        let medicine = |schedule: &Schedule| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: schedule.clone(), prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let (before, after, new) = (secs("2026-10-22T08:00[UTC]"), secs("2026-10-22T16:40[UTC]"), secs("2026-10-22T14:40[UTC]"));
        let key = format!("demo@{before}");
        let mut state = HealthState::default();
        state.taken.insert(key.clone(), secs("2026-10-22T08:40[UTC]"));
        state.moved.insert(key.clone(), [before, after]);
        assert_eq!(state.start_moved("demo", after), Some(key.as_str()));
        assert_eq!(state.start_moved("demo", before), None);
        assert_eq!(state.start_set("demo", (after, new), (8 * 3600, 6 * 3600), false, (None, &|_| None), now), Some((key.clone(), after)));
        assert_eq!(state.moved[&key], [before, new]);
        let mut backs = crate::dose_backs::DoseBacks::default();
        backs.restore(&key, new, after, now);
        for from in [new, after] {
            let mut health = Health { medicines: vec![medicine(&every(6, from))], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(health.medicines[0].schedule, every(6, new));
        }
        // A first time typed, earlier than where the take moved it: it holds, and the mark taken back leaves it.
        let typed = secs("2026-10-22T08:00[UTC]");
        state.start_set("demo", (new, typed), (6 * 3600, 6 * 3600), true, (None, &|_| None), now);
        let mut health = Health { medicines: vec![medicine(&every(6, typed))], ..Health::default() };
        health.mend_shifts(&state, &crate::dose_backs::DoseBacks::default(), i64::MAX);
        assert_eq!(health.medicines[0].schedule, every(6, typed));
    }

    /// The interval changed, then the mark of before taken back: the dose is open again, and the
    /// next one comes a whole new interval after it, however long ago its first dose was.
    #[test]
    fn a_mark_taken_back_after_a_new_interval_counts_from_its_dose() {
        let secs = |text: &str| at(text).timestamp().as_second();
        let (first, due, taken, old) = (secs("2026-10-03T08:00[UTC]"), secs("2026-10-22T08:00[UTC]"), secs("2026-10-22T08:40[UTC]"), secs("2026-10-22T16:40[UTC]"));
        let medicine = |hours: u32, from: i64| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Hours { hours, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let key = format!("demo@{due}");
        let mut state = HealthState::default();
        state.taken.insert(key.clone(), taken);
        state.moved.insert(key.clone(), [first, old]);
        let mut backs = crate::dose_backs::DoseBacks::default();
        // Eight hours made ten at 09:00, here; or by an older Sioul, which changes no move.
        let changed = secs("2026-10-22T09:00[UTC]");
        let new = medicine(8, old).schedule.next_with(10, changed, &state.rhythm(&medicine(8, old), &backs)).unwrap();
        let mut here = state.clone();
        here.start_set("demo", (old, new), (8 * 3600, 10 * 3600), false, (None, &|_| None), changed);
        assert_eq!(here.moved[&key], [due, new]);
        let mut older = state.clone();
        older.paced(&Health { medicines: vec![medicine(10, old)], ..Health::default() }, &backs, old);
        assert_eq!(older.moved[&key], [due, old]);
        // Come from a device that had not read the change, its start of before a whole number of
        // both intervals before the dose: moved from the dose all the same, never from a count
        // that would hold doses of the new interval that were never due.
        let mut late = state.clone();
        late.moved.insert(key.clone(), [due - 480 * 3600, old]);
        let mut noted = crate::dose_backs::DoseBacks::default();
        noted.interval_changed("demo", 8 * 3600, changed);
        late.paced(&Health { medicines: vec![medicine(10, due)], ..Health::default() }, &noted, due);
        assert_eq!(late.moved[&key], [due, new]);
        // Taken back: put back at the dose, here and on every device.
        let [before, after] = here.moved[&key];
        here.taken.clear();
        here.moved.clear();
        backs.restore(&key, before, after, taken + 1_500);
        let mut health = Health { medicines: vec![medicine(10, new)], ..Health::default() };
        assert!(health.mend_shifts(&here, &backs, i64::MAX));
        let next: Vec<i64> = health.doses(&at("2026-10-22T00:00[UTC]"), &at("2026-10-23T00:00[UTC]")).iter().map(|d| d.at.timestamp().as_second()).collect();
        assert_eq!(next, [due, due + 10 * 3600]);
        assert!(health.taken_at(&key, taken).is_some(), "taken again, it moves the next one again");
    }

    /// A dose marked on a device that had not read the new interval: the next one comes the new
    /// interval after the take, the same on both, whichever file of the medicine a device holds.
    #[test]
    fn a_dose_marked_under_the_old_interval_is_followed_by_the_new_one() {
        let secs = |text: &str| at(text).timestamp().as_second();
        let (due, taken, changed) = (secs("2026-10-22T08:00[UTC]"), secs("2026-10-22T08:40[UTC]"), secs("2026-10-22T09:00[UTC]"));
        let medicine = |hours: u32, from: i64| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Hours { hours, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let from_of = |health: &Health| match health.medicines[0].schedule { Schedule::Hours { from, .. } => from, _ => 0 };
        let key = format!("demo@{due}");
        for (old, new) in [(8_i64, 12_i64), (12, 6)] {
            let end = taken + old * 3600;
            let mut state = HealthState::default();
            state.taken.insert(key.clone(), taken);
            state.moved.insert(key.clone(), [due, end]);
            let mut backs = crate::dose_backs::DoseBacks::default();
            backs.interval_changed("demo", old * 3600, changed);
            for start in [due, end, taken + new * 3600] {
                let mut health = Health { medicines: vec![medicine(new as u32, start)], ..Health::default() };
                health.mend_shifts(&state, &backs, i64::MAX);
                assert_eq!(from_of(&health), taken + new * 3600, "{old} to {new}, from {start}");
                assert!(!health.mend_shifts(&state, &backs, i64::MAX), "stands still");
                // Written in the record: an older Sioul, which knows no change of interval, follows it.
                let mut kept = state.clone();
                assert_eq!(kept.paced(&health, &backs, due), [(key.clone(), end, taken + new * 3600, due)]);
                let mut older = Health { medicines: vec![medicine(new as u32, due)], ..Health::default() };
                older.mend_shifts(&kept, &crate::dose_backs::DoseBacks::default(), i64::MAX);
                assert_eq!(from_of(&older), taken + new * 3600);
            }
            // The device that has not read the change yet keeps its own.
            let mut there = Health { medicines: vec![medicine(old as u32, end)], ..Health::default() };
            assert!(!there.mend_shifts(&state, &backs, i64::MAX));
            // A later first time typed since stays.
            let typed = taken + 20 * 3600;
            let mut health = Health { medicines: vec![medicine(new as u32, typed)], ..Health::default() };
            health.mend_shifts(&state, &backs, i64::MAX);
            assert_eq!(from_of(&health), typed);
        }
        // The next dose taken meanwhile, at its very time: the one after it never comes sooner than the interval.
        let mut state = HealthState::default();
        state.taken.insert(key.clone(), taken);
        state.moved.insert(key.clone(), [due, taken + 12 * 3600]);
        state.taken.insert(format!("demo@{}", due + 6 * 3600), due + 6 * 3600);
        let mut backs = crate::dose_backs::DoseBacks::default();
        backs.interval_changed("demo", 12 * 3600, changed);
        let mut health = Health { medicines: vec![medicine(6, due)], ..Health::default() };
        health.mend_shifts(&state, &backs, i64::MAX);
        assert_eq!(from_of(&health), due + 12 * 3600);
        // A move over before the change is as it was made.
        backs = crate::dose_backs::DoseBacks::default();
        backs.interval_changed("demo", 12 * 3600, taken + 13 * 3600);
        assert_eq!(state.move_now(&key, 6 * 3600, &backs), Some([due, taken + 12 * 3600]));
    }

    /// A shorter interval whose next dose is past. The last take marked: due now, reminded at once,
    /// and no question on a dose due while Sioul was closed. The last dose not marked: when it was
    /// taken is not known, so nothing is due at once, and the question on it stays.
    #[test]
    fn a_shorter_interval_whose_next_dose_is_past_is_due_now_after_a_take_marked() {
        let now = at("2026-10-22T18:00[UTC]");
        let stamp = now.timestamp().as_second();
        let secs = |text: &str| at(text).timestamp().as_second();
        let medicine = |hours: u32, from: i64| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Hours { hours, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let keys = |doses: Vec<Dose>| doses.into_iter().map(|d| d.key).collect::<Vec<_>>();
        let (due, taken) = (secs("2026-10-22T08:00[UTC]"), secs("2026-10-22T08:40[UTC]"));
        let mut state = HealthState::default();
        state.taken.insert(format!("demo@{due}"), taken);
        state.moved.insert(format!("demo@{due}"), [due, taken + 12 * 3600]);
        let backs = crate::dose_backs::DoseBacks::default();
        let old = medicine(12, taken + 12 * 3600);
        let next = old.schedule.next_with(6, stamp, &state.rhythm(&old, &backs)).unwrap();
        assert_eq!(next, stamp);
        let health = Health { medicines: vec![medicine(6, next)], ..Health::default() };
        let key = format!("demo@{stamp}");
        assert_eq!(keys(state.to_remind(&health, &now, 30)), [key.clone()]);
        assert!(state.unanswered(&health, &now, 12, 30).is_empty());
        assert_eq!(keys(state.due_today(&health, &now, 12, 30)), [key]);
        // Taken at its very time, which moved nothing: the same.
        let mut on_time = HealthState::default();
        on_time.taken.insert(format!("demo@{due}"), due);
        let old = medicine(12, due);
        assert_eq!(old.schedule.next_with(6, stamp, &on_time.rhythm(&old, &backs)), Some(stamp));
        // Not marked: last due at 08:00, still open, still to be marked at the time it was taken.
        let (none, old) = (HealthState::default(), medicine(12, secs("2026-10-03T08:00[UTC]")));
        let new = medicine(6, old.schedule.next_with(6, stamp, &none.rhythm(&old, &backs)).unwrap());
        assert_eq!(new.schedule, Schedule::Hours { hours: 6, from: due });
        let mut extras = crate::medicine_extras::Extras::default();
        extras.saved(Some(&old), &new, &none, &now);
        let mut health = Health { medicines: vec![new], ..Health::default() }.with_meals(extras, crate::dosemeals::MealsLaid::default);
        assert!(none.to_remind(&health, &now, 30).is_empty());
        assert_eq!(keys(none.unanswered(&health, &now, 12, 30)), [format!("demo@{due}")]);
        assert_eq!(health.take(&format!("demo@{due}"), secs("2026-10-22T14:00[UTC]"), &state, secs("2026-10-22T14:00[UTC]")), Some((due, secs("2026-10-22T20:00[UTC]"))));
    }

    /// A medicine added at 16:41, every 8 hours from 09:10: no question on 09:10. One whose
    /// schedule changes keeps its question on the dose it held; one that starts again, those on
    /// the doses due before its pause.
    #[test]
    fn a_dose_due_before_its_medicine_was_added_is_not_asked_about() {
        let medicine = |schedule: Schedule, paused: bool| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule, prescription: None, until: None, paused, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let now = at("2026-10-22T16:41[Europe/Paris]");
        let asked = |m: &Medicine, extras: &crate::medicine_extras::Extras, now: &Zoned| -> Vec<String> {
            let health = Health { medicines: vec![m.clone()], ..Health::default() }.with_meals(extras.clone(), crate::dosemeals::MealsLaid::default);
            let state = HealthState::default();
            state.unanswered(&health, now, 12, 30).into_iter().chain(state.due_today(&health, now, 12, 30)).map(|d| d.at.strftime("%H:%M").to_string()).collect()
        };
        let none = HealthState::default();
        let added = medicine(Schedule::Hours { hours: 8, from: at("2026-10-22T09:10[Europe/Paris]").timestamp().as_second() }, false);
        assert_eq!(asked(&added, &Default::default(), &now), ["09:10"], "an older Sioul added it: asked");
        let mut extras = crate::medicine_extras::Extras::default();
        extras.saved(None, &added, &none, &now);
        assert!(asked(&added, &extras, &now).is_empty());
        // Saved again with nothing changed: as it was. Its next dose is asked about as any.
        extras.saved(Some(&added), &added, &none, &at("2026-10-22T16:50[Europe/Paris]"));
        assert!(asked(&added, &extras, &now).is_empty());
        assert_eq!(asked(&added, &extras, &at("2026-10-22T18:00[Europe/Paris]")), ["17:10"]);
        // Received from another device: the file goes with it, and reads the same here.
        let sent: crate::medicine_extras::Extras = toml::from_str(&toml::to_string(&extras).unwrap()).unwrap();
        assert!(asked(&added, &sent, &now).is_empty());
        // Due less than half an hour before it was added: reminded, and asked about.
        let mut close = crate::medicine_extras::Extras::default();
        close.saved(None, &added, &none, &at("2026-10-22T09:30[Europe/Paris]"));
        assert_eq!(asked(&added, &close, &now), ["09:10"]);
        // A schedule changed: the dose it held is asked about, the one it did not is not.
        let day = |times: &[&str]| Schedule::Day { times: times.iter().map(|t| t.to_string()).collect(), amounts: BTreeMap::new() };
        let mut changed = crate::medicine_extras::Extras::default();
        changed.saved(Some(&medicine(day(&["08:00"]), false)), &medicine(day(&["08:00", "12:00"]), false), &none, &now);
        assert_eq!(asked(&medicine(day(&["08:00", "12:00"]), false), &changed, &now), ["08:00"]);
        // Paused at 10:00, started again at 16:41.
        let times = day(&["08:00", "12:00"]);
        let mut paused = crate::medicine_extras::Extras::default();
        paused.saved(Some(&medicine(times.clone(), false)), &medicine(times.clone(), true), &none, &at("2026-10-22T10:00[Europe/Paris]"));
        paused.saved(Some(&medicine(times.clone(), true)), &medicine(times.clone(), false), &none, &now);
        assert_eq!(asked(&medicine(times.clone(), false), &paused, &now), ["08:00"]);
        // One never changed: every dose left unanswered is asked about.
        assert_eq!(asked(&medicine(times, false), &Default::default(), &now), ["08:00", "12:00"]);
    }

    /// A time moved is the same dose at another time: one that was due and not answered is asked
    /// about at its new time; one marked, or still to come, is not.
    #[test]
    fn a_dose_left_open_is_asked_about_at_its_new_time() {
        let day = |times: &[&str]| Schedule::Day { times: times.iter().map(|t| t.to_string()).collect(), amounts: BTreeMap::new() };
        let medicine = |schedule: Schedule| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let now = at("2026-10-22T09:05[Europe/Paris]");
        let secs = |text: &str| at(&format!("2026-10-22T{text}[Europe/Paris]")).timestamp().as_second();
        let asked = |was: &Schedule, is: &Schedule, state: &HealthState| -> Vec<String> {
            let (was, is) = (medicine(was.clone()), medicine(is.clone()));
            let mut extras = crate::medicine_extras::Extras::default();
            extras.saved(Some(&was), &is, state, &now);
            let health = Health { medicines: vec![is], ..Health::default() }.with_meals(extras, crate::dosemeals::MealsLaid::default);
            state.unanswered(&health, &now, 12, 30).into_iter().chain(state.due_today(&health, &now, 12, 30)).filter(|d| d.at.date() == now.date()).map(|d| d.at.strftime("%H:%M").to_string()).collect()
        };
        let mut reminded = HealthState::default();
        reminded.reminded.insert(format!("demo@{}", secs("08:00")), secs("08:00"));
        assert_eq!(asked(&day(&["08:00"]), &day(&["08:30"]), &reminded), ["08:30"]);
        assert_eq!(asked(&day(&["08:00", "20:00"]), &day(&["08:30", "21:00"]), &reminded), ["08:30"]);
        // A take added in the same save: the time moved is the first of the two.
        assert_eq!(asked(&day(&["08:00"]), &day(&["08:30", "12:00"]), &reminded), ["08:30"]);
        assert_eq!(asked(&day(&["08:00", "20:00"]), &day(&["08:30"]), &reminded), ["08:30"]);
        // Marked; or the evening's, moved to a time gone by; or a take more: nothing was missed.
        let mut marked = reminded.clone();
        marked.taken.insert(format!("demo@{}", secs("08:00")), secs("08:10"));
        assert!(asked(&day(&["08:00"]), &day(&["08:30"]), &marked).is_empty());
        assert!(asked(&day(&["20:00"]), &day(&["08:30"]), &HealthState::default()).is_empty());
        assert!(asked(&day(&["20:00"]), &day(&["08:30", "20:00"]), &HealthState::default()).is_empty());
        // Every few hours, its first time typed again a little earlier.
        let every = |from: &str| Schedule::Hours { hours: 8, from: secs(from) };
        assert_eq!(asked(&every("08:00"), &every("07:30"), &reminded), ["07:30"]);
        assert!(asked(&every("08:00"), &every("07:30"), &marked).is_empty());
    }

    /// A medicine saved while the clock was ahead: once it is right, its doses are asked about.
    #[test]
    fn a_note_of_a_moment_still_to_come_silences_no_question() {
        let medicine = Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let (now, state) = (at("2026-10-22T12:00[Europe/Paris]"), HealthState::default());
        let mut extras = crate::medicine_extras::Extras::default();
        extras.saved(None, &medicine, &state, &at("2026-10-23T18:00[Europe/Paris]"));
        let health = Health { medicines: vec![medicine], ..Health::default() }.with_meals(extras, crate::dosemeals::MealsLaid::default);
        assert_eq!(state.unanswered(&health, &now, 12, 30).len(), 1);
    }

    /// Paused here at 10:00, started and paused again by an older Sioul, which notes neither,
    /// started here: the dose left unanswered between the two pauses is asked about.
    #[test]
    fn a_dose_between_two_pauses_is_asked_about() {
        let medicine = |paused: bool| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["11:00".into(), "13:00".into()], amounts: BTreeMap::new() }, prescription: None, until: None, paused, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let now = at("2026-10-22T16:00[Europe/Paris]");
        let eleven = at("2026-10-22T11:00[Europe/Paris]").timestamp().as_second();
        let mut state = HealthState::default();
        let mut extras = crate::medicine_extras::Extras::default();
        extras.saved(Some(&medicine(false)), &medicine(true), &state, &at("2026-10-22T10:00[Europe/Paris]"));
        let asked = |extras: &crate::medicine_extras::Extras, state: &HealthState| {
            let mut extras = extras.clone();
            extras.saved(Some(&medicine(true)), &medicine(false), state, &now);
            let health = Health { medicines: vec![medicine(false)], ..Health::default() }.with_meals(extras, crate::dosemeals::MealsLaid::default);
            state.unanswered(&health, &now, 12, 30).len()
        };
        assert_eq!(asked(&extras, &state), 0, "paused all along");
        state.taken.insert(format!("demo@{eleven}"), eleven + 60);
        assert_eq!(asked(&extras, &state), 1, "the one of 13:00");
    }

    /// A dose taken a little early, or reminded by a device that had not read the pause, then a
    /// pause: started again, no dose of the pause is asked about.
    #[test]
    fn a_dose_taken_early_before_a_pause_asks_nothing_of_the_pause() {
        let medicine = |paused: bool| Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Hours { hours: 4, from: at("2026-10-21T20:00[Europe/Paris]").timestamp().as_second() }, prescription: None, until: None, paused, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let now = at("2026-10-22T15:00[Europe/Paris]");
        let eight = at("2026-10-21T20:00[Europe/Paris]").timestamp().as_second();
        let mut state = HealthState::default();
        state.taken.insert(format!("demo@{eight}"), eight - 30 * 60);
        state.reminded.insert(format!("demo@{}", eight + 4 * 3600), eight + 4 * 3600);
        let mut extras = crate::medicine_extras::Extras::default();
        extras.saved(Some(&medicine(false)), &medicine(true), &state, &at("2026-10-21T19:40[Europe/Paris]"));
        extras.saved(Some(&medicine(true)), &medicine(false), &state, &now);
        let health = Health { medicines: vec![medicine(false)], ..Health::default() }.with_meals(extras, crate::dosemeals::MealsLaid::default);
        let asked: Vec<String> = state.unanswered(&health, &now, 12, 30).into_iter().map(|d| d.key).collect();
        assert!(asked.is_empty(), "{asked:?}");
    }

    /// A take its meal put in the hours gone by, never reminded, is reminded at its clock time;
    /// one its meal put later waits for its meal.
    #[test]
    fn a_dose_moved_into_the_past_is_reminded_at_its_clock_time() {
        let now = at("2026-10-03T07:35[Europe/Paris]");
        let clock = at("2026-10-03T07:30[Europe/Paris]").timestamp().as_second();
        let dose = |due: &str| Dose { key: format!("demo@{clock}"), medicine: "demo".into(), name: "Demo".into(), dose: String::new(), at: at(due), set: Some(clock), meal: None };
        let stamp = now.timestamp().as_second();
        assert_eq!(dose("2026-10-03T06:00[Europe/Paris]").remind_from(stamp, 30), clock);
        assert_eq!(dose("2026-10-03T06:00[Europe/Paris]").remind_from(clock - 60, 30), clock - 90 * 60, "its clock time not come: long past, not reminded yet");
        assert_eq!(dose("2026-10-03T07:20[Europe/Paris]").remind_from(stamp, 30), clock - 600);
        let later = dose("2026-10-03T08:30[Europe/Paris]");
        assert_eq!(later.remind_from(stamp, 30), later.at.timestamp().as_second());
    }
}

#[cfg(test)]
#[path = "dose_moves_tests.rs"]
mod dose_moves_tests;
