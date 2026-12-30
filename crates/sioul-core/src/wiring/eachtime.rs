// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Avant chaque fois » (phase 17; docs/rules.md, "Phase 17"; TODO 15at.6
//! and the bins' design): when a time of an appointment comes, a week ahead
//! (`event/time-comes`), the rule calls the template it names for that time,
//! as a task of its own (`task/call-template`):
//!
//! - **One task per time**, several appointments of one day included: each
//!   its own task, tied to its own time and done before it (the owner's
//!   choice of 28 December 2026: « c'est le sens de « chaque fois » »).
//!   With `by-day`, the appointment's name is a box of its task (recycling
//!   and trash the same Tuesday: two « Sortir les bacs », one for each). A
//!   day a turn of the template was made for whole by an earlier version
//!   (one per day, tied to its first time) is left as it is.
//! - **Its UID** is made from the template and the time, so that two
//!   devices, and two rules calling the same template, make one task.
//! - **What it brings** is the template's (its list, title, notes and
//!   checklist opened, lengths, costs, place, projects…), never its rhythm:
//!   the turn is a plain task, marked `X-SIOUL-TEMPLATE:<the template's UID>`.
//! - **Tied** to that time (`pairs::turn_tied`): its link names the time
//!   (`X-SIOUL-OCCURRENCE`), before it or `after` it, with its window
//!   (`tiewindow`: `from-days`/`from-time`, `by-days`/`by-time`), its start and
//!   date asked written from it, followed when the time moves.
//! - **Undo** takes out a task it made while it is as made; a box it added to
//!   a day's task stays.

use crate::agentwrites::FileChange;
use crate::links::{self, Edge};
use crate::tasks::{Rhythm, Status, TaskEdit};
use crate::tiewindow::{Edge as WindowEdge, Window};
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Undoing};
use crate::wiring::engine::{self, Engine, digest};
use crate::wiring::kept::{every_task, param, task_here};
use crate::wiring::objects::{self, COMING, Item};
use crate::wiring::declare;
use crate::wiring::store::{Model, Param};
use jiff::civil::Date;
use jiff::tz::TimeZone;

#[allow(unused_imports)]
use crate::files::Probe as _;

/// A switch of the rule's action: on when said so.
fn flag(c: &Call, key: &str) -> bool {
    matches!(c.rule.then.with.get(key), Some(Param::Flag(true))) || matches!(c.rule.then.with.get(key), Some(Param::Text(t)) if t.trim() == "true")
}

/// A number of the rule's action, none unsaid.
fn number(c: &Call, key: &str) -> Option<i64> {
    match c.rule.then.with.get(key)? {
        Param::Number(n) => Some(*n),
        Param::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

/// A time of day of the rule's action ("19:00"), in minutes; none unsaid.
fn minute(c: &Call, key: &str) -> Option<u16> {
    let words = param(c, key)?;
    let (h, m) = words.split_once(':')?;
    let (h, m): (u16, u16) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// The window the rule's parameters say, for a side: days counted away from
/// the appointment (before it: days before its day; after it: days after),
/// at a time of that day. Unsaid: from now, by its start, before it; from its
/// end, by nothing, after it.
pub fn window_of(after: bool, from_days: Option<i64>, from_time: Option<u16>, by_days: Option<i64>, by_time: Option<u16>) -> Window {
    let sign = if after { 1 } else { -1 };
    let day = |days: Option<i64>, time: Option<u16>| -> Option<WindowEdge> {
        let time = time.or(days.map(|_| 0))?;
        let days = i32::try_from(days.unwrap_or(0).clamp(0, 366)).unwrap_or(0);
        Some(WindowEdge::Day { days: sign * days, minute: time })
    };
    let from = day(from_days, from_time).or(after.then_some(WindowEdge::End));
    let by = day(by_days, by_time).or((!after).then_some(WindowEdge::Start));
    Window { from, by }
}

/// One time of an appointment, as the act ties a turn to it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Time {
    uid: String,
    /// Its RECURRENCE-ID's form; "" for an appointment of one time.
    rid: String,
    start: i64,
    end: i64,
    title: String,
}

/// The times of an appointment within `from`..`to`: a repeating one's from
/// its file (each by its name), one of one time by its start; never one cancelled.
fn times_within(item: &Item, from: i64, to: i64, zone: &TimeZone) -> Vec<Time> {
    let uid = links::id_of(&item.address);
    if item.cancelled {
        return Vec::new();
    }
    if !item.recurring {
        return if item.start >= from && item.start < to { vec![Time { uid, rid: String::new(), start: item.start, end: item.end.max(item.start), title: item.title.clone() }] } else { Vec::new() };
    }
    let Ok(text) = crate::files::read_to_string(&item.source) else { return Vec::new() };
    crate::agenda::turns(&text, from, to, zone)
        .into_iter()
        .filter(|t| !t.cancelled)
        .map(|t| Time { uid: uid.clone(), rid: t.rid, start: t.start, end: t.end.max(t.start), title: if t.title.trim().is_empty() { item.title.clone() } else { t.title } })
        .collect()
}

/// The key of a turn made for a whole day by an earlier version (`by-day`
/// until 28 December 2026: one turn a day, tied to its first time).
fn day_key(day: Date) -> String {
    format!("day\n{day}")
}

/// The key of the turn for one time of an appointment.
fn time_key(time: &Time) -> String {
    format!("time\n{}\n{}", time.uid, time.rid)
}

/// The UID of the turn of `template` for `key` (a time, or a day): the same
/// on every device, whichever rule calls it.
pub fn turn_uid(template: &str, key: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("template-turn\n{template}\n{key}"))
}

/// The notes with a box for each name it does not have yet, in their order.
fn with_boxes(notes: &str, names: &[String]) -> String {
    let have: Vec<String> = crate::checklist::items(notes).iter().map(|i| crate::words::folded(&i.text)).collect();
    let mut out = notes.to_string();
    for name in names {
        if !have.contains(&crate::words::folded(name)) {
            out = crate::checklist::appended(&out, name, crate::checklist::Mark::Open, &[]);
        }
    }
    out
}

/// The template a rule names: by its UID, else by its title (case and accents aside).
fn template_named<'t>(all: &'t [crate::tasks::Task], words: &str) -> Option<&'t crate::tasks::Task> {
    let wanted = crate::words::folded(words.trim());
    all.iter().filter(|t| t.template()).find(|t| t.uid == words.trim()).or_else(|| all.iter().filter(|t| t.template()).find(|t| crate::words::folded(&t.title) == wanted))
}

/// The turn another template makes for the same time (`key`), which this
/// turn waits for (`waits-for`: « Rentrer les bacs » after that collection's
/// « Sortir les bacs »): its UID, the same on every device; None when that
/// template is not here.
fn waited_turn(all: &[crate::tasks::Task], words: &str, key: &str) -> Option<String> {
    template_named(all, words).map(|t| turn_uid(&t.uid, key))
}

/// Sioul's own template « Write before the appointment » (`declare::WRITE_BEFORE`): a task to
/// write, to whom the appointment is with, in its projects, named after it.
fn own_template(item: &Item, tr: &crate::i18n::Translator) -> crate::tasks::Task {
    let title = format!("{} {}", tr.text("rules-template-write-before-prefix", None).trim(), crate::masking::text(item.title.trim()));
    crate::tasks::Task { uid: links::id_of(declare::WRITE_BEFORE), title, kind: "write".into(), projects: item.projects.clone(), ..crate::tasks::Task::default() }
}

/// The cards an appointment is with, as a task names whom it involves.
fn whom(item: &Item) -> Vec<String> {
    if item.contacts.is_empty() {
        return Vec::new();
    }
    let cards = crate::contacts::all();
    let named = |uid: &String| cards.iter().find(|c| c.uid == *uid).map(|c| crate::tasks::ContactRef { name: c.name.clone(), uri: links::contact_uri(uid) });
    item.contacts.iter().filter_map(named).map(|c| crate::tasks::contact_line(&c)).collect()
}

/// « Avant chaque fois »: the template called for the time that comes (see the module).
pub fn run_call_template(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "event").ok_or("rules-problem-param")?.clone();
    let rid = objects::time_of(&c.base.object).ok_or("rules-problem-param")?.to_string();
    let words = param(c, "template").ok_or("rules-problem-param")?;
    let zone = e.zone.clone();
    let all = every_task(e);
    let own = words == declare::WRITE_BEFORE;
    let template = if own { own_template(&item, c.tr) } else { template_named(&all, &words).ok_or("rules-refused-no-task")?.clone() };
    let list = if own { (e.lists)(&Model::default()).ok_or("rules-refused-no-list")? } else { task_here(e, &template.uid).ok_or("rules-refused-no-task")?.0 };
    if list.read_only {
        return Err("rules-refused-read-only");
    }
    // This time: found again in its series (a moved time where it is now).
    let start = c.at.ok_or("rules-problem-param")?;
    let this = times_within(&item, start - 1, start + 1, &zone).into_iter().find(|t| t.rid == rid || (item.recurring && t.start == start) || !item.recurring).ok_or("rules-refused-no-task")?;
    let after = flag(c, "after");
    let window = window_of(after, number(c, "from-days"), minute(c, "from-time"), number(c, "by-days"), minute(c, "by-time"));
    let by_day = flag(c, "by-day");
    let day = jiff::Timestamp::from_second(this.start).map_err(|_| "rules-problem-param")?.to_zoned(zone.clone()).date();
    // A day an earlier version made one turn for, tied to its first time and naming them all: left
    // as it is, so that no time of it gets a second task.
    if by_day {
        let whole = turn_uid(&template.uid, &day_key(day));
        if task_here(e, &whole).is_some() {
            let base = Act { result: links::task_uri(&whole), list: format!("{}/{}", list.account, list.id), ..c.base.clone() };
            return Ok(vec![Doing { act: Act { act: "called".into(), wrote: false, ..base }, ..Doing::default() }]);
        }
    }
    // One task per time, tied to it (the owner's choice of 28 December 2026); with `by-day`, its
    // appointment's name a box.
    let names = if by_day { vec![this.title.clone()] } else { Vec::new() };
    let key = time_key(&this);
    let tied = this;
    let uid = turn_uid(&template.uid, &key);
    // The waited template's turn of this time; of this day, when an earlier version made it whole.
    let waits = param(c, "waits-for")
        .and_then(|words| {
            let turn = waited_turn(&all, &words, &key)?;
            let whole = waited_turn(&all, &words, &day_key(day)).filter(|w| by_day && task_here(e, &turn).is_none() && task_here(e, w).is_some());
            Some(whole.unwrap_or(turn))
        })
        .filter(|w| *w != uid);
    let result = links::task_uri(&uid);
    let list_id = format!("{}/{}", list.account, list.id);
    let base = Act { result: result.clone(), list: list_id.clone(), ..c.base.clone() };
    // Stamped from the time, the same on every device: a week before it.
    let stamp = e.stamp(Some(tied.start - COMING));
    // There already (another device, another rule): its appointment's name becomes a box if missing.
    if let Some((found_list, path)) = task_here(e, &uid) {
        let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
        let task = crate::tasks::task_of_text(&text, &zone).ok_or("rules-refused-no-task")?;
        let notes = with_boxes(&task.notes, &names);
        if notes == task.notes || found_list.read_only || !task.status.is_open() {
            return Ok(vec![Doing { act: Act { act: "boxed".into(), wrote: false, ..base }, ..Doing::default() }]);
        }
        let after_text = crate::tasks::apply(&text, &TaskEdit { notes, ..TaskEdit::of(&task) }, &zone, &stamp).map_err(|_| "rules-refused-write")?;
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &after_text).map_err(|_| "rules-refused-write")?;
        }
        let act = Act { act: "boxed".into(), wrote: true, digest: digest(after_text.as_bytes()), was: digest(text.as_bytes()), ..base };
        return Ok(vec![Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after_text) }], named: vec![(result, task.title)], ..Doing::default() }]);
    }
    if (e.known)(&uid) {
        return Ok(vec![Doing { act: Act { act: "called".into(), wrote: false, ..base }, ..Doing::default() }]);
    }
    // Made from the template: what it brings, never its rhythm; its boxes open, the day's names added.
    let mut edit = TaskEdit::of(&template);
    edit.rhythm = Rhythm::default();
    edit.repeat = String::new();
    edit.every = 0;
    edit.start = String::new();
    edit.due = String::new();
    edit.at = String::new();
    edit.status = Status::NeedsAction;
    edit.notes = with_boxes(&crate::checklist::reopened(&template.notes), &names);
    // Sioul's own names whom to write to, and no template: none is kept.
    let mut marks = if own { whom(&item) } else { vec![format!("{}:{}", crate::tasks::TEMPLATE, template.uid)] };
    marks.push(format!("{}:{}", engine::RULE, crate::lines::escape(&c.rule.id)));
    let made = crate::tasks::new_task(&edit, &uid, &zone, &stamp)
        .and_then(|t| crate::tasks::add_lines(&t, &marks, &stamp))
        .and_then(|t| crate::pairs::turn_tied(&t, &tied.uid, &tied.rid, tied.start, tied.end, window, after, &stamp))
        .and_then(|t| match &waits {
            Some(first) => crate::tasks::add_lines(&t, &[crate::tasks::relation_line("DEPENDS-ON", first, 0)], &stamp),
            None => Ok(t),
        })
        .map_err(|_| "rules-refused-write")?;
    let path = list.dir.join(format!("{uid}.ics"));
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&path, &made).map_err(|_| "rules-refused-write")?;
    }
    let act = Act { act: "called".into(), wrote: true, digest: digest(made.as_bytes()), ..base };
    let object = links::event_uri(&tied.uid);
    Ok(vec![Doing { act, files: vec![FileChange { path, before: None, after: Some(made) }], ties: vec![Edge { from: result.clone(), to: object, how: engine::MADE.into() }], named: vec![(result, edit.title)], ..Doing::default() }])
}

/// A handover, read from a rotation's turns: the turn that comes, the one
/// before it, and who holds each.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Handover {
    /// The end of the turn before: the things are ready.
    release: i64,
    /// Who releases, who takes, among the rotation's holders.
    from: crate::rotation::Holder,
    to: crate::rotation::Holder,
}

/// The handover the turn `uid` opens, when the last turn that ends by its
/// start is another holder's; none when the same holder goes on, when nobody's
/// turn came before, or when a turn names no holder of the rotation.
fn handover_of(rotation: &crate::rotation::Rotation, turns: &[crate::rotation::ReadTurn], uid: &str) -> Option<Handover> {
    let next = turns.iter().find(|t| t.uid == uid)?;
    let before = turns.iter().filter(|t| t.uid != uid && t.end <= next.start).max_by_key(|t| (t.end, t.start))?;
    // By their holder's line, else by the name their title ends with (a program dropped the line).
    let holder = |t: &crate::rotation::ReadTurn| {
        rotation.holders.iter().find(|h| if t.holder.trim().is_empty() { crate::words::folded(&t.summary).ends_with(&format!(" {}", crate::words::folded(h.name.trim()))) } else { h.address.trim().eq_ignore_ascii_case(t.holder.trim()) }).cloned()
    };
    let (from, to) = (holder(before)?, holder(next)?);
    (from != to).then_some(Handover { release: before.end, from, to })
}

/// The window of a handover's task: from the release, at its own hour that
/// many days before, by the turn's start; the start alone when one turn
/// follows the other at once.
fn handover_window(release: i64, take: i64, zone: &TimeZone) -> Window {
    let local = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()));
    let from = local(release).zip(local(take)).filter(|_| release < take).and_then(|(r, t)| {
        let days = r.date().until(t.date()).ok()?.get_days();
        let minute = u16::try_from(i32::from(r.hour()) * 60 + i32::from(r.minute())).ok()?;
        (0..=366).contains(&days).then_some(WindowEdge::Day { days: -days, minute })
    });
    Window { from, by: Some(WindowEdge::Start) }
}

/// The bag of a handover (`task/hand-over`; docs/client.md, "Rotations"): for
/// a turn that comes after another holder's, the template « Le sac habituel »
/// called as a task of its own, tied to that turn and done before it, between
/// the two turns (the things travel while the child is at school: the owner's
/// word of 28 December 2026). It is marked as what someone depends on
/// (`tasks::DEPENDANT_CONCEPT`), so that what is not ticked presses, and given
/// to the holder who releases: another's stays out of your plan. The same
/// holder going on, nothing is made nor recorded: looked at again, since a
/// turn may still change hands within the week.
pub fn run_hand_over(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "event").ok_or("rules-problem-param")?.clone();
    let words = param(c, "template").ok_or("rules-problem-param")?;
    let id = param(c, "rotation").ok_or("rules-problem-param")?;
    let rotation = e.config.rotations.iter().find(|r| r.id == id.trim()).ok_or("rules-refused-no-rotation")?;
    let zone = e.zone.clone();
    let folder = std::path::Path::new(&item.source).parent().ok_or("rules-problem-param")?;
    let calendar = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().find(|l| l.dir == folder).ok_or("rules-problem-param")?;
    let turns: Vec<crate::rotation::ReadTurn> = crate::rotation::turns_in(rotation, &calendar, &zone).into_iter().map(|(_, t)| t).filter(|t| crate::rotation::arrangement_s(rotation, t)).collect();
    let uid = links::id_of(&item.address);
    let Some(handover) = handover_of(rotation, &turns, &uid) else { return Ok(Vec::new()) };
    let take = turns.iter().find(|t| t.uid == uid).map(|t| (t.start, t.end)).ok_or("rules-problem-param")?;
    let all = every_task(e);
    let template = template_named(&all, &words).ok_or("rules-refused-no-task")?.clone();
    let (list, _) = task_here(e, &template.uid).ok_or("rules-refused-no-task")?;
    if list.read_only {
        return Err("rules-refused-read-only");
    }
    let made_uid = turn_uid(&template.uid, &time_key(&Time { uid: uid.clone(), rid: String::new(), start: take.0, end: take.1, title: String::new() }));
    let result = links::task_uri(&made_uid);
    let base = Act { act: "handed".into(), result: result.clone(), list: format!("{}/{}", list.account, list.id), ..c.base.clone() };
    if task_here(e, &made_uid).is_some() || (e.known)(&made_uid) {
        return Ok(vec![Doing { act: Act { wrote: false, ..base }, ..Doing::default() }]);
    }
    let mine = e.own.iter().any(|a| !handover.from.address.trim().is_empty() && a.eq_ignore_ascii_case(handover.from.address.trim()));
    let mut edit = TaskEdit::of(&template);
    let mut args = crate::i18n::args();
    args.set("about", rotation.about.trim().to_string());
    args.set("bag", template.title.clone());
    args.set("holder", handover.to.name.trim().to_string());
    edit.title = c.tr.text(if rotation.about.trim().is_empty() { "handover-task-plain" } else { "handover-task" }, Some(&args));
    edit.rhythm = Rhythm::default();
    edit.repeat = String::new();
    edit.every = 0;
    edit.start = String::new();
    edit.due = String::new();
    edit.at = String::new();
    edit.status = Status::NeedsAction;
    edit.dependant = true;
    edit.notes = crate::checklist::reopened(&template.notes);
    let given = crate::tasks::Assignee { name: handover.from.name.trim().to_string(), address: handover.from.address.trim().to_lowercase(), contact: String::new() };
    edit.assigned_to = if given.address.is_empty() { Vec::new() } else { vec![given] };
    // Where the bag goes is said on the template for the person's own way there; another's is theirs.
    if !mine {
        edit.place = None;
        edit.location = String::new();
    }
    let stamp = e.stamp(Some(take.0 - COMING));
    let made = crate::tasks::new_task(&edit, &made_uid, &zone, &stamp)
        .and_then(|t| crate::tasks::add_lines(&t, &[format!("{}:{}", crate::tasks::TEMPLATE, template.uid), format!("{}:{}", engine::RULE, crate::lines::escape(&c.rule.id))], &stamp))
        .and_then(|t| crate::pairs::turn_tied(&t, &uid, "", take.0, take.1, handover_window(handover.release, take.0, &zone), false, &stamp))
        .map(|t| crate::tasks::needed_alarms(t, &zone))
        .map_err(|_| "rules-refused-write")?;
    let path = list.dir.join(format!("{made_uid}.ics"));
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&path, &made).map_err(|_| "rules-refused-write")?;
    }
    let act = Act { wrote: true, digest: digest(made.as_bytes()), ..base };
    Ok(vec![Doing { act, files: vec![FileChange { path, before: None, after: Some(made) }], ties: vec![Edge { from: result.clone(), to: links::event_uri(&uid), how: engine::MADE.into() }], named: vec![(result, edit.title)], ..Doing::default() }])
}

/// Undo of « Avant chaque fois »: a turn it made taken out while it is as
/// made (`dispatch::back_made_task`); a box it added stays.
pub fn back_called(act: &Act, u: &Undoing) -> Result<bool, String> {
    if matches!(act.act.as_str(), "called" | "handed") { crate::wiring::dispatch::back_made_task(act, u) } else { Ok(true) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule's parameters as the bins say them: out from 19:00 the day before, by
    /// the collection; back from its end, by 10:00 that day; unsaid, as a tie always was.
    #[test]
    fn the_rule_s_parameters_make_the_window() {
        assert_eq!(window_of(false, Some(1), Some(19 * 60), None, None), Window::of_words("-P1D@1900", "START").unwrap());
        assert_eq!(window_of(true, None, None, Some(0), Some(10 * 60)), Window::of_words("END", "P0D@1000").unwrap());
        assert_eq!(window_of(false, None, None, None, None), Window::of_words("", "START").unwrap());
        assert_eq!(window_of(true, None, None, None, None), Window::of_words("END", "").unwrap());
        assert_eq!(window_of(false, Some(2), None, None, None).from, Some(WindowEdge::Day { days: -2, minute: 0 }));
    }

    /// One UID per template and time, whatever device or rule makes it.
    #[test]
    fn a_turn_s_uid_is_the_template_s_and_the_time_s() {
        assert_eq!(turn_uid("bins-out", "day\n2026-12-22"), turn_uid("bins-out", "day\n2026-12-22"));
        assert_ne!(turn_uid("bins-out", "day\n2026-12-22"), turn_uid("bins-out", "day\n2026-12-29"));
        assert_ne!(turn_uid("bins-out", "day\n2026-12-22"), turn_uid("bins-back", "day\n2026-12-22"));
    }

    /// « Rentrer » waits for that day's « Sortir »: the other template's turn of the same day, by
    /// its UID or its title, the same UID as that turn has on every device; none for a template not here.
    #[test]
    fn a_turn_waits_for_the_other_template_s_turn_of_that_day() {
        let template = |uid: &str, title: &str| {
            let text = crate::tasks::new_task(&TaskEdit { title: title.into(), rhythm: Rhythm::WhenWanted, ..TaskEdit::default() }, uid, &jiff::tz::TimeZone::UTC, &jiff::Zoned::now()).unwrap();
            crate::tasks::task_of_text(&text, &jiff::tz::TimeZone::UTC).unwrap()
        };
        let all = vec![template("bins-out", "Sortir les bacs"), template("bins-back", "Rentrer les bacs")];
        assert!(all[0].template(), "a template: « quand je veux »");
        let key = "day\n2026-12-22";
        assert_eq!(waited_turn(&all, "bins-out", key), Some(turn_uid("bins-out", key)));
        assert_eq!(waited_turn(&all, "sortir LES bacs", key), Some(turn_uid("bins-out", key)), "by its title too");
        assert_eq!(waited_turn(&all, "nothing", key), None);
    }

    /// A day's names become boxes once each, after the template's own.
    #[test]
    fn a_day_s_names_are_boxes_once() {
        let notes = "- [ ] Bac jaune";
        let out = with_boxes(notes, &["Recyclage".into(), "Ordures".into(), "bac JAUNE".into()]);
        let items: Vec<String> = crate::checklist::items(&out).into_iter().map(|i| i.text).collect();
        assert_eq!(items, ["Bac jaune", "Recyclage", "Ordures"]);
        assert_eq!(with_boxes(&out, &["Ordures".into()]), out);
    }
}
