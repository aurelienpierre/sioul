// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the task pages show, in words: the next step and why, the board, the
//! list, the timeline, one task in full. The core decides and words it; the
//! window only lays it out (docs/architecture.md).
//!
//! The words follow docs/tasks.md: nothing is "overdue", "late" or "missed";
//! a date asked is said as the time left, and once passed only as the date it
//! was; a day to start that passed says nothing at all; nothing commands, and
//! nothing counts what you did not do.

use crate::projects::Project;
use crate::i18n::Translator;
use crate::links::{Kind, Related};
use crate::plan::{Column, Plan, Planned};
use crate::possible::{Held, Possible};
use crate::tasks::{Importance, Status, Task, TaskEdit};
use crate::today::{FOG_MINUTES, Weather};
use crate::whereabouts::{AWAY, How};
use fluent_bundle::FluentArgs;
use jiff::civil::Date;
use jiff::{Span, Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What every view needs.
pub struct Context<'a> {
    /// What the pages show: one kind, one category, or everything.
    pub filter: &'a Filter,
    /// Offices are open now; else, when they open, in words ("Monday at 9:00").
    pub offices: Offices,
    pub tasks: &'a [Task],
    pub plan: &'a Plan,
    pub today: Date,
    pub tr: &'a Translator,
    pub projects: &'a [Project],
    /// Minutes spent on each task, all time.
    pub spent: &'a BTreeMap<String, u32>,
    /// The last "where I stopped" line of each task.
    pub stopped: &'a BTreeMap<String, String>,
    /// The appointments here, by UID, with their earliest leg (`pairs::outings`):
    /// what a step of a composed task comes before (Now's reason, the fold's line).
    pub outings: &'a BTreeMap<String, crate::pairs::Outing>,
}

/// How the task views show a task with steps (composed tasks §7.2): folded
/// into one row, "Going to the doctor · Thu 29 Oct 14:00 · next: brush
/// teeth", unless opened; the choice kept in the window's `tasks-view.toml`,
/// never in the task. Agents and `sioul tasks` see every row (`Open`).
#[derive(Debug, Clone, Copy)]
pub enum Fold<'a> {
    /// Every step shown under its task.
    Open,
    /// Every task with steps folded but those opened, by UID.
    Opened(&'a std::collections::BTreeSet<String>),
}

impl Fold<'_> {
    fn folds(&self, uid: &str) -> bool {
        match self {
            Fold::Open => false,
            Fold::Opened(opened) => !opened.contains(uid),
        }
    }
}

/// The person filter's « Everyone » (`Filter::assignee`): every task, whoever it
/// is assigned to, chosen by the person, never the default.
pub const ANYONE: &str = "*";

/// The person filter's « Everyone but me » (`Filter::assignee`, 16 December
/// 2026): the tasks assigned to others alone (`Task::for_others`), and their
/// steps; "others" through MCP too. Never someone's id: an id is an address.
pub const OTHERS: &str = "others";

/// What the task pages show: tasks of one kind, of one category; empty, all of them.
/// The plan stays whole: a call that waits for a message still waits for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub category: String,
    /// Whom the tasks shown are assigned to: "" for the person (« Me », the
    /// default: theirs, and those that name nobody in a list of
    /// theirs, `Task::not_yours`), `ANYONE` for everyone, `OTHERS` for
    /// everyone but the person, `NONE` for the tasks that name nobody
    /// (« Personne », 22 December 2026), else someone's mail address, or a
    /// card's address for someone without one (`assignee_id`).
    #[serde(default)]
    pub assignee: String,
    /// One project ("" for all); kept apart, as the page's own choice.
    #[serde(skip)]
    pub project: String,
    /// Quiet time: what it keeps (`quiet::QuietTasks`).
    #[serde(skip)]
    pub quiet: Option<crate::quiet::QuietTasks>,
    /// Tasks made on the page since it opened, by UID, kept in view whatever
    /// the hours until you leave it (decided 3 November 2026: a task made
    /// in quiet time no longer vanishes at once), with the line its row
    /// says while the hours would hide it ("Out of these hours: back Monday
    /// at 09:00"; `CardView::comes_back`).
    #[serde(skip)]
    pub fresh: BTreeMap<String, String>,
    /// The lists the agenda filter leaves out now, by place, "account/id"
    /// (`agendas`: a work list outside work hours, or one turned off by
    /// hand): their tasks are in no view, the plan whole as ever.
    #[serde(skip)]
    pub lists_off: std::collections::BTreeSet<String>,
    /// Whether the tasks not the person's are read whatever `assignee` says
    /// (`Others`): agents' list only; never kept.
    #[serde(skip)]
    pub others: Others,
    /// What the head of Tasks asks besides (ViewHead.qml; kept with the view's
    /// display, `viewdisplay`): the states ticked (none: the open tasks, with
    /// the done ones when the list is asked for them), several categories
    /// (`NONE`: those of no category), a range of days, with a date asked or
    /// not, the tasks left out by name (those of a domain not ticked, those
    /// the words do not find, in the views that do not search), and an order
    /// reversed.
    #[serde(skip)]
    pub states: Vec<Status>,
    #[serde(skip)]
    pub categories: Vec<String>,
    #[serde(skip)]
    pub from: Option<Date>,
    #[serde(skip)]
    pub to: Option<Date>,
    #[serde(skip)]
    pub dated: Option<bool>,
    #[serde(skip)]
    pub uids_off: std::collections::BTreeSet<String>,
    #[serde(skip)]
    pub reverse: bool,
}

/// What has no category, no kind or no project, as a filter names it.
pub const NONE: &str = "none";

/// Whether a view reads the tasks not the person's (`Task::not_yours`)
/// whatever the person filter says (docs/tasks.md, "Assigned to"). They are
/// never in the plan, whatever is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Others {
    /// Yours: theirs only while the person filter names one of them, or
    /// everyone, or everyone but you (the pages' default).
    #[default]
    Left,
    /// Every task: what agents' `list` reads.
    Too,
}

impl Filter {
    /// What the views show: never a template at rest (« Quand je veux », TODO 15z),
    /// which only Search and the new-task line find (`wants_resting_too`).
    pub fn wants(&self, task: &Task) -> bool {
        !task.resting() && self.wants_resting_too(task)
    }

    /// `wants`, a template at rest included: what Search finds.
    pub fn wants_resting_too(&self, task: &Task) -> bool {
        let none = |asked: &str, empty: bool| asked == NONE && empty;
        (self.kind.is_empty() || task.kind == self.kind || none(&self.kind, task.kind.is_empty()))
            && (self.categories.is_empty() || self.categories.iter().any(|c| none(c, task.categories.is_empty()) || task.categories.iter().any(|t| t.to_lowercase() == c.to_lowercase())))
            && self.in_days(task)
            && self.dated.is_none_or(|dated| dated != task.due.is_empty())
            && !self.uids_off.contains(&task.uid)
            && (self.category.is_empty() || task.categories.iter().any(|c| c.eq_ignore_ascii_case(&self.category)))
            && match self.assignee.as_str() {
                "" | ANYONE => true,
                OTHERS => task.for_others,
                // « Personne »: the tasks that name nobody, a step of a task given to others alone left
                // out (it is theirs, `for_others`); in a list someone shares with you too.
                // A step naming nobody under a bigger task that names someone is that task's people's (N7).
                NONE => task.assigned_to.is_empty() && !task.for_others && !task.named_above,
                who => assigned_to(task, who),
            }
            && (self.project.is_empty() || task.projects.iter().any(|c| c == &self.project) || none(&self.project, task.projects.is_empty()))
            && !self.lists_off.contains(&task.list_id)
            && (self.fresh.contains_key(&task.uid) || self.quiet.as_ref().is_none_or(|quiet| quiet.keeps(task)))
            && match self.others {
                // « Me » (the person filter left as it is): yours alone; everyone, everyone
                // but you, or someone named by the filter: shown as it asks (it matched above).
                Others::Left => !task.not_yours || !self.assignee.is_empty(),
                Others::Too => true,
            }
    }

    /// Whether a task is in the days asked (`from`, `to`, both included): by its
    /// date asked, else the day it can start, else the day it was done; a task
    /// with none of them is in no range.
    fn in_days(&self, task: &Task) -> bool {
        if self.from.is_none() && self.to.is_none() {
            return true;
        }
        let started = || task.start.get(..10).and_then(|d| d.parse::<Date>().ok());
        let done = || task.completed.and_then(|at| Timestamp::from_second(at).ok()).map(|at| at.to_zoned(crate::zone::current()).date());
        task.due_date().or_else(started).or_else(done).is_some_and(|day| self.from.is_none_or(|from| day >= from) && self.to.is_none_or(|to| day <= to))
    }

    /// Whether the list shows a task by its state: the states ticked, or the
    /// open ones; done and given up, those of the last two weeks (`since`),
    /// all of them once words or days are asked (`everything`), so that an old
    /// one is found without a long list at rest.
    fn state_wanted(&self, task: &Task, done: bool, everything: bool, since: i64) -> bool {
        let recent = |at: i64| everything || at >= since;
        if self.states.is_empty() {
            return task.status.is_open() || (done && (task.status == Status::Completed && task.completed.is_some_and(|c| c >= since) || set_aside(task)));
        }
        self.states.contains(&task.status)
            && match task.status {
                Status::Completed => task.completed.map_or(everything, recent),
                Status::Cancelled => set_aside(task) || recent(task.modified),
                _ => true,
            }
    }

    /// As `wants`, whatever the hour: the person's own choices on the page and
    /// the lists turned off, not quiet time. What cannot wait today shows
    /// on Now so, before work's hours too (docs/tasks.md, "Not negotiable").
    pub fn wants_at_any_hour(&self, task: &Task) -> bool {
        Filter { quiet: None, ..self.clone() }.wants(task)
    }

    /// The line a task made on the page says while the hours would hide it; "" otherwise.
    pub fn comes_back(&self, task: &Task) -> String {
        let hidden = self.quiet.as_ref().is_some_and(|quiet| !quiet.keeps(task));
        self.fresh.get(&task.uid).filter(|_| hidden).cloned().unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty() && self.categories.is_empty() && self.from.is_none() && self.to.is_none() && self.dated.is_none() && self.uids_off.is_empty() && self.kind.is_empty() && self.category.is_empty() && self.assignee.is_empty() && self.project.is_empty() && self.quiet.is_none() && self.lists_off.is_empty()
    }

    /// Drops the kept choices that no longer match anything: a category no
    /// task carries any more, a kind no longer offered (`kinds`, by id),
    /// someone no task is assigned to any more, and returns their names, as
    /// written, for the page to say once. A kept filter on a category
    /// removed from every task showed an empty page with no sign that a
    /// filter was on (12 December 2026); a kept assignee taken off every
    /// task would do the same. With no task read yet nothing is dropped: an
    /// empty read says nothing about what exists.
    pub fn drop_vanished(&mut self, tasks: &[Task], kinds: &[String]) -> Vec<String> {
        self.drop_vanished_in(tasks, kinds, |_| true)
    }

    /// `drop_vanished`, a category checked against the tasks in view alone
    /// (`in_view`, `shown_for_categories`; decided 14 December 2026): one
    /// whose tasks left the view, a list shared by someone else unticked or
    /// another project chosen, is dropped and said once too.
    pub fn drop_vanished_in(&mut self, tasks: &[Task], kinds: &[String], shown: impl Fn(&Task) -> bool) -> Vec<String> {
        let mut dropped = Vec::new();
        if tasks.is_empty() {
            return dropped;
        }
        // Open tasks alone, as the filter offers them (`categories_of`): a category held only by done
        // tasks is dropped, never kept ticked where it cannot be unticked (review 15, nit).
        // Named `open_shown`, never `in_view`: the hours' rule's name, which areas' tests count.
        let open_shown = |t: &Task| t.status.is_open() && shown(t);
        if !self.category.is_empty() && !tasks.iter().filter(|&t| open_shown(t)).any(|t| t.categories.iter().any(|c| c.eq_ignore_ascii_case(&self.category))) {
            dropped.push(std::mem::take(&mut self.category));
        }
        for gone in self.categories.iter().filter(|c| *c != NONE && !tasks.iter().filter(|&t| open_shown(t)).any(|t| t.categories.iter().any(|own| own.to_lowercase() == c.to_lowercase()))).cloned().collect::<Vec<_>>() {
            self.categories.retain(|c| *c != gone);
            dropped.push(gone);
        }
        if !self.kind.is_empty() && self.kind != NONE && !kinds.iter().any(|k| k == &self.kind) && !tasks.iter().any(|t| t.kind == self.kind) {
            dropped.push(std::mem::take(&mut self.kind));
        }
        if !matches!(self.assignee.as_str(), "" | ANYONE | OTHERS | NONE) && !tasks.iter().any(|t| assigned_to(t, &self.assignee)) {
            dropped.push(std::mem::take(&mut self.assignee));
        }
        dropped
    }
}

impl Filter {
    /// Whether `task` is in view for the category filter (decided 14
    /// December 2026): of the project chosen ("" for every project) and on a
    /// list not left out (`lists_off`). The filter offers the categories of
    /// these tasks alone, so that the categories of a list someone else
    /// shares no longer mix with the person's own while that list is
    /// unticked. The kind, the person and the categories chosen never narrow
    /// it. (Not `in_view`: the hours' rule guard counts that name's callers.)
    pub fn shown_for_categories(&self, task: &Task) -> bool {
        (self.project.is_empty() || task.projects.iter().any(|p| p == &self.project)) && !self.lists_off.contains(&task.list_id)
    }

    /// The categories the filter offers: those of the open tasks in view
    /// (`shown_for_categories`), the most used first, each as first written.
    pub fn categories_offered(&self, tasks: &[Task]) -> Vec<String> {
        categories_of(tasks.iter().filter(|t| self.shown_for_categories(t)))
    }
}

/// The open tasks' categories among `tasks`, the most used first, each once
/// whatever its case, as first written.
pub fn categories_of<'a>(tasks: impl IntoIterator<Item = &'a Task>) -> Vec<String> {
    let mut counted: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for task in tasks.into_iter().filter(|t| t.status.is_open()) {
        for category in &task.categories {
            counted.entry(category.to_lowercase()).or_insert((0, category.clone())).0 += 1;
        }
    }
    let mut categories: Vec<(usize, String)> = counted.into_values().collect();
    categories.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
    categories.into_iter().map(|(_, c)| c).collect()
}

/// Whether `task` is assigned to `who`, as the filter names someone
/// (`assignee_id`), or by either form of their card's address.
fn assigned_to(task: &Task, who: &str) -> bool {
    task.assigned_to.iter().any(|a| assignee_id(a) == who || (!a.contact.is_empty() && crate::contacts::same_card(&a.contact, who)))
}

/// How the filter names someone a task is assigned to: their mail address,
/// else their card's address.
pub fn assignee_id(who: &crate::tasks::Assignee) -> String {
    if who.address.trim().is_empty() { who.contact.trim().to_string() } else { who.address.trim().to_lowercase() }
}

/// Someone else open tasks are assigned to, as the person filter offers
/// them (16 December 2026): what the filter keeps (`assignee_id`), their
/// name, and how many open tasks name them, the count its menu says
/// (« Alex · 20 »).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Assigned {
    pub id: String,
    pub name: String,
    pub count: usize,
}

/// The people open tasks are assigned to, for the filter: each once, the
/// most assigned first, named by `name_of` (the household's name, else as
/// first written, else their address); you (`me`) never, « Me » says you,
/// nor the lists left out (`lists_off`). A task is counted once per person,
/// as choosing them shows it (`assigned_to`).
pub fn assignees_of(tasks: &[Task], lists_off: &std::collections::BTreeSet<String>, me: &crate::tasks::Me, name_of: impl Fn(&crate::tasks::Assignee) -> String) -> Vec<Assigned> {
    let mut counted: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for task in tasks.iter().filter(|t| t.status.is_open() && !lists_off.contains(&t.list_id)) {
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for who in task.assigned_to.iter().filter(|who| !me.is(who)) {
            let id = assignee_id(who);
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }
            let named = name_of(who);
            let name = if !named.trim().is_empty() { named.trim().to_string() } else if who.name.trim().is_empty() { id.clone() } else { who.name.trim().to_string() };
            counted.entry(id).or_insert((0, name)).0 += 1;
        }
    }
    let mut out: Vec<Assigned> = counted.into_iter().map(|(id, (count, name))| Assigned { id, name, count }).collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// The tasks in the order the views list them: the plan's, then the open
/// tasks assigned to others alone, which the plan never takes
/// (`Task::for_others`), the oldest first; each once.
fn in_order<'c>(cx: &'c Context) -> Vec<&'c Task> {
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut ordered: Vec<&Task> = cx.plan.order.iter().filter_map(|u| cx.task(u)).filter(|t| seen.insert(t.uid.as_str())).collect();
    let mut theirs: Vec<&Task> = cx.tasks.iter().filter(|t| t.not_yours && t.status.is_open()).collect();
    theirs.sort_by(|a, b| (a.created, &a.title).cmp(&(b.created, &b.title)));
    ordered.extend(theirs.into_iter().filter(|t| seen.insert(t.uid.as_str())));
    // Then the templates at rest (TODO 15z), which only a search shows (`Filter::wants`).
    let mut resting: Vec<&Task> = cx.tasks.iter().filter(|t| t.resting()).collect();
    resting.sort_by_key(|a| a.title.to_lowercase());
    ordered.extend(resting.into_iter().filter(|t| seen.insert(t.uid.as_str())));
    ordered
}

/// Whether offices are open now, for tasks that need one; and the sky a
/// task's conditions are read under (`conditions::Sky`, the plan's).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Offices {
    /// Offices' usual hours are open now.
    pub open: bool,
    /// When they open next, in words; empty when open.
    pub next: String,
    /// The moment: a task's own office (its hours, `Task::office_times`, or
    /// its office's card's) is told by it.
    pub now: Option<jiff::Zoned>,
    /// The offices' cards with hours, by UID (`opening::Cards`).
    pub cards: crate::opening::Cards,
    /// Offices' usual hours (Tasks ⚙, "When offices are open").
    pub usual: Vec<crate::window::AdminWindow>,
    /// The public holidays Sioul knows: offices are closed then.
    pub holidays: std::collections::BTreeSet<jiff::civil::Date>,
    /// The sky of « De jour » and « Par temps sec » (the plan's `Settings::sky`): Now holds back
    /// a step whose conditions fail now and says until when they hold (conditions §3).
    pub sky: crate::conditions::Sky,
    /// Where the person is, and this device's kind: a step that names other places waits
    /// (`whereabouts::Here::holds_back`). The default holds nothing back.
    pub here: crate::whereabouts::Here,
}

impl Offices {
    /// Always open: for places that do not care (tests, a list).
    pub fn always() -> Offices {
        Offices { open: true, ..Offices::default() }
    }

    /// The hours a task follows (`opening::hours_for`): its own, else its office's card's, else the usual ones.
    pub fn follows(&self, task: &Task) -> crate::opening::Followed {
        crate::opening::hours_for(task, &self.cards, &self.usual)
    }

    /// Whether the office a task needs is open now: its own hours when it has
    /// some, else its office's card's, else offices' usual ones. A task
    /// needing none is always free.
    pub fn open_for(&self, task: &Task) -> bool {
        if !task.office_hours {
            return true;
        }
        let followed = self.follows(task);
        match &self.now {
            Some(now) if followed.whose != crate::opening::Whose::Usual => followed.open_until(&self.holidays, now).is_some(),
            _ => self.open,
        }
    }

    /// Whether nothing of its office holds a task back now: open, and long
    /// enough for `minutes` (`possible`).
    pub fn open_enough_for(&self, task: &Task, minutes: u32) -> bool {
        self.open_for(task) && self.closes_too_soon(task, minutes).is_none()
    }

    /// Whether the office a task needs is open at `at`, a moment to come, and long enough for `minutes`.
    pub fn open_at(&self, task: &Task, minutes: u32, at: &jiff::Zoned) -> bool {
        !task.office_hours || (self.follows(task).open_until(&self.holidays, at).is_some() && self.closes_within(task, minutes, at).is_none())
    }

    /// When the office a task needs opens next after `at`, its own, its card's or the usual ones.
    pub fn opens_for(&self, task: &Task, at: &jiff::Zoned) -> Option<jiff::Zoned> {
        self.follows(task).next_opening(&self.holidays, at)
    }

    /// The next opening after `at` long enough for `minutes`, among the next few.
    pub fn opens_enough_for(&self, task: &Task, minutes: u32, at: &jiff::Zoned) -> Option<jiff::Zoned> {
        let mut at = at.clone();
        for _ in 0..16 {
            at = self.opens_for(task, &at)?;
            if self.closes_within(task, minutes, &at).is_none() {
                return Some(at);
            }
        }
        None
    }

    /// When a task's place, asked open and followed by its card or its own
    /// hours, closes before `minutes` from now could be done there (places
    /// §5: « Ferme à 19:30 : trop court maintenant »): its closing time.
    pub fn closes_too_soon(&self, task: &Task, minutes: u32) -> Option<jiff::Zoned> {
        self.closes_within(task, minutes, self.now.as_ref()?)
    }

    /// When a task's place, asked open, closes within `minutes` from `now`
    /// (its own hours or its card's; never the usual ones): its closing time.
    fn closes_within(&self, task: &Task, minutes: u32, now: &jiff::Zoned) -> Option<jiff::Zoned> {
        if !task.office_hours {
            return None;
        }
        let followed = self.follows(task);
        if matches!(followed.whose, crate::opening::Whose::Usual | crate::opening::Whose::Unknown) {
            return None;
        }
        let close = followed.open_until(&self.holidays, now)?;
        (close.timestamp().as_second() < now.timestamp().as_second() + i64::from(minutes) * 60).then_some(close)
    }

    /// When a task's own office opens next (its hours or its card's); None for the usual hours (`next` says them).
    pub fn opening_for(&self, task: &Task) -> Option<jiff::Zoned> {
        let followed = self.follows(task);
        self.now.as_ref().filter(|_| followed.whose != crate::opening::Whose::Usual).and_then(|now| followed.next_opening(&self.holidays, now))
    }
}

impl Context<'_> {
    /// The moment the views are made at, for `possible`: what `quiet` keeps, the offices, the sky.
    fn moment<'m>(&'m self, quiet: Option<&'m crate::quiet::QuietTasks>, frames: &'m [(jiff::Zoned, jiff::Zoned, crate::quiet::Mode)]) -> crate::possible::Moment<'m> {
        crate::possible::Moment { today: self.today, quiet, offices: &self.offices, frames }
    }

    /// Whether `task` can be done now, and why not (`possible`).
    pub fn possible(&self, task: &Task) -> Option<Possible> {
        self.possible_in(task, &[])
    }

    /// The same, `frames` the hours to come, to say when what they hold back comes back.
    pub fn possible_in(&self, task: &Task, frames: &[(jiff::Zoned, jiff::Zoned, crate::quiet::Mode)]) -> Option<Possible> {
        crate::possible::possible(task, self.planned(&task.uid)?, &self.moment(self.quiet_for(task), frames))
    }

    /// The hours `task` is asked about: none for one just made on the page, kept in view whatever they are.
    fn quiet_for(&self, task: &Task) -> Option<&crate::quiet::QuietTasks> {
        self.filter.quiet.as_ref().filter(|_| !self.filter.fresh.contains_key(&task.uid))
    }

    fn task(&self, uid: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.uid == uid)
    }

    fn planned(&self, uid: &str) -> Option<&Planned> {
        self.plan.items.get(uid)
    }

    fn title(&self, uid: &str) -> String {
        self.task(uid).map(Task::named).unwrap_or_else(|| uid.to_string())
    }

    /// Whether the task `uid` was given up for good (`turns::given_up`): what
    /// waits for it is held, until it is given up too or no longer needs it.
    fn given_up(&self, uid: &str) -> bool {
        self.task(uid).is_some_and(crate::turns::given_up)
    }

    fn project_title(&self, id: &str) -> String {
        self.projects.iter().find(|c| c.id == id).map_or_else(|| id.to_string(), |c| c.title.clone())
    }

    fn args(&self, pairs: &[(&str, String)]) -> FluentArgs<'static> {
        let mut args = FluentArgs::new();
        for (name, value) in pairs {
            args.set(name.to_string(), value.clone());
        }
        args
    }

    fn say(&self, id: &str, pairs: &[(&str, String)]) -> String {
        self.tr.text(id, Some(&self.args(pairs)))
    }

    fn counted(&self, id: &str, n: usize, pairs: &[(&str, String)]) -> String {
        let mut args = self.tr.counted(n);
        for (name, value) in pairs {
            args.set(name.to_string(), value.clone());
        }
        self.tr.text(id, Some(&args))
    }
}

/// Days from `today` to `date`.
fn days_between(today: Date, date: Date) -> i64 {
    date.since(today).map_or(0, |s| i64::from(s.get_days()))
}

/// "About 15 minutes", "About an hour", "About 1 h 30".
pub fn estimate_text(tr: &Translator, minutes: u32) -> String {
    let mut args = FluentArgs::new();
    match minutes {
        0 => String::new(),
        60 => tr.text("task-estimate-hour", None),
        m if m < 60 => {
            args.set("minutes", m);
            tr.text("task-estimate-minutes", Some(&args))
        }
        m => {
            args.set("hours", m / 60);
            args.set("minutes", if m % 60 == 0 { String::new() } else { format!("{:02}", m % 60) });
            tr.text("task-estimate-hours", Some(&args))
        }
    }
}

/// "1 minute so far", "25 minutes": the minutes as a number, so the plural
/// is chosen by it (as a word, "1 minutes"); with a `date` before them.
fn minutes_text(tr: &Translator, id: &str, minutes: u32, date: Option<String>) -> String {
    let mut args = FluentArgs::new();
    args.set("minutes", minutes);
    if let Some(date) = date {
        args.set("date", date);
    }
    tr.text(id, Some(&args))
}

/// "four weeks left", "five days left", "tomorrow", "today".
fn time_left(cx: &Context, days: i64) -> String {
    match days {
        0 => cx.tr.text("task-left-today", None),
        1 => cx.tr.text("task-left-tomorrow", None),
        d if d < 14 => cx.counted("task-left-days", d as usize, &[]),
        d if d < 61 => cx.counted("task-left-weeks", (d / 7) as usize, &[]),
        d => cx.counted("task-left-months", (d / 30) as usize, &[]),
    }
}

/// A date asked as the views say it: "30 October", with its hour "30 October, 16:00".
fn due_words(cx: &Context, task: &Task, due: Date) -> String {
    let date = cx.tr.day_month(due);
    match task.due.get(11..16) {
        Some(time) => cx.say("task-due-at", &[("date", date), ("time", time.to_string())]),
        None => date,
    }
}

/// The hour a task that is not negotiable is kept before, as written on it or
/// up its chain, the nearest date asked ("08:10"); "" for a day alone.
fn firm_hour(cx: &Context, task: &Task) -> String {
    let mut at = Some(task);
    // A step of itself further up (a loop the plan drops): as far as 32 tasks up.
    for _ in 0..32 {
        let Some(t) = at else { break };
        if t.due_date().is_some() {
            return if crate::runs::date_moved(t) { String::new() } else { t.due.get(11..16).unwrap_or_default().to_string() };
        }
        at = t.parent().and_then(|p| cx.task(p));
    }
    String::new()
}

/// Now's line on what cannot wait today (`Plan::firm`): its earliest hour, and,
/// when it took room that other steps had, that the plan moved them to later
/// days. Never a count, never "late". Empty when nothing today is not negotiable.
fn firm_note(cx: &Context) -> String {
    let today: Vec<&Task> = cx.plan.firm.iter().filter(|(_, f)| f.date == cx.today).filter_map(|(uid, _)| cx.task(uid)).filter(|t| t.status.is_open() && cx.filter.wants_at_any_hour(t)).collect();
    if today.is_empty() {
        return String::new();
    }
    let hour = today.iter().map(|t| firm_hour(cx, t)).filter(|h| !h.is_empty()).min().unwrap_or_default();
    let first = if hour.is_empty() { cx.tr.text("task-firm-note-day", None) } else { cx.say("task-firm-note", &[("time", hour)]) };
    if cx.plan.eased.contains(&cx.today) { format!("{first} {}", cx.tr.text("task-firm-eased", None)) } else { first }
}

/// Now as the views read it: the moment asked (`Offices::now`), else the clock.
fn moment(cx: &Context) -> (TimeZone, i64) {
    let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
    let stamp = cx.offices.now.as_ref().map_or_else(|| Timestamp::now().as_second(), |z| z.timestamp().as_second());
    (zone, stamp)
}

/// The limit of the planned run `task` is part of, in words (`runs::limit_said`):
/// its own, else its bigger task's; None without one.
fn run_limit(cx: &Context, task: &Task) -> Option<String> {
    let mut at = Some(task);
    for _ in 0..32 {
        let t = at?;
        if let Some(by) = t.run.as_ref().and_then(|run| run.by) {
            let (zone, stamp) = moment(cx);
            let timing = cx.planned(&t.uid).and_then(|p| p.run)?;
            return Some(crate::runs::limit_said(cx.tr, by, &timing, stamp, &zone));
        }
        at = t.parent().and_then(|p| cx.task(p));
    }
    None
}

/// The date asked, as time left; once passed, only the date it was. Tied to
/// one time of a repeating event, the date being the tie's: what it comes
/// before ("Before: Team meeting, Tue 10 Nov 11:00"), and once that time passed,
/// "Was before…", never a mark (`Task::tie_passed`).
fn due_text(cx: &Context, task: &Task) -> String {
    if let Some(limit) = task.run.as_ref().filter(|run| run.by.is_some()).and_then(|_| run_limit(cx, task)) {
        return limit;
    }
    let Some(due) = task.due_date() else { return String::new() };
    if !task.status.is_open() {
        return String::new();
    }
    if !task.occurrence.is_empty()
        && task.due == task.due_written
        && let Some(outing) = crate::pairs::appointment_of(task).and_then(|uid| cx.outings.get(&uid))
    {
        let (zone, stamp) = moment(cx);
        let at = task.due_at(&zone).or_else(|| due.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())).unwrap_or(0);
        let when = crate::pairs::turn_when(at, task.due_at(&zone).is_none(), cx.tr, &zone);
        return cx.say(if task.tie_passed(stamp, &zone) { "pair-was-before" } else { "pair-before" }, &[("event", outing.title.clone()), ("when", when)]);
    }
    let days = days_between(cx.today, due);
    let date = due_words(cx, task, due);
    if days < 0 {
        return cx.say("task-date-asked", &[("date", date)]);
    }
    cx.say("task-due", &[("date", date), ("left", time_left(cx, days))])
}

/// One task, as every view shows it.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CardView {
    pub uid: String,
    pub key: String,
    pub title: String,
    pub list: String,
    pub list_id: String,
    pub color: Option<String>,
    pub column: Column,
    pub status: Status,
    pub read_only: bool,
    pub depth: usize,
    /// "About 15 minutes".
    pub estimate: String,
    /// Minutes left, for the focus timer.
    pub minutes: u32,
    /// "By 30 October: four weeks left", or "Date asked: 30 October".
    pub due: String,
    /// The date asked is within a week: a quiet mark, never red.
    pub due_soon: bool,
    /// "Waits for: Fill the form", "Waits until Thursday 15 October".
    pub waits: String,
    /// "Frees two other steps".
    pub unblocks: String,
    /// "Two of three steps left".
    pub steps: String,
    pub has_steps: bool,
    /// "Part of: The housing aid request".
    pub parent: String,
    pub parent_uid: String,
    /// "Where you stopped: the income field".
    pub stopped: String,
    /// Made on the page in hours that hide it, kept in view until you leave:
    /// "Out of these hours: back Monday at 09:00" (`Filter::fresh`); "" otherwise.
    pub comes_back: String,
    /// "45 minutes so far".
    pub spent: String,
    pub projects: Vec<String>,
    pub project_ids: Vec<String>,
    pub tags: Vec<String>,
    /// One of `tasks::KINDS`, or "".
    pub kind: String,
    /// The plan cannot keep its date at this pace, said once and calmly.
    pub tight: String,
    /// Why today gives it no time (`plan::WhyNot`), in words; "" when it does, for a task that
    /// waits (`waits` says it), and for what the plan lays nowhere.
    pub no_time: String,
    pub in_loop: bool,
    /// "Done Thursday 1 October".
    pub done_on: String,
    /// A task with steps shown as one row (`Fold`): its steps not listed under it.
    pub folded: bool,
    /// That row's line: "Thu 29 Oct 14:00 · next: brush teeth" (its appointment's
    /// time, when it prepares one, and its next step); "" otherwise.
    pub fold_line: String,
    /// "Set aside Thursday 29 October, its appointment over" (`pairs::closing`,
    /// not brought back yet): the done tasks list it with Bring back; "" otherwise.
    pub set_aside: String,
    /// How many things it links to.
    pub links: usize,
    /// How heavy, from its costs when any is rated: "light", "usual", "heavy",
    /// "rest" (it gives back); "" when none is rated (its word stands: `energy`).
    pub level: &'static str,
    /// Pinned to a time (its block, `blocks`): "Pinned: today, 14:00–14:45"; "" when not.
    pub pinned: String,
    /// The same, short, beside a pin on its row: "14:00" today, "Thu 8 Oct 10:00" another day; "" when not.
    pub pinned_time: String,
    /// A step that comes after its appointment (`Task::after`, part E6).
    pub after: bool,
    /// The word said on it (`Importance`), or its bigger task's; and in words on its row, its own
    /// alone, while it is open: "Important", "Can wait"; "" for a normal one.
    pub importance: Importance,
    pub importance_said: String,
    /// Not negotiable (`Task::non_negotiable`): Put off… offers no "Not today" (the light cards).
    pub non_negotiable: bool,
    /// It comes back (a repeat): Put off…'s Give up says it will not come back.
    pub repeats: bool,
    /// A routine (`Task::comes_back`, chores-routines §4.5): Put off… on Now's
    /// card reads its turn as the routine's own card does: « Pas aujourd'hui »
    /// or « Assez pour aujourd'hui », what its undone turn does, « Arrêter
    /// cette routine ».
    pub routine: bool,
    /// What its undone turn does: "waits", "skips", "adds" (`Tight`); "" unsaid.
    pub undone: &'static str,
    /// Minutes were spent on its open turn (`turns::worked_on_turn`: the turn's alone for a
    /// routine, none for one at rest), never read from words shown (review 23 R23-11).
    pub worked: bool,
    /// Its run is planned with a limit (`runs::limited`): « Pas aujourd'hui » puts it off, whatever its routine does.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub limited: bool,
    /// Its steps not done yet (`Planned::open_steps`): Give up gives them up too, and says how many.
    pub open_steps: usize,
}

/// Where a task is pinned, as its panel shows it.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PinView {
    /// "today, 14:00–14:45", "Thursday 8 October, 10:00–10:30".
    pub when: String,
    /// Its start on the clock, "2026-10-08T10:00": where "Do at…" opens.
    pub at: String,
    /// Its minutes, its margins aside.
    pub minutes: u32,
    /// The block's file, to open it as an event.
    pub key: String,
    /// Its calendar can only be read here.
    pub read_only: bool,
}

/// "today, 14:00–14:45", "Thursday 8 October, 10:00–10:30": a block's time in words.
fn pinned_when(cx: &Context, pin: &crate::blocks::Pin) -> String {
    let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
    let clock = |seconds: i64| Timestamp::from_second(seconds).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let (from, to) = (clock(pin.start), clock(pin.end));
    if pin.date == cx.today {
        cx.say("task-pinned-today", &[("from", from), ("to", to)])
    } else {
        cx.say("task-pinned-day", &[("day", cx.tr.day_in(pin.date, cx.today)), ("from", from), ("to", to)])
    }
}

/// Where a task is pinned, for its panel; None when it is not.
pub fn pin_view(cx: &Context, uid: &str) -> Option<PinView> {
    let pin = cx.plan.pins.get(uid)?;
    let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
    let at = Timestamp::from_second(pin.start).ok()?.to_zoned(zone).strftime("%Y-%m-%dT%H:%M").to_string();
    Some(PinView { when: pinned_when(cx, pin), at, minutes: pin.minutes(), key: pin.key.clone(), read_only: pin.read_only })
}

/// Set aside by an appointment over (`pairs::closing`) or cancelled
/// (`pairs::cancelling`), and not brought back.
fn set_aside(task: &Task) -> bool {
    task.status == Status::Cancelled && !task.set_aside.is_empty() && !task.brought_back
}

/// The words of why today gives a task no time; "" for a wait, which the card says already.
fn why_key(why: crate::plan::WhyNot) -> &'static str {
    use crate::plan::WhyNot;
    match why {
        WhyNot::Waits => "",
        WhyNot::NoHours => "task-why-no-hours",
        WhyNot::DayClosed => "task-why-day-closed",
        WhyNot::PlaceShut => "task-why-place-shut",
        WhyNot::Sky => "task-why-sky",
        WhyNot::Elsewhere => "task-why-elsewhere",
        WhyNot::DayHeavy => "task-why-day-heavy",
        WhyNot::TooShort => "task-why-too-short",
        WhyNot::DayFull => "task-why-day-full",
        WhyNot::KeptFree => "task-why-kept-free",
        // Said with its day (`on_way_said`).
        WhyNot::Trip => "",
    }
}

/// The day an errand waits for, and what it is on the way of: « Thursday, on the way to Dentist. »
fn on_way_said(cx: &Context, planned: &Planned) -> Option<String> {
    let on = planned.on_way.as_ref().filter(|on| on.day > cx.today && planned.start == Some(on.day))?;
    let day = cx.tr.day(on.day);
    let day = day.chars().next().map(|c| c.to_uppercase().chain(day.chars().skip(1)).collect::<String>()).unwrap_or_default();
    Some(if on.of.title.trim().is_empty() { cx.say("task-on-the-way", &[("day", day)]) } else { cx.say("task-on-the-way-of", &[("day", day), ("title", on.of.title.trim().to_string())]) })
}

/// A task in words.
pub fn card(cx: &Context, task: &Task) -> CardView {
    let planned = cx.planned(&task.uid).cloned().unwrap_or_default();
    // Its appointment gone (deleted, cancelled, not here yet): it waits for a date (`pairs`).
    let waits = if planned.parked {
        cx.tr.text("pair-parked", None)
    } else if !planned.waits_for.is_empty() {
        // One given up for good says so: « Attend Lancer la lessive, abandonnée » (TODO 15m).
        let titles: Vec<String> = planned.waits_for.iter().map(|u| if cx.given_up(u) { cx.say("task-waits-for-given-up", &[("title", cx.title(u))]) } else { cx.title(u) }).collect();
        cx.say("task-waits-for", &[("titles", titles.join(", "))])
    } else if let Some(day) = planned.not_before.filter(|d| *d > cx.today) {
        cx.say("task-waits-until", &[("date", cx.tr.day(day))])
    } else if let Some(at) = planned.not_before_at {
        // A wait counted to the minute that ends today (TODO 15ad): its hour.
        let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
        cx.say("task-waits-until-hour", &[("time", Timestamp::from_second(at).map(|t| t.to_zoned(zone).strftime("%H:%M").to_string()).unwrap_or_default())])
    } else {
        String::new()
    };
    let steps_total = cx.tasks.iter().filter(|t| t.parent() == Some(task.uid.as_str()) && t.status != Status::Cancelled).count();
    let steps = if steps_total > 0 && task.status.is_open() {
        cx.counted("task-steps-left", planned.open_steps, &[("total", cx.tr.count(steps_total, false, false))])
    } else {
        String::new()
    };
    let parent_uid = task.parent().unwrap_or_default().to_string();
    let parent = if parent_uid.is_empty() { String::new() } else { cx.say("task-part-of", &[("title", cx.title(&parent_uid))]) };
    let spent = cx.spent.get(&task.uid).copied().unwrap_or(0);
    let tight = match (planned.tight, task.due_date(), planned.finish) {
        // A run planned says its limit (`due_text`).
        _ if crate::runs::limited(task) => String::new(),
        // Its date behind already: said plainly, never as a pace that would pass it (nothing is « late »).
        (true, Some(due), Some(_)) if due < cx.today => cx.say("task-date-passed", &[("date", cx.tr.day_month(due))]),
        (true, Some(due), Some(_)) => cx.say("task-tight", &[("date", cx.tr.day_month(due))]),
        _ => String::new(),
    };
    let no_time = planned.why_not_today.map(why_key).filter(|key| !key.is_empty()).map(|key| cx.tr.text(key, None)).or_else(|| on_way_said(cx, &planned)).unwrap_or_default();
    let done_on = match (task.status, task.completed) {
        (Status::Completed, Some(at)) => Timestamp::from_second(at).map(|t| cx.say("task-done-on", &[("date", cx.tr.day(t.to_zoned(crate::zone::current()).date()))])).unwrap_or_default(),
        _ => String::new(),
    };
    // A mark without its end (written by 4d7bab4, or by a program that drops parameters): no date said.
    let set_aside = match Timestamp::from_second(task.set_aside_end).ok().filter(|_| task.set_aside_end > 0) {
        _ if !set_aside(task) => String::new(),
        _ if task.cancelled_with => cx.tr.text("task-cancelled-with", None),
        Some(t) => cx.say("task-set-aside-on", &[("date", cx.tr.day(t.to_zoned(crate::zone::current()).date()))]),
        None => cx.tr.text("task-set-aside-over", None),
    };
    CardView {
        uid: task.uid.clone(),
        key: task.key.clone(),
        title: if task.title.trim().is_empty() { cx.tr.text("task-untitled", None) } else { task.named() },
        list: task.list.clone(),
        list_id: task.list_id.clone(),
        color: task.color.clone(),
        column: planned.column,
        status: task.status,
        read_only: task.read_only,
        depth: planned.depth,
        estimate: if steps_total > 0 { String::new() } else { estimate_text(cx.tr, task.estimate) },
        minutes: planned.left,
        due: due_text(cx, task),
        due_soon: task.status.is_open() && task.asked_by().is_some_and(|d| (0..=7).contains(&days_between(cx.today, d))) && !{
            let (zone, stamp) = moment(cx);
            task.tie_passed(stamp, &zone)
        },
        waits,
        unblocks: if planned.unblocks > 0 && task.status.is_open() { cx.counted("task-unblocks", planned.unblocks, &[]) } else { String::new() },
        steps,
        has_steps: steps_total > 0,
        parent,
        parent_uid,
        stopped: cx.stopped.get(&task.uid).filter(|s| !s.is_empty() && task.status.is_open()).map(|s| cx.say("task-stopped", &[("text", s.clone())])).unwrap_or_default(),
        comes_back: cx.filter.comes_back(task),
        spent: if spent > 0 { minutes_text(cx.tr, "task-spent-time", spent, None) } else { String::new() },
        projects: task.projects.iter().map(|c| cx.project_title(c)).collect(),
        project_ids: task.projects.clone(),
        tags: task.categories.clone(),
        kind: task.kind.clone(),
        tight,
        no_time,
        in_loop: planned.in_loop,
        after: task.after,
        importance: if task.priority > 0 { Importance::of(task.priority) } else { crate::tasks::importance_above(cx.tasks, task) },
        importance_said: match Importance::of(task.priority) {
            Importance::Normal => String::new(),
            said if task.status.is_open() => cx.tr.text(&format!("task-importance-{}", said.id()), None),
            _ => String::new(),
        },
        non_negotiable: crate::runs::firm(task, cx.today),
        repeats: !task.repeat.is_empty(),
        routine: task.comes_back(),
        undone: if task.comes_back() { task.tight.word() } else { "" },
        // A bigger task's with its steps': a timer runs on the step being done.
        worked: if steps_total > 0 { crate::turns::worked_now(task, cx.tasks, cx.spent) } else { crate::turns::worked_on_turn(task, spent) } > 0,
        limited: crate::runs::limited(task),
        open_steps: planned.open_steps,
        done_on,
        folded: false,
        fold_line: String::new(),
        set_aside,
        // A cooking's tie to its meal is said on its own line, never counted among its links (review 99).
        links: task.links.iter().filter(|l| !crate::mealtie::is_meal_link(l)).count() + task.contacts.len(),
        level: task.demands.level().map_or("", crate::demands::Level::id),
        // A cooking tied to a meal says where it is laid, as a pin does: « Avant le repas : aujourd'hui, 19:00 – 19:30 » (`Plan::cooking`).
        pinned: cx.plan.pins.get(&task.uid).map(|pin| cx.say("task-pinned", &[("when", pinned_when(cx, pin))])).or_else(|| cx.plan.cooking.get(&task.uid).map(|pin| cx.say("meal-cook-pinned", &[("when", pinned_when(cx, pin))]))).unwrap_or_default(),
        pinned_time: cx.plan.pins.get(&task.uid).or_else(|| cx.plan.cooking.get(&task.uid)).map(|pin| pinned_short(cx, pin)).unwrap_or_default(),
    }
}

/// The next open step of a task with steps, in their sequence, the first of
/// its own steps when it has open ones (a step of a step), however far down.
fn next_step<'a>(cx: &Context<'a>, task: &Task) -> Option<&'a Task> {
    let mut at = task.uid.clone();
    let mut found = None;
    for _ in 0..8 {
        let Some(step) = crate::tasks::steps_of(cx.tasks, &at).into_iter().find(|s| s.status.is_open()) else { break };
        found = Some(step);
        at = step.uid.clone();
    }
    found
}

/// A folded row's line (`Fold`): its appointment's time when it prepares
/// one, still to come, and its next step.
fn fold_line(cx: &Context, task: &Task) -> String {
    let (zone, stamp) = moment(cx);
    let when = crate::pairs::outing_of(task, cx.tasks, cx.outings).filter(|o| o.start > stamp).and_then(|o| Timestamp::from_second(o.start).ok()).map(|t| cx.tr.date(&t.to_zoned(zone), true));
    let next = next_step(cx, task).map(|s| cx.say("task-fold-next", &[("title", s.named())]));
    when.into_iter().chain(next).collect::<Vec<_>>().join(" · ")
}

/// "14:00" today, "Thu 8 Oct 10:00" another day: where a task is pinned, beside a pin on its row.
fn pinned_short(cx: &Context, pin: &crate::blocks::Pin) -> String {
    let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
    let Ok(start) = Timestamp::from_second(pin.start).map(|t| t.to_zoned(zone)) else { return String::new() };
    if pin.date == cx.today { start.strftime("%H:%M").to_string() } else { cx.tr.date(&start, true) }
}

/// The Now page: the next step, why, and the one after it.
#[derive(Debug, Clone, Default, Serialize)]
pub struct NowView {
    pub weather: Weather,
    /// "Steps that need an open office come back Monday at 9:00."
    pub office_note: String,
    /// Steps held back by their sky (« De jour », « Par temps sec »): when they fit again, in words.
    pub sky_note: String,
    /// Where the person is and how it is known (`here_view`): None while nothing of it is declared.
    pub place: Option<HereView>,
    /// "2 steps wait for another place.": those their place alone holds back now.
    pub place_note: String,
    /// The same apart, for who may not see every task (agents): each that cannot wait, by its uid,
    /// and the count.
    #[serde(skip)]
    pub place_firm: Vec<(String, String)>,
    #[serde(skip)]
    pub place_held: String,
    /// Said when only steps tied to what was put off are free: "Only steps tied to what you put off are free now."
    pub tied_note: String,
    /// What the day's weather changes, in a sentence; empty when clear.
    pub weather_note: String,
    /// What cannot wait today comes first (`Plan::firm`, docs/tasks.md, "Not
    /// negotiable"), and, when it took room, that the plan moved other steps
    /// to later days; empty when nothing today is not negotiable.
    pub firm_note: String,
    pub now: Option<CardView>,
    /// Why this one: short sentences.
    pub why: Vec<String>,
    /// Several steps were equal: Sioul picked.
    pub picked: String,
    pub then: Option<CardView>,
    /// Up to two other steps free to start, behind a key.
    pub others: Vec<CardView>,
    /// Other steps started.
    pub started: Vec<CardView>,
    /// "Three things are started. Finish or park one?"
    pub wip: String,
    /// When nothing is free to start: what is going on, in a sentence.
    pub empty: String,
    pub loops: Vec<String>,
    /// Done this week, newest first.
    pub done_week: Vec<CardView>,
    /// Tagged `joy` and free to start: offered, never proposed.
    pub joy: Vec<CardView>,
    /// After a heavy step done within two hours: something that gives back (energy "rest"), offered.
    pub rest: Option<CardView>,
    /// « Plus tard aujourd'hui »: the tasks put back for later today (« Pas
    /// maintenant »), each kept in sight with its tick (tasks-availability §4.4).
    pub put_back: Vec<CardView>,
}

impl NowView {
    /// What waits for another place, of the tasks `shown` lets through: those that cannot wait by
    /// their name, the others counted.
    pub fn place_said(&self, shown: impl Fn(&str) -> bool) -> String {
        let firm = self.place_firm.iter().filter(|(uid, _)| shown(uid)).map(|(_, line)| line.as_str());
        firm.chain(Some(self.place_held.as_str()).filter(|n| !n.is_empty())).collect::<Vec<_>>().join(" ")
    }
}

/// Where the person is, as Now says it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct HereView {
    /// "Home: seen by your devices since 18:30."
    pub line: String,
    /// `me/<id>`, `away`, or "" when unknown.
    pub place: String,
    /// "said", "seen", "supposed", "unknown" (`whereabouts::How`).
    pub how: &'static str,
    /// What « I am here » offers: each of their places, then elsewhere.
    pub choices: Vec<HereChoice>,
}

/// One place « I am here » may say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct HereChoice {
    pub id: String,
    pub name: String,
}

/// Where the person is, in a line, with what they may say instead: once a place of theirs is
/// recognised by something, their hours name one, or they said where they are. A home's address
/// asks nothing, nor does a task to be done there.
fn here_view(cx: &Context) -> Option<HereView> {
    let here = &cx.offices.here;
    if here.book.is_empty() || (here.at.how == How::Unknown && !here.book.has_signs()) {
        return None;
    }
    let (zone, _) = moment(cx);
    let clock = |at: i64| Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone())).map_or_else(|_| String::new(), |t| if t.date() == cx.today { t.strftime("%H:%M").to_string() } else { cx.tr.when(&t) });
    let place = here.book.said(&here.at.place, cx.tr);
    let line = match here.at.how {
        How::Said => cx.say("where-said", &[("place", place), ("since", clock(here.at.since)), ("until", clock(here.at.until))]),
        How::Seen => cx.say("where-seen", &[("place", place), ("since", clock(here.at.since))]),
        How::Supposed => cx.say("where-supposed", &[("place", place)]),
        How::Unknown => cx.tr.text("where-unknown", None),
    };
    let choices = here.book.places().iter().map(|p| p.id.as_str()).chain([AWAY]).map(|id| HereChoice { id: id.to_string(), name: here.book.said(id, cx.tr) }).collect();
    Some(HereView { line, place: here.at.place.clone(), how: here.at.how.id(), choices })
}

/// Where a task is to be done, in words: « Home or With a computer »; "" when it names none of the
/// person's places.
fn done_where(cx: &Context, task: &Task) -> String {
    either(task.place.mine.iter().map(|token| cx.offices.here.book.said(token, cx.tr)), cx.tr)
}

/// Alternatives in words, « A or B », those with no word left out.
pub fn either(words: impl IntoIterator<Item = String>, tr: &Translator) -> String {
    words.into_iter().filter(|w| !w.is_empty()).reduce(|first, second| {
        let mut args = FluentArgs::new();
        args.set("first", first);
        args.set("second", second);
        tr.text("task-place-either", Some(&args))
    }).unwrap_or_default()
}

/// The steps free to start but for their place: the person is elsewhere, or this device is no
/// computer. Those the hours or anything else would hold all the same are not among them.
fn placed_elsewhere<'a>(cx: &'a Context<'a>, aside: &std::collections::BTreeSet<String>) -> Vec<&'a Task> {
    let here = &cx.offices.here;
    if *here == crate::whereabouts::Here::default() {
        return Vec::new();
    }
    let anywhere = Offices { here: crate::whereabouts::Here::default(), ..cx.offices.clone() };
    let any_hour = Filter { quiet: None, ..cx.filter.clone() };
    let mut seen = std::collections::BTreeSet::new();
    cx.plan
        .ready
        .iter()
        .filter(|uid| !aside.contains(*uid) && seen.insert(uid.as_str()))
        .filter_map(|uid| cx.task(uid))
        .filter(|t| any_hour.wants(t) && here.holds_back(&t.place))
        .filter(|t| cx.planned(&t.uid).is_some_and(|p| !p.tie.firm && crate::possible::of_tie(t, &p.tie, p.left, &crate::possible::Moment { offices: &anywhere, ..cx.moment(cx.quiet_for(t), &[]) }).now()))
        .collect()
}

/// The open tasks that wait for this one, further down too, with a date
/// asked still ahead: (title, date), the soonest first.
fn dates_after(cx: &Context, uid: &str) -> Vec<(String, String, Date)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![uid.to_string()];
    let mut found = Vec::new();
    while let Some(at) = stack.pop() {
        for next in cx.plan.items.values().filter(|p| p.waits_for.contains(&at)) {
            if seen.insert(next.uid.clone()) {
                stack.push(next.uid.clone());
                // Its own date, or its bigger task's: the step that waits is named, not the bigger task.
                let step = cx.title(&next.uid);
                let mut at = cx.task(&next.uid);
                while let Some(task) = at {
                    if let Some(due) = task.due_date().filter(|d| *d >= cx.today) {
                        let whole = if task.uid == next.uid { String::new() } else { task.title.clone() };
                        found.push((step.clone(), whole, due));
                        break;
                    }
                    at = task.parent().and_then(|p| cx.task(p));
                }
            }
        }
    }
    found.sort_by_key(|(_, _, d)| *d);
    found
}

/// Whether two steps rank alike, before their titles and ages break the
/// tie; two steps of one bigger task never do: their sequence says which.
fn alike(a: &Planned, b: &Planned, ta: &Task, tb: &Task) -> bool {
    let siblings = ta.parent().is_some() && ta.parent() == tb.parent();
    !siblings && a.latest_start == b.latest_start && a.unblocks == b.unblocks && ta.priority == tb.priority && a.importance == b.importance && a.left == b.left && ta.status == tb.status
}

/// Why a step of a composed task comes now (§7.2): "Second step of “Going
/// to the doctor”.", then "It comes before Bus 24 at 13:10." when its task
/// prepares an appointment still to come (its earliest leg, else itself),
/// never for a step that comes after it. Empty for a task of its own.
fn step_reason(cx: &Context, step: &Task, stamp: i64, zone: &TimeZone) -> Vec<String> {
    let Some(whole) = step.parent().and_then(|p| cx.task(p)) else { return Vec::new() };
    let mut said = Vec::new();
    let place = crate::tasks::steps_of(cx.tasks, &whole.uid).iter().filter(|s| s.status != Status::Cancelled).position(|s| s.uid == step.uid);
    if let Some(place) = place {
        said.push(cx.counted("task-why-step", place + 1, &[("whole", whole.title.clone())]));
    }
    if !step.after
        && let Some(outing) = crate::pairs::outing_of(step, cx.tasks, cx.outings).filter(|o| o.start > stamp)
    {
        let (what, at) = outing.leg.clone().filter(|(_, at)| *at > stamp).unwrap_or_else(|| (outing.title.clone(), outing.start));
        if let Ok(at) = Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone())) {
            let today = cx.offices.now.as_ref().map_or(cx.today, jiff::Zoned::date);
            said.push(if at.date() == today { cx.say("task-why-before", &[("what", what), ("time", at.strftime("%H:%M").to_string())]) } else { cx.say("task-why-before-on", &[("what", what), ("date", cx.tr.date(&at, false))]) });
        }
    }
    said
}

/// The plan's tasks free to start that the page's choices, this hour and this
/// device let through, in the plan's order, each with what still holds it
/// back (its office, the sky, the day's room: `possible`); a task put off
/// today among them, its hours looked at as the others' (`now` sets it apart).
fn free_now<'a>(cx: &Context<'a>) -> Vec<(&'a Task, Option<Held>)> {
    let any_hour = Filter { quiet: None, ..cx.filter.clone() };
    let by_uid: std::collections::HashMap<&str, &'a Task> = cx.tasks.iter().rev().map(|t| (t.uid.as_str(), t)).collect();
    // A routine at rest the plan offers as a prerequisite (review 18 R18-4) shows as any step.
    let chosen = |t: &Task| any_hour.wants(t) || (cx.plan.offered_at_rest.contains(&t.uid) && any_hour.wants_resting_too(t));
    let ready = cx.plan.ready.iter().filter_map(|uid| by_uid.get(uid.as_str()).copied()).filter(|t| chosen(t));
    ready
        .filter_map(|t| {
            let planned = cx.planned(&t.uid)?;
            let tie = crate::possible::Tie { put_off: false, ..planned.tie.clone() };
            let held = crate::possible::of_tie(t, &tie, planned.left, &cx.moment(cx.quiet_for(t), &[])).held;
            (!matches!(held, Some(Held::Elsewhere | Held::Hours))).then_some((t, held))
        })
        .collect()
}

/// « Que faire en attendant ? »: the tasks that can be done now, as Now
/// offers them, in the plan's order; none put off today.
pub fn meanwhile_from<'a>(cx: &Context<'a>, aside: &std::collections::BTreeSet<String>) -> Vec<&'a Task> {
    free_now(cx).into_iter().filter(|(t, held)| !aside.contains(&t.uid) && matches!(held, None | Some(Held::DayFull))).map(|(t, _)| t).collect()
}

/// What is offered in free time (docs/pauses.md): the open tasks that can be
/// done now, what is optional among them, in no order of its own; those of a
/// list kept out of the plan too, which the plan is not asked about.
pub fn leisure_now<'a>(cx: &Context<'a>) -> Vec<&'a Task> {
    cx.tasks.iter().filter(|t| free_out_of_plan_too(cx, t)).collect()
}

/// Whether `task` can be done now, asked of a list kept out of the plan too:
/// there, a bigger task whose steps are open is done through them, as in the
/// plan (`Tie::asked`).
fn free_out_of_plan_too(cx: &Context, task: &Task) -> bool {
    let free = cx.planned(&task.uid).filter(|p| task.status.is_open() && p.open_steps == 0 && crate::possible::of_tie(task, &p.tie, p.left, &cx.moment(cx.quiet_for(task), &[])).now());
    free.is_some_and(|p| p.tie.asked || !cx.tasks.iter().any(|t| t.status.is_open() && t.parent() == Some(task.uid.as_str())))
}

pub fn now(cx: &Context, weather: Weather, aside: &std::collections::BTreeSet<String>) -> NowView {
    let mut view = NowView { weather, ..NowView::default() };
    // Not negotiable and kept today (`Plan::firm`): first, in order, whatever the weather and the hour.
    let firm_today = |t: &Task| cx.plan.firm.get(&t.uid).is_some_and(|f| f.date == cx.today);
    // Whether each can be done now (`possible`), as every reader asks it; what was put off is looked
    // at on its own (`aside`), and a task made on the page is kept in view whatever the hours.
    let ready: Vec<(&Task, Option<Held>)> = free_now(cx);
    view.place = here_view(cx);
    let placed = placed_elsewhere(cx, aside).len();
    if placed > 0 {
        view.place_held = cx.counted("task-place-held", placed, &[]);
    }
    let held: BTreeMap<&str, Held> = ready.iter().filter_map(|(t, held)| Some((t.uid.as_str(), (*held)?))).collect();
    let held = |t: &Task| held.get(t.uid.as_str()).copied();
    let ready: Vec<&Task> = ready.into_iter().map(|(t, _)| t).collect();
    // What was put off takes its stream with it for the day: what comes next is not tied to it.
    let aside_streams: std::collections::BTreeSet<usize> = aside.iter().filter_map(|u| cx.plan.streams.get(u)).copied().collect();
    let untied = |t: &&Task| cx.plan.streams.get(&t.uid).is_none_or(|s| !aside_streams.contains(s));
    // A call to an office waits for its office to open: said once, quietly,
    // with the soonest opening among them.
    // A place that closes before the step could be done there is closed for it (places §5).
    let doable = |t: &Task| crate::possible::doable(t, cx.planned(&t.uid).map_or(0, |p| p.left));
    let too_soon = |t: &Task| cx.offices.closes_too_soon(t, doable(t));
    // A step whose daylight or dry weather fails now waits for them (conditions §3); « Commencer »
    // on its card is never refused.
    let sky_now = cx.offices.now.as_ref().map(|z| z.timestamp().as_second());
    let of = |reason: Held| ready.iter().copied().filter(move |t| held(t) == Some(reason) && !aside.contains(&t.uid)).collect::<Vec<&Task>>();
    let closed = of(Held::OfficeClosed);
    // Held by the sky alone: when the soonest of them fits again, in words (« Pluie jusqu'à 15:00 »).
    let by_sky = of(Held::Sky);
    if !by_sky.is_empty()
        && let (Some(at), Some(now)) = (sky_now, cx.offices.now.as_ref())
    {
        let next = by_sky.iter().filter_map(|t| crate::conditions::next_fit(t, at, doable(t), &cx.offices.sky, now.time_zone())).min();
        view.sky_note = match next.and_then(|n| jiff::Timestamp::from_second(n).ok()).map(|n| n.to_zoned(now.time_zone().clone())) {
            Some(when) => cx.say("task-sky-held", &[("when", cx.tr.when(&when))]),
            None => cx.tr.text("task-sky-held-later", None),
        };
    }
    if !closed.is_empty() {
        let own = closed.iter().filter_map(|t| cx.offices.opening_for(t)).min_by_key(jiff::Zoned::timestamp);
        let usual = closed.iter().any(|t| cx.offices.follows(t).whose == crate::opening::Whose::Usual);
        let place = |t: &&Task| !t.place.contact.trim().is_empty() && matches!(cx.offices.follows(t).whose, crate::opening::Whose::Card { .. });
        // Its place's card: the sixth reason, « Son lieu est fermé », with the hour it opens; open
        // but closing too soon, said with its name and its hour (places §5).
        let short = closed.iter().find_map(|t| too_soon(t).filter(|_| cx.offices.open_for(t)).map(|close| (*t, close)));
        view.office_note = match (short, usual) {
            (Some((t, close)), false) if closed.len() == 1 => {
                let name = match cx.offices.follows(t).whose {
                    crate::opening::Whose::Card { name, .. } => name,
                    _ => String::new(),
                };
                cx.say("task-place-closes-soon", &[("place", name), ("time", close.strftime("%H:%M").to_string())])
            }
            _ => {
                let when = match own {
                    Some(own) if !usual => cx.tr.when(&own),
                    _ => cx.offices.next.clone(),
                };
                if !usual && closed.iter().all(place) { cx.say("task-place-closed", &[("when", when)]) } else { cx.say("task-office-closed", &[("when", when)]) }
            }
        };
    }
    let not_aside: Vec<&Task> = ready.iter().copied().filter(|t| !aside.contains(&t.uid) && matches!(held(t), None | Some(Held::DayFull))).collect();
    let others: Vec<&Task> = not_aside.iter().copied().filter(untied).collect();
    if others.is_empty() && !not_aside.is_empty() {
        view.tied_note = cx.tr.text("task-only-tied", None);
    }
    let free: Vec<&Task> = if others.is_empty() { not_aside } else { others };
    let can_wait = |t: &Task| cx.planned(&t.uid).is_some_and(|p| p.importance == Importance::CanWait);
    // "Not now" (`Plan::later`; tasks-availability rule 3, T5): a task of the day put back after the
    // day's others and before any other day's, of no day after every other (`today::put_back_in`,
    // the plan's own helper); a step before its free siblings too, and on a fog day as well.
    let free: Vec<&Task> = crate::today::put_back_in(&free, |t| cx.plan.later.contains(&t.uid), |t| of_the_day(cx, t) && !can_wait(t));
    // A step pinned to a time later (its block, `blocks`; or a time given today
    // by a drag before blocks) waits for it: the others come first; it is still
    // proposed when nothing else is free.
    let stamp = cx.offices.now.as_ref().map_or_else(|| Timestamp::now().as_second(), |z| z.timestamp().as_second());
    let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
    // A cooking tied to a meal waits for its meal's getting-ready time the same way (`Plan::cooking`).
    // An errand waits the same way for the hour today's layout gives it, or for another day when it
    // gives none (`Plan::errand_hours`; docs/tasks.md, "Errands and places"): never one under way or
    // not negotiable, nor those of the place the person is supposed to be at, which come first.
    let soon = stamp + 15 * 60;
    let stop = |t: &Task| cx.plan.items.get(&t.uid).map_or("", |p| p.stop.as_str());
    let here = crate::itinerary::supposed_at(cx.tasks, stamp, |t| if cx.planned(&t.uid).is_some_and(|p| p.waits_its_turn(t)) { "" } else { stop(t) });
    let at_hand = |t: &Task| here.contains(stop(t)) && !cx.plan.later.contains(&t.uid);
    let hours = cx.plan.errand_hours.as_ref().filter(|(date, _)| *date == cx.today).map(|(_, hours)| hours);
    let errand_waits = |t: &Task| hours.is_some_and(|hours| cx.planned(&t.uid).is_some_and(|p| !p.errand.is_empty()) && hours.get(&t.uid).is_none_or(|at| *at > soon)) && t.status != Status::InProcess && !firm_today(t) && !at_hand(t);
    let (later, sooner): (Vec<&Task>, Vec<&Task>) = free.into_iter().partition(|t| cx.plan.pins.get(&t.uid).or_else(|| cx.plan.cooking.get(&t.uid)).map_or_else(|| t.at_on(cx.today, &zone), |pin| Some(pin.start)).map_or_else(|| errand_waits(t), |at| at > soon));
    let (first, sooner): (Vec<&Task>, Vec<&Task>) = if here.is_empty() { (Vec::new(), sooner) } else { sooner.into_iter().partition(|t| firm_today(t) || at_hand(t)) };
    let (firm, there): (Vec<&Task>, Vec<&Task>) = first.into_iter().partition(|t| firm_today(t));
    let free: Vec<&Task> = firm.into_iter().chain(there).chain(sooner).chain(later).collect();
    // Fog: only small steps; if none is small, the smallest; what cannot wait, all the same.
    let candidates: Vec<&Task> = if weather == Weather::Fog {
        let held: Vec<&Task> = free.iter().copied().filter(|t| firm_today(t)).collect();
        let small: Vec<&Task> = free.iter().copied().filter(|t| cx.planned(&t.uid).is_some_and(|p| p.left <= FOG_MINUTES)).collect();
        if !held.is_empty() {
            held
        } else if small.is_empty() {
            // The smallest; one put back for later only when nothing else is free.
            free.iter().copied().min_by_key(|t| (cx.plan.later.contains(&t.uid), can_wait(t), cx.planned(&t.uid).map_or(u32::MAX, |p| p.left))).into_iter().collect()
        } else {
            small
        }
    } else {
        free.clone()
    };
    view.firm_note = firm_note(cx);
    view.weather_note = match weather {
        Weather::Clear => String::new(),
        Weather::Haze => cx.tr.text("task-weather-haze-note", None),
        Weather::Fog => cx.tr.text("task-weather-fog-note", None),
    };
    if let Some(first) = candidates.first() {
        let planned = cx.planned(&first.uid).cloned().unwrap_or_default();
        let mut why = Vec::new();
        let firm = firm_today(first);
        if first.status == Status::InProcess {
            why.push(cx.tr.text("task-why-started", None));
        }
        let own_due = first.due_date().filter(|d| *d >= cx.today).filter(|_| {
            let (zone, stamp) = moment(cx);
            !first.tie_passed(stamp, &zone)
        });
        // A run planned for an evening: when it must be begun, never as a date.
        if let Some(limit) = run_limit(cx, first) {
            why.push(limit);
        }
        if let Some(due) = own_due {
            why.push(cx.say("task-why-due", &[("date", due_words(cx, first, due)), ("left", time_left(cx, days_between(cx.today, due)))]));
        }
        // A date further down the chain, sooner than its own: the reason it comes now.
        if let Some((title, whole, due)) = dates_after(cx, &first.uid).into_iter().find(|(_, _, d)| own_due.is_none_or(|own| d < &own)) {
            if whole.is_empty() {
                why.push(cx.say("task-why-chain", &[("title", title), ("date", cx.tr.day_month(due))]));
            } else {
                why.push(cx.say("task-why-chain-part", &[("title", title), ("whole", whole), ("date", cx.tr.day_month(due))]));
            }
        }
        if planned.unblocks > 0 {
            why.push(cx.counted("task-why-unblocks", planned.unblocks, &[]));
        }
        // Heavy on a foggy day: only because nothing else is free.
        if crate::capacity::level_of(first) == crate::demands::Level::Heavy && weather == Weather::Fog && !firm {
            why.push(cx.tr.text("task-why-heavy-fog", None));
        }
        // Its conditions: until when they hold (« Sec jusqu'à 15:00 · jour jusqu'à 16:25 », conditions §3).
        if let (Some(at), Some(now)) = (sky_now, cx.offices.now.as_ref()) {
            let (dry, light) = crate::conditions::holds_until(first, at, &cx.offices.sky, now.time_zone());
            let hour = |t: i64| jiff::Timestamp::from_second(t).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
            // The day too when it is not today (review 20, R20-7): « Sec jusqu'à demain 15:00 ».
            let dry_line = |t: i64| {
                let Ok(end) = jiff::Timestamp::from_second(t).map(|t| t.to_zoned(now.time_zone().clone())) else { return String::new() };
                let days = (end.date() - now.date()).get_days();
                match days {
                    ..=0 => cx.say("task-why-dry-until", &[("time", hour(t))]),
                    1 => cx.say("task-why-dry-until-tomorrow", &[("time", hour(t))]),
                    _ => cx.say("task-why-dry-until-on", &[("weekday", cx.tr.text(&format!("weekday-{}", end.weekday().to_monday_one_offset()), None)), ("time", hour(t))]),
                }
            };
            let parts: Vec<String> = [dry.map(dry_line).filter(|l| !l.is_empty()), light.map(|t| cx.say("task-why-light-until", &[("time", hour(t))]))].into_iter().flatten().collect();
            if !parts.is_empty() {
                let line = parts.join(" · ");
                let mut letters = line.chars();
                why.push(letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default());
            }
        }
        // An errand the day lays after a rough way: when to leave, and that way (docs/tasks.md, "Trips").
        if let (Some(&(at, minutes, wind)), Some(way), Some(now)) = (cx.plan.leaves.get(&first.uid), first.way.or(cx.plan.way), cx.offices.now.as_ref())
            && at >= now.timestamp().as_second()
        {
            let about = crate::itinerary::about_in_wind(minutes, way, wind, cx.tr);
            why.push(cx.say("task-why-leave", &[("time", crate::timeline::clock(at, now.time_zone())), ("about", about)]));
        }
        // Its place closes within the hour after it could be done: « Ferme bientôt », with its hour (places §5).
        if let Some(close) = cx.offices.closes_too_soon(first, doable(first).saturating_add(60)) {
            why.push(cx.say("task-why-closes-soon", &[("time", close.strftime("%H:%M").to_string())]));
        }
        // A step of a composed task (§7.2): which step of what, and what it comes before; never
        // a count of what is left.
        why.splice(0..0, step_reason(cx, first, stamp, &zone));
        // What cannot wait comes first, and says so first.
        if firm {
            let hour = firm_hour(cx, first);
            why.insert(0, if hour.is_empty() { cx.tr.text("task-why-firm-day", None) } else { cx.say("task-why-firm", &[("time", hour)]) });
        }
        // In sight though the person is elsewhere (`possible`: not negotiable): where it is to be done.
        if cx.offices.here.holds_back(&first.place) {
            why.insert(usize::from(firm), cx.say("task-why-place", &[("place", done_where(cx, first))]));
        }
        // What its word decided: put before others that are not as important, or offered since nothing
        // else can be done now.
        let passed = |t: &&Task| cx.planned(&t.uid).is_some_and(|p| p.importance > planned.importance);
        if planned.importance == Importance::CanWait && free.iter().all(|t| can_wait(t)) {
            why.insert(0, cx.tr.text("task-why-can-wait", None));
        } else if planned.importance == Importance::Important && !firm && !planned.near && first.status != Status::InProcess && candidates.iter().any(passed) {
            let own = if first.priority > 0 { Importance::of(first.priority) } else { crate::tasks::importance_above(cx.tasks, first) } == Importance::Important;
            why.insert(0, cx.tr.text(if own { "task-why-important" } else { "task-why-important-after" }, None));
        }
        if why.is_empty() {
            why.push(cx.tr.text("task-why-free", None));
        }
        view.why = why;
        if let Some(second) = candidates.get(1)
            && let (Some(a), Some(b)) = (cx.planned(&first.uid), cx.planned(&second.uid))
            && alike(a, b, first, second)
        {
            view.picked = cx.tr.text("task-picked", None);
        }
        view.now = Some(card(cx, first));
        // Then: the step after it in its task, when it has one; else the plan's next.
        let next_in_task = first.parent().and_then(|p| crate::tasks::steps_of(cx.tasks, p).into_iter().skip_while(|s| s.uid != first.uid).skip(1).find(|s| s.status.is_open() && (can_wait(first) || !can_wait(s))));
        if weather != Weather::Fog {
            view.then = next_in_task.or_else(|| candidates.get(1).copied()).map(|t| card(cx, t));
            let then = view.then.as_ref().map(|c| c.uid.clone());
            view.others = candidates.iter().skip(1).filter(|t| then.as_deref() != Some(t.uid.as_str())).take(2).map(|t| card(cx, t)).collect();
        } else if let Some(next) = next_in_task {
            view.then = Some(card(cx, next));
        }
    } else {
        // Nothing free today: the step the plan puts first, and its day.
        let coming = cx.plan.order.iter().filter_map(|u| Some((cx.task(u)?, cx.planned(u)?))).filter(|(_, p)| p.open_steps == 0 && p.start.is_some()).min_by_key(|(_, p)| p.start);
        let quiet_only = cx.filter.quiet.is_some() && cx.filter.kind.is_empty() && cx.filter.category.is_empty() && cx.filter.assignee.is_empty() && cx.filter.project.is_empty() && cx.filter.lists_off.is_empty();
        view.empty = if !ready.is_empty() {
            cx.tr.text("task-all-aside", None)
        } else if placed > 0 {
            // Something waits, for its place alone: the note beside says how many.
            cx.tr.text("task-place-empty", None)
        } else if quiet_only {
            cx.tr.text("task-quiet-empty", None)
        } else if !cx.filter.is_empty() {
            cx.tr.text("task-nothing-filtered", None)
        } else if let Some((task, planned)) = coming {
            let day = planned.start.unwrap_or(cx.today);
            cx.say("task-nothing-until", &[("date", cx.tr.day(day)), ("title", task.title.clone())])
        } else {
            cx.tr.text("task-nothing-ready", None)
        };
    }
    // What cannot wait today and is to be done elsewhere, when another step is first: in sight by its name.
    let shown = view.now.as_ref().map(|c| c.uid.clone()).unwrap_or_default();
    view.place_firm = free.iter().filter(|t| firm_today(t) && t.uid != shown && cx.offices.here.holds_back(&t.place)).map(|t| (t.uid.clone(), cx.say("task-place-firm", &[("title", t.title.clone()), ("place", done_where(cx, t))]))).collect();
    view.place_note = view.place_said(|_| true);
    let started: Vec<&Task> = cx.tasks.iter().filter(|t| t.status == Status::InProcess && cx.filter.wants(t) && cx.planned(&t.uid).is_some_and(|p| p.open_steps == 0)).collect();
    view.started = started.iter().filter(|t| view.now.as_ref().is_none_or(|n| n.uid != t.uid)).map(|t| card(cx, t)).collect();
    if started.len() > 3 {
        view.wip = cx.counted("task-wip", started.len(), &[]);
    }
    view.loops = cx.plan.loops.iter().map(|l| cx.say("task-loop", &[("titles", l.iter().map(|u| cx.title(u)).collect::<Vec<_>>().join(", "))])).collect();
    let week_start = cx.today.checked_sub(Span::new().days(i64::from(cx.today.weekday().to_monday_zero_offset()))).unwrap_or(cx.today);
    let from = week_start.to_zoned(crate::zone::current()).map_or(0, |z| z.timestamp().as_second());
    // A task that comes back shows its turn done this week (TODO 15f): its file keeps the trace.
    let done_at = |t: &Task| -> Option<i64> {
        if t.status == Status::Completed {
            return t.completed;
        }
        t.turn.filter(|turn| turn.how == crate::tasks::TurnEnd::Done).map(|turn| turn.at)
    };
    let mut done: Vec<&Task> = cx.tasks.iter().filter(|t| done_at(t).is_some_and(|c| c >= from) && cx.filter.wants(t)).collect();
    done.sort_by_key(|t| std::cmp::Reverse(done_at(t)));
    view.done_week = done.iter().map(|t| card(cx, t)).collect();
    // What you do for joy (`words.tasks.joy`).
    let joy = crate::words::current().tasks.joy.clone();
    let joyful = |t: &Task| crate::words::named_in(&t.categories, &joy);
    view.joy = cx
        .plan
        .order
        .iter()
        .filter_map(|u| cx.task(u))
        .filter(|t| joyful(t) && cx.filter.wants(t) && !aside.contains(&t.uid) && cx.planned(&t.uid).is_some_and(|p| p.column == Column::Ready) && cx.possible(t).is_some_and(Possible::now))
        .map(|t| card(cx, t))
        .collect();
    // Energy accounting: a deposit after a withdrawal (Toudal & Attwood), offered, never planned in.
    let lately = jiff::Timestamp::now().as_second() - 2 * 3600;
    let level = crate::capacity::level_of;
    if cx.tasks.iter().any(|t| t.status == Status::Completed && level(t) == crate::demands::Level::Heavy && t.completed.is_some_and(|c| c >= lately)) {
        view.rest = cx.tasks.iter().find(|t| level(t) == crate::demands::Level::Rest && crate::plan::is_optional(t) && cx.filter.wants(t) && !aside.contains(&t.uid) && free_out_of_plan_too(cx, t)).map(|t| card(cx, t));
    }
    // « Plus tard aujourd'hui » (tasks-availability §4.4, invariant 7): every task put back, open,
    // never out of sight on its day, in the plan's order; not the one proposed now.
    view.put_back = cx
        .plan
        .order
        .iter()
        .filter(|u| cx.plan.later.contains(*u))
        .filter_map(|u| cx.task(u))
        .filter(|t| t.status.is_open() && view.now.as_ref().is_none_or(|n| n.uid != t.uid))
        .map(|t| {
            // Its moment in words, where the row says what it waits for (T7): « après Plombier,
            // 14:45 », « à partir de 16:00 », else « après les autres étapes du jour ».
            let mut row = card(cx, t);
            row.waits = put_back_words(cx, &t.uid);
            row
        })
        .collect();
    view
}

/// A task put back's moment in words (tasks-availability §4.4): what it waits for and when,
/// an hour chosen, or after the day's other steps.
pub fn put_back_words(cx: &Context, uid: &str) -> String {
    put_back_words_as(cx, uid, true)
}

/// The same, naming what it waits for only when `named` (an agent never reads the title of an
/// event kept from it, review 32 R32-4): else its hour alone, « à partir de 14:45 ».
pub fn put_back_words_as(cx: &Context, uid: &str, named: bool) -> String {
    let zone = cx.offices.now.as_ref().map_or_else(crate::zone::current, |z| z.time_zone().clone());
    let now = cx.offices.now.as_ref().map_or_else(|| Timestamp::now().as_second(), |z| z.timestamp().as_second());
    match cx.plan.later_from.get(uid).copied().filter(|at| *at > now) {
        Some(at) => {
            let time = Timestamp::from_second(at).map(|t| t.to_zoned(zone).strftime("%H:%M").to_string()).unwrap_or_default();
            match cx.plan.later_after.get(uid).filter(|t| named && !t.is_empty()) {
                Some(title) => cx.say("task-back-after", &[("title", title.clone()), ("time", time)]),
                None => cx.say("task-back-from", &[("time", time)]),
            }
        }
        None => cx.tr.text("task-back-steps", None),
    }
}

/// Whether the day owns `task` (tasks-availability §4.1), as Now reads it: the plan lays it today
/// or keeps it dated today, or it is asked for today or starts today.
pub fn of_the_day(cx: &Context, task: &Task) -> bool {
    cx.planned(&task.uid).is_some_and(|p| p.start == Some(cx.today) || p.dated_today) || task.due_date() == Some(cx.today) || task.start_date() == Some(cx.today)
}

/// One column of the board.
#[derive(Debug, Clone, Serialize)]
pub struct ColumnView {
    pub id: Column,
    pub title: String,
    pub cards: Vec<CardView>,
}

/// The board: free to start, started, waiting, done.
#[derive(Debug, Clone, Serialize)]
pub struct BoardView {
    pub columns: Vec<ColumnView>,
    pub wip: String,
}

/// The board shows the steps you act on: a bigger task stands for itself
/// only when all its steps are done. Folded (`Fold`, composed tasks §7.2): a
/// task with steps is one card, in the column of its step furthest on
/// (started, else free to start, else waiting), its line naming its next
/// step; its done steps not listed until it is done.
pub fn board(cx: &Context, project: Option<&str>, folded: Fold) -> BoardView {
    let in_project = |t: &Task| project.is_none_or(|c| t.projects.iter().any(|x| x == c)) && cx.filter.wants(t);
    let acted_on = |t: &&Task| cx.planned(&t.uid).is_some_and(|p| p.open_steps == 0 && (!p.optional || t.status != Status::NeedsAction)) && in_project(t);
    // The task a step is folded into: its outermost bigger task folded.
    let shut = |t: &Task| -> Option<&Task> {
        let mut found = None;
        let mut at = t.parent().and_then(|p| cx.task(p));
        let mut seen = std::collections::BTreeSet::new();
        while let Some(up) = at {
            if !seen.insert(up.uid.clone()) {
                break;
            }
            if folded.folds(&up.uid) {
                found = Some(up);
            }
            at = up.parent().and_then(|p| cx.task(p));
        }
        found
    };
    let ordered: Vec<&Task> = in_order(cx).into_iter().filter(acted_on).collect();
    let fortnight = cx.today.checked_sub(Span::new().days(14)).unwrap_or(cx.today).to_zoned(crate::zone::current()).map_or(0, |z| z.timestamp().as_second());
    let mut done: Vec<&Task> = cx.tasks.iter().filter(|t| t.status == Status::Completed && t.completed.is_some_and(|c| c >= fortnight)).filter(acted_on).filter(|t| shut(t).is_none()).collect();
    done.sort_by_key(|t| std::cmp::Reverse(t.completed));
    // A folded task's card: in the column of its step furthest on, once.
    let rank = |c: Column| match c {
        Column::Doing => 0,
        Column::Ready => 1,
        _ => 2,
    };
    let mut wholes: Vec<(&Task, Column)> = Vec::new();
    for step in &ordered {
        let Some(whole) = shut(step) else { continue };
        let column = cx.planned(&step.uid).map_or(Column::Waiting, |p| p.column);
        match wholes.iter_mut().find(|(w, _)| w.uid == whole.uid) {
            Some((_, at)) if rank(column) < rank(*at) => *at = column,
            Some(_) => {}
            None => wholes.push((whole, column)),
        }
    }
    let card_of = |t: &Task| {
        let mut c = card(cx, t);
        if wholes.iter().any(|(w, _)| w.uid == t.uid) {
            c.folded = true;
            c.fold_line = fold_line(cx, t);
        }
        c
    };
    let column = |id: Column, key: &str, tasks: Vec<&Task>| ColumnView { id, title: cx.tr.text(key, None), cards: tasks.into_iter().map(card_of).collect() };
    let of = |c: Column| {
        let mut out: Vec<&Task> = Vec::new();
        for step in &ordered {
            match shut(step) {
                None if cx.planned(&step.uid).is_some_and(|p| p.column == c) => out.push(step),
                Some(whole) if wholes.iter().any(|(w, at)| w.uid == whole.uid && *at == c) && !out.iter().any(|t| t.uid == whole.uid) => out.push(whole),
                _ => {}
            }
        }
        out
    };
    let doing = of(Column::Doing);
    BoardView {
        wip: if doing.len() > 3 { cx.counted("task-wip", doing.len(), &[]) } else { String::new() },
        columns: vec![column(Column::Ready, "board-ready", of(Column::Ready)), column(Column::Doing, "board-doing", doing), column(Column::Waiting, "board-waiting", of(Column::Waiting)), column(Column::Done, "board-done", done)],
    }
}

/// A group of the list: a project, or a list.
#[derive(Debug, Clone, Serialize)]
pub struct GroupView {
    pub id: String,
    pub title: String,
    pub rows: Vec<CardView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListView {
    pub groups: Vec<GroupView>,
}

/// The list: every open task, a bigger task followed by its steps, in the
/// plan's order, grouped by project ("project") or by list ("list"). Done tasks of
/// the last two weeks come last when `done` is asked. A task with steps is one
/// row unless opened (`folded`, composed tasks §7.2), its steps not listed but
/// those set aside when `done` is asked; a search opens every task.
///
/// "deadline" (8 November 2026): only the tasks with a date asked, the
/// oldest date first, each on its own row whatever its steps, under two quiet
/// headings (16 December 2026): « Date passed », « Coming » (`by_deadline`).
///
/// "created" and "changed" (18 December 2026): one flat list, the newest
/// first; `Filter::reverse` turns these two and "deadline" around.
pub fn list(cx: &Context, by: &str, done: bool, query: &str, folded: Fold) -> ListView {
    if by == "deadline" {
        return by_deadline(cx, done, query);
    }
    if matches!(by, "created" | "changed") {
        return by_moment(cx, by, done, query);
    }
    let folded = if query.trim().is_empty() { folded } else { Fold::Open };
    let fold = |t: &str| crate::text::fold(t).into_iter().collect::<String>();
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    let matches = |t: &Task| words.iter().all(|w| fold(&searched(t)).contains(w.as_str()));
    let fortnight = cx.today.checked_sub(Span::new().days(14)).unwrap_or(cx.today).to_zoned(crate::zone::current()).map_or(0, |z| z.timestamp().as_second());
    // What an appointment over set aside, with the done ones, however old: the way back that
    // needs no card, the appointment deleted since (review of 4d7bab4, later 8).
    // A search finds a template at rest too (TODO 15z); the lists never show it.
    let searching = !query.trim().is_empty();
    let everything = searching || cx.filter.from.is_some() || cx.filter.to.is_some();
    let shown = |t: &Task| cx.filter.state_wanted(t, done, everything, fortnight) && matches(t) && if searching { cx.filter.wants_resting_too(t) } else { cx.filter.wants(t) };
    // Open tasks in the plan's order, then done and set aside ones, newest first.
    // Theirs after the plan's (`in_order`): shown when the filter asks for them.
    let mut ordered: Vec<&Task> = in_order(cx);
    let given_up = cx.filter.states.contains(&Status::Cancelled);
    let mut finished: Vec<&Task> = cx.tasks.iter().filter(|t| t.status == Status::Completed || set_aside(t) || (given_up && t.status == Status::Cancelled)).collect();
    finished.sort_by_key(|t| std::cmp::Reverse(if t.status == Status::Completed { t.completed.unwrap_or(0) } else { t.set_aside_end }));
    ordered.extend(finished);
    let position: BTreeMap<&str, usize> = ordered.iter().enumerate().map(|(i, t)| (t.uid.as_str(), i)).collect();
    // A bigger task, then its steps, each after the other, each once. Folded
    // (`Fold`): its steps placed, so that no root lists them, but not listed,
    // those `kept` (set aside, under Done too) excepted.
    struct Outline<'a, 'b> {
        all: &'b [&'a Task],
        position: &'b BTreeMap<&'a str, usize>,
        folded: &'b dyn Fn(&Task) -> bool,
        kept: &'b dyn Fn(&Task) -> bool,
    }
    fn outline<'a>(how: &Outline<'a, '_>, task: &'a Task, out: &mut Vec<(&'a Task, bool)>, placed: &mut std::collections::BTreeSet<&'a str>, depth: usize, hidden: bool) {
        if !placed.insert(task.uid.as_str()) {
            return;
        }
        // In their sequence (`tasks::in_sequence`): where each is in the plan does not reorder them.
        let mut steps: Vec<&Task> = how.all.iter().copied().filter(|t| t.parent() == Some(task.uid.as_str())).collect();
        steps.sort_by(|a, b| crate::tasks::in_sequence(a, b).then_with(|| how.position.get(a.uid.as_str()).cmp(&how.position.get(b.uid.as_str()))));
        let folds = !hidden && !steps.is_empty() && (how.folded)(task);
        if !hidden || (how.kept)(task) {
            out.push((task, folds));
        }
        if depth > 8 {
            return;
        }
        for step in steps {
            outline(how, step, out, placed, depth + 1, hidden || folds);
        }
    }
    let known: std::collections::BTreeSet<&str> = ordered.iter().map(|t| t.uid.as_str()).collect();
    let roots: Vec<&Task> = ordered.iter().copied().filter(|t| t.parent().is_none_or(|p| !known.contains(p))).collect();
    // Each bigger task with its steps; the steps go where it goes. Then what no
    // root reaches: tasks that are steps of each other in a loop (a file from
    // elsewhere), steps nested too deep; else they would not be listed at all.
    let mut groups: Vec<GroupView> = Vec::new();
    let mut placed: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let folds = |t: &Task| folded.folds(&t.uid);
    let kept = |t: &Task| done && set_aside(t);
    let how = Outline { all: &ordered, position: &position, folded: &folds, kept: &kept };
    for root in roots.into_iter().chain(ordered.iter().copied()) {
        if placed.contains(root.uid.as_str()) {
            continue;
        }
        let mut outlined: Vec<(&Task, bool)> = Vec::new();
        outline(&how, root, &mut outlined, &mut placed, 0, false);
        let shut: std::collections::BTreeSet<&str> = outlined.iter().filter(|(_, f)| *f).map(|(t, _)| t.uid.as_str()).collect();
        let rows: Vec<&Task> = outlined.into_iter().map(|(t, _)| t).collect();
        let optional = cx.planned(&root.uid).is_some_and(|p| p.optional);
        let joyful = rows.iter().any(|t| crate::words::named_in(&t.categories, &crate::words::current().tasks.joy));
        let (id, title) = match by {
            _ if optional && joyful => (OPTIONAL_JOY.to_string(), cx.tr.text("task-group-joy", None)),
            _ if optional => (OPTIONAL_SOMEDAY.to_string(), cx.tr.text("task-group-someday", None)),
            "list" => (root.list_id.clone(), root.list.clone()),
            _ => match rows.iter().find_map(|t| t.projects.first()) {
                Some(project) => (project.clone(), cx.project_title(project)),
                None => (String::new(), cx.tr.text("task-no-project", None)),
            },
        };
        let cards: Vec<CardView> = rows
            .into_iter()
            .filter(|t| shown(t))
            .map(|t| {
                let mut c = card(cx, t);
                if shut.contains(t.uid.as_str()) {
                    c.folded = true;
                    c.fold_line = fold_line(cx, t);
                }
                c
            })
            .collect();
        if cards.is_empty() {
            continue;
        }
        match groups.iter_mut().find(|g| g.id == id) {
            Some(group) => group.rows.extend(cards),
            None => groups.push(GroupView { id, title, rows: cards }),
        }
    }
    // Tasks without a project come after the projects; what you do if you want, and what is parked, last.
    groups.sort_by_key(|g| match g.id.as_str() {
        OPTIONAL_JOY => 2,
        OPTIONAL_SOMEDAY => 3,
        "" => 1,
        _ => 0,
    });
    ListView { groups }
}

/// The tasks with a date asked, the oldest first (`list`'s "deadline"),
/// under two headings: « Date passed » (asked before today) and « Coming »
/// (today on), with no colour, no count and no word of lateness: nothing is
/// overdue. The done ones of the last two weeks come after the open ones
/// when `done` is asked, at the end of the last heading shown, under the one
/// of their own date when no open task has a date.
///
/// The Tasks page's own order (`Filter::states` ticked) lists the tasks
/// with no date too, last, under « Without a date » (18 December 2026: the
/// order hides nothing).
fn by_deadline(cx: &Context, done: bool, query: &str) -> ListView {
    // Those an appointment set aside are the list's by project alone, unless « Given up » is ticked.
    let listed = flat(cx, done, query).into_iter().filter(|t| t.status != Status::Cancelled || cx.filter.states.contains(&Status::Cancelled));
    let (mut dated, undated): (Vec<&Task>, Vec<&Task>) = listed.partition(|t| t.asked_by().is_some());
    // A run planned, by its limit.
    let asked = |t: &Task| t.run.as_ref().and_then(|run| run.by).map_or_else(|| t.due.clone(), |by| by.to_string());
    // "2026-11-12" before "2026-11-12T09:00": a whole day, then its hours; open before done.
    dated.sort_by(|a, b| (!a.status.is_open(), a.asked_by(), asked(a).len(), asked(a), &a.title).cmp(&(!b.status.is_open(), b.asked_by(), asked(b).len(), asked(b), &b.title)));
    // Each its own row: a step says its bigger task in its line ("Part of: …"), never by its place.
    let row = |t: &Task| CardView { depth: 0, ..card(cx, t) };
    let passed = |t: &Task| t.asked_by().is_some_and(|d| d < cx.today);
    let (open, done): (Vec<&Task>, Vec<&Task>) = dated.into_iter().partition(|t| t.status.is_open());
    let mut before: Vec<CardView> = open.iter().filter(|t| passed(t)).map(|t| row(t)).collect();
    let mut coming: Vec<CardView> = open.iter().filter(|t| !passed(t)).map(|t| row(t)).collect();
    // The done ones after them all: under « Coming » when it shows, else « Date passed ».
    let done_rows = done.iter().map(|t| row(t));
    if !coming.is_empty() || (before.is_empty() && done.first().is_some_and(|t| !passed(t))) {
        coming.extend(done_rows);
    } else {
        before.extend(done_rows);
    }
    let mut without: Vec<CardView> = if cx.filter.states.is_empty() { Vec::new() } else { undated.iter().map(|t| row(t)).collect() };
    if cx.filter.reverse {
        for rows in [&mut before, &mut coming, &mut without] {
            rows.reverse();
        }
    }
    let mut headed = [(DEADLINE_PASSED, "task-group-date-passed", before), (DEADLINE_COMING, "task-group-date-coming", coming), (DEADLINE_NONE, "things-undated", without)];
    if cx.filter.reverse {
        headed.swap(0, 1);
    }
    let groups = headed
        .into_iter()
        .filter(|(_, _, rows)| !rows.is_empty())
        .map(|(id, title, rows)| GroupView { id: id.to_string(), title: cx.tr.text(title, None), rows })
        .collect();
    ListView { groups }
}

/// The tasks a list with no steps under their task shows, one row each, in
/// the plan's order: the words, the states and the filter asked.
fn flat<'c>(cx: &'c Context, done: bool, query: &str) -> Vec<&'c Task> {
    let fold = |t: &str| crate::text::fold(t).into_iter().collect::<String>();
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    let matches = |t: &Task| words.iter().all(|w| fold(&searched(t)).contains(w.as_str()));
    let fortnight = cx.today.checked_sub(Span::new().days(14)).unwrap_or(cx.today).to_zoned(crate::zone::current()).map_or(0, |z| z.timestamp().as_second());
    let everything = !words.is_empty() || cx.filter.from.is_some() || cx.filter.to.is_some();
    cx.tasks.iter().filter(|t| matches(t) && cx.filter.wants(t) && cx.filter.state_wanted(t, done, everything, fortnight)).collect()
}

/// Every task asked in one list under no heading, by when it was made
/// ("created") or last changed ("changed"), the newest first.
fn by_moment(cx: &Context, by: &str, done: bool, query: &str) -> ListView {
    let at = |t: &Task| if by == "created" { t.created } else { t.modified };
    let mut tasks = flat(cx, done, query);
    tasks.sort_by(|a, b| at(b).cmp(&at(a)).then_with(|| a.title.cmp(&b.title)));
    if cx.filter.reverse {
        tasks.reverse();
    }
    let rows: Vec<CardView> = tasks.into_iter().map(|t| CardView { depth: 0, ..card(cx, t) }).collect();
    ListView { groups: if rows.is_empty() { Vec::new() } else { vec![GroupView { id: by.to_string(), title: String::new(), rows }] } }
}

/// What a search reads of a task: its title, what its run is for, its notes and its categories.
pub fn searched(task: &Task) -> String {
    format!("{} {} {} {}", task.title, task.run_note, task.notes, task.categories.join(" "))
}

/// Whether the words asked find a task (`searched`), for
/// the views that show no list of their own (the board, the Gantt).
pub fn holds_words(task: &Task, query: &str) -> bool {
    let fold = |t: &str| crate::text::fold(t).into_iter().collect::<String>();
    let held = fold(&searched(task));
    query.split_whitespace().all(|w| held.contains(fold(w).as_str()))
}

/// The headings of the list by date asked (`by_deadline`).
const DEADLINE_PASSED: &str = "\u{1}deadline-passed";
const DEADLINE_COMING: &str = "\u{1}deadline-coming";
const DEADLINE_NONE: &str = "\u{1}deadline-none";

/// The groups of the list that hold optional tasks.
const OPTIONAL_JOY: &str = "\u{1}joy";
const OPTIONAL_SOMEDAY: &str = "\u{1}someday";

/// One day of the timeline's head.
#[derive(Debug, Clone, Serialize)]
pub struct DayHead {
    pub date: String,
    /// "5".
    pub day: String,
    /// "Mon".
    pub weekday: String,
    /// "October", on the first day shown and the first of each month.
    pub month: String,
    /// No room for tasks that day.
    pub rest: bool,
}

/// One bar of the timeline.
#[derive(Debug, Clone, Serialize)]
pub struct BarView {
    pub uid: String,
    pub key: String,
    pub title: String,
    pub depth: usize,
    /// Days from today.
    pub start: i64,
    pub length: i64,
    /// The date asked, in days from today, when it falls in view.
    pub due: Option<i64>,
    pub tight: bool,
    pub column: Column,
    pub has_steps: bool,
    /// One bar for a task and its steps (`Fold`), opened by a press.
    pub folded: bool,
    pub color: Option<String>,
    /// "Waits for: …", "Frees two other steps", in one line.
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TimelineView {
    pub days: Vec<DayHead>,
    pub rows: Vec<BarView>,
    /// "The plan reaches Friday 6 November." or why it is empty.
    pub note: String,
}

/// The timeline (Gantt chart): each open task on the days the plan gives it,
/// from today; the dates asked as marks. `project` keeps one project.
pub fn timeline(cx: &Context, project: Option<&str>, rest_days: &[bool; 7], folded: Fold) -> TimelineView {
    let in_project = |t: &Task| project.is_none_or(|c| t.projects.iter().any(|x| x == c)) && cx.filter.wants(t);
    // Folded as the list is: a task with steps one bar, over its steps' days.
    let list = list(cx, "plan", false, "", folded);
    let shut: std::collections::BTreeSet<String> = list.groups.iter().flat_map(|g| g.rows.iter()).filter(|c| c.folded).map(|c| c.uid.clone()).collect();
    let ordered: Vec<&Task> = list.groups.iter().flat_map(|g| g.rows.iter()).filter_map(|c| cx.task(&c.uid)).filter(|t| in_project(t)).collect();
    let last = ordered
        .iter()
        .filter_map(|t| {
            let p = cx.planned(&t.uid)?;
            let finish = p.finish.map(|f| days_between(cx.today, f));
            let due = t.due_date().map(|d| days_between(cx.today, d));
            finish.max(due)
        })
        .max()
        .unwrap_or(0);
    let span = (last + 3).clamp(14, 180);
    let mut days = Vec::new();
    for i in 0..span {
        let Ok(date) = cx.today.checked_add(Span::new().days(i)) else { break };
        days.push(DayHead {
            date: date.to_string(),
            day: date.day().to_string(),
            weekday: cx.tr.weekday_short(date),
            month: if i == 0 || date.day() == 1 { cx.tr.month_year(date) } else { String::new() },
            rest: rest_days[date.weekday().to_monday_zero_offset() as usize],
        });
    }
    let rows: Vec<BarView> = ordered
        .iter()
        .filter_map(|t| {
            let p = cx.planned(&t.uid)?;
            let (start, finish) = (p.start?, p.finish?);
            let start = days_between(cx.today, start).max(0);
            let length = (days_between(cx.today, finish).max(start) - start + 1).max(1);
            let c = card(cx, t);
            let detail = [c.waits.clone(), c.unblocks.clone(), c.estimate.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            Some(BarView {
                uid: t.uid.clone(),
                key: t.key.clone(),
                title: c.title,
                depth: p.depth,
                start,
                length,
                due: t.due_date().map(|d| days_between(cx.today, d)).filter(|d| (0..span).contains(d)),
                tight: p.tight,
                column: p.column,
                has_steps: c.has_steps,
                folded: shut.contains(&t.uid),
                color: t.color.clone(),
                detail: if shut.contains(&t.uid) { [fold_line(cx, t), detail].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ") } else { detail },
            })
        })
        .collect();
    let note = if rows.is_empty() {
        cx.tr.text("timeline-empty", None)
    } else {
        let end = cx.today.checked_add(Span::new().days(rows.iter().map(|r| r.start + r.length - 1).max().unwrap_or(0))).unwrap_or(cx.today);
        cx.say("timeline-reaches", &[("date", cx.tr.day(end))])
    };
    TimelineView { days, rows, note }
}

/// Something tied to the task open, in words.
#[derive(Debug, Clone, Serialize)]
pub struct RelatedView {
    pub uri: String,
    pub kind: Kind,
    pub title: String,
    pub detail: String,
    /// "Its notes", "Made from", "Waits for"…
    pub how: String,
    /// The date, in words.
    pub when: String,
    pub key: String,
    pub found: bool,
    /// A program on this computer: `key` is its folder, which opens instead.
    pub program: bool,
}

/// What the Related panel shows.
pub fn related_views(tr: &Translator, related: &[Related]) -> Vec<RelatedView> {
    related
        .iter()
        .map(|r| RelatedView {
            uri: r.uri.clone(),
            kind: r.kind,
            title: if r.title.trim().is_empty() { tr.text("task-untitled", None) } else { r.title.clone() },
            // A note linked here whose file is not on this computer (yet): its name, and why.
            detail: if !r.found && r.kind == Kind::Note {
                tr.text("note-not-here", None)
            } else if r.program {
                // Said once, calmly: what opens instead, and that starting it stays yours.
                tr.text("link-program", None)
            } else {
                r.detail.clone()
            },
            how: tr.text(&format!("how-{}", r.how), None),
            when: r.when.and_then(|t| Timestamp::from_second(t).ok()).map(|t| tr.date(&t.to_zoned(crate::zone::current()), true)).unwrap_or_default(),
            key: r.key.clone(),
            found: r.found,
            program: r.program,
        })
        .collect()
}

/// A round of a task that says what was done in it: when and how long, as
/// `DetailView::sessions` says it, and its words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Round {
    pub said: String,
    pub did: String,
}

/// One task in full, for its panel.
#[derive(Debug, Clone, Serialize)]
pub struct DetailView {
    pub card: CardView,
    pub edit: TaskEdit,
    pub steps: Vec<CardView>,
    /// The steps' minutes added up, when they say: "Its steps add up to about 45 minutes".
    pub steps_total: String,
    /// What is said under each step, in the order of `steps`: the wait that starts once it is
    /// done, « then 30 min, at most 1 h », and, while it runs, until when at most the next one
    /// can be done, « by 14:40 at the latest »; "" for a step with neither (TODO 15at.3; `step_waits`).
    pub step_waits: Vec<String>,
    /// The minutes spent on each step in this turn, its own steps' with them, in
    /// the order of `steps` (`turns::sessions_of`): what its row says, 0 for none.
    pub step_minutes: Vec<u32>,
    /// A task whose steps have waits between them, both its sizes: « 45 min of work over 26 h »
    /// (`spread_said`); "" for any other.
    pub spread_said: String,
    /// When to start such a task, when starting now lets a step fall badly (`start_said`), set by
    /// who knows the events; "" when all falls well, or once a step is done.
    pub start_said: String,
    /// What it waits for: (uid, title, its gap in words: "two weeks after
    /// it", "" without one); what waits for it: (uid, title).
    pub waits_for: Vec<(String, String, String)>,
    pub frees: Vec<(String, String)>,
    /// The UIDs among `waits_for` given up for good (`turns::given_up`): its
    /// card offers « Give up too » and « No longer needs it » beside each.
    pub given_up: Vec<String>,
    /// The UIDs among `waits_for` and `frees` whose line sits only in lists
    /// read only (`tasks::wait_fixed`): neither card can take the wait away,
    /// so its row offers no × (review 7 S6).
    pub fixed: Vec<String>,
    /// Self-care or chore as it holds today (TODO 15g): a task done once's
    /// own, a turn's for a task that comes back ("care", "chore", "" unsaid;
    /// `Task::meaning_for`), what the card's pill says.
    pub meaning_now: String,
    /// The long version holds today (`Task::long_for`): what the length pill says.
    pub long_now: bool,
    /// Other programs' alarms on it (`Task::alarms`), in words, for the grey
    /// chips beside its own reminders.
    pub alarms: Vec<crate::reminders::AlarmSaid>,
    /// What waits of a routine whose undone turns add up, as its length pill
    /// says it (chores-routines §4.6, R6): « 10 min » on its own day, then
    /// « environ 30 min »; "" for any other task (`amount::of`, the minutes
    /// worked on its turn off).
    pub amount_said: String,
    /// The minutes worked on its open turn, its steps' with them (`turns::worked_now`): what
    /// « Temporiser… » reads, « Assez pour aujourd'hui » once more than none
    /// (review 23 R23-11: never the grey label, which says a routine's usual
    /// length at rest).
    pub worked: u32,
    /// What ▶ plays one at a time (`routines::played`): its open steps, then
    /// its checklist's open items; None when nothing is open (chores-routines R7).
    pub play: Option<crate::routines::Routine>,
    /// A routine whose turn was done today and none is open today
    /// (`tasks::done_today`): its card's bar offers « Refaire » alone
    /// (chores-routines §4.4, §5.3).
    pub done_today: bool,
    /// A routine that is not stopped has « Prévoir… »; its open turn as
    /// planned (`runs::Run`), for the panel to change.
    pub plannable: bool,
    pub run: Option<crate::runs::Asked>,
    /// "Thursday 1 October: 25 minutes", newest first.
    pub sessions: Vec<String>,
    /// The rounds that say what was done in them (« Ce qui a été fait »,
    /// `timelog::Session::did`), newest first, the last eight: the card
    /// lists them beside their round; none, nothing shows.
    pub rounds: Vec<Round>,
    /// The time spent, as its card says it after its title, in grey (the
    /// light cards, 15 December 2026): "12 min spent"; on a task that comes
    /// back, today's turn alone, "8 min today"; a bigger task adds its
    /// steps'; "" when nothing was spent (`spent_said`).
    pub spent_said: String,
    pub related: Vec<RelatedView>,
    /// What its tags say it is for, its own area aside: "admin", "work+leisure".
    pub area_tags: String,
    /// How heavy, from its costs: as `CardView::level`.
    pub level: &'static str,
    /// Its first estimate, in minutes; None when unknown (`Task::estimate_first`).
    pub estimate_first: Option<u32>,
    /// The day of the newest rating said after it ("2026-10-06"), "" when none: `edit.felt` is that one.
    pub felt_on: String,
    /// On request: how tasks like it usually go against the first guess, in a
    /// sentence; "" when there is nothing worth saying (`capacity::ratio_line`).
    pub ratio_line: String,
    /// Pinned to a time: its block; None when the plan places it.
    pub pin: Option<PinView>,
    /// "Do at…"'s length by default, in minutes: what the plan lays for it, its margins aside (`blocks::default_minutes`).
    pub pin_minutes: u32,
    /// The office hours it follows (`office_view`): None when it needs no
    /// open office and involves no office whose card has hours.
    pub office: Option<OfficeView>,
    /// Where it comes from, when an extension brought it (`brought_view`):
    /// its section "From GitHub"; None for a task of the person's own.
    pub brought: Option<BroughtView>,
}

/// What a task an extension brought says of where it comes from, as its
/// card's section shows it: "From GitHub", then its labels, who it is
/// assigned to, why it is the person's, each a row of a label and a value
/// (plain text: the service's words, never Sioul's voice).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BroughtView {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

/// The name an extension is said by: its name in the signed list this
/// device accepted, in the language spoken, else its id with a capital
/// (`extensions::category`), as a device that does not run it says it.
pub fn extension_name(extension: &str, french: bool) -> String {
    crate::extensions::state::load(&crate::extensions::state::path())
        .get(extension)
        .map(|installed| installed.offer.name.said(french).to_string())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| crate::extensions::category(extension))
}

/// A task's section "From …" (`BroughtView`): none for a task no extension brought.
pub fn brought_view(cx: &Context, task: &Task) -> Option<BroughtView> {
    let about = task.brought.as_ref()?;
    let name = extension_name(&about.extension, cx.tr.language().starts_with("fr"));
    let mut rows = Vec::new();
    if !about.kept.labels.is_empty() {
        rows.push((cx.say("task-brought-labels", &[]), about.kept.labels.join(", ")));
    }
    if !about.kept.assigned.is_empty() {
        rows.push((cx.say("task-brought-assigned", &[]), about.kept.assigned.join(", ")));
    }
    if crate::extensions::reply::WHY.contains(&about.kept.why.as_str()) {
        rows.push((cx.say("task-brought-why", &[]), cx.say(&format!("task-brought-why-{}", about.kept.why), &[])));
    }
    if about.word == crate::extensions::tasks::Word::Gone {
        rows.push((String::new(), cx.say("task-brought-gone", &[("name", name.clone())])));
    }
    Some(BroughtView { title: cx.say("task-brought-section", &[("name", name)]), rows })
}

/// The hours a task follows, as its panel says them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct OfficeView {
    /// "own" (typed on the task), "card" (its office's), "usual" (Tasks ⚙).
    pub from: &'static str,
    /// The office's name, for its card's hours.
    pub name: String,
    /// Its card's file, to open it from the task.
    pub key: String,
    /// The office's number, to call it from the task.
    pub number: String,
    /// The hours it answers the phone, not its counter's.
    pub phone: bool,
    /// What is true now, in a sentence: "Tax office: open until 12:00".
    pub now: String,
    /// The hours in words, one line per run of days (`opening::day_lines`).
    pub lines: Vec<String>,
    /// It is ticked "Needs an open office": it follows these hours. Unticked
    /// (its office's card has hours), the panel says it does not, with
    /// "Follow them" (review of 20 November 2026, 3).
    pub follows: bool,
}

/// What a task's panel says of the office hours it follows: when it needs
/// an open office, or involves an office whose card has hours (its tick
/// unset, the panel still says them, with Call).
pub fn office_view(cx: &Context, task: &Task) -> Option<OfficeView> {
    let followed = cx.offices.follows(task);
    if !task.office_hours && !matches!(followed.whose, crate::opening::Whose::Card { .. }) {
        return None;
    }
    let now = cx.offices.now.clone().unwrap_or_else(crate::zone::now);
    let (from, name, key, number, phone) = match &followed.whose {
        crate::opening::Whose::Own => ("own", cx.tr.text("hours-own-name", None), String::new(), String::new(), false),
        crate::opening::Whose::Card { name, key, number, phone, .. } => ("card", name.clone(), key.clone(), number.clone(), *phone),
        crate::opening::Whose::Usual => ("usual", cx.tr.text("hours-usual-name", None), String::new(), String::new(), false),
        crate::opening::Whose::Unknown => ("unknown", cx.tr.text("hours-unknown-name", None), String::new(), String::new(), false),
    };
    // Hours unknown: nothing to say of now, no lines (« Horaires inconnus »).
    if followed.whose == crate::opening::Whose::Unknown {
        return Some(OfficeView { from, name, key, number, phone, now: String::new(), lines: Vec::new(), follows: task.office_hours });
    }
    let said = crate::opening::now_line(&followed, &cx.offices.holidays, &now, Some(name.as_str()), cx.tr);
    Some(OfficeView { from, name, key, number, phone, now: said, lines: crate::opening::day_lines(&followed.windows, cx.tr), follows: task.office_hours })
}

/// The gap of `task`'s wait for `other`, in minutes, as the plan reads it
/// (`plan::Graph`): a FINISHTOSTART or NEXT in the other, else its own DEPENDS-ON.
fn wait_gap(cx: &Context, task: &Task, other: &str) -> crate::tasks::Gap {
    let theirs = cx.task(other).and_then(|t| t.relations.iter().find(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == task.uid));
    let mine = || task.relations.iter().find(|r| r.kind == "DEPENDS-ON" && r.uid == other);
    theirs.or_else(mine).map_or(crate::tasks::Gap::default(), |r| crate::tasks::Gap { minutes: r.gap.max(0), ..r.wait() })
}

/// A wait's gap in words: "a day after it", "two weeks after it", "two
/// months after it" (calendar months), "three hours after it", "1 h 30
/// after it" (to the minute, TODO 15ad); then its longest time and its end,
/// in the same words (TODO 15at.1): "30 min after it, at most 45 min, rings
/// at the end"; "" for a wait that says none of them.
fn gap_words(cx: &Context, gap: crate::tasks::Gap) -> String {
    let n = |m: i64| usize::try_from(m).unwrap_or(0);
    let least = if gap.months > 0 && gap.minutes > 0 {
        cx.counted("task-waits-after-months", gap.months as usize, &[])
    } else {
        match gap.minutes {
            m if m <= 0 => String::new(),
            m if m % (7 * 1440) == 0 => cx.counted("task-waits-after-weeks", n(m / (7 * 1440)), &[]),
            m if m % 1440 == 0 => cx.counted("task-waits-after-days", n(m / 1440), &[]),
            m if m % 60 == 0 => cx.counted("task-waits-after-hours", n(m / 60), &[]),
            m => cx.say("task-waits-after-time", &[("time", span_words(cx, m))]),
        }
    };
    let most = gap.at_most().map(|m| cx.say("task-waits-at-most", &[("time", span_words(cx, m))]));
    let end = match gap.end {
        crate::tasks::GapEnd::Tell => None,
        crate::tasks::GapEnd::Ring => Some(cx.tr.text("task-waits-end-ring", None)),
        crate::tasks::GapEnd::Quiet => Some(cx.tr.text("task-waits-end-quiet", None)),
    };
    [Some(least).filter(|l| !l.is_empty()), most, end].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// What each of a task's `steps` says of the waits between them (`DetailView::step_waits`).
fn step_waits(cx: &Context, steps: &[&Task]) -> Vec<String> {
    let (zone, now) = moment(cx);
    let waits = |gap: &crate::tasks::Gap| gap.minutes > 0 || gap.at_most().is_some();
    steps
        .iter()
        .map(|step| {
            let mut said = Vec::new();
            // The step before is done and its wait has a longest time: until when. Past it, nothing is said.
            if step.status.is_open() {
                let until = steps.iter().filter(|before| before.uid != step.uid && before.status == Status::Completed).filter_map(|before| before.completed?.checked_add(wait_gap(cx, step, &before.uid).at_most()?.checked_mul(60)?)).min();
                if let Some(at) = until.filter(|at| *at > now).and_then(|at| Timestamp::from_second(at).ok()).map(|at| at.to_zoned(zone.clone())) {
                    let hour = at.strftime("%H:%M").to_string();
                    let time = if at.date() == cx.today { hour } else { format!("{} {hour}", cx.tr.day(at.date())) };
                    said.push(cx.say("task-step-until", &[("time", time)]));
                }
                // The wait its end starts: the first step that follows it so.
                if let Some(gap) = steps.iter().filter(|next| next.uid != step.uid).map(|next| wait_gap(cx, next, &step.uid)).find(waits) {
                    let most = gap.at_most().map(|m| cx.say("task-waits-at-most", &[("time", span_words(cx, m))]));
                    let least = if gap.months > 0 && gap.minutes > 0 {
                        let months = usize::try_from(gap.months).unwrap_or(0);
                        Some(format!("{months} {}", cx.counted("task-waits-gap-months", months, &[])))
                    } else {
                        Some(gap.minutes).filter(|m| *m > 0).map(|m| span_words(cx, m))
                    };
                    let end = (gap.end == crate::tasks::GapEnd::Ring).then(|| cx.tr.text("task-waits-end-ring", None));
                    let wait: Vec<String> = [least, most, end].into_iter().flatten().collect();
                    said.push(cx.say("task-step-then", &[("wait", wait.join(", "))]));
                }
            }
            said.join("  ·  ")
        })
        .collect()
}

/// A task spread by the waits between its `steps`, both its sizes (tasks-model §4.1): the
/// minutes of hands added up, over the time from the first step to the end of the last, each
/// step at its estimate and each wait at its least. "" without such a wait, with a step that says
/// no estimate, or with a wait of calendar months.
fn spread_said(cx: &Context, steps: &[&Task]) -> String {
    let gaps: Vec<(usize, usize, i64)> = steps
        .iter()
        .enumerate()
        .flat_map(|(to, step)| steps.iter().enumerate().filter(move |(from, _)| *from != to).map(move |(from, before)| (from, to, wait_gap(cx, step, &before.uid))))
        .filter(|(_, _, gap)| gap.minutes > 0)
        .map(|(from, to, gap)| (from, to, if gap.months > 0 { -1 } else { gap.minutes }))
        .collect();
    if gaps.is_empty() || gaps.iter().any(|(_, _, minutes)| *minutes < 0) || steps.iter().any(|s| s.estimate == 0) {
        return String::new();
    }
    let hands: u32 = steps.iter().fold(0u32, |sum, s| sum.saturating_add(s.estimate));
    // The end of each step, counted from the start of the first: done in their sequence, one after
    // the other, each no sooner than its waits let it.
    let mut ends = vec![0i64; steps.len()];
    let mut clock = 0i64;
    for (at, step) in steps.iter().enumerate() {
        let start = gaps.iter().filter(|(from, to, _)| *to == at && *from < at).map(|(from, _, minutes)| ends[*from].saturating_add(*minutes)).fold(clock, i64::max);
        clock = start.saturating_add(i64::from(step.estimate));
        ends[at] = clock;
    }
    if clock <= i64::from(hands) {
        return String::new();
    }
    // To the hour from an hour, to the day from two days: a size, not a schedule.
    let rounded = match clock {
        m if m < 60 => m,
        m if m < 2 * 1440 => (m + 30) / 60 * 60,
        m => (m + 720) / 1440 * 1440,
    };
    let span = if (1440..2 * 1440).contains(&rounded) { short_minutes(cx, u32::try_from(rounded).unwrap_or(u32::MAX)) } else { span_words(cx, rounded) };
    cx.say("task-spread", &[("hands", short_minutes(cx, hands)), ("span", span)])
}

/// The steps of a task spread by waits, as `spread` counts them, with their
/// titles: none once a step is done or started, without a wait that has a
/// longest time, with a step that says no estimate, or a wait of calendar months.
fn spread_steps(cx: &Context, task: &Task) -> Option<(Vec<crate::spread::Step>, Vec<String>)> {
    let steps: Vec<&Task> = crate::tasks::steps_of(cx.tasks, &task.uid).into_iter().filter(|t| t.status != Status::Cancelled).collect();
    if !task.status.is_open() || steps.len() < 2 || steps.iter().any(|s| s.status != Status::NeedsAction || s.estimate == 0) {
        return None;
    }
    let mut out = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let gaps: Vec<(usize, crate::tasks::Gap)> = steps.iter().enumerate().take(at).map(|(from, before)| (from, wait_gap(cx, step, &before.uid))).filter(|(_, gap)| gap.minutes > 0 || gap.at_most().is_some()).collect();
        if gaps.iter().any(|(_, gap)| gap.months > 0) {
            return None;
        }
        out.push(crate::spread::Step { minutes: i64::from(step.estimate), after: gaps.into_iter().map(|(from, gap)| (from, gap.minutes, gap.at_most())).collect() });
    }
    let bounded = out.iter().any(|s| s.after.iter().any(|(_, _, most)| most.is_some()));
    bounded.then(|| (out, steps.iter().map(|s| s.title.clone()).collect()))
}

/// When to start a task spread over hours (tasks-model §4.2), one line, when a step would fall
/// badly by starting now: which, during what, and the first start from which all falls well,
/// today or in the two days after. "" when starting now is fine, or for any other task. It
/// informs: Start is never refused.
pub fn start_said(cx: &Context, task: &Task, events: &[crate::agenda::Occurrence], settings: &crate::plan::Settings, now: &jiff::Zoned) -> String {
    use crate::spread::{self, Holder};
    let Some((steps, titles)) = spread_steps(cx, task) else { return String::new() };
    let length = steps.iter().map(|s| s.minutes + s.after.iter().map(|(_, least, _)| *least).max().unwrap_or(0)).fold(0i64, i64::saturating_add);
    let holds = spread::holds(events, settings, now, length);
    let bad = spread::falls(&steps, now.timestamp().as_second(), &holds);
    if bad.is_empty() {
        return String::new();
    }
    let falls: Vec<String> = bad
        .iter()
        .map(|(step, hold)| {
            let during = match &holds[*hold].by {
                Holder::Event(title) => cx.say("task-start-during", &[("event", title.clone())]),
                Holder::Kept("sleep") => cx.tr.text("task-start-during-sleep", None),
                Holder::Kept("meal") => cx.tr.text("task-start-during-meal", None),
                Holder::Kept("nap") => cx.tr.text("task-start-during-nap", None),
                Holder::Kept(_) => cx.tr.text("task-start-during-for-you", None),
            };
            cx.say("task-start-falls", &[("step", titles[*step].clone()), ("during", during)])
        })
        .collect();
    let now_said = cx.say("task-start-now", &[("falls", falls.join(", "))]);
    let good = spread::first_good(&steps, now, &holds).and_then(|at| Timestamp::from_second(at).ok()).map(|at| at.to_zoned(now.time_zone().clone()));
    match good {
        Some(at) => {
            let hour = at.strftime("%H:%M").to_string();
            let good = if at.date() == now.date() { cx.say("task-start-good", &[("time", hour)]) } else { cx.say("task-start-good-day", &[("day", cx.tr.day(at.date())), ("time", hour)]) };
            format!("{now_said} {good}")
        }
        None => now_said,
    }
}

/// A span in a word or two: "45 min", "1 h 30" under a day; "3 days" in
/// whole days; "26 h" otherwise.
fn span_words(cx: &Context, minutes: i64) -> String {
    let days = minutes / 1440;
    if minutes >= 1440 && minutes % 1440 == 0 {
        return format!("{days} {}", cx.counted("task-waits-gap-days", usize::try_from(days).unwrap_or(0), &[]));
    }
    short_minutes(cx, u32::try_from(minutes.max(0)).unwrap_or(u32::MAX))
}

/// "12 min", "1 h 15", "2 h": minutes as a card's grey label says them.
fn short_minutes(cx: &Context, minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => cx.say("task-minutes-short", &[("minutes", m.to_string())]),
        (h, 0) => cx.say("task-hours-short", &[("hours", h.to_string())]),
        (h, m) => cx.say("task-hours-minutes-short", &[("hours", h.to_string()), ("minutes", format!("{m:02}"))]),
    }
}

/// The time spent on `task`, said after its title on its card: its own
/// sessions and its steps', at every depth; on a task that comes back (a repeat
/// or « quand je veux », `Task::comes_back`), today's alone (TODO 15k,
/// chores-routines R1: the sum of every turn says nothing of this one); ""
/// when nothing was spent. A step of such a task: this turn's
/// (`turns::sessions_of`), else, nothing spent in it yet, its usual length. A
/// routine « quand je veux » with nothing spent
/// today says its usual length and the last time instead (`template_said`).
/// Longer than planned reads the same: no remark.
pub fn spent_said(cx: &Context, task: &Task, sessions: &[crate::timelog::Session]) -> String {
    let (zone, _) = moment(cx);
    let comes_back = task.comes_back();
    if !comes_back && crate::turns::routine_of(&crate::turns::by_uid(cx.tasks), task).is_some() {
        let minutes = crate::turns::sessions_of(task, cx.tasks, sessions, &zone).into_iter().fold(0u32, |sum, s| sum.saturating_add(s.minutes));
        if minutes == 0 {
            return usual_minutes(cx, task, sessions).map(|m| cx.say("task-template-usual", &[("time", short_minutes(cx, m))])).unwrap_or_default();
        }
        let mut args = cx.tr.counted(minutes as usize);
        args.set("time", short_minutes(cx, minutes));
        return cx.tr.text("task-spent-said", Some(&args));
    }
    let on_today = |start: i64| Timestamp::from_second(start).is_ok_and(|t| t.to_zoned(zone.clone()).date() == cx.today);
    let ours = crate::turns::family(cx.tasks, &task.uid);
    let minutes: u32 = sessions.iter().filter(|s| ours.contains(s.task.as_str()) && (!comes_back || on_today(s.start))).fold(0u32, |sum, s| sum.saturating_add(s.minutes));
    if task.template() && minutes == 0 {
        return template_said(cx, task, sessions);
    }
    if minutes == 0 {
        return String::new();
    }
    let mut args = cx.tr.counted(minutes as usize);
    args.set("time", short_minutes(cx, minutes));
    cx.tr.text(if comes_back { "task-spent-today" } else { "task-spent-said" }, Some(&args))
}

/// The minutes of each day `task` or one of its steps was worked on.
fn minutes_by_day(cx: &Context, task: &Task, sessions: &[crate::timelog::Session]) -> BTreeMap<Date, u32> {
    let (zone, _) = moment(cx);
    let ours = crate::turns::family(cx.tasks, &task.uid);
    let mut by_day: BTreeMap<Date, u32> = BTreeMap::new();
    for session in sessions.iter().filter(|s| ours.contains(s.task.as_str())) {
        if let Ok(at) = Timestamp::from_second(session.start) {
            *by_day.entry(at.to_zoned(zone.clone()).date()).or_insert(0) += session.minutes;
        }
    }
    by_day
}

/// The usual length of a turn of `task`, from its own: the median of the
/// minutes of each day it was done, the last ten; None when never timed.
fn usual_minutes(cx: &Context, task: &Task, sessions: &[crate::timelog::Session]) -> Option<u32> {
    let mut last: Vec<u32> = minutes_by_day(cx, task, sessions).into_values().rev().take(10).collect();
    last.sort_unstable();
    last.get(last.len() / 2).copied().filter(|m| *m > 0)
}

/// A template's line after its title (TODO 15z, task-templates design part 2):
/// its usual length, from its own turns (the median of the minutes of each day
/// it was done, the last ten), and the last time it was done: « 35 min
/// d'habitude, la dernière fois samedi ». No streak, no count, no goal; ""
/// when it was never done.
fn template_said(cx: &Context, task: &Task, sessions: &[crate::timelog::Session]) -> String {
    let (zone, _) = moment(cx);
    let by_day = minutes_by_day(cx, task, sessions);
    let usual = usual_minutes(cx, task, sessions);
    let last_day = task.turn.and_then(|t| t.day.or_else(|| Timestamp::from_second(t.at).ok().map(|at| at.to_zoned(zone.clone()).date()))).or_else(|| by_day.keys().next_back().copied());
    let day = last_day.map(|d| relative_day(cx, d));
    match (usual, day) {
        (Some(minutes), Some(day)) => cx.say("task-template-usual-last", &[("time", short_minutes(cx, minutes)), ("day", day)]),
        (Some(minutes), None) => cx.say("task-template-usual", &[("time", short_minutes(cx, minutes))]),
        (None, Some(day)) => cx.say("task-template-last", &[("day", day)]),
        (None, None) => String::new(),
    }
}

/// "today", "yesterday", "Saturday" within a week, else "Saturday 5 December".
fn relative_day(cx: &Context, day: Date) -> String {
    match days_between(day, cx.today) {
        0 => cx.tr.text("task-template-today", None),
        1 => cx.tr.text("task-template-yesterday", None),
        2..=6 => cx.tr.text(&format!("weekday-{}", day.weekday().to_monday_one_offset()), None),
        _ => cx.tr.day(day),
    }
}

/// `estimate`: the settings' length for a task that says none, which what
/// waits of a routine counts by (`amount::now_of`, one count for every reader).
pub fn detail(cx: &Context, task: &Task, sessions: &[crate::timelog::Session], related: &[Related], estimate: u32) -> DetailView {
    // Its steps in their sequence, those done in their place: the order you gave them (`tasks::steps_of`).
    let steps: Vec<&Task> = crate::tasks::steps_of(cx.tasks, &task.uid).into_iter().filter(|t| t.status != Status::Cancelled).collect();
    let total: u32 = steps.iter().fold(0u32, |sum, t| sum.saturating_add(t.estimate));
    let waits_for: Vec<(String, String, String)> = cx.planned(&task.uid).map(|p| p.waits_for.iter().map(|u| (u.clone(), cx.title(u), gap_words(cx, wait_gap(cx, task, u)))).collect()).unwrap_or_default();
    let frees: Vec<(String, String)> = cx.plan.items.values().filter(|p| p.waits_for.contains(&task.uid)).map(|p| (p.uid.clone(), cx.title(&p.uid))).collect();
    // Its time spent as the card says it after its title: read from every session, before
    // `sessions` below becomes the lines of the last eight.
    let spent_said = spent_said(cx, task, sessions);
    let step_minutes: Vec<u32> = steps.iter().map(|t| crate::turns::sessions_of(t, cx.tasks, sessions, &crate::zone::current()).into_iter().fold(0u32, |sum, s| sum.saturating_add(s.minutes))).collect();
    let mut mine: Vec<&crate::timelog::Session> = sessions.iter().filter(|s| s.task == task.uid).collect();
    mine.sort_by_key(|s| std::cmp::Reverse(s.start));
    let said_of = |s: &crate::timelog::Session| {
        let day = Timestamp::from_second(s.start).map(|t| cx.tr.day(t.to_zoned(crate::zone::current()).date())).unwrap_or_default();
        minutes_text(cx.tr, "task-session-time", s.minutes, Some(day))
    };
    // One count for every reader (review 23 R23-10): the settings' estimate, the minutes worked since the day of the person's word.
    let amount_said = crate::amount::now_of(task, cx.tasks, estimate, sessions, cx.today, &crate::zone::current())
            .map(|a| {
                let (minutes, about) = crate::amount::rounded(&a);
                let said = short_minutes(cx, minutes);
                if about { cx.say("routine-tab-about", &[("length", said)]) } else { said }
            })
            .unwrap_or_default();
    let sessions: Vec<String> = mine.iter().take(8).map(|s| said_of(s)).collect();
    let rounds: Vec<Round> = mine.iter().filter(|s| !s.did.trim().is_empty()).take(8).map(|s| Round { said: said_of(s), did: s.did.trim().to_string() }).collect();
    DetailView {
        spent_said,
        card: card(cx, task),
        edit: TaskEdit::of(task),
        steps: steps.iter().map(|t| card(cx, t)).collect(),
        steps_total: if total > 0 && steps.len() > 1 { cx.say("task-steps-total", &[("estimate", estimate_text(cx.tr, total).to_lowercase())]) } else { String::new() },
        step_waits: step_waits(cx, &steps),
        step_minutes,
        spread_said: spread_said(cx, &steps),
        start_said: String::new(),
        given_up: waits_for.iter().map(|w| w.0.clone()).filter(|u| cx.given_up(u)).collect(),
        fixed: waits_for.iter().filter(|w| crate::tasks::wait_fixed(cx.tasks, &task.uid, &w.0)).map(|w| w.0.clone()).chain(frees.iter().filter(|f| crate::tasks::wait_fixed(cx.tasks, &f.0, &task.uid)).map(|f| f.0.clone())).collect(),
        meaning_now: task.meaning_for(cx.today).word().to_string(),
        long_now: task.long_for(cx.today),
        alarms: crate::reminders::task_alarms_said(cx.tr, &task.alarms, &crate::zone::current()),
        amount_said,
        done_today: crate::tasks::done_today(task, &crate::zone::current(), cx.today),
        worked: crate::turns::worked_now(task, cx.tasks, cx.spent),
        play: crate::routines::played(task, cx.tasks),
        plannable: task.comes_back() && task.status.is_open() && task.parent().is_none() && !task.read_only && !task.not_yours,
        run: task.run.as_ref().map(|r| crate::runs::Asked { note: r.note.clone(), by: r.by }),
        waits_for,
        frees,
        sessions,
        rounds,
        related: related_views(cx.tr, related),
        // As its tags say: the hours' filter's reading when there is one, else the usual words with its projects' areas.
        area_tags: cx.filter.quiet.as_ref().map_or_else(|| crate::areas::TaskAreas { projects: crate::areas::TaskAreas::of_projects(cx.projects), ..crate::areas::TaskAreas::usual() }.by_tags(task), |q| q.areas.by_tags(task)).id(),
        level: task.demands.level().map_or("", crate::demands::Level::id),
        estimate_first: task.estimate_first,
        felt_on: task.felt.last().and_then(|f| f.on).map(|d| d.to_string()).unwrap_or_default(),
        ratio_line: String::new(),
        pin: pin_view(cx, &task.uid),
        pin_minutes: crate::blocks::default_minutes(task, cx.planned(&task.uid).map(|p| p.laid).filter(|l| *l > 0), 30),
        office: office_view(cx, task),
        brought: brought_view(cx, task),
    }
}

/// What finishing a task changed, in one line: what it frees, or the bigger
/// task now complete. Empty when nothing visible changed.
pub fn done_effect(cx: &Context, before: &Plan, uid: &str) -> String {
    let freed: Vec<String> = cx
        .plan
        .items
        .values()
        .filter(|p| p.column == Column::Ready && before.items.get(&p.uid).is_some_and(|b| b.column == Column::Waiting) && p.uid != uid)
        .map(|p| cx.title(&p.uid))
        .collect();
    if !freed.is_empty() {
        return cx.say("task-done-frees", &[("titles", freed.join(", "))]);
    }
    if let Some(parent) = cx.task(uid).and_then(|t| t.parent()).and_then(|p| cx.planned(p)).filter(|p| p.open_steps == 0) {
        return cx.say("task-done-all-steps", &[("title", cx.title(&parent.uid))]);
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Settings, plan};
    use crate::tasks::Relation;
    use std::collections::BTreeSet;

    fn task(uid: &str, title: &str) -> Task {
        Task { uid: uid.into(), title: title.into(), estimate: 15, ..Task::default() }
    }

    /// A cooking tied to its meal (R9) says where the plan lays it, as a
    /// pinned task does: « Before the meal: today, 19:00 – 19:30 », its
    /// start beside the pin; a task the plan lays nowhere says nothing.
    #[test]
    fn a_cooking_says_where_it_is_laid_before_its_meal() {
        let now: jiff::Zoned = "2026-10-05T08:00[Europe/Paris]".parse().unwrap();
        let at = |text: &str| format!("{text}[Europe/Paris]").parse::<jiff::Zoned>().unwrap().timestamp().as_second();
        let gratin = Task { meal: "meal:2".into(), meal_on: Some(now.date()), ..task("gratin", "Gratin") };
        let tasks = vec![gratin.clone(), task("plain", "Read")];
        let pin = crate::blocks::Pin { key: crate::mealtie::uri("meal:2"), uid: String::new(), start: at("2026-10-05T19:00"), end: at("2026-10-05T19:30"), date: now.date(), before: 0, after: 0, read_only: false };
        let plan = crate::plan::Plan { cooking: BTreeMap::from([("gratin".to_string(), pin)]), ..crate::plan::Plan::default() };
        let tr = Translator::new("en");
        let filter = Filter::default();
        let offices = Offices { now: Some(now.clone()), ..Offices::always() };
        let cx = Context { filter: &filter, offices, tasks: &tasks, plan: &plan, today: now.date(), tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let shown = card(&cx, &gratin);
        let when = cx.say("task-pinned-today", &[("from", "19:00".into()), ("to", "19:30".into())]);
        assert_eq!((shown.pinned, shown.pinned_time.as_str()), (cx.say("meal-cook-pinned", &[("when", when)]), "19:00"));
        let plain = card(&cx, &tasks[1]);
        assert!(plain.pinned.is_empty() && plain.pinned_time.is_empty());
    }

    /// A date asked already behind is said as it is, never « the plan ends after » it (TODO 15ct 10);
    /// why today gives a task no time is said in words, a wait by its own line alone.
    #[test]
    fn a_date_behind_and_a_day_without_time_are_said_plainly() {
        use crate::plan::{Planned, WhyNot};
        let today: Date = "2026-12-28".parse().unwrap();
        let tr = Translator::new("en");
        let filter = Filter::default();
        let said = |due: &str, why: Option<WhyNot>| {
            let tasks = vec![Task { due: due.into(), non_negotiable: true, ..task("form", "The form") }];
            let planned = Planned { uid: "form".into(), tight: true, finish: Some(today), why_not_today: why, ..Planned::default() };
            let plan = crate::plan::Plan { items: BTreeMap::from([("form".to_string(), planned)]), ..crate::plan::Plan::default() };
            let cx = Context { filter: &filter, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let shown = card(&cx, &tasks[0]);
            (shown.tight, shown.no_time)
        };
        let (tight, no_time) = said("2026-12-23", None);
        assert!(tight.starts_with("The date asked, ") && tight.contains("23") && no_time.is_empty(), "{tight}");
        assert!(said("2026-12-30", None).0.starts_with("At this pace, "));
        assert_eq!(said("2026-12-30", Some(WhyNot::DayFull)).1, tr.text("task-why-day-full", None));
        assert_eq!(said("2026-12-30", Some(WhyNot::Waits)).1, "");
        for lang in ["en", "fr"] {
            let tr = Translator::new(lang);
            for why in [WhyNot::NoHours, WhyNot::DayClosed, WhyNot::PlaceShut, WhyNot::Sky, WhyNot::DayHeavy, WhyNot::TooShort, WhyNot::DayFull, WhyNot::KeptFree] {
                assert_ne!(tr.text(why_key(why), None), why_key(why), "{lang}: {}", why.id());
            }
        }
    }

    /// The tasks page's filter by whom a task is assigned to: by address, or
    /// by card for someone without one, either form of the card; the choices
    /// the people of open tasks, the most assigned first, each once.
    #[test]
    fn the_filter_by_assignee() {
        use crate::tasks::Assignee;
        let alex = Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: "sioul:contact/alex-1".into() };
        let sam = Assignee { name: "Sam".into(), address: String::new(), contact: "urn:uuid:sam-2".into() };
        let both = Task { assigned_to: vec![alex.clone(), sam.clone()], ..task("both", "Both") };
        let only_alex = Task { assigned_to: vec![Assignee { name: String::new(), ..alex.clone() }], ..task("alex", "Alex alone") };
        let nobody = task("nobody", "Nobody");
        let by = |who: &str| Filter { assignee: who.into(), ..Filter::default() };
        let kept = |f: &Filter| [&both, &only_alex, &nobody].iter().filter(|t| f.wants(t)).map(|t| t.uid.clone()).collect::<Vec<_>>();
        assert_eq!(kept(&Filter::default()), ["both", "alex", "nobody"]);
        assert_eq!(kept(&by("alex@example.org")), ["both", "alex"]);
        assert_eq!(kept(&by("urn:uuid:sam-2")), ["both"]);
        assert_eq!(kept(&by("sioul:contact/sam-2")), ["both"], "either form of the card");
        assert!(!by("alex@example.org").is_empty());
        let done = Task { status: crate::tasks::Status::Completed, assigned_to: vec![Assignee { name: "Old".into(), address: "old@example.org".into(), contact: String::new() }], ..task("done", "Done") };
        let none = crate::tasks::Me { cards: Vec::new(), addresses: Vec::new() };
        let offered = |tasks: &[Task], me: &crate::tasks::Me| assignees_of(tasks, &BTreeSet::new(), me, |_| String::new()).into_iter().map(|a| (a.id, a.name, a.count)).collect::<Vec<_>>();
        let four = [both.clone(), only_alex.clone(), nobody.clone(), done];
        assert_eq!(offered(&four, &none), vec![("alex@example.org".to_string(), "Alex".to_string(), 2), ("urn:uuid:sam-2".to_string(), "Sam".to_string(), 1)], "each with how many open tasks name them");
        // You are « Me », never offered by your name; the household's name is the one said.
        let alex_is_me = crate::tasks::Me { cards: Vec::new(), addresses: vec!["alex@example.org".into()] };
        assert_eq!(offered(&four, &alex_is_me), vec![("urn:uuid:sam-2".to_string(), "Sam".to_string(), 1)]);
        let named = assignees_of(&four, &BTreeSet::new(), &none, |who| if who.contact == "urn:uuid:sam-2" { "Sam Reed".into() } else { String::new() });
        assert_eq!(named.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Alex", "Sam Reed"]);
        // A list left out: its tasks are counted nowhere.
        let off: BTreeSet<String> = [String::new()].into();
        assert!(assignees_of(&four, &off, &none, |_| String::new()).is_empty(), "every test task is in the list \"\"");
    }

    /// Regression (14 December 2026): tasks assigned to the other person
    /// alone filled the owner's views. They leave the default views now; the
    /// person filter naming one of them shows them; « Everyone but me »
    /// shows them alone; agents' list reads every task. The list and the
    /// board find them though the plan never takes them; a step of yours
    /// under one of theirs shows, theirs not.
    #[test]
    fn tasks_assigned_to_others_alone_leave_your_views_until_asked() {
        use crate::tasks::Assignee;
        let alex = Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: String::new() };
        let sam = Assignee { name: "Sam".into(), address: "sam@example.org".into(), contact: String::new() };
        let me = Assignee { name: "Camille".into(), address: "camille@example.org".into(), contact: String::new() };
        let theirs = |t: Task, who: &Assignee| Task { for_others: true, not_yours: true, assigned_to: vec![who.clone()], ..t };
        let mut my_step = task("my-step", "Read the draft");
        my_step.relations.push(Relation { kind: "PARENT".into(), uid: "their-big".into(), gap: 0, months: 0, ..Default::default() });
        my_step.assigned_to = vec![me.clone()];
        let mut their_step = task("their-step", "Print the flyers");
        their_step.relations.push(Relation { kind: "PARENT".into(), uid: "their-big".into(), gap: 0, months: 0, ..Default::default() });
        their_step.for_others = true;
        their_step.not_yours = true;
        let tasks = vec![
            theirs(task("offer", "Publish the offer"), &alex),
            theirs(task("photos", "Sort the photos"), &alex),
            Task { assigned_to: vec![alex.clone(), me.clone()], ..task("together", "Plan the stand") },
            task("mine", "Answer the bank"),
            theirs(task("their-big", "The fair"), &alex),
            my_step,
            their_step,
            theirs(task("sams", "Call the printer"), &sam),
        ];
        let today: Date = "2026-10-05".parse().unwrap();
        let plan = plan(&tasks, today, &Settings::flat([240; 7]), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let rows = |filter: &Filter| {
            let cx = Context { filter, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let listed: Vec<String> = list(&cx, "project", false, "", Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| r.uid.clone())).collect();
            let mut boarded: Vec<String> = board(&cx, None, Fold::Open).columns.iter().flat_map(|c| c.cards.iter().map(|r| r.uid.clone())).collect();
            boarded.sort();
            (listed.into_iter().collect::<BTreeSet<String>>(), boarded)
        };
        let set = |uids: &[&str]| uids.iter().map(|u| u.to_string()).collect::<BTreeSet<String>>();
        // Yours: what names you, both of you, or nobody; your step under their task.
        let (listed, boarded) = rows(&Filter::default());
        assert_eq!(listed, set(&["together", "mine", "my-step"]));
        assert_eq!(boarded, ["mine", "my-step", "together"]);
        // Filtered by one of them: every task naming them, theirs alone too.
        let (listed, _) = rows(&Filter { assignee: "alex@example.org".into(), ..Filter::default() });
        assert_eq!(listed, set(&["offer", "photos", "together", "their-big"]));
        // « Everyone but me » (16 December 2026): theirs alone and their steps, the board too;
        // a task that names you as well is yours, not in it.
        let (listed, boarded) = rows(&Filter { assignee: OTHERS.into(), ..Filter::default() });
        assert_eq!(listed, set(&["offer", "photos", "their-big", "their-step", "sams"]));
        assert_eq!(boarded, ["offer", "photos", "sams", "their-step"], "a bigger task with an open step stands for its steps");
        // « Everyone »: every task.
        let (listed, _) = rows(&Filter { assignee: ANYONE.into(), ..Filter::default() });
        assert_eq!(listed.len(), tasks.len());
        // Agents' list: every task.
        let (listed, _) = rows(&Filter { others: Others::Too, ..Filter::default() });
        assert_eq!(listed.len(), tasks.len());
        assert!(Filter::default().is_empty() && !Filter { assignee: OTHERS.into(), ..Filter::default() }.is_empty());
        // « Nobody » (22 December 2026): the tasks that name nobody, in a list someone shares with
        // you too; a step of a task given to others alone is theirs, not in it.
        let (listed, _) = rows(&Filter { assignee: NONE.into(), ..Filter::default() });
        assert_eq!(listed, set(&["mine"]));
        let shared_nobody = Task { not_yours: true, ..task("shared-nobody", "Water the plants") };
        assert!(Filter { assignee: NONE.into(), ..Filter::default() }.wants(&shared_nobody), "named by nobody in a shared list: listed");
        assert!(!Filter::default().wants(&shared_nobody), "never under « Me »");
        // Review-2 N7: a step naming nobody under a task that names you is yours, not « Nobody »'s.
        let mut step = task("step-of-mine", "Book the van");
        step.relations.push(Relation { kind: "PARENT".into(), uid: "big-of-mine".into(), gap: 0, months: 0, ..Default::default() });
        let mut family = [Task { assigned_to: vec![me.clone()], ..task("big-of-mine", "Move out") }, step, task("alone", "Read")];
        crate::tasks::mark_given(&mut family, &crate::tasks::Me::of(&crate::persons::Person::default(), &["camille@example.org".to_string()]), &BTreeSet::new());
        assert!(family[1].named_above && !family[2].named_above && !family[0].named_above);
        let nobody = Filter { assignee: NONE.into(), ..Filter::default() };
        assert_eq!(family.iter().filter(|t| nobody.wants(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["alone"]);
        assert!(Filter::default().wants(&family[1]), "under « Me »");
        // Kept, « Everyone », « Everyone but me » and « Nobody » are never dropped as a person no task names.
        for kept in [ANYONE, OTHERS, NONE] {
            let mut filter = Filter { assignee: kept.into(), ..Filter::default() };
            assert!(filter.drop_vanished(&tasks, &[]).is_empty() && filter.assignee == kept);
        }
    }

    /// The head of Tasks (18 December 2026): the states ticked, several categories or none, a
    /// kind or a project of none, the days, with a date asked or not.
    #[test]
    fn the_head_s_filters() {
        let home = Task { categories: vec!["Home".into()], due: "2026-12-18".into(), ..task("home", "Call the plumber") };
        let garden = Task { categories: vec!["Garden".into()], kind: "call".into(), projects: vec!["beds".into()], start: "2026-12-21T09:00".into(), ..task("garden", "Order the seeds") };
        let plain = task("plain", "Read");
        let tasks = [home, garden, plain];
        let date = jiff::civil::date;
        let kept = |f: Filter| tasks.iter().filter(|t| f.wants(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>();
        assert_eq!(kept(Filter { categories: vec!["home".into(), "GARDEN".into()], ..Filter::default() }), ["home", "garden"]);
        assert_eq!(kept(Filter { categories: vec![NONE.into(), "Home".into()], ..Filter::default() }), ["home", "plain"]);
        assert_eq!(kept(Filter { kind: NONE.into(), ..Filter::default() }), ["home", "plain"]);
        assert_eq!(kept(Filter { project: NONE.into(), ..Filter::default() }), ["home", "plain"]);
        assert_eq!(kept(Filter { from: Some(date(2026, 12, 18)), to: Some(date(2026, 12, 20)), ..Filter::default() }), ["home"], "by its date asked");
        assert_eq!(kept(Filter { from: Some(date(2026, 12, 19)), ..Filter::default() }), ["garden"], "else the day it can start; no day, in no range");
        assert_eq!(kept(Filter { dated: Some(true), ..Filter::default() }), ["home"]);
        assert_eq!(kept(Filter { dated: Some(false), ..Filter::default() }), ["garden", "plain"]);
        // The states: at rest an old task done is not listed; words or days find it.
        let old = Task { status: Status::Completed, completed: Some(1_000), ..task("old", "Old") };
        let given = Task { status: Status::Cancelled, modified: 5_000, ..task("given", "Given up") };
        let ticked = Filter { states: vec![Status::Completed, Status::Cancelled], ..Filter::default() };
        assert!(!ticked.state_wanted(&old, false, false, 2_000) && ticked.state_wanted(&old, false, true, 2_000));
        assert!(ticked.state_wanted(&given, false, false, 2_000) && !ticked.state_wanted(&tasks[0], false, true, 2_000), "open ones unticked");
        assert!(Filter::default().state_wanted(&tasks[0], false, false, 2_000) && !Filter::default().state_wanted(&given, true, true, 2_000));
        assert!(holds_words(&tasks[0], "PLUMB home") && !holds_words(&tasks[0], "seeds"));
    }

    /// A kept filter on a category removed from every task (12 December 2026): dropped when
    /// the view loads, its name given back once, so every task shows again.
    #[test]
    fn a_kept_filter_on_a_category_gone_shows_every_task() {
        let tasks = vec![Task { categories: vec!["Home".into()], ..task("a", "Sort the papers") }, task("b", "Call the plumber")];
        let kinds = vec!["call".to_string()];
        let mut kept = Filter { category: "garden".into(), ..Filter::default() };
        assert!(!tasks.iter().any(|t| kept.wants(t)), "the stale filter hides every task");
        assert_eq!(kept.drop_vanished(&tasks, &kinds), vec!["garden".to_string()]);
        assert!(kept.category.is_empty() && tasks.iter().all(|t| kept.wants(t)), "every task shows again");
        // A category still on a task stays, whatever its case; a kind still offered stays.
        let mut alive = Filter { category: "home".into(), kind: "call".into(), ..Filter::default() };
        assert!(alive.drop_vanished(&tasks, &kinds).is_empty());
        assert_eq!((alive.category.as_str(), alive.kind.as_str()), ("home", "call"));
        // A kind no longer offered and on no task goes too.
        let mut gone = Filter { kind: "fax".into(), ..Filter::default() };
        assert_eq!(gone.drop_vanished(&tasks, &kinds), vec!["fax".to_string()]);
        // Nothing read yet: nothing dropped.
        let mut early = Filter { category: "garden".into(), ..Filter::default() };
        assert!(early.drop_vanished(&[], &kinds).is_empty() && early.category == "garden");
        // Someone no task is assigned to any more goes too; someone still on a task stays, by either form of their card.
        let alex = crate::tasks::Assignee { name: "Alex".into(), address: String::new(), contact: "urn:uuid:alex-1".into() };
        let assigned = vec![Task { assigned_to: vec![alex], ..task("c", "Water the plants") }, task("d", "Call the plumber")];
        let mut left = Filter { assignee: "sam@example.org".into(), ..Filter::default() };
        assert_eq!(left.drop_vanished(&assigned, &kinds), vec!["sam@example.org".to_string()]);
        assert!(left.assignee.is_empty() && assigned.iter().all(|t| left.wants(t)), "every task shows again");
        let mut still = Filter { assignee: "sioul:contact/alex-1".into(), ..Filter::default() };
        assert!(still.drop_vanished(&assigned, &kinds).is_empty() && still.assignee == "sioul:contact/alex-1");
    }

    /// The category filter offers the categories of the tasks in view alone
    /// (decided 14 December 2026, branch category-scope): the lists ticked and
    /// the project chosen. A list someone else shares, unticked, takes its
    /// categories out of the choices, and a kept category whose tasks all left
    /// the view is dropped and said; ticked again, they come back. A done
    /// task offers none.
    #[test]
    fn the_category_filter_offers_the_categories_in_view() {
        let mine = Task { list_id: "dav/mine".into(), categories: vec!["Garden".into()], projects: vec!["house".into()], ..task("a", "Prune the hedge") };
        let also = Task { list_id: "dav/mine".into(), categories: vec!["garden".into(), "Papers".into()], ..task("b", "File the deeds") };
        let theirs = Task { list_id: "dav/shared".into(), categories: vec!["Shop".into()], ..task("c", "Order the paint") };
        let done = Task { list_id: "dav/mine".into(), categories: vec!["Old".into()], status: crate::tasks::Status::Completed, ..task("d", "Done long ago") };
        let tasks = vec![mine, also, theirs, done];
        assert_eq!(Filter::default().categories_offered(&tasks), ["Garden", "Papers", "Shop"], "every list ticked: every open category, the most used first");
        let unticked = Filter { lists_off: ["dav/shared".to_string()].into(), ..Filter::default() };
        assert_eq!(unticked.categories_offered(&tasks), ["Garden", "Papers"], "the shared list unticked: its categories out");
        let house = Filter { project: "house".into(), ..Filter::default() };
        assert_eq!(house.categories_offered(&tasks), ["Garden"], "the project chosen");
        // A kept category whose tasks left the view: dropped, said; in view again, it stays.
        let mut kept = Filter { categories: vec!["Shop".into()], ..Filter::default() };
        assert_eq!(kept.drop_vanished_in(&tasks, &[], |t| unticked.shown_for_categories(t)), ["Shop".to_string()]);
        let mut back = Filter { categories: vec!["Shop".into()], ..Filter::default() };
        assert!(back.drop_vanished_in(&tasks, &[], |t| Filter::default().shown_for_categories(t)).is_empty());
        // Review 15 (nit): a kept category held by done tasks alone is not offered, so it is dropped, never left ticked.
        let mut old = Filter { categories: vec!["Old".into()], ..Filter::default() };
        assert_eq!(old.drop_vanished_in(&tasks, &[], |t| Filter::default().shown_for_categories(t)), ["Old".to_string()]);
        assert_eq!(categories_of(&tasks), ["Garden", "Papers", "Shop"], "a card offers every list's");
    }

    /// Now and the task's panel follow the office's card (`opening`): the phone's hours for a
    /// call, the counter's for an outing, closed on a public holiday, said with its name.
    #[test]
    fn now_follows_the_office_s_card() {
        let hours = |value: &str| Some(crate::opening::Hours { value: value.into(), ..Default::default() });
        let hall = crate::contacts::Contact { uid: "hall".into(), name: "Example town hall".into(), key: "/books/hall.vcf".into(), phones: vec![crate::contacts::Labeled { label: String::new(), value: "01 23 45 67 89".into() }], hours: crate::opening::CardHours { open: hours("Mo-Fr 09:00-12:00; PH off"), phone: hours("Mo 14:00-16:00"), ..Default::default() }, ..Default::default() };
        let call = Task { kind: "call".into(), office_hours: true, contacts: vec![crate::tasks::ContactRef { name: "Example town hall".into(), uri: crate::links::contact_uri("hall") }], ..task("call", "Call the town hall") };
        let out = Task { uid: "out".into(), kind: "out".into(), ..call.clone() };
        // Monday 23 November 2026, 10:00.
        let now: jiff::Zoned = "2026-11-23T10:00[Europe/Paris]".parse().unwrap();
        let offices = Offices { open: true, next: String::new(), now: Some(now.clone()), cards: crate::opening::Cards::of(&[hall]), usual: crate::window::default_office_hours(), holidays: BTreeSet::new(), sky: crate::conditions::Sky::default(), here: crate::whereabouts::Here::default() };
        assert!(!offices.open_for(&call), "it answers the phone from 14:00");
        assert_eq!(offices.opening_for(&call).map(|z| z.hour()), Some(14));
        assert!(offices.open_for(&out), "its counter is open");
        let holiday = Offices { holidays: [now.date()].into(), ..offices.clone() };
        assert!(!holiday.open_for(&out), "closed on a public holiday");
        assert!(holiday.open_for(&Task { office_hours: false, ..out.clone() }), "a task that needs no open office");
        // The panel: whose hours, what is true now, its card and its number.
        let tasks = vec![call.clone(), out.clone()];
        let plan = plan(&tasks, now.date(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let filter = Filter::default();
        let cx = Context { filter: &filter, offices, tasks: &tasks, plan: &plan, today: now.date(), tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let view = office_view(&cx, &out).unwrap();
        assert_eq!((view.from, view.now.as_str(), view.key.as_str(), view.number.as_str()), ("card", "Example town hall: open until 12:00", "/books/hall.vcf", "01 23 45 67 89"));
        assert!(office_view(&cx, &call).unwrap().phone);
        // Not ticked, it still names the card it would follow, and says it does not follow it; a task with no office and no tick, nothing.
        let unticked = office_view(&cx, &Task { office_hours: false, ..out.clone() }).unwrap();
        assert!(!unticked.follows && view.follows);
        // A card with phone hours only: an outing does not follow them (review 16).
        let line = crate::contacts::Contact { uid: "line".into(), name: "Example helpline".into(), hours: crate::opening::CardHours { phone: hours("Mo-Fr 09:00-17:00"), ..Default::default() }, ..Default::default() };
        let by_line = Offices { cards: crate::opening::Cards::of(&[line]), ..cx.offices.clone() };
        let outing = Task { contacts: vec![crate::tasks::ContactRef { name: String::new(), uri: crate::links::contact_uri("line") }], ..out };
        assert_eq!(by_line.follows(&outing).whose, crate::opening::Whose::Usual);
        assert!(office_view(&cx, &task("plain", "Read")).is_none());
    }

    /// Places §5: Now says « Son lieu est fermé » with the hour it opens, and, open but closing
    /// before the step could be done there, « Ferme à 19:30 : trop court maintenant »; open long
    /// enough but closing within the hour after, the step comes with « Ferme bientôt ».
    #[test]
    fn now_says_when_a_place_closes() {
        let bakery = crate::contacts::Contact { uid: "bakery".into(), name: "Example bakery".into(), hours: crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo-Sa 07:00-19:30".into(), ..Default::default() }), ..Default::default() }, ..Default::default() };
        let bread = Task { kind: "out".into(), office_hours: true, estimate: 45, place: crate::location::Place { contact: crate::links::contact_uri("bakery"), ..Default::default() }, ..task("bread", "Buy bread") };
        let tasks = vec![bread];
        let tr = Translator::new("en");
        let filter = Filter::default();
        let at = |when: &str| {
            let now: jiff::Zoned = when.parse().unwrap();
            Offices { open: true, next: String::new(), now: Some(now), cards: crate::opening::Cards::of(std::slice::from_ref(&bakery)), usual: crate::window::default_office_hours(), holidays: BTreeSet::new(), sky: crate::conditions::Sky::default(), here: crate::whereabouts::Here::default() }
        };
        let plan = plan(&tasks, "2026-11-23".parse().unwrap(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let now_at = |when: &str| {
            let cx = Context { filter: &filter, offices: at(when), tasks: &tasks, plan: &plan, today: "2026-11-23".parse().unwrap(), tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            now(&cx, Weather::Clear, &BTreeSet::new())
        };
        // Monday 23 November 2026, 18:00: 45 minutes hold before 19:30, which comes within the hour after.
        let early = now_at("2026-11-23T18:00[Europe/Paris]");
        assert_eq!(early.now.as_ref().map(|c| c.uid.as_str()), Some("bread"));
        assert!(early.why.iter().any(|w| w == "Closes soon, at 19:30."), "{:?}", early.why);
        assert!(early.office_note.is_empty());
        // 19:00: too short now.
        let late = now_at("2026-11-23T19:00[Europe/Paris]");
        assert!(late.now.is_none());
        assert_eq!(late.office_note, "Example bakery closes at 19:30: too short now.");
        // 20:00: closed, with the hour it opens.
        let closed = now_at("2026-11-23T20:00[Europe/Paris]");
        assert!(closed.now.is_none() && closed.office_note.starts_with("Its place is closed: it opens "), "{}", closed.office_note);
        // 10:00: open all day long, nothing said.
        let morning = now_at("2026-11-23T10:00[Europe/Paris]");
        assert!(morning.office_note.is_empty() && !morning.why.iter().any(|w| w.starts_with("Closes soon")), "{:?}", morning.why);
    }

    /// An errand waits for the hour today's layout gives it, behind what is for now; proposed a
    /// quarter of an hour before, alone, under way, or where the person is supposed to be.
    #[test]
    fn an_errand_waits_for_its_hour() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let at = |when: &str| when.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let tr = Translator::new("en");
        let filter = Filter::default();
        let first = |when: &str, tasks: &[Task], hour: Option<&str>| {
            let today = "2026-11-23".parse().unwrap();
            let settings = Settings { places: Some(crate::itinerary::Known { leg: 20, ..Default::default() }), ..Settings::default() };
            let mut plan = plan(tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
            plan.errand_hours = Some((today, hour.map(|h| ("shop".to_string(), at(h).timestamp().as_second())).into_iter().collect()));
            let offices = Offices { open: true, next: String::new(), now: Some(at(when)), cards: Default::default(), usual: crate::window::default_office_hours(), holidays: BTreeSet::new(), sky: crate::conditions::Sky::default(), here: crate::whereabouts::Here::default() };
            let cx = Context { filter: &filter, offices, tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            now(&cx, Weather::Clear, &BTreeSet::new()).now.map(|card| card.uid).unwrap_or_default()
        };
        let shop = Task { location: "Exemple Market".into(), priority: 1, ..task("shop", "Buy bread") };
        let desk = task("desk", "Sort the letters");
        let both = [shop.clone(), desk.clone()];
        let six = Some("2026-11-23T18:00");
        assert_eq!(first("2026-11-23T16:30", &both, six), "desk");
        assert_eq!(first("2026-11-23T17:50", &both, six), "shop");
        assert_eq!(first("2026-11-23T16:30", &both, None), "desk", "today gives it no time");
        assert_eq!(first("2026-11-23T16:30", std::slice::from_ref(&shop), six), "shop", "nothing else is free");
        let started = Task { status: Status::InProcess, ..shop.clone() };
        assert_eq!(first("2026-11-23T16:30", &[started, desk.clone()], six), "shop");
        // Another errand there ticked ten minutes ago: this one comes first, whatever its rank.
        let ticked = Task { status: Status::Completed, completed: Some(at("2026-11-23T16:20").timestamp().as_second()), location: "exemple market".into(), ..task("milk", "Buy milk") };
        assert_eq!(first("2026-11-23T16:30", &[Task { priority: 9, ..shop }, Task { priority: 1, ..desk }, ticked], six), "shop");
    }

    /// Where the person is, on Now: how it is known and since when; what is for another place is
    /// counted in one quiet line, never said to be nothing; what is not negotiable stays, with
    /// where it is to be done. Unknown, nothing is held back; with no place declared, nothing is said.
    #[test]
    fn now_says_where_the_person_is_and_what_waits_for_another_place() {
        use crate::whereabouts::{AWAY, Book, File, Stand};
        let when = "2026-11-23T14:00[Europe/Paris]".parse::<jiff::Zoned>().unwrap();
        let (today, stamp) = (when.date(), when.timestamp().as_second());
        let mut me = crate::persons::Person::default();
        for (id, label) in [("h", "home"), ("w", "work"), ("a", "Atelier")] {
            me.places.insert(id.into(), crate::persons::Place { label: label.into(), networks: vec![format!("Demo {id}")], ..Default::default() });
        }
        let at = |uid: &str, title: &str, mine: &str| Task { place: crate::location::Place { mine: vec![mine.into()], ..Default::default() }, ..task(uid, title) };
        let washing = at("wash", "Run the washing machine", "home");
        let bag = Task { due: today.to_string(), non_negotiable: true, ..at("bag", "Pack the bag", "home") };
        let view = |tasks: &[Task], book: Book, file: &File, hours: bool, language: &str| {
            let plan = plan(tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
            let stand = Stand { book, file: file.clone(), device: "desk".into(), computer: true, ..Stand::default() };
            let quiet = hours.then(|| crate::quiet::QuietTasks { areas: crate::areas::TaskAreas::usual(), ..crate::quiet::QuietTasks::default() });
            let filter = Filter { quiet, ..Filter::default() };
            let (tr, offices) = (Translator::new(language), Offices { now: Some(when.clone()), here: stand.here(&when), ..Offices::always() });
            now(&Context { filter: &filter, offices, tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() }, Weather::Clear, &BTreeSet::new())
        };
        let mut file = File::default();
        let unknown = view(std::slice::from_ref(&washing), Book::of(&me), &file, false, "en");
        assert_eq!(unknown.now.as_ref().map(|c| c.uid.as_str()), Some("wash"));
        let place = unknown.place.expect("their places are recognised by a network");
        assert_eq!((place.line.as_str(), place.how), ("Where you are is not known. Nothing is held back.", "unknown"));
        assert_eq!(place.choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Atelier", "Home", "Work", "None of your places"]);
        file.see("desk", Some("me/w"), stamp - 3600);
        file.see("desk", Some("me/w"), stamp - 60);
        file.seen.get_mut("desk").unwrap().at = stamp;
        for hours in [false, true] {
            let held = view(std::slice::from_ref(&washing), Book::of(&me), &file, hours, "en");
            assert!(held.now.is_none(), "{hours}");
            assert_eq!(held.place_note, "One step waits: it is done at another place, or with a computer.");
            assert_eq!(held.empty, "Nothing can be done here now.", "never that nothing waits: {hours}");
        }
        let both = [washing.clone(), bag.clone()];
        let held = view(&both, Book::of(&me), &file, true, "en");
        assert_eq!(held.place.as_ref().map(|p| p.line.as_str()), Some("Work: seen by your devices since 13:00."));
        assert_eq!(held.now.as_ref().map(|c| c.uid.as_str()), Some("bag"), "not negotiable: in sight wherever they are");
        assert!(held.why.contains(&"To be done there: Home.".to_string()), "{:?}", held.why);
        assert_eq!(held.place_note, "One step waits: it is done at another place, or with a computer.");
        // Two that cannot wait: the second too, by its name.
        let letter = Task { due: format!("{today}T15:00"), non_negotiable: true, ..at("letter", "Print the letter", "work") };
        let held = view(&[bag.clone(), letter, washing.clone()], Book::of(&me), &file, false, "en");
        assert_eq!(held.now.as_ref().map(|c| c.uid.as_str()), Some("letter"));
        assert!(held.place_note.starts_with("“Pack the bag” cannot wait. To be done there: Home."), "{}", held.place_note);
        assert_eq!(held.place_said(|uid| uid != "bag"), held.place_held, "one kept from who reads is not named");
        file.say(Some(AWAY), stamp + 7200, stamp);
        let said = view(&both, Book::of(&me), &file, false, "fr");
        assert_eq!(said.place.map(|p| (p.line, p.how, p.place)), Some(("Aucun de vos lieux\u{202f}: vous l’avez dit à 14:00, jusqu’à 16:00.".to_string(), "said", AWAY.to_string())));
        let nobody = view(&both, Book::default(), &file, false, "en");
        assert!(nobody.place.is_none() && nobody.place_note.is_empty() && nobody.now.is_some());
        // A home's address alone, and no task that names it: nothing asked.
        let mut plain = crate::persons::Person::default();
        plain.places.insert("h".into(), crate::persons::Place { label: "home".into(), city: "Exempleville".into(), ..Default::default() });
        assert!(view(&[task("any", "Read")], Book::of(&plain), &File::default(), false, "en").place.is_none());
        assert!(view(&[at("sweep", "Sweep", "home")], Book::of(&plain), &File::default(), false, "en").place.is_none(), "nothing to recognise it by");
    }

    /// An errand laid after a way worked out: when to leave, and that way; gone once that time is past.
    #[test]
    fn now_says_when_to_leave() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let at = |when: &str| when.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let today = "2026-11-23".parse().unwrap();
        let tasks = [Task { location: "Exemple Market".into(), ..task("shop", "Buy bread") }];
        let mut plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        plan.leaves = [("shop".to_string(), (at("2026-11-23T17:35").timestamp().as_second(), 40, 0))].into();
        let why = |when: &str, plan: &Plan, language: &str| {
            let tr = Translator::new(language);
            let offices = Offices { now: Some(at(when)), ..Offices::always() };
            let cx = Context { filter: &Filter::default(), offices, tasks: &tasks, plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            now(&cx, Weather::Clear, &BTreeSet::new()).why.join(" ")
        };
        assert!(!why("2026-11-23T17:30", &plan, "en").contains("Leave"), "no way said");
        plan.way = Some(crate::anchors::Way::Bike);
        assert!(why("2026-11-23T17:30", &plan, "en").contains("Leave around 17:35, about 40 min by bike."), "{}", why("2026-11-23T17:30", &plan, "en"));
        assert!(why("2026-11-23T17:30", &plan, "fr").contains("Partir vers 17:35, environ 40 min à vélo."));
        assert!(!why("2026-11-23T17:40", &plan, "en").contains("Leave"));
        // What the wind makes of it, said beside.
        plan.leaves = [("shop".to_string(), (at("2026-11-23T17:30").timestamp().as_second(), 45, 5))].into();
        assert!(why("2026-11-23T17:30", &plan, "en").contains("Leave around 17:30, about 45 min by bike (head wind, 5 min more)."), "{}", why("2026-11-23T17:30", &plan, "en"));
        assert!(why("2026-11-23T17:30", &plan, "fr").contains("Partir vers 17:30, environ 45 min à vélo (vent de face, 5 min de plus)."));
    }

    /// Conditions §3: Now offers a step in daylight and dry weather with until when they hold,
    /// and holds it back while it rains or is dark, saying when it fits again.
    #[test]
    fn now_says_until_when_the_sky_holds() {
        let first: i64 = "2026-12-23T00:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        let at = |h: i64| first + h * 3600;
        let hours: Vec<crate::weather::Hour> = (0..72).map(|i| crate::weather::Hour { at: at(i), temperature: 8.0, rain: Some(if i == 16 || i == 17 { 80 } else { 10 }), code: 3, day: true, precipitation: Some(if i == 16 || i == 17 { 1.0 } else { 0.0 }), gusts: Some(10.0), wind: None, wind_from: None }).collect();
        let sky = crate::conditions::Sky { forecast: Some(crate::weather::Forecast { fetched: first, hours, days: Vec::new(), rides: Vec::new() }), point: Some((48.8566, 2.3522)), limits: crate::conditions::DryLimits::default(), now: first };
        let windows = Task { daylight: true, dry: true, estimate: 45, ..task("windows", "Clean the windows") };
        let tasks = vec![windows];
        let tr = Translator::new("en");
        let filter = Filter::default();
        let plan = plan(&tasks, "2026-12-23".parse().unwrap(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let now_at = |hour: i64| {
            let moment = jiff::Timestamp::from_second(at(hour)).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
            let offices = Offices { now: Some(moment), sky: sky.clone(), ..Offices::always() };
            let cx = Context { filter: &filter, offices, tasks: &tasks, plan: &plan, today: "2026-12-23".parse().unwrap(), tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            now(&cx, Weather::Clear, &BTreeSet::new())
        };
        let morning = now_at(10);
        let (_, end) = crate::conditions::daylight("2026-12-23".parse().unwrap(), 48.8566, 2.3522).unwrap();
        let light = jiff::Timestamp::from_second(end).unwrap().to_zoned(jiff::tz::TimeZone::UTC).strftime("%H:%M").to_string();
        assert_eq!(morning.now.as_ref().map(|c| c.uid.as_str()), Some("windows"));
        assert!(morning.why.iter().any(|w| *w == format!("Dry until 15:00 · daylight until {light}")), "{:?}", morning.why);
        let wet = now_at(15);
        assert!(wet.now.is_none() && wet.sky_note.starts_with("Steps in daylight or dry weather wait for it: "), "{wet:?}");
        // Review 20, R20-7: rain only tomorrow from 15:00: the day is said.
        let tomorrow_hours: Vec<crate::weather::Hour> = (0..72).map(|i| crate::weather::Hour { at: at(i), temperature: 8.0, rain: Some(if i == 40 { 80 } else { 10 }), code: 3, day: true, precipitation: Some(if i == 40 { 1.0 } else { 0.0 }), gusts: Some(10.0), wind: None, wind_from: None }).collect();
        let later_sky = crate::conditions::Sky { forecast: Some(crate::weather::Forecast { fetched: first, hours: tomorrow_hours, days: Vec::new(), rides: Vec::new() }), ..sky.clone() };
        let later = {
            let moment = jiff::Timestamp::from_second(at(10)).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
            let cx = Context { filter: &filter, offices: Offices { now: Some(moment), sky: later_sky, ..Offices::always() }, tasks: &tasks, plan: &plan, today: "2026-12-23".parse().unwrap(), tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            now(&cx, Weather::Clear, &BTreeSet::new())
        };
        assert!(later.why.iter().any(|w| w.starts_with("Dry until tomorrow 15:00")), "{:?}", later.why);
        // No forecast and no point: nothing held back, nothing said.
        let blind = {
            let moment = jiff::Timestamp::from_second(at(15)).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
            let cx = Context { filter: &filter, offices: Offices { now: Some(moment), ..Offices::always() }, tasks: &tasks, plan: &plan, today: "2026-12-23".parse().unwrap(), tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            now(&cx, Weather::Clear, &BTreeSet::new())
        };
        assert!(blind.now.is_some() && blind.sky_note.is_empty());
    }

    #[test]
    fn the_now_page_in_words() {
        let today: Date = "2026-10-05".parse().unwrap();
        let mut form = task("form", "Fill the housing form");
        form.due = "2026-10-30".into();
        let mut send = task("send", "Send the certificate");
        send.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "form".into(), gap: 0, months: 0, ..Default::default() });
        let mut gone = task("gone", "Pay the bill");
        gone.due = "2026-10-01".into();
        gone.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "form".into(), gap: 0, months: 0, ..Default::default() });
        let tasks = vec![form, send, gone];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let view = now(&cx, Weather::Clear, &BTreeSet::new());
        let first = view.now.clone().unwrap();
        assert_eq!(first.title, "Fill the housing form");
        assert_eq!(view.why, vec!["Its date is 30 October: three weeks left.", "It frees two other steps."]);
        assert_eq!((first.due.as_str(), first.estimate.as_str()), ("By 30 October: three weeks left", "About 15 minutes"));
        let waiting = card(&cx, &tasks[2]);
        assert_eq!((waiting.waits.as_str(), waiting.due.as_str()), ("Waits for: Fill the housing form", "Date asked: 1 October"));
        let fr = Translator::new("fr");
        let cx = Context { tr: &fr, ..cx };
        assert_eq!(now(&cx, Weather::Clear, &BTreeSet::new()).why[0], "Sa date est le 30 octobre\u{202f}: encore trois semaines.");
        let cx = Context { tr: &tr, ..cx };
        // An hour on its date: said, and counted the same.
        let timed = Task { due: "2026-10-30T16:00".into(), ..task("timed", "Send the file") };
        assert_eq!(due_text(&cx, &timed), "By 30 October, 16:00: three weeks left");
        assert_eq!(due_text(&cx, &Task { due: "2026-10-01T16:00".into(), ..timed.clone() }), "Date asked: 1 October, 16:00");
        // Tied to one time of a repeating event, the date its tie's: what it comes before, then, past, that it was.
        let link = crate::tasks::Link { uri: crate::links::event_uri("series"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
        let outings: BTreeMap<String, crate::pairs::Outing> = [("series".to_string(), crate::pairs::Outing { title: "Team meeting".into(), start: 1, leg: None, recurring: true })].into_iter().collect();
        let cx = Context { outings: &outings, ..cx };
        let tied = Task { due: "2099-11-10T11:00".into(), due_written: "2099-11-10T11:00".into(), occurrence: "20991110T100000Z".into(), links: vec![link.clone()], ..task("tied", "Bring the slides") };
        assert!(due_text(&cx, &tied).starts_with("Before: Team meeting, ") && due_text(&cx, &tied).ends_with("10 Nov 11:00"), "{}", due_text(&cx, &tied));
        let passed = Task { due: "2020-11-10T11:00".into(), due_written: "2020-11-10T11:00".into(), occurrence: "20201110T100000Z".into(), links: vec![link], ..task("passed", "Bring the slides") };
        assert!(due_text(&cx, &passed).starts_with("Was before: Team meeting, "), "{}", due_text(&cx, &passed));
        // Minutes chosen by their number: "1 minute", not "1 minutes".
        assert_eq!((minutes_text(&tr, "task-spent-time", 1, None), minutes_text(&tr, "task-spent-time", 25, None)), ("1 minute so far".to_string(), "25 minutes so far".to_string()));
        assert_eq!(minutes_text(&fr, "task-session-time", 1, Some("lundi 5 octobre".into())), "lundi 5 octobre\u{202f}: 1 minute");
    }

    /// A task made on the page in hours that hide it stays in view until you
    /// leave the page, its row saying when it comes back (decided 3 November
    /// 2026); forgotten as you leave, the hours hide it again.
    #[test]
    fn with_a_deadline_lists_the_dated_tasks_nearest_first() {
        let tr = Translator::new("en");
        let tasks = vec![
            Task { due: "2026-11-20".into(), ..task("late", "Renew the card") },
            Task { due: "2026-11-12T17:00".into(), ..task("hour", "Send the file") },
            Task { due: "2026-11-12".into(), ..task("day", "Fill the form") },
            task("none", "Read the book"),
            Task { due: "2026-11-01".into(), status: Status::Completed, completed: Some(4_102_444_800), ..task("done", "Pay the rent") },
            Task { due: "2026-11-03".into(), ..task("passed", "Return the form") },
        ];
        let plan = plan(&tasks, "2026-11-08".parse().unwrap(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let filter = Filter::default();
        let (spent, stopped, outings) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let cx = Context { filter: &filter, offices: Offices::always(), tasks: &tasks, plan: &plan, today: "2026-11-08".parse().unwrap(), tr: &tr, projects: &[], spent: &spent, stopped: &stopped, outings: &outings };
        // Two quiet headings (16 December 2026): the date passed, then what comes; no count, no lateness.
        fn headed(cx: &Context, done: bool) -> Vec<(String, Vec<String>)> {
            list(cx, "deadline", done, "", Fold::Open).groups.iter().map(|g| (g.title.clone(), g.rows.iter().map(|r| r.uid.clone()).collect())).collect()
        }
        let said = |title: &str, uids: &[&str]| (title.to_string(), uids.iter().map(|u| u.to_string()).collect::<Vec<_>>());
        assert_eq!(headed(&cx, false), [said("Date passed", &["passed"]), said("Coming up", &["day", "hour", "late"])], "a whole day, then its hours; none without a date");
        assert_eq!(headed(&cx, true), [said("Date passed", &["passed"]), said("Coming up", &["day", "hour", "late", "done"])], "the done ones after them all");
        // Asked for today: coming up.
        let on_the_day = Context { today: "2026-11-12".parse().unwrap(), offices: Offices::always(), ..cx };
        assert_eq!(headed(&on_the_day, false)[1].1, ["day", "hour", "late"]);
        // Nothing coming: the done ones end « Date passed ».
        let few: Vec<Task> = tasks.iter().filter(|t| ["passed", "done"].contains(&t.uid.as_str())).cloned().collect();
        let fr = Translator::new("fr");
        let past = Context { tasks: &few, offices: Offices::always(), ..on_the_day };
        assert_eq!(headed(&past, true), [said("Date passed", &["passed", "done"])]);
        let french = Context { tr: &fr, offices: Offices::always(), ..past };
        assert_eq!(list(&french, "deadline", false, "", Fold::Open).groups[0].title, "Date passée");
    }

    #[test]
    fn a_task_made_in_quiet_time_stays_in_view_with_its_line() {
        use crate::areas::Week;
        use crate::quiet::QuietTasks;
        let today: Date = "2026-10-05".parse().unwrap();
        let mut taxes = task("taxes", "Pay the taxes");
        taxes.categories = vec!["Admin".into()];
        let mut joy = task("joy", "Garden");
        joy.categories = vec!["joy".into()];
        let tasks = vec![taxes, joy];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let areas = crate::areas::TaskAreas { personal_categories: vec!["joy".into()], ..crate::areas::TaskAreas::usual() };
        let evening = QuietTasks { time: crate::areas::Time::Leisure, week: Week { work_hours: true, ..Week::default() }, areas, no_movement: false, here: crate::areas::Here::default() };
        let line = "Out of these hours: back tomorrow at 09:00.".to_string();
        let titles = |filter: &Filter| {
            let cx = Context { filter, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            list(&cx, "project", false, "", Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| (r.title.clone(), r.comes_back.clone()))).collect::<Vec<_>>()
        };
        let quiet = Filter { quiet: Some(evening.clone()), ..Filter::default() };
        assert_eq!(titles(&quiet), [("Garden".to_string(), String::new())], "the evening: yours alone");
        let made = Filter { fresh: BTreeMap::from([("taxes".to_string(), line.clone()), ("joy".to_string(), line.clone())]), ..quiet.clone() };
        let mut shown = titles(&made);
        shown.sort();
        assert_eq!(shown, [("Garden".to_string(), String::new()), ("Pay the taxes".to_string(), line)], "made here: kept, its line said only while the hours hide it");
        assert_eq!(titles(&quiet).len(), 1, "forgotten as you leave: hidden again");
    }

    #[test]
    fn one_kind_at_a_time() {
        let today: Date = "2026-10-05".parse().unwrap();
        let mut call = task("call", "Call the bank");
        call.kind = "call".into();
        call.categories = vec!["Money".into()];
        // Waits for a message: the plan keeps the wait when messages are not shown.
        call.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "write".into(), gap: 0, months: 0, ..Default::default() });
        let mut write = task("write", "Write to the bank");
        write.kind = "write".into();
        let mut other = task("other", "Call the CAF");
        other.kind = "call".into();
        let tasks = vec![call, write, other];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let calls = Filter { kind: "call".into(), ..Filter::default() };
        let cx = Context { filter: &calls, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let titles: Vec<String> = list(&cx, "project", false, "", Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| r.title.clone())).collect();
        // In the plan's order: the free call first, the one that waits after.
        assert_eq!(titles, vec!["Call the CAF", "Call the bank"]);
        assert_eq!(now(&cx, Weather::Clear, &BTreeSet::new()).now.unwrap().title, "Call the CAF", "the bank's call still waits for the message");
        assert_eq!(card(&cx, &tasks[0]).waits, "Waits for: Write to the bank");
        let money = Filter { category: "money".into(), ..Filter::default() };
        let cx = Context { filter: &money, ..cx };
        assert_eq!(board(&cx, None, Fold::Open).columns.iter().map(|c| c.cards.len()).sum::<usize>(), 1);
    }

    /// The agenda filter's lists (several agendas): a list it leaves out has
    /// its tasks in no view, Now included; the plan stays whole, so the next
    /// step comes from another list.
    #[test]
    fn a_list_the_agenda_filter_leaves_out_is_in_no_view() {
        let today: Date = "2026-10-05".parse().unwrap();
        let at = |uid: &str, title: &str, list: &str| Task { list_id: list.into(), ..task(uid, title) };
        let tasks = vec![at("report", "Send the report", "dav/work-tasks"), at("coat", "Buy a winter coat", "dav/home-tasks")];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let filter = Filter { lists_off: ["dav/work-tasks".to_string()].into(), ..Filter::default() };
        let cx = Context { filter: &filter, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let titles: Vec<String> = list(&cx, "project", false, "", Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| r.title.clone())).collect();
        assert_eq!(titles, vec!["Buy a winter coat"]);
        assert_eq!(now(&cx, Weather::Clear, &BTreeSet::new()).now.unwrap().title, "Buy a winter coat");
        assert_eq!(board(&cx, None, Fold::Open).columns.iter().map(|c| c.cards.len()).sum::<usize>(), 1);
        // The Gantt too (the test report of 30 November 2026: List, Board and Gantt, by agenda).
        let bars: Vec<String> = timeline(&cx, None, &[false; 7], Fold::Open).rows.iter().map(|b| b.title.clone()).collect();
        assert_eq!(bars, vec!["Buy a winter coat"]);
        assert_eq!(plan.items.len(), 2, "the plan whole");
    }

    /// What a word decided is said in one sentence, and only when it decided; a card carries its
    /// task's word, its row its own alone; what can wait is never ahead for being started or late.
    #[test]
    fn a_word_that_decided_is_said() {
        let today: Date = "2026-10-05".parse().unwrap();
        let tr = Translator::new("en");
        let filter = Filter::default();
        let said = |tasks: &[Task], weather: Weather| {
            let plan = plan(tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
            let cx = Context { filter: &filter, offices: Offices::always(), tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let view = now(&cx, weather, &BTreeSet::new());
            let first = view.now.unwrap();
            (first.uid, view.why.join(" "), first.importance, first.importance_said)
        };
        let (important, after, waits) = (tr.text("task-why-important", None), tr.text("task-why-important-after", None), tr.text("task-why-can-wait", None));
        let form = Task { priority: 3, estimate: 60, ..task("form", "Fill in the form") };
        let plain = Task { estimate: 5, ..task("call", "Call") };
        let polish = Task { priority: 9, status: Status::InProcess, due: "2026-10-01".into(), ..task("polish", "Polish") };
        assert_eq!(said(&[plain.clone(), form.clone(), polish.clone()], Weather::Clear), ("form".into(), important.clone(), Importance::Important, "Important".into()));
        // Alone, or beside its equals, its word decided nothing.
        assert!(!said(&[form.clone()], Weather::Clear).1.contains(&important));
        // What an important task waits for.
        let blocked = Task { relations: vec![Relation { kind: "DEPENDS-ON".into(), uid: "print".into(), ..Default::default() }], ..form.clone() };
        let (uid, why, word, own) = said(&[plain.clone(), blocked, Task { estimate: 30, ..task("print", "Print it") }], Weather::Clear);
        assert_eq!((uid.as_str(), word, own.as_str()), ("print", Importance::Normal, ""), "the card shows the task's own word");
        assert!(why.contains(&after) && !why.contains(&important), "{why}");
        // Started and late, it comes after a normal one; when nothing else is free, it says so.
        assert_eq!(said(&[polish.clone(), plain.clone()], Weather::Clear).0, "call");
        let (uid, why, word, own) = said(&[polish.clone()], Weather::Clear);
        assert_eq!((uid.as_str(), word, own.as_str()), ("polish", Importance::CanWait, "Can wait"));
        assert!(why.contains(&waits), "{why}");
        // In fog with nothing small, the smallest that cannot wait.
        let long = |t: Task, minutes: u32| Task { estimate: minutes, ..t };
        assert_eq!(said(&[long(Task { status: Status::NeedsAction, ..polish }, 40), long(plain, 60)], Weather::Fog).0, "call");
        // A step says its bigger task's word; its row says only its own.
        let step = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "form".into(), ..Default::default() }], ..task("sign", "Sign") };
        let (uid, _, word, own) = said(&[form, step], Weather::Clear);
        assert_eq!((uid.as_str(), word, own.as_str()), ("sign", Importance::Important, ""));
    }

    #[test]
    fn steps_of_each_other_are_still_listed() {
        // Two tasks each a step of the other (a file from elsewhere): listed once each, not lost.
        let today: Date = "2026-10-05".parse().unwrap();
        let step_of = |uid: &str, title: &str, parent: &str| Task { relations: vec![Relation { kind: "PARENT".into(), uid: parent.into(), gap: 0, months: 0, ..Default::default() }], ..task(uid, title) };
        let tasks = vec![step_of("a", "First", "b"), step_of("b", "Second", "a"), task("c", "Third")];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let mut titles: Vec<String> = list(&cx, "project", false, "", Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| r.title.clone())).collect();
        titles.sort();
        assert_eq!(titles, vec!["First", "Second", "Third"]);
    }

    /// A composed task (§7.2): "Going to the doctor", tied to Doctor (5
    /// January 2099, 14:00, the bus at 13:10), its steps the card (done),
    /// the teeth and the bag; and a set-aside one.
    fn doctor() -> (Vec<Task>, BTreeMap<String, crate::pairs::Outing>, Date) {
        let today: Date = "2099-01-05".parse().unwrap();
        let step = |uid: &str, title: &str, created: i64| Task { relations: vec![Relation { kind: "PARENT".into(), uid: "prep".into(), gap: 0, months: 0, ..Default::default() }], created, ..task(uid, title) };
        let prep = Task { links: vec![crate::tasks::Link { uri: "sioul:event/doctor".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }], ..task("prep", "Going to the doctor") };
        let done = Task { status: Status::Completed, completed: Some(1), ..step("card", "Find the card", 1) };
        let aside = Task { status: Status::Cancelled, set_aside: "older".into(), set_aside_end: 1, ..step("form", "Print the form", 2) };
        let tasks = vec![prep, done, aside, step("teeth", "Brush teeth", 3), step("bag", "Check the bag", 4)];
        let at = |hm: &str| format!("2099-01-05T{hm}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::system()).unwrap().timestamp().as_second();
        let outings = [("doctor".to_string(), crate::pairs::Outing { title: "Doctor".into(), start: at("14:00"), leg: Some(("Bus 24".into(), at("13:10"))), recurring: false })].into_iter().collect();
        (tasks, outings, today)
    }

    /// Now's reason for a step of a composed task (§7.2): which step of
    /// what, what it comes before; then its next step; no count of what is left.
    #[test]
    fn now_says_which_step_and_what_it_comes_before() {
        let (mut tasks, outings, today) = doctor();
        // The bag can wait (it starts in February), and another task is free: Then is still the
        // task's next step, never the plan's next task.
        tasks.iter_mut().filter(|t| t.uid == "bag").for_each(|t| t.start = "2099-02-01".into());
        tasks.push(Task { created: 10, ..task("bank", "Call the bank") });
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &outings };
        let view = now(&cx, Weather::Clear, &BTreeSet::new());
        assert_eq!(view.now.as_ref().map(|c| c.title.as_str()), Some("Brush teeth"));
        assert_eq!(view.why, ["Second step of “Going to the doctor”.", "It comes before Bus 24 at 13:10."], "the card done counts, the one set aside not");
        assert_eq!(view.then.as_ref().map(|c| c.title.as_str()), Some("Check the bag"), "then: its next step");
        assert!(view.now.as_ref().is_some_and(|c| c.steps.is_empty()), "no count of what is left");
        // In French.
        let fr = Translator::new("fr");
        let cx = Context { tr: &fr, ..cx };
        assert_eq!(now(&cx, Weather::Clear, &BTreeSet::new()).why[0], "Deuxième étape de «\u{202f}Going to the doctor\u{202f}».");
    }

    /// The fold (§7.2): a task with steps is one row in List, one card in
    /// the Board, one bar in the Gantt, its line naming its appointment's
    /// time and its next step; opened, its steps in order; Done too still
    /// lists a step set aside under it.
    #[test]
    fn a_task_with_steps_is_one_row_until_opened() {
        let (tasks, outings, today) = doctor();
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &outings };
        let none = BTreeSet::new();
        let opened: BTreeSet<String> = ["prep".to_string()].into();
        let rows = |done: bool, fold: Fold| -> Vec<(String, bool, String)> { list(&cx, "project", done, "", fold).groups.iter().flat_map(|g| g.rows.iter().map(|r| (r.title.clone(), r.folded, r.fold_line.clone()))).collect() };
        let folded = rows(false, Fold::Opened(&none));
        assert_eq!(folded.len(), 1, "one row: {folded:?}");
        assert!(folded[0].1 && folded[0].2.ends_with("14:00 · next: Brush teeth"), "{folded:?}");
        assert_eq!(rows(false, Fold::Opened(&opened)).iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Going to the doctor", "Brush teeth", "Check the bag"], "opened: its steps in order");
        assert_eq!(rows(false, Fold::Open).len(), 3, "agents see every row");
        assert_eq!(rows(true, Fold::Opened(&none)).iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Going to the doctor", "Print the form"], "Done too: the one set aside still listed");
        assert_eq!(list(&cx, "project", false, "teeth", Fold::Opened(&none)).groups.iter().flat_map(|g| g.rows.iter()).filter(|r| r.title == "Brush teeth").count(), 1, "a search opens it");
        // The Board: one card, where its step furthest on is.
        let board_cards = |fold: Fold| -> Vec<(Column, String, bool)> { board(&cx, None, fold).columns.iter().flat_map(|c| c.cards.iter().map(move |k| (c.id, k.title.clone(), k.folded))).collect() };
        assert_eq!(board_cards(Fold::Opened(&none)), [(Column::Ready, "Going to the doctor".to_string(), true)]);
        assert_eq!(board_cards(Fold::Opened(&opened)).len(), 2, "opened: its steps");
        // The Gantt: one bar.
        let bars = timeline(&cx, None, &[false; 7], Fold::Opened(&none)).rows;
        assert_eq!(bars.iter().map(|b| (b.title.as_str(), b.folded)).collect::<Vec<_>>(), [("Going to the doctor", true)]);
    }

    /// What an appointment over set aside is listed with the done tasks,
    /// however old, said so (review of 4d7bab4, later 8): the way back that
    /// needs no card. Never a task cancelled by hand, nor one brought back.
    #[test]
    fn the_done_tasks_list_what_was_set_aside() {
        let today: Date = "2026-12-20".parse().unwrap();
        let aside = Task { status: Status::Cancelled, set_aside: "visit".into(), set_aside_end: 1_793_280_600, ..task("aside", "Find the card") };
        let dropped = Task { status: Status::Cancelled, ..task("dropped", "Dropped by hand") };
        let back = Task { set_aside: "visit".into(), brought_back: true, ..task("back", "Brought back") };
        // A mark without its end (review of 468a123, §3.8): no empty date said.
        let unended = Task { status: Status::Cancelled, set_aside: "visit".into(), ..task("unended", "Call the clinic") };
        // Cancelled with its appointment: said so, never as over (TODO 15aw).
        let with = Task { status: Status::Cancelled, set_aside: "visit".into(), set_aside_end: 1_793_280_600, cancelled_with: true, ..task("with", "Print the form") };
        let tasks = vec![aside, dropped, back, unended, with];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let rows = |done: bool| -> Vec<(String, String)> { list(&cx, "project", done, "", Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| (r.title.clone(), r.set_aside.clone()))).collect() };
        let mut shown = rows(true);
        shown.sort();
        assert_eq!(shown.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Brought back", "Call the clinic", "Find the card", "Print the form"], "set aside, and the open one");
        assert!(shown.iter().any(|(t, said)| t == "Print the form" && said == "Cancelled with its appointment"), "{shown:?}");
        assert!(shown.iter().any(|(t, said)| t == "Find the card" && said.starts_with("Set aside") && said.contains("29 October")), "{shown:?}");
        assert!(shown.iter().any(|(t, said)| t == "Call the clinic" && said == "Set aside, its appointment over"), "{shown:?}");
        assert!(shown.iter().all(|(t, said)| t != "Brought back" || said.is_empty()));
        assert_eq!(rows(false).iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Brought back"], "with the open ones alone, not listed");
    }

    /// A wait's gap said beside it in the task's details, wherever it is
    /// written: in the task that comes first (the import's and the form's
    /// FINISHTOSTART), or in the one that waits.
    #[test]
    fn a_waits_gap_is_said() {
        let today: Date = "2026-10-05".parse().unwrap();
        let mut letter = task("letter", "Send the letter");
        letter.relations.push(Relation { kind: "FINISHTOSTART".into(), uid: "call".into(), gap: 14 * 1440, months: 0, ..Default::default() });
        let mut form = task("form", "Fill the form");
        form.relations.push(Relation { kind: "NEXT".into(), uid: "call".into(), gap: 3 * 1440, months: 0, ..Default::default() });
        let mut call = task("call", "Call about the answer");
        call.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "photo".into(), gap: 90, months: 0, ..Default::default() });
        call.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "copy".into(), gap: 0, months: 0, ..Default::default() });
        let tasks = vec![letter, form, call, task("photo", "Take the photo"), task("copy", "Copy the form")];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        for (language, said) in [
            ("en", [("letter", "two weeks after it"), ("form", "three days after it"), ("photo", "1 h 30 after it"), ("copy", "")]),
            ("fr", [("letter", "deux semaines après elle"), ("form", "trois jours après elle"), ("photo", "1 h 30 après elle"), ("copy", "")]),
        ] {
            let tr = Translator::new(language);
            let everything = Filter::default();
            let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let view = detail(&cx, &tasks[2], &[], &[], 30);
            for (uid, words) in said {
                let wait = view.waits_for.iter().find(|w| w.0 == uid).unwrap_or_else(|| panic!("{uid} in {:?}", view.waits_for));
                assert_eq!(wait.2, words, "{language} {uid}");
            }
        }
        let cx = Context { filter: &Filter::default(), offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &Translator::new("en"), projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        assert_eq!(gap_words(&cx, crate::tasks::Gap::minutes(1440)), "a day after it");
        assert_eq!(gap_words(&cx, crate::tasks::Gap::months(2)), "two months after it");
        assert_eq!(gap_words(&cx, crate::tasks::Gap::minutes(120)), "two hours after it");
        // Its longest time and its end, in the same words (TODO 15at.1); none said, as before.
        use crate::tasks::GapEnd;
        assert_eq!(gap_words(&cx, crate::tasks::Gap::minutes(30).bounded(45, GapEnd::Ring)), "30 min after it, at most 45 min, rings at the end");
        assert_eq!(gap_words(&cx, crate::tasks::Gap::minutes(1440).bounded(3 * 1440, GapEnd::Quiet)), "a day after it, at most 3 days, says nothing at the end");
        assert_eq!(gap_words(&cx, crate::tasks::Gap::minutes(0).bounded(120, GapEnd::Tell)), "at most 2 h");
        let fr = Translator::new("fr");
        let cx = Context { tr: &fr, offices: Offices::always(), ..cx };
        assert_eq!(gap_words(&cx, crate::tasks::Gap::minutes(30).bounded(45, GapEnd::Ring)), "30 min après elle, au plus 45 min, sonne à la fin");
    }

    /// A template at rest is in no list, found by a search (TODO 15z).
    #[test]
    fn a_template_at_rest_is_found_by_a_search_only() {
        let today: Date = "2026-12-15".parse().unwrap();
        let tasks = vec![Task { rhythm: crate::tasks::Rhythm::WhenWanted, ..task("piano", "Piano") }, task("mail", "Answer the mail")];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let cx = Context { filter: &Filter::default(), offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let uids = |query: &str| list(&cx, "list", false, query, Fold::Open).groups.iter().flat_map(|g| g.rows.iter().map(|r| r.uid.clone())).collect::<Vec<_>>();
        assert_eq!(uids(""), ["mail"]);
        assert_eq!(uids("piano"), ["piano"]);
    }

    /// A template's line after its title (TODO 15z): its usual length from its
    /// turns and the last time; nothing when never done.
    #[test]
    fn a_template_says_its_usual_length_and_its_last_time() {
        use crate::timelog::Session;
        let today: Date = "2026-12-16".parse().unwrap();
        let at = |day: &str| jiff::civil::date(day[..4].parse().unwrap(), day[5..7].parse().unwrap(), day[8..10].parse().unwrap()).at(18, 0, 0, 0).to_zoned(crate::zone::current()).unwrap().timestamp().as_second();
        let session = |day: &str, minutes: u32| Session { task: "piano".into(), start: at(day), minutes, ..Session::default() };
        let turn = crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: at("2026-12-12"), day: Some("2026-12-12".parse().unwrap()) };
        let piano = Task { rhythm: crate::tasks::Rhythm::WhenWanted, turn: Some(turn), ..task("piano", "Piano") };
        let tasks = vec![piano.clone()];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let cx = Context { filter: &Filter::default(), offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let sessions = vec![session("2026-12-01", 30), session("2026-12-05", 40), session("2026-12-05", 5), session("2026-12-12", 35)];
        assert_eq!(spent_said(&cx, &piano, &sessions), "35 min usually, last time Saturday");
        let never = Task { turn: None, ..piano.clone() };
        assert_eq!(spent_said(&cx, &never, &[]), "");
        // Chores-routines R1: called for today and timed today, it says today's minutes alone,
        // as a repeat does; the turns before are not summed into it.
        let called = Task { start: "2026-12-16".into(), ..piano.clone() };
        let today_too = [sessions.clone(), vec![session("2026-12-16", 12)]].concat();
        let mut args = tr.counted(12);
        args.set("time", short_minutes(&cx, 12));
        assert_eq!(spent_said(&cx, &called, &today_too), tr.text("task-spent-today", Some(&args)));
        assert_eq!(spent_said(&cx, &called, &sessions), spent_said(&cx, &piano, &sessions), "nothing today: its usual length and its last time");
    }

    /// The card's two pills read today (TODO 15g): a task that comes back
    /// says today's turn's meaning and version, nothing from another day's;
    /// a task done once, its own meaning.
    #[test]
    fn the_pills_read_today_s_turn() {
        use crate::tasks::Meaning;
        let today: Date = "2026-12-15".parse().unwrap();
        let comes_back = Task { repeat: "weekly".into(), estimate: 20, estimate_long: 45, meaning: Meaning::Chore, meaning_on: Some((today, Meaning::Care)), ..task("shower", "Shower") };
        let yesterday = Task { meaning_on: Some(("2026-12-14".parse().unwrap(), Meaning::Care)), long_on: Some(("2026-12-14".parse().unwrap(), true)), ..comes_back.clone() };
        let once = Task { meaning: Meaning::Chore, ..task("once", "Clean the oven") };
        let tasks = vec![comes_back, yesterday.clone(), once];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let cx = Context { filter: &Filter::default(), offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let said = |t: &Task| {
            let view = detail(&cx, t, &[], &[], 30);
            (view.meaning_now, view.long_now)
        };
        assert_eq!(said(&tasks[0]), ("care".to_string(), true), "self-care today: the long version");
        assert_eq!(said(&yesterday), (String::new(), false), "yesterday's turn says nothing of today's");
        assert_eq!(said(&tasks[2]), ("chore".to_string(), false));
    }

    /// A task spread by the waits between its steps (tasks-model §4.1, §9.1): each step says the
    /// wait its end starts; once done, the next one until when at most, and nothing past it; the
    /// task its minutes of hands and the time they take in all. A task without such a wait says nothing.
    #[test]
    fn a_spread_task_says_its_waits_and_both_its_sizes() {
        let zone = crate::zone::current();
        let today: Date = "2026-10-05".parse().unwrap();
        let at = |hm: &str| today.to_datetime(hm.parse::<jiff::civil::Time>().unwrap()).to_zoned(zone.clone()).unwrap();
        let step = |uid: &str, place: i64, estimate: u32, after: Option<(&str, i64, i64)>| {
            let mut made = Task { estimate, sort_order: Some(place), ..task(uid, uid) };
            made.relations.push(Relation { kind: "PARENT".into(), uid: "bread".into(), ..Default::default() });
            if let Some((before, least, most)) = after {
                made.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: before.into(), gap: least, most, ..Default::default() });
            }
            made
        };
        let open = vec![task("bread", "Bread"), step("mix", 1, 10, None), step("fold", 2, 5, Some(("mix", 30, 60))), step("bake", 3, 30, Some(("fold", 1440, 0)))];
        let mut going = open.clone();
        going[1].status = Status::Completed;
        going[1].completed = Some(at("13:40").timestamp().as_second());
        let mut plain = open.clone();
        for made in &mut plain {
            made.relations.retain(|r| r.kind == "PARENT");
        }
        let said = |tasks: &[Task], hour: &str, language: &str| {
            let now = at(hour);
            let plan = plan(tasks, today, &Settings { now: Some(now.timestamp().as_second()), ..Settings::default() }, &BTreeMap::new(), &BTreeSet::new());
            let tr = Translator::new(language);
            let everything = Filter::default();
            let cx = Context { filter: &everything, offices: Offices { now: Some(now), ..Offices::always() }, tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let view = detail(&cx, &tasks[0], &[], &[], 30);
            assert_eq!(view.steps.len(), view.step_waits.len());
            (view.step_waits, view.spread_said)
        };
        assert_eq!(said(&open, "13:00", "en"), (vec!["then 30 min, at most 1 h".into(), "then 1 day".into(), String::new()], "45 min of work over 25 h".to_string()));
        assert_eq!(said(&open, "13:00", "fr"), (vec!["puis 30 min, au plus 1 h".into(), "puis 1 jour".into(), String::new()], "45 min de gestes sur 25 h".to_string()));
        assert_eq!(said(&going, "13:50", "en").0, [String::new(), "by 14:40 at the latest  ·  then 1 day".into(), String::new()]);
        assert_eq!(said(&going, "14:41", "en").0, [String::new(), "then 1 day".into(), String::new()], "its longest time passed: nothing said of it");
        assert_eq!(said(&plain, "13:00", "en"), (vec![String::new(); 3], String::new()));
        // When to start (TODO 15at.2): the fold would fall during the dentist; none said once a step is
        // done, without a longest time, or when all falls well.
        let start = |tasks: &[Task], hour: &str, language: &str| {
            let now = at(hour);
            let event = |title: &str, from: &str, to: &str| crate::agenda::Occurrence { summary: title.into(), start: at(from).timestamp().as_second(), end: at(to).timestamp().as_second(), ..Default::default() };
            let settings = Settings::default();
            let plan = plan(tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
            let tr = Translator::new(language);
            let everything = Filter::default();
            let cx = Context { filter: &everything, offices: Offices::always(), tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            start_said(&cx, &tasks[0], &[event("Dentist", "14:00", "15:00")], &settings, &now)
        };
        assert_eq!(start(&open, "13:20", "en"), "Started now: “fold” would come during “Dentist”. Started at 15:00, all of it fits.");
        assert_eq!(start(&open, "13:20", "fr"), "En commençant maintenant\u{202f}: «\u{202f}fold\u{202f}» tomberait pendant «\u{202f}Dentist\u{202f}». En commençant à 15:00, tout tombe bien.");
        for (tasks, hour) in [(&open, "12:00"), (&going, "13:20"), (&plain, "13:20")] {
            assert_eq!(start(tasks, hour, "en"), "", "{hour}");
        }
    }

    /// A wait counted to the minute (TODO 15ad) says its hour on the card
    /// while it runs: « Attend jusqu'à 09:30 ».
    #[test]
    fn a_wait_of_minutes_says_its_hour() {
        let zone = crate::zone::current();
        let today: Date = "2026-10-05".parse().unwrap();
        let at = |hm: &str| today.to_datetime(hm.parse::<jiff::civil::Time>().unwrap()).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let fold = Task { status: Status::Completed, completed: Some(at("09:00")), ..task("fold", "First fold") };
        let mut next = task("next", "Second fold");
        next.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "fold".into(), gap: 30, months: 0, ..Default::default() });
        let tasks = vec![fold, next];
        let plan = plan(&tasks, today, &Settings { now: Some(at("09:10")), ..Settings::default() }, &BTreeMap::new(), &BTreeSet::new());
        for (language, said) in [("en", "Waits until 09:30"), ("fr", "Attend jusqu’à 09:30")] {
            let tr = Translator::new(language);
            let everything = Filter::default();
            let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            assert_eq!(card(&cx, &tasks[1]).waits, said, "{language}");
        }
    }

    /// A task that waits for one given up for good says so on its card
    /// (« Attend Lancer la lessive, abandonnée », TODO 15m), and its details
    /// name that one, for « Give up too » and « No longer needs it »; one
    /// set aside by its appointment is not given up.
    #[test]
    fn a_wait_for_a_task_given_up_says_so() {
        let today: Date = "2026-03-02".parse().unwrap();
        let wash = Task { status: Status::Cancelled, repeat: "daily".into(), ..task("wash", "Run the washing machine") };
        let mut hang = task("hang", "Hang the laundry");
        hang.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "wash".into(), gap: 0, months: 0, ..Default::default() });
        let aside = Task { status: Status::Cancelled, set_aside: "visit".into(), ..task("aside", "Find the card") };
        let mut call = task("call", "Call the clinic");
        call.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "aside".into(), gap: 0, months: 0, ..Default::default() });
        let tasks = vec![wash, hang, aside, call];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        for (language, said) in [("en", "Waits for: Run the washing machine, given up"), ("fr", "Attend\u{202f}: Run the washing machine, abandonnée")] {
            let tr = Translator::new(language);
            let everything = Filter::default();
            let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let view = detail(&cx, &tasks[1], &[], &[], 30);
            assert_eq!(view.card.waits, said, "{language}");
            assert_eq!(view.given_up, ["wash"]);
            assert!(detail(&cx, &tasks[3], &[], &[], 30).given_up.is_empty(), "set aside by its appointment: not given up");
        }
    }

    /// Not negotiable on Now (docs/tasks.md, "Not negotiable"): on a foggy day,
    /// what cannot wait before 8:10 comes first, heavy or not, longer than fog's
    /// small steps, and says why; the page says once that it comes first and
    /// that the plan moved other steps to make room; in French too. Nothing
    /// held today: no line.
    #[test]
    fn what_cannot_wait_comes_first_on_now() {
        let today: Date = "2026-10-05".parse().unwrap();
        let step = |uid: &str, title: &str, place: i64, minutes: u32| Task {
            relations: vec![Relation { kind: "PARENT".into(), uid: "leave".into(), gap: 0, months: 0, ..Default::default() }],
            sort_order: Some(place),
            estimate: minutes,
            demands: crate::demands::Demands { cognitive: Some(8), ..crate::demands::Demands::default() },
            ..task(uid, title)
        };
        let leave = Task { due: "2026-10-05T08:10".into(), non_negotiable: true, ..task("leave", "Before leaving") };
        let small = Task { estimate: 5, demands: crate::demands::Demands { cognitive: Some(2), ..crate::demands::Demands::default() }, ..task("small", "Water the plant") };
        let tasks = vec![leave, step("dress", "Dress the children", 1, 20), step("bags", "Pack the school bags", 2, 15), small];
        let mut fog = Settings { heavy_today: 0, today_percent: 30, ..Settings::default() };
        fog.capacity.limit = Some([4.0; 5]);
        let plan = plan(&tasks, today, &fog, &BTreeMap::new(), &BTreeSet::new());
        assert!(plan.eased.contains(&today), "{:?}", plan.days);
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let view = now(&cx, Weather::Fog, &BTreeSet::new());
        assert_eq!(view.now.as_ref().map(|c| c.title.as_str()), Some("Dress the children"));
        assert_eq!(view.why.first().map(String::as_str), Some("It cannot wait: before 08:10."));
        assert_eq!(view.firm_note, "Before 08:10, what cannot wait comes first. To make room, the plan moved some of today's other steps to later days.");
        assert_eq!(view.then.as_ref().map(|c| c.title.as_str()), Some("Pack the school bags"), "then its next step, in its order");
        let fr = Translator::new("fr");
        let cx = Context { tr: &fr, ..cx };
        let view = now(&cx, Weather::Fog, &BTreeSet::new());
        assert_eq!(view.why.first().map(String::as_str), Some("Elle ne peut pas attendre\u{202f}: avant 08:10."));
        assert!(view.firm_note.starts_with("Avant 08:10, ce qui ne peut pas attendre passe en premier."), "{}", view.firm_note);
        // Before work's hours (leisure: the calm view keeps no work), what cannot wait shows all the same.
        let work: Vec<Task> = tasks.iter().cloned().map(|t| Task { categories: vec!["work".into()], ..t }).collect();
        let plan = crate::plan::plan(&work, today, &fog, &BTreeMap::new(), &BTreeSet::new());
        let week = crate::areas::Week { work_hours: true, admin_hours: true, ..crate::areas::Week::default() };
        let areas = crate::areas::TaskAreas { work_categories: vec!["work".into()], ..crate::areas::TaskAreas::usual() };
        let quiet = Filter { quiet: Some(crate::quiet::QuietTasks { time: crate::areas::Time::Leisure, week, areas, no_movement: false, here: crate::areas::Here::default() }), ..Filter::default() };
        assert!(!quiet.wants(&work[1]) && quiet.wants_at_any_hour(&work[1]), "a work step waits for its hours");
        let cx = Context { filter: &quiet, tasks: &work, plan: &plan, tr: &tr, ..cx };
        let view = now(&cx, Weather::Clear, &BTreeSet::new());
        assert_eq!(view.now.as_ref().map(|c| c.title.as_str()), Some("Dress the children"));
        assert!(view.firm_note.starts_with("Before 08:10"), "{}", view.firm_note);
        let cx = Context { filter: &everything, ..cx };
        // The mark off: no line, and fog shows its small step.
        let loose: Vec<Task> = tasks.iter().cloned().map(|t| Task { non_negotiable: false, ..t }).collect();
        let plan = crate::plan::plan(&loose, today, &fog, &BTreeMap::new(), &BTreeSet::new());
        let cx = Context { tasks: &loose, plan: &plan, tr: &tr, ..cx };
        let view = now(&cx, Weather::Fog, &BTreeSet::new());
        assert_eq!((view.firm_note.as_str(), view.now.as_ref().map(|c| c.title.as_str())), ("", Some("Water the plant")));
    }

    /// Regression (review of light-cards, 3): Now proposed again at once a step put back
    /// "Not now" when its sibling was free, and on a fog day a task not negotiable today
    /// whatever its "later". It is now proposed after the others, by name.
    #[test]
    fn now_proposes_a_step_put_back_after_the_others() {
        let today: Date = "2026-10-05".parse().unwrap();
        let mut socks = task("socks", "Socks");
        socks.relations.push(Relation { kind: "PARENT".into(), uid: "case".into(), gap: 0, months: 0, ..Default::default() });
        let mut shirts = task("shirts", "Shirts");
        shirts.relations.push(Relation { kind: "PARENT".into(), uid: "case".into(), gap: 0, months: 0, ..Default::default() });
        let tasks = vec![task("case", "Pack the case"), socks, shirts];
        let later = Settings { later: ["socks".to_string()].into(), ..Settings::default() };
        let planned = plan(&tasks, today, &later, &BTreeMap::new(), &BTreeSet::new());
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &planned, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        for weather in [Weather::Clear, Weather::Fog] {
            assert_eq!(now(&cx, weather, &BTreeSet::new()).now.map(|c| c.uid).as_deref(), Some("shirts"), "{weather:?}");
        }
    }

    /// Tasks-availability T5 (§3.3, the day of 23 December): a task of the day put back comes
    /// back after the day's other steps and before another day's, never after every free task;
    /// Now lists it under « Plus tard aujourd'hui » meanwhile.
    #[test]
    fn now_lists_what_was_put_back() {
        let today: Date = "2026-10-05".parse().unwrap();
        let tasks = vec![Task { due: "2026-10-05".into(), estimate: 30, ..task("shop", "Shopping") }, Task { due: "2026-10-05".into(), estimate: 30, ..task("call", "Call") }, Task { due: "2026-10-12".into(), estimate: 45, ..task("other", "Another day's") }];
        let later = Settings { later: ["shop".to_string()].into(), ..Settings::flat([60; 7]) };
        let planned = plan(&tasks, today, &later, &BTreeMap::new(), &BTreeSet::new());
        assert!(planned.items["other"].start > Some(today), "another day's: {:?}", planned.items["other"]);
        let tr = Translator::new("en");
        let everything = Filter::default();
        let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &planned, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
        let view = now(&cx, Weather::Clear, &BTreeSet::new());
        assert_eq!(view.now.as_ref().map(|c| c.uid.as_str()), Some("call"));
        assert_eq!(view.then.as_ref().map(|c| c.uid.as_str()), Some("shop"), "before another day's task");
        assert_eq!(view.put_back.iter().map(|c| c.uid.as_str()).collect::<Vec<_>>(), ["shop"], "in sight under « Plus tard aujourd'hui »");
        assert_eq!(planned.next.as_deref(), Some("call"), "the plan's next step agrees");
        let ready: Vec<&str> = planned.ready.iter().map(String::as_str).collect();
        assert_eq!(ready, ["call", "shop", "other"]);
    }

    /// Review 23 R23-10, one count: what waits of a routine reads the same on
    /// its card, in the tab « Routines », and for MCP and the rules
    /// (`amount::now_of`): the settings' estimate for one that says none, the
    /// minutes worked off, those before the day of the person's word aside.
    #[test]
    fn what_waits_is_one_count_for_the_card_the_tab_and_mcp() {
        use crate::timelog::Session;
        let today: Date = "2026-10-05".parse().unwrap();
        let at = |when: &str| when.parse::<Timestamp>().unwrap().as_second();
        let dishes = Task { repeat: "daily".into(), every: 1, start: "2026-10-03".into(), estimate: 0, tight: crate::tasks::Tight::Adds, ..task("dishes", "Dishes") };
        let worded = Task { amount_on: Some(("2026-10-04".parse().unwrap(), 60)), ..dishes.clone() };
        let sessions = vec![
            Session { task: "dishes".into(), start: at("2026-10-04T12:00:00Z"), minutes: 10, ..Session::default() },
            Session { task: "dishes".into(), start: at("2026-10-05T12:00:00Z"), minutes: 20, ..Session::default() },
        ];
        let tr = Translator::new("en");
        let everything = Filter::default();
        let zone = crate::zone::current();
        for routine in [dishes, worded] {
            let tasks = vec![routine.clone()];
            let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
            let cx = Context { filter: &everything, offices: Offices::always(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let counted = crate::amount::now_of(&routine, &tasks, 12, &sessions, today, &zone).expect("it adds up");
            let (minutes, _) = crate::amount::rounded(&counted);
            let card = detail(&cx, &routine, &sessions, &[], 12).amount_said;
            assert!(card.contains(&minutes.to_string()), "the card: {card}, counted {minutes}");
            let tab = crate::routines::view(&tasks, &sessions, &tr, today, 12, &zone, &crate::routines::Narrow::default(), &crate::areas::TaskAreas::usual());
            assert_eq!(tab.today.first().map(|r| r.minutes), Some(counted.minutes), "the tab");
        }
    }

    /// The time spent after a card's title (the light cards, 15 December
    /// 2026): every session of a task done once, its steps' added; on a task
    /// that comes back, today's turn alone (TODO 15k); nothing spent, no
    /// label; hours said as hours; and in French.
    #[test]
    fn the_time_spent_after_the_title() {
        use crate::timelog::Session;
        let today: Date = "2026-10-05".parse().unwrap();
        let at = |when: &str| when.parse::<Timestamp>().unwrap().as_second();
        let mut once = task("valise", "Pack the case");
        let mut step = task("socks", "Socks");
        step.relations.push(Relation { kind: "PARENT".into(), uid: "valise".into(), gap: 0, months: 0, ..Default::default() });
        let mut makeup = task("makeup", "Makeup");
        makeup.repeat = "daily".into();
        let idle = task("idle", "Polish the shoes");
        once.estimate = 45;
        let tasks = vec![once.clone(), step.clone(), makeup.clone(), idle.clone()];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let sessions = vec![
            Session { task: "valise".into(), start: at("2026-10-04T09:00:00Z"), minutes: 5, ..Session::default() },
            Session { task: "socks".into(), start: at("2026-10-05T09:00:00Z"), minutes: 7, ..Session::default() },
            Session { task: "makeup".into(), start: at("2026-10-04T08:00:00Z"), minutes: 20, ..Session::default() },
            Session { task: "makeup".into(), start: at("2026-10-05T08:00:00Z"), minutes: 8, ..Session::default() },
        ];
        let offices = Offices { now: Some("2026-10-05T12:00:00+00:00[UTC]".parse().unwrap()), ..Offices::always() };
        let everything = Filter::default();
        for (language, spent, today_only, long) in [("en", "12 min spent", "8 min today", "1 h 05 spent"), ("fr", "12 min passées", "8 min aujourd’hui", "1 h 05 passées")] {
            let tr = Translator::new(language);
            let cx = Context { filter: &everything, offices: offices.clone(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &BTreeMap::new(), stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            assert_eq!(spent_said(&cx, &once, &sessions), spent, "every session, its step's added");
            assert_eq!(spent_said(&cx, &makeup, &sessions), today_only, "a task that comes back: today's turn alone");
            assert_eq!(spent_said(&cx, &idle, &sessions), "", "nothing spent: no label");
            let hour = [Session { task: "idle".into(), start: at("2026-10-05T09:00:00Z"), minutes: 65, ..Session::default() }];
            assert_eq!(spent_said(&cx, &idle, &hour), long);
            assert_eq!(detail(&cx, &once, &sessions, &[], 30).spent_said, spent, "its card's view says it");
            // A routine whose turns add up (chores-routines R6): its length pill says what waits.
            let dishes = Task { repeat: "daily".into(), every: 1, start: "2026-10-03".into(), estimate: 10, tight: crate::tasks::Tight::Adds, ..task("dishes", "Dishes") };
            let about = if language == "en" { "about 30 min" } else { "environ 30 min" };
            assert_eq!((detail(&cx, &dishes, &[], &[], 30).amount_said.as_str(), detail(&cx, &once, &[], &[], 30).amount_said.as_str()), (about, ""));
            // What was done in a round (16z): beside its round, newest first; a round that says
            // nothing adds no line.
            let mut said = sessions.clone();
            said[0].did = "packed the shoes".into();
            said.push(Session { task: "valise".into(), start: at("2026-10-05T10:00:00Z"), minutes: 3, did: " closed it ".into(), ..Session::default() });
            let rounds = detail(&cx, &once, &said, &[], 30).rounds;
            assert_eq!(rounds.iter().map(|r| r.did.as_str()).collect::<Vec<_>>(), ["closed it", "packed the shoes"]);
            assert_eq!(rounds[1].said, detail(&cx, &once, &sessions, &[], 30).sessions[0], "said as its round is");
            assert!(detail(&cx, &idle, &said, &[], 30).rounds.is_empty(), "nothing said: nothing listed");
            // What Put off… reads of a task on Now and on its card: not negotiable, and coming back.
            let firm = Task { non_negotiable: true, ..once.clone() };
            assert_eq!((card(&cx, &firm).non_negotiable, card(&cx, &firm).repeats), (true, false));
            assert_eq!((card(&cx, &makeup).non_negotiable, card(&cx, &makeup).repeats), (false, true));
            // And a routine's turn (chores-routines §4.5): Now's Put off… reads it as its card does.
            let dishes_card = card(&cx, &dishes);
            assert_eq!((dishes_card.routine, dishes_card.undone, dishes_card.worked), (true, "adds", false));
            assert_eq!((card(&cx, &once).routine, card(&cx, &once).undone), (false, ""));
            assert_eq!((card(&cx, &once).open_steps, card(&cx, &idle).open_steps), (1, 0), "its open steps, which Give up takes along");
            let worked = BTreeMap::from([("dishes".to_string(), 12u32)]);
            assert!(card(&Context { spent: &worked, ..cx }, &dishes).worked, "minutes on its turn");
        }
    }

    /// A chore's card says each step's minutes in this turn, its own steps' with them; the step's own
    /// card says them too, else its usual length, from its own past turns, its estimate as it was;
    /// « Temporiser… » reads the steps' time as the chore's.
    #[test]
    fn a_chore_s_steps_say_their_time() {
        use crate::tasks::{Turn, TurnEnd};
        use crate::timelog::Session;
        let today: Date = "2026-10-05".parse().unwrap();
        let at = |when: &str| when.parse::<Timestamp>().unwrap().as_second();
        let under = |uid: &str, of: &str| {
            let mut t = task(uid, uid);
            t.relations.push(Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() });
            t
        };
        let wash = Task { repeat: "daily".into(), every: 1, start: "2026-10-05".into(), due: "2026-10-05".into(), turn: Some(Turn { how: TurnEnd::Done, at: at("2026-10-04T18:00:00Z"), day: None }), ..task("wash", "Laundry") };
        let hang = Task { estimate: 10, ..under("hang", "wash") };
        let tasks = vec![wash.clone(), under("load", "wash"), hang.clone(), under("pegs", "load"), under("fold", "wash")];
        let plan = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let session = |task: &str, start: &str, minutes: u32| Session { task: task.into(), start: at(start), minutes, ..Session::default() };
        let sessions = vec![
            session("hang", "2026-10-02T09:00:00Z", 12),
            session("hang", "2026-10-03T09:00:00Z", 20),
            session("hang", "2026-10-04T09:00:00Z", 14),
            session("load", "2026-10-05T08:00:00Z", 3),
            session("pegs", "2026-10-05T08:10:00Z", 4),
        ];
        let offices = Offices { now: Some("2026-10-05T12:00:00+00:00[UTC]".parse().unwrap()), ..Offices::always() };
        let everything = Filter::default();
        let spent = crate::timelog::spent_now(&sessions, &tasks, &jiff::tz::TimeZone::UTC);
        for (language, this_turn, usually) in [("en", "7 min spent", "14 min usually"), ("fr", "7 min passées", "14 min d’habitude")] {
            let tr = Translator::new(language);
            let cx = Context { filter: &everything, offices: offices.clone(), tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &spent, stopped: &BTreeMap::new(), outings: &BTreeMap::new() };
            let chore = detail(&cx, &wash, &sessions, &[], 30);
            let said: BTreeMap<&str, u32> = chore.steps.iter().map(|s| s.uid.as_str()).zip(chore.step_minutes.iter().copied()).collect();
            assert_eq!(said, BTreeMap::from([("load", 7), ("hang", 0), ("fold", 0)]), "this turn's alone");
            assert_eq!(chore.worked, 7);
            assert!(card(&cx, &wash).worked, "worked on, by its steps");
            assert_eq!(spent_said(&cx, &tasks[1], &sessions), this_turn);
            assert_eq!((spent_said(&cx, &hang, &sessions).as_str(), detail(&cx, &hang, &sessions, &[], 30).edit.estimate), (usually, 10));
            assert_eq!(spent_said(&cx, &tasks[4], &sessions), "", "never timed: nothing");
        }
    }

    /// The person filter (decided on 15 December 2026): « Me » by
    /// default shows yours alone; « Everyone » every task; a person theirs.
    #[test]
    fn the_person_filter_is_yours_by_default_and_everyone_on_choice() {
        let alex = crate::tasks::Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: String::new() };
        let mine = Task { uid: "mine".into(), ..Task::default() };
        let theirs = Task { uid: "theirs".into(), for_others: true, not_yours: true, assigned_to: vec![alex.clone()], ..Task::default() };
        let nobodys = Task { uid: "nobodys".into(), not_yours: true, ..Task::default() };
        let shown = |f: &Filter| [&mine, &theirs, &nobodys].iter().filter(|t| f.wants(t)).map(|t| t.uid.clone()).collect::<Vec<_>>();
        assert_eq!(shown(&Filter::default()), ["mine"]);
        assert_eq!(shown(&Filter { assignee: ANYONE.into(), ..Filter::default() }), ["mine", "theirs", "nobodys"]);
        assert_eq!(shown(&Filter { assignee: "alex@example.org".into(), ..Filter::default() }), ["theirs"]);
        assert!(!Filter { assignee: ANYONE.into(), ..Filter::default() }.is_empty(), "everyone is a filter set");
    }

}
