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
/// first thing and that `seen` keeps (for a shared list, those everyone
/// sharing it sees: review 27 R27-3). The first thing is one `allowed`
/// keeps: its appointment, else the first of the others by address, so
/// that it is never a private task and the same on every device (review 28
/// R28-6).
pub fn held_for(list: &Task, tasks: &[Task], seen: impl Fn(&Task) -> bool, allowed: impl Fn(&str) -> bool) -> Vec<Held> {
    let set = needs::set_of(list, tasks);
    let appointment = crate::pairs::appointment_of(list).map(|uid| links::event_uri(&uid)).filter(|u| allowed(u));
    let Some(first) = appointment.or_else(|| set.iter().filter(|u| allowed(u)).min().cloned()) else { return Vec::new() };
    let mut gathering: Vec<&Task> = tasks.iter().filter(|t| t.gathers && t.status.is_open() && t.uid != list.uid && seen(t) && needs::set_of(t, tasks).contains(&first)).collect();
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

/// What a list to bring is written from: its things' needs and what people
/// have. A list several people see (`shared`) reads only what all of them
/// see, so that every person's Sioul writes the same bytes and nothing
/// private reaches it (review 27 R27-3): the events and tasks whose files
/// `seen` keeps (in a calendar or a list shared too), the events' own lines
/// alone (never the person's own words for them, `own`), and the tasks that
/// gather among those seen. A list the person alone sees reads everything.
pub fn list_state(list: &Task, shared: bool, tasks: &[Task], events: &[crate::agenda::EventRef], own: impl Fn(&str) -> Option<Vec<needs::Need>>, seen: impl Fn(&str) -> bool) -> (Vec<Source>, Vec<Held>) {
    let seen_task = |t: &Task| !shared || seen(&t.key);
    let event = |e_uid: &str| -> Option<Source> {
        let found = events.iter().find(|ev| ev.uid == e_uid)?;
        let needs = if shared { found.needs.clone() } else { own(e_uid).filter(|n| !n.is_empty()).unwrap_or_else(|| found.needs.clone()) };
        Some(Source { uri: links::event_uri(e_uid), title: found.summary.clone(), when: found.start, needs })
    };
    let allowed = |uri: &str| {
        if !shared {
            return true;
        }
        let id = links::id_of(uri);
        match links::kind_of(uri) {
            links::Kind::Event => events.iter().find(|e| e.uid == id).is_some_and(|e| seen(&e.key)),
            links::Kind::Task => tasks.iter().find(|t| t.uid == id).is_some_and(|t| seen(&t.key)),
            _ => false,
        }
    };
    let (sources, _) = needs::sources_of(list, tasks, event, allowed);
    (sources, held_for(list, tasks, seen_task, allowed))
}

/// Who sees a list or a calendar, as this device knows it: the people it is
/// shared with, and its owner when someone else shares it with the person.
pub fn who_sees(collection: &crate::vdir::Collection) -> std::collections::BTreeSet<String> {
    let state = crate::vdir::State::load(&collection.state_path());
    let mut out: std::collections::BTreeSet<String> = state.shared_with.iter().map(|w| w.trim().trim_start_matches("mailto:").to_lowercase()).filter(|w| !w.is_empty()).collect();
    if let Some(owner) = collection.shared_by() {
        out.insert(format!("owner:{}", owner.trim().to_lowercase()));
    }
    out
}

/// The folders a shared list to bring may read (`list_state`'s `seen`, by a
/// file's folder): its own, and those of its account seen by the same
/// people (`who_sees`), never one merely seen by someone else (review 28
/// R28-6: « everyone sees it » is the same audience, not one above 1).
fn shared_folders(list: &crate::vdir::Collection, lists: &[crate::vdir::Collection]) -> std::collections::BTreeSet<std::path::PathBuf> {
    let others: Vec<Seen> = lists.iter().chain(crate::vdir::collections(crate::vdir::Kind::Calendars).iter()).filter(|c| c.audience() > 1).map(|c| Seen { dir: c.dir.clone(), account: c.account.clone(), people: who_sees(c) }).collect();
    folders_seen(&Seen { dir: list.dir.clone(), account: list.account.clone(), people: who_sees(list) }, &others)
}

/// A folder and who sees it (`who_sees`), for `folders_seen`.
#[derive(Debug, Clone)]
pub struct Seen {
    pub dir: std::path::PathBuf,
    pub account: String,
    pub people: std::collections::BTreeSet<String>,
}

/// The folders a shared list reads (`shared_folders`, pure): its own, and
/// those of its account seen by the very same people.
///
/// A list known only by its owner (`owner:…`, shared with this person by
/// someone else) matches no other folder: on its owner's device the same two
/// collections read as other audiences, and the two devices would read
/// different folders (review 29 R29-14).
pub fn folders_seen(list: &Seen, others: &[Seen]) -> std::collections::BTreeSet<std::path::PathBuf> {
    let owner_only = list.people.iter().all(|p| p.starts_with("owner:"));
    let mut out: std::collections::BTreeSet<std::path::PathBuf> = others.iter().filter(|c| !owner_only && c.account == list.account && !c.people.is_empty() && c.people == list.people).map(|c| c.dir.clone()).collect();
    out.insert(list.dir.clone());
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
/// list you may only read is left as it is, the others written (review 27
/// R27-9); one with nothing new records an act that wrote nothing. Nothing before the object: nothing recorded.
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
        // A list someone shares with the person to read only: left as it is, the others
        // written (review 27 R27-9); the act says it in its line, never a refusal of all.
        if list.read_only {
            continue;
        }
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        let Some(task) = crate::tasks::task_of_text(&text, &e.zone) else { continue };
        if !task.brings || !task.status.is_open() || crate::health::is_errand(&task, &objects::recorded_errands()) {
            continue;
        }
        // Shared: what everyone sharing it sees alone, which every person's Sioul reads alike.
        let shared = list.audience() > 1;
        let seen_in = if shared { shared_folders(&list, &(e.all_lists)()) } else { Default::default() };
        let seen = |key: &str| std::path::Path::new(key).parent().is_some_and(|d| seen_in.contains(d));
        let mine = |e_uid: &str| own.events.get(e_uid).map(|o| o.needs.iter().filter_map(|n| needs::parse(n)).collect::<Vec<_>>());
        let (sources, held) = list_state(&task, shared, &tasks, &events, mine, seen);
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
