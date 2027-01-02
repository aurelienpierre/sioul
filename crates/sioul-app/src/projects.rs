// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Projects, time and invoices, for the window: a project's page, the Time
//! page, time noted by hand, "Make the invoice" (a draft of the project's
//! unbilled hours, opened in Money ▸ Invoices' editor: `invoices`), its
//! invoices printed again and paid.

use crate::backend::{QtThread, Shared, json, load_config, say, tr};
use crate::work::{self, loaded};
#[cfg(test)]
use jiff::Zoned;
use jiff::civil::Date;
use serde::Deserialize;
use sioul_core::budget;
use sioul_core::projects::{self, ProjectEdit, ProjectStore};
use sioul_core::invoice::{self, Invoice, life};
use sioul_core::timelog::{self, Session};
use sioul_core::timereport::{self, Entry};
use sioul_core::plan::Plan;
use sioul_core::projectview;
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn store() -> Result<ProjectStore, String> {
    let root = reachable_root()?;
    ProjectStore::load(&root)
}

/// Where Sioul's lists are, when it is there: a folder chosen that is missing
/// now (a drive not plugged in) is said, never read as "no project" nor made
/// by a write (docs/notes-folder.md, "A blank profile").
pub(crate) fn reachable_root() -> Result<PathBuf, String> {
    let root = load_config().records_root().ok_or_else(|| tr().text("error-no-store", None))?;
    if !crate::files::exists(&root) && !crate::files::inside_sioul(&root) {
        return Err(crate::backend::say("folder-unreachable", &[("path", root.display().to_string())]));
    }
    Ok(root)
}

/// Every session with its project and title.
pub(crate) fn entries(shared: &Shared) -> Vec<Entry> {
    let loaded = loaded(shared);
    timereport::entries(&timelog::sessions(), &loaded.tasks, &loaded.projects, &sioul_core::zone::current())
}

/// The projects, for the list.
pub(crate) fn rows(shared: &Shared) -> String {
    let loaded = loaded(shared);
    json(&projectview::rows(&loaded, &entries(shared), &loaded.projects, None))
}

/// The Projects and Time pages' filter as this device keeps it (docs/areas.md,
/// "A page's filter by area"): `$XDG_STATE_HOME/sioul/projects-view.toml`,
/// never shared: the areas you ticked, while they hold. One for both pages:
/// both show projects.
#[derive(serde::Serialize, Deserialize, Default, PartialEq, Clone, Debug)]
struct ProjectsView {
    #[serde(default, skip_serializing_if = "is_as_the_hours_say")]
    areas: sioul_core::areafilter::AreaFilter,
}

fn is_as_the_hours_say(filter: &sioul_core::areafilter::AreaFilter) -> bool {
    *filter == sioul_core::areafilter::AreaFilter::default()
}

fn view_path() -> PathBuf {
    sioul_core::config::state_dir().join("projects-view.toml")
}

fn kept_view(path: &std::path::Path) -> ProjectsView {
    crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

/// The view written back, only when it changed; its folder made first.
fn write_view(path: &std::path::Path, view: &ProjectsView) {
    if kept_view(path) != *view
        && let Ok(text) = toml::to_string(view)
    {
        if let Some(dir) = path.parent() {
            let _ = crate::files::create_dir_all(dir);
        }
        let _ = sioul_core::filelock::replace(path, text.as_bytes());
    }
}

/// What the Projects and Time pages show at `mode`, `now` in Unix seconds:
/// the areas ticked as the hours say on this device (`areafilter::hours_say`),
/// unless you ticked others, and the filter's button. Your ticks forgotten
/// once they no longer hold.
pub(crate) fn filter(mode: &sioul_core::quiet::Mode, now: i64) -> (sioul_core::areas::Area, sioul_core::areafilter::Shown) {
    filter_in(&view_path(), mode, now)
}

fn filter_in(path: &std::path::Path, mode: &sioul_core::quiet::Mode, now: i64) -> (sioul_core::areas::Area, sioul_core::areafilter::Shown) {
    let mut kept = kept_view(path);
    // A full list: every area unless you tick others, at any hour (docs/areas.md).
    let said = sioul_core::areafilter::full_list_says(sioul_core::areafilter::follows_hours(path, "projects"), mode);
    if kept.areas.settle(said, now) {
        write_view(path, &kept);
    }
    (kept.areas.shown(said, now), sioul_core::areafilter::shown(&kept.areas, said, now, tr()).on(tr(), mode))
}

/// The areas you ticked in the projects' filter ("work+leisure", "" for
/// none), at `mode`: kept until the hours change, a day at most.
pub(crate) fn tick_areas(areas: &str, mode: &sioul_core::quiet::Mode, now: i64) {
    tick_areas_in(&view_path(), areas, mode, now);
}

fn tick_areas_in(path: &std::path::Path, areas: &str, mode: &sioul_core::quiet::Mode, now: i64) {
    let mut view = kept_view(path);
    let ticked = sioul_core::areas::Area::parse(areas).unwrap_or_default();
    let said = sioul_core::areafilter::full_list_says(sioul_core::areafilter::follows_hours(path, "projects"), mode);
    view.areas.keep(ticked, said, mode, now);
    write_view(path, &view);
}

/// "As the hours say": your ticks in the projects' filter forgotten.
pub(crate) fn areas_as_hours() {
    let path = view_path();
    let mut view = kept_view(&path);
    view.areas.as_hours();
    write_view(&path, &view);
}

/// The Projects page's list (docs/areas.md, "A page's filter by area"):
/// every project in the list's order, each shown when its area
/// (`Project::area_of`) meets the areas ticked; and the filter's button.
/// JSON: {rows: [{…ProjectRow, shown}], filter}.
pub(crate) fn page_rows(shared: &Shared) -> String {
    page_rows_with(shared, work::plan_today(shared, false).as_ref())
}

/// The same, each row saying whether it waits as `plan` says its tasks wait.
fn page_rows_with(shared: &Shared, plan: Option<&Plan>) -> String {
    let now = sioul_core::zone::now();
    let (ticked, filter) = filter(&crate::hours::mode_at(&shared.hours, &now), now.timestamp().as_second());
    let loaded = loaded(shared);
    let rows = listed(projectview::rows(&loaded, &entries(shared), &loaded.projects, plan), ticked);
    json(&serde_json::json!({ "rows": rows, "filter": filter }))
}

/// A project's row, and whether the filter shows it.
#[derive(serde::Serialize)]
struct Listed {
    #[serde(flatten)]
    row: projectview::ProjectRow,
    shown: bool,
}

/// Each row, shown when its area meets `ticked`; one that says no area,
/// only when every area is ticked ("All areas"): a project's nature is never
/// inferred, from its client nor its tasks, and a project with no purpose
/// belongs to no one area (issue #5, 8 December 2026: a new project with no
/// purpose ticked was listed under Work). In their order.
fn listed(rows: Vec<projectview::ProjectRow>, ticked: sioul_core::areas::Area) -> Vec<Listed> {
    rows.into_iter().map(|row| Listed { shown: sioul_core::areas::Area::parse(&row.area).map_or(ticked == sioul_core::areas::Area::ALL, |area| area.meets(ticked)), row }).collect()
}

/// One project's page, as JSON; "" when it is gone. Its "Where things
/// stand" reads the plan the Tasks job made today (none yet: no next step).
pub(crate) fn page(shared: &Shared, id: &str) -> String {
    page_with(shared, id, work::plan_today(shared, false).as_ref(), false)
}

/// One project's page, "Where things stand" read from `plan`. `ties`: off the
/// window's thread, the tie index of this reading made now when it was not,
/// and the supplies read, for its papers and its supplies (`projectview::gather`);
/// without, both lists stay empty.
fn page_with(shared: &Shared, id: &str, plan: Option<&Plan>, ties: bool) -> String {
    let loaded = loaded(shared);
    let Some(project) = loaded.projects.iter().find(|c| c.id == id) else { return String::new() };
    let config = load_config();
    let now = sioul_core::zone::now().timestamp().as_second();
    // Its mail as the Porch takes it: never what it sets aside.
    let gate = sioul_core::porch::Gate::load(&config, now);
    // Its time left to bill in its client's currency, as its rate (`rate_said`).
    let currency = crate::invoices::rate_currency(project.client.as_deref().unwrap_or_default(), &loaded.contacts);
    let mut view = projectview::view(&loaded, project, &entries(shared), &invoice::all_in(&invoice::folder()), config.invoice.rate, &currency, now, tr(), &gate, plan);
    if ties {
        let built = work::ties_now(shared, &loaded);
        projectview::gather(&mut view, &loaded, project, &built.world(&loaded), &crate::supplies::stock(shared), tr());
        // What belongs to an optional feature that is off shows nowhere (docs/features.md).
        let shown = |named: &projectview::Named| sioul_core::features::of_address(&named.uri).is_none_or(|feature| sioul_core::features::on(&config, feature));
        view.papers.retain(shown);
        view.supplies.retain(shown);
    }
    json(&view)
}

/// The Projects page as last asked (`Shared::projects_asked`: the project
/// open, "" for none), made off the window's thread, then shown
/// (`projects_view`): one run at a time, the newest asked last. Its list, the
/// project open, its routes and its client's profile may read every store
/// (`work::loaded` with an empty cache: every task, event, contact, note and
/// mailbox index), which on a slow computer with a sealed profile held the
/// window for minutes (8 December 2026, Windows). JSON: {open, rows, filter,
/// shown, routes, profile}; the page keeps what it showed until then.
#[track_caller]
pub(crate) fn show_page(qt: &QtThread, shared: &Arc<Shared>) {
    let qt = qt.clone();
    crate::backend::coalesced(shared, "projects", |s| &s.projects_job, move |shared| {
        let open = shared.projects_asked.lock().map(|a| a.clone()).unwrap_or_default();
        let view = page_view(shared, &open);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_projects_view(cxx_qt_lib::QString::from(&view)));
    });
}

/// The Projects page, with `open` open ("" for none), as `show_page` shows it.
pub(crate) fn page_view(shared: &Arc<Shared>, open: &str) -> String {
    // Off the window's thread: the plan of today, made now when the Tasks job has none yet.
    let plan = work::plan_today(shared, true);
    let list: serde_json::Value = serde_json::from_str(&page_rows_with(shared, plan.as_ref())).unwrap_or_default();
    let mut shown: serde_json::Value = if open.is_empty() { serde_json::Value::Null } else { serde_json::from_str(&page_with(shared, open, plan.as_ref(), true)).unwrap_or_default() };
    if shown.is_object() {
        // Its rate in its client's currency, the card's answer (review 58 R58-11).
        let currency = crate::invoices::rate_currency(shown["client"].as_str().unwrap_or_default(), &loaded(shared).contacts);
        rate_said(&mut shown, &currency);
    }
    let routes: serde_json::Value = if open.is_empty() { serde_json::json!([]) } else { serde_json::from_str(&crate::backend::settings_rows(shared, &format!("project:{open}"))).unwrap_or_else(|_| serde_json::json!([])) };
    let client = shown.get("client").and_then(|c| c.as_str()).unwrap_or_default();
    let for_client = shown.get("for_client").and_then(|c| c.as_bool()).unwrap_or(false);
    let profile: serde_json::Value = if for_client && !client.is_empty() { serde_json::from_str(&crate::invoices::client_profile(shared, client)).unwrap_or_default() } else { serde_json::Value::Null };
    json(&serde_json::json!({ "open": open, "rows": list.get("rows").cloned().unwrap_or_else(|| serde_json::json!([])), "filter": list.get("filter").cloned().unwrap_or_default(), "shown": shown, "routes": routes, "profile": profile }))
}

/// A project's page given its rate in words (`rate_words`, "" for none) in `currency`, as its
/// side card says it (`things::amount_words`, the card's `field_words` for an amount): one
/// answer, never euros beside the card's francs (review 58 R58-11).
fn rate_said(shown: &mut serde_json::Value, currency: &str) {
    let words = crate::things::amount_words(tr(), &shown["rate"], currency);
    shown["rate_words"] = serde_json::json!(words);
}

/// Saves a project from its form (a new one when `id` is empty); returns {"id"} or {"error"}.
/// I/O: called off the window's thread only (the side card's writes, `things::write`).
pub(crate) fn save(qt: &QtThread, shared: &Arc<Shared>, id: &str, edit: &str) -> String {
    let result = serde_json::from_str::<ProjectEdit>(edit).map_err(|e| e.to_string()).and_then(|edit| {
        if edit.title.trim().is_empty() {
            return Err(tr().text("project-no-title", None));
        }
        let store = store()?;
        // A new project its form said nothing of takes the profile's default (rule 5 of 15 December 2026).
        let edit = if id.is_empty() && edit.ai.is_none() { ProjectEdit { ai: Some(sioul_core::agents::opens_unsaid(&load_config().mcp)), ..edit } } else { edit };
        projects::save_project(&store.file(), id, &edit)
    });
    work::refresh(qt, shared);
    match result {
        Ok(id) => serde_json::json!({ "id": id }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// A project taken out of the list; its tasks, notes, mail and time
/// stay. Returns what went wrong, else "".
pub(crate) fn remove(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> String {
    let result = store().and_then(|store| projects::remove_project(&store.file(), id));
    work::refresh(qt, shared);
    result.err().unwrap_or_default()
}

/// What becomes of a project's open tasks as it is closed or archived
/// (`set_state`): left as they are (the default), marked done, or taken out
/// of the project (their other projects kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum TasksThen {
    #[default]
    Leave,
    Complete,
    Move,
}

impl TasksThen {
    /// By its word: "complete", "move"; anything else leaves them.
    pub(crate) fn of(word: &str) -> TasksThen {
        match word {
            "complete" => TasksThen::Complete,
            "move" => TasksThen::Move,
            _ => TasksThen::Leave,
        }
    }
}

/// The writes that do `then` to the open tasks of project `id`, none
/// written yet; and the tasks' UIDs. A task you cannot change (a list you
/// only read) is left as it is.
pub(crate) fn tasks_written(tasks: &[sioul_core::tasks::Task], id: &str, then: TasksThen, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> (sioul_core::composed::Change, Vec<String>) {
    use sioul_core::tasks::{self as core_tasks, Status, TaskEdit};
    let mut change = sioul_core::composed::Change::default();
    let mut uids = Vec::new();
    if then == TasksThen::Leave {
        return (change, uids);
    }
    for task in tasks.iter().filter(|t| t.status.is_open() && !t.read_only && t.projects.iter().any(|p| p == id)) {
        let path = PathBuf::from(&task.key);
        let Ok(before) = crate::files::read_to_string(&path) else { continue };
        let after = match then {
            TasksThen::Complete => core_tasks::set_status(&before, Status::Completed, zone, now),
            TasksThen::Move => {
                let mut edit = TaskEdit::of(task);
                edit.projects.retain(|p| p != id);
                core_tasks::apply(&before, &edit, zone, now)
            }
            TasksThen::Leave => Ok(before.clone()),
        };
        if let Ok(after) = after
            && after != before
        {
            change.written.push((path, after));
            uids.push(task.uid.clone());
        }
    }
    (change, uids)
}

/// A project closed, archived or opened again (`state`: "open", "waiting",
/// "closed", "archived"), from its page or the list's menu; as it is closed
/// or archived, its open tasks left, marked done or taken out of it
/// (`tasks`: "leave", "complete", "move"). The tasks are written first,
/// then the project; one Undo puts both back. The status line says what was
/// done. Returns {said} or {error}.
pub(crate) fn set_state(qt: &QtThread, shared: &Arc<Shared>, id: &str, state: &str, tasks: &str) -> String {
    let error = |error: String| serde_json::json!({ "error": error }).to_string();
    let Some(state) = projects::State::parse(state) else { return error(tr().text("project-gone", None)) };
    let store = match store() {
        Ok(store) => store,
        Err(e) => return error(e),
    };
    let Some(project) = store.get(id).cloned() else { return error(tr().text("project-gone", None)) };
    let then = if state.is_current() { TasksThen::Leave } else { TasksThen::of(tasks) };
    let loaded = loaded(shared);
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let (change, uids) = tasks_written(&loaded.tasks, &project.id, then, &zone, &now);
    let files = if change.is_empty() {
        Vec::new()
    } else {
        match change.write() {
            Ok(files) => files,
            Err(e) => return error(e),
        }
    };
    let mut tasks_said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
    let file = store.file();
    let was = match projects::set_state(&file, &project.id, state) {
        Ok(was) => was,
        Err(e) => {
            // The project not written: its tasks put back as they were.
            let _ = tasks_said.put_back();
            return error(e);
        }
    };
    if then == TasksThen::Complete {
        for uid in &uids {
            crate::blocks::closed(qt, shared, uid, now.timestamp().as_second(), true);
        }
        // Their timer, their turns and their steps, as after one tick: what it writes goes with the one Undo.
        sioul_core::agentwrites::FileChange::joined(&mut tasks_said.files, work::after_done(qt, shared, &loaded.tasks, &uids));
    }
    let accounts: std::collections::BTreeSet<String> = tasks_said.files.iter().filter_map(|f| crate::pim::account_of(&f.path)).collect();
    for account in &accounts {
        crate::pim::nudge(shared, account);
    }
    let title = project.title.clone();
    let mut line = say(
        match state {
            projects::State::Closed => "project-closed-said",
            projects::State::Archived => "project-archived-said",
            projects::State::Open | projects::State::Waiting => "project-reopened-said",
        },
        &[("title", title)],
    );
    if !uids.is_empty() {
        let args = tr().counted(uids.len());
        line = format!("{line} {}", tr().text(if then == TasksThen::Complete { "project-tasks-completed-said" } else { "project-tasks-moved-said" }, Some(&args)));
    }
    let project_id = project.id.clone();
    crate::mail::offer_back(qt, shared, line.clone(), move |qt, shared| {
        let problem = projects::put_state_back(&file, &project_id, &was).err().unwrap_or_default();
        if !tasks_said.files.is_empty() && !tasks_said.put_back() {
            return tr().text("undo-too-late", None);
        }
        for account in &accounts {
            crate::pim::nudge(shared, account);
        }
        work::refresh(qt, shared);
        crate::pim::show_pim(qt, shared);
        problem
    });
    crate::work::replan_asked(shared);
    work::refresh(qt, shared);
    serde_json::json!({ "said": line }).to_string()
}

/// A budget made (`id` empty) or changed; returns {"id"} or {"error"}.
pub(crate) fn save_budget(qt: &QtThread, shared: &Arc<Shared>, id: &str, edit: &str) -> String {
    let result = serde_json::from_str::<budget::BudgetEdit>(edit).map_err(|e| e.to_string()).and_then(|edit| {
        let root = reachable_root()?;
        budget::save_budget(&root.join(budget::LEDGER), id, &edit)
    });
    crate::backend::show(qt, shared);
    match result {
        Ok(id) => serde_json::json!({ "id": id }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// A budget taken out, by its id (its lines stay in the file); returns what
/// went wrong, else "". A line is taken out by `remove_line`.
pub(crate) fn remove_budget(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> String {
    let Some(root) = load_config().records_root() else { return tr().text("error-no-store", None) };
    let result = budget::remove_budget(&root.join(budget::LEDGER), id);
    crate::backend::show(qt, shared);
    result.err().unwrap_or_default()
}

/// What a line's change or removal came to, said: "" when done; when the line
/// is not in the file as the page showed it (changed meanwhile, here by hand
/// or on another device), that nothing was changed.
fn line_said(result: Result<bool, String>) -> String {
    match result {
        Ok(true) => String::new(),
        Ok(false) => tr().text("budget-line-gone", None),
        Err(e) => e,
    }
}

/// One line of the budgets' file taken out (`sioul:budget/<budget>/<place>`),
/// only when it is still the line the page showed (`shown`: its row, JSON);
/// returns what went wrong, else "".
pub(crate) fn remove_line(qt: &QtThread, shared: &Arc<Shared>, uri: &str, shown: &str) -> String {
    let Some(root) = load_config().records_root() else { return tr().text("error-no-store", None) };
    let path = root.join(budget::LEDGER);
    let result = match budget::SeenLine::from_page(uri, shown) {
        Some((place, seen)) => budget::remove_line(&path, place, &seen),
        None => Ok(false),
    };
    crate::backend::show(qt, shared);
    line_said(result)
}

/// A line of the budgets' file changed: label, amount, date; only when it is
/// still the line the page showed (`shown`: its row, JSON). A date emptied
/// keeps the line's own. Returns what went
/// wrong, else "".
pub(crate) fn change_line(qt: &QtThread, shared: &Arc<Shared>, uri: &str, shown: &str, label: &str, amount: f64, date: &str) -> String {
    let Some(root) = load_config().records_root() else { return tr().text("error-no-store", None) };
    let path = root.join(budget::LEDGER);
    let today = sioul_core::zone::now().date();
    let day = match crate::health::day_typed(date, "budget-add-date", tr()) {
        Ok(day) => day,
        Err(problem) => return problem,
    };
    let result = match budget::SeenLine::from_page(uri, shown) {
        Some((place, seen)) => budget::change_line(&path, place, &seen, label, amount, day, today),
        None => Ok(false),
    };
    crate::backend::show(qt, shared);
    line_said(result)
}

/// The Time page as last asked (`Shared::time_asked`), made off the window's
/// thread (each stretch's area once a reading, but its files and tasks read
/// all the same), then shown (`time_view`): one run at a time, the newest
/// asked last.
#[track_caller]
pub(crate) fn show_time(qt: &QtThread, shared: &Arc<Shared>) {
    let qt = qt.clone();
    crate::backend::coalesced(shared, "time", |s| &s.time_job, move |shared| {
        let (period, anchor, project) = shared.time_asked.lock().map(|a| a.clone()).unwrap_or_default();
        let view = time(shared, &period, &anchor, &project);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().set_time_view(cxx_qt_lib::QString::from(&view)));
    });
}

/// The Time page for `period` ("week", "month", "year") around `anchor`, one project or all.
/// Where a task done counts in the Time page's table by area: once, where it
/// leans (`TaskAreas::leaning`: a leisure task in a personal project, leisure),
/// among the areas ticked while no project is chosen, so that no line comes
/// for an area left out.
fn table_area(task_areas: &sioul_core::areas::TaskAreas, task: &sioul_core::tasks::Task, project: &str, ticked: sioul_core::areas::Area) -> sioul_core::areas::Area {
    let leaning = task_areas.leaning(task);
    if !project.is_empty() {
        return leaning;
    }
    let shown = leaning.both(ticked);
    if shown.is_empty() { task_areas.of(task).both(ticked) } else { shown }
}

pub(crate) fn time(shared: &Shared, period: &str, anchor: &str, project: &str) -> String {
    let loaded = loaded(shared);
    let now = sioul_core::zone::now();
    let today = now.date();
    let anchor = anchor.parse::<Date>().unwrap_or(today);
    let sessions = timelog::sessions();
    // Time noted by hand has no task, or was not timed: it can be taken out.
    let by_hand: std::collections::BTreeSet<String> = sessions.iter().filter(|s| s.task.is_empty() || !s.project.is_empty()).map(Session::key).collect();
    let all = timereport::entries(&sessions, &loaded.tasks, &loaded.projects, &sioul_core::zone::current());
    let config = load_config();
    // The projects' filter (docs/areas.md, "A page's filter by area"): time on a project
    // whose area is not ticked folds, and the lines say so; one project chosen by hand shows
    // whatever the ticks. What is left to bill stays whole (`timereport::view`).
    let (ticked, filter) = filter(&crate::hours::mode_at(&shared.hours, &now), now.timestamp().as_second());
    // Each project's area once, each task's once, then a look-up a stretch (`StretchAreas`).
    let task_areas = sioul_core::areas::TaskAreas::of_config(&config, &loaded.projects);
    let stretches = timereport::StretchAreas::of(&loaded.projects, &loaded.tasks, &task_areas);
    // Time on a project that says no area shows while every area is ticked, as that project is listed.
    let shows = |e: &Entry| !project.is_empty() || if stretches.unsaid(e) { ticked == sioul_core::areas::Area::ALL } else { stretches.area_of(e).is_none_or(|area| area.meets(ticked)) };
    // A task done once without a minute in the record counts at its estimate, marked « estimé »,
    // never billed (tasks-availability T9): worked out here, never written.
    let (from, to) = timereport::bounds(period, anchor);
    let with_estimated: Vec<Entry> = all.iter().cloned().chain(timereport::estimated(&sessions, &loaded.tasks, &loaded.projects, &sioul_core::zone::current(), from, to)).collect();
    let mut view = timereport::view(&with_estimated, &loaded.projects, &|key| by_hand.contains(key), period, anchor, Some(project).filter(|p| !p.is_empty()), config.invoice.rate, today, tr(), &shows);
    // How each stretch's minutes were known, said quietly: timed, typed, corrected, estimated, or not known.
    let kinds: std::collections::BTreeMap<String, Option<timelog::Kind>> = sessions.iter().map(|s| (s.key(), s.kind)).collect();
    for entry in &mut view.entries {
        let kind = kinds.get(&entry.key).copied().flatten();
        entry.kind = if entry.key.starts_with(timereport::ESTIMATED_KEY) { "estimated".to_string() } else { timelog::Kind::id(kind).to_string() };
        entry.kind_said = tr().text(&format!("time-kind-{}", entry.kind), None);
    }
    // Where estimates are off, by area: the tasks done in the period that the page shows (one
    // project's; else those of an area ticked), their time beside their first estimate.
    let counts = |t: &sioul_core::tasks::Task| if project.is_empty() { task_areas.of(t).meets(ticked) } else { t.projects.iter().any(|p| p == project) };
    let leans = |t: &sioul_core::tasks::Task| table_area(&task_areas, t, project, ticked);
    let by_area = timereport::estimates_by_area(&all, &loaded.tasks, &leans, &counts, from, to, &sioul_core::zone::current());
    // The routines' time by domain, « Ménage » first, a line a routine, the turns ticked without a timer
    // said apart (chores-routines §5.5, R8): from the stretches the page shows and the turns' record.
    let untimed = sioul_core::turns::untimed(&sioul_core::turns::all_in(&sioul_core::turns::folder()), &loaded.tasks, &sessions, &sioul_core::zone::current());
    let shown: Vec<&Entry> = all.iter().filter(|e| shows(e)).collect();
    // Each routine under the domain it says (its own, its bigger task's, its categories' and
    // projects'), « Sans domaine » when it says none; the domains ticked kept (review 24 R24-12).
    let said_area = |t: &sioul_core::tasks::Task| sioul_core::areas::Area::parse(&t.area).or_else(|| sioul_core::areas::Area::parse(&t.parent_area)).unwrap_or_else(|| task_areas.by_tags(t));
    // One project chosen: its routines' time, those turns with it that no stretch holds.
    let shown: Vec<&Entry> = shown.into_iter().filter(|e| project.is_empty() || e.project == project).collect();
    let routines = timereport::routines_by_domain(&shown, &untimed, &loaded.tasks, project, &said_area, ticked, from, to, tr());
    #[derive(serde::Serialize)]
    struct Shown {
        #[serde(flatten)]
        view: timereport::TimeView,
        /// The projects' filter's button (`areafilter::Shown`).
        filter: sioul_core::areafilter::Shown,
        /// Time spent beside first estimates, by area, for the tasks done in the period.
        by_area: Vec<timereport::AreaEstimate>,
        /// The routines' time by domain (R8).
        routines: Vec<timereport::DomainTime>,
    }
    json(&Shown { view, filter, by_area, routines })
}

/// A project's billable time from `from` to `to`, written as a spreadsheet at
/// `target` (a file address; a phone's document, through its writer:
/// `chosen::save`); returns where it was written, as it is said there.
pub(crate) fn export_time_csv(shared: &Shared, project: &str, from: &str, to: &str, target: &str) -> Result<String, String> {
    let loaded = loaded(shared);
    let Some(found) = loaded.projects.iter().find(|c| c.id == project) else { return Err(tr().text("project-gone", None)) };
    let (Ok(from), Ok(to)) = (from.parse::<Date>(), to.parse::<Date>()) else { return Err(tr().text("time-bad-day", None)) };
    let all = timereport::entries(&timelog::sessions(), &loaded.tasks, &loaded.projects, &sioul_core::zone::current());
    let config = load_config();
    let french = tr().text("qt-locale", None).starts_with("fr");
    let words = ["time-csv-what", "time-csv-hours", "time-csv-rate", "time-csv-amount", "time-csv-total"].map(|w| tr().text(w, None));
    let csv = timereport::billable_csv(&all, found, from, to, config.invoice.rate, french, [&words[0], &words[1], &words[2], &words[3], &words[4]]);
    crate::chosen::save(target, "time.csv", csv.as_bytes(), |path| crate::files::write(path, &csv).map_err(|e| format!("{}: {e}", path.display())))
}

/// A file address's path with its %-escapes undone ("Mes%20factures" → "Mes factures").
pub(crate) fn percent_decoded(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = path.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// The tasks time can be given to, as JSON [{uid, title, project}]: the open
/// ones, and `keep` (the stretch's own task, done or not).
pub(crate) fn task_choices(shared: &Shared, keep: &str) -> String {
    let loaded = loaded(shared);
    let mut tasks: Vec<&sioul_core::tasks::Task> = loaded.tasks.iter().filter(|t| t.status.is_open() || t.uid == keep).collect();
    tasks.sort_by_key(|t| t.title.to_lowercase());
    json(&tasks.iter().map(|t| serde_json::json!({ "uid": t.uid, "title": t.title, "project": t.projects.first().cloned().unwrap_or_default() })).collect::<Vec<_>>())
}

/// Takes out time noted by hand; billed time stays.
pub(crate) fn remove_time(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    let billed = timelog::sessions().iter().any(|s| s.key() == key && !s.invoice.is_empty());
    if billed {
        return tr().text("time-billed-stays", None);
    }
    let result = timelog::remove_in(&timelog::folder(), &[key.to_string()]);
    work::refresh(qt, shared);
    match result {
        Ok(_) => String::new(),
        Err(e) => e,
    }
}

/// Where the window puts an invoice's PDF for the person to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PdfPlace {
    /// Where the settings say invoices go (`invoice::pdf_path`).
    Kept(PathBuf),
    /// Marked for health and said to go nowhere: shown from Sioul alone, its
    /// file opened where Sioul keeps it, or through a copy in clear in the
    /// session's memory that goes at the next start (`storegate::openable`).
    Shown,
    /// Marked for health, and where such invoices go not said yet: asked first.
    Ask,
}

/// Where an invoice's PDF goes, as the settings say now (`place_in`).
pub(crate) fn pdf_place(invoice: &Invoice) -> PdfPlace {
    place_in(invoice, &load_config().invoice)
}

/// Where an invoice's PDF goes: the folder set, else ~/Documents/Invoices
/// (Factures in French); one marked for health only where the person said
/// such invoices go (`invoice.care_folder`, `invoice::CareFolder`): said
/// nowhere, shown from Sioul alone; not said yet, asked first, nothing copied.
fn place_in(invoice: &Invoice, settings: &sioul_core::config::InvoiceSettings) -> PdfPlace {
    match invoice::pdf_path(invoice, &settings.folder, &settings.care_folder, &tr().text("invoice-folder-name", None)) {
        Some(path) => PdfPlace::Kept(path),
        None if invoice::CareFolder::of(&settings.care_folder) == invoice::CareFolder::Unset => PdfPlace::Ask,
        None => PdfPlace::Shown,
    }
}

/// A file Sioul keeps, as another program opens it: its copy in clear in the
/// session's memory when it is sealed (`storegate::openable`), else itself.
pub(crate) fn shown_file(kept: &std::path::Path) -> PathBuf {
    crate::storegate::openable(kept).unwrap_or_else(|| kept.to_path_buf())
}

/// Where the window prints the page of an invoice marked for health from
/// before November 2026 (which kept no file) when such invoices go nowhere:
/// beside the copies in clear `storegate::openable` makes, gone at the next start.
pub(crate) fn shown_page(invoice: &Invoice) -> PathBuf {
    crate::storegate::opened_path(&invoice::pdf_name(invoice))
}

/// Why invoices cannot be numbered here now, as the window's answer
/// ({"error", "elsewhere"}: "elsewhere" offers to make them here); None when they can.
pub(crate) fn invoices_held_elsewhere(shared: &Shared) -> Option<String> {
    let active = shared.active.load(std::sync::atomic::Ordering::Relaxed);
    // This computer's claim renewed first, then read as every computer's
    // claims say, as the command line reads it (`lease::may_number`).
    let (_, unwritten) = crate::share::keeper(INVOICES, sioul_sync::lease::Rule::StaysPut, active, false);
    let refused = |text: String, elsewhere: bool| Some(serde_json::json!({ "error": text, "elsewhere": elsewhere }).to_string());
    // Sharing set up but its key unreadable (a keyring locked): the others'
    // claims cannot be read, so nothing says this device may number.
    if unwritten || (crate::share::configured() && !crate::share::on()) {
        return refused(tr().text("invoice-unchecked", None), false);
    }
    use sioul_sync::lease::Numbering;
    match crate::share::may_number(INVOICES) {
        // The others' news not looked for lately (Sioul keeping the folder itself, a computer at rest): asked now, a moment.
        Numbering::Yes if !crate::share::news_fresh_for(INVOICES) => refused(tr().text("invoice-news", None), false),
        Numbering::Yes => None,
        Numbering::Elsewhere(name) => refused(say("invoice-elsewhere", &[("computer", name)]), true),
        // Kept here not long enough yet, or another computer closed with
        // records not read here yet: its last invoice may be in them
        // (review of 3273f2d, R2); put away on a phone, nothing renewed.
        Numbering::Settling | Numbering::NotRunning => refused(tr().text("invoice-settling", None), false),
        // Another computer alive but not heard from lately: the sync may hold its claim back.
        Numbering::OthersSilent => refused(tr().text("invoice-others-silent", None), false),
    }
}

/// The lease's name for invoices' numbers.
pub(crate) const INVOICES: &str = "invoices";

/// Invoices made on this computer from now on, on purpose; returns what to say.
pub(crate) fn take_invoices(shared: &Shared) -> String {
    let active = shared.active.load(std::sync::atomic::Ordering::Relaxed);
    let (keeper, unwritten) = crate::share::keeper(INVOICES, sioul_sync::lease::Rule::StaysPut, active, true);
    if unwritten {
        tr().text("invoice-unchecked", None)
    } else if keeper.settled {
        tr().text("invoice-here", None)
    } else {
        tr().text("invoice-settling", None)
    }
}

/// This computer's claim on invoices, renewed while you make some (a sender set): every ten minutes, or at once when it says something new (`lease::renew_with`).
pub(crate) fn keep_invoices(shared: &Shared) {
    let config = load_config();
    // Invoices switched off (Settings ▸ Features, docs/features.md): the claim is no longer renewed.
    if sioul_core::features::on(&config, sioul_core::features::Feature::Invoices) && !config.invoice.name.trim().is_empty() && crate::share::on() {
        let active = shared.active.load(std::sync::atomic::Ordering::Relaxed);
        let _ = crate::share::keeper(INVOICES, sioul_sync::lease::Rule::StaysPut, active, false);
    }
}

/// What the window shows of an issued invoice: the file issued
/// (`invoice::kept`), made again from its record when gone or changed and
/// this Sioul makes the same bytes, copied byte for byte where invoices go,
/// {"pdf"}; or why not. A record from before November 2026 kept no file:
/// {"html", "pdf"}, its page for the window to print, as it always was. An
/// invoice marked for health (`pdf_place`): where the person said such
/// invoices go; said nowhere, a copy shown from the cache alone, {"pdf",
/// "shown": true}; not said yet, nothing copied, {"ask": "care-folder",
/// "number"}: the window asks once, then prints it again.
pub(crate) fn printed(found: &Invoice) -> Result<serde_json::Value, invoice::kept::NotGiven> {
    printed_at(found, pdf_place(found))
}

fn printed_at(found: &Invoice, place: PdfPlace) -> Result<serde_json::Value, invoice::kept::NotGiven> {
    let destination = match place {
        PdfPlace::Ask => return Ok(serde_json::json!({ "ask": "care-folder", "number": found.number })),
        PdfPlace::Shown if found.file.is_empty() => {
            return Ok(serde_json::json!({ "html": invoice::page(found, tr()), "pdf": shown_page(found).display().to_string(), "shown": true }));
        }
        // Shown from Sioul alone: the file issued, made again when gone, opened where it is kept.
        PdfPlace::Shown => {
            let folder = invoice::folder();
            invoice::kept::issued(&folder, found, tr())?;
            return Ok(serde_json::json!({ "pdf": shown_file(&invoice::kept::path(&folder, found)).display().to_string(), "shown": true }));
        }
        PdfPlace::Kept(path) => path,
    };
    let pdf = destination.display().to_string();
    if found.file.is_empty() {
        return Ok(serde_json::json!({ "html": invoice::page(found, tr()), "pdf": pdf }));
    }
    invoice::kept::copy_to(&invoice::folder(), found, &destination, tr())?;
    Ok(serde_json::json!({ "pdf": pdf }))
}

/// "Make the invoice" (design §4.1): the draft of a project's unbilled
/// hours for its client (its profile's language, currency and terms, else
/// the settings'), one line per task at the project's rate, kept and opened
/// in Money ▸ Invoices' editor, where it is checked, changed and issued.
/// A draft of the project already there is opened instead, the time noted
/// since added to it as lines of their own. Returns {"draft"} or {"error"}.
pub(crate) fn make_invoice(shared: &Arc<Shared>, id: &str) -> String {
    match time_draft(shared, id) {
        Ok(TimeDraft { id: draft, added, .. }) => {
            crate::invoices::changed_here(&draft);
            let said = match added {
                Some((lines, minutes)) => crate::backend::say("invoices-time-added", &[("n", lines.to_string()), ("time", sioul_core::timereport::duration(minutes).replace(' ', "\u{a0}"))]),
                None => String::new(),
            };
            serde_json::json!({ "draft": draft, "said": said }).to_string()
        }
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// The draft of a project's time (the review of phase 3, F9): the
/// project's draft that holds its time (else its newest), the time noted
/// since added; else a new draft of the time not billed yet. Time any
/// draft holds, and time taken out of one of the project's drafts
/// (`Invoice::set_aside`), is never added: the same hours are never in two
/// drafts, nor back where you took them out. Returns the draft's id and
/// what was added to a draft that was there (its lines, its minutes).
pub(crate) fn time_draft(shared: &Arc<Shared>, id: &str) -> Result<TimeDraft, String> {
    time_draft_for(shared, id, &|_| true)
}

/// A project's draft of its time: its id, whether this call made it, and
/// what it added to a draft that was there (its lines, its minutes).
pub(crate) struct TimeDraft {
    pub id: String,
    pub made: bool,
    pub added: Option<(usize, u32)>,
}

/// The time `more` holds, added to the draft `id` (`life::add_time`: each
/// line into the draft's line of the same words and price), its service
/// days widened to it. Returns the lines and minutes added.
pub(crate) fn add_to_draft(folder: &std::path::Path, id: &str, more: &Invoice, settings: &sioul_core::config::InvoiceSettings, today: Date) -> Result<(usize, u32), String> {
    let mut added = (0, 0);
    life::change_draft(folder, id, settings, today, |d| {
        added = life::add_time(d, more.lines.clone());
        // The service's days: the time's, when the draft said the issue's day; else widened to it.
        if d.period_default {
            d.period_from = more.period_from.clone();
            d.period_to = more.period_to.clone();
        } else {
            if !more.period_from.is_empty() && more.period_from < d.period_from {
                d.period_from = more.period_from.clone();
            }
            if more.period_to > d.period_to {
                d.period_to = more.period_to.clone();
            }
        }
        d.period_default = d.period_from.is_empty();
    })?;
    Ok(added)
}

/// `time_draft` among the drafts `usable` takes (a final invoice's: its
/// deposit's client and currency): nothing is added to another draft, and
/// a new one is made only when it would be usable (else an error, nothing written).
pub(crate) fn time_draft_for(shared: &Arc<Shared>, id: &str, usable: &dyn Fn(&Invoice) -> bool) -> Result<TimeDraft, String> {
    let config = load_config();
    let settings = &config.invoice;
    let store = store()?;
    let project = store.get(id).ok_or_else(|| tr().text("project-gone", None))?.clone();
    let today = sioul_core::zone::now().date();
    let folder = invoice::folder();
    let records = invoice::all_in(&folder);
    let drafts = invoice::drafts_in(&folder);
    let fresh = life::untaken(entries(shared), &drafts, &project.id);
    if let Some(draft) = life::draft_of_project(&drafts, &project.id, usable) {
        let mut added = None;
        if let Some(more) = life::from_time(&fresh, &project, Invoice { lines: Vec::new(), ..draft.clone() }, &records, settings, today) {
            added = Some(add_to_draft(&folder, &draft.draft, &more, settings, today)?);
        }
        return Ok(TimeDraft { id: draft.draft.clone(), made: false, added });
    }
    let clients = sioul_core::clients::Clients::load(&store.root).unwrap_or_default();
    let contacts = work::loaded_known(shared).unwrap_or_else(|| loaded(shared));
    let blank = life::for_client(settings, project.client.as_deref().unwrap_or(""), &clients, &contacts.contacts, tr().language(), today);
    let draft = life::from_time(&fresh, &project, blank, &records, settings, today).ok_or_else(|| tr().text("invoice-nothing", None))?;
    if !usable(&draft) {
        return Err(tr().text("invoice-nothing", None));
    }
    Ok(TimeDraft { id: invoice::save_draft(&folder, &draft)?.draft, made: true, added: None })
}

/// An invoice made before, again: its kept file, as `printed` gives it.
pub(crate) fn invoice_again(number: &str) -> String {
    let given = invoice::find_in(&invoice::folder(), number).ok_or_else(|| tr().text("invoice-gone", None)).and_then(|found| {
        printed(&found).map_err(|why| match why {
            invoice::kept::NotGiven::Kept(why) => why,
            invoice::kept::NotGiven::Copy(path, _) => say("invoice-not-written", &[("path", path.display().to_string())]),
        })
    });
    match given {
        Ok(answer) => answer.to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// An invoice paid (or not): a payment of what is left written on it, by
/// transfer, today (`invoice::life::pay_rest`), and its budget line follows.
/// Paid: a planned line is made real, dated today, with "Undo" for ten
/// seconds, which puts back only what Paid changed (the payment it wrote,
/// the line), and only while the line still holds what Paid wrote, else
/// says it is too late (review of 36002ea, must-fix 3). Not paid: the
/// payments said by hand taken off, the line planned again on the
/// invoice's due day (`budget::unsettle_line`).
pub(crate) fn set_paid(qt: &QtThread, shared: &Arc<Shared>, number: &str, paid: bool) -> String {
    let today = sioul_core::zone::now().date();
    let result = paid_as(number, paid, today);
    work::refresh(qt, shared);
    match result {
        Ok(Some(before)) => {
            let owned = number.to_string();
            crate::mail::offer_back(qt, shared, say("invoice-marked-paid", &[("number", number.to_string())]), move |qt, shared| {
                let back = paid_back(&owned, before.clone(), today).err().unwrap_or_default();
                work::refresh(qt, shared);
                back
            });
            String::new()
        }
        Ok(None) => String::new(),
        Err(e) => e,
    }
}

/// What the bank's matching wrote on your invoices (`movements::acts::resolve`),
/// said in the status line with Undo, which takes the payments back and
/// keeps the bank line apart from the invoices' lines from then on (the
/// match was wrong); what a line paid beyond what the invoices asked is
/// said too. No "to confirm" step (docs/projects.md, "Invoices").
pub(crate) fn say_matched_payments(qt: &QtThread, shared: &Arc<Shared>, paid: crate::bank::Paid) {
    if paid.is_empty() {
        return;
    }
    let mut numbers: Vec<String> = paid.iter().flat_map(|p| p.taken.entries.iter().map(|(n, _, _)| n.clone())).collect();
    numbers.dedup();
    let over: i64 = paid.iter().map(|p| p.taken.overpaid).sum();
    let fee: i64 = paid.iter().map(|p| p.taken.fee).sum();
    let mut line = if numbers.is_empty() { String::new() } else { say("invoice-paid-by-bank", &[("numbers", numbers.join(", "))]) };
    if over > 0 {
        let more = say("invoice-paid-beyond", &[("amount", tr().money(sioul_core::money::Money(over)))]);
        line = [line, more].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    }
    // What a processor kept, said as its fee (G6).
    if fee > 0 {
        let kept = say("invoice-paid-fee", &[("amount", tr().money(sioul_core::money::Money(fee)))]);
        line = [line, kept].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    }
    work::refresh(qt, shared);
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        let folder = invoice::folder();
        let device = crate::notices::here_id();
        let root = load_config().records_root();
        let mut problem = String::new();
        for matched in &paid {
            if let Err(e) = life::take_back(&folder, &device, &matched.taken.ids()) {
                problem = e;
            }
            // The match was wrong: the bank line and the invoices' line apart from now on.
            if let Some(root) = &root
                && let Err(e) = sioul_core::movements::acts::not_same(root, &matched.movement, &matched.source)
            {
                problem = e;
            }
        }
        work::refresh(qt, shared);
        problem
    });
}

/// What Paid did, for its Undo: the payment it wrote (none when nothing
/// was left to pay), and its budget line (`budget::settle_line`: none when
/// no line names it).
#[derive(Debug, Clone)]
struct PaidBefore {
    payment: Option<invoice::Payment>,
    line: Option<budget::Settled>,
}

/// This device's name, for its own life of the invoices (`invoice::lives`).
pub(crate) fn device() -> String {
    crate::notices::here_id()
}

/// The invoice `number` paid or not, its budget line with it: paid, a
/// payment of what is left and a planned line settled on `today`, what
/// Paid did returned for its Undo; not paid, the payments said by hand
/// taken off and the line planned again on its due day (None).
fn paid_as(number: &str, paid: bool, today: Date) -> Result<Option<PaidBefore>, String> {
    let folder = invoice::folder();
    let found = invoice::find_in(&folder, number).ok_or_else(|| tr().text("invoice-gone", None))?;
    let store = store().ok();
    let (ledger, link) = (store.map(|s| s.root.join(budget::LEDGER)), format!("sioul:invoice/{number}"));
    if paid {
        let payment = life::pay_rest(&folder, &device(), number, today, "transfer", tr())?;
        let line = match &ledger {
            Some(ledger) => budget::settle_line(ledger, &link, today)?,
            None => None,
        };
        return Ok(Some(PaidBefore { payment, line }));
    }
    life::unpay(&folder, &device(), number, tr())?;
    if let (Some(ledger), Some(day)) = (&ledger, found.due_day()) {
        budget::unsettle_line(ledger, &link, day)?;
    }
    Ok(None)
}

/// Paid's Undo: its line planned again where it still holds what Paid wrote
/// (`budget::unsettle_paid`), the payment Paid wrote taken off; nothing put
/// back, and "too late" said, when the line changed since.
fn paid_back(number: &str, before: PaidBefore, today: Date) -> Result<(), String> {
    if let Some(line) = before.line.filter(|line| line.planned)
        && let Ok(store) = store()
        && !budget::unsettle_paid(&store.root.join(budget::LEDGER), &format!("sioul:invoice/{number}"), line, today)?
    {
        return Err(tr().text("undo-too-late", None));
    }
    if let Some(payment) = &before.payment {
        life::take_back(&invoice::folder(), &device(), std::slice::from_ref(&payment.id))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An invoice marked for health is printed only where the person said such invoices go
    /// (`invoice.care_folder`): not said yet, nothing is copied and the window asks, once
    /// (the answer is the setting, which every later print reads); "same", where invoices go;
    /// "none", shown from where Sioul keeps it, never copied, said shown; a folder, there.
    /// Another invoice goes where invoices go, whatever the care folder says.
    #[test]
    fn printing_a_care_invoice_asks_once() {
        sioul_core::config::stand_ins_only();
        let mut care = Invoice { number: "2026-007".into(), currency: "EUR".into(), health: true, ..Invoice::default() };
        care.client.name = "Ann Example".into();
        let invoices = std::env::temp_dir().join("invoices-stand-in");
        let settings = |care_folder: &str| sioul_core::config::InvoiceSettings { folder: invoices.display().to_string(), care_folder: care_folder.into(), ..Default::default() };
        assert_eq!(place_in(&care, &settings("")), PdfPlace::Ask);
        let asked = printed_at(&care, PdfPlace::Ask).unwrap();
        assert_eq!((asked["ask"].as_str(), asked["number"].as_str(), asked.get("pdf")), (Some("care-folder"), Some("2026-007"), None), "nothing copied, asked: {asked}");
        assert_eq!(place_in(&care, &settings(invoice::CARE_SAME)), PdfPlace::Kept(invoices.join("2026-007.pdf")), "answered once: the setting");
        assert_eq!(place_in(&care, &settings(invoice::CARE_NONE)), PdfPlace::Shown);
        let kept = std::env::temp_dir().join("care-stand-in");
        assert_eq!(place_in(&care, &settings(&kept.display().to_string())), PdfPlace::Kept(kept.join("2026-007.pdf")));
        let other = Invoice { number: "2026-008".into(), health: false, ..care.clone() };
        assert_eq!(place_in(&other, &settings("")), PdfPlace::Kept(invoices.join("2026-008 Ann Example.pdf")), "another invoice: never asked");
        // An invoice from before November 2026 (no file kept), said nowhere: printed beside the copies in clear.
        let page = printed_at(&care, PdfPlace::Shown).unwrap();
        assert_eq!((page["shown"].as_bool(), page["html"].is_string()), (Some(true), true), "{page}");
        assert!(page["pdf"].as_str().is_some_and(|p| p.ends_with("2026-007.pdf") && !p.starts_with(&invoices.display().to_string())), "{page}");
        // What the window opens: never a care invoice's plain copy but where the person said.
        let code = include_str!("invoices.rs").split("\n#[cfg(test)]").next().unwrap();
        assert!(!code.contains("projects::pdf_path("), "every copy through pdf_place");
    }

    /// The Projects page says a project's rate as its side card says it, in its client's
    /// currency (review 58 R58-11): the card's words for the same rate and currency, francs
    /// never in euros, none for no rate; the page's currency is the card's
    /// (`invoices::rate_currency` with the contacts).
    #[test]
    fn the_page_says_the_rate_as_its_card_does() {
        sioul_core::config::stand_ins_only();
        let rate = sioul_core::sheets::sheet("project").unwrap().spots.iter().find(|s| s.field == "rate").unwrap();
        for (amount, currency) in [(60.0, "CHF"), (62.5, "EUR"), (60.0, ""), (-12.0, "GBP")] {
            let mut shown = serde_json::json!({ "title": "Garden", "for_client": true, "client": "ACME", "rate": amount });
            rate_said(&mut shown, currency);
            let card = crate::things::field_words(tr(), rate, &serde_json::json!({ "rate": amount, "currency": currency }), &serde_json::json!({}));
            assert!(!card.is_empty(), "{currency}");
            assert_eq!(shown["rate_words"].as_str(), Some(card.as_str()), "{currency}");
        }
        let mut francs = serde_json::json!({ "rate": 60.0 });
        rate_said(&mut francs, "CHF");
        let words = francs["rate_words"].as_str().unwrap_or_default().to_string();
        assert!(words.contains("CHF") && !words.contains('€'), "{words}");
        let mut none = serde_json::json!({ "rate": 0.0 });
        rate_said(&mut none, "CHF");
        assert_eq!(none["rate_words"], "", "no rate: none said");
        let code = include_str!("projects.rs").split("\nmod tests {").next().unwrap();
        let view = code.split("pub(crate) fn page_view(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(view.contains("crate::invoices::rate_currency(") && view.contains("&loaded(shared).contacts") && view.contains("rate_said(&mut shown"), "{view}");
    }

    /// The form's « Enregistrer » is gone with its form (side cards, step 4): a project is
    /// written by its card's writes alone (`things`), never by a synchronous invokable.
    #[test]
    fn no_project_is_saved_but_by_its_card() {
        let backend = include_str!("backend.rs");
        assert!(!backend.contains("fn save_project(") && !backend.contains("fn project_saved(") && !backend.contains("fn remove_project("), "the form's invokables are gone");
        let code = include_str!("projects.rs").split("#[cfg(test)]").next().unwrap().to_string();
        assert!(!code.contains("fn save_later("));
    }

    /// The forms' saves run in the order asked, after one another, off the asking thread.
    #[test]
    fn the_forms_saves_run_in_order_off_the_asking_thread() {
        let shared = Arc::new(Shared::default());
        let here = std::thread::current().id();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        for n in 0..5 {
            let seen = Arc::clone(&seen);
            shared.form_writes.put("test-forms", Box::new(move || seen.lock().unwrap().push((n, std::thread::current().id()))));
        }
        assert!(shared.form_writes.wait_idle(std::time::Duration::from_secs(60)));
        let seen = seen.lock().unwrap();
        assert_eq!(seen.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        assert!(seen.iter().all(|(_, thread)| *thread != here), "never on the thread that asked");
    }

    /// Sharing set up and the keyring not answering: the sharing's key not
    /// read, so the other computers' claims and series cannot be read here,
    /// and nothing says this one may number an invoice: refused with
    /// "invoice-unchecked", never numbered as if it were alone (the fourth
    /// review's re-review, R1: counted as on, it numbered, and a number could
    /// be given twice). On this thread alone (`share::SET_UP`, `KEYRING_LATE`).
    #[test]
    fn invoices_are_never_numbered_while_the_keyring_does_not_answer() {
        crate::share::SET_UP.with(|s| s.set(true));
        crate::share::KEYRING_LATE.with(|l| l.set(true));
        let refused = invoices_held_elsewhere(&Shared::default());
        crate::share::SET_UP.with(|s| s.set(false));
        crate::share::KEYRING_LATE.with(|l| l.set(false));
        let refused: serde_json::Value = serde_json::from_str(&refused.expect("refused")).unwrap();
        assert_eq!(refused["error"].as_str(), Some(tr().text("invoice-unchecked", None).as_str()), "{refused}");
        assert_eq!(refused["elsewhere"].as_bool(), Some(false));
    }

    /// The Time page's table by area counts each task once, where it leans,
    /// and never under an area that is not ticked.
    #[test]
    fn a_leisure_task_in_a_personal_project_counts_as_leisure() {
        use sioul_core::areas::{Area, TaskAreas};
        let areas = TaskAreas {
            work_categories: vec!["work".into()],
            leisure_categories: vec!["leisure".into()],
            personal_categories: Vec::new(),
            household_categories: Vec::new(),
            household_hours: false,
            projects: vec![("choir".into(), Area::PERSONAL)],
        };
        let score = sioul_core::tasks::Task { categories: vec!["leisure".into()], projects: vec!["choir".into()], ..Default::default() };
        assert_eq!(table_area(&areas, &score, "", Area::ALL), Area::LEISURE);
        assert_eq!(table_area(&areas, &score, "choir", Area::WORK), Area::LEISURE, "one project chosen: the ticks aside");
        assert_eq!(table_area(&areas, &score, "", Area::ADMIN), Area::ADMIN, "leisure not ticked: the area ticked it is in");
        let errand = sioul_core::tasks::Task { projects: vec!["choir".into()], ..Default::default() };
        assert_eq!(table_area(&areas, &errand, "", Area::ALL), Area::PERSONAL, "nothing narrower: the first of both, admin, in the table");
    }

    /// The projects' filter, the Projects and Time pages' (docs/areas.md, "A
    /// full list never follows the hours"): every area by default, at any
    /// hour; your ticks held for good and kept in this device's view file,
    /// "Selon vos heures" giving the hours' areas back; a project listed when
    /// its area meets the ticks, one that shows for no area (unsaid, no
    /// client, no open task) whatever the ticks, every row given with whether
    /// it shows.
    #[test]
    fn the_projects_filter_shows_every_area_until_you_tick() {
        use sioul_core::areas::{Area, Here, Time, Week};
        use sioul_core::quiet::{Mode, Reason};
        let mode = |time: Time| Mode { quiet: time != Time::Work, time, week: Week { work_hours: true, admin_hours: true, ..Week::default() }, reason: Reason::Working, until: None, back: None, label: String::new(), here: Here::default() };
        let dir = std::env::temp_dir().join(format!("sioul-projects-view-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sioul").join("projects-view.toml");
        let now = 1_800_000_000;
        for time in [Time::Work, Time::Admin, Time::Leisure, Time::Sleep] {
            assert_eq!(filter_in(&path, &mode(time), now).0, Area::ALL, "every area at {time:?}");
        }
        assert!(!path.exists(), "nothing written while nothing is ticked");
        // Work ticked in the evening: held at any hour, a week later too.
        tick_areas_in(&path, "work", &mode(Time::Leisure), now);
        let (shown, filter) = filter_in(&path, &mode(Time::Leisure), now + 60);
        assert_eq!((shown, filter.own), (Area::WORK, true));
        assert!(std::fs::read_to_string(&path).unwrap().contains("ticked = \"work\""));
        assert_eq!(filter_in(&path, &mode(Time::Sleep), now + 7 * 86_400).0, Area::WORK, "never brought back by the hours");
        // Every area ticked again: the usual state, nothing kept.
        tick_areas_in(&path, "work+admin+household+leisure", &mode(Time::Work), now);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("ticked"));
        // "Selon vos heures" ticked in Domaine: the hours' areas.
        sioul_core::viewdisplay::set_field_in(&path.with_file_name("view-display.toml"), "projects", "hours", "yes").unwrap();
        // « Ménage » with no hours of its own comes at any hour (`areas::brought`, M1).
        assert_eq!(filter_in(&path, &mode(Time::Work), now).0, Area::WORK.with(Area::HOUSEHOLD), "at work, work's projects");
        assert_eq!(filter_in(&path, &mode(Time::Leisure), now).0, Area::LEISURE.with(Area::HOUSEHOLD));
        // The rows: each with whether it shows, in their order.
        let row = |id: &str, area: &str| projectview::ProjectRow { id: id.into(), title: id.into(), for_client: false, status: String::new(), state: "open".into(), client: String::new(), open_tasks: 0, unbilled: String::new(), area: area.into(), ai: false, waiting: false, look_now: false, created: String::new(), changed: String::new() };
        let rows = || vec![row("lumen", "work"), row("garden", "admin+leisure"), row("choir", "leisure"), row("old", "")];
        let shown = |ticked: Area| listed(rows(), ticked).into_iter().map(|l| (l.row.id, l.shown)).collect::<Vec<_>>();
        let at = |ids: &[(&str, bool)]| ids.iter().map(|(id, on)| (id.to_string(), *on)).collect::<Vec<_>>();
        assert_eq!(shown(Area::LEISURE), at(&[("lumen", false), ("garden", true), ("choir", true), ("old", false)]));
        assert_eq!(shown(Area::WORK), at(&[("lumen", true), ("garden", false), ("choir", false), ("old", false)]), "no area: never under Work (issue #5)");
        assert_eq!(shown(Area::WORK.with(Area::ADMIN)), at(&[("lumen", true), ("garden", true), ("choir", false), ("old", false)]));
        assert_eq!(shown(Area::ALL), at(&[("lumen", true), ("garden", true), ("choir", true), ("old", true)]), "no area: under All areas alone");
        assert_eq!(shown(Area::default()), at(&[("lumen", false), ("garden", false), ("choir", false), ("old", false)]));
        let json = serde_json::to_value(listed(rows(), Area::ADMIN)).unwrap();
        assert_eq!((json[1]["id"].as_str(), json[1]["area"].as_str(), json[1]["shown"].as_bool()), (Some("garden"), Some("admin+leisure"), Some(true)), "{json}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The projects' filter shapes two pages alone, the Projects list and the
    /// Time page (`page_rows`, `time`): the export, a project's page, its
    /// invoices and every "to bill" read every stretch whatever the ticks (the
    /// review of the branch `views`, finding 2). Read in this file's source:
    /// each function of its own that asks the filter.
    #[test]
    fn only_the_projects_list_and_the_time_page_read_the_filter() {
        let needle = ["filter(&crate::hours", "::mode_at("].concat();
        let mut readers: Vec<String> = Vec::new();
        let mut current = String::new();
        for line in include_str!("projects.rs").lines() {
            if let Some(rest) = ["pub(crate) fn ", "fn "].iter().find_map(|head| line.strip_prefix(head)) {
                current = rest.split(['(', '<']).next().unwrap_or_default().to_string();
            }
            if line.starts_with("mod tests") {
                break;
            }
            if line.contains(&needle) && !readers.contains(&current) {
                readers.push(current.clone());
            }
        }
        assert_eq!(readers, ["page_rows_with", "time"]);
        // What the time page's "to bill" and the export read: every stretch (`entries`, unfiltered).
        assert!(include_str!("projects.rs").contains("let all = timereport::entries(&timelog::sessions(), &loaded.tasks, &loaded.projects, &sioul_core::zone::current());"), "the export reads every stretch");
    }

    /// The words for "Where things stand" (the project's page and side card, B48)
    /// reach the projects' file as the form sends them: each one it shows,
    /// "" taking one out, a note chosen among the notes written as its path;
    /// a form that sends none of them (an older window's) changes none.
    #[test]
    fn the_form_s_standing_reaches_the_file() {
        let dir = std::env::temp_dir().join(format!("sioul-form-standing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(projects::FILE);
        std::fs::write(&file, "[[project]]\nid = \"lease\"\ntitle = \"Lease\"\nwaiting_for = \"The answer\"\n").unwrap();
        let read = || ProjectStore::load(&dir).unwrap().get("lease").cloned().unwrap();
        // As the form sends it (`save`): every field it shows, the tie of a new one too.
        let sent = r#"{"title":"Lease","kind":"","status":"waiting","client":"","rate":0,"budget":"","area":"","ai":false,"outcome":"Signed, keys in hand.","waiting_for":"","look_again":"2027-01-20","record":"sioul:note/Housing/lease.md","tie":""}"#;
        let edit: ProjectEdit = serde_json::from_str(sent).unwrap();
        projects::save_project(&file, "lease", &edit).unwrap();
        let lease = read();
        assert_eq!((lease.outcome.as_deref(), lease.waiting_for.as_deref(), lease.look_again.as_deref(), lease.record.as_deref()), (Some("Signed, keys in hand."), None, Some("2027-01-20"), Some("Housing/lease.md")));
        assert_eq!(lease.state(), projects::State::Waiting);
        // An older window's form: none of them sent, none changed.
        let older: ProjectEdit = serde_json::from_str(r#"{"title":"The lease","kind":"","status":"waiting","client":"","rate":0,"budget":"","area":"","ai":false}"#).unwrap();
        projects::save_project(&file, "lease", &older).unwrap();
        let lease = read();
        assert_eq!((lease.title.as_str(), lease.outcome.as_deref(), lease.record.as_deref()), ("The lease", Some("Signed, keys in hand."), Some("Housing/lease.md")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Paid, then its Undo (review of 36002ea, must-fix 3): an invoice
    /// another device marked paid stays paid; one Paid made paid is unpaid
    /// again. Its budget line's part (a line already real, one changed since)
    /// is `budget::tests::paid_then_not_paid_leaves_the_budget_as_it_was`.
    #[test]
    fn paid_s_undo_puts_back_only_what_paid_changed() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let folder = invoice::folder();
        let today = Zoned::now().date();
        for (number, paid_before) in [("2026-901", false), ("2026-902", true)] {
            let bill = invoice::Invoice { number: number.into(), date: today.to_string(), due: today.to_string(), currency: "EUR".into(), totals: invoice::Totals { due: 1000, ..Default::default() }, ..Default::default() };
            invoice::keep_issued(&folder, &bill).unwrap();
            if paid_before {
                life::add_payment(&folder, &device(), number, invoice::Payment { date: today.to_string(), amount: 1000, means: "transfer".into(), ..Default::default() }, tr()).unwrap();
            }
            let before = paid_as(number, true, today).unwrap().unwrap();
            assert_eq!(before.payment.is_none(), paid_before, "{number}: nothing left to pay when paid before");
            let all = invoice::all_in(&folder);
            assert!(all.iter().any(|i| i.number == number && i.status(&all) == invoice::Status::Paid), "marked paid");
            paid_back(number, before, today).unwrap();
            let all = invoice::all_in(&folder);
            assert_eq!(all.iter().find(|i| i.number == number).map(|i| i.status(&all).settled()), Some(paid_before), "{number}: as it was before Paid");
        }
    }

    /// A project's open tasks as it is closed or archived (`tasks_written`):
    /// left as they are (nothing written), marked done, or taken out of it,
    /// its other projects kept; a task done already, in another project only,
    /// or in a list you only read, untouched. One Undo puts every file back
    /// (`agentwrites::Said::put_back`, what `set_state`'s Undo calls).
    #[test]
    fn a_closed_project_s_open_tasks_are_left_done_or_moved_and_put_back() {
        use sioul_core::tasks::{self as core_tasks, Status, TaskEdit};
        let dir = std::env::temp_dir().join(format!("sioul-close-tasks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zone = jiff::tz::TimeZone::UTC;
        let now: jiff::Zoned = "2026-12-12T10:00:00+00:00[UTC]".parse().unwrap();
        let made = |uid: &str, projects: &[&str], done: bool| {
            let edit = TaskEdit { title: format!("Task {uid}"), projects: projects.iter().map(|p| p.to_string()).collect(), ..TaskEdit::default() };
            let mut text = core_tasks::new_task(&edit, uid, &zone, &now).unwrap();
            if done {
                text = core_tasks::set_status(&text, Status::Completed, &zone, &now).unwrap();
            }
            let path = dir.join(format!("{uid}.ics"));
            std::fs::write(&path, &text).unwrap();
            let mut task = core_tasks::task_of_text(&text, &zone).unwrap();
            task.key = path.display().to_string();
            task
        };
        let mut theirs = made("theirs", &["garden"], false);
        theirs.read_only = true;
        let tasks = vec![made("seeds", &["garden"], false), made("fence", &["garden", "home"], false), made("done", &["garden"], true), made("other", &["home"], false), theirs];
        let texts = || tasks.iter().map(|t| std::fs::read_to_string(&t.key).unwrap()).collect::<Vec<_>>();
        let before = texts();
        let read = |uid: &str| core_tasks::task_of_text(&std::fs::read_to_string(dir.join(format!("{uid}.ics"))).unwrap(), &zone).unwrap();
        let (left, uids) = tasks_written(&tasks, "garden", TasksThen::Leave, &zone, &now);
        assert!(left.is_empty() && uids.is_empty(), "left as they are: nothing written");
        let (done, uids) = tasks_written(&tasks, "garden", TasksThen::Complete, &zone, &now);
        assert_eq!(uids, ["seeds", "fence"]);
        let files = done.write().unwrap();
        assert_eq!([read("seeds").status, read("fence").status, read("other").status, read("theirs").status], [Status::Completed, Status::Completed, Status::NeedsAction, Status::NeedsAction]);
        let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
        assert!(said.put_back(), "Undo");
        assert_eq!(texts(), before, "every task as it was");
        let (moved, uids) = tasks_written(&tasks, "garden", TasksThen::Move, &zone, &now);
        assert_eq!(uids, ["seeds", "fence"]);
        let files = moved.write().unwrap();
        assert_eq!((read("seeds").projects, read("fence").projects, read("seeds").status), (Vec::<String>::new(), vec!["home".to_string()], Status::NeedsAction), "out of it, its other projects kept, still to do");
        assert!(sioul_core::agentwrites::Said { at: 0, line: String::new(), files }.put_back());
        assert_eq!(texts(), before);
        assert_eq!([TasksThen::of("complete"), TasksThen::of("move"), TasksThen::of("leave"), TasksThen::of("")], [TasksThen::Complete, TasksThen::Move, TasksThen::Leave, TasksThen::Leave]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
