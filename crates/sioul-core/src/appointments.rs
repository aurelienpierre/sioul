// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A task made an appointment, an appointment made a task (21 October 2026).
//! An item's kind is the person's to say, never guessed from its times: a
//! task may have a time and a length and still be a task. What one says the
//! other keeps: its title, place, notes, repeat, margins and costs; a time
//! becomes the event's, or the task's time block (`blocks`). The files are
//! swapped by `vdir::replace_items`: never both, never neither.

use crate::agenda::EventEdit;
use crate::tasks::{Status, Task, TaskEdit};
use crate::vdir::Collection;
use std::path::{Path, PathBuf};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

/// An appointment made from a task without a length lasts an hour.
pub const HOUR_MINUTES: i64 = 60;

/// The longest estimate a task takes (`TaskEdit::estimate`, as the form and the MCP cap it).
const LONGEST: i64 = 6000;

fn local(seconds: i64, zone: &TimeZone) -> Option<Zoned> {
    Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()))
}

fn minute_text(z: &Zoned) -> String {
    z.strftime("%Y-%m-%dT%H:%M").to_string()
}

/// When the appointment a task becomes takes place, Unix seconds: its time
/// block's time (`block`), else the time it was given by a drag before blocks,
/// else its start when that has a time, for its estimate or an hour. None: it
/// has no time, the form asks one.
pub fn time_of(task: &Task, block: Option<(i64, i64)>, zone: &TimeZone) -> Option<(i64, i64)> {
    if let Some((start, end)) = block.filter(|(s, e)| e > s) {
        return Some((start, end));
    }
    let length = if task.estimate > 0 { i64::from(task.estimate) } else { HOUR_MINUTES };
    [task.at.as_str(), task.start.as_str()].into_iter().filter(|t| t.contains('T')).find_map(|text| {
        let start = text.parse::<DateTime>().ok()?.to_zoned(zone.clone()).ok()?.timestamp().as_second();
        Some((start, start + length * 60))
    })
}

/// The event form of a task made an appointment: at `time` (`time_of`);
/// without one, on its day to start, else its date asked, else `today`, at
/// 9:00 for an hour, for the person to say.
pub fn event_of(task: &Task, time: Option<(i64, i64)>, today: Date, zone: &TimeZone) -> EventEdit {
    let (start, end) = match time.and_then(|(s, e)| Some((local(s, zone)?, local(e, zone)?))) {
        Some((start, end)) => (minute_text(&start), minute_text(&end)),
        None => {
            let day = task.start_date().or(task.due_date()).unwrap_or(today);
            (format!("{day}T09:00"), format!("{day}T10:00"))
        }
    };
    EventEdit {
        title: task.title.clone(),
        location: task.location.clone(),
        // A card's address goes along; the person's places by label (a task's) name no one address.
        place: Some(crate::location::Place { mine: task.place.mine.iter().filter(|t| crate::location::id_of(t).is_some()).take(1).cloned().collect(), ..task.place.clone() }.tidy()).filter(|p| !p.is_empty()),
        notes: task.notes.clone(),
        start,
        end,
        all_day: false,
        repeat: task.repeat.clone(),
        every: 1,
        ends: String::new(),
        until: String::new(),
        count: 0,
        pauses: Vec::new(),
        margins: task.margins,
        demands: task.demands,
        remind: String::new(),
        clock: String::new(),
        geo: String::new(),
        // A task marked busy stays busy; one that is not keeps its kind's own (a time busy).
        busy: task.busy.then_some(true),
        for_you: false,
        // Its own reminders set by hand go along (the format review's M1).
        remind_rings: None,
        also_remind: Some(task.also_remind.clone()).filter(|list| !list.is_empty()),
        // A new event has no other program's alarm to take off.
        alarms_off: Vec::new(),
    }
}

/// Minutes between two form times ("2026-10-05T09:00"); None for days or nonsense.
fn minutes_between(start: &str, end: &str) -> Option<i64> {
    let (start, end) = (start.parse::<DateTime>().ok()?, end.parse::<DateTime>().ok()?);
    let span = end.since(start).ok()?;
    Some(span.total(jiff::Unit::Minute).ok()? as i64)
}

/// The task an appointment becomes: its title, place and notes; its day as
/// the day it can start; its length as its estimate (none for a whole day);
/// its repeat, margins and costs. Its time is its block's, made beside it.
pub fn task_of(event: &EventEdit) -> TaskEdit {
    let estimate = if event.all_day { 0 } else { minutes_between(&event.start, &event.end).unwrap_or(0).clamp(0, LONGEST) };
    TaskEdit {
        title: event.title.clone(),
        notes: event.notes.clone(),
        location: event.location.clone(),
        // Its place's pointer goes along (a card's address, or one of the person's places by id).
        place: event.place.clone().filter(|p| !p.is_empty()),
        status: Status::NeedsAction,
        start: event.start.get(..10).unwrap_or_default().to_string(),
        estimate: u32::try_from(estimate).unwrap_or(0),
        repeat: event.repeat.clone(),
        margins: event.margins,
        demands: event.demands,
        // Busy as an event, busy as a task: its block keeps counting in the availability you share.
        busy: event.busy.unwrap_or(!event.all_day),
        // Its further reminders set by hand go along (the format review's M1).
        also_remind: event.also_remind.clone().filter(|list| !list.is_empty()),
        ..TaskEdit::default()
    }
}

/// What a task holds that an appointment cannot, by word ids
/// (`appointment-lost-*`): said before it becomes one (the review of 22
/// October 2026, F5). Its title, place, notes, repeat, margins, costs and
/// links go along.
pub fn task_losses(task: &Task) -> Vec<&'static str> {
    let mut lost = Vec::new();
    for (has, word) in [
        (!task.due.is_empty(), "due"),
        (task.priority > 0, "priority"),
        (!task.categories.is_empty(), "tags"),
        (!task.contacts.is_empty(), "contacts"),
        (!task.kind.is_empty(), "kind"),
        (!task.projects.is_empty(), "projects"),
    ] {
        if has {
            lost.push(word);
        }
    }
    lost
}

/// What an event holds that a task cannot, by word ids: its own reminder,
/// its alarms. Its title, place, notes, repeat, margins, costs, length and
/// links go along.
pub fn event_losses(text: &str) -> Vec<&'static str> {
    let source = crate::lines::unfold(text);
    let mut lost = Vec::new();
    if source.iter().any(|l| crate::lines::name(l) == crate::reminders::REMIND) {
        lost.push("remind");
    }
    if source.iter().any(|l| crate::lines::name(l) == "BEGIN" && crate::lines::value(l).trim().eq_ignore_ascii_case("VALARM")) {
        lost.push("alarms");
    }
    lost
}

/// Another task's text once the thing it names by `old` became `new`, an
/// appointment (`became_event`) or a task: its links to it named again; its
/// waits and ties of steps on it dropped when it became an appointment,
/// which nothing waits for. When the appointment it prepared became a task,
/// its tie is undone by the pair's own rule, its date back
/// (`pairs::untied_text`). None when it names nothing of it.
pub fn retarget(text: &str, old: &str, new: &str, became_event: bool, now: &Zoned) -> Option<String> {
    use crate::tasks::{link_line, link_of};
    let olds = [format!("uid:{old}"), crate::links::task_uri(old), crate::links::event_uri(old)];
    let names_it = |l: &str| match crate::lines::name(l).as_str() {
        "LINK" => olds.contains(&link_of(l).uri),
        "RELATED-TO" => crate::lines::value(l).trim() == old,
        _ => false,
    };
    let source = crate::lines::unfold(text);
    let hits: Vec<&String> = source.iter().filter(|l| names_it(l)).collect();
    if hits.is_empty() {
        return None;
    }
    let prepared_it = hits.iter().any(|l| crate::lines::name(l) == "LINK" && link_of(l).rel == crate::pairs::APPOINTMENT);
    let untied = if prepared_it { crate::pairs::untied_text(text, None, now)? } else { text.to_string() };
    let text = untied.as_str();
    let added: Vec<String> = hits
        .iter()
        .filter_map(|l| {
            if crate::lines::name(l) == "LINK" {
                let link = link_of(l);
                // The appointment it prepared is a task now: no appointment to prepare (`pairs`).
                if crate::pairs::is_pair_link(&link) {
                    return None;
                }
                let uri = if link.uri.starts_with("uid:") { format!("uid:{new}") } else if became_event { crate::links::event_uri(new) } else { crate::links::task_uri(new) };
                Some(link_line(&crate::tasks::Link { uri, ..link }))
            } else if became_event {
                None
            } else {
                let value = crate::lines::value(l);
                Some(format!("{}{new}", &l[..l.len() - value.len()]))
            }
        })
        .collect();
    crate::tasks::replace_lines(text, |l| names_it(l), added, now).ok()
}

/// Why a conversion is refused: a word of the translations
/// (`task-read-only`, `appointment-has-steps`…), or an error said as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Word(&'static str),
    Error(String),
}

impl From<String> for Refused {
    fn from(e: String) -> Refused {
        Refused::Error(e)
    }
}

impl Refused {
    /// In words, in `tr`'s language.
    pub fn said(&self, tr: &crate::i18n::Translator) -> String {
        match self {
            Refused::Word(id) => tr.text(id, None),
            Refused::Error(e) => e.clone(),
        }
    }
}

/// What a conversion writes, as `vdir::replace_items` takes it: what goes,
/// what is made first (a block), and the new item, its file and text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub gone: Vec<PathBuf>,
    pub made: Vec<(PathBuf, String)>,
    pub to: PathBuf,
    pub text: String,
    /// Ties kept off a list others see (`links::kept_off_shared`, review 27
    /// R27-4): written in this device's own `links.toml`, in the same act.
    pub ties: Vec<crate::links::Edge>,
}

impl Replacement {
    /// Written, never twice, never lost (`vdir::replace_items`); the ties kept
    /// off a shared list first, put back if the files' write fails.
    pub fn write(&self) -> Result<(), String> {
        if self.ties.is_empty() {
            return crate::vdir::replace_items(&self.gone, &self.made, &self.to, &self.text);
        }
        let path = crate::links::LocalLinks::default_path();
        let was = crate::files::read_to_string(&path).ok();
        crate::links::LocalLinks::add_all(&path, &self.ties)?;
        let change = crate::agentwrites::FileChange::of(&path, was);
        crate::vdir::replace_items(&self.gone, &self.made, &self.to, &self.text).inspect_err(|_| {
            crate::agentwrites::Said { at: 0, line: String::new(), files: vec![change] }.put_back();
        })
    }

    /// Every file it touches: to tell their accounts.
    pub fn files(&self) -> Vec<PathBuf> {
        self.gone.iter().cloned().chain(self.made.iter().map(|(p, _)| p.clone())).chain(std::iter::once(self.to.clone())).collect()
    }
}

/// Whether an event's text is a task's time block: of `uid`, or of any task when `uid` is "".
pub fn block_of(text: &str, uid: &str) -> bool {
    crate::lines::unfold(text).iter().any(|l| crate::lines::name(l) == crate::blocks::TASK && (uid.is_empty() || crate::lines::value(l).trim() == uid))
}

/// The UID a calendar item's file holds; "" none.
pub fn uid_in(path: &Path) -> String {
    crate::files::read_to_string(path).ok().and_then(|t| crate::lines::unfold(&t).iter().find(|l| crate::lines::name(l) == "UID").map(|l| crate::lines::value(l).trim().to_string())).unwrap_or_default()
}

/// A task made an appointment, planned, nothing written (the editor's and
/// the agents' one way, 25 October 2026): the event `edit` in `target`, the
/// task and `blocks` (its time blocks to come, the one it was opened from)
/// going. Refused for a task that can only be read, done, or with steps.
pub fn task_to_event(task: &Task, others: &[Task], blocks: &[PathBuf], edit: &EventEdit, target: &Collection, held: &dyn Fn(&Path, &str) -> bool, zone: &TimeZone) -> Result<Replacement, Refused> {
    if task.read_only {
        return Err(Refused::Word("task-read-only"));
    }
    // Done, it is the record of work done: it stays a task.
    if task.status == Status::Completed {
        return Err(Refused::Word("task-done-stays"));
    }
    // Its steps would lose the task they belong to.
    if others.iter().any(|t| t.status.is_open() && t.parent() == Some(task.uid.as_str())) {
        return Err(Refused::Word("appointment-has-steps"));
    }
    if edit.title.trim().is_empty() {
        return Err(Refused::Word("event-no-title"));
    }
    if target.read_only || !target.takes("VEVENT") {
        return Err(Refused::Word("dav-no-calendar"));
    }
    // Its UID kept (shared ties A1): what named it, here and in the lists of the people who share it, still names it.
    let text = crate::agenda::new_event_with_uid(edit, &task.uid, zone)?;
    // What the task was tied to, the event is (its blocks aside: they go).
    // Its tie to an appointment it prepared is the task's, which goes (`pairs`).
    let mut kept: Vec<String> = task.links.iter().filter(|l| !crate::blocks::is_block_link(l) && !crate::pairs::is_pair_link(l)).map(crate::tasks::link_line).collect();
    // What it needs and what there is to pay go along: moved, the task goes.
    kept.extend(task.supplies_needed.iter().map(crate::supplyneeds::Need::line).chain(task.to_pay.iter().map(crate::pay::Pay::line)));
    // An errand made an appointment stays health whatever it is renamed: it keeps
    // the errand's UID (A1), which the record still knows once the task is gone
    // (`Consent::keep_errands`; the check of ef8c0ca, item 2). No tie to itself
    // is written (review 25 R25-19: it travelled to whoever shares the calendar).
    let text = crate::agenda::add_lines(&text, &kept).unwrap_or(text);
    let mut gone = vec![PathBuf::from(&task.key)];
    for path in blocks {
        if !gone.contains(path) {
            gone.push(path.clone());
        }
    }
    Ok(Replacement { gone, made: Vec::new(), to: kept_place(Path::new(&task.key), &task.uid, &target.dir, held, || crate::agenda::new_path(target))?, text, ties: Vec::new() })
}

/// Where a converted item goes (shared ties A1): in the collection it is in,
/// its own file, rewritten in place (one `PUT` at the same address, which a
/// server reads as the same item changing type); in another, a file named by
/// its UID when that is a plain name and free, else `fresh`. Refused when an
/// item of another collection already holds the UID under any file name
/// (review 25 R25-5: a UID is unique per collection, and its server would
/// refuse the second, RFC 4791 §5.3.2.1).
fn kept_place(from: &Path, uid: &str, dir: &Path, held: &dyn Fn(&Path, &str) -> bool, fresh: impl FnOnce() -> PathBuf) -> Result<PathBuf, Refused> {
    if from.parent() == Some(dir) {
        return Ok(from.to_path_buf());
    }
    if held(dir, uid) {
        return Err(Refused::Word("convert-uid-there"));
    }
    let plain = !uid.is_empty() && uid.len() <= 200 && uid.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@')) && !uid.starts_with('.');
    let named = dir.join(format!("{uid}.ics"));
    Ok(if plain && !crate::files::exists(&named) { named } else { fresh() })
}

/// Whether an item of the collection at `dir` holds `uid`, answered from
/// the tasks and events already in memory (their files and UIDs), never by
/// reading the collection: the conversions run on the window's thread
/// (review 26 R26-7).
pub fn held_in<'a>(tasks: &'a [Task], events: &'a [crate::agenda::EventRef]) -> impl Fn(&Path, &str) -> bool + 'a {
    move |dir: &Path, uid: &str| tasks.iter().map(|t| (t.key.as_str(), t.uid.as_str())).chain(events.iter().map(|e| (e.key.as_str(), e.uid.as_str()))).any(|(key, id)| id == uid && Path::new(key).parent() == Some(dir))
}

/// An event made a task in `list`, planned, nothing written: its file
/// `path`; its time, still to come and not repeating, the task's block, in
/// the calendar `place` gives for it (`alarm`: the block's own reminder).
/// Refused for an invitation, a block, a repeat a task cannot say.
pub fn event_to_task(path: &Path, list: &Collection, place: &dyn Fn(&Task) -> Result<Collection, String>, alarm: bool, held: &dyn Fn(&Path, &str) -> bool, now: &Zoned) -> Result<Replacement, Refused> {
    use crate::lines;
    let text = crate::files::read_to_string(path).map_err(|_| Refused::Word("agenda-gone"))?;
    if block_of(&text, "") {
        return Err(Refused::Word("task-made-already"));
    }
    if crate::agenda::with_others(&text) {
        return Err(Refused::Word("task-from-invitation"));
    }
    let zone = now.time_zone().clone();
    // Its times on this device's clock, as a task says them: its own clock may be another.
    let event = crate::agenda::edit_of_text(&text, &zone).map(|e| crate::agenda::on_zone(e, &zone)).ok_or(Refused::Word("agenda-gone"))?;
    // The event's lines, its zone's left out: a VTIMEZONE's STANDARD and
    // DAYLIGHT repeat every year, which is no repeat of the event (every
    // appointment Sioul writes from its form carries its zone since item 11
    // of the fix round of 590eb18; another program's often did).
    let mut in_zone = false;
    let unfolded: Vec<String> = lines::unfold(&text)
        .into_iter()
        .filter(|l| {
            let (name, value) = (lines::name(l), lines::value(l).trim().to_ascii_uppercase());
            if name == "BEGIN" && value == "VTIMEZONE" {
                in_zone = true;
            }
            let own = !in_zone;
            if name == "END" && value == "VTIMEZONE" {
                in_zone = false;
            }
            own
        })
        .collect();
    // A repeat a task cannot say (every other Tuesday, until a day) is not lost: a task's is FREQ alone.
    let plain = format!("FREQ={}", event.repeat.to_ascii_uppercase());
    if unfolded.iter().filter(|l| lines::name(l) == "RRULE").any(|l| event.repeat.is_empty() || !lines::value(l).trim().eq_ignore_ascii_case(&plain))
        || unfolded.iter().any(|l| matches!(lines::name(l).as_str(), "RDATE" | "EXDATE" | "RECURRENCE-ID"))
    {
        return Err(Refused::Word("task-from-odd-repeat"));
    }
    let mut edit = task_of(&event);
    // What the event was tied to, the task is.
    // The task that prepared it keeps its own tie, dropped as the appointment goes (`retarget`).
    edit.links = unfolded.iter().filter(|l| lines::name(l) == "LINK").map(|l| crate::tasks::link_of(l)).filter(|l| !crate::blocks::is_block_link(l) && !crate::pairs::is_pair_link(l)).collect();
    // Its UID kept (shared ties A1).
    let uid = unfolded.iter().find(|l| lines::name(l) == "UID").map(|l| lines::value(l).trim().to_string()).filter(|u| !u.is_empty()).unwrap_or_else(crate::vdir::new_name);
    // What it needs and what there is to pay go along: the event's, else the person's own for it.
    let own = crate::own_time::current();
    (edit.supplies_needed, edit.to_pay) = (crate::supplyneeds::event_needs(&uid, &text, &own), crate::pay::event_pays(&uid, &text, &own));
    // Into a list others see: its mail and card ties stay on this device (review 27 R27-4).
    let ties: Vec<crate::links::Edge> = crate::links::kept_off_shared(&mut edit, None, list.audience()).into_iter().map(|to| crate::links::Edge { from: crate::links::task_uri(&uid), to, how: "link".into() }).collect();
    let mut task_text = crate::tasks::new_task(&edit, &uid, &zone, now)?;
    let task_path = kept_place(path, &uid, &list.dir, held, || list.dir.join(format!("{}.ics", crate::vdir::new_name())))?;
    let mut made = Vec::new();
    let at = |text: &str| text.parse::<DateTime>().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second());
    if !event.all_day
        && event.repeat.is_empty()
        && let (Some(start), Some(end)) = (at(&event.start), at(&event.end))
        && end > start
        && end > now.timestamp().as_second()
        && let Some(mut task) = crate::tasks::task_of_text(&task_text, &zone)
    {
        task.list_id = format!("{}/{}", list.account, list.id);
        let calendar = place(&task)?;
        let block_uid = crate::vdir::new_name();
        let block = crate::blocks::new_block(&task, &block_uid, start, end, alarm, now)?;
        made.push((calendar.dir.join(format!("{block_uid}.ics")), block));
        task_text = crate::blocks::task_pinned(&task_text, Some(&block_uid), now)?;
    }
    Ok(Replacement { gone: vec![path.to_path_buf()], made, to: task_path, text: task_text, ties })
}

/// The other tasks that named `old` now name `new` (an appointment when
/// `became_event`, which nothing waits for any more): their files written,
/// returned.
pub fn retie(tasks: &[Task], old: &str, new: &str, became_event: bool, now: &Zoned) -> Vec<PathBuf> {
    let mut written = Vec::new();
    for task in tasks.iter().filter(|t| t.uid != old && !t.read_only) {
        let path = PathBuf::from(&task.key);
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        if let Some(changed) = retarget(&text, old, new, became_event, now)
            && crate::vdir::write_item(&path, &changed).is_ok()
        {
            written.push(path);
        }
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn at(text: &str) -> i64 {
        text.parse::<DateTime>().unwrap().to_zoned(zone()).unwrap().timestamp().as_second()
    }

    /// Its block's time first; a time of its own, for its estimate or an
    /// hour; none: the form asks, on its day at 9:00.
    #[test]
    fn a_task_made_an_appointment_takes_its_time() {
        let today: Date = "2026-10-21".parse().unwrap();
        let task = Task { title: "Dentist".into(), location: "12 rue de l'Exemple".into(), notes: "Bring the card".into(), start: "2026-10-23T14:00".into(), ..Task::default() };
        let block = (at("2026-10-23T15:00"), at("2026-10-23T15:45"));
        assert_eq!(time_of(&task, Some(block), &zone()), Some(block));
        assert_eq!(time_of(&task, None, &zone()), Some((at("2026-10-23T14:00"), at("2026-10-23T15:00"))), "an hour without a length");
        let estimated = Task { estimate: 30, ..task.clone() };
        assert_eq!(time_of(&estimated, None, &zone()), Some((at("2026-10-23T14:00"), at("2026-10-23T14:30"))));
        let dated = Task { start: "2026-10-24".into(), ..task.clone() };
        assert_eq!(time_of(&dated, None, &zone()), None, "a day is no time: never guessed");
        let event = event_of(&task, Some(block), today, &zone());
        assert_eq!((event.title.as_str(), event.start.as_str(), event.end.as_str(), event.location.as_str(), event.notes.as_str()), ("Dentist", "2026-10-23T15:00", "2026-10-23T15:45", "12 rue de l'Exemple", "Bring the card"));
        let asked = event_of(&dated, None, today, &zone());
        assert_eq!((asked.start.as_str(), asked.end.as_str()), ("2026-10-24T09:00", "2026-10-24T10:00"));
        assert_eq!(event_of(&Task::default(), None, today, &zone()).start, "2026-10-21T09:00");
    }

    /// What one kind holds that the other cannot is said; another task's ties
    /// follow the new UID, its waits dropped when it became an appointment (F5).
    #[test]
    fn what_cannot_go_along_is_said_and_ties_follow() {
        let task = Task { due: "2026-10-30".into(), priority: 2, categories: vec!["admin".into()], ..Task::default() };
        assert_eq!(task_losses(&task), ["due", "priority", "tags"]);
        assert!(task_losses(&Task::default()).is_empty());
        let event = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:e\r\nX-SIOUL-REMIND:30\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(event_losses(event), ["remind", "alarms"]);
        let now: Zoned = "2026-10-22T12:00[Europe/Paris]".parse().unwrap();
        let other = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:other\r\nRELATED-TO;RELTYPE=DEPENDS-ON:old\r\nLINK;LINKREL=related;VALUE=URI:sioul:task/old\r\nLINK;LINKREL=related;VALUE=UID:old\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let as_event = retarget(other, "old", "new", true, &now).unwrap();
        assert!(!as_event.contains("RELATED-TO") && as_event.contains("sioul:event/new") && as_event.contains("VALUE=URI:uid:new") && !as_event.contains("old\r\n"), "{as_event}");
        let as_task = retarget(other, "old", "new", false, &now).unwrap();
        assert!(as_task.contains("RELATED-TO;RELTYPE=DEPENDS-ON:new") && as_task.contains("sioul:task/new"), "{as_task}");
        assert!(retarget(other, "nobody", "new", true, &now).is_none());
    }

    /// An appointment on another clock made a task: its block at its instants,
    /// its day this device's (15:00 UTC is 16:00 in Paris).
    #[test]
    fn an_appointment_on_another_clock_made_a_task_keeps_its_instants() {
        let dir = std::env::temp_dir().join(format!("sioul-own-clock-task-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let edit = EventEdit { title: "Call".into(), start: "2099-11-04T23:30".into(), end: "2099-11-05T00:30".into(), clock: "UTC".into(), ..EventEdit::default() };
        let path = dir.join("call.ics");
        std::fs::write(&path, crate::agenda::new_event(&edit, &zone()).unwrap()).unwrap();
        let list = Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "tasks".into(), dir: dir.clone(), name: "Tasks".into(), color: None, read_only: false, components: Vec::new() };
        let now: Zoned = "2099-11-01T12:00[Europe/Paris]".parse().unwrap();
        let plan = event_to_task(&path, &list, &|_| Ok(list.clone()), false, &|_, _| false, &now).unwrap();
        assert!(plan.text.contains("DTSTART;VALUE=DATE:20991105") || plan.text.contains("DTSTART:20991105"), "its day in Paris, 5 November: {}", plan.text);
        let block = &plan.made[0].1;
        assert!(block.contains("DTSTART:20991104T233000Z") && block.contains("DTEND:20991105T003000Z"), "{block}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 27 R27-4: an appointment made a task in a list others see leaves
    /// its mail's tie on this device (the change's `ties`), its other links in
    /// the task; in a list the person alone sees, everything goes along.
    #[test]
    fn an_appointment_made_a_task_in_a_shared_list_keeps_its_mail_here() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-shared-conversion-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let edit = EventEdit { title: "Zz reply".into(), start: "2099-11-04T10:00".into(), end: "2099-11-04T11:00".into(), ..EventEdit::default() };
        let path = dir.join("zz-reply.ics");
        let text = crate::agenda::new_event_with_uid(&edit, "zz-reply", &zone()).unwrap().replace("END:VEVENT", "LINK;LINKREL=via;VALUE=URI:mid:zz@example.org\r\nLINK;LINKREL=related;VALUE=URI:https://example.org/form\r\nEND:VEVENT");
        std::fs::write(&path, &text).unwrap();
        let now: Zoned = "2099-11-01T12:00[Europe/Paris]".parse().unwrap();
        let list = Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: format!("zz-shared-conv-{}", std::process::id()), dir: dir.clone(), name: "Zz".into(), color: None, read_only: false, components: Vec::new() };
        let mine = event_to_task(&path, &list, &|_| Ok(list.clone()), false, &|_, _| false, &now).unwrap();
        assert!(mine.text.contains("mid:zz@example.org") && mine.ties.is_empty(), "the person's own list: all goes along");
        let mut state = crate::vdir::State::load(&list.state_path());
        state.shared_with = vec!["sam@example.org".into()];
        state.save(&list.state_path()).unwrap();
        let shared = event_to_task(&path, &list, &|_| Ok(list.clone()), false, &|_, _| false, &now).unwrap();
        assert!(!shared.text.contains("mid:zz@example.org") && shared.text.contains("https://example.org/form"), "{}", shared.text);
        assert_eq!(shared.ties, [crate::links::Edge { from: "sioul:task/zz-reply".into(), to: "mid:zz@example.org".into(), how: "link".into() }]);
        let _ = std::fs::remove_file(list.state_path());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Shared ties A1: a conversion keeps its UID; in the collection it is in, its
    /// own file rewritten in place (one PUT at the same address); in another, a
    /// file named by its UID when that is plain and free.
    #[test]
    fn a_conversion_keeps_its_uid_and_its_place() {
        let dir = std::env::temp_dir().join(format!("sioul-kept-uid-{}", std::process::id()));
        let other = dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let edit = EventEdit { title: "Bank".into(), start: "2099-11-04T10:00".into(), end: "2099-11-04T11:00".into(), ..EventEdit::default() };
        let path = dir.join("server-name.ics");
        std::fs::write(&path, crate::agenda::new_event_with_uid(&edit, "bank-uid", &zone()).unwrap()).unwrap();
        let now: Zoned = "2099-11-01T12:00[Europe/Paris]".parse().unwrap();
        let both = Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "both".into(), dir: dir.clone(), name: "Both".into(), color: None, read_only: false, components: Vec::new() };
        let here = event_to_task(&path, &both, &|_| Ok(both.clone()), false, &|_, _| false, &now).unwrap();
        assert_eq!(here.to, path, "in place, same address");
        assert_eq!(crate::tasks::task_of_text(&here.text, &zone()).unwrap().uid, "bank-uid");
        let apart = Collection { dir: other.clone(), id: "other".into(), ..both.clone() };
        let there = event_to_task(&path, &apart, &|_| Ok(apart.clone()), false, &|_, _| false, &now).unwrap();
        assert_eq!(there.to, other.join("bank-uid.ics"));
        assert_eq!(kept_place(&path, "odd/uid", &other, &|_, _| false, || other.join("fresh.ics")).unwrap(), other.join("fresh.ics"), "a UID that is no plain name");
        // Regression (review 25 R25-5): an item of the other collection holds the UID under another name: refused.
        std::fs::write(other.join("someone-else.ics"), crate::agenda::new_event_with_uid(&edit, "bank-uid", &zone()).unwrap()).unwrap();
        // Answered from what is in memory (review 26 R26-7): the item there, as loaded, holds it.
        let events = vec![crate::agenda::EventRef { uid: "bank-uid".into(), key: other.join("someone-else.ics").to_string_lossy().into_owned(), ..Default::default() }];
        let held = held_in(&[], &events);
        assert!(held(&other, "bank-uid") && !held(&dir, "bank-uid") && !held(&other, "another"));
        assert_eq!(event_to_task(&path, &apart, &|_| Ok(apart.clone()), false, &held, &now).err(), Some(Refused::Word("convert-uid-there")));
        assert_eq!(event_to_task(&path, &both, &|_| Ok(both.clone()), false, &|_, _| false, &now).map(|r| r.to).ok(), Some(path.clone()), "in place: its own file, whatever the other collection holds");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An appointment made a task: its day to start, its length as its estimate.
    #[test]
    fn an_appointment_made_a_task_keeps_its_length() {
        let event = EventEdit { title: "Bank".into(), location: "Example Street".into(), start: "2026-10-23T10:00".into(), end: "2026-10-23T11:30".into(), repeat: "weekly".into(), ..EventEdit::default() };
        let task = task_of(&event);
        assert_eq!((task.title.as_str(), task.location.as_str(), task.start.as_str(), task.estimate, task.repeat.as_str()), ("Bank", "Example Street", "2026-10-23", 90, "weekly"));
        let whole = EventEdit { all_day: true, start: "2026-10-23".into(), end: "2026-10-23".into(), ..event };
        assert_eq!((task_of(&whole).estimate, task_of(&whole).start.as_str()), (0, "2026-10-23"));
    }

    /// A task's reminders set by hand go with it when it becomes an
    /// appointment, and an event's when it becomes a task (the format
    /// review's M1): nothing lost without a word.
    #[test]
    fn own_reminders_go_along_both_ways() {
        use crate::ownremind::{Own, When};
        let eve = Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: crate::reminders::How::Ring };
        let zone = jiff::tz::TimeZone::UTC;
        let task = Task { title: "Bank".into(), start: "2026-10-23".into(), also_remind: vec![eve], ..Task::default() };
        let event = event_of(&task, None, "2026-10-20".parse().unwrap(), &zone);
        assert_eq!(event.also_remind, Some(vec![eve]));
        assert_eq!(task_of(&event).also_remind, Some(vec![eve]));
        let none = event_of(&Task { also_remind: Vec::new(), ..task }, None, "2026-10-20".parse().unwrap(), &zone);
        assert_eq!((none.also_remind.clone(), task_of(&none).also_remind), (None, None), "none: unsaid");
    }

    /// What it needs and what there is to pay move with a task made an event, and back: never lost, never twice.
    #[test]
    fn needs_and_sums_go_along() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now: Zoned = "2027-01-04T12:00[Europe/Paris]".parse().unwrap();
        let dir = std::env::temp_dir().join(format!("sioul-pay-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (needs, sums) = (vec![crate::supplyneeds::parse("2 Sacs").unwrap()], vec![crate::pay::parse("2,10 € bus en espèces").unwrap(), crate::pay::parse("environ 6 laverie").unwrap()]);
        let task = Task { uid: "zz-moves".into(), key: dir.join("t.ics").display().to_string(), title: "Laverie".into(), supplies_needed: needs.clone(), to_pay: sums.clone(), ..Task::default() };
        let edit = EventEdit { title: "Laverie".into(), start: "2027-01-05T10:00".into(), end: "2027-01-05T11:00".into(), ..EventEdit::default() };
        let target = Collection { kind: crate::vdir::Kind::Calendars, account: "a".into(), id: "c".into(), dir: dir.clone(), name: "C".into(), color: None, read_only: false, components: Vec::new() };
        let made = task_to_event(&task, &[], &[], &edit, &target, &|_, _| false, &zone).unwrap();
        assert_eq!((crate::supplyneeds::needs_in(&made.text), crate::pay::pays_in(&made.text)), (needs.clone(), sums.clone()), "{}", made.text);
        let path = dir.join("e.ics");
        std::fs::write(&path, &made.text).unwrap();
        let back = event_to_task(&path, &target, &|_| Ok(target.clone()), false, &|_, _| false, &now).unwrap();
        let task = crate::tasks::task_of_text(&back.text, &zone).unwrap();
        assert_eq!((task.supplies_needed, task.to_pay), (needs, sums));
        assert!(back.made.iter().all(|(_, block)| !block.contains(crate::pay::PAY)), "a time block carries no sum");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
