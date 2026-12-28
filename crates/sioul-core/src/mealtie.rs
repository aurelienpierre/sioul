// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A cooking tied « Avant » a meal (docs/tasks.md, "A cooking and its
//! meal"; tasks-model §7, chores-routines §4.10). A meal is a block of
//! Health (`needs`), never a task, and no meal raises one: a task or a
//! routine is tied to a meal when the person ties it, and the plan lays its
//! turn in the time that meal already keeps for getting ready.
//!
//! - **The tie** is the task's link to the meal's address, as its tie to an
//!   appointment is (`pairs`), its relation the same:
//!   `X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL="…/rel/appointment";X-SIOUL-ON=20261228;VALUE=URI:sioul:need/meal:2`.
//!   `X-SIOUL-ON` names the day of that meal; without it, the tie holds for
//!   each day's meal: a routine with a rhythm, « chaque jour, avant le
//!   dîner » (`day_of`). Beside it, `X-SIOUL-ANCHOR;BY=END:BEFORE`: its
//!   window closes at the meal's end (`tiewindow`). Health's files are never
//!   written by a task, and nothing is written in the meal.
//! - **The laying** (`plan`): its turn ends when eating starts; the part that
//!   fits in the meal's getting-ready time takes no room, that time being
//!   kept already; a longer cooking starts earlier and takes ordinary room
//!   for the rest (`span`). The meal never moves and never shortens because
//!   of a task: the meal's window is read as the day's chain lays it
//!   (`needs::Needs::laid`), so a meal moved takes its cooking along.
//! - **Its meal off or over** (`gone`): that day's turn is not laid nor
//!   offered; a routine whose undone turns skip (« Ça saute ») goes to its
//!   next turn at the meal's end, silently, as at a day's end
//!   (`tasks::lapsed`). Nothing says missed.
//! - **« Je mange »** ends a cooking under way through the rules' preset
//!   « Quand le repas commence, sa cuisine est faite » (`task/meal-starts`):
//!   never one not started, since Sioul never infers that the person cooked.
//! - **The meal's key** is its place among the usual meals ("meal:2"), as the
//!   day's changes name it (`needs::Days`), or a meal added for one day
//!   ("added-…"), which only a one-day tie names.
//! - **An older Sioul** reads a tie to an appointment it does not find: its
//!   link kept byte for byte, nothing laid by it, the task as any other.

use crate::lines;
use crate::needs::Kept;
use crate::tasks::{Link, Task};
use jiff::Zoned;
use jiff::civil::Date;

/// The beginning of a meal's address, as the notices name a meal (`notice`).
pub const PREFIX: &str = "sioul:need/";

/// The parameter naming the meal's day on the link.
pub const ON: &str = "X-SIOUL-ON";

/// The anchor line written with a tie: its window closes at the meal's end.
pub const BY_END: &str = "X-SIOUL-ANCHOR;BY=END:BEFORE";

/// A meal's address: `sioul:need/meal:2`.
pub fn uri(key: &str) -> String {
    format!("{PREFIX}{key}")
}

/// Whether `key` names a meal: a usual one ("meal:2") or one added for a day ("added-…").
pub fn is_meal_key(key: &str) -> bool {
    key.strip_prefix("meal:").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) || (crate::needs::is_added(key) && key.len() > "added-".len() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// The meal's key a link ties to, when it is a tie to a meal.
pub fn key_of(link: &Link) -> Option<String> {
    if link.rel != crate::pairs::APPOINTMENT {
        return None;
    }
    link.uri.strip_prefix(PREFIX).filter(|k| is_meal_key(k)).map(str::to_string)
}

/// Whether a link ties to a meal.
pub fn is_meal_link(link: &Link) -> bool {
    key_of(link).is_some()
}

/// The link line of a tie to `key`, on `on` or each day.
pub fn link_line(key: &str, on: Option<Date>) -> String {
    let day = on.map(|d| format!(";{ON}={}", d.strftime("%Y%m%d"))).unwrap_or_default();
    crate::tasks::link_line_with(&Link { uri: uri(key), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }, &day)
}

/// Whether a line of a task is its tie to a meal.
fn tie_line(line: &str) -> bool {
    lines::name(line) == "LINK" && key_of(&crate::tasks::link_of(line)).is_some()
}

/// Why a tie to a meal is refused, as a word of the translations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub &'static str);

impl Refused {
    pub fn said(&self, tr: &crate::i18n::Translator) -> String {
        tr.text(self.0, None)
    }
}

/// The task tied to the meal `key`, on `on` (None: each day's meal, for a
/// routine with a rhythm): its link and its anchor written, a tie to another
/// meal replaced. Refused for a task tied to an appointment (one thing
/// before it), a key that names no meal, each day's meal for a task that
/// does not come back, and a list only read. The same tie again changes nothing.
pub fn tied(text: &str, key: &str, on: Option<Date>, zone: &jiff::tz::TimeZone, now: &Zoned) -> Result<String, Refused> {
    let task = crate::tasks::task_of_text(text, zone).ok_or(Refused("meal-tie-no-task"))?;
    if !is_meal_key(key) || (crate::needs::is_added(key) && on.is_none()) {
        return Err(Refused("meal-tie-no-meal"));
    }
    if crate::pairs::appointment_of(&task).is_some() {
        return Err(Refused("meal-tie-has-appointment"));
    }
    if on.is_none() && !task.comes_back() {
        return Err(Refused("meal-tie-each-day-routine"));
    }
    if task.meal == key && task.meal_on == on {
        return Ok(text.to_string());
    }
    let anchor = |l: &str| lines::name(l) == crate::anchors::ANCHOR;
    crate::tasks::replace_lines(text, |l| tie_line(l) || anchor(l), vec![link_line(key, on), BY_END.to_string()], now).map_err(|_| Refused("meal-tie-no-task"))
}

/// The task untied from its meal: its link and its anchor out. Nothing to
/// take out, nothing written.
pub fn untied(text: &str, zone: &jiff::tz::TimeZone, now: &Zoned) -> Result<String, Refused> {
    let task = crate::tasks::task_of_text(text, zone).ok_or(Refused("meal-tie-no-task"))?;
    if task.meal.is_empty() {
        return Ok(text.to_string());
    }
    // The anchor is the meal's alone: a task tied to a meal is tied to no appointment (`tied`).
    let anchor = |l: &str| lines::name(l) == crate::anchors::ANCHOR && crate::pairs::appointment_of(&task).is_none();
    crate::tasks::replace_lines(text, |l| tie_line(l) || anchor(l), Vec::new(), now).map_err(|_| Refused("meal-tie-no-task"))
}

/// The day whose meal a task's turn is before: the day its tie names; for
/// each day's meal, its turn's day (its rhythm, or the day it was called),
/// never before `today` (a turn that waits is laid at today's meal); a
/// routine at rest, or a task done, none.
pub fn day_of(task: &Task, today: Date) -> Option<Date> {
    if task.meal.is_empty() || !task.status.is_open() || (task.template() && !task.called()) {
        return None;
    }
    match task.meal_on {
        Some(day) => Some(day),
        None => Some(crate::tasks::turn_day(task).map_or(today, |d| d.max(today))),
    }
}

/// The meal `key` among the blocks a day keeps (`needs::Needs::laid`): none
/// when that day has it not (off, taken out by the chain, not on that weekday).
pub fn meal_in<'a>(kept: &'a [Kept], key: &str) -> Option<&'a Kept> {
    kept.iter().find(|k| k.kind == "meal" && k.key == key)
}

/// Where a cooking of `minutes` is laid before its meal: ending when eating
/// starts (`Kept::at`), starting that many minutes before (never under
/// five); and the minutes of it out of the meal's getting-ready time, which
/// take ordinary room. Nothing of it in the eating part.
pub fn span(meal: &Kept, minutes: u32) -> (i64, i64, u32) {
    let length = i64::from(minutes.max(5)) * 60;
    let ready = (meal.at - meal.start).max(0);
    let outside = u32::try_from((length - ready).max(0) / 60).unwrap_or(0);
    (meal.at - length, meal.at, outside)
}

/// Whether the meal a cooking is before is gone for its turn: off that day,
/// taken out, or over (`now` past its end). `kept`: the blocks of that day as laid.
pub fn gone(kept: &[Kept], key: &str, now: i64) -> bool {
    meal_in(kept, key).is_none_or(|m| now >= m.end)
}

#[cfg(test)]
#[path = "mealtie_tests.rs"]
mod tests;
