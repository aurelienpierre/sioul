// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Batch edits in the full lists (8 November 2026): several tasks or events
//! selected in the task list or the Search tab, changed in one act with Undo:
//! their project, kind, category, date, status or list, marked done, or
//! deleted. Every write goes in one `composed::Change`, which the one rule
//! of events guards (`agenda::guard`), and one Undo puts every file back
//! (`agentwrites::Said::put_back`); a deletion waits its ten seconds, as one
//! deletion does (`mail::schedule_removals`).
//!
//! What a batch never does, said item by item: write a meeting with others
//! (the organizer's door is an act of its own, from its card, which tells its
//! guests), nor a calendar or a list you only read; move a repeating event to
//! another day (from its card, one time or all); give a task a kind to an
//! event, which has none, nor mark an event done; move a task into a list
//! that would lose some of it.

use crate::backend::{QtThread, Shared, say, tr};
use crate::{mail, pim};
use serde::{Deserialize, Serialize};
use sioul_core::agenda;
use sioul_core::composed::Change as Written;
use sioul_core::lines;
use sioul_core::tasks::{self, Importance, Status, Task, TaskEdit};
use sioul_core::vdir::{self, Collection, Kind};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One thing selected, as the lists name it.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Thing {
    /// "task" or "event".
    pub thing: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub uid: String,
}

/// What changes; each field left out stays as it is.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Asked {
    /// A project's id, or `thingsearch::NONE` for none.
    pub project: Option<String>,
    /// A kind, or `NONE`.
    pub kind: Option<String>,
    /// A category, or `NONE`.
    pub category: Option<String>,
    /// A domain as written ("household", "admin+household"), or `NONE` for
    /// none of its own (it follows its project and categories again): « Domaine »
    /// in the lists' selection bar (journeys-chores B6, M3), a task's own.
    pub area: Option<String>,
    /// A day, "2026-11-12": a task's date asked (its hour kept), an event moved to it (its time kept);
    /// "" takes a task's date asked away.
    pub date: Option<String>,
    /// A task's ("needs-action", "in-process", "completed", "cancelled") or an event's ("confirmed", "tentative", "cancelled").
    pub status: Option<String>,
    /// A list or a calendar, "account/id".
    pub list: Option<String>,
    /// A task's word, "important", "normal" or "can-wait" (`tasks::Importance`): its number is
    /// written only when the word changes.
    pub importance: Option<String>,
    /// Whom a task is handed to, in the place of whom it was: « Hand over… » (`handover`).
    pub assignee: Option<tasks::Assignee>,
    pub delete: bool,
}

/// What was left out, and why, in words.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct Left {
    pub title: String,
    pub why: String,
    /// Both, as the list says them: "“Team meeting”: a meeting with others: …".
    pub line: String,
}

#[derive(Debug, Serialize)]
struct Answer {
    /// What was done, with Undo offered; "" when nothing was.
    said: String,
    left: Vec<Left>,
    /// What went wrong: nothing written.
    #[serde(skip_serializing_if = "String::is_empty")]
    error: String,
}

/// The change asked of `things` (JSON lists), done in one act with Undo; JSON `Answer`.
pub(crate) fn apply(qt: &QtThread, shared: &Arc<Shared>, things: &str, asked: &str) -> String {
    let things: Vec<Thing> = serde_json::from_str(things).unwrap_or_default();
    let asked: Asked = serde_json::from_str(asked).unwrap_or_default();
    let answer = run(qt, shared, &things, &asked);
    crate::backend::json(&answer)
}

/// What an act will do, before anything is written.
#[derive(Default)]
struct Planned {
    written: Written,
    /// To delete after ten seconds to undo: (account, file).
    removed: Vec<(String, PathBuf)>,
    left: Vec<Left>,
    count: usize,
    /// The tasks this act changes, for their blocks once done or dropped.
    changed: Vec<String>,
}

fn run(qt: &QtThread, shared: &Arc<Shared>, things: &[Thing], asked: &Asked) -> Answer {
    // The tasks as they were, for what a turn done uses of the supplies (data-loss brief 3).
    let before = crate::work::loaded(shared);
    let Planned { written, removed, left, count, changed } = planned(shared, things, asked);
    if !removed.is_empty() {
        let line = tr().text("batch-deleted", Some(&tr().counted(count)));
        mail::schedule_removals(qt, shared, removed, None, line.clone());
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        crate::work::show_work(qt, shared);
        pim::show_pim(qt, shared);
        return Answer { said: line, left, error: String::new() };
    }
    if written.is_empty() {
        return Answer { said: String::new(), left, error: String::new() };
    }
    let mut files = match written.write() {
        Ok(files) => files,
        // One of them written since it was read (a sync, the phone, a tick): nothing written,
        // the lists read again so that a second press starts from what is there (review 101 R101-9).
        Err(error) if error == sioul_core::composed::CHANGED_SINCE => {
            if let Ok(mut cache) = shared.loaded.lock() {
                *cache = None;
            }
            crate::work::show_work(qt, shared);
            pim::show_pim(qt, shared);
            return Answer { said: String::new(), left, error: tr().text("batch-changed-since", None) };
        }
        Err(error) => return Answer { said: String::new(), left, error },
    };
    // Done or dropped: their blocks not begun go, as one task's do (`blocks`).
    if matches!(asked.status.as_deref(), Some("completed" | "cancelled")) {
        let done = asked.status.as_deref() == Some("completed");
        for uid in &changed {
            crate::blocks::closed(qt, shared, uid, jiff::Timestamp::now().as_second(), done);
        }
    }
    // Done: what each used of the supplies written as one tick writes it, a repeating task's turn
    // included, which comes back open with nothing of it left to find (data-loss brief 3).
    let (used, turns) = if asked.status.as_deref() == Some("completed") { supplies_used(&before.tasks, &changed) } else { (Vec::new(), Vec::new()) };
    // Its timer, its turn and its steps, as after one tick: what it writes goes with the one Undo.
    if asked.status.as_deref() == Some("completed") {
        sioul_core::agentwrites::FileChange::joined(&mut files, crate::work::after_done(qt, shared, &before.tasks, &changed));
    }
    let accounts: BTreeSet<String> = files.iter().filter_map(|f| pim::account_of(&f.path)).collect();
    for account in &accounts {
        pim::nudge(shared, account);
    }
    crate::work::replan_asked(shared);
    let changed_words = match &asked.assignee {
        Some(who) => {
            let mut args = tr().counted(count);
            args.set("name", who.name.clone());
            tr().text("hand-steps-given", Some(&args))
        }
        None => tr().text("batch-changed", Some(&tr().counted(count))),
    };
    let line = std::iter::once(changed_words).chain(used).collect::<Vec<_>>().join(" ");
    let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
    mail::offer_back(qt, shared, line.clone(), move |qt, shared| {
        if !said.put_back() {
            return tr().text("undo-too-late", None);
        }
        // The turns it wrote taken back, and what a task that does not repeat used: said again at 0.
        for (uid, stamp) in &turns {
            if let Err(e) = crate::supplies::turn_taken_back(uid, *stamp) {
                eprintln!("sioul: supplies: a batch's turn not taken back: {e}");
            }
        }
        for account in &accounts {
            pim::nudge(shared, account);
        }
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        crate::work::show_work(qt, shared);
        pim::show_pim(qt, shared);
        String::new()
    });
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    crate::work::show_work(qt, shared);
    pim::show_pim(qt, shared);
    Answer { said: line, left, error: String::new() }
}

/// What the tasks `changed` by a batch's Done used of the supplies, each
/// read back from its file and given to `supplies::finished_turn` as one tick
/// gives it (`work::set_status_said`): the status line's words, and the
/// stamps its Used lines were written under, by UID, for Undo: a repeating
/// task's turn, else a task done for good, under its COMPLETED time
/// (`supplies::settle_for`; review 101 R101-6: the file put back keeps its
/// old LAST-MODIFIED, so `settle` never takes such a line back by itself).
fn supplies_used(before: &[Task], changed: &[String]) -> (Vec<String>, Vec<(String, i64)>) {
    let (mut said, mut turns) = (Vec::new(), Vec::new());
    for uid in changed {
        let Some(was) = before.iter().find(|t| &t.uid == uid) else { continue };
        let after = crate::work::from_its_file(was);
        let (line, turn) = crate::supplies::finished_turn(was, after.as_ref());
        if !line.is_empty() {
            said.push(line);
        }
        if let Some(stamp) = turn {
            turns.push((uid.clone(), stamp));
        } else if let Some(stamp) = after.as_ref().filter(|a| a.status == Status::Completed && (!a.supplies.is_empty() || !a.supplies_used.is_empty())).and_then(|a| a.completed) {
            turns.push((uid.clone(), stamp));
        }
    }
    (said, turns)
}

/// Each thing's change, or why it is left out; nothing written.
fn planned(shared: &Shared, things: &[Thing], asked: &Asked) -> Planned {
    let loaded = crate::work::loaded(shared);
    let own = agenda::own_addresses();
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let mut left: Vec<Left> = Vec::new();
    let leave = |left: &mut Vec<Left>, title: &str, id: &str| {
        let why = tr().text(id, None);
        left.push(Left { title: title.to_string(), line: say("batch-left-line", &[("title", title.to_string()), ("why", why.clone())]), why });
    };
    let selected: BTreeSet<&str> = things.iter().filter(|t| t.thing == "task").map(|t| t.uid.as_str()).collect();
    // Whose stocks, for a supply line moved with its task (review-2 S5), as the last re-plan read them.
    let stocks = crate::supplies::stocks_known(shared).unwrap_or_default();
    let mut written = Written::default();
    let mut removed: Vec<(String, PathBuf)> = Vec::new();
    let mut count = 0usize;
    // The tasks this act changes, for their blocks once done or dropped.
    let mut changed: Vec<String> = Vec::new();
    for thing in things {
        if thing.thing == "task" {
            let Some(task) = loaded.tasks.iter().find(|t| t.uid == thing.uid) else { continue };
            if task.read_only {
                leave(&mut left, &task.title, "batch-left-read-only");
                continue;
            }
            if asked.delete {
                let path = PathBuf::from(&task.key);
                removed.push((pim::account_of(&path).unwrap_or_default(), path));
                removed.extend(crate::blocks::with_task(&task.uid));
                count += 1;
                continue;
            }
            match task_change(task, asked, &loaded, &selected, &stocks, &zone, &now) {
                Ok(None) => {}
                Ok(Some(change)) => {
                    merge(&mut written, change);
                    changed.push(task.uid.clone());
                    count += 1;
                }
                Err(id) => leave(&mut left, &task.title, &id),
            }
        } else {
            let path = PathBuf::from(&thing.key);
            let Ok(text) = crate::files::read_to_string(&path) else { continue };
            let title = agenda::edit_of_text(&text, &zone).map(|e| e.title).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| tr().text("agenda-untitled", None));
            // A meeting with others, yours to organize or not: never through the ordinary doors.
            if agenda::meeting_with_others(&text, &own) || agenda::organized_meeting(&text, &own) {
                leave(&mut left, &title, "batch-left-meeting");
                continue;
            }
            if calendar_of(&path).is_some_and(|c| c.read_only) {
                leave(&mut left, &title, "batch-left-read-only");
                continue;
            }
            if asked.delete {
                removed.push((pim::account_of(&path).unwrap_or_default(), path));
                count += 1;
                continue;
            }
            match event_change(&path, &text, asked, &zone) {
                Ok(None) => {}
                Ok(Some(change)) => {
                    merge(&mut written, change);
                    count += 1;
                }
                Err(id) => leave(&mut left, &title, &id),
            }
        }
    }
    Planned { written, removed, left, count, changed }
}

/// One thing's change added to the act's, the texts it was made from
/// included: without `based`, `Change::write` would never see a file written
/// since it was read.
fn merge(into: &mut Written, change: Written) {
    into.written.extend(change.written);
    into.moved.extend(change.moved);
    into.made.extend(change.made);
    into.gone.extend(change.gone);
    into.based.extend(change.based);
}

/// The calendar a file is in.
fn calendar_of(path: &Path) -> Option<Collection> {
    vdir::collections(Kind::Calendars).into_iter().find(|c| path.parent() == Some(c.dir.as_path()))
}

/// What one task becomes; None when nothing changes; Err the words' id of why it is left out.
fn task_change(task: &Task, asked: &Asked, loaded: &sioul_core::links::Loaded, selected: &BTreeSet<&str>, stocks: &sioul_core::supplies::Stocks, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<Option<Written>, String> {
    let path = PathBuf::from(&task.key);
    let before = crate::files::read_to_string(&path).map_err(|_| "batch-left-gone".to_string())?;
    // The edit is made from the text just read, never from the lists' copy (kept until the next
    // change): a change made since they were read (an agent, a sync, another device) is kept,
    // and only what the batch asks is written over it (review R103e-6). The move to another
    // list keeps the lists' family, whose files it moves.
    let fresh = tasks::task_of_text(&before, zone).ok_or_else(|| "batch-left-gone".to_string())?;
    let mut edit = TaskEdit::of(&fresh);
    let none = sioul_core::thingsearch::NONE;
    if let Some(project) = &asked.project {
        edit.projects = if project == none { Vec::new() } else { vec![project.clone()] };
    }
    if let Some(kind) = &asked.kind {
        edit.kind = if kind == none { String::new() } else { kind.clone() };
    }
    if let Some(category) = &asked.category {
        edit.categories = if category == none { Vec::new() } else { vec![category.clone()] };
    }
    if let Some(area) = &asked.area {
        edit.area = if area == none { String::new() } else { sioul_core::areas::Area::parse(area).map(sioul_core::areas::Area::id).ok_or_else(|| "batch-left-area".to_string())? };
    }
    if let Some(word) = &asked.importance {
        let Some(word) = Importance::of_id(word) else { return Err("batch-left-gone".into()) };
        // A list that keeps no such line (Google Tasks) would lose it without a word.
        let config = crate::backend::load_config();
        if calendar_of(&path).is_some_and(|c| sioul_core::capabilities::task_fields_lost(sioul_core::capabilities::provider_of_collection(config.account(&c.account), &c), false).contains(&"priority")) {
            return Err("batch-left-no-importance".into());
        }
        // The list as read for the bigger task; the task itself as its file holds it now.
        edit.priority = tasks::number_for(word, fresh.priority, tasks::importance_above(&loaded.tasks, &fresh));
    }
    if let Some(who) = &asked.assignee {
        edit.assigned_to = tasks::assignees_with_cards(std::slice::from_ref(who), &loaded.contacts);
    }
    if let Some(date) = &asked.date {
        edit.due = due_on(&fresh.due, date);
    }
    let mut text = if edit == TaskEdit::of(&fresh) { before.clone() } else { tasks::apply(&before, &edit, zone, now)? };
    if let Some(status) = &asked.status {
        let status = match status.as_str() {
            "completed" => Status::Completed,
            "in-process" => Status::InProcess,
            "cancelled" => Status::Cancelled,
            "needs-action" => Status::NeedsAction,
            _ => return Err("batch-left-event-status".into()),
        };
        if fresh.status != status {
            text = tasks::set_status(&text, status, zone, now)?;
        }
    }
    let mut change = Written::default();
    if let Some(list) = &asked.list
        && task.list_id != *list
        && !task.parent().is_some_and(|p| selected.contains(p))
    {
        let Some(target) = tasks::lists().into_iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == *list) else { return Err("batch-left-no-tasks-there".into()) };
        if target.dir.as_path() != path.parent().unwrap_or(Path::new("")) {
            let config = crate::backend::load_config();
            let provider = sioul_core::capabilities::provider_of_collection(config.account(&target.account), &target);
            let family = family_of(task, &loaded.tasks);
            if family.iter().any(|t| t.read_only) {
                return Err("batch-left-read-only".into());
            }
            if family.iter().any(|t| !sioul_core::capabilities::task_losses(t, provider).is_empty()) {
                return Err("batch-left-list-loses".into());
            }
            let google = provider == sioul_core::capabilities::Provider::GoogleTasks;
            let moved = sioul_core::pairs::moved_into(&family, &target.dir, list, stocks, &loaded.events, google, now)?;
            // The task's own change rides with its move: its text there is the one changed here,
            // its supply lines kept in their stock as the move keeps them.
            let mut moved = moved;
            for (from, _, there) in &mut moved.moved {
                if *from == path && text != before {
                    *there = sioul_core::supplies::kept_on_move(&text, task, list, stocks, now)?;
                }
            }
            // Made from the task's text read here: a write since refuses the act (R101-9).
            moved.based.push((path.clone(), before.clone()));
            return Ok(Some(moved));
        }
    }
    if text != before {
        change.based.push((path.clone(), before));
        change.written.push((path, text));
        return Ok(Some(change));
    }
    Ok(None)
}

/// A task and every step under it.
fn family_of<'a>(task: &'a Task, all: &'a [Task]) -> Vec<&'a Task> {
    let mut family: Vec<&Task> = Vec::new();
    let mut queue = vec![task.uid.clone()];
    while let Some(next) = queue.pop() {
        if let Some(found) = all.iter().find(|t| t.uid == next) {
            if family.iter().any(|t| t.uid == found.uid) {
                continue;
            }
            queue.extend(all.iter().filter(|t| t.parent() == Some(found.uid.as_str())).map(|t| t.uid.clone()));
            family.push(found);
        }
    }
    family
}

/// A task's date asked moved to `day`, its hour kept; "" for none.
pub(crate) fn due_on(due: &str, day: &str) -> String {
    let day = day.trim();
    if day.is_empty() {
        return String::new();
    }
    match due.split_once('T') {
        Some((_, hour)) => format!("{day}T{hour}"),
        None => day.to_string(),
    }
}

/// What one event becomes; None when nothing changes; Err the words' id of why it is left out.
fn event_change(path: &Path, before: &str, asked: &Asked, zone: &jiff::tz::TimeZone) -> Result<Option<Written>, String> {
    let none = sioul_core::thingsearch::NONE;
    if asked.kind.as_deref().is_some_and(|k| !k.is_empty() && k != none) {
        return Err("batch-left-event-kind".into());
    }
    if asked.importance.is_some() {
        return Err("batch-left-event-importance".into());
    }
    // An event's domain is the person's own file's (`own_time`), never the batch's (M3).
    if asked.area.is_some() {
        return Err("batch-left-event-area".into());
    }
    let mut text = before.to_string();
    if let Some(project) = &asked.project {
        text = agenda::remove_lines(&text, |l| lines::name(l) == "REFID").unwrap_or(text);
        if project != none {
            text = agenda::add_lines(&text, &[format!("{}:{}", tasks::REFID, lines::escape(project))]).unwrap_or(text);
        }
    }
    // Its category through the event's one writer of the line (`agenda::with_lists`, as the
    // card's and MCP's door write it); a meeting with others is left out above.
    if let Some(category) = &asked.category {
        let list = if category == none { Vec::new() } else { vec![category.clone()] };
        text = agenda::with_lists(&text, Some(list.as_slice()), None).unwrap_or(text);
    }
    if let Some(status) = &asked.status {
        if !matches!(status.as_str(), "confirmed" | "tentative" | "cancelled") {
            return Err("batch-left-task-status".into());
        }
        text = agenda::with_status(&text, status).unwrap_or(text);
    }
    if let Some(day) = asked.date.as_deref().filter(|d| !d.trim().is_empty()) {
        let reference = agenda::event_ref(&text, &path.display().to_string(), zone).ok_or_else(|| "batch-left-gone".to_string())?;
        if reference.recurring {
            return Err("batch-left-repeats".into());
        }
        let day: jiff::civil::Date = day.trim().parse().map_err(|_| "batch-left-gone".to_string())?;
        let start = jiff::Timestamp::from_second(reference.start).map_err(|_| "batch-left-gone".to_string())?.to_zoned(zone.clone());
        let moved = day.to_datetime(start.time()).to_zoned(zone.clone()).map_err(|_| "batch-left-gone".to_string())?.timestamp().as_second();
        if moved != reference.start {
            let end = moved + (reference.end - reference.start).max(0);
            text = agenda::moved(&text, reference.start, moved, end, false, zone).map_err(|_| "batch-left-gone".to_string())?;
        }
    }
    let mut change = Written::default();
    if let Some(list) = &asked.list {
        let Some(target) = vdir::collections(Kind::Calendars).into_iter().find(|c| !c.read_only && c.takes("VEVENT") && format!("{}/{}", c.account, c.id) == *list) else { return Err("batch-left-no-events-there".into()) };
        if path.parent() != Some(target.dir.as_path()) {
            let name = path.file_name().map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}.ics", vdir::new_name())));
            change.based.push((path.to_path_buf(), before.to_string()));
            change.moved.push((path.to_path_buf(), target.dir.join(name), text));
            return Ok(Some(change));
        }
    }
    if text != before {
        change.based.push((path.to_path_buf(), before.to_string()));
        change.written.push((path.to_path_buf(), text));
        return Ok(Some(change));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(dir: &Path, uid: &str, summary: &str, extra: &str) -> PathBuf {
        let path = dir.join(format!("{uid}.ics"));
        vdir::write_item(&path, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20991020T100000Z\r\nDTSTART:20991029T130000Z\r\nDTEND:20991029T133000Z\r\nSUMMARY:{summary}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
        path
    }

    /// One act over tasks and events: a project given to each that may take
    /// it, a meeting with others and a list you only read left out with why;
    /// one Undo puts every file back. A day for a repeating event is left out
    /// (from its card); a kind for an event too; a task's date asked keeps its hour.
    #[test]
    fn a_batch_changes_what_it_may_and_says_what_it_left() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "batch-calendar", None, &["VEVENT"]).unwrap();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "batch-list", None, &["VTODO"]).unwrap();
        let dentist = event(&calendar.dir, "batch-dentist", "Dentist", "");
        let meeting = event(&calendar.dir, "batch-meeting", "Team meeting", "ORGANIZER:mailto:camille@example.org\r\nATTENDEE:mailto:sam@example.org\r\n");
        let yoga = event(&calendar.dir, "batch-yoga", "Yoga", "RRULE:FREQ=WEEKLY\r\n");
        let form = list.dir.join("batch-form.ics");
        vdir::write_item(&form, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:batch-form\r\nDTSTAMP:20991020T100000Z\r\nSUMMARY:Fill the form\r\nDUE;VALUE=DATE-TIME:20991112T170000\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let shared = Shared::default();
        let thing = |kind: &str, path: &Path, uid: &str| Thing { thing: kind.into(), key: path.display().to_string(), uid: uid.into() };
        let things = [thing("event", &dentist, "batch-dentist"), thing("event", &meeting, "batch-meeting"), thing("task", &form, "batch-form")];
        let before: Vec<String> = [&dentist, &meeting, &form].iter().map(|p| std::fs::read_to_string(p).unwrap()).collect();
        let plan = planned(&shared, &things, &Asked { project: Some("home".into()), ..Asked::default() });
        assert_eq!(plan.left.iter().map(|l| (l.title.as_str(), l.why.clone())).collect::<Vec<_>>(), [("Team meeting", tr().text("batch-left-meeting", None))], "the meeting left, with why");
        assert_eq!((plan.count, plan.written.written.len()), (2, 2));
        let files = plan.written.write().unwrap();
        let task = sioul_core::tasks::task_of_text(&std::fs::read_to_string(&form).unwrap(), &sioul_core::zone::current()).unwrap();
        assert_eq!(task.projects, ["home"]);
        let zone = sioul_core::zone::current();
        assert_eq!(agenda::event_ref(&std::fs::read_to_string(&dentist).unwrap(), "d", &zone).unwrap().projects, ["home"]);
        assert_eq!(std::fs::read_to_string(&meeting).unwrap(), before[1], "never written");
        assert!(sioul_core::agentwrites::Said { at: 0, line: String::new(), files }.put_back(), "one Undo");
        let after: Vec<String> = [&dentist, &meeting, &form].iter().map(|p| std::fs::read_to_string(p).unwrap()).collect();
        assert_eq!(after, before, "every file back");
        // A day: the task's date asked keeps its hour; the repeating event is left out, from its card.
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        let things = [thing("event", &yoga, "batch-yoga"), thing("task", &form, "batch-form")];
        let plan = planned(&shared, &things, &Asked { date: Some("2099-11-20".into()), ..Asked::default() });
        assert_eq!(plan.left.iter().map(|l| l.why.clone()).collect::<Vec<_>>(), [tr().text("batch-left-repeats", None)]);
        plan.written.write().unwrap();
        let task = sioul_core::tasks::task_of_text(&std::fs::read_to_string(&form).unwrap(), &zone).unwrap();
        assert_eq!(task.due, "2099-11-20T17:00");
        // A kind given to an event: left out, said.
        let plan = planned(&shared, &[thing("event", &dentist, "batch-dentist")], &Asked { kind: Some("call".into()), ..Asked::default() });
        assert_eq!((plan.count, plan.left.len()), (0, 1));
        // « Domaine » (M3): « Ménage » given to the task, its own; an event left out, said; « none » gives it back.
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        let plan = planned(&shared, &[thing("task", &form, "batch-form"), thing("event", &dentist, "batch-dentist")], &Asked { area: Some("household".into()), ..Asked::default() });
        assert_eq!((plan.count, plan.left.iter().map(|l| l.why.clone()).collect::<Vec<_>>()), (1, vec![tr().text("batch-left-event-area", None)]));
        plan.written.write().unwrap();
        assert_eq!(sioul_core::tasks::task_of_text(&std::fs::read_to_string(&form).unwrap(), &zone).unwrap().area, "household");
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        planned(&shared, &[thing("task", &form, "batch-form")], &Asked { area: Some(sioul_core::thingsearch::NONE.into()), ..Asked::default() }).written.write().unwrap();
        assert_eq!(sioul_core::tasks::task_of_text(&std::fs::read_to_string(&form).unwrap(), &zone).unwrap().area, "");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A word for tasks: 1, no line or 9 in the file, another program's number kept when it says
    /// that word already, a step's « Normal » written when its bigger task says another; an event
    /// left out, said; one Undo puts the files back.
    #[test]
    fn a_batch_says_how_important_tasks_are() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "batch-word-calendar", None, &["VEVENT"]).unwrap();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "batch-word-list", None, &["VTODO"]).unwrap();
        let dentist = event(&calendar.dir, "batch-word-dentist", "Dentist", "");
        let task = |uid: &str, lines: &str| {
            let path = list.dir.join(format!("{uid}.ics"));
            vdir::write_item(&path, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20991020T100000Z\r\nSUMMARY:{uid}\r\n{lines}END:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
            path
        };
        let plain = task("batch-word-plain", "");
        let high = task("batch-word-high", "PRIORITY:3\r\n");
        let step = task("batch-word-step", "RELATED-TO;RELTYPE=PARENT:batch-word-high\r\n");
        let texts = || [&plain, &high, &step].map(|p| std::fs::read_to_string(p).unwrap());
        let before = texts();
        let shared = Shared::default();
        let thing = |kind: &str, path: &Path, uid: &str| Thing { thing: kind.into(), key: path.display().to_string(), uid: uid.into() };
        let things = [thing("task", &plain, "batch-word-plain"), thing("task", &high, "batch-word-high"), thing("event", &dentist, "batch-word-dentist")];
        let asked = |word: &str| Asked { importance: Some(word.into()), ..Asked::default() };
        let number = |path: &Path| std::fs::read_to_string(path).unwrap().lines().find_map(|l| l.strip_prefix("PRIORITY:").map(str::to_string));
        let plan = planned(&shared, &things, &asked("important"));
        assert_eq!(plan.left.iter().map(|l| l.why.clone()).collect::<Vec<_>>(), [tr().text("batch-left-event-importance", None)]);
        let files = plan.written.write().unwrap();
        assert_eq!((number(&plain).as_deref(), number(&high).as_deref()), (Some("1"), Some("3")));
        assert!(sioul_core::agentwrites::Said { at: 0, line: String::new(), files }.put_back(), "one Undo");
        assert_eq!(texts(), before, "every file back");
        for (word, path, uid, held) in [("normal", &step, "batch-word-step", Some("5")), ("can-wait", &high, "batch-word-high", Some("9")), ("normal", &high, "batch-word-high", None)] {
            if let Ok(mut cache) = shared.loaded.lock() {
                *cache = None;
            }
            planned(&shared, &[thing("task", path, uid)], &asked(word)).written.write().unwrap();
            assert_eq!(number(path).as_deref(), held, "{word}: {uid}");
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A task written between the batch's read and its write (a sync, the
    /// phone, a tick): nothing is written, the other write kept; the merge
    /// carries every text the act was made from, so two tasks guard both
    /// (review 101 R101-9).
    #[test]
    fn a_batch_never_writes_over_a_change_made_since_it_read() {
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "batch-since-list", None, &["VTODO"]).unwrap();
        let task = |uid: &str, summary: &str| {
            let path = list.dir.join(format!("{uid}.ics"));
            vdir::write_item(&path, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20991020T100000Z\r\nSUMMARY:{summary}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
            path
        };
        let form = task("batch-since-form", "Fill the form");
        let call = task("batch-since-call", "Call the bank");
        let shared = Shared::default();
        let thing = |path: &Path, uid: &str| Thing { thing: "task".into(), key: path.display().to_string(), uid: uid.into() };
        let plan = planned(&shared, &[thing(&form, "batch-since-form"), thing(&call, "batch-since-call")], &Asked { project: Some("home".into()), ..Asked::default() });
        assert_eq!(plan.count, 2);
        assert_eq!(plan.written.based.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(), [form.clone(), call.clone()], "both texts carried by the merge");
        // Another device's change lands before the write.
        let theirs = std::fs::read_to_string(&call).unwrap().replace("Call the bank", "Call the bank at nine");
        vdir::write_item(&call, &theirs).unwrap();
        let theirs = std::fs::read_to_string(&call).unwrap();
        let form_before = std::fs::read_to_string(&form).unwrap();
        assert_eq!(plan.written.write().err().as_deref(), Some(sioul_core::composed::CHANGED_SINCE));
        assert_eq!(std::fs::read_to_string(&call).unwrap(), theirs, "the other write kept");
        assert_eq!(std::fs::read_to_string(&form).unwrap(), form_before, "nothing written, not even the task nobody touched");
        // Read again, the act goes through.
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        let plan = planned(&shared, &[thing(&form, "batch-since-form"), thing(&call, "batch-since-call")], &Asked { project: Some("home".into()), ..Asked::default() });
        plan.written.write().unwrap();
        let zone = sioul_core::zone::current();
        let call_now = sioul_core::tasks::task_of_text(&std::fs::read_to_string(&call).unwrap(), &zone).unwrap();
        assert_eq!((call_now.title.as_str(), call_now.projects.clone()), ("Call the bank at nine", vec!["home".to_string()]));
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The lists read a while ago, their copy kept (`work::loaded`), then a
    /// task renamed and its notes changed by an agent or another device: the
    /// batch makes its change from the file read at the press, so that the
    /// other change stays and the project asked is added (review R103e-6).
    #[test]
    fn a_batch_keeps_a_change_made_since_the_lists_were_read() {
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "batch-fresh-list", None, &["VTODO"]).unwrap();
        let path = list.dir.join("batch-fresh-call.ics");
        vdir::write_item(&path, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:batch-fresh-call\r\nDTSTAMP:20991020T100000Z\r\nSUMMARY:Call the bank\r\nDESCRIPTION:Ask for the form\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let shared = Shared::default();
        let read = crate::work::loaded(&shared);
        assert!(read.tasks.iter().any(|t| t.uid == "batch-fresh-call" && t.title == "Call the bank"), "the lists' copy");
        let theirs = std::fs::read_to_string(&path).unwrap().replace("Call the bank", "Call the bank at nine").replace("Ask for the form", "Ask for the blue form");
        vdir::write_item(&path, &theirs).unwrap();
        let thing = Thing { thing: "task".into(), key: path.display().to_string(), uid: "batch-fresh-call".into() };
        let plan = planned(&shared, &[thing], &Asked { project: Some("home".into()), ..Asked::default() });
        assert_eq!(plan.count, 1);
        plan.written.write().unwrap();
        let now = sioul_core::tasks::task_of_text(&std::fs::read_to_string(&path).unwrap(), &sioul_core::zone::current()).unwrap();
        assert_eq!((now.title.as_str(), now.notes.as_str(), now.projects.clone()), ("Call the bank at nine", "Ask for the blue form", vec!["home".to_string()]), "the other change kept, the project added");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A task's date asked moved keeps its hour; "" takes it away.
    #[test]
    fn a_date_asked_moves_with_its_hour() {
        assert_eq!(due_on("2026-11-12T17:00", "2026-11-20"), "2026-11-20T17:00");
        assert_eq!(due_on("2026-11-12", "2026-11-20"), "2026-11-20");
        assert_eq!(due_on("", "2026-11-20"), "2026-11-20");
        assert_eq!(due_on("2026-11-12", ""), "");
    }
}
