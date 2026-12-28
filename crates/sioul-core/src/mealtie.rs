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
//!   `X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL="…/rel/appointment";X-SIOUL-ON=20261228;VALUE=URI:sioul:need/meal@2`.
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
//! - **The meal's key** is its own name (`meal@<id>`, `needs::Block::id`),
//!   never its place, so that taking out or adding another meal never moves
//!   a cooking (R99-1); a meal added for one day keeps its key (`added-…`),
//!   which only a one-day tie names. Ties written by place (`meal:2`) are
//!   re-keyed once (`rekeyed`).
//! - **Only the person's own cookings follow the person's meals** (`followed`, R99-11): a task
//!   of another person's, or of nobody in a list someone else shares, is
//!   never laid, skipped or ended by these meals.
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

/// A meal's address: `sioul:need/meal@2`.
pub fn uri(key: &str) -> String {
    format!("{PREFIX}{key}")
}

/// The key of a tie to the usual meal whose own name is `id` (`Block::id`): `meal@<id>`.
pub fn key_of_id(id: &str) -> String {
    format!("meal@{id}")
}

/// Whether `key` names a meal: a usual one by its own name (`meal@<id>`), one
/// added for a day (`added-…`), or a usual one by its place (`meal:2`), as
/// ties were written before meals had a name of their own (re-keyed once,
/// `rekeyed`).
pub fn is_meal_key(key: &str) -> bool {
    let word = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    key.strip_prefix("meal@").is_some_and(word) || key.strip_prefix("meal:").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) || (crate::needs::is_added(key) && key.len() > "added-".len() && word(key))
}

/// The place's key of the meal a tie names (`meal:1`, `added-…`), as the
/// day's blocks name it (`needs::Kept::key`): a usual meal found by its own
/// name among `needs`' meals, wherever it is now; none when no usual meal
/// has it any more (taken out of the settings). A tie by place is read by
/// its place until it is re-keyed.
pub fn place_of(needs: &crate::needs::Needs, key: &str) -> Option<String> {
    match key.strip_prefix("meal@") {
        Some(id) => needs.meal_key_of(id),
        None => Some(key.to_string()),
    }
}

/// The key a meal named by its place (`meal:1`, as the day's blocks and the
/// Health page name it) is tied by: its own name (`meal@<id>`); one added
/// for a day keeps its key. None for a place no meal has.
pub fn key_of_place(needs: &crate::needs::Needs, place: &str) -> Option<String> {
    match place.strip_prefix("meal:").and_then(|n| n.parse::<usize>().ok()) {
        Some(n) => needs.meal_ids().get(n).map(|id| key_of_id(id)),
        None => (crate::needs::is_added(place) && is_meal_key(place)).then(|| place.to_string()),
    }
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

/// The two lines of a tie to `key`, on `on` or each day: the link and the
/// anchor. What a task made tied writes in its one write (`work::cook_for`).
pub fn tie_lines(key: &str, on: Option<Date>) -> Vec<String> {
    vec![link_line(key, on), BY_END.to_string()]
}

/// Whether a line of a task is its tie to a meal.
pub fn tie_line(line: &str) -> bool {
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

/// Whether the task's own anchor line (`X-SIOUL-ANCHOR`) is one a tie to a
/// meal may replace: none, or exactly the meal's own (`BY_END`) on a task
/// tied to a meal already. A step set « Après le rendez-vous », one given a
/// window (`FROM=`, `BY=`), and a `BY=END` the task holds without a meal
/// (an appointment's window) are the person's, never replaced (review 99b
/// R99b-2).
pub fn anchor_free(text: &str, task: &Task) -> bool {
    let anchors: Vec<String> = crate::anchors::own_lines(text).into_iter().filter(|l| lines::name(l) == crate::anchors::ANCHOR).collect();
    anchors.is_empty() || (!task.meal.is_empty() && anchors.iter().all(|l| is_meal_anchor(l)))
}

/// Whether the card may offer « Avant » a meal on `task` (R99b-2): not tied
/// to an appointment, its own anchor one a tie may replace (`anchor_free`,
/// as the task reads it), and not placed by an appointment up its chain
/// (`placed_by_appointment`). `tasks` holds its bigger tasks.
pub fn may_tie(task: &Task, tasks: &[Task]) -> bool {
    let anchor_free = !task.after && task.tie_from.is_empty() && (task.tie_by.is_empty() || (task.tie_by == "END" && !task.meal.is_empty()));
    crate::pairs::appointment_of(task).is_none() && anchor_free && !placed_by_appointment(task, tasks)
}

/// Whether `line` is the anchor a tie to a meal writes (`BY_END`), exactly.
fn is_meal_anchor(line: &str) -> bool {
    line.trim().eq_ignore_ascii_case(BY_END)
}

/// Whether the nearest tie up `task`'s chain (itself, then its bigger task,
/// and so on, as the plan reads it: R99-7) is an appointment: a step of a
/// task tied to an appointment is placed by it, and is never tied to a meal
/// too (review 99b R99b-2). A tie to a meal found first, its own included,
/// is the nearest: false. `tasks` holds its bigger tasks; a chain that
/// loops stops.
pub fn placed_by_appointment(task: &Task, tasks: &[Task]) -> bool {
    let mut at = task;
    let mut seen = std::collections::BTreeSet::new();
    loop {
        if !at.meal.is_empty() {
            return false;
        }
        if crate::pairs::appointment_of(at).is_some() {
            return true;
        }
        let Some(parent) = at.parent() else { return false };
        if !seen.insert(parent.to_string()) {
            return false;
        }
        match tasks.iter().find(|t| t.uid == parent) {
            Some(bigger) => at = bigger,
            None => return false,
        }
    }
}

/// The task tied to the meal `key`, on `on` (None: each day's meal, for a
/// routine with a rhythm): its link and its anchor written, a tie to another
/// meal replaced. Refused for a task tied to an appointment (one thing
/// before it), one whose own anchor line is not the meal's (`anchor_free`:
/// a step « après », a window), a key that names no meal, each day's meal
/// for a task that does not come back, and a list only read. A step of a
/// task tied to an appointment is refused by the callers, who know its
/// chain (`placed_by_appointment`). The same tie again changes nothing.
pub fn tied(text: &str, key: &str, on: Option<Date>, zone: &jiff::tz::TimeZone, now: &Zoned) -> Result<String, Refused> {
    let task = crate::tasks::task_of_text(text, zone).ok_or(Refused("meal-tie-no-task"))?;
    if !is_meal_key(key) || (crate::needs::is_added(key) && on.is_none()) {
        return Err(Refused("meal-tie-no-meal"));
    }
    if crate::pairs::appointment_of(&task).is_some() || !anchor_free(text, &task) {
        return Err(Refused("meal-tie-has-appointment"));
    }
    if on.is_none() && !task.comes_back() {
        return Err(Refused("meal-tie-each-day-routine"));
    }
    if task.meal == key && task.meal_on == on {
        return Ok(text.to_string());
    }
    // Only the meal's own anchor goes (`anchor_free` refused any other).
    crate::tasks::replace_lines(text, |l| tie_line(l) || is_meal_anchor(l), tie_lines(key, on), now).map_err(|_| Refused("meal-tie-no-task"))
}

/// The task untied from its meal: its link and the meal's own anchor line
/// (`BY_END`) out, any other anchor line kept as it is (R99b-2). Nothing to
/// take out, nothing written.
pub fn untied(text: &str, zone: &jiff::tz::TimeZone, now: &Zoned) -> Result<String, Refused> {
    let task = crate::tasks::task_of_text(text, zone).ok_or(Refused("meal-tie-no-task"))?;
    if task.meal.is_empty() {
        return Ok(text.to_string());
    }
    // The meal's anchor alone: a task tied to an appointment keeps its window, `BY=END` included.
    let own_appointment = crate::pairs::appointment_of(&task).is_some();
    crate::tasks::replace_lines(text, |l| tie_line(l) || (!own_appointment && is_meal_anchor(l)), Vec::new(), now).map_err(|_| Refused("meal-tie-no-task"))
}

/// A tie written by place (`meal:2`, before meals had a name of their own)
/// re-keyed once to its meal's own name (`meal@<id>`, R99-1), as `needs`
/// names its meals now; its day kept. Stamped one second after the task's
/// own last change, so that two devices write the same bytes. None when
/// there is nothing to re-key, or the place names no meal (the tie stays,
/// inert: `Cook::Plain`).
pub fn rekeyed(text: &str, needs: &crate::needs::Needs, zone: &jiff::tz::TimeZone) -> Option<String> {
    let task = crate::tasks::task_of_text(text, zone)?;
    if !task.meal.starts_with("meal:") {
        return None;
    }
    let key = key_of_place(needs, &task.meal)?;
    let stamp = jiff::Timestamp::from_second(task.modified.max(0) + 1).ok()?.to_zoned(zone.clone());
    crate::tasks::replace_lines(text, tie_line, vec![link_line(&key, task.meal_on)], &stamp).ok()
}

/// Whether a task's tie is the person's to follow (R99-11, decided 28
/// December 2026): a task of the person's, not one assigned to others
/// alone, nor to nobody in a list someone else shares (`Task::not_yours`),
/// nor a child's task someone else takes (`Task::elsewhere`). Only the
/// person's own cookings follow the person's meals: no other person's meals
/// lay, skip or end them.
pub fn followed(task: &Task) -> bool {
    !task.meal.is_empty() && !task.not_yours && !task.elsewhere
}

/// The day whose meal a task's turn is before: the day its tie names; for
/// each day's meal, its turn's day (its rhythm, or the day it was called),
/// never before `today` (a turn that waits is laid at today's meal); a
/// routine at rest, a task done, or a tie not the person's to follow, none.
pub fn day_of(task: &Task, today: Date) -> Option<Date> {
    if !followed(task) || !task.status.is_open() || (task.template() && !task.called()) {
        return None;
    }
    match task.meal_on {
        Some(day) => Some(day),
        None => Some(crate::tasks::turn_day(task).map_or(today, |d| d.max(today))),
    }
}

/// The meal `place` (`meal:1`, `place_of`) among the blocks a day keeps
/// (`needs::Needs::laid`): none when that day has it not (off, taken out by
/// the chain, not on that weekday).
pub fn meal_in<'a>(kept: &'a [Kept], place: &str) -> Option<&'a Kept> {
    kept.iter().find(|k| k.kind == "meal" && k.key == place)
}

/// What a cooking's tie does to it on its day (`cook`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cook {
    /// Laid before this meal, that day.
    Before(Date, Kept),
    /// Each day's meal not there today (off, not that weekday, taken out by
    /// the chain, over): neither laid nor offered; its routine's turn waits
    /// for the meal, or goes at the day's end, or at the meal's end when the
    /// meal was had (`over`).
    Gone,
    /// No tie it follows, or one that holds no more: a one-day tie whose
    /// meal passed, was off or eaten early, or a meal taken out of the
    /// settings (R99-2): an ordinary task, laid as any task.
    Plain,
}

/// What `task`'s tie does on its day, the blocks of a day read by `kept_on`
/// (as the day's chain lays them), `now` the plan's moment: a meal still to
/// end that day, laid before it; one-day ties whose meal is not there or is
/// over, plain; each day's, gone until it is.
pub fn cook(task: &Task, needs: &crate::needs::Needs, today: Date, now: i64, kept_on: &mut dyn FnMut(Date) -> Vec<Kept>) -> Cook {
    let Some(day) = day_of(task, today) else { return Cook::Plain };
    let Some(place) = place_of(needs, &task.meal) else { return Cook::Plain };
    let one_day = task.meal_on.is_some();
    if day < today {
        return Cook::Plain;
    }
    match meal_in(&kept_on(day), &place).filter(|m| day > today || now < m.end).cloned() {
        Some(meal) => Cook::Before(day, meal),
        None if one_day => Cook::Plain,
        None => Cook::Gone,
    }
}

/// Where a cooking of `minutes` is laid before its meal, ending at `end`
/// (when eating starts, or where the cooking laid after it begins), never
/// before `wall` (the end of what comes before it that day: another meal,
/// a nap, the night, an event): (start, end, the minutes of it not laid
/// inside the meal's getting-ready time, which take ordinary room). Nothing
/// of it in the eating part, nothing over another meal or the night.
pub fn span(meal: &Kept, end: i64, wall: i64, minutes: u32) -> (i64, i64, u32) {
    let length = i64::from(minutes.max(5)) * 60;
    let start = (end - length).max(wall.min(end));
    let inside = (end.min(meal.at) - start.max(meal.start)).max(0);
    let outside = u32::try_from((length - inside).max(0) / 60).unwrap_or(0);
    (start, end, outside)
}

/// The end of what comes before `end` that day and does not hold the meal
/// `place` itself: the latest end, at or before `end`, of the day's other
/// kept blocks (`kept`: meals, naps, the night) and of `held` (events,
/// pinned blocks). What a cooking is never laid over.
pub fn wall_before(kept: &[Kept], held: &[(i64, i64)], place: &str, end: i64) -> i64 {
    kept.iter().filter(|k| k.key != place).map(|k| (k.start, k.end)).chain(held.iter().copied()).filter(|&(_, b)| b <= end).map(|(_, b)| b).max().unwrap_or(i64::MIN)
}

/// Whether a routine's turn tied to today's meal goes with it now (R99-3):
/// the meal there today and over (`now` at or past its end). A meal off or
/// taken out for now leaves the turn as it is: put back, its cooking is
/// laid again; the day's end takes the turn otherwise.
pub fn over(kept: &[Kept], place: &str, now: i64) -> bool {
    meal_in(kept, place).is_some_and(|m| now >= m.end)
}

#[cfg(test)]
#[path = "mealtie_tests.rs"]
mod tests;
