// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The list to bring follows (rules phase 21; shared supplies B5, design
//! §4.6; docs/rules.md, "Phase 21"): when what an event or a task needs
//! changes, or what people said they have in a task that gathers, the lists
//! to bring before it have their checklist's groups written anew from what
//! the things need and what people have (`supplyneeds::bring_notes`), kept
//! by `supplyneeds::followed`: a line not ticked takes its new quantity, a
//! new thing is added to its group, a ticked line is never touched and
//! nothing is ever taken out.
//!
//! - **The target, « the tasks before this »** (`before_this`): for an event,
//!   the open lists to bring before it (their appointment, or tied as
//!   gathered for); for a task, those before it and those before what it is
//!   before (a shopping task's lists to bring, beside it before one meal).
//!   Only a task marked as a list to bring (`supplyneeds::BRINGS_CONCEPT`)
//!   is ever written.
//! - **Two people, one rule.** A shared list to bring is written by both
//!   people's devices, each under its own claims. So each writes the same
//!   text from the same state, and nothing when it is there already: the
//!   needs read are those of the events' files alone when the list is shared
//!   (the person's own words for an event that may not be written stay
//!   theirs), what people have is the latest word of each person on each
//!   thing in every open task that gathers for the list's first thing, the
//!   group « À trouver : » is the one the list already has in any language,
//!   and the change is stamped with the later of the event's moment and the
//!   list's own stamp.

use crate::agentwrites::FileChange;
use crate::links;
use crate::supplyneeds::{self as needs, Held, Source};
use crate::tasks::{Task, TaskEdit};
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode};
use crate::wiring::engine::{Engine, digest};
use crate::wiring::objects;

/// « The tasks before this » that are lists to bring (phase 21): the UIDs of
/// the open lists to bring whose set (`supplyneeds::set_of`: their
/// appointment, the things tied as gathered for, the tasks waiting for them)
/// holds `object`, or, for a task, holds anything that task's own set holds
/// (before the same thing). Sorted, the object itself left out.
pub fn before_this(object: &str, tasks: &[Task]) -> Vec<String> {
    let address = objects::base_of(object).to_string();
    let id = links::id_of(&address);
    let own: Vec<String> = match links::kind_of(&address) {
        links::Kind::Task => tasks.iter().find(|t| t.uid == id).map(|t| needs::set_of(t, tasks)).unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut out: Vec<String> = tasks
        .iter()
        .filter(|t| t.brings && t.status.is_open() && t.uid != id)
        .filter(|t| {
            let set = needs::set_of(t, tasks);
            set.contains(&address) || own.iter().any(|u| set.contains(u))
        })
        .map(|t| t.uid.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// What people said they have, for a list to bring: the latest word of each
/// person on each thing (the later `SINCE`, then the larger line, the same
/// choice on every device) in every open task that gathers for the list's
/// first thing.
pub fn held_for(list: &Task, tasks: &[Task]) -> Vec<Held> {
    let Some(first) = needs::set_of(list, tasks).into_iter().next() else { return Vec::new() };
    let mut gathering: Vec<&Task> = tasks.iter().filter(|t| t.gathers && t.status.is_open() && t.uid != list.uid && needs::set_of(t, tasks).contains(&first)).collect();
    gathering.sort_by(|a, b| a.uid.cmp(&b.uid));
    let mut out: Vec<Held> = Vec::new();
    for held in gathering.iter().flat_map(|t| t.supplies_held.iter()) {
        match out.iter_mut().find(|h| h.same(held)) {
            Some(was) if (held.since.as_str(), held.line()) > (was.since.as_str(), was.line()) => *was = held.clone(),
            Some(_) => {}
            None => out.push(held.clone()),
        }
    }
    out
}

/// The group « À trouver : » for `notes`: the one the list has in any
/// language Sioul speaks, else this device's words.
fn to_find(notes: &str, tr: &crate::i18n::Translator) -> String {
    let mine = tr.text("supplies-to-find", None);
    if let Some(found) = needs::to_find_in(notes, std::slice::from_ref(&mine)) {
        return found;
    }
    // Another language's group: only read when the list has a group of its own words.
    if crate::checklist::items(notes).iter().any(|i| !i.group.is_empty()) {
        let words: Vec<String> = crate::i18n::LANGUAGES.iter().map(|(lang, _)| crate::i18n::Translator::new(lang).text("supplies-to-find", None)).collect();
        if let Some(found) = needs::to_find_in(notes, &words) {
            return found;
        }
    }
    mine
}

/// The list to bring's notes now: its things' needs (`sources`) and what
/// people have, kept from what it says (`supplyneeds::followed`). None when
/// nothing changes.
pub fn followed_notes(list: &Task, sources: &[Source], held: &[Held], tr: &crate::i18n::Translator) -> Option<String> {
    let find = to_find(&list.notes, tr);
    let mut said = crate::i18n::args();
    said.set("who", needs::WHO);
    let group = tr.text("supplies-group", Some(&said));
    let fresh = needs::bring_notes(&needs::sum(sources, held), &find, &group);
    needs::followed(&list.notes, &fresh, &find)
}

/// The action `task/write-bring-list` (preset `bring-list-follows`, B.13 to
/// B.15): each list to bring before the object (`before_this`) kept up
/// (`followed_notes`), every file read before any is written. A list in a
/// list you may only read refuses them all; one with nothing new records an
/// act that wrote nothing. Nothing before the object: nothing recorded.
pub fn run_write_bring_list(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let Some(item) = c.subject.item() else { return Ok(Vec::new()) };
    let tasks = super::kept::every_task(e);
    let uids = before_this(&item.address, &tasks);
    if uids.is_empty() {
        return Ok(Vec::new());
    }
    let events = crate::agenda::event_refs();
    let own = crate::own_time::current();
    let at = e.stamp(c.at);
    let mut planned = Vec::new();
    for uid in uids {
        let Some((list, path)) = super::kept::task_here(e, &uid) else { continue };
        if list.read_only {
            return Err("rules-refused-read-only");
        }
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        let Some(task) = crate::tasks::task_of_text(&text, &e.zone) else { continue };
        if !task.brings || !task.status.is_open() || crate::health::is_errand(&task, &objects::recorded_errands()) {
            continue;
        }
        // Shared: the events' own lines alone, which every person's Sioul reads alike.
        let shared = list.audience() > 1;
        let event = |e_uid: &str| -> Option<Source> {
            let found = events.iter().find(|ev| ev.uid == e_uid)?;
            let mine = (!shared).then(|| own.events.get(e_uid).filter(|o| !o.needs.is_empty())).flatten();
            let needs = mine.map_or_else(|| found.needs.clone(), |o| o.needs.iter().filter_map(|n| needs::parse(n)).collect());
            Some(Source { uri: links::event_uri(e_uid), title: found.summary.clone(), when: found.start, needs })
        };
        let (sources, _) = needs::sources_of(&task, &tasks, event, |_| true);
        let held = held_for(&task, &tasks);
        let changed = followed_notes(&task, &sources, &held, c.tr);
        planned.push((uid, format!("{}/{}", list.account, list.id), path, text, task, changed));
    }
    let mut doings = Vec::new();
    for (uid, list_id, path, text, task, changed) in planned {
        let result = links::task_uri(&uid);
        let named = vec![(result.clone(), task.title.clone())];
        let Some(notes) = changed else {
            doings.push(Doing { act: Act { act: "bring-listed".into(), result, wrote: false, list: list_id, ..c.base.clone() }, named, ..Doing::default() });
            continue;
        };
        // Stamped with the event's moment, never before the list's own last change: the same bytes on every device.
        let stamp = if task.modified > at.timestamp().as_second() { jiff::Timestamp::from_second(task.modified).map(|t| t.to_zoned(e.zone.clone())).unwrap_or_else(|_| at.clone()) } else { at.clone() };
        let after = crate::tasks::apply(&text, &TaskEdit { notes, ..TaskEdit::of(&task) }, &e.zone, &stamp).map_err(|_| "rules-refused-write")?;
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
        }
        let act = Act { act: "bring-listed".into(), result, wrote: true, list: list_id, digest: digest(after.as_bytes()), was: task.notes.clone(), ..c.base.clone() };
        doings.push(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], named, ..Doing::default() });
    }
    Ok(doings)
}
