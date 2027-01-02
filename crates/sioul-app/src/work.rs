// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tasks, notes, links and focus behind the window (docs/tasks.md).
//!
//! Tasks are written to their list's folder at once, then the account's sync
//! sends them, as contacts and events are. The plan is computed again after
//! every change, on a thread; the window only lays out what the core worded.
//! Everything links reach (tasks, events, contacts, notes, drafts, mail
//! headers) is read once per change and kept, so the Related panel answers at
//! once.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, load_config, say, tell, tr};
use crate::{mail, pim};
use cxx_qt_lib::QString;
use jiff::tz::TimeZone;
use jiff::civil::Date;
use jiff::{Timestamp, Zoned};
use serde::Serialize;
use sioul_core::capture;
use sioul_core::card::Card;
use sioul_core::projects::ProjectStore;
use sioul_core::compose::Draft;
use sioul_core::clients::linked;
use sioul_core::links::{self, Kind as LinkKind, Loaded, LocalLinks};
use sioul_core::notes;
use sioul_core::plan::{self, Plan, Settings};
use sioul_core::taskview::{self, BoardView, Context, Filter, ListView, NowView, Others, TimelineView};
use sioul_core::tasks::{self, ContactRef, Link, Status, Task, TaskEdit};
use sioul_core::timelog::{self, Running};
use sioul_core::today::{Today, Weather};
use sioul_core::vdir::{self, Collection, Kind};
use sioul_core::{agenda, contacts, lines, maildir};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::Ordering;

/// Where new notes go in the notes folder, unless the configuration says otherwise.
const NOTES_FOLDER: &str = "notes";

/// What the task pages ask for: the list's grouping, done tasks, a search, one
/// project, one kind and category. All but the searches are kept between sessions.
#[derive(Clone, Default, Serialize, serde::Deserialize)]
pub(crate) struct WorkState {
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub done: bool,
    #[serde(skip)]
    pub query: String,
    /// One project; `case`, its name in a file kept before, reads too.
    #[serde(default, alias = "case")]
    pub project: String,
    /// The kind asked is kept here; the rest of it is an older Sioul's, taken into the view's
    /// display once (`taskhead::take_kept_before`), as `by`, `done` and `project` are.
    #[serde(default)]
    pub filter: Filter,
    /// « Plus de critères… » of Tasks, for this window (`taskhead::Criteria`).
    #[serde(skip)]
    pub criteria: crate::taskhead::Criteria,
    #[serde(skip)]
    pub notes_query: String,
    /// What the Notes page lists: "folder" (the tree, as it starts),
    /// "changed", "created" (`notesview::Show`). This device's own, as is
    /// the whole file. A `notes_tree` kept by an older Sioul is passed over.
    #[serde(default)]
    pub notes_show: String,
    /// The type of notes it lists: "all", "text", "sound", "pdf", "other" (`notes::Kinds`).
    #[serde(default)]
    pub notes_type: String,
    /// How other pages were left: a column folded, a section open ("sites-narrow"…).
    #[serde(default)]
    pub flags: std::collections::BTreeMap<String, bool>,
    /// Numbers of how pages were left on this device ("agenda-hour": the
    /// zoom of the agenda's Day and Week, an hour's height in points). An
    /// older Sioul passes the table over, and drops it when it writes the file.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub numbers: std::collections::BTreeMap<String, f64>,
    /// Words of how pages were left on this device ("letters-node": the
    /// line chosen in the Letters page's tree, "bookmarks-folder": the
    /// Bookmarks page's folder). An older Sioul passes the table over, and
    /// drops it when it writes the file: the page then opens on its first line.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub texts: std::collections::BTreeMap<String, String>,
    /// The tasks with steps opened in List, Board and the Gantt, by UID: the
    /// others are one row each (`taskview::Fold`, composed tasks §7.2). Kept
    /// here, never in the task.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub opened: BTreeSet<String>,
    /// The address book the last card made in the contact form on this
    /// device went into, "account/id": a new card's form proposes it when
    /// the list is not filtered on one book (`contacts::book_for_new`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub contact_book: String,
}

impl WorkState {
    pub(crate) fn path() -> PathBuf {
        sioul_core::config::state_dir().join("tasks-view.toml")
    }

    /// The choices as you left them.
    pub(crate) fn load() -> WorkState {
        WorkState::load_from(&WorkState::path())
    }

    /// The choices kept in the file at `path` (none: the defaults).
    pub(crate) fn load_from(path: &Path) -> WorkState {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// The choices written whole at `path`. The view's writer's thread alone
    /// calls it (`viewstate::Writer`): a setter changes the choices in memory
    /// and hands a copy to the writer, never writing on the window's thread
    /// nor with `Shared::work` held.
    pub(crate) fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = crate::files::create_dir_all(parent);
        }
        match toml::to_string(self) {
            Ok(text) => {
                if let Err(e) = crate::files::write(path, text) {
                    eprintln!("sioul: how the pages were left could not be kept ({e}): kept at the next change");
                }
            }
            Err(e) => eprintln!("sioul: how the pages were left could not be written as text ({e})"),
        }
    }
}

/// Everything read, kept until the next change. On the window's thread
/// (`sealed::on_window_thread`) it never reads once something was read: with
/// the cache just emptied it gives what is known (the plan's read, else the
/// last read, `loaded_known`), and the read is the job's that emptied it
/// (`show_work`, which every change that empties the cache asks). A read of
/// every task, event, contact, note and mailbox index there held the window
/// for minutes on a slow computer with a sealed profile (8 December 2026,
/// Windows). Before anything is known, the window's thread reads nothing
/// either: it is given an empty reading, and the first reading is the jobs'
/// that the start asks (`start_jobs`), whose plan the pages then show
/// (before: a card or a list opened in the first seconds read
/// every task, event, contact and note there, 0.3 to 5 s, and waited for the
/// local index's lock while the Tasks job held it).
pub(crate) fn loaded(shared: &Shared) -> Arc<Loaded> {
    if let Some(found) = shared.loaded.lock().ok().and_then(|l| l.clone()) {
        return found;
    }
    if sioul_core::sealed::on_window_thread() {
        return loaded_known(shared).unwrap_or_default();
    }
    let fresh = read_loaded(shared);
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = Some(Arc::clone(&fresh));
    }
    if let Ok(mut last) = shared.loaded_last.lock() {
        *last = Some(Arc::clone(&fresh));
    }
    fresh
}

#[cfg(test)]
thread_local! {
    /// The reads of everything made on this thread (`read_loaded`): a job
    /// that reads the tasks alone is checked by them, never by the files
    /// other tests write meanwhile (the agenda's job, review of 1880bce, L9).
    pub(crate) static LOADS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Everything read again for a new plan (`replan_now`), kept as what the
/// pages read from here on: what was written before it began (a task just
/// made, a tie) is in it.
fn read_again(shared: &Shared) -> Arc<Loaded> {
    let fresh = read_loaded(shared);
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = Some(Arc::clone(&fresh));
    }
    fresh
}

/// Everything as the files are now, leaving out what waits ten seconds to
/// be deleted: the kept reading updated from what was said changed since
/// (`sioul_core::kept`: the files named read again alone, the kinds said
/// without names looked at by their stamps), never read whole again but at
/// the first reading and when a setting changed. Its cost goes to the log
/// (`sioul-perf: kept: …`).
fn read_loaded(shared: &Shared) -> Arc<Loaded> {
    #[cfg(test)]
    LOADS.with(|n| n.set(n.get() + 1));
    // An event deleted, a task's time block left to the plan: gone from what things are tied to, too.
    let (removed, _) = mail::hidden_pim(shared);
    let mut told = shared.told.lock().map(|mut told| std::mem::take(&mut *told)).unwrap_or_default();
    // Where no watch tells of other programs' changes (Windows, macOS), and in the tests, which
    // write files as another program would: every file looked at by its stamp each time.
    if cfg!(test) || !cfg!(any(target_os = "linux", target_os = "android")) {
        told.all = true;
    }
    let config = load_config();
    let mut kept = shared.kept.lock().unwrap_or_else(|poisoned| {
        // A panic while it was updated: nothing kept is trusted, all read again.
        let mut kept = poisoned.into_inner();
        *kept = sioul_core::kept::Kept::new();
        kept
    });
    // The first reading of this run: from the copy the last run kept, when it reads (not in the
    // tests, whose stand-in folders other tests write).
    if !cfg!(test) && kept.loaded().is_none() && !kept.restored()
        && let Some(restored) = sioul_core::kept::read_snapshot().and_then(|bytes| sioul_core::kept::Kept::restore(&bytes))
    {
        *kept = restored;
    }
    // Restored: its reading at once; what was said waits for the look that follows it.
    if kept.restored() {
        if let Ok(mut pending) = shared.told.lock() {
            pending.add(&told);
            pending.all = true;
        }
        told = sioul_core::kept::Told::default();
    }
    // A phone's notes, on its shared storage, take seconds to stamp: looked at away from this lock.
    kept.notes_away = cfg!(target_os = "android") && !cfg!(test);
    // The window's watch names what another program writes in the notes: a look at everything
    // walks them only once an hour then (`sioul_core::kept::NotesWalk`, item 16).
    kept.notes_watched = shared.notes_watched.load(Ordering::SeqCst);
    let (loaded, refreshed) = kept.refresh(&config, &told, &removed);
    // Not in the tests: a copy written on a thread of its own would land in the stand-in
    // folders other tests share and clear.
    let copy = if cfg!(test) { None } else { kept.snapshot_due() };
    drop(kept);
    eprintln!("{}", refreshed.line(&loaded));
    if refreshed.restored {
        shared.kept_look_due.store(true, Ordering::SeqCst);
    }
    if refreshed.notes_look_due {
        shared.notes_check_due.store(true, Ordering::SeqCst);
    }
    // The copy for the next run, written off every lock, at most every ten minutes
    // (`sioul_core::kept::SAVE_EVERY`), and at once when Sioul is put away or closes (`keep_copy_now`).
    if let Some(bytes) = copy {
        crate::spawn_named("kept-copy", move || {
            if let Err(e) = sioul_core::kept::save_snapshot(&bytes) {
                eprintln!("sioul: the kept reading's copy for the next start: {e}");
            }
        });
    }
    loaded
}

/// The kept reading's copy for the next start written now, on a thread of
/// its own, when anything was read since the last one (`Kept::snapshot_now`):
/// Sioul put away on a phone, which Android may end then, or closing.
/// Otherwise it is written at most every ten minutes (`kept::SAVE_EVERY`).
/// Said on the channel once done, written or not: closing waits a moment for it.
pub(crate) fn keep_copy_now(shared: &Arc<Shared>) -> std::sync::mpsc::Receiver<()> {
    let (done, waited) = std::sync::mpsc::channel();
    let shared = Arc::clone(shared);
    crate::spawn_named("kept-copy", move || {
        // Not in the tests: the copy would land in the stand-in folders other tests share and clear.
        let copy = if cfg!(test) { None } else { shared.kept.lock().ok().and_then(|mut kept| kept.snapshot_now()) };
        if let Some(bytes) = copy
            && let Err(e) = sioul_core::kept::save_snapshot(&bytes)
        {
            eprintln!("sioul: the kept reading's copy for the next start: {e}");
        }
        let _ = done.send(());
    });
    waited
}

/// The kept reading's next update looks at every file by its stamp: the
/// window back in front, another program's or a sync app's files.
pub(crate) fn look_at_everything(shared: &Shared) {
    if let Ok(mut told) = shared.told.lock() {
        told.all = true;
    }
}

/// The files an exchange wrote (`share::Outcome::paths`), read again alone
/// at the kept reading's next update, every other file looked at by its stamp.
pub(crate) fn exchange_wrote(shared: &Shared, paths: &BTreeSet<PathBuf>) {
    if let Ok(mut told) = shared.told.lock() {
        told.files.extend(paths.iter().cloned());
        told.all = true;
    }
}

/// The room for tasks (`plan::settings_from`): read as the window reads it
/// (its blocks kept in memory, the days' own meals as the Health page keeps
/// them), then made as an agent's server makes it, in one place. `read` is
/// the plan's one read of the calendars (`Desk::new`).
fn settings(weather: Weather, situation: &sioul_core::quiet::Situation, loaded: &Loaded, shared: &Shared, read: &[sioul_core::agenda::Occurrence]) -> Settings {
    let config = load_config();
    let now = sioul_core::zone::now();
    // The tasks pinned to a time: a block is its task's time, never an event of its own (docs/tasks.md, "Pinned to a time").
    let pins = crate::blocks::pins(shared, read, &loaded.tasks, &now);
    // Meals, naps and the night, as the health file says them, never a medicine; a file
    // lost or that does not read: as its last good read said them (`Needs::read`).
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
    sioul_core::plan::settings_from(sioul_core::plan::Inputs {
        config: &config,
        now: &now,
        read,
        pins,
        needs: &needs,
        days: crate::health::days(),
        hour_blocks: crate::hours::blocks(&shared.hours, &now),
        weather,
        situation,
        projects: &loaded.projects,
        tasks: &loaded.tasks,
        // The events there are: a task that prepares one gone waits for a date (`pairs`).
        appointments: Some(sioul_core::pairs::appointments_here(&loaded.events, now.time_zone())),
        // The forecast kept at the weather's place: what « Par temps sec » is laid by (conditions §1.3).
        forecast: sioul_core::weather::read_kept(&crate::backend::weather_cache()),
        mine: sioul_core::itinerary::Mine::of(&sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()).me(), tr()),
        located: sioul_core::places::Places::load_here(),
        ways: sioul_core::ways::Ways::load_here(),
    })
}

/// Asleep, Now chooses among every task all the same: its cover asked ("Show anyway"), until the page is left.
static SHOWN_ANYWAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn show_anyway(qt: &QtThread, shared: &Arc<Shared>, on: bool) {
    if SHOWN_ANYWAY.swap(on, Ordering::Relaxed) != on {
        show_work(qt, shared);
    }
}

/// The tasks made on the Tasks page since it showed, by UID: kept in view
/// whatever the hours until it is left (decided 3 November 2026: a task made
/// in quiet time no longer vanishes at once; `taskview::Filter::fresh`).
static FRESH: std::sync::Mutex<BTreeSet<String>> = std::sync::Mutex::new(BTreeSet::new());

/// The Tasks page was left: the tasks made there follow the hours again.
pub(crate) fn forget_fresh(qt: &QtThread, shared: &Arc<Shared>) {
    let had = FRESH.lock().map(|mut fresh| std::mem::take(&mut *fresh)).is_ok_and(|was| !was.is_empty());
    if had {
        show_work(qt, shared);
    }
}

/// The people the person filter offers (16 December 2026, the Tasks page's
/// chooser, docs/tasks.md "Assigned to"): everyone open tasks name but you,
/// each with how many, named as your household names them (a person whose
/// card or address it is), else as the task does.
fn assignee_choices(tasks: &[Task], lists_off: &BTreeSet<String>, household: &sioul_core::persons::Persons, own_addresses: &[String]) -> Vec<AssigneeChoice> {
    let me = tasks::Me::of(&household.me, own_addresses);
    let name_of = |who: &tasks::Assignee| {
        household
            .persons
            .iter()
            .find(|p| (!who.contact.is_empty() && p.cards.iter().any(|c| contacts::same_card(&who.contact, &links::contact_uri(c)))) || (!who.address.is_empty() && p.emails.values().any(|e| e.value.trim().eq_ignore_ascii_case(&who.address))))
            .map(|p| p.name.trim().to_string())
            .unwrap_or_default()
    };
    taskview::assignees_of(tasks, lists_off, &me, name_of).into_iter().map(|a| AssigneeChoice { id: a.id, name: a.name, count: a.count }).collect()
}

/// The tasks made on the page, each with the line its row says while the
/// hours hide it: when it comes back, from the hours of the coming week
/// (`quiet::back_for`); none made, nothing read.
fn fresh_lines(hours: &crate::hours::Hours, tasks: &[Task], quiet: Option<&sioul_core::quiet::QuietTasks>) -> BTreeMap<String, String> {
    let fresh: Vec<String> = FRESH.lock().map(|f| f.iter().cloned().collect()).unwrap_or_default();
    if fresh.is_empty() {
        return BTreeMap::new();
    }
    let now = sioul_core::zone::now();
    let hidden: Vec<&Task> = tasks.iter().filter(|t| fresh.contains(&t.uid) && quiet.is_some_and(|q| !q.keeps(t))).collect();
    let frames = match (quiet, hidden.is_empty()) {
        (Some(_), false) => {
            let config = load_config();
            let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
            let horizon = now.checked_add(jiff::Span::new().days(7)).unwrap_or_else(|_| now.clone());
            sioul_core::quiet::frames(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &crate::hours::blocks(hours, &now), &config.porch_windows(), &now, &horizon, &[], 400)
        }
        _ => Vec::new(),
    };
    fresh
        .into_iter()
        .map(|uid| {
            let line = hidden
                .iter()
                .find(|t| t.uid == uid)
                .and_then(|t| sioul_core::quiet::back_for(quiet?, t, &frames))
                .map(|back| {
                    let day = if back.date() == now.date() { tr().text("day-today", None) } else { day_name(back.date(), now.date()) };
                    say("task-comes-back", &[("day", day), ("time", back.strftime("%H:%M").to_string())])
                })
                .or_else(|| hidden.iter().any(|t| t.uid == uid).then(|| tr().text("task-comes-back-later", None)))
                .unwrap_or_default();
            (uid, line)
        })
        .collect()
}

/// The moment, for the task pages: quiet or not, offices open or not (each
/// task's office by its card's hours, when it has some).
pub(crate) fn situation(hours: &crate::hours::Hours, loaded: &Loaded) -> sioul_core::quiet::Situation {
    let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
    let now = sioul_core::zone::now();
    let cards = sioul_core::opening::Cards::of(&loaded.contacts);
    // On this device: the task pages keep what comes forward on it (`Situation::on`).
    sioul_core::quiet::Situation::now(&load_config(), &overrides, &crate::hours::blocks(hours, &now), &now, tr(), &loaded.projects, &cards).on(&crate::dispatch::lines())
}

/// The plan, and what it needs, from what was read.
pub(crate) struct Desk {
    loaded: Arc<Loaded>,
    /// The calendars from today's midnight, the plan's horizon ahead
    /// (`plan::HORIZON_DAYS`), read once: the plan, today's layout and the
    /// agenda's coming weeks all read these. Kept as read: those whose
    /// deletion waits ("Undo") are left out at each use, so that an Undo
    /// brings them back at once (review of 1880bce, L1).
    read: Arc<Vec<sioul_core::agenda::Occurrence>>,
    filter: Filter,
    offices: taskview::Offices,
    plan: Plan,
    today: Today,
    sessions: Vec<timelog::Session>,
    spent: BTreeMap<String, u32>,
    stopped: BTreeMap<String, String>,
    settings: Settings,
    /// Work rests now (quiet time); the filter alone says only that hours are set.
    quiet: bool,
    /// The appointments and their legs (`pairs::outings`): what a step comes before.
    outings: BTreeMap<String, sioul_core::pairs::Outing>,
}

impl Desk {
    fn new(loaded: Arc<Loaded>, shared: &Shared) -> Desk {
        let now = sioul_core::zone::now();
        let date = now.date();
        // The morning's reading of a watch weighed once (preset J.4, `readings::weigh`), here where
        // the day's plan is made, off the window's thread: a reading that came through the sharing too.
        // Read, weighed and written under the file's lock, so that a tap saved meanwhile is seen (R-RL-2).
        let preset = sioul_core::readings::preset_of(&load_config());
        let path = Today::default_path();
        let today = sioul_core::filelock::with_lock(&path, || -> Result<Today, String> {
            let mut today = Today::load(&path, date);
            if sioul_core::readings::weigh(&mut today, &sioul_core::readings::folder(), preset, &now)
                && let Err(why) = today.save(&path)
            {
                eprintln!("sioul: the day's weather by the watch's reading not kept: {why}");
            }
            Ok(today)
        })
        .unwrap_or_else(|_| Today::load(&path, date));
        let sessions = timelog::sessions();
        let spent = timelog::spent_now(&sessions, &loaded.tasks, &sioul_core::zone::current());
        let stopped = sessions.iter().filter(|s| !s.note.is_empty()).map(|s| (s.task.clone(), s.note.clone())).collect();
        let situation = situation(&shared.hours, &loaded);
        // The plan's one read of the calendars (`read`), kept as read; the plan leaves out what waits for Undo.
        let midnight = date.to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
        let read = Arc::new(sioul_core::agenda::occurrences(midnight, midnight + sioul_core::plan::HORIZON_DAYS * 86_400));
        let (removed, skipped) = mail::hidden_pim(shared);
        let live = pim::without_waiting(read.as_ref().clone(), &removed, &skipped);
        // What your record says: ratings said after tasks, corrected lengths, what a day holds (docs/capacity.md).
        let mut settings = crate::capacity::planned(settings(today.weather_now(), &situation, &loaded, shared, &live), &loaded.tasks, &sessions);
        // A steady plan keeps today's order as first planned (docs/tasks.md, "A steady plan").
        let planning = load_config().planning;
        settings.kept = today.kept_for(&planning);
        // The order set by hand today, whatever the pace (docs/tasks.md, "The day's order by hand").
        settings.hand = today.by_hand();
        // "Not now": after the day's other steps (docs/tasks.md, principle 3), or after its moment
        // (tasks-availability T7), which follows its anchor as the calendars read now.
        settings.later = today.later.clone();
        (settings.later_from, settings.later_after) = sioul_core::today::moments(&today, &live, &loaded.tasks);
        let plan = plan::plan(&loaded.tasks, date, &settings, &spent, &today.aside);
        // The first plan of the day keeps its order, for every device (today.toml travels).
        let mut today = today;
        if today.keep_order(&planning, &plan, date, now.timestamp().as_second()) {
            let _ = today.save(&Today::default_path());
        }
        // Asleep no task shows, unless the page asked to see them all.
        let anyway = situation.mode.sleeps() && SHOWN_ANYWAY.load(Ordering::Relaxed);
        let filter = Filter { quiet: if anyway { None } else { situation.quiet_tasks() }, ..Filter::default() };
        let quiet = situation.mode.quiet;
        let outings = sioul_core::pairs::outings(&loaded.events);
        Desk { loaded, read, filter, offices: taskview::Offices { sky: settings.sky.clone(), here: settings.stand.here(&now), ..situation.offices }, plan, today, sessions, spent, stopped, settings, quiet, outings }
    }

    /// "Until Thursday 8 October: about 2 h of steps, 6 h of room.", for a date asked.
    fn budget_line(&self, date: jiff::civil::Date) -> String {
        let today = sioul_core::zone::now().date();
        let budget = plan::cushion(&self.loaded.tasks, &self.plan, &self.settings, today, date);
        if budget.need == 0 {
            return String::new();
        }
        let span = |minutes: u32| match (minutes / 60, minutes % 60) {
            (0, m) => format!("{m} min"),
            (h, 0) => format!("{h} h"),
            (h, m) => format!("{h} h {m:02}"),
        };
        let id = if budget.need > budget.room { "time-budget-short" } else { "time-budget" };
        say(id, &[("date", tr().day(date)), ("need", span(budget.need)), ("room", span(budget.room))])
    }

    /// « D'ici 18:15 : environ 1 h 35 d'étapes, 2 h 40 de place. » (tasks-availability §4.6, T8):
    /// on a day with a task dated today with an hour, the time budget to that hour; "" otherwise.
    fn hour_budget(&self) -> String {
        let now = sioul_core::zone::now();
        let laid = sioul_core::dayview::lay_on(now.date(), &now, &self.read, &self.plan, &self.loaded.tasks, &self.settings, sioul_core::dayview::Drawn::ALL);
        let facts = sioul_core::days::of_the_day(now.date(), now.time_zone(), Some(&laid), &self.loaded.tasks, &self.today.later);
        hour_budget_line(sioul_core::days::by_the_hour(&laid, &facts, now.timestamp().as_second()))
    }

    /// The next date asked within a week, among the tasks shown, and its time budget; on a day
    /// with a task dated today with an hour, the time budget to that hour instead (T8).
    fn next_budget(&self) -> String {
        let by_hour = self.hour_budget();
        if !by_hour.is_empty() {
            return by_hour;
        }
        let today = sioul_core::zone::now().date();
        let week = today.checked_add(jiff::Span::new().days(7)).unwrap_or(today);
        let shown = |t: &&Task| self.filter.quiet.as_ref().is_none_or(|q| q.keeps(t));
        let next = self.loaded.tasks.iter().filter(|t| t.status.is_open()).filter(shown).filter(|t| self.plan.items.get(&t.uid).is_some_and(|p| !p.optional)).filter_map(|t| t.due_date()).filter(|d| *d >= today && *d <= week).min();
        next.map(|date| self.budget_line(date)).unwrap_or_default()
    }

    fn context(&self) -> Context<'_> {
        self.context_with(&self.filter)
    }

    /// The task views' context, through `filter` (the page's choices).
    fn context_with<'a>(&'a self, filter: &'a Filter) -> Context<'a> {
        Context { filter, offices: self.offices.clone(), tasks: &self.loaded.tasks, plan: &self.plan, today: sioul_core::zone::now().date(), tr: tr(), projects: &self.loaded.projects, spent: &self.spent, stopped: &self.stopped, outings: &self.outings }
    }

    fn task(&self, uid: &str) -> Option<&Task> {
        self.loaded.tasks.iter().find(|t| t.uid == uid)
    }
}

#[derive(Serialize)]
pub(crate) struct ListChoice {
    pub(crate) id: String,
    name: String,
    /// Its name on a task's card: no owner nor place, unless two are the same (`vdir::short_names`).
    short: String,
    color: Option<String>,
    /// Waits to be created on the server.
    pending: bool,
    /// It keeps tasks; a calendar that does not is shown, greyed, with why.
    pub(crate) tasks: bool,
    /// Where it is kept: this device only, or a server (its icon, PlaceMark.qml).
    kept: sioul_core::vdir::Kept,
    /// Someone else's, shared with you (`Collection::shared_by`): listed after
    /// yours, its owner in its name, never the list a new task goes to by itself.
    shared: bool,
}

#[derive(Serialize)]
struct ProjectChoice {
    id: String,
    title: String,
}

#[derive(Serialize)]
struct AssigneeChoice {
    /// What the filter keeps (`taskview::assignee_id`).
    id: String,
    name: String,
    /// How many open tasks name them: the menu's bare count (« Alex · 20 »).
    count: usize,
}

#[derive(Serialize)]
struct KindChoice {
    id: String,
    label: String,
}

/// The projects a task can go in: the current ones (open or waiting), never a closed or archived one.
fn projects_offered(loaded: &Loaded) -> Vec<ProjectChoice> {
    loaded.projects.iter().filter(|c| c.is_current()).map(|c| ProjectChoice { id: c.id.clone(), title: c.title.clone() }).collect()
}

fn kinds_offered() -> Vec<KindChoice> {
    load_config().task_kinds(tr()).into_iter().map(|(id, label)| KindChoice { id, label }).collect()
}

/// The open tasks' categories, every list's, the most used first, each as
/// first written (`taskview::categories_of`): what a task's card and the
/// batch bar offer to give a task. The page's filter offers those in view
/// alone (`Filter::categories_offered`, decided 14 December 2026).
pub(crate) fn categories_of(tasks: &[Task]) -> Vec<String> {
    taskview::categories_of(tasks)
}

/// Whether the task `uid` among `tasks` is a pharmacy or renewal errand
/// (`health::is_errand`, by Sioul's own mark on it, as the home card and
/// the agenda read it): its card is health (the Recents guard, review of part
/// 8, later 2).
pub(crate) fn errand_among(tasks: &[Task], uid: &str) -> bool {
    tasks.iter().find(|t| t.uid == uid).is_some_and(|t| sioul_core::health::is_errand(t, &Default::default()))
}

/// Everything as the plan last read it, else the last read kept; none before
/// the first read: what a card reads on the window's thread, never the stores.
pub(crate) fn loaded_known(shared: &Shared) -> Option<Arc<Loaded>> {
    plan_shown()
        .map(|p| Arc::clone(&p.desk.loaded))
        .or_else(|| shared.loaded.lock().ok().and_then(|l| l.clone()))
        .or_else(|| shared.loaded_last.lock().ok().and_then(|l| l.clone()))
}

/// The tags of one type in use (docs/looks.md), each once, sorted: what its
/// ⚙ gives looks to, beside those given one already. Notes' and contacts'
/// from the last read; bookmarks', supplies', papers' and letters' from
/// their files, small, read when the ⚙ opens. Each type its own set.
pub(crate) fn tags_in_use(shared: &Shared, kind: &str) -> String {
    use sioul_core::looks;
    let config = load_config();
    let loaded = || loaded_known(shared);
    let names: Vec<String> = match kind {
        looks::NOTE => loaded().and_then(|l| l.vault.as_deref().map(|v| v.notes.iter().flat_map(|n| n.tags.iter().cloned()).collect())).unwrap_or_default(),
        looks::GROUP => loaded().map(|l| l.contacts.iter().flat_map(|c| c.categories.iter().cloned()).collect()).unwrap_or_default(),
        looks::BOOKMARK => sioul_core::bookmarks::opened().ok().and_then(|door| sioul_core::bookmarks::list(door.as_ref()).ok()).map(|listed| listed.bookmarks.into_iter().flat_map(|b| b.categories).collect()).unwrap_or_default(),
        looks::SUPPLY => config.records_root().and_then(|r| sioul_core::supplies::List::load(&r).ok()).map(|list| list.supplies.into_iter().map(|s| s.category).collect()).unwrap_or_default(),
        looks::PAPER => config.places().and_then(|p| sioul_core::papers::Wallet::load_at(&p).ok()).map(|w| w.papers.into_iter().flat_map(|p| p.tags).collect()).unwrap_or_default(),
        looks::LETTER => config.places().and_then(|p| sioul_core::letters::Letters::load_at(&p).ok()).map(|l| l.list.into_iter().flat_map(|l| l.tags).collect()).unwrap_or_default(),
        _ => Vec::new(),
    };
    crate::backend::json(&looks::tags_in_use(names))
}

/// What a task's card offers to choose from, wherever it opens (the card
/// host, the unified agenda, part 3): `{projects, kinds, categories}`, as the
/// Tasks page's JSON gives them, from the plan as last made or the last read;
/// never a read of the stores on the window's thread (empty lists before the
/// first read).
pub(crate) fn task_choices(shared: &Shared) -> String {
    let loaded = loaded_known(shared);
    let (projects, categories) = loaded.as_deref().map_or_else(|| (Vec::new(), Vec::new()), |l| (projects_offered(l), categories_of(&l.tasks)));
    crate::backend::json(&serde_json::json!({ "projects": projects, "kinds": kinds_offered(), "categories": categories }))
}

/// What the task page shows: its four views at once, so switching is instant.
#[derive(Serialize)]
struct TasksShown {
    /// The choices as you left them.
    view: WorkState,
    /// What the head asks, as these views were made with it (`taskhead`).
    display: sioul_core::viewdisplay::Display,
    criteria: crate::taskhead::Criteria,
    /// The kinds of task, in your language.
    kinds: Vec<KindChoice>,
    /// The categories open tasks have, every list's, the most used first: what the batch bar gives.
    categories: Vec<String>,
    /// The categories the page's filter offers (decided 14 December 2026): the open tasks' in
    /// view, of the lists ticked and the project chosen (`Filter::categories_offered`).
    filter_categories: Vec<String>,
    /// The people open tasks are assigned to, the most assigned first (`taskview::assignees_of`).
    assignees: Vec<AssigneeChoice>,
    /// How many open tasks are not the person's (`Task::not_yours`): the person filter offers
    /// « Everyone » while there is one.
    not_yours: usize,
    weather: Weather,
    now: NowView,
    list: ListView,
    board: BoardView,
    timeline: TimelineView,
    lists: Vec<ListChoice>,
    projects: Vec<ProjectChoice>,
    /// No list can take tasks yet.
    no_list: bool,
    /// Work time or quiet time.
    quiet: bool,
    /// "Monday. The plan starts with: …", once work is back, on its day.
    first_step: String,
    first_step_task: String,
    /// The next date asked within a week: the time budget until then, else "".
    budget: String,
    /// In free time, leisure offered, never a list to finish (docs/pauses.md).
    free: Vec<serde_json::Value>,
    /// The agenda filter, as its list shows it on this page: the lists that
    /// take tasks, grouped by whose they are (`agenda::FilterNow::shown`).
    agendas: crate::agenda::FilterShown,
    /// The same filter as the full views (list, board, timeline) show it:
    /// your word alone, never the hours (`FilterNow::shown_as`).
    agendas_full: crate::agenda::FilterShown,
    /// A steady plan (`[planning] pace = "steady"`): today's order kept as
    /// first planned, Now says so and offers Plan again (`plan_again`).
    steady: bool,
    /// Today's order is one set by hand (`put_in_day`): Now says so the same way.
    by_hand: bool,
    /// The tab « Routines » (chores-routines R5, `routines::view`), narrowed by
    /// the head as « Liste » is: its words, its domains and categories, and
    /// the tab's own states (`routines_shown`).
    routines: sioul_core::routines::View,
    /// The tab's own states as kept (the view "routines"); empty: the usual two.
    routine_states: Vec<String>,
}

/// Today, laid out: the events of today and every step the plan gives
/// today, whatever the hour, for the Day, the Week and Tasks ▸ The day, which
/// hide nothing. Its slots of time for you are those of today laid from the
/// tasks the calm views keep now on this device, as today was always laid
/// (`dayview::today`): those are written for every process of this device
/// (notifications, and calls where a cell says so, read them), and the
/// drawn day carries them in place of its own (`dayview::with_slots_of`).
fn today_laid_out(desk: &Desk, shared: &Shared) -> sioul_core::dayview::DayView {
    let now = sioul_core::zone::now();
    let midnight = now.date().to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
    // Until the next midnight: a day of 23 or 25 hours when the clocks change.
    let next_midnight = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()).map_or(midnight + 86_400, |z| z.timestamp().as_second());
    // Today's events, from the plan's one read; deleted, or an occurrence left out, while "Undo" is offered: gone already.
    let (removed, skipped) = crate::mail::hidden_pim(shared);
    let events: Vec<sioul_core::agenda::Occurrence> = pim::without_waiting(desk.read.iter().filter(|o| o.end > midnight && o.start < next_midnight).cloned().collect(), &removed, &skipped);
    let two = sioul_core::dayview::today(&now, &events, &desk.plan, &desk.loaded.tasks, desk.filter.quiet.as_ref(), &desk.settings);
    dressed_today(two, &desk.loaded.tasks, |day, tasks| crate::capacity::dress(&shared.hours, day, tasks))
}

/// Today's two layouts dressed: the slots in force written from the one laid
/// from the tasks kept (`write`: `capacity::dress`, which writes them for
/// every process of this device), never from the one drawn; the drawn day in
/// words, given those slots in place of its own (`dayview::with_slots_of`).
fn dressed_today(two: sioul_core::dayview::Today, tasks: &[Task], write: impl FnOnce(&mut sioul_core::dayview::DayView, &[Task])) -> sioul_core::dayview::DayView {
    let sioul_core::dayview::Today { drawn: mut day, mut kept } = two;
    // Meals and naps without a name of their own: their usual one, in your language.
    for block in day.blocks.iter_mut().filter(|b| (b.kind == "meal" || b.kind == "nap") && b.title.trim().is_empty()) {
        block.title = crate::health::block_name(block.kind, &block.key, "");
    }
    write(&mut kept, tasks);
    crate::capacity::dress_words(&mut day, tasks);
    sioul_core::dayview::with_slots_of(&mut day, &kept);
    day
}

/// The plan as the Tasks job last made it, with its one read of the
/// calendars: what the agenda, a task's card and `laid` read, so that none of
/// them plans again (today is laid, and its slots of time for you written, by
/// the Tasks job alone).
pub(crate) struct PlanShown {
    /// The files' stamp taken before it was read (`timeline::Stamp`): a write
    /// after it, by this program or another, the sync included, makes it older.
    pub(crate) stamp: sioul_core::timeline::Stamp,
    /// The day it was made on: the plan's today.
    pub(crate) made_on: jiff::civil::Date,
    pub(crate) desk: Arc<Desk>,
    /// Today as laid and dressed then, or laid again since from it
    /// (`relay_today`): what the agenda draws of today, the one producer of
    /// today's layout (the unified agenda, §2.5.1). Every task's steps,
    /// whatever the hour, with the slots of time for you in force (those of
    /// the tasks kept now): What comes leaves out the steps the hours hide
    /// now (`quiet`).
    pub(crate) today: sioul_core::dayview::DayView,
}

impl PlanShown {
    /// Whether nothing was written since it was read: no write of this
    /// program's, no file made, replaced or taken out in a calendar's folder by
    /// any program (`vdir::calendars_stamp`).
    pub(crate) fn current(&self) -> bool {
        self.stamp == sioul_core::timeline::Stamp::now()
    }

    /// The tasks put off for today (« Pas aujourd'hui »).
    pub(crate) fn aside(&self) -> &BTreeSet<String> {
        &self.desk.today.aside
    }

    /// The plan's one read of the calendars (`Desk::read`), and the plan.
    pub(crate) fn read(&self) -> &[sioul_core::agenda::Occurrence] {
        &self.desk.read
    }

    pub(crate) fn plan(&self) -> &Plan {
        &self.desk.plan
    }

    pub(crate) fn loaded(&self) -> &Arc<Loaded> {
        &self.desk.loaded
    }

    /// The days' room the plan was made with: their hours, meals and pins.
    pub(crate) fn settings(&self) -> &Settings {
        &self.desk.settings
    }

    /// What the hours hide now from the calm views, Tasks ▸ Now and the
    /// Agenda's What comes (`Filter::quiet`); never from the full views.
    pub(crate) fn quiet(&self) -> Option<&sioul_core::quiet::QuietTasks> {
        self.desk.filter.quiet.as_ref()
    }
}

/// The plan last made (`show_work`).
#[cfg(not(test))]
static PLAN_SHOWN: std::sync::Mutex<Option<Arc<PlanShown>>> = std::sync::Mutex::new(None);

#[cfg(test)]
thread_local! {
    /// A test's plan, in its own thread: never another test's, run beside it.
    static PLAN_SHOWN: std::cell::RefCell<Option<Arc<PlanShown>>> = const { std::cell::RefCell::new(None) };
}

fn publish(shown: PlanShown) {
    #[cfg(not(test))]
    {
        // The old one let go after the lock: a whole Desk, never dropped while the window waits for it (`task()`).
        let old = (*PLAN_SHOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)).replace(Arc::new(shown));
        drop(old);
    }
    #[cfg(test)]
    PLAN_SHOWN.with(|plan| *plan.borrow_mut() = Some(Arc::new(shown)));
}

/// A plan made now and published, as the Tasks job makes it (`show_work`:
/// the stamp before the read), for the tests of what reads it; `forget_plan`
/// lets it go. In the test's own thread.
#[cfg(test)]
pub(crate) fn publish_now(shared: &Shared) {
    let stamp = sioul_core::timeline::Stamp::now();
    let desk = Desk::new(read_loaded(shared), shared);
    let today = today_laid_out(&desk, shared);
    publish(PlanShown { stamp, made_on: sioul_core::zone::now().date(), desk: Arc::new(desk), today });
}

/// The same, the calm views' filter set to `quiet` (`Filter::quiet`), as the
/// hours would set it: what the tests of the full views read.
#[cfg(test)]
pub(crate) fn publish_now_with(shared: &Shared, quiet: Option<sioul_core::quiet::QuietTasks>) {
    let stamp = sioul_core::timeline::Stamp::now();
    let mut desk = Desk::new(read_loaded(shared), shared);
    desk.filter.quiet = quiet;
    let today = today_laid_out(&desk, shared);
    publish(PlanShown { stamp, made_on: sioul_core::zone::now().date(), desk: Arc::new(desk), today });
}

/// A calm views' filter that hides work's tasks, as leisure does in a week
/// with working hours: a task of the category "Travail" is work's.
#[cfg(test)]
pub(crate) fn hiding_work() -> sioul_core::quiet::QuietTasks {
    use sioul_core::areas::{Here, TaskAreas, Time, Week};
    sioul_core::quiet::QuietTasks { time: Time::Leisure, week: Week { work_hours: true, ..Week::default() }, areas: TaskAreas { work_categories: vec!["Travail".into()], ..TaskAreas::usual() }, no_movement: false, here: Here::default() }
}

/// A work task (category "Travail") pinned to a block later today, from ten
/// minutes from now for half an hour, in `calendar`: a step the plan lays
/// today whatever room the day has. False when less than three quarters of
/// an hour are left before midnight: no block fits today.
#[cfg(test)]
pub(crate) fn work_task_pinned_today(calendar: &std::path::Path, uid: &str, title: &str) -> bool {
    task_pinned_today(calendar, uid, title, "Travail", 600)
}

/// The same for a task of `category`, its block from `ahead` seconds from now.
#[cfg(test)]
pub(crate) fn task_pinned_today(calendar: &std::path::Path, uid: &str, title: &str, category: &str, ahead: i64) -> bool {
    let now = sioul_core::zone::now();
    let zone = now.time_zone().clone();
    let start = now.timestamp().as_second() + ahead;
    let midnight = now.date().tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(start, |z| z.timestamp().as_second());
    if midnight - start < 35 * 60 {
        return false;
    }
    let edit = TaskEdit { title: title.into(), estimate: 30, categories: vec![category.into()], ..TaskEdit::default() };
    sioul_core::vdir::write_item(&calendar.join(format!("{uid}.ics")), &tasks::new_task(&edit, uid, &zone, &now).unwrap()).unwrap();
    let utc = |at: i64| jiff::Timestamp::from_second(at).unwrap().strftime("%Y%m%dT%H%M%SZ").to_string();
    let block = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}-block\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{title}\r\n{}:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(start), utc(start + 1800), sioul_core::blocks::TASK);
    crate::files::write(calendar.join(format!("{uid}-block.ics")), block).unwrap();
    true
}

#[cfg(test)]
pub(crate) fn forget_plan() {
    PLAN_SHOWN.with(|plan| *plan.borrow_mut() = None);
}

/// Whether Health's list is shown again after a re-plan: today's meals are
/// pushed otherwise than by the plan before (`Settings::shifts`), or no plan
/// of today was made before. Health's list reads them (`health::pushed_on`).
pub(crate) fn health_follows(before: Option<&std::collections::BTreeMap<String, i64>>, after: &std::collections::BTreeMap<String, i64>) -> bool {
    before != Some(after)
}

/// The plan as the Tasks job made it today; else, with `make` (off the
/// window's thread), one made now and not published: what the Projects page
/// reads for "Where things stand" (projects.rs). None, without `make`, before
/// the Tasks job's first plan of the day.
pub(crate) fn plan_today(shared: &Shared, make: bool) -> Option<Plan> {
    let today = sioul_core::zone::now().date();
    if let Some(shown) = plan_shown().filter(|s| s.made_on == today) {
        return Some(shown.plan().clone());
    }
    make.then(|| Desk::new(loaded(shared), shared).plan)
}

/// The plan as the Tasks job last made it; none before its first run.
pub(crate) fn plan_shown() -> Option<Arc<PlanShown>> {
    #[cfg(not(test))]
    return PLAN_SHOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    #[cfg(test)]
    return PLAN_SHOWN.with(|plan| plan.borrow().clone());
}

/// The time a day's meals move past, by the plan's rule (`Settings::with_events`),
/// from `near` (that day's events, with the evening before and the next
/// morning's): today, every event, time blocks included (`Settings::shifts`);
/// another day, its own events and the blocks tasks are pinned to, those of
/// the plan of today (its pins and its tasks), when one is made. One rule for
/// the plan, the agenda, Health's days and the writer of a day's meals
/// (`health::change_day`), whoever read the events (review of 1880bce, later 8).
pub(crate) fn held_from(date: jiff::civil::Date, now: &Zoned, near: Vec<sioul_core::agenda::Occurrence>) -> Vec<(i64, i64)> {
    // A plan older than a write holds its pins where they were: then the blocks as they are now,
    // read in `near` (review of 3a2fbd4, later 10).
    let shown = plan_shown().filter(|s| s.made_on == now.date() && s.current());
    match shown {
        Some(shown) if date != now.date() => {
            let mut held = sioul_core::plan::event_spans(&sioul_core::blocks::without_blocks(near, &shown.loaded().tasks), 0);
            held.extend(shown.plan().pins.values().map(sioul_core::blocks::Pin::span));
            held
        }
        _ => sioul_core::plan::event_spans(&near, 0),
    }
}

/// A day's span with the evening before and the next morning: what a meal can
/// be pushed past, Unix seconds.
fn near_span(date: jiff::civil::Date, zone: &TimeZone) -> (i64, i64) {
    let start = date.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let end = date.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(start + 86_400, |z| z.timestamp().as_second());
    (start - 86_400, end + 86_400)
}

/// `held_from` over the plan's one read, for a day within its reach, while
/// nothing was written since it was read: what Health's days draw and what a
/// day's meal is moved from, so that the plan, the Health page and the writer
/// agree. None with no plan of today yet, a plan older than a write (review
/// of 1880bce, later 4), or a day beyond its reach: each caller then reads.
pub(crate) fn held_by_plan(date: jiff::civil::Date, now: &Zoned) -> Option<Vec<(i64, i64)>> {
    let shown = plan_shown().filter(|s| s.made_on == now.date() && s.current())?;
    let last = now.date().checked_add(jiff::Span::new().days(sioul_core::plan::HORIZON_DAYS - 1)).ok()?;
    if date < now.date() || date > last {
        return None;
    }
    let (from, to) = near_span(date, now.time_zone());
    let near: Vec<sioul_core::agenda::Occurrence> = shown.read().iter().filter(|o| o.end > from && o.start < to).cloned().collect();
    Some(held_from(date, now, near))
}

/// `held_by_plan`, else that day's events, read now, by the same rule: for
/// the writer of a day's meals alone, which reads once a change (never a view
/// made each minute).
pub(crate) fn held_on(date: jiff::civil::Date, now: &Zoned) -> Vec<(i64, i64)> {
    held_by_plan(date, now).unwrap_or_else(|| {
        #[cfg(test)]
        HELD_READS.with(|n| n.set(n.get() + 1));
        let (from, to) = near_span(date, now.time_zone());
        held_from(date, now, sioul_core::agenda::occurrences(from, to))
    })
}

#[cfg(test)]
thread_local! {
    /// How many times this thread read the calendars for a day's held times (`held_on`'s own read).
    pub(crate) static HELD_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}


/// The routines, as the page lists them: the admin window's first (made from
/// what is there now), then yours, each with its steps as lines to change.
pub(crate) fn routines(shared: &Shared) -> String {
    use sioul_core::routines::{Routine, steps_text};
    #[derive(Serialize)]
    struct Shown {
        #[serde(flatten)]
        routine: Routine,
        text: String,
        builtin: bool,
    }
    let desk = Desk::new(loaded(shared), shared);
    let admin = admin_routine(&desk);
    let mut out = vec![Shown { text: steps_text(&admin.steps), routine: admin, builtin: true }];
    // A sequence that became a routine is the routine's now (R7): its entry is kept for an older device alone.
    let states = sioul_core::routines::states(&crate::backend::config_path());
    out.extend(sioul_core::routines::unconverted(&load_config().routines, &states).into_iter().cloned().map(|r| Shown { text: steps_text(&r.steps), routine: r, builtin: false }));
    crate::backend::json(&out)
}

/// « Le créneau des démarches », made from what is there now (the Porch, the
/// plan's next task, a stop): from a plan already made, never on the
/// window's thread (review 24 R24-13: the tab's ▶ plays the one the tab was
/// made with, on the plan's thread).
fn admin_routine(desk: &Desk) -> sioul_core::routines::Routine {
    use sioul_core::routines::{Routine, Step};
    let mut steps = vec![Step { title: tr().text("routine-admin-porch", None), minutes: 10, open: "porch".into() }];
    if let Some(next) = desk.plan.next.as_deref().and_then(|uid| desk.task(uid)) {
        steps.push(Step { title: say("routine-admin-next", &[("title", next.title.clone())]), minutes: desk.plan.items.get(&next.uid).map_or(25, |p| p.left.clamp(5, 45)), open: links::task_uri(&next.uid) });
    }
    steps.push(Step { title: tr().text("routine-admin-stop", None), minutes: 3, open: String::new() });
    Routine { id: "admin".into(), title: tr().text("routine-admin", None), auto: false, steps, ..Routine::default() }
}

/// A routine taken out; returns what went wrong, else "".
pub(crate) fn remove_routine(id: &str) -> String {
    sioul_core::routines::change(&crate::backend::config_path(), |routines| routines.retain(|r| r.id != id)).err().unwrap_or_default()
}

/// The lists a task can go into.
pub(crate) fn writable_lists() -> Vec<ListChoice> {
    let config = load_config();
    let choice = |c: Collection, tasks: bool| ListChoice { pending: vdir::State::load(&c.state_path()).pending, id: format!("{}/{}", c.account, c.id), name: c.label(&config, tr()), short: String::new(), kept: c.kept(&config, tr()), shared: c.shared_by().is_some(), color: c.color, tasks };
    let mut kept: Vec<(Collection, bool)> = tasks::lists().into_iter().filter(|c| !c.read_only && c.takes("VTODO")).map(|c| (c, true)).collect();
    // The calendars that keep no task (Google's, event-only ones): greyed, never hidden.
    kept.extend(vdir::collections(Kind::Calendars).into_iter().filter(|c| !c.read_only && !c.takes("VTODO")).map(|c| (c, false)));
    let short = vdir::short_names(&kept.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(), &config, tr());
    let mut lists: Vec<ListChoice> = kept.into_iter().zip(short).map(|((c, tasks), short)| ListChoice { short, ..choice(c, tasks) }).collect();
    // Yours first, those shared with you after them (the person's word of 15 December 2026).
    lists.sort_by_key(|l| l.shared);
    lists
}

/// A task moved to another list, its steps with it: written there, then taken
/// out here (the accounts send both). When the list would not keep something
/// the task uses, nothing moves until `confirmed`: returns `{"losses": [words]}`,
/// else `{"uid"}` or `{"error"}`.
pub(crate) fn move_task(qt: &QtThread, shared: &Arc<Shared>, uid: &str, list: &str, confirmed: bool) -> String {
    let loaded = loaded(shared);
    let Some(target) = tasks::lists().into_iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == list) else { return answer(Err(tr().text("task-list-no-tasks", None))) };
    // The task and every step under it.
    let mut family: Vec<&Task> = Vec::new();
    let mut queue = vec![uid.to_string()];
    while let Some(next) = queue.pop() {
        if let Some(task) = loaded.tasks.iter().find(|t| t.uid == next) {
            if task.read_only {
                return answer(Err(tr().text("task-read-only", None)));
            }
            queue.extend(loaded.tasks.iter().filter(|t| t.parent() == Some(task.uid.as_str())).map(|t| t.uid.clone()));
            family.push(task);
        }
    }
    if family.is_empty() {
        return answer(Err(tr().text("task-gone", None)));
    }
    let config = load_config();
    let provider = sioul_core::capabilities::provider_of_collection(config.account(&target.account), &target);
    let mut losses: Vec<&str> = family.iter().flat_map(|t| sioul_core::capabilities::task_losses(t, provider)).collect();
    losses.sort_unstable();
    losses.dedup();
    if !losses.is_empty() && !confirmed {
        return serde_json::json!({ "losses": losses.iter().map(|l| tr().text(&format!("loss-{l}"), None)).collect::<Vec<_>>() }).to_string();
    }
    let mut accounts = BTreeSet::new();
    // Through the moves' journal, in one change (a step cut short is finished, never both, never
    // neither: the check of ef8c0ca, low 27); into a list that keeps no link (Google Tasks), a tie to
    // an appointment undone in that same change, so that a move that fails unties nothing (part E0.9;
    // review of ab7daa4, later 5).
    let google = provider == sioul_core::capabilities::Provider::GoogleTasks;
    // Whose stocks, so that a supply line keeps its stock as it moves (review-2 S5): as the last re-plan read them.
    let stocks = crate::supplies::stocks_known(shared).unwrap_or_default();
    let change = match sioul_core::pairs::moved_into(&family, &target.dir, list, &stocks, &loaded.events, google, &sioul_core::zone::now()) {
        Ok(change) => change,
        Err(e) => return answer(Err(e)),
    };
    match change.write() {
        Ok(files) => accounts.extend(files.iter().filter_map(|f| account_of(&f.path))),
        Err(e) => return answer(Err(e)),
    }
    accounts.insert(target.account.clone());
    for account in accounts {
        pim::nudge(shared, &account);
    }
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    show_work(qt, shared);
    answer(Ok(uid.to_string()))
}

/// Reads everything again, computes the task and notes pages on a thread, and shows them.
#[track_caller]
pub(crate) fn show_work(qt: &QtThread, shared: &Arc<Shared>) {
    shared.asked.work_now();
    replan_asked(shared);
    tell_replan_due(qt);
    shared.work_replan.store(true, Ordering::SeqCst);
    let qt = qt.clone();
    crate::backend::coalesced(shared, "tasks", |s| &s.work_job, move |shared| {
        work_run(&qt, shared);
        // Its own writes (the slots of time for you) are shown by this very run: no settle after them.
        shared.asked.work_now();
    });
}

/// Whether the plan as made, `here` where the person was then, is read again for where they are
/// now: another place, or known otherwise (seen where it was supposed, no longer sure).
fn place_changed(here: &sioul_core::whereabouts::Here, now: &sioul_core::whereabouts::Where) -> bool {
    here.at != *now
}

/// Where the person is, read again, never on the window's thread: Now and the day's plan are made
/// again when it changed since the last plan, whoever wrote it (this device's network, the person,
/// an agent, another device), and when what was seen or said ran out. Nothing when it is the same:
/// a device that sees the same place again writes its file without making a view again.
pub(crate) fn place_moved(qt: &QtThread, shared: &Arc<Shared>) {
    let Some(shown) = plan_shown() else { return };
    let here = &shown.desk.offices.here;
    if here.book.is_empty() {
        return;
    }
    let stand = sioul_core::whereabouts::Stand::read(here.book.clone(), &load_config(), true);
    if place_changed(here, &stand.at(&sioul_core::zone::now())) {
        show_work(qt, shared);
    }
}

/// Today laid again from now with what the plan as last made kept (its read,
/// its plan, its settings), reading no store: the step under way, the next,
/// what no longer fits; dressed (the slots of time for you written only when
/// they changed), published, and the agenda follows. While the agenda shows
/// today, at each five minutes' turn of the window's clock and when Sioul
/// comes back. With no plan of today, or one older than a write: the plan is
/// made again instead.
#[track_caller]
pub(crate) fn relay_today(qt: &QtThread, shared: &Arc<Shared>) {
    shared.work_relay.store(true, Ordering::SeqCst);
    let qt = qt.clone();
    crate::backend::coalesced(shared, "tasks", |s| &s.work_job, move |shared| {
        work_run(&qt, shared);
        // Its own writes (the slots of time for you) are shown by this very run: no settle after them.
        shared.asked.work_now();
    });
}

/// The Tasks job's one work, by what was asked: the plan made again
/// (`show_work`), which lays today too and takes a re-lay asked meanwhile
/// with it, else today laid again (`relay_today`). One closure for both:
/// `backend::coalesced` runs the first caller's again while asked, so two
/// closures on one job would lose a request, one swallowing the other.
fn work_run(qt: &QtThread, shared: &Arc<Shared>) {
    let replan = shared.work_replan.swap(false, Ordering::SeqCst);
    let relay = shared.work_relay.swap(false, Ordering::SeqCst);
    if replan {
        replan_now(qt, shared);
    } else if relay {
        relay_now(qt, shared);
    }
}

fn relay_now(qt: &QtThread, shared: &Arc<Shared>) {
    if !relaid(shared) {
        replan_now(qt, shared);
        return;
    }
    crate::agenda::show_agenda(qt, shared);
}

/// Today laid again from the plan as last made, published with it (the same
/// read, the same plan: no store read); false with no plan of today, or one
/// older than a write, which wants the plan made again.
fn relaid(shared: &Shared) -> bool {
    let Some(shown) = plan_shown().filter(|s| s.made_on == sioul_core::zone::now().date() && s.current()) else { return false };
    let today = today_laid_out(&shown.desk, shared);
    publish(PlanShown { stamp: shown.stamp, made_on: shown.made_on, desk: Arc::clone(&shown.desk), today });
    true
}

/// A write the plan must follow (an event moved or saved, a task pinned, a
/// meal moved): its re-plan due from now, before any job is started, so that
/// the agenda's job started next waits for it rather than drawing today from
/// the older plan (`agenda::waits_for_replan`; review of 590eb18, later 12).
/// The writers call it as they write; `show_work` too.
pub(crate) fn replan_asked(shared: &Shared) {
    shared.replan_due.store(true, Ordering::SeqCst);
}

/// The window told whether a re-plan is due (`Sioul::replan_due`), as it is
/// when the window's thread reads it: what was let go on the timeline stays
/// drawn there until the re-plan brings it (review of 590eb18, later 2).
fn tell_replan_due(qt: &QtThread) {
    let _ = qt.queue(|mut sioul| {
        let due = sioul.shared().replan_due.load(Ordering::SeqCst);
        sioul.as_mut().set_replan_due(due);
    });
}

/// A re-plan due until its publish, or until its run ends however it ends
/// (`Shared::replan_due`). `ended` hears it stop being due, with whether it
/// was published: the window is told, and a run ended without a publish (a
/// failure, a panic) starts the agenda's job again, whose days waited for it
/// (review of 590eb18, later 4).
struct ReplanDue<'a> {
    shared: &'a Shared,
    ended: Box<dyn FnMut(bool) + 'a>,
    published: bool,
}

impl<'a> ReplanDue<'a> {
    fn new(shared: &'a Shared, ended: impl FnMut(bool) + 'a) -> ReplanDue<'a> {
        ReplanDue { shared, ended: Box::new(ended), published: false }
    }

    /// Published: no more due, unless another re-plan is already asked (it
    /// keeps it due until its own publish).
    fn published(&mut self) {
        self.published = true;
        self.end(true);
    }

    fn end(&mut self, published: bool) {
        if self.shared.work_replan.load(Ordering::SeqCst) {
            return;
        }
        self.shared.replan_due.store(false, Ordering::SeqCst);
        (self.ended)(published);
    }
}

impl Drop for ReplanDue<'_> {
    fn drop(&mut self) {
        if !self.published {
            self.end(false);
        }
    }
}

/// The plan made again from everything read again (`show_work`).
fn replan_now(qt: &QtThread, shared: &Arc<Shared>) {
    let qt = qt.clone();
    // However this run ends, the re-plan it was stops being due (never an agenda waiting for ever).
    let mut due = ReplanDue::new(shared, |published| {
        tell_replan_due(&qt);
        if !published {
            crate::agenda::show_agenda(&qt, shared);
        }
    });
    {
        let generation = shared.work_generation.fetch_add(1, Ordering::Relaxed) + 1;
        // Last night as a watch measured it, for a night nobody said: written before the days are read.
        if crate::health::measured_waking() {
            let hours = shared.hours.clone();
            crate::spawn_named("health-tick", move || crate::health::day_written(&hours));
        }
        // The files' stamp before anything is read: what is written after, by any
        // program, makes this plan older (`PlanShown::current`).
        let stamp = sioul_core::timeline::Stamp::now();
        let made_on = sioul_core::zone::now().date();
        let began = std::time::Instant::now();
        let fresh = read_again(shared);
        let read_in = began.elapsed();
        // What the head of Tasks asks: the view's kept display and this window's criteria; a kept
        // choice that matches nothing any more is dropped first, and said once.
        crate::taskhead::take_kept_before(shared);
        let state = shared.work.lock().map(|state| state.clone()).unwrap_or_default();
        let mut display = crate::taskhead::display(shared);
        let mut criteria = crate::taskhead::Criteria { kind: state.filter.kind.clone(), ..state.criteria.clone() };
        let kinds_now: Vec<String> = kinds_offered().into_iter().map(|k| k.id).collect();
        // A kept category is checked against the tasks in view, the lists left out by your own word:
        // a list someone shares, unticked, drops its categories (decided 14 December 2026).
        let lists_off = crate::agenda::filter_now().hidden_in_agenda_full();
        for name in crate::taskhead::drop_vanished(shared, &mut display, &mut criteria, &fresh.tasks, &kinds_now, &lists_off) {
            tell(&qt, shared, crate::taskhead::vanished_said(name));
        }
        let planning = std::time::Instant::now();
        let mut desk = Desk::new(fresh, shared);
        let planned_in = planning.elapsed();
        // Counts and times only (docs/building.md, "Timing lines").
        eprintln!("sioul-perf: plan: {} tasks planned in {} ms, after everything read in {} ms", desk.loaded.tasks.len(), planned_in.as_millis(), read_in.as_millis());
        let upkeeping = std::time::Instant::now();
        // What changed elsewhere in the blocks set right, a time given by a drag before them made one:
        // laid again then, at once (`blocks::upkeep`; nothing written when nothing differs).
        // What the rules' engine claims of the presets that left this re-plan (phase 12), read once for it.
        let claims = sioul_core::wiring::engine::Claims::here(&load_config());
        if crate::blocks::upkeep(shared, &desk.loaded.tasks, &sioul_core::zone::now(), &claims) {
            show_work(&qt, shared);
            pim::show_pim(&qt, shared);
        }
        // A routine ticked in another program, found closed: its turn done, open again (chores-routines R2),
        // within this device's bounds, through the task-write queue, said with Undo (review 18 R18-2).
        let now = sioul_core::zone::now();
        let cutoff = tasks::RepairCutoff::here(&tasks::RepairCutoff::default_path(), now.timestamp().as_second());
        for uid in routines_closed_elsewhere(&desk.loaded.tasks, &cutoff, now.date()) {
            crate::taskwrites::reopen(&qt, shared, &uid);
        }
        // A list that became shared: its tasks' mail and card ties kept on this device, once (review 27 R27-4).
        keep_off_newly_shared(&qt, shared, &desk.loaded, &now);
        let blocks_in = upkeeping.elapsed();
        let viewing = std::time::Instant::now();
        // Today laid once, for the day, the agenda and Now: an errand waits there for its hour.
        let today_laid = today_laid_out(&desk, shared);
        desk.plan.errand_hours = sioul_core::dayview::errand_hours(sioul_core::zone::now().date(), &today_laid, &desk.plan);
        desk.plan.leaves = sioul_core::dayview::leaves(&today_laid);
        // The one agenda filter of every view (several agendas): a list it leaves out now is in no view here.
        let agendas = crate::agenda::filter_now();
        // Now and the day are yours alone: theirs, asked, show in the full views only.
        // The doors (Now, the day) follow the hours and the lists alone, never the head's filters.
        let page_filter = Filter { quiet: desk.filter.quiet.clone(), fresh: fresh_lines(&shared.hours, &desk.loaded.tasks, desk.filter.quiet.as_ref()), lists_off: agendas.hidden(), others: Others::Left, ..Filter::default() };
        let cx = desk.context_with(&page_filter);
        // The full views show every task, work, admin and leisure, whatever the hour, as the
        // unified mailbox does: the hours shape Now alone (8 November 2026). What you said
        // still holds there: one kind, a category, a project, a list you turned off.
        // The lists left out are the Agenda's full views' (one filter, one logic: a set chosen shows alone).
        let base = Filter { lists_off: agendas.hidden_in_agenda_full(), ..Filter::default() };
        let areas = sioul_core::areas::TaskAreas::of_config(&load_config(), &desk.loaded.projects);
        let said_now = sioul_core::areafilter::full_list_says(display.hours, &crate::hours::mode_now(&shared.hours));
        let full_filter = crate::taskhead::filter(&display, &criteria, base, said_now, &desk.loaded.tasks, &areas);
        let full = desk.context_with(&full_filter);
        // The board and the Gantt take the words too; the list searches by itself (a step's task with it).
        let worded_filter = crate::taskhead::with_words(&full_filter, &display, &state.query, &desk.loaded.tasks);
        let worded = desk.context_with(&worded_filter);
        let project = None;
        let rest = desk.settings.rest_days();
        let lists = writable_lists();
        let categories = categories_of(&desk.loaded.tasks);
        // The page's filter: the categories of the tasks in view alone (decided 14 December 2026).
        let filter_categories = full_filter.categories_offered(&desk.loaded.tasks);
        // The day's first step, as the plan had it when the day before was closed.
        let today = sioul_core::zone::now();
        let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
        let first = match overrides.first_step_on(today.date()).filter(|_| desk.filter.quiet.is_none()) {
            Some((step, uid)) => (say("first-step-line", &[("day", capitalized(&tr().text(&format!("weekday-{}", today.date().weekday().to_monday_one_offset()), None))), ("step", step.to_string())]), uid.to_string()),
            None => (String::new(), String::new()),
        };
        let shown = TasksShown {
            view: state.clone(),
            kinds: kinds_offered(),
            categories,
            filter_categories,
            assignees: assignee_choices(&desk.loaded.tasks, &full_filter.lists_off, &sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()), &sioul_core::agenda::own_addresses()),
            not_yours: desk.loaded.tasks.iter().filter(|t| t.not_yours && t.status.is_open()).count(),
            weather: desk.today.weather_now(),
            now: {
                // The morning's reading speaks in words, in the weather's own line (no row of its own).
                let mut now = taskview::now(&cx, desk.today.weather_now(), &desk.today.aside);
                if let Some(note) = sioul_core::readings::day_note(&desk.today, &load_config(), cx.tr, &sioul_core::zone::now()) {
                    now.weather_note = note;
                }
                now
            },
            display: display.clone(),
            criteria: criteria.clone(),
            list: taskview::list(&full, crate::taskhead::order(&display), false, &state.query, taskview::Fold::Opened(&state.opened)),
            board: taskview::board(&worded, project, taskview::Fold::Opened(&state.opened)),
            timeline: taskview::timeline(&worded, project, &rest, taskview::Fold::Opened(&state.opened)),
            no_list: lists.is_empty(),
            lists,
            projects: projects_offered(&desk.loaded),
            quiet: desk.quiet,
            first_step: first.0,
            first_step_task: first.1,
            budget: desk.next_budget(),
            free: crate::pauses::offers(&desk.context(), crate::hours::mode_now(&shared.hours).free()),
            agendas: agendas.shown(true),
            agendas_full: agendas.shown_as(true, true),
            steady: load_config().planning.steady(),
            by_hand: !desk.settings.hand.is_empty(),
            routines: routines_shown(shared, &desk, &display, &state.query, said_now, &areas),
            routine_states: crate::viewdisplays::now(shared, ROUTINES_VIEW).states.unwrap_or_default(),
        };
        let tasks_json = crate::backend::json(&shown);
        drop(shown);
        let viewed_in = viewing.elapsed();
        // The plan and today as laid, for the agenda, a task's card and `laid`: published before
        // the window hears of the change, so that what it reads then is this plan.
        let desk = Arc::new(desk);
        // Today's meals as the plan before pushed them past today's events (Health's list reads them).
        let shifts_before = plan_shown().filter(|p| p.made_on == made_on).map(|p| p.settings().shifts.clone());
        publish(PlanShown { stamp, made_on, desk: Arc::clone(&desk), today: today_laid });
        // The cards read: an agenda one of them names gets its owner, once, when nobody said whose it is.
        crate::together::owners_from_cards(&qt, shared);
        // The tasks' writes this plan read: the rows and forms no longer hold them (`taskwrites`, review F1).
        crate::taskwrites::plan_read(&shared.task_writes, stamp.written);
        // The ticks of tasks' notes it read: its own read says them now (`fresher_notes`).
        forget_ticked(shared, stamp.written);
        // The tasks' lists to the window now, before the upkeeps below: they are made from this
        // plan alone, and what an upkeep writes asks a plan of its own (`show_work`).
        let sent_in = began.elapsed();
        let _ = qt.queue(move |mut sioul| {
            // Only the newest (see `backend::show`).
            if sioul.shared().work_generation.load(Ordering::Relaxed) != generation || sioul.shared().work_shown_generation.fetch_max(generation, Ordering::Relaxed) > generation {
                return;
            }
            sioul.as_mut().set_tasks(QString::from(&tasks_json));
            crate::perf::filled(&sioul.shared().start, crate::perf::View::Tasks, false);
            crate::lastview::fresh(&sioul.shared(), crate::lastview::Part::Tasks, &tasks_json);
            // A new reading is in place: the cards ask their ties again. Never left to
            // `tasks` alone, said only when the Tasks page's JSON differs (a task made
            // while a filter hides every task changes nothing there: 12 December 2026).
            sioul.as_mut().ties_read();
        });
        let upkeeping = std::time::Instant::now();
        // What follows an appointment follows it (`moves`): a paired task's date, while it says the
        // day the pairing wrote (`pairs`), and its legs (`anchors`), by one rule.
        let now = sioul_core::zone::now();
        // Only a move this device saw (`moves::Seen`), and again at once only after a write that succeeded (F4, F12).
        // The pages' events alone: a copy left in an account switched off never moves a date (F15).
        // This device's own calendars, which the sharing may carry, read as its last exchange.
        let local = crate::share::local_pull();
        // Read, changed and saved under its lock: the rules' engine writes it too when it follows a move
        // (`wiring::kept`), and a save from either never drops the other's (review of bindings-1, L5). A memory
        // of what was seen, saved whole: without the lock it is written all the same.
        let (closing_from, moved) = sioul_core::filelock::with_lock_or_unlocked(&sioul_core::moves::Seen::path(), || {
            let mut seen = sioul_core::moves::Seen::load();
            let before = seen.clone();
            // What closes by itself, from the first pass on only (kept, never moved): the past at the
            // install is never set aside; a clock behind this build starts nothing (`Seen::closing_since`).
            let closing_from = seen.closing_since(now.timestamp().as_second());
            // From phase 12 the rules' engine follows each move it sees (preset `paired-task-follows`); this
            // module the times of repeating events, and what the engine does not do; nothing while it is off.
            let moved = sioul_core::moves::module_upkeep(&claims, &desk.loaded.tasks, &desk.loaded.events, &mut seen, &now, local);
            if seen != before {
                let _ = seen.save();
            }
            (closing_from, moved)
        });
        // What the children's holder lines ask of your agendas (several agendas, part 3): your
        // stand-ins made, following their child event or taken out, the follow-ups, each said once.
        crate::children::upkeep(&qt, shared, &desk.loaded.events);
        // Supplies (docs/supplies.md): the finished tasks applied in this device's own file, only
        // what is missing; the tasks to resupply made, once, where they go.
        crate::supplies::upkeep(&qt, shared, &desk.loaded.tasks);
        // How often each template was done, for the new-task line's offers (TODO 15z).
        let uses = template_uses(&desk.loaded.tasks);
        if let Ok(mut kept) = shared.template_uses.lock() {
            *kept = uses;
        }
        // A turn that is skipped once its day is over goes to its next turn, silently (R3); a cooking
        // that skips, once its meal of today is over or off (`mealtie`, R9).
        // Only once the meal is over, never while it is off for now (R99-3); only the person's own (R99-11).
        let meals_today = desk.settings.laid_on(now.date(), now.time_zone(), now.date(), &[]);
        let meal_over = |t: &Task| sioul_core::mealtie::day_of(t, now.date()) == Some(now.date()) && sioul_core::mealtie::place_of(&desk.settings.needs, &t.meal).is_some_and(|place| sioul_core::mealtie::over(&meals_today, &place, now.timestamp().as_second()));
        let _ = lapse_turns(&desk.loaded.tasks, now.date(), &meal_over);
        // Cookings tied to a meal by its place, before meals had a name of their own: re-keyed once (R99-1).
        let _ = rekey_meal_ties(&desk.loaded.tasks, &desk.settings.needs);
        // The usual meals' own names written once into the health file, their ids alone (review 99b
        // R99b-1): a meal taken out by an older build then moves no cooking to another meal.
        name_meals_once(&desk.settings.needs);
        // The plan's time for busy tasks with a date asked and no time of their own, as this
        // window's plan lays it (`availability::plan_spans`), for the busy tasks' shared record
        // (`mirrors::plan_seen`); then your availabilities: their mirrors from the freshest view,
        // what waits on their servers (design-availability-sharing §3).
        crate::mirrors::plan_seen(sioul_core::availability::plan_spans(&desk.plan, &desk.settings, &desk.loaded.tasks, &desk.read, &now));
        crate::servers::availability_upkeep(&qt, shared);
        // An appointment over: the steps before it drop quietly, its task closes once none is left (`pairs::closing`).
        let mut moved = moved;
        // Each preset turned off on the Rules page does nothing: nothing set aside nor closed (D.1), nothing
        // given back (D.2). From phase 12 the rules' engine does it for what ends after this device first ran it
        // (`wiring::kept::run_set_aside_preparation`); this module what the engine does not do (`pairs::module_closing`).
        let closed = closing_from.map(|from| sioul_core::pairs::module_closing(&claims, &desk.loaded.tasks, &desk.loaded.events, from, &now, local)).unwrap_or_default();
        if !closed.is_empty()
            && let Ok(files) = closed.write()
        {
            moved.extend(files.into_iter().map(|f| f.path));
        }
        if !moved.is_empty() {
            for account in moved.iter().filter_map(|p| account_of(p)).collect::<BTreeSet<_>>() {
                pim::nudge(shared, &account);
            }
            show_work(&qt, shared);
        }
        // The phone's home screen card: the next step as each coming time will have it (homecard.rs).
        crate::homecard::plan_seen(&shared.hours, &desk.loaded, &desk.plan, &desk.today, &desk.spent, &desk.stopped, &desk.settings.stand.book);
        // Its list cards, from the notes and tasks as they are now (listcard.rs).
        crate::listcard::soon();
        let upkept_in = blocks_in + upkeeping.elapsed();
        // Published: the agenda draws from it (a re-plan asked meanwhile sets it again).
        due.published();
        crate::agenda::show_agenda(&qt, shared);
        // A meal pushed elsewhere by this plan (an event added at lunch): Health's list follows at
        // once, as the agenda does (review of 21436bf, later 7).
        if health_follows(shifts_before.as_ref(), &desk.settings.shifts) {
            crate::health::show_health(&qt, shared);
        }
        // The notes' lists, for the question the page asks now (`notesview`).
        crate::notesview::relist(&qt, shared, &desk.loaded);
        // The time running as this plan reads it, unless it was said since (`focus_said`).
        let focus_seen = shared.focus_said.load(Ordering::SeqCst);
        let focus_json = focus_json(&desk);
        // The time running, in the system's notifications as in the focus window.
        crate::timenote::follow(&qt, shared);
        // Where the run's time went, and when the tasks' lists went to the window (docs/building.md, "Timing lines").
        eprintln!("{}", plan_run_line([read_in, planned_in, upkept_in, viewed_in], sent_in));
        let _ = qt.queue(move |mut sioul| {
            // Only the newest (see `backend::show`): a later run's lists are shown already.
            if sioul.shared().work_shown_generation.load(Ordering::Relaxed) > generation {
                return;
            }
            if focus_still_newest(focus_seen, sioul.shared().focus_said.load(Ordering::SeqCst)) {
                sioul.as_mut().set_focus_session(QString::from(&focus_json));
            }
        });
    }
    // Made from the copy kept at the last run: every file looked at by its stamp now, behind
    // what is shown, and the plan made again if anything moved (`sioul_core::kept`).
    if shared.kept_look_due.swap(false, Ordering::SeqCst) {
        look_at_everything(shared);
        show_work(&qt, shared);
    }
    // The notes looked at by their stamps on a thread of their own, never under the kept
    // reading's lock (a phone's notes folder takes seconds): the plan made again only when
    // something moved (`sioul_core::kept::check_notes`). A look asked while one runs is made
    // after it, by the same thread (`notes_checks`).
    if notes_checks_begin(&shared.notes_check_due, &shared.notes_checking) {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("kept-notes", move || {
            notes_checks(&shared.notes_check_due, &shared.notes_checking, || sioul_core::kept::check_notes(&shared.kept), || show_work(&qt, &shared));
        });
    }
}

/// Whether the caller is to make the looks at the notes asked
/// (`Shared::notes_check_due`, `notes_checks`): one is asked and none runs.
/// An ask made while one runs stays asked, for the one running (review 50,
/// R50-2: it was dropped, and the next walk came an hour later).
pub(crate) fn notes_checks_begin(due: &std::sync::atomic::AtomicBool, checking: &std::sync::atomic::AtomicBool) -> bool {
    due.load(Ordering::SeqCst) && !checking.swap(true, Ordering::SeqCst)
}

/// The looks at the notes asked, made one after the other until none is
/// asked, those asked while one ran included: `look` makes one and says
/// whether something moved, `moved` follows each that did (the plan made
/// again at once, not after the looks asked later). `checking` is let go at
/// the end, and taken again when an ask came between the last look and
/// then. How many looks were made.
pub(crate) fn notes_checks(due: &std::sync::atomic::AtomicBool, checking: &std::sync::atomic::AtomicBool, mut look: impl FnMut() -> bool, mut moved: impl FnMut()) -> usize {
    let mut made = 0;
    loop {
        while due.swap(false, Ordering::SeqCst) {
            made += 1;
            if look() {
                moved();
            }
        }
        checking.store(false, Ordering::SeqCst);
        // Asked after the last look, before `checking` was let go: made here, unless another thread took it.
        if !due.load(Ordering::SeqCst) || checking.swap(true, Ordering::SeqCst) {
            return made;
        }
    }
}

/// One re-plan's timing line (`replan_now`): the read, the plan, the
/// upkeeps it writes (the blocks before its views; moves, closings,
/// children, supplies, the availability's mirrors after them), the pages'
/// views made, and when the tasks' lists went to the window after the run
/// began, before the upkeeps that follow the views. Times only.
fn plan_run_line([read, planned, upkept, viewed]: [std::time::Duration; 4], sent: std::time::Duration) -> String {
    format!(
        "sioul-perf: plan run: read {} ms, planned {} ms, upkeep {} ms, views {} ms; the tasks' lists sent {} ms after the run began",
        read.as_millis(),
        planned.as_millis(),
        upkept.as_millis(),
        viewed.as_millis(),
        sent.as_millis()
    )
}

/// The plan's first step when work comes back: in words, and its task.
#[derive(Serialize, Clone, Default)]
pub(crate) struct FirstStep {
    pub uid: String,
    pub text: String,
}

/// A date asked that falls before work comes back: told once, at closing.
#[derive(Serialize)]
struct Deadline {
    uid: String,
    line: String,
}

/// The screen after closing the day, read in ten seconds: where work went and
/// when it comes back, what got done if anything, the first step, what still
/// gets through. Nothing counts what was not done (docs/tasks.md).
#[derive(Serialize)]
pub(crate) struct Closing {
    /// "Work is put away until Monday 5 October at 09:00."
    put_away: String,
    /// "Done today: …", "Worked on: …": only when something was.
    did: Vec<String>,
    /// "Everything else has its place, from Monday, in the usual order."
    rest: String,
    /// "Monday starts with:"
    starts_with: String,
    first: FirstStep,
    deadline: Option<Deadline>,
    /// "Leave it for Monday".
    leave: String,
}

/// The day closed: the screen to show, when work comes back, and its first step.
pub(crate) struct Closed {
    pub closing: Closing,
    pub back: Zoned,
    pub first: FirstStep,
}

/// "tomorrow", "Monday", "Monday 19 October": the nearer, the shorter.
fn day_name(day: Date, today: Date) -> String {
    if today.tomorrow().is_ok_and(|t| t == day) {
        tr().text("day-tomorrow", None)
    } else if day > today && day.since(today).is_ok_and(|s| s.get_days() < 7) {
        tr().text(&format!("weekday-{}", day.weekday().to_monday_one_offset()), None)
    } else {
        tr().day(day)
    }
}

/// The first letter capitalized, for a word starting a sentence ("lundi" → "Lundi").
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Closes the day in the plan: today's room is taken away and everything flows
/// on to the next days with room, as each morning; nothing is written into the
/// tasks. Computed before the overrides change.
pub(crate) fn closing(shared: &Shared) -> Closed {
    let loaded = loaded(shared);
    let now = sioul_core::zone::now();
    let date = now.date();
    let today = Today::load(&Today::default_path(), date);
    let sessions = timelog::sessions();
    let spent = timelog::spent_now(&sessions, &loaded.tasks, &sioul_core::zone::current());
    let mut situation = situation(&shared.hours, &loaded);
    // The calendars read once for both plans, what waits for Undo left out (`Desk::new`).
    let midnight = date.to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
    let (removed, skipped) = mail::hidden_pim(shared);
    let read = pim::without_waiting(sioul_core::agenda::occurrences(midnight, midnight + sioul_core::plan::HORIZON_DAYS * 86_400), &removed, &skipped);
    // As the day's plan is made: today's order kept, in a steady plan.
    let kept = today.kept_for(&load_config().planning);
    let hand = today.by_hand();
    let before = plan::plan(&loaded.tasks, date, &plan::Settings { kept: kept.clone(), hand: hand.clone(), later: today.later.clone(), ..settings(today.weather_now(), &situation, &loaded, shared, &read) }, &spent, &today.aside);
    situation.closed.insert(date);
    let after = plan::plan(&loaded.tasks, date, &plan::Settings { kept, hand, later: today.later.clone(), ..settings(today.weather_now(), &situation, &loaded, shared, &read) }, &spent, &today.aside);
    let config = load_config();
    let back = sioul_core::quiet::after_today(&config.working_hours(), &sioul_core::vacations::DaysOff::of(&config), &now, i8::try_from(config.agenda.day_start.unwrap_or(7)).unwrap_or(7));
    let back_day = back.date();
    let task = |uid: &str| loaded.tasks.iter().find(|t| t.uid == uid);
    // What got done, and what was worked on: three lines at most, nothing when nothing.
    let morning = date.to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
    let done: Vec<&Task> = loaded.tasks.iter().filter(|t| t.completed.is_some_and(|c| c >= morning)).take(3).collect();
    let mut worked: BTreeMap<String, u32> = BTreeMap::new();
    for session in sessions.iter().filter(|s| s.start >= morning && !s.task.is_empty() && !s.done) {
        if task(&session.task).is_some_and(|t| t.status.is_open()) {
            *worked.entry(session.task.clone()).or_default() += session.minutes;
        }
    }
    let mut did = Vec::new();
    if !done.is_empty() {
        did.push(say("closing-done", &[("list", done.iter().map(|t| t.title.clone()).collect::<Vec<_>>().join(", "))]));
    }
    let room = 3usize.saturating_sub(done.len());
    if room > 0 && !worked.is_empty() {
        let list: Vec<String> = worked.iter().filter_map(|(uid, minutes)| task(uid).map(|t| format!("{} ({})", t.title, sioul_core::timereport::duration(*minutes)))).take(room).collect();
        did.push(say("closing-worked", &[("list", list.join(", "))]));
    }
    // Where the rest went, without a number.
    let moved = before.order.iter().any(|uid| {
        let (Some(was), Some(will)) = (before.items.get(uid), after.items.get(uid)) else { return false };
        !was.optional && was.start.is_some_and(|a| a <= date) && will.start.is_none_or(|b| b > date)
    });
    let rest = if moved { say("closing-rest", &[("day", day_name(back_day, date))]) } else { String::new() };
    // The first step: the note left when a session stopped today, else the plan's first.
    let noted = sessions.iter().filter(|s| s.start >= morning && !s.note.is_empty() && task(&s.task).is_some_and(|t| t.status.is_open())).max_by_key(|s| s.start);
    let first = match noted {
        Some(session) => FirstStep { uid: session.task.clone(), text: session.note.clone() },
        None => after
            .order
            .iter()
            .filter_map(|uid| Some((uid, after.items.get(uid)?)))
            .filter(|(_, p)| !p.optional && p.open_steps == 0 && p.start.is_some_and(|s| s >= back_day))
            .min_by_key(|(_, p)| p.start)
            .and_then(|(uid, p)| {
                let t = task(uid)?;
                let text = if p.left > 0 { format!("{} ({})", t.title, sioul_core::timereport::duration(p.left)) } else { t.title.clone() };
                Some(FirstStep { uid: uid.clone(), text })
            })
            .unwrap_or_default(),
    };
    let starts_with = say("closing-starts-with", &[("day", capitalized(&day_name(back_day, date)))]);
    // A date asked before work comes back: the nearest, told once.
    let deadline = loaded
        .tasks
        .iter()
        .filter(|t| t.status.is_open())
        .filter_map(|t| Some((t, t.due_date()?)))
        .filter(|(_, due)| *due >= date && *due < back_day)
        .min_by_key(|(_, due)| *due)
        .map(|(t, due)| {
            let day = if due == date { tr().text("day-today", None) } else { day_name(due, date) };
            Deadline { uid: t.uid.clone(), line: say("closing-deadline", &[("title", t.title.clone()), ("day", day)]) }
        });
    let closing = Closing {
        put_away: say("closing-put-away", &[("back", sioul_core::quiet::until_text(tr(), &back, &now))]),
        did,
        rest,
        starts_with,
        first: first.clone(),
        deadline,
        leave: say("closing-leave", &[("day", day_name(back_day, date))]),
    };
    Closed { closing, back, first }
}

/// A task with steps opened (its steps shown under it) or folded again, in
/// List, Board and the Gantt; kept for next time, only for tasks still here.
pub(crate) fn fold_task(qt: &QtThread, shared: &Arc<Shared>, uid: &str, open: bool) {
    let kept = shared.work.lock().ok().map(|mut state| {
        if open {
            state.opened.insert(uid.to_string());
        } else {
            state.opened.remove(uid);
        }
        if let Some(loaded) = loaded_known(shared) {
            state.opened.retain(|u| loaded.tasks.iter().any(|t| t.uid == *u));
        }
        shared.view_writer.copy(&state)
    });
    shared.view_writer.keep(kept);
    show_work(qt, shared);
}

/// The account a task file syncs through.
fn account_of(path: &Path) -> Option<String> {
    path.strip_prefix(Kind::Calendars.root()).ok().and_then(|rest| rest.components().next()).map(|c| c.as_os_str().to_string_lossy().to_string())
}

/// Writes a task file, has its account send it, and shows everything again.
fn write(qt: &QtThread, shared: &Arc<Shared>, path: &Path, text: &str) -> Result<(), String> {
    vdir::write_item(path, text)?;
    if let Some(account) = account_of(path) {
        pim::nudge(shared, &account);
    }
    show_work(qt, shared);
    Ok(())
}

/// The list a new task's form names: that one, refused in words when it is
/// gone or can no longer be written (removed on its server, in another app),
/// never another in its place, which could be a list shared with others
/// (review F4); none named: the usual one (`target_list`).
pub(crate) fn chosen_list(id: &str) -> Result<Collection, String> {
    if id.trim().is_empty() {
        return target_list("");
    }
    tasks::lists().into_iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == id).ok_or_else(|| tr().text("task-list-gone", None))
}

/// The list a new task goes into: the one chosen ("account/id"), else the
/// usual one (Tasks ⚙, "New tasks go into"), else the first made for tasks.
/// For what Sioul makes by itself; the form's tasks go through `chosen_list`.
pub(crate) fn target_list(id: &str) -> Result<Collection, String> {
    let lists: Vec<Collection> = tasks::lists().into_iter().filter(|c| !c.read_only).collect();
    let usual = load_config().tasks.list.clone().unwrap_or_default();
    let named = |wanted: &str| lists.iter().find(|c| !wanted.is_empty() && format!("{}/{}", c.account, c.id) == wanted).cloned();
    named(id).or_else(|| named(&usual)).or_else(tasks::default_list).ok_or_else(|| tr().text("task-no-list-yet", None))
}

/// The form of a task not made yet, as `task` gives one made (no card: it is
/// not read yet): blank, or what Add ▾ makes from `from` (`key`, `start`: which
/// message, which occurrence). In `list`, else the usual list; what that list
/// keeps. Nothing is written: `save` with an empty UID makes it, once it has
/// a title. {"error"} when what it comes from is gone.
pub(crate) fn new_form(shared: &Shared, from: &str, key: &str, start: f64, list: &str) -> String {
    let made = if from.is_empty() { Ok(TaskEdit::default()) } else { linked_edit(shared, from, key, start) };
    let mut edit = match made {
        Ok(edit) => edit,
        Err(error) => return answer(Err(error)),
    };
    let loaded = loaded(shared);
    let config = load_config();
    let target = chosen_list(list).ok();
    let list_id = target.as_ref().map(|c| format!("{}/{}", c.account, c.id)).unwrap_or_default();
    // What it is for, preset (docs/areas.md, "A new task's domain"): the hours within its
    // list's domain, or its list's (Tasks ⚙); the list decides who can see it. Nothing
    // preset when neither says anything (a blank profile), nor over a domain given.
    let how = config.tasks.new_area();
    let list_area = target.as_ref().map(|c| sioul_core::agendas::agenda_of(c, &config).area);
    // Its project or its tags say one already (Add ▾ ▸ A task on a client's project): nothing
    // preset over them, the task follows them (review F8).
    let tagged = Task { categories: edit.categories.clone(), projects: edit.projects.clone(), list_id: list_id.clone(), ..Task::default() };
    let tags = sioul_core::areas::TaskAreas::of_config(&config, &loaded.projects).said_by_tags(&tagged);
    let preset = sioul_core::areas::new_task_preset(tags, list_area, crate::hours::time_without_breaks(&sioul_core::zone::now()), how);
    let area_preset = edit.area.trim().is_empty() && !preset.is_empty();
    if area_preset {
        edit.area = preset.id();
    }
    // Where what it is for comes from: "preset", "tags" (its project, its tags), "" (nothing says).
    let area_from = if area_preset { "preset" } else if edit.area.trim().is_empty() && tags.is_some() { "tags" } else { "" };
    let limited = target
        .as_ref()
        .map(|c| sioul_core::capabilities::task_fields_lost(sioul_core::capabilities::provider_of_collection(config.account(&c.account), c), false))
        .unwrap_or_default();
    // What its tags would say it is for, as the panel shows it for a task made.
    let shaped = Task { categories: edit.categories.clone(), projects: edit.projects.clone(), list_id: list_id.clone(), ..Task::default() };
    let area_tags = sioul_core::areas::TaskAreas::of_config(&config, &loaded.projects).by_tags(&shaped).id();
    let source = if from.is_empty() { String::new() } else { loaded.world().describe(&loaded.world().canonical(from)).title };
    // What was felt after tasks of its title or its kind, faint in its form.
    let proposed = sioul_core::capacity::FeltIndex::of(&loaded.tasks).proposal(&Task { title: edit.title.clone(), kind: edit.kind.clone(), ..Task::default() });
    serde_json::json!({
        "card": null,
        "edit": edit,
        "proposed": proposed,
        "steps": [],
        "steps_total": "",
        "step_waits": [],
        "spread_said": "",
        "start_said": "",
        "waits_for": [],
        // What it will free, held until it is made (« Une tâche à faire avant »): [uid, title].
        "frees": edit.frees.iter().map(|u| serde_json::json!([u, loaded.tasks.iter().find(|t| t.uid == *u).map(|t| t.title.clone()).unwrap_or_default()])).collect::<Vec<_>>(),
        "sessions": [],
        "related": [],
        "area_tags": area_tags,
        // The supplies to choose from, for its form's section (`supplies::of_task`).
        "supplies": crate::supplies::of_task(shared, &Task::default()),
        "lists": writable_lists(),
        "list": list_id,
        // Its domain preset, and how (`tasks.new_area`): the form says why, and a list
        // chosen presets it again until it is set by hand.
        "area_preset": area_preset,
        "area_from": area_from,
        "area_how": how.id(),
        // What a word unsaid takes: its bigger task's.
        "importance_above": tasks::importance_above(&loaded.tasks, &Task { relations: vec![tasks::Relation { kind: "PARENT".into(), uid: edit.parent.clone(), ..Default::default() }], ..Task::default() }),
        "limited": limited,
        "budget": "",
        "source": source,
        // As `task` gives them for a task made: nothing computed yet.
        "level": "",
        "estimate_first": null,
        "ratio_line": "",
        "felt_on": "",
    })
    .to_string()
}

/// Makes a task in a list; returns its UID.
fn create(qt: &QtThread, shared: &Arc<Shared>, edit: &TaskEdit, list: &str) -> Result<String, String> {
    let target = target_list(list)?;
    create_as(qt, shared, edit, &target, &vdir::new_name(), &[], &[])
}

/// The lists others see now that this device has not swept yet
/// (`pairs::swept_path`): their tasks' mail's and card's ties and people
/// moved into this device's own `links.toml` (`pairs::kept_off_lists`), one
/// change said with Undo; then each noted as swept, so that an Undo stays.
/// On the Tasks job's thread.
fn keep_off_newly_shared(qt: &QtThread, shared: &Arc<Shared>, loaded: &sioul_core::links::Loaded, now: &Zoned) {
    let tasks = &loaded.tasks;
    let noted = sioul_core::pairs::swept_path();
    let swept = sioul_core::pairs::swept_lists(&noted);
    let lists: Vec<(String, usize)> = tasks::lists().into_iter().filter(|c| !c.read_only).map(|c| (format!("{}/{}", c.account, c.id), c)).filter(|(id, _)| !swept.contains(id)).map(|(id, c)| (id, c.audience())).filter(|(_, audience)| *audience > 1).collect();
    // Never while a list's account syncs (review 30 R30-5): a task just pulled has no line in its
    // record yet and would read as made here. Its accounts' sync held through the sweep; a list
    // whose account is busy waits for the next pass.
    let mut held = std::collections::BTreeMap::new();
    for (id, _) in &lists {
        let account = id.split('/').next().unwrap_or_default().to_string();
        held.entry(account).or_insert_with_key(|account| sioul_sync::unsent::hold_sync(account, std::time::Duration::from_secs(1)));
    }
    let lists: Vec<(String, usize)> = lists.into_iter().filter(|(id, _)| held.get(id.split('/').next().unwrap_or_default()).is_some_and(Option::is_some)).collect();
    if lists.is_empty() {
        return;
    }
    let ids: Vec<String> = lists.iter().map(|(id, _)| id.clone()).collect();
    // Only the person's own (review 28 R28-4): tasks their own Sioul wrote, ties that resolve on their devices.
    let own = sioul_core::agenda::own_addresses();
    let mine = |uri: &str| match sioul_core::links::kind_of(uri) {
        sioul_core::links::Kind::Mail => loaded.mail.get(uri).is_some(),
        sioul_core::links::Kind::Contact => sioul_core::contacts::card_named(&loaded.contacts, uri).is_some(),
        _ => false,
    };
    // Who made each task: this account's own sync record, each list's read once (review 29 R29-3).
    let states: std::collections::BTreeMap<std::path::PathBuf, sioul_core::vdir::State> =
        tasks::lists().into_iter().filter(|c| lists.iter().any(|(id, _)| *id == format!("{}/{}", c.account, c.id))).map(|c| (c.dir.clone(), sioul_core::vdir::State::load(&c.state_path()))).collect();
    let made = |path: &std::path::Path| path.parent().and_then(|dir| states.get(dir)).is_some_and(|state| sioul_core::vdir::made_here(state, path));
    match sioul_core::pairs::kept_off_lists(tasks, &lists, now, &own, &mine, &made).and_then(|change| change.write()) {
        Ok(files) => {
            if let Err(e) = sioul_core::pairs::note_swept(&noted, &ids) {
                eprintln!("sioul: the shared lists swept: {e}");
            }
            if !files.is_empty() {
                let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
                mail::offer_back(qt, shared, tr().text("shared-ties-kept-here", None), move |qt, shared| {
                    if said.put_back() {
                        show_work(qt, shared);
                        String::new()
                    } else {
                        tr().text("undo-too-late", None)
                    }
                });
                show_work(qt, shared);
            }
        }
        Err(e) => eprintln!("sioul: the ties of a list now shared: {e}"),
    }
}

/// An event's guests as a task's people field offers them (« Les invités de
/// l'événement »): each address once, lower case, without `mailto:`.
pub(crate) fn appointment_guests(guests: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for address in guests.iter().map(|g| g.trim().trim_start_matches("mailto:").to_lowercase()).filter(|a| a.contains('@')) {
        if !out.contains(&address) {
            out.push(address);
        }
    }
    out
}

/// Makes a task from its form in the usual list (« La journée »'s « Tâche »,
/// `daypage`); returns its UID. Called off the window's thread.
pub(crate) fn make_task(qt: &QtThread, shared: &Arc<Shared>, edit: &TaskEdit) -> Result<String, String> {
    create(qt, shared, edit, "")
}

/// Makes a task in `target` under `uid`; returns it.
fn create_as(qt: &QtThread, shared: &Arc<Shared>, edit: &TaskEdit, target: &Collection, uid: &str, ties: &[String], lines: &[String]) -> Result<String, String> {
    if edit.title.trim().is_empty() {
        return Err(tr().text("task-no-title", None));
    }
    let uid = uid.to_string();
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    // A step goes after its bigger task's others, as they are on disk now: the
    // page may not have read the one added a moment ago (`tasks::next_in_sequence`).
    let mut edit = edit.clone();
    // A delay that follows the season: the hemisphere of the weather's place, on the routine (R22-16).
    if edit.every_winter > 0 {
        edit.south = tasks::south_of(&load_config());
    }
    // A supply line in a list someone shares with the person names them (F6; review-2 S6: every
    // task made here, whatever made it: the form, Add ▾, a letter, a paper, Health's errands).
    edit = owned_supplies(edit, &[], &format!("{}/{}", target.account, target.id));
    // A call or an outing made with an office whose card has hours is ticked « Seulement quand
    // c'est ouvert » by the rules' preset `place-hours-followed` (places §7), never here.
    if !edit.parent.is_empty() && edit.sort_order.is_none() {
        let all = tasks::all(&zone);
        edit.sort_order = Some(tasks::next_in_sequence(tasks::steps_of(&all, &edit.parent), &now));
    }
    let appointment = held_appointment(&mut edit);
    // A mail's tie, a card's and the people named stay off a list others see, whatever made the
    // task (a message's « Ajouter… », the form): the local file holds them (review 26 R26-3).
    let private = links::kept_off_shared(&mut edit, None, target.audience());
    let text = tasks::new_task(&edit, &uid, &zone, &now)?;
    // Its ties held on its card before it was made (« Lier à… »): its own lines, in the one
    // write; a client's in the local file once it is (`links::Loaded::task_tie_lines`).
    // A card's or a mail's tie stays off a list others see (review 25 R25-9): the local file holds it.
    let (tie_lines, mut apart) = loaded(shared).task_tie_lines(&uid, ties, target.audience());
    apart.extend(private.into_iter().filter(|p| !apart.contains(p)).collect::<Vec<_>>());
    // Lines of its own given with it, in the same write (a cooking's tie to its meal, `cook_for`).
    let tie_lines: Vec<String> = tie_lines.into_iter().chain(lines.iter().cloned()).collect();
    let text = if tie_lines.is_empty() { text } else { tasks::add_lines(&text, &tie_lines, &now)? };
    // A wait that would close a loop, either way, is refused before anything is written, as
    // `set_waits` and MCP refuse it (review 8 R8-2): the task read as it will be, among the others.
    if let Some(other) = loop_in_new(&loaded(shared).tasks, &uid, &text, &edit, &zone) {
        let title = loaded(shared).tasks.iter().find(|t| t.uid == other).map(|t| t.title.clone()).unwrap_or_default();
        return Err(say("task-waits-loop", &[("title", title)]));
    }
    let (text, freed, left) = frees_of_new(shared, &uid, &text, &edit);
    write(qt, shared, &target.dir.join(format!("{uid}.ics")), &text)?;
    tell_frees_left(qt, shared, &left);
    if !apart.is_empty() {
        if let Err(e) = tie_apart(shared, &links::task_uri(&uid), &apart) {
            tell(qt, shared, e);
        }
    }
    write_gaps(qt, shared, &uid, &edit);
    write_freed(qt, shared, freed);
    // Its appointment held on the form: tied now, beside any other task before it, to the time
    // chosen (review 7 S2, review 8 R8-12); gone meanwhile, said (review 7 S3).
    if let Some((event, rid)) = appointment {
        match loaded(shared).events.iter().find(|e| e.uid == event).map(|e| e.key.clone()) {
            Some(key) => {
                let refused = crate::appointments::attach_to_event(qt, shared, &uid, &key, &rid);
                if !refused.is_empty() {
                    tell(qt, shared, refused);
                }
            }
            None => tell(qt, shared, tr().text("agenda-gone", None)),
        }
    }
    // In view until the Tasks page is left, whatever the hours (`FRESH`).
    if let Ok(mut fresh) = FRESH.lock() {
        fresh.insert(uid.clone());
    }
    Ok(uid)
}

/// A step moved in its bigger task's sequence, before the step `before`
/// ("": after the others), as the files are now (`tasks::reorder`): one file
/// written when there is room, else those renumbered. Returns what went
/// wrong, else "".
pub(crate) fn move_step(qt: &QtThread, shared: &Arc<Shared>, uid: &str, before: &str) -> String {
    let moved = || -> Result<(), String> {
        let zone = sioul_core::zone::current();
        let all = tasks::all(&zone);
        let gone = || tr().text("task-gone", None);
        let parent = all.iter().find(|t| t.uid == uid).and_then(|t| t.parent()).ok_or_else(gone)?;
        let steps = tasks::steps_of(&all, parent);
        let writes = tasks::reorder(&steps, uid, Some(before).filter(|b| !b.is_empty())).map_err(|_| gone())?;
        let file_of = |u: &str| steps.iter().find(|t| t.uid == u).copied();
        if writes.iter().any(|(u, _)| file_of(u).is_none_or(|t| t.read_only)) {
            return Err(tr().text("task-read-only", None));
        }
        let now = sioul_core::zone::now();
        for (u, place) in &writes {
            let Some(step) = file_of(u) else { continue };
            let current = crate::files::read_to_string(&step.key).map_err(|e| e.to_string())?;
            let text = tasks::set_sequence(&current, *place, &now)?;
            if text != current {
                write(qt, shared, Path::new(&step.key), &text)?;
            }
        }
        Ok(())
    };
    moved().err().unwrap_or_default()
}

/// The waits the form gave a gap (`TaskEdit::wait_gaps`), written in the
/// tasks waited for, as `sioul tasks import` writes them (`tasks::set_gap`):
/// once the task that waits is written. What fails is said in the status line;
/// the task itself is kept.
fn write_gaps(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: &TaskEdit) {
    let now = sioul_core::zone::now();
    for (other, gap) in edit.gapped_waits() {
        if let Err(e) = change(qt, shared, &other, |text| tasks::set_gap(text, uid, gap, &now)) {
            tell(qt, shared, e);
        }
    }
}

/// A task made in a list ("account/id"); returns its UID.
pub(crate) fn create_task(qt: &QtThread, shared: &Arc<Shared>, edit: &TaskEdit, list: &str) -> Result<String, String> {
    create(qt, shared, edit, list)
}

/// `create_task` under a UID made from what the task is for, the same on
/// every device (`medicine_returns`).
pub(crate) fn create_task_as(qt: &QtThread, shared: &Arc<Shared>, edit: &TaskEdit, list: &str, uid: &str) -> Result<String, String> {
    create_as(qt, shared, edit, &target_list(list)?, uid, &[], &[])
}

/// What a task Sioul makes by itself (a health errand, a paper's renewal, a
/// letter's answer) says when no list can take it: no list is made for it
/// (decided 27 November 2026: lists are added by hand only); it is made once one is.
pub(crate) fn no_list() -> Result<String, String> {
    Err(tr().text("task-no-list-yet", None))
}

fn find(shared: &Shared, uid: &str) -> Result<Task, String> {
    loaded(shared).tasks.iter().find(|t| t.uid == uid).cloned().ok_or_else(|| tr().text("task-gone", None))
}

/// Changes one task's file with `change`, unless it can only be read (for the other modules).
pub(crate) fn change_task(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    change(qt, shared, uid, edit)
}

/// Changes one task's file with `change`, unless it can only be read.
fn change(qt: &QtThread, shared: &Arc<Shared>, uid: &str, change: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    let task = find(shared, uid)?;
    if task.read_only {
        return Err(tr().text("task-read-only", None));
    }
    let current = crate::files::read_to_string(&task.key).map_err(|e| e.to_string())?;
    let text = change(&current)?;
    if text != current {
        write(qt, shared, Path::new(&task.key), &text)?;
    }
    Ok(())
}

/// Every category tasks and events have, those of open tasks and events to come first, the most used first.
pub(crate) fn categories_in_use(shared: &Shared) -> Vec<String> {
    let loaded = loaded(shared);
    categories_counted(&loaded.tasks, &loaded.events, &sioul_core::own_time::current())
}

/// The categories of tasks and events (one set: the event card's part 8), the
/// most used by open tasks and events to come first, then by all; an event's
/// as shown (the person's own file over its line, `event_categories::shown`).
fn categories_counted(tasks: &[sioul_core::tasks::Task], events: &[sioul_core::agenda::EventRef], own: &sioul_core::own_time::OwnTime) -> Vec<String> {
    let mut counted: BTreeMap<String, (usize, usize, String)> = BTreeMap::new();
    let mut count = |category: &String, open: bool| {
        let entry = counted.entry(category.to_lowercase()).or_insert((0, 0, category.clone()));
        if open {
            entry.0 += 1;
        }
        entry.1 += 1;
    };
    for task in tasks {
        for category in &task.categories {
            count(category, task.status.is_open());
        }
    }
    let now = sioul_core::zone::now().timestamp().as_second();
    for event in events {
        for category in &sioul_core::event_categories::shown(&event.uid, &event.categories, own).0 {
            count(category, !event.cancelled && (event.end >= now || event.recurring));
        }
    }
    let mut all: Vec<(usize, usize, String)> = counted.into_values().collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.to_lowercase().cmp(&b.2.to_lowercase())));
    all.into_iter().map(|(_, _, c)| c).collect()
}

/// A task's file as it is now, with `change` made to its own fields (its
/// form as the file has them), nothing else of it written: never a copy read
/// before, which would take back a step ticked or a field changed since
/// (review of 85da7f0, later 2). A file that holds no task stays as it is.
fn changed_in_file(text: &str, change: impl FnOnce(&mut TaskEdit)) -> Result<String, String> {
    let zone = sioul_core::zone::current();
    let Some(now) = tasks::task_of_text(text, &zone) else { return Ok(text.to_string()) };
    let mut edit = TaskEdit::of(&now);
    change(&mut edit);
    tasks::apply(text, &edit, &zone, &sioul_core::zone::now())
}

/// A category renamed on every task and event that has it, or taken off them all (`to`
/// empty); a name already there merges with it. Written at once, then the
/// accounts send the changes.
pub(crate) fn rename_category(qt: &QtThread, shared: &Arc<Shared>, from: &str, to: &str) -> Result<(), String> {
    let fold = |s: &str| s.trim().to_lowercase();
    let (from, to) = (fold(from), to.trim().to_string());
    let mut accounts = BTreeSet::new();
    let mut problem = None;
    let renamed = |all: &[String]| {
        let mut categories: Vec<String> = Vec::new();
        for category in all {
            let next = if fold(category) == from { to.clone() } else { category.clone() };
            if !next.is_empty() && !categories.iter().any(|c| fold(c) == fold(&next)) {
                categories.push(next);
            }
        }
        categories
    };
    for task in loaded(shared).tasks.iter().filter(|t| !t.read_only && t.categories.iter().any(|c| fold(c) == from)) {
        let path = Path::new(&task.key);
        // The categories renamed over the file as it is now (`changed_in_file`).
        let written = crate::files::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|current| changed_in_file(&current, |edit| edit.categories = renamed(&edit.categories)).map(|text| (current, text)))
            .and_then(|(current, text)| if text == current { Ok(()) } else { vdir::write_item(path, &text) });
        match written {
            Ok(()) => {
                if let Some(account) = account_of(path) {
                    accounts.insert(account);
                }
            }
            Err(e) => {
                problem.get_or_insert(e);
            }
        }
    }
    // Events too, one set of categories (the event card, step 2): each through the one door,
    // its line or the person's own file, as it is now.
    let own = sioul_core::own_time::current();
    let own_path = sioul_core::own_time::default_path();
    for event in &loaded(shared).events {
        let shown = sioul_core::event_categories::shown(&event.uid, &event.categories, &own).0;
        if !shown.iter().any(|c| fold(c) == from) {
            continue;
        }
        let path = Path::new(&event.key);
        let written = crate::files::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| sioul_core::event_categories::set(path, pim::categories_home(path, &text), &own_path, &renamed(&shown)));
        match written {
            Ok(true) => {
                if let Some(account) = account_of(path) {
                    accounts.insert(account);
                }
            }
            Ok(false) => {}
            Err(e) => {
                problem.get_or_insert(e);
            }
        }
    }
    for account in accounts {
        pim::nudge(shared, &account);
    }
    show_work(qt, shared);
    problem.map_or(Ok(()), Err)
}

/// A note moved to the vault's trash, "Undo" offered; returns what went wrong, else "".
pub(crate) fn trash_note(qt: &QtThread, shared: &Arc<Shared>, path: &str) -> String {
    let Some(root) = load_config().notes_root_path() else { return tr().text("error-no-store", None) };
    match notes::trash(&root, path) {
        Ok(trashed) => {
            // Taken out by Sioul: taken out of your server's plain files too, at the next step (`plainsync`).
            if let Some(relative) = notes::normalize(path) {
                crate::plainsync::deleted(&root.join(relative));
            }
            mail::offer_untrash(qt, shared, trashed, path.to_string(), say("note-trashed", &[("title", path.rsplit('/').next().unwrap_or(path).to_string())]));
            show_work(qt, shared);
            String::new()
        }
        Err(e) => e,
    }
}

/// A note renamed, the notes, tasks and ties that name it following;
/// returns {"path"} or {"error"}.
pub(crate) fn rename_note(qt: &QtThread, shared: &Arc<Shared>, path: &str, name: &str) -> String {
    let loaded = loaded(shared);
    let Some(vault) = loaded.vault.as_deref() else { return answer(Err(tr().text("error-no-store", None))) };
    // The notes naming it are read again and changed with the notes' lock held (an agent writing one meanwhile).
    let (new_path, _) = match notes_moving(&vault.root, |before| notes::with_lock(|| notes::rename_telling(vault, path, name, before))) {
        Ok(done) => done,
        Err(e) => return answer(Err(e)),
    };
    // Renamed by Sioul: moved on your server's plain files too, whatever is typed into it before (`plainsync`).
    crate::plainsync::moved(&vault.root.join(path), &vault.root.join(&new_path));
    show_work(qt, shared);
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("notes", move || {
        let left = follow_notes(&qt, &shared);
        if !left.is_empty() {
            tell(&qt, &shared, left);
        }
    });
    serde_json::json!({ "path": new_path }).to_string()
}

/// The notes renamed or moved whose names elsewhere have still to follow, in the order it was
/// done, one batch for each act, and kept at `moved_path`: Sioul stopped before they followed,
/// the next start takes them up (`follow_left`).
static MOVED_NOTES: Mutex<MovedHeld> = Mutex::new(MovedHeld { moved: MovedNotes::new(), read: false });

/// What this run holds of them.
#[derive(Default)]
struct MovedHeld {
    moved: MovedNotes,
    /// What the file held is among them. Until then (not asked yet, or a file
    /// that gives an error) nothing is written over it, and it is read again at the next ask.
    read: bool,
}

type MovedNotes = std::collections::VecDeque<MovedBatch>;

/// Notes moved by one act.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct MovedBatch {
    /// The path before and the one now.
    notes: Vec<(String, String)>,
    /// All but the clients' ties followed already: these wait for their files to open.
    clients_wait: bool,
    /// Written before the notes move, and not known to have: nothing follows them, nor what was
    /// moved after them, until it is (`notes_moving`, `settle_begun`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    begun: bool,
}

/// Where `MOVED_NOTES` is kept, on this device.
fn moved_path() -> PathBuf {
    sioul_core::config::state_dir().join("notes-moved.json")
}

/// The batches kept at `path`, none without a file. One whose words are not batches is set aside,
/// never written over; None for one that can't be read, or set aside: nothing may be written there.
fn moved_kept(path: &Path) -> Option<MovedNotes> {
    let read = crate::files::read_to_string(path).and_then(|text| serde_json::from_str(&text).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)));
    let error = match read {
        Ok(moved) => return Some(moved),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(MovedNotes::new()),
        Err(e) => e,
    };
    eprintln!("sioul: the notes moved that have still to be followed do not read: {error}");
    if error.kind() != std::io::ErrorKind::InvalidData {
        return None;
    }
    let free = (1..100).map(|n| path.with_extension(if n == 1 { "unread".to_string() } else { format!("unread-{n}") })).find(|aside| !aside.present())?;
    crate::files::rename(path, free).inspect_err(|e| eprintln!("sioul: the notes moved are not set aside: {e}")).ok().map(|()| MovedNotes::new())
}

/// Whether notes said to move did, as the notes' folder shows them: `to` is there, or `from` is not.
fn have_moved(root: &Path, notes: &[(String, String)]) -> bool {
    notes.iter().any(|(from, to)| root.join(to).present() || !root.join(from).present())
}

/// The batches a stop left between their writing and the move itself: those that moved are followed
/// as the others, those that did not are let go. Left as they are while the notes' folder is not there.
fn settle_begun(moved: &mut MovedNotes, root: Option<&Path>) -> bool {
    let Some(root) = root.filter(|root| crate::files::is_dir(root)) else { return false };
    let before = moved.iter().filter(|b| b.begun).count();
    moved.retain(|b| !b.begun || have_moved(root, &b.notes));
    moved.iter_mut().for_each(|b| b.begun = false);
    before > 0
}

/// `moved` kept at `path`; no file once there is none.
fn keep_moved(path: &Path, moved: &MovedNotes) {
    let done = if moved.is_empty() {
        match crate::files::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        serde_json::to_string(moved).map_err(std::io::Error::other).and_then(|text| sioul_core::filelock::replace(path, text.as_bytes()))
    };
    if let Err(e) = done {
        eprintln!("sioul: the notes moved are not kept: {e}");
    }
}

/// `MOVED_NOTES` given to `f`, kept again when it says that it changed it.
fn with_moved(f: &mut dyn FnMut(&mut MovedNotes) -> bool) {
    let mut held = MOVED_NOTES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    with_held(&mut held, &moved_path(), || load_config().notes_root_path(), f);
}

/// `with_moved` on what is held of the file at `path`, read first if it was not: what it holds goes
/// before what was moved since. `root`: the notes' folder.
fn with_held(held: &mut MovedHeld, path: &Path, root: impl Fn() -> Option<PathBuf>, f: &mut dyn FnMut(&mut MovedNotes) -> bool) {
    let mut changed = false;
    if !held.read
        && let Some(mut kept) = moved_kept(path)
    {
        changed = kept.iter().any(|b| b.begun) && settle_begun(&mut kept, root().as_deref());
        changed |= !held.moved.is_empty();
        kept.append(&mut held.moved);
        *held = MovedHeld { moved: kept, read: true };
    }
    changed |= f(&mut held.moved);
    if changed && held.read {
        keep_moved(path, &held.moved);
    }
}

/// What a stop, or clients' files that did not open, left to follow (`MOVED_NOTES`), followed
/// once they are open, or there are none here.
pub(crate) fn follow_left(qt: &QtThread, shared: &Arc<Shared>) {
    let mut left = false;
    with_moved(&mut |moved| {
        left = !moved.is_empty();
        false
    });
    if left {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("notes", move || {
            let left = follow_notes(&qt, &shared);
            if !left.is_empty() {
                tell(&qt, &shared, left);
            }
        });
    }
}

/// Notes of the folder `root` moved by `act`, which tells each of them just before they do
/// (`notes::rename_telling`): kept then for what names them to follow (`follow_notes`), and let go
/// if they did not move. In the order moved: a folder renamed twice is followed from its first name
/// to its second, then its third.
fn notes_moving<T>(root: &Path, act: impl FnOnce(&mut dyn FnMut(&[(String, String)])) -> Result<T, String>) -> Result<T, String> {
    notes_moving_in(with_moved, root, act)
}

/// `notes_moving`, kept by `kept`.
fn notes_moving_in<T>(kept: impl Fn(&mut dyn FnMut(&mut MovedNotes) -> bool), root: &Path, act: impl FnOnce(&mut dyn FnMut(&[(String, String)])) -> Result<T, String>) -> Result<T, String> {
    let mut told = MovedBatch { begun: true, ..MovedBatch::default() };
    let done = act(&mut |notes| {
        told.notes = notes.to_vec();
        if !notes.is_empty() {
            kept(&mut |moved| {
                moved.push_back(told.clone());
                true
            });
        }
    });
    if !told.notes.is_empty() {
        // An error after they moved (a note naming them not written) leaves them to follow all the same.
        let did = done.is_ok() || have_moved(root, &told.notes);
        kept(&mut |moved| {
            let Some(at) = moved.iter().rposition(|b| *b == told) else { return false };
            if did {
                moved[at].begun = false;
            } else {
                moved.remove(at);
            }
            true
        });
    }
    done
}

/// What names the notes moved (`notes_moving`) follows them, one batch after another, one
/// thread at a time and never the window's: it reads every client's ties. What could not follow,
/// in words, "" for nothing.
fn follow_notes(qt: &QtThread, shared: &Arc<Shared>) -> String {
    static FOLLOWING: Mutex<()> = Mutex::new(());
    let _one = FOLLOWING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    follow_each(
        with_moved,
        || matches!(sioul_core::clients::door::opening(), sioul_core::clients::door::Opening::Wait),
        |moved| retarget_notes(qt, shared, &loaded(shared), moved),
        |moved| {
            let said = clients_follow(moved);
            links_changed(qt, shared);
            said
        },
    )
}

/// The batches `kept` holds followed in their order, each by `beside`, then by `clients` unless
/// their files wait (`wait`): it then stays, for `clients` alone. Each is let go once followed:
/// stopped before, it is followed again, which changes nothing twice. The last words of `clients`.
fn follow_each(
    kept: impl Fn(&mut dyn FnMut(&mut MovedNotes) -> bool),
    wait: impl Fn() -> bool,
    beside: impl Fn(&[(String, String)]),
    clients: impl Fn(&[(String, String)]) -> String,
) -> String {
    let mut problem = String::new();
    loop {
        let waits = wait();
        let mut next = None;
        kept(&mut |moved| {
            next = moved.iter().take_while(|b| !b.begun).find(|b| !(waits && b.clients_wait)).cloned();
            false
        });
        let Some(batch) = next else { return problem };
        if !batch.clients_wait {
            beside(&batch.notes);
        }
        if waits {
            kept(&mut |moved| moved.iter_mut().find(|b| **b == batch).map(|b| b.clients_wait = true).is_some());
            continue;
        }
        let said = clients(&batch.notes);
        if !said.is_empty() {
            problem = said;
        }
        kept(&mut |moved| moved.iter().position(|b| *b == batch).and_then(|at| moved.remove(at)).is_some());
    }
}

/// What names the notes by their addresses follows them to their new paths: the tasks' links
/// (changed, then sent), and those Sioul keeps itself. The clients' own: `clients_follow`.
fn retarget_notes(qt: &QtThread, shared: &Arc<Shared>, loaded: &Loaded, moved: &[(String, String)]) {
    let uris: Vec<(String, String)> = moved.iter().map(|(from, to)| (notes::uri_of(from), notes::uri_of(to))).collect();
    let now = |uri: &str| uris.iter().find(|(from, _)| from == uri).map(|(_, to)| to.clone());
    // The phone's list cards that show them follow them.
    for (from, to) in moved {
        crate::listcard::moved(from, to);
    }
    // Tasks hold their links: each one naming a note is changed, then sent.
    for task in loaded.tasks.iter().filter(|t| !t.read_only && t.links.iter().any(|l| now(&l.uri).is_some())) {
        // Its links followed over the file as it is now (`changed_in_file`).
        let _ = change(qt, shared, &task.uid, |text| {
            changed_in_file(text, |edit| {
                for link in edit.links.iter_mut() {
                    if let Some(to) = now(&link.uri) {
                        link.uri = to;
                    }
                }
            })
        });
    }
    // Ties Sioul keeps itself, read again under their lock.
    let _ = LocalLinks::change(&LocalLinks::default_path(), |ties| {
        let mut changed = false;
        for edge in ties.links.iter_mut() {
            for end in [&mut edge.from, &mut edge.to] {
                if let Some(to) = now(end) {
                    *end = to;
                    changed = true;
                }
            }
        }
        changed
    });
    links_changed(qt, shared);
}

/// The clients' own ties to notes moved follow them. What could not, in words, "" for nothing.
fn clients_follow(moved: &[(String, String)]) -> String {
    let uris: Vec<(String, String)> = moved.iter().map(|(from, to)| (notes::uri_of(from), notes::uri_of(to))).collect();
    match linked::follow_here(&uris) {
        Ok(_) => String::new(),
        Err(e) => {
            eprintln!("sioul: clients: the ties to a note moved keep its old name: {e}");
            tr().text("note-clients-not-followed", None)
        }
    }
}

/// One task in full, with its lists and what it is tied to, as JSON.
pub(crate) fn task(shared: &Shared, uid: &str) -> String {
    // The plan as last made (`PlanShown`), never made again here, on the
    // window's thread (§2.5.6 of the unified agenda's proposal); no plan yet:
    // made now, once. A task the plan does not know yet (made a moment ago):
    // "", the plan under way reads it and the window reads it then (the lag of
    // a new task's form, test report of 30 November 2026). A write since is
    // followed by the Tasks job, whose new plan reads it again.
    let last = plan_shown();
    let shown = last.as_ref().filter(|s| s.desk.task(uid).is_some());
    let desk = match (shown, &last) {
        (Some(shown), _) => Arc::clone(&shown.desk),
        (None, Some(_)) => return String::new(),
        // No plan yet: made here, off the window's thread alone; on it, "" as for a task the plan
        // does not know yet, and the card reads it with the first plan.
        (None, None) if sioul_core::sealed::on_window_thread() => return String::new(),
        (None, None) => Arc::new(Desk::new(loaded(shared), shared)),
    };
    let loaded = Arc::clone(&desk.loaded);
    let Some(known) = desk.task(uid) else { return String::new() };
    // The task's own fields from its file, one read, never an older copy (a
    // tick elsewhere, a save, a drag, a sync since the plan was made: review of
    // 1880bce, M1); the plan's numbers (its days, its budget) from the plan as made.
    let Some(fresh) = from_its_file(known) else { return String::new() };
    let task = &fresh;
    let related = loaded.world().related(&links::task_uri(uid));
    let mut detail = taskview::detail(&desk.context(), task, &desk.sessions, &related, desk.settings.default_estimate);
    detail.ratio_line = crate::capacity::ratio_line(task);
    // When to start, for a task spread over hours whose step would fall badly started now.
    detail.start_said = taskview::start_said(&desk.context(), task, &desk.read, &desk.settings, &sioul_core::zone::now());
    // Its area as its tags say, read as the plan reads it (your words and its projects', `TaskAreas::of_config`).
    detail.area_tags = desk.settings.areas.by_tags(task).id();
    #[derive(Serialize)]
    struct Shown<'a> {
        #[serde(flatten)]
        detail: taskview::DetailView,
        lists: Vec<ListChoice>,
        list: &'a str,
        /// What its list does not keep: those fields greyed (Google Tasks).
        limited: Vec<&'static str>,
        /// Its date asked within three weeks: the time budget until then.
        budget: String,
        /// What was felt after it, or tasks of its kind, before: faint in its form.
        proposed: sioul_core::capacity::Proposal,
        /// The title of the task it is a step of; "" for none.
        parent_title: String,
        /// The appointment it prepares, typed as part F says it (`pairs::AppointmentView`:
        /// uid, key, title, when, here, when to leave, Before, Bring, its line); null for none.
        appointment: serde_json::Value,
        /// Its list keeps ties to appointments (not Google Tasks, `pairs::links_kept`): "Its appointment…" offered.
        keeps_ties: bool,
        /// What the availability you share holds for it, under its Busy switch (`mirrors::busy_line`); "" for nothing to say.
        busy_line: String,
        /// Its supplies (`supplies::of_task`): those to choose from, what it plans, what it used.
        supplies: serde_json::Value,
        /// Its place as its pill shows it (`place_shown`): {name, address, card, mine}; null for none.
        place_shown: serde_json::Value,
        /// What the plan says once of its place and its conditions (`place_said`); "" for nothing.
        place_said: String,
        /// A task that gathers (shared supplies B4): its working list, `supplyneeds::sum` of
        /// what its set needs and what people have, with what is missing by thing; null otherwise.
        gathered: serde_json::Value,
        /// Its tie « Avant » a meal (`meal_line`, model §7.3.1): its words, and the meals
        /// it can be tied to; null for a task that cannot have one.
        meal: serde_json::Value,
        /// A call: what to say first and its references (`writtenkit::card_of`); null for any other task.
        call: Option<sioul_core::callcard::CallCard>,
        /// What a word unsaid takes: its bigger task's (`tasks::importance_above`).
        importance_above: tasks::Importance,
    }
    let importance_above = tasks::importance_above(&loaded.tasks, task);
    let config = load_config();
    let call = crate::writtenkit::card_of(&config, &loaded, task);
    let limited = tasks::lists()
        .into_iter()
        .find(|c| format!("{}/{}", c.account, c.id) == task.list_id)
        .map(|c| sioul_core::capabilities::task_fields_lost(sioul_core::capabilities::provider_of_collection(config.account(&c.account), &c), task.parent().is_some()))
        .unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let soon = today.checked_add(jiff::Span::new().days(21)).unwrap_or(today);
    let budget = match task.due_date() {
        // A date a tie wrote, its time passed, counts for nothing (`Task::tie_passed`).
        Some(date) if task.status.is_open() && date >= today && date <= soon && !task.tie_passed(sioul_core::zone::now().timestamp().as_second(), &sioul_core::zone::current()) && desk.plan.items.get(uid).is_some_and(|p| !p.optional) => desk.budget_line(date),
        _ => String::new(),
    };
    let proposed = sioul_core::capacity::FeltIndex::of(&loaded.tasks).proposal(task);
    let parent_title = task.parent().and_then(|p| loaded.tasks.iter().find(|t| t.uid == p)).map(|t| t.title.clone()).unwrap_or_default();
    // The appointment it prepares, when it is here (an account switched off's too, as the plan
    // finds it): its title and when, said as the agenda says them; no "when" for a start that
    // cannot be read.
    let zone = sioul_core::zone::current();
    let appointment = match sioul_core::pairs::appointment_of(task) {
        Some(uid) => match loaded.events.iter().find(|e| e.uid == uid).cloned().or_else(|| sioul_core::pairs::switched_off_events(&zone).into_iter().find(|e| e.uid == uid)) {
            Some(event) => {
                // Its next time, as the plan read it (its margins and your own time around it), else its first;
                // tied to one time of it, that time.
                let moment = sioul_core::zone::now();
                let now = moment.timestamp().as_second();
                let ours = |o: &&sioul_core::agenda::Occurrence| o.uid == uid && if task.occurrence.is_empty() { o.end > now } else { o.rid == task.occurrence };
                let time = desk.read.iter().filter(ours).min_by_key(|o| o.start).cloned().unwrap_or_else(|| sioul_core::agenda::Occurrence { key: event.key.clone(), uid: uid.clone(), summary: event.summary.clone(), start: event.start, end: event.start, cancelled: event.cancelled, rid: task.occurrence.clone(), ..Default::default() });
                let legs = sioul_core::anchors::legs_seen_in(&uid, &desk.read, time.recurring.then_some(sioul_core::moves::Instants { start: time.start, end: time.end }));
                let mut view = serde_json::to_value(sioul_core::pairs::appointment_view(&time, &event.links, &loaded.tasks, &legs, None, tr(), &zone)).unwrap_or_default();
                if event.start <= 0 {
                    view["when"] = serde_json::Value::String(String::new());
                }
                // Its guests' addresses: what « Les invités de l'événement » assigns in one press (shared supplies §4.7).
                view["guests"] = serde_json::json!(appointment_guests(&event.guests));
                // One time of a repeating event: "Before: …", "Was before: …", and the way on (`pairs::turn_line`).
                if let Some(line) = crate::files::read_to_string(&event.key).ok().and_then(|text| sioul_core::pairs::turn_line(task, &text, tr(), &moment)) {
                    view["turn"] = serde_json::to_value(line).unwrap_or_default();
                }
                view
            }
            None => serde_json::json!({ "uid": uid, "key": "", "title": "", "when": "", "here": false }),
        },
        None => serde_json::Value::Null,
    };
    let keeps_ties = sioul_core::pairs::links_kept(&config)(&task.list_id);
    let busy_line = crate::mirrors::busy_line(&config, &loaded.tasks, uid);
    let supplies = crate::supplies::of_task(shared, task);
    let place_shown = place_shown(task, &loaded);
    let place_said = desk.plan.items.get(uid).map(|planned| place_said(planned, tr())).unwrap_or_default();
    let gathered = gathered_of(task, &loaded);
    let meal = meal_line(&desk.settings, task, &loaded.tasks, today, &zone, sioul_core::zone::now().timestamp().as_second());
    crate::backend::json(&Shown { detail, lists: writable_lists(), list: &task.list_id, limited, budget, proposed, parent_title, appointment, keeps_ties, busy_line, supplies, place_shown, place_said, gathered, meal, call, importance_above })
}

/// A task's tie « Avant » a meal on its card (model §7.3.1, review 99
/// R99-12): `{key, on, said, choices: [{key, on, label}]}`: its words
/// (« Dîner, aujourd'hui », « Dîner, chaque jour »), today's meals still to
/// end and tomorrow's, and each day's usual meals for a routine; null for a
/// task done, tied to an appointment or in a list only read, and for one
/// with no tie when no meal is kept.
fn meal_line(settings: &sioul_core::plan::Settings, task: &Task, tasks: &[Task], today: Date, zone: &jiff::tz::TimeZone, now: i64) -> serde_json::Value {
    let needs = &settings.needs;
    // A step « après » or given a window, or one an appointment up its chain places, keeps its
    // line: no « Avant » a meal is offered over it (review 99b R99b-2).
    if task.read_only || !task.status.is_open() || !sioul_core::mealtie::may_tie(task, tasks) || (task.meal.is_empty() && !needs.meals_on) {
        return serde_json::Value::Null;
    }
    let name_of = |place: &str| {
        let own = place.strip_prefix("meal:").and_then(|n| n.parse::<usize>().ok()).and_then(|i| needs.meals.get(i)).map_or("", |b| b.name.as_str());
        crate::health::block_name("meal", place, own)
    };
    let mut choices = Vec::new();
    for day in [Some(today), today.tomorrow().ok()].into_iter().flatten() {
        for meal in settings.laid_on(day, zone, today, &settings.held).into_iter().filter(|k| k.kind == "meal" && (day > today || k.end > now)) {
            let Some(key) = sioul_core::mealtie::key_of_place(needs, &meal.key) else { continue };
            let name = if meal.name.trim().is_empty() { name_of(&meal.key) } else { meal.name.clone() };
            choices.push(serde_json::json!({ "key": key, "on": day.to_string(), "label": say("meal-tie-choice", &[("meal", name), ("day", tr().day_in(day, today))]) }));
        }
    }
    // Each day's meal, for what comes back (chores-routines §4.10.2).
    if task.comes_back() && needs.meals_on {
        for (i, id) in needs.meal_ids().iter().enumerate().filter(|(i, _)| needs.meals[*i].on) {
            choices.push(serde_json::json!({ "key": sioul_core::mealtie::key_of_id(id), "on": null, "label": say("meal-tie-each-day", &[("meal", name_of(&format!("meal:{i}")))]) }));
        }
    }
    let said = if task.meal.is_empty() {
        String::new()
    } else {
        let name = sioul_core::mealtie::place_of(needs, &task.meal).map_or_else(|| tr().text("meal-tie-gone", None), |place| name_of(&place));
        match task.meal_on {
            Some(day) => say("meal-tie-choice", &[("meal", name), ("day", tr().day_in(day, today))]),
            None => say("meal-tie-each-day", &[("meal", name)]),
        }
    };
    serde_json::json!({ "key": task.meal, "on": task.meal_on.map(|d| d.to_string()), "said": said, "choices": choices })
}

/// A task tied « Avant » a meal from its card's line (model §7.3.1, review 99
/// R99-12): `key` the meal by its own name ("" unties it), `on` its day (""
/// for each day's meal, a routine's), as `mealtie` writes it. On a thread of
/// its own, never the window's; what is refused is said on the status line.
pub(crate) fn set_task_meal(qt: &QtThread, shared: &Arc<Shared>, uid: &str, key: &str, on: &str) {
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let on: Option<Date> = on.trim().parse().ok();
    // A step its bigger task's appointment places is tied to no meal too (review 99b R99b-2):
    // its chain is known here, not in its file.
    let loaded = loaded(shared);
    let placed = loaded.tasks.iter().find(|t| t.uid == uid).is_some_and(|task| sioul_core::mealtie::placed_by_appointment(task, &loaded.tasks));
    let written = change(qt, shared, uid, |text| {
        if !key.is_empty() && placed {
            return Err(tr().text("meal-tie-has-appointment", None));
        }
        let tie = if key.is_empty() { sioul_core::mealtie::untied(text, &zone, &now) } else { sioul_core::mealtie::tied(text, key, on, &zone, &now) };
        tie.map_err(|r| r.said(tr()))
    });
    if let Err(e) = written {
        tell(qt, shared, e);
    }
}

/// « Préparer ce qu'il faut » from an event's card (shared supplies B5):
/// `what` "shopping" (« Les courses », a task that gathers, before it) or
/// "bring" (« La liste à emporter », its checklist from what is needed and
/// what people said they have), for the events and tasks `uris` (JSON list
/// of addresses), in the list for new tasks, you alone assigned; made off
/// the window's thread, said with Undo (the task taken out). Returns "" at once.
pub(crate) fn prepare_supplies(qt: &QtThread, shared: &Arc<Shared>, uris: &str, what: &str) -> String {
    let uris: Vec<String> = serde_json::from_str(uris).unwrap_or_default();
    prepare_supplies_as(qt, shared, &serde_json::json!({ "for": uris, "what": what }).to_string())
}

/// What the sheet « Préparer ce qu'il faut » offers for the things chosen
/// (`asked`: {for: \[addresses\]}; shared supplies B4, design §5), from what is
/// loaded, off the window's thread (the asked kind "prepare-sheet"): each
/// thing with its title and its time, the guests of its events (by address,
/// each once, their names when a card says them), the lists a task may go
/// into, and the one proposed: the first event's own calendar when it takes
/// tasks, else the usual list. Sioul makes no list on a server.
pub(crate) fn prepare_sheet(shared: &Shared, asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let uris: Vec<String> = asked["for"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let loaded = loaded(shared);
    crate::backend::json(&prepare_sheet_of(&loaded, &uris, &writable_lists(), &target_list("").map(|c| format!("{}/{}", c.account, c.id)).unwrap_or_default()))
}

/// `prepare_sheet`'s answer from what is loaded, the lists and the usual one given.
pub(crate) fn prepare_sheet_of(loaded: &sioul_core::links::Loaded, uris: &[String], lists: &[ListChoice], usual: &str) -> serde_json::Value {
    let world = loaded.world();
    let mut things = Vec::new();
    let mut guests: Vec<serde_json::Value> = Vec::new();
    let mut proposed = String::new();
    for uri in uris {
        let uri = world.canonical(uri);
        let id = links::id_of(&uri);
        match links::kind_of(&uri) {
            links::Kind::Event => {
                let Some(event) = loaded.events.iter().find(|e| e.uid == id) else { continue };
                things.push(serde_json::json!({ "uri": uri, "title": event.summary, "start": event.start }));
                for address in &event.guests {
                    let address = address.trim().trim_start_matches("mailto:").to_lowercase();
                    if address.is_empty() || guests.iter().any(|g| g["address"] == address) {
                        continue;
                    }
                    let name = loaded.contacts.iter().find(|c| c.emails.iter().any(|e| e.value.eq_ignore_ascii_case(&address))).map(|c| c.name.clone()).unwrap_or_default();
                    guests.push(serde_json::json!({ "address": address, "name": name }));
                }
                // The first event's own calendar, when it takes tasks.
                if proposed.is_empty()
                    && let Some(dir) = std::path::Path::new(&event.key).parent()
                    && let Some(list) = lists.iter().find(|l| l.tasks && sioul_core::vdir::collections(Kind::Calendars).iter().any(|c| c.dir == dir && format!("{}/{}", c.account, c.id) == l.id))
                {
                    proposed = list.id.clone();
                }
            }
            links::Kind::Task => {
                if let Some(task) = loaded.tasks.iter().find(|t| t.uid == id) {
                    things.push(serde_json::json!({ "uri": uri, "title": task.title, "start": 0 }));
                }
            }
            _ => {}
        }
    }
    if proposed.is_empty() {
        proposed = usual.to_string();
    }
    serde_json::json!({
        "things": things,
        "guests": guests,
        "lists": lists.iter().filter(|l| l.tasks).map(|l| serde_json::json!({ "id": l.id, "name": l.name })).collect::<Vec<_>>(),
        "list": proposed,
    })
}

/// « Préparer ce qu'il faut » made (shared supplies B4, design §5): `order`
/// {for: \[addresses\], what: "shopping" | "bring", guests: \[addresses\] (« Qui »:
/// you alone unless guests are ticked), list: "account/id" ("": the usual)}.
/// Off the window's thread; said with Undo.
pub(crate) fn prepare_supplies_as(qt: &QtThread, shared: &Arc<Shared>, order: &str) -> String {
    let order: serde_json::Value = serde_json::from_str(order).unwrap_or_default();
    let Some(what) = sioul_core::supplyneeds::Prepare::parse(order["what"].as_str().unwrap_or_default()) else { return tr().text("task-gone", None) };
    let texts = |key: &str| -> Vec<String> { order[key].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default() };
    let (uris, guests) = (texts("for"), texts("guests"));
    let list = order["list"].as_str().unwrap_or_default().to_string();
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("prepare-supplies", move || {
        let made = || -> Result<String, String> {
            let loaded = loaded(&shared);
            let own = sioul_core::own_time::current();
            let world = loaded.world();
            let things: Vec<sioul_core::supplyneeds::Source> = uris
                .iter()
                .filter_map(|uri| {
                    let uri = world.canonical(uri);
                    let id = links::id_of(&uri);
                    match links::kind_of(&uri) {
                        links::Kind::Event => loaded.events.iter().find(|e| e.uid == id).map(|e| {
                            let text = crate::files::read_to_string(&e.key).unwrap_or_default();
                            sioul_core::supplyneeds::Source { uri: uri.clone(), title: e.summary.clone(), when: e.start, needs: sioul_core::supplyneeds::event_needs(&id, &text, &own) }
                        }),
                        links::Kind::Task => loaded.tasks.iter().find(|t| t.uid == id).map(|t| sioul_core::supplyneeds::Source { uri: uri.clone(), title: t.title.clone(), when: 0, needs: t.supplies_needed.clone() }),
                        _ => None,
                    }
                })
                .collect();
            let first = things.iter().min_by_key(|t| (t.when == 0, t.when)).map(|t| t.uri.clone()).unwrap_or_default();
            let held = loaded.tasks.iter().find(|t| t.gathers && t.status.is_open() && sioul_core::supplyneeds::set_of(t, &loaded.tasks).contains(&first)).map(|t| t.supplies_held.clone()).unwrap_or_default();
            let title = tr().text(if what == sioul_core::supplyneeds::Prepare::Shopping { "supplies-shopping-title" } else { "supplies-bring-title" }, None);
            let mut edit = sioul_core::supplyneeds::prepared(what, &things, &held, &title, &tr().text("supplies-to-find", None), &say("supplies-group", &[("who", sioul_core::supplyneeds::WHO.to_string())])).ok_or_else(|| tr().text("task-gone", None))?;
            // As a new task's form presets it (its domain, as its list's hours say).
            let form = form_edit(&new_form(&shared, "", "", 0.0, &list));
            edit.area = form.area;
            // « Qui »: the guests ticked, each assigned (never invited: an event gets no assignee).
            edit.assigned_to = guests.iter().map(|a| sioul_core::tasks::Assignee { address: a.trim().trim_start_matches("mailto:").to_lowercase(), ..sioul_core::tasks::Assignee::default() }).filter(|a| !a.address.is_empty()).collect();
            create(&qt, &shared, &edit, &list)
        };
        match made() {
            Ok(uid) => {
                show_work(&qt, &shared);
                mail::offer_back(&qt, &shared, tr().text("supplies-prepared", None), move |qt, shared| {
                    delete(qt, shared, &uid);
                    String::new()
                });
            }
            Err(problem) => tell(&qt, &shared, problem),
        }
    });
    String::new()
}

/// A line of a task that gathers ticked by the person (« I got the rest »,
/// shared supplies B4), or unticked (taken back): their word on it written
/// (`supplyneeds::ticked`, `unticked`), off the window's thread. The line is
/// named by its row's `key` (`need_key`: its name and its unit, two lines of
/// one name told apart; review 26 R26-11). Returns "" at once; what went
/// wrong is said on the status line, and the card is shown again on every
/// path, so that its box says what the task holds.
pub(crate) fn tick_need(qt: &QtThread, shared: &Arc<Shared>, uid: &str, key: &str, on: bool) -> String {
    let name = key.to_string();
    let (qt, shared, uid) = (qt.clone(), Arc::clone(shared), uid.to_string());
    crate::spawn_named("tick-need", move || {
        let ticked = || -> Result<(), String> {
            let task = find(&shared, &uid).map_err(|_| tr().text("task-gone", None))?;
            let task = from_its_file(&task).ok_or_else(|| tr().text("task-gone", None))?;
            let me = tasks::Me::here().addresses.first().cloned().ok_or_else(|| tr().text("supplies-no-address", None))?;
            let loaded = loaded(&shared);
            let own = sioul_core::own_time::current();
            let event = |e_uid: &str| {
                let e = loaded.events.iter().find(|e| e.uid == e_uid)?;
                let text = crate::files::read_to_string(&e.key).ok()?;
                Some(sioul_core::supplyneeds::Source { uri: links::event_uri(e_uid), title: e.summary.clone(), when: e.start, needs: sioul_core::supplyneeds::event_needs(e_uid, &text, &own) })
            };
            let (sources, _) = sioul_core::supplyneeds::sources_of(&task, &loaded.tasks, event, |_| true);
            let lines = sioul_core::supplyneeds::sum(&sources, &task.supplies_held);
            let line = lines.iter().find(|l| need_key(l) == name || (!name.contains('\t') && l.name == name)).ok_or_else(|| tr().text("task-gone", None))?;
            let stamp = jiff::Timestamp::now().strftime("%Y%m%dT%H%M%SZ").to_string();
            let said = if on { sioul_core::supplyneeds::ticked(line, &me, "", &stamp) } else { sioul_core::supplyneeds::unticked(line, &me, &stamp) };
            let Some(said) = said else { return Ok(()) };
            change(&qt, &shared, &uid, |text| sioul_core::supplyneeds::with_held(text, &[said], &jiff::Timestamp::now()).ok_or_else(|| tr().text("task-gone", None)))?;
            Ok(())
        };
        if let Err(problem) = ticked() {
            tell(&qt, &shared, problem);
        }
        show_work(&qt, &shared);
    });
    String::new()
}

/// A task that gathers, as its card shows it (shared supplies B4): its
/// things (address, title, how many of their needs are missing, the earlier
/// first) and its working list (`supplyneeds::sum`: name, unit, needed,
/// held, missing), each line's words ready; null for a task that does not
/// gather. Called by the card's `task` on the window's thread, so it reads
/// no file: the events' needs are those read with them (`EventRef::needs`,
/// in memory), the person's own for an event that may not be written from
/// the own file's copy kept in memory (`own_time::current`, read again only
/// when it changed; review 26 R26-4).
pub(crate) fn gathered_of(task: &Task, loaded: &sioul_core::links::Loaded) -> serde_json::Value {
    use sioul_core::supplyneeds::{self as needs, Source};
    if !task.gathers {
        return serde_json::Value::Null;
    }
    // The person's own needs came with the events (`EventRef::own_needs`): no file read here (review 27 R27-8).
    let event = |uid: &str| -> Option<Source> {
        let e = loaded.events.iter().find(|e| e.uid == uid)?;
        let needs = if e.own_needs.is_empty() { e.needs.clone() } else { e.own_needs.clone() };
        Some(Source { uri: links::event_uri(uid), title: e.summary.clone(), when: e.start, needs })
    };
    let (sources, _) = needs::sources_of(task, &loaded.tasks, event, |_| true);
    let lines = needs::sum(&sources, &task.supplies_held);
    let qty = |q: sioul_core::supplies::Qty, unit: &str| format!("{}{}", q.shown(tr()), if unit.is_empty() { String::new() } else { format!("\u{a0}{unit}") });
    let missing = needs::missing_by_source(&sources, &task.supplies_held);
    let things: Vec<serde_json::Value> = sources
        .iter()
        .filter(|s| s.uri != links::task_uri(&task.uid))
        .map(|s| serde_json::json!({ "uri": s.uri, "title": s.title, "missing": missing.iter().find(|(u, _)| *u == s.uri).map_or(0, |(_, n)| *n) }))
        .collect();
    let rows: Vec<serde_json::Value> = lines
        .iter()
        .map(|l| {
            let held: Vec<String> = l.held.iter().filter(|h| h.quantity.is_some()).map(|h| format!("{} {}", if h.who.is_empty() { h.by.clone() } else { h.who.clone() }, qty(h.quantity.unwrap_or_default(), &l.unit))).collect();
            serde_json::json!({
                "name": l.name,
                "key": need_key(l),
                "needed": l.needed.map(|q| qty(q, &l.unit)).unwrap_or_default(),
                "missing": l.missing.filter(|m| !m.is_zero()).map(|m| say("supplies-missing", &[("quantity", qty(m, &l.unit))])).unwrap_or_default(),
                "done": l.missing.is_some_and(|m| m.is_zero()) || (l.missing.is_none() && !l.missing_unsaid),
                "held": held.join(" · "),
            })
        })
        .collect();
    let to_buy = rows.iter().filter(|r| r["done"] == false).count();
    serde_json::json!({ "things": things, "rows": rows, "to_buy": to_buy, "there": rows.len() - to_buy })
}

/// A line of the working list as its box names it to `tick_need`: its name
/// and its unit (two lines of one name, in grams and as a count, are two).
fn need_key(line: &sioul_core::supplyneeds::Line) -> String {
    format!("{}\t{}", line.name, line.unit)
}

/// A task's place as its pill shows it (places §3): one of the person's
/// places by its word in « Vos coordonnées » (« Domicile »), a card's
/// present name and address through its pointer, else the words; null when
/// it has none. Several of the person's places are all named, with the first
/// one's address; « with a computer » is named as they are, with no address. With the card's point (`GEO`, "lat;lon", "" for none), which
/// the card's way there opens (`Directions.qml`): a card's point is its
/// first address's (`map::own_point`), so it is given only when the place
/// shown is the card's first address, never for its second, nor when the
/// address of that label is no longer on the card (the way then goes by the
/// address shown). Read from what is loaded, never a file.
pub(crate) fn place_shown(task: &Task, loaded: &sioul_core::links::Loaded) -> serde_json::Value {
    if task.place.is_empty() && task.location.trim().is_empty() {
        return serde_json::Value::Null;
    }
    // « With a computer » beside words or a card's address: those say where; alone, it is the place.
    if task.place.at_mine() || (!task.place.says_where() && task.location.trim().is_empty()) {
        let own = |token: &String| loaded.my_places.iter().find(|(own, _, _)| own == token);
        let name = taskview::either(task.place.mine.iter().map(|token| crate::eventplace::label_said(own(token).map_or(token, |(_, label, _)| label), "place")), tr());
        let address = match task.place.mine.iter().find_map(own) {
            Some((_, _, address)) => address.clone(),
            None => task.location.trim().to_string(),
        };
        return serde_json::json!({ "name": name, "address": address, "card": "", "mine": true, "geo": "" });
    }
    let shown = sioul_core::location::shown(&task.location, &task.place, &loaded.contacts, None);
    let name = if shown.name.trim().is_empty() { shown.address.clone() } else { shown.name.clone() };
    let one_line = |address: &str| address.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    let geo = (shown.found && !shown.card.is_empty())
        .then(|| loaded.contacts.iter().find(|c| c.uid == shown.card))
        .flatten()
        .filter(|card| card.addresses.iter().find(|a| !a.value.trim().is_empty()).is_some_and(|first| one_line(&first.value) == shown.address))
        .map(|card| card.geo.clone())
        .unwrap_or_default();
    serde_json::json!({ "name": name, "address": shown.address, "card": shown.card, "mine": false, "geo": geo })
}

/// What the plan says once on a task's card of its place and its
/// conditions (places §5, conditions §2): laid in hours of another kind
/// because its place opens only then, or laid on its date asked with its
/// conditions set aside; "" for nothing.
pub(crate) fn place_said(planned: &sioul_core::plan::Planned, tr: &sioul_core::i18n::Translator) -> String {
    if let Some(on) = planned.sky_waived {
        return crate::backend::say("task-sky-waived", &[("date", tr.day_month(on))]);
    }
    if !planned.done_at.is_empty() {
        return crate::backend::say("task-done-at", &[("place", planned.done_at.clone())]);
    }
    match (planned.lent_hours, planned.start) {
        (true, Some(on)) => crate::backend::say("task-place-lent", &[("date", tr.day_month(on))]),
        _ => String::new(),
    }
}

/// A task read again from its own file, its list's marks kept from `known`
/// (its list, its colour, whether it can be written); None when the file is
/// gone or holds no task any more.
pub(crate) fn from_its_file(known: &Task) -> Option<Task> {
    let text = crate::files::read_to_string(&known.key).ok()?;
    if !text.to_ascii_uppercase().contains("BEGIN:VTODO") {
        return None;
    }
    let mut task = tasks::task_of_text(&text, &sioul_core::zone::current())?;
    task.key = known.key.clone();
    task.list = known.list.clone();
    task.list_id = known.list_id.clone();
    task.color = known.color.clone();
    task.read_only = known.read_only;
    Some(task)
}

/// A change of a composed task (`sioul_core::composed`) written and said,
/// with Undo: {"uid"}, {"error"}, or {"losses", "said"} to ask first.
fn composed_done(qt: &QtThread, shared: &Arc<Shared>, planned: Result<sioul_core::composed::Change, sioul_core::composed::Refusal>, uid: &str, line: impl FnOnce() -> String) -> String {
    use sioul_core::composed::Refusal;
    let change = match planned {
        Ok(change) => change,
        Err(Refusal::Losses(what)) => {
            let said = Refusal::Losses(what.clone()).said(tr());
            return serde_json::json!({ "losses": what.iter().map(|w| tr().text(&format!("loss-{w}"), None)).collect::<Vec<_>>(), "said": said }).to_string();
        }
        Err(refusal) => return answer(Err(refusal.said(tr()))),
    };
    if change.is_empty() {
        return answer(Ok(uid.to_string()));
    }
    match change.write() {
        Ok(files) => {
            crate::agents::say(qt, shared, sioul_core::agentwrites::Said { at: 0, line: line(), files });
            answer(Ok(uid.to_string()))
        }
        Err(e) => answer(Err(e)),
    }
}

/// Every list's keeper, for what a move would lose.
fn keeper(config: &sioul_core::config::Config) -> impl Fn(&Collection) -> sioul_core::capabilities::Provider + '_ {
    move |c: &Collection| sioul_core::capabilities::provider_of_collection(config.account(&c.account), c)
}

/// A task made a step of `bigger` ("": a task of its own again): {"uid"},
/// {"error"}, or {"losses", "said"} when its family would move into a list
/// that keeps less, asked first (`confirmed` goes on).
pub(crate) fn make_step_of(qt: &QtThread, shared: &Arc<Shared>, uid: &str, bigger: &str, confirmed: bool) -> String {
    let (zone, now, config) = (sioul_core::zone::current(), sioul_core::zone::now(), load_config());
    let all = tasks::all(&zone);
    let title = |u: &str| all.iter().find(|t| t.uid == u).map(|t| t.title.clone()).unwrap_or_default();
    let planned = if bigger.is_empty() { sioul_core::composed::promote(&all, uid, &now) } else { sioul_core::composed::demote(&all, uid, bigger, &tasks::lists(), &keeper(&config), confirmed, &now) };
    composed_done(qt, shared, planned, uid, || if bigger.is_empty() { say("composed-made-own", &[("title", title(uid))]) } else { say("composed-made-step", &[("title", title(uid)), ("whole", title(bigger))]) })
}

/// A step or a task an appointment over set aside by itself brought back
/// (`pairs::brought_back`): open again, never set aside again by it; a
/// step's task set aside with it comes back too. Said with Undo. {"uid"} or {"error"}.
pub(crate) fn bring_back(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> String {
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let all = tasks::all(&zone);
    let planned = match all.iter().find(|t| t.uid == uid) {
        None => Err(sioul_core::composed::Refusal::Gone),
        Some(task) if task.read_only => Err(sioul_core::composed::Refusal::ReadOnly),
        Some(_) => Ok(sioul_core::composed::Change { written: sioul_core::pairs::bringing_back(&all, uid, &now), ..sioul_core::composed::Change::default() }),
    };
    let title = all.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default();
    composed_done(qt, shared, planned, uid, || say("task-brought-back", &[("title", title)]))
}

/// A step said to come after its appointment, or before it (part E6): laid
/// then forward from the appointment's end, said under Coming back, never
/// dropped once the appointment is over. {"uid"} or {"error"}.
pub(crate) fn set_step_after(qt: &QtThread, shared: &Arc<Shared>, uid: &str, after: bool) -> String {
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let all = tasks::all(&zone);
    let planned = match all.iter().find(|t| t.uid == uid) {
        None => Err(sioul_core::composed::Refusal::Gone),
        Some(step) if step.read_only => Err(sioul_core::composed::Refusal::ReadOnly),
        Some(step) => crate::files::read_to_string(&step.key)
            .ok()
            .and_then(|text| sioul_core::anchors::step_side(&text, after, &now).ok().filter(|t| *t != text))
            .map(|text| sioul_core::composed::Change { written: vec![(std::path::PathBuf::from(&step.key), text)], ..sioul_core::composed::Change::default() })
            .ok_or(sioul_core::composed::Refusal::Gone)
            .or_else(|_| Ok(sioul_core::composed::Change::default())),
    };
    let title = all.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default();
    composed_done(qt, shared, planned, uid, || say(if after { "step-after-said" } else { "step-before-said" }, &[("title", title)]))
}

/// A step folded into its bigger task's list (an item), its blocks to come
/// taken out: {"uid"} (its bigger task's), {"error"}, or {"losses", "said"}.
pub(crate) fn fold_step(qt: &QtThread, shared: &Arc<Shared>, uid: &str, confirmed: bool) -> String {
    let (zone, now, config) = (sioul_core::zone::current(), sioul_core::zone::now(), load_config());
    let all = tasks::all(&zone);
    let step = all.iter().find(|t| t.uid == uid);
    let whole = step.and_then(|t| t.parent()).unwrap_or_default().to_string();
    let titles = (step.map(|t| t.title.clone()).unwrap_or_default(), all.iter().find(|t| t.uid == whole).map(|t| t.title.clone()).unwrap_or_default());
    let chosen = config.tasks.blocks.clone().unwrap_or_default();
    let blocks = sioul_core::blocks::to_come_of(uid, &chosen, now.timestamp().as_second(), &zone);
    let planned = sioul_core::composed::step_to_item(&all, uid, &blocks, confirmed, &now);
    composed_done(qt, shared, planned, &whole, || say("composed-folded", &[("title", titles.0), ("whole", titles.1)]))
}

/// Whether the task `uid`'s list keeps one level of steps (Google Tasks, `capabilities::one_level`).
fn one_level(all: &[Task], uid: &str) -> bool {
    all.iter().find(|t| t.uid == uid).is_some_and(|t| sioul_core::capabilities::one_level(&load_config(), &t.list_id))
}

/// An item of a checklist made a step of its task (`to` "step") or a task of
/// its own ("task"): of a task (`kind` "task", `key` its UID) or an event
/// ("event", its file). Returns what went wrong, else "".
pub(crate) fn convert_item(qt: &QtThread, shared: &Arc<Shared>, kind: &str, key: &str, line: usize, to: &str) -> String {
    use sioul_core::composed::{self, Holder};
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let all = tasks::all(&zone);
    let notes = if kind == "event" { crate::pim::ours(key).and_then(|p| sioul_core::agenda::edit_of(&p)).map(|e| e.notes) } else { all.iter().find(|t| t.uid == key).map(|t| t.notes.clone()) };
    let words = notes.and_then(|n| sioul_core::checklist::items(&n).into_iter().find(|i| i.line == line)).map(|i| i.text).unwrap_or_default();
    let planned = match (kind, to) {
        ("task", "step") => composed::item_to_step(&all, key, line, one_level(&all, key), &now).map(|(change, _)| change),
        ("task", _) => match (all.iter().find(|t| t.uid == key), target_list("")) {
            (Some(task), Ok(list)) => composed::item_to_task(&Holder::Task(task), line, &list, &now).map(|(change, _)| change),
            (None, _) => Err(composed::Refusal::Gone),
            (_, Err(e)) => return e,
        },
        _ => {
            let Some(path) = crate::pim::ours(key) else { return tr().text("agenda-gone", None) };
            let text = crate::files::read_to_string(&path).unwrap_or_default();
            let writable = vdir::collections(Kind::Calendars).into_iter().find(|c| path.parent() == Some(c.dir.as_path())).is_some_and(|c| !c.read_only);
            if !writable {
                return tr().text("agenda-read-only", None);
            }
            if sioul_core::agenda::with_others(&text) {
                return tr().text("checklist-with-others", None);
            }
            let uid = sioul_core::appointments::uid_in(&path);
            match target_list("") {
                Ok(list) => composed::item_to_task(&Holder::Event { path: &path, text: &text, uid: &uid }, line, &list, &now).map(|(change, _)| change),
                Err(e) => return e,
            }
        }
    };
    let said = composed_done(qt, shared, planned, key, || say(if to == "step" { "composed-item-step" } else { "composed-item-task" }, &[("title", words)]));
    serde_json::from_str::<serde_json::Value>(&said).ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or_default()
}

/// The notes with the checklist's item on `line` ticked: "toggle" (to do or
/// not needed becomes done, done to do again), "done", "open", "skipped".
/// The list changed since it was shown: said, nothing written.
pub(crate) fn ticked_notes(notes: &str, line: usize, state: &str) -> Result<String, String> {
    let stale = || tr().text("checklist-stale", None);
    let item = sioul_core::checklist::items(notes).into_iter().find(|i| i.line == line).ok_or_else(stale)?;
    let mark = if state == "toggle" { sioul_core::checklist::toggled(item.mark) } else { sioul_core::checklist::Mark::parse(state).ok_or_else(stale)? };
    sioul_core::checklist::ticked(notes, line, mark).map_err(|_| stale())
}

/// The notes as a tick on `line` leaves them (`ticked_notes`), for the card
/// to show at once while the tick is written (`check_item`): {"notes",
/// "mark", "words"}, the item's new mark and its words; {"error"} when that
/// line is no item. Nothing is read or written: the window's thread may ask.
pub(crate) fn ticked_json(notes: &str, line: usize, state: &str) -> String {
    use sioul_core::checklist::{Mark, items, toggled};
    let found = items(notes).into_iter().find(|i| i.line == line);
    match (found, ticked_notes(notes, line, state)) {
        (Some(item), Ok(after)) => {
            let mark = if state == "toggle" { toggled(item.mark) } else { Mark::parse(state).unwrap_or(item.mark) };
            serde_json::json!({ "notes": after, "mark": mark.id(), "words": item.text }).to_string()
        }
        (_, Err(problem)) => serde_json::json!({ "error": problem }).to_string(),
        (None, Ok(_)) => serde_json::json!({ "error": tr().text("checklist-stale", None) }).to_string(),
    }
}

/// A task's checklist ticked where it shows (its card's notes, an
/// appointment's Bring): queued on the task's own line (`taskwrites`,
/// `Order::Check`) and written off the window's thread (`check_said`), so
/// that the card, which shows the tick at once, never waits for a disk, and
/// a form's save and a tick never write the file at once. `words`: the
/// item's words as shown ("" for whatever the line says). Returns what went
/// wrong now, else "": what fails later is said on the task's line, Try
/// again and Leave it beside it, and its card reads the file again.
pub(crate) fn check_item(qt: &QtThread, shared: &Arc<Shared>, uid: &str, line: usize, state: &str, words: &str) -> String {
    crate::taskwrites::check(qt, shared, uid, line, state, words, false);
    String::new()
}

/// What a tick wrote (`check_written`): the item's words, its mark before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ticked {
    pub words: String,
    pub was: sioul_core::checklist::Mark,
    pub now: sioul_core::checklist::Mark,
}

/// A box of a task's notes given `state` ("done", "open", "skipped" or
/// "toggle"), over its file as it is now: its DESCRIPTION alone written
/// (`tasks::apply`), never a copy read before. The item on `line` must still
/// say `words` (when given): a list changed since the card showed it is said,
/// nothing written. Only the task's cards show its notes, so the write says
/// that item's word (`changes::for_its_cards`), never its kind's: no list,
/// plan or agenda is made again for it, and the plan shown stays current
/// (`restamp`). It takes no window: none of those views can be asked from
/// here (the measure of 12 December 2026: a tick waited for a whole read of
/// every store and a whole plan, `write` → `show_work`). None when the item
/// says that mark already.
pub(crate) fn check_written(shared: &Shared, uid: &str, line: usize, state: &str, words: &str) -> Result<Option<Ticked>, String> {
    // Where it is and whether it can be written, from what is known: never a read of every store for one tick.
    let known = loaded_known(shared).and_then(|l| l.tasks.iter().find(|t| t.uid == uid).cloned());
    let task = match known {
        Some(task) => task,
        None => find(shared, uid)?,
    };
    if task.read_only {
        return Err(tr().text("task-read-only", None));
    }
    let path = Path::new(&task.key);
    let before = sioul_core::timeline::Stamp::now();
    let ticked = check_file(path, uid, line, state, |_, item| words.is_empty() || item.text == words)?;
    if ticked.is_some() {
        if let Ok(mut ticked) = shared.ticked.lock() {
            ticked.insert(uid.to_string(), sioul_core::timeline::written());
        }
        restamp(before);
        if let Some(account) = account_of(path) {
            pim::nudge(shared, &account);
        }
    }
    Ok(ticked)
}

/// `check_written`'s tick in the task's file itself, the window running or
/// not (a list card of the home screen too: `listcard`): only while `shown`,
/// given its notes as they are now and the item on `line`, says they are what
/// was shown; else said, nothing written. None when the item says that mark already.
pub(crate) fn check_file(path: &Path, uid: &str, line: usize, state: &str, shown: impl FnOnce(&str, &sioul_core::checklist::Item) -> bool) -> Result<Option<Ticked>, String> {
    use sioul_core::checklist::{self, Mark};
    let stale = || tr().text("checklist-stale", None);
    let zone = sioul_core::zone::current();
    let current = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    let now_task = tasks::task_of_text(&current, &zone).filter(|t| t.uid == uid).ok_or_else(|| tr().text("task-gone", None))?;
    let item = checklist::items(&now_task.notes).into_iter().find(|i| i.line == line).filter(|i| shown(&now_task.notes, i)).ok_or_else(stale)?;
    let to = if state == "toggle" { checklist::toggled(item.mark) } else { Mark::parse(state).ok_or_else(stale)? };
    if to == item.mark {
        return Ok(None);
    }
    let mut edit = TaskEdit::of(&now_task);
    edit.notes = checklist::ticked(&now_task.notes, line, to).map_err(|_| stale())?;
    let text = tasks::apply(&current, &edit, &zone, &sioul_core::zone::now())?;
    if text != current {
        sioul_core::changes::for_its_cards(sioul_core::changes::Kind::Calendars, uid, || vdir::write_item(path, &text))?;
    }
    Ok(Some(Ticked { words: item.text, was: item.mark, now: to }))
}

/// `check_written` on the task's line (`taskwrites`), said with Undo as a
/// note's tick is (`tick_note`): Undo gives the item its mark back through
/// the same line, while it still says the same words, and says no Undo of
/// its own (`back`).
pub(crate) fn check_said(qt: &QtThread, shared: &Arc<Shared>, uid: &str, line: usize, state: &str, words: &str, back: bool) -> Result<String, String> {
    use sioul_core::checklist::Mark;
    let Some(ticked) = check_written(shared, uid, line, state, words)? else { return Ok(String::new()) };
    if back {
        return Ok(String::new());
    }
    let word = match ticked.now {
        Mark::Done => "note-ticked-done",
        Mark::Skipped => "note-ticked-skipped",
        Mark::Open => "note-ticked-open",
    };
    let (uid, was, words) = (uid.to_string(), ticked.was, ticked.words.clone());
    // Quietly: offering Undo makes nothing again (`offer_back` would make the Porch and the mailbox again).
    mail::offer_back_quietly(qt, shared, say(word, &[("item", ticked.words)]), move |qt, shared| {
        crate::taskwrites::check(qt, shared, &uid, line, was.id(), &words, true);
        String::new()
    });
    Ok(String::new())
}

/// A write no plan reads (a box of a task's notes ticked, `check_written`):
/// the plan shown, which nothing changed since it was read (its stamp is
/// still `before`), stays current after it, so that the agenda and the cards
/// go on reading it rather than every task again (`agenda::tasks_known`).
/// What it holds of that task's notes is read from its file meanwhile
/// (`fresher_notes`).
fn restamp(before: sioul_core::timeline::Stamp) {
    let now = sioul_core::timeline::Stamp::now();
    #[cfg(not(test))]
    restamp_in(&mut PLAN_SHOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner), before, now);
    #[cfg(test)]
    PLAN_SHOWN.with(|plan| restamp_in(&mut plan.borrow_mut(), before, now));
}

/// `kept`, the plan shown, stamped `now` when its stamp is still `before`:
/// the same plan, its read and its today, current again; any other left as it is.
fn restamp_in(kept: &mut Option<Arc<PlanShown>>, before: sioul_core::timeline::Stamp, now: sioul_core::timeline::Stamp) {
    let Some(shown) = kept.as_ref().filter(|s| s.stamp == before) else { return };
    let again = PlanShown { stamp: now, made_on: shown.made_on, desk: Arc::clone(&shown.desk), today: shown.today.clone() };
    *kept = Some(Arc::new(again));
}

/// The tasks among `tasks` whose notes a tick wrote since they were read
/// (`Shared::ticked`): their notes read again from their files, so that an
/// appointment's Bring says what was ticked (`agenda::appointment_card`).
pub(crate) fn fresher_notes(shared: &Shared, tasks: &mut [Task]) {
    let ticked: BTreeSet<String> = shared.ticked.lock().map(|t| t.keys().cloned().collect()).unwrap_or_default();
    if ticked.is_empty() {
        return;
    }
    for task in tasks.iter_mut().filter(|t| ticked.contains(&t.uid)) {
        if let Some(fresh) = from_its_file(task) {
            task.notes = fresh.notes;
        }
    }
}

/// The ticks a plan's read holds (`Shared::ticked`), forgotten once that
/// plan is published: `written`, the count of writes before its read.
fn forget_ticked(shared: &Shared, written: u64) {
    if let Ok(mut ticked) = shared.ticked.lock() {
        ticked.retain(|_, at| *at > written);
    }
}

/// Notes that the task's list would cut (Google Tasks keeps 8,192 characters): said before anything is written.
fn notes_fit(task: &Task, notes: &str) -> Result<(), String> {
    let config = load_config();
    let provider = tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == task.list_id).map(|c| sioul_core::capabilities::provider_of_collection(config.account(&c.account), &c));
    if provider.is_some_and(|p| sioul_core::capabilities::notes_too_long(p, notes)) { Err(tr().text("notes-google-too-long", None)) } else { Ok(()) }
}

/// Saves the task form; an empty UID makes a new task in `list`. Returns {"uid"} or {"error"}.
pub(crate) fn save(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: &str, list: &str) -> String {
    // A new task: its UID given now, made on the task writes' line off the window's thread, as
    // `make_task` makes one (review 4 N3: its supplies' owners, `Stocks::here`, read a folder).
    if uid.is_empty() {
        let checked = serde_json::from_str::<TaskEdit>(edit).map_err(|e| e.to_string()).and_then(|read| form_refusal(&read));
        return answer(checked.map(|()| {
            let uid = vdir::new_name();
            crate::taskwrites::make(qt, shared, &uid, edit, list);
            uid
        }));
    }
    answer(save_said(qt, shared, uid, edit))
}

/// What keeps a new task from being made, said as the form says its errors:
/// no title, a date asked its start would make refused, no list to take it.
pub(crate) fn new_refusal(edit: &TaskEdit, list: &str) -> Result<(), String> {
    form_refusal(edit)?;
    chosen_list(list).map(drop)
}

/// What the window says at once of a new task, from the form alone (no
/// title, dates refused): the list, scanned from the folders, is checked on
/// the task's line, off the window's thread (`make_as`; review 10 R10-12),
/// a list gone said there with « Back to the form ».
pub(crate) fn form_refusal(edit: &TaskEdit) -> Result<(), String> {
    if edit.title.trim().is_empty() {
        return Err(tr().text("task-no-title", None));
    }
    if let Some(word) = tasks::dates_refusal(&edit.start, &edit.due) {
        return Err(tr().text(word, None));
    }
    Ok(())
}

/// A new task made under `uid`, given when it was asked (`taskwrites`: the
/// form goes on with it before it is written). Returns its UID, else what went wrong.
pub(crate) fn make_as(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: &str, list: &str) -> Result<String, String> {
    let ties = held_ties(edit);
    let edit = carded(shared, serde_json::from_str(edit).map_err(|e| e.to_string())?);
    new_refusal(&edit, list)?;
    let target = step_list(&loaded(shared).tasks, &edit.parent, chosen_list(list)?, &tasks::lists(), &load_config())?;
    create_as(qt, shared, &edit, &target, uid, &ties, &[])
}

/// Where a new task held as a step of `parent` (« Étape d'une autre tâche »
/// on a new card) is made, as `composed::demote` places a step (review 8
/// R8-1): in its bigger task's list when that list can be written, else in
/// `chosen`; refused where a list keeps one level of steps (Google Tasks)
/// and the bigger task is a step already. `chosen` for a task of no parent.
fn step_list(known: &[Task], parent: &str, chosen: Collection, lists: &[Collection], config: &sioul_core::config::Config) -> Result<Collection, String> {
    if parent.is_empty() {
        return Ok(chosen);
    }
    let Some(bigger) = known.iter().find(|t| t.uid == parent) else { return Ok(chosen) };
    let in_its_list = lists.iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == bigger.list_id).cloned();
    let apart = in_its_list.is_none();
    let target = in_its_list.unwrap_or(chosen);
    let google = sioul_core::capabilities::provider_of_collection(config.account(&target.account), &target) == sioul_core::capabilities::Provider::GoogleTasks;
    if google && bigger.parent().is_some() {
        return Err(sioul_core::composed::Refusal::OneLevel.said(tr()));
    }
    // Its bigger task in a list only read, the step in a Google Tasks list: Google drops a bigger
    // task of another list at its next sync, in silence. Refused, as one only read (review 9 R9-7);
    // elsewhere the step keeps its tie across lists, as `demote` keeps one.
    if google && apart {
        return Err(sioul_core::composed::Refusal::ReadOnly.said(tr()));
    }
    Ok(target)
}

/// « À faire avant » made from an event's field (creation design §4): a task
/// of `title` in the list for new tasks, then tied before the event `key` (at
/// its time `rid`, "" its next), beside any other task before it. Off the
/// window's thread (`eventwrites`): its UID, else what went wrong (an empty
/// title, the list, the pairing's refusal; the task then stays, untied, said).
/// `made` is told the new UID once its file is written and before it is
/// tied: what an Undo of the whole takes away is then offered in the order it
/// was written, the tie (its own Undo, which puts the task's file back as
/// made) after the task (review 9 R9-1).
pub(crate) fn make_before(qt: &QtThread, shared: &Arc<Shared>, title: &str, key: &str, rid: &str, made: impl FnOnce(&str)) -> Result<String, String> {
    // As a new task's form presets it (its domain, as its list's hours say): never bare (review 8 N3).
    let edit = TaskEdit { title: title.trim().to_string(), ..form_edit(&new_form(shared, "", "", 0.0, "")) };
    let uid = create(qt, shared, &edit, "")?;
    made(&uid);
    let refused = crate::appointments::attach_to_event(qt, shared, &uid, key, rid);
    if refused.is_empty() { Ok(uid) } else { Err(refused) }
}

/// The fields of a new task's form (`new_form`'s `edit`), blank when it says
/// none (its list gone: the make then says why).
fn form_edit(form: &str) -> TaskEdit {
    serde_json::from_str::<serde_json::Value>(form).ok().and_then(|v| v.get("edit").cloned()).and_then(|e| serde_json::from_value(e).ok()).unwrap_or_default()
}

/// The ties a new thing's form held before it was made (« Lier à… » on a
/// card or a form not saved yet, creation design §2): the addresses of its
/// JSON's `ties`, and its older single `tie` (Add…'s, `tie_made`).
pub(crate) fn held_ties(edit: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(edit) else { return Vec::new() };
    let mut ties: Vec<String> = value.get("ties").and_then(|t| t.as_array()).map(|list| list.iter().filter_map(|t| t.as_str().or_else(|| t.get("uri").and_then(|u| u.as_str()))).map(str::to_string).collect()).unwrap_or_default();
    if let Some(tie) = value.get("tie").and_then(|t| t.as_str()) {
        ties.insert(0, tie.to_string());
    }
    let mut seen = BTreeSet::new();
    ties.retain(|t| !t.trim().is_empty() && seen.insert(t.trim().to_string()));
    ties
}

/// The supply lines of a form with their owners (F6 of shared-supplies,
/// `supplies::owned`): a line the task had keeps its own; a line added in a
/// list someone else shares with the person names them (`X-SIOUL-BY`), so
/// that it takes from their stock, never the list owner's. Whose lists are
/// shared is read only when a line is added (`supplies::owned_in`). Off the window's thread.
fn owned_supplies(mut edit: TaskEdit, before: &[sioul_core::supplies::Use], list_id: &str) -> TaskEdit {
    edit.supplies = sioul_core::supplies::owned_in(&edit.supplies, before, list_id, sioul_core::supplies::Stocks::here);
    edit
}

/// The form's people a task is assigned to, each address tied to the card
/// that holds it (`tasks::assignees_with_cards`): the field gives addresses.
fn carded(shared: &Arc<Shared>, mut edit: TaskEdit) -> TaskEdit {
    if !edit.assigned_to.is_empty() {
        edit.assigned_to = tasks::assignees_with_cards(&edit.assigned_to, &loaded(shared).contacts);
    }
    edit
}

/// The form's fields saved over a task's file as it is now. Returns its UID, else what went wrong.
pub(crate) fn save_said(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: &str) -> Result<String, String> {
    // The form as it read the task (`read`), when it says it: only what it changed since is written.
    let read: Option<TaskEdit> = serde_json::from_str::<serde_json::Value>(edit).ok().and_then(|v| v.get("read").cloned()).and_then(|r| serde_json::from_value(r).ok());
    // Its notes written from its card (`notes_undo`, the card read and edited in place):
    // said with Undo once written, which gives them back (`notes_back`).
    let notes_undo = serde_json::from_str::<serde_json::Value>(edit).ok().and_then(|v| v.get("notes_undo").and_then(serde_json::Value::as_bool)).unwrap_or(false);
    // The notes the card's writing began from (`notes_base`): the file's changed since, its
    // ticks are kept on what was typed; changed otherwise, what was typed wins, said so with
    // Undo (the review of the light cards, 6).
    let notes_base: Option<String> = serde_json::from_str::<serde_json::Value>(edit).ok().and_then(|v| v.get("notes_base").and_then(serde_json::Value::as_str).map(str::to_string));
    let mut notes_over = false;
    // Notes the person emptied on purpose (`notes_cleared`, the card's field showed them, then
    // nothing): only then are words written over by nothing (16 December 2026: a field that
    // came up empty, its save wiped a task's notes).
    let notes_cleared = serde_json::from_str::<serde_json::Value>(edit).ok().and_then(|v| v.get("notes_cleared").and_then(serde_json::Value::as_bool)).unwrap_or(false);
    // The file as it was before its notes were written from the card, kept as an earlier version.
    let mut notes_file_before: Option<String> = None;
    // Its categories all taken away from its card (« No category », `categories_undo`): said
    // with Undo, which gives them back (`categories_back`; the review of the light cards, 11).
    let categories_undo = serde_json::from_str::<serde_json::Value>(edit).ok().and_then(|v| v.get("categories_undo").and_then(serde_json::Value::as_bool)).unwrap_or(false);
    let mut categories_taken: Option<(Vec<String>, String)> = None;
    // What a task not read yet holds under « Libère » (`frees`, said only by such a card's
    // form): written in the tasks it frees, as a new task's are; a made task's card never says
    // it (`set_waits` writes its ties). Its new waits, either way, checked for a loop before
    // anything is written, as `set_waits`, `create_as` and MCP check them (review 8 R8-2).
    let frees_asked: Option<Vec<String>> = serde_json::from_str::<serde_json::Value>(edit).ok().and_then(|v| v.get("frees").cloned()).and_then(|f| serde_json::from_value(f).ok());
    let frees_config = frees_asked.as_ref().map(|_| load_config());
    let known = loaded(shared).tasks.clone();
    let mut freed_files: Vec<(PathBuf, String)> = Vec::new();
    let mut frees_left: Vec<String> = Vec::new();
    // A supply line added in a list someone shares with the person: theirs (F6, `owned_supplies`).
    let owned = |edit: TaskEdit| match find(shared, uid) {
        Ok(task) => owned_supplies(edit, &task.supplies, &task.list_id),
        Err(_) => edit,
    };
    // A list others see: a mail's or a card's tie and a person named, new on the card, go to the
    // local file, never into the task (review 26 R26-3).
    let audience = find(shared, uid).ok().and_then(|t| tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == t.list_id)).map_or(1, |c| c.audience());
    let mut kept_apart: Vec<String> = Vec::new();
    serde_json::from_str::<TaskEdit>(edit).map_err(|e| e.to_string()).map(|edit| owned(carded(shared, edit))).and_then(|edit| {
        // The notes as the file held them and as they were written, and its title, for that Undo.
        let mut notes_changed: Option<(String, String, String)> = None;
        // Notes its list would cut: said, nothing written (the field keeps what was typed).
        if let Ok(task) = find(shared, uid)
            && task.notes != edit.notes
        {
            notes_fit(&task, &edit.notes)?;
        }
        // The task's Busy as written (review B15): the file's, unless the form changed it since it read the task.
        let mut written_busy = edit.busy;
        // Its tick for an open office is the form's word; one set by itself comes from the rules'
        // preset `place-hours-followed` (places §7), never from this save.
        change(qt, shared, uid, |text| {
            let zone = sioul_core::zone::current();
            // Over the file as it is now: the fields the form changed since it read the task, the rest as the file has them (§5.2).
            let was = tasks::task_of_text(text, &zone);
            let mut edit = match (&read, &was) {
                (Some(read), Some(now)) => TaskEdit::of(now).changed_over(read, &edit),
                _ => edit.clone(),
            };
            // A delay that follows the season: the hemisphere of the weather's place, on the routine (R22-16).
            if edit.every_winter > 0 {
                edit.south = tasks::south_of(&load_config());
            }
            written_busy = edit.busy;
            if notes_undo && let Some(was) = &was {
                let (edit_notes, refusal) = guarded_notes(&was.notes, notes_base.as_deref(), &edit.notes, notes_cleared);
                if let Some(word) = refusal {
                    return Err(tr().text(word, None));
                }
                if edit_notes != edit.notes {
                    edit.notes = edit_notes;
                    notes_over = true;
                }
            }
            if notes_undo
                && let (Some(base), Some(was)) = (&notes_base, &was)
                && was.notes != *base
                && was.notes != edit.notes
            {
                match sioul_core::checklist::ticks_onto(base, &was.notes, &edit.notes) {
                    Some(kept) => edit.notes = kept,
                    None => notes_over = true,
                }
            }
            kept_apart = links::kept_off_shared(&mut edit, was.as_ref(), audience);
            // Its dates changed, a date asked its start would make refused: said, nothing written.
            if was.as_ref().is_none_or(|w| w.start != edit.start || w.due != edit.due)
                && let Some(word) = tasks::dates_refusal(&edit.start, &edit.due)
            {
                return Err(tr().text(word, None));
            }
            let applied = tasks::apply(text, &edit, &zone, &sioul_core::zone::now())?;
            let added = waits_added(&known, uid, was.as_ref(), &edit, frees_asked.as_deref());
            if let Some(other) = loop_in_new(&known, uid, &applied, &added, &zone) {
                return Err(say("task-waits-loop", &[("title", title_of(&known, &other))]));
            }
            let applied = match (&frees_asked, &frees_config) {
                (Some(asked), Some(config)) => {
                    let (own, others, left) = frees_reaching(&known, uid, &applied, asked, &sioul_core::pairs::links_kept(config))?;
                    freed_files = others;
                    frees_left = left;
                    own
                }
                _ => applied,
            };
            if categories_undo && let Some(was) = &was && !was.categories.is_empty() && edit.categories.is_empty() {
                categories_taken = Some((was.categories.clone(), edit.title.clone()));
            }
            // The notes as the file now reads them, which Undo expects to find there.
            if notes_undo && let Some(was) = &was && was.notes != edit.notes {
                let written = tasks::task_of_text(&applied, &zone).map_or_else(|| edit.notes.clone(), |t| t.notes);
                notes_changed = Some((was.notes.clone(), written, edit.title.clone()));
                notes_file_before = Some(text.to_string());
            }
            Ok(applied)
        })?;
        if !kept_apart.is_empty() {
            if let Err(e) = tie_apart(shared, &links::task_uri(uid), &kept_apart) {
                tell(qt, shared, e);
            }
        }
        // Past Undo too, the notes before can be put back: the file as it was, kept among this
        // device's earlier versions (never shared). Not kept, the save stands, said in the log.
        if let Some(before) = notes_file_before
            && let Ok(task) = find(shared, uid)
            && let Err(e) = keep_earlier_version(Path::new(&task.key), &before)
        {
            eprintln!("sioul: the notes before could not be kept as an earlier version ({e})");
        }
        if let Some((before, typed, title)) = notes_changed {
            let back_uid = uid.to_string();
            // Quietly: offering Undo makes nothing again (`offer_back` would make the Porch and the mailbox again).
            mail::offer_back_quietly(qt, shared, say(if notes_over { "notes-saved-over" } else { "notes-saved" }, &[("what", title)]), move |qt, shared| {
                let now = find(shared, &back_uid).ok().and_then(|known| from_its_file(&known));
                match now.ok_or_else(|| tr().text("undo-too-late", None)).and_then(|now| notes_back(&now, &before, &typed)) {
                    Ok(order) => {
                        crate::taskwrites::save(qt, shared, &back_uid, &order);
                        String::new()
                    }
                    Err(said) => said,
                }
            });
        }
        if let Some((before, title)) = categories_taken {
            let back_uid = uid.to_string();
            mail::offer_back_quietly(qt, shared, say("task-categories-taken", &[("what", title)]), move |qt, shared| {
                let now = find(shared, &back_uid).ok().and_then(|known| from_its_file(&known));
                match now.ok_or_else(|| tr().text("undo-too-late", None)).and_then(|now| categories_back(&now, &before)) {
                    Ok(order) => {
                        crate::taskwrites::save(qt, shared, &back_uid, &order);
                        String::new()
                    }
                    Err(said) => said,
                }
            });
        }
        write_freed(qt, shared, std::mem::take(&mut freed_files));
        tell_frees_left(qt, shared, &frees_left);
        write_gaps(qt, shared, uid, &edit);
        // Its blocks to come follow its title and, when it comes back, its turn (`blocks`).
        crate::blocks::follow(qt, shared, uid);
        // Its timer running, or a step's of it: its Busy noted with it, so that you are busy, or no longer, at once (`busy::timer`).
        busy_follows(shared, uid, written_busy);
        Ok(uid.to_string())
    })
}

/// The notes a card's save writes over `was`, the file's: what was typed
/// (`typed`), unless it would lose words the person never saw go. Emptied while
/// the file holds words, refused unless the person emptied them (`cleared`):
/// a field that came up empty never writes over notes. Begun from no notes
/// (`base` empty) while the file holds some: the field never showed them
/// (or they came meanwhile), so both are kept, the file's first; begun from
/// notes without the file's checklist, typed without one, the file's list is
/// kept under what was typed. Returns the
/// notes to write and the refusal's word, if any.
pub(crate) fn guarded_notes(was: &str, base: Option<&str>, typed: &str, cleared: bool) -> (String, Option<&'static str>) {
    let words = |text: &str| !text.trim().is_empty();
    if was == typed || !words(was) {
        return (typed.to_string(), None);
    }
    if !words(typed) {
        return (typed.to_string(), (!cleared).then_some("notes-kept-empty"));
    }
    if base.is_some_and(|base| !words(base)) && !typed.contains(was.trim()) {
        return (format!("{}\n\n{}", was.trim_end(), typed.trim()), None);
    }
    // Begun from notes without the list the file holds (it came meanwhile, or was never
    // shown): the list kept as the file has it, under what was typed.
    let listed = |text: &str| !sioul_core::checklist::items(text).is_empty();
    if listed(was) && !listed(typed) && base.is_some_and(|base| !listed(base)) {
        return (sioul_core::checklist::with_free_text(was, typed), None);
    }
    (typed.to_string(), None)
}

/// A calendar's item as it was, kept among this device's earlier versions
/// (`sioul_sync::history`, your calendars' items: `ACCOUNTS`), listed there by
/// its title and put back from the window as any item set aside by its sync:
/// a task's notes written from its card, their Undo gone (16 December 2026).
pub(crate) fn keep_earlier_version(path: &Path, before: &str) -> Result<(), String> {
    let relative = path.strip_prefix(sioul_core::config::data_dir()).map_err(|_| format!("{}: not in the data folder", path.display()))?;
    let file = format!("data/{}", relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
    let root = sioul_sync::history::root(&crate::share::memory_path());
    sioul_sync::history::keep_bytes(&root, sioul_sync::history::ACCOUNTS, &file, before.as_bytes(), Timestamp::now().as_millisecond()).map(drop)
}

/// The order that gives a task's categories back, the Undo of « No category »
/// (`save_said`, `categories_undo`): its categories `before`, over the file as it
/// is then; refused once it has some again (given since: another device, an
/// agent), so that Undo never writes over them.
pub(crate) fn categories_back(now: &Task, before: &[String]) -> Result<String, String> {
    if !now.categories.is_empty() {
        return Err(tr().text("undo-too-late", None));
    }
    let read = TaskEdit::of(now);
    let back = TaskEdit { categories: before.to_vec(), ..read.clone() };
    let mut order = serde_json::to_value(&back).map_err(|e| e.to_string())?;
    order["read"] = serde_json::to_value(&read).map_err(|e| e.to_string())?;
    Ok(order.to_string())
}

/// The order that gives a task's notes back: the Undo of notes written from
/// its card (`save_said`, `notes_undo`). The task as its file says now, its
/// notes `before`, saved over the file as it is then (`TaskEdit::changed_over`:
/// its notes alone); refused when its notes no longer say `typed` (changed
/// since: another device, a tick, an agent), so that Undo never writes over
/// them. A form's save JSON, its `read` given, with no `notes_undo`: the Undo
/// offers no Undo of its own.
pub(crate) fn notes_back(now: &Task, before: &str, typed: &str) -> Result<String, String> {
    if now.notes != typed {
        return Err(tr().text("undo-too-late", None));
    }
    let read = TaskEdit::of(now);
    let back = TaskEdit { notes: before.to_string(), ..read.clone() };
    let mut order = serde_json::to_value(&back).map_err(|e| e.to_string())?;
    order["read"] = serde_json::to_value(&read).map_err(|e| e.to_string())?;
    Ok(order.to_string())
}

/// The running timer, when one runs on `uid` or a step of it, takes the Busy
/// it now reads (`Running::busy`): its task's, or its nearest bigger task's,
/// `uid`'s as written (`busy`, review B15), under the timer's lock.
fn busy_follows(shared: &Shared, uid: &str, busy: bool) {
    let Some(running) = timelog::running() else { return };
    let loaded = loaded(shared);
    if let Some(now) = timer_busy(&loaded.tasks, &running.task, uid, busy).filter(|now| *now != running.busy) {
        let task = running.task.clone();
        let _ = timelog::change_running(|r| {
            if r.task == task {
                r.busy = now;
            }
        });
    }
}

/// What a timer on `running` reads once `uid` is written with `busy`
/// (`availability::busy_for_timer` over the tasks with that one changed);
/// none when `uid` is neither it nor a bigger task of it.
fn timer_busy(tasks: &[Task], running: &str, uid: &str, busy: bool) -> Option<bool> {
    let mut changed: Vec<Task> = tasks.to_vec();
    let Some(task) = changed.iter_mut().find(|t| t.uid == uid) else { return (running == uid).then_some(busy) };
    task.busy = busy;
    let concerned = running == uid || {
        let mut at = changed.iter().find(|t| t.uid == running).and_then(|t| t.parent().map(str::to_string));
        let mut seen = BTreeSet::new();
        let mut found = false;
        while let Some(up) = at.filter(|u| seen.insert(u.clone())) {
            if up == uid {
                found = true;
                break;
            }
            at = changed.iter().find(|t| t.uid == up).and_then(|t| t.parent().map(str::to_string));
        }
        found
    };
    concerned.then(|| sioul_core::availability::busy_for_timer(&changed, running))
}

fn answer(result: Result<String, String>) -> String {
    match result {
        Ok(uid) => serde_json::json!({ "uid": uid }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// What a typed line says, before it becomes a task: its chips, as JSON.
/// « @ » names a place from the book of places loaded already (the person's
/// own, the cards with an address: `capture::PlaceBook::of`), never a file.
pub(crate) fn captured(shared: &Shared, line: &str) -> String {
    let loaded = loaded(shared);
    let projects: Vec<String> = loaded.projects.iter().map(|c| c.id.clone()).collect();
    let book = capture::PlaceBook::of(&loaded.my_places, &loaded.contacts);
    let words = sioul_core::words::current();
    crate::backend::json(&capture::capture_places(&words.capture, line, sioul_core::zone::now().date(), &projects, &load_config().task_kinds(tr()), &book))
}

/// The places a word after « @ » names, for the place's editor (the task's
/// « Où et quand », an event's place): from what is loaded, never a file.
/// For an event (`event`), the person's places by label are written by
/// their id, which its pointer holds (review 20, R20-5).
pub(crate) fn places_named(shared: &Shared, word: &str, event: bool) -> String {
    let loaded = loaded(shared);
    crate::backend::json(&places_named_in(&loaded, word, event))
}

fn places_named_in(loaded: &Loaded, word: &str, event: bool) -> Vec<capture::PlaceChoice> {
    let book = capture::PlaceBook::of(&loaded.my_places, &loaded.contacts);
    // No word yet: the person's own places, and a task's « with a computer ».
    if !event && word.trim().trim_start_matches('@').is_empty() {
        let computer = (sioul_core::location::COMPUTER.to_string(), sioul_core::location::COMPUTER.to_string(), String::new());
        return loaded
            .my_places
            .iter()
            .chain([&computer])
            .map(|(token, label, address)| capture::PlaceChoice { typed: String::new(), name: crate::eventplace::label_said(label, "place"), address: address.clone(), place: sioul_core::location::Place { mine: vec![token.clone()], ..Default::default() } })
            .collect();
    }
    let words = sioul_core::words::current();
    let found = capture::places_named(&words.capture, word.trim().trim_start_matches('@'), &book);
    if event { found.into_iter().map(|c| capture::for_event(c, &loaded.my_place_ids)).collect() } else { found }
}

/// A step of `parent` from a typed line: in its bigger task's list, with its
/// projects. A task of its own is made in its form, its list and its domain
/// at the top (the line that made one went on 30 November 2026).
pub(crate) fn add_step(qt: &QtThread, shared: &Arc<Shared>, line: &str, parent: &str) -> String {
    let projects: Vec<String> = loaded(shared).projects.iter().map(|c| c.id.clone()).collect();
    let config = load_config();
    let mut edit = capture::capture(line, sioul_core::zone::now().date(), &projects, &config.task_kinds(tr())).edit;
    let bigger = match find(shared, parent) {
        Ok(bigger) => bigger,
        Err(e) => return answer(Err(e)),
    };
    edit.parent = parent.to_string();
    // A step says the domain of its bigger task unless it says one (review 23 R23-6).
    if edit.area.is_empty() {
        edit.area = bigger.area.clone();
    }
    for project in bigger.projects {
        if !edit.projects.contains(&project) {
            edit.projects.push(project);
        }
    }
    answer(create(qt, shared, &edit, &bigger.list_id))
}

/// « Cuisiner… » from a meal's menu (docs/tasks.md, « A cooking and its
/// meal »; `mealtie`, R9): the line typed made a task in the usual list, as
/// a step's line is read (`capture`), then tied « Avant » the meal `key` of
/// `day` (`mealtie::tied`), said on the status line. On a thread of its own,
/// never the window's (`Sioul::cook_for`). What went wrong is said instead.
pub(crate) fn cook_for(qt: &QtThread, shared: &Arc<Shared>, day: &str, key: &str, name: &str, line: &str) {
    let made = || -> Result<String, String> {
        let day: Date = day.trim().parse().map_err(|_| tr().text("meal-tie-no-meal", None))?;
        // The meal by its own name, never its place (R99-1): `key` is the place the menu was opened on.
        let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
        let tie = sioul_core::mealtie::key_of_place(&needs, key).ok_or_else(|| tr().text("meal-tie-no-meal", None))?;
        let projects: Vec<String> = loaded(shared).projects.iter().map(|c| c.id.clone()).collect();
        let config = load_config();
        let edit = capture::capture(line, sioul_core::zone::now().date(), &projects, &config.task_kinds(tr())).edit;
        let target = target_list("")?;
        // Its tie in the task's one write (review 99 R99-13): never an untied task first.
        create_as(qt, shared, &edit, &target, &vdir::new_name(), &[], &sioul_core::mealtie::tie_lines(&tie, Some(day)))?;
        Ok(say("meal-cook-made", &[("name", crate::health::block_name("meal", key, name)), ("title", edit.title)]))
    };
    match made() {
        Ok(line) | Err(line) => tell(qt, shared, line),
    }
}

/// A Done pressed while the window was away (« Arrêter et terminer » on a
/// phone's card, `taskwrites::keep_for_next_start`), sent now (review-2 S2):
/// as a tick (`set_status_said`) when the task is as it was at the press;
/// dropped, and said, when it changed after (ticked on another device,
/// opened again, edited there) or its turn moved on, so that a turn is
/// never ended twice; nothing when the task is gone.
pub(crate) fn set_status_pressed(qt: &QtThread, shared: &Arc<Shared>, uid: &str, status: &str, pressed: i64, turn: &str) -> Result<String, String> {
    let Some(task) = find(shared, uid).ok().and_then(|known| from_its_file(&known)) else { return Ok(String::new()) };
    if !crate::taskwrites::press_holds(&task, pressed, turn) {
        let line = say("task-pressed-dropped", &[("title", task.title.clone())]);
        tell(qt, shared, line.clone());
        return Ok(line);
    }
    set_status_said(qt, shared, uid, status)
}

/// Done, started, open again or dropped; returns what it changed, in a
/// sentence, else what went wrong. The window asks it on the task's own line,
/// off its thread (`taskwrites`): it builds the plan twice.
pub(crate) fn set_status_said(qt: &QtThread, shared: &Arc<Shared>, uid: &str, status: &str) -> Result<String, String> {
    let status = match status {
        "completed" => Status::Completed,
        "in-process" => Status::InProcess,
        "cancelled" => Status::Cancelled,
        _ => Status::NeedsAction,
    };
    // The files as they are now, never the cache: a step ticked a moment before is read done,
    // so that the bigger task closes with its last step (review F3). Off the window's thread.
    let fresh = read_loaded(shared);
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = Some(Arc::clone(&fresh));
    }
    let before = Desk::new(fresh, shared);
    // A row set aside by its appointment ticked open: brought back, its task set aside with it
    // too, as Bring back does (review of 468a123, §3.8), never the step alone under a task set aside.
    if status == Status::NeedsAction && before.loaded.tasks.iter().any(|t| t.uid == uid && sioul_core::pairs::is_set_aside(t)) {
        let answer: serde_json::Value = serde_json::from_str(&bring_back(qt, shared, uid)).unwrap_or_default();
        return match answer["error"].as_str().unwrap_or_default() {
            "" => Ok(String::new()),
            problem => Err(problem.to_string()),
        };
    }
    // The step as it was, for Undo when its bigger task closes with it.
    let step_was = before.loaded.tasks.iter().find(|t| t.uid == uid).map(|t| (PathBuf::from(&t.key), crate::files::read_to_string(&t.key).ok()));
    let result = change(qt, shared, uid, |text| tasks::set_status(text, status, &sioul_core::zone::current(), &sioul_core::zone::now()));
    result?;
    // Done while its timer runs, or a step's: the time stops there, kept in the turn that ends; the
    // turn kept in the record, its steps open again.
    if status == Status::Completed {
        after_done(qt, shared, &before.loaded.tasks, &[uid.to_string()]);
    }
    // A step done: the rules' pass at once rather than at the next minute (its bigger task closed with it,
    // `bigger-task-closes`, phase 12), said with Undo as every rule's act (`arrivals::items_tick`).
    if status == Status::Completed && before.loaded.tasks.iter().any(|t| t.uid == uid && t.parent().is_some()) {
        crate::arrivals::items_tick(qt, shared);
    }
    // Its bigger task, without an estimate of its own, done with its last step (docs/tasks.md, "Composed tasks"): said, with Undo.
    // Only a step done for good: a repeating one's turn comes back open, and closes nothing. From phase 12 the rules'
    // engine does it (preset `bigger-task-closes`, its pass a moment later), and this window only where it does not
    // (`composed::module_closes`: before this device ran phase 12, and health's errands).
    let for_good = step_was.as_ref().and_then(|(path, _)| crate::files::read_to_string(path).ok()).is_some_and(|text| sioul_core::composed::done_for_good(&text));
    if status == Status::Completed
        && for_good
        && sioul_core::composed::module_closes(&load_config(), &before.loaded.tasks, uid, sioul_core::zone::now().timestamp().as_second())
        && let Ok(closing) = sioul_core::composed::close_with(&before.loaded.tasks, uid, &sioul_core::zone::now())
        && !closing.is_empty()
        && let Ok(mut files) = closing.write()
    {
        let wholes = sioul_core::composed::closing_with(&before.loaded.tasks, uid);
        let whole = wholes.first().map(|t| t.title.clone()).unwrap_or_default();
        if let Some((path, was)) = step_was {
            files.insert(0, sioul_core::agentwrites::FileChange::of(&path, was));
        }
        after_done(qt, shared, &before.loaded.tasks, &wholes.iter().map(|t| t.uid.clone()).collect::<Vec<_>>());
        // Done, their blocks not begun go, as any task's (`blocks`).
        for done in std::iter::once(uid).chain(wholes.iter().map(|t| t.uid.as_str())) {
            crate::blocks::closed(qt, shared, done, Timestamp::now().as_second(), true);
        }
        let line = say("composed-done-too", &[("whole", whole)]);
        crate::agents::say(qt, shared, sioul_core::agentwrites::Said { at: 0, line: line.clone(), files });
        let done = uid.to_string();
        let _ = qt.queue(move |mut sioul| sioul.as_mut().task_done(QString::from(&done)));
        return Ok(line);
    }
    // Given up, a bigger task with its open steps (the review of the light cards, 5): each given
    // up too, under the one Undo; the time blocks of each read first, for that Undo (4).
    let giving_up: Vec<String> = if status == Status::Cancelled { sioul_core::today::with_open_steps(&before.loaded.tasks, uid) } else { vec![uid.to_string()] };
    let blocks_before: Vec<(PathBuf, String)> = if status == Status::Cancelled { giving_up.iter().flat_map(|u| crate::blocks::kept_for_undo(u)).collect() } else { Vec::new() };
    if status == Status::Cancelled {
        for step in giving_up.iter().skip(1) {
            let _ = change(qt, shared, step, |text| tasks::set_status(text, Status::Cancelled, &sioul_core::zone::current(), &sioul_core::zone::now()));
        }
    }
    // Done or dropped (a repeating one's turn done): its blocks not begun go, one under way ends now (`blocks`).
    if matches!(status, Status::Completed | Status::Cancelled) {
        for done in &giving_up {
            crate::blocks::closed(qt, shared, done, Timestamp::now().as_second(), status == Status::Completed);
        }
    }
    // Given up (« Abandonner », TODO 15j): said, with Undo, which opens each again as it was
    // while it is still given up, and puts its time blocks back; a task that comes back says
    // it will not (its whole series ends); a bigger task says how many steps went with it.
    if status == Status::Cancelled
        && let Some(was) = before.loaded.tasks.iter().find(|t| t.uid == uid)
    {
        let steps = giving_up.len() - 1;
        let line = if steps > 0 {
            let mut args = tr().counted(steps);
            args.set("title", was.title.clone());
            tr().text("task-given-up-steps", Some(&args))
        } else {
            say(if was.repeat.is_empty() { "task-given-up" } else { "task-given-up-repeat" }, &[("title", was.title.clone())])
        };
        let back: Vec<(String, &'static str)> = giving_up
            .iter()
            .filter_map(|u| before.loaded.tasks.iter().find(|t| &t.uid == u).map(|t| (u.clone(), if t.status == Status::InProcess { "in-process" } else { "needs-action" })))
            .collect();
        mail::offer_back_quietly(qt, shared, line, move |qt, shared| {
            let mut opened = false;
            for (back_uid, back_to) in &back {
                if find(shared, back_uid).is_ok_and(|now| now.status == Status::Cancelled) {
                    crate::taskwrites::status(qt, shared, back_uid, back_to);
                    opened = true;
                }
            }
            if !opened {
                return tr().text("undo-too-late", None);
            }
            crate::blocks::restore_kept(qt, shared, &blocks_before);
            String::new()
        });
    }
    if status != Status::Completed {
        return Ok(String::new());
    }
    // What finishing it freed, said once (docs/tasks.md: close the loop fast).
    let after = Desk::new(read_loaded(shared), shared);
    let effect = taskview::done_effect(&after.context(), &before.plan, uid);
    let line = if effect.is_empty() { tr().text("task-done-said", None) } else { format!("{} {effect}", tr().text("task-done-said", None)) };
    // What it used of your supplies, applied now, with no question; "Change…" beside it (docs/supplies.md).
    let used = before.loaded.tasks.iter().find(|t| t.uid == uid).map(|was| crate::supplies::finished(was, after.loaded.tasks.iter().find(|t| t.uid == uid))).unwrap_or_default();
    let line = if used.is_empty() { line } else { format!("{line} {used}") };
    tell(qt, shared, line.clone());
    // « Fait » says its minutes (tasks-availability §4.5, T6): those timed or noted on it
    // that day, else about its estimate, the minutes a link that corrects them; nothing is written.
    let ticked = after.loaded.tasks.iter().find(|t| t.uid == uid).and_then(|t| sioul_core::turns::done_at(t, &after.loaded.tasks));
    let (minutes, measured) = done_minutes(&before.loaded.tasks, uid, ticked);
    let by_uid = sioul_core::turns::by_uid(&before.loaded.tasks);
    let turn = by_uid.get(uid).is_some_and(|t| sioul_core::turns::routine_of(&by_uid, t).is_some());
    let done = uid.to_string();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().done_minutes(QString::from(&done), i32::try_from(minutes).unwrap_or(0), measured, turn));
    // "How was it?" offered on the status line, after the line that says it is done.
    let done = uid.to_string();
    let _ = qt.queue(move |mut sioul| sioul.as_mut().task_done(QString::from(&done)));
    Ok(line)
}

/// The minutes « Fait » says of `task`, done at `ticked` as its file says it (tasks-availability
/// §4.5): those timed or noted on it and on its steps that day, a routine's turn whole
/// (`turns::said_done`; true, or false when a part is estimated), else its estimate for today
/// (false: « environ »), 0 with none.
fn done_minutes(tasks: &[Task], uid: &str, ticked: Option<i64>) -> (u32, bool) {
    let Some(task) = tasks.iter().find(|t| t.uid == uid) else { return (0, false) };
    let now = sioul_core::zone::now();
    // As it was before its tick: a step is read as just done (`turns::just_done`).
    let done = if task.comes_back() { task.clone() } else { Task { status: Status::Completed, ..task.clone() } };
    sioul_core::turns::said_done(&sioul_core::turns::folder(), &timelog::sessions(), &done, tasks, ticked.unwrap_or_else(|| now.timestamp().as_second()), now.time_zone()).unwrap_or_else(|| (task.estimate_for(now.date()), false))
}

/// « Temps passé » kept (tasks-availability §4.5, T6): `minutes` and what was done (`did`) for
/// the task `uid`, as of its tick, whenever that was (`turns::done_at`), on a thread of its own:
/// its stretches and its steps' add up to them, else one stretch noted by hand until the tick (a
/// second correction replaces it); a routine's turn takes the minutes too (`turns::correct_done_in`).
/// Never a new kind of minutes; said once. `minutes` 0: left as they are, what was done alone
/// written (`turns::say_did_in`).
pub(crate) fn correct_done(qt: &QtThread, shared: &Arc<Shared>, uid: &str, minutes: u32, did: &str) {
    let now = sioul_core::zone::now();
    let all = loaded(shared);
    // Its file as it is now: the tick is the one it says.
    let task = find(shared, uid).ok().and_then(|known| from_its_file(&known));
    let ticked = task.as_ref().and_then(|t| sioul_core::turns::done_at(t, &all.tasks)).unwrap_or_else(|| now.timestamp().as_second());
    let named = task.unwrap_or_else(|| Task { uid: uid.to_string(), ..Task::default() });
    let (time, turns) = (timelog::folder(), sioul_core::turns::folder());
    let result = match minutes {
        0 => sioul_core::turns::say_did_in(&time, &turns, &named, &all.tasks, ticked, did, now.time_zone()),
        _ => sioul_core::turns::correct_done_in(&time, &turns, &named, &all.tasks, ticked, minutes, did, now.time_zone()).map(|()| minutes),
    };
    match result {
        Ok(minutes) => tell(qt, shared, say("done-minutes-kept", &[("minutes", minutes.to_string())])),
        Err(e) => tell(qt, shared, e.said(tr())),
    }
}

/// How a task was, felt ("How was it?"): today's rating, JSON {cognitive,
/// emotional, anxiety, body, gain} (null: unsaid, never the forecast copied),
/// written alone from the file as it is, whatever the window last read;
/// every value null takes today's back. Returns what went wrong, else "".
pub(crate) fn set_felt(qt: &QtThread, shared: &Arc<Shared>, uid: &str, felt: &str) -> String {
    let felt: sioul_core::demands::Demands = match serde_json::from_str(felt) {
        Ok(felt) => felt,
        Err(e) => return e.to_string(),
    };
    let now = sioul_core::zone::now();
    change(qt, shared, uid, |text| tasks::set_felt(text, &felt, now.date(), &now)).err().unwrap_or_default()
}

/// Today's turn as the card's pills tell it (TODO 15g; docs/tasks.md, "A
/// task that comes back"), written off the window's thread (`taskwrites::Order::Turn`):
/// self-care or chore ("meaning": "care", "chore", "" unsaid), the task's
/// own for a task done once, today's turn's for one that comes back
/// (`tasks::set_meaning_on`); the short or the long version ("length":
/// "long", "short", "" unsaid) for today (`tasks::set_long_on`).
pub(crate) fn turn_said(qt: &QtThread, shared: &Arc<Shared>, uid: &str, what: &str, value: &str) -> Result<String, String> {
    let now = sioul_core::zone::now();
    let today = now.date();
    match what {
        "meaning" => {
            let meaning = tasks::Meaning::parse(value);
            // A repeat or a routine « quand je veux » says it per turn (chores-routines R1).
            if find(shared, uid)?.comes_back() {
                change(qt, shared, uid, |text| tasks::set_meaning_on(text, today, meaning, &now))?;
            } else {
                change(qt, shared, uid, |text| changed_in_file(text, |edit| edit.meaning = meaning))?;
            }
        }
        "length" => {
            let long = match value {
                "long" => Some(true),
                "short" => Some(false),
                _ => None,
            };
            change(qt, shared, uid, |text| tasks::set_long_on(text, today, long, &now))?;
        }
        // A routine's turn opened today (TODO 15z, chores-routines §4.4): called from the
        // new-task line or « Faire aujourd'hui » in the tab ("call"), « Refaire » once done
        // today ("again"); a rhythm's next turn brought to today, its rhythm kept.
        "call" | "again" => {
            let title = find(shared, uid)?.title;
            change(qt, shared, uid, |text| tasks::turn_today(text, &sioul_core::zone::current(), &now))?;
            return Ok(say(if what == "again" { "routine-again-said" } else { "task-template-called" }, &[("title", title)]));
        }
        // « Prévoir… » (`runs::plan`, `value` its JSON `runs::Asked`) and « Ne plus prévoir »; « Autre
        // jour… », the day `value` of its first run (`runs::first_chosen`); with Undo.
        "plan" | "unplan" | "first" => {
            let task = find(shared, uid)?;
            if task.read_only {
                return Err(tr().text("task-read-only", None));
            }
            let zone = sioul_core::zone::current();
            let refused = |e: String| sioul_core::runs::refusal(tr(), e);
            let before = crate::files::read_to_string(&task.key).map_err(|e| e.to_string())?;
            let first = value.parse::<jiff::civil::Date>().ok().filter(|_| what == "first");
            let after = if what == "plan" {
                let asked: sioul_core::runs::Asked = serde_json::from_str(value).map_err(|e| e.to_string())?;
                sioul_core::runs::plan(&before, &asked, &zone, &now).map_err(refused)?
            } else if what == "first" {
                sioul_core::runs::first_chosen(&before, first.ok_or("no day")?, &zone, &now).map_err(refused)?
            } else {
                // Its steps as their files say now: one ticked a moment ago on another device counts.
                let known = tasks_now(shared);
                let task = known.tasks.iter().find(|t| t.uid == uid).unwrap_or(&task);
                // A timer that does not read may be this one's: the turn then stays open.
                let begun = match sioul_core::timelog::running_read() {
                    Ok(running) => sioul_core::runs::begun(task, &known.tasks, &sioul_core::timelog::sessions(), running.as_ref().map(|r| r.task.as_str()), &zone),
                    Err(_) => true,
                };
                sioul_core::runs::unplan(&before, begun, &zone, &now)?
            };
            if after != before {
                write(qt, shared, Path::new(&task.key), &after)?;
                let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files: vec![sioul_core::agentwrites::FileChange { path: PathBuf::from(&task.key), before: Some(before), after: Some(after) }] };
                let line = match first {
                    Some(day) => sioul_core::routines::first_said(tr(), "routine-first-said", &task.title, day, today),
                    None => say(if what == "plan" { "run-planned-said" } else { "run-unplanned-said" }, &[("title", task.title.clone())]),
                };
                if let Some(day) = first {
                    say_taken(qt, uid, &task.title, day, &line);
                }
                mail::offer_back_quietly(qt, shared, line, move |qt, shared| {
                    if !said.put_back() {
                        return tr().text("undo-too-late", None);
                    }
                    look_at_everything(shared);
                    show_work(qt, shared);
                    String::new()
                });
            }
        }
        _ => return Err(format!("no turn's choice “{what}”")),
    }
    Ok(String::new())
}

/// The templates the new-task line offers (TODO 15z): those at rest whose
/// title starts with what is typed (folded: capitals and accents aside), at
/// least two letters, the five used most first; nothing while fewer are typed
/// (`Shared::template_uses`). Read from what is loaded: no file. As JSON:
/// [{uid, title}].
pub(crate) fn templates_offered(shared: &Shared, typed: &str) -> String {
    let fold = |t: &str| sioul_core::text::fold(t.trim()).into_iter().collect::<String>();
    let typed = fold(typed);
    // Two letters at least: the five most used left the empty line, the tab « Routines » holds them (R6).
    if typed.chars().count() < 2 {
        return "[]".into();
    }
    let all = loaded(shared);
    let uses = shared.template_uses.lock().map(|u| u.clone()).unwrap_or_default();
    let mut found: Vec<&Task> = all.tasks.iter().filter(|t| t.resting() && (typed.is_empty() || fold(&t.title).starts_with(&typed))).collect();
    found.sort_by(|a, b| uses.get(&b.uid).unwrap_or(&0).cmp(uses.get(&a.uid).unwrap_or(&0)).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    let offered: Vec<serde_json::Value> = found.into_iter().take(5).map(|t| serde_json::json!({ "uid": t.uid, "title": t.title })).collect();
    crate::backend::json(&offered)
}

/// The view whose kept display holds the tab « Routines »'s own states
/// (« À faire », « Au repos », « Arrêtées »): its domains and categories are
/// « Liste »'s (decided on 22 December 2026, 16o).
pub(crate) const ROUTINES_VIEW: &str = "routines";

/// The tab « Routines » (chores-routines R5, `routines::view`), made with the
/// Tasks views on the plan's thread: narrowed by the page's words, « Liste »'s
/// domains (`said`: those the hours admit, « Selon vos heures » ticked) and
/// categories, and its own states; each routine's domains read by `areas`.
fn routines_shown(shared: &Shared, desk: &Desk, display: &sioul_core::viewdisplay::Display, words: &str, said: sioul_core::areas::Area, areas: &sioul_core::areas::TaskAreas) -> sioul_core::routines::View {
    use sioul_core::areas::Area;
    let ticked = if display.hours { Some(said) } else { display.areas.as_ref().map(|a| Area::parse(&a.join("+")).unwrap_or_default()) };
    let own = crate::viewdisplays::now(shared, ROUTINES_VIEW);
    let narrow = sioul_core::routines::Narrow { words: words.to_string(), areas: ticked.filter(|a| *a != Area::ALL), categories: display.categories.clone(), states: own.states.unwrap_or_default() };
    let now = sioul_core::zone::now();
    let mut view = sioul_core::routines::view(&desk.loaded.tasks, &desk.sessions, tr(), now.date(), desk.settings.default_estimate, now.time_zone(), &narrow, areas);
    // The first runs' days, the limits of the runs planned, what may be spread (`runs`).
    let running = sioul_core::timelog::running();
    let days = sioul_core::routines::Days { tasks: &desk.loaded.tasks, sessions: &desk.sessions, running: running.as_ref().map(|r| r.task.as_str()), settings: &desk.settings, south: tasks::south_of(&load_config()), now: &now };
    view = sioul_core::routines::with_days(view, tr(), &days);
    // What its ▶ plays, made here on the plan's thread with the desk at hand (review 24 R24-13).
    view.admin_play = view.admin.then(|| admin_routine(desk));
    view
}

/// The sequences « Pas à pas » become routines (chores-routines §7, R7), once,
/// on a thread of its own at the window's start (`start_jobs`; one run at a
/// time, `Shared::sequences_converting`, review 24 R24-1), once the tasks are
/// read: each sequence not converted nor kept yet (`routines::waiting`)
/// becomes a task « quand je veux » in the usual list (`routines::sequence_task`,
/// its UID made from the sequence's id, so that another device converting it
/// finds the same task and writes none), and is marked in the configuration
/// (`routines::mark`: its entry and `[sequences]`, which an older Sioul keeps).
/// With no task list at all, nothing moves: the sequence is played from where
/// it is. Said once on the status line, with Undo: the tasks it wrote taken
/// out while they are as written, never one it did not write (R24-6), and the
/// sequences marked « kept », so that no later run, here or on another
/// device, converts them again (R24-2).
pub(crate) fn convert_sequences(qt: &QtThread, shared: &Arc<Shared>) {
    if shared.sequences_converting.swap(true, Ordering::SeqCst) {
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("sequences-convert", move || {
        converted_once(&qt, &shared);
        shared.sequences_converting.store(false, Ordering::SeqCst);
    });
}

/// `convert_sequences`' run, on its thread.
fn converted_once(qt: &QtThread, shared: &Arc<Shared>) {
    let path = crate::backend::config_path();
    let config = load_config();
    let states = sioul_core::routines::states(&path);
    let waiting: Vec<sioul_core::routines::Routine> = sioul_core::routines::waiting(&config.routines, &states).into_iter().cloned().collect();
    if waiting.is_empty() {
        return;
    }
    // The tasks read first: a task another device made from the same sequence is found, never written over.
    let mut known = loaded_known(shared);
    for _ in 0..240 {
        if known.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        known = loaded_known(shared);
    }
    let Some(known) = known else { return };
    let Ok(target) = target_list("") else { return };
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let known: std::collections::BTreeSet<String> = known.tasks.iter().map(|t| t.uid.clone()).collect();
    let mut written: Vec<(PathBuf, String)> = Vec::new();
    let mut marked: Vec<(String, String)> = Vec::new();
    for sequence in &waiting {
        let Ok((uid, text)) = sioul_core::routines::sequence_task(sequence, &zone, &now) else { continue };
        let path = target.dir.join(format!("{uid}.ics"));
        if !known.contains(&uid) && !path.present() {
            if let Err(e) = vdir::write_item(&path, &text) {
                eprintln!("sioul: a sequence is not made a routine: {e}");
                continue;
            }
            written.push((path, text));
        }
        marked.push((sequence.id.clone(), uid));
    }
    if let Err(e) = sioul_core::routines::mark(&path, &marked, true) {
        // Not marked: the tasks this run wrote are taken out again, so that nothing is made twice.
        for (file, _) in &written {
            let _ = crate::files::remove_file(file);
        }
        eprintln!("sioul: the sequences made routines are not marked: {e}");
        return;
    }
    pim::nudge(shared, &target.account);
    show_work(qt, shared);
    let titles = waiting.iter().filter(|s| marked.iter().any(|(id, _)| *id == s.id)).map(|s| s.title.clone()).collect::<Vec<_>>().join(", ");
    let account = target.account.clone();
    mail::offer_back_quietly(qt, shared, say("routine-sequences-converted", &[("titles", titles)]), move |qt, shared| {
        // Only what this run wrote, and only while it is as written.
        for (file, text) in &written {
            if crate::files::read_to_string(file).ok().as_deref() == Some(text.as_str()) {
                let _ = crate::files::remove_file(file);
            }
        }
        let said = sioul_core::routines::mark(&crate::backend::config_path(), &marked, false).err().unwrap_or_default();
        pim::nudge(shared, &account);
        show_work(qt, shared);
        said
    });
}

/// The first run of the routine `uid` said to be on `day` by `line`, Undo's: « Autre jour… » shows
/// beside it (TasksPage.qml).
fn say_taken(qt: &QtThread, uid: &str, title: &str, day: jiff::civil::Date, line: &str) {
    let (uid, title, day, line) = (uid.to_string(), title.to_string(), day.to_string(), line.to_string());
    let _ = qt.queue(move |mut sioul| sioul.as_mut().routine_taken(QString::from(&uid), QString::from(&title), QString::from(&day), QString::from(&line)));
}

/// One routine taken, or first runs spread, at a time: each counts the days
/// the one before it took.
static ROUTINES_PLACED: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The tasks as the files are now, off the window's thread: the writes of a
/// moment ago counted.
fn tasks_now(shared: &Shared) -> Arc<Loaded> {
    look_at_everything(shared);
    read_loaded(shared)
}

/// The settings of the plan shown, else the usual ones.
fn settings_shown() -> Settings {
    plan_shown().map(|p| p.settings().clone()).unwrap_or_default()
}

/// A routine Sioul offers taken (« Proposées » ▸ « Ajouter », R5;
/// `routines::take`): its task and its steps written in the usual list, on a
/// thread of its own; said with Undo, which takes them out while they are as
/// written, « Autre jour… » beside it. Its first run goes to the least loaded
/// day as it is then (`runs::first_day`). What went wrong is said.
pub(crate) fn take_routine(qt: &QtThread, shared: &Arc<Shared>, id: &str) {
    let (qt, shared, id) = (qt.clone(), Arc::clone(shared), id.to_string());
    crate::spawn_named("routine-take", move || {
        let taken = || -> Result<(String, Option<(String, String, jiff::civil::Date)>, Vec<sioul_core::agentwrites::FileChange>, String), String> {
            let _one = ROUTINES_PLACED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let preset = sioul_core::routines::shipped().into_iter().find(|p| p.id == id).ok_or_else(|| tr().text("task-gone", None))?;
            let title = tr().text(&format!("routine-preset-{}", preset.id), None);
            let known = tasks_now(&shared);
            // Taken once (review 24 R24-17): a second press, before the tab knows the first, writes nothing.
            if sioul_core::routines::taken(&known.tasks).contains(&preset.id) {
                return Err(say("routine-taken-already", &[("title", title)]));
            }
            let target = target_list("")?;
            let config = load_config();
            let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
            let (today, south, settings) = (now.date(), tasks::south_of(&config), settings_shown());
            let load = sioul_core::runs::load(&known.tasks, settings.default_estimate, today, sioul_core::runs::AHEAD, &BTreeSet::new());
            let first = sioul_core::runs::first_day(&preset, &load, south, today, &sioul_core::runs::fits(&settings, &preset.area));
            let files = sioul_core::routines::take(&preset, tr(), &mut vdir::new_name, south, first.unwrap_or(today), &zone, &now)?;
            let chosen = first.zip(files.first()).map(|(day, (uid, _))| (uid.clone(), title.clone(), day));
            let said = match first {
                Some(day) => sioul_core::routines::first_said(tr(), "routine-tab-taken", &title, day, today),
                None => say("routine-tab-taken", &[("title", title)]),
            };
            let mut written: Vec<sioul_core::agentwrites::FileChange> = Vec::new();
            for (uid, text) in &files {
                let path = target.dir.join(format!("{uid}.ics"));
                if let Err(e) = vdir::write_item(&path, text) {
                    // A failure halfway takes back what was written (review 23 R23-8): all or nothing.
                    for done in &written {
                        let _ = crate::files::remove_file(&done.path);
                    }
                    return Err(e);
                }
                written.push(sioul_core::agentwrites::FileChange { path, before: None, after: Some(text.clone()) });
            }
            Ok((said, chosen, written, target.account.clone()))
        };
        match taken() {
            Ok((line, chosen, files, account)) => {
                if let Some((uid, title, day)) = chosen {
                    say_taken(&qt, &uid, &title, day, &line);
                }
                said_with_undo(&qt, &shared, line, files, vec![account]);
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
}

/// Files written in one go, said with one Undo that puts them all back while
/// they are as written.
fn said_with_undo(qt: &QtThread, shared: &Arc<Shared>, line: String, files: Vec<sioul_core::agentwrites::FileChange>, accounts: Vec<String>) {
    accounts.iter().for_each(|account| pim::nudge(shared, account));
    show_work(qt, shared);
    let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
    mail::offer_back(qt, shared, line, move |qt, shared| {
        if !said.put_back() {
            return tr().text("undo-too-late", None);
        }
        accounts.iter().for_each(|account| pim::nudge(shared, account));
        show_work(qt, shared);
        String::new()
    });
}

/// « Étaler » (`runs::spread`): the routines never done that fall together,
/// each moved to a day of its rhythm, on a thread of its own and with one
/// Undo. Read again from the files before anything is written.
pub(crate) fn spread_routines(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("routines-spread", move || {
        let spread = || -> Result<(Vec<sioul_core::agentwrites::FileChange>, BTreeSet<String>), String> {
            let _one = ROUTINES_PLACED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let known = tasks_now(&shared);
            let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
            let settings = settings_shown();
            let running = sioul_core::timelog::running_read()?;
            let moves = sioul_core::runs::spread(&known.tasks, &sioul_core::timelog::sessions(), running.as_ref().map(|r| r.task.as_str()), settings.default_estimate, now.date(), &zone, &settings);
            let (mut written, mut accounts) = (Vec::new(), BTreeSet::new());
            for (uid, day) in moves {
                let Some(task) = known.tasks.iter().find(|t| t.uid == uid) else { continue };
                let path = PathBuf::from(&task.key);
                let moved = crate::files::read_to_string(&path).map_err(|e| e.to_string()).and_then(|before| {
                    let after = sioul_core::runs::first_moved(&before, day, &zone, &now)?;
                    vdir::write_item(&path, &after)?;
                    Ok(sioul_core::agentwrites::FileChange { path: path.clone(), before: Some(before), after: Some(after) })
                });
                match moved {
                    Ok(change) => {
                        written.push(change);
                        accounts.insert(task.list_id.split('/').next().unwrap_or_default().to_string());
                    }
                    Err(e) => eprintln!("sioul: a routine's first day is not moved: {e}"),
                }
            }
            Ok((written, accounts))
        };
        match spread() {
            Ok((files, _)) if files.is_empty() => show_work(&qt, &shared),
            Ok((files, accounts)) => {
                let mut args = sioul_core::i18n::args();
                args.set("count", files.len() as i64);
                let line = tr().text("routine-spread-said", Some(&args));
                said_with_undo(&qt, &shared, line, files, accounts.into_iter().collect());
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
}

/// What planning a run would do (`runs::preview`), as JSON: of the routine
/// `uid`; `by`, the day by whose evening it
/// is done, "" for none. Read from the plan shown: no file, on the window's thread.
pub(crate) fn run_preview(uid: &str, by: &str) -> String {
    let now = sioul_core::zone::now();
    let by = by.parse::<jiff::civil::Date>().ok();
    let Some(shown) = plan_shown() else { return "{}".into() };
    let tasks = &shown.loaded().tasks;
    let Some(task) = tasks.iter().find(|t| t.uid == uid) else { return "{}".into() };
    crate::backend::json(&sioul_core::runs::preview(task, tasks, by, shown.settings(), tr(), &now))
}

/// The form « Collectes » made (`bins::make`, the bins' design §1.6): refused
/// at once when it lacks something (its words, before anything is written),
/// else "" and made on a thread of its own: the agenda (a local one with the
/// streams' events, or the town's calendar subscribed and read at once), the
/// two routines in the usual list and the two rules; said with one Undo.
pub(crate) fn make_bins(qt: &QtThread, shared: &Arc<Shared>, form: &str) -> String {
    let form: sioul_core::bins::Form = match serde_json::from_str(form) {
        Ok(form) => form,
        Err(_) => return tr().text("bins-refused-nothing", None),
    };
    if let Some(word) = form.refusal() {
        return tr().text(word, None);
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("bins-make", move || {
        let made = || -> Result<(sioul_core::bins::Made, String), String> {
            let target = target_list("")?;
            let config = load_config();
            let config_path = crate::backend::config_path();
            let rules_path = sioul_core::wiring::store::path();
            let taken = sioul_core::routines::taken(&loaded(&shared).tasks).contains(sioul_core::bins::PRESET);
            let places = sioul_core::bins::Places { list: &target, config_path: &config_path, config: &config, rules_path: &rules_path, by: "" };
            let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
            let made = sioul_core::bins::make(&form, &places, tr(), taken, &mut vdir::new_name, &zone, &now)?;
            Ok((made, target.account.clone()))
        };
        match made() {
            Ok((made, account)) => {
                if !made.subscribed.is_empty() {
                    if let Some(config) = crate::backend::config_read() {
                        sioul_core::subscribed::settle(&config);
                    }
                    crate::subscriptions::refresh_now(&qt, &shared, &made.subscribed);
                }
                pim::nudge(&shared, &account);
                show_work(&qt, &shared);
                mail::offer_back(&qt, &shared, tr().text("bins-made", None), move |qt, shared| {
                    let config = load_config();
                    let (config_path, rules_path) = (crate::backend::config_path(), sioul_core::wiring::store::path());
                    let target = match target_list("") {
                        Ok(target) => target,
                        Err(e) => return e,
                    };
                    let places = sioul_core::bins::Places { list: &target, config_path: &config_path, config: &config, rules_path: &rules_path, by: "" };
                    match sioul_core::bins::unmake(&made, &places) {
                        Ok(true) => {
                            pim::nudge(shared, &account);
                            show_work(qt, shared);
                            String::new()
                        }
                        Ok(false) => tr().text("undo-too-late", None),
                        Err(e) => e,
                    }
                });
            }
            Err(e) => tell(&qt, &shared, e),
        }
    });
    String::new()
}

/// How many turns each template has had, from the turns' record: what the new-task line
/// orders its offers by. Read on the plan's thread, only when a template exists.
fn template_uses(tasks: &[Task]) -> BTreeMap<String, usize> {
    let mut uses = BTreeMap::new();
    if !tasks.iter().any(Task::template) {
        return uses;
    }
    for turn in sioul_core::turns::all_in(&sioul_core::turns::folder()) {
        if tasks.iter().any(|t| t.uid == turn.task && t.template()) {
            *uses.entry(turn.task).or_insert(0) += 1;
        }
    }
    uses
}

/// A wait of `uid` for `other` refused at once, from the tasks in memory:
/// one that would close a loop (`set_waits` checks it again on its line).
pub(crate) fn wait_loops(shared: &Shared, uid: &str, other: &str, wait: bool) -> Option<String> {
    let loaded = loaded(shared);
    (wait && tasks::would_loop(&loaded.tasks, uid, other)).then(|| say("task-waits-loop", &[("title", title_of(&loaded.tasks, other))]))
}

/// What `set_waits` of `waiter` for `first` would refuse, from the tasks in
/// memory, before the order goes on a line (review 10 R10-8): a loop; a wait
/// taken away that an end only read holds (review 7 S6); a wait asked between
/// two tasks both only read. None when it may go: what only the files or the
/// lists' kinds say (Google Tasks keeping no wait) is said by the line.
pub(crate) fn wait_refused(shared: &Shared, waiter: &str, first: &str, wait: bool) -> Option<String> {
    if let Some(refused) = wait_loops(shared, waiter, first, wait) {
        return Some(refused);
    }
    let loaded = loaded(shared);
    let task = |uid: &str| loaded.tasks.iter().find(|t| t.uid == uid);
    let refused = if wait {
        task(waiter).is_some_and(|t| t.read_only) && task(first).is_some_and(|t| t.read_only)
    } else {
        task(waiter).is_some_and(|t| t.read_only && t.depends_on().any(|r| r.uid == first)) || task(first).is_some_and(|t| t.read_only && t.relations.iter().any(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == waiter))
    };
    refused.then(|| tr().text("task-read-only", None))
}

/// Waits for `other`, or no longer. Without a gap, DEPENDS-ON in the task
/// that waits. With one (`gap`: "the answer comes within two weeks", "two
/// months' silence is a refusal", in calendar months), FINISHTOSTART with its GAP in `other`, the one that comes first,
/// as `sioul tasks import` writes it (`tasks::set_gap`, RFC 9253 §4), and no
/// DEPENDS-ON beside it. No longer: both taken away, and a FINISHTOSTART or
/// NEXT that another application wrote in `other` for the pair.
pub(crate) fn set_waits(qt: &QtThread, shared: &Arc<Shared>, uid: &str, other: &str, wait: bool, gap: tasks::Gap) -> String {
    let now = sioul_core::zone::now();
    let mine = |l: &str| lines::name(l) == "RELATED-TO" && tasks::relation_of(l).kind == "DEPENDS-ON" && tasks::relation_of(l).uid == other;
    let theirs = |l: &str| lines::name(l) == "RELATED-TO" && matches!(tasks::relation_of(l).kind.as_str(), "FINISHTOSTART" | "NEXT") && tasks::relation_of(l).uid == uid;
    // A wait that would close a loop (the other already waiting for this one, directly or
    // through others) is refused before anything is written (review 7, S8).
    if wait && tasks::would_loop(&loaded(shared).tasks, uid, other) {
        let title = loaded(shared).tasks.iter().find(|t| t.uid == other).map(|t| t.title.clone()).unwrap_or_default();
        return say("task-waits-loop", &[("title", title)]);
    }
    // Each end as it is read; a side that can only be read and holds nothing is left alone.
    let (waiter, first) = (find(shared, uid), find(shared, other));
    // A read-only end holds a line of this wait: nothing can take it away, refused before
    // anything is written rather than said done with the wait still there (review 7 S6).
    let held_where_read_only = |end: &Result<Task, String>, drop: &dyn Fn(&str) -> bool| end.as_ref().is_ok_and(|t| t.read_only && crate::files::read_to_string(&t.key).is_ok_and(|text| lines::unfold(&text).iter().any(|l| drop(l))));
    let result = if !wait {
        if held_where_read_only(&waiter, &mine) || held_where_read_only(&first, &theirs) {
            return tr().text("task-read-only", None);
        }
        let untie = |end: &Result<Task, String>, key: &str, drop: &dyn Fn(&str) -> bool| match end {
            Ok(task) if task.read_only => Ok(()),
            _ => change(qt, shared, key, |text| tasks::remove_lines(text, drop, &now)),
        };
        untie(&waiter, uid, &mine).and_then(|()| untie(&first, other, &theirs))
    } else if gap.says_more() {
        // The gap lives in the first; the waiter's own line taken away only where it can be
        // written (review 7 S5: a waiter only read keeps none to take, and is not refused for it).
        change(qt, shared, other, |text| tasks::set_gap(text, uid, gap, &now)).and_then(|()| match &waiter {
            Ok(task) if task.read_only => Ok(()),
            _ => change(qt, shared, uid, |text| tasks::remove_lines(text, mine, &now)),
        })
    } else {
        // From either end the same line (« Attend » on the one that waits, « Libère » on the
        // other): DEPENDS-ON in the waiter, else, its list only read or keeping no wait (Google
        // Tasks, review 7 S4), FINISHTOSTART in the first.
        let config = load_config();
        let holds = sioul_core::pairs::links_kept(&config);
        match waiter.and_then(|w| first.map(|f| if tasks::first_holds_wait(&f, uid) { None } else { Some(tasks::wait_written_where(&w, &f, &holds)) })) {
            // The first holds this wait already (an earlier fallback): nothing more written (review 7 N5).
            Ok(None) => Ok(()),
            Ok(Some(Some(tasks::WaitIn::First))) => change(qt, shared, other, |text| tasks::with_wait(text, tasks::WaitIn::First, uid, other, &now)),
            Ok(Some(_)) => change(qt, shared, uid, |text| tasks::with_wait(text, tasks::WaitIn::Waiter, uid, other, &now)),
            Err(e) => Err(e),
        }
    };
    result.err().unwrap_or_default()
}

/// The first task a new one (`uid`, its `text` as it will be written) would
/// close a loop of waits with: one it waits for already waiting for it,
/// through others too, or one it frees (`edit.frees`) that it already waits
/// for; None when none (review 8 R8-2).
fn loop_in_new(known: &[Task], uid: &str, text: &str, edit: &TaskEdit, zone: &jiff::tz::TimeZone) -> Option<String> {
    if edit.waits_for.is_empty() && edit.frees.is_empty() {
        return None;
    }
    let mut all: Vec<Task> = known.iter().filter(|t| t.uid != uid).cloned().collect();
    all.extend(tasks::task_of_text(text, zone));
    tasks::loop_among(&all, uid, &edit.waits_for, false).or_else(|| tasks::loop_among(&all, uid, &edit.frees, true))
}

/// The waits a save adds to the task `uid` (`was`, as its file reads): those
/// of `edit` it does not have yet, and what a fresh card asks it to free
/// (`frees`) that it does not free yet. Only they can close a loop: those it
/// had are there already, and a save never refuses them (review 8 R8-2).
fn waits_added(known: &[Task], uid: &str, was: Option<&Task>, edit: &TaskEdit, frees: Option<&[String]>) -> TaskEdit {
    let had: Vec<String> = was.map(|w| w.depends_on().map(|r| r.uid.clone()).collect()).unwrap_or_default();
    let freeing = tasks::frees_of(known, uid);
    TaskEdit {
        waits_for: edit.waits_for.iter().filter(|w| !had.contains(w)).cloned().collect(),
        frees: frees.unwrap_or_default().iter().filter(|f| !freeing.contains(f)).cloned().collect(),
        ..TaskEdit::default()
    }
}

/// What a new task frees (`TaskEdit::frees`, « Libère » on its card while it
/// was made): each task waits for it, as « Attend » on that task's card
/// writes it (`tasks::frees_written`): DEPENDS-ON in it, or FINISHTOSTART in
/// the new task's own text (`own`, returned) when its list only reads. The
/// others are written once the new task is (`write_freed`); those that could
/// not be reached are returned by title, to be said (review 7 N3).
fn frees_of_new(shared: &Shared, uid: &str, own: &str, edit: &TaskEdit) -> (String, Vec<(PathBuf, String)>, Vec<String>) {
    if edit.frees.is_empty() {
        return (own.to_string(), Vec::new(), Vec::new());
    }
    let all = loaded(shared).tasks.clone();
    let config = load_config();
    frees_reaching(&all, uid, own, &edit.frees, &sioul_core::pairs::links_kept(&config)).unwrap_or_else(|_| (own.to_string(), Vec::new(), edit.frees.iter().map(|f| title_of(&all, f)).collect()))
}

/// A task's title by its UID, as read; "" when it is not there.
fn title_of(all: &[Task], uid: &str) -> String {
    all.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default()
}

/// `tasks::frees_written` for what a card asks the task `uid` (its text
/// `own`) to free (`asked`), added only (what it frees already stays: × on a
/// made task's row goes through `set_waits`), with the files to write by
/// path. A task asked that cannot be reached (gone since the card read it,
/// its file unreadable, neither end writable) is left out and returned by
/// title, to be said, never dropped in silence with the others (review 7 N3).
fn frees_reaching(all: &[Task], uid: &str, own: &str, asked: &[String], holds: &dyn Fn(&str) -> bool) -> Result<(String, Vec<(PathBuf, String)>, Vec<String>), String> {
    let now = sioul_core::zone::now();
    let (mut asked, mut left) = (asked.to_vec(), Vec::<String>::new());
    loop {
        let error = match tasks::frees_written(all, uid, own, &asked, &|_| true, holds, &now) {
            Ok((own, others)) => {
                let others = others.into_iter().filter_map(|(other, text)| all.iter().find(|t| t.uid == other).map(|t| (PathBuf::from(&t.key), text))).collect();
                return Ok((own, others, left));
            }
            Err(error) => error,
        };
        // `frees_written` names the task it could not reach by its UID, or "UID: why" for a file not read.
        match asked.iter().position(|a| error == *a || error.starts_with(&format!("{a}: "))) {
            Some(at) => {
                let gone = asked.remove(at);
                left.push(title_of(all, &gone));
            }
            None => return Err(error),
        }
    }
}

/// The tasks a card could not free, said once on the status line: by their
/// titles, or « no longer there » when none is known.
fn tell_frees_left(qt: &QtThread, shared: &Arc<Shared>, left: &[String]) {
    if left.is_empty() {
        return;
    }
    let titles: Vec<&str> = left.iter().map(String::as_str).filter(|t| !t.is_empty()).collect();
    if titles.is_empty() {
        tell(qt, shared, tr().text("task-gone", None));
    } else {
        tell(qt, shared, say("task-frees-left", &[("titles", titles.join(", "))]));
    }
}

/// The tasks a new task frees, written once it is; what fails is said, the task kept.
fn write_freed(qt: &QtThread, shared: &Arc<Shared>, freed: Vec<(PathBuf, String)>) {
    for (path, text) in freed {
        if let Err(e) = write(qt, shared, &path, &text) {
            tell(qt, shared, e);
        }
    }
}

/// A task pinned to a time ("2026-10-06T14:30", your time zone) for
/// `minutes` (0: as long as its block is, else what the plan lays for it), or
/// left to the plan again (""): its time block, an event, made, moved or taken
/// away (`blocks`); its own dates stay as set (docs/tasks.md, "The plan
/// proposes; your dates stay yours", "Pinned to a time"); the day is laid
/// again at once, and "Undo" offered for ten seconds. Returns what went wrong, else "".
pub(crate) fn set_at(qt: &QtThread, shared: &Arc<Shared>, uid: &str, at: &str, minutes: u32) -> String {
    if at.is_empty() { crate::blocks::unpin(qt, shared, uid) } else { crate::blocks::pin(qt, shared, uid, at, minutes) }
}

/// A task by its UID, as last read.
pub(crate) fn find_task(shared: &Shared, uid: &str) -> Result<Task, String> {
    find(shared, uid)
}

/// A task renamed from its time block (its event's form): its title only, from its file as it is.
pub(crate) fn retitle(qt: &QtThread, shared: &Arc<Shared>, uid: &str, title: &str) -> Result<(), String> {
    change(qt, shared, uid, |text| {
        let zone = sioul_core::zone::current();
        let task = tasks::task_of_text(text, &zone).ok_or_else(|| tr().text("task-gone", None))?;
        tasks::apply(text, &TaskEdit { title: title.to_string(), ..TaskEdit::of(&task) }, &zone, &sioul_core::zone::now())
    })
}

/// The minutes the plan lays for a task, its margins with it (`plan::Planned::laid`); None when it plans none.
pub(crate) fn laid(shared: &Shared, uid: &str) -> Option<u32> {
    // The plan as last made; none yet: made now, once.
    let planned = |plan: &Plan| plan.items.get(uid).map(|p| p.laid).filter(|m| *m > 0);
    match plan_shown() {
        Some(shown) => planned(shown.plan()),
        None => planned(&Desk::new(loaded(shared), shared).plan),
    }
}

/// "Not now": a task back after the day's other steps, offered again later
/// today (`Today::put_back`, docs/tasks.md, principle 3).
pub(crate) fn not_now(qt: &QtThread, shared: &Arc<Shared>, uid: &str) {
    put_off(qt, shared, uid, false);
}

/// The turns that are skipped once their day is over (« Ça saute »,
/// chores-routines §4.5, R3), on the re-plan's thread: each open routine that
/// says so, its day past, goes to its next turn silently (`tasks::lapsed`):
/// nothing said, no Undo, nothing kept in the turns' record, no « a turn is
/// skipped » for the rules: a shower not taken on Monday is not owed on
/// Tuesday. The same bytes from every device (stamped at the eve's midnight).
/// A list only read is left. The files written, for the caller to read again.
/// A cooking tied to a meal that skips goes with its meal (`mealtie`, R9):
/// today's turn, once `meal_over` says its meal is over or off today, goes
/// to its next turn from tomorrow, as at the day's end.
/// The cookings tied to a meal by its place (`meal:2`, written before meals
/// had a name of their own) re-keyed to their meal's own name, as `needs`
/// names the meals now (`mealtie::rekeyed`, R99-1): once, the same bytes
/// from every device. A list only read is left. The files written.
pub(crate) fn rekey_meal_ties(tasks: &[Task], needs: &sioul_core::needs::Needs) -> Vec<PathBuf> {
    let zone = sioul_core::zone::current();
    let mut written = Vec::new();
    for task in tasks.iter().filter(|t| !t.read_only && t.meal.starts_with("meal:")) {
        let path = PathBuf::from(&task.key);
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        if let Some(next) = sioul_core::mealtie::rekeyed(&text, needs, &zone).filter(|next| *next != text) {
            match vdir::write_item(&path, &next) {
                Ok(()) => written.push(path),
                Err(e) => eprintln!("sioul: a cooking's tie to its meal is not re-keyed: {e}"),
            }
        }
    }
    written
}

/// The usual meals' own names (`needs::Block::id`) written into the health
/// file the first time this build sees meals kept without them (review 99b
/// R99b-1), as the plan read them (`needs`): nothing read nor written once
/// they are named. Only `needs.meals[*].id` is written, under the file's
/// lock (`sioul_core::needs::name_meals`), never from a task's path (R99-10,
/// safety 8). On the re-plan's thread, never the window's. Where the health
/// part is shared, only once this run has finished a good exchange (review
/// 101 R101-1): a write made before would date the meals now, and another
/// device's change of them not brought in yet would lose to it.
fn name_meals_once(needs: &sioul_core::needs::Needs) {
    if !needs.meals_on || needs.meals.iter().all(|b| !b.id.is_empty()) {
        return;
    }
    let configured = crate::share::configured();
    if !may_name_meals(configured, configured && crate::share::shares("health"), crate::share::last_exchange().is_some_and(|(_, ok)| ok)) {
        return;
    }
    if let Err(e) = sioul_core::needs::name_meals(&sioul_core::health::Health::default_path()) {
        eprintln!("sioul: the usual meals' names are not written yet: {e}");
    }
}

/// Whether the usual meals may be named now: at once with no sharing, or
/// one that leaves health out; else after this run's first good exchange
/// (the books' gate, `books.rs`). A device that never exchanges names them
/// at none: the names matter only beside another device's build.
fn may_name_meals(configured: bool, shares_health: bool, exchanged: bool) -> bool {
    !configured || !shares_health || exchanged
}

/// Each routine's turn whose day is over and that waits for no one goes to
/// its next one (`tasks::lapsed`): one that skips, one brought to that day.
/// One begun since it was brought, called or planned stays open until it is
/// done; a rhythm's own that skips, through the day after (`runs::stays_open`);
/// when the timer running does not read, each that may stay does.
fn lapse_turns(tasks: &[Task], today: Date, meal_over: &dyn Fn(&Task) -> bool) -> Vec<PathBuf> {
    let zone = sioul_core::zone::current();
    let mut written = Vec::new();
    // Read once, and only when a turn's day is over.
    let mut worked = None;
    // A routine that skips, or a turn brought to a day that passed (« Refaire », review 24 R24-14).
    let day_over = |t: &Task| (t.tight == tasks::Tight::Skips || t.brought_from.is_some() || t.run.as_ref().is_some_and(|run| run.from.is_some())) && tasks::turn_day(t).is_some_and(|d| d < today);
    // A cooking whose meal of today is over: its turn is today's, gone with it.
    let with_meal = |t: &Task| t.tight == tasks::Tight::Skips && sioul_core::mealtie::followed(t) && tasks::turn_day(t).is_some_and(|d| d <= today) && meal_over(t);
    for task in tasks.iter().filter(|t| !t.read_only && t.status.is_open() && t.comes_back() && (day_over(t) || with_meal(t))) {
        let (log, running) = worked.get_or_insert_with(|| (sioul_core::timelog::sessions(), sioul_core::timelog::running_read()));
        let stays = match running {
            Ok(running) => sioul_core::runs::stays_open(task, tasks, log, running.as_ref().map(|r| r.task.as_str()), &zone, today),
            Err(_) => sioul_core::runs::may_stay(task, today),
        };
        // Its meal over, a cooking's own turn goes with it, its day not over.
        if stays && (day_over(task) || task.brought_from.is_some() || task.template() || task.run.is_some()) {
            continue;
        }
        let path = PathBuf::from(&task.key);
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        let from = if day_over(task) { today } else { today.tomorrow().unwrap_or(today) };
        match sioul_core::turns::lapsed(&text, task, tasks, &zone, from) {
            // Its own file first; then its steps, open for the next turn, each whatever became of the others.
            Ok(Some((next, steps))) => {
                let own = path.clone();
                for (path, text) in std::iter::once((path, next)).chain(steps) {
                    match vdir::write_item(&path, &text) {
                        Ok(()) => written.push(path),
                        Err(e) => {
                            eprintln!("sioul: a turn that is skipped once its day is over is not written: {e}");
                            if path == own {
                                break;
                            }
                        }
                    }
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("sioul: a turn that is skipped once its day is over does not read: {e}"),
        }
    }
    written
}

/// "Not today": a task and its stream put off until tomorrow (`Today::put_off`).
pub(crate) fn not_today(qt: &QtThread, shared: &Arc<Shared>, uid: &str) {
    put_off(qt, shared, uid, true);
}

fn put_off(qt: &QtThread, shared: &Arc<Shared>, uid: &str, until_tomorrow: bool) {
    let all = loaded(shared);
    let tasks = &all.tasks;
    // Not negotiable: it stays on its date asked; "Not today" is refused, with why (review 9).
    if until_tomorrow && tasks.iter().any(|t| t.uid == uid && sioul_core::runs::firm(t, sioul_core::zone::now().date())) {
        tell(qt, shared, tr().text("task-not-today-firm", None));
        return;
    }
    // « Assez pour aujourd'hui » on a routine that skips, minutes worked on its open turn or its
    // timer, or a step's, a whole minute in: this time ends here, done with its minutes
    // (chores-routines §4.5), decided from the routine and the time kept (`turns::enough_now`),
    // never from words shown. Under a minute, the turn is skipped as the menu says, its timer stopped.
    if until_tomorrow && let Some(task) = tasks.iter().find(|t| t.uid == uid) && sioul_core::turns::not_today(task, sioul_core::zone::now().date()) == sioul_core::turns::NotToday::SkipTurn {
        let spent = timelog::spent_now(&timelog::sessions(), tasks, &sioul_core::zone::current());
        let stamp = Timestamp::now().as_second();
        if sioul_core::turns::enough_now(task, tasks, &spent, timelog::running().as_ref(), stamp) {
            if let Err(e) = set_status_said(qt, shared, uid, "completed") {
                tell(qt, shared, e);
            }
            return;
        }
        match timelog::stop_undone_in(&timelog::folder(), &sioul_core::stopped::Stopped::default_path(), tasks, uid, stamp) {
            Ok(Some(_)) => timer_stopped(qt, shared),
            Ok(None) => {}
            Err(e) => {
                tell(qt, shared, e);
                return;
            }
        }
    }
    // A turn of a task that comes back is skipped when its next turn comes by tomorrow anyway, or
    // when it says it can be skipped on a tight day (`turns::not_today`, TODO 15m): its next turn
    // comes, said with Undo; the rules hear « a turn is skipped ».
    let now = sioul_core::zone::now();
    if until_tomorrow && let Some(task) = tasks.iter().find(|t| t.uid == uid) && sioul_core::turns::not_today(task, now.date()) == sioul_core::turns::NotToday::SkipTurn {
        let was = crate::files::read_to_string(&task.key).ok();
        if let Err(e) = change(qt, shared, uid, |text| tasks::skip_turn(text, &sioul_core::zone::current(), &now)) {
            tell(qt, shared, e);
            return;
        }
        next_turn(qt, shared, tasks, uid);
        let line = tr().text("task-turn-skipped", None);
        // The instant the skip's trace says (`tasks::skip_turn`): what the two presets of a turn skipped did after it is named by it.
        let at = now.timestamp().as_second();
        match was {
            Some(was) => {
                let back_uid = uid.to_string();
                mail::offer_back_quietly(qt, shared, line, move |qt, shared| match change(qt, shared, &back_uid, |_| Ok(was.clone())) {
                    Ok(()) => {
                        // Undo puts everything back in one go: the turn out of the record, and what
                        // waited for it or what it waited for, as the presets left them (`kept::undo_after_a_skip`).
                        let mut said = String::new();
                        if let Err(e) = sioul_core::turns::forget(&back_uid, at) {
                            said = e;
                        }
                        let place = sioul_core::wiring::engine::Place::here(&crate::projects::device());
                        let find = |list: &str| tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == list);
                        if let Err(e) = sioul_core::wiring::kept::undo_after_a_skip(&back_uid, at, &place, &find, Timestamp::now().as_millisecond()) {
                            said = e;
                        }
                        show_work(qt, shared);
                        said
                    }
                    Err(e) => e,
                });
            }
            None => tell(qt, shared, line),
        }
        show_work(qt, shared);
        return;
    }
    let mut today = Today::load(&Today::default_path(), now.date());
    // « Pas maintenant » waits for what holds the person now, an event or a meal under way
    // (tasks-availability T7), else comes after the day's other steps.
    let anchor = if until_tomorrow { None } else { holding_now(&now) };
    let stamp = now.timestamp().as_second();
    // A bigger task: its open steps with it, the ones the plan proposes (review 5).
    let each: Vec<String> = sioul_core::today::with_open_steps(tasks, uid);
    for one in &each {
        if until_tomorrow {
            today.put_off(one);
        } else {
            today.put_back_until(one, anchor.as_ref().map_or_else(|| sioul_core::today::Until { put: stamp, ..Default::default() }, |(until, _)| until.clone()));
        }
    }
    let said = match &anchor {
        Some((until, title)) => {
            let time = Timestamp::from_second(until.from).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
            if title.is_empty() { say("task-set-later-from", &[("time", time)]) } else { say("task-set-later-after", &[("title", title.clone()), ("time", time)]) }
        }
        // A run planned for this evening, or one before: aside, and late.
        None if until_tomorrow && let Some(late) = tasks.iter().find(|t| t.uid == uid).and_then(|t| sioul_core::runs::aside_said(tr(), t, tasks, now.date())) => late,
        None => tr().text(if until_tomorrow { "task-set-aside" } else { "task-set-later" }, None),
    };
    // Not saved (its lock refused, the file there not read), its sentence says where it went.
    let saved = today.save(&Today::default_path());
    let kept = saved.as_ref().is_ok_and(Option::is_none);
    let line = crate::backend::state_saved(&Today::default_path(), saved, said);
    if kept {
        // « Annuler » on the status line (tasks-availability §4.4): offered again now, as it was.
        mail::offer_back_quietly(qt, shared, line, move |qt, shared| resumed_off_thread(qt, shared, &each));
    } else {
        tell(qt, shared, line);
    }
    show_work(qt, shared);
}

/// The words of the time budget to an hour of today (`days::by_the_hour`): the same sentence
/// when the steps are more than the room, no word added (§4.6); "" without one.
pub(crate) fn hour_budget_line(by: Option<sioul_core::days::ByHour>) -> String {
    let Some(by) = by else { return String::new() };
    // A narrow no-break space, as the words' files write it: « 1 h 35 » never breaks across a wrap.
    let span = |minutes: u32| match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}\u{202f}min"),
        (h, 0) => format!("{h}\u{202f}h"),
        (h, m) => format!("{h}\u{202f}h\u{202f}{m:02}"),
    };
    let hour = Timestamp::from_second(by.at).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%H:%M").to_string()).unwrap_or_default();
    say("time-budget-hour", &[("hour", hour), ("need", span(by.need)), ("room", span(by.room))])
}

/// What holds the person now (tasks-availability T7): an event under way, read as the plan read
/// the calendars, or a meal or a nap under way where the plan keeps them; the last to end.
fn holding_now(now: &Zoned) -> Option<(sioul_core::today::Until, String)> {
    let shown = plan_shown().filter(|s| s.made_on == now.date())?;
    let settings = &shown.desk.settings;
    // As the day's chain laid them with the plan: one it took out holds nothing.
    let kept: Vec<_> = settings.needs.kept_with(now.date(), now.time_zone(), &settings.needs_days, &|key: &str| settings.shifts.get(key).copied().unwrap_or(0)).into_iter().filter(|k| !settings.chain.is_off(&k.key)).collect();
    sioul_core::today::anchor_now(shown.read(), &kept, now.timestamp().as_second())
}

/// A moment chosen with « Après… » (tasks-availability §6.4, T7): `uid` (with its open steps)
/// put back until `until` ({after, after_start, from}), said once with « Annuler ».
pub(crate) fn not_now_until(qt: &QtThread, shared: &Arc<Shared>, uid: &str, until: &str) {
    let asked: serde_json::Value = serde_json::from_str(until).unwrap_or_default();
    let now = sioul_core::zone::now();
    let until = sioul_core::today::Until {
        put: now.timestamp().as_second(),
        after: asked["after"].as_str().unwrap_or_default().to_string(),
        after_start: asked["after_start"].as_i64().unwrap_or(0),
        from: asked["from"].as_i64().unwrap_or(0),
        ..Default::default()
    };
    let tasks = loaded(shared).tasks.clone();
    let each = sioul_core::today::with_open_steps(&tasks, uid);
    let mut today = Today::load(&Today::default_path(), now.date());
    for one in &each {
        today.put_back_until(one, until.clone());
    }
    let time = Timestamp::from_second(until.from).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let title = asked["title"].as_str().unwrap_or_default().to_string();
    let said = if title.is_empty() { say("task-set-later-from", &[("time", time)]) } else { say("task-set-later-after", &[("title", title), ("time", time)]) };
    let saved = today.save(&Today::default_path());
    let kept = saved.as_ref().is_ok_and(Option::is_none);
    let line = crate::backend::state_saved(&Today::default_path(), saved, said);
    if kept {
        mail::offer_back_quietly(qt, shared, line, move |qt, shared| resumed_off_thread(qt, shared, &each));
    } else {
        tell(qt, shared, line);
    }
    show_work(qt, shared);
}

/// What is still to come today, for « Après… » (tasks-availability §6.4): each event that holds
/// time and the meals and naps, with their end, in time order, as the plan last read them; JSON
/// [{after, after_start, from, title}]. Read from what the plan holds in memory: no file is read.
pub(crate) fn later_choices() -> String {
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let Some(shown) = plan_shown().filter(|s| s.made_on == now.date()) else { return "[]".into() };
    let next_midnight = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()).map_or(stamp + 86_400, |z| z.timestamp().as_second());
    let mut out: Vec<(i64, serde_json::Value)> = Vec::new();
    for event in shown.read().iter().filter(|e| e.holds_time() && !e.all_day && e.end > stamp && e.start < next_midnight) {
        let end = event.end + i64::from(event.margins.after) * 60;
        out.push((end, serde_json::json!({ "after": links::event_uri(&event.uid), "after_start": if event.recurring { event.start } else { 0 }, "from": end, "title": event.summary })));
    }
    let settings = &shown.desk.settings;
    for need in settings.needs.kept_with(now.date(), now.time_zone(), &settings.needs_days, &|key: &str| settings.shifts.get(key).copied().unwrap_or(0)).into_iter().filter(|k| matches!(k.kind, "meal" | "nap") && k.end > stamp && !settings.chain.is_off(&k.key)) {
        let title = if need.name.is_empty() { tr().text(if need.kind == "meal" { "later-after-meal" } else { "later-after-nap" }, None) } else { need.name.clone() };
        out.push((need.end, serde_json::json!({ "after": format!("need:{}", need.key), "after_start": 0, "from": need.end, "title": title })));
    }
    out.sort_by_key(|(end, _)| *end);
    serde_json::to_string(&out.into_iter().map(|(_, v)| v).collect::<Vec<_>>()).unwrap_or_else(|_| "[]".into())
}

/// « Reprendre maintenant » (tasks-availability §4.4): a task put back for later today, or put off
/// until tomorrow, offered again now, its open steps with it (`Today::bring_back`), said once.
pub(crate) fn resume_now(qt: &QtThread, shared: &Arc<Shared>, uid: &str) {
    let tasks = loaded(shared).tasks.clone();
    let each = sioul_core::today::with_open_steps(&tasks, uid);
    let problem = resume_now_all(qt, shared, &each, true);
    if !problem.is_empty() {
        tell(qt, shared, problem);
    }
}

/// The Undo of « Pas maintenant » and « Pas aujourd'hui »: `resume_now_all` on a thread of its
/// own, never the window's, where « Annuler » runs (review 32 R32-6); a problem said once known.
fn resumed_off_thread(qt: &QtThread, shared: &Arc<Shared>, each: &[String]) -> String {
    let (qt, shared, each) = (qt.clone(), Arc::clone(shared), each.to_vec());
    crate::spawn_named("backend", move || {
        let problem = resume_now_all(&qt, &shared, &each, false);
        if !problem.is_empty() {
            tell(&qt, &shared, problem);
        }
    });
    String::new()
}

/// `resume_now` for `each` (a task and its open steps); `said`: the line says so. The problem, or "".
fn resume_now_all(qt: &QtThread, shared: &Arc<Shared>, each: &[String], said: bool) -> String {
    let date = sioul_core::zone::now().date();
    let mut today = Today::load(&Today::default_path(), date);
    for one in each {
        today.bring_back(one);
    }
    let problem = match today.save(&Today::default_path()) {
        Ok(_) => String::new(),
        Err(e) => e,
    };
    if said && problem.is_empty() {
        tell(qt, shared, tr().text("task-offered-again", None));
    }
    show_work(qt, shared);
    problem
}

/// The timer stopped with its task: the window, the notification and the calls told.
pub(crate) fn timer_stopped(qt: &QtThread, shared: &Arc<Shared>) {
    focus_said(qt, shared);
    crate::calls::timer_changed(&shared.hours);
}

/// After `done` were marked done and written, here, in a batch or with their project
/// (`turns::after_done`): their timer, their turns, their steps, said where it must be and sent.
/// `before` holds the tasks as they were. The steps opened again, for an Undo.
pub(crate) fn after_done(qt: &QtThread, shared: &Arc<Shared>, before: &[Task], done: &[String]) -> Vec<sioul_core::agentwrites::FileChange> {
    let after = sioul_core::turns::after_done(before, done, &sioul_core::zone::now(), load_config().tasks.estimate.unwrap_or(30));
    if after.stopped.is_some() {
        timer_stopped(qt, shared);
    }
    for problem in after.problems {
        tell(qt, shared, problem);
    }
    for account in after.files.iter().filter_map(|f| account_of(&f.path)).collect::<BTreeSet<_>>() {
        pim::nudge(shared, &account);
    }
    if !after.files.is_empty() {
        show_work(qt, shared);
    }
    after.files
}

/// After a turn of `uid` was skipped: the turn kept in the record
/// (`turns::keep`), and its steps opened again for the next turn
/// (`turns::steps_reopened`, TODO 15r). `before` holds the tasks as they were.
fn next_turn(qt: &QtThread, shared: &Arc<Shared>, before: &[Task], uid: &str) {
    // A task that comes back, or a template (TODO 15z): its turn kept, its steps open again.
    let Some(was) = before.iter().find(|t| t.uid == uid && t.comes_back()) else { return };
    let zone = sioul_core::zone::current();
    let Ok(text) = crate::files::read_to_string(&was.key) else { return };
    if let Err(e) = sioul_core::turns::keep(was, &text, before, &zone, load_config().tasks.estimate.unwrap_or(30)) {
        tell(qt, shared, e);
    }
    let Some(now_task) = tasks::task_of_text(&text, &zone) else { return };
    if !now_task.status.is_open() {
        return;
    }
    for (path, reopened) in sioul_core::turns::steps_reopened(before, &Task { key: was.key.clone(), ..now_task }, &zone, &sioul_core::zone::now()) {
        if let Err(e) = write(qt, shared, &path, &reopened) {
            tell(qt, shared, e);
        }
    }
}

/// The routines another program left closed that this device sets right
/// (chores-routines R2, `tasks::reopened_if_closed`), read on the re-plan's
/// thread, never the window's: a task that comes back found `COMPLETED`
/// (Nextcloud Tasks, Tasks.org, Thunderbird, a Sioul of 0.5.4 or older)
/// within this device's bounds (`RepairCutoff`: completed since a
/// fortnight before this version first looked, no `COUNT`, no `UNTIL` past,
/// not taken back by the person). A routine the person stopped
/// (`CANCELLED`) and a list that can only be read are left. Each is asked of
/// the task-write queue (`taskwrites::reopen`), never written here, so that
/// a press on it is never written over (review 18 R18-2, R18-9). Not a tie
/// between two things: the routine's own state (« a routine never closes »),
/// so no rule of the engine. Returns their UIDs.
pub(crate) fn routines_closed_elsewhere(all: &[Task], cutoff: &tasks::RepairCutoff, today: jiff::civil::Date) -> Vec<String> {
    let zone = sioul_core::zone::current();
    all.iter()
        .filter(|t| t.comes_back() && t.status == Status::Completed && !t.read_only && !t.key.is_empty())
        .filter(|t| crate::files::read_to_string(&t.key).is_ok_and(|text| to_repair(&text, &t.uid, cutoff, &zone, today)))
        .map(|t| t.uid.clone())
        .collect()
}

/// Whether `text`, the file of the task `uid`, is a routine to set right here.
/// A repair the person took back is kept in the file (`tasks::kept_closed`), read there.
fn to_repair(text: &str, _uid: &str, cutoff: &tasks::RepairCutoff, zone: &TimeZone, today: jiff::civil::Date) -> bool {
    tasks::reopened_if_closed(text, zone, cutoff.since, today).is_some()
}

/// One routine set right (`to_repair`), from its file as it is now: its
/// turn done at the instant the file says, kept in the turns' record, its
/// steps opened again, the routine open at its next turn or at rest. The
/// files changed, for Undo, with the completion's instant: Undo puts the
/// routine back closed with `X-SIOUL-KEEP-CLOSED` naming that completion, so
/// that no device sets it right again (review 19, R19-1). None when there
/// is nothing to do (a press came first, another device repaired it). The
/// turn's record is written before the file (R19-8.4): a crash between them
/// leaves the file closed, repaired again at the next pass, and the record
/// keeps one line for that task and instant (`turns::record_in`).
fn repair_one(task: &Task, all: &[Task], cutoff: &tasks::RepairCutoff, now: &Zoned) -> Result<Option<(Vec<sioul_core::agentwrites::FileChange>, i64)>, String> {
    let zone = sioul_core::zone::current();
    let path = Path::new(&task.key);
    let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    if !to_repair(&text, &task.uid, cutoff, &zone, now.date()) {
        return Ok(None);
    }
    let Some((reopened, at)) = tasks::reopened_if_closed(&text, &zone, cutoff.since, now.date()) else { return Ok(None) };
    let completed = tasks::completion_instant(&text, &zone).unwrap_or_default();
    let before = tasks::task_of_text(&text, &zone).map(|t| Task { key: task.key.clone(), ..t }).unwrap_or_else(|| task.clone());
    let taken_back = tasks::kept_closed(&text, completed, now)?;
    if let Err(e) = sioul_core::turns::keep(&before, &reopened, all, &zone, load_config().tasks.estimate.unwrap_or(30)) {
        eprintln!("sioul: a routine's turn done elsewhere is not kept in the record: {e}");
    }
    vdir::write_item(path, &reopened)?;
    let mut files = vec![sioul_core::agentwrites::FileChange { path: path.to_path_buf(), before: Some(taken_back), after: Some(reopened.clone()) }];
    if let Some(after) = tasks::task_of_text(&reopened, &zone) {
        for (step, step_text) in sioul_core::turns::steps_reopened(all, &Task { key: task.key.clone(), ..after }, &zone, &at) {
            let was = crate::files::read_to_string(&step).ok();
            if vdir::write_item(&step, &step_text).is_ok() {
                files.push(sioul_core::agentwrites::FileChange { path: step.clone(), before: was, after: Some(step_text) });
            }
        }
    }
    Ok(Some((files, completed)))
}

/// A routine closed elsewhere set right, as the task-write queue's order
/// (`taskwrites::Order::Reopen`): written, then said with Undo (« Lessive
/// revient : sa case a été cochée dans un autre programme. »). Undo puts its
/// files back while they are as the repair left them, the routine closed
/// with `X-SIOUL-KEEP-CLOSED`: that completion is never set right again, on
/// any device (review 19, R19-1).
pub(crate) fn reopen_said(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> Result<String, String> {
    let task = find(shared, uid)?;
    if task.read_only {
        return Ok(String::new());
    }
    let now = sioul_core::zone::now();
    let cutoff_path = tasks::RepairCutoff::default_path();
    let cutoff = tasks::RepairCutoff::here(&cutoff_path, now.timestamp().as_second());
    let all = loaded(shared).tasks.clone();
    let Some((files, _completed)) = repair_one(&task, &all, &cutoff, &now)? else { return Ok(String::new()) };
    let accounts: std::collections::BTreeSet<String> = files.iter().filter_map(|f| account_of(&f.path)).collect();
    for account in &accounts {
        pim::nudge(shared, account);
    }
    show_work(qt, shared);
    let line = say("routine-closed-elsewhere-back", &[("title", task.title.clone())]);
    let said = sioul_core::agentwrites::Said { at: 0, line: line.clone(), files };
    crate::mail::offer_back(qt, shared, line.clone(), move |qt, shared| {
        // The routine back closed, its completion kept closed in its own file: every device leaves it.
        if !said.put_back() {
            return tr().text("undo-too-late", None);
        }
        for account in &accounts {
            pim::nudge(shared, account);
        }
        show_work(qt, shared);
        String::new()
    });
    Ok(line)
}

/// Plan again: today's order forgotten, the plan made from now; a steady plan
/// keeps its order again (docs/tasks.md, "A steady plan"). An order set by hand
/// was the person's own: "Undo" brings it back.
pub(crate) fn plan_again(qt: &QtThread, shared: &Arc<Shared>) {
    let path = Today::default_path();
    let mut today = Today::load(&path, sioul_core::zone::now().date());
    let (date, hand) = (today.date.clone(), today.hand.clone());
    today.plan_again();
    // Not saved (its lock refused, the file there not read), its sentence says so.
    let saved = today.save(&path);
    let kept = saved.as_ref().is_ok_and(Option::is_none);
    let line = crate::backend::state_saved(&path, saved, tr().text("task-plan-again-said", None));
    if kept && !hand.is_empty() {
        mail::offer_back_quietly(qt, shared, line, move |qt, shared| {
            change_order(qt, shared, |today| {
                if today.date == date {
                    today.hand.extend(hand.clone());
                }
            })
        });
    } else {
        tell(qt, shared, line);
    }
    show_work(qt, shared);
}

/// Today's file read, changed and written again, then the plan made from it: the Undo of a change
/// of the day's order. The problem, or "".
fn change_order(qt: &QtThread, shared: &Arc<Shared>, change: impl FnOnce(&mut Today)) -> String {
    let path = Today::default_path();
    let mut today = Today::load(&path, sioul_core::zone::now().date());
    change(&mut today);
    let problem = today.save(&path).err().unwrap_or_default();
    show_work(qt, shared);
    problem
}

/// One move of the day's order at a time: each is asked of the day as the one before left it.
/// Beside it, the last one's Undo (`mail::offer_again`).
static ORDERING: std::sync::Mutex<Option<Arc<mail::Pending>>> = std::sync::Mutex::new(None);

/// The task `uid` put elsewhere in today's order (`dayorder`; docs/tasks.md, "The day's order by
/// hand"): written in today's file alone, for every device, then the day laid again in that order
/// to say where the task goes, or why it stays nearer. Worked out from what the last plan read
/// and today's file as it is now, so that two presses in a row count twice. Never on the window's thread.
pub(crate) fn put_in_day(qt: &QtThread, shared: &Arc<Shared>, uid: &str, to: &str) {
    use sioul_core::dayorder::{self, To};
    let mut undo = ORDERING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // To a screen reader too: a move, or why there is none.
    let read_out = |line: &str| {
        let line = QString::from(line);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().day_ordered(line));
    };
    let now = sioul_core::zone::now();
    let (Some(to), Some(shown)) = (To::parse(to), plan_shown().filter(|s| s.made_on == now.date())) else {
        let line = tr().text("day-order-not-today", None);
        read_out(&line);
        tell(qt, shared, line);
        return;
    };
    let desk = &shown.desk;
    // Tasks are read again: one done a moment ago is no longer of the day.
    let loaded = loaded(shared);
    let (from, until) = {
        let start = |date: jiff::civil::Date| date.to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
        (start(now.date()), now.date().tomorrow().map_or(i64::MAX, start))
    };
    let (removed, skipped) = mail::hidden_pim(shared);
    let events = pim::without_waiting(desk.read.iter().filter(|o| o.end > from && o.start < until).cloned().collect(), &removed, &skipped);
    let laid = |today: &Today| {
        let settings = Settings { hand: today.by_hand(), ..desk.settings.clone() };
        let plan = plan::plan(&loaded.tasks, now.date(), &settings, &desk.spent, &today.aside);
        let mut view = sioul_core::dayview::day(&now, &events, &plan, &loaded.tasks, &settings);
        view.of_the_day = sioul_core::days::not_laid(now.date(), Some(&view), &loaded.tasks);
        let rows = dayorder::rows(&view, &plan, &loaded.tasks, &events, &now);
        (rows, plan, settings)
    };
    let path = Today::default_path();
    let mut today = Today::load(&path, now.date());
    let hand = today.hand.get(&today.date).cloned().unwrap_or_default();
    let (before, ..) = laid(&today);
    let title = |key: &str| loaded.tasks.iter().find(|t| t.uid == key).map(tasks::Task::named).unwrap_or_default();
    let asked = match dayorder::asked(&before, &hand, uid, &to, now.timestamp().as_second()) {
        Ok(asked) => asked,
        Err(stays) => {
            let line = order_stays(&stays, &title(uid), now.time_zone());
            read_out(&line);
            // Over the line of the move before, its Undo kept.
            let again = undo.as_ref().and_then(|offered| mail::offer_again(qt, shared, offered, line.clone()));
            if again.is_none() {
                tell(qt, shared, line);
            }
            *undo = again;
            return;
        }
    };
    let added = today.put_in_order(&asked, now.timestamp().as_millisecond());
    let saved = today.save(&path);
    let kept = saved.as_ref().is_ok_and(Option::is_none);
    let (rows, plan, settings) = laid(&today);
    let (row, outcome) = dayorder::outcome(&rows, &asked, &plan, &settings, &loaded.tasks, &now);
    let mut said = order_said(&outcome, &title(uid), row.map_or(0, |r| r.from), now.time_zone());
    for one in order_lost(&dayorder::lost(&before, &rows, uid, &plan, &loaded.tasks, &now), now.time_zone()) {
        said = format!("{said} {one}");
    }
    let line = crate::backend::state_saved(&path, saved, said);
    read_out(&line);
    if kept {
        *undo = Some(mail::offer_back_quietly(qt, shared, line, move |qt, shared| change_order(qt, shared, |today| today.put_back_order(&added))));
    } else {
        *undo = None;
        tell(qt, shared, line);
    }
    show_work(qt, shared);
}

/// Why a task keeps its place in the day, in one sentence.
fn order_stays(stays: &sioul_core::dayorder::Stays, title: &str, zone: &TimeZone) -> String {
    use sioul_core::dayorder::{Fixed, Stays};
    let title = ("title", title.to_string());
    match stays {
        Stays::NotToday => tr().text("day-order-not-today", None),
        Stays::First => say("day-order-first", &[title]),
        Stays::Last => say("day-order-last", &[title]),
        Stays::HeldBy { other, sooner } => say(if *sooner { "day-order-held-before" } else { "day-order-held-after" }, &[title, ("other", other.clone())]),
        Stays::Nowhere => tr().text("day-order-nowhere", None),
        Stays::Same => tr().text("day-order-same", None),
        Stays::Fixed(Fixed::Pinned(at)) => say("day-order-pinned", &[title, ("time", sioul_core::timeline::clock(*at, zone))]),
        Stays::Fixed(Fixed::Meal) => say("day-order-meal", &[title]),
        Stays::Fixed(Fixed::Firm) => say("day-order-firm", &[title]),
        Stays::Fixed(Fixed::Prepares(event)) => say("day-order-prepares", &[title, ("event", event.clone())]),
    }
}

/// What a move did to the other tasks asked for today (`dayorder::lost`): a sentence for each of
/// the first two, and how many more.
fn order_lost(lost: &[sioul_core::dayorder::Lost], zone: &TimeZone) -> Vec<String> {
    let clock = |at: i64| sioul_core::timeline::clock(at, zone);
    let mut said: Vec<String> = lost
        .iter()
        .take(2)
        .map(|one| match one.late {
            Some((by, end)) => say("day-order-lost-hour", &[("title", one.title.clone()), ("hour", clock(by)), ("time", clock(end))]),
            None => say("day-order-lost-room", &[("title", one.title.clone())]),
        })
        .collect();
    if lost.len() > 2 {
        said.push(say("day-order-lost-more", &[("count", (lost.len() - 2).to_string())]));
    }
    said
}

/// Where a task put in the day's order went, `at`, in one sentence: its hour, and why it is not
/// where it was put when it is not.
fn order_said(outcome: &sioul_core::dayorder::Outcome, title: &str, at: i64, zone: &TimeZone) -> String {
    use sioul_core::dayorder::Outcome;
    let clock = |at: i64| sioul_core::timeline::clock(at, zone);
    let (title, time) = (("title", title.to_string()), ("time", clock(at)));
    match outcome {
        Outcome::There => say("day-order-there", &[title, time]),
        Outcome::PastHour(by) => say("day-order-past-hour", &[title, time, ("hour", clock(*by))]),
        Outcome::NoRoom => say("day-order-no-room", &[title]),
        Outcome::Waits(other) => say("day-order-waits", &[title, time, ("other", other.clone())]),
        Outcome::Waited(other) => say("day-order-waited", &[title, time, ("other", other.clone())]),
        Outcome::NotBefore(from) => say("day-order-not-before", &[title, time, ("hour", clock(*from))]),
        Outcome::Trip => say("day-order-trip", &[title, time]),
        Outcome::Closed => say("day-order-closed", &[title, time]),
        Outcome::Hours => say("day-order-hours", &[title, time]),
        Outcome::Taken => say("day-order-taken", &[title, time]),
    }
}

/// How today is: "clear", "haze" or "fog".
pub(crate) fn set_weather(qt: &QtThread, shared: &Arc<Shared>, weather: &str) {
    let mut today = Today::load(&Today::default_path(), sioul_core::zone::now().date());
    // The person's own word: it stands, and the morning's reading never sets the day again (J.4).
    today.choose(Weather::parse(weather));
    // Not saved, its sentence is said: the weather shown would go back at the next look.
    let said = crate::backend::state_saved(&Today::default_path(), today.save(&Today::default_path()), String::new());
    if !said.is_empty() {
        tell(qt, shared, said);
    }
    show_work(qt, shared);
}

/// Deletes a task after ten seconds to undo; its steps stay, as tasks of their own.
pub(crate) fn delete(qt: &QtThread, shared: &Arc<Shared>, uid: &str) {
    let Ok(task) = find(shared, uid) else { return };
    let path = PathBuf::from(&task.key);
    let account = account_of(&path).unwrap_or_default();
    // Its time blocks to come go with it, under the same "Undo" (`blocks`).
    let blocks = crate::blocks::with_task(uid);
    if blocks.is_empty() {
        mail::schedule_removal(qt, shared, &account, path, tr().text("undo-task-deleted", None));
    } else {
        mail::schedule_removals(qt, shared, std::iter::once((account, path)).chain(blocks).collect(), None, tr().text("undo-task-deleted", None));
    }
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    show_work(qt, shared);
}

/// Open tasks whose title holds `query`, for "waits for" and "a step of": [{uid, title, list}].
pub(crate) fn search(shared: &Shared, query: &str, except: &str) -> String {
    serde_json::Value::Array(found_tasks(&loaded(shared).tasks, query, except)).to_string()
}

/// The open tasks whose title holds every word of `query`, at most twelve,
/// those `except` names (UIDs, one a line: the task itself, those its field
/// lists already) left out before the twelve are counted, so that a field
/// never comes up empty while others match (review 8 N6). Each with whether
/// its list is only read, for a field that can only tie a task it writes.
fn found_tasks(tasks: &[Task], query: &str, except: &str) -> Vec<serde_json::Value> {
    let fold = |t: &str| sioul_core::text::fold(t).into_iter().collect::<String>();
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    let except: Vec<&str> = except.lines().map(str::trim).filter(|u| !u.is_empty()).collect();
    tasks
        .iter()
        .filter(|t| t.status.is_open() && !except.contains(&t.uid.as_str()) && words.iter().all(|w| fold(&t.title).contains(w.as_str())))
        .take(12)
        .map(|t| serde_json::json!({ "uid": t.uid, "title": t.title, "list": t.list, "read_only": t.read_only }))
        .collect()
}

// Focus.

#[derive(Serialize)]
struct FocusShown {
    /// The task in hand; "" when none is and only tasks in the background show.
    task: String,
    /// It and every task above it (`turns::above`): what a menu of theirs says while it runs.
    of: Vec<String>,
    title: String,
    start: i64,
    planned: u32,
    paused_at: Option<i64>,
    paused: i64,
    /// "Where you stopped" last time, to start from.
    stopped: String,
    /// One line per task in the background, oldest first (docs/tasks.md, "In the background").
    background: Vec<HeldShown>,
    /// A task a Start just ended, offered to be kept in the background (the design's point B).
    #[serde(skip_serializing_if = "Option::is_none")]
    ended: Option<EndedShown>,
}

/// A task in the background, as the timer shows it: its line, which a touch
/// takes back in hand.
#[derive(Serialize)]
struct HeldShown {
    task: String,
    title: String,
    /// "In the background: Sioul, back in 11 min", its time come, or someone's words.
    line: String,
    /// Its return time came, or someone asks for it: the line stands out.
    asks: bool,
    /// When it comes back, Unix seconds; 0 for "when I want".
    back_at: i64,
}

/// The session a Start ended a moment ago, on another task.
#[derive(Serialize)]
struct EndedShown {
    task: String,
    /// "Sioul stopped, 40 min kept."
    line: String,
}

/// How long after a Start the session it ended is offered to be kept in the
/// background ("Keep it in the background"), seconds.
const ENDED_OFFERED: i64 = 3 * 60;

/// The tasks in the background as the timer shows them, those whose task
/// closed left out (`background::Background::now_held`).
fn held_shown(tasks: &[Task], background: &sioul_core::background::Background, now: i64) -> Vec<HeldShown> {
    let closed = sioul_core::background::closed_of(tasks, now);
    background
        .now_held(&closed)
        .into_iter()
        .map(|(uid, held)| {
            let title = tasks.iter().find(|t| t.uid == uid).map(Task::named).unwrap_or_default();
            HeldShown { task: uid.to_string(), line: sioul_core::background::line(&title, held, now, tr()), asks: held.asked(now).is_some(), back_at: held.back_at.unwrap_or(0), title }
        })
        .collect()
}

/// The session a Start ended a moment ago (point B): the newest session of
/// another task, not done, that ended within a minute or two of the start of
/// the one running, which began within `ENDED_OFFERED`; none when that task
/// is in the background already. Read from the sessions alone: the same on
/// every device, whatever process started it.
fn just_ended(running: &Running, sessions: &[timelog::Session], tasks: &[Task], background: &sioul_core::background::Background, now: i64) -> Option<EndedShown> {
    if now - running.start > ENDED_OFFERED {
        return None;
    }
    let ended = sessions
        .iter()
        .filter(|s| !s.task.is_empty() && s.task != running.task && !s.done && !background.held.contains_key(&s.task))
        .filter(|s| (running.start - 120..=running.start + 60).contains(&(s.start + i64::from(s.minutes) * 60)))
        .max_by_key(|s| s.start)?;
    let title = tasks.iter().find(|t| t.uid == ended.task).map(|t| t.named()).unwrap_or_default();
    Some(EndedShown { task: ended.task.clone(), line: say("focus-background-ended", &[("title", title), ("minutes", ended.minutes.to_string())]) })
}

/// What the focus window shows of `running` and the tasks in the background,
/// as JSON ("" when nothing runs and nothing is in the background): the task
/// in hand's title among `tasks` ("" for one not read here yet), where you
/// stopped (the line `left` at a pause of this very session first, else the
/// last session's, `last`), one line per task in the background, and a
/// session a Start just ended (`ended`).
fn focus_view(running: Option<&Running>, tasks: &[Task], left: Option<sioul_core::stopped::Stopped>, last: &BTreeMap<String, String>, background: Vec<HeldShown>, ended: Option<EndedShown>) -> String {
    let Some(running) = running else {
        if background.is_empty() {
            return String::new();
        }
        return crate::backend::json(&FocusShown { task: String::new(), of: Vec::new(), title: String::new(), start: 0, planned: 0, paused_at: None, paused: 0, stopped: String::new(), background, ended: None });
    };
    let title = tasks.iter().find(|t| t.uid == running.task).map(|t| t.named()).unwrap_or_default();
    let left = left.filter(|s| s.task == running.task && s.at >= running.start).map(|s| s.text);
    let stopped = left.or_else(|| last.get(&running.task).cloned()).unwrap_or_default();
    crate::backend::json(&FocusShown { stopped, of: sioul_core::turns::above(&sioul_core::turns::by_uid(tasks), &running.task), task: running.task.clone(), title, start: running.start, planned: running.planned, paused_at: running.paused_at, paused: running.paused, background, ended })
}

/// The focus window from the time folder `dir` and the tasks read: the
/// session running, the tasks in the background, a session a Start just ended.
fn focus_from(dir: &Path, stopped: &Path, tasks: &[Task], last: &BTreeMap<String, String>, sessions: Option<&[timelog::Session]>) -> String {
    let now = Timestamp::now().as_second();
    let running = timelog::running_in(dir);
    let background = sioul_core::background::read_in(dir);
    // The sessions are read only in the minutes after a start (`ENDED_OFFERED`).
    let ended = running.as_ref().filter(|r| now - r.start <= ENDED_OFFERED).and_then(|r| match sessions {
        Some(sessions) => just_ended(r, sessions, tasks, &background, now),
        None => just_ended(r, &timelog::sessions_in(dir), tasks, &background, now),
    });
    focus_view(running.as_ref(), tasks, sioul_core::stopped::Stopped::load(stopped), last, held_shown(tasks, &background, now), ended)
}

fn focus_json(desk: &Desk) -> String {
    focus_from(&timelog::folder(), &sioul_core::stopped::Stopped::default_path(), &desk.loaded.tasks, &desk.stopped, Some(desk.sessions.as_slice()))
}

/// The focus window's session as the files hold it now, from the tasks and
/// the plan already read (nothing read again but the session's two small
/// files): what `focus_said` shows at once.
fn focus_now(shared: &Shared) -> String {
    focus_now_in(shared, &timelog::folder(), &sioul_core::stopped::Stopped::default_path())
}

/// `focus_now`, the session kept in `dir`, the line left at its pause in
/// `stopped`. A task in the background done or given up meanwhile leaves it
/// here (`background::tidy_in`), its stretch ended when it closed, once the
/// tasks are read.
fn focus_now_in(shared: &Shared, dir: &Path, stopped: &Path) -> String {
    let known = loaded_known(shared);
    let tasks = known.as_ref().map_or(&[][..], |l| &l.tasks[..]);
    if !tasks.is_empty() {
        let now = Timestamp::now().as_second();
        if let Err(e) = sioul_core::background::tidy_in(dir, &sioul_core::background::closed_of(tasks, now), now) {
            eprintln!("sioul: the tasks in the background: {e}");
        }
        if let Err(e) = sioul_core::background::tidy_waits_in(dir, tasks) {
            eprintln!("sioul: the steps that wait in the background: {e}");
        }
    }
    let plan = plan_shown();
    let none = BTreeMap::new();
    let last = plan.as_ref().map_or(&none, |p| &p.desk.stopped);
    focus_from(dir, stopped, tasks, last, None)
}

/// A new answer about the time running (`focus_said`): its number, the
/// counter moved past every answer and plan read before it.
fn focus_said_next(counter: &std::sync::atomic::AtomicU64) -> u64 {
    counter.fetch_add(1, Ordering::SeqCst) + 1
}

/// Whether what was read as the counter said `read` may still be shown,
/// the counter saying `now`: only when no answer came since. An answer
/// queued (`focus_said`) is shown only if no newer one followed; a plan's
/// reading (`replan_now`) only if no answer came while it read.
fn focus_still_newest(read: u64, now: u64) -> bool {
    read == now
}

/// The time running shown at once, wherever it changed (Start, Pause, Stop,
/// a notification's button, another device seen at the window's minute):
/// the focus window (`focusSession`) from the session as it is now, and the
/// notification after it (`timenote::follow`, on a thread of its own).
/// Until 15 December 2026 both waited for the plan made again from every
/// store (`replan_now`): seconds on a phone, and never while the Tasks job
/// was held; Start on a phone showed nothing (14 December, three presses).
/// A plan read before this answer never takes it back (`Shared::focus_said`).
pub(crate) fn focus_said(qt: &QtThread, shared: &Arc<Shared>) {
    let said = focus_said_next(&shared.focus_said);
    let json = focus_now(shared);
    let _ = qt.queue(move |mut sioul| {
        // Only the newest answer: two said at once never land in the wrong order.
        if focus_still_newest(said, sioul.shared().focus_said.load(Ordering::SeqCst)) && sioul.focus_session().to_string() != json {
            sioul.as_mut().set_focus_session(QString::from(&json));
        }
    });
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("time-note", move || crate::timenote::follow(&qt, &shared));
}

/// What was done in the round just stopped (« Ce qui a été fait », 16z), said on
/// the task's card once its Stop is pressed: written on the round of `task`
/// that began at `start` (the timer's start, kept by the card at its Stop),
/// one line ("" takes it away), on a thread of its own; nothing once that
/// Stop was undone; the card read again once it is.
pub(crate) fn say_round(qt: &QtThread, shared: &Arc<Shared>, task: &str, start: i64, did: &str) {
    let (qt, shared, task, did) = (qt.clone(), Arc::clone(shared), task.to_string(), did.to_string());
    crate::spawn_named("round-said", move || {
        match timelog::say_round_in(&timelog::folder(), &task, start, &did) {
            Ok(_) => show_work(&qt, &shared),
            Err(e) => tell(&qt, &shared, e),
        }
    });
}

/// Words typed for a round that ended elsewhere meanwhile (`timelog::leave_round_in`), on a thread
/// of their own; when that round is not on this device (its record not come yet), the words
/// themselves are said, never dropped in silence.
pub(crate) fn leave_round(qt: &QtThread, shared: &Arc<Shared>, task: &str, start: i64, note: &str, did: &str) {
    let (qt, shared, task, note, did) = (qt.clone(), Arc::clone(shared), task.to_string(), note.to_string(), did.to_string());
    crate::spawn_named("round-said", move || {
        let words = [did.trim(), note.trim()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("; ");
        match timelog::leave_round_in(&timelog::folder(), &task, start, &note, &did) {
            Ok(true) => show_work(&qt, &shared),
            Ok(false) => tell(&qt, &shared, say("focus-words-not-kept", &[("words", words)])),
            Err(e) => tell(&qt, &shared, format!("{} {e}", say("focus-words-not-kept", &[("words", words)]))),
        }
    });
}

/// Where you stopped, as JSON: {text, when, task, title}; "null" when no line is left.
pub(crate) fn stopped(shared: &Shared) -> String {
    let Some(stopped) = sioul_core::stopped::Stopped::load(&sioul_core::stopped::Stopped::default_path()) else { return "null".into() };
    let title = loaded(shared).tasks.iter().find(|t| t.uid == stopped.task).map(|t| t.named()).unwrap_or_default();
    let when = Timestamp::from_second(stopped.at).map(|t| tr().when(&t.to_zoned(sioul_core::zone::current()))).unwrap_or_default();
    serde_json::json!({ "text": stopped.text, "when": when, "task": stopped.task, "title": title }).to_string()
}

/// A line left on where you stopped, about the task the timer runs for, if
/// any; an empty line: done. Returns what went wrong, else "".
pub(crate) fn set_stopped(qt: &QtThread, shared: &Arc<Shared>, text: &str) -> String {
    let task = timelog::running().map(|r| r.task).unwrap_or_default();
    let problem = sioul_core::stopped::Stopped::keep(&sioul_core::stopped::Stopped::default_path(), text, &task, Timestamp::now().as_second()).err().unwrap_or_default();
    show_work(qt, shared);
    crate::backend::show(qt, shared);
    problem
}

/// Starts a focus session on a task; one already running ends first, kept
/// with the line left at its pause. Shown at once, in the window and in the
/// notification (`focus_said`), the plan made again after. Returns what
/// went wrong, also said in the status line; "" when it started.
pub(crate) fn focus_start(qt: &QtThread, shared: &Arc<Shared>, uid: &str, minutes: i32) -> String {
    let now = Timestamp::now().as_second();
    // 0: open-ended, counting up. Its task's Busy noted with it, or its nearest bigger task's
    // (review B10): while it runs, you are busy (`busy::timer`).
    let busy = sioul_core::availability::busy_for_timer(&loaded(shared).tasks, uid);
    let running = Running { task: uid.to_string(), start: now, planned: u32::try_from(minutes.max(0)).unwrap_or(25), busy, ..Running::default() };
    // A session file that does not read (half written, a newer Sioul's): set aside by this press, its
    // bytes kept beside it, and said; the Start then goes through, never written over it.
    let set_aside = match timelog::set_aside_unread_in(&timelog::folder(), now) {
        Ok(aside) => aside.is_some(),
        Err(e) => {
            eprintln!("sioul: the time running: {e}");
            let line = say("focus-not-started", &[("why", tr().text("focus-unread-kept", None))]);
            tell(qt, shared, line.clone());
            return line;
        }
    };
    // A task in the background comes back in hand, its stretch there kept, with the minutes asked now.
    let started = if sioul_core::background::read().held.contains_key(uid) {
        sioul_core::background::bring_back_in(&timelog::folder(), &sioul_core::stopped::Stopped::default_path(), uid, now, busy).and_then(|_| timelog::change_running(|r| r.planned = running.planned).map(drop))
    } else {
        timelog::start(&running, now).map(drop)
    };
    if let Err(e) = started {
        let line = say("focus-not-started", &[("why", e)]);
        tell(qt, shared, line.clone());
        return line;
    }
    focus_said(qt, shared);
    if set_aside {
        tell(qt, shared, tr().text("focus-unread-set-aside", None));
    }
    // A busy task is busy while its timer runs: the phone's calls' table again.
    crate::calls::timer_changed(&shared.hours);
    // Started, a task to do goes among those started by the rules' preset (B.16 `timer-marks-started`,
    // phase 24, TODO 15w): its pass run at once rather than at the next minute, off the window's
    // thread, its act quiet and kept in the rule's history with Undo (`arrivals::items_tick`); off,
    // nothing moves. What the engine skips stays this module's, first, on the same thread (R91-1).
    let (qt_rules, shared_rules, uid_rules) = (qt.clone(), Arc::clone(shared), uid.to_string());
    crate::spawn_named("timer-rules", move || {
        start_by_module(&qt_rules, &shared_rules, &uid_rules, now);
        crate::arrivals::items_tick(&qt_rules, &shared_rules);
    });
    show_work(qt, shared);
    String::new()
}

/// The timer's Start moving its task among those started itself, where the
/// rules' engine does not (`composed::module_starts`: a health errand, a
/// device whose rules' list a newer Sioul wrote, a Start before this
/// device's first run of phase 24), silently as before phase 24; the preset
/// off, nothing. I/O: on the "timer-rules" thread, never the window's.
fn start_by_module(qt: &QtThread, shared: &Arc<Shared>, uid: &str, at: i64) {
    let loaded = loaded(shared);
    let tasks = &loaded.tasks;
    if !sioul_core::composed::module_starts(&load_config(), tasks, uid, at) {
        return;
    }
    let now = sioul_core::zone::now();
    if tasks.iter().any(|t| t.uid == uid && t.status == Status::NeedsAction && !t.read_only)
        && let Err(e) = change(qt, shared, uid, |text| Ok(sioul_core::composed::started_by_module(tasks, uid, text, &now).unwrap_or_else(|| text.to_string())))
    {
        tell(qt, shared, e);
    }
}

/// When to come back from the background: `minutes` from now, else `at`
/// (a time of day, "10:45", today, or tomorrow when it is past), else none,
/// "when I want".
fn back_at_of(minutes: i32, at: &str, now: &Zoned) -> Option<i64> {
    if minutes > 0 {
        return Some(now.timestamp().as_second() + i64::from(minutes) * 60);
    }
    let time: jiff::civil::Time = at.trim().parse().ok()?;
    let today = now.date().to_datetime(time).to_zoned(now.time_zone().clone()).ok()?;
    let when = if today.timestamp() > now.timestamp() { today } else { today.checked_add(jiff::Span::new().days(1)).ok()? };
    Some(when.timestamp().as_second())
}

/// Puts a task in the background (the button « En fond » of the timer, its
/// menu): `uid`, else the task in hand, whose session ends then, kept with
/// `line`. `minutes` or `at` say when to come back (you are called back
/// then, once: the rules' preset background-asks-told); neither, when you
/// want. Shown at once (`focus_said`). Returns what went wrong, also said in
/// the status line; "" when it went there.
pub(crate) fn focus_background(qt: &QtThread, shared: &Arc<Shared>, uid: &str, minutes: i32, at: &str, line: &str) -> String {
    let now = sioul_core::zone::now();
    let running = timelog::running();
    let uid = if uid.trim().is_empty() { running.as_ref().map(|r| r.task.clone()).unwrap_or_default() } else { uid.to_string() };
    let put = sioul_core::background::put_in(&timelog::folder(), &sioul_core::stopped::Stopped::default_path(), &uid, now.timestamp().as_second(), back_at_of(minutes, at, &now), line);
    focus_said(qt, shared);
    if let Err(e) = put {
        let said = say("focus-background-not-put", &[("why", e)]);
        tell(qt, shared, said.clone());
        return said;
    }
    // Its hands free: busy, the pauses and the calls' table read the task in hand alone.
    crate::calls::timer_changed(&shared.hours);
    show_work(qt, shared);
    String::new()
}

/// Takes a task back in hand from the background (a touch on its line, the
/// notice's « Y retourner »): its stretch there kept, the timer started on
/// it, as a second Start ends and keeps the one running. Returns what went
/// wrong, also said; "".
pub(crate) fn focus_back(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> String {
    let now = Timestamp::now().as_second();
    let busy = sioul_core::availability::busy_for_timer(&loaded(shared).tasks, uid);
    let back = sioul_core::background::bring_back_in(&timelog::folder(), &sioul_core::stopped::Stopped::default_path(), uid, now, busy);
    focus_said(qt, shared);
    if let Err(e) = back {
        let said = say("focus-background-not-back", &[("why", e)]);
        tell(qt, shared, said.clone());
        return said;
    }
    crate::calls::timer_changed(&shared.hours);
    show_work(qt, shared);
    String::new()
}

/// « Encore 10 min »: the task in the background called back once more, `minutes` from now.
pub(crate) fn focus_more(qt: &QtThread, shared: &Arc<Shared>, uid: &str, minutes: i32) {
    let minutes = u32::try_from(minutes).ok().filter(|m| *m > 0).unwrap_or(sioul_core::background::MORE_MINUTES);
    if let Err(e) = sioul_core::background::more_in(&timelog::folder(), uid, Timestamp::now().as_second(), minutes) {
        tell(qt, shared, e);
    }
    focus_said(qt, shared);
    show_work(qt, shared);
}

/// « Que faire en attendant ? » (point G), asked by a touch: up to three
/// tasks that can be done now, as Now offers them from the plan last made
/// (`taskview::meanwhile_from`), each short enough to be done whole
/// in `minutes` and light for the mind (`background::meanwhile`), as JSON
/// [{uid, title, line}]; never pushed, never laid by the plan for it.
pub(crate) fn focus_meanwhile(minutes: i32) -> String {
    let Some(plan) = plan_shown() else { return "[]".into() };
    let desk = &plan.desk;
    let left = u32::try_from(minutes).unwrap_or(0);
    let busy: BTreeSet<String> = sioul_core::background::read().held.into_keys().chain(timelog::running().map(|r| r.task)).collect();
    // Whatever the page is narrowed to: its hours and this device alone.
    let filter = Filter { quiet: desk.filter.quiet.clone(), ..Filter::default() };
    let ready = sioul_core::taskview::meanwhile_from(&desk.context_with(&filter), &desk.today.aside).into_iter().filter(|t| !busy.contains(&t.uid));
    let picked: Vec<serde_json::Value> = sioul_core::background::meanwhile(ready, left, |t| plan.desk.plan.items.get(&t.uid).map(|p| p.importance).unwrap_or_default())
        .into_iter()
        .map(|t| serde_json::json!({ "uid": t.uid, "title": t.title, "line": say("focus-background-meanwhile-item", &[("title", t.title.clone()), ("minutes", t.estimate.to_string())]) }))
        .collect();
    serde_json::Value::Array(picked).to_string()
}

/// Pauses the session, or goes on.
pub(crate) fn focus_pause(qt: &QtThread, shared: &Arc<Shared>) {
    // Over the session as the file holds it now, under its lock, which the sharing takes too.
    if let Err(e) = timelog::change_running(|running| running.toggle_pause(Timestamp::now().as_second())) {
        tell(qt, shared, e);
    }
    focus_said(qt, shared);
    show_work(qt, shared);
}

/// More minutes for the session.
pub(crate) fn focus_extend(qt: &QtThread, shared: &Arc<Shared>, minutes: i32) {
    if let Err(e) = timelog::change_running(|running| running.planned = running.planned.saturating_add(u32::try_from(minutes.max(0)).unwrap_or(0))) {
        tell(qt, shared, e);
    }
    focus_said(qt, shared);
    show_work(qt, shared);
}

/// Ends the session: kept with where you stopped (the word given, else the
/// line left at a pause of this session: `timelog::stop_in`, as a
/// notification's Stop keeps it); `done` marks the task done. Returns what
/// it changed, in a sentence.
pub(crate) fn focus_stop(qt: &QtThread, shared: &Arc<Shared>, done: bool, note: &str, did: &str) -> String {
    let now = Timestamp::now().as_second();
    let Some(running) = timelog::running() else { return String::new() };
    // Where you stopped (`note`, « Où j'en étais ») and what was done in this round (`did`,
    // « Ce qui a été fait », 16z), each kept in its own place on the round.
    let stopped = timelog::stop_said_in(&timelog::folder(), &sioul_core::stopped::Stopped::default_path(), now, done, note, did);
    // Gone from the window and the notification at once, whatever follows.
    focus_said(qt, shared);
    let session = match stopped {
        Ok(Some(session)) => session,
        Ok(None) => return String::new(),
        Err(e) => {
            tell(qt, shared, e.clone());
            return e;
        }
    };
    crate::calls::timer_changed(&shared.hours);
    let mut args = tr().counted(session.minutes as usize);
    args.set("minutes", session.minutes.to_string());
    let kept = tr().text("focus-stopped", Some(&args));
    if done {
        // Done on its task's own line, off the window's thread (`taskwrites`): what it freed is said once written.
        tell(qt, shared, kept.clone());
        // Another tick of it still on its way: said, never dropped in silence (review F2).
        if !crate::taskwrites::status(qt, shared, &running.task, "completed") {
            let line = format!("{kept} {}", tr().text("task-status-waits", None));
            tell(qt, shared, line.clone());
            return line;
        }
        return kept;
    }
    // Said with Undo (the light cards, 15 December 2026): the window's Stop, a task card's,
    // the notification's go this one way; Undo runs it on as it was, while nothing else runs.
    let (back_session, back_running) = (session.clone(), running.clone());
    mail::offer_back_quietly(qt, shared, kept.clone(), move |qt, shared| match timelog::unstop_in(&timelog::folder(), &back_session, &back_running) {
        Ok(true) => {
            focus_said(qt, shared);
            crate::calls::timer_changed(&shared.hours);
            show_work(qt, shared);
            String::new()
        }
        Ok(false) => tr().text("undo-too-late", None),
        Err(e) => e,
    });
    show_work(qt, shared);
    kept
}

// Notes.

/// A new note in a folder of the notes ("" for the notes' own folder); returns its path.
pub(crate) fn create_note_in(qt: &QtThread, shared: &Arc<Shared>, folder: &str, title: &str) -> String {
    let Some(root) = load_config().notes_root_path() else { return String::new() };
    let title = if title.trim().is_empty() { tr().text("note-untitled", None) } else { title.to_string() };
    let folder = if folder.trim().is_empty() { notes_folder() } else { folder.to_string() };
    match notes::create(&root, &folder, &title, &notes::new_text(&title, &[], "")) {
        Ok(path) => {
            show_work(qt, shared);
            path
        }
        Err(e) => {
            tell(qt, shared, e);
            String::new()
        }
    }
}

/// A note made from its card (`Sioul::make_note`, on a thread of its own): with no folder,
/// where new notes go, tied to `links_json` as it is made (`create_note`); in a folder of the
/// notes (`create_note_in`), then tied to each, as the window's `linkThings` did. Its path ("" when
/// it was not made: said already by `tell`) and the lines the ties said.
pub(crate) fn make_note(qt: &QtThread, shared: &Arc<Shared>, folder: &str, title: &str, links_json: &str) -> (String, Vec<String>) {
    if folder.is_empty() {
        return (create_note(qt, shared, title, links_json), Vec::new());
    }
    let made = create_note_in(qt, shared, folder, title);
    if made.is_empty() {
        return (made, Vec::new());
    }
    let wanted: Vec<String> = serde_json::from_str(links_json).unwrap_or_default();
    let note = uri_of("note", &made);
    let lines = wanted.iter().map(|to| link(qt, shared, &note, to)).collect();
    (made, lines)
}

/// A new folder in `parent`, said with Undo (the owner's decision of 28
/// December 2026: a folder's act has its Undo, never « the inverse act »),
/// which takes it out again while it holds nothing; returns what went wrong, else "".
pub(crate) fn make_folder(qt: &QtThread, shared: &Arc<Shared>, parent: &str, name: &str) -> String {
    let Some(root) = load_config().notes_root_path() else { return tr().text("error-no-store", None) };
    match notes::make_folder(&root, parent, name) {
        Ok(made) => {
            links_changed(qt, shared);
            let leaf = made.rsplit('/').next().unwrap_or(&made).to_string();
            mail::offer_back(qt, shared, say("tree-folder-made", &[("name", leaf)]), move |qt, shared| {
                // Something put in it since: too late, it stays.
                let back = notes::remove_folder(&root, &made).map_or_else(|_| tr().text("undo-too-late", None), |()| String::new());
                links_changed(qt, shared);
                back
            });
            String::new()
        }
        Err(e) => e,
    }
}

/// A folder's or a note's own name in the notes, its path's last part.
fn leaf_of(path: &str) -> String {
    let path = path.trim_end_matches('/');
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// The folder a folder or a note of the notes is in ("" at the first level):
/// where an Undo puts it back.
fn parent_of(path: &str) -> String {
    path.trim_end_matches('/').rsplit_once('/').map_or(String::new(), |(parent, _)| parent.to_string())
}

/// A folder renamed, its notes with it; everything naming them follows on a thread of its own
/// (`follow_notes`), then it is said with Undo, which gives it its name again the same way;
/// returns {"path"} or {"error"}.
pub(crate) fn rename_folder(qt: &QtThread, shared: &Arc<Shared>, path: &str, name: &str) -> String {
    let new_path = match renamed_folder(qt, shared, path, name) {
        Ok(new_path) => new_path,
        Err(e) => return answer(Err(e)),
    };
    let (was, now) = (leaf_of(path), new_path.clone());
    let said = say("tree-folder-renamed", &[("from", was.clone()), ("to", leaf_of(&new_path))]);
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("notes", move || {
        let line = format!("{said} {}", follow_notes(&qt, &shared)).trim_end().to_string();
        mail::offer_back(&qt, &shared, line, move |qt, shared| renamed_folder(qt, shared, &now, &was).map_or_else(|e| e, |_| follow_notes(qt, shared)));
    });
    serde_json::json!({ "path": new_path }).to_string()
}

/// `rename_folder`'s work but what follows its notes (`follow_notes`): the folder's new path, or what went wrong.
fn renamed_folder(qt: &QtThread, shared: &Arc<Shared>, path: &str, name: &str) -> Result<String, String> {
    let loaded = loaded(shared);
    let vault = loaded.vault.as_deref().ok_or_else(|| tr().text("error-no-store", None))?;
    let (new_path, _) = notes_moving(&vault.root, |before| notes::with_lock(|| notes::rename_folder_telling(vault, path, name, before)))?;
    crate::plainsync::moved(&vault.root.join(path), &vault.root.join(&new_path));
    links_changed(qt, shared);
    Ok(new_path)
}

/// What a folder of notes holds, for the one question before it goes
/// (`ask("note-folder-holds")`, off the window's thread): JSON {notes,
/// files, folders}, or {error}.
pub(crate) fn note_folder_holds(path: &str) -> String {
    let Some(root) = load_config().notes_root_path() else { return serde_json::json!({ "error": tr().text("error-no-store", None) }).to_string() };
    match notes::folder_holds(&root, path) {
        Ok(holds) => serde_json::to_string(&holds).unwrap_or_default(),
        Err(e) => serde_json::json!({ "error": e }).to_string(),
    }
}

/// A folder of notes deleted, on a thread of its own (question 22 of the
/// views' redesign, 22 December 2026): an empty one at once, one that holds
/// something (asked once in the window) with what it holds, each file to the
/// vault's trash as a note deleted alone goes (`notes::trash_folder`, the
/// plain files' server told of each); said with Undo, which puts all back.
pub(crate) fn remove_folder(qt: &QtThread, shared: &Arc<Shared>, path: &str) {
    let (qt, shared, path) = (qt.clone(), Arc::clone(shared), path.to_string());
    crate::spawn_named("notes", move || {
        let Some(root) = load_config().notes_root_path() else {
            tell(&qt, &shared, tr().text("error-no-store", None));
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        let said = say("tree-folder-deleted", &[("name", name.clone())]);
        if notes::remove_folder(&root, &path).is_ok() {
            links_changed(&qt, &shared);
            let (root, folder) = (root.clone(), path.clone());
            mail::offer_back(&qt, &shared, said, move |qt, shared| {
                let back = notes::make_folder(&root, &parent_of(&folder), &leaf_of(&folder)).err().unwrap_or_default();
                links_changed(qt, shared);
                back
            });
            return;
        }
        match notes::trash_folder(&root, &path) {
            Ok(trashed) => {
                // Taken out by Sioul: out of your server's plain files too, at the next step (`plainsync`).
                for (_, file) in &trashed.files {
                    crate::plainsync::deleted(&root.join(file));
                }
                links_changed(&qt, &shared);
                show_work(&qt, &shared);
                let root = root.clone();
                mail::offer_back(&qt, &shared, said, move |qt, shared| {
                    let back = notes::untrash_folder(&root, &trashed).err().unwrap_or_default();
                    links_changed(qt, shared);
                    show_work(qt, shared);
                    back
                });
            }
            // Stopped, everything put back (`trash_folder`, all or nothing): said, nothing to undo; what
            // could not come back (a sync took its place in that moment) named apart (review-3 N3).
            Err(kept) => {
                let line = say("tree-folder-kept", &[("name", name), ("why", kept.why)]);
                let line = if kept.left.is_empty() { line } else { format!("{line} {}", say("tree-folder-left-in-trash", &[("what", kept.left.join(", "))])) };
                tell(&qt, &shared, line)
            }
        }
    });
}

/// A folder of notes moved into another (`parent`, "" for the first level),
/// or a note moved into a folder, from the tree, on a thread of its own:
/// what names its notes follows (`notes::move_folder`, `notes::move_note`),
/// the tasks and ties naming them too (`follow_notes`), the plain files'
/// server told (`plainsync`); said in the status line.
pub(crate) fn move_in_notes(qt: &QtThread, shared: &Arc<Shared>, path: &str, into: &str, folder: bool) {
    let (qt, shared, path, into) = (qt.clone(), Arc::clone(shared), path.to_string(), into.to_string());
    crate::spawn_named("notes", move || match moved_in_notes(&qt, &shared, &path, &into, folder) {
        // Said with Undo, which moves it back where it was, the same way.
        Ok((said, now)) => {
            let back_into = parent_of(&path);
            mail::offer_back(&qt, &shared, said, move |qt, shared| moved_in_notes(qt, shared, &now, &back_into, folder).err().unwrap_or_default());
        }
        Err(e) => tell(&qt, &shared, e),
    });
}

/// `move_in_notes`' work: the sentence it says and the path it now has, or what went wrong.
pub(crate) fn moved_in_notes(qt: &QtThread, shared: &Arc<Shared>, path: &str, into: &str, folder: bool) -> Result<(String, String), String> {
    let loaded = loaded(shared);
    let vault = loaded.vault.as_deref().ok_or_else(|| tr().text("error-no-store", None))?;
    let now = notes_moving(&vault.root, |before| {
        notes::with_lock(|| if folder { notes::move_folder_telling(vault, path, into, before).map(|(now, _)| now) } else { notes::move_note_telling(vault, path, into, before).map(|(now, _)| now) })
    })?;
    crate::plainsync::moved(&vault.root.join(path), &vault.root.join(&now));
    let left = follow_notes(qt, shared);
    let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or(path).to_string();
    let said = if folder { say("tree-folder-moved", &[("name", name)]) } else { say("note-moved", &[("title", notes::text_stem(&name).to_string())]) };
    Ok((format!("{said} {left}").trim_end().to_string(), now))
}

/// How a page was left: a column folded, a section open.
pub(crate) fn view_flag(shared: &Shared, name: &str) -> bool {
    shared.work.lock().ok().and_then(|state| state.flags.get(name).copied()).unwrap_or(false)
}

/// A number kept of how a page was left (`WorkState::numbers`); 0 when none, or not a finite number.
pub(crate) fn view_number(shared: &Shared, name: &str) -> f64 {
    shared.work.lock().ok().and_then(|state| state.numbers.get(name).copied()).filter(|n| n.is_finite()).unwrap_or(0.0)
}

/// A number kept, written by the view's writer when it changed
/// (`viewstate`, within a second); 0 or a value that is no finite number forgets it.
pub(crate) fn set_view_number(shared: &Shared, name: &str, value: f64) {
    let kept = shared.work.lock().ok().and_then(|mut state| {
        let changed = if value.is_finite() && value != 0.0 { state.numbers.insert(name.to_string(), value) != Some(value) } else { state.numbers.remove(name).is_some() };
        changed.then(|| shared.view_writer.copy(&state))
    });
    shared.view_writer.keep(kept);
}

/// A word kept of how a page was left (`WorkState::texts`); "" when none.
pub(crate) fn view_text(shared: &Shared, name: &str) -> String {
    shared.work.lock().ok().and_then(|state| state.texts.get(name).cloned()).unwrap_or_default()
}

/// A word kept, written by the view's writer when it changed (`viewstate`,
/// within a second); "" forgets it.
pub(crate) fn set_view_text(shared: &Shared, name: &str, value: &str) {
    let kept = shared.work.lock().ok().and_then(|mut state| {
        let changed = if value.is_empty() { state.texts.remove(name).is_some() } else { state.texts.insert(name.to_string(), value.to_string()).as_deref() != Some(value) };
        changed.then(|| shared.view_writer.copy(&state))
    });
    shared.view_writer.keep(kept);
}

/// The address book the last card made in the form on this device went into ("account/id"; "" none).
pub(crate) fn contact_book(shared: &Shared) -> String {
    shared.work.lock().map(|state| state.contact_book.clone()).unwrap_or_default()
}

/// A card made in the form went into `place`: kept for the next one, written when it changes (`viewstate`).
pub(crate) fn keep_contact_book(shared: &Shared, place: &str) {
    let kept = shared.work.lock().ok().and_then(|mut state| {
        (state.contact_book != place).then(|| {
            state.contact_book = place.to_string();
            shared.view_writer.copy(&state)
        })
    });
    shared.view_writer.keep(kept);
}

/// A flag of how a page was left, kept; written by the view's writer (`viewstate`, within a second).
pub(crate) fn set_view_flag(shared: &Shared, name: &str, value: bool) {
    let kept = shared.work.lock().ok().map(|mut state| {
        state.flags.insert(name.to_string(), value);
        shared.view_writer.copy(&state)
    });
    shared.view_writer.keep(kept);
}

/// One note: its text, its blocks as read (HTML), its tags and checkboxes,
/// its outline, and what is tied to it, as JSON.
pub(crate) fn note(shared: &Shared, path: &str) -> String {
    let loaded = loaded(shared);
    let Some(vault) = loaded.vault.as_deref() else { return String::new() };
    let Some(file) = vault.file(path) else { return String::new() };
    // A picture, a PDF, a sound: shown or played here, tied like any note.
    if let Some(media) = vault.note(path).filter(|n| n.kind != notes::NoteKind::Text) {
        let related = taskview::related_views(tr(), &loaded.world().related(&notes::uri_of(path)));
        return serde_json::json!({
            "path": path,
            "title": media.title,
            "kind": media.kind,
            "file": file.display().to_string(),
            "url": crate::backend::file_url(&file),
            "text": "",
            "blocks": [],
            "tags": [],
            "checkboxes": [],
            "outline": [],
            "related": related,
        })
        .to_string();
    }
    let Ok(text) = crate::files::read_to_string(&file) else { return String::new() };
    let note = notes::read(path, &text);
    // Read as a list of its blocks, each heading of its outline to its block (`notesview::shown`).
    let (blocks, outline) = crate::notesview::shown(vault, &note, &text);
    let related = taskview::related_views(tr(), &loaded.world().related(&notes::uri_of(path)));
    serde_json::json!({
        "path": path,
        "title": note.title,
        "text": text,
        "blocks": crate::notesview::blocks_json(blocks),
        "tags": note.tags,
        "checkboxes": note.checkboxes,
        "outline": outline,
        "related": related,
        "file": file.display().to_string(),
        "stamp": text_stamp(&text),
        "kind": notes::NoteKind::Text,
        // Pictures written the usual Markdown way, relative to the note, are found from its folder.
        "base": file.parent().map(|p| format!("{}/", crate::backend::file_url(p))).unwrap_or_default(),
    })
    .to_string()
}

/// Saves a note's text; returns what went wrong, else "".
pub(crate) fn save_note(qt: &QtThread, shared: &Arc<Shared>, path: &str, text: &str, stamp: &str) -> String {
    let answer = |problem: String, path: &str, kept: String| serde_json::json!({ "problem": problem, "stamp": text_stamp(text), "path": path, "kept": kept }).to_string();
    let Some(root) = load_config().notes_root_path() else { return answer(tr().text("error-no-store", None), path, String::new()) };
    // Looked at and written with the notes' lock held: an agent tying
    // something into this note meanwhile is seen here, never written over.
    let written = notes::with_lock(|| {
        // Changed since it was opened (another device through the sharing, a sync
        // app, another editor, an agent): that version keeps the name, this one goes beside it.
        let changed = notes::normalize(path)
            .and_then(|relative| crate::files::read_to_string(root.join(relative)).ok())
            .is_some_and(|current| !stamp.is_empty() && text_stamp(&current) != stamp && current != text);
        let target = if changed { conflict_path(&root, path) } else { path.to_string() };
        notes::write(&root, &target, text).map(|_| (target, changed))
    });
    match written {
        Ok((beside, true)) => {
            show_work(qt, shared);
            answer(String::new(), &beside, say("note-changed-elsewhere", &[("path", beside.clone())]))
        }
        Ok(_) => {
            show_work(qt, shared);
            answer(String::new(), path, String::new())
        }
        Err(e) => answer(e, path, String::new()),
    }
}

/// A box of a note's checklist ticked while the note is read (the Notes
/// page, `compose::note_blocks`): `state` "toggle", "done", "open" or
/// "skipped" on the item at `line` of the file (`notes::tick`, through
/// `checklist::ticked`, the same writer as a task's checklist and the agents'
/// `check_item`: one character changed, the rest of the file byte for byte),
/// written whole (`notes::write_whole`) under the notes' lock, said with
/// Undo (`notes::untick`, only while the file is as the tick left it). The file changed since the note was shown (`stamp`:
/// another app, the sharing, an agent): nothing written, said calmly, and the
/// page reads the note again. Returns {"problem", "stamp"}.
pub(crate) fn tick_note(qt: &QtThread, shared: &Arc<Shared>, path: &str, line: usize, state: &str, stamp: &str) -> String {
    use sioul_core::checklist::{Mark, toggled};
    let answer = |problem: String, stamp: String| serde_json::json!({ "problem": problem, "stamp": stamp }).to_string();
    let changed = || tr().text("note-tick-changed", None);
    let Some(root) = load_config().notes_root_path() else { return answer(tr().text("error-no-store", None), String::new()) };
    let wanted = if state == "toggle" { None } else { Some(Mark::parse(state)) };
    if wanted == Some(None) {
        return answer(changed(), String::new());
    }
    let state_dir = sioul_core::config::state_dir();
    let mark = |was: Mark| wanted.flatten().unwrap_or_else(|| toggled(was));
    match notes::tick(&state_dir, &root, path, line, mark, |current| !stamp.is_empty() && text_stamp(current) == stamp) {
        Ok((before, after)) => {
            show_work(qt, shared);
            let Some(item) = sioul_core::checklist::items(&after).into_iter().find(|i| i.line == line) else { return answer(String::new(), text_stamp(&after)) };
            let word = match item.mark {
                Mark::Done => "note-ticked-done",
                Mark::Skipped => "note-ticked-skipped",
                Mark::Open => "note-ticked-open",
            };
            let stamp = text_stamp(&after);
            let path = path.to_string();
            mail::offer_back(qt, shared, say(word, &[("item", item.text)]), move |qt, shared| {
                // Put back only while the note is as the tick left it: a change since is never undone.
                let back = match notes::untick(&state_dir, &root, &path, &before, &after) {
                    Ok(()) => String::new(),
                    Err(notes::TickRefused::Changed) => tr().text("undo-too-late", None),
                    Err(notes::TickRefused::Failed(e)) => e,
                };
                show_work(qt, shared);
                back
            });
            answer(String::new(), stamp)
        }
        Err(notes::TickRefused::Changed) => answer(changed(), String::new()),
        Err(notes::TickRefused::Failed(e)) => answer(e, String::new()),
    }
}

/// The stamp of a text note's file as it is now (`text_stamp`, the note's
/// "stamp"), "" when it is no text note or does not read: the Notes page
/// reads the note open again only when its own file changed, never at each
/// change elsewhere in the folder. Its file only: nothing else is read.
pub(crate) fn note_stamp(path: &str) -> String {
    let Some(root) = load_config().notes_root_path() else { return String::new() };
    let Some(relative) = notes::normalize(path).filter(|p| notes::kind_of_file(p) == Some(notes::NoteKind::Text)) else { return String::new() };
    crate::files::read_to_string(root.join(relative)).map(|text| text_stamp(&text)).unwrap_or_default()
}

/// A fingerprint of a note's text as it was read, given back when it is saved.
pub(crate) fn text_stamp(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// A free name beside a note for a version of it that lost the race:
/// "Plan (conflict 2026-10-05 21.50).md", named as the sharing names its
/// copies, the same whatever the language (`share::conflict_name`).
fn conflict_path(root: &Path, path: &str) -> String {
    let (folder, name) = path.rsplit_once('/').map_or(("", path), |(folder, name)| (folder, name));
    let stem = notes::text_stem(name);
    // Its own extension kept: a Nextcloud Notes ".txt" stays one.
    let extension = &name[stem.len()..];
    let named = sioul_sync::share::conflict_name(stem, sioul_core::zone::now().timestamp().as_millisecond());
    let join = |file: String| if folder.is_empty() { file } else { format!("{folder}/{file}") };
    let mut candidate = join(format!("{named}{extension}"));
    let mut n = 2;
    while root.join(&candidate).present() {
        candidate = join(format!("{named} {n}{extension}"));
        n += 1;
    }
    candidate
}

/// The folder new notes go into, in the notes folder: yours, else "notes".
pub(crate) fn notes_folder() -> String {
    load_config().notes_folder.filter(|f| !f.trim().is_empty()).unwrap_or_else(|| NOTES_FOLDER.to_string())
}

/// Where a new audio memo is recorded: `<notes>/memos/2026-10-03 18.40.ogg`, as
/// a file URL, its folder made; "" without a notes folder.
pub(crate) fn memo_url() -> String {
    let Some(root) = load_config().notes_root_path() else { return String::new() };
    let folder = root.join(notes_folder()).join("memos");
    if crate::files::create_dir_all(&folder).is_err() {
        return String::new();
    }
    let stamp = Zoned::now().strftime("%Y-%m-%d %H.%M").to_string();
    let mut file = folder.join(format!("{stamp}.ogg"));
    let mut n = 2;
    while file.present() {
        file = folder.join(format!("{stamp} {n}.ogg"));
        n += 1;
    }
    // A notes folder sealed (placed inside Sioul's folders): Qt records by the
    // path, which the disk does not hold; the memo is recorded in clear beside
    // (`memos_recording`, in clear by rule, outside the cache that is emptied),
    // then sealed into its place when it ends (`memo_settled`), or at the next
    // start when Sioul stopped meanwhile (`settle_memos_left`): never lost
    // (review-finish F6, G8).
    if crate::files::is_sealed(&file) {
        let beside = memos_recording();
        if crate::files::DirBuilder::new().recursive(true).mode(0o700).create(&beside).is_err() {
            return String::new();
        }
        let recorded = beside.join(file.file_name().unwrap_or_default());
        MEMOS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((recorded.clone(), file));
        return crate::backend::file_url(&recorded);
    }
    crate::backend::file_url(&file)
}

/// Memos recorded in clear beside a sealed notes folder, with their places there.
static MEMOS: std::sync::Mutex<Vec<(std::path::PathBuf, std::path::PathBuf)>> = std::sync::Mutex::new(Vec::new());

/// Where a memo is recorded while the notes folder is sealed: Sioul's data
/// folder, `memos-recording/`, in clear by rule (`files::stays_plain`), never
/// in the cache, which is emptied.
fn memos_recording() -> std::path::PathBuf {
    sioul_core::config::data_dir().join("memos-recording")
}

/// Memos a Sioul stopped while recording (or while sealing them) left in
/// clear beside the notes: sealed into the notes' memos folder now, under
/// the first free name; one that cannot be stays where it is, said.
pub(crate) fn settle_memos_left() {
    let folder = memos_recording();
    let Ok(entries) = crate::files::read_dir(&folder) else { return };
    let Some(root) = load_config().notes_root_path() else { return };
    let memos = root.join(notes_folder()).join("memos");
    for entry in entries.flatten() {
        let beside = entry.path();
        if !beside.present_file() {
            continue;
        }
        let name = beside.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let extension = beside.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "ogg".to_string());
        let mut place = memos.join(format!("{name}.{extension}"));
        let mut n = 2;
        while place.present() {
            place = memos.join(format!("{name} {n}.{extension}"));
            n += 1;
        }
        if let Err(e) = crate::files::create_dir_all(&memos).and_then(|()| crate::files::rename(&beside, &place)) {
            eprintln!("Sioul: a memo stays where it was recorded ({}): {e}", sioul_core::logline::file(&beside));
        }
    }
    let _ = crate::files::remove_dir(&folder);
}

/// A memo recorded: sealed into its place in the notes when it was recorded
/// beside; its URL, or the one it was recorded at when that fails (kept, never removed).
pub(crate) fn memo_settled(url: &str) -> String {
    let recorded = crate::backend::local_path(url);
    let mut memos = MEMOS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(at) = memos.iter().position(|(beside, _)| *beside == recorded) else { return url.to_string() };
    let (beside, place) = memos.remove(at);
    match crate::files::rename(&beside, &place) {
        Ok(()) => crate::backend::file_url(&place),
        Err(e) => {
            eprintln!("Sioul: a memo stays where it was recorded: {e}");
            url.to_string()
        }
    }
}

/// Your recordings to rest by: the sounds in the folder of the notes chosen
/// in the pause's settings (`[pause] sounds`), else in a folder named
/// `sounds` (its names in the languages in use: `words.tasks.sounds_folders`),
/// as JSON [{"title", "url"}].
pub(crate) fn calm_sounds(shared: &Shared) -> String {
    let loaded = loaded(shared);
    let Some(vault) = loaded.vault.as_deref() else { return "[]".into() };
    let names = sioul_core::words::current().tasks.sounds_folders.clone();
    let pause = load_config().pause;
    let rows: Vec<serde_json::Value> = vault
        .notes
        .iter()
        .filter(|n| n.kind == notes::NoteKind::Audio && pause.holds_sound(n.folder(), &names))
        .map(|n| serde_json::json!({ "title": n.title, "url": crate::backend::file_url(&vault.root.join(&n.path)) }))
        .collect();
    crate::backend::json(&rows)
}

/// The vault path of a file URL in the notes folder: what opens a memo once recorded.
pub(crate) fn note_path_of(url: &str) -> String {
    let Some(root) = load_config().notes_root_path() else { return String::new() };
    let file = crate::backend::local_path(url);
    file.strip_prefix(&root).map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")).unwrap_or_default()
}

/// A new note in the notes folder, its front matter linking `links`; returns its path, or "".
fn new_note(title: &str, front: &[(&str, Vec<String>)], body: &str) -> Result<String, String> {
    let root = load_config().notes_root_path().ok_or_else(|| tr().text("error-no-store", None))?;
    notes::create(&root, &notes_folder(), title, &notes::new_text(title, front, body))
}

pub(crate) fn create_note(qt: &QtThread, shared: &Arc<Shared>, title: &str, links_json: &str) -> String {
    let wanted: Vec<String> = serde_json::from_str(links_json).unwrap_or_default();
    let title = if title.trim().is_empty() { tr().text("note-untitled", None) } else { title.to_string() };
    match new_note(&title, &[("links", wanted)], "") {
        Ok(path) => {
            show_work(qt, shared);
            path
        }
        Err(e) => {
            tell(qt, shared, e);
            String::new()
        }
    }
}

// Links.

/// What a thing is tied to, both ways, as JSON: from every tie Sioul knows
/// once the tie index of this reading is made (`ties_made`), else from the
/// ties the things hold, as before, while it is made; `told` once it is made,
/// for the list to ask again (the window's `ties_read`).
pub(crate) fn related(shared: &Arc<Shared>, uri: &str, told: impl FnOnce() + Send + 'static) -> String {
    let loaded = loaded(shared);
    let rows = match ties_made(shared, &loaded, told) {
        Some(built) => built.world(&loaded).related(uri),
        None => loaded.world().related(uri),
    };
    crate::backend::json(&taskview::related_views(tr(), &rows))
}

/// The tie index of this reading (`Shared::ties`) when it is made; else made
/// by the ties' job, never on the window's thread, for the next ask, and
/// `told` once it is: what asked got the ties the things hold alone (without
/// the papers', the money's, the letters' own), and nothing else would ask
/// again. Every list of ties on screen asks at once when a reading changes
/// (each card's, each row's): one run makes the index of the newest reading
/// for all of them, and one word tells them all (`make_ties`).
fn ties_made(shared: &Arc<Shared>, loaded: &Arc<Loaded>, told: impl FnOnce() + Send + 'static) -> Option<Arc<sioul_core::ties::Built>> {
    if let Some(made) = kept_ties(shared, loaded) {
        return Some(made);
    }
    // Every asker's word is the same, the lists' `ties_read` (each list asks again): one is kept.
    if let Ok(mut waiting) = shared.ties_told.lock()
        && waiting.is_none()
    {
        let word: Box<dyn FnOnce() + Send> = Box::new(told);
        *waiting = Some(word);
    }
    make_ties(shared);
    None
}

/// The ties' job (`backend::coalesced`): the tie index of the newest reading
/// made (`made_ties`), however many lists asked meanwhile, then the word
/// waiting told, once, whether this run or an earlier one made it: an ask
/// that came while a run was ending is never left without its word.
pub(crate) fn make_ties(shared: &Arc<Shared>) {
    crate::backend::coalesced(shared, "ties", |s| &s.ties_job, |shared| {
        let newest = loaded(shared);
        let _ = made_ties(shared, &newest);
        let told = shared.ties_told.lock().ok().and_then(|mut waiting| waiting.take());
        if let Some(told) = told {
            told();
        }
    });
}

/// The tie index kept for this very reading, if any.
fn kept_ties(shared: &Shared, loaded: &Arc<Loaded>) -> Option<Arc<sioul_core::ties::Built>> {
    let kept = shared.ties.lock().ok()?;
    kept.as_ref().filter(|(of, _)| of.upgrade().is_some_and(|of| Arc::ptr_eq(&of, loaded))).map(|(_, built)| Arc::clone(built))
}

/// The tie index of this reading, made here if it was not, then kept beside
/// it; and whether it was made by this call. The kept reading's own
/// (`sioul_core::kept::Kept::ties`): updated from what changed since the
/// index was last made, made whole the first time or for another reading;
/// its cost said once as a `sioul-perf` line (counts and times only). One
/// at a time: a second ask waits for the first's index, under the kept
/// reading's lock, which the window's own thread never takes.
fn made_ties(shared: &Shared, loaded: &Arc<Loaded>) -> (Arc<sioul_core::ties::Built>, bool) {
    if let Some(made) = kept_ties(shared, loaded) {
        return (made, false);
    }
    // With the phones' texts of the last days, and every text something is tied to, which only the
    // window can open (`texts::tie_sources`), and what was said since the reading was made (a store
    // the index alone reads: the persons, the papers).
    let tied: BTreeSet<String> = loaded.world().edges().into_iter().flat_map(|e| [e.from, e.to]).filter(|a| links::kind_of(a) == LinkKind::Text).collect();
    let (config, texts) = (load_config(), crate::texts::tie_sources(&tied));
    let told = shared.told.lock().map(|told| told.clone()).unwrap_or_default();
    let mut kept = shared.kept.lock().unwrap_or_else(|poisoned| {
        let mut kept = poisoned.into_inner();
        *kept = sioul_core::kept::Kept::new();
        kept
    });
    // Made by another ask while this one waited.
    if let Some(made) = kept_ties(shared, loaded) {
        return (made, false);
    }
    let (built, made) = kept.ties(&config, loaded, texts, &told);
    drop(kept);
    if made.made {
        eprintln!("{}", made.line(&built));
    }
    if let Ok(mut kept) = shared.ties.lock() {
        *kept = Some((Arc::downgrade(loaded), Arc::clone(&built)));
    }
    (built, true)
}

/// The tie index of this reading, made here when it was not (`made_ties`):
/// off the window's thread alone.
pub(crate) fn ties_now(shared: &Shared, loaded: &Arc<Loaded>) -> Arc<sioul_core::ties::Built> {
    made_ties(shared, loaded).0
}

/// The chain of ties from `uri` (`chain::walk`) with the things whose "+"
/// was pressed, made on a worker thread and brought to the window by
/// `chain_ready`; a phone's bounds or a computer's.
pub(crate) fn ask_chain(qt: &QtThread, shared: &Arc<Shared>, uri: String, asked: String, phone: bool) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("work", move || {
        // The things whose "+" was pressed, as the window gives them back with the answer.
        let opened: Vec<String> = serde_json::from_str(&asked).unwrap_or_default();
        let began = std::time::Instant::now();
        let loaded = loaded(&shared);
        let (built, made_now) = made_ties(&shared, &loaded);
        // The cards' lists got the ties the things hold alone while it was not made: they ask again.
        if made_now {
            let _ = qt.queue(|mut sioul| sioul.as_mut().ties_read());
        }
        let world = built.world(&loaded);
        let weights = if phone { sioul_core::chain::Weights::phone() } else { sioul_core::chain::Weights::computer() };
        let now = sioul_core::zone::now().timestamp().as_second();
        let view = sioul_core::chain::walk(&world, &built.index, &built.gates, &uri, &opened, &weights, tr(), now);
        eprintln!("sioul-perf: chain of {} things in {} ms", view.things.len(), began.elapsed().as_millis());
        let json = crate::backend::json(&view);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().chain_ready(QString::from(&uri), QString::from(&asked), QString::from(&json)));
    });
}

/// The appointments `query` finds (`search_things`' "occurrence" rows: a
/// repeating one by its times to come, each its agenda), on a thread of its
/// own, said back with the words asked (`appointments_found`): the window's
/// thread never reads the configuration nor builds the ties' index for them.
pub(crate) fn ask_appointments(qt: &QtThread, shared: &Arc<Shared>, query: String, from: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("work", move || {
        let json = if query.trim().is_empty() { "[]".to_string() } else { search_things(&shared, &query, "occurrence", &from) };
        let _ = qt.queue(move |mut sioul| sioul.as_mut().appointments_found(QString::from(&query), QString::from(&json)));
    });
}

/// What a link written in `source` leads to, as one row of the Related panel
/// (`links::World::link_target`): a `mid:` however spelled.
pub(crate) fn link_target(shared: &Shared, source: &str, href: &str) -> String {
    let loaded = loaded(shared);
    let target = loaded.world().link_target(source, href);
    // Not found in a reading older than the last change, or before the first: not read yet, which
    // is not "gone" (`ThingOpener.whole` asks again).
    if !target.found && source.is_empty() && sioul_core::sealed::on_window_thread() && shared.loaded.lock().is_ok_and(|l| l.is_none()) {
        return "null".to_string();
    }
    taskview::related_views(tr(), std::slice::from_ref(&target)).into_iter().next().map_or_else(|| "null".to_string(), |view| crate::backend::json(&view))
}

/// Something changed on disk (a project, time noted, an invoice): read again.
pub(crate) fn refresh(qt: &QtThread, shared: &Arc<Shared>) {
    links_changed(qt, shared);
}

/// What the links read is read again at the next question, and the open
/// pages are told to ask: a tie made or undone shows at once.
fn links_changed(qt: &QtThread, shared: &Arc<Shared>) {
    if let Ok(mut cache) = shared.loaded.lock() {
        *cache = None;
    }
    show_work(qt, shared);
    let _ = qt.queue(|mut sioul| sioul.as_mut().links_changed());
}

/// Writes what makes or undoes a tie, and has the account of a task or an event send it.
fn rewrite(shared: &Arc<Shared>, change: &links::Rewrite) -> Result<(), String> {
    match change.kind {
        LinkKind::Note => {
            let root = load_config().notes_root_path().ok_or_else(|| tr().text("error-no-store", None))?;
            let path = change.path.strip_prefix(&root).map_err(|_| say("note-outside-notes", &[("path", change.path.display().to_string())]))?;
            notes::write(&root, &path.to_string_lossy().replace('\\', "/"), &change.text).map(|_| ())
        }
        _ => {
            vdir::write_item(&change.path, &change.text)?;
            if let Some(account) = account_of(&change.path) {
                pim::nudge(shared, &account);
            }
            Ok(())
        }
    }
}

/// Ties two things, in the one that can hold the link: a task (its list syncs
/// it to your other devices), an event whose calendar can be written, a note's
/// front matter; else the local file, as a message is never changed. Returns
/// what the line says.
pub(crate) fn link(qt: &QtThread, shared: &Arc<Shared>, from: &str, to: &str) -> String {
    let (said, written) = tie_tried(shared, from, to);
    if written {
        links_changed(qt, shared);
    }
    match said {
        Ok(line) if written && offer_client_untied(qt, shared, from, to, line.clone()) => String::new(),
        said => said.unwrap_or_else(|e| e),
    }
}

/// `link`, where what went wrong is told apart from what went well: Err
/// with its words when the tie could not be written (a new event's held
/// ties, review 8 R8-5); Ok when it was, or was there already.
pub(crate) fn link_checked(qt: &QtThread, shared: &Arc<Shared>, from: &str, to: &str) -> Result<(), String> {
    let (said, written) = tie_tried(shared, from, to);
    if written {
        links_changed(qt, shared);
    }
    said.map(|_| ())
}

/// `link_checked`, a client's tie offered back by Undo (`offer_client_untied`): for what makes
/// one change of several writes (`mail::fold_backs`).
pub(crate) fn link_offered(qt: &QtThread, shared: &Arc<Shared>, from: &str, to: &str) -> Result<(), String> {
    let (said, written) = tie_tried(shared, from, to);
    if written {
        links_changed(qt, shared);
    }
    let line = said?;
    if written {
        offer_client_untied(qt, shared, from, to, line);
    }
    Ok(())
}

/// The client among two things to tie, the other one, and the clients' files when they are open:
/// where their tie is written (`clients::linked`). None for any other two things.
fn client_end(loaded: &Loaded, a: &str, b: &str) -> Option<(Arc<dyn sioul_core::clients::door::Door>, sioul_core::clients::address::Address, String)> {
    let world = loaded.world();
    let (a, b) = (world.canonical(a), world.canonical(b));
    let (client, other) = linked::ends(&a, &b)?;
    Some((sioul_core::clients::door::opened().ok()?, client, other.to_string()))
}

/// Undo offered for the tie just made between a client and a thing, said by `line`; false for any other tie.
fn offer_client_untied(qt: &QtThread, shared: &Arc<Shared>, from: &str, to: &str, line: String) -> bool {
    let Some((_, client, other)) = client_end(&loaded(shared), from, to) else { return false };
    mail::offer_back(qt, shared, line, move |qt, shared| untie_client(qt, shared, &client, &other));
    true
}

/// A client and a thing untied without a word more: what went wrong, "" for nothing.
pub(crate) fn untie_client(qt: &QtThread, shared: &Arc<Shared>, client: &sioul_core::clients::address::Address, other: &str) -> String {
    let undone = sioul_core::clients::door::opened().and_then(|door| linked::untie(door.as_ref(), &loaded(shared), &LocalLinks::default_path(), client, other));
    links_changed(qt, shared);
    undone.err().map(|e| crate::clientsview::words(&e)).unwrap_or_default()
}

/// What a task never holds of its ties, kept apart from it: a client's in the client's file, the
/// others in Sioul's own links.
fn tie_apart(shared: &Arc<Shared>, task: &str, apart: &[String]) -> Result<(), String> {
    let door = sioul_core::clients::door::opened().ok();
    linked::tie_apart(door.as_deref(), &loaded(shared), &LocalLinks::default_path(), task, apart).map_err(|e| crate::clientsview::words(&e))
}

/// `link`'s tie, written without a word to the window: what the line says,
/// and whether a tie was written (or its writing tried, and failed).
#[cfg(test)]
fn tie_written(shared: &Arc<Shared>, from: &str, to: &str) -> (String, bool) {
    let (said, written) = tie_tried(shared, from, to);
    (said.unwrap_or_else(|e| e), written)
}

/// `tie_written`'s work: what the line says (Err when the writing failed), and whether it was tried.
fn tie_tried(shared: &Arc<Shared>, from: &str, to: &str) -> (Result<String, String>, bool) {
    let loaded = loaded(shared);
    let world = loaded.world();
    let (from, to) = (world.canonical(from), world.canonical(to));
    if from.is_empty() || to.is_empty() || from == to {
        return (Ok(String::new()), false);
    }
    // A client's tie is its own file's, whatever the other thing is, so that its page says it.
    if let Some((door, client, other)) = client_end(&loaded, &from, &to) {
        // Named by the tie index when it is made already: this may run on the window's thread.
        let built = kept_ties(shared, &loaded);
        let world = built.as_ref().map_or_else(|| loaded.world(), |b| b.world(&loaded));
        let title = || world.describe(&to).title;
        return match linked::tie(door.as_ref(), &loaded, &world, &client, &other) {
            Ok(true) => (Ok(say("link-made", &[("title", title())])), true),
            Ok(false) => (Ok(say("link-already-tied", &[("title", title())])), false),
            Err(e) => (Err(crate::clientsview::words(&e)), true),
        };
    }
    // Already tied, in any way (a task made from a message holds it as its source): said, nothing written twice.
    if world.related(&from).iter().any(|r| r.uri == to) {
        return (Ok(say("link-already-tied", &[("title", world.describe(&to).title)])), false);
    }
    // Worked out and written with the notes' lock held: the note (or task, or
    // event) is read again then, so a change an agent made meanwhile stays.
    let result = notes::with_lock(|| match loaded.tie(&from, &to, &sioul_core::zone::now()) {
        Some(change) => rewrite(shared, &change),
        None => LocalLinks::add_all(&LocalLinks::default_path(), &[links::Edge { from: from.clone(), to: to.clone(), how: "link".into() }]).map(|_| ()),
    });
    (result.map(|()| say("link-made", &[("title", world.describe(&to).title)])), true)
}

/// Undoes a tie wherever it is written: a task, an event, a note's front
/// matter, the local file. A step, a wait, a guest or a link in a note's text
/// are changed where they are: that is said.
pub(crate) fn unlink(qt: &QtThread, shared: &Arc<Shared>, a: &str, b: &str) -> String {
    let loaded = loaded(shared);
    let world = loaded.world();
    let (a, b) = (world.canonical(a), world.canonical(b));
    if let Some((door, client, other)) = client_end(&loaded, &a, &b) {
        match linked::untie(door.as_ref(), &loaded, &LocalLinks::default_path(), &client, &other) {
            Ok(was) if !was.none() => {
                links_changed(qt, shared);
                let invoices = sioul_core::invoice::all_in(&sioul_core::invoice::folder());
                let still = was.by_record || linked::still_tied(door.as_ref(), &loaded, &invoices, &client, &other).unwrap_or_default();
                let line = if still { format!("{} {}", tr().text("link-undone", None), tr().text("link-client-elsewhere", None)) } else { tr().text("link-undone", None) };
                mail::offer_back(qt, shared, line, move |qt, shared| {
                    let back = sioul_core::clients::door::opened().and_then(|door| linked::put_back(door.as_ref(), &LocalLinks::default_path(), &was));
                    links_changed(qt, shared);
                    back.err().map(|e| crate::clientsview::words(&e)).unwrap_or_default()
                });
                return String::new();
            }
            // Tied by a card, a record, a project or an invoice alone: undone below where it may be, else said.
            Ok(_) => {}
            Err(e) => return crate::clientsview::words(&e),
        }
    }
    let mut undone = false;
    let mut problem = None;
    let kept = loaded.kept_in_meeting(&a, &b);
    // Read again and written with the notes' lock held, as `link` does.
    let rewritten: Result<(), sioul_core::filelock::LockRefused> = notes::with_lock(|| {
        for change in loaded.untie(&a, &b, &sioul_core::zone::now()) {
            match rewrite(shared, &change) {
                Ok(()) => undone = true,
                Err(e) => problem = Some(e),
            }
        }
        Ok(())
    });
    if let Err(refused) = rewritten {
        problem = Some(refused.to_string());
    }
    match LocalLinks::change(&LocalLinks::default_path(), |local| local.untie(&world, &a, &b)) {
        Ok(true) => undone = true,
        Ok(false) => {}
        Err(e) => problem = Some(e),
    }
    // The day it said a client came goes with the tie.
    for (event, card) in [(&a, &b), (&b, &a)] {
        if undone
            && links::kind_of(event) == LinkKind::Event
            && links::kind_of(card) == LinkKind::Contact
            && let sioul_core::clients::door::Opening::Open(door) = sioul_core::clients::door::opening()
            && let Err(e) = sioul_core::clients::came::untied_from_card(door.as_ref(), event, card)
        {
            eprintln!("sioul: clients: the day an appointment untied said stays noted: {e}");
        }
    }
    links_changed(qt, shared);
    if let Some(problem) = problem {
        return problem;
    }
    // Written in a meeting with others, it stays there: its guests would hear of any change.
    if kept {
        return tr().text("link-kept-in-meeting", None);
    }
    if undone {
        return tr().text("link-undone", None);
    }
    // What is left is written elsewhere: said, not changed behind your back.
    if linked::ends(&a, &b).is_some() && kept_ties(shared, &loaded).is_some_and(|built| built.world(&loaded).related(&a).iter().any(|r| r.uri == b)) {
        return tr().text("link-client-elsewhere", None);
    }
    let how = world.related(&a).into_iter().find(|r| r.uri == b).map(|r| r.how).unwrap_or_default();
    tr().text(
        match how.as_str() {
            "waits-for" | "unblocks" | "part-of" | "step" => "link-is-plan",
            "mentions" | "mentioned-by" => "link-in-text",
            "contact" | "involves" => "link-is-guest",
            _ => "link-not-found",
        },
        None,
    )
}

#[derive(Serialize)]
struct Found {
    uri: String,
    kind: LinkKind,
    title: String,
    detail: String,
    when: String,
    key: String,
    /// Already tied to the thing open.
    linked: bool,
    /// Which time of a repeating event (`links::World::search_events`), "" otherwise.
    rid: String,
    /// That time as a screen reader says it: "This one: Tue 10 Nov".
    turn: String,
}

/// How many next times of a repeating event the task form's field offers.
const TURNS_OFFERED: usize = 3;

/// Each calendar, by its folder: its agenda's name, or None for one whose events
/// are not to be found by their titles (a mirror of busy blocks; an agenda for
/// availability only, whose titles you did not ask to see).
fn agenda_names(config: &sioul_core::config::Config) -> BTreeMap<PathBuf, Option<String>> {
    vdir::collections(Kind::Calendars)
        .iter()
        .map(|c| {
            let agenda = sioul_core::agendas::agenda_of(c, config);
            let hidden = sioul_core::agendas::is_mirror(config, &c.account, &c.id) || (agenda.busy() && !agenda.titles);
            // A person's agenda says whose it is.
            let name = if agenda.person.is_empty() || agenda.person == agenda.name { agenda.name } else { format!("{} · {}", agenda.name, agenda.person) };
            (c.dir.clone(), (!hidden).then_some(name))
        })
        .collect()
}

/// Events found (`links::World::found`), each saying its agenda (`agenda_names`), those
/// whose titles are not to be found left out.
fn with_agendas(found: &mut Vec<links::Related>, names: &BTreeMap<PathBuf, Option<String>>) {
    found.retain_mut(|r| {
        if r.kind != LinkKind::Event {
            return true;
        }
        match Path::new(&r.key).parent().and_then(|dir| names.get(dir)) {
            Some(Some(name)) => {
                r.detail = name.clone();
                true
            }
            Some(None) => false,
            None => true,
        }
    });
}

/// Things to tie `from` to: matching `query`, of `kind` ("" for all; "occurrence": events,
/// a repeating one by its next times, for a task to come before), as JSON. Each event says
/// its agenda, a person's too.
pub(crate) fn search_things(shared: &Shared, query: &str, kind: &str, from: &str) -> String {
    let loaded = loaded(shared);
    // Through the tie index of this reading once it is made (the card that offers "Link to…"
    // asked for it, `ties_made`): what it names in stores of their own (papers, letters,
    // bookmarks, supplies, texts…) is found too. Before, only what the reading holds.
    let built = kept_ties(shared, &loaded);
    let world = match &built {
        Some(built) => built.world(&loaded),
        None => loaded.world(),
    };
    let turns = kind == "occurrence";
    // Any kind Sioul ties (`links::object_kinds`), by its id; a project by its old name too.
    let kind = match kind {
        "occurrence" => Some(LinkKind::Event),
        "case" => Some(LinkKind::Project),
        _ => links::object_kinds().find(|k| sioul_core::chain::kind_id(*k) == kind),
    };
    let linked: BTreeSet<String> = world.related(from).into_iter().map(|r| r.uri).collect();
    let mut found = if turns { world.search_events(query, from, 40, TURNS_OFFERED) } else { world.search(query, kind, from, 40) };
    // An archived project is put away: never offered to tie to (the Projects page's search finds it).
    found.retain(|r| !archived_project(&loaded.projects, &r.uri));
    if kind.is_none() || kind == Some(LinkKind::Event) {
        with_agendas(&mut found, &agenda_names(&load_config()));
    }
    let zone = sioul_core::zone::current();
    let this_one = |r: &links::Related| -> String {
        if r.rid.is_empty() {
            return String::new();
        }
        let Some(day) = r.when.and_then(|at| Timestamp::from_second(at).ok()).map(|t| t.to_zoned(zone.clone()).date()) else { return String::new() };
        say("pair-this-one", &[("day", tr().day_short(day))])
    };
    let turn_of: Vec<String> = found.iter().map(this_one).collect();
    let rids: Vec<String> = found.iter().map(|r| r.rid.clone()).collect();
    let rows: Vec<Found> = taskview::related_views(tr(), &found)
        .into_iter()
        .zip(rids.into_iter().zip(turn_of))
        .map(|(r, (rid, turn))| Found { linked: linked.contains(&r.uri), uri: r.uri, kind: r.kind, title: r.title, detail: r.detail, when: r.when, key: r.key, rid, turn })
        .collect();
    crate::backend::json(&rows)
}

/// Whether `uri` names an archived project (`projects::State::Archived`).
pub(crate) fn archived_project(projects: &[sioul_core::projects::Project], uri: &str) -> bool {
    links::kind_of(uri) == LinkKind::Project && projects.iter().any(|p| links::project_uri(&p.id) == uri && p.state() == sioul_core::projects::State::Archived)
}

/// The address of a thing a page knows by its file or id: a message's file
/// ("mail"), a note's path, a task's, an event's or a contact's UID, a bookmark's id.
pub(crate) fn uri_of(kind: &str, id: &str) -> String {
    match kind {
        "mail" => message_card(id).and_then(|(path, card)| message_address(&path, &card)).unwrap_or_default(),
        "note" => notes::uri_of(id),
        "task" => links::task_uri(id),
        "event" => links::event_uri(id),
        "contact" => links::contact_uri(id),
        "project" | "case" => links::project_uri(id),
        "site" => links::site_uri(id),
        "bookmark" => sioul_core::bookmarks::uri(id),
        // The types of the side card, whose « Lier à… » never offers the thing itself.
        "paper" => links::paper_uri(id),
        "supply" => links::supply_uri(id),
        "budget" => links::budget_whole_uri(id),
        "movement" => links::movement_uri(id),
        "contract" => links::contract_uri(id),
        "person" => links::person_uri(id),
        _ => id.to_string(),
    }
}

/// Something new tied to `from`: "task" or "note" (made here), "mail" (a
/// draft). `key` and `start` say which message or which occurrence, when it
/// is one. Returns {"uid"}, {"path"}, {"draft"} or {"error"}.
pub(crate) fn make_linked(qt: &QtThread, shared: &Arc<Shared>, kind: &str, from: &str, key: &str, start: f64) -> String {
    let loaded = loaded(shared);
    let world = loaded.world();
    let from = world.canonical(from);
    let source = world.describe(&from);
    let made = |field: &str, value: String| {
        if value.is_empty() { serde_json::json!({ "error": tr().text("link-not-made", None) }).to_string() } else { serde_json::json!({ field: value }).to_string() }
    };
    match (kind, links::kind_of(&from)) {
        ("task", _) => answer(linked_edit(shared, &from, key, start).and_then(|edit| create(qt, shared, &edit, ""))),
        ("note", LinkKind::Mail) => made("path", note_from_mail(qt, shared, key)),
        ("note", LinkKind::Event) => made("path", note_from_event(qt, shared, key, start)),
        ("note", LinkKind::Text) => made("path", note_from_text(qt, shared, &from)),
        ("note", _) => made("path", create_note(qt, shared, &source.title, &serde_json::json!([from]).to_string())),
        ("mail", LinkKind::Task) => made("draft", draft_for_task(qt, shared, &links::id_of(&from))),
        ("mail", LinkKind::Note) => made("draft", mail_note(qt, shared, &notes::path_of(&from).unwrap_or_default())),
        ("mail", _) => made("draft", draft_about(qt, shared, &loaded, &from)),
        _ => made("", String::new()),
    }
}

// Add… on every card (sioul_core::adding: one table, read here).

/// The thing a card's Add… is opened on, as the window gives it
/// ({uri, kind, key, title, start, name, address}).
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct AddSource {
    uri: String,
    kind: String,
    key: String,
    title: String,
    name: String,
    address: String,
}

/// The source as given, its kind (by its address; by the kind given when it has none).
fn add_source(source: &str) -> (AddSource, LinkKind) {
    let source: AddSource = serde_json::from_str(source).unwrap_or_default();
    let kind = if source.uri.is_empty() { links::object_kinds().find(|k| sioul_core::chain::kind_id(*k) == source.kind).unwrap_or(LinkKind::Other) } else { links::kind_of(&source.uri) };
    (source, kind)
}

/// What the table asks of the thing open (`adding::Facts`): a message's
/// sender, known or not, its attachments; a contact's mail address.
fn add_facts(shared: &Shared, source: &AddSource, kind: LinkKind) -> sioul_core::adding::Facts {
    let mut facts = sioul_core::adding::Facts::default();
    match kind {
        LinkKind::Mail => {
            if let Some((_, card)) = message_card(&source.key) {
                let loaded = loaded(shared);
                let sender = card.from_address.as_deref().map(str::trim).unwrap_or_default();
                facts.sender = !sender.is_empty();
                facts.sender_known = facts.sender && contacts::by_address(&loaded.contacts, sender).is_some();
                facts.attachment = !card.attachments.is_empty();
            }
        }
        LinkKind::Contact => facts.address = add_contact(shared, &source.uri).is_some_and(|(_, address)| !address.is_empty()),
        // A text from (or to) one whole number, and whether a card of yours has it.
        LinkKind::Text => {
            if let Some(o) = crate::texts::object(&source.uri) {
                facts.number = !o.number.is_empty();
                facts.number_known = !o.card.is_empty();
            }
        }
        _ => {}
    }
    facts
}

/// A contact by its address: its name and its first mail address ("" for none).
fn add_contact(shared: &Shared, uri: &str) -> Option<(String, String)> {
    let loaded = loaded(shared);
    let uid = links::id_of(uri);
    let contact = loaded.contacts.iter().find(|c| c.uid == uid)?;
    let address = contact.emails.iter().map(|e| e.value.trim()).find(|e| !e.is_empty()).unwrap_or_default().to_string();
    Some((contact.name.clone(), address))
}

#[derive(Serialize)]
struct AddOffer {
    kind: &'static str,
    uses: sioul_core::adding::Uses,
    words: String,
}

/// What Add… offers on `source` (the card's thing, JSON), in the menu's
/// order: the table's entries (`adding::offers`), each with its words.
/// JSON [{kind, uses, words}].
pub(crate) fn add_offers(shared: &Shared, source: &str) -> String {
    let (source, kind) = add_source(source);
    if source.uri.is_empty() && kind == LinkKind::Other {
        return "[]".to_string();
    }
    let facts = add_facts(shared, &source, kind);
    let offers: Vec<AddOffer> = offered_here(sioul_core::adding::offers(kind, &facts), ON_A_PHONE, keeps_bookmarks()).into_iter().map(|o| AddOffer { kind: o.kind, uses: o.uses, words: tr().text(&o.words, None) }).collect();
    crate::backend::json(&offers)
}

/// Whether this build is a phone's (Android).
pub(crate) const ON_A_PHONE: bool = cfg!(target_os = "android");

/// Whether this device can keep bookmarks: a computer always; a phone once its files are sealed,
/// since bookmarks live in the store alone (one made without it would show nowhere: review 51–53
/// R5153-11). A store there that is not open yet counts: it only waits.
pub(crate) fn keeps_bookmarks() -> bool {
    !ON_A_PHONE || !matches!(sioul_core::clients::door::opening(), sioul_core::clients::door::Opening::NoStore)
}

/// The kinds a device can't make, never offered there (Add…, « Nouveau… »): a phone without a
/// store, no bookmark (`keeps_bookmarks`); a phone with one, none from a file (what its file
/// chooser gives is not a path the store can read).
pub(crate) fn kinds_without_a_page(phone: bool, bookmarks: bool) -> &'static [&'static str] {
    match (phone, bookmarks) {
        (false, _) => &[],
        (true, false) => &["bookmark"],
        (true, true) => &["bookmark-file"],
    }
}

/// Add…'s offers that this device can show once made (`kinds_without_a_page`).
fn offered_here(offers: Vec<sioul_core::adding::Offer>, phone: bool, bookmarks: bool) -> Vec<sioul_core::adding::Offer> {
    offers.into_iter().filter(|o| !kinds_without_a_page(phone, bookmarks).contains(&o.kind)).collect()
}

/// What a new thing starts with (`add_fill`): the table's answer for the
/// pair, then what the thing open gives for it. Fields the pair does not
/// use stay empty.
#[derive(Serialize, Default)]
struct AddFill {
    kind: String,
    /// What the table says it is made from; none when the pair is never made.
    uses: Option<sioul_core::adding::Uses>,
    /// The address of the thing open: the new thing is tied to it once made.
    tie: String,
    /// The thing open's title (a message's subject), for the new thing's title.
    title: String,
    /// Someone's name and mail address: a sender, a contact.
    name: String,
    address: String,
    /// A letter's recipient, when a card has their mail address: its address, and the card's first postal address.
    contact: String,
    postal: String,
    /// Which attachment of the message (its place), -1 for none.
    attachment: i32,
    /// A task's estimate, in minutes.
    minutes: u32,
    /// A project's id; a task's UID.
    project: String,
    task: String,
    /// The client to bill: a client's address, a mail address.
    client: String,
    /// A text's other person's number, as it is shown ("01 99 00 12 34").
    number: String,
    /// A new contact's card made from a message's sender or a text's number, filled with the
    /// name and that address or number (`sendercard::new_card`); null for any other pair.
    card: serde_json::Value,
}

/// What a new `kind` made from `source` starts with (JSON `AddFill`): the
/// table's answer (`adding::recipe`) filled from the thing open.
pub(crate) fn add_fill(shared: &Shared, kind: &str, source: &str) -> String {
    use sioul_core::adding::Uses;
    let (source, from) = add_source(source);
    let facts = add_facts(shared, &source, from);
    let mut fill = AddFill { kind: kind.to_string(), attachment: -1, ..AddFill::default() };
    let Some(offer) = sioul_core::adding::recipe(from, kind, &facts) else { return crate::backend::json(&fill) };
    fill.uses = Some(offer.uses);
    let loaded = loaded(shared);
    let world = loaded.world();
    let uri = world.canonical(&source.uri);
    let described = world.describe(&uri).title;
    fill.tie = uri.clone();
    fill.title = if described.trim().is_empty() || described == uri { source.title.clone() } else { described };
    // A text has no subject: what it is about is its first words, copied now that you ask (its
    // whom when it has none, a picture alone); whom it is with, and their number.
    let text = if from == LinkKind::Text { crate::texts::object(&uri) } else { None };
    if let Some(o) = &text {
        let words = crate::texts::first_words(&o.text.body, 80);
        fill.title = if words.is_empty() { o.who.clone() } else { words };
        fill.name = o.who.clone();
        fill.number = o.number.clone();
    }
    match offer.uses {
        Uses::Tie => fill.title.clear(),
        Uses::Sender | Uses::Message => {
            match message_card(&source.key) {
                Some((_, card)) => {
                    fill.address = card.from_address.clone().unwrap_or_default();
                    fill.name = card.from_name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| fill.address.clone());
                }
                None => {
                    fill.address = source.address.clone();
                    fill.name = if source.name.trim().is_empty() { source.address.clone() } else { source.name.clone() };
                }
            }
            fill.client = fill.address.clone();
            // A letter to them: what their card says, as the letters' editor takes it when the card is picked.
            if kind == "letter" {
                let wanted = fill.address.trim().to_lowercase();
                let all = sioul_core::contacts::all();
                if let Some(card) = all.iter().find(|c| !wanted.is_empty() && c.emails.iter().any(|e| e.value.trim().to_lowercase() == wanted)) {
                    fill.contact = links::contact_uri(&card.uid);
                    fill.postal = card.addresses.iter().find(|a| !a.value.trim().is_empty()).map(|a| a.value.clone()).unwrap_or_default();
                    let name = if card.name.trim().is_empty() { &card.org } else { &card.name };
                    if !name.trim().is_empty() {
                        fill.name = name.clone();
                    }
                }
            }
        }
        Uses::Attachment => fill.attachment = 0,
        Uses::Contact => {
            let (name, address) = add_contact(shared, &uri).unwrap_or_else(|| (source.title.clone(), String::new()));
            // Billed as "Bill this client" bills them: by their card.
            fill.client = uri.clone();
            fill.name = name;
            fill.address = address;
        }
        Uses::Client => fill.client = uri.clone(),
        Uses::Task => {
            let uid = links::id_of(&uri);
            fill.minutes = loaded.tasks.iter().find(|t| t.uid == uid).map_or(0, |t| t.estimate);
            fill.project = world.related(&uri).into_iter().find(|r| r.kind == LinkKind::Project).map(|r| links::id_of(&r.uri)).unwrap_or_default();
            fill.task = uid;
        }
        Uses::Project => fill.project = links::id_of(&uri),
        // Their number in a new card, named as your address books would (a number alone: none).
        Uses::Number => {
            let shown = sioul_core::calls::shown_number(&fill.number, sioul_core::reach::region(&load_config()));
            if fill.name == shown {
                fill.name.clear();
            }
            fill.card = crate::sendercard::new_card(&fill.name, "phones", &shown);
            fill.number = shown;
        }
        Uses::Title | Uses::Event | Uses::Note | Uses::Text => {}
    }
    if kind == "contact" && offer.uses == Uses::Sender {
        fill.card = crate::sendercard::new_card(if fill.name == fill.address { "" } else { &fill.name }, "emails", &fill.address);
    }
    crate::backend::json(&fill)
}

/// A thing saved from its form (`made`, its address), tied to what the form
/// held: Add…'s `tie` (what it was made from) and « Lier à… »'s `ties`
/// beside « Enregistrer » (creation design §2, step 8), each as "Link to…"
/// ties two things (`link`), once each. A tie that cannot be written is said
/// on the status line, never dropped in silence. Nothing for a form that
/// held none, or a thing not saved.
pub(crate) fn tie_made(qt: &QtThread, shared: &Arc<Shared>, edit: &str, made: &str) {
    let ties = held_ties(edit);
    if made.trim().is_empty() || ties.is_empty() {
        return;
    }
    // Written by a thread of its own, never on the window's (review 9 R9-11: a form's save
    // called this from its invokable).
    let (qt, shared, made) = (qt.clone(), Arc::clone(shared), made.to_string());
    crate::spawn_named("ties", move || {
        let problems: Vec<String> = ties.iter().filter_map(|tie| link_checked(&qt, &shared, tie.trim(), &made).err()).filter(|p| !p.is_empty()).collect();
        if !problems.is_empty() {
            crate::backend::set_status(&qt, problems.join(" "));
        }
    });
}

/// What a task made from `from` starts with: a message's subject, the message
/// linked, its sender and project; for an event, "Prepare: …" tied to it as a
/// task to do before it (`held_appointment`), its projects; for a task, one it
/// waits for (`TaskEdit::frees`), in its projects; else the thing's title and a tie
/// to it (a contact involved, a project, a note describing it, anything related).
fn linked_edit(shared: &Shared, from: &str, key: &str, start: f64) -> Result<TaskEdit, String> {
    let loaded = loaded(shared);
    let world = loaded.world();
    let from = world.canonical(from);
    match links::kind_of(&from) {
        LinkKind::Mail => mail_task_edit(shared, key),
        LinkKind::Event => event_task_edit(shared, key, start),
        LinkKind::Text => text_task_edit(&from),
        // « Une tâche à faire avant » (creation design §3): a new task the one open waits for,
        // in its project; its title left to type.
        LinkKind::Task => {
            let uid = links::id_of(&from);
            let projects = loaded.tasks.iter().find(|t| t.uid == uid).map(|t| t.projects.clone()).unwrap_or_default();
            Ok(TaskEdit { frees: vec![uid], projects, ..TaskEdit::default() })
        }
        other => {
            let source = world.describe(&from);
            let mut edit = TaskEdit { title: source.title.clone(), ..TaskEdit::default() };
            match other {
                LinkKind::Contact => edit.contacts.push(ContactRef { name: source.title.clone(), uri: from.clone() }),
                LinkKind::Project => edit.projects.push(links::id_of(&from)),
                LinkKind::Note => edit.links.push(Link { uri: from.clone(), label: source.title.clone(), rel: "describedby".into() }),
                _ => edit.links.push(Link { uri: from.clone(), label: source.title.clone(), rel: "related".into() }),
            }
            Ok(edit)
        }
    }
}

/// A draft about anything: its title as subject, the people it involves as
/// recipients (an event's guests, a contact, the contacts tied to it), the
/// thing linked. Returns its id.
fn draft_about(qt: &QtThread, shared: &Arc<Shared>, loaded: &Loaded, from: &str) -> String {
    let world = loaded.world();
    let config = load_config();
    let own: BTreeSet<String> = config.accounts.iter().filter_map(|a| a.address.clone()).map(|a| a.to_lowercase()).collect();
    let address_of = |uid: &str| {
        let card = loaded.contacts.iter().find(|c| c.uid == uid)?;
        card.emails.first().map(|e| if card.name.is_empty() { e.value.clone() } else { format!("{} <{}>", card.name, e.value) })
    };
    let mut to: Vec<String> = Vec::new();
    match links::kind_of(from) {
        LinkKind::Contact => to.extend(address_of(&links::id_of(from))),
        LinkKind::Event => {
            if let Some(event) = loaded.events.iter().find(|e| e.uid == links::id_of(from)) {
                to.extend(event.people.iter().filter(|p| !own.contains(&p.to_lowercase())).cloned());
            }
        }
        _ => {}
    }
    for tied in world.related(from).into_iter().filter(|r| r.kind == LinkKind::Contact) {
        to.extend(address_of(&links::id_of(&tied.uri)));
    }
    let mut seen = BTreeSet::new();
    to.retain(|t| seen.insert(t.to_lowercase()));
    let account = config.accounts.iter().find(|a| a.syncs()).map(|a| a.id.clone()).unwrap_or_default();
    let mut draft = Draft::new(&account);
    draft.subject = if links::kind_of(from) == LinkKind::Contact { String::new() } else { world.describe(from).title };
    draft.to = to;
    draft.links.push(from.to_string());
    sioul_core::mailsign::sign_below(&mut draft, config.account(&account));
    if draft.save().is_err() {
        return String::new();
    }
    links_changed(qt, shared);
    draft.id
}

// Things made from other things.

/// The message's card, and its file.
fn message_card(key: &str) -> Option<(PathBuf, Card)> {
    let path = maildir::locate(Path::new(key))?;
    let card = Card::from_bytes(&crate::files::read(&path).ok()?)?;
    Some((path, card))
}

/// A message's address for a tie: its Message-ID, else its digest in its
/// account (`sioul:mail/<account>/<digest>`, the same on every device).
fn message_address(path: &Path, card: &Card) -> Option<String> {
    match card.message_id.as_deref().filter(|id| !id.trim().is_empty()) {
        Some(id) => Some(links::mail_uri(id)),
        None => sioul_core::mailfind::address_of_file(&load_config().account_of(path)?.id, path),
    }
}

/// The sender of a message as a task's CONTACT: their card when they have one.
fn sender_contact(loaded: &Loaded, card: &Card) -> Option<ContactRef> {
    let address = card.from_address.clone()?;
    match contacts::by_address(&loaded.contacts, &address) {
        Some(contact) => Some(ContactRef { name: contact.name.clone(), uri: links::contact_uri(&contact.uid) }),
        None => Some(ContactRef { name: card.from_name.clone().map_or(address.clone(), |n| format!("{n} <{address}>")), uri: String::new() }),
    }
}

/// A task from a message: its subject, the message linked, its sender, its project.
pub(crate) fn task_from_mail(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    answer(mail_task_edit(shared, key).and_then(|edit| create(qt, shared, &edit, "")))
}

/// A message's task, before it is made.
fn mail_task_edit(shared: &Shared, key: &str) -> Result<TaskEdit, String> {
    let Some((path, card)) = message_card(key) else { return Err(tr().text("mail-message-gone", None)) };
    let loaded = loaded(shared);
    // Its title, the subject shown: without a filter's tags before it (`subject::shown`).
    let mut edit = TaskEdit { title: sioul_core::subject::shown(&sioul_core::words::current(), &card.subject).trim().to_string(), ..TaskEdit::default() };
    if let Some(uri) = message_address(&path, &card) {
        edit.links.push(Link { uri, label: String::new(), rel: "via".into() });
    }
    edit.contacts.extend(sender_contact(&loaded, &card));
    let config = load_config();
    if let Some(store) = config.places().and_then(|places| ProjectStore::open(&places).ok()) {
        // Its project as the Porch would file it: none for mail it sets
        // aside, none by its sender's address when nothing authenticates it.
        let stored = Card { path: Some(path), ..card };
        let gate = sioul_core::porch::Gate::load(&config, sioul_core::zone::now().timestamp().as_second());
        if let Some(seen) = gate.admission(&stored).and_then(|a| a.for_routes(&stored)) {
            edit.projects.extend(store.route(&seen).first().map(|r| r.project.id.clone()));
        }
    }
    Ok(edit)
}

/// A note from a message: its subject as title, the message linked, its text quoted.
pub(crate) fn note_from_mail(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> String {
    let Some((path, card)) = message_card(key) else { return String::new() };
    let mail = message_address(&path, &card).into_iter().collect();
    let quoted: String = card.words_start().lines().take(40).map(|l| format!("> {l}\n")).collect();
    let body = format!("{}\n\n{quoted}", say("note-from-mail", &[("sender", card.sender().to_string())]));
    match new_note(sioul_core::subject::shown(&sioul_core::words::current(), &card.subject), &[("mail", mail)], &body) {
        Ok(path) => {
            show_work(qt, shared);
            path
        }
        Err(e) => {
            tell(qt, shared, e);
            String::new()
        }
    }
}

/// A task from a text (Add ▸ A task; docs/texts.md, "A text is an
/// object"): its words' first line as its title (whom it is with, for a
/// picture alone), the text as its source ("Made from", `via`), whom it is
/// with as its contact when a card of yours has their number. Its words go
/// into the task only now, as you ask, in a form you save or close.
fn text_task_edit(address: &str) -> Result<TaskEdit, String> {
    let Some(o) = crate::texts::object(address) else { return Err(tr().text("text-card-gone", None)) };
    let words = crate::texts::first_words(&o.text.body, 80);
    let mut edit = TaskEdit { title: if words.is_empty() { o.who.clone() } else { words }, ..TaskEdit::default() };
    edit.links.push(Link { uri: o.text.address(), label: String::new(), rel: "via".into() });
    if !o.card.is_empty() {
        edit.contacts.push(ContactRef { name: o.who.clone(), uri: links::contact_uri(&o.card) });
    }
    Ok(edit)
}

/// A note from a text (Add ▸ A note): titled by whom it is with and the
/// day, never by its words; one line saying whose text and when, then its
/// words quoted, as a message's note quotes its text; the text linked in its
/// front matter. Its path, "" when the text is not here.
pub(crate) fn note_from_text(qt: &QtThread, shared: &Arc<Shared>, address: &str) -> String {
    let Some(o) = crate::texts::object(address) else { return String::new() };
    let now = sioul_core::zone::now();
    let at = sioul_core::calls::local(o.text.time(), &now);
    let out = o.text.direction == "out";
    let title = say(if out { "note-text-title-out" } else { "note-text-title-in" }, &[("who", o.who.clone()), ("day", tr().day_in(at.date(), now.date()))]);
    let head = say(if out { "note-to-text" } else { "note-from-text" }, &[("who", o.who.clone()), ("when", tr().date(&at, false))]);
    let quoted: String = o.text.body.lines().map(|l| format!("> {l}\n")).collect();
    let body = if quoted.is_empty() { format!("{head}\n") } else { format!("{head}\n\n{quoted}") };
    match new_note(&title, &[("links", vec![o.text.address()])], &body) {
        Ok(path) => {
            show_work(qt, shared);
            path
        }
        Err(e) => {
            tell(qt, shared, e);
            String::new()
        }
    }
}

/// What each text of a thread is tied to (`textTies`; docs/texts.md, "A
/// text is an object"): JSON {address: [RelatedView](sioul_core::taskview::RelatedView)}, the texts tied to
/// nothing left out. Every tie the things hold is read once (`World::edges`:
/// a text holds none, the task, the note, the budget line or Sioul's own
/// file that names it does), then each tied text's ties, through the tie
/// index of this reading when it is made, so that a paper or a payment made
/// from it is named as its card names it.
pub(crate) fn text_ties(shared: &Arc<Shared>, addresses: &str) -> String {
    let wanted: BTreeSet<String> = serde_json::from_str::<Vec<String>>(addresses).unwrap_or_default().into_iter().filter(|a| links::kind_of(a) == LinkKind::Text).collect();
    if wanted.is_empty() {
        return "{}".to_string();
    }
    let loaded = loaded(shared);
    let tied: BTreeSet<String> = loaded.world().edges().into_iter().flat_map(|e| [e.from, e.to]).filter(|a| wanted.contains(a)).collect();
    if tied.is_empty() {
        return "{}".to_string();
    }
    let built = kept_ties(shared, &loaded);
    let world = match &built {
        Some(built) => built.world(&loaded),
        None => loaded.world(),
    };
    let out: BTreeMap<String, Vec<taskview::RelatedView>> = tied.into_iter().map(|a| (a.clone(), taskview::related_views(tr(), &world.related(&a)))).filter(|(_, rows)| !rows.is_empty()).collect();
    crate::backend::json(&out)
}

/// An event's file and its ties.
fn event_ref(shared: &Shared, key: &str) -> Option<agenda::EventRef> {
    loaded(shared).events.iter().find(|e| e.key == key).cloned()
}

/// A note for an event: dated, the guests listed, linked both ways: the
/// note's front matter always, the event's LINK only where a tie may be
/// written (`links::Loaded::tie_into_event`: its calendar can be written,
/// and it is no meeting with others, whose server would tell every guest).
pub(crate) fn note_from_event(qt: &QtThread, shared: &Arc<Shared>, key: &str, start: f64) -> String {
    let Some(event) = event_ref(shared, key) else { return String::new() };
    let at = Timestamp::from_second(start as i64).map(|t| t.to_zoned(sioul_core::zone::current())).unwrap_or_else(|_| sioul_core::zone::now());
    let title = format!("{} {}", at.date(), event.summary);
    let people: String = event.people.iter().map(|p| format!("- {p}\n")).collect();
    let body = if people.is_empty() { String::new() } else { format!("{}\n\n{people}", tr().text("note-guests", None)) };
    let path = match new_note(&title, &[("event", vec![links::event_uri(&event.uid)])], &body) {
        Ok(path) => path,
        Err(e) => {
            tell(qt, shared, e);
            return String::new();
        }
    };
    if let Some(change) = loaded(shared).tie_into_event(&event.uid, &notes::uri_of(&path), &sioul_core::zone::now()) {
        let _ = rewrite(shared, &change);
    }
    show_work(qt, shared);
    path
}

/// A task to prepare an event: its date the event's day, the event linked.
pub(crate) fn task_from_event(qt: &QtThread, shared: &Arc<Shared>, key: &str, start: f64) -> String {
    answer(event_task_edit(shared, key, start).and_then(|edit| create(qt, shared, &edit, "")))
}

/// The task to prepare an event (the occurrence at `start`), before it is made.
fn event_task_edit(shared: &Shared, key: &str, start: f64) -> Result<TaskEdit, String> {
    let Some(event) = event_ref(shared, key) else { return Err(tr().text("agenda-gone", None)) };
    // Tied « à faire avant » once made (creation design §4): the tie held on the form as the
    // pairing's link (`held_appointment`), written by the pairing itself, its date with it.
    // A repeating event: the time the card shows (`start`), held as the link's fragment
    // (review 7 S2); none shown, its next time, as the pairing chooses one not named.
    Ok(TaskEdit {
        title: say("task-prepare", &[("title", event.summary.clone())]),
        links: vec![Link { uri: held_uri(&event.uid, &appointment_rid(event.recurring, event.all_day, start)), label: event.summary.clone(), rel: sioul_core::pairs::APPOINTMENT.into() }],
        projects: event.projects.clone(),
        ..TaskEdit::default()
    })
}

/// The appointment a new task's form holds (« Une tâche à faire avant » from an
/// event's « Ajouter »), taken out of its links: tied by the pairing once the
/// task is made (`appointments::attach_to_event`), never written as a bare line.
/// The time of the appointment held: its RECURRENCE-ID as the pairing names
/// one (`agenda::rid_of_start`), after a "#" (`held_uri`); "" for its next
/// time, or an event that does not repeat.
fn held_appointment(edit: &mut TaskEdit) -> Option<(String, String)> {
    let at = edit.links.iter().position(|l| l.rel == sioul_core::pairs::APPOINTMENT && l.uri.starts_with("sioul:event/"))?;
    let uri = edit.links.remove(at).uri;
    let rid = uri.split_once('#').map(|(_, rid)| rid.trim().to_string()).unwrap_or_default();
    Some((links::id_of(&uri), rid))
}

/// An appointment held on a new task's form, the time chosen after a "#"
/// (never written: `held_appointment` takes it out).
fn held_uri(uid: &str, rid: &str) -> String {
    if rid.is_empty() { links::event_uri(uid) } else { format!("{}#{rid}", links::event_uri(uid)) }
}

/// The time of a repeating event shown at `start` (Unix seconds), as the
/// pairing names it; "" for an event that does not repeat, or no time shown.
fn appointment_rid(recurring: bool, all_day: bool, start: f64) -> String {
    if !recurring || !start.is_finite() || start <= 0.0 {
        return String::new();
    }
    sioul_core::agenda::rid_of_start(start as i64, all_day, &sioul_core::zone::current())
}

/// A task from a checkbox line of a note: its text, the note linked.
pub(crate) fn task_from_line(qt: &QtThread, shared: &Arc<Shared>, path: &str, line: i32) -> String {
    let loaded = loaded(shared);
    let Some(note) = loaded.vault.as_deref().and_then(|v| v.note(path)) else { return answer(Err(tr().text("note-gone", None))) };
    let Some(checkbox) = note.checkboxes.iter().find(|c| c.line == line as usize) else { return answer(Err(tr().text("note-gone", None))) };
    let edit = TaskEdit { title: checkbox.text.clone(), links: vec![Link { uri: notes::uri_of(path), label: note.title.clone(), rel: "describedby".into() }], ..TaskEdit::default() };
    answer(create(qt, shared, &edit, ""))
}

/// A draft to the people a task involves, linked both ways; returns its id.
pub(crate) fn draft_for_task(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> String {
    draft_about_task(qt, shared, uid, |draft, task| {
        draft.subject = task.title.clone();
        // Written for this task: sending it does the task (the preset "send-closes-task").
        draft.for_task = task.uid.clone();
    })
    .unwrap_or_default()
}

/// A draft to the people a task involves, written by `fill`, linked both ways; its id.
pub(crate) fn draft_about_task(qt: &QtThread, shared: &Arc<Shared>, uid: &str, fill: impl FnOnce(&mut Draft, &Task)) -> Result<String, String> {
    let task = find(shared, uid)?;
    let loaded = loaded(shared);
    let config = load_config();
    let account = config.accounts.iter().find(|a| a.syncs()).map(|a| a.id.clone()).unwrap_or_default();
    let mut draft = Draft::new(&account);
    draft.to = task
        .contacts
        .iter()
        .filter_map(|c| {
            // Its card, named either way (`urn:uuid:` since 26 November 2026, Sioul's own address before).
            let card = contacts::card_named(&loaded.contacts, &c.uri)?;
            card.emails.first().map(|e| if card.name.is_empty() { e.value.clone() } else { format!("{} <{}>", card.name, e.value) })
        })
        .collect();
    draft.links.push(links::task_uri(uid));
    fill(&mut draft, &task);
    sioul_core::mailsign::sign_below(&mut draft, config.account(&account));
    draft.save()?;
    let link = tasks::link_line(&Link { uri: links::draft_uri(&draft.id), label: String::new(), rel: "related".into() });
    let _ = change(qt, shared, uid, |text| tasks::add_lines(text, &[link], &sioul_core::zone::now()));
    Ok(draft.id)
}

/// A draft sending a note to the guests of the event it is about; returns its id.
pub(crate) fn mail_note(qt: &QtThread, shared: &Arc<Shared>, path: &str) -> String {
    let loaded = loaded(shared);
    let Some(note) = loaded.vault.as_deref().and_then(|v| v.note(path)).cloned() else { return String::new() };
    let Some(file) = loaded.vault.as_deref().and_then(|v| v.file(path)) else { return String::new() };
    let text = crate::files::read_to_string(&file).unwrap_or_default();
    let (_, body_start) = notes::front_matter(&text);
    // Without the front matter and the title: the text itself.
    let body: Vec<&str> = text.lines().skip(body_start).collect();
    let body = body.iter().skip_while(|l| l.trim().is_empty() || l.trim_start().starts_with("# ")).copied().collect::<Vec<_>>().join("\n");
    let config = load_config();
    let own: BTreeSet<String> = config.accounts.iter().filter_map(|a| a.address.clone()).map(|a| a.to_lowercase()).collect();
    let guests: Vec<String> = note
        .links
        .iter()
        .filter(|l| links::kind_of(&l.target) == LinkKind::Event)
        .filter_map(|l| loaded.events.iter().find(|e| links::event_uri(&e.uid) == l.target))
        .flat_map(|e| e.people.clone())
        .filter(|p| !own.contains(&p.to_lowercase()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let account = config.accounts.iter().find(|a| a.syncs()).map(|a| a.id.clone()).unwrap_or_default();
    let mut draft = Draft::new(&account);
    draft.subject = note.title.clone();
    draft.to = guests;
    draft.body = body;
    draft.links.push(notes::uri_of(path));
    sioul_core::mailsign::sign_below(&mut draft, config.account(&account));
    if draft.save().is_err() {
        return String::new();
    }
    show_work(qt, shared);
    draft.id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes moved are kept in a file until what names them followed: one left by a stop is
    /// followed at the next start, one whose clients' files wait keeps their part alone, in
    /// order, and a file that does not read is set aside.
    #[test]
    fn notes_moved_and_not_followed_are_followed_at_the_next_start() {
        sioul_core::config::stand_ins_only();
        let folder = sioul_core::config::data_dir().join(format!("notes-moved-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("notes-moved.json");
        let batch = |from: &str, to: &str| MovedBatch { notes: vec![(from.into(), to.into())], ..MovedBatch::default() };
        keep_moved(&path, &MovedNotes::from([batch("a.md", "b.md"), batch("b.md", "c.md")]));
        let said = Mutex::new(Vec::<String>::new());
        let follow = |waits: bool| {
            // As a start reads it: from its file.
            let kept = |f: &mut dyn FnMut(&mut MovedNotes) -> bool| {
                let mut moved = moved_kept(&path).unwrap();
                if f(&mut moved) {
                    keep_moved(&path, &moved);
                }
            };
            let note = |who: &str, moved: &[(String, String)]| said.lock().unwrap().push(format!("{who} {} {}", moved[0].0, moved[0].1));
            follow_each(kept, || waits, |m| note("beside", m), |m| { note("clients", m); String::new() });
            std::mem::take(&mut *said.lock().unwrap())
        };
        assert_eq!(follow(true), ["beside a.md b.md", "beside b.md c.md"]);
        assert_eq!(moved_kept(&path).unwrap().iter().filter(|b| b.clients_wait).count(), 2, "the clients' part waits");
        assert_eq!(follow(false), ["clients a.md b.md", "clients b.md c.md"]);
        assert!(!path.exists() && follow(false).is_empty(), "nothing is left, nor its file");
        std::fs::write(&path, "{ cut").unwrap();
        assert!(moved_kept(&path).unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(path.with_extension("unread")).unwrap(), "{ cut", "set aside as it is");
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(moved_kept(&path).unwrap().is_empty());
        assert_eq!((std::fs::read(path.with_extension("unread-2")).unwrap(), std::fs::read_to_string(path.with_extension("unread")).unwrap()), (vec![0xff, 0xfe], "{ cut".to_string()), "each of them");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Where the notes moved are kept can't be read: nothing is written there, what moves meanwhile
    /// is held, and both are kept, in order, once it reads.
    #[test]
    fn notes_moved_are_never_written_over_a_file_that_can_t_be_read() {
        let folder = std::env::temp_dir().join(format!("sioul-notes-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // A folder in its place gives an error that is not « not there ».
        let path = folder.join("notes-moved.json");
        std::fs::create_dir_all(&path).unwrap();
        let batch = |from: &str, to: &str| MovedBatch { notes: vec![(from.into(), to.into())], ..MovedBatch::default() };
        let mut held = MovedHeld::default();
        let push = |held: &mut MovedHeld, one: MovedBatch| {
            with_held(held, &path, || None, &mut |moved| {
                moved.push_back(one.clone());
                true
            });
        };
        push(&mut held, batch("b.md", "c.md"));
        assert!(path.is_dir() && !held.read && std::fs::read_dir(&folder).unwrap().count() == 1, "left as it is");
        std::fs::remove_dir(&path).unwrap();
        keep_moved(&path, &MovedNotes::from([batch("a.md", "b.md")]));
        push(&mut held, batch("c.md", "d.md"));
        assert_eq!(moved_kept(&path).unwrap(), MovedNotes::from([batch("a.md", "b.md"), batch("b.md", "c.md"), batch("c.md", "d.md")]));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The notes that move are kept before they do: a stop at any moment leaves them to follow, one
    /// that stopped before the move leaves nothing, a move refused neither; and nothing follows
    /// notes that are not known to have moved.
    #[test]
    fn notes_are_kept_before_they_move() {
        let folder = std::env::temp_dir().join(format!("sioul-notes-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (root, path) = (folder.join("notes"), folder.join("notes-moved.json"));
        std::fs::create_dir_all(root.join("Plans")).unwrap();
        std::fs::write(root.join("Plans/one.md"), "One.\n").unwrap();
        std::fs::write(root.join("two.md"), "See [[Plans/one]].\n").unwrap();
        let held = Mutex::new(MovedHeld::default());
        let kept = |f: &mut dyn FnMut(&mut MovedNotes) -> bool| with_held(&mut held.lock().unwrap(), &path, || Some(root.clone()), f);
        let on_disk = || moved_kept(&path).unwrap().into_iter().map(|b| (b.notes[0].1.clone(), b.begun)).collect::<Vec<_>>();
        let vault = || notes::Vault::open(&root);
        let (now, _) = notes_moving_in(kept, &root, |before| {
            notes::rename_folder_telling(&vault(), "Plans", "Ideas", &mut |notes| {
                before(notes);
                assert!(root.join("Plans/one.md").exists(), "before anything moved");
                assert_eq!(on_disk(), [("Ideas/one.md".to_string(), true)]);
                // Another thread that follows what was moved waits for it.
                assert_eq!(follow_each(kept, || false, |_| panic!("too early"), |_| panic!("too early")), "");
            })
        })
        .unwrap();
        assert_eq!((now.as_str(), on_disk()), ("Ideas", vec![("Ideas/one.md".to_string(), false)]));
        // Refused before it moves, or by the disk: nothing more to follow.
        std::fs::write(root.join("taken.md"), "x").unwrap();
        assert!(notes_moving_in(kept, &root, |before| notes::rename_telling(&vault(), "two.md", "taken", before)).is_err());
        assert!(notes_moving_in(kept, &root, |before| {
            before(&[("two.md".to_string(), "three.md".to_string())]);
            Err::<(), _>("the disk".to_string())
        })
        .is_err());
        assert_eq!(on_disk().len(), 1);
        // A stop, then a start: one that moved is followed, one that did not is let go.
        let begun = |from: &str, to: &str| MovedBatch { notes: vec![(from.into(), to.into())], begun: true, ..MovedBatch::default() };
        keep_moved(&path, &MovedNotes::from([begun("Plans/one.md", "Ideas/one.md"), begun("two.md", "three.md")]));
        *held.lock().unwrap() = MovedHeld::default();
        let followed = Mutex::new(Vec::new());
        follow_each(kept, || false, |m| followed.lock().unwrap().push(m[0].0.clone()), |_| String::new());
        assert_eq!(*followed.lock().unwrap(), ["Plans/one.md"]);
        assert!(!path.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Each act of the Notes page's tree, then its Undo as the window makes
    /// it, puts the notes back as they were: a folder made taken out again
    /// while empty, kept once a note is in it; a folder renamed given its
    /// name back, the note naming one of its notes following both ways; a
    /// name taken refused, so nothing to undo; a folder and a note moved,
    /// then back into their folder (`parent_of`); a folder taken out empty
    /// made again in its place; one holding a note put back from the trash.
    #[test]
    fn a_folder_of_notes_act_is_undone() {
        sioul_core::config::stand_ins_only();
        let root = sioul_core::config::data_dir().join(format!("notes-tree-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Admin/Bank")).unwrap();
        std::fs::write(root.join("Admin/Bank/statement.md"), "# Statement\n").unwrap();
        std::fs::write(root.join("index.md"), "See [[Admin/Bank/statement]].\n").unwrap();
        // The notes' tree as a file manager shows it, hidden folders (the trash) aside.
        fn walk(root: &Path, at: &Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(at).unwrap().flatten() {
                let path = entry.path();
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                out.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                if path.is_dir() {
                    walk(root, &path, out);
                }
            }
        }
        let shown = || {
            let mut out = Vec::new();
            walk(&root, &root, &mut out);
            out.sort();
            (out, std::fs::read_to_string(root.join("index.md")).unwrap())
        };
        let vault = || notes::Vault::open(&root);
        let before = shown();
        // Made, then taken out again while empty; made, a note put in it: too late, it stays.
        let made = notes::make_folder(&root, "Admin", "Taxes").unwrap();
        notes::remove_folder(&root, &made).unwrap();
        assert_eq!(shown(), before);
        let made = notes::make_folder(&root, "Admin", "Taxes").unwrap();
        std::fs::write(root.join(&made).join("2026.md"), "Taxes\n").unwrap();
        assert!(notes::remove_folder(&root, &made).is_err(), "a note in it: too late");
        assert!(root.join(&made).join("2026.md").is_file());
        std::fs::remove_dir_all(root.join(&made)).unwrap();
        // Renamed, then given its name back: the note naming its note follows both ways.
        let (now, _) = notes::rename_folder(&vault(), "Admin/Bank", "Banque").unwrap();
        assert_eq!(now, "Admin/Banque");
        assert!(shown().1.contains("[[Admin/Banque/statement]]"), "{}", shown().1);
        notes::rename_folder(&vault(), &now, &leaf_of("Admin/Bank")).unwrap();
        assert_eq!(shown(), before);
        // Onto a name taken there: refused, nothing moved, nothing to undo.
        std::fs::create_dir_all(root.join("Admin/Other")).unwrap();
        assert!(notes::rename_folder(&vault(), "Admin/Bank", "Other").is_err());
        assert!(root.join("Admin/Bank/statement.md").is_file());
        std::fs::remove_dir(root.join("Admin/Other")).unwrap();
        // Moved to the first level, then back into its folder.
        let (now, _) = notes::move_folder(&vault(), "Admin/Bank", "").unwrap();
        assert_eq!(now, "Bank");
        notes::move_folder(&vault(), &now, &parent_of("Admin/Bank")).unwrap();
        assert_eq!(shown(), before);
        // A note moved, then back.
        let (now, _) = notes::move_note(&vault(), "Admin/Bank/statement.md", "Admin").unwrap();
        assert_eq!(now, "Admin/statement.md");
        notes::move_note(&vault(), &now, &parent_of("Admin/Bank/statement.md")).unwrap();
        assert_eq!(shown(), before);
        // Taken out empty, then made again in its place.
        std::fs::create_dir_all(root.join("Admin/Empty")).unwrap();
        let with_empty = shown();
        notes::remove_folder(&root, "Admin/Empty").unwrap();
        notes::make_folder(&root, &parent_of("Admin/Empty"), &leaf_of("Admin/Empty")).unwrap();
        assert_eq!(shown(), with_empty);
        std::fs::remove_dir(root.join("Admin/Empty")).unwrap();
        // Taken out with its note (to the trash), then put back.
        let trashed = notes::trash_folder(&root, "Admin/Bank").unwrap_or_else(|kept| panic!("{}", kept.why));
        assert!(!root.join("Admin/Bank").exists());
        notes::untrash_folder(&root, &trashed).unwrap();
        assert_eq!(shown(), before);
        assert_eq!((leaf_of("Admin/Bank/"), parent_of("Bank"), parent_of("Admin/Bank/")), ("Bank".to_string(), String::new(), "Admin".to_string()));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Now and the plan are made again when the place changed, or is no longer sure, whoever wrote
    /// it, and not when a device says again that it sees the same one: the minute, an exchange and
    /// an agent's word ask it (`place_moved`).
    #[test]
    fn the_plan_follows_the_place_and_not_the_file() {
        use sioul_core::persons::{Person, Place};
        use sioul_core::whereabouts::{Book, File, Stand};
        let of = |label: &str| Place { label: label.into(), city: "Ville".into(), networks: vec![format!("Demo-{label}")], ..Place::default() };
        let book = Book::of(&Person { places: [("h".to_string(), of("home")), ("w".to_string(), of("work"))].into(), ..Person::default() });
        let start: Zoned = "2026-10-05T10:00[Europe/Paris]".parse().unwrap();
        let after = |minutes: i64| start.checked_add(jiff::Span::new().minutes(minutes)).unwrap();
        let second = |minutes: i64| after(minutes).timestamp().as_second();
        let mut file = File::default();
        file.see("other", Some("me/w"), second(0));
        let stand = |file: &File| Stand { book: book.clone(), file: file.clone(), device: "here".into(), computer: true, ..Stand::default() };
        let planned = stand(&file).here(&after(0));
        file.see("other", Some("me/w"), second(4));
        assert!(!place_changed(&planned, &stand(&file).at(&after(5))), "the same place, seen again");
        assert!(place_changed(&planned, &stand(&file).at(&after(30))), "seen no more: no longer sure");
        file.see("other", Some("me/h"), second(6));
        assert!(place_changed(&planned, &stand(&file).at(&after(7))), "another place");
        for (source, door) in [(include_str!("nowkept.rs"), "if at_minute {\n        crate::here::follow(qt, shared);"), (include_str!("agents.rs"), "if said.files.is_empty() {\n        // Where the person said they are, among them.\n        crate::work::place_moved(qt, shared);"), (include_str!("here.rs"), "LOOKING.store(false, Ordering::SeqCst);\n        crate::work::place_moved(&qt, &shared);")] {
            assert!(source.contains(door), "{door}");
        }
    }

    /// A task's place gives its card's point beside its address: what
    /// its « Itinéraire » opens; a place of yours or words alone give none.
    /// The point is the card's first address's: a task at its second
    /// address, or at a label the card no longer has, gives none.
    #[test]
    fn a_task_s_place_gives_its_card_s_point() {
        let shop = sioul_core::contacts::Contact { uid: "shop-1".into(), name: "Corner Shop".into(), addresses: vec![sioul_core::contacts::Labeled { label: String::new(), value: "3 Market Lane\n99999 Exampletown".into() }], geo: "45.5;4.5".into(), ..Default::default() };
        let loaded = sioul_core::links::Loaded { contacts: vec![shop], ..Default::default() };
        let at_shop = Task { location: "Corner Shop".into(), place: sioul_core::location::Place { contact: "sioul:contact/shop-1".into(), ..Default::default() }, ..Task::default() };
        let shown = place_shown(&at_shop, &loaded);
        assert_eq!((shown["name"].as_str(), shown["card"].as_str(), shown["geo"].as_str()), (Some("Corner Shop"), Some("shop-1"), Some("45.5;4.5")), "{shown}");
        assert!(shown["address"].as_str().is_some_and(|a| a.contains("3 Market Lane")), "{shown}");
        let words = Task { location: "Somewhere".into(), ..Task::default() };
        assert_eq!(place_shown(&words, &loaded)["geo"].as_str(), Some(""), "words alone: no point");
        assert!(place_shown(&Task::default(), &loaded).is_null());
        // « With a computer » alone is shown, with no address to go to; beside words, they say where.
        let mine = |tokens: &[&str]| Task { place: sioul_core::location::Place { mine: tokens.iter().map(|t| (*t).to_string()).collect(), ..Default::default() }, ..Task::default() };
        let computer = place_shown(&mine(&["computer"]), &loaded);
        assert_eq!((computer["name"].as_str(), computer["address"].as_str()), (Some(tr().text("person-label-place-computer", None).as_str()), Some("")), "{computer}");
        // Several of the person's places: each named, with the first one's address.
        let own = sioul_core::links::Loaded { my_places: vec![("home".into(), "home".into(), "1 Example Road".into()), ("me/p2".into(), "Atelier".into(), String::new())], ..Default::default() };
        let two = place_shown(&mine(&["me/p2", "home", "computer"]), &own);
        let named = two["name"].as_str().unwrap();
        for name in ["Atelier", &tr().text("person-label-place-home", None), &tr().text("person-label-place-computer", None)] {
            assert!(named.contains(name), "{two}");
        }
        // No word typed yet: the places and « with a computer », for a task alone.
        let offered: Vec<Vec<String>> = places_named_in(&own, "", false).into_iter().map(|c| c.place.mine).collect();
        assert_eq!(offered, [vec!["home".to_string()], vec!["me/p2".to_string()], vec!["computer".to_string()]]);
        assert!(places_named_in(&own, "", true).is_empty(), "an event's editor lists none by itself");
        // A card of two addresses, its point its first's.
        let labeled = |label: &str, value: &str| sioul_core::contacts::Labeled { label: label.into(), value: value.into() };
        let doctor = sioul_core::contacts::Contact {
            uid: "doc-1".into(),
            name: "Dr Example".into(),
            addresses: vec![labeled("", " "), labeled("Office", "1 Clinic Road\n99999 Exampletown"), labeled("Hospital", "9 Ward Street\n99999 Exampletown")],
            geo: "45.7;4.8".into(),
            ..Default::default()
        };
        let loaded = sioul_core::links::Loaded { contacts: vec![doctor], ..Default::default() };
        let at = |label: &str| Task { location: "Dr Example".into(), place: sioul_core::location::Place { contact: "sioul:contact/doc-1".into(), address: label.into(), ..Default::default() }, ..Task::default() };
        let office = place_shown(&at("Office"), &loaded);
        assert_eq!((office["address"].as_str(), office["geo"].as_str()), (Some("1 Clinic Road, 99999 Exampletown"), Some("45.7;4.8")), "its first address: the card's point");
        let hospital = place_shown(&at("Hospital"), &loaded);
        assert_eq!((hospital["address"].as_str(), hospital["geo"].as_str()), (Some("9 Ward Street, 99999 Exampletown"), Some("")), "its second address: no point, the way goes by the address");
        let gone = place_shown(&at("Home"), &loaded);
        assert_eq!((gone["card"].as_str(), gone["geo"].as_str()), (Some("doc-1"), Some("")), "a label no longer on the card: no point");
    }

    /// A cooking's « Avant » line on its card (review 99 R99-12): today's meals
    /// still to end and tomorrow's, by their own names; each day's too for a
    /// routine, its tie in words; none for a task tied to an appointment.
    #[test]
    fn a_cooking_s_line_offers_the_meals_to_tie_it_to() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let now: Zoned = "2026-10-05T13:30[Europe/Paris]".parse().unwrap();
        let mut settings = sioul_core::plan::Settings::flat([600; 7]);
        settings.needs = sioul_core::needs::Needs { meals_on: true, ..sioul_core::needs::Needs::default() };
        let soup = Task { uid: "soup".into(), title: "Soup".into(), ..Task::default() };
        let line = meal_line(&settings, &soup, &[], now.date(), &zone, now.timestamp().as_second());
        let offered = |line: &serde_json::Value| -> Vec<(String, serde_json::Value)> { line["choices"].as_array().unwrap().iter().map(|c| (c["key"].as_str().unwrap().to_string(), c["on"].clone())).collect() };
        // Today: dinner alone (breakfast and lunch over at 13:30); tomorrow: the three.
        let today = vec![("meal@2".to_string(), serde_json::json!("2026-10-05")), ("meal@0".to_string(), serde_json::json!("2026-10-06")), ("meal@1".to_string(), serde_json::json!("2026-10-06")), ("meal@2".to_string(), serde_json::json!("2026-10-06"))];
        assert_eq!(offered(&line), today);
        assert_eq!(line["said"], "");
        let routine = Task { repeat: "daily".into(), meal: "meal@2".into(), ..soup.clone() };
        let line = meal_line(&settings, &routine, &[], now.date(), &zone, now.timestamp().as_second());
        let each: Vec<(String, serde_json::Value)> = ["meal@0", "meal@1", "meal@2"].iter().map(|k| (k.to_string(), serde_json::Value::Null)).collect();
        assert_eq!(offered(&line), [today, each].concat());
        assert_eq!(line["said"], serde_json::json!(say("meal-tie-each-day", &[("meal", crate::health::usual_name("meal", 2))])));
        let prepared = Task { links: vec![sioul_core::tasks::Link { uri: "sioul:event/doctor".into(), label: String::new(), rel: sioul_core::pairs::APPOINTMENT.into() }], ..soup.clone() };
        assert!(meal_line(&settings, &prepared, &[], now.date(), &zone, now.timestamp().as_second()).is_null(), "tied to an appointment: no meal");
        // Review 99b R99b-2: a step « après » or given a window, and a step its bigger task's
        // appointment places, keep their line: no « Avant » offered over it.
        let shown = |task: &Task, tasks: &[Task]| !meal_line(&settings, task, tasks, now.date(), &zone, now.timestamp().as_second()).is_null();
        let step_of = |parent: &str| Task { uid: "pay".into(), relations: vec![sioul_core::tasks::Relation { kind: "PARENT".into(), uid: parent.into(), ..Default::default() }], ..soup.clone() };
        assert!(!shown(&Task { after: true, ..step_of("") }, &[]), "a step « après »");
        assert!(!shown(&Task { tie_from: "-P1D@1900".into(), ..step_of("") }, &[]), "a step given a window");
        assert!(!shown(&Task { tie_by: "END".into(), ..step_of("") }, &[]), "an appointment's BY=END without a meal");
        let dentist = Task { uid: "dentist".into(), ..prepared.clone() };
        assert!(!shown(&step_of("dentist"), std::slice::from_ref(&dentist)), "a step of a task tied to an appointment");
        let middle = Task { uid: "middle".into(), relations: vec![sioul_core::tasks::Relation { kind: "PARENT".into(), uid: "dentist".into(), ..Default::default() }], ..soup.clone() };
        assert!(!shown(&step_of("middle"), &[middle.clone(), dentist.clone()]), "the nearest tie two steps up");
        // A step of a plain task is offered; a cooking keeps its own line (« Retirer »), even under an appointment.
        let plain_parent = Task { uid: "plain".into(), ..soup.clone() };
        assert!(shown(&step_of("plain"), std::slice::from_ref(&plain_parent)));
        assert!(shown(&Task { meal: "meal@2".into(), meal_on: Some(now.date()), tie_by: "END".into(), ..step_of("dentist") }, std::slice::from_ref(&dentist)), "its own tie is the nearest");
    }

    /// A phone in clear keeps no bookmarks: Add… never offers one there, nor does « Nouveau… »
    /// (the features' hidden kinds), and their place is hidden; a computer offers both, a sealed
    /// phone all but a file's (review 51–53 R5153-11).
    #[test]
    fn a_phone_in_clear_is_never_offered_a_bookmark() {
        let facts = sioul_core::adding::Facts { sender: true, ..Default::default() };
        let kinds = |phone, bookmarks| offered_here(sioul_core::adding::offers(sioul_core::links::Kind::Mail, &facts), phone, bookmarks).into_iter().map(|o| o.kind).collect::<Vec<_>>();
        assert!(kinds(false, true).contains(&"bookmark") && kinds(false, true).contains(&"site"));
        assert!(!kinds(true, false).contains(&"bookmark") && kinds(true, false).contains(&"site"), "{:?}", kinds(true, false));
        assert_eq!(kinds(true, false).len() + 1, kinds(false, true).len(), "nothing else left out");
        assert_eq!(kinds(true, true), kinds(false, true), "a sealed phone offers a bookmark");
        let features = serde_json::json!({ "hidden": { "kinds": ["supply"], "places": ["ui-supplies"] } });
        let hidden = |phone, bookmarks| {
            let mut json = features.clone();
            crate::backend::hide_what_has_no_page(&mut json, phone, bookmarks);
            json["hidden"].clone()
        };
        assert_eq!(hidden(true, false), serde_json::json!({ "kinds": ["supply", "bookmark"], "places": ["ui-supplies", "ui-bookmarks"] }));
        assert_eq!(hidden(true, true), serde_json::json!({ "kinds": ["supply", "bookmark-file"], "places": ["ui-supplies"] }));
        assert_eq!(hidden(false, true), features["hidden"]);
    }

    /// Review 50, R50-2: a look at the notes asked while one runs (a phone's
    /// walk takes seconds: two notes moved within ten seconds) is made after
    /// it by the same thread, never dropped, and never two at once; each look
    /// that found a move makes the plan again at once. An ask that comes as
    /// the thread lets go is taken by it again.
    #[test]
    fn a_look_at_the_notes_asked_while_one_runs_is_made_after_it() {
        use std::sync::atomic::AtomicBool;
        let (due, checking) = (AtomicBool::new(false), AtomicBool::new(false));
        assert!(!notes_checks_begin(&due, &checking), "none asked");
        due.store(true, Ordering::SeqCst);
        assert!(notes_checks_begin(&due, &checking));
        let (mut looks, mut plans) = (0, 0);
        let made = notes_checks(
            &due,
            &checking,
            || {
                looks += 1;
                if looks == 1 {
                    // Another update asks while this one walks.
                    due.store(true, Ordering::SeqCst);
                    assert!(!notes_checks_begin(&due, &checking), "one at a time");
                    assert!(due.load(Ordering::SeqCst), "the ask is kept for the one running");
                }
                looks == 2
            },
            || plans += 1,
        );
        assert_eq!((made, plans), (2, 1), "both looks made, the plan made again for the one that moved");
        assert!(!due.load(Ordering::SeqCst) && !checking.load(Ordering::SeqCst), "nothing left asked, none running");
        // Running already: an ask waits for it (the old code cleared it here).
        checking.store(true, Ordering::SeqCst);
        due.store(true, Ordering::SeqCst);
        assert!(!notes_checks_begin(&due, &checking) && due.load(Ordering::SeqCst));
        let source = include_str!("work.rs");
        let run = source.split("\nfn replan_now(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(run.contains("if notes_checks_begin(&shared.notes_check_due, &shared.notes_checking) {"), "{run}");
        assert!(!run.contains("notes_check_due.swap(false, Ordering::SeqCst) && !shared.notes_checking"), "the ask is never cleared before the check is taken");
    }

    /// Review 26 R26-4 and R26-11: a task that gathers is shown from what is in memory, its
    /// events' needs read with them (their files are never opened: here there are none); two
    /// lines of one name, in grams and as a count, have two keys for their boxes.
    #[test]
    fn a_gathering_task_s_list_is_read_from_memory_and_keyed_by_name_and_unit() {
        sioul_core::config::stand_ins_only();
        let meal = sioul_core::agenda::EventRef { uid: "zz-meal".into(), summary: "Zz dinner".into(), start: 1, key: "/nowhere/zz-meal.ics".into(), needs: vec![sioul_core::supplyneeds::parse("250 g Beurre").unwrap(), sioul_core::supplyneeds::parse("2 Beurre").unwrap()], ..Default::default() };
        let shop = Task { uid: "zz-shop".into(), title: "Zz shopping".into(), gathers: true, links: vec![Link { uri: links::event_uri("zz-meal"), label: String::new(), rel: sioul_core::pairs::APPOINTMENT.into() }], ..Task::default() };
        let loaded = sioul_core::links::Loaded { tasks: vec![shop.clone()], events: vec![meal.clone()], ..Default::default() };
        let shown = gathered_of(&shop, &loaded);
        let rows = shown["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{shown}");
        let keys: Vec<&str> = rows.iter().map(|r| r["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["Beurre\tg", "Beurre\t"], "two lines of one name, two keys");
        assert_eq!(shown["things"][0]["title"], "Zz dinner");
        assert!(gathered_of(&Task { gathers: false, ..shop.clone() }, &loaded).is_null());
        // The person's own needs for the event came with it (review 27 R27-8): read in their place, no file.
        let own = sioul_core::links::Loaded { tasks: vec![shop.clone()], events: vec![sioul_core::agenda::EventRef { own_needs: vec![sioul_core::supplyneeds::parse("3 Pain").unwrap()], ..meal }], ..Default::default() };
        let shown = gathered_of(&shop, &own);
        assert_eq!(shown["rows"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Pain"], "{shown}");
    }

    /// « Les invités de l'événement »: an event's guests, each once, as addresses.
    #[test]
    fn an_event_s_guests_are_offered_once_each() {
        assert_eq!(appointment_guests(&["mailto:Noe@Example.org".into(), "noe@example.org".into(), "sam@example.org".into(), "nobody".into()]), ["noe@example.org", "sam@example.org"]);
    }

    /// The sheet « Préparer ce qu'il faut » (shared supplies B4): the things chosen with their
    /// titles, their events' guests once each with a card's name, the lists that keep tasks, and
    /// the usual list proposed when no event's calendar keeps tasks.
    #[test]
    fn the_prepare_sheet_offers_the_things_their_guests_and_the_lists() {
        sioul_core::config::stand_ins_only();
        let event = |uid: &str, guests: &[&str]| sioul_core::agenda::EventRef { uid: uid.into(), summary: format!("Zz {uid}"), start: 10, key: format!("/nowhere/{uid}.ics"), guests: guests.iter().map(|g| (*g).to_string()).collect(), ..Default::default() };
        let card = sioul_core::contacts::Contact { uid: "zz-noe".into(), name: "Zz Noé".into(), emails: vec![sioul_core::contacts::Labeled { value: "noe@example.org".into(), ..Default::default() }], ..Default::default() };
        let task = Task { uid: "zz-shop".into(), title: "Zz shopping".into(), ..Task::default() };
        let loaded = sioul_core::links::Loaded { events: vec![event("meal", &["mailto:Noe@example.org", "sam@example.org"]), event("class", &["noe@example.org"])], tasks: vec![task], contacts: vec![card], ..Default::default() };
        let lists = vec![
            ListChoice { id: "local/tasks".into(), name: "Tasks".into(), short: "Tasks".into(), color: None, pending: false, tasks: true, kept: sioul_core::vdir::Kept::default(), shared: false },
            ListChoice { id: "local/events".into(), name: "Events".into(), short: "Events".into(), color: None, pending: false, tasks: false, kept: sioul_core::vdir::Kept::default(), shared: false },
        ];
        let uris = ["sioul:event/meal".to_string(), "sioul:event/class".into(), "sioul:task/zz-shop".into(), "sioul:task/gone".into()];
        let sheet = prepare_sheet_of(&loaded, &uris, &lists, "local/tasks");
        assert_eq!(sheet["things"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Zz meal", "Zz class", "Zz shopping"]);
        assert_eq!(sheet["guests"], serde_json::json!([{ "address": "noe@example.org", "name": "Zz Noé" }, { "address": "sam@example.org", "name": "" }]), "each once, a card's name");
        assert_eq!(sheet["lists"], serde_json::json!([{ "id": "local/tasks", "name": "Tasks" }]), "only lists that keep tasks");
        assert_eq!(sheet["list"], "local/tasks", "no event's calendar keeps tasks: the usual list");
    }

    /// « Attend » or « Libère » refused at once from the tasks in memory (review 10 R10-8): a
    /// loop, a wait taken away that an end only read holds, a wait between two tasks both only
    /// read; otherwise it goes to the card's line.
    #[test]
    fn a_wait_refused_from_memory_is_said_at_once() {
        use sioul_core::tasks::Relation;
        let shared = Shared::default();
        let task = |uid: &str, read_only: bool, relations: Vec<Relation>| Task { uid: uid.into(), title: uid.into(), read_only, relations, ..Task::default() };
        let depends = |uid: &str| Relation { kind: "DEPENDS-ON".into(), uid: uid.into(), ..Relation::default() };
        let tasks = vec![task("a", false, vec![depends("b")]), task("b", false, vec![]), task("ro1", true, vec![depends("b")]), task("ro2", true, vec![])];
        *shared.loaded.lock().unwrap() = Some(Arc::new(sioul_core::links::Loaded { tasks, ..Default::default() }));
        assert!(wait_refused(&shared, "b", "a", true).is_some(), "b waiting for a, which waits for b: a loop");
        assert_eq!(wait_refused(&shared, "ro1", "b", false), Some(tr().text("task-read-only", None)), "held where it is only read");
        assert_eq!(wait_refused(&shared, "ro1", "ro2", true), Some(tr().text("task-read-only", None)), "both ends only read");
        assert_eq!(wait_refused(&shared, "ro2", "b", true), None, "b can hold it");
        assert_eq!(wait_refused(&shared, "a", "b", false), None, "taken away where it can be written");
    }

    /// « Une tâche à faire avant » from an event (creation design §4): the tie its form holds is
    /// taken out of its links, to be made by the pairing once the task is; a plain link stays.
    #[test]
    fn a_new_task_s_appointment_is_held_then_tied() {
        let mut edit = TaskEdit {
            links: vec![
                Link { uri: "https://example.org".into(), label: String::new(), rel: "related".into() },
                Link { uri: "sioul:event/dinner".into(), label: "Dinner".into(), rel: sioul_core::pairs::APPOINTMENT.into() },
            ],
            ..TaskEdit::default()
        };
        assert_eq!(held_appointment(&mut edit), Some(("dinner".to_string(), String::new())));
        assert_eq!(edit.links.len(), 1, "the plain link stays");
        assert_eq!(held_appointment(&mut edit), None, "none held: nothing taken");
        // A repeating one: the time chosen travels with the held link, never written (review 7 S2, R8-12).
        edit.links.push(Link { uri: held_uri("choir", "20270112T180000Z"), label: "Choir".into(), rel: sioul_core::pairs::APPOINTMENT.into() });
        assert_eq!(held_appointment(&mut edit), Some(("choir".to_string(), "20270112T180000Z".to_string())));
        assert_eq!(held_uri("dinner", ""), links::event_uri("dinner"));
        assert_eq!(appointment_rid(false, false, 1_799_000_000.0), "", "not repeating: its one time");
        assert_eq!(appointment_rid(true, false, 0.0), "", "no time shown: its next");
        assert_eq!(appointment_rid(true, false, 1_799_000_000.0), sioul_core::agenda::rid_of_start(1_799_000_000, false, &sioul_core::zone::current()));
    }

    /// A new task held as a step goes into its bigger task's list when that list can be written,
    /// else the one chosen; a second level of steps is refused where Google Tasks keeps one
    /// (review 8 R8-1, as `composed::demote` places a step).
    #[test]
    fn a_new_step_goes_into_its_bigger_task_s_list() {
        let list = |account: &str, id: &str, read_only: bool| Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: PathBuf::from(format!("/nowhere/{account}/{id}")), name: id.into(), color: None, read_only, components: vec!["VTODO".into()] };
        let (home, shared, google) = (list("dav", "home", false), list("dav", "shared", true), list("g", "tasks", false));
        let lists = vec![home.clone(), shared.clone(), google.clone()];
        let config: sioul_core::config::Config = toml::from_str("[[account]]\nid = \"g\"\nauth = \"google\"\n").unwrap();
        let task = |uid: &str, list_id: &str, parent: &str| {
            let mut t = Task { uid: uid.into(), list_id: list_id.into(), ..Task::default() };
            if !parent.is_empty() {
                t.relations.push(tasks::Relation { kind: "PARENT".into(), uid: parent.into(), ..tasks::Relation::default() });
            }
            t
        };
        let known = vec![task("kitchen", "dav/home", ""), task("theirs", "dav/shared", ""), task("groceries", "g/tasks", ""), task("milk", "g/tasks", "groceries")];
        let place = |parent: &str| step_list(&known, parent, google.clone(), &lists, &config).map(|c| c.id);
        assert_eq!(place(""), Ok("tasks".into()), "no bigger task: the list chosen");
        assert_eq!(place("kitchen"), Ok("home".into()), "its bigger task's list");
        assert!(place("theirs").is_err(), "a bigger task only read, the list chosen Google Tasks: refused (review 9 R9-7)");
        let place_in = |parent: &str, chosen: &Collection| step_list(&known, parent, chosen.clone(), &lists, &config).map(|c| c.id);
        assert_eq!(place_in("theirs", &home), Ok("home".into()), "a bigger task only read: a list that keeps it, the one chosen");
        assert_eq!(place("groceries"), Ok("tasks".into()), "one level on Google Tasks");
        assert!(place("milk").is_err(), "a step of a step, refused on Google Tasks");
        assert_eq!(place("gone"), Ok("tasks".into()), "a bigger task no longer there: the list chosen");
    }

    /// A new task's waits and what it frees are checked as `set_waits` and MCP check them: one
    /// that would close a loop, through others too, is named (review 8 R8-2).
    #[test]
    fn a_new_task_never_closes_a_loop_of_waits() {
        let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
        let made = |uid: &str, waits: &[&str]| tasks::task_of_text(&tasks::new_task(&TaskEdit { title: uid.into(), waits_for: waits.iter().map(|w| w.to_string()).collect(), ..TaskEdit::default() }, uid, &zone, &now).unwrap(), &zone).unwrap();
        // X already waits for Y.
        let known = vec![made("x", &["y"]), made("y", &[])];
        let new = |edit: TaskEdit| {
            let text = tasks::new_task(&edit, "n", &zone, &now).unwrap();
            loop_in_new(&known, "n", &text, &edit, &zone)
        };
        // N waits for X and frees Y: Y → N → X → Y.
        assert_eq!(new(TaskEdit { title: "n".into(), waits_for: vec!["x".into()], frees: vec!["y".into()], ..TaskEdit::default() }), Some("y".to_string()));
        // N waits for Y and frees X: no loop (X waits for Y, and for N).
        assert_eq!(new(TaskEdit { title: "n".into(), waits_for: vec!["y".into()], frees: vec!["x".into()], ..TaskEdit::default() }), None);
        // N frees X and waits for X: itself.
        assert_eq!(new(TaskEdit { title: "n".into(), waits_for: vec!["x".into()], frees: vec!["x".into()], ..TaskEdit::default() }), Some("x".to_string()));
        assert_eq!(new(TaskEdit { title: "n".into(), ..TaskEdit::default() }), None, "no wait: nothing read");
    }

    /// A new task saved from the window (`save` with no UID) is made on the task writes' line,
    /// never written on the window's thread (review 4 N3).
    #[test]
    fn a_new_task_saved_is_made_off_the_window_s_thread() {
        let source = include_str!("work.rs");
        let at = source.find("pub(crate) fn save(qt: &QtThread").unwrap();
        let body = &source[at..at + source[at..].find("\n}\n").unwrap()];
        assert!(body.contains("taskwrites::make(") && !body.contains("create_as("), "{body}");
    }

    /// A task made « à faire avant » an event takes what a new task's form presets (review 8
    /// N3): its form's fields read whole; a form that says an error gives a blank one.
    #[test]
    fn a_task_made_before_an_event_takes_the_form_s_presets() {
        let edit = form_edit(r#"{"card":null,"edit":{"title":"","area":"admin","estimate":30},"list":"local/tasks"}"#);
        assert_eq!((edit.area.as_str(), edit.estimate), ("admin", 30));
        assert_eq!(form_edit(r#"{"error":"gone"}"#), TaskEdit::default());
        let source = include_str!("work.rs");
        let at = source.find("pub(crate) fn make_before(").unwrap();
        let body = &source[at..at + 700];
        assert!(body.contains("form_edit(&new_form("), "made from the form's presets");
        // Told before it is tied (review 9 R9-1): its file offered back before the tie's Undo.
        assert!(body.find("made(&uid);").unwrap() < body.find("attach_to_event(").unwrap());
    }

    /// A field's search leaves out the tasks it lists before counting twelve (review 8 N6), and
    /// says which can only be read.
    #[test]
    fn a_search_leaves_out_what_is_listed_before_counting() {
        let task = |uid: &str, read_only: bool| Task { uid: uid.into(), title: format!("Call {uid}"), read_only, ..Task::default() };
        let all: Vec<Task> = (0..14).map(|i| task(&format!("t{i:02}"), i == 13)).collect();
        let listed: String = (0..12).map(|i| format!("t{i:02}\n")).collect();
        let found = found_tasks(&all, "call", &listed);
        assert_eq!(found.iter().map(|f| f["uid"].as_str().unwrap()).collect::<Vec<_>>(), ["t12", "t13"], "the twelve listed left out first");
        assert_eq!(found[1]["read_only"], serde_json::json!(true));
        assert_eq!(found_tasks(&all, "call", "").len(), 12, "at most twelve");
        assert_eq!(found_tasks(&all, "call", "t00").len(), 12, "one left out, still twelve");
    }

    /// A fresh card's save (`save_said`) checks only the waits it adds (review 8 R8-2): a loop
    /// already on disk never stops a save of the same waits; a new wait or a new « Libère »
    /// that closes one is named.
    #[test]
    fn a_save_checks_only_the_waits_it_adds_for_a_loop() {
        let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
        let edit = |uid: &str, waits: &[&str]| TaskEdit { title: uid.into(), waits_for: waits.iter().map(|w| w.to_string()).collect(), ..TaskEdit::default() };
        let made = |uid: &str, waits: &[&str]| tasks::task_of_text(&tasks::new_task(&edit(uid, waits), uid, &zone, &now).unwrap(), &zone).unwrap();
        // X waits for Y, Y for X (an older loop); Z waits for nothing.
        let known = vec![made("x", &["y"]), made("y", &["x"]), made("z", &[])];
        let saved = |uid: &str, e: &TaskEdit, frees: Option<&[String]>| {
            let was = known.iter().find(|t| t.uid == uid);
            let added = waits_added(&known, uid, was, e, frees);
            let text = tasks::new_task(e, uid, &zone, &now).unwrap();
            loop_in_new(&known, uid, &text, &added, &zone)
        };
        assert_eq!(saved("x", &edit("x", &["y"]), None), None, "the same waits: nothing added, nothing refused");
        assert_eq!(saved("z", &edit("z", &["x"]), None), None, "Z waiting for X closes nothing");
        assert_eq!(saved("x", &edit("x", &["y", "z"]), Some(&["z".to_string()])), Some("z".to_string()), "X waiting for Z and freeing it");
        let added = waits_added(&known, "y", known.iter().find(|t| t.uid == "y"), &edit("y", &["x"]), Some(&["x".to_string()]));
        assert!(added.waits_for.is_empty() && added.frees.is_empty(), "Y waits for X and frees it already: nothing added {added:?}");
    }

    /// What a card asks a task to free, added only; one that cannot be reached (gone, its file
    /// unread) is left out and named, the others written (review 7 N3); one only read takes the
    /// line in the task's own text.
    #[test]
    fn frees_not_reached_are_named_never_dropped() {
        let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
        let own = tasks::new_task(&TaskEdit { title: "Mine".into(), ..TaskEdit::default() }, "me", &zone, &now).unwrap();
        let other = |uid: &str, read_only: bool| Task { uid: uid.into(), title: uid.to_uppercase(), key: format!("/nowhere/{uid}.ics"), read_only, ..Task::default() };
        let known = vec![other("unread", false), other("theirs", true)];
        let (text, others, left) = frees_reaching(&known, "me", &own, &["gone".into(), "unread".into(), "theirs".into()], &|_| true).unwrap();
        assert!(others.is_empty(), "{others:?}");
        assert_eq!(left, ["", "UNREAD"], "the one gone and the one unread, each named once");
        assert!(sioul_core::lines::unfold(&text).iter().any(|l| l.contains("FINISHTOSTART") && l.ends_with(":theirs")), "{text}");
    }

    /// The ties a form held before its thing was made (« Lier à… », creation design §2): its
    /// `ties` (addresses, or the picker's items), Add…'s single `tie` first, each once; a form
    /// without them holds none, and its fields read as before.
    #[test]
    fn a_form_s_held_ties_are_read_once_each() {
        let form = r#"{"title":"Call","tie":"mid:a@example.org","ties":["sioul:project/garden",{"uri":"sioul:note/plan.md","title":"Plan"},"","sioul:project/garden"]}"#;
        assert_eq!(held_ties(form), ["mid:a@example.org", "sioul:project/garden", "sioul:note/plan.md"]);
        assert!(held_ties(r#"{"title":"Call"}"#).is_empty());
        assert!(held_ties("not json").is_empty());
        let read: TaskEdit = serde_json::from_str(form).unwrap();
        assert_eq!(read.title, "Call", "the task's own fields read beside them");
    }

    /// One set of categories for tasks and events (the event card, step 2): an event's
    /// counted as shown, the person's own file over its line; open ones first.
    #[test]
    fn categories_in_use_count_events_too() {
        let task = |c: &str, open: bool| sioul_core::tasks::Task { categories: vec![c.into()], status: if open { sioul_core::tasks::Status::NeedsAction } else { sioul_core::tasks::Status::Completed }, ..sioul_core::tasks::Task::default() };
        let event = |uid: &str, c: &str, end: i64| sioul_core::agenda::EventRef { uid: uid.into(), categories: vec![c.into()], end, ..Default::default() };
        let own = sioul_core::own_time::OwnTime { events: [("board".to_string(), sioul_core::own_time::Own { categories: vec!["Chorale".into()], ..Default::default() })].into(), ..Default::default() };
        let later = sioul_core::zone::now().timestamp().as_second() + 86_400;
        let all = categories_counted(&[task("Piano", false), task("santé", true)], &[event("dentist", "Santé", later), event("board", "Board", later), event("old", "Archive", 0)], &own);
        assert_eq!(all, ["santé", "Chorale", "Archive", "Piano"], "events counted, once without case; yours over the meeting's");
    }

    /// The exchange's files and Sioul back in front reach the kept reading's
    /// next update (`sioul_core::kept::Told`); a reading after them is the
    /// kept reading's, made once and updated after.
    #[test]
    fn the_exchange_s_files_and_a_return_reach_the_kept_reading() {
        sioul_core::config::stand_ins_only();
        let shared = Shared::default();
        let file = PathBuf::from("/stand-in/calendars/local/a.ics");
        exchange_wrote(&shared, &BTreeSet::from([file.clone()]));
        let told = shared.told.lock().unwrap().clone();
        assert!(told.all && told.files.contains(&file), "{told:?}");
        *shared.told.lock().unwrap() = sioul_core::kept::Told::default();
        look_at_everything(&shared);
        assert!(shared.told.lock().unwrap().all);
        let first = read_loaded(&shared);
        assert!(shared.told.lock().unwrap().is_empty(), "taken by the update");
        assert!(shared.kept.lock().unwrap().loaded().is_some_and(|kept| Arc::ptr_eq(&kept, &first)), "the reading given is the kept one");
    }

    /// Chores-routines R3: a routine « Ça saute » whose day is over goes to its next turn on the
    /// re-plan's thread, nothing kept in the turns' record; one done, one that waits, one of
    /// today, and one in a list only read are left.
    #[test]
    fn a_turn_that_is_skipped_goes_once_its_day_is_over() {
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "lapse turns", None, &["VTODO"]).unwrap();
        let zone = sioul_core::zone::current();
        let now = Zoned::now();
        let today = now.date();
        let yesterday = today.yesterday().unwrap();
        let write = |uid: &str, start: Date, tight: tasks::Tight| {
            let edit = tasks::TaskEdit { title: uid.into(), start: start.to_string(), repeat: "daily".into(), every: 1, tight, ..tasks::TaskEdit::default() };
            let path = list.dir.join(format!("{uid}.ics"));
            vdir::write_item(&path, &tasks::new_task(&edit, uid, &zone, &now).unwrap()).unwrap();
            Task { key: path.display().to_string(), ..tasks::read(&path, &list, &zone).unwrap() }
        };
        let shower = write("lapse-shower", yesterday, tasks::Tight::Skips);
        let wash = write("lapse-wash", yesterday, tasks::Tight::Waits);
        let shave = write("lapse-shave", today, tasks::Tight::Skips);
        let locked = Task { read_only: true, ..write("lapse-locked", yesterday, tasks::Tight::Skips) };
        let record_before = std::fs::read_to_string(sioul_core::turns::folder().join(format!("{}.toml", today.year()))).unwrap_or_default();
        let written = lapse_turns(&[shower.clone(), wash.clone(), shave.clone(), locked.clone()], today, &|_| false);
        assert_eq!(written, [PathBuf::from(&shower.key)]);
        assert_eq!(tasks::turn_day(&tasks::read(Path::new(&shower.key), &list, &zone).unwrap()), Some(today));
        assert_eq!(std::fs::read_to_string(sioul_core::turns::folder().join(format!("{}.toml", today.year()))).unwrap_or_default(), record_before, "nothing kept in the record");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A routine's turn brought to a day and begun stays open past midnight, its step left
    /// ticked; one not begun goes back to its day, and one planned for an evening stays.
    #[test]
    fn a_turn_begun_stays_open_past_midnight() {
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "turns begun", None, &["VTODO"]).unwrap();
        let zone = sioul_core::zone::current();
        let today = Zoned::now().date();
        let evening = today.yesterday().unwrap().at(20, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let usual = today.checked_add(jiff::Span::new().days(5)).unwrap();
        let read = |uid: &str| {
            let path = list.dir.join(format!("{uid}.ics"));
            Task { key: path.display().to_string(), ..tasks::read(&path, &list, &zone).unwrap() }
        };
        let write = |uid: &str, text: &str| vdir::write_item(&list.dir.join(format!("{uid}.ics")), text).unwrap();
        let chore = |uid: &str| {
            let edit = tasks::TaskEdit { title: uid.into(), start: usual.to_string(), repeat: "weekly".into(), every: 2, ..tasks::TaskEdit::default() };
            tasks::turn_today(&tasks::new_task(&edit, uid, &zone, &evening).unwrap(), &zone, &evening).unwrap()
        };
        for uid in ["begun-wash", "begun-dust", "begun-iron"] {
            write(uid, &chore(uid));
        }
        let step = tasks::new_task(&tasks::TaskEdit { title: "machine".into(), parent: "begun-wash".into(), ..tasks::TaskEdit::default() }, "begun-step", &zone, &evening).unwrap();
        write("begun-step", &tasks::set_status(&step, Status::Completed, &zone, &evening).unwrap());
        let asked = sioul_core::runs::Asked { note: String::new(), by: Some(today.yesterday().unwrap()) };
        write("begun-iron", &sioul_core::runs::plan(&chore("begun-iron"), &asked, &zone, &evening).unwrap());
        // A rhythm's own turn that skips, begun yesterday, one begun the day before, one not begun.
        for (uid, back) in [("begun-tidy", 1), ("begun-old", 2), ("begun-none", 1)] {
            let start = today.checked_sub(jiff::Span::new().days(back)).unwrap().to_string();
            let edit = tasks::TaskEdit { title: uid.into(), start, repeat: "daily".into(), every: 1, tight: tasks::Tight::Skips, notes: if uid == "begun-none" { "- [ ] floor" } else { "- [x] floor" }.into(), ..tasks::TaskEdit::default() };
            write(uid, &tasks::new_task(&edit, uid, &zone, &evening).unwrap());
        }
        let skipping = ["begun-tidy", "begun-old", "begun-none"].map(read);
        assert_eq!(lapse_turns(&skipping, today, &|_| false), [PathBuf::from(&skipping[1].key), PathBuf::from(&skipping[2].key)], "begun yesterday, it stays through today");
        let all = ["begun-wash", "begun-step", "begun-dust", "begun-iron"].map(read);
        let written = lapse_turns(&all, today, &|_| false);
        assert_eq!(written, [PathBuf::from(&all[2].key)], "the one not begun alone");
        assert_eq!(tasks::turn_day(&read("begun-dust")), Some(usual));
        assert_eq!(tasks::turn_day(&read("begun-wash")), today.yesterday().ok());
        assert_eq!((read("begun-iron").asked_by(), read("begun-iron").status.is_open()), (today.yesterday().ok(), true), "late, never dropped");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The person filter's people (16 December 2026): each with a bare
    /// count, named as the household names them (their card, or their
    /// address), else as the task does; you never, « Me » says you.
    #[test]
    fn the_chooser_names_each_other_person_with_a_count() {
        let by_card = tasks::Assignee { name: "A. Martin".into(), address: String::new(), contact: "urn:uuid:alex-card".into() };
        let by_address = tasks::Assignee { name: "S. Durand".into(), address: "sam@example.org".into(), contact: String::new() };
        let you = tasks::Assignee { name: "Camille".into(), address: "camille@example.org".into(), contact: String::new() };
        let given = |uid: &str, who: &[&tasks::Assignee]| Task { uid: uid.into(), title: uid.into(), assigned_to: who.iter().map(|w| (*w).clone()).collect(), ..Task::default() };
        let mut household = sioul_core::persons::Persons::default();
        household.put(sioul_core::persons::Person { id: "p-alex".into(), name: "Alex".into(), cards: vec!["alex-card".into()], ..Default::default() });
        household.put(sioul_core::persons::Person {
            id: "p-sam".into(),
            name: "Sam".into(),
            emails: [("e1".to_string(), sioul_core::persons::Reach { value: "Sam@Example.org".into(), ..Default::default() })].into(),
            ..Default::default()
        });
        let none = BTreeSet::new();
        let tasks = vec![given("a", &[&by_card]), given("b", &[&by_card, &you]), given("c", &[&by_address]), given("d", &[&you])];
        let mine = ["camille@example.org".to_string()];
        let said: Vec<(String, usize)> = assignee_choices(&tasks, &none, &household, &mine).into_iter().map(|c| (c.name, c.count)).collect();
        assert_eq!(said, [("Alex".to_string(), 2), ("Sam".to_string(), 1)]);
        // Nobody of the household: as the task names them.
        let said: Vec<String> = assignee_choices(&tasks, &none, &sioul_core::persons::Persons::default(), &mine).into_iter().map(|c| c.name).collect();
        assert_eq!(said, ["A. Martin", "S. Durand"]);
        assert!(assignee_choices(&[], &none, &household, &mine).is_empty());
    }

    /// A task with a list to tick in its notes, in a list of its own: the
    /// list, its UID and its notes.
    fn ticking_task(list: &str, uid: &str) -> (Collection, String, String) {
        let calendar = sioul_core::vdir::create(Kind::Calendars, sioul_core::vdir::LOCAL, list, None, &["VTODO"]).unwrap();
        let notes = "Before leaving:\n- [ ] Passport\n- [ ] Tickets".to_string();
        let edit = TaskEdit { title: "Pack for the trip".into(), notes: notes.clone(), ..TaskEdit::default() };
        let text = tasks::new_task(&edit, uid, &TimeZone::system(), &Zoned::now()).unwrap();
        vdir::write_item(&calendar.dir.join(format!("{uid}.ics")), &text).unwrap();
        (calendar, uid.to_string(), notes)
    }

    /// Chores-routines R2, bounded (review 18 R18-2): a routine « quand je
    /// veux » and its step, both ticked in another program (`COMPLETED`), are
    /// found by the re-plan and set right one by one: the routine at rest,
    /// its step open again, its turn kept in the record once, the files
    /// changed given for Undo; a second look finds nothing; a routine the
    /// person stopped (`CANCELLED`), a series closed in 2024, before the
    /// cutoff, a series that counts its turns, and a repair the person took
    /// back are left. `replan_now` asks the queue for each, never writes.
    #[test]
    fn a_routine_closed_elsewhere_is_opened_again_by_the_replan() {
        sioul_core::config::stand_ins_only();
        let zone = TimeZone::system();
        let calendar = sioul_core::vdir::create(Kind::Calendars, sioul_core::vdir::LOCAL, "Routines elsewhere", None, &["VTODO"]).unwrap();
        let other = |uid: &str, lines: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Thunderbird//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261222T193000Z\r\nSUMMARY:{uid}\r\n{lines}END:VTODO\r\nEND:VCALENDAR\r\n");
        let files = [
            ("r2-dishes", other("r2-dishes", "X-SIOUL-RHYTHM:WHEN-WANTED\r\nDTSTART;VALUE=DATE:20261222\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T193000Z\r\n")),
            ("r2-rinse", other("r2-rinse", "RELATED-TO;RELTYPE=PARENT:r2-dishes\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T192000Z\r\n")),
            ("r2-stopped", other("r2-stopped", "RRULE:FREQ=DAILY\r\nDUE;VALUE=DATE:20261222\r\nSTATUS:CANCELLED\r\n")),
            ("r2-old", other("r2-old", "RRULE:FREQ=WEEKLY\r\nDUE;VALUE=DATE:20240310\r\nSTATUS:COMPLETED\r\nCOMPLETED:20240310T080000Z\r\n")),
            ("r2-counted", other("r2-counted", "RRULE:FREQ=WEEKLY;COUNT=10\r\nDUE;VALUE=DATE:20261220\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T080000Z\r\n")),
        ];
        for (uid, text) in &files {
            vdir::write_item(&calendar.dir.join(format!("{uid}.ics")), text).unwrap();
        }
        let read = || -> Vec<Task> { files.iter().map(|(uid, _)| { let key = calendar.dir.join(format!("{uid}.ics")); Task { key: key.to_string_lossy().into_owned(), ..tasks::task_of_text(&std::fs::read_to_string(&key).unwrap(), &zone).unwrap() } }).collect() };
        let now = jiff::civil::date(2026, 12, 23).at(9, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let cutoff = tasks::RepairCutoff { since: now.timestamp().as_second() - 14 * 86_400 };
        // The routine alone: its step, no routine itself, is opened by its routine's repair below.
        assert_eq!(routines_closed_elsewhere(&read(), &cutoff, now.date()), ["r2-dishes"].map(String::from), "the 2024 series, the counted one and the stopped one are left");
        // The routine set right as its queued order does it; its step is opened with it.
        let all = read();
        let (changed, completed) = repair_one(&all[0], &all, &cutoff, &now).unwrap().expect("set right");
        assert_eq!(completed, jiff::civil::date(2026, 12, 22).at(19, 30, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second());
        assert_eq!(changed.len(), 2, "the routine and its step, for Undo");
        let after = read();
        assert!(after[0].status == Status::NeedsAction && after[0].resting() && after[0].turn.is_some(), "{:?}", after[0]);
        assert_eq!(after[1].status, Status::NeedsAction, "its step open again for the next turn");
        assert_eq!(after[2].status, Status::Cancelled, "stopped by the person: left");
        assert_eq!(after[3].status, Status::Completed, "closed in 2024: left");
        let kept = std::fs::read_to_string(sioul_core::turns::folder().join("2026.toml")).unwrap_or_default();
        assert_eq!(kept.matches("task = \"r2-dishes\"").count(), 1, "{kept}");
        assert!(routines_closed_elsewhere(&after, &cutoff, now.date()).is_empty(), "nothing more to repair");
        assert!(repair_one(&after[0], &after, &cutoff, &now).unwrap().is_none(), "the queued order finds nothing to do once done");
        // Undo: the files back, closed, and that completion never set right again, here, on
        // a second device or on one installed later (review 19, R19-1).
        assert!(sioul_core::agentwrites::Said { at: 0, line: String::new(), files: changed }.put_back());
        let back = read();
        assert_eq!(back[0].status, Status::Completed);
        assert!(std::fs::read_to_string(&back[0].key).unwrap().contains("X-SIOUL-KEEP-CLOSED:20261222T193000Z"));
        let phone = tasks::RepairCutoff { since: now.timestamp().as_second() - 3 * 86_400 };
        let new_device = tasks::RepairCutoff { since: now.timestamp().as_second() + 86_400 - 14 * 86_400 };
        for device in [&cutoff, &phone, &new_device] {
            assert!(!routines_closed_elsewhere(&back, device, now.date()).contains(&"r2-dishes".to_string()), "taken back: left");
        }
        assert_eq!(std::fs::read_to_string(sioul_core::turns::folder().join("2026.toml")).unwrap_or_default().matches("task = \"r2-dishes\"").count(), 1, "the record kept once");
        // Ticked again later in another program: that one is set right.
        let key = back[0].key.clone();
        let again = std::fs::read_to_string(&key).unwrap().replace("COMPLETED:20261222T193000Z", "COMPLETED:20261223T080000Z");
        vdir::write_item(Path::new(&key), &again).unwrap();
        assert!(routines_closed_elsewhere(&read(), &cutoff, now.date()).contains(&"r2-dishes".to_string()), "a new completion");
        let source = include_str!("work.rs");
        let replan = &source[source.find("fn replan_now(").unwrap()..];
        let replan = &replan[..replan.find("\n}\n").unwrap()];
        assert!(replan.contains("routines_closed_elsewhere(&desk.loaded.tasks, &cutoff, now.date())") && replan.contains("crate::taskwrites::reopen(&qt, shared, &uid)"), "the re-plan asks the queue");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The line of the item saying `words` in `notes`.
    fn item_line(notes: &str, words: &str) -> usize {
        sioul_core::checklist::items(notes).into_iter().find(|i| i.text == words).unwrap().line
    }

    /// Regression (the task card, 12 December 2026): a box ticked in a
    /// task's notes showed only once every store was read again and the plan
    /// made again (`write` → `show_work`), about 0.6 s and more on a real
    /// profile, and more while another run went on. Now the card shows the
    /// notes as the tick leaves them at once, from what it shows, reading and
    /// writing nothing (`ticked_json`); the tick is then written over the file
    /// as it is, its notes' line alone; the same mark again writes nothing,
    /// and a list changed since it was shown is said, nothing written.
    #[test]
    fn a_tick_in_the_preview_shows_at_once_and_is_saved() {
        use sioul_core::checklist::Mark;
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let (calendar, uid, notes) = ticking_task("Tick preview", "tick-preview");
        let passport = item_line(&notes, "Passport");
        let file = calendar.dir.join(format!("{uid}.ics"));
        let on_disk = std::fs::read_to_string(&file).unwrap();
        // At once: the notes as the tick leaves them, its mark and words; nothing read or written.
        let loads = LOADS.with(std::cell::Cell::get);
        let shown: serde_json::Value = serde_json::from_str(&ticked_json(&notes, passport, "toggle")).unwrap();
        assert_eq!((shown["mark"].as_str(), shown["words"].as_str()), (Some("done"), Some("Passport")), "{shown}");
        assert_eq!(shown["notes"].as_str(), Some("Before leaving:\n- [x] Passport\n- [ ] Tickets"), "{shown}");
        assert_eq!(LOADS.with(std::cell::Cell::get), loads, "nothing read to show it");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), on_disk, "nothing written to show it");
        let not_an_item: serde_json::Value = serde_json::from_str(&ticked_json(&notes, 0, "toggle")).unwrap();
        assert!(not_an_item["error"].is_string(), "{not_an_item}");
        // Then saved, over the file as it is: its notes' line, nothing else of the task.
        let ticked = check_written(&shared, &uid, passport, "done", "Passport").unwrap().unwrap();
        assert_eq!((ticked.was, ticked.now, ticked.words.as_str()), (Mark::Open, Mark::Done, "Passport"));
        let written = std::fs::read_to_string(&file).unwrap();
        assert_eq!(tasks::task_of_text(&written, &TimeZone::system()).unwrap().notes, shown["notes"].as_str().unwrap());
        let after = lines::unfold(&written);
        let changed: Vec<String> = lines::unfold(&on_disk).into_iter().filter(|l| !after.contains(l)).map(|l| lines::name(&l)).collect();
        assert!(changed.contains(&"DESCRIPTION".to_string()) && changed.iter().all(|n| ["DESCRIPTION", "DTSTAMP", "LAST-MODIFIED"].contains(&n.as_str())), "{changed:?}");
        // The same mark again: nothing written. Its words changed since it was shown: said, nothing written.
        assert_eq!(check_written(&shared, &uid, passport, "done", "Passport"), Ok(None));
        assert_eq!(check_written(&shared, &uid, passport, "open", "Visa"), Err(tr().text("checklist-stale", None)));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Regression (16 December 2026: a double tap opened the card's notes in an
    /// empty field, and its save wiped a task's notes): a card's save never
    /// writes nothing over words unless the person emptied them (`cleared`);
    /// begun from no notes while the file holds some, both are kept; saved
    /// unchanged, its DESCRIPTION is the same to the byte; a word changed
    /// keeps every line of the checklist; the file before is kept among the
    /// earlier versions, to be put back once Undo is gone.
    #[test]
    fn a_card_s_notes_save_never_loses_the_notes() {
        sioul_core::config::stand_ins_only();
        let (calendar, uid, notes) = ticking_task("Notes kept", "notes-kept");
        let file = calendar.dir.join(format!("{uid}.ics"));
        let zone = TimeZone::system();
        let text = std::fs::read_to_string(&file).unwrap();
        let task = tasks::task_of_text(&text, &zone).unwrap();
        // An empty field: refused, the notes stay; emptied on purpose: written empty.
        assert_eq!(guarded_notes(&notes, Some(&notes), "", false), (String::new(), Some("notes-kept-empty")));
        assert_eq!(guarded_notes(&notes, Some(&notes), "  \n", false).1, Some("notes-kept-empty"));
        assert_eq!(guarded_notes(&notes, Some(&notes), "", true), (String::new(), None));
        // Begun from no notes, the file's holding some: both, the file's first.
        assert_eq!(guarded_notes(&notes, Some(""), "Call first.", false), (format!("{notes}\n\nCall first."), None));
        // Typed over them as shown, or nothing there before: what was typed.
        assert_eq!(guarded_notes(&notes, Some(&notes), "Call first.", false), ("Call first.".to_string(), None));
        assert_eq!(guarded_notes("", Some(""), "Call first.", false), ("Call first.".to_string(), None));
        // Begun from its free text alone, the list never shown: the list kept, line for line.
        let (kept, refused) = guarded_notes(&notes, Some("Before leaving:"), "Before we leave:", false);
        assert_eq!((kept.as_str(), refused), ("Before we leave:\n\nBefore leaving:\n- [ ] Passport\n- [ ] Tickets", None));
        // Its list taken out by hand, from notes that showed it: as typed.
        assert_eq!(guarded_notes(&notes, Some(&notes), "Before leaving.", false), ("Before leaving.".to_string(), None));
        // Saved unchanged: the same DESCRIPTION, to the byte.
        let description = |text: &str| sioul_core::lines::unfold(text).into_iter().find(|l| sioul_core::lines::name(l) == "DESCRIPTION").unwrap();
        let same = tasks::apply(&text, &TaskEdit::of(&task), &zone, &Zoned::now()).unwrap();
        assert_eq!(description(&same), description(&text));
        // A word of its free text changed: every item of its list as it was.
        let typed = notes.replace("Before leaving:", "Before we leave:");
        let edit = TaskEdit { notes: typed.clone(), ..TaskEdit::of(&task) };
        let written = tasks::task_of_text(&tasks::apply(&text, &edit, &zone, &Zoned::now()).unwrap(), &zone).unwrap();
        assert_eq!(written.notes, typed);
        let marks = |notes: &str| sioul_core::checklist::items(notes).into_iter().map(|i| (i.line, i.text, i.mark)).collect::<Vec<_>>();
        assert_eq!(marks(&written.notes), marks(&notes));
        // The file before, kept as an earlier version of this device.
        keep_earlier_version(&file, &text).unwrap();
        let root = sioul_sync::history::root(&crate::share::memory_path());
        let name = format!("data/{}", file.strip_prefix(sioul_core::config::data_dir()).unwrap().components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        let versions = sioul_sync::history::versions(&root, sioul_sync::history::ACCOUNTS, &name);
        let Some(sioul_sync::history::Kept::Copy(copy)) = sioul_sync::history::version(&root, sioul_sync::history::ACCOUNTS, &name, &versions[0].stamp) else { panic!("{versions:?}") };
        assert_eq!(std::fs::read_to_string(copy).unwrap(), text);
        // `save_said` asks all three.
        let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("work.rs")).unwrap();
        let at = source.find("pub(crate) fn save_said(").unwrap();
        let body = source[at..].split("\n}\n").next().unwrap();
        assert!(body.contains("\"notes_cleared\"") && body.contains("guarded_notes(") && body.contains("keep_earlier_version("), "{body}");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(root.join(sioul_sync::history::ACCOUNTS));
    }

    /// Regression (TODO 15cq, 28 December 2026): an item of a task's notes
    /// holding French typography's narrow no-break spaces (« x » : y) keeps
    /// them byte for byte through the card: typed and saved as the card saves
    /// (`guarded_notes`, `tasks::apply`), then ticked, its box alone changes.
    #[test]
    fn a_checklist_line_keeps_its_narrow_spaces_through_the_card() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let (calendar, uid, notes) = ticking_task("Narrow spaces", "narrow-spaces");
        let file = calendar.dir.join(format!("{uid}.ics"));
        let zone = TimeZone::system();
        let line = "\u{ab}\u{202f}x\u{202f}\u{bb}\u{202f}: y";
        let typed = format!("{notes}\n- [ ] {line}");
        let (saved, refused) = guarded_notes(&notes, Some(&notes), &typed, false);
        assert_eq!((saved.as_str(), refused), (typed.as_str(), None));
        let text = std::fs::read_to_string(&file).unwrap();
        let edit = TaskEdit { notes: saved, ..TaskEdit::of(&tasks::task_of_text(&text, &zone).unwrap()) };
        vdir::write_item(&file, &tasks::apply(&text, &edit, &zone, &Zoned::now()).unwrap()).unwrap();
        assert_eq!(tasks::task_of_text(&std::fs::read_to_string(&file).unwrap(), &zone).unwrap().notes, typed, "saved byte for byte");
        // Ticked from the card: shown at once with its words, then written, its box alone changed.
        let at = item_line(&typed, line);
        let shown: serde_json::Value = serde_json::from_str(&ticked_json(&typed, at, "toggle")).unwrap();
        assert_eq!(shown["words"].as_str(), Some(line), "{shown}");
        let ticked = check_written(&shared, &uid, at, "done", line).unwrap().unwrap();
        assert_eq!(ticked.words, line);
        assert_eq!(tasks::task_of_text(&std::fs::read_to_string(&file).unwrap(), &zone).unwrap().notes, format!("{notes}\n- [x] {line}"));
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A task's notes written from its card (read and edited in place, 14
    /// December 2026) are said with Undo (`save_said`, `notes_undo`). Undo's
    /// order gives back the notes the file held, its notes alone over the
    /// file as it is then; when they changed since (another device, a tick),
    /// it is too late and nothing is ordered. Its order asks no Undo of its own.
    #[test]
    fn notes_written_from_the_card_come_back_by_undo() {
        sioul_core::config::stand_ins_only();
        let (calendar, uid, before) = ticking_task("Notes undo", "notes-undo");
        let file = calendar.dir.join(format!("{uid}.ics"));
        let typed = "Before leaving:\n- [ ] Passport\n- [ ] Tickets\n- [ ] **Charger**";
        let zone = TimeZone::system();
        let text = std::fs::read_to_string(&file).unwrap();
        let mut edit = TaskEdit::of(&tasks::task_of_text(&text, &zone).unwrap());
        edit.notes = typed.into();
        vdir::write_item(&file, &tasks::apply(&text, &edit, &zone, &Zoned::now()).unwrap()).unwrap();
        let now = tasks::task_of_text(&std::fs::read_to_string(&file).unwrap(), &zone).unwrap();
        assert_eq!(now.notes, typed);
        let order: serde_json::Value = serde_json::from_str(&notes_back(&now, &before, typed).unwrap()).unwrap();
        let back: TaskEdit = serde_json::from_value(order.clone()).unwrap();
        let read: TaskEdit = serde_json::from_value(order["read"].clone()).unwrap();
        assert_eq!((back.notes.as_str(), read.notes.as_str()), (before.as_str(), typed), "the notes it held, over the notes typed");
        assert!(order.get("notes_undo").is_none(), "no Undo of its own: {order}");
        // Over the file as it is then: its notes alone change.
        let merged = TaskEdit::of(&now).changed_over(&read, &back);
        assert_eq!(merged, TaskEdit { notes: before.clone(), ..TaskEdit::of(&now) });
        // Changed since: too late, nothing ordered.
        assert_eq!(notes_back(&now, &before, "Something else"), Err(tr().text("undo-too-late", None)));
        // `save_said` offers it, quietly, only for notes its card wrote.
        let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("work.rs")).unwrap();
        let at = source.find("pub(crate) fn save_said(").unwrap();
        let body = source[at..].split("\n}\n").next().unwrap();
        assert!(body.contains("\"notes_undo\"") && body.contains("mail::offer_back_quietly(") && body.contains("notes_back("), "{body}");
        // Changed meanwhile elsewhere (review 6): its ticks kept, else said with Undo.
        assert!(body.contains("\"notes_base\"") && body.contains("checklist::ticks_onto(") && body.contains("\"notes-saved-over\""), "{body}");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Regression (the task card, 12 December 2026): a tick remakes only
    /// what shows that task's notes. Its write says that one item
    /// (`changes::said_item`: the window's `items_changed`, which its cards
    /// hear), never its kind, which made the tasks, the plan and the agenda
    /// again; nothing is read again; the plan shown stays current when
    /// nothing else was written (`restamp_in`); and an appointment's Bring,
    /// which reads the plan's read, reads that task's notes from its file
    /// until a plan read after the tick is published.
    #[test]
    fn a_tick_remakes_only_the_task_s_own_models() {
        use sioul_core::changes::Kind as Said;
        use sioul_core::timeline::Stamp;
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let (calendar, uid, notes) = ticking_task("Tick models", "tick-models");
        let tickets = item_line(&notes, "Tickets");
        publish_now(&shared);
        let loads = LOADS.with(std::cell::Cell::get);
        let (written, kinds, items) = sioul_core::changes::heard_items(|| check_written(&shared, &uid, tickets, "done", "Tickets"));
        assert!(written.unwrap().is_some());
        assert_eq!(kinds, [], "no kind said: no list, plan or agenda made again");
        assert_eq!(items, [(Said::Calendars, uid.clone())], "its own cards told");
        assert_eq!(LOADS.with(std::cell::Cell::get), loads, "no store read again for a tick");
        // The plan's read still holds the notes before the tick; what shows them from it reads the file.
        let plan = plan_shown().unwrap();
        let mut from_plan: Vec<Task> = plan.loaded().tasks.iter().filter(|t| t.uid == uid).cloned().collect();
        assert_eq!(from_plan.len(), 1);
        assert!(from_plan[0].notes.contains("- [ ] Tickets"), "{}", from_plan[0].notes);
        fresher_notes(&shared, &mut from_plan);
        assert!(from_plan[0].notes.contains("- [x] Tickets"), "{}", from_plan[0].notes);
        // The plan shown, unchanged but for the tick, stays current; one older than another write does not.
        let (before, now) = (Stamp { written: 7, folders: 1 }, Stamp { written: 8, folders: 2 });
        let mut kept = Some(Arc::new(PlanShown { stamp: before, made_on: plan.made_on, desk: Arc::clone(&plan.desk), today: plan.today.clone() }));
        restamp_in(&mut kept, before, now);
        assert!(kept.as_ref().is_some_and(|k| k.stamp == now && Arc::ptr_eq(&k.desk, &plan.desk)), "the same plan, current again");
        restamp_in(&mut kept, before, Stamp { written: 9, folders: 3 });
        assert!(kept.as_ref().is_some_and(|k| k.stamp == now), "older than another write: left as it is");
        // A plan read after the tick holds it: forgotten.
        forget_ticked(&shared, sioul_core::timeline::written());
        assert!(shared.ticked.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Regression (the task card, 12 December 2026): nothing on a tick's
    /// path asks a view to be made again. Its writer takes no window
    /// (`check_written`), its Undo is offered quietly (`offer_back` makes the
    /// Porch, the budgets, the accounts and the mailbox again, twice), and
    /// the quiet offer itself asks none of them. Read from the sources, as
    /// these paths run on the window's own threads.
    #[test]
    fn a_tick_asks_no_view_to_be_made_again() {
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        let body = |text: &str, head: &str| {
            let at = text.find(head).unwrap_or_else(|| panic!("{head}"));
            text[at..].split("\n}\n").next().unwrap().to_string()
        };
        let work = source("work.rs");
        let mail = source("mail.rs");
        let views = ["show_work(", "show_pim(", "show_agenda(", "show(qt", "show(&qt", "relay_today(", "schedule("];
        for (head, text) in [("pub(crate) fn check_written(", body(&work, "pub(crate) fn check_written(")), ("pub(crate) fn check_said(", body(&work, "pub(crate) fn check_said(")), ("pub(crate) fn offer_back_quietly(", body(&mail, "pub(crate) fn offer_back_quietly("))] {
            for view in views {
                assert!(!text.contains(view), "{head} asks {view}:\n{text}");
            }
        }
        assert!(body(&work, "pub(crate) fn check_said(").contains("mail::offer_back_quietly("), "the tick's Undo offered quietly");
        assert!(!body(&work, "pub(crate) fn check_written(").contains("qt"), "the writer takes no window");
    }

    /// The agenda's zoom (an hour's height) is kept on this device with the
    /// pages' other state: read again as written, forgotten at 0, and a
    /// file from before the numbers reads with none (an older Sioul's).
    #[test]
    fn a_view_number_is_kept_read_again_and_forgotten() {
        sioul_core::config::stand_ins_only();
        let mut shared = Shared::default();
        shared.view_writer = crate::viewstate::Writer::at(sioul_core::config::state_dir().join("view-number-test.toml"), crate::viewstate::PAUSE);
        assert_eq!(view_number(&shared, "agenda-hour"), 0.0, "none kept: 0");
        set_view_number(&shared, "agenda-hour", 72.5);
        assert_eq!(view_number(&shared, "agenda-hour"), 72.5);
        let state = shared.work.lock().unwrap().clone();
        let text = toml::to_string(&state).unwrap();
        let again: WorkState = toml::from_str(&text).unwrap();
        assert_eq!(again.numbers.get("agenda-hour"), Some(&72.5), "{text}");
        set_view_number(&shared, "agenda-hour", f64::NAN);
        assert_eq!(view_number(&shared, "agenda-hour"), 0.0, "no number: forgotten");
        assert!(!toml::to_string(&*shared.work.lock().unwrap()).unwrap().contains("numbers"), "an empty table is not written");
        let older: WorkState = toml::from_str("by = \"project\"\n[flags]\nsites-narrow = true\n").unwrap();
        assert!(older.numbers.is_empty() && older.flags.get("sites-narrow") == Some(&true));
    }

    /// The line chosen in a page's folder tree (FolderTree.qml) is kept on
    /// this device: read again as written, from the file's text too, and
    /// forgotten at ""; an empty table is not written, and a file from
    /// before the texts (an older Sioul's) reads with none.
    #[test]
    fn a_view_text_is_kept_read_again_and_forgotten() {
        sioul_core::config::stand_ins_only();
        let mut shared = Shared::default();
        shared.view_writer = crate::viewstate::Writer::at(sioul_core::config::state_dir().join("view-text-test.toml"), crate::viewstate::PAUSE);
        assert_eq!(view_text(&shared, "letters-node"), "", "none kept");
        set_view_text(&shared, "letters-node", "sent/Town hall");
        assert_eq!(view_text(&shared, "letters-node"), "sent/Town hall");
        let state = shared.work.lock().unwrap().clone();
        let text = toml::to_string(&state).unwrap();
        let again: WorkState = toml::from_str(&text).unwrap();
        assert_eq!(again.texts.get("letters-node").map(String::as_str), Some("sent/Town hall"), "{text}");
        set_view_text(&shared, "letters-node", "");
        assert_eq!(view_text(&shared, "letters-node"), "", "forgotten");
        assert!(!toml::to_string(&*shared.work.lock().unwrap()).unwrap().contains("texts"), "an empty table is not written");
        let older: WorkState = toml::from_str("by = \"project\"\n[numbers]\nagenda-hour = 60.0\n").unwrap();
        assert!(older.texts.is_empty() && older.numbers.get("agenda-hour") == Some(&60.0));
    }

    /// The list by date asked (TODO 15bd, 16 December 2026): the chooser's choice is this
    /// device's, kept in its view file (`set_view` saves it), and read back at the next start.
    #[test]
    fn the_list_by_date_asked_is_kept_across_starts() {
        // As `save` writes it and `load` reads it, without the file other tests write meanwhile.
        let state = WorkState { by: "deadline".into(), done: true, ..WorkState::default() };
        let again: WorkState = toml::from_str(&toml::to_string(&state).unwrap()).unwrap();
        assert_eq!((again.by.as_str(), again.done), ("deadline", true));
        assert!(WorkState::path().starts_with(sioul_core::config::state_dir()), "this device's own, never shared");
    }

    /// A kept filter on a category removed from every task (12 December 2026): the view
    /// loads with every task, the filter dropped and saved, its name given to be said once;
    /// a category still on a task is kept, and read back from the file as kept.
    #[test]
    fn a_kept_filter_on_a_category_gone_shows_every_task() {
        sioul_core::config::stand_ins_only();
        let mut shared = Shared::default();
        shared.view_writer = crate::viewstate::Writer::at(sioul_core::config::state_dir().join("vanished-filter-test.toml"), crate::viewstate::PAUSE);
        let shared = Arc::new(shared);
        // What the next start reads: the file as the view's writer leaves it (flushed, written).
        let reload = |shared: &Shared| {
            shared.view_writer.flush();
            assert!(shared.view_writer.wait_idle(std::time::Duration::from_secs(30)));
            WorkState::load_from(&shared.view_writer.path())
        };
        let tasks = vec![Task { uid: "a".into(), title: "Sort the papers".into(), categories: vec!["Home".into()], ..Task::default() }, Task { uid: "b".into(), title: "Call the plumber".into(), ..Task::default() }];
        let kinds = vec!["call".to_string()];
        let drop = |criteria: &mut crate::taskhead::Criteria| crate::taskhead::drop_vanished(&shared, &mut sioul_core::viewdisplay::Display::default(), criteria, &tasks, &kinds, &BTreeSet::new());
        let keep = |kind: &str| {
            shared.work.lock().unwrap().filter.kind = kind.into();
            let copy = shared.view_writer.copy(&shared.work.lock().unwrap());
            shared.view_writer.keep(Some(copy));
            crate::taskhead::Criteria { kind: kind.into(), ..Default::default() }
        };
        let mut gone = keep("fax");
        assert_eq!(drop(&mut gone), vec!["fax".to_string()]);
        assert!(gone.kind.is_empty());
        assert!(reload(shared.as_ref()).filter.kind.is_empty(), "the drop is saved: the next start shows every task too");
        assert!(say("task-filter-vanished", &[("name", "fax".to_string())]).contains("fax"));
        // A kind still offered: kept, as the file keeps it after a reload.
        let mut offered = keep("call");
        assert!(drop(&mut offered).is_empty() && offered.kind == "call");
        assert_eq!(reload(shared.as_ref()).filter.kind, "call", "a view's filter shows what it applies after a reload");
        let _ = crate::files::remove_file(shared.view_writer.path());
    }

    /// A list the form named, gone (removed on its server or in another app)
    /// when the task is made: refused in words, never another list in its
    /// place, which may be shared (review F4); what Sioul makes by itself
    /// still goes to the usual list. And a form on a profile with no list for
    /// it and no hours (the blank profile of the test report of 30 November
    /// 2026): it opens, nothing preset, nothing said, no list.
    #[test]
    fn a_list_gone_is_never_replaced_and_a_blank_form_presets_nothing() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let kept = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Family errands", None, &["VTODO"]).unwrap();
        let gone = "local/health-gone-meanwhile";
        assert!(target_list(gone).is_ok(), "Sioul's own tasks: the usual list");
        assert_eq!(chosen_list(gone).err().as_deref(), Some(tr().text("task-list-gone", None).as_str()), "the form's: refused, said");
        let edit = TaskEdit { title: "Book the blood test".into(), ..TaskEdit::default() };
        assert_eq!(new_refusal(&edit, gone).err().as_deref(), Some(tr().text("task-list-gone", None).as_str()));
        assert!(new_refusal(&edit, &format!("{}/{}", kept.account, kept.id)).is_ok(), "a list that is there: made there");
        // The window's own check reads no folder: a list gone is said on the task's line (review 10 R10-12).
        assert!(form_refusal(&edit).is_ok());
        assert_eq!(form_refusal(&TaskEdit::default()).err().as_deref(), Some(tr().text("task-no-title", None).as_str()));
        let source = include_str!("work.rs");
        let saved = source.split("pub(crate) fn save(qt: &QtThread").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(saved.contains("form_refusal(") && !saved.contains("new_refusal("), "no list scanned on the window's thread");
        // The form opened on a list that is not there, no hours set: nothing preset.
        if load_config().week_hours().is_empty() {
            let blank: serde_json::Value = serde_json::from_str(&new_form(&shared, "", "", 0.0, gone)).unwrap();
            assert!(blank.get("error").is_none(), "{blank}");
            assert_eq!((blank["list"].as_str(), blank["edit"]["area"].as_str(), blank["area_preset"].as_bool()), (Some(""), Some(""), Some(false)), "{blank}");
        }
        let _ = std::fs::remove_dir_all(&kept.dir);
    }

    /// A running timer follows the Busy of its task as written, and of its
    /// bigger tasks (reviews B10 and B15): marking the bigger task busy makes
    /// its step's timer busy; a task that is neither changes nothing.
    #[test]
    fn a_timer_follows_the_busy_it_reads() {
        let task = |uid: &str, parent: &str, busy: bool| Task {
            uid: uid.into(),
            busy,
            relations: if parent.is_empty() { Vec::new() } else { vec![sioul_core::tasks::Relation { kind: "PARENT".into(), uid: parent.into(), gap: 0, months: 0, ..Default::default() }] },
            ..Task::default()
        };
        let tasks = vec![task("audit", "", false), task("gather", "audit", false), task("other", "", true)];
        assert_eq!(timer_busy(&tasks, "gather", "audit", true), Some(true), "its bigger task marked: busy");
        assert_eq!(timer_busy(&tasks, "gather", "gather", true), Some(true));
        assert_eq!(timer_busy(&tasks, "gather", "other", false), None, "another task: nothing to follow");
        let marked = vec![task("audit", "", true), task("gather", "audit", false)];
        assert_eq!(timer_busy(&marked, "gather", "gather", false), Some(true), "its bigger task still busy");
        assert_eq!(timer_busy(&marked, "gather", "audit", false), Some(false));
        assert_eq!(timer_busy(&[], "gone", "gone", true), Some(true), "a task not read yet: as written");
    }

    /// The slots of time for you are written from the layout of the tasks
    /// kept, never from the one drawn (the review of the branch `views`, V2):
    /// the writer is given the kept day, and the drawn day shows its slots in
    /// place of its own.
    #[test]
    fn the_slots_written_are_the_kept_layout_s() {
        use sioul_core::dayview::{Block, DayView, Today};
        let gain = |key: &str, start: i64| Block { start, end: start + 1800, kind: "gain", title: String::new(), key: key.into(), energy: String::new(), location: String::new(), column: 0, columns: 1, ..Block::default() };
        let step = Block { start: 4_000, end: 7_600, kind: "task", title: "Figures".into(), key: "figures".into(), ..gain("figures", 4_000) };
        let kept = DayView { blocks: vec![gain("gain:after", 10_000)], ..DayView::default() };
        let drawn = DayView { blocks: vec![step, gain("gain:after", 20_000)], ..DayView::default() };
        let mut written: Vec<(String, i64)> = Vec::new();
        let day = dressed_today(Today { drawn, kept }, &[], |day, _| written = day.blocks.iter().filter(|b| b.kind == "gain").map(|b| (b.key.clone(), b.start)).collect());
        assert_eq!(written, [("gain:after".to_string(), 10_000)], "the kept day's slots, written");
        let drawn_gains: Vec<i64> = day.blocks.iter().filter(|b| b.kind == "gain").map(|b| b.start).collect();
        assert_eq!(drawn_gains, [10_000], "the drawn day shows them, never its own");
        assert!(day.blocks.iter().any(|b| b.kind == "task" && b.key == "figures"), "its steps kept");
    }

    /// A full view hides nothing (the settings rework, 18 November 2026):
    /// today's layout, which the Agenda's Day and Week and Tasks ▸ The day
    /// draw, lays the step of a task the hours hide now, as any other; Now,
    /// the calm tab, still chooses among the tasks the hours keep.
    #[test]
    fn today_s_layout_holds_what_the_hours_hide_and_now_does_not_choose_it() {
        sioul_core::config::stand_ins_only();
        // Today's layout reads the health file's needs (meals, the night) and every block pinned
        // today: the health tests' files wait, as do the Agenda's tests that pin a block at the
        // same minute (they hold the same lock), and a health file another test left is taken
        // away, so that no meal, night or block of theirs takes the half hour this test pins
        // (every full local run of 15 December 2026, TODO 15az).
        let _health_tests = crate::health::health_files_held();
        let _ = std::fs::remove_file(sioul_core::health::Health::default_path());
        let shared = Arc::new(Shared::default());
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Hidden work", None, &["VEVENT", "VTODO"]).unwrap();
        if !work_task_pinned_today(&calendar.dir, "hidden-work", "Quarterly figures") {
            // Too close to midnight for a block today: nothing to lay.
            let _ = std::fs::remove_dir_all(&calendar.dir);
            return;
        }
        let mut desk = Desk::new(read_loaded(&shared), &shared);
        desk.filter.quiet = Some(hiding_work());
        let task = desk.task("hidden-work").cloned().unwrap();
        assert!(!hiding_work().keeps(&task), "the hours hide it now");
        let laid = today_laid_out(&desk, &shared);
        assert!(laid.blocks.iter().any(|b| b.kind == "task" && b.key == "hidden-work"), "today's step laid: {:?}", laid.blocks);
        let now = |desk: &Desk| serde_json::to_string(&taskview::now(&desk.context(), desk.today.weather_now(), &desk.today.aside)).unwrap();
        assert!(!now(&desk).contains("Quarterly figures"), "Now leaves it out: {}", now(&desk));
        // The hours' filter gone (work's hours): Now may choose it.
        desk.filter.quiet = None;
        assert!(now(&desk).contains("Quarterly figures"), "{}", now(&desk));
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An errand's task is health by Sioul's own mark on it, as the home
    /// card and the day planner read it: the Recents guard covers its card
    /// (review of part 8, later 2). A task tagged "health" or « santé », or
    /// titled as Sioul titles an errand, is the person's own: the planner
    /// names it by its own title (a_task_tagged_health_is_not_an_errand, 12
    /// December 2026).
    #[test]
    fn a_task_tagged_health_is_not_an_errand() {
        let task = |uid: &str, title: &str, categories: &[&str], errand: &str| Task { uid: uid.into(), title: title.into(), categories: categories.iter().map(|c| (*c).to_string()).collect(), errand: errand.into(), ..Task::default() };
        let tasks = [
            task("ferngale", "Renew the prescription", &["santé"], "renew"),
            task("pharmacy", "Pharmacy: Brackenwort 20", &[], "refill"),
            task("insurer", "Send the letter to the health insurer", &["health"], ""),
            task("typed", "Pharmacy: Brackenwort 20", &["santé"], ""),
            task("bus", "Renew the bus card", &[], ""),
        ];
        assert!(errand_among(&tasks, "ferngale") && errand_among(&tasks, "pharmacy"));
        assert!(!errand_among(&tasks, "insurer") && !errand_among(&tasks, "typed") && !errand_among(&tasks, "bus") && !errand_among(&tasks, "nowhere"));
    }

    /// A category renamed, or a note's link followed, over a task's file as it
    /// is now: a step ticked there since the tasks were read stays ticked, and
    /// only the field changed is written; the copy read before, written whole,
    /// would take the tick back (review of 85da7f0, later 2).
    #[test]
    fn a_rename_writes_only_what_it_changes() {
        let zone = TimeZone::system();
        let now = Zoned::now();
        let edit = TaskEdit { title: "Sort the papers".into(), notes: "- [ ] the bank's letter".into(), categories: vec!["Home".into()], links: vec![Link { uri: "sioul:note/old.md".into(), ..Link::default() }], estimate: 20, ..TaskEdit::default() };
        let text = tasks::new_task(&edit, "rename-test", &zone, &now).unwrap();
        let read = TaskEdit::of(&tasks::task_of_text(&text, &zone).unwrap());
        // Ticked on another device after the tasks were read.
        let ticked = tasks::apply(&text, &TaskEdit { notes: "- [x] the bank's letter".into(), ..read.clone() }, &zone, &now).unwrap();
        let renamed = tasks::task_of_text(&changed_in_file(&ticked, |e| e.categories = vec!["House".into()]).unwrap(), &zone).unwrap();
        assert!(renamed.notes.contains("- [x]") && renamed.categories == vec!["House".to_string()], "{renamed:?}");
        let followed = tasks::task_of_text(&changed_in_file(&ticked, |e| e.links[0].uri = "sioul:note/new.md".into()).unwrap(), &zone).unwrap();
        assert!(followed.notes.contains("- [x]") && followed.links.iter().any(|l| l.uri == "sioul:note/new.md"), "{followed:?}");
        // As before: the copy read, written whole, takes the tick back.
        let whole = tasks::task_of_text(&tasks::apply(&ticked, &TaskEdit { categories: vec!["House".into()], ..read }, &zone, &now).unwrap(), &zone).unwrap();
        assert!(whole.notes.contains("- [ ]"));
    }

    /// On the window's thread, `loaded` reads nothing: before anything is
    /// known it gives an empty reading at once, and a task's card "" (the
    /// first seconds of a start); with the cache just
    /// emptied, the last read (the Windows hang of 8 December 2026). Off the
    /// window's thread, the cache is read as before.
    #[test]
    fn the_window_s_thread_never_reads_every_store_again() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        forget_plan();
        LOADS.with(|n| n.set(0));
        sioul_core::sealed::mark_window_thread();
        let empty = loaded(&shared);
        assert_eq!(LOADS.with(std::cell::Cell::get), 0, "nothing known yet: nothing read there either");
        assert!(empty.tasks.is_empty() && shared.loaded.lock().unwrap().is_none(), "an empty reading, the cache left for the jobs");
        assert_eq!(task(&shared, "some-uid"), "", "no plan yet: the card waits for the first one");
        assert_eq!(LOADS.with(std::cell::Cell::get), 0);
        sioul_core::sealed::unmark_window_thread();
        let first = loaded(&shared);
        assert_eq!(LOADS.with(std::cell::Cell::get), 1, "off the window's thread, read");
        *shared.loaded.lock().unwrap() = None;
        sioul_core::sealed::mark_window_thread();
        let again = loaded(&shared);
        sioul_core::sealed::unmark_window_thread();
        assert_eq!(LOADS.with(std::cell::Cell::get), 1, "the window's thread read nothing again");
        assert!(Arc::ptr_eq(&first, &again), "the last read given");
        assert!(shared.loaded.lock().unwrap().is_none(), "the cache left for the job that reads");
        let fresh = loaded(&shared);
        assert_eq!(LOADS.with(std::cell::Cell::get), 2, "off the window's thread, read again");
        assert!(!Arc::ptr_eq(&first, &fresh));
    }

    /// Today laid again (`relay_today`) reads no store and keeps the plan as
    /// made (its read, its plan, its settings), only today laid anew; a plan
    /// older than a write wants the plan made again instead (the unified
    /// agenda, §3.9).
    #[test]
    fn today_laid_again_reads_no_store() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        assert!(!relaid(&shared), "no plan yet: made instead");
        // Made again while another test wrote meanwhile (the count and the folders' times are the process's).
        let mut laid = false;
        for _ in 0..40 {
            publish_now(&shared);
            let made = plan_shown().unwrap();
            LOADS.with(|n| n.set(0));
            if relaid(&shared) {
                assert_eq!(LOADS.with(std::cell::Cell::get), 0, "nothing read again");
                let again = plan_shown().unwrap();
                assert!(Arc::ptr_eq(&made.desk, &again.desk) && made.stamp == again.stamp, "the same plan, the same read");
                laid = true;
                break;
            }
        }
        assert!(laid, "laid again from a current plan");
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Relay test", None, &["VEVENT"]).unwrap();
        sioul_core::vdir::write_item(&calendar.dir.join("r.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:relay-test\r\nDTSTART:20991231T100000Z\r\nDTEND:20991231T110000Z\r\nSUMMARY:relay-test\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        assert!(!relaid(&shared), "a write since: the plan made again instead");
        forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Another day's meals move past a pinned block where it is now: a plan
    /// older than a write (the block moved since) never lends its pins
    /// (review of 3a2fbd4, later 10).
    /// The task form's field: every agenda's events, a repeating one by its next times, each row
    /// its agenda; an agenda for availability alone keeps its titles out, unless you asked to see them.
    #[test]
    fn the_field_says_each_row_s_agenda() {
        sioul_core::config::stand_ins_only();
        let create = |name: &str| sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, name, None, &["VEVENT"]).unwrap();
        let (here, theirs) = (create("Field here"), create("Field theirs"));
        let event = |uid: &str, title: &str, rule: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261001T100000Z\r\nDTSTART:20200105T100000Z\r\nDTEND:20200105T110000Z\r\n{rule}SUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        std::fs::write(here.dir.join("series.ics"), event("field-series", "Field routine", "RRULE:FREQ=DAILY;INTERVAL=2\r\n")).unwrap();
        std::fs::write(theirs.dir.join("one.ics"), event("field-one", "Field routine at the desk", "")).unwrap();
        let shared = Shared::default();
        let rows = |text: String| -> Vec<serde_json::Value> { serde_json::from_str(&text).unwrap() };
        let found = rows(search_things(&shared, "field routine", "occurrence", ""));
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(found[..3].iter().all(|r| r["uri"] == "sioul:event/field-series" && r["detail"] == "Field here" && r["rid"].as_str().is_some_and(|rid| !rid.is_empty()) && r["turn"].as_str().is_some_and(|t| !t.is_empty())), "{found:?}");
        assert_eq!((found[3]["detail"].as_str(), found[3]["rid"].as_str()), (Some("Field theirs"), Some("")));
        // Link to…: the event once, by its next time.
        let plain = rows(search_things(&shared, "field routine", "event", ""));
        assert_eq!(plain.len(), 2, "{plain:?}");
        assert_eq!((plain[0]["uri"].as_str(), plain[0]["rid"].as_str()), (Some("sioul:event/field-series"), Some("")));
        // For its availability alone: left out, its title showing only by your word.
        let mut config = sioul_core::config::Config::default();
        let place = sioul_core::agendas::place(&theirs);
        config.agenda.calendars.insert(place.clone(), sioul_core::agendas::Said { access: Some("availability".into()), ..Default::default() });
        let mut found = vec![links::Related { uri: "sioul:event/field-one".into(), kind: LinkKind::Event, title: "Field routine at the desk".into(), detail: String::new(), when: None, key: theirs.dir.join("one.ics").display().to_string(), how: String::new(), found: true, program: false, rid: String::new() }];
        with_agendas(&mut found, &agenda_names(&config));
        assert!(found.is_empty(), "its title kept out");
        let _ = std::fs::remove_dir_all(&here.dir);
        let _ = std::fs::remove_dir_all(&theirs.dir);
    }

    #[test]
    fn another_day_is_held_where_its_blocks_are_now() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Pins held", None, &["VEVENT", "VTODO"]).unwrap();
        let tomorrow = now.date().tomorrow().unwrap();
        let at = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let edit = TaskEdit { title: "Pinned elsewhere".into(), estimate: 45, ..TaskEdit::default() };
        sioul_core::vdir::write_item(&calendar.dir.join("pinned-task.ics"), &tasks::new_task(&edit, "pins-held-task", &zone, &now).unwrap()).unwrap();
        let block = |hour: i8| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:pins-held-block\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Pinned elsewhere\r\n{}:pins-held-task\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(hour), utc(hour + 1), sioul_core::blocks::TASK);
        let block_path = calendar.dir.join("pins-held-block.ics");
        sioul_core::vdir::write_item(&block_path, &block(12)).unwrap();
        publish_now(&shared);
        assert!(plan_shown().is_some_and(|s| s.plan().pins.values().any(|p| p.start == at(12))), "the plan pins it at 12:00");
        // Moved to 14:00 by its file (a drag, the server): the plan is older than the write.
        sioul_core::vdir::write_item(&block_path, &block(14)).unwrap();
        let (from, to) = near_span(tomorrow, &zone);
        let held = held_from(tomorrow, &now, sioul_core::agenda::occurrences(from, to));
        let holds = |t: i64| held.iter().any(|&(a, b)| a <= t && t < b);
        assert!(holds(at(14) + 1800), "held where the block is now: {held:?}");
        assert!(!holds(at(12) + 1800), "never where the older plan had it: {held:?}");
        forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A re-plan stays due until its publish, or until its run ends however
    /// it ends; one asked meanwhile keeps it due (review of 3a2fbd4, later 4).
    /// Its run ended without a publish, it is said so, and the agenda is
    /// asked again (review of 590eb18, later 4); published, said once.
    #[test]
    fn a_replan_is_due_until_its_publish() {
        let shared = Shared::default();
        let ended = std::cell::RefCell::new(Vec::new());
        replan_asked(&shared);
        drop(ReplanDue::new(&shared, |published| ended.borrow_mut().push(published)));
        assert!(!shared.replan_due.load(Ordering::SeqCst), "its run ended: no more due");
        assert_eq!(*ended.borrow(), [false], "ended without a publish: the agenda asked again");
        ended.borrow_mut().clear();
        replan_asked(&shared);
        let mut due = ReplanDue::new(&shared, |published| ended.borrow_mut().push(published));
        due.published();
        drop(due);
        assert!(!shared.replan_due.load(Ordering::SeqCst));
        assert_eq!(*ended.borrow(), [true], "published: said once, the agenda not asked again");
        ended.borrow_mut().clear();
        replan_asked(&shared);
        shared.work_replan.store(true, Ordering::SeqCst);
        drop(ReplanDue::new(&shared, |published| ended.borrow_mut().push(published)));
        assert!(shared.replan_due.load(Ordering::SeqCst), "another asked meanwhile: still due");
        assert!(ended.borrow().is_empty(), "nothing said: the next re-plan says it");
    }

    #[test]
    fn a_note_saved_over_a_newer_one_goes_beside_it() {
        let root = std::env::temp_dir().join(format!("sioul-note-beside-{}", std::process::id()));
        std::fs::create_dir_all(root.join("admin")).unwrap();
        std::fs::write(root.join("admin/Plan.md"), "theirs").unwrap();
        // The stamp tells a text from another, and the same text from itself.
        assert_eq!(text_stamp("theirs"), text_stamp("theirs"));
        assert_ne!(text_stamp("theirs"), text_stamp("ours"));
        // Beside it, in its folder, never over another copy.
        let first = conflict_path(&root, "admin/Plan.md");
        assert!(first.starts_with("admin/Plan (") && first.ends_with(".md"), "{first}");
        std::fs::write(root.join(&first), "ours").unwrap();
        let second = conflict_path(&root, "admin/Plan.md");
        assert!(second != first && second.ends_with(" 2.md"), "{second}");
        assert!(!conflict_path(&root, "Top.md").contains('/'));
        assert!(conflict_path(&root, "Shopping.txt").ends_with(".txt"), "a Nextcloud Notes note keeps its extension");
        let _ = std::fs::remove_dir_all(&root);
    }
    /// The plan as last made is what the agenda, a task's card and `laid`
    /// read (`PlanShown`): nothing planned again on the window's thread.
    /// While nothing was written since it was read, the agenda takes its
    /// events from it; a write counted makes it older, and the agenda reads
    /// the calendars itself.
    #[test]
    fn the_plan_as_last_made_is_read_until_a_write() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Snapshot calendar", None, &["VEVENT", "VTODO"]).unwrap();
        let tomorrow = now.date().tomorrow().unwrap();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let event = |uid: &str, hour: i8| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(hour), utc(hour + 1));
        let edit = TaskEdit { title: "Snapshot task".into(), estimate: 20, ..TaskEdit::default() };
        let task_path = calendar.dir.join("snapshot-task.ics");
        sioul_core::vdir::write_item(&task_path, &tasks::new_task(&edit, "snapshot-task", &zone, &now).unwrap()).unwrap();
        std::fs::write(calendar.dir.join("first.ics"), event("snapshot-first", 9)).unwrap();
        // Made and published, current: made again while another test wrote meanwhile (the
        // count and the folders' times are the process's).
        let make_current = || {
            for _ in 0..40 {
                let stamp = sioul_core::timeline::Stamp::now();
                let desk = Desk::new(read_loaded(&shared), &shared);
                publish(PlanShown { stamp, made_on: now.date(), desk: Arc::new(desk), today: Default::default() });
                if plan_shown().is_some_and(|s| s.current()) {
                    return true;
                }
            }
            false
        };
        assert!(make_current());
        let midnight = now.date().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let none = (BTreeSet::new(), BTreeSet::new());
        let seen = |uid: &str| crate::agenda::occurrences_between(midnight, midnight + 3 * 86_400, &none.0, &none.1, &[]).iter().any(|o| o.uid == uid);
        assert!(seen("snapshot-first"));
        // A task's card takes the task's own fields from its file, never the plan's older copy:
        // its title rewritten through a door after the plan was made is the card's at once
        // (review of 1880bce, M1), the plan still the old one.
        let renamed = TaskEdit { title: "Snapshot task, renamed".into(), estimate: 20, ..TaskEdit::default() };
        sioul_core::vdir::write_item(&task_path, &tasks::new_task(&renamed, "snapshot-task", &zone, &now).unwrap()).unwrap();
        let shown: serde_json::Value = serde_json::from_str(&task(&shared, "snapshot-task")).unwrap();
        assert_eq!(shown["edit"]["title"], "Snapshot task, renamed");
        assert_eq!(plan_shown().and_then(|s| s.desk.task("snapshot-task").map(|t| t.title.clone())).as_deref(), Some("Snapshot task"));
        assert!(plan_shown().is_some_and(|s| !s.current()), "a write counted here: older");
        // Another day's held time: never from the older plan's read; the day read again (review of 1880bce, later 4).
        assert!(held_by_plan(tomorrow, &now).is_none(), "an older plan's read is never used");
        HELD_READS.with(|n| n.set(0));
        let _ = held_on(tomorrow, &now);
        assert_eq!(HELD_READS.with(std::cell::Cell::get), 1, "read again");
        // As another program writes (no count of this one's): older all the same, by the folder's
        // time; the agenda reads the calendars (review of 1880bce, L3).
        assert!(make_current());
        let written = sioul_core::timeline::written();
        std::fs::write(calendar.dir.join("second.ics"), event("snapshot-second", 11)).unwrap();
        assert_eq!(sioul_core::timeline::written(), written, "no door of this program");
        assert!(plan_shown().is_some_and(|s| !s.current()), "another program's write makes it older");
        assert!(seen("snapshot-second"));
        // A deletion waiting for its "Undo": left out by the agenda's read, by the plan's read
        // and by today's layout; undone, back at once, from the same plan (review of 1880bce, L1).
        let stamp = sioul_core::timeline::Stamp::now();
        let desk = Desk::new(read_loaded(&shared), &shared);
        publish(PlanShown { stamp, made_on: now.date(), desk: Arc::new(desk), today: Default::default() });
        let first = calendar.dir.join("first.ics");
        // One of today's too, at 00:10: today's layout shows each event of the day.
        let this_morning = |minute: i64| now.date().at(0, 0, 0, 0).to_zoned(zone.clone()).unwrap().checked_add(jiff::Span::new().minutes(minute)).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let today_event = calendar.dir.join("today.ics");
        sioul_core::vdir::write_item(&today_event, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:snapshot-today\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:snapshot-today\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", this_morning(10), this_morning(40))).unwrap();
        let stamp = sioul_core::timeline::Stamp::now();
        let desk = Desk::new(read_loaded(&shared), &shared);
        assert!(today_laid_out(&desk, &shared).blocks.iter().any(|b| b.key == today_event.display().to_string()), "today's event in today's layout");
        publish(PlanShown { stamp, made_on: now.date(), desk: Arc::new(desk), today: Default::default() });
        crate::mail::wait_to_remove(&shared, first.clone());
        crate::mail::wait_to_remove(&shared, today_event.clone());
        let (removed, skipped) = crate::mail::hidden_pim(&shared);
        let without = crate::agenda::occurrences_between(midnight, midnight + 3 * 86_400, &removed, &skipped, &[]);
        assert!(!without.iter().any(|o| o.uid == "snapshot-first"), "waiting for Undo: not in the agenda");
        let planned = Desk::new(read_loaded(&shared), &shared);
        assert!(planned.read.iter().any(|o| o.uid == "snapshot-first"), "the plan's read is kept as read");
        assert!(!today_laid_out(&planned, &shared).blocks.iter().any(|b| b.key == today_event.display().to_string()), "nor in today's layout");
        shared.pending.lock().unwrap().clear();
        assert!(seen("snapshot-first"), "undone: back at once, from the same plan");
        PLAN_SHOWN.with(|plan| *plan.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A message in a stand-in Maildir folder, by its file: what Add… is given as its `key`.
    fn stand_in_message(name: &str, id: &str, subject: &str) -> PathBuf {
        let folder = sioul_core::config::data_dir().join(format!("made-from-mail-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("cur")).unwrap();
        std::fs::create_dir_all(folder.join("new")).unwrap();
        let path = folder.join("cur").join("1797000000.M1P1.example:2,S");
        let text = format!("Message-ID: <{id}>\r\nFrom: Ana Exemple <ana@example.org>\r\nTo: you@example.org\r\nSubject: {subject}\r\nDate: Tue, 3 Nov 2026 13:36:00 +0100\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nTwo small changes, if you have a moment.\r\n");
        std::fs::write(&path, text).unwrap();
        path
    }

    /// A card's list of ties as RelatedList.qml asks for it (`related`), and
    /// the window's word that the tie index was made (`ties_read`), counted.
    struct CardTies {
        told: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl CardTies {
        fn new() -> CardTies {
            CardTies { told: Arc::new(std::sync::atomic::AtomicUsize::new(0)) }
        }

        /// The card's ask: its rows.
        fn ask(&self, shared: &Arc<Shared>, uri: &str) -> Vec<serde_json::Value> {
            let told = Arc::clone(&self.told);
            serde_json::from_str(&related(shared, uri, move || {
                told.fetch_add(1, Ordering::SeqCst);
            }))
            .unwrap()
        }

        /// The tie index's making told: waited for, a minute at most (a slow runner).
        fn told_once(&self) -> usize {
            let began = std::time::Instant::now();
            while self.told.load(Ordering::SeqCst) == 0 && began.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            self.told.load(Ordering::SeqCst)
        }
    }

    /// One change, one run: every list of ties on screen asks as a reading
    /// changes; the tie index of that reading is made once, by the ties' job,
    /// and the lists are told once, whichever asked first; asked again once
    /// it is made, nothing more is made nor told.
    #[test]
    fn many_lists_asking_make_the_tie_index_once() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let reading = loaded(&shared);
        let lists: Vec<CardTies> = (0..8).map(|_| CardTies::new()).collect();
        for list in &lists {
            let _ = list.ask(&shared, "sioul:task/nothing-here");
        }
        let began = std::time::Instant::now();
        while kept_ties(&shared, &reading).is_none() && began.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(kept_ties(&shared, &reading).is_some(), "made for the reading the lists read");
        let began = std::time::Instant::now();
        while shared.ties_job.busy() && began.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let told = |lists: &[CardTies]| lists.iter().map(|l| l.told.load(Ordering::SeqCst)).sum::<usize>();
        assert_eq!(told(&lists), 1, "eight lists asked: told once");
        assert_eq!(lists[0].told.load(Ordering::SeqCst), 1, "the first ask's word kept");
        for list in &lists {
            let _ = list.ask(&shared, "sioul:task/nothing-here");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!shared.ties_job.busy());
        assert_eq!(told(&lists), 1, "made already: nothing told again");
    }

    /// Whether a card's rows hold `uri`, tied `how` (`how-<id>`, in the words of the running language).
    fn holds(rows: &[serde_json::Value], uri: &str, how: &str) -> bool {
        let words = tr().text(&format!("how-{how}"), None);
        rows.iter().any(|r| r["uri"] == uri && r["how"] == words.as_str())
    }

    /// A task made from a mail shows the mail in its card (12 December 2026). Add ▸ A task
    /// gives its form the mail as its source (`via`). The card asks its ties as the task
    /// gets its UID, before the task is written: the reading of that moment has no such
    /// task, and its list is empty. The plan's next reading holds it, and the window is told
    /// then (`ties_read`), whatever the Tasks page's list says: a kept filter hid every task,
    /// so that list did not change and said nothing. Asked again, the card shows the mail,
    /// "Made from", before the tie index of that reading is made and once it is; its making
    /// is told once, an index kept never.
    #[test]
    fn a_task_made_from_a_mail_shows_the_mail_in_its_card() {
        sioul_core::config::stand_ins_only();
        let shared = Arc::new(Shared::default());
        let id = format!("offer-{}@example.org", std::process::id());
        let mail = links::mail_uri(&id);
        let key = stand_in_message("task", &id, "Two small changes");
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, &format!("Made from mail {}", std::process::id()), None, &["VTODO"]).unwrap();
        // The reading before the task, its tie index made (the message's own card asked for it).
        let before = loaded(&shared);
        let _ = made_ties(&shared, &before);
        // Add ▸ A task: the form holds the mail as its source.
        let form: serde_json::Value = serde_json::from_str(&new_form(&shared, &mail, key.to_str().unwrap(), 0.0, &format!("{}/{}", list.account, list.id))).unwrap();
        assert!(form.get("error").is_none(), "{form}");
        let mut edit: TaskEdit = serde_json::from_value(form["edit"].clone()).unwrap();
        assert!(edit.links.iter().any(|l| l.rel == "via" && l.uri == mail), "its source: {form}");
        assert_eq!(edit.title, "Two small changes");
        // Made: written on its line, its card given its UID meanwhile.
        edit.title = "Answer the offer".into();
        let uid = vdir::new_name();
        let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
        vdir::write_item(&list.dir.join(format!("{uid}.ics")), &tasks::new_task(&edit, &uid, &zone, &now).unwrap()).unwrap();
        let card = links::task_uri(&uid);
        let ties = CardTies::new();
        assert!(ties.ask(&shared, &card).is_empty(), "asked before the task is read: nothing yet");
        // The plan's reading holds it: the card, told, asks again.
        let fresh = read_again(&shared);
        assert!(fresh.tasks.iter().any(|t| t.uid == uid), "the plan reads the task");
        assert!(holds(&ties.ask(&shared, &card), &mail, "source"), "the mail, made from, before the tie index is made");
        assert_eq!(ties.told_once(), 1, "the tie index of the new reading made: the window told");
        assert!(kept_ties(&shared, &fresh).is_some());
        assert!(holds(&ties.ask(&shared, &card), &mail, "source"), "the mail, made from, through the tie index");
        // From the message's end: the task it made.
        assert!(holds(&ties.ask(&shared, &mail), &card, "made"), "the message's card shows the task");
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(ties.told.load(Ordering::SeqCst), 1, "an index kept: nothing told again");
        let _ = std::fs::remove_dir_all(&list.dir);
        let _ = std::fs::remove_dir_all(key.parent().and_then(Path::parent).unwrap());
    }

    /// Every kind Add… offers to make from a mail shows the mail in its card (12 December
    /// 2026): what Add… writes as the tie is, once a reading holds it, on the made thing's
    /// ties as its card and its chain read them, before the tie index is made and through
    /// it, and on the message's ties. A task holds the mail as its source (its form, as
    /// above); a note in its front matter (`note_from_mail`); the rest is tied as "Link to…"
    /// ties (`tie_made`): in an event's LINK, else in this device's links. A kind with no tie
    /// of its own says why; a kind Add… offers later fails here until it is placed.
    #[test]
    fn every_kind_add_makes_from_a_mail_shows_the_mail_in_its_card() {
        sioul_core::config::stand_ins_only();
        // The ties of this device (links.toml) are one file for every test: one writer at a time.
        let _people = crate::test_locks::people();
        let shared = Arc::new(Shared::default());
        let pid = std::process::id();
        let id = format!("every-kind-{pid}@example.org");
        let mail = links::mail_uri(&id);
        let key = stand_in_message("every-kind", &id, "Quote for the shelves");
        let agenda = vdir::create(Kind::Calendars, vdir::LOCAL, &format!("Every kind {pid}"), None, &["VEVENT"]).unwrap();
        let event = format!("every-kind-event-{pid}");
        let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Example//Example//EN\r\nBEGIN:VEVENT\r\nUID:{event}\r\nDTSTAMP:20991104T090000Z\r\nDTSTART:20991105T090000Z\r\nDTEND:20991105T100000Z\r\nSUMMARY:Fit the shelves\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        vdir::write_item(&agenda.dir.join(format!("{event}.ics")), &text).unwrap();
        let named = |kind: &str| format!("every-kind-{kind}-{pid}");
        // Everything the menu offers on a message: a sender not in your contacts, an attachment.
        let facts = sioul_core::adding::Facts { sender: true, sender_known: false, attachment: true, ..sioul_core::adding::Facts::default() };
        let mut tied: Vec<(&str, String)> = Vec::new();
        for offer in sioul_core::adding::offers(LinkKind::Mail, &facts) {
            let made = match offer.kind {
                // Its form's own source, read in full by `a_task_made_from_a_mail_shows_the_mail_in_its_card`.
                "task" => {
                    let form: serde_json::Value = serde_json::from_str(&new_form(&shared, &mail, key.to_str().unwrap(), 0.0, "")).unwrap();
                    let edit: TaskEdit = serde_json::from_value(form["edit"].clone()).unwrap();
                    assert!(edit.links.iter().any(|l| l.rel == "via" && l.uri == mail), "a task's source: {form}");
                    continue;
                }
                // Its front matter names the mail, read as its link both ways (`World::edges`).
                "note" => {
                    let note = notes::read("Inbox/quote.md", &notes::new_text("Quote for the shelves", &[("mail", vec![mail.clone()])], ""));
                    assert!(note.links.iter().any(|l| Loaded::default().world().canonical(&l.target) == mail), "a note's front matter: {:?}", note.links);
                    continue;
                }
                // Its source, as the payment's form writes it, read by the tie index ("Told by":
                // sioul-core's `ties::tests::every_source_reads_from_both_ends`).
                "movement" => continue,
                // Its header names the message (`answers`), tied at each save of the letters' editor
                // (`writing::tests::a_letter_answers_a_message`).
                "letter" => continue,
                // No address to tie to: a billing profile, found by its address; an invoice
                // draft, tied by its client once issued.
                "client" | "invoice" => continue,
                "event" => links::event_uri(&event),
                "contact" => links::contact_uri(&named("contact")),
                "person" => links::person_uri(&named("person")),
                "project" => links::project_uri(&named("project")),
                "paper" => links::paper_uri(&named("paper")),
                "contract" => links::contract_uri(&named("contract")),
                "budget" => links::budget_whole_uri(&named("budget")),
                "supply" => links::supply_uri(&named("supply")),
                "bookmark" => sioul_core::bookmarks::uri(&named("bookmark")),
                "site" => links::site_uri(&named("site")),
                other => panic!("Add… makes a {other} from a mail: say here how it is tied to the mail, and check that its card shows it"),
            };
            // As Add… ties what it made (`tie_made`): written, not refused.
            let (said, written) = tie_written(&shared, &mail, &made);
            assert!(written, "{}: {said}", offer.kind);
            tied.push((offer.kind, made));
        }
        assert!(tied.len() >= 10, "{tied:?}");
        let fresh = read_again(&shared);
        let ties = CardTies::new();
        for (kind, made) in &tied {
            assert!(holds(&ties.ask(&shared, made), &mail, "link"), "{kind}'s card, before the tie index is made");
        }
        assert!(ties.told_once() >= 1, "the tie index made: the window told");
        assert!(kept_ties(&shared, &fresh).is_some());
        let from_mail = ties.ask(&shared, &mail);
        for (kind, made) in &tied {
            assert!(holds(&ties.ask(&shared, made), &mail, "link"), "{kind}'s card, through the tie index");
            assert!(holds(&from_mail, made, "link"), "the message's card shows the {kind}: {from_mail:?}");
        }
        let _ = std::fs::remove_dir_all(&agenda.dir);
        let _ = std::fs::remove_dir_all(key.parent().and_then(Path::parent).unwrap());
    }

    /// Regression (TODO 15j, 15 December 2026): giving a task up said
    /// nothing and offered no Undo, and on a task that comes back it ended
    /// the whole series in silence. Now the line says it, a task that comes
    /// back says it will not, and Undo opens it again as it was, only while
    /// it is still given up. "Not now" and "Not today" (item J) go to
    /// `Today::put_back_until` (what holds the person now, else later today, T7) and
    /// `Today::put_off`, each with its own line.
    #[test]
    fn giving_up_is_said_with_undo_and_not_now_is_later_today() {
        let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("work.rs")).unwrap();
        let at = source.find("pub(crate) fn set_status_said(").unwrap();
        let body = source[at..].split("\n}\n").next().unwrap();
        assert!(body.contains("\"task-given-up\"") && body.contains("\"task-given-up-repeat\"") && body.contains("mail::offer_back_quietly(") && body.contains("now.status == Status::Cancelled"), "{body}");
        let at = source.find("fn put_off(").unwrap();
        let body = source[at..].split("\n}\n").next().unwrap();
        assert!(body.contains("today.put_off(one)") && body.contains("today.put_back_until(one,") && body.contains("with_open_steps(") && body.contains("\"task-not-today-firm\"") && body.contains("\"task-set-later\""), "{body}");
        // A bigger task given up gives up its open steps, under one Undo that puts the time blocks back (review 4 and 5).
        let at = source.find("pub(crate) fn set_status_said(").unwrap();
        let body = source[at..].split("\n}\n").next().unwrap();
        assert!(body.contains("with_open_steps(") && body.contains("blocks::kept_for_undo(") && body.contains("blocks::restore_kept(") && body.contains("\"task-given-up-steps\""), "{body}");
        for word in ["task-given-up", "task-given-up-repeat", "task-given-up-steps", "task-not-today-firm", "task-set-later", "task-set-aside"] {
            assert_ne!(tr().text(word, None), word, "{word} has its words");
        }
    }

    /// Regression (review of the light cards, 7): closing the window or quitting flushed the
    /// writes without asking the open card to save what was being typed (a task's title, its
    /// notes, a new task's line). The card is left first, then the writes are flushed.
    #[test]
    fn quitting_asks_the_open_card_to_save_first() {
        let main = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml").join("main.qml")).unwrap();
        let at = main.find("onClosing: close => {").unwrap();
        let body = &main[at..at + main[at..].find("\n    }\n").unwrap()];
        let (leave, flush) = (body.find("cardHost.leaveTask()"), body.find("sioul.flush()"));
        assert!(leave.is_some() && flush.is_some() && leave < flush, "{body}");
    }

    /// « No category » on a task with several (review of the light cards, 11): all taken
    /// away, said with Undo. Undo's order gives them back, its categories alone over the
    /// file as it is then; once it has some again, it is too late and nothing is ordered.
    #[test]
    fn categories_taken_away_come_back_by_undo() {
        let now = Task { uid: "shoes".into(), title: "Polish the shoes".into(), ..Task::default() };
        let order: serde_json::Value = serde_json::from_str(&categories_back(&now, &["Home".to_string(), "Garden".to_string()]).unwrap()).unwrap();
        let back: TaskEdit = serde_json::from_value(order.clone()).unwrap();
        let read: TaskEdit = serde_json::from_value(order["read"].clone()).unwrap();
        assert_eq!((back.categories.clone(), read.categories.clone()), (vec!["Home".to_string(), "Garden".to_string()], Vec::<String>::new()));
        assert_eq!(TaskEdit::of(&now).changed_over(&read, &back), TaskEdit { categories: back.categories.clone(), ..TaskEdit::of(&now) }, "its categories alone");
        let again = Task { categories: vec!["Yard".into()], ..now };
        assert_eq!(categories_back(&again, &["Home".to_string()]), Err(tr().text("undo-too-late", None)));
        let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("work.rs")).unwrap();
        let at = source.find("pub(crate) fn save_said(").unwrap();
        let body = source[at..].split("\n}\n").next().unwrap();
        assert!(body.contains("\"categories_undo\"") && body.contains("categories_back(") && body.contains("\"task-categories-taken\""), "{body}");
    }

    /// The focus window's session, from the session and what is read already:
    /// its task's title, where you stopped (the line left at a pause of this
    /// very session first, else the last session's; a line about another task
    /// or an earlier session is not taken); nothing when nothing runs.
    #[test]
    fn the_focus_window_shows_the_session_from_what_is_read() {
        let task = Task { uid: "shoes".into(), title: "Polish the shoes".into(), ..Task::default() };
        let start = 1_797_285_869;
        let running = Running { task: "shoes".into(), start, planned: 2, ..Running::default() };
        let last = BTreeMap::from([("shoes".to_string(), "the left one is done".to_string())]);
        let line = |text: &str, task: &str, at: i64| Some(sioul_core::stopped::Stopped { text: text.into(), task: task.into(), at });
        let shown = |left| serde_json::from_str::<serde_json::Value>(&focus_view(Some(&running), std::slice::from_ref(&task), left, &last, Vec::new(), None)).unwrap();
        let now = shown(None);
        assert_eq!((now["task"].as_str(), now["title"].as_str(), now["start"].as_i64(), now["planned"].as_u64(), now["paused_at"].is_null()), (Some("shoes"), Some("Polish the shoes"), Some(start), Some(2), true));
        assert_eq!(now["stopped"], "the left one is done", "the last session's line");
        assert_eq!(shown(line("the laces", "shoes", start + 60))["stopped"], "the laces", "this session's own line first");
        assert_eq!(shown(line("the laces", "shoes", start - 60))["stopped"], "the left one is done", "a line of an earlier session");
        assert_eq!(shown(line("the bank", "bank", start + 60))["stopped"], "the left one is done", "a line about another task");
        let unknown = serde_json::from_str::<serde_json::Value>(&focus_view(Some(&running), &[], None, &BTreeMap::new(), Vec::new(), None)).unwrap();
        assert_eq!((unknown["title"].as_str(), unknown["stopped"].as_str()), (Some(""), Some("")), "a task not read here yet still shows its time");
        assert_eq!(focus_view(None, std::slice::from_ref(&task), None, &last, Vec::new(), None), "");
    }

    /// Regression (14 December 2026: Start pressed three times on a phone, 6 s
    /// and 69 s apart; each started a session, the phone showed nothing, no
    /// timer and no error). The window learnt of a start only from the plan
    /// made again from every store (`replan_now`'s publish), which takes
    /// seconds on a phone and never comes while the Tasks job is held; the
    /// notification, from the same plan or the window's minute. Every change
    /// of the time running now shows at once (`focus_said`), before the plan
    /// is asked again; a plan read before it never takes it back; a start that
    /// fails is said, and returned to the card that asked.
    #[test]
    fn each_change_of_the_time_running_shows_at_once() {
        let source = include_str!("work.rs");
        let body = |head: &str| {
            let from = source.find(head).unwrap_or_else(|| panic!("{head} not found"));
            let end = source[from..].find("\n}\n").map_or(source.len(), |e| from + e);
            &source[from..end]
        };
        for head in ["pub(crate) fn focus_start(", "pub(crate) fn focus_pause(", "pub(crate) fn focus_extend(", "pub(crate) fn focus_stop(", "pub(crate) fn focus_background(", "pub(crate) fn focus_back(", "pub(crate) fn focus_more("] {
            let body = body(head);
            let said = body.find("focus_said(qt, shared)").unwrap_or_else(|| panic!("{head} shows nothing at once"));
            let replanned = body.find("show_work(qt, shared)").unwrap_or(usize::MAX);
            assert!(said < replanned, "{head}: shown before the plan is made again");
            assert!(!body.contains("let _ = timelog::"), "{head}: what went wrong with the time running is said, never dropped");
        }
        let start = body("pub(crate) fn focus_start(");
        assert!(start.contains("-> String") && start.contains("return line;"), "a start that fails returns why");
        // A session file that does not read: set aside by this press, its bytes kept, before the start, and said.
        let aside = start.find("timelog::set_aside_unread_in(&timelog::folder(), now)").expect("set aside first");
        assert!(aside < start.find("timelog::start(&running, now)").unwrap() && aside < start.find("bring_back_in(").unwrap(), "before anything starts");
        assert!(start.contains("tell(qt, shared, tr().text(\"focus-unread-set-aside\", None));"), "said in plain words");
        // TODO 15w: the status follows the start through the rules' preset alone, its pass run at once.
        assert!(!start.contains("set_status") && !start.contains("Status::InProcess"), "no status written in code");
        assert!(start.contains("crate::arrivals::items_tick(&qt_rules, &shared_rules)"), "the rules' pass at once");
        // R91-1: what the engine skips stays the module's, decided on the rules' thread, before the pass.
        let module = start.find("start_by_module(&qt_rules, &shared_rules, &uid_rules, now)").expect("the module's own move, on the rules' thread");
        assert!(module < start.find("crate::arrivals::items_tick(&qt_rules, &shared_rules)").unwrap(), "the module first, then the pass");
        let by_module = body("fn start_by_module(");
        assert!(by_module.contains("sioul_core::composed::module_starts(&load_config(), tasks, uid, at)") && by_module.contains("Status::NeedsAction && !t.read_only"), "only where the engine does not, on a task to do it may write");
        let replan = body("fn replan_now(");
        assert!(replan.contains("focus_still_newest(focus_seen, sioul.shared().focus_said.load(Ordering::SeqCst))"), "a plan read before the answer never sets the focus window back");
        let tick = include_str!("backend.rs");
        assert!(tick.contains("crate::work::focus_said(&qt_time, &shared_time)"), "the window's minute shows what changed elsewhere");
        let host = include_str!("../qml/CardHost.qml");
        assert!(host.contains("panel.focusSaid(host.sioul.focusStart(uid, minutes))"), "the card says why a start failed");
    }

    /// Review 24 R24-13: ▶ on « Vos démarches » plays the sequence the tab was
    /// made with on the plan's thread (`admin_play`), never `routines()`, which
    /// makes a plan on the window's thread.
    #[test]
    fn the_admin_sequence_is_made_with_the_tab() {
        let page = include_str!("../qml/TasksPage.qml");
        let from = page.find("onPlayAdmin:").expect("the tab's ▶");
        let handler = &page[from..from + page[from..].find("onOpened").expect("its end")];
        assert!(handler.contains("admin_play") && !handler.contains("sioul.routines("), "{handler}");
        let source = include_str!("work.rs");
        let from = source.find("fn routines_shown(").expect("routines_shown");
        let body = &source[from..from + source[from..].find("\n}\n").expect("its end")];
        assert!(body.contains("admin_routine(desk)"), "made on the plan's thread with its desk");
        // Review 24 R24-17: the window's take refuses a routine taken already, before writing.
        let from = source.find("pub(crate) fn take_routine(").expect("take_routine");
        let body = &source[from..from + source[from..].find("\n}\n").expect("its end")];
        let guard = body.find("routine-taken-already").expect("the guard");
        assert!(guard < body.find("write_item").expect("its write"), "checked before anything is written");
    }

    /// Stop said with Undo (the light cards, 15 December 2026): a task card's Start
    /// stops its running timer, as the window's Stop and the notification's do,
    /// through this one path (`timelog::stop_in`); Undo runs the session on as it
    /// was (`timelog::unstop_in`), shown at once and on the notification.
    #[test]
    fn a_stop_is_said_with_undo_on_one_path() {
        let source = include_str!("work.rs");
        let from = source.find("pub(crate) fn focus_stop(").expect("focus_stop");
        let body = &source[from..from + source[from..].find("\n}\n").expect("its end")];
        assert!(body.contains("timelog::stop_said_in("), "one Stop path");
        let undo = body.find("mail::offer_back_quietly(").expect("said with Undo");
        let back = &body[undo..];
        assert!(back.contains("timelog::unstop_in("), "Undo runs the session on");
        assert!(back.contains("focus_said(qt, shared)") && back.contains("crate::calls::timer_changed(&shared.hours)"), "the undone session shows at once, here and on the notification");
        let note = include_str!("timenote.rs");
        assert!(note.contains("timelog::Press::Stop => drop(crate::work::focus_stop(qt, shared, false, \"\", \"\"))"), "the notification's Stop goes the same way");
        let card = include_str!("../qml/TaskPanel.qml");
        assert!(card.contains("panel.sioul.focusStop(false, \"\", \"\")"), "the card's Start stops the same way");
    }

    /// Start shown with no plan made (review S2): the session as written and
    /// the tasks read last give the focus window its task, its start and its
    /// length at once; nothing runs, nothing shown.
    #[test]
    fn start_shows_with_no_plan_made() {
        let dir = std::env::temp_dir().join(format!("sioul-focus-now-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let shared = Shared::default();
        assert!(plan_shown().is_none(), "no plan made");
        let mut loaded = Loaded::default();
        loaded.tasks = vec![Task { uid: "shoes".into(), title: "Polish the shoes".into(), ..Task::default() }];
        *shared.loaded_last.lock().unwrap() = Some(Arc::new(loaded));
        assert_eq!(focus_now_in(&shared, &dir, &stopped), "", "nothing runs");
        let start = 1_797_285_869;
        timelog::start_in(&dir, &stopped, &Running { task: "shoes".into(), start, planned: 15, ..Running::default() }, start).unwrap();
        let shown: serde_json::Value = serde_json::from_str(&focus_now_in(&shared, &dir, &stopped)).unwrap();
        assert_eq!((shown["task"].as_str(), shown["title"].as_str(), shown["start"].as_i64(), shown["planned"].as_u64()), (Some("shoes"), Some("Polish the shoes"), Some(start), Some(15)));
        // Paused on the card: shown paused at once.
        assert!(timelog::press_in(&dir, &stopped, timelog::Press::Pause, start + 300).unwrap());
        let shown: serde_json::Value = serde_json::from_str(&focus_now_in(&shared, &dir, &stopped)).unwrap();
        assert_eq!(shown["paused_at"].as_i64(), Some(start + 300));
        // Stopped: gone at once.
        assert!(timelog::press_in(&dir, &stopped, timelog::Press::Stop, start + 400).unwrap());
        assert_eq!(focus_now_in(&shared, &dir, &stopped), "");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The timer with tasks in the background (TODO 15p): a morning, Sioul
    /// put in the background with a return time while the shoes are taken in
    /// hand. The task in hand and, under it, one line per task in the
    /// background; nothing in hand, the lines alone; a Start that ended
    /// another task's session offers to keep it in the background, a few
    /// minutes only; a task done while in the background is no longer shown,
    /// and leaves the file once the tasks are read.
    #[test]
    fn the_timer_shows_the_task_in_hand_and_one_line_per_task_in_the_background() {
        use sioul_core::background;
        let dir = std::env::temp_dir().join(format!("sioul-focus-background-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let shared = Shared::default();
        let mut loaded = Loaded::default();
        loaded.tasks = vec![Task { uid: "sioul".into(), title: "Sioul".into(), ..Task::default() }, Task { uid: "shoes".into(), title: "Shine the shoes".into(), ..Task::default() }];
        *shared.loaded_last.lock().unwrap() = Some(Arc::new(loaded));
        let now = Timestamp::now().as_second();
        timelog::start_in(&dir, &stopped, &Running { task: "sioul".into(), start: now - 40 * 60, ..Running::default() }, now - 40 * 60).unwrap();
        background::put_in(&dir, &stopped, "sioul", now - 4 * 60, Some(now + 11 * 60), "the build runs").unwrap();
        let shown: serde_json::Value = serde_json::from_str(&focus_now_in(&shared, &dir, &stopped)).unwrap();
        assert_eq!((shown["task"].as_str(), shown["background"][0]["task"].as_str()), (Some(""), Some("sioul")), "nothing in hand, the line alone: {shown}");
        assert_eq!(shown["background"][0]["line"].as_str(), Some(say("focus-background-held", &[("title", "Sioul".into()), ("minutes", "11".into())]).as_str()));
        timelog::start_in(&dir, &stopped, &Running { task: "shoes".into(), start: now, planned: 15, ..Running::default() }, now).unwrap();
        let shown: serde_json::Value = serde_json::from_str(&focus_now_in(&shared, &dir, &stopped)).unwrap();
        assert_eq!((shown["title"].as_str(), shown["background"].as_array().map(Vec::len)), (Some("Shine the shoes"), Some(1)), "{shown}");
        assert!(shown["ended"].is_null(), "Sioul went in the background, not ended by the Start");
        // A Start on Sioul again from the shoes: the shoes' session ended, offered to stay in the background.
        background::bring_back_in(&dir, &stopped, "sioul", now + 60, false).unwrap();
        let ended = just_ended(&timelog::running_in(&dir).unwrap(), &timelog::sessions_in(&dir), &[Task { uid: "shoes".into(), title: "Shine the shoes".into(), ..Task::default() }], &background::read_in(&dir), now + 90).expect("offered");
        assert_eq!(ended.task, "shoes");
        assert!(just_ended(&timelog::running_in(&dir).unwrap(), &timelog::sessions_in(&dir), &[], &background::read_in(&dir), now + 60 + ENDED_OFFERED + 1).is_none(), "a few minutes only");
        // Done while in the background: not shown, and gone from the file once the tasks are read.
        background::put_in(&dir, &stopped, "shoes", now + 120, None, "").unwrap();
        let mut done = Loaded::default();
        done.tasks = vec![Task { uid: "sioul".into(), title: "Sioul".into(), ..Task::default() }, Task { uid: "shoes".into(), title: "Shine the shoes".into(), status: Status::Completed, completed: Some(now + 150), ..Task::default() }];
        *shared.loaded_last.lock().unwrap() = Some(Arc::new(done));
        let shown: serde_json::Value = serde_json::from_str(&focus_now_in(&shared, &dir, &stopped)).unwrap();
        assert_eq!(shown["background"].as_array().map(Vec::len), Some(0), "{shown}");
        assert!(background::read_in(&dir).held.is_empty() && background::read_in(&dir).stretches.values().any(|s| s.task == "shoes" && s.ended == "done"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Busy, the pauses to move, the spam filter's training and health ask
    /// whether a timer runs (`timelog::running`): the task in hand alone
    /// (TODO 15p). A task in the background never makes the person busy,
    /// never holds a pause, never stops a training: none of them reads it.
    #[test]
    fn only_the_task_in_hand_counts_for_busy_pauses_spam_and_health() {
        let readers = [
            ("busy.rs", include_str!("../../sioul-core/src/busy.rs")),
            ("pauses.rs", include_str!("pauses.rs")),
            ("spam.rs", include_str!("spam.rs")),
            ("health.rs", include_str!("health.rs")),
            ("sioul-cli spam/by_itself.rs", include_str!("../../sioul-cli/src/spam/by_itself.rs")),
        ];
        for (name, source) in readers {
            assert!(source.contains("timelog::running()"), "{name} asks whether a timer runs");
            assert!(!source.contains("background::"), "{name} reads the tasks in the background");
        }
    }

    /// When to come back: minutes from now, else a time of day (tomorrow when past), else when you want.
    #[test]
    fn the_time_to_come_back() {
        let now: Zoned = "2026-12-15T10:00[Europe/Paris]".parse().unwrap();
        let at = |t: &str| t.parse::<Zoned>().unwrap().timestamp().as_second();
        assert_eq!(back_at_of(15, "", &now), Some(at("2026-12-15T10:15[Europe/Paris]")));
        assert_eq!(back_at_of(0, "10:45", &now), Some(at("2026-12-15T10:45[Europe/Paris]")));
        assert_eq!(back_at_of(0, "09:30", &now), Some(at("2026-12-16T09:30[Europe/Paris]")), "past: tomorrow");
        assert_eq!((back_at_of(0, "", &now), back_at_of(0, "soon", &now)), (None, None));
    }

    /// The order of the answers about the time running (review S2): an
    /// answer queued shows only if no newer one followed; a plan's reading
    /// only if no answer came while it read; two answers in a row, the
    /// second wins whatever order the window's thread takes them in.
    #[test]
    fn the_newest_answer_about_the_time_running_wins() {
        let counter = std::sync::atomic::AtomicU64::new(0);
        // A plan starts reading; Start is pressed meanwhile and answered.
        let plan_read = counter.load(Ordering::SeqCst);
        let start = focus_said_next(&counter);
        assert!(focus_still_newest(start, counter.load(Ordering::SeqCst)), "the answer to Start shows");
        assert!(!focus_still_newest(plan_read, counter.load(Ordering::SeqCst)), "the plan read before it never sets it back");
        // Pause then Stop, their answers taken by the window in either order.
        let pause = focus_said_next(&counter);
        let stop = focus_said_next(&counter);
        assert!(!focus_still_newest(pause, counter.load(Ordering::SeqCst)), "the pause, overtaken, never shows after the stop");
        assert!(focus_still_newest(stop, counter.load(Ordering::SeqCst)));
        // A plan read after the last answer shows what it read.
        let plan_after = counter.load(Ordering::SeqCst);
        assert!(focus_still_newest(plan_after, counter.load(Ordering::SeqCst)));
        assert!(start < pause && pause < stop, "each answer has a number of its own");
    }

    /// The tasks' lists go to the window as soon as the plan is published,
    /// before the upkeeps that write after it (moves, children, supplies,
    /// the availability's mirrors, closings), which ask a plan of their own
    /// when they write; the blocks, which the plan shown must already hold,
    /// before its views; the agenda after the upkeeps, as before. Read from
    /// the sources, as this order is the first page's wait on a phone.
    #[test]
    fn the_tasks_go_to_the_window_before_the_plan_s_upkeeps() {
        let source = include_str!("work.rs");
        let from = source.find("fn replan_now(").unwrap();
        let body = &source[from..from + source[from..].find("\n}\n").unwrap()];
        let at = |what: &str| body.find(what).unwrap_or_else(|| panic!("{what} not in replan_now"));
        assert!(at("crate::blocks::upkeep(") < at("let tasks_json ="), "the blocks set right before the views");
        assert!(at("publish(PlanShown") < at("set_tasks("), "the plan published before the window hears");
        for upkeep in ["moves::module_upkeep(", "children::upkeep(", "supplies::upkeep(", "mirrors::plan_seen(", "availability_upkeep(", "pairs::module_closing(", "homecard::plan_seen("] {
            assert!(at("set_tasks(") < at(upkeep), "{upkeep}: after the tasks are sent");
            assert!(at(upkeep) < at("due.published();"), "{upkeep}: before the re-plan stops being due, as the agenda waits for it");
        }
    }

    /// « Cuisiner… » and a step said before or after its appointment write
    /// off the window's thread (the owner's rule of 15 December 2026): each
    /// invokable spawns, and returns nothing to wait on; the task card asks
    /// its file (`task-card`) rather than reading it there. The re-plan lets
    /// a cooking's turn go with its meal (R9). Read from the sources.
    #[test]
    fn a_cooking_a_step_s_side_and_the_task_card_stay_off_the_window_s_thread() {
        let backend = include_str!("backend.rs");
        for invokable in ["    fn cook_for(self: Pin<&mut Self>", "    fn set_step_after(self: Pin<&mut Self>"] {
            let from = backend.find(invokable).unwrap_or_else(|| panic!("{invokable}"));
            let body = &backend[from..from + backend[from..].find("\n    }\n").unwrap()];
            assert!(body.contains("crate::spawn_named(\"backend\", move ||"), "{invokable}: on a thread of its own");
            assert!(body.contains("QString::default()") || !body.contains("-> QString"), "{invokable}: nothing to wait on");
        }
        let source = include_str!("work.rs");
        let from = source.find("fn replan_now(").unwrap();
        let body = &source[from..from + source[from..].find("\n}\n").unwrap()];
        assert!(body.contains("sioul_core::mealtie::over(&meals_today") && body.contains("lapse_turns(&desk.loaded.tasks, now.date(), &meal_over)") && body.contains("rekey_meal_ties(&desk.loaded.tasks, &desk.settings.needs)"), "a cooking goes with its meal once it is over; ties by place re-keyed");
        // The usual meals named once in the health file, from the re-plan, never a task's path (review 99b R99b-1).
        assert!(body.contains("name_meals_once(&desk.settings.needs)"));
        // Only after the sharing brought in what waits, where health is shared (review 101 R101-1).
        let named = &source[source.find("fn name_meals_once(").unwrap()..];
        let named = &named[..named.find("\n}\n").unwrap()];
        assert!(named.find("may_name_meals(").unwrap() < named.find("needs::name_meals(").unwrap(), "the gate before the write");
        for task_path in ["pub(crate) fn set_task_meal(", "pub(crate) fn cook_for("] {
            let Some(from) = source.find(task_path) else { continue };
            let body = &source[from..from + source[from..].find("\n}\n").unwrap()];
            assert!(!body.contains("name_meals") && !body.contains("change_health"), "{task_path} writes no health");
        }
        // The task card's file, read at each open and each change: asked, never read on the window's thread.
        let panel = include_str!("../qml/TaskPanel.qml");
        let from = panel.find("    function reload() {").unwrap();
        let body = &panel[from..from + panel[from..].find("\n    }\n").unwrap()];
        assert!(!body.contains("sioul.task(") && body.contains("panel.taskAsk.againSaid()"), "the card asks its task");
        assert!(backend.contains("\"task-card\" => {") && backend.contains("Arc::new(move || work::task(&shared, &uid))"), "answered off the window's thread");
    }

    /// A routine that cooks and skips goes to its next turn once its meal of
    /// today is over (R9): `lapse_turns` asks `meal_over` of a turn of today
    /// tied to a meal, and leaves one whose meal is still to come.
    #[test]
    fn a_cooking_s_turn_goes_with_its_meal_at_the_re_plan() {
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "meal lapse", None, &["VTODO"]).unwrap();
        let zone = sioul_core::zone::current();
        let now = Zoned::now();
        let today = now.date();
        let write = |uid: &str| {
            let edit = tasks::TaskEdit { title: uid.into(), start: today.to_string(), repeat: "daily".into(), every: 1, tight: tasks::Tight::Skips, ..tasks::TaskEdit::default() };
            let path = list.dir.join(format!("{uid}.ics"));
            let text = sioul_core::mealtie::tied(&tasks::new_task(&edit, uid, &zone, &now).unwrap(), "meal:2", None, &zone, &now).unwrap();
            vdir::write_item(&path, &text).unwrap();
            Task { key: path.display().to_string(), ..tasks::read(&path, &list, &zone).unwrap() }
        };
        let (over, to_come) = (write("meal-lapse-over"), write("meal-lapse-to-come"));
        let written = lapse_turns(&[over.clone(), to_come.clone()], today, &|t: &Task| t.uid == "meal-lapse-over");
        assert_eq!(written, [PathBuf::from(&over.key)]);
        assert_eq!(tasks::turn_day(&tasks::read(Path::new(&over.key), &list, &zone).unwrap()), today.tomorrow().ok(), "its next turn, tomorrow");
        assert_eq!(tasks::turn_day(&tasks::read(Path::new(&to_come.key), &list, &zone).unwrap()), Some(today), "its meal to come: today's turn stays");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The re-plan's timing line says where its time went, in order, and
    /// when the tasks' lists were sent: times only (docs/building.md).
    #[test]
    fn the_plan_run_s_line_says_its_steps() {
        let ms = std::time::Duration::from_millis;
        assert_eq!(
            plan_run_line([ms(420), ms(130), ms(65), ms(40)], ms(700)),
            "sioul-perf: plan run: read 420 ms, planned 130 ms, upkeep 65 ms, views 40 ms; the tasks' lists sent 700 ms after the run began"
        );
    }

    /// The usual meals are named at once with no sharing or one that leaves
    /// health out, and only after this run's first good exchange where health
    /// is shared, so that another device's change of the meals is brought in
    /// first (review 101 R101-1).
    #[test]
    fn the_usual_meals_wait_for_the_first_exchange_where_health_is_shared() {
        assert!(may_name_meals(false, false, false), "no sharing: at once");
        assert!(may_name_meals(true, false, false), "health not shared: at once");
        assert!(!may_name_meals(true, true, false), "health shared, nothing exchanged yet: wait");
        assert!(may_name_meals(true, true, true), "health shared, one good exchange: named");
    }
}
