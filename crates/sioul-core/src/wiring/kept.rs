// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The actions on what you keep (docs/rules.md, "What you keep"), each a
//! callback its declaration names (`declare::ActionDecl::run`) and its Undo
//! (`declare::ActionDecl::back`):
//!
//! - on a task: set its date asked, give it a tag, move it to a list, add a
//!   step, set it aside; on the task that triggered the rule, else on the
//!   tasks tied to what did (`links.toml`); after a turn skipped (phase 13),
//!   skip the turns that waited for it and free what it waited for, each
//!   finding its own tasks by their waits (`turns`);
//! - on an appointment: make one, move it, give it a category; never a
//!   meeting with guests, never in a calendar you may only read (the vdir's
//!   one door refuses them besides, `agenda::guard`);
//! - on a note: a tag, in its front matter alone, never its text;
//! - on a card: add it to a group; never made, merged, renamed nor removed;
//! - "Tie it to…": the object tied to a project or a card, named or found
//!   from it; a note's tie in its front matter.
//!
//! Each change is recorded with what it replaced (`acts::Act::was`) and its
//! file's digest as the rule left it: Undo puts it back only while the file
//! is still so, and leaves what you changed since.

use crate::agentwrites::FileChange;
use crate::links::{self, Edge};
use crate::tasks::{Status, Task, TaskEdit};
use crate::vdir::{Collection, Kind};
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Undoing, untie};
use crate::wiring::engine::{self, Engine, digest};
use crate::wiring::objects;
use crate::wiring::store::Param;

#[allow(unused_imports)]
use crate::files::Probe as _;

/// How "Tie it to…" ties the object to what it names (`links.toml`).
pub const TIED: &str = "tied";

/// A parameter's words: fixed, or taken from the object ("its project").
pub(crate) fn param(c: &Call, key: &str) -> Option<String> {
    match c.rule.then.with.get(key)? {
        Param::From { from } => c.subject.field(from).into_iter().next(),
        given => given.text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
    }
}

/// A number parameter.
fn number(c: &Call, key: &str) -> Option<i64> {
    match c.rule.then.with.get(key)? {
        Param::Number(n) => Some(*n),
        Param::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

/// The objects of `kind` an action acts on: the one that triggered the rule
/// when it is of that kind, else those tied to it.
fn targets(c: &Call, kind: links::Kind) -> Vec<String> {
    let object = objects::base_of(&c.base.object).to_string();
    if links::kind_of(&object) == kind {
        return vec![object];
    }
    c.work.tied_of(&object, kind)
}

/// The instant the event happened, in this device's zone.
fn stamp(e: &Engine, c: &Call) -> jiff::Zoned {
    e.stamp(c.at)
}

// ---------------------------------------------------------------- tasks

/// A task's file by its UID, in any list this device has, named by its UID
/// or not (`Engine::task_path`).
pub(crate) fn task_here(e: &Engine, uid: &str) -> Option<(Collection, std::path::PathBuf)> {
    e.task_path(uid)
}

/// Each task the action acts on, changed by `change` (its text and the
/// task read from it, giving its new text and what it replaced; none: it
/// holds already), written and recorded as `act`. Every task is read and
/// changed before any is written: a refusal on one (a list you may only
/// read) leaves them all as they were, never some written and none recorded.
fn edit_tasks(e: &Engine, c: &mut Call, act: &str, change: &dyn Fn(&str, &Task, &jiff::Zoned) -> Result<Option<(String, String)>, &'static str>) -> Result<Vec<Doing>, &'static str> {
    let uids: Vec<String> = targets(c, links::Kind::Task).iter().map(|t| links::id_of(t)).collect();
    if uids.is_empty() {
        return Err("rules-refused-no-task");
    }
    let now = stamp(e, c);
    let mut planned = Vec::new();
    for uid in uids {
        let Some((list, path)) = task_here(e, &uid) else { continue };
        if list.read_only {
            return Err("rules-refused-read-only");
        }
        let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
        let Some(task) = crate::tasks::task_of_text(&text, &e.zone) else { continue };
        // Health's errand: never a rule's to change (objects.md §2).
        if crate::health::is_errand(&task, &objects::recorded_errands()) {
            continue;
        }
        let changed = change(&text, &task, &now)?;
        planned.push((uid, format!("{}/{}", list.account, list.id), path, text, changed));
    }
    let mut doings = Vec::new();
    for (uid, list_id, path, text, changed) in planned {
        let result = links::task_uri(&uid);
        match changed {
            None => doings.push(Doing { act: Act { act: act.into(), result, wrote: false, list: list_id, ..c.base.clone() }, ..Doing::default() }),
            Some((after, was)) => {
                if c.mode != Mode::Preview {
                    crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
                }
                let act = Act { act: act.into(), result, wrote: true, list: list_id, digest: digest(after.as_bytes()), was, ..c.base.clone() };
                doings.push(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() });
            }
        }
    }
    Ok(doings)
}

/// Set its date asked: the given number of working days after the moment
/// the rule's event happened.
pub fn run_set_date(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    // Its appointment's day: what follows an appointment moved follows it (phase 12).
    if c.rule.then.with.contains_key("day") {
        return follow_appointment(e, c);
    }
    let days = u32::try_from(number(c, "days").ok_or("rules-problem-param")?.max(0)).unwrap_or(0);
    let due = e.workdays.date_asked(stamp(e, c).date(), days).to_string();
    let zone = e.zone.clone();
    edit_tasks(e, c, "dated", &|text, task, now| {
        if task.due.get(..10) == Some(due.as_str()) {
            return Ok(None);
        }
        let edit = TaskEdit { due: due.clone(), ..TaskEdit::of(task) };
        crate::tasks::apply(text, &edit, &zone, now).map(|after| Some((after, task.due.clone()))).map_err(|_| "rules-refused-write")
    })
}

/// Give it a tag (a category), once.
pub fn run_tag_task(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tag = param(c, "tag").ok_or("rules-problem-param")?;
    let zone = e.zone.clone();
    edit_tasks(e, c, "tagged", &|text, task, now| {
        if task.categories.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            return Ok(None);
        }
        let mut edit = TaskEdit::of(task);
        edit.categories.push(tag.clone());
        crate::tasks::apply(text, &edit, &zone, now).map(|after| Some((after, tag.clone()))).map_err(|_| "rules-refused-write")
    })
}

/// « Seulement quand c'est ouvert » ticked (phase 18, places §7, preset
/// `place-hours-followed`): the task follows the hours of the card it now
/// follows (`opening::card_followed`). Ticked already: nothing written. An
/// untick by the person holds: the preset acts once per card followed.
pub fn run_follow_hours(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let zone = e.zone.clone();
    edit_tasks(e, c, "hours-followed", &|text, task, now| {
        if task.office_hours || !task.status.is_open() {
            return Ok(None);
        }
        let edit = TaskEdit { office_hours: true, ..TaskEdit::of(task) };
        crate::tasks::apply(text, &edit, &zone, now).map(|after| Some((after, String::new()))).map_err(|_| "rules-refused-write")
    })
}

/// « Non négociable » set on a task tied « Avant » an appointment (phase 29,
/// preset `preparation-firm`), by `pairs::made_firm`: nothing written on one
/// marked already, nor on one whose mark the rule set was taken off. Never on
/// a task a rule made from a message (the owner's yes of 31 December 2026):
/// whoever writes to you decides nothing of what cannot wait.
pub fn run_mark_firm(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let me = objects::base_of(&c.base.object).to_string();
    if c.work.ties.links.iter().chain(&c.work.new_ties).any(|tie| tie.how == engine::MADE && tie.from == me && links::kind_of(&tie.to) == links::Kind::Mail) {
        return Ok(Vec::new());
    }
    edit_tasks(e, c, "firm", &|text, task, now| {
        if !task.status.is_open() || task.after || crate::pairs::appointment_of(task).is_none() {
            return Ok(None);
        }
        crate::pairs::made_firm(text, task, now).map(|after| after.map(|text| (text, String::new()))).map_err(|_| "rules-refused-write")
    })
}

/// The mark the rule set taken off with the tie (phase 29, preset
/// `preparation-unfirm`), by `pairs::firm_given_up`: a mark of the person's stays.
pub fn run_unmark_firm(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    edit_tasks(e, c, "unfirm", &|text, task, now| {
        if crate::pairs::appointment_of(task).is_some() && !task.after {
            return Ok(None);
        }
        crate::pairs::firm_given_up(text, task, now).map(|after| after.map(|text| (text, String::new()))).map_err(|_| "rules-refused-write")
    })
}

/// A task's status by its id ("needs-action", "in-process"), as `declare::TASK_STATUSES` names them.
fn status_id(status: Status) -> &'static str {
    match status {
        Status::NeedsAction => "needs-action",
        Status::InProcess => "in-process",
        Status::Completed => "completed",
        Status::Cancelled => "cancelled",
    }
}

/// Set its status (phase 24; preset B.16 `timer-marks-started`: its timer
/// started, a task to do goes among those started): « To do » or
/// « Started », on a task still open; one done or set aside is left as it is
/// (they have their own acts), as is one in that status already. A task in a
/// list you may only read is timed all the same and left as it is: recorded,
/// nothing written, nothing said (as the window's Start did before).
pub fn run_set_status(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let wanted = param(c, "status").ok_or("rules-problem-param")?;
    let status = crate::wiring::declare::TASK_STATUSES.iter().find(|s| s.id == wanted).and_then(|s| Status::of_id(s.id)).ok_or("rules-problem-param")?;
    let uids: Vec<String> = targets(c, links::Kind::Task).iter().map(|t| links::id_of(t)).collect();
    if !uids.is_empty() && uids.iter().all(|uid| task_here(e, uid).is_some_and(|(list, _)| list.read_only)) {
        return Ok(uids.iter().map(|uid| Doing { act: Act { act: "status-set".into(), result: links::task_uri(uid), wrote: false, ..c.base.clone() }, ..Doing::default() }).collect());
    }
    let zone = e.zone.clone();
    edit_tasks(e, c, "status-set", &|text, task, now| {
        if task.status == status || !task.status.is_open() {
            return Ok(None);
        }
        crate::tasks::set_status(text, status, &zone, now).map(|after| Some((after, status_id(task.status).to_string()))).map_err(|_| "rules-refused-write")
    })
}

/// Set it aside (dropped, kept in the done list to bring back), when no step of it is still open.
pub fn run_set_aside(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let zone = e.zone.clone();
    for uid in targets(c, links::Kind::Task).iter().map(|t| links::id_of(t)) {
        if let Some(task) = task_here(e, &uid).and_then(|(_, p)| crate::files::read_to_string(&p).ok()).and_then(|t| crate::tasks::task_of_text(&t, &zone))
            && matches!(task.status, Status::NeedsAction | Status::InProcess)
            && e.open_steps_or_waits(&uid, &task)
        {
            return Err("rules-refused-open-steps");
        }
    }
    edit_tasks(e, c, "aside", &|text, task, now| {
        if !matches!(task.status, Status::NeedsAction | Status::InProcess) {
            return Ok(None);
        }
        crate::tasks::set_status(text, Status::Cancelled, &zone, now).map(|after| Some((after, format!("{:?}", task.status)))).map_err(|_| "rules-refused-write")
    })
}

/// Move it to another task list: its file written there and taken out of the one it was in.
pub fn run_move_to_list(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let named = param(c, "list").ok_or("rules-problem-param")?;
    let to = (e.find_list)(&named).ok_or("rules-refused-no-list")?;
    if to.read_only {
        return Err("rules-refused-read-only");
    }
    let uids: Vec<String> = targets(c, links::Kind::Task).iter().map(|t| links::id_of(t)).collect();
    if uids.is_empty() {
        return Err("rules-refused-no-task");
    }
    // Every list checked before any task moves: a refusal leaves them all where they were.
    if uids.iter().filter_map(|uid| task_here(e, uid)).any(|(from, _)| from.read_only && format!("{}/{}", from.account, from.id) != named) {
        return Err("rules-refused-read-only");
    }
    let mut doings = Vec::new();
    for uid in uids {
        let Some((from, path)) = task_here(e, &uid) else { continue };
        let result = links::task_uri(&uid);
        let from_id = format!("{}/{}", from.account, from.id);
        if from_id == named {
            doings.push(Doing { act: Act { act: "listed".into(), result, list: named.clone(), ..c.base.clone() }, ..Doing::default() });
            continue;
        }
        if from.read_only {
            return Err("rules-refused-read-only");
        }
        let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
        let target = to.dir.join(path.file_name().unwrap_or_default());
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&target, &text).map_err(|_| "rules-refused-write")?;
            crate::vdir::remove_item(&path).map_err(|_| "rules-refused-write")?;
        }
        let act = Act { act: "listed".into(), result, wrote: true, list: named.clone(), digest: digest(text.as_bytes()), was: from_id, ..c.base.clone() };
        doings.push(Doing { act, files: vec![FileChange { path, before: Some(text.clone()), after: None }, FileChange { path: target, before: None, after: Some(text) }], ..Doing::default() });
    }
    Ok(doings)
}

/// Add a step to it: a task of its own in the same list, its parent the
/// task, its UID from the rule and the object (once on every device), tied
/// to what triggered the rule as made.
pub fn run_add_step(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let title = param(c, "title").map(|t| crate::masking::text(&t)).ok_or("rules-problem-param")?;
    let parents: Vec<String> = targets(c, links::Kind::Task).iter().map(|t| links::id_of(t)).collect();
    let Some((list, _)) = parents.first().and_then(|p| task_here(e, p)) else { return Err("rules-refused-no-task") };
    if list.read_only {
        return Err("rules-refused-read-only");
    }
    let parent = parents[0].clone();
    let object = objects::base_of(&c.base.object).to_string();
    let uid = engine::task_uid(&c.rule.id, &c.base.object);
    let task = links::task_uri(&uid);
    let path = list.dir.join(format!("{uid}.ics"));
    let found = (e.known)(&uid) || path.present();
    let stamp = stamp(e, c);
    let mut doing = Doing { act: Act { act: "step".into(), result: task.clone(), wrote: !found, list: format!("{}/{}", list.account, list.id), ..c.base.clone() }, ..Doing::default() };
    if !found {
        let edit = TaskEdit { title, parent, ..TaskEdit::default() };
        let text = crate::tasks::new_task(&edit, &uid, &e.zone, &stamp)
            .and_then(|text| crate::tasks::add_lines(&text, &[format!("{}:{}", engine::RULE, crate::lines::escape(&c.rule.id))], &stamp))
            .map_err(|_| "rules-refused-write")?;
        doing.act.digest = digest(text.as_bytes());
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &text).map_err(|_| "rules-refused-write")?;
        }
        doing.files.push(FileChange { path, before: None, after: Some(text) });
        if object != links::task_uri(&parents[0]) {
            doing.ties.push(Edge { from: task, to: object, how: engine::MADE.into() });
        }
    }
    Ok(vec![doing])
}

/// A change a rule made to a task, put back while its file is as the rule
/// left it: its date asked as it was, its tag taken off, opened again.
pub fn back_task_edit(act: &Act, u: &Undoing) -> Result<bool, String> {
    // What followed an appointment moved is put back by the status line's Undo (its files as they were),
    // not from the rule's history: an old date would be followed again at its next move, and moving the
    // appointment back brings what follows it back with it.
    if act.act == "followed" {
        return Err("rules-act-no-undo".into());
    }
    let uid = links::id_of(&act.result);
    let Some(path) = engine::task_file(&uid, &act.list, u.find_list, u.all_lists) else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let zone = crate::zone::current();
    let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let task = crate::tasks::task_of_text(&text, &zone).ok_or("no task")?;
    let back = match act.act.as_str() {
        "dated" => crate::tasks::apply(&text, &TaskEdit { due: act.was.clone(), ..TaskEdit::of(&task) }, &zone, &now)?,
        "tagged" => {
            let mut edit = TaskEdit::of(&task);
            edit.categories.retain(|t| !t.eq_ignore_ascii_case(&act.was));
            crate::tasks::apply(&text, &edit, &zone, &now)?
        }
        "aside" => crate::tasks::set_status(&text, if act.was == "InProcess" { Status::InProcess } else { Status::NeedsAction }, &zone, &now)?,
        "hours-followed" => crate::tasks::apply(&text, &TaskEdit { office_hours: false, ..TaskEdit::of(&task) }, &zone, &now)?,
        // The mark taken off, the rule's own line kept: it never sets it again (phase 29).
        "firm" => crate::tasks::apply(&text, &TaskEdit { non_negotiable: false, ..TaskEdit::of(&task) }, &zone, &now)?,
        // The status it had before the rule set it (phase 24), while still open.
        "status-set" => crate::tasks::set_status(&text, Status::of_id(&act.was).filter(|s| s.is_open()).unwrap_or(Status::NeedsAction), &zone, &now)?,
        // The list to bring's notes as they were before the rule kept it up (phase 21).
        "bring-listed" => crate::tasks::apply(&text, &TaskEdit { notes: act.was.clone(), ..TaskEdit::of(&task) }, &zone, &now)?,
        _ => return Ok(true),
    };
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

/// A task a rule moved to another list: back in the list it was in, while it is as the rule left it.
pub fn back_task_moved(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some(path) = engine::task_file(&uid, &act.list, u.find_list, u.all_lists) else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let Some(list) = (u.find_list)(&act.was) else { return Ok(false) };
    crate::vdir::write_item(&list.dir.join(path.file_name().unwrap_or_default()), &text)?;
    crate::vdir::remove_item(&path)?;
    Ok(true)
}

// ---------------------------------------------------------------- what follows an appointment (phase 12)

/// Every task of the lists this device has, as its writers read them.
pub(crate) fn every_task(e: &Engine) -> Vec<Task> {
    (e.all_lists)().iter().flat_map(|l| l.items().into_iter().filter_map(|p| crate::tasks::read(&p, l, &e.zone)).collect::<Vec<_>>()).collect()
}

/// The list ("account/id") whose folder holds `path`.
fn list_of(e: &Engine, path: &std::path::Path) -> String {
    (e.all_lists)().into_iter().find(|l| Some(l.dir.as_path()) == path.parent()).map(|l| format!("{}/{}", l.account, l.id)).unwrap_or_default()
}

/// The calendars that can hold an appointment of `list` ("account/id") and
/// the time blocks of what prepares it (`blocks::calendars`): what D.1 reads,
/// rather than every calendar of every year (review of bindings-1, L1).
fn appointment_calendars(e: &Engine, list: &str) -> Vec<Collection> {
    let chosen = e.config.tasks.blocks.clone().unwrap_or_default();
    let blocks = crate::blocks::calendars(&chosen);
    crate::vdir::collections(Kind::Calendars).into_iter().filter(|c| format!("{}/{}", c.account, c.id) == list || blocks.iter().any(|b| b.dir == c.dir)).collect()
}

/// What prepared an appointment over, set aside (preset D.1): its open
/// steps that came before it, its task closed once none is left, by the
/// pairing's own rules (`pairs::closing_where`, for this appointment alone),
/// stamped with its end: the same bytes on every device and in an older
/// Sioul's module. Nothing here prepares it (its list not on this device, or
/// not pulled yet): nothing recorded, so that a device that has it acts
/// (review of bindings-1, M4). Its calendar or a step's list not read whole
/// since its end (`moves::Pull`, this device's own lists as the sharing last
/// exchanged them, `Engine::local_pull`: M3): nothing written, the act waits
/// whole and is tried again (`rules-refused-not-yet`: M2). Each task written
/// is an act `prepared`.
pub fn run_set_aside_preparation(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "event").ok_or("rules-problem-pair")?;
    let uid = links::id_of(&item.address);
    let tasks = every_task(e);
    if !tasks.iter().any(|t| crate::pairs::appointment_of(t).as_deref() == Some(uid.as_str())) {
        return Ok(Vec::new());
    }
    let mut events = crate::agenda::event_refs_of(&appointment_calendars(e, &item.list));
    if !events.iter().any(|ev| ev.uid == uid) {
        events = crate::agenda::event_refs();
    }
    let (change, waiting) = crate::pairs::closing_where(&tasks, &events, i64::MIN, &e.now, e.local_pull, &|u, _| u == uid, &|_| false);
    if waiting.contains(&uid) {
        return Err("rules-refused-not-yet");
    }
    if change.written.is_empty() {
        return Ok(vec![Doing { act: Act { act: "prepared".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() }]);
    }
    write_prepared(e, c, "prepared", change.written)
}

/// The tasks that prepare an appointment, each written as `written` says and
/// recorded as an act `act` with the state it had.
fn write_prepared(e: &Engine<'_>, c: &mut Call<'_, '_>, act: &str, written: Vec<(std::path::PathBuf, String)>) -> Result<Vec<Doing>, &'static str> {
    // Every file read before any is written: one that no longer reads leaves them all as they were.
    let mut planned = Vec::new();
    for (path, after) in written {
        let before = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
        let task = crate::tasks::task_of_text(&before, &e.zone).ok_or("rules-refused-no-task")?;
        planned.push((path, before, after, task));
    }
    let mut doings = Vec::new();
    for (path, before, after, task) in planned {
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
        }
        let act = Act { act: act.into(), result: links::task_uri(&task.uid), wrote: true, list: list_of(e, &path), digest: digest(after.as_bytes()), was: format!("{:?}", task.status), ..c.base.clone() };
        doings.push(Doing { act, files: vec![FileChange { path, before: Some(before), after: Some(after) }], ..Doing::default() });
    }
    Ok(doings)
}

/// The appointment a rule is told of, as its file says it now, when a task
/// of this device's lists is tied to it (`tied`); and the events read.
fn appointment_told(e: &Engine<'_>, c: &Call<'_, '_>, tied: impl Fn(&str) -> bool) -> Result<Option<(crate::agenda::EventRef, Vec<crate::agenda::EventRef>)>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "event").ok_or("rules-problem-pair")?;
    let uid = links::id_of(&item.address);
    if !tied(&uid) {
        return Ok(None);
    }
    let mut events = crate::agenda::event_refs_of(&appointment_calendars(e, &item.list));
    if !events.iter().any(|ev| ev.uid == uid) {
        events = crate::agenda::event_refs();
    }
    // The copy the rule was told of, when several calendars hold it (`objects::one_of_each`).
    let told = events.iter().find(|ev| ev.uid == uid && ev.key == item.source).or_else(|| events.iter().find(|ev| ev.uid == uid)).cloned();
    Ok(told.map(|event| (event, events)))
}

/// The times out of the series a rule is told of, in every copy of it (`objects::times_out_of`).
fn times_out_told(c: &Call<'_, '_>, event: &crate::agenda::EventRef, zone: &jiff::tz::TimeZone) -> Option<Vec<String>> {
    let copies = c.subject.item().map(|i| i.copies.clone()).unwrap_or_default();
    objects::times_out_of(&objects::Item { source: event.key.clone(), copies, ..Default::default() }, zone)
}

/// What prepares an appointment, cancelled with it (preset D.8, phase 28):
/// `pairs::cancelling`, stamped with the appointment's own stamp of that
/// change, else the moment the act keeps. Nothing prepares it on this device:
/// nothing recorded. A list not read whole since: the act waits and is tried
/// again, nothing written; tried again with nothing left to do (it stands
/// again), it is recorded, so that it ends there. Each task written is an act
/// `unprepared`, its Undo the one of an appointment over (`back_prepared`).
pub fn run_cancel_preparation(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tasks = every_task(e);
    let object = c.base.object.clone();
    let rid = objects::time_cancelled(&object);
    let told = appointment_told(e, c, |_| tasks.iter().any(|t| t.status.is_open()))?.map(|(event, _)| event);
    let event = match (told, c.subject.item()) {
        (Some(event), _) => event,
        // Gone from its calendar (`objects::Gone`): as this device kept it.
        (None, Some(item)) if item.cancelled && item.source.is_empty() && tasks.iter().any(|t| t.status.is_open()) => {
            crate::agenda::EventRef { uid: links::id_of(&item.address), summary: item.title.clone(), start: item.start, end: item.end, recurring: item.recurring, cancelled: true, ..Default::default() }
        }
        _ => return Ok(Vec::new()),
    };
    // One time of it, put back in the series since: nothing left to cancel.
    let out = || times_out_told(c, &event, &e.zone);
    let stands = rid.is_some_and(|rid| out().is_some_and(|out| !out.iter().any(|o| o == rid)));
    let now = e.now.timestamp().as_second();
    let at = match objects::change_stamp(event.modified, now) {
        stamp if stamp == event.modified => stamp,
        _ => c.at.unwrap_or(now),
    };
    let (written, waiting) = if stands { (Vec::new(), false) } else { crate::pairs::cancelling_time(&tasks, &event, rid, at, &e.now, e.local_pull) };
    if waiting {
        return Err("rules-refused-not-yet");
    }
    if written.is_empty() && c.mode == Mode::Retry {
        return Ok(vec![Doing { act: Act { act: "unprepared".into(), result: links::event_uri(&event.uid), ..c.base.clone() }, ..Doing::default() }]);
    }
    write_prepared(e, c, "unprepared", written)
}

/// What an appointment had set aside, open again now that it stands again
/// (preset D.9, phase 28), by the rule an appointment moved later follows
/// (`pairs::back_with`): the same bytes on every device. Nothing to
/// give back: nothing recorded. Each task written is an act
/// `prepared-again`, with no Undo of its own (`declare::NO_UNDO`).
pub fn run_restore_preparation(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tasks = every_task(e);
    let Some((event, events)) = appointment_told(e, c, |uid| tasks.iter().any(|t| t.set_aside == uid))? else { return Ok(Vec::new()) };
    let written = if event.recurring {
        let out = times_out_told(c, &event, &e.zone).ok_or("rules-refused-not-yet")?;
        crate::pairs::times_back(&tasks, &event, objects::time_cancelled(&c.base.object), &out, &e.now)
    } else {
        crate::pairs::back_with(&tasks, &events, &e.now, &event.uid)
    };
    write_prepared(e, c, "prepared-again", written)
}

/// What follows an appointment that moved (preset D.2): the open tasks
/// paired with it (their date asked, while it says the day the pairing
/// wrote), its journeys (legs), and what it had set aside once over, given
/// back when it now ends later, each by the pairing's own rules for that
/// appointment alone (`moves::upkeep_where`, `pairs::given_back_where`):
/// the same bytes as an older Sioul's module. Nothing follows it on this
/// device: nothing recorded (review of bindings-1, M4). A follower set for an
/// instant this device never saw waits for a pull of its calendar
/// (`moves::Seen`, this device's own, read and saved under its lock, which the
/// window's re-plan takes too: L5), or a write failed: what was written
/// stays (it reads as following at the next try), and the act waits and is
/// tried again until all of it follows (`rules-refused-not-yet`: M2). The
/// times of a repeating event stay the module's. Each file written is an act
/// `followed`, with no Undo of its own: moving the appointment back brings
/// what follows it back (`declare::NO_UNDO`).
fn follow_appointment(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "event").ok_or("rules-problem-pair")?;
    let uid = links::id_of(&item.address);
    let tasks = every_task(e);
    let events = crate::agenda::event_refs();
    let paired = |t: &Task| t.status.is_open() && t.occurrence.is_empty() && crate::pairs::appointment_of(t).as_deref() == Some(uid.as_str());
    let mut followers: Vec<std::path::PathBuf> = tasks.iter().filter(|t| paired(t)).map(|t| std::path::PathBuf::from(&t.key)).collect();
    followers.extend(events.iter().filter(|ev| ev.anchor.as_ref().is_some_and(|a| a.appointment == uid)).map(|ev| std::path::PathBuf::from(&ev.key)));
    followers.extend(tasks.iter().filter(|t| t.set_aside == uid).map(|t| std::path::PathBuf::from(&t.key)));
    if followers.is_empty() {
        return Ok(Vec::new());
    }
    let untouched = Doing { act: Act { act: "followed".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    if c.mode == Mode::Preview {
        return Ok(vec![Doing { act: Act { wrote: true, ..untouched.act }, ..Doing::default() }]);
    }
    let before: std::collections::BTreeMap<std::path::PathBuf, String> = followers.iter().filter_map(|p| crate::files::read_to_string(p).ok().map(|t| (p.clone(), t))).collect();
    // A memory of what this device saw, saved whole: without its lock it is written all the same.
    let (mut written, unsettled) = crate::filelock::with_lock_or_unlocked(&crate::moves::Seen::path(), || {
        let mut seen = crate::moves::Seen::load();
        let followed = crate::moves::upkeep_where(&tasks, &events, &mut seen, &e.now, e.local_pull, &|u| u == uid, false);
        let _ = seen.save();
        followed
    });
    let mut failed = false;
    for (path, text) in crate::pairs::given_back_where(&tasks, &events, &e.now, &|u| u == uid) {
        match crate::vdir::write_item(&path, &text) {
            Ok(()) => written.push(path),
            Err(_) => failed = true,
        }
    }
    if failed || unsettled.contains(&uid) {
        return Err("rules-refused-not-yet");
    }
    if written.is_empty() {
        return Ok(vec![untouched]);
    }
    let mut doings = Vec::new();
    for path in written {
        let Ok(after) = crate::files::read_to_string(&path) else { continue };
        let (result, list) = match crate::tasks::task_of_text(&after, &e.zone) {
            Some(task) => (links::task_uri(&task.uid), list_of(e, &path)),
            None => (crate::agenda::event_ref(&after, &path.display().to_string(), &e.zone).map(|ev| links::event_uri(&ev.uid)).unwrap_or_default(), String::new()),
        };
        let act = Act { act: "followed".into(), result, wrote: true, list, digest: digest(after.as_bytes()), ..c.base.clone() };
        doings.push(Doing { act, files: vec![FileChange { before: before.get(&path).cloned(), path, after: Some(after) }], ..Doing::default() });
    }
    Ok(doings)
}

/// The time blocks kept for a task done or set aside (presets B.6): each one
/// not begun at that moment taken out, one under way ended then (to the
/// minute, five at the least), one over left (`blocks::closing`), as the
/// window's Done did; the moment the task's own, as every device reads it
/// (its completion; set aside, its file's stamp of that change:
/// `blocks::closed_at`, review of bindings-1, L3), so that two devices write
/// the same bytes. No block of it on this device (its calendar not here, not
/// pulled yet): nothing recorded (M4). A block given a guest (a meeting with
/// others now), one that comes back, or in a calendar you may only read stays
/// as it is, and the others are freed (M7); a journey (leg) that is a step's
/// time and a whole day stay as they are, as the re-plan's `blocks::upkeep`
/// always left them. The times of a repeating task stay the window's.
pub fn run_end_blocks(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    use crate::blocks::Closing;
    let item = c.subject.item().filter(|i| i.kind == "task").ok_or("rules-problem-pair")?;
    let uid = links::id_of(&item.address);
    let now = e.now.timestamp().as_second();
    let at = if c.event == "is-done" { item.done.unwrap_or(now) } else { objects::change_stamp(item.modified, now) };
    let chosen = e.config.tasks.blocks.clone().unwrap_or_default();
    let blocks = crate::blocks::read(&crate::blocks::calendars(&chosen), at - 7 * 86_400, at + crate::blocks::AHEAD_DAYS * 86_400, &e.zone);
    let mut seen = std::collections::BTreeSet::new();
    let mine: Vec<crate::agenda::Occurrence> = blocks.into_iter().filter(|b| b.task == uid && !b.recurring && !b.all_day && b.anchor.is_none() && seen.insert(b.key.clone())).collect();
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let untouched = Doing { act: Act { act: "ended".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    // Every block planned before any is written.
    let mut planned = Vec::new();
    for block in mine.iter().filter(|b| !b.with_others && !b.read_only) {
        let path = std::path::PathBuf::from(&block.key);
        let before = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-event")?;
        match crate::blocks::closing(block.start, block.end, at) {
            Closing::Keep => {}
            Closing::Delete => planned.push((block.uid.clone(), path, before, None, block.start, block.end)),
            Closing::EndAt(end) => {
                let after = crate::blocks::ended(&before, end, &e.zone).map_err(|_| "rules-refused-write")?;
                planned.push((block.uid.clone(), path, before, Some(after), block.start, block.end));
            }
        }
    }
    if planned.is_empty() {
        return Ok(vec![untouched]);
    }
    let mut doings = Vec::new();
    for (block, path, before, after, start, end) in planned {
        if c.mode != Mode::Preview {
            match &after {
                Some(text) => crate::vdir::write_item(&path, text).map_err(|_| "rules-refused-write")?,
                None => crate::vdir::remove_item(&path).map_err(|_| "rules-refused-write")?,
            }
        }
        // Ended: its end as it was. Taken out: its times and its alarm, from which its Undo makes it again
        // (`back_ended`); the record keeps no copy of a block, nor its title.
        let was = match &after {
            Some(_) => end.to_string(),
            None => format!("{start}-{end}-{}", u8::from(before.contains(crate::blocks::ALARM_MARK))),
        };
        let act = Act {
            act: if after.is_some() { "ended" } else { "unblocked" }.into(),
            result: links::event_uri(&block),
            wrote: true,
            digest: after.as_deref().map(|t| digest(t.as_bytes())).unwrap_or_default(),
            was,
            list: calendar_of_file(&path),
            ..c.base.clone()
        };
        doings.push(Doing { act, files: vec![FileChange { path, before: Some(before), after }], ..Doing::default() });
    }
    Ok(doings)
}

/// The calendar ("account/id") whose folder holds `path`.
fn calendar_of_file(path: &std::path::Path) -> String {
    crate::vdir::collections(Kind::Calendars).into_iter().find(|c| Some(c.dir.as_path()) == path.parent()).map(|c| format!("{}/{}", c.account, c.id)).unwrap_or_default()
}

/// A block a rule ended, its end put back while it is as the rule left it;
/// one it took out, made again in its calendar with its times and its alarm,
/// while nothing stands under its name there and its task is here (review of
/// bindings-1, M5).
pub fn back_ended(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let calendars = crate::vdir::collections(Kind::Calendars);
    let named = |c: &&Collection| format!("{}/{}", c.account, c.id) == act.list;
    if act.act == "unblocked" {
        let Some(calendar) = calendars.iter().find(named) else { return Ok(false) };
        let path = calendar.dir.join(format!("{uid}.ics"));
        if path.present() {
            return Ok(false);
        }
        let mut times = act.was.splitn(3, '-').map(|n| n.parse::<i64>().ok());
        let (Some(Some(start)), Some(Some(end)), alarm) = (times.next(), times.next(), times.next().flatten()) else { return Err("no times".into()) };
        let task_uid = links::id_of(objects::base_of(&act.object));
        let Some(task_path) = engine::task_file(&task_uid, "", u.find_list, u.all_lists) else { return Ok(false) };
        let zone = crate::zone::current();
        let text = crate::files::read_to_string(&task_path).map_err(|e| format!("{}: {e}", task_path.display()))?;
        let task = crate::tasks::task_of_text(&text, &zone).ok_or("no task")?;
        let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone);
        crate::vdir::write_item(&path, &crate::blocks::new_block(&task, &uid, start, end, alarm == Some(1), &now)?)?;
        return Ok(true);
    }
    let Some(path) = calendars.iter().filter(named).chain(calendars.iter()).map(|c| c.dir.join(format!("{uid}.ics"))).find(|p| p.present()) else { return Ok(true) };
    let Ok(text) = crate::files::read_to_string(&path) else { return Ok(true) };
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let end: i64 = act.was.parse().map_err(|_| "no end".to_string())?;
    let back = crate::blocks::ended(&text, end, &crate::zone::current())?;
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

/// A preparation a rule set aside or closed, open again while it is as the
/// rule left it, marked brought back from that appointment
/// (`pairs::brought_back`), so that it never sets it aside nor closes it
/// again: the mark every Sioul's module honours, an older one's too, which
/// would otherwise close again a task done that it finds open (review of
/// bindings-1, M5).
pub fn back_prepared(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some(path) = engine::task_file(&uid, &act.list, u.find_list, u.all_lists) else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let zone = crate::zone::current();
    let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let task = crate::tasks::task_of_text(&text, &zone).ok_or("no task")?;
    let back = match task.status {
        Status::Cancelled => crate::pairs::brought_back(&text, &now).ok_or("not set aside")?,
        _ => {
            let appointment = links::id_of(objects::base_of(&act.object));
            let open = crate::tasks::set_status(&text, if act.was == "InProcess" { Status::InProcess } else { Status::NeedsAction }, &zone, &now)?;
            crate::tasks::replace_lines(&open, |l| crate::lines::name(l) == crate::pairs::SET_ASIDE, vec![format!("{};BROUGHT-BACK=TRUE:{appointment}", crate::pairs::SET_ASIDE)], &now)?
        }
    };
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

// ---------------------------------------------------------------- a turn skipped (phase 13)

/// What a turn's end replaced, kept in its act for Undo: its start, its
/// date asked and the trace of its turn before (`tasks::turn_line`), one a
/// line ("" for none). After a skip, `turn_lines` follows.
fn skip_was(task: &Task) -> String {
    format!("{}\n{}\n{}", task.start, task.due, task.turn.map(|t| crate::tasks::turn_line(&t)).unwrap_or_default())
}

/// The lines of a routine that end with its turn (`tasks::end_turn`), its dates and its trace aside (`turn_back`).
const OF_THE_TURN: [&str; 6] = [crate::tasks::AT, crate::tasks::AMOUNT, crate::tasks::BROUGHT, crate::supplies::TURN_USED, crate::runs::RUN, crate::runs::FIRST_CHOSEN];

/// "=" and each line of `text` that ends with its turn (`OF_THE_TURN`), a line
/// each. A run planned (`runs::Run`) is kept without its words: what it is for
/// is in the turn's record, where `lines_back` reads it.
fn turn_lines(text: &str) -> String {
    let own = crate::lines::unfold(text).into_iter().take_while(|l| !l.eq_ignore_ascii_case("END:VTODO")).filter(|l| OF_THE_TURN.contains(&crate::lines::name(l).as_str()));
    own.filter_map(|l| if crate::lines::name(&l) == crate::runs::RUN { crate::runs::Run::of_line(&l).map(|run| crate::runs::Run { note: String::new(), ..run }.line()) } else { Some(l) }).map(|l| format!("\n={l}")).collect()
}

/// The lines `turn_lines` kept in `was`, put back in `text`: a run planned with
/// what it was for, as the record of the turn of `uid` ended at `at` has it,
/// read before that turn leaves it (`turns::forget`).
fn lines_back(text: &str, was: &str, uid: &str, at: i64, now: &jiff::Zoned) -> Result<String, String> {
    let run = |line: &str| {
        let note = crate::turns::all_in(&crate::turns::folder()).into_iter().find(|t| t.task == uid && t.at == at).map(|t| t.note).unwrap_or_default();
        crate::runs::Run::of_line(line).map(|run| crate::runs::Run { note, ..run }.line())
    };
    let lines = was.split('\n').skip(3).filter_map(|l| l.strip_prefix('=')).filter_map(|l| if crate::lines::name(l) == crate::runs::RUN { run(l) } else { Some(l.to_string()) }).collect();
    crate::tasks::replace_lines(text, |l| OF_THE_TURN.contains(&crate::lines::name(l).as_str()), lines, now)
}

/// What a routine whose turn a rule ended was: `skip_was`; then, a line each,
/// its steps opened again with it that were done (when, and their UID); "~" and
/// its checklist's marks, in order, never its words; "!" when it was under way;
/// then its lines that ended with the turn (`turn_lines`).
pub(crate) fn ended_was(task: &Task, text: &str, steps: &[FileChange], zone: &jiff::tz::TimeZone) -> String {
    let done = steps.iter().filter_map(|f| crate::tasks::task_of_text(f.before.as_deref()?, zone)).filter_map(|t| t.completed.filter(|_| t.status == Status::Completed).map(|at| format!("\n{at} {}", t.uid)));
    let marks: String = crate::checklist::items(&task.notes).iter().map(|i| i.mark.char()).collect();
    let marks = if marks.trim().is_empty() { String::new() } else { format!("\n~{marks}") };
    let under_way = if task.status == Status::InProcess { "\n!" } else { "" };
    format!("{}{}{marks}{under_way}{}", skip_was(task), done.collect::<String>(), turn_lines(text))
}

/// The turn of `task` put back in `text`, as `was` says it (`skip_was`): its
/// dates and the trace of its turn before, the day its series was made for kept.
fn turn_back(text: &str, task: &Task, was: &str, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<String, String> {
    let mut was = was.split('\n');
    let (start, due, trace) = (was.next().unwrap_or_default(), was.next().unwrap_or_default(), was.next().unwrap_or_default());
    let dated = crate::tasks::apply(text, &TaskEdit { start: start.to_string(), due: due.to_string(), ..TaskEdit::of(task) }, zone, now)?;
    // Editing the dates drops the series' day (`tasks::SERIES_DAY`): it is the same series, kept.
    let mut kept: Vec<String> = if trace.trim().is_empty() { Vec::new() } else { vec![trace.to_string()] };
    if let Some(day) = task.series_day {
        kept.push(format!("{}:{}", crate::tasks::SERIES_DAY, day.strftime("%Y%m%d")));
    }
    crate::tasks::replace_lines(&dated, |l| matches!(crate::lines::name(l).as_str(), crate::tasks::TURN_ENDED | crate::tasks::SERIES_DAY), kept, now)
}

/// The turn a rule ended on a routine (`ended_was`) open again: its file, its
/// steps done again while they are still open, its turn out of the record.
/// Whether it was put back: not when the act does not say what it was.
pub(crate) fn back_turn_ended(uid: &str, path: &std::path::Path, text: &str, act: &Act, u: &Undoing, now: &jiff::Zoned) -> Result<bool, String> {
    let records = crate::config::Config::load(&crate::config::default_path()).ok().and_then(|c| c.records_root());
    back_turn_ended_in(records.as_deref(), uid, path, text, act, u, now)
}

/// `back_turn_ended`, the supplies' record in `records`.
pub(crate) fn back_turn_ended_in(records: Option<&std::path::Path>, uid: &str, path: &std::path::Path, text: &str, act: &Act, u: &Undoing, now: &jiff::Zoned) -> Result<bool, String> {
    let zone = now.time_zone().clone();
    let task = crate::tasks::task_of_text(text, &zone).ok_or("no task")?;
    let Some(turn) = task.turn.filter(|_| act.was.split('\n').count() >= 3) else { return Ok(false) };
    let mut back = turn_back(text, &task, &act.was, &zone, now)?;
    // Its last turn had ended the series.
    if !task.status.is_open() {
        back = crate::tasks::set_status(&back, Status::NeedsAction, &zone, now)?;
    }
    let kept: Vec<&str> = act.was.split('\n').skip(3).collect();
    // Its checklist, every item of which the turn's end opened: each at its mark again.
    let mut notes = task.notes.clone();
    for (item, mark) in crate::checklist::items(&task.notes).iter().zip(kept.iter().find_map(|l| l.strip_prefix('~')).unwrap_or_default().chars()) {
        let mark = crate::checklist::Mark::of(mark).ok_or("no mark")?;
        notes = crate::checklist::ticked(&notes, item.line, mark).map_err(|_| "no item")?;
    }
    if notes != task.notes {
        let now_task = crate::tasks::task_of_text(&back, &zone).ok_or("no task")?;
        back = crate::tasks::apply(&back, &TaskEdit { notes, ..TaskEdit::of(&now_task) }, &zone, now)?;
    }
    if kept.contains(&"!") {
        back = crate::tasks::set_status(&back, Status::InProcess, &zone, now)?;
    }
    back = lines_back(&back, &act.was, uid, turn.at, now)?;
    crate::vdir::write_item(path, &back)?;
    for (at, step) in kept.iter().filter(|l| !l.starts_with(['~', '!', '='])).filter_map(|l| l.split_once(' ')) {
        let Some((file, ticked)) = engine::task_file(step, &act.list, u.find_list, u.all_lists).zip(at.parse().ok().and_then(|at| jiff::Timestamp::from_second(at).ok())) else { continue };
        // The turn is open again already: a step that does not read stops nothing.
        let Ok(text) = crate::files::read_to_string(&file).inspect_err(|e| eprintln!("sioul: a step of a turn put back stays open: {}: {e}", crate::logline::file(&file))) else { continue };
        if crate::tasks::task_of_text(&text, &zone).is_some_and(|t| t.status == Status::NeedsAction && !t.comes_back()) {
            crate::vdir::write_item(&file, &crate::tasks::set_status(&text, Status::Completed, &zone, &ticked.to_zoned(zone.clone()))?)?;
        }
    }
    crate::turns::forget(uid, turn.at)?;
    // What the turn took out of the stock is back in it.
    if !task.supplies.is_empty()
        && let Some(root) = records
    {
        crate::supplies::turn_used(root, &u.place.device, uid, turn.at, &[], now.timestamp().as_second()).unwrap_or_else(|e| eprintln!("sioul: the supplies of a turn put back: {e}"));
    }
    Ok(true)
}

/// The task that heard `turn-skipped`, as it is now, among every task of
/// the lists this device has.
fn skipped_task(c: &Call, tasks: &[Task]) -> Result<Task, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "task").ok_or("rules-problem-pair")?;
    let uid = links::id_of(&item.address);
    tasks.iter().find(|t| t.uid == uid).cloned().ok_or("rules-refused-no-task")
}

/// The next step put in the background while a short wait runs (phase 32,
/// preset `short-wait-in-background`): a step done, each open task whose waits
/// are now all started, the last to end lasting under three hours
/// (`background::OPEN_ENDED_CEILING`), goes there from the step's end until the
/// wait's. The task in hand, one there already, someone else's and a health
/// errand are left as they are; a wait already over puts nothing there. No
/// task's file is written: the background travels by itself.
pub fn run_wait_in_background(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tasks = every_task(e);
    let done = skipped_task(c, &tasks)?;
    let now = e.now.timestamp().as_second();
    let errands = objects::recorded_errands();
    let waits_for = crate::reminders::waits_by_task(&tasks);
    let dir = crate::timelog::folder();
    let mut doings = Vec::new();
    for task in tasks.iter().filter(|t| t.status.is_open() && !t.not_yours && !crate::health::is_errand(t, &errands)) {
        let waits = waits_for.get(task.uid.as_str()).map(Vec::as_slice).unwrap_or_default();
        if !waits.iter().any(|(first, _)| first.uid == done.uid) {
            continue;
        }
        let Some((end, last, gap)) = crate::reminders::wait_ends(task, waits, &e.zone, e.now.date()) else { continue };
        if end <= now || gap.months > 0 || gap.minutes <= 0 || gap.minutes >= i64::from(crate::background::OPEN_ENDED_CEILING) {
            continue;
        }
        let wrote = c.mode == Mode::Preview || crate::background::wait_in(&dir, &task.uid, &last.uid, end - gap.minutes * 60, end).map_err(|_| "rules-refused-write")?;
        let result = links::task_uri(&task.uid);
        let named = vec![(result.clone(), task.title.clone())];
        doings.push(Doing { act: Act { act: "waiting".into(), result, wrote, ..c.base.clone() }, named, ..Doing::default() });
    }
    if doings.is_empty() {
        return Ok(nothing_after(c, "waiting"));
    }
    Ok(doings)
}

/// The step its wait put in the background taken out of it.
pub fn back_wait_in_background(act: &Act, _u: &Undoing) -> Result<bool, String> {
    crate::background::wait_over_in(&crate::timelog::folder(), &links::id_of(&act.result))?;
    Ok(true)
}

/// Nothing to do after a turn skipped: recorded once, written nowhere, so that
/// the pass never asks it again (`wrote = false`).
fn nothing_after(c: &Call, act: &str) -> Vec<Doing> {
    vec![Doing { act: Act { act: act.into(), result: objects::base_of(&c.base.object).to_string(), ..c.base.clone() }, ..Doing::default() }]
}

/// What waited for a turn skipped skips its own turn too (preset
/// `turn-skipped-skips-waiters`, TODO 15m): the tasks whose turn waited for
/// that one, then those that waited for theirs (`turns::skipped_from`), each
/// once, its next turn come (`tasks::skip_turn`), its steps opened again
/// (`turns::steps_reopened`) and its turn kept in the record. The day is the
/// skip's own, from its trace, so that every device writes the same bytes.
/// A task you may only read refuses the whole act; a health errand is never
/// a rule's. Each task written is an act `skipped`, its Undo putting its turn
/// back (`back_turn`). Nothing waited: recorded once (`wrote = false`).
pub fn run_skip_waiting_turns(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tasks = every_task(e);
    let first = skipped_task(c, &tasks)?;
    let now = stamp(e, c);
    let zone = e.zone.clone();
    let errands = objects::recorded_errands();
    // Each task skipped: as it was, its file, its text before and after, its list.
    let mut planned: Vec<(Task, std::path::PathBuf, String, String, String)> = Vec::new();
    let mut refused: Option<&'static str> = None;
    crate::turns::skipped_from(&tasks, &first, now.date(), &mut |waiter: &Task| {
        if refused.is_some() || crate::health::is_errand(waiter, &errands) {
            return None;
        }
        let (list, path) = task_here(e, &waiter.uid)?;
        if list.read_only {
            refused = Some("rules-refused-read-only");
            return None;
        }
        let text = crate::files::read_to_string(&path).ok()?;
        let after = crate::tasks::skip_turn(&text, &zone, &now).ok()?;
        let skipped = crate::tasks::task_of_text(&after, &zone)?;
        planned.push((waiter.clone(), path, text, after, format!("{}/{}", list.account, list.id)));
        Some(Task { key: waiter.key.clone(), ..skipped })
    });
    if let Some(why) = refused {
        return Err(why);
    }
    if planned.is_empty() {
        return Ok(nothing_after(c, "skipped"));
    }
    let mut doings = Vec::new();
    for (was, path, before, after, list) in planned {
        let Some(is) = crate::tasks::task_of_text(&after, &zone) else { continue };
        let held = format!("{}{}", skip_was(&was), turn_lines(&before));
        let mut files = vec![FileChange { path, before: Some(before), after: Some(after.clone()) }];
        // Its steps open again for its next turn (TODO 15r), as the window's « Pas aujourd'hui » opens them.
        for (step, reopened) in crate::turns::steps_reopened(&tasks, &Task { key: was.key.clone(), ..is.clone() }, &zone, &now) {
            files.push(FileChange { before: crate::files::read_to_string(&step).ok(), path: step, after: Some(reopened) });
        }
        if c.mode != Mode::Preview {
            for f in &files {
                if let Some(text) = &f.after {
                    crate::vdir::write_item(&f.path, text).map_err(|_| "rules-refused-write")?;
                }
            }
            if let Some(turn) = crate::turns::ended(&was, &is)
                && let Err(why) = crate::turns::record(&turn)
            {
                c.work.problems.push(why);
            }
        }
        let act = Act { act: "skipped".into(), result: links::task_uri(&was.uid), wrote: true, list, digest: digest(after.as_bytes()), was: held, ..c.base.clone() };
        doings.push(Doing { act, files, named: vec![(links::task_uri(&was.uid), was.title.clone())], ..Doing::default() });
    }
    Ok(doings)
}

/// What a turn skipped waited for is free that day (preset
/// `turn-skipped-frees-first`, TODO 15m): each task whose open turn the
/// skipped one waited for, not negotiable and waited for by nothing else
/// (`turns::freed_by`), says it is optional on the skip's day
/// (`X-SIOUL-OPTIONAL-ON`): offered, never laid. Each task written is an act
/// `freed`, its Undo taking the day back (`back_turn`). Nothing to free:
/// recorded once (`wrote = false`).
pub fn run_free_waited_turn(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tasks = every_task(e);
    let waiter = skipped_task(c, &tasks)?;
    let Some(before) = crate::turns::before_skip(&waiter) else { return Ok(nothing_after(c, "freed")) };
    let now = stamp(e, c);
    let day = now.date();
    let errands = objects::recorded_errands();
    let freed: Vec<String> = crate::turns::freed_by(&tasks, &before, day).into_iter().filter(|t| !crate::health::is_errand(t, &errands)).map(|t| t.uid.clone()).collect();
    // Every file read before any is written: a list you may only read leaves them all as they were.
    let mut planned = Vec::new();
    for uid in freed {
        let Some((list, path)) = task_here(e, &uid) else { continue };
        if list.read_only {
            return Err("rules-refused-read-only");
        }
        let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
        let task = crate::tasks::task_of_text(&text, &e.zone).ok_or("rules-refused-no-task")?;
        planned.push((task, path, text, format!("{}/{}", list.account, list.id)));
    }
    if planned.is_empty() {
        return Ok(nothing_after(c, "freed"));
    }
    let mut doings = Vec::new();
    for (task, path, text, list) in planned {
        let result = links::task_uri(&task.uid);
        let named = vec![(result.clone(), task.title.clone())];
        if task.optional_on == Some(day) {
            doings.push(Doing { act: Act { act: "freed".into(), result, list, ..c.base.clone() }, named, ..Doing::default() });
            continue;
        }
        let after = crate::tasks::set_optional_on(&text, Some(day), &now).map_err(|_| "rules-refused-write")?;
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
        }
        let was = task.optional_on.map(|d| d.to_string()).unwrap_or_default();
        let act = Act { act: "freed".into(), result, wrote: true, list, digest: digest(after.as_bytes()), was, ..c.base.clone() };
        doings.push(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], named, ..Doing::default() });
    }
    Ok(doings)
}

/// A turn a rule skipped, or a day a rule freed, put back while the task's
/// file is as the rule left it: its dates and the trace of its turn before
/// (the day its series was made for kept), its turn taken out of the record;
/// or the day it was free for before. Its steps opened again stay open.
pub fn back_turn(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some(path) = engine::task_file(&uid, &act.list, u.find_list, u.all_lists) else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let zone = crate::zone::current();
    let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let task = crate::tasks::task_of_text(&text, &zone).ok_or("no task")?;
    let back = match act.act.as_str() {
        "skipped" => {
            let mut back = turn_back(&text, &task, &act.was, &zone, &now)?;
            if let Some(turn) = task.turn {
                back = lines_back(&back, &act.was, &uid, turn.at, &now)?;
                crate::turns::forget(&uid, turn.at)?;
            }
            back
        }
        "freed" => crate::tasks::set_optional_on(&text, act.was.parse::<jiff::civil::Date>().ok(), &now)?,
        _ => return Ok(true),
    };
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

/// Undo of a turn skipped by the person (the window's « Pas aujourd'hui »):
/// what the two presets of a turn skipped did after it (`skipped`, `freed`)
/// is put back too, in one go, while each is as the rule left it, and
/// neither rule acts on that skip again on any device (the pass that reads
/// the file in between, before its trace is gone, finds them undone).
/// `at` is the instant the skip's trace says (`tasks::Turn::at`). How many
/// acts were put back.
pub fn undo_after_a_skip(uid: &str, at: i64, place: &engine::Place, find_list: &dyn Fn(&str) -> Option<Collection>, now_ms: i64) -> Result<usize, String> {
    let object = objects::moment_object(&links::task_uri(uid), "turn-skipped", &at.to_string());
    let record = super::acts::Acts::read(&place.acts);
    let mut put = 0;
    for rule in [SKIPS_WAITERS, FREES_FIRST].map(|p| format!("preset:{p}")) {
        if record.undone(&rule, &object) {
            continue;
        }
        let done: Vec<Act> = record.all.iter().filter(|a| a.rule == rule && a.object == object && a.wrote && a.pending.is_empty()).cloned().collect();
        for act in &done {
            if engine::undo(act, place, None, find_list, now_ms)?.put_back {
                put += 1;
            }
        }
        if done.is_empty() {
            engine::not_for_this_one(&rule, &object, place, now_ms)?;
        }
    }
    Ok(put)
}

/// The preset of a turn skipped that skips what waited for it.
pub const SKIPS_WAITERS: &str = "turn-skipped-skips-waiters";

/// The preset of a turn skipped that frees what it waited for.
pub const FREES_FIRST: &str = "turn-skipped-frees-first";

// ---------------------------------------------------------------- appointments

/// A calendar by "account/id".
fn calendar(id: &str) -> Option<Collection> {
    crate::vdir::collections(Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == id)
}

/// An event's file by its UID, and its calendar.
pub(super) fn event_here(uid: &str) -> Option<(Collection, std::path::PathBuf)> {
    let calendars = crate::vdir::collections(Kind::Calendars);
    if let Some(found) = calendars.iter().find_map(|c| {
        let path = c.dir.join(format!("{uid}.ics"));
        path.present().then(|| (c.clone(), path))
    }) {
        return Some(found);
    }
    let event = crate::agenda::event_refs().into_iter().find(|e| e.uid == uid)?;
    let path = std::path::PathBuf::from(&event.key);
    let dir = path.parent()?.to_path_buf();
    calendars.into_iter().find(|c| c.dir == dir).map(|c| (c, path))
}

/// Make an appointment: in the calendar the rule names (one you have, never
/// one made), titled as the rule says or as its object, the given number of
/// working days after the moment, at the given time for the given minutes
/// (a whole day without a time); its UID from the rule and the object, once
/// on every device; tied to its object as made. Never with guests.
pub fn run_make_event(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let named = param(c, "calendar").ok_or("rules-problem-param")?;
    let cal = calendar(&named).ok_or("rules-refused-no-list")?;
    if cal.read_only {
        return Err("rules-refused-read-only");
    }
    let title = param(c, "title").map(|t| crate::masking::text(&t)).or_else(|| c.subject.shown_title()).unwrap_or_default();
    let days = u32::try_from(number(c, "days").unwrap_or(0).max(0)).unwrap_or(0);
    let day = if days == 0 { stamp(e, c).date() } else { e.workdays.date_asked(stamp(e, c).date(), days) };
    let minutes = number(c, "minutes").filter(|m| *m > 0).unwrap_or(60);
    let edit = match param(c, "time").and_then(|t| jiff::civil::Time::strptime("%H:%M", t.trim()).ok()) {
        Some(time) => {
            let start = day.to_datetime(time);
            let end = start.checked_add(jiff::Span::new().minutes(minutes)).map_err(|_| "rules-problem-value")?;
            crate::agenda::EventEdit { title, start: start.strftime("%Y-%m-%dT%H:%M").to_string(), end: end.strftime("%Y-%m-%dT%H:%M").to_string(), ..crate::agenda::EventEdit::default() }
        }
        None => crate::agenda::EventEdit { title, start: day.to_string(), end: day.to_string(), all_day: true, ..crate::agenda::EventEdit::default() },
    };
    let object = objects::base_of(&c.base.object).to_string();
    let uid = engine::task_uid(&c.rule.id, &c.base.object);
    let event = links::event_uri(&uid);
    let path = cal.dir.join(format!("{uid}.ics"));
    let found = path.present() || c.work.tied(&event, &object, Some(engine::MADE));
    let mut doing = Doing { act: Act { act: "event".into(), result: event.clone(), wrote: !found, list: named, ..c.base.clone() }, ..Doing::default() };
    if !found {
        let text = crate::agenda::new_event_with_uid(&edit, &uid, &e.zone).map_err(|_| "rules-refused-write")?;
        let text = crate::agenda::add_lines(&text, &[format!("{}:{}", engine::RULE, crate::lines::escape(&c.rule.id))]).unwrap_or(text);
        doing.act.digest = digest(text.as_bytes());
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &text).map_err(|_| "rules-refused-write")?;
        }
        doing.files.push(FileChange { path, before: None, after: Some(text) });
        doing.ties.push(Edge { from: event, to: object, how: engine::MADE.into() });
    }
    Ok(vec![doing])
}

/// « Un trajet pour ce rendez-vous » (journeys J6, `event/add-journey`): a
/// journey of the appointment the rule acts on, `minutes` long (20 unsaid)
/// before it (ending at its start; `side` "before", unsaid) or after it
/// (from its end), its `way` said, titled by its way's word; made once, its
/// UID from the rule and the appointment, in the calendar a journey of it
/// goes to (`anchors::leg_calendar`), the appointment itself never written
/// (a meeting with others takes a journey of the person's own). Refused for
/// an event that is a journey itself, and when the appointment has a
/// journey on that side already. Undo takes it out while it is as made.
pub fn run_add_journey(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let object = objects::base_of(&c.base.object).to_string();
    if links::kind_of(&object) != links::Kind::Event {
        return Err("rules-problem-pair");
    }
    let (cal, path) = event_here(&links::id_of(&object)).ok_or("rules-refused-no-event")?;
    let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-event")?;
    if crate::anchors::parse(&text).is_some() {
        return Err("rules-refused-journey-of-journey");
    }
    let appointment = crate::anchors::Followed::of(&text, &path, &e.zone).ok_or("rules-refused-no-event")?;
    // A whole day has no hour to leave at: no journey laid the evening before (review 22, R22-21's nit).
    if appointment.all_day {
        return Err("rules-refused-journey-all-day");
    }
    let side = if param(c, "side").is_some_and(|s| s.trim().eq_ignore_ascii_case("after")) { crate::anchors::Side::After } else { crate::anchors::Side::Before };
    let way = param(c, "way").and_then(|w| crate::anchors::Way::parse(&w));
    let minutes = number(c, "minutes").filter(|m| *m > 0).unwrap_or(20);
    let refs = crate::agenda::event_refs();
    if crate::anchors::legs_of(&appointment.uid, &refs).iter().any(|l| l.anchor.as_ref().is_some_and(|a| a.side == side) && !l.cancelled) {
        return Err("rules-refused-has-journey");
    }
    let uid = engine::task_uid(&c.rule.id, &c.base.object);
    let all = crate::vdir::collections(Kind::Calendars);
    let google = |k: &Collection| crate::capabilities::provider_of_collection(e.config.account(&k.account), k) == crate::capabilities::Provider::Google;
    let target = crate::anchors::leg_calendar(&cal, crate::agenda::default_calendar_of(e.config.agenda.calendar.as_deref()), &all, &google).ok_or("rules-refused-no-list")?;
    let at = target.dir.join(format!("{uid}.ics"));
    let event = links::event_uri(&uid);
    let list = format!("{}/{}", target.account, target.id);
    if at.present() {
        return Ok(vec![Doing { act: Act { act: "journey".into(), result: event, wrote: false, list, ..c.base.clone() }, ..Doing::default() }]);
    }
    let measured = appointment.instants;
    let (from, to) = match side {
        crate::anchors::Side::Before => (measured.start - minutes * 60, measured.start),
        crate::anchors::Side::After => (measured.end, measured.end + minutes * 60),
    };
    let wall = |at: i64| jiff::Timestamp::from_second(at).map(|t| t.to_zoned(e.zone.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default();
    let title = way.map_or_else(|| c.tr.text("event-add-journey", None), |w| c.tr.text(&format!("journey-way-{}", w.id()), None));
    let edit = crate::agenda::EventEdit { title, start: wall(from), end: wall(to), ..crate::agenda::EventEdit::default() };
    let projects = crate::agenda::event_ref(&text, &path.display().to_string(), &e.zone).map(|r| r.projects).unwrap_or_default();
    let made = crate::anchors::new_leg(&edit, &appointment, &projects, side, way.is_some_and(|w| !w.when_wanted()), &e.zone).map_err(|_| "rules-refused-write")?;
    let made = crate::anchors::with_way(&made, way).ok_or("rules-refused-write")?;
    // Its UID from the rule and the appointment: two devices make one journey.
    let random = crate::agenda::event_ref(&made, "", &e.zone).map(|r| r.uid).ok_or("rules-refused-write")?;
    let made = made.replace(&format!("UID:{random}"), &format!("UID:{uid}"));
    let made = crate::agenda::add_lines(&made, &[format!("{}:{}", engine::RULE, crate::lines::escape(&c.rule.id))]).unwrap_or(made);
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&at, &made).map_err(|_| "rules-refused-write")?;
    }
    let act = Act { act: "journey".into(), result: event, wrote: true, list, digest: digest(made.as_bytes()), ..c.base.clone() };
    Ok(vec![Doing { act, files: vec![FileChange { path: at, before: None, after: Some(made) }], ..Doing::default() }])
}

/// The minutes of a journey planned, kept for home and its appointment's place
/// (phase 30, preset `journey-times-kept`, `ways::Ways::learn`), beside
/// `links.toml`: a journey counts once, however often it is saved. Nothing for
/// an appointment at home, or whose place says nothing. No event is written.
pub fn run_keep_journey_time(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let object = objects::base_of(&c.base.object).to_string();
    let read = |uid: &str| {
        let (_, path) = event_here(uid)?;
        let text = crate::files::read_to_string(&path).ok()?;
        let event = crate::agenda::event_ref(&text, &path.display().to_string(), &e.zone)?;
        Some((event, text))
    };
    let (journey, _) = read(&links::id_of(&object)).ok_or("rules-refused-no-event")?;
    let (appointment, text) = journey.anchor.as_ref().and_then(|a| read(&a.appointment)).ok_or("rules-refused-no-event")?;
    let minutes = u32::try_from((journey.end - journey.start) / 60).unwrap_or(0);
    let mut wrote = false;
    if let Some(way) = crate::anchors::Way::parse(&journey.way) {
        let contacts = crate::contacts::all();
        let place = crate::agenda::place_of(&text);
        let point = crate::agenda::geo_of(&text).and_then(|(lat, lon)| crate::itinerary::Point::at(lat, lon, false));
        let ways = e.place.ties.with_file_name(crate::ways::FILE);
        if let Some((pair, metres)) = crate::ways::from_home(&place, &appointment.location, point, &e.config, &contacts, c.tr) {
            wrote = true;
            if c.mode != Mode::Preview {
                let kept = crate::ways::Ways::change_in(&ways, |w| w.learn(&pair, way, minutes, &journey.uid, metres));
                kept.map_err(|_| "rules-refused-write")?;
            }
        }
    }
    Ok(vec![Doing { act: Act { act: "way-kept".into(), result: object, wrote, ..c.base.clone() }, ..Doing::default() }])
}

/// The minutes a journey gave taken out of the person's own ways.
pub fn back_journey_time(act: &Act, u: &Undoing) -> Result<bool, String> {
    crate::ways::Ways::change_in(&u.place.ties.with_file_name(crate::ways::FILE), |w| w.unlearn(&links::id_of(&act.result)))?;
    Ok(true)
}

/// An appointment a rule made: taken out while it is as the rule left it, with its tie "made from".
pub fn back_made_event(act: &Act, u: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some(path) = calendar(&act.list).map(|c| c.dir.join(format!("{uid}.ics"))).filter(|p| p.present()).or_else(|| event_here(&uid).map(|(_, p)| p)) else { return Ok(true) };
    if !crate::files::read(&path).is_ok_and(|bytes| digest(&bytes) == act.digest) {
        return Ok(false);
    }
    crate::vdir::remove_item(&path)?;
    let object = crate::wiring::dispatch::object_of(act);
    untie(u.place, |e| !(e.how == engine::MADE && e.from == act.result && e.to == object))?;
    Ok(true)
}

/// Each appointment the action acts on (the one that triggered the rule,
/// else those tied to it), changed by `change`; refused for a meeting with
/// guests or a calendar you may only read. Every appointment is read and
/// changed before any is written: a refusal on one leaves them all as they were.
fn edit_events(e: &Engine, c: &mut Call, act: &str, change: &dyn Fn(&str) -> Result<Option<(String, String)>, &'static str>) -> Result<Vec<Doing>, &'static str> {
    let uids: Vec<String> = targets(c, links::Kind::Event).iter().map(|t| links::id_of(t)).collect();
    if uids.is_empty() {
        return Err("rules-refused-no-event");
    }
    let mut planned = Vec::new();
    for uid in uids {
        let Some((cal, path)) = event_here(&uid) else { continue };
        if cal.read_only {
            return Err("rules-refused-read-only");
        }
        let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-event")?;
        if crate::agenda::meeting_with_others(&text, &e.own) || crate::agenda::with_others(&text) {
            return Err("rules-refused-meeting");
        }
        let changed = change(&text)?;
        planned.push((uid, format!("{}/{}", cal.account, cal.id), path, text, changed));
    }
    let mut doings = Vec::new();
    for (uid, list, path, text, changed) in planned {
        let result = links::event_uri(&uid);
        match changed {
            None => doings.push(Doing { act: Act { act: act.into(), result, list, ..c.base.clone() }, ..Doing::default() }),
            Some((after, was)) => {
                if c.mode != Mode::Preview {
                    crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-meeting")?;
                }
                let act = Act { act: act.into(), result, wrote: true, list, digest: digest(after.as_bytes()), was, ..c.base.clone() };
                doings.push(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() });
            }
        }
    }
    Ok(doings)
}

/// An appointment's times moved by `minutes` (earlier when below zero); a whole day is never moved by minutes.
fn shifted(text: &str, minutes: i64, zone: &jiff::tz::TimeZone) -> Result<String, &'static str> {
    let edit = crate::agenda::edit_of_text(text, zone).ok_or("rules-refused-no-event")?;
    if edit.all_day {
        return Err("rules-refused-all-day");
    }
    let shift = |wall: &str| -> Result<String, &'static str> {
        let at = jiff::civil::DateTime::strptime("%Y-%m-%dT%H:%M", wall.get(..16).unwrap_or(wall)).map_err(|_| "rules-refused-no-event")?;
        at.checked_add(jiff::Span::new().minutes(minutes)).map(|t| t.strftime("%Y-%m-%dT%H:%M").to_string()).map_err(|_| "rules-problem-value")
    };
    let edit = crate::agenda::EventEdit { start: shift(&edit.start)?, end: shift(&edit.end)?, ..edit };
    crate::agenda::apply(text, &edit, zone).map_err(|_| "rules-refused-write")
}

/// Move it by a number of minutes (earlier when below zero).
pub fn run_move_event(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let minutes = number(c, "minutes").ok_or("rules-problem-param")?;
    let zone = e.zone.clone();
    edit_events(e, c, "shifted", &|text| if minutes == 0 { Ok(None) } else { shifted(text, minutes, &zone).map(|after| Some((after, minutes.to_string()))) })
}

/// The line a category is written as.
fn category_line(category: &str) -> String {
    format!("CATEGORIES:{}", crate::lines::escape(category))
}

/// Give it a category, once.
pub fn run_event_category(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let category = param(c, "category").ok_or("rules-problem-param")?;
    let zone = e.zone.clone();
    edit_events(e, c, "categorised", &|text| {
        let has = crate::agenda::event_ref(text, "", &zone).is_some_and(|ev| ev.categories.iter().any(|k| k.eq_ignore_ascii_case(&category)));
        if has {
            return Ok(None);
        }
        crate::agenda::add_lines(text, &[category_line(&category)]).map(|after| Some((after, category.clone()))).ok_or("rules-refused-write")
    })
}

/// A change a rule made to an appointment, put back while its file is as
/// the rule left it: moved back, its category taken off.
pub fn back_event_edit(act: &Act, _: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some((_, path)) = event_here(&uid) else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let back = match act.act.as_str() {
        "shifted" => shifted(&text, -act.was.parse::<i64>().unwrap_or(0), &crate::zone::current()).map_err(str::to_string)?,
        "categorised" => {
            let line = category_line(&act.was);
            let kept: Vec<&str> = text.split_inclusive('\n').filter(|l| l.trim_end() != line).collect();
            kept.concat()
        }
        _ => return Ok(true),
    };
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

// ---------------------------------------------------------------- notes

/// The notes' folder on this device.
fn notes_root(e: Option<&Engine>) -> Option<std::path::PathBuf> {
    match e {
        Some(e) => e.config.notes_root_path(),
        None => crate::config::Config::load(&crate::config::default_path()).ok()?.notes_root_path(),
    }
}

/// A note's front matter changed by `change` (none: it holds already),
/// under the notes' lock, recorded as `act` with what it added.
fn edit_note(e: &Engine, c: &mut Call, act: &str, result: String, added: String, change: &dyn Fn(&str) -> String) -> Result<Vec<Doing>, &'static str> {
    let object = objects::base_of(&c.base.object).to_string();
    let path = crate::notes::path_of(&object).ok_or("rules-refused-no-note")?;
    let root = notes_root(Some(e)).ok_or("rules-refused-no-note")?;
    let file = root.join(&path);
    let preview = c.mode == Mode::Preview;
    let done: Result<(String, String), String> = crate::notes::with_lock(|| {
        let text = crate::files::read_to_string(&file).map_err(|e| e.to_string())?;
        let after = change(&text);
        if after != text && !preview {
            crate::notes::write(&root, &path, &after)?;
        }
        Ok((text, after))
    });
    let (before, after) = done.map_err(|_| "rules-refused-no-note")?;
    if before == after {
        return Ok(vec![Doing { act: Act { act: act.into(), result, ..c.base.clone() }, ..Doing::default() }]);
    }
    let act = Act { act: act.into(), result, wrote: true, digest: digest(after.as_bytes()), was: added, ..c.base.clone() };
    Ok(vec![Doing { act, files: vec![FileChange { path: file, before: Some(before), after: Some(after) }], ..Doing::default() }])
}

/// Give a note a tag, in its front matter's `tags`.
pub fn run_tag_note(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let tag = param(c, "tag").ok_or("rules-problem-param")?;
    let object = objects::base_of(&c.base.object).to_string();
    let added = tag.clone();
    edit_note(e, c, "note-tag", object, added, &|text| crate::notes::add_front_item(text, "tags", &tag))
}

/// A note's front matter as it was before a rule added to it, while it is
/// as the rule left it: what it added taken out, only when adding it again
/// gives the very text the rule left (no other change can be lost).
pub fn back_note(act: &Act, _: &Undoing) -> Result<bool, String> {
    let object = crate::wiring::dispatch::object_of(act);
    let Some(path) = crate::notes::path_of(&object) else { return Ok(true) };
    let Some(root) = notes_root(None) else { return Ok(false) };
    let file = root.join(&path);
    crate::notes::with_lock(|| {
        let Ok(text) = crate::files::read_to_string(&file) else { return Ok(true) };
        if digest(text.as_bytes()) != act.digest {
            return Ok(false);
        }
        let (key, add): (&str, fn(&str, &str) -> String) = if act.act == "note-tie" { ("links", crate::notes::add_front_link) } else { ("tags", |t, v| crate::notes::add_front_item(t, "tags", v)) };
        let value = if act.act == "note-tie" { act.result.clone() } else { act.was.clone() };
        let (before, removed) = crate::notes::remove_front_item(&text, key, &value);
        if !removed || add(&before, &value) != text {
            return Ok(false);
        }
        crate::notes::write(&root, &path, &before)?;
        Ok(true)
    })
}

// ---------------------------------------------------------------- cards

/// Add a card to a group (its CATEGORIES, which Nextcloud shows as groups), once.
pub fn run_add_to_group(_: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let group = param(c, "group").ok_or("rules-problem-param")?;
    let object = objects::base_of(&c.base.object).to_string();
    let uid = links::id_of(&object);
    let card = crate::contacts::all().into_iter().find(|k| k.uid == uid).ok_or("rules-refused-card-gone")?;
    if card.read_only {
        return Err("rules-refused-read-only");
    }
    if card.categories.iter().any(|k| k.eq_ignore_ascii_case(&group)) {
        return Ok(vec![Doing { act: Act { act: "grouped".into(), result: object, list: card.place, ..c.base.clone() }, ..Doing::default() }]);
    }
    let path = std::path::PathBuf::from(&card.key);
    let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-card-gone")?;
    let after = crate::contacts::with_categories(&text, std::slice::from_ref(&group), &[]).ok_or("rules-refused-write")?;
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-read-only")?;
    }
    let act = Act { act: "grouped".into(), result: object, wrote: true, list: card.place, digest: digest(after.as_bytes()), was: group, ..c.base.clone() };
    Ok(vec![Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() }])
}

/// A card a rule added to a group: taken out of it while the card is as the rule left it.
pub fn back_card(act: &Act, _: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some(card) = crate::contacts::all().into_iter().find(|k| k.uid == uid) else { return Ok(true) };
    let path = std::path::PathBuf::from(&card.key);
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let back = crate::contacts::with_categories(&text, &[], std::slice::from_ref(&act.was)).ok_or("no card")?;
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

// ---------------------------------------------------------------- Tie it to…

/// "Tie it to…": the object tied to the project or the card the rule names,
/// or the one found from it (its project, its sender's card, its contact):
/// a tie in `links.toml` (`TIED`), found when it is there already; a note's
/// in its front matter, as a tie you write there yourself.
pub fn run_tie(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let project = param(c, "project").and_then(|id| e.store.as_ref().and_then(|s| s.get(&id)).map(|p| links::project_uri(&p.id)));
    let contact = param(c, "contact").map(|uid| if uid.starts_with("sioul:contact/") { uid } else { links::contact_uri(&uid) });
    let targets: Vec<String> = project.into_iter().chain(contact).collect();
    if targets.is_empty() {
        return Err("rules-refused-no-target");
    }
    let object = objects::base_of(&c.base.object).to_string();
    let mut doings = Vec::new();
    for to in targets {
        if to == object {
            continue;
        }
        if links::kind_of(&object) == links::Kind::Note {
            let link = to.clone();
            doings.extend(edit_note(e, c, "note-tie", to, String::new(), &|text| crate::notes::add_front_link(text, &link))?);
            continue;
        }
        let there = c.work.tied(&object, &to, None);
        let ties = if there { Vec::new() } else { vec![Edge { from: object.clone(), to: to.clone(), how: TIED.into() }] };
        doings.push(Doing { act: Act { act: "tied".into(), result: to, wrote: !there, ..c.base.clone() }, ties, ..Doing::default() });
    }
    Ok(doings)
}

/// A tie "Tie it to…" made, taken apart; a note's, out of its front matter while the note is as the rule left it.
pub fn back_tie(act: &Act, u: &Undoing) -> Result<bool, String> {
    if act.act == "note-tie" {
        return back_note(act, u);
    }
    let object = crate::wiring::dispatch::object_of(act);
    untie(u.place, |e| !(e.how == TIED && ((e.from == object && e.to == act.result) || (e.to == object && e.from == act.result))))?;
    Ok(true)
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
