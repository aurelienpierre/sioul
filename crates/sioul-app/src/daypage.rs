// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « La journée », the page one writes on, in the window (bullet journal
//! 15o, phase 1; docs/days.md). Tasks ▸ « La journée » shows a day: what
//! Sioul places on it (its appointments, the plan's tasks, then those due or
//! starting that day: `days::placed`), then the lines written; the earlier
//! written days above it, by scrolling up. Nothing here runs on the window's
//! thread but the reading of what is asked:
//!
//! - `view` (the window's `ask("day-page", …)`): the days' files read on the
//!   asked kind's own thread (`days::read_day` joins a conflict copy in), the
//!   day's occurrences read there too.
//! - `offers` (`ask("day-offer", …)`): what the two buttons under the field
//!   would make of the words typed, « Tâche jeudi », « Rendez-vous jeudi,
//!   14:00 », before they make it.
//! - `write` (`day_write`): a line added, changed, struck, taken out, made a
//!   task or an appointment, or written again today (« Reprendre
//!   aujourd'hui »), on a thread of its own, under the file's lock
//!   (`filelock`, the agents' `write_day` takes the same), said with Undo.
//!   The window is told by `answered("day-written <token>", {problem})` and
//!   reads the page again.

use crate::backend::{QtThread, Shared, load_config, tr};
use cxx_qt_lib::QString;
use serde::Serialize;
use sioul_core::agentwrites::{FileChange, Said};
use sioul_core::days::{self, Edit, Line, Placed};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How many earlier written days come with a day at first; scrolling up asks for more.
pub(crate) const EARLIER: usize = 7;

/// A line of a day as the page shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct LineRow {
    /// Its line in the file: what a change names, with `was`.
    pub at: usize,
    /// The line as written (`Line::text`): the `was` of a change.
    pub was: String,
    /// What it says: the words, or a task's or an appointment's title as it is now.
    pub words: String,
    pub link: String,
    pub struck: bool,
    /// "line", "task" or "event".
    pub kind: &'static str,
    /// A task done or cancelled since.
    pub done: bool,
    /// A task's UID, an event's file: what opens its card; "" for a plain line.
    pub key: String,
    /// An appointment's start, for its card; 0 otherwise.
    pub start: i64,
    /// A plain line of the day shown that starts with an hour (« 15:00
    /// appeler la banque »): that hour on that day, Unix seconds, where the
    /// page puts it among the timed rows (`with_hours`); 0 otherwise. The
    /// line stays in the file as written.
    #[serde(default)]
    pub hour: i64,
}

/// A written day.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct DayRow {
    pub date: String,
    /// « Aujourd'hui, mercredi 23 décembre », « Lundi 21 décembre ».
    pub title: String,
    pub lines: Vec<LineRow>,
}

/// The page asked.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct PageShown {
    pub date: String,
    pub title: String,
    pub today: bool,
    /// What Sioul places on the day: appointments, then tasks.
    pub placed: Vec<Placed>,
    /// Today, « D'avant »: what was asked before today and is still open (`days::from_before`).
    #[serde(default)]
    pub before: Vec<Placed>,
    /// The day's lines.
    pub lines: Vec<LineRow>,
    /// The earlier written days, the oldest first (up to the number asked).
    pub earlier: Vec<DayRow>,
    /// Whether more written days come before those.
    pub more: bool,
    /// Whether the days' folder was ever said (else the first line asks it).
    pub folder_said: bool,
    /// The settings hold the days' folder: the page stops sending the one it was told (review 28 R28-14).
    pub folder_kept: bool,
    /// The folder proposed when it is asked: Obsidian's daily notes' one, else « Journées ».
    pub proposed: String,
    /// What Enter does: "line" or "task" (`days_enter`).
    pub enter: String,
    /// Why nothing could be read (no notes folder); "" otherwise.
    pub problem: String,
    /// Today, with a task dated today with an hour: « D'ici 18:15 : environ 1 h 35
    /// d'étapes, 2 h 40 de place. » (tasks-availability §4.6); "" otherwise.
    #[serde(default)]
    pub by_hour: String,
    /// Today's order is one set by hand (`work::put_in_day`): « Refaire le plan » forgets it.
    #[serde(default)]
    pub by_hand: bool,
}

/// A day as its head says it: « Aujourd'hui, mercredi 23 décembre »,
/// « Demain, … », else « Lundi 21 décembre » (its year when not this one's).
pub(crate) fn day_title(date: jiff::civil::Date, today: jiff::civil::Date) -> String {
    let named = tr().day_in(date, today);
    if date == today {
        format!("{}, {named}", tr().text("agenda-today", None))
    } else if today.tomorrow().is_ok_and(|t| t == date) {
        format!("{}, {named}", tr().text("agenda-tomorrow", None))
    } else {
        let mut chars = named.chars();
        chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
    }
}

/// The days' folder: the one said (`folder`, the first line's answer, before
/// the settings' writer has it), else the settings', in the notes folder.
fn days_dir(config: &sioul_core::config::Config, folder: &str) -> Option<PathBuf> {
    if folder.trim().is_empty() { config.days_dir() } else { config.notes_root_path().map(|root| root.join(days::folder_of(folder))) }
}

/// A day's lines as rows: a tied line says what it is tied to as it is now
/// (a task's title and whether it is done, an appointment's title and time),
/// its words as written when that thing is gone.
pub(crate) fn rows(text: &str, tasks: &[sioul_core::tasks::Task], events: &[sioul_core::agenda::EventRef]) -> Vec<LineRow> {
    days::page_of(text)
        .lines
        .into_iter()
        .map(|(at, line)| {
            let was = line.text();
            let id = sioul_core::links::id_of(&line.link);
            let mut row = LineRow { at, was, words: line.words.clone(), link: line.link.clone(), struck: line.struck, kind: "line", done: false, key: String::new(), start: 0, hour: 0 };
            match sioul_core::links::kind_of(&line.link) {
                _ if line.link.is_empty() => {}
                sioul_core::links::Kind::Task => {
                    row.kind = "task";
                    row.key = id.clone();
                    if let Some(task) = tasks.iter().find(|t| t.uid == id) {
                        row.words = task.title.clone();
                        row.done = !task.status.is_open();
                    }
                }
                sioul_core::links::Kind::Event => {
                    row.kind = "event";
                    if let Some(event) = events.iter().find(|e| e.uid == id) {
                        row.words = event.summary.clone();
                        row.key = event.key.clone();
                        row.start = event.start;
                    }
                }
                _ => {}
            }
            row
        })
        .collect()
}

/// The plain lines of `day` that start with an hour (`days::hour_first`)
/// take that hour on that day (`LineRow::hour`), so that the page puts them
/// among its timed rows; a line changed to another hour moves with it.
/// Nothing is written: the hour is read from the words each time.
pub(crate) fn with_hours(lines: &mut [LineRow], day: jiff::civil::Date, zone: &jiff::tz::TimeZone) {
    for line in lines.iter_mut() {
        line.hour = match days::hour_first(&line.words) {
            Some((h, m)) if line.kind == "line" => day.at(h, m, 0, 0).to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second()),
            _ => 0,
        };
    }
}

/// The page of `date` ("" for today) with `earlier` written days before it,
/// read off the window's thread (the asked kind "day-page").
pub(crate) fn view(shared: &Shared, asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let now = sioul_core::zone::now();
    let today = now.date();
    let date = asked["date"].as_str().and_then(|d| d.get(..10)).and_then(|d| d.parse().ok()).unwrap_or(today);
    let earlier = asked["earlier"].as_u64().map_or(EARLIER, |n| usize::try_from(n).unwrap_or(EARLIER)).min(400);
    // The folder the page was told at the first line, until the settings hold it (review 28 R28-14).
    let told = asked["folder"].as_str().unwrap_or_default().trim().to_string();
    let config = load_config();
    let loaded = crate::work::loaded(shared);
    let zone = sioul_core::zone::current();
    let midnight = date.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let next = date.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(midnight + 86_400, |z| z.timestamp().as_second());
    let (removed, skipped) = crate::mail::hidden_pim(shared);
    let occurrences = crate::agenda::occurrences_between(midnight, next, &removed, &skipped, &loaded.tasks);
    let shown = (date == today).then(crate::work::plan_shown).flatten().filter(|s| s.made_on == today);
    let laid = shown.as_ref().map(|s| s.today.clone());
    // The tasks put back for later today (« Pas maintenant »): their rows say so (tasks-availability §4.4).
    let later = shown.as_ref().map(|s| s.plan().later.clone()).unwrap_or_default();
    let mut placed = days::placed(date, &zone, laid.as_ref(), &occurrences, &loaded.tasks, &later);
    // A task put back says its moment on its row, as Now's fold does (tasks-availability §4.4).
    if let Some(shown) = shown.as_ref() {
        let filter = sioul_core::taskview::Filter::default();
        let cx = sioul_core::taskview::Context { filter: &filter, offices: sioul_core::taskview::Offices::always(), tasks: &loaded.tasks, plan: shown.plan(), today, tr: tr(), projects: &loaded.projects, spent: &std::collections::BTreeMap::new(), stopped: &std::collections::BTreeMap::new(), outings: &std::collections::BTreeMap::new() };
        for row in placed.iter_mut().filter(|p| p.put_back && !p.done) {
            row.put_back_said = sioul_core::taskview::put_back_words(&cx, &row.key);
        }
    }
    let mut before = shown.as_ref().map(|s| days::placed_from_before(date, laid.as_ref(), &loaded.tasks, &later, s.aside(), &sioul_core::agendas::out_of_plan(&config))).unwrap_or_default();
    // « Pas aujourd'hui » says what it does on a turn worked on (PutOffMenu.qml says it the same way).
    if date == today && placed.iter().chain(&before).any(|p| p.skips && !p.done) {
        let spent = sioul_core::timelog::spent_now(&sioul_core::timelog::sessions(), &loaded.tasks, &zone);
        for row in placed.iter_mut().chain(before.iter_mut()).filter(|p| p.skips && !p.done) {
            row.worked = loaded.tasks.iter().find(|t| t.uid == row.key).is_some_and(|t| sioul_core::turns::worked_now(t, &loaded.tasks, &spent) > 0);
        }
    }
    // A date asked that is behind is said as the date it was (docs/tasks.md).
    for row in placed.iter_mut().chain(before.iter_mut()) {
        if let Ok(asked) = row.asked.parse() {
            let mut args = sioul_core::i18n::args();
            args.set("date", tr().day_in(asked, today));
            row.asked_said = tr().text("day-row-asked", Some(&args));
        }
    }
    // The time budget to an hour of today, in the page's head (T8).
    let by_hour = laid.as_ref().map(|laid| crate::work::hour_budget_line(days::by_the_hour(laid, &days::of_the_day(date, &zone, Some(laid), &loaded.tasks, &later), now.timestamp().as_second()))).unwrap_or_default();
    let mut page = PageShown {
        date: date.to_string(),
        title: day_title(date, today),
        today: date == today,
        placed,
        before,
        lines: Vec::new(),
        earlier: Vec::new(),
        more: false,
        folder_said: config.days_folder.as_deref().is_some_and(|f| !f.trim().is_empty()) || !told.is_empty(),
        folder_kept: config.days_folder.as_deref().is_some_and(|f| !f.trim().is_empty()),
        proposed: String::new(),
        enter: config.days_enter.clone().filter(|e| e == "task").unwrap_or_else(|| "line".into()),
        problem: String::new(),
        by_hour,
        by_hand: shown.as_ref().is_some_and(|s| !s.settings().hand.is_empty()),
    };
    let Some(dir) = days_dir(&config, &told) else {
        page.problem = tr().text("error-no-store", None);
        return crate::backend::json(&page);
    };
    if !page.folder_said {
        page.proposed = config.notes_root_path().map(|root| days::proposed_folder(&root)).unwrap_or_else(|| days::FOLDER.to_string());
    }
    // The folder listed once for every day shown (review 28 R28-15); the notes' lock in the state folder (R28-2).
    let state = sioul_core::config::state_dir();
    let names = days::names_in(&dir);
    page.lines = rows(&days::read_day_among(&state, &dir, &names, date).0, &loaded.tasks, &loaded.events);
    with_hours(&mut page.lines, date, &zone);
    let before: Vec<jiff::civil::Date> = days::written_days_among(&names).into_iter().filter(|d| *d < date).collect();
    page.more = before.len() > earlier;
    for day in before.iter().skip(before.len().saturating_sub(earlier)) {
        let lines = rows(&days::read_day_among(&state, &dir, &names, *day).0, &loaded.tasks, &loaded.events);
        if !lines.is_empty() {
            page.earlier.push(DayRow { date: day.to_string(), title: day_title(*day, today), lines });
        }
    }
    crate::backend::json(&page)
}

/// What the two buttons under the field say of `words` written on `date`
/// before they make anything: {task, event}, « Tâche jeudi », « Rendez-vous
/// jeudi, 14:00 » (the asked kind "day-offer", off the window's thread).
pub(crate) fn offers(shared: &Shared, asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let date = asked["date"].as_str().and_then(|d| d.get(..10)).and_then(|d| d.parse().ok()).unwrap_or(today);
    let words = asked["words"].as_str().unwrap_or_default();
    let made = made_of(shared, words, date, today);
    serde_json::json!({
        "words": words,
        "task": offer_words("day-offer-task", made.task_day, today, None),
        "event": offer_words("day-offer-event", Some(made.event_day), today, made.time),
    })
    .to_string()
}

/// « Tâche », « Tâche jeudi »; « Rendez-vous jeudi, 14:00 »: the button's
/// word, then the day, then the hour, as far as each is said.
fn offer_words(id: &str, day: Option<jiff::civil::Date>, today: jiff::civil::Date, time: Option<(i8, i8)>) -> String {
    let mut words = tr().text(id, None);
    if let Some(day) = day {
        words = format!("{words} {}", short_day(day, today));
    }
    if let Some((h, m)) = time {
        words = format!("{words}, {h:02}:{m:02}");
    }
    words
}

/// « aujourd'hui », « demain », « jeudi » within the week, else « jeudi 7 janvier ».
fn short_day(day: jiff::civil::Date, today: jiff::civil::Date) -> String {
    if day == today {
        tr().text("day-today", None)
    } else if today.tomorrow().is_ok_and(|t| t == day) {
        tr().text("day-tomorrow", None)
    } else if day > today && day.since(today).is_ok_and(|s| s.get_days() < 7) {
        tr().text(&format!("weekday-{}", day.weekday().to_monday_one_offset()), None)
    } else {
        tr().day_in(day, today)
    }
}

/// What a line's words make: the task's form (its date words read), the day
/// the task is for (the day said, else the page's day when it is not today,
/// else none: the plan lays it), the appointment's day and hour.
pub(crate) struct Made {
    pub task: sioul_core::tasks::TaskEdit,
    pub task_day: Option<jiff::civil::Date>,
    pub event_title: String,
    pub event_day: jiff::civil::Date,
    pub time: Option<(i8, i8)>,
}

pub(crate) fn made_of(shared: &Shared, words: &str, page: jiff::civil::Date, today: jiff::civil::Date) -> Made {
    let loaded = crate::work::loaded(shared);
    let projects: Vec<String> = loaded.projects.iter().map(|c| c.id.clone()).collect();
    let kinds = load_config().task_kinds(tr());
    made_with(words, page, today, &projects, &kinds)
}

/// `made_of`, given the projects and the task kinds.
pub(crate) fn made_with(words: &str, page: jiff::civil::Date, today: jiff::civil::Date, projects: &[String], kinds: &[(String, String)]) -> Made {
    let date_of = |text: &str| text.get(..10).and_then(|d| d.parse::<jiff::civil::Date>().ok());
    let mut task = sioul_core::capture::capture(words, page, projects, kinds).edit;
    let said = date_of(&task.start).or_else(|| date_of(&task.due));
    if said.is_none() && page != today && task.start.is_empty() {
        task.start = page.to_string();
    }
    let task_day = said.or((page != today).then_some(page));
    let (rest, time) = days::time_in(words);
    let event = sioul_core::capture::capture(&rest, page, projects, kinds).edit;
    let event_day = date_of(&event.start).or_else(|| date_of(&event.due)).unwrap_or(page);
    let event_title = if event.title.trim().is_empty() { days::plain(&rest) } else { event.title };
    Made { task, task_day, event_title, event_day, time }
}

/// The local form of an appointment made from a line: at its hour for the
/// usual length, else a whole day that keeps no time busy.
pub(crate) fn event_form(made: &Made, minutes: i64) -> serde_json::Value {
    match made.time {
        Some((h, m)) => {
            let start = made.event_day.at(h, m, 0, 0);
            let end = start.checked_add(jiff::Span::new().minutes(minutes.max(5))).unwrap_or(start);
            let end = if end.date() != start.date() { made.event_day.at(23, 59, 0, 0) } else { end };
            let at = |t: jiff::civil::DateTime| t.strftime("%Y-%m-%dT%H:%M").to_string();
            serde_json::json!({ "title": made.event_title, "start": at(start), "end": at(end), "all_day": false, "location": "", "notes": "", "repeat": "", "every": 1, "margins": { "before": 0, "after": 0 }, "demands": {}, "remind": "" })
        }
        None => serde_json::json!({ "title": made.event_title, "start": made.event_day.to_string(), "end": made.event_day.to_string(), "all_day": true, "busy": false, "location": "", "notes": "", "repeat": "", "every": 1, "margins": { "before": 0, "after": 0 }, "demands": {}, "remind": "" }),
    }
}

/// One line of a day written under the notes' lock (`notes::with_lock_in`,
/// the one every writer of notes and the plain sync take; review 28 R28-2):
/// the day's conflict copies joined in memory first (`days::join_of`), the
/// edit checked on that text, and only then the page written once and the
/// copies it holds taken out (`days::write_join`; R28-3: a refusal joins and
/// removes nothing). What changed, for its Undo (the page as it was before
/// both, and each copy taken out). Refused when the line changed since the
/// page showed it (another device, an agent, another program).
pub(crate) fn write_line(state: &Path, dir: &Path, day: jiff::civil::Date, edit: &Edit) -> Result<Vec<FileChange>, String> {
    crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    sioul_core::notes::with_lock_in(state, || {
        let join = days::join_of(dir, day);
        let after = days::edited(&join.text, day, edit).map_err(|refused| match refused {
            days::Refused::Stale => tr().text("day-line-changed", None),
            days::Refused::Empty => tr().text("day-line-empty", None),
        })?;
        days::write_join(dir, day, &join, &after)
    })
}

/// What the window asks of a line (`day_write`'s JSON).
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Order {
    /// Told back with the answer: `answered("day-written <token>", …)`.
    pub token: String,
    pub date: String,
    /// "add", "change", "strike", "unstrike", "remove", "task", "event", "again".
    pub action: String,
    /// The line's place in the file; -1 for words not written yet.
    pub at: i64,
    /// The line as the page showed it (`LineRow::was`).
    pub was: String,
    pub words: String,
    /// The days' folder said at the first line ("": the settings').
    pub folder: String,
}

/// A line written as asked, on a thread of its own; said with Undo; the
/// window told with `answered("day-written <token>", {problem})`.
pub(crate) fn write(qt: &QtThread, shared: &Arc<Shared>, order: &str) {
    let order: Order = serde_json::from_str(order).unwrap_or_default();
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("daypage", move || {
        let problem = match written(&qt, &shared, &order) {
            Ok(()) => String::new(),
            Err(problem) => {
                crate::backend::set_status(&qt, problem.clone());
                problem
            }
        };
        tell_written(&qt, &order.token, &problem);
    });
}

/// The page told that a write ended (or was undone): it reads itself again.
fn tell_written(qt: &QtThread, token: &str, problem: &str) {
    let key = format!("day-written {token}");
    let answer = serde_json::json!({ "problem": problem }).to_string();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().answered(QString::from(&key), QString::from(&answer)));
}

/// The words said for Undo of each action.
fn said_of(action: &str) -> &'static str {
    match action {
        "change" => "day-said-changed",
        "strike" => "day-said-struck",
        "unstrike" => "day-said-unstruck",
        "remove" => "day-said-removed",
        "task" => "day-said-task",
        "event" => "day-said-event",
        "again" => "day-said-again",
        _ => "day-said-added",
    }
}

fn written(qt: &QtThread, shared: &Arc<Shared>, order: &Order) -> Result<(), String> {
    let today = sioul_core::zone::now().date();
    let date: jiff::civil::Date = order.date.get(..10).and_then(|d| d.parse().ok()).unwrap_or(today);
    let config = load_config();
    let dir = days_dir(&config, &order.folder).ok_or_else(|| tr().text("error-no-store", None))?;
    let state = sioul_core::config::state_dir();
    // The folder said at the first line: kept in the settings, by their writer (the window sent it too).
    let at = usize::try_from(order.at).ok();
    let target = || at.ok_or_else(|| tr().text("day-line-changed", None));
    let mut files: Vec<FileChange> = Vec::new();
    let mark = crate::mail::pending_mark(shared);
    match order.action.as_str() {
        "add" => files.extend(write_line(&state, &dir, date, &Edit::Add(Line::of(&order.words).ok_or_else(|| tr().text("day-line-empty", None))?))?),
        "change" => files.extend(write_line(&state, &dir, date, &Edit::Change { at: target()?, was: order.was.clone(), words: order.words.clone() })?),
        "strike" | "unstrike" => files.extend(write_line(&state, &dir, date, &Edit::Strike { at: target()?, was: order.was.clone(), on: order.action == "strike" })?),
        "remove" => files.extend(write_line(&state, &dir, date, &Edit::Remove { at: target()?, was: order.was.clone() })?),
        // « Reprendre aujourd'hui »: the line written again on today's page; the old one stays.
        "again" => files.extend(write_line(&state, &dir, today, &Edit::Add(Line::of(&order.words).ok_or_else(|| tr().text("day-line-empty", None))?))?),
        "task" => {
            let made = made_of(shared, &order.words, date, today);
            if made.task.title.trim().is_empty() {
                return Err(tr().text("day-line-empty", None));
            }
            let uid = crate::work::make_task(qt, shared, &made.task)?;
            if let Some(task) = task_file(&uid) {
                files.push(task);
            }
            let link = sioul_core::links::task_uri(&uid);
            let tie = match at {
                Some(at) => Edit::Link { at, was: order.was.clone(), link, title: made.task.title.clone() },
                None => Edit::Add(Line { words: days::plain(&made.task.title), link, struck: false }),
            };
            match write_line(&state, &dir, date, &tie) {
                Ok(changes) => files.extend(changes),
                // The task stays made: said, its line left as it was.
                Err(problem) => crate::backend::set_status(qt, problem),
            }
        }
        "event" => {
            let made = made_of(shared, &order.words, date, today);
            if made.event_title.trim().is_empty() {
                return Err(tr().text("day-line-empty", None));
            }
            let calendar = sioul_core::agenda::default_calendar().ok_or_else(|| tr().text("dav-no-calendar", None))?;
            let form = event_form(&made, i64::from(config.agenda.new_event_minutes()));
            let path = crate::pim::make_event(qt, shared, &form.to_string(), &format!("{}/{}", calendar.account, calendar.id))?;
            let uid = crate::files::read_to_string(&path).ok().and_then(|text| sioul_core::agenda::event_ref(&text, &path.display().to_string(), &sioul_core::zone::current())).map(|r| r.uid).unwrap_or_default();
            if !uid.is_empty() {
                let link = sioul_core::links::event_uri(&uid);
                let tie = match at {
                    Some(at) => Edit::Link { at, was: order.was.clone(), link, title: made.event_title.clone() },
                    None => Edit::Add(Line { words: days::plain(&made.event_title), link, struck: false }),
                };
                match write_line(&state, &dir, date, &tie) {
                    Ok(changes) => files.extend(changes),
                    Err(problem) => crate::backend::set_status(qt, problem),
                }
            }
        }
        other => return Err(format!("day_write: {other}?")),
    }
    let line = tr().text(said_of(&order.action), None);
    let said = Said { at: 0, line: String::new(), files };
    let token = order.token.clone();
    crate::mail::offer_back(qt, shared, line.clone(), move |qt, shared| {
        let back = if said.put_back() {
            crate::work::show_work(qt, shared);
            String::new()
        } else {
            tr().text("undo-too-late", None)
        };
        tell_written(qt, &token, &back);
        back
    });
    // An appointment's own Undo (its card's) folded with the line's: one Undo for the press.
    crate::mail::fold_backs(qt, shared, &mark, line);
    Ok(())
}

/// A task's file as it is now, by its UID: what its Undo takes away again.
fn task_file(uid: &str) -> Option<FileChange> {
    let task = sioul_core::tasks::all(&sioul_core::zone::current()).into_iter().find(|t| t.uid == uid)?;
    Some(FileChange::of(Path::new(&task.key), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> jiff::civil::Date {
        jiff::civil::date(2026, 12, 15)
    }

    /// The decision of 23 December 2026: a written line that starts with an
    /// hour (« 15:00 appeler la banque », « 9h30 dentiste ») sits among the timed
    /// rows at that hour; a line without one, or with an hour further in, stays
    /// below; a line changed to another hour moves; the file is never rewritten.
    #[test]
    fn a_line_that_starts_with_an_hour_sits_at_that_hour() {
        let zone = jiff::tz::TimeZone::UTC;
        let at = |h: i8, m: i8| day().at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let text = "---\ndate: 2026-12-15\n---\n- 15:00 appeler la banque\n- acheter du pain\n- 9h30 dentiste\n- rappeler à 16h\n- [Zz](sioul:task/zz)\n";
        let mut lines = rows(text, &[], &[]);
        with_hours(&mut lines, day(), &zone);
        let hours: Vec<i64> = lines.iter().map(|l| l.hour).collect();
        assert_eq!(hours, [at(15, 0), 0, at(9, 30), 0, 0]);
        assert_eq!(lines[0].words, "15:00 appeler la banque", "the words as written");
        // Its hour changed: it moves with it.
        let changed = days::edited(text, day(), &days::Edit::Change { at: lines[0].at, was: lines[0].was.clone(), words: "10:15 appeler la banque".into() }).unwrap();
        let mut lines = rows(&changed, &[], &[]);
        with_hours(&mut lines, day(), &zone);
        assert_eq!(lines[0].hour, at(10, 15));
        assert!(changed.contains("- 10:15 appeler la banque\n") && changed.contains("- 9h30 dentiste\n"), "the file holds the lines as written: {changed}");
        // As French writes an hour, over two or three words (review 32 R32-9); a length is no hour.
        let read = |words: &str| days::hour_first(words);
        assert_eq!((read("9 h 30 dentiste"), read("9 h 30 dentiste"), read("9 h dentiste")), (Some((9, 30)), Some((9, 30)), Some((9, 0))));
        for length in ["2h de ménage", "3h30 de route", "1h pour le dossier", "2 h d’attente", "45 min", "1h of reading"] {
            assert_eq!(read(length), None, "{length}");
        }
        assert_eq!((read("15:00 appeler la banque"), read("rappeler à 16h"), read("14:00-15:00 réunion")), (Some((15, 0)), None, None));
        // Review 33 R33-6: « 9 h 5 » is 9:05; what reads an hour alone knows how many words it took.
        assert_eq!(read("9 h 5 dentiste"), Some((9, 5)));
        assert_eq!((days::hour_first_words("9 h 30"), days::hour_first_words("16:00"), days::hour_first_words("9 h 30 dentiste")), (Some(((9, 30), 3)), Some(((16, 0), 1)), Some(((9, 30), 3))));
    }

    /// A day's lines as the page shows them: a tied line says its task's
    /// title as it is now and whether it is done, an appointment its title,
    /// file and time; a thing gone keeps the words written.
    #[test]
    fn a_tied_line_says_what_it_is_tied_to_now() {
        let text = "---\ndate: 2026-12-15\n---\n- Le plombier\n- [Appeler](sioul:task/t-1)\n- ~~[Dentiste](sioul:event/e-1)~~\n- [Parti](sioul:task/gone)\n";
        let task = sioul_core::tasks::Task { uid: "t-1".into(), title: "Appeler le plombier".into(), status: sioul_core::tasks::Status::Completed, ..sioul_core::tasks::Task::default() };
        let event = sioul_core::agenda::EventRef { uid: "e-1".into(), key: "/c/e-1.ics".into(), summary: "Dentiste, Dr Martin".into(), start: 42, ..sioul_core::agenda::EventRef::default() };
        let rows = rows(text, &[task], &[event]);
        let seen: Vec<(usize, &str, &str, bool, bool, &str)> = rows.iter().map(|r| (r.at, r.kind, r.words.as_str(), r.done, r.struck, r.key.as_str())).collect();
        assert_eq!(seen, [(3, "line", "Le plombier", false, false, ""), (4, "task", "Appeler le plombier", true, false, "t-1"), (5, "event", "Dentiste, Dr Martin", false, true, "/c/e-1.ics"), (6, "task", "Parti", false, false, "gone")]);
        assert_eq!(rows[2].start, 42);
        assert_eq!(rows[1].was, "- [Appeler](sioul:task/t-1)", "a change names the line as written");
    }

    /// What a line makes: a task with the day it says, else the page's day
    /// when that is not today, else none; an appointment at the hour said,
    /// its words without the hour, on the day said or the page's.
    #[test]
    fn a_line_s_words_make_a_task_or_an_appointment() {
        let today = day();
        let tomorrow = today.tomorrow().unwrap();
        let plain = made_with("Racheter des piles", today, today, &[], &[]);
        assert_eq!((plain.task.title.as_str(), plain.task.start.as_str(), plain.task_day), ("Racheter des piles", "", None), "today: the plan lays it");
        let other = made_with("Racheter des piles", tomorrow, today, &[], &[]);
        assert_eq!((other.task.start.as_str(), other.task_day), ("2026-12-16", Some(tomorrow)), "another day's page: that day");
        let event = made_with("Dentiste à 14h30", tomorrow, today, &[], &[]);
        assert_eq!((event.event_title.as_str(), event.event_day, event.time), ("Dentiste", tomorrow, Some((14, 30))));
        let form = event_form(&event, 45);
        assert_eq!((form["start"].as_str(), form["end"].as_str(), form["all_day"].as_bool()), (Some("2026-12-16T14:30"), Some("2026-12-16T15:15"), Some(false)));
        let whole = event_form(&made_with("Fête de l'école", tomorrow, today, &[], &[]), 45);
        assert_eq!((whole["all_day"].as_bool(), whole["busy"].as_bool(), whole["start"].as_str()), (Some(true), Some(false), Some("2026-12-16")), "no hour: a whole day that keeps no time busy");
        let late = event_form(&made_with("Train 23:40", today, today, &[], &[]), 45);
        assert_eq!(late["end"].as_str(), Some("2026-12-15T23:59"), "never past midnight");
    }

    /// A line written, changed, struck and taken out under the file's lock;
    /// each change carries what Undo puts back; a line changed since is
    /// refused and nothing is written.
    #[test]
    fn a_line_is_written_under_the_lock_and_undone() {
        let dir = std::env::temp_dir().join(format!("sioul-daypage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The notes' lock in a state folder beside the notes, never in them (review 28 R28-2).
        let state = dir.with_extension("state");
        std::fs::create_dir_all(&state).unwrap();
        let first = write_line(&state, &dir, day(), &Edit::Add(Line::of("Le plombier").unwrap())).unwrap();
        assert_eq!(first[0].before, None, "a first line makes the day's file");
        let text = std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap();
        assert_eq!(text, "---\ndate: 2026-12-15\n---\n- Le plombier\n");
        let struck = write_line(&state, &dir, day(), &Edit::Strike { at: 3, was: "- Le plombier".into(), on: true }).unwrap();
        assert_eq!(struck[0].before.as_deref(), Some(text.as_str()));
        assert!(write_line(&state, &dir, day(), &Edit::Remove { at: 3, was: "- Le plombier".into() }).is_err(), "changed since: refused");
        assert!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap().contains("~~Le plombier~~"), "nothing written on a refusal");
        let said = Said { at: 0, line: String::new(), files: struck };
        assert!(said.put_back());
        assert_eq!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap(), text, "Undo puts the line back");
        // A copy from another device: joined in at the next line written, taken out, and
        // both put back by one Undo (review 27 R27-1, R27-2).
        std::fs::write(dir.join("2026-12-15 (conflict 2026-12-15 16.05).md"), "---\ndate: 2026-12-15\n---\n- Le plombier\n\nUn paragraphe écrit ailleurs.\n").unwrap();
        let before = std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap();
        let joined = write_line(&state, &dir, day(), &Edit::Add(Line::of("Encore").unwrap())).unwrap();
        let page = std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap();
        assert!(page.contains("Un paragraphe écrit ailleurs.") && page.contains("- Encore"), "{page}");
        assert!(!dir.join("2026-12-15 (conflict 2026-12-15 16.05).md").exists());
        assert_eq!(joined.len(), 2, "the page and the copy taken out");
        assert!(Said { at: 0, line: String::new(), files: joined }.put_back());
        assert_eq!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap(), before);
        assert!(dir.join("2026-12-15 (conflict 2026-12-15 16.05).md").exists(), "the copy put back");
        // Refused beside a copy (review 28 R28-3): the copy stays, the page as it was.
        let page = std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap();
        assert!(write_line(&state, &dir, day(), &Edit::Remove { at: 3, was: "- Someone else's words".into() }).is_err());
        assert!(dir.join("2026-12-15 (conflict 2026-12-15 16.05).md").exists(), "a refusal joins nothing and removes nothing");
        assert_eq!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap(), page);
        assert!(!days::names_in(&dir).iter().any(|n| n.starts_with('.')), "no lock file in the notes");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&state);
    }

    /// The head of a day: today and tomorrow named, another day with a capital.
    #[test]
    fn a_day_s_title_names_today_and_tomorrow() {
        let today = day();
        assert!(day_title(today, today).starts_with(&tr().text("agenda-today", None)));
        assert!(day_title(today.tomorrow().unwrap(), today).starts_with(&tr().text("agenda-tomorrow", None)));
        let other = day_title(today.yesterday().unwrap(), today);
        assert!(other.chars().next().is_some_and(char::is_uppercase), "{other}");
    }
}
