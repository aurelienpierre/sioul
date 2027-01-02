// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What every type of object gives the rules (docs/rules.md, "One interface
//! for every type"): a snapshot of each object (`Item`), its fields by the
//! ids its declaration gives them (`declare::FieldDecl`), read by one reader
//! of conditions for every type (`holds`); and what happened to it, named
//! by its own declaration (`declare::TypeDecl::happened`) from its state and
//! from what this device saw of it before (`Memory`).
//!
//! Events are signals: each type's writer raises its signal (`signals`):
//! the vdir's one door for tasks, appointments and cards, which the sync
//! shares when a change made on another device or on a server arrives
//! (`vdir::store_item`), and the notes' writers. The pass that follows reads
//! the type's objects and asks its declaration what happened to each; what
//! no writer raised (a note another program changed, a deletion seen at a
//! fetch) is found the same way, by comparing with the memory, and raises
//! the same events. A rule's own write updates the memory in the same pass,
//! so that it is never read as a change.
//!
//! The memory is each device's own file, never shared
//! (`$XDG_STATE_HOME/sioul/rules/memory.json`, `Memory::FORMAT`): what each
//! device saw is compared with what it sees; what a change makes is named
//! from the change itself (`moment_object`), the same on every device, so
//! that two devices that both see one change act once.

use crate::agenda::EventRef;
use crate::contacts::Contact;
use crate::notes::Note;
use crate::tasks::{Status, Task};
use crate::text::contains_word;
use crate::wiring::declare::{self, Value};
use crate::wiring::store::{Condition, Join, When};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One object as a rule reads it, whatever its type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// Its type's id (`declare::TypeDecl::id`): "task", "event", "note", "contact".
    pub kind: &'static str,
    /// Its address (`sioul:task/<UID>`, `sioul:event/<UID>`, `sioul:note/<path>`, `sioul:contact/<UID>`).
    pub address: String,
    pub title: String,
    /// Where it is kept: a task's list or an event's calendar ("account/id"),
    /// a card's address book ("account/id"), a note's folder ("" for the notes' root).
    pub list: String,
    pub projects: Vec<String>,
    /// A task's or an event's categories, a note's tags, a card's groups.
    pub tags: Vec<String>,
    /// Its cards' UIDs.
    pub contacts: Vec<String>,
    /// A task: whom it involves, as its file says them, for a task made to write to them
    /// (`declare::CONFIRM_MODEL`); outside its digest.
    pub with: Vec<crate::tasks::ContactRef>,
    /// A task tied to a draft.
    pub draft: bool,
    /// An event with guests.
    pub guests: bool,
    /// When it was made, Unix seconds; 0 unsaid (then when this device first saw it).
    pub created: i64,
    /// A task: when it was done.
    pub done: Option<i64>,
    /// A task: open (to do, or under way).
    pub open: bool,
    /// A task: its date asked, the day.
    pub due: Option<Date>,
    /// An event: its first start and end, Unix seconds; 0 unreadable.
    pub start: i64,
    pub end: i64,
    /// An event that comes back, or cancelled; a task set aside (cancelled).
    pub recurring: bool,
    pub cancelled: bool,
    /// A task Sioul made for a health errand, by its own mark
    /// (`health::ERRAND`); never by a category or a title.
    pub errand: bool,
    /// A task with steps: when the latest of its steps done was done (Unix
    /// seconds), none while none of them is done (all open or set aside), or
    /// while one was set aside after it (its file's stamp).
    /// What "its last step done" is stamped with, the same on every device;
    /// outside its digest, so that reading it changes nothing ("changes").
    pub steps_done_at: Option<i64>,
    /// A task or an event: when its file says it last changed (LAST-MODIFIED,
    /// else DTSTAMP), Unix seconds, 0 unsaid; outside its digest. What a task
    /// set aside and an appointment moved are stamped and named with
    /// (`change_stamp`), the same on every device.
    pub modified: i64,
    /// An event: its file, where its times to come are read (`event_happened`,
    /// "a time of it comes"); outside its digest.
    pub source: String,
    /// An event kept in several calendars (`one_of_each`): the files of its
    /// other copies that are not cancelled; outside its digest.
    pub copies: Vec<String>,
    /// A task tied to one time of a repeating event, open or set aside: that
    /// event's address; outside its digest. The events some task waits on
    /// so are those whose times left out are read (`Memory`, `Mark::out`).
    pub time_of: String,
    /// Every field its declaration names, by the field's id, as words: what
    /// a condition reads (`holds`). A flag is `["yes"]` when it holds, absent otherwise.
    pub fields: BTreeMap<&'static str, Vec<String>>,
    /// What its type compares with the next time it is seen (a task's date
    /// asked, an appointment's start, a note's ticked boxes, a card's birthday).
    pub memo: BTreeMap<&'static str, String>,
}

impl Item {
    /// A field's words.
    pub fn field(&self, id: &str) -> &[String] {
        self.fields.get(id).map(Vec::as_slice).unwrap_or_default()
    }

    /// Its content as a rule reads it, as a short digest: the same on every
    /// device for the same object, whatever the bytes of its file. Where a
    /// task is in the time (`IN_TIME`) is left out: a task put in the
    /// background or back in hand has its own events, never "changes".
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.title.as_bytes());
        // What is read from its other fields (`DERIVED`) changes nothing of its own.
        for (key, values) in self.fields.iter().filter(|(k, _)| !DERIVED.contains(*k) && !IN_TIME.contains(*k)) {
            hasher.update([0]);
            hasher.update(key.as_bytes());
            for v in values {
                hasher.update([1]);
                hasher.update(v.as_bytes());
            }
        }
        for (key, value) in self.memo.iter().filter(|(k, _)| !DERIVED.contains(*k) && !IN_TIME.contains(*k)) {
            hasher.update([2]);
            hasher.update(key.as_bytes());
            hasher.update([3]);
            hasher.update(value.as_bytes());
        }
        hasher.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}

/// The public service an object names (phase 16, `publicservices`): its
/// field, the directory's type ("mairie"), and its memo, what was spotted
/// whole (`publicservices::Spotted::memo`), "" for none.
pub const OFFICE: &str = "office";

/// A card's memo "yes" while its hours from the State's directory are worth a
/// refresh: something tied to it is planned within a week (phase 16).
pub const HOURS_DUE: &str = "hours-due";

/// A task's memo: the card whose hours it would follow once ticked « Seulement
/// quand c'est ouvert » (`opening::card_followed`), "" for none (phase 18,
/// places §7, preset `place-hours-followed`).
pub const FOLLOWS: &str = "follows";

/// A task's field (chores-routines R3): what waits of a routine that adds up, in minutes.
pub const WAITING: &str = "waiting";

/// A task's memo: what waits of a routine that adds up, by steps of ten
/// minutes, in the digest (`mark_waiting`, review 22 R22-14).
pub const WAITING_STEP: &str = "waiting-step";

/// A task's memo: "yes" for a routine whose turn goes by itself when its day
/// is over (« Ça saute », `tasks::lapsed`). Its dates moved past such a day
/// are no « put off »: a turn that went by itself leaves no trace, for the
/// rules too (answer 7 of the routines' design; review 22 R22-11). Read, never in the digest.
pub const LAPSES: &str = "lapses";

/// An event's field (journeys J6): the appointment a journey serves, by its
/// address; none for an event that is no journey. Outside the digest, so
/// that a newer Sioul reading it makes no event "change".
pub const SERVES: &str = "serves";

/// An event's field (journeys J6): a journey's way (`X-SIOUL-WAY`), "" unsaid.
pub const WAY: &str = "journey-way";

/// A task's memo beside `FOLLOWS`: "yes" when the hours it would follow were
/// written in Sioul by the person's act (typed, looked up in the public
/// directory, or picked on the map: `opening::TYPED`, `DIRECTORY`, `MAP`),
/// "" when they came from another program. Only the first tick a card: hours
/// that arrive by sync from another program tick nothing (review 21, R21-2).
pub const FOLLOWS_OWN: &str = "follows-own";

/// What a reader works out from an object's other fields: never part of its
/// digest, so that a newer Sioul reading more of the same object never makes
/// it "change".
pub const DERIVED: &[&str] = &[OFFICE, HOURS_DUE, FOLLOWS, FOLLOWS_OWN, PLACE_WORDS, DRY_SOON, SERVES, WAY, WAITING, LAPSES, NEEDS, HELD, PREPARES, PLANNED, PAY, PAY_BANK, LETTER_STATE, LETTER_DAY, DONE_AT, SESSION];

/// An event's event and memo (phase 39): the times of a client's appointment
/// that are over without a record, each as its name, its start and its end
/// (`mark_sessions`). Marked only while a rule is hooked on it, and never in
/// this device's memory of what it saw (`Mark::of`).
pub const SESSION: &str = "session-unwritten";

/// A task's field (phase 38): the places of the person it can be done at, each by its id, its
/// label, and the word it is written by ("home", "computer"); none when anywhere will do.
pub const DONE_AT: &str = "done-at";

/// A task's or an event's memo: what it needs (`supplyneeds::needs_words`),
/// as a short digest, "" for none; an event's, the person's own for it when
/// it may not be written (`supplyneeds::event_needs`). What « its needs
/// change » compares (phase 21, `needs_change`).
pub const NEEDS: &str = "needs";

/// A task's memo: what people said they have in it
/// (`supplyneeds::held_words`), as a short digest, "" for none. What « what
/// people have changes » compares (phase 21, `held_changes`).
pub const HELD: &str = "held";

/// An event's memo: a journey as planned, its way, its minutes and the
/// appointment it serves; "" for any other event, and for one cancelled. What
/// « a journey is planned » compares (phase 30).
pub const PLANNED: &str = "planned";

/// A task's memo: the appointment it is tied « Avant » (its UID, and which time
/// of a repeating one), "" for none, and for a step laid after its appointment.
/// What « it is tied » and « it is no longer tied » compare (phase 29).
pub const PREPARES: &str = "prepares";

/// A letter's memos: one the person wrote, a draft or sent, and the day it
/// says (phase 36). What « it is sent » compares; out of the digest, so that
/// a newer Sioul reading them makes no letter "change".
pub const LETTER_STATE: &str = "letter-state";
pub const LETTER_DAY: &str = "letter-day";

/// A task's or an event's memo: what there is to pay for it, its day, where
/// it stands and its projects, as a short digest, "" when there is nothing to
/// pay. What « what there is to pay changes » compares (phase 34).
pub const PAY: &str = "pay";

/// Its memo beside it: the cents of what is not said in cash, in the budgets'
/// currency; absent for none. What a budget's line is planned of: cash was
/// counted when it was withdrawn (docs/tasks.md, "What there is to pay").
pub const PAY_BANK: &str = "pay-bank";

/// What there is to pay put in an object's memos (`PAY`, `PAY_BANK`), once its
/// other fields and memos are there.
pub fn mark_pay(item: &mut Item, pays: &[crate::pay::Pay]) {
    let cents: i64 = pays.iter().filter(|p| p.currency == "EUR" && p.means != "cash").map(|p| p.amount.cents()).fold(0, i64::saturating_add);
    item.memo.remove(PAY_BANK);
    if cents > 0 {
        item.memo.insert(PAY_BANK, cents.to_string());
    }
    let day = item.due.map(|d| d.to_string()).unwrap_or_else(|| item.start.to_string());
    let turn = item.memo.get("turn").map(String::as_str).unwrap_or_default();
    let words = format!("{cents}|{day}|{}|{}|{}|{}|{turn}|{}|{}", item.open, item.cancelled, item.recurring, item.done.is_some(), item.projects.join(","), item.title);
    item.memo.insert(PAY, if pays.is_empty() { String::new() } else { words_mark(&words) });
}

/// A memo's words as a short digest; "" stays "" (nothing said).
fn words_mark(words: &str) -> String {
    if words.is_empty() { String::new() } else { short_digest(words.as_bytes()) }
}

/// What an event needs, as its memo says it: the person's own words for it
/// when there are some, else its file's (`EventRef::needs`).
pub fn mark_needs(item: &mut Item, needs: &[crate::supplyneeds::Need]) {
    item.memo.insert(NEEDS, words_mark(&crate::supplyneeds::needs_words(needs)));
}

/// A task « Par temps sec »'s field and memo: "yes" while the forecast's
/// hours hold a dry slot for it, "no" while they hold none, "" (no field)
/// without a forecast (phase 18, conditions §4: the event `sky-changes`).
pub const DRY_SOON: &str = "dry-soon";

/// A card's memo: a short digest of its name and its addresses, the words a
/// place pointing to it writes (phase 18, preset `place-text-follows-card`).
pub const PLACE_WORDS: &str = "place-words";

/// What an item says of where a task is in the time (`in_background`), kept
/// out of its digest: the field "in the background", and the memos of when
/// it went there, when it comes back, when it last asked for you and in which
/// words, how long it was given, and when it last came back in hand.
pub const IN_TIME: &[&str] = &["in-background", "background", "back-at", "asked", "asks", "away", "back", TIMER, MEAL, STARTED];

/// A task's memo: when the meal it is tied « Avant » began on its day (Unix
/// seconds), « Je mange » said for it, in the window, by an agent or on the
/// phone (`mark_meals`); out of its digest (`IN_TIME`). Its event
/// `meal-starts`, once per meal (phase 25, R9).
pub const MEAL: &str = "meal";

/// A task's field: under way (started, by its timer or by hand), what the
/// cooking's preset asks before it ends a turn (`mark_meals`, phase 25); out
/// of its digest (`IN_TIME`), its status being there already.
pub const STARTED: &str = "started";

/// The tasks under way (`STARTED`) and, for each cooking tied to a meal
/// (`mealtie`), the moment that meal began on its day when « Je mange » was
/// said for it (`MEAL`, the meal `taken` in `days`): read from what the
/// meal is (`kept`, the blocks of `today` as laid; the meal found by its own
/// name among `needs`' meals), the same on every device. Only the person's
/// own cookings (`mealtie::followed`, R99-11): another person's never hears these meals.
pub fn mark_meals(items: &mut [Item], tasks: &[Task], needs: &crate::needs::Needs, kept: &[crate::needs::Kept], today: Date) {
    let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        let Some(task) = by_uid.get(crate::links::id_of(&item.address).as_str()) else { continue };
        if task.status == crate::tasks::Status::InProcess {
            item.fields.insert(STARTED, vec!["yes".to_string()]);
        }
        if crate::mealtie::day_of(task, today) != Some(today) {
            continue;
        }
        if let Some(meal) = crate::mealtie::place_of(needs, &task.meal).and_then(|place| crate::mealtie::meal_in(kept, &place).cloned()).filter(|m| m.taken) {
            item.memo.insert(MEAL, meal.at.to_string());
        }
    }
}

/// A task's memo: when its timer last started (Unix seconds), the running
/// timer's or a stretch the timer measured within the week the engine reads
/// (`mark_timer`); out of its digest (`IN_TIME`). Its event `timer-starts`,
/// once per start (phase 24).
pub const TIMER: &str = "timer";

/// The last start of each task's timer marked among `items` (`TIMER`), from
/// `starts` (`timelog::timer_starts_in`): the timer running here, by the
/// window, the phone or an agent, and the stretches it measured, so that a
/// start stopped before a pass is read too.
pub fn mark_timer(items: &mut [Item], starts: &BTreeMap<String, i64>) {
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        if let Some(start) = starts.get(&crate::links::id_of(&item.address)) {
            item.memo.insert(TIMER, start.to_string());
        }
    }
}

/// The tasks in the background (`sioul_core::background`, TODO 15p) marked
/// among `items`: the field "in-background", and the memos its three events
/// read (`task_happened`): "background" (when it went there), "back-at" (its
/// return time: a moment a pass must not miss, `Memory::next_moment`),
/// "asked" (when it last asked for you, by `now`), "asks" (someone's words,
/// when they asked last), "away" (the minutes it was given); and "back", the
/// start of its last stretch that ended back in hand. The background is the
/// task's own place in the time, read here as a letter's task is.
pub fn in_background(items: &mut [Item], background: &crate::background::Background, now: i64) {
    let mut back: BTreeMap<&str, i64> = BTreeMap::new();
    for stretch in background.stretches.values().filter(|s| s.ended == "hand") {
        let latest = back.entry(stretch.task.as_str()).or_insert(stretch.start);
        *latest = (*latest).max(stretch.start);
    }
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        let uid = crate::links::id_of(&item.address);
        if let Some(at) = back.get(uid.as_str()) {
            item.memo.insert("back", at.to_string());
        }
        let Some(held) = background.held.get(&uid) else { continue };
        item.fields.insert("in-background", vec!["yes".to_string()]);
        item.memo.insert("background", held.since.to_string());
        if let Some(at) = held.back_at {
            item.memo.insert("back-at", at.to_string());
            item.memo.insert("away", ((at - held.since).max(0) / 60).to_string());
        }
        // The end of its own wait is said by the wait's reminder (`background::Held::waits`): never a second time here.
        if let Some(asked) = held.asked(now).filter(|_| held.waits.is_empty() || held.asked_by_someone(now)) {
            item.memo.insert("asked", asked.to_string());
            if held.asked_by_someone(now) && !held.asks.is_empty() {
                item.memo.insert("asks", held.asks.clone());
            }
        }
    }
}

fn flag(on: bool) -> Vec<String> {
    if on { vec!["yes".to_string()] } else { Vec::new() }
}

fn one(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() { Vec::new() } else { vec![text.to_string()] }
}

/// A task's priority as the rules say it (RFC 5545 §3.8.1.9): 1–4 high, 5 medium, 6–9 low.
pub fn priority_word(priority: u8) -> Option<&'static str> {
    match priority {
        1..=4 => Some("high"),
        5 => Some("medium"),
        6..=9 => Some("low"),
        _ => None,
    }
}

/// A task as a rule reads it.
pub fn of_task(task: &Task) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let draft = task.links.iter().any(|l| crate::links::kind_of(&l.uri) == crate::links::Kind::Draft);
    let contacts: Vec<String> = task.contacts.iter().map(|c| crate::links::id_of(&c.uri)).collect();
    fields.insert("title", one(&task.title));
    fields.insert("list", one(&task.list_id));
    fields.insert("project", task.projects.clone());
    fields.insert("tag", task.categories.clone());
    fields.insert("contact", contacts.clone());
    fields.insert("draft", flag(draft));
    fields.insert("area", one(&task.area));
    fields.insert("type", one(&task.kind));
    fields.insert("priority", priority_word(task.priority).map(|p| vec![p.to_string()]).unwrap_or_default());
    fields.insert("estimate", if task.estimate > 0 { vec![task.estimate.to_string()] } else { Vec::new() });
    fields.insert("energy", one(&task.energy));
    fields.insert("date", flag(!task.due.trim().is_empty()));
    fields.insert("repeats", flag(task.comes_back()));
    fields.insert("place", one(&task.location));
    fields.insert("billable", flag(task.billable == Some(true)));
    fields.insert("notes", one(&task.notes));
    fields.insert("supplies", flag(!task.supplies.is_empty()));
    pay_fields(&mut fields, &task.to_pay);
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("due", task.due.get(..10).unwrap_or_default().to_string());
    memo.insert("status", format!("{:?}", task.status));
    // The last turn of a task that comes back (TODO 15f): how it ended, and when.
    if let Some(turn) = task.turn {
        memo.insert("turn", format!("{}:{}", turn.how.word(), turn.at));
    }
    if task.tight == crate::tasks::Tight::Skips && !task.repeat.is_empty() {
        memo.insert(LAPSES, "yes".to_string());
    }
    // What it needs, and what people said they have in it (phase 21).
    memo.insert(NEEDS, words_mark(&crate::supplyneeds::needs_words(&task.supplies_needed)));
    memo.insert(HELD, words_mark(&crate::supplyneeds::held_words(&task.supplies_held)));
    let prepares = if task.after { None } else { crate::pairs::appointment_of(task) };
    memo.insert(PREPARES, prepares.map(|uid| format!("{uid}#{}", task.occurrence)).unwrap_or_default());
    let mut item = Item {
        kind: "task",
        address: crate::links::task_uri(&task.uid),
        title: task.title.clone(),
        list: task.list_id.clone(),
        projects: task.projects.clone(),
        tags: task.categories.clone(),
        contacts,
        with: task.contacts.clone(),
        draft,
        created: task.created,
        done: (task.status == Status::Completed).then_some(task.completed).flatten(),
        open: matches!(task.status, Status::NeedsAction | Status::InProcess),
        due: task.due.get(..10).and_then(|d| d.parse().ok()),
        cancelled: task.status == Status::Cancelled,
        errand: !task.errand.is_empty(),
        modified: task.modified,
        time_of: if task.occurrence.is_empty() || task.status == Status::Completed { String::new() } else { crate::pairs::appointment_of(task).map(|uid| crate::links::event_uri(&uid)).unwrap_or_default() },
        fields,
        memo,
        ..Item::default()
    };
    mark_pay(&mut item, &task.to_pay);
    item
}

/// What there is to pay, as a rule reads it (phase 33): `amount`, the sum of
/// what is asked in euros, the budgets' currency (another currency's alone
/// gives none); `cash` when some of it is said in cash.
pub fn pay_fields(fields: &mut BTreeMap<&'static str, Vec<String>>, pays: &[crate::pay::Pay]) {
    let cents: i64 = pays.iter().filter(|p| p.currency == "EUR").map(|p| p.amount.cents()).fold(0, i64::saturating_add);
    fields.remove("amount");
    fields.remove("cash");
    if cents > 0 {
        fields.insert("amount", vec![format!("{}.{:02}", cents / 100, cents % 100)]);
    }
    if pays.iter().any(|p| p.means == "cash") {
        fields.insert("cash", flag(true));
    }
}

/// An event as a rule reads it, in its calendar ("account/id").
pub fn of_event(event: &EventRef, calendar: &str) -> Item {
    let contacts: Vec<String> = event.contacts.iter().map(|c| crate::links::id_of(c)).collect();
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("title", one(&event.summary));
    fields.insert("calendar", one(calendar));
    fields.insert("project", event.projects.clone());
    fields.insert("guests", flag(!event.guests.is_empty()));
    fields.insert("place", one(&event.location));
    fields.insert("category", event.categories.clone());
    fields.insert("all-day", flag(event.all_day));
    // A journey (journeys J6): the event it serves, and its way.
    fields.insert(SERVES, event.anchor.as_ref().map(|a| vec![crate::links::event_uri(&a.appointment)]).unwrap_or_default());
    fields.insert(WAY, one(&event.way));
    fields.insert("tentative", flag(event.tentative));
    fields.insert("contact", contacts.clone());
    pay_fields(&mut fields, &event.to_pay);
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("start", event.start.to_string());
    memo.insert("cancelled", if event.cancelled { "yes" } else { "no" }.to_string());
    // What it needs, as its file says it; `events_here` puts the person's own instead when there are some.
    memo.insert(NEEDS, words_mark(&crate::supplyneeds::needs_words(&event.needs)));
    let journey = event.anchor.as_ref().filter(|_| !event.cancelled && !event.way.is_empty() && event.end > event.start);
    memo.insert(PLANNED, journey.map(|a| format!("{}@{}@{}", event.way, (event.end - event.start) / 60, a.appointment)).unwrap_or_default());
    let mut item = Item {
        kind: "event",
        address: crate::links::event_uri(&event.uid),
        title: event.summary.clone(),
        list: calendar.to_string(),
        projects: event.projects.clone(),
        tags: event.categories.clone(),
        contacts,
        guests: !event.guests.is_empty(),
        created: event.created,
        start: event.start,
        end: event.end,
        recurring: event.recurring,
        cancelled: event.cancelled,
        modified: event.modified,
        source: event.key.clone(),
        fields,
        memo,
        ..Item::default()
    };
    mark_pay(&mut item, &event.to_pay);
    item
}

/// A note as a rule reads it: its folder, its tags, its title, whether its
/// front matter ties it to something; the boxes ticked in it.
pub fn of_note(note: &Note) -> Item {
    let folder = note.folder().to_string();
    let tied = crate::notes::FRONT_LINKS.iter().any(|k| note.front.get(*k).is_some_and(|v| !v.is_empty()));
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("title", one(&note.title));
    fields.insert("folder", one(&folder));
    fields.insert("tag", note.tags.clone());
    fields.insert("tied", flag(tied));
    fields.retain(|_, v| !v.is_empty());
    let ticked = note.checkboxes.iter().filter(|c| c.done).count();
    let mut memo = BTreeMap::new();
    memo.insert("ticked", ticked.to_string());
    memo.insert("boxes", note.checkboxes.len().to_string());
    Item { kind: "note", address: note.uri(), title: note.title.clone(), list: folder, tags: note.tags.clone(), created: note.created.unwrap_or(0), fields, memo, ..Item::default() }
}

/// A card as a rule reads it: its name, its organisation, its groups, its
/// address book, whether it has an email or a phone, its places; its birthday.
pub fn of_contact(contact: &Contact) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("name", one(&contact.name));
    fields.insert("organisation", one(&contact.org));
    fields.insert("group", contact.categories.clone());
    fields.insert("book", one(&contact.place));
    fields.insert("email", flag(!contact.emails.is_empty()));
    fields.insert("phone", flag(!contact.phones.is_empty()));
    fields.insert("place", contact.addresses.iter().map(|a| a.value.replace('\n', ", ")).filter(|a| !a.trim().is_empty()).collect());
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("birthday", contact.birthday.trim().to_string());
    Item { kind: "contact", address: crate::links::contact_uri(&contact.uid), title: contact.name.clone(), list: contact.place.clone(), tags: contact.categories.clone(), fields, memo, ..Item::default() }
}

/// Every task this device has, as rules read them, each with its steps
/// counted (`memo` "steps", "steps-open"): what "its last step is done" reads.
/// Health's errands and their steps are left out (`errands`).
pub fn tasks_here() -> Vec<Item> {
    let zone = crate::zone::current();
    let tasks = crate::tasks::all(&zone);
    let health = errands(&tasks, &recorded_errands());
    // A list that names the people you care for: no rule reads it, as health's.
    let care = crate::agendas::Care::of(&crate::agendas::read_config());
    let tasks: Vec<Task> = tasks.into_iter().filter(|t| !health.contains(&t.uid) && !care.holds(&t.key)).collect();
    let mut items = steps_counted(&tasks);
    made_for_letters(&mut items, &super::filed::letters_tasks());
    let words = office_words();
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        tasks_office(item, &words);
    }
    mark_follows(&mut items, &tasks, &crate::opening::Cards::of(&crate::contacts::all()));
    if tasks.iter().any(|t| t.dry && t.status.is_open()) {
        let config = crate::config::Config::load(&crate::config::default_path()).unwrap_or_default();
        let sky = crate::conditions::Sky { forecast: crate::weather::read_kept(&crate::weather::cache_in(&crate::config::state_dir())), point: crate::plan::home_point(&config), limits: config.tasks.dry_limits(), now: crate::zone::now().timestamp().as_second() };
        mark_dry(&mut items, &tasks, &sky, &zone);
    }
    in_background(&mut items, &crate::background::read(), crate::zone::now().timestamp().as_second());
    // Where each can be done: the places read only when a task names one.
    if tasks.iter().any(|t| !t.place.mine.is_empty()) {
        mark_done_at(&mut items, &tasks, &crate::whereabouts::Book::of(&crate::persons::Persons::load(&crate::persons::Persons::default_path()).me));
    }
    // Each task's timer's last start within the week the engine reads (phase 24).
    mark_timer(&mut items, &crate::timelog::timer_starts_in(&crate::timelog::folder(), crate::zone::now().timestamp().as_second() - super::engine::NEWEST));
    // What is under way, and the meals begun of the cookings tied to them (phase 25): Health's files read
    // only when a cooking is tied to a meal of today.
    let today = crate::zone::now().date();
    let (needs, kept) = if tasks.iter().any(|t| crate::mealtie::day_of(t, today) == Some(today)) {
        let needs = crate::needs::Needs::read(&crate::health::Health::default_path());
        let days = crate::needs::Days::load(&crate::needs::Days::default_path());
        let chain = needs.chain_on(today, &zone, &days, &[], &needs.chain.0);
        let kept = needs.laid(today, &zone, &days, &chain);
        (needs, kept)
    } else {
        (crate::needs::Needs::default(), Vec::new())
    };
    mark_meals(&mut items, &tasks, &needs, &kept, today);
    // Under way too: the task whose timer runs now, whether or not the preset that marks it started
    // is on (review 99 R99-13): « Je mange » ends a cooking whose timer runs.
    if let Some(running) = crate::timelog::running_in(&crate::timelog::folder()) {
        for item in items.iter_mut().filter(|i| i.kind == "task" && crate::links::id_of(&i.address) == running.task) {
            item.fields.insert(STARTED, vec!["yes".to_string()]);
        }
    }
    // What waits of the routines that add up: the settings' estimate and the sessions read only when one is open.
    if tasks.iter().any(|t| t.tight == crate::tasks::Tight::Adds && t.status.is_open()) {
        let estimate = crate::config::Config::load(&crate::config::default_path()).ok().and_then(|c| c.tasks.estimate).unwrap_or(30);
        mark_waiting(&mut items, &tasks, estimate, &crate::timelog::sessions(), crate::zone::now().date(), &zone);
    }
    items
}

/// Where each task can be done (`DONE_AT`), its places named from `book`.
pub fn mark_done_at(items: &mut [Item], tasks: &[Task], book: &crate::whereabouts::Book) {
    let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        let Some(task) = by_uid.get(crate::links::id_of(&item.address).as_str()) else { continue };
        let names: BTreeSet<String> = task.place.mine.iter().flat_map(|token| book.names(token)).collect();
        if !names.is_empty() {
            item.fields.insert(DONE_AT, names.into_iter().collect());
        }
    }
}

/// What waits of each routine whose undone turns add up (`WAITING`, minutes,
/// `amount::now_of`, the one count every reader makes: R22-13; chores-routines
/// R3): what a rule of the person's reads (« quand la vaisselle dépasse 30
/// min »). The exact minutes stay out of the digest; their step of ten
/// minutes (`WAITING_STEP`) is in it, so that a rule « when a task changes,
/// if what waits is above 30 » hears the amount grow past each ten, never
/// at every minute (review 22 R22-14).
pub fn mark_waiting(items: &mut [Item], tasks: &[Task], estimate: u32, sessions: &[crate::timelog::Session], today: Date, zone: &jiff::tz::TimeZone) {
    let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        let Some(task) = by_uid.get(crate::links::id_of(&item.address).as_str()) else { continue };
        if let Some(amount) = crate::amount::now_of(task, tasks, estimate, sessions, today, zone) {
            item.fields.insert(WAITING, vec![amount.minutes.to_string()]);
            item.memo.insert(WAITING_STEP, (amount.minutes / 10 * 10).to_string());
        }
    }
}

/// Each open task's card whose hours it would follow (`FOLLOWS`), "" for none,
/// so that "it follows a card with hours" is told apart from a memory kept
/// before phase 18 (`follows_hours`), and whether those hours were written
/// in Sioul by the person (`FOLLOWS_OWN`). The card is said whether the task
/// is ticked or not (review 21, R21-2): a tick or an untick, by the person,
/// by an older Sioul or by another program, never changes the memo, so an
/// untick always holds. A task done or read only follows none.
pub fn mark_follows(items: &mut [Item], tasks: &[Task], cards: &crate::opening::Cards) {
    let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        let task = by_uid.get(crate::links::id_of(&item.address).as_str()).filter(|t| t.status.is_open() && !t.read_only);
        let follows = task.and_then(|t| crate::opening::card_followed(t, cards)).unwrap_or_default();
        let own = task.is_some_and(|t| {
            cards.get(&format!("sioul:contact/{follows}")).and_then(|o| o.hours.followed(t.kind == "call")).is_some_and(|(h, _)| [crate::opening::TYPED, crate::opening::DIRECTORY, crate::opening::MAP].contains(&h.source.trim()))
        });
        item.memo.insert(FOLLOWS, follows);
        item.memo.insert(FOLLOWS_OWN, if own { "yes" } else { "" }.to_string());
    }
}

/// Each open task « Par temps sec »'s dry slot to come (`DRY_SOON`): "yes"
/// when the forecast's hours hold one for its length (`conditions::next_fit`;
/// what cannot be told holds nothing back), "no" when they hold none, ""
/// without a forecast.
pub fn mark_dry(items: &mut [Item], tasks: &[Task], sky: &crate::conditions::Sky, zone: &jiff::tz::TimeZone) {
    let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    for item in items.iter_mut().filter(|i| i.kind == "task") {
        let Some(task) = by_uid.get(crate::links::id_of(&item.address).as_str()).filter(|t| t.dry && t.status.is_open()) else { continue };
        if sky.forecast.is_none() {
            item.memo.insert(DRY_SOON, String::new());
            continue;
        }
        let soon = crate::conditions::next_fit(task, sky.now, task.estimate.max(15), sky, zone).is_some();
        item.memo.insert(DRY_SOON, if soon { "yes" } else { "no" }.to_string());
        if soon {
            item.fields.insert(DRY_SOON, vec!["yes".to_string()]);
        }
    }
}

/// The words of public services in use (`[offices]` of the country's pack and your changes).
pub fn office_words() -> crate::words::OfficeWords {
    let config = crate::config::Config::load(&crate::config::default_path()).unwrap_or_default();
    crate::words::Words::of(&config).offices.clone()
}

/// What an object names of a public service, marked: its field and its memo
/// (`OFFICE`), an empty memo for none, so that "it names a public service"
/// is told apart from a memory kept before phase 16 (`names_office`).
pub fn mark_office(item: &mut Item, spotted: Option<crate::publicservices::Spotted>) {
    match spotted {
        Some(spotted) => {
            item.fields.insert(OFFICE, vec![spotted.kind.clone()]);
            item.memo.insert(OFFICE, spotted.memo());
        }
        None => {
            item.fields.remove(OFFICE);
            item.memo.insert(OFFICE, String::new());
        }
    }
}

/// A task's public service (decided 15 December 2026, point 13): read in its
/// title, then its place, for a call, an outing, or a task of no kind with a
/// place; never a task done in writing or online.
pub fn tasks_office(item: &mut Item, words: &crate::words::OfficeWords) {
    let kind = item.field("type").first().cloned().unwrap_or_default();
    let place = item.field("place").first().cloned().unwrap_or_default();
    let spotted = crate::publicservices::task_read(&kind, &place).then(|| crate::publicservices::spot_in(words, &[item.title.as_str(), place.as_str()])).flatten();
    mark_office(item, spotted);
}

/// An appointment's public service: read in its place, then its title.
pub fn events_office(item: &mut Item, words: &crate::words::OfficeWords) {
    let place = item.field("place").first().cloned().unwrap_or_default();
    let spotted = crate::publicservices::spot_in(words, &[place.as_str(), item.title.as_str()]);
    mark_office(item, spotted);
}

/// The tasks made for a letter, by UID (`filed::tasks_of_letters`), marked
/// with their field "letter" (preset G.4: the letter is dealt with once its
/// task is done). A letter's list, not the task, holds that tie.
pub fn made_for_letters(items: &mut [Item], uids: &BTreeSet<String>) {
    for item in items.iter_mut().filter(|i| i.kind == "task" && uids.contains(&crate::links::id_of(&i.address))) {
        item.fields.insert("letter", vec!["yes".to_string()]);
    }
}

/// The UIDs of the errands' tasks health's record keeps (none when it does not read: Sioul's mark on each still tells).
pub fn recorded_errands() -> BTreeSet<String> {
    crate::health::HealthState::errand_uids(&crate::health::HealthState::default_path()).unwrap_or_default()
}

/// Health's errands among `tasks` (a pharmacy's, a renewal's: `health::is_errand`)
/// and their steps however deep, by UID: health's, which no rule reads,
/// tests, quotes nor writes (objects.md §2; kept from agents the same way,
/// `consent::Consent::keep_errands`).
pub fn errands(tasks: &[Task], recorded: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = tasks.iter().filter(|t| crate::health::is_errand(t, recorded)).map(|t| t.uid.clone()).collect();
    out.extend(recorded.iter().cloned());
    loop {
        let under: Vec<String> = tasks.iter().filter(|t| !out.contains(&t.uid) && t.relations.iter().any(|r| r.kind.eq_ignore_ascii_case("PARENT") && out.contains(&r.uid))).map(|t| t.uid.clone()).collect();
        if under.is_empty() {
            return out;
        }
        out.extend(under);
    }
}

/// Whether an appointment is health's: the record's, or tied to an
/// errand's task (`errands`); never by its title.
pub fn errand_event(event: &EventRef, errands: &BTreeSet<String>) -> bool {
    errands.contains(&event.uid) || event.related.iter().any(|r| errands.contains(&r.uid))
}

/// Tasks as rules read them, with their steps counted among `tasks`.
pub fn steps_counted(tasks: &[Task]) -> Vec<Item> {
    // Each bigger task's steps: how many, how many open, when the latest done was done, when the latest set
    // aside was set aside (its file's stamp).
    let mut steps: BTreeMap<&str, (usize, usize, Option<i64>, Option<i64>)> = BTreeMap::new();
    for t in tasks {
        for parent in t.relations.iter().filter(|r| r.kind.eq_ignore_ascii_case("PARENT")) {
            let entry = steps.entry(parent.uid.as_str()).or_default();
            entry.0 += 1;
            if matches!(t.status, Status::NeedsAction | Status::InProcess) {
                entry.1 += 1;
            }
            // Done: its completion, else its file's stamp (a program that writes no COMPLETED).
            if t.status == Status::Completed {
                entry.2 = entry.2.max(Some(t.completed.filter(|at| *at > 0).unwrap_or(t.modified)));
            }
            if t.status == Status::Cancelled {
                entry.3 = entry.3.max(Some(t.modified));
            }
        }
    }
    tasks
        .iter()
        .map(|t| {
            let mut item = of_task(t);
            if let Some((all, open, done_at, aside_at)) = steps.get(t.uid.as_str()) {
                item.memo.insert("steps", all.to_string());
                item.memo.insert("steps-open", open.to_string());
                // The last step closed was set aside, after the last one done: no last step done (L2).
                item.steps_done_at = done_at.filter(|done| aside_at.is_none_or(|aside| *done >= aside));
            }
            item
        })
        .collect()
}

/// Every event this device has; its calendar from the folder its file is
/// in. Time blocks (a task's time) are left out: they are the task's; and
/// health's appointments of an errand (`errand_event`).
pub fn events_here() -> Vec<Item> {
    let calendars: Vec<(PathBuf, String)> = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().map(|c| (c.dir.clone(), format!("{}/{}", c.account, c.id))).collect();
    let health = errands(&crate::tasks::all(&crate::zone::current()), &recorded_errands());
    let words = office_words();
    let own = crate::own_time::current();
    // An agenda that names the people you care for: no rule reads it, as health's.
    let care = crate::agendas::Care::of(&crate::agendas::read_config());
    crate::agenda::event_refs()
        .iter()
        .filter(|e| !care.holds(&e.key))
        .filter(|e| e.task.is_empty() && !e.uid.is_empty() && !errand_event(e, &health))
        .map(|event| {
            let dir = Path::new(&event.key).parent().map(Path::to_path_buf).unwrap_or_default();
            let calendar = calendars.iter().find(|(d, _)| *d == dir).map(|(_, id)| id.clone()).unwrap_or_default();
            let mut item = of_event(event, &calendar);
            // The person's own needs for an event that may not be written (phase 21).
            if let Some(mine) = own.events.get(&event.uid).filter(|o| !o.needs.is_empty()) {
                mark_needs(&mut item, &mine.needs.iter().filter_map(|n| crate::supplyneeds::parse(n)).collect::<Vec<_>>());
            }
            // What there is to pay for it, the same.
            if let Some(mine) = own.events.get(&event.uid).map(crate::own_time::Own::to_pay).filter(|p| !p.is_empty()) {
                pay_fields(&mut item.fields, &mine);
                mark_pay(&mut item, &mine);
            }
            // A meeting with guests is never written by a rule: its office is not looked for.
            if item.guests {
                mark_office(&mut item, None);
            } else {
                events_office(&mut item, &words);
            }
            item
        })
        .collect()
}

/// `items` with each event once: one kept in several calendars (a shared
/// agenda, another account) is one appointment, cancelled when no copy of it
/// stands. Read from the copy that stands, the last changed of them, then the
/// first by its calendar; the files of the others that stand in `Item::copies`.
pub fn one_of_each(items: &[Item]) -> std::borrow::Cow<'_, [Item]> {
    let mut copies: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for item in items.iter().filter(|i| i.kind == "event") {
        copies.entry(&item.address).or_default().push(item);
    }
    copies.retain(|_, all| all.len() > 1);
    if copies.is_empty() {
        return std::borrow::Cow::Borrowed(items);
    }
    let mut out = Vec::new();
    for item in items {
        if item.kind != "event" {
            out.push(item.clone());
            continue;
        }
        match copies.get_mut(item.address.as_str()) {
            None => out.push(item.clone()),
            // Taken whole at its first copy, empty at the next ones.
            Some(all) if !all.is_empty() => {
                all.sort_by(|a, b| (a.cancelled, -a.modified, &a.list, &a.source).cmp(&(b.cancelled, -b.modified, &b.list, &b.source)));
                let mut kept = all[0].clone();
                kept.copies = all[1..].iter().filter(|c| !c.cancelled).map(|c| c.source.clone()).collect();
                all.clear();
                out.push(kept);
            }
            Some(_) => {}
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The times an event's series no longer holds (`agenda::times_out`), in every
/// copy of it that stands: a time left out of one calendar alone stands. None
/// when a copy does not read.
pub fn times_out_of(item: &Item, zone: &jiff::tz::TimeZone) -> Option<Vec<String>> {
    let read = |file: &String| crate::files::read_to_string(file).ok().map(|text| crate::agenda::times_out(&text, zone));
    let mut out = read(&item.source)?;
    for copy in &item.copies {
        let other = read(copy)?;
        out.retain(|rid| other.contains(rid));
    }
    Some(out)
}

/// Whether the file of an event seen before, in a calendar's folder, is still
/// there without giving an event: one that can't be read for now (half written
/// by another program, a disk's error), never one removed.
pub fn unread_there(dir: &Path, address: &str, mark: &Mark) -> bool {
    let name = if mark.file.is_empty() { format!("{}.ics", crate::links::id_of(address)) } else { mark.file.clone() };
    match crate::files::read_to_string(dir.join(name)) {
        Ok(text) => crate::agenda::event_ref(&text, "", &jiff::tz::TimeZone::UTC).is_none(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Every note of the notes' folder this device has; none without one. Each
/// with its text's digest (`memo` "text"), the same on every device for the
/// same words: what "it changes" compares, never its file's time, which is
/// each device's own (a change seen on two devices is one object).
pub fn notes_here() -> Vec<Item> {
    let Some(root) = crate::config::Config::load(&crate::config::default_path()).ok().and_then(|c| c.notes_root_path()) else { return Vec::new() };
    crate::notes::Vault::open(&root)
        .notes
        .iter()
        .filter(|n| n.kind == crate::notes::NoteKind::Text)
        .map(|n| with_text(of_note(n), crate::files::read_to_string(root.join(&n.path)).ok().as_deref()))
        .collect()
}

/// A note as rules read it, with its text's digest (`notes_here`).
pub fn with_text(mut item: Item, text: Option<&str>) -> Item {
    if let Some(text) = text {
        item.memo.insert("text", short_digest(text.as_bytes()));
    }
    item
}

pub(crate) fn short_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Every card of every address book this device has, each organisation's
/// card with the public service it names (`OFFICE`), and those whose hours
/// come from the State's directory marked while something tied to them is
/// planned within a week (`HOURS_DUE`).
pub fn contacts_here() -> Vec<Item> {
    let contacts = crate::contacts::all();
    let words = office_words();
    let from_directory = |c: &crate::contacts::Contact| c.hours.open.as_ref().is_some_and(|h| h.from_directory() && !h.reference.trim().is_empty());
    let soon = if contacts.iter().any(from_directory) { planned_soon(crate::zone::now().date(), &crate::zone::current()) } else { Vec::new() };
    contacts
        .iter()
        .filter(|c| !c.uid.is_empty())
        .map(|c| {
            let mut item = of_contact(c);
            contacts_office(&mut item, c, &words);
            let due = from_directory(c) && soon.iter().any(|uri| crate::contacts::names_card(uri, &c.uid));
            item.memo.insert(HOURS_DUE, if due { "yes" } else { "" }.to_string());
            item.memo.insert(PLACE_WORDS, place_words_mark(c));
            item
        })
        .collect()
}

/// A card's place words (`PLACE_WORDS`): the digest of its name and its
/// addresses, a colon, then the marks of the words Sioul writes from it
/// (`location::card_words_marks`, joined by "."), so that the card's former
/// words travel with « its address changes » (review 21, R21-4: only words
/// Sioul wrote are renewed); "" for a card with no address.
pub fn place_words_mark(contact: &Contact) -> String {
    if contact.addresses.is_empty() {
        return String::new();
    }
    let words: Vec<String> = std::iter::once(contact.name.trim().to_string()).chain(contact.addresses.iter().map(|a| format!("{}={}", a.label.trim(), a.value.trim()))).collect();
    format!("{}:{}", short_digest(words.join("\n").as_bytes()), crate::location::card_words_marks(contact).join("."))
}

/// The marks of a card's former words, read from « its address changes »'s
/// object (`contact_happened`): what H.6 may renew. None for another object.
pub fn former_words_marks(object: &str) -> Option<Vec<String>> {
    let (_, tail) = object.rsplit_once("#address-changes-")?;
    let (_, marks) = tail.split_once('~')?;
    Some(marks.split('.').filter(|m| !m.is_empty()).map(str::to_string).collect())
}

/// An organisation's card's public service: read in its organisation, then
/// its name. A person's card never (its name is never sent anywhere).
pub fn contacts_office(item: &mut Item, contact: &crate::contacts::Contact, words: &crate::words::OfficeWords) {
    let spotted = (contact.card == "org").then(|| crate::publicservices::spot_in(words, &[contact.org.as_str(), contact.name.as_str()])).flatten();
    mark_office(item, spotted);
}

/// The cards (by their addresses as tasks and appointments name them) that
/// something planned from `today` to `SOON_DAYS` later involves: an open task
/// whose date asked or start falls then, an appointment that starts then;
/// through its contacts or its ties in `links.toml`.
pub fn planned_soon(today: Date, zone: &jiff::tz::TimeZone) -> Vec<String> {
    let last = today.checked_add(jiff::Span::new().days(crate::publicservices::SOON_DAYS)).unwrap_or(today);
    let within = |day: &str| day.get(..10).and_then(|d| d.parse::<Date>().ok()).is_some_and(|d| d >= today && d <= last);
    let ties = crate::links::LocalLinks::load(&crate::links::LocalLinks::default_path());
    let tied = |address: &str| -> Vec<String> {
        ties.links.iter().filter_map(|e| if e.from == address { Some(e.to.clone()) } else if e.to == address { Some(e.from.clone()) } else { None }).filter(|o| crate::links::kind_of(o) == crate::links::Kind::Contact).collect()
    };
    let mut out: Vec<String> = Vec::new();
    for task in crate::tasks::all(zone).iter().filter(|t| matches!(t.status, Status::NeedsAction | Status::InProcess) && (within(&t.due) || within(&t.start))) {
        out.extend(task.contacts.iter().map(|c| c.uri.clone()));
        out.extend(tied(&crate::links::task_uri(&task.uid)));
    }
    let from = today.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let until = last.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second()) + 24 * 3600;
    let care = crate::agendas::Care::of(&crate::agendas::read_config());
    for event in crate::agenda::event_refs().iter().filter(|e| e.start >= from && e.start < until && !care.holds(&e.key)) {
        out.extend(event.contacts.iter().cloned());
        out.extend(tied(&crate::links::event_uri(&event.uid)));
    }
    out.sort();
    out.dedup();
    out
}

/// Every task and event this device has.
pub fn here() -> Vec<Item> {
    let mut out = tasks_here();
    out.extend(events_here());
    out
}

// ---------------------------------------------------------------- conditions

/// Whether a test turns its condition around.
fn turned(test: &str) -> bool {
    matches!(test, "is-not" | "missing" | "not-contains")
}

/// Whether an object shows the conditions: all of them, or one. None at all
/// holds for what you keep yourself (`declare::needs_condition`).
pub fn holds(when: &When, item: &Item) -> bool {
    let each = |c: &Condition| holds_one(c, item);
    if when.conditions.is_empty() {
        return !declare::needs_condition(item.kind);
    }
    match when.join {
        Join::All => when.conditions.iter().all(each),
        Join::Any => when.conditions.iter().any(each),
    }
}

/// One condition on any object, read as its field's test says, whatever its
/// type: a new type adds a reader of its fields, never an arm here.
pub fn holds_one(c: &Condition, item: &Item) -> bool {
    let values: Vec<&str> = c.value.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
    let has = item.field(&c.field);
    let folded = |t: &str| -> String { crate::text::fold(t.trim()).into_iter().collect() };
    let among = |one: &dyn Fn(&str) -> bool| if turned(&c.test) { !values.iter().any(|v| one(v)) } else { values.iter().any(|v| one(v)) };
    let value = declare::of(item.kind).and_then(|t| t.field(&c.field)).and_then(|f| f.test(&c.test)).map(|t| t.value);
    let number = |t: &str| t.trim().parse::<f64>().ok();
    match c.test.as_str() {
        "exists" => !has.is_empty(),
        "missing" => has.is_empty(),
        "has-words" | "has-words-first" => values.iter().any(|w| has.iter().any(|t| contains_word(t, w))),
        "contains" | "not-contains" => among(&|v| has.iter().any(|t| folded(t).contains(&folded(v)))),
        "above" => values.iter().filter_map(|v| number(v)).any(|limit| has.iter().filter_map(|t| number(t)).any(|n| n > limit)),
        "below" => values.iter().filter_map(|v| number(v)).any(|limit| has.iter().filter_map(|t| number(t)).any(|n| n < limit)),
        // A time of day ("18:00") or a day ("2026-10-01"): after, before, between the first and `until`
        // (a span of hours may cross midnight).
        "after" | "before" | "between" => {
            let first = values.first().copied().unwrap_or_default();
            match value {
                Some(Value::Time) => {
                    let (from, until) = (crate::rules::time(first), crate::rules::time(&c.until));
                    has.iter().filter_map(|t| crate::rules::time(t)).any(|at| match c.test.as_str() {
                        "after" => from.is_some_and(|f| at >= f),
                        "before" => from.is_some_and(|f| at < f),
                        _ => from.zip(until).is_some_and(|(f, u)| if f <= u { f <= at && at < u } else { at >= f || at < u }),
                    })
                }
                Some(Value::Date) => {
                    let (from, until) = (crate::rules::day(first), crate::rules::day(&c.until));
                    has.iter().filter_map(|t| crate::rules::day(t)).any(|at| match c.test.as_str() {
                        "after" => from.is_some_and(|f| at > f),
                        "before" => from.is_some_and(|f| at < f),
                        _ => from.zip(until).is_some_and(|(f, u)| f <= at && at <= u),
                    })
                }
                _ => false,
            }
        }
        // A list, a project, a card, one of a list's choices: the same id; days of the week, any of
        // them ("sat,sun"); a phone number, as Sioul keys numbers; words: the same words, case and accents aside.
        "is" | "is-not" => match value {
            Some(Value::List | Value::Project | Value::Contact | Value::Account) => among(&|v| has.iter().any(|t| t == v)),
            Some(Value::Days) => {
                let days: Vec<String> = values.iter().flat_map(|v| v.split(',')).map(|d| d.trim().to_ascii_lowercase()).filter(|d| !d.is_empty()).collect();
                let any = days.iter().any(|d| has.iter().any(|t| t == d));
                if turned(&c.test) { !any } else { any }
            }
            _ if c.field == "number" => among(&|v| has.iter().any(|t| *t == crate::phones::key(v, None))),
            _ => among(&|v| has.iter().any(|t| folded(t) == folded(v))),
        },
        _ => false,
    }
}

// ---------------------------------------------------------------- what happened

/// The moment a pass looks at its objects.
#[derive(Debug, Clone)]
pub struct Moment {
    /// Unix seconds.
    pub now: i64,
    /// Today in your time zone.
    pub today: Date,
    pub zone: jiff::tz::TimeZone,
}

/// One event of one object: its id (`declare::EventDecl::id`), the moment it
/// happened (Unix seconds) and the object it is (a change's own: `moment_object`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Happening {
    pub event: &'static str,
    pub at: i64,
    pub object: String,
}

impl Happening {
    fn of(event: &'static str, at: i64, object: String) -> Happening {
        Happening { event, at, object }
    }
}

/// When an object changed, as every device reads it: its file's own stamp
/// of its last change (LAST-MODIFIED, else DTSTAMP), when it says one no
/// later than `now` and within the week the engine reads (`engine::NEWEST`);
/// else `now`, this device's pass. What a move and a task set aside are
/// stamped and named with (review of bindings-1, H2 and L3), so that two
/// devices name one change alike and the next change is another.
pub fn change_stamp(modified: i64, now: i64) -> i64 {
    if modified > 0 && modified <= now && now - modified <= crate::wiring::engine::NEWEST { modified } else { now }
}

/// `change_stamp` of an object against what this device saw: an Undo puts a file back with the stamp
/// it had before, a change of now, never the first one again.
fn changed_at(item: &Item, before: Option<&Mark>, moment: &Moment) -> i64 {
    if before.is_some_and(|b| item.modified < b.modified) { moment.now } else { change_stamp(item.modified, moment.now) }
}

/// How long before an appointment "it starts soon": a quarter of an hour.
pub const SOON: i64 = 15 * 60;

/// How many days before a birthday "it nears": a week.
pub const BIRTHDAY_DAYS: i64 = 7;

/// The object a moment of an object is: a move, a change, a tick, each one
/// of its own (`sioul:event/<UID>#moved-<start>`, `sioul:task/<UID>#changes-<digest>`), so that
/// the next one acts again and two devices that both see one act once.
pub fn moment_object(address: &str, event: &str, key: &str) -> String {
    if event == "moves" { format!("{address}#moved-{key}") } else { format!("{address}#{event}-{key}") }
}

/// The key of a moment of one time of a repeating event (`moment_object`): `time-<rid>`.
pub fn time_key(rid: &str) -> String {
    format!("time-{rid}")
}

/// The one time of a repeating event an act about its cancellation, or its
/// return, names (`time_key`): its RECURRENCE-ID's form; none for the whole event.
pub fn time_cancelled(object: &str) -> Option<&str> {
    let (_, tail) = object.rsplit_once('#')?;
    let rid = tail.strip_prefix("is-cancelled-time-").or_else(|| tail.strip_prefix("is-restored-time-"))?;
    Some(rid.split_once("-at-").map_or(rid, |(rid, _)| rid)).filter(|rid| !rid.is_empty())
}

/// The moment a moment's own act names (`dispatch::once_object`: the part
/// after its last `#` ends in `-at-<at>`); none for any other object.
pub fn at_of(object: &str) -> Option<i64> {
    object.rsplit_once('#').and_then(|(_, tail)| tail.rsplit_once("-at-")).and_then(|(_, at)| at.parse().ok())
}

/// The thing an object names: a moment's object.
pub fn base_of(object: &str) -> &str {
    if let Some((base, _)) = object.split_once("#moved-") {
        return base;
    }
    for t in declare::TYPES {
        for e in t.events {
            if let Some(at) = object.rfind(&format!("#{}-", e.id)) {
                return &object[..at];
            }
        }
    }
    object
}

/// What every type has: made (`created`), changed (its digest is not the
/// one this device saw), each change an object of its own.
fn lifecycle(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    if item.created > 0 {
        out.push(Happening::of("is-made", item.created, item.address.clone()));
    }
    let digest = item.digest();
    if before.is_some_and(|b| b.digest != digest) {
        out.push(Happening::of("changes", moment.now, moment_object(&item.address, "changes", &digest)));
    }
    out
}

/// A public service named (phase 16): first, when the object is made
/// naming one (when it was made); anew, when what it names is not what this
/// device saw it name. A memory kept before phase 16, which never said, raises
/// nothing: an upgrade looks nothing up for what was there.
fn names_office(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    let now = item.memo.get(OFFICE).filter(|m| !m.is_empty())?;
    let at = match before {
        Some(before) => {
            let was = before.memo.get(OFFICE)?;
            if was == now {
                return None;
            }
            moment.now
        }
        None if item.created > 0 => item.created,
        None => return None,
    };
    Some(Happening::of("names-office", at, moment_object(&item.address, "names-office", &short_digest(now.as_bytes()))))
}

/// A task that now follows a card with hours by the person's act (phase 18,
/// places §7; review 21, R21-2): made so (when it was made), or following
/// another card than this device saw it follow, because the task itself
/// changed (a card tied, a place set) or because its card got hours written
/// in Sioul (typed, looked up, picked on the map: `FOLLOWS_OWN`), first or
/// after hours from another program. A card whose hours arrived from another
/// program raises nothing; nor does a tick
/// or an untick (the memo says the card whatever the tick). A memory kept
/// before phase 18 raises nothing: an upgrade ticks nothing that was there.
fn follows_hours(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    let now = item.memo.get(FOLLOWS).filter(|m| !m.is_empty())?;
    let at = match before {
        Some(before) => {
            let was = before.memo.get(FOLLOWS)?;
            let own = item.memo.get(FOLLOWS_OWN).is_some_and(|o| o == "yes");
            let was_own = before.memo.get(FOLLOWS_OWN).is_some_and(|o| o == "yes");
            let task_changed = before.digest != item.digest();
            // Another card (tied by the person, or given hours in Sioul), or the same card whose
            // hours, first from another program, are now written in Sioul.
            let anew = if was == now { own && !was_own } else { task_changed || own };
            if !anew {
                return None;
            }
            moment.now
        }
        None if item.created > 0 => item.created,
        None => return None,
    };
    Some(Happening::of("follows-hours", at, moment_object(&item.address, "follows-hours", &short_digest(now.as_bytes()))))
}

/// What a task or an event needs changed (phase 21, shared supplies B5): its
/// needs are not what this device saw. Stamped with its file's own stamp of
/// that change (`change_stamp`: the same on every device that reads the same
/// file), and named by its needs now and that stamp, so that the same needs
/// again later are a change of their own. A thing seen for the first time,
/// and a memory kept before phase 21, raise nothing: an upgrade writes no
/// list to bring.
pub fn needs_change(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    changed_memo(item, before, moment, NEEDS, "needs-change")
}

/// What people said they have in a task changed (phase 21): as `needs_change`,
/// by its memo `HELD` (who, what and how much; never when it was said).
pub fn held_changes(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    changed_memo(item, before, moment, HELD, "held-changes")
}

/// What there is to pay for a task or an event, or what its line of a budget
/// is written from (its day, where it stands, its projects, its title),
/// changed (phase 34), as `needs_change`; one made with a sum: when it was made.
fn pay_changes(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    let now = item.memo.get(PAY)?;
    if before.is_none() && item.created > 0 && !now.is_empty() {
        return Some(Happening::of("pay-changes", item.created, moment_object(&item.address, "pay-changes", &short_digest(format!("{now}@{}", item.created).as_bytes()))));
    }
    changed_memo(item, before, moment, PAY, "pay-changes")
}

fn changed_memo(item: &Item, before: Option<&Mark>, moment: &Moment, key: &str, event: &'static str) -> Option<Happening> {
    let now = item.memo.get(key)?;
    let was = before?.memo.get(key)?;
    if was == now {
        return None;
    }
    let at = changed_at(item, before, moment);
    Some(Happening::of(event, at, moment_object(&item.address, event, &short_digest(format!("{now}@{at}").as_bytes()))))
}

/// A task tied « Avant » an appointment, or another one than this device saw
/// (`is-tied`), or no longer tied to any (`is-untied`), by its memo `PREPARES`
/// (phase 29). Made with its tie: when it was made. Stamped and named as
/// `needs_change` is; a memory kept before phase 29 raises nothing.
fn tied(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    let now = item.memo.get(PREPARES)?;
    if before.is_none() && item.created > 0 && !now.is_empty() {
        return Some(Happening::of("is-tied", item.created, moment_object(&item.address, "is-tied", &short_digest(format!("{now}@{}", item.created).as_bytes()))));
    }
    changed_memo(item, before, moment, PREPARES, if now.is_empty() { "is-untied" } else { "is-tied" })
}

/// A journey planned, or planned for another time, way or appointment, by its
/// memo `PLANNED` (phase 30). Stamped and named as `needs_change` is; a memory
/// kept before phase 30 raises nothing.
fn journey_planned(item: &Item, before: Option<&Mark>, moment: &Moment) -> Option<Happening> {
    let now = item.memo.get(PLANNED).filter(|now| !now.is_empty())?;
    if before.is_none() && item.created > 0 {
        return Some(Happening::of("journey-planned", item.created, moment_object(&item.address, "journey-planned", &short_digest(format!("{now}@{}", item.created).as_bytes()))));
    }
    changed_memo(item, before, moment, PLANNED, "journey-planned")
}

fn memo_of<'m>(before: Option<&'m Mark>, key: &str) -> Option<&'m str> {
    before.and_then(|b| b.memo.get(key)).map(String::as_str)
}

/// A task: made, done, its date asked comes, changed, put off (its date asked
/// moved later), set aside, its last step done.
pub fn task_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = lifecycle(item, before, moment);
    out.extend(names_office(item, before, moment));
    out.extend(follows_hours(item, before, moment));
    out.extend(needs_change(item, before, moment));
    out.extend(held_changes(item, before, moment));
    out.extend(tied(item, before, moment));
    out.extend(pay_changes(item, before, moment));
    // Its dry slot to come appeared or went (conditions §4), once a day each way.
    if let (Some(now), Some(was)) = (item.memo.get(DRY_SOON).filter(|m| !m.is_empty()), memo_of(before, DRY_SOON).filter(|m| !m.is_empty()))
        && now != was
    {
        out.push(Happening::of("sky-changes", moment.now, moment_object(&item.address, "sky-changes", &format!("{}-{now}", moment.today))));
    }
    if let Some(done) = item.done {
        out.push(Happening::of("is-done", done, item.address.clone()));
    }
    if let Some(due) = item.due.filter(|d| item.open && *d <= moment.today) {
        let at = due.to_zoned(moment.zone.clone()).map_or(moment.now, |z| z.timestamp().as_second());
        out.push(Happening::of("comes-due", at, item.address.clone()));
    }
    // A turn of a task that comes back ended (TODO 15f): done is "is done", once for that
    // turn; skipped is "a turn is skipped". Its dates moved because of it: never "is put off".
    let turn = item.memo.get("turn").and_then(|t| t.split_once(':')).and_then(|(how, at)| Some((how, at.parse::<i64>().ok()?)));
    let turn_moved = item.memo.get("turn").map(String::as_str) != memo_of(before, "turn");
    if let Some((how, at)) = turn {
        let event = if how == "DONE" { "is-done" } else { "turn-skipped" };
        out.push(Happening::of(event, at, moment_object(&item.address, event, &at.to_string())));
    }
    let was_due = memo_of(before, "due").and_then(|d| d.parse::<Date>().ok());
    if let (Some(was), Some(now)) = (was_due, item.due)
        && item.open
        && now > was
        && !(turn.is_some() && turn_moved)
        // A turn that went by itself (« Ça saute »): its day was over, nothing is said (R22-11).
        && !(item.memo.contains_key(LAPSES) && was < moment.today)
    {
        out.push(Happening::of("is-put-off", moment.now, moment_object(&item.address, "is-put-off", &now.to_string())));
    }
    // Set aside: stamped with its file's own stamp of that change, the same on every device (`change_stamp`).
    if item.cancelled && memo_of(before, "status").is_some_and(|s| s != "Cancelled") {
        out.push(Happening::of("is-set-aside", changed_at(item, before, moment), moment_object(&item.address, "is-set-aside", &item.digest())));
    }
    // In the background (TODO 15p): put there, asking for you (its return time come, or someone's
    // words), back in hand; each moment an object of its own, named from when it was, alike on every
    // device. A task first seen here is in the background already: no "goes", no "back".
    if let Some(since) = item.memo.get("background").map(String::as_str).filter(|since| before.is_some() && memo_of(before, "background") != Some(*since)) {
        out.push(Happening::of("goes-in-background", moment.now, moment_object(&item.address, "goes-in-background", since)));
    }
    if let Some(asked) = item.memo.get("asked").map(String::as_str).filter(|asked| memo_of(before, "asked") != Some(*asked)) {
        out.push(Happening::of("asks-for-you", asked.parse().unwrap_or(moment.now), moment_object(&item.address, "asks-for-you", asked)));
    }
    if let Some(back) = item.memo.get("back").map(String::as_str).filter(|back| before.is_some() && memo_of(before, "back") != Some(*back)) {
        out.push(Happening::of("back-in-hand", moment.now, moment_object(&item.address, "back-in-hand", back)));
    }
    // Its timer started (phase 24): a state, read on every device from the timer's own record, once per
    // start, stamped with that start (the same bytes everywhere), whatever this device saw before.
    if let Some(start) = item.memo.get(TIMER).and_then(|s| s.parse::<i64>().ok()).filter(|s| *s > 0) {
        out.push(Happening::of("timer-starts", start, moment_object(&item.address, "timer-starts", &start.to_string())));
    }
    // Its meal began (phase 25, R9): a state, read on every device from the days' file, once per meal,
    // stamped with the moment eating began (the same bytes everywhere).
    if let Some(began) = item.memo.get(MEAL).and_then(|s| s.parse::<i64>().ok()).filter(|s| *s > 0) {
        out.push(Happening::of("meal-starts", began, moment_object(&item.address, "meal-starts", &began.to_string())));
    }
    // Its last step done: a state, read from what the task is now on every device, whatever this device saw
    // before (review of bindings-1, M1): the task open, its steps all closed, the last of them closed a step
    // done (`steps_done_at`: steps all set aside, or a step set aside after the last one done, are no last step
    // done, as its words say: L2). Stamped with when the latest of them was done, the same on every device.
    let open_steps = |m: Option<&str>| m.and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    if let Some(at) = item.steps_done_at.filter(|at| *at > 0)
        && item.open
        && item.memo.get("steps").is_some_and(|n| n != "0")
        && open_steps(item.memo.get("steps-open").map(String::as_str)) == 0
    {
        out.push(Happening::of("last-step-done", at, moment_object(&item.address, "last-step-done", &item.digest())));
    }
    out
}

/// An appointment: made, moved (its start is not the one this device saw),
/// over, starting soon, cancelled, changed. A repeating one is read by its
/// first time, so it never moves, starts soon nor is over here.
pub fn event_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = lifecycle(item, before, moment);
    out.extend(names_office(item, before, moment));
    out.extend(needs_change(item, before, moment));
    out.extend(journey_planned(item, before, moment));
    out.extend(pay_changes(item, before, moment));
    let once = !item.recurring && !item.cancelled && item.start > 0;
    let was = memo_of(before, "start").and_then(|s| s.parse::<i64>().ok());
    // Moved: stamped with its file's own stamp of that change, the same on every device (`change_stamp`).
    if was.is_some_and(|was| once && was != item.start) {
        out.push(Happening::of("moves", changed_at(item, before, moment), moment_object(&item.address, "moves", &item.start.to_string())));
    }
    if once && item.end > 0 && item.end <= moment.now {
        out.push(Happening::of("is-over", item.end, item.address.clone()));
    }
    if once && item.start > moment.now && item.start - moment.now <= SOON {
        out.push(Happening::of("starts-soon", item.start - SOON, moment_object(&item.address, "starts-soon", &item.start.to_string())));
    }
    // Cancelled: stamped with its file's own stamp of that change, the same on every device (`change_stamp`).
    if item.cancelled && memo_of(before, "cancelled") == Some("no") {
        out.push(Happening::of("is-cancelled", changed_at(item, before, moment), moment_object(&item.address, "is-cancelled", &item.digest())));
    }
    // It stands again (phase 28): cancelled when this device last looked, no longer. Stamped with this pass:
    // an Undo of the cancellation puts its file back with the stamp it had before.
    if !item.cancelled && memo_of(before, "cancelled") == Some("yes") {
        out.push(Happening::of("is-restored", moment.now, moment_object(&item.address, "is-restored", &item.digest())));
    }
    // Each time of it to come within `COMING` (« Avant chaque fois », phase 17): named by
    // that time (its RECURRENCE-ID's form, `agenda::Turn::rid`), stamped with its start,
    // the same on every device; a time cancelled, never.
    for (rid, start) in times_coming(item, moment) {
        out.push(Happening::of("time-comes", start, moment_object(&item.address, "time-comes", &rid)));
    }
    // A client's, over, its session not written (phase 39): each time once, stamped with its end.
    for (object, _, end) in sessions_of(item) {
        out.push(Happening::of(SESSION, end, object));
    }
    out
}

/// How far ahead a time of an event "comes" (`time-comes`): a week, as the
/// model's « Avant chaque fois » calls its template seven days ahead.
pub const COMING: i64 = 7 * 86_400;

/// The times of an event to come within `COMING` of the moment: a repeating
/// one's from its file (`Item::source`), each by its name and its start; one
/// of one time by its start. None for an event cancelled.
pub fn times_coming(item: &Item, moment: &Moment) -> Vec<(String, i64)> {
    if item.cancelled {
        return Vec::new();
    }
    let within = |start: i64| start > moment.now && start - moment.now <= COMING;
    if !item.recurring {
        let all_day = item.field("all-day").first().is_some_and(|y| y == "yes");
        return if item.start > 0 && within(item.start) { vec![(crate::agenda::rid_of_start(item.start, all_day, &moment.zone), item.start)] } else { Vec::new() };
    }
    let Ok(text) = crate::files::read_to_string(&item.source) else { return Vec::new() };
    crate::agenda::turns(&text, moment.now, moment.now + COMING, &moment.zone).into_iter().filter(|t| !t.cancelled && within(t.start)).map(|t| (t.rid, t.start)).collect()
}

/// The time a `time-comes` object names (`event_happened`): its RECURRENCE-ID's form.
pub fn time_of(object: &str) -> Option<&str> {
    object.rsplit_once("#time-comes-").map(|(_, rid)| rid).filter(|rid| !rid.is_empty())
}

/// Each appointment's times over without a record (`SESSION`), from `times` by the event's address.
/// A time of a series is named by its `RECURRENCE-ID`, which stays when it is moved; one of a
/// single appointment by its day, so that its hour corrected later names the same one.
pub fn mark_sessions(items: &mut [Item], times: &BTreeMap<String, Vec<crate::agenda::Occurrence>>, zone: &jiff::tz::TimeZone) {
    for item in items.iter_mut().filter(|i| i.kind == "event") {
        let Some(times) = times.get(&item.address) else { continue };
        let name = |o: &crate::agenda::Occurrence| if o.rid.is_empty() { crate::agenda::rid_of_start(o.start, true, zone) } else { o.rid.clone() };
        item.memo.insert(SESSION, times.iter().map(|o| format!("{} {} {}", name(o), o.start, o.end.max(o.start))).collect::<Vec<_>>().join(","));
    }
}

/// The times `mark_sessions` marked: each one's object, its start, its end.
pub fn sessions_of(item: &Item) -> Vec<(String, i64, i64)> {
    let read = |line: &str| {
        let mut parts = line.split(' ');
        Some((moment_object(&item.address, SESSION, parts.next()?), parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
    };
    item.memo.get(SESSION).map(|m| m.split(',').filter_map(read).collect()).unwrap_or_default()
}

/// A note: made, changed, a box ticked in it (more ticked than this device saw).
pub fn note_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = lifecycle(item, before, moment);
    let count = |m: Option<&str>| m.and_then(|n| n.parse::<usize>().ok());
    if let (Some(was), Some(now)) = (count(memo_of(before, "ticked")), count(item.memo.get("ticked").map(String::as_str)))
        && now > was
    {
        out.push(Happening::of("box-ticked", moment.now, moment_object(&item.address, "box-ticked", &item.digest())));
    }
    out
}

/// The next birthday on or after `today` of a card's BDAY ("1984-05-12",
/// "--05-12", "19840512"); none unreadable. A 29 February falls on the 28th
/// in other years.
pub fn next_birthday(birthday: &str, today: Date) -> Option<Date> {
    let digits: String = birthday.chars().filter(char::is_ascii_digit).collect();
    let (month, day): (i8, i8) = match digits.len() {
        8 => (digits[4..6].parse().ok()?, digits[6..8].parse().ok()?),
        4 => (digits[0..2].parse().ok()?, digits[2..4].parse().ok()?),
        _ => return None,
    };
    let on = |year: i16| Date::new(year, month, day).or_else(|_| Date::new(year, month, day - 1)).ok();
    let this = on(today.year())?;
    if this >= today { Some(this) } else { on(today.year() + 1) }
}

/// A card: added (first seen, or made), changed, its birthday within a week.
pub fn contact_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = lifecycle(item, before, moment);
    out.extend(names_office(item, before, moment));
    // Its name or an address changed (phase 18): what points to it as a place may renew its words.
    // Never on its first look, nor from a memory kept before phase 18.
    // Its object names the words now and carries the marks of the former words (review 21,
    // R21-4), its moment the card's own stamp (R21-5: the same bytes on every device).
    if let (Some(now), Some(was)) = (item.memo.get(PLACE_WORDS).filter(|m| !m.is_empty()), before.and_then(|b| b.memo.get(PLACE_WORDS)))
        && was != now
        && !was.is_empty()
    {
        let digest_now = now.split(':').next().unwrap_or(now);
        let former = was.split_once(':').map_or("", |(_, marks)| marks);
        // Its moment in the object too: a card moved back and forth renews each time.
        let at = change_stamp(item.modified, moment.now);
        out.push(Happening::of("address-changes", at, moment_object(&item.address, "address-changes", &format!("{digest_now}-{at}~{former}"))));
    }
    // Its hours from the State's directory worth a refresh: once a day while it lasts (`declare::LASTING`).
    if item.memo.get(HOURS_DUE).is_some_and(|v| v == "yes") {
        let at = moment.today.to_zoned(moment.zone.clone()).map_or(moment.now, |z| z.timestamp().as_second());
        out.push(Happening::of("hours-due", at, moment_object(&item.address, "hours-due", &moment.today.to_string())));
    }
    if let Some(day) = item.memo.get("birthday").and_then(|b| next_birthday(b, moment.today))
        && let Ok(from) = day.checked_sub(jiff::Span::new().days(BIRTHDAY_DAYS))
        && from <= moment.today
    {
        let at = from.to_zoned(moment.zone.clone()).map_or(moment.now, |z| z.timestamp().as_second());
        out.push(Happening::of("birthday-nears", at, moment_object(&item.address, "birthday-nears", &day.year().to_string())));
    }
    out
}

/// What the dispatcher calls for an object no longer there: removed. Its
/// object is named from the last state seen of it (`digest`), the same on
/// every device that saw it so: one removal acts once, never once per
/// device's clock.
pub fn deleted(address: &str, digest: &str, moment: &Moment) -> Happening {
    Happening::of("is-deleted", moment.now, moment_object(address, "is-deleted", digest))
}

// ---------------------------------------------------------------- the memory

fn unstamped(at: &i64) -> bool {
    *at == 0
}

/// What this device saw of one object.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub kind: String,
    /// Its content's digest (`Item::digest`).
    pub digest: String,
    /// Where it was kept (`Item::list`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub list: String,
    /// Its file's own stamp of its last change (`Item::modified`); 0 unsaid.
    #[serde(default, skip_serializing_if = "unstamped")]
    pub modified: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<String>,
    /// What its type compares (`Item::memo`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub memo: BTreeMap<String, String>,
    /// Its fields, kept only while a rule about its removal runs: what
    /// that rule's conditions read once it is gone.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, Vec<String>>,
    /// An appointment to come, or one that repeats, while what prepares it is
    /// cancelled with it (phase 28): its first start and end (Unix seconds, 0
    /// unreadable) and its title, so that it can still be named once its file is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead: Option<Ahead>,
    /// A repeating event some task prepares one time of: its times left out or
    /// cancelled when last seen (`agenda::times_out`); none when never read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<Vec<String>>,
    /// An event: its file's name, when it is not its UID's: what tells a file that can't be read from one removed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
}

/// What is kept of an appointment to come (`Mark::ahead`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ahead {
    pub title: String,
    pub start: i64,
    pub end: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeats: bool,
}

/// An appointment whose file is no longer in its calendar (phase 28): what
/// this device kept of it, when it saw it gone, and whether that was confirmed
/// by its calendar read whole since, so that what prepares it was cancelled.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gone {
    pub list: String,
    pub ahead: Ahead,
    pub at: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirmed: bool,
}

impl Gone {
    /// The appointment as a rule about its cancellation reads it: cancelled, with no file.
    pub fn item(&self, address: &str) -> Item {
        Item { kind: "event", address: address.to_string(), title: self.ahead.title.clone(), list: self.list.clone(), start: self.ahead.start, end: self.ahead.end, recurring: self.ahead.repeats, cancelled: true, ..Item::default() }
    }
}

impl Mark {
    /// What this device keeps of an object; its fields too when `whole`.
    pub fn of(item: &Item, whole: bool) -> Mark {
        Mark {
            kind: item.kind.to_string(),
            digest: item.digest(),
            list: item.list.clone(),
            modified: item.modified,
            title: if whole { item.title.clone() } else { String::new() },
            projects: item.projects.clone(),
            contacts: item.contacts.clone(),
            memo: item.memo.iter().filter(|(k, _)| **k != SESSION).map(|(k, v)| ((*k).to_string(), v.clone())).collect(),
            // A task's notes stay out: their words are long, and theirs.
            fields: if whole { item.fields.iter().filter(|(k, _)| **k != "notes").map(|(k, v)| ((*k).to_string(), v.clone())).collect() } else { BTreeMap::new() },
            ahead: None,
            out: None,
            file: if item.kind == "event" {
                Path::new(&item.source).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| *n != format!("{}.ics", crate::links::id_of(&item.address))).unwrap_or_default()
            } else {
                String::new()
            },
        }
    }

    /// The object as it was, for a rule about its removal: its fields as kept.
    pub fn item(&self, address: &str) -> Option<Item> {
        let decl = declare::of(&self.kind)?;
        let fields = self.fields.iter().filter_map(|(k, v)| decl.field(k).map(|f| (f.id, v.clone()))).collect();
        Some(Item { kind: decl.id, address: address.to_string(), title: self.title.clone(), list: self.list.clone(), projects: self.projects.clone(), contacts: self.contacts.clone(), fields, ..Item::default() })
    }
}

/// What this device saw of the objects rules read: each object's mark, when
/// it was first seen, and when each type was last looked at. Its own file,
/// never shared.
#[derive(Debug, Clone)]
pub struct Memory {
    path: PathBuf,
    pub seen: BTreeMap<String, Mark>,
    /// When this device first saw each object (Unix seconds; 0: there before
    /// the first look): an object that says no creation "is made" then.
    pub first: BTreeMap<String, i64>,
    /// When each type was last looked at (Unix seconds): a pass after a rule
    /// newer than it only records, and acts on no change nor first sight.
    pub looked: BTreeMap<String, i64>,
    /// The appointments gone from their calendars, by address (`Gone`), kept `GONE_KEPT`.
    pub gone: BTreeMap<String, Gone>,
}

/// How long an appointment gone is remembered, to know it when it comes back: a month.
pub const GONE_KEPT: i64 = 31 * 86_400;

#[derive(Serialize, Deserialize, Default)]
struct MemoryFile {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    seen: BTreeMap<String, Mark>,
    #[serde(default)]
    first: BTreeMap<String, i64>,
    #[serde(default)]
    looked: BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    gone: BTreeMap<String, Gone>,
}

/// The file the memory replaced (before phase 3): each event's start, as `Starts` kept it.
#[derive(Deserialize, Default)]
struct StartsFile {
    #[serde(default)]
    seen: BTreeMap<String, i64>,
    #[serde(default)]
    first: BTreeMap<String, i64>,
    #[serde(default)]
    at: i64,
}

impl Memory {
    /// The memory's format: 1 since phase 3 (5 December 2026).
    pub const FORMAT: u32 = 1;

    pub fn path() -> PathBuf {
        crate::config::state_dir().join("rules").join("memory.json")
    }

    /// The memory at `path`; where none is yet, what the starts' file
    /// beside it (`starts.json`, before phase 3) kept: each event's start and
    /// first sight, tasks and events looked at then, so that no move is missed.
    pub fn load(path: &Path) -> Memory {
        if let Some(file) = crate::files::read_to_string(path).ok().and_then(|t| serde_json::from_str::<MemoryFile>(&t).ok()) {
            return Memory { path: path.to_path_buf(), seen: file.seen, first: file.first, looked: file.looked, gone: file.gone };
        }
        let mut memory = Memory { path: path.to_path_buf(), seen: BTreeMap::new(), first: BTreeMap::new(), looked: BTreeMap::new(), gone: BTreeMap::new() };
        let starts = path.with_file_name("starts.json");
        if let Some(old) = crate::files::read_to_string(&starts).ok().and_then(|t| serde_json::from_str::<StartsFile>(&t).ok()) {
            for (address, start) in old.seen {
                // Its digest unknown: a "changes" would be read at once; none is wanted, so the digest is filled at the next look.
                memory.seen.insert(address, Mark { kind: "event".into(), digest: String::new(), memo: BTreeMap::from([("start".to_string(), start.to_string())]), ..Mark::default() });
            }
            memory.first = old.first;
            if old.at > 0 {
                memory.looked.insert("task".into(), old.at);
                memory.looked.insert("event".into(), old.at);
            }
        }
        memory
    }

    /// Written whole (beside, then renamed over).
    pub fn save(&self) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            crate::files::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string(&MemoryFile { format: Memory::FORMAT, seen: self.seen.clone(), first: self.first.clone(), looked: self.looked.clone(), gone: self.gone.clone() }).map_err(|e| e.to_string())?;
        let temporary = self.path.with_extension("json.tmp");
        crate::files::write_whole(&self.path, &temporary, text).map_err(|e| format!("{}: {e}", self.path.display()))
    }

    /// When the next moment comes that a pass must not miss (an appointment
    /// about to start, a date asked reaching today), Unix seconds: kept in a
    /// small file beside the memory (`next_path`), which `worth_a_pass` reads.
    pub fn next_moment(&self, now: i64, zone: &jiff::tz::TimeZone) -> Option<i64> {
        // The start of the day a memo names, moved by `shift` days.
        let day = |m: &Mark, key: &str, shift: i64| -> Option<i64> {
            let date = m.memo.get(key).and_then(|d| d.parse::<Date>().ok())?;
            let date = date.checked_add(jiff::Span::new().days(shift)).ok()?;
            date.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
        };
        self.seen
            .values()
            .filter_map(|m| match m.kind.as_str() {
                "event" => m.memo.get("start").and_then(|s| s.parse::<i64>().ok()).map(|s| s - SOON),
                // A task's date asked; in the background, its return time (TODO 15p).
                "task" => [day(m, "due", 0), m.memo.get("back-at").and_then(|at| at.parse::<i64>().ok())].into_iter().flatten().filter(|at| *at > now).min(),
                // A paper's renewal starts, the day after it ends; a letter's date asked is a week
                // away; a contract's last notice day is two weeks away (`filed`).
                "paper" => [day(m, "renew-from", 0), day(m, "until", 1)].into_iter().flatten().filter(|at| *at > now).min(),
                "letter" => day(m, "asked", -super::filed::DATE_NEARS_DAYS),
                "contract" => [day(m, "by", -super::filed::NOTICE_DAYS), day(m, "next", 0), day(m, "end", 1)].into_iter().flatten().filter(|at| *at > now).min(),
                // A movement's day; an invoice's due day (`money`).
                "movement" => day(m, "day", 0),
                "invoice" => day(m, "due", 0),
                // The clock: the moment's end, the next day's start (`moments`).
                // A place left: the ten minutes after which it counts (`moments::of_places`).
                "clock" | "place" => m.memo.get("until").and_then(|u| u.parse::<i64>().ok()),
                _ => None,
            })
            .filter(|at| *at > now)
            .min()
    }

    /// The small file of the next moment.
    pub fn next_path(&self) -> PathBuf {
        self.path.with_file_name("next-moment")
    }
}

/// Whether a pass over what you keep is worth making now: a writer or the
/// sync raised a type's signal in this process (`signals`); the calendars'
/// files changed since the last pass (their newest time, read without
/// opening any); the running timer kept since (`timelog::running_path`);
/// a moment the memory waits for came (`Memory::next_moment`);
/// or a quarter of an hour went by (a date asked comes, an appointment
/// ends). `path`: the memory's file, whose time says when the last pass was.
pub fn worth_a_pass(path: &Path, now: i64) -> bool {
    if super::signals::raised() {
        return true;
    }
    let time = |p: &Path| crate::files::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let last = time(path);
    if now - last >= 15 * 60 {
        return true;
    }
    let next: Option<i64> = crate::files::read_to_string(path.with_file_name("next-moment")).ok().and_then(|t| t.trim().parse().ok());
    if next.is_some_and(|at| at <= now) {
        return true;
    }
    // A timer kept since the last pass, here by another program (an agent) or by the sharing (the phone): its
    // start is read at once (`task/timer-starts`, phase 24).
    if time(&crate::timelog::running_path(&crate::timelog::folder())) >= last {
        return true;
    }
    // A day's meals changed since (« Je mange » by an agent, or brought by the sharing from the phone): a
    // cooking tied to that meal hears it at once (`task/meal-starts`, phase 25).
    if time(&crate::needs::Days::default_path()) >= last {
        return true;
    }
    // You came somewhere since, or what left it counts now (phase 38): the file is also written again every
    // few minutes with nothing new, which is worth no pass.
    let place = crate::whereabouts::File::default_path();
    if time(&place) >= last && crate::whereabouts::File::load(&place).stay.is_some_and(|stay| stay.since >= last) {
        return true;
    }
    // One pass, each file's time from its calendar's listing (perf, 16 December 2026: a
    // metadata for every calendar file, some 1 300 stats at each ask).
    let pass = crate::files::Pass::new();
    let seconds = |m: &crate::files::Metadata| m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let newest = crate::vdir::collections_in(crate::vdir::Kind::Calendars, &pass).iter().flat_map(|c| c.items_with_metadata_in(&pass)).map(|(_, meta)| seconds(&meta)).max().unwrap_or(0);
    newest >= last
}

/// The types `items` holds, those a pass read.
pub fn kinds_of(items: &[Item]) -> BTreeSet<&'static str> {
    items.iter().map(|i| i.kind).collect()
}
