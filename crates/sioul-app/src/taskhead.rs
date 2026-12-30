// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the head of Tasks asks (docs/tasks.md, "The head of Tasks"): one
//! display shared by Liste, Tableau and Gantt, kept with every full view's
//! (`viewdisplay`, "tasks": the states, the domains, the categories, the
//! project, whom, the order), which agents read and set (MCP
//! `view_display`). The rarer criteria, the kind, the days and a date asked
//! or not, and the words searched, are this window's: the kind kept with
//! the page's choices (`WorkState`), the others until it closes. Now and
//! the day are doors: they follow none of it.

use crate::backend::{QtThread, Shared, tr};
use crate::work::WorkState;
use serde::{Deserialize, Serialize};
use sioul_core::areas::{Area, TaskAreas};
use sioul_core::taskview::{self, Filter};
use sioul_core::tasks::{Status, Task};
use sioul_core::viewdisplay::{self, Display};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The view's name among the displays.
pub(crate) const VIEW: &str = "tasks";

/// The rarer criteria (« Plus de critères… »), as the window gives and reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Criteria {
    /// A kind's id, `taskview::NONE`, or "" for every one.
    pub kind: String,
    /// The days, "2026-12-18"; "" for no end.
    pub from: String,
    pub to: String,
    /// "yes" with a date asked, "no" without, "" both.
    pub dated: String,
}

/// The display as the Tasks job reads it: the window's, else the file's.
pub(crate) fn display(shared: &Shared) -> Display {
    crate::viewdisplays::now(shared, VIEW)
}

/// The states ticked; the open ones when none is said.
fn states(display: &Display) -> Vec<Status> {
    display.states.as_ref().map_or_else(|| vec![Status::NeedsAction, Status::InProcess], |said| said.iter().filter_map(|id| Status::of_id(id)).collect())
}

/// The order by the list's word (`taskview::list`): the display's "due" is its "deadline".
pub(crate) fn order(display: &Display) -> &str {
    match display.sort.as_str() {
        "" => "project",
        "due" => "deadline",
        other => other,
    }
}

/// The domains that show: those ticked, or, with « Selon vos heures », those
/// the hours admit now (`said`); None for every one.
fn areas(display: &Display, said: Area) -> Option<Area> {
    let ticked = if display.hours {
        said
    } else {
        Area::parse(&display.areas.as_ref()?.join("+")).unwrap_or_default()
    };
    (ticked != Area::ALL).then_some(ticked)
}

/// The tasks of no domain that shows, by UID: a task counts for each of its
/// domains (`TaskAreas::of`; one that says nothing is of every domain).
fn out_of_areas(display: &Display, said: Area, tasks: &[Task], of: &TaskAreas) -> BTreeSet<String> {
    let Some(shown) = areas(display, said) else { return BTreeSet::new() };
    let common = |a: Area| a.meets(shown);
    tasks.iter().filter(|t| !common(of.of(t))).map(|t| t.uid.clone()).collect()
}

/// The tasks « Date passée » leaves out, by UID (TODO 15ed): those asked before
/// `today` and still open once hidden, every other one once asked alone.
fn out_of_passed(display: &Display, tasks: &[Task], today: jiff::civil::Date) -> BTreeSet<String> {
    let only = match display.passed.as_str() {
        "only" => true,
        "hidden" => false,
        _ => return BTreeSet::new(),
    };
    tasks.iter().filter(|t| sioul_core::days::asked_before(t, tasks, today).is_some() != only).map(|t| t.uid.clone()).collect()
}

/// What the head asks of the full views, over `base` (the hours and the
/// lists, which are not the head's). `said`: the domains the hours admit now.
pub(crate) fn filter(display: &Display, criteria: &Criteria, base: Filter, said: Area, tasks: &[Task], of: &TaskAreas) -> Filter {
    let day = |text: &str| text.trim().parse().ok();
    Filter {
        kind: criteria.kind.clone(),
        category: String::new(),
        assignee: display.own.clone(),
        project: display.project.clone(),
        states: states(display),
        categories: display.categories.clone(),
        from: day(&criteria.from),
        to: day(&criteria.to),
        dated: match criteria.dated.as_str() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        },
        uids_off: {
            let mut off = out_of_areas(display, said, tasks, of);
            off.extend(out_of_passed(display, tasks, sioul_core::zone::now().date()));
            off
        },
        reverse: display.reverse,
        ..base
    }
}

/// The same for the views that list by themselves nothing the words find
/// (the board, the Gantt): the tasks the words leave out, by name; and, once
/// « Liste »'s État departs from its usual state (`display.states` said), the
/// tasks of a state it does not tick (decided on 22 December 2026, 16o:
/// every Tasks view follows « Liste »'s filters). Until then the board keeps
/// its column of what was done lately.
pub(crate) fn with_words(full: &Filter, display: &Display, query: &str, tasks: &[Task]) -> Filter {
    let mut narrowed = full.clone();
    if !query.trim().is_empty() {
        narrowed.uids_off.extend(tasks.iter().filter(|t| !taskview::holds_words(t, query)).map(|t| t.uid.clone()));
    }
    if display.states.is_some() && !full.states.is_empty() {
        narrowed.uids_off.extend(tasks.iter().filter(|t| !full.states.contains(&t.status)).map(|t| t.uid.clone()));
    }
    narrowed
}

/// The choices an older Sioul kept in `tasks-view.toml` (the order, « Done
/// too », a project, a category, whom), as the display that says the same;
/// None when it kept none.
fn kept_before(state: &WorkState) -> Option<Display> {
    let sort = match state.by.as_str() {
        "list" => "list",
        "deadline" => "due",
        _ => "",
    };
    let old = Display {
        states: state.done.then(|| ["needs-action", "in-process", "completed"].map(String::from).to_vec()),
        categories: Some(state.filter.category.clone()).filter(|c| !c.is_empty()).into_iter().collect(),
        project: state.project.clone(),
        own: state.filter.assignee.clone(),
        sort: sort.into(),
        ..Display::default()
    };
    (old != Display::default()).then_some(old)
}

/// Those choices taken into the display, once: into a display that says
/// nothing yet, then emptied where they were, so that a display given back
/// its usual state never finds them again.
pub(crate) fn take_kept_before(shared: &Shared) {
    let taken = {
        let Ok(mut state) = shared.work.lock() else { return };
        let Some(old) = kept_before(&state) else { return };
        (state.by, state.done, state.project) = (String::new(), false, String::new());
        (state.filter.category, state.filter.assignee) = (String::new(), String::new());
        (old, shared.view_writer.copy(&state))
    };
    if display(shared) == Display::default() {
        if let Err(e) = viewdisplay::set_in(&viewdisplay::path(), VIEW, &taken.0) {
            eprintln!("sioul: how Tasks was left could not be moved to the views' displays ({e})");
            return;
        }
        crate::viewdisplays::hold(shared, VIEW, taken.0);
    }
    shared.view_writer.keep(Some(taken.1));
}

/// The kept choices that match nothing any more dropped (`Filter::drop_vanished`),
/// from the display too; the names dropped, to be said once.
/// A kept category is checked against the tasks in view (decided 14 December 2026): of the
/// project chosen, on the lists not in `lists_off` (those left out by the person's own word).
pub(crate) fn drop_vanished(shared: &Shared, display: &mut Display, criteria: &mut Criteria, tasks: &[Task], kinds: &[String], lists_off: &std::collections::BTreeSet<String>) -> Vec<String> {
    let mut asked = Filter { kind: criteria.kind.clone(), categories: display.categories.clone(), assignee: display.own.clone(), ..Filter::default() };
    let view = Filter { project: display.project.clone(), lists_off: lists_off.clone(), ..Filter::default() };
    let dropped = asked.drop_vanished_in(tasks, kinds, |t| view.shown_for_categories(t));
    if dropped.is_empty() {
        return dropped;
    }
    (display.categories, display.own) = (asked.categories, asked.assignee);
    if criteria.kind != asked.kind {
        criteria.kind = asked.kind;
        let kept = shared.work.lock().ok().map(|mut state| {
            state.criteria = criteria.clone();
            state.filter.kind = criteria.kind.clone();
            shared.view_writer.copy(&state)
        });
        shared.view_writer.keep(kept);
    }
    if viewdisplay::set_in(&viewdisplay::path(), VIEW, display).is_ok() {
        crate::viewdisplays::hold(shared, VIEW, display.clone());
    }
    dropped
}

/// The rarer criteria asked by the window (JSON, `Criteria`); the kind kept for next time.
pub(crate) fn set_criteria(qt: &QtThread, shared: &Arc<Shared>, text: &str) {
    let Ok(asked) = serde_json::from_str::<Criteria>(text) else { return };
    let kept = shared.work.lock().ok().map(|mut state| {
        state.filter.kind = asked.kind.clone();
        state.criteria = asked;
        shared.view_writer.copy(&state)
    });
    shared.view_writer.keep(kept);
    crate::work::show_work(qt, shared);
}

/// The words searched, in every full view of Tasks; never kept.
pub(crate) fn search(qt: &QtThread, shared: &Arc<Shared>, words: &str) {
    if let Ok(mut state) = shared.work.lock() {
        if state.query == words {
            return;
        }
        state.query = words.to_string();
    }
    crate::work::show_work(qt, shared);
}

/// Said when a kept choice was dropped.
pub(crate) fn vanished_said(name: String) -> String {
    let mut args = sioul_core::i18n::args();
    args.set("name", name);
    tr().text("task-filter-vanished", Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(uid: &str, area: &str) -> Task {
        Task { uid: uid.into(), title: uid.into(), area: area.into(), estimate: 15, ..Task::default() }
    }

    /// The display's words become what the views ask: the open states unless
    /// said, a category of none, a domain left out, « Selon vos heures ».
    #[test]
    fn the_display_becomes_the_views_filter() {
        let tasks = [task("desk", "work"), task("forms", "admin"), task("piano", "leisure"), task("any", "")];
        let of = TaskAreas::usual();
        let uids = |display: &Display, said: Area| {
            let asked = filter(display, &Criteria::default(), Filter::default(), said, &tasks, &of);
            tasks.iter().filter(|t| asked.wants(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(uids(&Display::default(), Area::WORK), ["desk", "forms", "piano", "any"], "every domain, whatever the hour");
        let work = Display { areas: Some(vec!["work".into()]), ..Display::default() };
        assert_eq!(uids(&work, Area::LEISURE), ["desk", "any"]);
        let hours = Display { hours: true, ..work.clone() };
        assert_eq!(uids(&hours, Area::LEISURE), ["piano", "any"], "as the hours say, not the ticks");
        assert_eq!(filter(&Display::default(), &Criteria::default(), Filter::default(), Area::ALL, &tasks, &of).states, [Status::NeedsAction, Status::InProcess]);
        let asked = filter(&Display { sort: "due".into(), reverse: true, ..Display::default() }, &Criteria { dated: "no".into(), from: "2026-12-18".into(), to: "half".into(), kind: "none".into() }, Filter::default(), Area::ALL, &tasks, &of);
        assert_eq!((asked.dated, asked.from.map(|d| d.to_string()), asked.to, asked.reverse), (Some(false), Some("2026-12-18".into()), None, true));
        assert_eq!(order(&Display { sort: "due".into(), ..Display::default() }), "deadline");
        assert_eq!(order(&Display::default()), "project");
        // The words narrow the board and the Gantt too.
        let narrowed = with_words(&Filter::default(), &Display::default(), "PIA", &tasks);
        assert_eq!(tasks.iter().filter(|t| narrowed.wants(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["piano"]);
    }

    /// « Date passée » (TODO 15ed): shown with the rest, hidden, or alone; a task done, or asked
    /// today, is none of them.
    #[test]
    fn what_was_asked_before_today_is_shown_hidden_or_alone() {
        let dated = |uid: &str, due: &str| Task { due: due.into(), ..task(uid, "work") };
        let tasks = [dated("before", "2001-01-01"), dated("ahead", "2999-01-01"), task("undated", "work"), Task { status: Status::Completed, ..dated("done", "2001-01-01") }];
        let shown = |passed: &str| {
            let asked = filter(&Display { passed: passed.into(), ..Display::default() }, &Criteria::default(), Filter::default(), Area::ALL, &tasks, &TaskAreas::usual());
            tasks.iter().filter(|t| asked.wants(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(shown(""), ["before", "ahead", "undated", "done"]);
        assert_eq!(shown("hidden"), ["ahead", "undated", "done"]);
        assert_eq!(shown("only"), ["before"]);
        assert!(out_of_passed(&Display { passed: "hidden".into(), ..Display::default() }, &[dated("today", "2026-12-30")], jiff::civil::date(2026, 12, 30)).is_empty());
    }

    /// The board and the Gantt follow « Liste »'s État once it is said (16o): a
    /// task of a state not ticked leaves them; nothing said, every state as
    /// before (the board's column of what was done lately kept); no state left
    /// (an empty list), no filter.
    #[test]
    fn the_board_and_the_gantt_follow_the_list_s_state() {
        let mut done = task("done", "work");
        done.status = Status::Completed;
        let mut doing = task("doing", "work");
        doing.status = Status::InProcess;
        let tasks = [task("todo", "work"), doing, done];
        let of = TaskAreas::usual();
        let shown = |display: &Display| {
            let full = filter(display, &Criteria::default(), Filter::default(), Area::ALL, &tasks, &of);
            let board = with_words(&full, display, "", &tasks);
            tasks.iter().filter(|t| board.wants(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(shown(&Display::default()), ["todo", "doing", "done"], "nothing said: every state, as before");
        let done_only = Display { states: Some(vec!["completed".into()]), ..Display::default() };
        assert_eq!(shown(&done_only), ["done"], "Done alone ticked in « Liste »");
        let doing_only = Display { states: Some(vec!["in-process".into()]), ..Display::default() };
        assert_eq!(shown(&doing_only), ["doing"]);
        assert_eq!(shown(&Display { states: Some(Vec::new()), ..Display::default() }), ["todo", "doing", "done"], "no state left: no filter");
        let source = include_str!("work.rs");
        assert!(source.contains("crate::taskhead::with_words(&full_filter, &display, &state.query, &desk.loaded.tasks)"), "the board and the Gantt are made with it");
    }

    /// The choices kept by an older Sioul say the same in the display; none kept, nothing taken.
    #[test]
    fn the_choices_kept_before_are_the_display_s() {
        assert_eq!(kept_before(&WorkState::default()), None);
        let mut state = WorkState { by: "deadline".into(), done: true, project: "garden".into(), ..WorkState::default() };
        state.filter = Filter { category: "Home".into(), assignee: "alex@example.org".into(), kind: "call".into(), ..Filter::default() };
        let old = kept_before(&state).unwrap();
        assert_eq!((old.sort.as_str(), old.project.as_str(), old.own.as_str()), ("due", "garden", "alex@example.org"));
        assert_eq!(old.categories, ["Home"]);
        assert_eq!(old.states.unwrap().last().map(String::as_str), Some("completed"), "« Done too »");
        assert_eq!(kept_before(&WorkState { by: "project".into(), ..WorkState::default() }), None, "the usual order is nothing to take");
    }
}
