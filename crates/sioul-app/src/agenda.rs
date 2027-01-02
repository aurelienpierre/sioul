// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The agenda's job: the days the agenda page asks for, made from the one
//! model of time (`sioul_core::timeline`), and published as its `agenda`
//! property (version 3), with the overlaps of the next two weeks.
//!
//! Within the plan's horizon the events are the plan's one read of the
//! calendars (`work::PlanShown`), when nothing was written since it was read;
//! else, and for the days before today or beyond the horizon, the job reads
//! the calendars itself, as the page's own read did. Today is never laid
//! here: the Tasks job lays it, and writes the slots of time for you, alone
//! (`PlanShown::today`). The job writes nothing, and reads health only as a
//! pure read (`Needs::read`, `Health::read`): never a record, never what the
//! other devices said. It computes nothing until the page asked once, nor
//! while Sioul is away on a phone (`backend::coalesced`).
//!
//! The Day and the Week (version 3) draw every kind: the events and the time
//! blocks, the plan's steps (today's as the Tasks job laid them, a day to
//! come's laid from the plan, within its reach), the tasks done, the time
//! kept for you, meals, naps and the night, the doses by key and time (today's
//! states are the Health job's rows, `doseMarks`), the days off; each with
//! what may change it (`timeline::Can`), placed and dressed in Rust
//! (`timeline::dress`), with the hours shown and today's head line given
//! ahead. The Month and What comes draw the events alone, as before.

use crate::backend::{QtThread, Shared, json, load_config, tr};
use crate::{mail, pim, work};
use cxx_qt_lib::QString;
use jiff::Zoned;
use jiff::tz::TimeZone;
use serde::Serialize;
use sioul_core::agenda::{self, Occurrence};
use sioul_core::timeline::{self, Placed};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The days the agenda shows, version 3 of its JSON.
#[derive(Serialize)]
struct Shown {
    version: u32,
    /// The first day shown, "2026-10-03", to move week by week or month by month.
    from: String,
    /// How many days were asked (`showDays`): with `from`, what a page compares with what
    /// it asked, the window's agenda being one for the Agenda and Tasks ▸ The day.
    count: i64,
    /// What comes, the list, however many days it holds (`PimState::comes`): its days
    /// are those that hold something, and today, never the empty ones between.
    #[serde(skip_serializing_if = "is_false")]
    comes: bool,
    /// What comes: the first day past its days that holds something it shows (an
    /// event within a year of them, a date asked however far), "" when none: where
    /// the list goes on to as it is scrolled, never said by a line of its own.
    #[serde(skip_serializing_if = "String::is_empty")]
    next: String,
    /// "Nothing planned ahead.", when so.
    sentence: String,
    /// Whether an event can be added: a calendar that takes it exists.
    can_add: bool,
    /// The hours the Day and the Week show, the same every day (`timeline::dress`).
    #[serde(skip_serializing_if = "Option::is_none")]
    frame: Option<timeline::Frame>,
    /// Today's head line, given ahead (`timeline::head_line`), when today is shown.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    head: Vec<timeline::HeadFrame>,
    /// The medicines could not be read here: said where the doses would be.
    #[serde(skip_serializing_if = "String::is_empty")]
    doses_note: String,
    /// « Temps libre commun »: the other people with an agenda here, each in
    /// their colour, ticked or not on this device (`together::made`); none
    /// outside the Day and the Week, and while nobody else has an agenda here.
    together: Vec<crate::together::PersonShown>,
    days: Vec<DayShown>,
    /// The events over several days among the days shown, each once
    /// (`ongoing::spans`): a list's row of each, its whole span in `when`, and
    /// what a tap on its line opens, by its item's id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    spans: Vec<Row>,
    /// The grids' bars (the Week's head band, the Day's head line, the Month's
    /// rows): an event of 24 hours or more, or of several whole days.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bars: Vec<sioul_core::ongoing::Bar>,
    /// For each day shown, the bars passing through it beyond three ("+2").
    #[serde(skip_serializing_if = "no_more")]
    bars_more: Vec<u32>,
    /// The agendas the filter leaves out now, by place (`FilterNow::hidden`):
    /// their things are not among the days; the lists' and the grids' rows
    /// of them, if any, are left out by the page too.
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    hidden: std::collections::BTreeSet<String>,
    /// The filter as its list shows it, the agendas that take events (`FilterNow::shown`).
    filter: FilterShown,
    /// The Day and the Week: the areas whose tasks' steps are drawn
    /// (`areafilter::Shown`; `step_areas`), every one unless you said otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    steps_areas: Option<sioul_core::areafilter::Shown>,
    /// The appointments with something still open to do before them, by
    /// their rows' item ids: the grid draws one small empty box before the
    /// title, no number (agenda-views design B; tasks-model §5.2).
    #[serde(skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    preparing: std::collections::BTreeSet<String>,
    /// The grids searched (Jour, Semaine, Mois) and nothing of the period holds
    /// the words: the page offers « Chercher dans toutes les dates ».
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    found_none: bool,
    /// The grids (Jour, Semaine, Mois) follow « Liste »'s state (decided on
    /// 22 December 2026, 16o): the tag in their head is tinted while it
    /// leaves out an event of the days shown, a cancelled one at rest
    /// included, and a press opens « Liste »'s filters. Never for What comes,
    /// which follows none of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    narrowed: bool,
}

fn no_more(more: &[u32]) -> bool {
    more.iter().all(|&n| n == 0)
}

fn nothing_through(through: &sioul_core::ongoing::Through) -> bool {
    through.lines.is_empty() && through.rows.is_empty() && through.more == 0
}

/// One day, as `timeline::days` places it and `timeline::dress` dresses it,
/// each thing with its details.
#[derive(Serialize)]
struct DayShown {
    /// The busy time of the people ticked in « Temps libre commun », in their
    /// colours added together, cut to this day (`together::cut`).
    together: Vec<sioul_core::together::Layer>,
    date: String,
    title: String,
    today: bool,
    past: bool,
    start: i64,
    hours_from: i32,
    hours_to: i32,
    head: Vec<Row>,
    timed: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hours: Vec<sioul_core::dayview::Stretch>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    doses: Vec<Placed>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    edges: Vec<Placed>,
    planned: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    plan: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    more: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    said: Vec<String>,
    /// The Month's lines (`timeline::month_lines`): its dates, then its
    /// appointments and pinned times; the Month's days alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lines: Vec<Row>,
    /// A day off: its Month cell shaded.
    #[serde(skip_serializing_if = "is_false")]
    off: bool,
    /// What comes' rows, its doses by the minute and the plan's line
    /// (`timeline::comes`); What comes' days alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    comes: Option<ComesShown>,
    /// The events over several days passing through the day, as a list draws
    /// them (`ongoing::Through`): their lines by lane, "+2", and the rows it
    /// writes for them (an event's first row, "Ongoing since …", its end mark).
    #[serde(skip_serializing_if = "nothing_through")]
    through: sioul_core::ongoing::Through,
    /// The Day's and the Week's conflicts of the day (`overlaps::conflicts`):
    /// two of its timed things by their ids, a thin bracket joining them;
    /// `tight` when only the time kept around them overlaps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    conflicts: Vec<Bracket>,
}

/// Two conflicting things of a day, joined by a thin neutral bracket in the grids.
#[derive(Debug, Clone, Serialize)]
struct Bracket {
    a: String,
    b: String,
    #[serde(skip_serializing_if = "is_false")]
    tight: bool,
}

/// A day of What comes: its rows with their details, its doses, the plan's line.
#[derive(Serialize)]
struct ComesShown {
    rows: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    doses: Vec<timeline::DoseLine>,
    #[serde(skip_serializing_if = "String::is_empty")]
    plan: String,
}

/// What the days are shown as: the Day and the Week (one timeline of every
/// kind), the Month (dates and appointments), What comes (today in full,
/// other days what differs); any other count of days, their events alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Drawn,
    Month,
    Comes,
    Events,
}

impl Mode {
    /// As the page asks for its days (`showDays`): What comes, however many days
    /// it holds (`PimState::comes`); else one or seven, the Month's six weeks.
    fn of(days: i64, comes: bool) -> Mode {
        match days {
            _ if comes => Mode::Comes,
            1 | 7 => Mode::Drawn,
            42 => Mode::Month,
            _ => Mode::Events,
        }
    }
}

/// The days What comes asks first, a month (the page's `comesPage`): then on as it is scrolled.
pub(crate) const COMES_FIRST_DAYS: i64 = 31;

/// The most days What comes holds, loaded on as it is scrolled: ten years.
pub(crate) const COMES_MOST: i64 = 3_660;

/// How far past its days What comes looks for the next event it would show
/// (`Shown::next`), a year: the calendars are read once for both. A date asked
/// is found however far it is.
const COMES_LOOK_DAYS: i64 = 366;

/// A thing of the day: the item as placed, and an event's details for its
/// panel (until its card reads them itself).
#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    placed: Placed,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<Detail>,
    /// A copy of an event over several days that a list does not write (it
    /// writes the event once, from `through`); a grid draws it (an evening's
    /// hour blocks, its Month lines).
    #[serde(skip_serializing_if = "is_false")]
    spans: bool,
}

/// What the event's panel says of it, beyond its item (its time, its file,
/// its calendar and colour are the item's: `timeline::Source`, `Time`); its
/// notes, organizer and guests come when it opens (`event_details`), so that
/// a week of long invitations stays light on a phone. What is false or empty
/// is left out.
#[derive(Serialize)]
struct Detail {
    /// This occurrence's end, Unix seconds (an all-day one's included).
    end: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    location: String,
    #[serde(skip_serializing_if = "is_false")]
    cancelled: bool,
    #[serde(skip_serializing_if = "is_false")]
    tentative: bool,
    #[serde(skip_serializing_if = "is_false")]
    read_only: bool,
    #[serde(skip_serializing_if = "is_false")]
    with_others: bool,
    /// The task it is the time block of, by UID, known here; "" for an event of its own.
    #[serde(skip_serializing_if = "String::is_empty")]
    task: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    list: String,
    /// A busy time of an agenda for its availability only (`agendas`): drawn as a quiet block.
    #[serde(skip_serializing_if = "is_false")]
    busy: bool,
    /// Its categories (`CATEGORIES`), shown with their looks in the agenda's rows (docs/looks.md).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    categories: Vec<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Detail {
    fn of(o: &Occurrence) -> Detail {
        Detail { end: o.end, location: o.location.clone(), cancelled: o.cancelled, tentative: o.tentative, read_only: o.read_only, with_others: o.with_others, task: o.task.clone(), list: o.list.clone(), busy: o.busy, categories: o.categories.clone() }
    }
}

/// An event's card whole, made off the window's thread (`ask("event-card")`,
/// the event card's step 3): the card (`event_card`; a single event moved
/// since it opened, `moved`, read at its next time), its reminder, its
/// pairing and its appointment's view (none for a task's block), the message
/// that brought its invitation, and its line among what did not reach its
/// server, and a meeting you organize's invitation line. As JSON {card,
/// reminder, pairing, appointment, invitation, invitation_line, refused};
/// `card` {} when it is gone.
pub(crate) fn event_card_whole(shared: &Shared, key: &str, start: i64, moved: bool) -> String {
    let parse = |text: String| serde_json::from_str::<serde_json::Value>(&text).unwrap_or(serde_json::Value::Null);
    let mut card = parse(event_card(shared, key, start));
    if card.get("key").is_none() && moved {
        card = parse(event_card(shared, key, 0));
    }
    let Some(at) = card.get("key").and_then(serde_json::Value::as_str).map(str::to_string) else {
        return serde_json::json!({ "card": {} }).to_string();
    };
    let when = card.get("start").and_then(serde_json::Value::as_i64).unwrap_or(start);
    let task = card.get("task").and_then(serde_json::Value::as_str).is_some_and(|t| !t.is_empty());
    let with_others = card.get("with_others").and_then(serde_json::Value::as_bool).unwrap_or(false);
    let organized = card.get("organized").and_then(serde_json::Value::as_bool).unwrap_or(false);
    let reminder = parse(crate::remind::of_event(&at, when));
    let reminds = reminder.get("remind").and_then(serde_json::Value::as_str).map(|now| parse(crate::remind::choices(now)));
    serde_json::json!({
        // What its pills and their editors show: its form's fields, the agendas it can go to, the categories in use.
        "form": parse(pim::event(&at)),
        "calendars": parse(pim::calendars()),
        "categories": crate::work::categories_in_use(shared),
        // « Trouver un moment… »: the other people with an agenda here (shared availability §5); none: no line.
        "find_time": crate::together::people(shared),
        // A rotation's turn: whose until when, what the pattern had, its holders (custody phase 1).
        "turn": crate::rotations::turn_card_of(&at),
        "reminds": reminds,
        "invitation_line": if organized { parse(crate::pim::invitation_line(&at)) } else { serde_json::Value::Null },
        "reminder": reminder,
        "pairing": if task { serde_json::Value::Null } else { parse(crate::appointments::pairing(shared, &at)) },
        "appointment": if task { serde_json::Value::Null } else { parse(appointment_card(shared, &at, when)) },
        "invitation": if with_others { crate::pim::invitation_of(shared, &at) } else { String::new() },
        "refused": parse(crate::refused::of_item(&at)),
        // An open task that gathers for it (« Les courses »): its UID and how many of this event's
        // needs it still misses (« il manque 4 », « tout y est »); null while none does. Here, off
        // the window's thread: it reads the files of that task's events.
        "gathering": card.get("uid").and_then(serde_json::Value::as_str).map_or(serde_json::Value::Null, |uid| gathering_of(shared, uid)),
        "card": card,
    })
    .to_string()
}

/// The open task that gathers for the event `uid` (shared supplies B4), as
/// its card says it: {uid, missing}; null while none does. Read from what is
/// loaded and the events' files of its set (off the window's thread, as the
/// card's answer is made).
fn gathering_of(shared: &Shared, uid: &str) -> serde_json::Value {
    let loaded = crate::work::loaded(shared);
    let uri = sioul_core::links::event_uri(uid);
    let Some(task) = loaded.tasks.iter().find(|t| t.gathers && t.status.is_open() && sioul_core::supplyneeds::set_of(t, &loaded.tasks).contains(&uri)) else { return serde_json::Value::Null };
    let own = sioul_core::own_time::current();
    let event = |e_uid: &str| {
        let e = loaded.events.iter().find(|e| e.uid == e_uid)?;
        let text = crate::files::read_to_string(&e.key).ok()?;
        Some(sioul_core::supplyneeds::Source { uri: sioul_core::links::event_uri(e_uid), title: e.summary.clone(), when: e.start, needs: sioul_core::supplyneeds::event_needs(e_uid, &text, &own) })
    };
    let (sources, _) = sioul_core::supplyneeds::sources_of(task, &loaded.tasks, event, |_| true);
    let missing = sioul_core::supplyneeds::missing_by_source(&sources, &task.supplies_held).into_iter().find(|(u, _)| *u == uri).map_or(0, |(_, n)| n);
    serde_json::json!({ "uid": task.uid, "missing": missing })
}

/// One time of an event as its card shows it (`EventCard.qml`), read from its
/// file alone, as it is now, whatever page opened it (the unified agenda,
/// part 3): its time and the time kept around it, its place, its calendar,
/// whether it repeats, its notes, organizer and guests, the task it is the
/// block of, what may change it and why not. `start` names the time of a
/// repeating one; 0 asks for the next time it comes, else its last. As JSON;
/// "{}" when it is gone, or while its deletion (or that time's) waits for Undo.
pub(crate) fn event_card(shared: &Shared, key: &str, start: i64) -> String {
    event_card_as(shared, key, start, &|| load_config().every_account().filter_map(|a| a.address.clone()).collect())
}

/// `event_card`, with `own` giving your addresses (read only when someone declined).
fn event_card_as(shared: &Shared, key: &str, start: i64, own: &dyn Fn() -> Vec<String>) -> String {
    let Some(path) = pim::ours(key) else { return "{}".into() };
    let Some(calendar) = pim::collection_of(&path) else { return "{}".into() };
    let (removed, skipped) = mail::hidden_pim(shared);
    if removed.contains(&path) {
        return "{}".into();
    }
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now().timestamp().as_second();
    let at = |start: i64| agenda::file_occurrences(&path, &calendar, start, start + 1, &zone).into_iter().filter(|o| o.start == start).collect::<Vec<_>>();
    let mut found = if start > 0 {
        let mut found = at(start);
        // That time moved "only this time" since it was asked (a drag, the
        // other device): the changed occurrence its RECURRENCE-ID names (review
        // of 590eb18, later 7).
        if found.is_empty()
            && let Some(moved) = crate::files::read_to_string(&path).ok().and_then(|text| agenda::moved_to(&text, start, &zone))
            && moved != start
        {
            found = at(moved);
        }
        found
    } else {
        // The next time it comes, else its last, within a year either way.
        let all = agenda::file_occurrences(&path, &calendar, now - 366 * 86_400, now + 366 * 86_400, &zone);
        let next = all.iter().filter(|o| o.end > now).min_by_key(|o| o.start).or_else(|| all.iter().max_by_key(|o| o.start)).cloned();
        next.into_iter().collect()
    };
    agenda::mark_tasks(&mut found, &tasks_known(shared));
    // Declined by you, as the agenda marks it: takes no leg (review of ab7daa4, later 15); your
    // answers in another person's agenda too (an invitation there you accepted is yours).
    if found.iter().any(|e| e.other_person || e.attendees.iter().any(|a| a.answer == "declined")) {
        agenda::mark_declined(&mut found, &own());
    }
    let Some(o) = found.into_iter().next().filter(|o| !skipped.contains(&(path.clone(), o.start))) else { return "{}".into() };
    let item = agenda::items(std::slice::from_ref(&o), &zone, &|_| false).into_iter().next();
    let date = jiff::Timestamp::from_second(o.start).map_or_else(|_| sioul_core::zone::now().date(), |t| t.to_zoned(zone.clone()).date());
    let day = midnight(date, &zone);
    let end = date.tomorrow().map_or(day + 86_400, |d| midnight(d, &zone));
    let time = timeline::when_on(o.start, o.end, o.all_day, day, end, &zone, tr());
    // On another clock: both its times, "Wednesday 4 November · 16:00 – 17:00 here · 15:00 – 16:00 UTC".
    let both = if o.all_day { String::new() } else { timeline::both_times(&time, o.start, o.end, &o.clock, tr()) };
    let when = format!("{} · {}", tr().day(date), if both.is_empty() { time } else { both });
    // Its own status, its place's point and its people, read from its file (the event card, 5 November 2026).
    let text = crate::files::read_to_string(&path).unwrap_or_default();
    let own_addresses = own();
    let loaded = crate::work::loaded(shared);
    let participants = agenda::participants(&text);
    // Invited: your own answer, as you gave it (none yet: "needs-action"); none on a meeting you organize.
    let own_answer = agenda::own_answer(&o, &participants, &own_addresses);
    let people: Vec<serde_json::Value> = participants
        .into_iter()
        .map(|p| {
            // By its contact's name when a card holds the address, else the name the event gives, else the address.
            let contact = sioul_core::contacts::by_address(&loaded.contacts, &p.address);
            let name = contact.map(|c| c.name.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| if p.name.is_empty() { p.address.clone() } else { p.name.clone() });
            let you = own_addresses.iter().any(|a| a.eq_ignore_ascii_case(&p.address));
            serde_json::json!({ "name": name, "address": p.address, "answer": p.answer, "organizer": p.organizer, "optional": p.optional, "contact": contact.map(|c| c.key.clone()).unwrap_or_default(), "you": you })
        })
        .collect();
    let geo = agenda::geo_of(&text).map(|(lat, lon)| agenda::geo_value(lat, lon)).unwrap_or_default();
    // The settings, read once for the whole card (review of planity-unavailable, 7).
    let config = load_config();
    // Its agenda free as a whole (its one switch, Busy time, its server's mark among what decides it;
    // review of edef0091, F1): no event of it marks you busy, and its own Busy is not offered.
    let calendar_free = sioul_core::agendas::marks_of(&calendar).transparent;
    // Whose agenda it is, beside what brought it: "Kim's agenda · From Skolengo" (24 November 2026).
    // An agenda for its availability alone is titled by its own name already: nothing more.
    // A calendar named after them already ("Léa"): nothing more either.
    let whose = if (o.child || o.other_person) && !o.busy {
        let agenda = sioul_core::agendas::agenda_of(&calendar, &config);
        let named = names_person(&o.calendar, &agenda.person);
        if named { String::new() } else { agenda.whose_words(tr()) }
    } else {
        String::new()
    };
    // An invitation whose hours fall in a time for you (said before its answer goes into the card).
    let for_you_said = for_you_line(&o, &own_answer, &zone, &config);
    let mut card = serde_json::json!({
        "id": item.as_ref().map(|i| i.id.clone()).unwrap_or_default(),
        "key": o.key,
        "uid": o.uid,
        "start": o.start,
        "end": o.end,
        "all_day": o.all_day,
        "summary": if o.summary.trim().is_empty() { tr().text("agenda-untitled", None) } else { o.summary.clone() },
        "when": when,
        "before": o.margins.before,
        "after": o.margins.after,
        "location": o.location,
        "calendar": o.calendar,
        "color": o.color,
        "recurring": o.recurring,
        "cancelled": o.cancelled,
        "declined": o.declined,
        "tentative": o.tentative,
        "read_only": o.read_only,
        "with_others": o.with_others,
        // A meeting you organize: changed, moved and deleted through its own door, said first (decision 7).
        "organized": o.organized,
        "task": o.task,
        "list": o.list,
        "notes": o.notes,
        "organizer": o.organizer,
        "attendees": o.attendees,
        "why": item.map(|i| i.can.why).unwrap_or_default(),
        // One person in two places, said once on the card (research on several agendas, §5.3).
        "conflicts": pim::conflicts_known(&o.key, o.start),
        "busy": o.busy,
        // Busy or free (the mark of `busy`, its TRANSP read as Google reads it), changed here
        // but on a meeting with others, a calendar you only read, or a task's block (its task's own).
        "marked_busy": sioul_core::busy::event_marked(&o),
        // A calendar free as a whole marks no event busy: greyed, saying why (review B7).
        "busy_writable": !o.read_only && !o.with_others && o.task.is_empty() && !o.busy && !calendar_free,
        "busy_why": if calendar_free { tr().text("busy-calendar-free", None) } else { String::new() },
        // One changed time of a series: its Busy is that time's alone (review B7).
        "rid": o.rid,
        // A child's event: who takes it, its kind, what you may answer (part 3).
        "child": crate::children::card(&path, if o.recurring { o.start } else { 0 }),
        "status": agenda::status_of(&text),
        // A series: how it repeats ("Every week until Friday 26 June"), its next pause and when it resumes.
        "repeats": if o.recurring { crate::series::card_lines(&text).0 } else { String::new() },
        "pause": if o.recurring && text.contains("X-SIOUL-PAUSE") { crate::series::card_lines(&text).1 } else { String::new() },
        // An event an extension brought (its UID's form alone says so): where it comes from.
        "brought_by": sioul_core::extensions::uid_mark(&o.uid).map(|m| crate::backend::say("extension-event-from", &[("name", sioul_core::extensions::category(&m.extension))])).unwrap_or_default(),
        "own_answer": own_answer,
        "people": people,
        "geo": geo,
    });
    // Marked busy, yet left out of an availability's busy times by a word the person gave its agenda
    // (`Availability::not_busy`, a booking service's placeholder): said under Busy, the event as it is.
    card["busy_left_out"] = serde_json::json!(left_out_line(&o, &config));
    // Whose agenda it is, and whether it is another person's (`Occurrence::another_persons`): your
    // rules for busy time never hold for it. Set apart: the macro above reaches its depth.
    card["whose"] = serde_json::json!(whose);
    card["another_persons"] = serde_json::json!(o.another_persons());
    // Its categories, each with its look (EventCard.qml, docs/looks.md).
    card["categories"] = serde_json::json!(o.categories);
    // Its time as its card's pill says it, and what its agenda is for ("admin+leisure"; "" unsaid).
    card["when_pill"] = serde_json::json!(when_pill(o.start, o.end, o.all_day, &zone, now));
    // Its own when you said one on its card (16u, `own_time`), else its agenda's.
    let agenda_area = sioul_core::agendas::agenda_of(&calendar, &config).area.id();
    card["area"] = serde_json::json!(if o.area.is_empty() { agenda_area.clone() } else { o.area.clone() });
    card["area_own"] = serde_json::json!(!o.area.is_empty());
    card["area_agenda"] = serde_json::json!(agenda_area);
    // Self-care or chore, your own word for it (card-unity step 7): a repeating event's for this time.
    card["meaning"] = serde_json::json!(o.meaning);
    // What it needs (« Ce qu'il faut », shared supplies B4), each as its line says it: its own
    // lines, else the person's own file's for an event that may not be written.
    card["needs"] = serde_json::json!(sioul_core::supplyneeds::event_needs(&o.uid, &text, &sioul_core::own_time::current()).iter().map(sioul_core::supplyneeds::Need::text).collect::<Vec<_>>());
    // What there is to pay (« À payer », `pay`): its own, else the person's own file's.
    card["to_pay"] = serde_json::json!(o.to_pay);
    // Time for you (docs/areas.md, "Time for you"): whether it counts as one; an invitation
    // whose hours fall in one, said once on its card (nothing answered by itself).
    card["for_you"] = serde_json::json!(o.for_you);
    card["for_you_line"] = serde_json::json!(for_you_said);
    json(&card)
}

/// The times a new event's card opens with (creation design §9): `day`
/// ("2026-10-05"; unreadable, today) at `hour` (0 to 23; below 0, the next
/// whole hour after `now`, that day), `minutes` long (0 or less: `usual`,
/// Agenda ⚙'s length of a new event, else 30), within its day. Local, as a
/// form says them: ("2026-10-05T14:00", "2026-10-05T15:00").
pub(crate) fn new_event_times(day: &str, hour: i32, minutes: i64, usual: i64, now: &Zoned) -> (String, String) {
    let asked = day.trim().get(..10).and_then(|d| d.parse::<jiff::civil::Date>().ok());
    // No day asked, late in the evening: the next whole hour is tomorrow's first (review 8 N4).
    let tomorrow = asked.is_none() && hour < 0 && now.hour() >= 23;
    let date = asked.unwrap_or_else(|| if tomorrow { now.date().tomorrow().unwrap_or_else(|_| now.date()) } else { now.date() });
    let hour = i64::from(if tomorrow { 0 } else if hour < 0 { (i32::from(now.hour()) + 1).min(23) } else { hour.min(23) });
    let length = if minutes > 0 { minutes } else if usual > 0 { usual } else { 30 };
    let (from, to) = (hour * 60, (hour * 60 + length).min(23 * 60 + 59));
    let at = |m: i64| format!("{date}T{:02}:{:02}", m / 60, m % 60);
    (at(from), at(to))
}

/// The times a new event's card was given whole (`asked`'s `start` and `end`,
/// local, as a form says them: a drag over hours, a time changed on the card
/// before it is made), when both read as times of the kind `all_day` says:
/// "2026-10-05T14:30", or "2026-10-05" for whole days. None when either is
/// missing or unreadable, or the end comes before the start.
fn given_times(asked: &serde_json::Value) -> Option<(String, String)> {
    let (start, end) = (asked["start"].as_str()?.trim(), asked["end"].as_str()?.trim());
    let whole = asked["all_day"].as_bool().unwrap_or(false);
    let read = |at: &str| if whole { at.parse::<jiff::civil::Date>().ok().map(|d| d.at(0, 0, 0, 0)) } else if at.len() > 10 { at.parse::<jiff::civil::DateTime>().ok() } else { None };
    let (from, to) = (read(start)?, read(end)?);
    (from <= to).then(|| (start.to_string(), end.to_string()))
}

/// A local time ("2026-10-05T14:30", or a day "2026-10-05") on `zone` as Unix
/// seconds, 0 when unreadable; a whole day's `end` is the midnight after it.
fn local_instant(at: &str, end: bool, zone: &TimeZone) -> i64 {
    let read = if at.len() > 10 { at.parse::<jiff::civil::DateTime>().ok() } else { at.parse::<jiff::civil::Date>().ok().map(|d| d.at(0, 0, 0, 0)) };
    let read = if end { read.and_then(|d| d.checked_add(jiff::Span::new().days(1)).ok()) } else { read };
    read.and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(0, |z| z.timestamp().as_second())
}

/// A new event's card, before its title makes it (creation design §2, §4):
/// as `event_card_whole` gives a card, `card.making` true, nothing read from
/// a file; its times preset (`new_event_times`, from `asked`: {day, hour,
/// minutes, calendar}; or given whole, `given_times`: {start, end, all_day}),
/// in the agenda asked or the one new events go to,
/// its domain that agenda's. Made off the window's thread (`ask("new-event")`).
pub(crate) fn new_event_whole(shared: &Shared, asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let config = load_config();
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let whole = asked["all_day"].as_bool().unwrap_or(false);
    // Numbers as the window sends them: 14.0 or 14 (review 8 R8-6); a drag's own minutes come as `start` and `end`.
    let hour = asked["hour"].as_f64().filter(|h| h.is_finite()).map_or(-1, |h| h.floor().clamp(-1.0, 23.0) as i32);
    let minutes = asked["minutes"].as_f64().filter(|m| m.is_finite() && *m > 0.0).map_or(0, |m| m.round() as i64);
    let (start, end) = given_times(&asked).unwrap_or_else(|| new_event_times(asked["day"].as_str().unwrap_or_default(), hour, minutes, i64::try_from(config.agenda.new_event_minutes()).unwrap_or(30), &now));
    let wanted = asked["calendar"].as_str().unwrap_or_default();
    let calendar = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| !c.read_only && c.takes("VEVENT") && format!("{}/{}", c.account, c.id) == wanted).or_else(agenda::default_calendar);
    let Some(calendar) = calendar else { return serde_json::json!({ "card": {}, "problem": tr().text("dav-no-calendar", None) }).to_string() };
    let (from, to) = (local_instant(&start, false, &zone), local_instant(&end, whole, &zone));
    let area = sioul_core::agendas::agenda_of(&calendar, &config).area.id();
    let id = format!("{}/{}", calendar.account, calendar.id);
    let name = calendar.label(&config, tr());
    // Built in parts: one `json!` this deep passes the macro's recursion limit.
    let mut card = serde_json::json!({
        "making": true, "id": "", "key": "", "uid": "", "start": from, "end": to, "all_day": whole, "summary": "", "when": "",
        "before": 0, "after": 0, "location": "", "calendar": name, "color": calendar.color, "recurring": false, "cancelled": false,
    });
    let more = serde_json::json!({
        "declined": false, "tentative": false, "read_only": false, "with_others": false, "organized": false, "task": "", "list": "",
        "notes": "", "organizer": "", "attendees": [], "why": "", "conflicts": [], "busy": true, "rid": "", "status": "confirmed",
    });
    let last = serde_json::json!({
        "repeats": "", "pause": "", "people": [], "geo": "", "categories": [], "another_persons": false,
        "when_pill": when_pill(from, to, whole, &zone, now.timestamp().as_second()),
        "area": area, "area_own": false, "area_agenda": area, "for_you": false, "meaning": "",
    });
    for part in [more, last] {
        if let (Some(into), serde_json::Value::Object(from)) = (card.as_object_mut(), part) {
            into.extend(from);
        }
    }
    let edit = serde_json::json!({ "title": "", "start": start, "end": end, "all_day": whole, "location": "", "notes": "", "repeat": "", "every": 1, "margins": { "before": 0, "after": 0 }, "demands": {}, "remind": "" });
    serde_json::json!({
        "card": card,
        "form": { "edit": edit, "calendar": id, "calendar_name": name },
        "calendars": serde_json::from_str::<serde_json::Value>(&pim::calendars()).unwrap_or_default(),
        "categories": crate::work::categories_in_use(shared),
        "reminder": {},
        // « Trouver un moment… » on a new event too (review 29 R29-7): the people with an agenda here.
        "find_time": crate::together::people(shared),
    })
    .to_string()
}

/// An event's time as short as its card's pill says it: "Wed 16 Dec ·
/// 16:00 – 16:45", "Today · 16:00 – 16:45", "Wed 16 Dec" for a whole day,
/// "Wed 16 Dec – Fri 18 Dec", "Wed 16 Dec 22:00 – Thu 17 Dec 01:00"; a day's
/// year only when it is not this one.
fn when_pill(start: i64, end: i64, whole: bool, zone: &TimeZone, now: i64) -> String {
    let at = |seconds: i64| jiff::Timestamp::from_second(seconds).unwrap_or_default().to_zoned(zone.clone());
    let today = at(now).date();
    let day = |d: jiff::civil::Date| {
        if d == today {
            tr().text("agenda-today", None)
        } else if today.tomorrow().is_ok_and(|t| t == d) {
            tr().text("agenda-tomorrow", None)
        } else if d.year() == today.year() {
            tr().day_short(d)
        } else {
            format!("{} {}", tr().day_short(d), d.year())
        }
    };
    let (from, to) = (at(start), at(end));
    // The last day it covers: one ending at midnight ends the day before.
    let last = if end > start { at(end - 1).date() } else { to.date() };
    if whole {
        return if last > from.date() { format!("{} – {}", day(from.date()), day(last)) } else { day(from.date()) };
    }
    let clock = |z: &Zoned| z.strftime("%H:%M").to_string();
    if last > from.date() {
        return format!("{} {} – {} {}", day(from.date()), clock(&from), day(to.date()), clock(&to));
    }
    if end > start { format!("{} · {} – {}", day(from.date()), clock(&from), clock(&to)) } else { format!("{} · {}", day(from.date()), clock(&from)) }
}

/// An invitation's line when its hours fall in a time for you of the
/// settings (`for_you::falls_in`): "This falls in your time for you (18:00
/// to 19:30)."; "" for an event that counts as time for you itself, a whole
/// day, or no invitation of yours (`own_answer` "").
fn for_you_line(o: &Occurrence, own_answer: &str, zone: &TimeZone, config: &sioul_core::config::Config) -> String {
    if o.for_you || o.all_day || own_answer.is_empty() || o.organized {
        return String::new();
    }
    let changes = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path()).for_you;
    sioul_core::for_you::falls_in(&config.for_you, &changes, o.start, o.end, zone).map(|(from, to)| sioul_core::for_you::said_falls(from, to, zone, tr())).unwrap_or_default()
}

/// The sentence under an event's Busy when it is marked busy and yet left out
/// of the busy times of one availability or more, by a word the person gave
/// its agenda (`Availability::leaves_out`): those availabilities named; "" when none.
fn left_out_line(o: &Occurrence, config: &sioul_core::config::Config) -> String {
    if !sioul_core::busy::event_marked(o) {
        return String::new();
    }
    let names: Vec<&str> = config.agenda.availabilities.iter().filter(|a| a.agendas.contains(&o.agenda) && a.leaves_out(&o.agenda, &o.summary)).map(|a| a.name.as_str()).collect();
    if names.is_empty() { String::new() } else { crate::backend::say("busy-left-out", &[("names", names.join(", "))]) }
}

/// Whether a calendar's name names `person` already, as whole words, case
/// aside ("Léa", "Léa's school" for Léa; never "Samba" for Sam): its card then
/// says no more of whose it is.
fn names_person(calendar: &str, person: &str) -> bool {
    let words = |text: &str| text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (calendar, person) = (words(calendar), words(person));
    !person.is_empty() && calendar.windows(person.len()).any(|w| w == person.as_slice())
}

/// One time of an event, read from its file when its panel opens: its notes,
/// organizer and guests, as JSON (`{notes, organizer, attendees}`); "{}" when
/// it is gone.
pub(crate) fn event_details(key: &str, start: i64) -> String {
    let Some(path) = pim::ours(key) else { return "{}".into() };
    let Some(calendar) = pim::collection_of(&path) else { return "{}".into() };
    let found = agenda::file_occurrences(&path, &calendar, start, start + 1, &sioul_core::zone::current());
    found.iter().find(|o| o.start == start).map_or_else(|| "{}".to_string(), |o| serde_json::json!({ "notes": o.notes, "organizer": o.organizer, "attendees": o.attendees }).to_string())
}

/// What the Day and the Week show on this device ("Show"): the plan's steps,
/// meals, naps and the night, doses, rides as events of their own; and the
/// agenda filter's word while it holds (`filter`, several agendas). Kept in
/// the state folder, never shared: each device shows what you ask of it
/// there. Written only when it changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct View {
    steps: bool,
    needs: bool,
    doses: bool,
    /// Each ride or walk around an appointment drawn as an event of its own,
    /// rather than a quiet line in the appointment's lead (part E; D25). Off
    /// unless you say; an older Show without it reads as off.
    legs: bool,
    /// The person's own tasks with a date asked listed in What comes and the
    /// Month, at their date (the person's word of 15 December 2026: optional,
    /// a choice of the view). Off unless you say; never another's task, a
    /// step of the plan, a time block nor a task done (`timeline::of_a_task`,
    /// `timeline::a_task_s_date`); an older Show without it reads as off.
    dated_tasks: bool,
    /// The agenda filter: agendas turned on or off against the hours, until
    /// work's hours change (`agendas::Override`); none, as the hours say.
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<sioul_core::agendas::Override>,
    /// The agendas kept hidden on this device, for good, by their places
    /// ("account/id"), with their names when hidden: what Show hid (a Sioul
    /// before reads and writes it as its own list), before the hours in every
    /// view and on the home card (`agendas::default_on`); the filter lists
    /// them unticked, and ticking one shows it until work's hours change.
    /// "Keep hidden" and "Show again" (Your agendas) edit it (`keep_hidden`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    calendars: Vec<HiddenCalendar>,
    /// Calendars hidden by their names alone, as Show kept them until 28
    /// October 2026: read once, each name as every calendar it names then,
    /// written again by place, and never written again so.
    #[serde(skip_serializing)]
    calendars_hidden: Vec<String>,
    /// The areas whose tasks' steps the Day and the Week draw, as written
    /// ("work+leisure"; "" for none); none: every area. Your word, kept until
    /// you change it, never by the hours (`step_areas`).
    #[serde(skip_serializing_if = "Option::is_none")]
    step_areas: Option<String>,
    /// « Temps libre commun »: the people ticked on this device, by id
    /// (`person:<id>`, `card:<UID>`), and the colour chosen for each
    /// (`agendaview::together_in`, the agents' `view_display`). An older Sioul
    /// that rewrites the file may drop them: one view's choice lost.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    together: Vec<String>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    together_colours: std::collections::BTreeMap<String, String>,
}

/// An agenda kept hidden on this device: its place (`timeline::collection_of`), and its name when it was hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
struct HiddenCalendar {
    id: String,
    #[serde(default)]
    name: String,
}

impl Default for View {
    fn default() -> View {
        View { steps: true, needs: true, doses: true, legs: false, dated_tasks: false, filter: None, calendars: Vec::new(), calendars_hidden: Vec::new(), step_areas: None, together: Vec::new(), together_colours: std::collections::BTreeMap::new() }
    }
}

fn view_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("agenda-view.toml")
}

/// What Show says, as JSON (`{steps, needs, doses, legs, dated_tasks}`); the default when
/// nothing was said or the file does not read. The filter, and the agendas
/// kept hidden, are the agenda's own JSON (`filter`).
pub(crate) fn view() -> String {
    let mut view = read_view();
    view.filter = None;
    view.calendars.clear();
    view.step_areas = None;
    json(&view)
}

fn read_view() -> View {
    let Ok(text) = crate::files::read_to_string(view_path()) else { return View::default() };
    let mut view: View = toml::from_str(&text).unwrap_or_default();
    if !view.calendars_hidden.is_empty() {
        // An older Show, by names: each name as every calendar it names now, kept hidden by place.
        let names = std::mem::take(&mut view.calendars_hidden);
        for collection in sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().filter(|c| names.contains(&c.name)) {
            let id = sioul_core::agendas::place(&collection);
            if !view.calendars.iter().any(|c| c.id == id) {
                view.calendars.push(HiddenCalendar { id, name: collection.name.clone() });
            }
        }
        let _ = write_view_over(&text, &view);
    }
    view
}

/// Your word on the agenda filter as `agendas` leaves it (`Override::drop_vanished`):
/// a chosen set none of whose agendas is left dropped, a word that then turns
/// nothing taken out whole. Whether something you would see changed (the set
/// dropped), for the page to say once.
pub(crate) fn drop_vanished_view(view: &mut View, places: &std::collections::BTreeSet<String>) -> bool {
    let Some(over) = view.filter.as_mut() else { return false };
    let dropped = over.drop_vanished(places);
    if over.turns_nothing() && over.set.is_empty() {
        view.filter = None;
    }
    dropped
}

/// The kept view as the agendas now leave it (`drop_vanished_view`), written
/// back when it changed (over the file as it was read: another writer's word
/// meanwhile is never written over); whether a set was dropped.
pub(crate) fn drop_vanished_kept() -> bool {
    let Ok(text) = crate::files::read_to_string(view_path()) else { return false };
    let mut view: View = toml::from_str(&text).unwrap_or_default();
    // No word of yours kept: nothing to drop, the settings not read. An older Show's
    // names are first made places by `read_view`.
    if view.filter.is_none() || !view.calendars_hidden.is_empty() {
        return false;
    }
    let before = view.clone();
    let dropped = drop_vanished_view(&mut view, &calendars_kept());
    if view != before {
        let _ = write_view_over(&text, &view);
    }
    dropped
}

/// The place of every calendar kept on this device, those of an account
/// switched off included (`vdir::switched_off_dirs`): an account switched
/// off for a while takes no word of yours on its agendas with it (the review
/// of live-refresh-2, 14 December 2026: `agendas::all` leaves them out).
pub(crate) fn calendars_kept() -> std::collections::BTreeSet<String> {
    let mut places: std::collections::BTreeSet<String> = sioul_core::vdir::every_collection(sioul_core::vdir::Kind::Calendars).iter().map(sioul_core::agendas::place).collect();
    places.extend(sioul_core::vdir::switched_off_dirs(sioul_core::vdir::Kind::Calendars).iter().filter_map(|dir| place_of_dir(dir)));
    places
}

/// A calendar's place ("account/id") from its folder, `<root>/<account>/<id>`.
fn place_of_dir(dir: &std::path::Path) -> Option<String> {
    let id = dir.file_name()?.to_str()?;
    let account = dir.parent()?.file_name()?.to_str()?;
    Some(format!("{account}/{id}"))
}

/// The places of the agendas kept hidden on this device (`View::calendars`).
pub(crate) fn kept_hidden() -> std::collections::BTreeSet<String> {
    read_view().calendars.into_iter().map(|c| c.id).collect()
}

/// An agenda kept hidden on this device, for good ("Keep hidden"), or shown
/// again ("Show again"), by its place; your word on the filter for it taken
/// out, so that it does as the list now says. Returns what went wrong, else "".
pub(crate) fn keep_hidden(id: &str, hidden: bool) -> String {
    sioul_core::filelock::with_lock_said(&view_path(), || {
        let mut view = read_view();
        let was = view.clone();
        view.calendars.retain(|c| c.id != id);
        if hidden {
            let name = sioul_core::agendas::all(&load_config()).into_iter().find(|a| a.id == id).map(|a| a.name).unwrap_or_default();
            view.calendars.push(HiddenCalendar { id: id.to_string(), name });
        }
        if let Some(over) = view.filter.as_mut() {
            over.on.remove(id);
            over.off.remove(id);
        }
        if view.filter.as_ref().is_some_and(sioul_core::agendas::Override::is_empty) {
            view.filter = None;
        }
        if view == was {
            return String::new();
        }
        write_view(&view).map_or_else(|_| tr().text("agenda-show-not-saved", None), |()| String::new())
    })
}

/// `view` written in place of `was`, the text it was read from, under the
/// file's lock, only while the file still holds `was`: a reader that rewrites
/// an older Show (any thread reading the agenda) never writes over a newer
/// one written meanwhile, however late it comes. Whether it wrote.
fn write_view_over(was: &str, view: &View) -> std::io::Result<bool> {
    let path = view_path();
    sioul_core::filelock::with_lock(&path, || {
        if crate::files::read_to_string(&path).ok().as_deref() != Some(was) {
            return Ok(false);
        }
        write_view(view).map(|()| true)
    })
}

/// Show changed (`view`'s JSON): written whole, beside then in place, under
/// the file's lock, as an older Show's rewriting is; the filter's word kept
/// as the file holds it (its own writer is `turn`). Returns what went wrong, else "".
pub(crate) fn set_view(asked: &str) -> String {
    let Ok(mut view) = serde_json::from_str::<View>(asked) else { return tr().text("agenda-show-not-saved", None) };
    view.calendars_hidden.clear();
    sioul_core::filelock::with_lock_said(&view_path(), || {
        let now = read_view();
        // The filter's word, the agendas kept hidden and the steps' areas have their own writers
        // (`turn`, `keep_hidden`, `set_step_areas`).
        view.filter = now.filter.clone();
        view.calendars = now.calendars.clone();
        view.step_areas = now.step_areas.clone();
        view.together = now.together.clone();
        view.together_colours = now.together_colours.clone();
        if view == now {
            return String::new();
        }
        write_view(&view).map_or_else(|_| tr().text("agenda-show-not-saved", None), |()| String::new())
    })
}

fn write_view(view: &View) -> std::io::Result<()> {
    let path = view_path();
    if let Some(dir) = path.parent() {
        let _ = crate::files::create_dir_all(dir);
    }
    let text = toml::to_string(view).unwrap_or_default();
    sioul_core::filelock::replace(&path, text.as_bytes())
}

/// The areas whose tasks' steps the Day and the Week draw on this device:
/// every area unless you said otherwise (a full view hides nothing unless you
/// say so), kept until you change it.
pub(crate) fn step_areas() -> sioul_core::areas::Area {
    read_view().step_areas.map_or(sioul_core::areas::Area::ALL, |text| sioul_core::areas::Area::parse(&text).unwrap_or_default())
}

/// « Temps libre commun »'s people ticked and colours chosen, kept in Show's
/// file under its lock (`agendaview::set_together_in`, the agents' path too).
/// Returns what went wrong, else "".
pub(crate) fn set_together(ids: &[String], colours: &std::collections::BTreeMap<String, String>) -> String {
    sioul_core::agendaview::set_together_in(&view_path(), ids, colours).map_or_else(|e| e, |_| String::new())
}

/// The steps' areas ticked (`Some`), or every area again (`None`, "Everything"),
/// kept in Show's file under its lock. Returns what went wrong, else "".
pub(crate) fn set_step_areas(areas: Option<sioul_core::areas::Area>) -> String {
    sioul_core::filelock::with_lock_said(&view_path(), || {
        let mut view = read_view();
        let wanted = areas.filter(|a| *a != sioul_core::areas::Area::ALL).map(sioul_core::areas::Area::id);
        if view.step_areas == wanted {
            return String::new();
        }
        view.step_areas = wanted;
        write_view(&view).map_or_else(|_| tr().text("agenda-show-not-saved", None), |()| String::new())
    })
}

/// The steps' filter as its button shows it: the areas ticked, "All areas"
/// when all are (`areafilter::label`, as every page's filter), and whether they
/// differ from what now is for on this device (`areafilter::hours_say`), so
/// that "As the hours say" is offered.
fn steps_filter(ticked: sioul_core::areas::Area, mode: &sioul_core::quiet::Mode) -> sioul_core::areafilter::Shown {
    let label = sioul_core::areafilter::label(tr(), ticked);
    sioul_core::areafilter::Shown { work: ticked.work, admin: ticked.admin, household: ticked.household, leisure: ticked.leisure, label, own: ticked != sioul_core::areafilter::hours_say(mode), device: String::new() }
}

/// The agenda filter as it stands now (several agendas): every agenda, work's
/// hours, and your word while it holds.
pub(crate) struct FilterNow {
    agendas: Vec<sioul_core::agendas::Agenda>,
    hours: sioul_core::agendas::Hours,
    over: Option<sioul_core::agendas::Override>,
    /// The agendas kept hidden on this device, before the hours.
    kept: std::collections::BTreeSet<String>,
    /// Those left out before the hours: kept hidden, and the agendas outside
    /// the set Sioul's own time brings now (`by_time`).
    out: std::collections::BTreeSet<String>,
    /// The named sets (`[agenda.sets]`), and the one the time brings now, by name.
    sets: std::collections::BTreeMap<String, sioul_core::agendas::Set>,
    by_time: Option<String>,
    now: i64,
    zoned: Zoned,
}

/// The filter now, your word and the agendas kept hidden read from Show's file.
pub(crate) fn filter_now() -> FilterNow {
    filter_now_with(&read_view())
}

fn filter_now_with(view: &View) -> FilterNow {
    let config = load_config();
    let zoned = sioul_core::zone::now();
    let hours = sioul_core::agendas::Hours::now(&config, &zoned);
    let kept: std::collections::BTreeSet<String> = view.calendars.iter().map(|c| c.id.clone()).collect();
    let agendas = sioul_core::agendas::all(&config);
    // The set Sioul's own time brings now (work, admin, leisure, as the hours say, Free time and the pause aside).
    let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
    let time = sioul_core::quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &sioul_core::quiet::Blocks::default(), &zoned).time;
    let sets = config.agenda.sets.clone();
    let by_time = sioul_core::agendas::set_of_time(&sets, time.id()).map(|(name, _)| name.clone());
    let mut out = kept.clone();
    if let Some(set) = by_time.as_ref().and_then(|name| sets.get(name)) {
        out.extend(agendas.iter().filter(|a| !set.agendas.contains(&a.id)).map(|a| a.id.clone()));
    }
    FilterNow { agendas, hours, over: view.filter.clone(), kept, out, sets, by_time, now: zoned.timestamp().as_second(), zoned }
}

impl FilterNow {
    /// The places of the agendas left out now.
    pub(crate) fn hidden(&self) -> std::collections::BTreeSet<String> {
        sioul_core::agendas::hidden(&self.agendas, self.hours, self.over.as_ref(), &self.out, self.now)
    }

    /// Your word holds now and turns something: in the Agenda's full views
    /// (`set_alone`), a set chosen by its button counts too.
    fn chosen(&self, set_alone: bool) -> bool {
        self.over.as_ref().is_some_and(|o| o.holds(self.hours, self.now) && (!o.turns_nothing() || (set_alone && !o.set.is_empty())))
    }

    /// The filter as its list shows it: the agendas taking events (the agenda's
    /// pages) or tasks (the task views), grouped by whose they are, yours
    /// first, each with whether it shows now and whether the hours would show it.
    pub(crate) fn shown(&self, tasks: bool) -> FilterShown {
        self.shown_as(tasks, false)
    }

    /// The places of the agendas the full lists leave out: your word alone,
    /// never the hours (`agendas::hidden_by_hand`).
    #[cfg(test)]
    pub(crate) fn hidden_by_hand(&self) -> std::collections::BTreeSet<String> {
        sioul_core::agendas::hidden_by_hand(&self.agendas, self.hours, self.over.as_ref(), &self.kept, self.now)
    }

    /// The same for the full views, the Agenda's Day, Week and Month and the
    /// Tasks page's List, Board, Gantt and Search alike: a set chosen by its
    /// button shows alone there (`agendas::hidden_by_hand_with_set`).
    pub(crate) fn hidden_in_agenda_full(&self) -> std::collections::BTreeSet<String> {
        sioul_core::agendas::hidden_by_hand_with_set(&self.agendas, self.hours, self.over.as_ref(), &self.kept, self.now)
    }

    /// The filter as the full lists show it (`full`): each agenda on unless
    /// your word leaves it out, whatever the hours; else as `shown`.
    pub(crate) fn shown_as(&self, tasks: bool, full: bool) -> FilterShown {
        self.shown_where(full, &|a| if tasks { a.tasks } else { a.events })
    }

    /// The Agenda's filter where the plan's steps are drawn (the Day, the
    /// Week, What comes): the agendas that take events and the lists that
    /// take tasks, so that a list unticked takes its steps off (28 November
    /// 2026); else as `shown_as` for the Agenda.
    pub(crate) fn shown_with_lists(&self, full: bool) -> FilterShown {
        // A list you keep out of your plan draws no step here: not listed (review R7).
        self.shown_where(full, &|a| a.events || (a.tasks && a.in_plan))
    }

    /// The filter of the agendas `listed` keeps.
    fn shown_where(&self, full: bool, listed: &dyn Fn(&sioul_core::agendas::Agenda) -> bool) -> FilterShown {
        use sioul_core::agendas::{Whose, default_on, shown};
        // The full views, the Agenda's and the Tasks page's alike (one logic, the test report of 30
        // November 2026): a set chosen by its button alone, else your turns.
        let set_alone = full;
        let by_hand = if full { self.hidden_in_agenda_full() } else { std::collections::BTreeSet::new() };
        let mut groups: Vec<GroupShown> = Vec::new();
        // Where each is kept, for the icon beside it (28 November 2026).
        let config = load_config();
        let kept: std::collections::BTreeMap<String, sioul_core::vdir::Kept> = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).iter().map(|c| (sioul_core::agendas::place(c), c.kept(&config, tr()))).collect();
        // Never a calendar of busy blocks Sioul keeps (« Heures prises »): its events are yours again, never drawn.
        let mut sorted: Vec<&sioul_core::agendas::Agenda> = self.agendas.iter().filter(|a| listed(a) && sioul_core::agendas::in_filter(a)).collect();
        sorted.sort_by(|a, b| (a.whose, a.person.to_lowercase(), a.name.to_lowercase(), &a.id).cmp(&(b.whose, b.person.to_lowercase(), b.name.to_lowercase(), &b.id)));
        for agenda in sorted {
            let (whose, person) = agenda.group();
            // Shared with you: one group, « Shared with you », each agenda named with its owner
            // (« Club · Sam », the person's word of 15 December 2026).
            let shared = whose == Whose::Shared;
            let key = if shared { "shared:".to_string() } else { format!("{}:{person}", whose.id()) };
            if groups.last().is_none_or(|g| g.key != key) {
                let title = match whose {
                    Whose::Yours => tr().text("agendas-group-yours", None),
                    Whose::Shared => tr().text("agendas-group-shared", None),
                    _ if !agenda.person.is_empty() => agenda.person.clone(),
                    Whose::Child => tr().text("agendas-group-children", None),
                    Whose::Parent => tr().text("agendas-group-parent", None),
                    Whose::Partner => tr().text("agendas-group-partners", None),
                    Whose::Someone => tr().text("agendas-group-someone", None),
                };
                groups.push(GroupShown { key: key.clone(), title, agendas: Vec::new() });
            }
            if let Some(group) = groups.last_mut() {
                group.agendas.push(AgendaShown {
                    id: agenda.id.clone(),
                    name: if shared && !agenda.person.is_empty() { format!("{} · {}", agenda.name, agenda.person) } else { agenda.name.clone() },
                    colour: agenda.colour.clone(),
                    on: if full { !by_hand.contains(&agenda.id) } else { shown(agenda, self.hours, self.over.as_ref(), &self.out, self.now) },
                    usual: if full { !self.kept.contains(&agenda.id) } else { default_on(agenda, self.hours, &self.out) },
                    kept: self.kept.contains(&agenda.id),
                    place: kept.get(&agenda.id).cloned(),
                });
            }
        }
        let until = if self.chosen(set_alone) {
            self.over.as_ref().and_then(|o| o.until).and_then(|until| jiff::Timestamp::from_second(until).ok()).map(|t| sioul_core::quiet::until_text(tr(), &t.to_zoned(self.zoned.time_zone().clone()), &self.zoned)).unwrap_or_default()
        } else {
            String::new()
        };
        // The sets (part 4): each, whether the time brings it now, whether it is what shows.
        let on: std::collections::BTreeSet<&str> = groups.iter().flat_map(|g| g.agendas.iter()).filter(|a| a.on).map(|a| a.id.as_str()).collect();
        let sets = self
            .sets
            .iter()
            .map(|(name, set)| {
                let listed: std::collections::BTreeSet<&str> = set.agendas.iter().map(String::as_str).filter(|id| groups.iter().any(|g| g.agendas.iter().any(|a| a.id == *id))).collect();
                // A time brings a set in the calm views alone: never said in a full view, where the hours hide nothing.
                SetShown { name: name.clone(), agendas: set.agendas.clone(), times: set.times.clone(), by_time: !full && self.by_time.as_deref() == Some(name.as_str()), showing: !listed.is_empty() && listed == on }
            })
            .collect();
        FilterShown { chosen: self.chosen(set_alone), until, groups, sets }
    }
}

/// A named set of agendas, as the filter's list shows it.
#[derive(Debug, Clone, Serialize)]
struct SetShown {
    name: String,
    agendas: Vec<String>,
    times: Vec<String>,
    /// Sioul's own time brings it now.
    by_time: bool,
    /// What shows now is the set, no more, no less.
    showing: bool,
}

/// The agenda filter as its list shows it (`FilterNow::shown`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct FilterShown {
    /// Your word holds now: "As the hours say" gives the hours back.
    chosen: bool,
    /// When the hours decide again, in words ("17:00", "tomorrow at 09:00"); "" without an end.
    #[serde(skip_serializing_if = "String::is_empty")]
    until: String,
    groups: Vec<GroupShown>,
    /// The named sets of agendas (part 4).
    sets: Vec<SetShown>,
}

#[derive(Debug, Clone, Serialize)]
struct GroupShown {
    /// "yours:", "child:léa": whose, and whose name.
    key: String,
    title: String,
    agendas: Vec<AgendaShown>,
}

#[derive(Debug, Clone, Serialize)]
struct AgendaShown {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    colour: Option<String>,
    /// Shown now.
    on: bool,
    /// What it does unless your word holds: kept hidden, else the hours'.
    usual: bool,
    /// Kept hidden on this device, for good.
    #[serde(skip_serializing_if = "is_false")]
    kept: bool,
    /// Where it is kept: this device only, or a server (`vdir::Kept`, PlaceMark.qml).
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<sioul_core::vdir::Kept>,
}

/// One turn of the agenda filter pressed: the agendas (their places), on or
/// off, from a full list (`turn_by_hand`) or the calm one (`turn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Turned {
    pub(crate) ids: Vec<String>,
    pub(crate) on: bool,
    pub(crate) by_hand: bool,
}

/// A turn of the agenda filter, as the window asks it (15 December 2026: a
/// turn took seconds on a phone, noticeably long on a computer): queued, and
/// written by the filter's writer thread in the order pressed, never on the
/// window's thread (`agenda_turn_job`); the page has drawn it already from
/// what it holds (AgendaFilter.qml). Once written, every view follows (the
/// agenda's days, the task views, each its own job); a write that fails is
/// said on the status line.
pub(crate) fn turn_later(qt: &QtThread, shared: &Arc<Shared>, turned: Turned) {
    queue_turn(shared, turned);
    let qt = qt.clone();
    crate::backend::coalesced(shared, "agenda-turns", |s| &s.agenda_turn_job, move |shared| {
        let problem = write_turns(shared);
        if !problem.is_empty() {
            crate::backend::tell(&qt, shared, problem);
        }
        show_agenda(&qt, shared);
        work::show_work(&qt, shared);
    });
}

/// A turn queued for the filter's writer: memory alone, no file read or written.
pub(crate) fn queue_turn(shared: &Shared, turned: Turned) {
    if let Ok(mut turns) = shared.agenda_turns.lock() {
        turns.push(turned);
    }
}

/// The turns queued so far, each written in its order (`turn`, `turn_by_hand`):
/// what went wrong last, else "".
pub(crate) fn write_turns(shared: &Shared) -> String {
    let turns: Vec<Turned> = shared.agenda_turns.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default();
    let mut problem = String::new();
    for turned in turns {
        let said = if turned.by_hand { turn_by_hand(&turned.ids, turned.on) } else { turn(&turned.ids, turned.on) };
        if !said.is_empty() {
            problem = said;
        }
    }
    problem
}

/// Agendas turned on or off by hand (`ids`, their places): your word until
/// work's hours change (`agendas::turned`), kept in Show's file under its
/// lock. Returns what went wrong, else "".
pub(crate) fn turn(ids: &[String], on: bool) -> String {
    write_filter(|now| sioul_core::agendas::turned(now.over.as_ref(), &now.agendas, ids, on, now.hours, &now.out, now.now))
}

/// Agendas turned on or off from a full list (`agendas::turned_by_hand`):
/// your word against "shown unless kept hidden", the hours aside.
pub(crate) fn turn_by_hand(ids: &[String], on: bool) -> String {
    write_filter(|now| sioul_core::agendas::turned_by_hand(now.over.as_ref(), &now.agendas, ids, on, now.hours, &now.kept, now.now))
}

/// A set chosen by hand (part 4): its agendas shown, every other left out,
/// as your word against the hours at the press, as always, and the set kept
/// so that the Agenda's full views show it alone too (`agendas::set_chosen`);
/// holding until work's hours change. Returns what went wrong, else "".
pub(crate) fn use_set(name: &str) -> String {
    write_filter(|now| {
        let Some(set) = now.sets.get(name) else { return now.over.clone() };
        sioul_core::agendas::set_chosen(now.over.as_ref(), &now.agendas, &set.agendas, now.hours, &now.out, now.now)
    })
}

/// A set kept under its name: the agendas given, the times that bring it
/// (`agendas::set_set`); `agendas` none takes it out. Returns what went wrong, else "".
pub(crate) fn keep_set(name: &str, agendas: Option<Vec<String>>, times: Vec<String>) -> String {
    let set = agendas.map(|agendas| sioul_core::agendas::Set { agendas, times });
    sioul_core::agendas::set_set(&crate::backend::config_path(), name, set.as_ref()).err().unwrap_or_default()
}

/// "As the hours say": your word on the filter taken back.
pub(crate) fn as_the_hours_say() -> String {
    write_filter(|_| None)
}

fn write_filter(change: impl FnOnce(&FilterNow) -> Option<sioul_core::agendas::Override>) -> String {
    sioul_core::filelock::with_lock_said(&view_path(), || {
        let mut view = read_view();
        let now = filter_now_with(&view);
        let filter = change(&now);
        if filter == view.filter {
            return String::new();
        }
        view.filter = filter;
        write_view(&view).map_or_else(|_| tr().text("agenda-show-not-saved", None), |()| String::new())
    })
}

/// Agenda ⚙'s two blocks, as JSON (several agendas): each agenda (calendars
/// and task lists) with what it is, what was said of it and what may be
/// chosen; then the matrix of conflicts between the agendas that take
/// events, each pair with whether its box is ticked and what it shows
/// unsaid. Read when the panel opens, from what this device knows alone
/// (the collections, their sync states and the configuration): nothing is
/// asked of a server here (26 November 2026); who sees each one comes after,
/// into its row (`servers::sharing`), its last answer here shown meanwhile.
/// `said`: by account, what its last sync said went wrong (`busytime::DavSaid`).
/// `hidden`: the persons whose Delete waits for Undo's seconds, left out of its choosers (review 62 R62-10).
/// `contacts`: the cards as last read, for the card an agenda's address is written in.
pub(crate) fn setup(said: &std::collections::BTreeMap<String, crate::busytime::DavSaid>, hidden: &std::collections::BTreeSet<String>, contacts: &[sioul_core::contacts::Contact]) -> String {
    let config = load_config();
    let agendas = sioul_core::agendas::all(&config);
    let matrix = sioul_core::agendas::Matrix::of(&config, &agendas);
    let collections = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars);
    let kept = kept_hidden();
    // The calendars and lists holding an item that did not reach its server: their "Synced" leads to its line.
    let refused: std::collections::BTreeSet<String> = sioul_core::refused::Log::load(&sioul_sync::unsent::log_path()).entries.iter().filter(|e| e.place == sioul_core::refused::Place::Calendars).map(|e| format!("{}/{}", e.account, e.collection)).collect();
    let addresses = if contacts.iter().any(|c| !c.busy_urls.is_empty() || !c.calendar_urls.is_empty()) { sioul_core::agendas::addresses(&collections, &config) } else { Default::default() };
    let persons = sioul_core::persons::Persons::cached();
    // Yours first, then each person's, then those a program makes.
    let mut sorted: Vec<&sioul_core::agendas::Agenda> = agendas.iter().collect();
    sorted.sort_by_key(|a| (if a.mirror { 3 } else { owner_rank(a) }, if a.whose.a_person() { a.person.to_lowercase() } else { String::new() }));
    let rows: Vec<serde_json::Value> = sorted
        .iter()
        .map(|a| {
            let collection = collections.iter().find(|c| sioul_core::agendas::place(c) == a.id);
            let place = collection.map(|c| c.place_said(&config, tr())).unwrap_or_else(|| tr().text("collection-here", None));
            let subscription = crate::subscriptions::row(&config, &a.id);
            let synced = collection.map(|c| crate::busytime::synced(c, said, &subscription)).unwrap_or_default();
            let mut row = serde_json::json!({
                "id": a.id,
                "name": a.name,
                "colour": a.colour,
                "place": place,
                // Its icon: this device only, or a server (PlaceMark.qml, 28 November 2026).
                "kept": collection.map(|c| c.kept(&config, tr())),
                // Where it comes from, in sentences: its account and server, Sioul's own, an account
                // no longer set up; the extensions that fill it (`servers::origin`, 10 December 2026).
                "origin": collection.map(|c| crate::servers::origin(&config, c)).unwrap_or_default(),
                "events": a.events,
                "tasks": a.tasks,
                // A list of tasks alone, as its server declares it: Tasks ⚙ ▸ Task lists shows it, never Agenda ⚙.
                "list": collection.map_or(a.tasks && !a.events, |c| c.takes("VTODO") && !c.takes("VEVENT")),
                // Its tasks in your plan, unless you keep them out (review R7).
                "in_plan": a.in_plan,
                // Its events in What comes, unless left out of it (`agendas::Said::what_comes`).
                "in_what_comes": a.in_what_comes,
                "whose": a.whose.id(),
                "person": a.person,
                // Whose it is as its menu says it (`together::choose_owner`), where that comes from,
                // and the contact card its address is written in.
                "owner": owner_word(a),
                "owner_from": a.owner_from,
                "card": sioul_core::together::card_naming(addresses.get(&a.id).map(String::as_str), contacts, &persons).map(|c| serde_json::json!({ "uid": c.uid, "name": c.name, "key": c.key })),
                // Whose it is, and a child's other parent, as persons (docs/persons.md): their ids, "" none.
                "person_id": a.person_id,
                "parent_person": a.parent_person,
                "area": a.area.id(),
                "reaches": a.reaches.id(),
                "access": a.access.id(),
                "server_read_only": a.server_read_only,
                "for_work": a.for_work(),
                "said": a.said,
                // Kept hidden on this device, for good ("Keep hidden", "Show again").
                "kept_hidden": kept.contains(&a.id),
                // A child's: the other parent, how they answer, who usually takes each kind (part 3).
                "parent": a.parent,
                "parent_address": a.parent_address,
                "parent_answers": a.parent_answers.id(),
                "standing": a.standing.iter().map(|(k, w)| (k.id().to_string(), w.id().to_string())).collect::<std::collections::BTreeMap<_, _>>(),
                // For availability: what its events say shown (part 4).
                "titles": a.titles,
                // Its server, and whether it is yours to rename and remove (part 5).
                // None for a calendar subscribed by its address: no server to rename it on, nothing shared from here.
                "server": if a.account == sioul_core::vdir::SUBSCRIBED { serde_json::Value::Null } else { collections.iter().find(|c| sioul_core::agendas::place(c) == a.id).map(|c| crate::servers::line_of(&config, c, a)).unwrap_or_default() },
                // A calendar subscribed by its address: its address, what it holds, its line on this device; null for another.
                "subscription": subscription,
                // "Counts as busy time" (`agendas::busy_time`, `busytime`): its value, where it comes
                // from, whether its server keeps it, whether the switch may change it, and what to say.
                "busy_time": {
                    "counts": a.busy_time.counts,
                    "from": a.busy_time.from,
                    "server": a.busy_time.server_keeps,
                    "pending": a.busy_time.pending,
                    "changeable": a.busy_time.changeable() && a.events && !a.mirror,
                    "differs": a.busy_time.differs,
                    "short": crate::busytime::short(a),
                    "line": crate::busytime::line(a),
                },
                // When it was last synced, from this device's own knowledge, in one form for every agenda;
                // its sentence; warm when its last sync or reading went wrong.
                "synced": synced.short,
                "synced_full": synced.full,
                "synced_warn": synced.warn,
                // Its items that did not reach its server: "Which item…" opens their lines (RefusedLog.qml).
                "refused": collection.is_some_and(|c| refused.contains(&format!("{}/{}", c.account, c.id))),
                // Who sees it, as its server last answered on this device (none yet: null); asked again once the page shows.
                "shared_with": crate::servers::last_sharing(&a.id),
                // A calendar of busy blocks Sioul keeps for your availability (Agenda ⚙ ▸ Your availability), and for which.
                "mirror": a.mirror,
                "kept_for": if a.mirror { config.agenda.availabilities.iter().find(|x| x.mirrors.iter().any(|m| format!("{}/{}", m.account, m.calendar) == a.id)).map(|x| x.name.clone()).unwrap_or_default() } else { String::new() },
            });
            // It names the people you care for (`agendas::Said::care`), and whether a server holds it
            // (apart: the macro above takes no more fields).
            row["care"] = serde_json::json!(a.care);
            row["care_on_server"] = serde_json::json!(a.account != sioul_core::vdir::LOCAL && a.account != sioul_core::vdir::SUBSCRIBED);
            row
        })
        .collect();
    // Children's events (part 3): the kinds, where your stand-ins of each go, the follow-ups.
    let kinds: Vec<serde_json::Value> = sioul_core::holders::Kind::ALL
        .iter()
        .map(|k| serde_json::json!({ "id": k.id(), "label": tr().text(&format!("holder-kind-{}", k.id()), None), "stand_in": config.agenda.stand_ins.get(k.id()).cloned().unwrap_or_default(), "months": config.agenda.rhythm(*k).unwrap_or(0), "usual_months": k.rhythm().unwrap_or(0) }))
        .collect();
    let yours: Vec<serde_json::Value> = agendas.iter().filter(|a| a.whose == sioul_core::agendas::Whose::Yours && a.events && !a.read_only() && !a.mirror).map(|a| serde_json::json!({ "id": a.id, "name": a.name, "for_work": a.for_work() })).collect();
    let children = serde_json::json!({ "kinds": kinds, "yours": yours, "follow_ups": config.agenda.follow_ups(), "any": agendas.iter().any(|a| a.whose == sioul_core::agendas::Whose::Child) });
    // A calendar of busy blocks Sioul keeps is compared with nothing: it is out of the matrix.
    let events: Vec<&sioul_core::agendas::Agenda> = agendas.iter().filter(|a| a.events && !a.mirror).collect();
    let mut pairs = Vec::new();
    for (i, a) in events.iter().enumerate() {
        for b in &events[i..] {
            pairs.push(serde_json::json!({ "a": a.id, "b": b.id, "ticked": matrix.ticked(&a.id, &b.id), "usual": matrix.usual(&a.id, &b.id) }));
        }
    }
    json(&serde_json::json!({ "agendas": rows, "pairs": pairs, "children": children, "accounts": crate::servers::accounts(&config), "persons": crate::persons::agenda_choices(&crate::persons::store(), hidden) }))
}

/// The order of an agenda's owner in Agenda ⚙: yours, a person's, a program's.
fn owner_rank(agenda: &sioul_core::agendas::Agenda) -> u8 {
    match agenda.whose {
        sioul_core::agendas::Whose::Yours => 0,
        w if w.a_person() => 1,
        _ => 2,
    }
}

/// Whose an agenda is as « À qui il est » ticks it: « me », « program », one
/// of your people's address, « contact » for someone who is none of them, ""
/// while nothing is said (its server's word shows).
fn owner_word(agenda: &sioul_core::agendas::Agenda) -> String {
    use sioul_core::agendas::{OwnerFrom, Whose};
    match agenda.whose {
        _ if agenda.owner_from != OwnerFrom::Said => String::new(),
        Whose::Yours => "me".into(),
        Whose::Shared => "program".into(),
        _ if agenda.person_id.is_empty() => "contact".into(),
        _ => sioul_core::persons::uri(&agenda.person_id),
    }
}

/// One field of an agenda's settings written (`agendas::set_field`); "" takes
/// it back to the default. Whose it is and the name it gives find its person,
/// or make them (`persons::tie_role`). Returns what went wrong, else "".
pub(crate) fn set_field(id: &str, field: &str, value: &str) -> String {
    if let Err(e) = sioul_core::agendas::set_field(&crate::backend::config_path(), id, field, value) {
        return e;
    }
    // Whose it is, or the name it gives: its person found, or made (docs/persons.md).
    if matches!(field, "whose" | "name" | "parent") { crate::persons::tie_role(id) } else { String::new() }
}

/// A pair of the matrix ticked or not: your word, or none when the box is
/// back to what it shows unsaid. Returns what went wrong, else "".
pub(crate) fn set_compared(a: &str, b: &str, ticked: bool) -> String {
    let config = load_config();
    let matrix = sioul_core::agendas::Matrix::of(&config, &sioul_core::agendas::all(&config));
    sioul_core::agendas::set_warns(&crate::backend::config_path(), a, b, matrix.word_for(a, b, ticked)).err().unwrap_or_default()
}

/// The order of an agenda's lane in the Day and the Week (`timeline::lanes`):
/// yours first, then each child's, another parent's, partners', shared ones;
/// Sioul's own things (steps, meals) with yours, before your calendars.
fn lane_of(agendas: &[sioul_core::agendas::Agenda]) -> impl Fn(&timeline::Item) -> (u32, String) + '_ {
    move |item: &timeline::Item| match &item.source {
        timeline::Source::Calendar { collection, .. } => {
            let rank = agendas.iter().find(|a| a.id == *collection).map_or(0, |a| sioul_core::agendas::Whose::ALL.iter().position(|w| *w == a.whose).unwrap_or(0));
            (u32::try_from(rank).unwrap_or(0), collection.clone())
        }
        _ => (0, String::new()),
    }
}

/// Midnight of `date` where you are, Unix seconds.
fn midnight(date: jiff::civil::Date, zone: &TimeZone) -> i64 {
    timeline::midnight(date, zone)
}

/// The calendars' occurrences from `from` to `to` (Unix seconds): the plan's
/// one read where it reaches and nothing was written since it was read
/// (`work::PlanShown::current`), read here elsewhere; each occurrence once, in
/// the order `agenda::occurrences` gives them.
fn read_between(from: i64, to: i64, zone: &TimeZone) -> Vec<Occurrence> {
    read_between_with(from, to, zone, work::plan_shown().filter(|s| s.current()).as_deref())
}

/// `read_between`, the plan found current handed over (`current`: asked once
/// by the making that reads, each ask looking at every calendar's folder).
fn read_between_with(from: i64, to: i64, zone: &TimeZone, current: Option<&work::PlanShown>) -> Vec<Occurrence> {
    let today = sioul_core::zone::now().date();
    let Some(plan) = current.filter(|s| s.made_on == today) else {
        return agenda::occurrences(from, to);
    };
    let (reach_from, reach_to) = (midnight(today, zone), midnight(today, zone) + sioul_core::plan::HORIZON_DAYS * 86_400);
    let mut all: Vec<Occurrence> = plan.read().iter().filter(|o| o.end > from && o.start < to).cloned().collect();
    if from < reach_from {
        all.extend(agenda::occurrences(from, reach_from.min(to)));
    }
    if to > reach_to {
        all.extend(agenda::occurrences(reach_to.max(from), to));
    }
    // One read's edge and the other's: an event over both, once.
    let mut seen = std::collections::BTreeSet::new();
    all.retain(|o| seen.insert((o.key.clone(), o.start)));
    all.sort_by(|a, b| (a.start, !a.all_day, &a.summary).cmp(&(b.start, !b.all_day, &b.summary)));
    all
}

/// What the window's agenda shows from `from` to `to` (Unix seconds), the
/// phone's alike: the calendars' events (`read_between`), those whose
/// deletion waits ("Undo") aside, a task's time block marked as the task it
/// is, with its list (`agenda::mark_tasks`).
pub(crate) fn occurrences_between(from: i64, to: i64, removed: &std::collections::BTreeSet<std::path::PathBuf>, skipped: &std::collections::BTreeSet<(std::path::PathBuf, i64)>, tasks: &[sioul_core::tasks::Task]) -> Vec<Occurrence> {
    occurrences_between_with(from, to, removed, skipped, tasks, work::plan_shown().filter(|s| s.current()).as_deref())
}

/// `occurrences_between`, the plan found current handed over (`read_between_with`).
/// Every agenda's events between two instants, as the views read them,
/// before any filter (« Trouver un moment… », `together::find_view`).
pub(crate) fn every_event_between(shared: &Shared, from: i64, to: i64) -> Vec<Occurrence> {
    let (removed, skipped) = mail::hidden_pim(shared);
    occurrences_between_with(from, to, &removed, &skipped, &tasks_known(shared), None)
}

fn occurrences_between_with(from: i64, to: i64, removed: &std::collections::BTreeSet<std::path::PathBuf>, skipped: &std::collections::BTreeSet<(std::path::PathBuf, i64)>, tasks: &[sioul_core::tasks::Task], current: Option<&work::PlanShown>) -> Vec<Occurrence> {
    let mut items = pim::without_waiting(read_between_with(from, to, &sioul_core::zone::current(), current), removed, skipped);
    agenda::mark_tasks(&mut items, tasks);
    items
}

/// The tasks a time block is marked with: the plan's while nothing was written
/// since it was read (a task renamed or moved since shows as it is now:
/// review of 1880bce, later 4), else those last read, else the tasks alone,
/// read now: never everything (`Loaded::read`), which may write the mail's
/// index (review of 1880bce, L9).
fn tasks_known(shared: &Shared) -> Vec<sioul_core::tasks::Task> {
    tasks_known_with(shared, work::plan_shown().filter(|p| p.current()).as_deref())
}

/// `tasks_known`, the plan found current handed over (`read_between_with`).
fn tasks_known_with(shared: &Shared, current: Option<&work::PlanShown>) -> Vec<sioul_core::tasks::Task> {
    if let Some(plan) = current {
        return plan.loaded().tasks.clone();
    }
    if work::plan_shown().is_none()
        && let Some(loaded) = shared.loaded.lock().ok().and_then(|l| l.clone())
    {
        return loaded.tasks.clone();
    }
    tasks_read_at(timeline::Stamp::now()).as_ref().clone()
}

/// The tasks read from disk while the plan is older than a write, kept for
/// that write (`timeline::Stamp`, taken before the read): read once until the
/// next write, never at each agenda run before the re-plan (review of
/// 3a2fbd4, later 15).
fn tasks_read_at(stamp: timeline::Stamp) -> Arc<Vec<sioul_core::tasks::Task>> {
    static READ: std::sync::Mutex<TasksRead> = std::sync::Mutex::new(None);
    tasks_read_in(&READ, stamp)
}

/// The tasks last read from disk, with the stamp they were read at.
type TasksRead = Option<(timeline::Stamp, Arc<Vec<sioul_core::tasks::Task>>)>;

fn tasks_read_in(read: &std::sync::Mutex<TasksRead>, stamp: timeline::Stamp) -> Arc<Vec<sioul_core::tasks::Task>> {
    let mut kept = read.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, tasks)) = kept.as_ref()
        && *at == stamp
    {
        return Arc::clone(tasks);
    }
    #[cfg(test)]
    TASK_READS.with(|n| n.set(n.get() + 1));
    let tasks = Arc::new(sioul_core::tasks::all(&sioul_core::zone::current()));
    *kept = Some((stamp, Arc::clone(&tasks)));
    tasks
}

#[cfg(test)]
thread_local! {
    /// The tasks read from disk on this thread (`tasks_read_at`).
    static TASK_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The overlaps of the next two weeks (`pim::overlaps_of`), what waits for
/// Undo left out: the Porch's, made at every run whether the agenda page has
/// asked or not (review of 1880bce, M2).
fn overlaps_now(shared: &Shared) -> String {
    let zone = sioul_core::zone::current();
    let reach = midnight(sioul_core::zone::now().date(), &zone);
    let (removed, skipped) = mail::hidden_pim(shared);
    pim::overlaps_of(&shared.hours, &pim::without_waiting(read_between(reach, reach + 14 * 86_400, &zone), &removed, &skipped))
}

/// The days the page asks for (`pim::PimState`: from, how many, what comes
/// only), as JSON, and how long their read of the calendars took.
fn made(shared: &Shared) -> (String, std::time::Duration) {
    let state = shared.pim.lock().map(|s| s.clone()).unwrap_or_default();
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let today = now.date();
    let from = midnight(state.from, &zone);
    let mut to = from + state.days * 86_400 + 3_600;
    let (removed, skipped) = mail::hidden_pim(shared);
    let stamp = now.timestamp().as_second();
    // The plan last made, and whether nothing was written since it read the calendars: asked
    // once for this whole making and handed over (each ask looks at every calendar's folder).
    let plan_last = work::plan_shown();
    let current = plan_last.clone().filter(|p| p.current());
    // A task's time block shows as the task it is, with its list (`agenda::mark_tasks`).
    let tasks = tasks_known_with(shared, current.as_deref());
    let started = std::time::Instant::now();
    // The Day and the Week draw every kind, the day before's night too (its morning); the
    // Month its dates and appointments; What comes today in full and what differs (§4.7).
    let mode = Mode::of(state.days, state.comes);
    let drawn = mode == Mode::Drawn;
    // The areas whose tasks' steps the Day and the Week draw: every one unless you said otherwise.
    let steps_ticked = if drawn { step_areas() } else { sioul_core::areas::Area::ALL };
    let read_from = if drawn { from - 86_400 } else { from };
    // Today drawn: tomorrow read with it, for the head line (one read of the calendars).
    let after_tomorrow = today.tomorrow().and_then(|d| d.tomorrow()).map_or(to, |d| midnight(d, &zone));
    let today_start = midnight(today, &zone);
    if drawn && today_start >= from && today_start < to {
        to = to.max(after_tomorrow);
    }
    // What comes reads on a year past its days, in the same read, for the next event (`next`).
    let read_to = if mode == Mode::Comes { to + COMES_LOOK_DAYS * 86_400 } else { to };
    // The view's one state, shared with « Liste » (`thingsearch::agenda_list`): the grids draw
    // the events it keeps; What comes, a door, never follows it.
    let grid_filter = GridFilter::of(shared);
    // Whether « Liste »'s state left an event of the days shown out: the tag tinted then, and only
    // then (review-3 T6), cancelled events left out at rest included (decided on 22 December 2026:
    // one may need to call back whoever made a cancelled appointment, so one press leads to them).
    let mut hidden = false;
    let read_all = occurrences_between_with(read_from, read_to, &removed, &skipped, &tasks, current.as_deref());
    // « Temps libre commun » (the Day and the Week): every agenda's events, before the agendas'
    // filter or the search take any out; the people ticked on this device (`together::made`).
    // Their cards from the reading already made (the plan's, or the pages'): this job never
    // reads everything itself, which writes the mail's index (review of 1880bce, L9); before
    // any reading, the layer waits for the plan, which shows the agenda again.
    let (together, layers) = if drawn {
        let view = read_view();
        crate::together::made(&read_all, (from, to), &view.together, &view.together_colours, &crate::work::loaded_known(shared).unwrap_or_default(), stamp)
    } else {
        (Vec::new(), Vec::new())
    };
    let (occurrences, beyond): (Vec<Occurrence>, Vec<Occurrence>) = read_all
        .into_iter()
        .filter(|o| {
            mode == Mode::Comes || {
                let kept = grid_filter.keeps(o);
                hidden |= !kept && on_days_shown(o, from, to);
                kept
            }
        })
        // What comes: an event over is the past, shown only when you go back to it.
        .filter(|o| !state.upcoming || o.end.max(o.start) > stamp)
        // The grids' search (Jour, Semaine, Mois): the events holding every word; What comes is a door, never searched.
        .filter(|o| mode == Mode::Comes || words_found(&state.words, o))
        .partition(|o| o.start < to);
    let found_none = mode != Mode::Comes && !state.words.trim().is_empty() && occurrences.is_empty();
    let narrowed = mode != Mode::Comes && hidden;
    // The days asked end at this midnight: what starts from it on is past them.
    let days_end = state.from.checked_add(jiff::Span::new().days(state.days)).map_or(to, |d| midnight(d, &zone));
    let mut dated_next: Option<jiff::civil::Date> = None;
    let read = started.elapsed();
    // An errand's block and steps are health's (`errand_in`, decision 7).
    let errand = errand_in(&tasks);
    // A calendar of holidays that counts as your days off: its whole days are
    // drawn as days off (`timeline::days_off`), never twice.
    let counted = sioul_core::subscribed::counted_folders(&load_config());
    // Within the years its days are read for (`subscribed::HOLIDAYS_FROM`), else shown as the event it is (F25).
    let year_of = |year: i16| jiff::civil::Date::new(year, 1, 1).ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(0, |z| z.timestamp().as_second());
    let read_for = year_of(sioul_core::subscribed::HOLIDAYS_FROM)..year_of(sioul_core::subscribed::HOLIDAYS_UNTIL);
    let shown: Vec<Occurrence> = occurrences.iter().filter(|o| !(o.all_day && read_for.contains(&o.start) && counted.iter().any(|f| std::path::Path::new(&o.key).starts_with(f)))).cloned().collect();
    let mut items = agenda::items(&shown, &zone, &errand);
    // Legs as events of their own when Show says so (D25); else quiet lines in their appointment's lead.
    if read_view().legs {
        for item in items.iter_mut().filter(|i| i.kind == timeline::Kind::Leg) {
            item.kind = timeline::Kind::Event;
            item.owner.clear();
        }
    }
    // Each appointment's line, part F's agenda half: "Leave at 13:05 · Next: …".
    let preparing = appointment_lines(&mut items, &occurrences, &tasks, &zone);
    let mut doses_note = String::new();
    let plan = plan_last.filter(|p| p.made_on == today);
    // Whether nothing was written since the plan read the calendars: asked once above.
    let plan_current = plan.is_some() && current.is_some();
    let mut health_read = None;
    // Health switched off: no dose drawn, no prescription's date (the owner's decisions 2 and 11;
    // review 16 R16-6). Meals, naps and nights stay.
    let health_on = crate::health::health_on();
    if mode == Mode::Comes {
        // What comes is for events (the person's word of 15 December 2026): the plan's steps are the
        // Tasks page's and the Day's, never listed here (`timeline::of_a_task`).
        let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
        let days = plan.as_ref().filter(|_| plan_current).map_or_else(|| sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path()), |p| p.settings().needs_days.clone());
        let shifts_today = plan.as_ref().filter(|_| plan_current).map(|p| p.settings().shifts.clone());
        items.extend(needs_items(&needs, &days, shifts_today.as_ref(), &occurrences, state.from, state.days, &now));
        // Each take tied to a meal at its meal's time (`health::with_meals`).
        let health = sioul_core::health::Health::read(&sioul_core::health::Health::default_path()).map(crate::health::with_meals);
        match &health {
            Ok(health) if health_on => items.extend(dose_items(health, state.from, state.days, &now)),
            Err(_) if health_on => doses_note = tr().text("agenda-doses-unread", None),
            _ => {}
        }
        health_read = Some((health, needs, days));
    }
    if matches!(mode, Mode::Month | Mode::Comes) {
        // The Month's dates too: a prescription's, by its kind (a pure read of the health file).
        let month_health = (mode == Mode::Month).then(|| sioul_core::health::Health::read(&sioul_core::health::Health::default_path()).ok().map(crate::health::with_meals)).flatten();
        let health = health_read.as_ref().and_then(|(h, _, _)| h.as_ref().ok()).or(month_health.as_ref()).filter(|_| health_on);
        items.extend(timeline::days_off(&sioul_core::vacations::DaysOff::of(&load_config())));
        items.extend(crate::dated::items(&tasks, &occurrences, health, state.from, state.days, &now, &errand));
        let open = |uid: &str| tasks.iter().any(|t| t.uid == uid && t.status.is_open());
        items = timeline::merge(items, stamp, &open);
        // What comes and the Month are for events, never tasks, whoever they are assigned to
        // (the person's word of 15 December 2026): a task's date asked, its time block, a step and a task
        // done stay in Tasks and in the Day and the Week; what prepares an event is said under it.
        // Show's « Tasks with a date » brings the person's own dates asked back, and nothing else
        // (`dated::of_tasks` gives none of another's, nor of a task closed).
        let dated_tasks = read_view().dated_tasks;
        items.retain(|item| !timeline::of_a_task(item) || (dated_tasks && timeline::a_task_s_date(item)));
    }
    if drawn {
        if let Some(plan) = &plan {
            // An errand's steps and its task done are health too, as its block is.
            items.extend(laid_items(plan, &occurrences, state.from, state.days, &now).into_iter().map(|mut item| {
                if errand(&item.owner) {
                    item.privacy = timeline::Privacy::Health;
                    item.address.clear();
                }
                item
            }));
        }
        let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
        let days = plan.as_ref().filter(|_| plan_current).map_or_else(|| sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path()), |p| p.settings().needs_days.clone());
        let shifts_today = plan.as_ref().filter(|_| plan_current).map(|p| p.settings().shifts.clone());
        items.extend(needs_items(&needs, &days, shifts_today.as_ref(), &occurrences, state.from, state.days, &now));
        // The times for you, each day's own as it has them (docs/areas.md, "Time for you").
        items.extend(for_you_items(&load_config().for_you, &sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path()).for_you, state.from, state.days, &now));
        // Each take tied to a meal at its meal's time (`health::with_meals`).
        let health = sioul_core::health::Health::read(&sioul_core::health::Health::default_path()).map(crate::health::with_meals);
        match &health {
            Ok(health) if health_on => items.extend(dose_items(health, state.from, state.days, &now)),
            Err(_) if health_on => doses_note = tr().text("agenda-doses-unread", None),
            _ => {}
        }
        items.extend(timeline::days_off(&sioul_core::vacations::DaysOff::of(&load_config())));
        // The dates asked of you on their days, today and after (the unified agenda, part 4),
        // and the next one past them.
        let (dated, next) = crate::dated::items_and_next(&tasks, &occurrences, health.as_ref().ok().filter(|_| health_on), state.from, state.days, &now, &errand);
        items.extend(dated);
        dated_next = next;
        // A task once a day: a block that holds its step gives way to it (`timeline::merge`).
        let open = |uid: &str| tasks.iter().any(|t| t.uid == uid && t.status.is_open());
        items = timeline::merge(items, stamp, &open);
        // The steps' filter: a task's step, its time block and its done mark drawn only while its
        // area, as the plan reads it, is ticked; nothing stands in for what it leaves out.
        if steps_ticked != sioul_core::areas::Area::ALL {
            let areas = plan.as_ref().map_or_else(|| sioul_core::areas::TaskAreas::of_config(&load_config(), &[]), |p| p.settings().areas.clone());
            items.retain(|item| !step_left_out(item, &tasks, &areas, steps_ticked));
        }
        // Tasks done or given up are not drawn (the person's word of 15 December 2026: a
        // dozen ticks of one afternoon, drawn over one another, could not be read): neither
        // their done mark nor a time block left to a task closed. Tasks ▸ Now's "Done this
        // week" and Search's "Done" keep them; appointments over stay as they are.
        items.retain(|item| !closed_task_drawn(item, &tasks));
    }
    named(&mut items, &tasks);
    // The agenda filter (several agendas): in What comes, the calm tab, what the
    // hours admit unless you said otherwise until work's hours change; in the
    // Day, the Week and the Month, full views, your word alone, never the hours
    // (`FilterNow::hidden_by_hand`), as the Tasks page's list, board and Gantt.
    // What it leaves out takes no lane, no bar and no column: it is not among the days.
    let filter = filter_now();
    let by_hand = mode != Mode::Comes;
    let filtered = if by_hand { filter.hidden_in_agenda_full() } else { filter.hidden() };
    let left_out = |source: &timeline::Source| matches!(source, timeline::Source::Calendar { collection, .. } if filtered.contains(collection));
    // Where the plan's steps are drawn (the Day, the Week, What comes), a list
    // the filter leaves out takes its tasks' steps, time blocks and tasks done
    // with it (28 November 2026), as the steps' filter by area does.
    let steps_drawn = drawn || mode == Mode::Comes;
    if steps_drawn && !filtered.is_empty() {
        items.retain(|item| !list_left_out(item, &tasks, &filtered));
    }
    // What comes' next day past its days: its next event the filter shows, or its next date asked.
    let next = if mode == Mode::Comes {
        // A task's time block is no event of What comes: never its next day either.
        let event = occurrences.iter().chain(&beyond).filter(|o| o.start >= days_end && o.task.is_empty() && !filtered.contains(&timeline::collection_of(&o.key))).map(|o| o.start).min();
        let event = event.and_then(|s| jiff::Timestamp::from_second(s).ok()).map(|t| t.to_zoned(zone.clone()).date());
        [event, dated_next].into_iter().flatten().min().map(|d| d.to_string()).unwrap_or_default()
    } else {
        String::new()
    };
    // Events over several days, drawn once (`ongoing::spans`): a list writes each
    // once and draws its line; a grid draws its bars. `timeline::days` lays out
    // the rest, as it is: What comes without any of them, the grids without
    // their bars (an evening past midnight keeps its hours there).
    let spans = sioul_core::ongoing::spans(&items, state.from, state.days, &zone, tr(), &|item| left_out(&item.source));
    let laid: Vec<timeline::Item> = items.iter().filter(|item| !left_out(&item.source)).filter(|item| if mode == Mode::Comes { !spans.spanning(&item.id) } else { !spans.bar(&item.id) }).cloned().collect();
    let mut days = timeline::days(&laid, state.from, state.days, today, &zone, tr());
    timeline::set_hours(&mut days, &load_config().week_hours(), &zone);
    let (frame, head) = if drawn { dressed(&mut days, &items, plan.as_deref(), &occurrences, (read_from, to), &tasks, &filtered, &now) } else { (None, Vec::new()) };
    // The Day and the Week: overlapping agendas side by side in lanes, yours first;
    // conflicts joined by a thin bracket (one person in two places, §5.3 of the research).
    let mut brackets: Vec<Vec<Bracket>> = days.iter().map(|_| Vec::new()).collect();
    if drawn {
        let lane = lane_of(&filter.agendas);
        let found = pim::conflicts_among(&occurrences);
        for (day, kept) in days.iter_mut().zip(brackets.iter_mut()) {
            timeline::lanes(&mut day.timed, &lane);
            let id_of = |o: &Occurrence| day.timed.iter().find(|p| matches!(&p.item.source, timeline::Source::Calendar { key, start, .. } if *key == o.key && *start == o.start)).map(|p| p.item.id.clone());
            for conflict in &found {
                if let (Some(a), Some(b)) = (id_of(&conflict.first), id_of(&conflict.second)) {
                    kept.push(Bracket { a, b, tight: !conflict.at_once() });
                }
            }
        }
    }
    // What comes: each day's rows (`timeline::comes`), and today's head line above
    // them, a step of a task the hours hide now named "Work".
    let hidden = |uid: &str| plan.as_deref().is_some_and(|p| hidden_now(p, uid));
    let comes: Vec<Option<timeline::Comes>> = match (&health_read, mode) {
        (Some((health, needs, needs_days)), Mode::Comes) => {
            // Tonight's evening too: after midnight, until its waking, the one before (`Needs::tonight`).
            let tonight = needs.tonight(&now, needs_days);
            let no_alarm: std::collections::BTreeSet<jiff::civil::Date> = dates(state.from, state.days).chain([tonight]).filter(|date| crate::wake::of_night(needs, *date, &zone, needs_days).1).collect();
            let set_times: std::collections::BTreeSet<String> = health.as_ref().map(|h| h.medicines.iter().filter(|m| matches!(m.schedule, sioul_core::health::Schedule::Day { .. })).map(|m| m.id.clone()).collect()).unwrap_or_default();
            let every_day = |key: &str| key.rsplit_once('@').is_some_and(|(medicine, _)| set_times.contains(medicine));
            let of = timeline::ComesOf { now: stamp, today, tonight, no_alarm: &no_alarm, every_day: &every_day, hidden: &hidden, zone: &zone, tr: tr() };
            // Each day with the next, where a night winding down after midnight lies.
            days.iter().enumerate().map(|(i, d)| Some(timeline::comes(d, days.get(i + 1), &of))).collect()
        }
        _ => days.iter().map(|_| None).collect(),
    };
    let head = if mode == Mode::Comes && days.iter().any(|d| d.today) { head_frames(&items, plan.as_deref().filter(|_| plan_current), &occurrences, (read_from, to), &tasks, &hidden, &filtered, &now) } else { head };
    // A day off shades its Month cell, from all the items: days off over several days are a bar, not at its head.
    let off = |d: &timeline::Day| d.date.parse::<jiff::civil::Date>().is_ok_and(|date| timeline::day_off(&items, date));
    let lines: Vec<(Vec<Placed>, bool)> = days.iter().map(|d| if mode == Mode::Month { (timeline::month_lines(d), off(d)) } else { (Vec::new(), false) }).collect();
    let detail = |placed: &Placed| match &placed.item.source {
        timeline::Source::Calendar { key, start, .. } => occurrences.iter().find(|o| &o.key == key && o.start == *start).map(Detail::of),
        _ => None,
    };
    let row = |placed: Placed| Row { detail: detail(&placed), spans: spans.spanning(&placed.item.id), placed };
    // What comes is empty by its own rows (its days place the usual meals and nights it does not list).
    let empty = (mode == Mode::Comes || days.iter().all(|d| d.head.is_empty() && d.timed.is_empty())) && comes.iter().flatten().all(timeline::Comes::is_empty) && spans.events.is_empty();
    let can_add = agenda::default_calendar().is_some();
    let sentence = match (empty && next.is_empty(), can_add || !sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).is_empty()) {
        (true, false) => tr().text("agenda-no-calendar", None),
        (true, true) => tr().text(if mode == Mode::Comes { "agenda-nothing-ahead" } else { "agenda-nothing" }, None),
        _ => String::new(),
    };
    let shown = Shown {
        found_none,
        narrowed,
        version: 3,
        from: state.from.to_string(),
        count: state.days,
        comes: mode == Mode::Comes,
        next,
        sentence,
        can_add,
        frame,
        head,
        doses_note,
        together,
        days: days
            .into_iter()
            .zip(comes)
            .zip(lines)
            .zip(spans.days.clone())
            .zip(brackets)
            .map(|((((d, comes), (lines, off)), through), conflicts)| DayShown {
                together: sioul_core::together::cut(&layers, d.start, d.date.parse::<jiff::civil::Date>().ok().and_then(|day| day.tomorrow().ok()).map_or(d.start + 86_400, |next| midnight(next, &zone))),
                date: d.date,
                title: d.title,
                today: d.today,
                past: d.past,
                start: d.start,
                hours_from: d.hours_from,
                hours_to: d.hours_to,
                // The Month and What comes say their own (`lines`, `comes`): the day's things once.
                head: if matches!(mode, Mode::Drawn | Mode::Events) { d.head.into_iter().map(row).collect() } else { Vec::new() },
                timed: if matches!(mode, Mode::Drawn | Mode::Events) { d.timed.into_iter().map(row).collect() } else { Vec::new() },
                hours: d.hours,
                doses: d.doses,
                edges: d.edges,
                planned: d.planned,
                plan: d.plan,
                more: d.more,
                said: d.said,
                lines: lines.into_iter().map(row).collect(),
                off,
                comes: comes.map(|c| ComesShown { rows: c.rows.into_iter().map(row).collect(), doses: c.doses, plan: c.plan }),
                through,
                conflicts,
            })
            // What comes: the days that hold something, and today, as its list shows them; a day
            // an event over several days only passes through keeps its line.
            .filter(|d| mode != Mode::Comes || d.today || d.comes.as_ref().is_some_and(|c| !c.rows.is_empty() || !c.doses.is_empty() || !c.plan.is_empty()) || !d.through.rows.is_empty() || !d.through.lines.is_empty())
            .collect(),
        spans: spans.events.iter().cloned().map(|placed| Row { detail: detail(&placed), spans: false, placed }).collect(),
        bars: spans.bars.clone(),
        bars_more: spans.bars_more.clone(),
        filter: if steps_drawn { filter.shown_with_lists(by_hand) } else { filter.shown_as(false, by_hand) },
        steps_areas: drawn.then(|| steps_filter(steps_ticked, &crate::hours::mode_at(&shared.hours, &now))),
        hidden: filtered.clone(),
        preparing,
    };
    (json(&shown), read)
}

/// Each appointment's line on the timeline (composed tasks' part F, the
/// unified agenda's part 4): when to leave, from the time kept before it
/// (your own time around a meeting with others), and the next step of what
/// prepares it (`pairs::appointment_view`); its file's links read with it.
/// The ids of the appointments with a task to do before them still open
/// (`AppointmentView::before_tasks`), for the grid's small box.
fn appointment_lines(items: &mut [timeline::Item], occurrences: &[Occurrence], tasks: &[sioul_core::tasks::Task], zone: &TimeZone) -> std::collections::BTreeSet<String> {
    let mut preparing = std::collections::BTreeSet::new();
    // Another person's agenda (a partner's, another parent's): their name first on its rows,
    // "Sam's agenda" (24 November 2026), read once for the whole show.
    let whose: std::collections::HashMap<String, String> = if occurrences.iter().any(|o| o.other_person) {
        sioul_core::agendas::all(&load_config()).into_iter().filter(|a| a.whose.another_person()).map(|a| (a.id.clone(), a.whose_words(tr()))).collect()
    } else {
        Default::default()
    };
    for item in items.iter_mut().filter(|i| i.kind == timeline::Kind::Event) {
        let timeline::Source::Calendar { key, start, .. } = &item.source else { continue };
        let Some(o) = occurrences.iter().find(|o| &o.key == key && o.start == *start) else { continue };
        let links = crate::files::read_to_string(&o.key).ok().and_then(|text| agenda::event_ref(&text, &o.key, zone)).map(|r| r.links).unwrap_or_default();
        // Its legs read with it (part E): Leave at from the first, their titles on its line.
        let legs = sioul_core::anchors::legs_seen_in(&o.uid, occurrences, o.recurring.then_some(sioul_core::moves::Instants { start: o.start, end: o.end }));
        let view = sioul_core::pairs::appointment_view(o, &links, tasks, &legs, None, tr(), zone);
        // An agenda for its availability alone titles its blocks by its own name already.
        let named = if o.other_person && !o.busy { whose.get(&o.agenda).cloned().unwrap_or_default() } else { String::new() };
        item.line = [named, view.line].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" · ");
        if view.before_tasks.iter().any(|t| !t.done) {
            preparing.insert(item.id.clone());
        }
    }
    preparing
}

/// An appointment as part F says it, for its card (`appointmentView(key,
/// start)`): when to leave, what prepares it, its steps (Before) and its
/// lists (Bring), as JSON; "{}" when it is gone. Reads its one file, its
/// journeys' files, the settings' own addresses and its calendar's state:
/// built on the card's own thread (`event_card_whole` through `ask`,
/// "event-card"), never on the window's (review 22 R22-23, checked).
pub(crate) fn appointment_card(shared: &Shared, key: &str, start: i64) -> String {
    let Some(path) = pim::ours(key) else { return "{}".into() };
    let Some(calendar) = pim::collection_of(&path) else { return "{}".into() };
    let zone = sioul_core::zone::current();
    let found = agenda::file_occurrences(&path, &calendar, start, start + 1, &zone);
    let Some(o) = found.into_iter().find(|o| o.start == start) else { return "{}".into() };
    let text = crate::files::read_to_string(&path).unwrap_or_default();
    let links = agenda::event_ref(&text, key, &zone).map(|r| r.links).unwrap_or_default();
    let known = work::loaded_known(shared);
    let mut tasks = known.as_ref().map(|l| l.tasks.clone()).unwrap_or_default();
    // A box of Bring ticked since that read: its task's notes as written (`work::fresher_notes`).
    work::fresher_notes(shared, &mut tasks);
    let events = known.as_ref().map(|l| l.events.as_slice()).unwrap_or_default();
    // Its legs, each read from its file (part E: Getting there, Coming back); a leg's own: what it is to its appointment.
    let legs = sioul_core::anchors::legs_seen_of(&o.uid, events, o.recurring.then_some(sioul_core::moves::Instants { start: o.start, end: o.end }), &zone);
    let leg_of = sioul_core::anchors::leg_of(&text, events, tr(), &zone);
    let mut view = serde_json::to_value(sioul_core::pairs::appointment_view(&o, &links, &tasks, &legs, leg_of, tr(), &zone)).unwrap_or_default();
    // Who drives it, as the card says it (journeys J5): asked of the person, or of someone else.
    // `driver_sees` says only what is known: the journey is in an agenda someone shares with the
    // person, so the driver sees it. An agenda of the person's own shared out is not known here
    // (a journey Sioul makes goes there, J1): « L'inviter… » is offered then, as an act, never
    // saying the driver cannot see it (review 22 R22-23).
    if let Some(driver) = view.get("leg_of").and_then(|l| l.get("driver")).filter(|d| !d.is_null()).cloned() {
        let own = agenda::own_addresses();
        let mine = driver.get("address").and_then(serde_json::Value::as_str).is_some_and(|a| own.iter().any(|o| o.eq_ignore_ascii_case(a.trim())));
        view["leg_of"]["driver_mine"] = serde_json::Value::Bool(mine);
        view["leg_of"]["driver_sees"] = serde_json::Value::Bool(calendar.shared_by().is_some());
    }
    json(&view)
}

/// The days from `from`, `count` of them: each date.
fn dates(from: jiff::civil::Date, count: i64) -> impl Iterator<Item = jiff::civil::Date> {
    (0..count).map_while(move |offset| from.checked_add(jiff::Span::new().days(offset)).ok())
}

/// Each day's steps, tasks done and time kept for you, as the plan lays them
/// (`timeline::from_day`), every task's whatever the hour: today as the Tasks
/// job laid and dressed it (`PlanShown::today`), the one producer of today's
/// layout; a day to come laid from the plan (`dayview::lay_on`), within its
/// reach; a day gone by, its tasks done where their work was.
fn laid_items(plan: &work::PlanShown, occurrences: &[Occurrence], from: jiff::civil::Date, count: i64, now: &Zoned) -> Vec<timeline::Item> {
    let zone = now.time_zone();
    let tasks = &plan.loaded().tasks;
    let mut out: Vec<timeline::Item> = Vec::new();
    for date in dates(from, count) {
        if date == now.date() {
            out.extend(timeline::from_day(&plan.today, date, tasks));
            continue;
        }
        let start = midnight(date, zone);
        let end = date.tomorrow().map_or(start + 86_400, |d| midnight(d, zone));
        let events: Vec<Occurrence> = occurrences.iter().filter(|o| o.end > start && o.start < end).cloned().collect();
        let laid = sioul_core::dayview::lay_on(date, now, &events, plan.plan(), tasks, plan.settings(), sioul_core::dayview::Drawn::ADMIN);
        out.extend(timeline::from_day(&laid, date, tasks));
    }
    // The rough ways around an appointment, in words (docs/tasks.md, "Trips"): never whose they are.
    if let Some(way) = plan.plan().way {
        for item in out.iter_mut().filter(|item| item.kind == timeline::Kind::Travel) {
            let (start, end) = item.time.proper(zone);
            let about = sioul_core::itinerary::about_in_wind(u32::try_from((end - start) / 60).unwrap_or(0), way, item.way.as_ref().map_or(0, |w| w.wind), tr());
            let mut args = sioul_core::i18n::args();
            args.set("about", about);
            item.title = tr().text("travel-band", Some(&args));
        }
    }
    out
}

/// The times for you of the settings (docs/areas.md, "Time for you"), each
/// day's own as it has them (`for_you::kept_on`: moved that day, or taken out
/// of it: not there), one from the evening before the first day running past
/// its midnight among them: a soft band each, no box, no timer and no hours
/// written on it (KT1, KT13), titled "Time for you", the person's words on the
/// line under it. What its band's menu offers is the window's (`owner`: its
/// key; `id`: its day and id).
fn for_you_items(list: &[sioul_core::for_you::ForYou], changes: &std::collections::BTreeMap<String, String>, from: jiff::civil::Date, count: i64, now: &Zoned) -> Vec<timeline::Item> {
    use sioul_core::timeline::{Can, Certainty, Item, Kind, Privacy, Source, Time, Tone};
    let zone = now.time_zone();
    let first = midnight(from, zone);
    let mut out = Vec::new();
    for date in from.yesterday().ok().into_iter().chain(dates(from, count)) {
        for kept in sioul_core::for_you::kept_on(list, changes, date, zone).into_iter().filter(|k| k.end > first) {
            let id = kept.key.trim_start_matches(sioul_core::for_you::KEY_PREFIX).to_string();
            let changed = changes.get(&id).and_then(|s| sioul_core::for_you::change_of(s)).is_some_and(|(day, _)| day == date);
            out.push(Item {
                id: format!("for-you:{date}/{id}"),
                kind: Kind::ForYou,
                time: Time::span(kept.start, kept.end),
                certainty: if changed { Certainty::ThatDay } else { Certainty::Usual },
                source: Source::Frame,
                can: Can::nothing(),
                privacy: Privacy::Frame,
                title: tr().text("capacity-gain-slot", None),
                line: kept.name.clone(),
                said: String::new(),
                tone: Tone::Quiet,
                colour: None,
                // What its words open, when the person gave it (a note, a project…): the band's menu opens it.
                address: list.iter().find(|f| f.key() == kept.key).map(|f| f.open.clone()).unwrap_or_default(),
                owner: kept.key.clone(),
                way: None,
                holds_time: true,
            });
        }
    }
    out
}

/// Meals, naps and the night, each day's own as it has them (`Needs::blocks_of`:
/// moved, its times changed, quiet that day; taken out that day, not there),
/// and the night before the first day (its morning): Health's, never
/// beyond the window, never named but by their own names. Meals sit where
/// the plan keeps them: today's moved past today's events as the plan moved
/// them (`Settings::shifts`), another day's past its events by the plan's rule
/// (`work::held_from`). What each lets change it: a day past, or a block over,
/// stays as it was (its writer refuses it: `Needs::change_day`).
fn needs_items(needs: &sioul_core::needs::Needs, days: &sioul_core::needs::Days, shifts_today: Option<&std::collections::BTreeMap<String, i64>>, occurrences: &[Occurrence], from: jiff::civil::Date, count: i64, now: &Zoned) -> Vec<timeline::Item> {
    use sioul_core::timeline::{Can, Certainty, Form, Item, Kind, Move, Privacy, Source, Time, Tone};
    let zone = now.time_zone();
    let today = now.date();
    let stamp = now.timestamp().as_second();
    let mut out = Vec::new();
    let before = from.yesterday().ok();
    for date in before.into_iter().chain(dates(from, count)) {
        let held = || {
            let start = midnight(date, zone);
            let end = date.tomorrow().map_or(start + 86_400, |d| midnight(d, zone));
            let near: Vec<Occurrence> = occurrences.iter().filter(|o| o.end > start - 86_400 && o.start < end + 86_400).cloned().collect();
            work::held_by_plan(date, now).unwrap_or_else(|| work::held_from(date, now, near))
        };
        // One rule with Health's list (the needs adapter, part 5): today as the plan pushed them;
        // as the day's chain lays it, a block it took out not drawn (Health's list keeps it, muted).
        let chain = needs.chain_on(date, zone, days, &held(), &crate::health::chain_rules());
        let pushed = match (date == today, shifts_today) {
            (true, Some(shifts)) => shifts.clone(),
            _ => crate::health::pushed_on(needs, days, date, now, &held),
        };
        for kept in needs.blocks_of(date, zone, days, &|key: &str| pushed.get(key).copied().unwrap_or(0)).into_iter().filter(|k| !chain.is_off(&k.key)) {
            // The day before the first: its night alone, for its morning.
            if Some(date) == before && kept.kind != "sleep" {
                continue;
            }
            let kind = match kept.kind {
                "meal" => Kind::Meal,
                "nap" => Kind::Nap,
                _ => Kind::Night,
            };
            let until = match kind {
                Kind::Night => kept.end,
                _ => needs.lengths(date, &kept.key, days).map_or(kept.end, |(minutes, _, _)| (kept.at + i64::from(minutes) * 60).min(kept.end)),
            };
            let change = days.get(date, &kept.key);
            // A night not over yet is never past, whatever its day: after midnight, the one begun
            // the evening before changes as any night to come (`Needs::change_day`).
            let over = kept.end <= stamp;
            let past = date < today && (kind != Kind::Night || over);
            let why = if past {
                tr().text("need-past", None)
            } else if over {
                tr().text("need-over", None)
            } else {
                String::new()
            };
            out.push(Item {
                id: timeline::need_id(date, &kept.key),
                kind,
                time: Time::Span { start: kept.start, at: kept.at, until, end: kept.end },
                certainty: if change.is_some() { Certainty::ThatDay } else { Certainty::Usual },
                source: Source::Needs { date, key: kept.key.clone() },
                can: Can { edit: if past { Form::None } else { Form::Need }, drag: if past || over { Move::None } else { Move::Need }, ends: !past && !over, delete: false, tick: false, why, tells: false },
                privacy: Privacy::Health,
                // Named as you named it in Settings ▸ Hours, else by Sioul's word for it: "Lunch", "Nap", "Night".
                title: if kind == Kind::Night && kept.name.trim().is_empty() { tr().text("agenda-night", None) } else { crate::health::block_name(kept.kind, &kept.key, &kept.name) },
                line: String::new(),
                said: String::new(),
                tone: if change.is_some_and(|c| c.quiet) { Tone::Quiet } else { Tone::Plain },
                colour: None,
                address: String::new(),
                owner: String::new(),
                way: None,
                holds_time: true,
            });
        }
    }
    out
}

/// The doses of today and of the days to come shown, by key and time, read
/// from the health file alone (`Health::read`: no record, nothing written):
/// today's are drawn in the state the Health job's rows give them (`doseMarks`;
/// one the rows do not hold is being read), a day to come's plainly; a day
/// gone by draws none, which could read as missed. Named "Dose", never by
/// the medicine (decision 7); nothing to press on the timeline.
fn dose_items(health: &sioul_core::health::Health, from: jiff::civil::Date, count: i64, now: &Zoned) -> Vec<timeline::Item> {
    use sioul_core::timeline::{Can, Certainty, DoseState, Item, Kind, Privacy, Source, Time, Tone};
    let zone = now.time_zone();
    let today = now.date();
    let first = from.max(today);
    let Some(last) = from.checked_add(jiff::Span::new().days(count)).ok().filter(|last| *last > first) else { return Vec::new() };
    let (Ok(start), Ok(end)) = (first.to_zoned(zone.clone()), last.to_zoned(zone.clone())) else { return Vec::new() };
    health
        .doses(&start, &end)
        .into_iter()
        .map(|dose| {
            let ahead = dose.at.date() > today;
            Item {
                id: timeline::dose_id(&dose.key),
                kind: Kind::Dose,
                time: Time::At { at: dose.at.timestamp().as_second() },
                certainty: Certainty::Dose(if ahead { DoseState::Ahead } else { DoseState::Reading }),
                source: Source::Dose { key: dose.key },
                can: Can::nothing(),
                privacy: Privacy::Health,
                title: tr().text("agenda-dose", None),
                line: String::new(),
                said: String::new(),
                tone: if ahead { Tone::Muted } else { Tone::Plain },
                colour: None,
                address: String::new(),
                owner: String::new(),
                way: None,
                holds_time: false,
            }
        })
        .collect()
}

/// The days laid for the Day and the Week, dressed (`timeline::dress`): their
/// hours, the night's edges, the doses' lane, the lists' line, today's lines;
/// the hours shown; and today's head line, given ahead, every step named as
/// itself and what the filter leaves out by hand (`filtered`) left out.
#[allow(clippy::too_many_arguments)]
fn dressed(days: &mut [timeline::Day], items: &[timeline::Item], plan: Option<&work::PlanShown>, occurrences: &[Occurrence], read: (i64, i64), known: &[sioul_core::tasks::Task], filtered: &std::collections::BTreeSet<String>, now: &Zoned) -> (Option<timeline::Frame>, Vec<timeline::HeadFrame>) {
    let zone = now.time_zone().clone();
    let today = now.date();
    let config = load_config();
    let settings = plan.map(work::PlanShown::settings);
    let hours = |date: jiff::civil::Date| -> Vec<sioul_core::dayview::Stretch> {
        let stretches = match settings {
            Some(settings) => settings.hours_on(date, &zone),
            None => sioul_core::plan::Settings::of_hours(&config.day_hours(), sioul_core::areas::TaskAreas::usual()).hours_on(date, &zone),
        };
        stretches.into_iter().map(|(start, end, area)| sioul_core::dayview::Stretch { start, end, kind: area.id() }).collect()
    };
    let horizon = today.checked_add(jiff::Span::new().days(sioul_core::plan::HORIZON_DAYS - 1)).unwrap_or(today);
    let dressing = timeline::Dressing {
        today,
        now: now.timestamp().as_second(),
        zone: &zone,
        tr: tr(),
        hours: &hours,
        horizon,
        said: plan.map(|p| p.today.said.clone()).unwrap_or_default(),
        day_start: i32::try_from(config.agenda.day_start.unwrap_or(7).min(23)).unwrap_or(7),
    };
    let frame = timeline::dress(days, &dressing);
    if !days.iter().any(|d| d.today) {
        return (Some(frame), Vec::new());
    }
    (Some(frame), head_frames(items, plan, occurrences, read, known, &|_| false, filtered, now))
}

/// Whether the hours hide a task (by UID) from the calm views now
/// (`PlanShown::quiet`): What comes names its steps "Work" and leaves out
/// today's. The full views never ask.
fn hidden_now(plan: &work::PlanShown, uid: &str) -> bool {
    plan.quiet().is_some_and(|q| plan.loaded().tasks.iter().find(|t| t.uid == uid).is_some_and(|t| !q.keeps(t)))
}

/// Whether the steps' filter leaves `item` out of the Day and the Week: a
/// task's step, its time block or its done mark, the task's area (as the plan
/// reads it, `areas`) meeting none of the areas `ticked`. Events, meals, the
/// night and doses are never its.
fn step_left_out(item: &timeline::Item, tasks: &[sioul_core::tasks::Task], areas: &sioul_core::areas::TaskAreas, ticked: sioul_core::areas::Area) -> bool {
    matches!(item.kind, timeline::Kind::Step | timeline::Kind::Done | timeline::Kind::Block) && !item.owner.is_empty() && tasks.iter().find(|t| t.uid == item.owner).is_some_and(|t| !areas.of(t).meets(ticked))
}

/// Whether `item` draws a task done or given up in the Day and the Week: its
/// done mark, or a time block whose task is closed (`Status::is_open`). Steps
/// are laid for open tasks alone; events are never its.
fn closed_task_drawn(item: &timeline::Item, tasks: &[sioul_core::tasks::Task]) -> bool {
    match item.kind {
        timeline::Kind::Done => true,
        timeline::Kind::Block => !item.owner.is_empty() && tasks.iter().find(|t| t.uid == item.owner).is_some_and(|t| !t.status.is_open()),
        _ => false,
    }
}

/// Whether the agenda filter leaves out `item` by its task's list (`off`,
/// the places the filter leaves out): a task's step, its time block and its
/// done mark go with the list unticked, wherever the block itself lies.
fn list_left_out(item: &timeline::Item, tasks: &[sioul_core::tasks::Task], off: &std::collections::BTreeSet<String>) -> bool {
    matches!(item.kind, timeline::Kind::Step | timeline::Kind::Done | timeline::Kind::Block) && !item.owner.is_empty() && tasks.iter().find(|t| t.uid == item.owner).is_some_and(|t| off.contains(&t.list_id))
}

/// Whether a task (by UID) is a health errand among `tasks`: its block and
/// steps are health's, never named by its prescription on the timeline nor in
/// the head line (decision 7), never given to an agent (the MCP makes its own
/// items, through `ForAgents`). The record is never read here: an errand is
/// known by Sioul's own mark on its task (`health::ERRAND`), never by a
/// category or a title: a task tagged "health" keeps its own title.
fn errand_in(tasks: &[sioul_core::tasks::Task]) -> impl Fn(&str) -> bool + '_ {
    move |uid: &str| tasks.iter().find(|t| t.uid == uid).is_some_and(|t| sioul_core::health::is_errand(t, &Default::default()))
}

/// The kind of errand a thing's task is (`owner`, by UID), as Sioul's mark
/// on it says (`Task::errand`: "refill", "renew"), its own or a bigger
/// task's however far up (a step of a renewal is the renewal's); none
/// without a mark to read.
fn errand_kind_of(owner: &str, tasks: &[sioul_core::tasks::Task]) -> Option<sioul_core::health::ErrandKind> {
    use sioul_core::health::ErrandKind;
    let mut seen = std::collections::BTreeSet::new();
    let mut at = owner;
    while !at.is_empty() && seen.insert(at.to_string()) {
        let task = tasks.iter().find(|t| t.uid == at)?;
        match task.errand.trim() {
            "renew" => return Some(ErrandKind::Renew),
            "" => {}
            _ => return Some(ErrandKind::Refill),
        }
        at = task.relations.iter().find(|r| r.kind.eq_ignore_ascii_case("PARENT")).map_or("", |r| r.uid.as_str());
    }
    None
}

/// Things named as the timeline and the head line name them, one rule for
/// both: time for you and the time kept free by their words, an event of no
/// title said so, an errand by its kind, never by its prescription: the kind
/// its task's mark says (`errand_kind_of`), else its title's words, else the
/// pharmacy's (a renewal's step was named "Pharmacy" by its own words until
/// 12 December 2026).
fn named(items: &mut [timeline::Item], tasks: &[sioul_core::tasks::Task]) {
    for item in items.iter_mut() {
        if item.title.trim().is_empty() && matches!(item.kind, timeline::Kind::Gain | timeline::Kind::Slack) {
            item.title = tr().text(if item.kind == timeline::Kind::Gain { "capacity-gain-slot" } else { "capacity-slack" }, None);
        }
        if item.title.trim().is_empty() && matches!(item.kind, timeline::Kind::Event | timeline::Kind::Block) {
            item.title = tr().text("agenda-untitled", None);
        }
        // An errand's block, step, task done, event, and date asked: by its kind (a prescription's
        // own dates are named by theirs already: `dated::item`).
        let errand_date = item.kind == timeline::Kind::Dated && !item.owner.is_empty();
        if item.privacy == timeline::Privacy::Health && (errand_date || matches!(item.kind, timeline::Kind::Block | timeline::Kind::Step | timeline::Kind::Done | timeline::Kind::Event)) {
            item.title = match errand_kind_of(&item.owner, tasks).or_else(|| sioul_core::health::errand_kind_of_title(&item.title)) {
                Some(sioul_core::health::ErrandKind::Renew) => tr().text("agenda-errand-renew", None),
                _ => tr().text("agenda-errand-refill", None),
            };
        }
    }
}

/// Today's head line from now to midnight, given ahead (`timeline::head_line`):
/// what each moment is for (`quiet::frames`, the home card's), today's things
/// and tomorrow's first appointment, and tomorrow morning's alarm. Tomorrow's
/// appointments come from the days' read when it holds tomorrow (`read`, its
/// span), else are read, and are marked with their tasks (`known`). Every
/// thing is named as the timeline names it (`named`: an errand by its kind,
/// never by its prescription), an agenda the view's filter leaves out
/// (`filtered`) is left out, and in What comes a task's block or step that the
/// hours hide now (`hidden`) is said as work; the Day and the Week hide none.
#[allow(clippy::too_many_arguments)]
fn head_frames(items: &[timeline::Item], plan: Option<&work::PlanShown>, occurrences: &[Occurrence], read: (i64, i64), known: &[sioul_core::tasks::Task], hidden: &dyn Fn(&str) -> bool, filtered: &std::collections::BTreeSet<String>, now: &Zoned) -> Vec<timeline::HeadFrame> {
    let zone = now.time_zone().clone();
    let today = now.date();
    let config = load_config();
    let Some(tomorrow) = today.tomorrow().ok() else { return Vec::new() };
    let (Ok(next_midnight), Ok(after)) = (tomorrow.to_zoned(zone.clone()), tomorrow.tomorrow().and_then(|d| d.to_zoned(zone.clone()))) else { return Vec::new() };
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
    let days = plan.filter(|p| p.current()).map_or_else(|| sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path()), |p| p.settings().needs_days.clone());
    let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
    let held = work::held_by_plan(today, now).unwrap_or_else(|| sioul_core::plan::event_spans(occurrences, 0));
    let blocks = sioul_core::quiet::Blocks::of(&needs, &days, &held, now);
    let moments: Vec<(i64, i64, sioul_core::quiet::Mode)> = sioul_core::quiet::frames(&config.day_hours(), &sioul_core::vacations::DaysOff::of(&config), &overrides, &blocks, &[], now, &next_midnight, &[], 48)
        .into_iter()
        .map(|(from, until, mode)| (from.timestamp().as_second(), until.timestamp().as_second(), mode))
        .collect();
    let (start, end) = (midnight(today, &zone), next_midnight.timestamp().as_second());
    // What the view's filter leaves out is not said either.
    let shown = |item: &timeline::Item| !matches!(&item.source, timeline::Source::Calendar { collection, .. } if filtered.contains(collection));
    let worded = |mut item: timeline::Item| {
        if matches!(item.kind, timeline::Kind::Block | timeline::Kind::Step) && item.privacy != timeline::Privacy::Health && !item.owner.is_empty() && hidden(&item.owner) {
            item.title = tr().text("head-work", None);
        }
        item
    };
    let today_items: Vec<timeline::Item> = items
        .iter()
        .filter(|item| {
            let (at, until) = item.time.whole(&zone);
            at < end && until > start
        })
        .filter(|item| shown(item))
        .cloned()
        .map(worded)
        .collect();
    // Tomorrow's appointments, whether tomorrow is shown or not.
    let next_start = next_midnight.timestamp().as_second();
    let after_start = after.timestamp().as_second();
    let tomorrow_events: Vec<Occurrence> = if read.0 <= next_start && read.1 >= after_start {
        occurrences.iter().filter(|o| o.end > next_start && o.start < after_start).cloned().collect()
    } else {
        let mut read = read_between(next_start, after_start, &zone);
        agenda::mark_tasks(&mut read, known);
        read
    };
    let mut tomorrow_items = agenda::items(&tomorrow_events, &zone, &errand_in(known));
    named(&mut tomorrow_items, known);
    let tomorrow_items: Vec<timeline::Item> = tomorrow_items.into_iter().filter(|item| shown(item)).map(worded).collect();
    // Tonight's night and the next, by their ends, with their alarms (`Needs::tonight`: after
    // midnight, until its waking, the night begun the evening before): the line says the alarm
    // of the night not over at each time, never the next evening's while the one before goes on.
    let tonight = needs.tonight(now, &days);
    let nights: Vec<(i64, Option<i64>)> = if needs.sleep_on {
        [Some(tonight), tonight.tomorrow().ok()].into_iter().flatten().filter_map(|night| needs.night_times(night, &zone, &days).map(|k| (k.end, needs.alarm_of(night, &zone, &days).filter(|a| !a.skipped).map(|a| a.at)))).collect()
    } else {
        Vec::new()
    };
    // The dates asked this week, today to Sunday (`dated::items`; health's never: the head
    // line names none), for its second sentence in work and admin time.
    let to_sunday = 8 - i64::from(today.weekday().to_monday_one_offset());
    let dates = crate::dated::items(known, occurrences, None, today, to_sunday, now, &errand_in(known));
    // What there is to pay today and tomorrow, a task named as the timeline names it.
    let sums = |list: &[timeline::Item], events: &[Occurrence], day: jiff::civil::Date| {
        let laid = |uid: &str| list.iter().any(|item| matches!(item.kind, timeline::Kind::Block | timeline::Kind::Step) && item.owner == uid);
        // Named by its own line that day; a task with none, by its title, but an errand's or one hidden now.
        let titled = |uid: &str, title: &str| {
            let line = list.iter().find(|item| item.owner == uid || matches!(&item.source, timeline::Source::Calendar { uid: event, .. } if event == uid));
            let kept = || hidden(uid) || known.iter().any(|t| t.uid == uid && !t.errand.is_empty());
            line.map_or_else(|| if kept() { String::new() } else { title.to_string() }, |item| item.title.clone())
        };
        let events: Vec<Occurrence> = events.iter().filter(|o| !filtered.contains(&timeline::collection_of(&o.key))).cloned().collect();
        sioul_core::pay::of_day(&events, known, &laid, &titled, day, &zone)
    };
    let (pay_today, pay_tomorrow) = (sums(&today_items, occurrences, today), sums(&tomorrow_items, &tomorrow_events, tomorrow));
    let inputs = timeline::HeadInputs { now: now.timestamp().as_second(), next_midnight: next_start, moments: &moments, today: &today_items, tomorrow: &tomorrow_items, nights: &nights, dates: &dates, first_hour: load_config().agenda.day_start, pay_today: &pay_today, pay_tomorrow: &pay_tomorrow, zone: &zone, tr: tr() };
    timeline::head_line(&inputs)
}

/// Whether a run makes the days: once the page asked for them (`asked`), or
/// from the first plan (the Tasks job's first run) until the window has shown
/// them once, so that the page's first opening never shows an empty week,
/// which would read as "nothing planned" (review of 1880bce, L18; of
/// 85da7f0, later 10).
fn days_wanted(shared: &Shared) -> bool {
    shared.agenda_asked.load(Ordering::Relaxed) || (work::plan_shown().is_some() && !shared.agenda_prefilled.load(Ordering::Relaxed))
}

/// Whether the days wait for the re-plan under way: today's plan is older
/// than a write (a drag, a sync) and its re-plan is asked, not published yet.
/// Drawn now, today's steps would come from the older plan beside the newer
/// calendars, a step dragged showing at both its times (review of 3a2fbd4,
/// later 4); the days shown stay until the re-plan's publish brings them.
fn waits_for_replan(shared: &Shared) -> bool {
    shared.replan_due.load(Ordering::SeqCst) && work::plan_shown().is_some_and(|p| p.made_on == sioul_core::zone::now().date() && !p.current())
}

/// One run of the agenda's job: the overlaps of the next two weeks, always,
/// for the Porch; the days, with their own generation, once they are wanted
/// (`days_wanted`), with how long their read of the calendars took.
struct Run {
    generation: u64,
    overlaps: String,
    days: Option<(u64, String, std::time::Duration)>,
}

fn run(shared: &Shared) -> Run {
    let generation = shared.agenda_generation.fetch_add(1, Ordering::Relaxed) + 1;
    let overlaps = overlaps_now(shared);
    let days = (days_wanted(shared) && !waits_for_replan(shared)).then(|| {
        let (agenda, read) = made(shared);
        (shared.agenda_days_generation.fetch_add(1, Ordering::Relaxed) + 1, agenda, read)
    });
    Run { generation, overlaps, days }
}

/// Whether an event holds every word searched (its title, place, notes or
/// categories, case aside); no word: every event.
pub(crate) fn words_found(words: &str, o: &Occurrence) -> bool {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return true;
    }
    let said = [o.summary.as_str(), o.location.as_str(), o.notes.as_str()].into_iter().chain(o.categories.iter().map(String::as_str)).collect::<Vec<_>>().join(" ").to_lowercase();
    words.iter().all(|w| said.contains(w.as_str()))
}

/// The Agenda's one state as the grids read it (`thingsearch::EventFilter`): the
/// view's kept display, with what it needs to judge an event: its agenda's
/// domain, and its projects when one is asked. A task's time block is its
/// task's, never filtered here.
/// Whether `o` lies on the days shown, `from` to `to` (review-4 N9: an event
/// read from the day before, which ended before them, is not on screen).
pub(crate) fn on_days_shown(o: &Occurrence, from: i64, to: i64) -> bool {
    o.start < to && (o.end > from || o.start >= from)
}

pub(crate) struct GridFilter {
    filter: sioul_core::thingsearch::EventFilter,
    areas: std::collections::BTreeMap<String, sioul_core::areas::Area>,
    projects: std::collections::BTreeMap<String, Vec<String>>,
}

impl GridFilter {
    fn of(shared: &Shared) -> GridFilter {
        let filter = sioul_core::thingsearch::EventFilter::of(&crate::viewdisplays::now(shared, crate::thingsearch::VIEW));
        GridFilter::with(filter, shared)
    }

    fn with(filter: sioul_core::thingsearch::EventFilter, shared: &Shared) -> GridFilter {
        if filter.draws_everything() {
            return GridFilter { filter, areas: Default::default(), projects: Default::default() };
        }
        let areas = if filter.areas.is_some() { sioul_core::agendas::all(&load_config()).into_iter().map(|a| (a.id, a.area)).collect() } else { Default::default() };
        let projects = if filter.project.is_empty() { Default::default() } else { work::loaded(shared).events.iter().map(|e| (e.key.clone(), e.projects.clone())).collect() };
        GridFilter { filter, areas, projects }
    }

    /// Whether the grids draw `o`: a task's time block always (its task's);
    /// an event as « Liste »'s state keeps it, the usual two states at rest
    /// (review-3 A7: a cancelled event leaves the Week as it leaves « Liste »).
    pub(crate) fn keeps(&self, o: &Occurrence) -> bool {
        if !o.task.is_empty() {
            return true;
        }
        let area = self.areas.get(&timeline::collection_of(&o.key)).copied().unwrap_or_default();
        let projects = self.projects.get(&o.key).map(Vec::as_slice).unwrap_or_default();
        self.filter.keeps(sioul_core::thingsearch::EventStatus::of_occurrence(o), area, &o.categories, projects)
    }
}

/// The words searched in the grids, kept for the next making of the days, and the days made again.
pub(crate) fn search_days(qt: &QtThread, shared: &Arc<Shared>, words: &str) {
    if let Ok(mut state) = shared.pim.lock() {
        if state.words == words.trim() {
            return;
        }
        state.words = words.trim().to_string();
    }
    asked(qt, shared);
}

/// Makes the overlaps of the next two weeks at every run, for the Porch, and
/// the agenda's days once they are wanted (`days_wanted`), on a thread, then
/// shows them: whenever the plan or a calendar changes.
#[track_caller]
pub(crate) fn show_agenda(qt: &QtThread, shared: &Arc<Shared>) {
    // One change, one run: a re-plan asked and not begun asks the agenda as it ends.
    if left_to_the_replan(shared) {
        return;
    }
    let qt = qt.clone();
    crate::backend::coalesced(shared, "agenda", |s| &s.agenda_job, move |shared| {
        // A kept filter on agendas that are gone (a chosen set none of whose agendas is
        // left) is dropped first, and said once: the full views showed nothing, while the
        // filter named none of what it applied (0c, 13 December 2026).
        if drop_vanished_kept() {
            crate::backend::tell(&qt, shared, tr().text("agenda-filter-vanished", None));
        }
        let started = std::time::Instant::now();
        let Run { generation, overlaps, days } = run(shared);
        if crate::timed() {
            let (bytes, read) = days.as_ref().map_or((0, 0), |(_, agenda, read)| (agenda.len(), read.as_millis()));
            eprintln!("sioul-perf: agenda job {} ms, its calendars read {read} ms, {bytes} bytes", started.elapsed().as_millis());
        }
        let _ = qt.queue(move |mut sioul| {
            // Only the newest (see `backend::show`): the newest days of the runs
            // that made days, the newest overlaps of all.
            let shared = sioul.shared();
            if let Some((days_generation, agenda, _)) = &days
                && shared.agenda_days_generation.load(Ordering::Relaxed) == *days_generation
                && shared.agenda_days_shown_generation.fetch_max(*days_generation, Ordering::Relaxed) <= *days_generation
            {
                shared.agenda_prefilled.store(true, Ordering::Relaxed);
                sioul.as_mut().set_agenda(QString::from(agenda));
                crate::perf::filled(&shared.start, crate::perf::View::Agenda, false);
            }
            let shared = sioul.shared();
            if shared.agenda_generation.load(Ordering::Relaxed) == generation && shared.agenda_shown_generation.fetch_max(generation, Ordering::Relaxed) <= generation {
                sioul.as_mut().set_overlaps(QString::from(&overlaps));
                crate::perf::filled(&shared.start, crate::perf::View::Overlaps, false);
                crate::lastview::fresh(&shared, crate::lastview::Part::Overlaps, &overlaps);
            }
        });
    });
}

/// Whether an ask of the agenda is left to the re-plan asked meanwhile: a
/// re-plan asked and not begun yet (`Shared::work_replan`) ends by asking
/// the agenda itself (`work::replan_now`, published or not; the next one when
/// yet another is asked meanwhile), and that run reads the calendars after
/// it, so it holds whatever this ask was for. A write, an exchange or a sync
/// asks both, the agenda first: run then, it made the overlaps again for
/// nothing, then once more after the plan. Never before the agenda was shown
/// once: at the start, the Porch's overlaps do not wait for the first plan.
pub(crate) fn left_to_the_replan(shared: &Shared) -> bool {
    shared.work_replan.load(Ordering::SeqCst) && shared.agenda_shown_generation.load(Ordering::Relaxed) > 0
}

/// The days the agenda page shows from now on (`show_days`): it has asked.
pub(crate) fn asked(qt: &QtThread, shared: &Arc<Shared>) {
    shared.agenda_asked.store(true, Ordering::Relaxed);
    show_agenda(qt, shared);
}

#[cfg(test)]
pub(crate) mod tests {
    /// Review 16 R16-6: Health switched off, the agenda draws no dose and gives no prescription's
    /// date, in What comes, the Month, the Day and the Week alike.
    #[test]
    fn health_off_draws_no_dose_nor_prescription() {
        let source = include_str!("agenda.rs");
        let made = source.split("\nfn made(shared: &Shared)").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(made.contains("let health_on = crate::health::health_on();"));
        assert_eq!(made.matches("dose_items(").count(), 2, "two places draw doses");
        assert_eq!(made.matches("Ok(health) if health_on => items.extend(dose_items(").count(), 2, "both follow Health");
        assert!(made.contains(".or(month_health.as_ref()).filter(|_| health_on)"), "the Month's and What comes' dates");
        assert!(made.contains("health.as_ref().ok().filter(|_| health_on)"), "the Day's and the Week's dates");
    }

    /// A new event's card opens at the day and hour clicked, else the next whole hour,
    /// as long as asked, else Agenda ⚙'s length, else 30 minutes, within its day
    /// (creation design §9).
    #[test]
    fn a_new_event_opens_at_the_hour_clicked_or_the_next_one() {
        let now: Zoned = "2026-10-05T09:20:00[Europe/Paris]".parse().unwrap();
        assert_eq!(new_event_times("2026-10-07", 14, 0, 60, &now), ("2026-10-07T14:00".to_string(), "2026-10-07T15:00".to_string()));
        assert_eq!(new_event_times("", -1, 0, 0, &now), ("2026-10-05T10:00".to_string(), "2026-10-05T10:30".to_string()), "the next whole hour, today, 30 min");
        assert_eq!(new_event_times("2026-10-07", 9, 90, 60, &now).1, "2026-10-07T10:30", "a drag's own length");
        assert_eq!(new_event_times("2026-10-07", 23, 0, 120, &now).1, "2026-10-07T23:59", "within its day");
        let late: Zoned = "2026-10-05T23:40:00[Europe/Paris]".parse().unwrap();
        assert_eq!(new_event_times("2026-10-05", -1, 0, 60, &late).0, "2026-10-05T23:00", "never past its day's last hour");
        assert_eq!(new_event_times("", -1, 0, 60, &late), ("2026-10-06T00:00".to_string(), "2026-10-06T01:00".to_string()), "no day asked, late: tomorrow's first hour");
    }

    /// Times given whole (a drag over hours, a time changed on a card not made yet) are kept
    /// as given; half typed, or ending before they start, the preset times are used instead.
    #[test]
    fn a_new_event_s_given_times_are_kept_as_given() {
        let given = |v: serde_json::Value| given_times(&v);
        assert_eq!(given(serde_json::json!({ "start": "2026-10-07T14:30", "end": "2026-10-07T15:15" })), Some(("2026-10-07T14:30".to_string(), "2026-10-07T15:15".to_string())));
        assert_eq!(given(serde_json::json!({ "start": "2026-10-07", "end": "2026-10-08", "all_day": true })), Some(("2026-10-07".to_string(), "2026-10-08".to_string())));
        assert_eq!(given(serde_json::json!({ "start": "2026-10-07T14:30" })), None, "no end");
        assert_eq!(given(serde_json::json!({ "start": "2026-10-07T1", "end": "2026-10-07T15:15" })), None, "half typed");
        assert_eq!(given(serde_json::json!({ "start": "2026-10-07T16:00", "end": "2026-10-07T15:15" })), None, "ends before it starts");
        assert_eq!(given(serde_json::json!({ "start": "2026-10-07", "end": "2026-10-07T15:15" })), None, "a day where a time is asked");
        let zone = TimeZone::UTC;
        assert_eq!(local_instant("2026-10-07", true, &zone) - local_instant("2026-10-07", false, &zone), 86_400, "a whole day ends at the next midnight");
        assert_eq!(local_instant("2026-10-07T01:30", false, &zone) - local_instant("2026-10-07", false, &zone), 5_400);
        assert_eq!(local_instant("nonsense", false, &zone), 0);
    }

    use super::*;
    use sioul_core::vdir::{self, Kind};

    /// One change, one run: an ask of the agenda while a re-plan is asked
    /// and not begun is left to it (it asks the agenda as it ends), but never
    /// before the agenda was shown once (the start's overlaps), nor once the
    /// re-plan began.
    #[test]
    fn an_ask_is_left_to_the_replan_asked_meanwhile() {
        let shared = Shared::default();
        assert!(!left_to_the_replan(&shared), "nothing asked");
        shared.work_replan.store(true, Ordering::SeqCst);
        assert!(!left_to_the_replan(&shared), "the start: the Porch's overlaps never wait for the first plan");
        shared.agenda_shown_generation.store(1, Ordering::Relaxed);
        assert!(left_to_the_replan(&shared), "shown once, a re-plan asked: it asks the agenda as it ends");
        shared.work_replan.store(false, Ordering::SeqCst);
        assert!(!left_to_the_replan(&shared), "the re-plan began (or none asked): the agenda runs");
        // The re-plan asks the agenda however it ends: published, or not (`ReplanDue`).
        let work = include_str!("work.rs");
        let replan = &work[work.find("fn replan_now(").unwrap()..];
        let replan = &replan[..replan.find("\n}\n").unwrap()];
        assert!(replan.contains("if !published {\n            crate::agenda::show_agenda(&qt, shared);"), "not published: the agenda asked");
        assert!(replan.contains("due.published();\n        crate::agenda::show_agenda(&qt, &shared);"), "published: the agenda asked");
    }

    /// The Agenda's one state in the grids (22 December 2026): nothing set, every
    /// event drawn as before, a cancelled one too; set, an event is drawn by its
    /// status, its agenda's domain, its categories and its projects, as « Liste »
    /// shows it; a task's time block is always drawn.
    #[test]
    fn the_grids_draw_the_events_the_view_s_state_keeps() {
        use sioul_core::areas::Area;
        use sioul_core::thingsearch::{EventFilter, EventStatus};
        sioul_core::config::stand_ins_only();
        let shared = Shared::default();
        let choir = Occurrence { key: "/cal/club/choir.ics".into(), summary: "Choir".into(), categories: vec!["Musique".into()], ..Occurrence::default() };
        let cancelled = Occurrence { key: "/cal/club/old.ics".into(), cancelled: true, ..Occurrence::default() };
        let block = Occurrence { key: "/cal/home/block.ics".into(), task: "t1".into(), ..Occurrence::default() };
        let usual = GridFilter::with(EventFilter::default(), &shared);
        // Review-3 A7: nothing set, the usual two states, as « Liste »: the cancelled event left out.
        assert!(usual.keeps(&choir) && !usual.keeps(&cancelled) && usual.keeps(&block), "nothing set: the usual two");
        let with_cancelled = GridFilter::with(EventFilter { states: Some(vec![EventStatus::Confirmed, EventStatus::Tentative, EventStatus::Cancelled]), ..EventFilter::default() }, &shared);
        assert!(with_cancelled.keeps(&cancelled), "« Annulé » ticked brings it back");
        let music = GridFilter::with(EventFilter { categories: vec!["musique".into()], ..EventFilter::default() }, &shared);
        assert!(music.keeps(&choir) && !music.keeps(&cancelled), "a category ticked, case aside");
        assert!(music.keeps(&block), "a task's time block is its task's");
        let confirmed = GridFilter::with(EventFilter { states: Some(vec![EventStatus::Confirmed]), ..EventFilter::default() }, &shared);
        assert!(confirmed.keeps(&choir) && !confirmed.keeps(&cancelled), "a state ticked");
        let mut by_project = GridFilter::with(EventFilter { project: "home".into(), ..EventFilter::default() }, &shared);
        by_project.projects = std::collections::BTreeMap::from([("/cal/club/choir.ics".to_string(), vec!["home".to_string()])]);
        assert!(by_project.keeps(&choir) && !by_project.keeps(&cancelled), "a project, by the event's own");
        let mut work_only = GridFilter::with(EventFilter { areas: Some(Area::WORK), ..EventFilter::default() }, &shared);
        work_only.areas = std::collections::BTreeMap::from([(timeline::collection_of(&choir.key), Area::LEISURE)]);
        assert!(!work_only.keeps(&choir), "its agenda's domain not ticked");
        let nothing_ticked = GridFilter::with(EventFilter::of(&sioul_core::viewdisplay::Display { states: Some(Vec::new()), ..Default::default() }), &shared);
        assert!(nothing_ticked.keeps(&choir) && !nothing_ticked.keeps(&cancelled), "no state ticked: the usual two (A1)");
        let source = include_str!("agenda.rs");
        let code = source.split("pub(crate) mod tests {").next().unwrap();
        assert!(code.contains("let narrowed = mode != Mode::Comes && hidden;"), "What comes never tinted; tinted whenever an event of the days shown is left out (review-3 T6), at rest too");
        assert!(code.contains("hidden |= !kept && on_days_shown(o, from, to);"));
        // Decided on 22 December 2026: at rest, a cancelled event of the days shown is left out
        // of the grids, and the tag is tinted so that one press leads to it in « Liste ».
        let (from, to) = (10 * 86_400, 17 * 86_400);
        let called_off = Occurrence { start: 12 * 86_400, end: 12 * 86_400 + 3_600, ..cancelled.clone() };
        assert!(!usual.keeps(&called_off) && on_days_shown(&called_off, from, to), "hidden at rest, on the days shown: tinted");
        // Review-4 N9: only the days shown count, not the day before read with them.
        let yesterday = Occurrence { start: from - 7_200, end: from - 3_600, ..cancelled.clone() };
        assert!(!on_days_shown(&yesterday, from, to));
        assert!(on_days_shown(&Occurrence { start: from - 3_600, end: from + 3_600, ..cancelled.clone() }, from, to), "over midnight into them");
        assert!(on_days_shown(&Occurrence { start: from, end: from, ..cancelled.clone() }, from, to), "no length, at their start");
        assert!(!on_days_shown(&Occurrence { start: to, end: to + 3_600, ..cancelled.clone() }, from, to));
    }

    /// The grids' search: every word held, in the title, the place, the notes or a
    /// category, case aside; no word, every event.
    #[test]
    fn the_grids_search_keeps_the_events_holding_every_word() {
        let event = Occurrence { summary: "Choir rehearsal".into(), location: "Salle Exemple".into(), notes: "bring the scores".into(), categories: vec!["Music".into()], ..Occurrence::default() };
        assert!(words_found("", &event));
        assert!(words_found("  ", &event));
        assert!(words_found("choir", &event));
        assert!(words_found("REHEARSAL exemple", &event), "case aside, title and place");
        assert!(words_found("scores music", &event), "notes and categories");
        assert!(!words_found("choir dentist", &event), "every word, not one");
    }

    /// The Day and the Week draw no task done or given up (the person's word of
    /// 15 December 2026): a done mark never, a time block only while its task
    /// is open (or not known); an appointment over, and a step, stay.
    #[test]
    fn tasks_done_or_given_up_are_not_drawn() {
        let item = |kind: timeline::Kind, owner: &str| timeline::Item {
            id: format!("{kind:?}:{owner}"),
            kind,
            time: timeline::Time::span(1_000, 2_800),
            certainty: timeline::Certainty::Fixed,
            source: timeline::Source::Calendar { key: "/c/b.ics".into(), uid: owner.into(), start: 1_000, recurring: false, calendar: "c".into(), collection: "c".into(), clock: String::new() },
            can: timeline::Can::nothing(),
            privacy: timeline::Privacy::Admin,
            title: owner.into(),
            line: String::new(),
            said: String::new(),
            tone: timeline::Tone::Plain,
            colour: None,
            address: String::new(),
            owner: owner.into(),
            way: None,
            holds_time: true,
        };
        let task = |uid: &str, status: sioul_core::tasks::Status| sioul_core::tasks::Task { uid: uid.into(), status, ..Default::default() };
        let tasks = [
            task("open", sioul_core::tasks::Status::NeedsAction),
            task("going", sioul_core::tasks::Status::InProcess),
            task("done", sioul_core::tasks::Status::Completed),
            task("dropped", sioul_core::tasks::Status::Cancelled),
        ];
        assert!(closed_task_drawn(&item(timeline::Kind::Done, "done"), &tasks), "a done mark");
        assert!(closed_task_drawn(&item(timeline::Kind::Done, "elsewhere"), &tasks), "a done mark, its task not known here");
        assert!(closed_task_drawn(&item(timeline::Kind::Block, "done"), &tasks), "the block of a task done");
        assert!(closed_task_drawn(&item(timeline::Kind::Block, "dropped"), &tasks), "the block of a task given up");
        assert!(!closed_task_drawn(&item(timeline::Kind::Block, "open"), &tasks), "the block of a task to do");
        assert!(!closed_task_drawn(&item(timeline::Kind::Block, "going"), &tasks), "the block of a task under way");
        assert!(!closed_task_drawn(&item(timeline::Kind::Block, "unknown"), &tasks), "a block whose task is not known");
        assert!(!closed_task_drawn(&item(timeline::Kind::Block, ""), &tasks), "a block of no task");
        assert!(!closed_task_drawn(&item(timeline::Kind::Event, "done"), &tasks), "an appointment over stays");
        assert!(!closed_task_drawn(&item(timeline::Kind::Step, "open"), &tasks), "a step stays");
    }

    /// 0c (13 December 2026): the agenda filter's kept word on agendas that
    /// are gone. A set chosen by its button none of whose agendas is left is
    /// dropped and said (the Day, the Week and the Month showed nothing while
    /// the filter named none of it); a word that then turns nothing is taken
    /// out whole (as the hours say again); what you hid stays hidden; no word
    /// kept, nothing said.
    #[test]
    fn a_kept_filter_on_agendas_gone_clears_itself() {
        let collection = |id: &str| vdir::Collection { kind: Kind::Calendars, account: "a".into(), id: id.into(), dir: std::path::PathBuf::from(format!("/nowhere/a/{id}")), name: id.into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let work = sioul_core::agendas::agenda_of(&collection("work"), &sioul_core::config::Config::default());
        let set = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<std::collections::BTreeSet<String>>();
        let places = set(&[work.id.as_str()]);
        let agendas = &places;
        let mut view = View { filter: Some(sioul_core::agendas::Override { set: set(&["a/gone"]), ..Default::default() }), ..View::default() };
        assert!(drop_vanished_view(&mut view, agendas), "a set all gone: dropped, said");
        assert_eq!(view.filter, None, "nothing left to turn: as the hours say");
        let mut view = View { filter: Some(sioul_core::agendas::Override { set: set(&["a/gone"]), off: set(&[work.id.as_str()]), ..Default::default() }), ..View::default() };
        assert!(drop_vanished_view(&mut view, agendas));
        assert_eq!(view.filter.map(|o| (o.set, o.off)), Some((set(&[]), set(&[work.id.as_str()]))), "what you hid stays hidden");
        let mut view = View { filter: Some(sioul_core::agendas::Override { set: set(&[work.id.as_str()]), ..Default::default() }), ..View::default() };
        assert!(!drop_vanished_view(&mut view, agendas), "a set with its agenda: kept");
        assert!(view.filter.is_some());
        let mut none = View::default();
        assert!(!drop_vanished_view(&mut none, agendas) && none.filter.is_none());
        // Regression (the review of live-refresh-2, 14 December 2026): an account switched
        // off for a while keeps its calendars' places, so its set is never dropped.
        assert_eq!(place_of_dir(std::path::Path::new("/data/calendars/cloud/team")).as_deref(), Some("cloud/team"));
    }

    /// Regression (the review of live-refresh-2, 14 December 2026): the
    /// calendars the agenda filter is compared with include an account
    /// switched off for a while (`agendas::all` leaves it out): a chosen set
    /// of that account's agendas stays kept, never dropped and written back.
    #[test]
    fn an_account_switched_off_keeps_its_agendas_in_the_filter() {
        sioul_core::config::stand_ins_only();
        let off = vdir::create(Kind::Calendars, "lr2-off", "Team", None, &["VEVENT"]).unwrap();
        let place = sioul_core::agendas::place(&off);
        assert!(calendars_kept().contains(&place));
        vdir::set_account_off("lr2-off", true);
        assert!(!sioul_core::agendas::all(&sioul_core::config::Config::default()).iter().any(|a| a.id == place), "out of the pages");
        assert!(calendars_kept().contains(&place), "still a calendar kept here");
        let mut view = View { filter: Some(sioul_core::agendas::Override { set: [place.clone()].into_iter().collect(), ..Default::default() }), ..View::default() };
        assert!(!drop_vanished_view(&mut view, &calendars_kept()), "the set kept while its account is off");
        assert!(view.filter.is_some_and(|o| o.set.contains(&place)));
        vdir::set_account_off("lr2-off", false);
        let _ = std::fs::remove_dir_all(&off.dir);
        let _ = std::fs::remove_file(off.state_path());
    }

    /// A calendar already named after its person: whole words alone (review of 3346ff96).
    #[test]
    fn a_calendar_names_its_person_by_whole_words() {
        assert!(names_person("Léa", "Léa") && names_person("LÉA's school", "Léa") && names_person("Kim Lee: lessons", "kim lee"));
        assert!(!names_person("Samba lessons", "Sam") && !names_person("Lessons", "") && !names_person("Lessons", "Kim"));
    }

    /// An event marked busy whose title holds a word the person gave its
    /// agenda in an availability says so under its Busy, naming that
    /// availability; another agenda's, one not marked busy, or a title
    /// without the word, nothing.
    #[test]
    fn a_placeholder_says_which_busy_times_leave_it_out() {
        use sioul_core::availability::{Audience, Availability};
        let mut config = sioul_core::config::Config::default();
        let mut for_sam = Availability::new("For Sam", vec!["cloud/bookings".into()], Audience::Person);
        for_sam.not_busy.insert("cloud/bookings".into(), vec!["Indisponible".into()]);
        let mut clients = Availability::new("Clients", vec!["cloud/bookings".into()], Audience::Booking);
        clients.not_busy.clear();
        config.agenda.availabilities = vec![for_sam, clients];
        let closed = Occurrence { agenda: "cloud/bookings".into(), summary: "indisponible".into(), start: 0, end: 3_600, ..Occurrence::default() };
        assert_eq!(left_out_line(&closed, &config), crate::backend::say("busy-left-out", &[("names", "For Sam".into())]), "the booking tool's availability still counts it");
        assert_eq!(left_out_line(&Occurrence { summary: "Coupe".into(), ..closed.clone() }, &config), "");
        assert_eq!(left_out_line(&Occurrence { agenda: "cloud/personal".into(), ..closed.clone() }, &config), "");
        assert_eq!(left_out_line(&Occurrence { transparent: true, ..closed }, &config), "", "free already: nothing to say");
    }

    /// Every file under `dir`, with its length and time: what a run wrote, compared.
    fn files(dir: &std::path::Path) -> Vec<(std::path::PathBuf, u64, Option<std::time::SystemTime>)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
                let path = entry.path();
                match entry.metadata() {
                    Ok(meta) if meta.is_dir() => stack.push(path),
                    Ok(meta) => out.push((path, meta.len(), meta.modified().ok())),
                    Err(_) => {}
                }
            }
        }
        out.sort();
        out
    }

    /// Just after a write, while its re-plan is due, the days wait for it:
    /// today is never drawn from the older plan beside the newer calendars, a
    /// dragged step at both its times (review of 3a2fbd4, later 4). The writer
    /// itself makes the re-plan due, before any job starts (review of
    /// 590eb18, later 12): a drag's write, then the agenda's run.
    /// The ongoing round's stand-ins in a calendar of their own, from Monday 2
    /// November of `year` (a Monday as in 2026, far from the other tests' days;
    /// each test its own year: they run side by side in the same folders): a
    /// month-long timed event, a dentist, an evening past midnight, a trip over
    /// three days, five at once on the Friday and the Saturday (two of them
    /// whole days). Each uid starts with "ongoing-".
    /// The tests of `ongoing_calendar` one at a time: their events share UIDs,
    /// and the agenda keeps one event per UID across calendars.
    static ONGOING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn ongoing_calendar(name: &str, year: i16) -> (sioul_core::vdir::Collection, jiff::civil::Date) {
        let zone = sioul_core::zone::current();
        let base = jiff::civil::date(year, 11, 2);
        assert_eq!(base.weekday(), jiff::civil::Weekday::Monday);
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, name, None, &["VEVENT"]).unwrap();
        let utc = |day: i64, hour: i8, minute: i8| base.checked_add(jiff::Span::new().days(day)).unwrap().at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let date = |day: i64| base.checked_add(jiff::Span::new().days(day)).unwrap().strftime("%Y%m%d").to_string();
        let timed: [(&str, &str, (i64, i8, i8), (i64, i8, i8)); 6] = [
            ("residency", "Residency", (0, 10, 0), (28, 10, 15)),
            ("dentist", "Dentist", (1, 11, 0), (1, 12, 0)),
            ("concert", "Concert", (1, 22, 0), (2, 2, 0)),
            ("trip", "Trip to the coast", (2, 8, 0), (4, 19, 0)),
            ("exhibition", "Exhibition", (3, 9, 0), (13, 18, 0)),
            ("course", "Course", (3, 14, 0), (7, 12, 0)),
        ];
        let file = |uid: &str, title: &str, start: String, end: String| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:ongoing-{uid}\r\n{start}\r\n{end}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        for (uid, title, (d0, h0, m0), (d1, h1, m1)) in timed {
            std::fs::write(calendar.dir.join(format!("{uid}.ics")), file(uid, title, format!("DTSTART:{}", utc(d0, h0, m0)), format!("DTEND:{}", utc(d1, h1, m1)))).unwrap();
        }
        // Whole days: the guests Friday to Sunday, a holiday Saturday to Monday (DTEND the day after).
        for (uid, title, first, after) in [("guests", "Guests", 4, 7), ("holiday", "Holiday", 5, 8)] {
            std::fs::write(calendar.dir.join(format!("{uid}.ics")), file(uid, title, format!("DTSTART;VALUE=DATE:{}", date(first)), format!("DTEND;VALUE=DATE:{}", date(after)))).unwrap();
        }
        (calendar, base)
    }

    /// The agenda's JSON for `days` days from `from`, as the page asks for them,
    /// `calendar` alone shown (`OwnAgenda`).
    fn ongoing_shown(own: &OwnAgenda, calendar: &sioul_core::vdir::Collection, from: jiff::civil::Date, days: i64) -> serde_json::Value {
        let shared = Arc::new(Shared::default());
        if let Ok(mut state) = shared.pim.lock() {
            state.from = from;
            state.days = days;
            state.upcoming = false;
            state.comes = days == 15;
        }
        own.look(&shared, &[calendar])
    }

    /// A placed row's uid ("residency" for "ongoing-residency"), "" for another's.
    fn ongoing_uid(row: &serde_json::Value) -> String {
        row["item"]["source"]["uid"].as_str().and_then(|u| u.strip_prefix("ongoing-")).unwrap_or_default().to_string()
    }

    /// The uid of a spanning event by its item's id (the JSON's `spans`).
    fn span_uid(shown: &serde_json::Value, id: &serde_json::Value) -> String {
        shown["spans"].as_array().into_iter().flatten().find(|e| e["item"]["id"] == *id).map(ongoing_uid).unwrap_or_default()
    }

    /// Each day's `field` rows' uids among the stand-ins.
    fn ongoing_rows(shown: &serde_json::Value, pick: &dyn Fn(&serde_json::Value) -> Vec<serde_json::Value>) -> Vec<Vec<String>> {
        shown["days"].as_array().unwrap().iter().map(|d| pick(d).iter().map(ongoing_uid).filter(|u| !u.is_empty()).collect()).collect()
    }

    /// What comes (the ongoing round, item 1): an event over several days is one
    /// row, on its first day, its whole span under its title; every day it covers
    /// has its line in its lane; its end mark on its last day; five at once take
    /// three lanes and "+2"; a list starting after it began says "Ongoing since".
    #[test]
    fn what_comes_writes_an_event_over_several_days_once() {
        // Its own calendar alone, whatever other tests leave in the stand-in home (`OwnAgenda`).
        let own = OwnAgenda::new("Ongoing comes");
        let _one = ONGOING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (calendar, base) = ongoing_calendar("Ongoing comes", 2099);
        let shown = ongoing_shown(&own, &calendar, base, 15);
        let comes = ongoing_rows(&shown, &|d| d["comes"]["rows"].as_array().cloned().unwrap_or_default());
        // The repeated copies gone: only the dentist among What comes' own rows.
        assert_eq!(comes.iter().flatten().collect::<Vec<_>>(), ["dentist"], "{comes:?}");
        let through = |i: usize| shown["days"][i]["through"].clone();
        let marks = |i: usize| through(i)["rows"].as_array().cloned().unwrap_or_default().iter().map(|r| (span_uid(&shown, &r["id"]), r["mark"].as_str().unwrap_or_default().to_string(), r["line"].as_str().unwrap_or_default().to_string())).filter(|r| !r.0.is_empty()).collect::<Vec<_>>();
        // Each event's first row once over the fifteen days, on its own first day.
        let firsts: Vec<(usize, String)> = (0..15).flat_map(|i| marks(i).into_iter().filter(|r| r.1 == "first").map(move |r| (i, r.0))).collect();
        assert_eq!(firsts, [(0, "residency".to_string()), (1, "concert".into()), (2, "trip".into()), (3, "exhibition".into()), (3, "course".into()), (4, "guests".into()), (5, "holiday".into())]);
        // Its whole span, in the session's words (sioul-core's tests read them in English and French).
        let span = |words: &str, parts: &[&str]| words.contains('→') && parts.iter().all(|p| words.contains(p));
        assert!(span(&marks(0)[0].2, &["10:00", "30", "10:15"]), "{:?}", marks(0));
        assert!(span(&marks(1)[0].2, &["22:00", "02:00", "("]), "{:?}", marks(1));
        // The end marks, on the last days: the concert's and the trip's, the guests' and the holiday's, the course's, the exhibition's.
        let ends: Vec<(usize, String)> = (0..15).flat_map(|i| marks(i).into_iter().filter(|r| r.1 == "end").map(move |r| (i, r.0))).collect();
        assert_eq!(ends, [(2, "concert".to_string()), (4, "trip".into()), (6, "guests".into()), (7, "holiday".into()), (7, "course".into()), (13, "exhibition".into())]);
        // The line: on every day it covers, in its lane; first and last marked.
        let lines = |i: usize| through(i)["lines"].as_array().cloned().unwrap_or_default().iter().map(|l| (l["uid"].as_str().unwrap_or_default().trim_start_matches("ongoing-").to_string(), l["lane"].as_u64().unwrap_or(9), l["first"] == true, l["last"] == true)).collect::<Vec<_>>();
        for i in 0..15 {
            assert!(lines(i).contains(&("residency".to_string(), 0, i == 0, false)), "day {i}: {:?}", lines(i));
        }
        let trip: Vec<bool> = (0..6).map(|i| lines(i).iter().any(|l| l.0 == "trip")).collect();
        assert_eq!(trip, [false, false, true, true, true, false]);
        assert!(lines(4).contains(&("trip".to_string(), 2, false, true)), "its end on its last day");
        // Five at once on Friday: three lanes, "+2".
        assert_eq!(lines(4).iter().map(|l| l.1).collect::<Vec<_>>(), [0, 1, 2]);
        assert_eq!(through(4)["more"], 2);
        // What « 2 more » opens (review 32 R32-17): the course and the guests, each by the id its event has among `spans`.
        let beyond: Vec<String> = through(4)["beyond"].as_array().cloned().unwrap_or_default().iter().map(|id| span_uid(&shown, id)).collect();
        assert_eq!(beyond, ["course", "guests"]);
        // Each event once among the events the lines open.
        let mut spans: Vec<String> = shown["spans"].as_array().unwrap().iter().map(ongoing_uid).filter(|u| !u.is_empty()).collect();
        spans.sort();
        assert_eq!(spans, ["concert", "course", "exhibition", "guests", "holiday", "residency", "trip"]);
        // From Wednesday 11 November: "Ongoing since" on its first day.
        let later = ongoing_shown(&own, &calendar, base.checked_add(jiff::Span::new().days(9)).unwrap(), 15);
        let since: Vec<(String, String, String)> = later["days"][0]["through"]["rows"].as_array().unwrap().iter().map(|r| (span_uid(&later, &r["id"]), r["mark"].as_str().unwrap().to_string(), r["line"].as_str().unwrap().to_string())).collect();
        let ongoing_since = |first: jiff::civil::Date, last: jiff::civil::Date| {
            let tr = tr();
            let mut args = sioul_core::i18n::args();
            args.set("start", sioul_core::ongoing::short_day(tr, first));
            args.set("end", sioul_core::ongoing::short_day(tr, last));
            tr.text("agenda-ongoing-since", Some(&args))
        };
        let day = |n: i64| base.checked_add(jiff::Span::new().days(n)).unwrap();
        assert_eq!(since, [("residency".to_string(), "since".to_string(), ongoing_since(day(0), day(28))), ("exhibition".into(), "since".into(), ongoing_since(day(3), day(13)))]);
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// What comes and the Month are for events (the person's word of 15 December 2026): an
    /// appointment is there; a task's date asked is not, whoever the task is
    /// assigned to (one of the person's, one given to someone else); a task with
    /// a date asked stays in Tasks.
    #[test]
    fn what_comes_lists_events_never_tasks() {
        let _view = view_read();
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Comes events", None, &["VEVENT", "VTODO"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        let base = jiff::civil::date(2092, 4, 7);
        let zone = sioul_core::zone::current();
        let utc = |hour: i8| base.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        std::fs::write(calendar.dir.join("printer-visit.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:printer-visit\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Visit the printer\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(10), utc(11))).unwrap();
        let todo = |uid: &str, title: &str, more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nSUMMARY:{title}\r\nDUE;VALUE=DATE:20920409\r\n{more}END:VTODO\r\nEND:VCALENDAR\r\n");
        std::fs::write(calendar.dir.join("brochure.ics"), todo("brochure", "Send the brochure", "")).unwrap();
        std::fs::write(calendar.dir.join("flyer.ics"), todo("flyer", "Fix the flyer", "ATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:someone.else@example.net\r\n")).unwrap();
        let shown = |days: i64, comes: bool| {
            let shared = Arc::new(Shared::default());
            if let Ok(mut state) = shared.pim.lock() {
                state.from = base;
                state.days = days;
                state.upcoming = false;
                state.comes = comes;
            }
            made(&shared).0
        };
        for (what, text) in [("What comes", shown(COMES_FIRST_DAYS, true)), ("the Month", shown(42, false))] {
            assert!(text.contains("Visit the printer"), "{what}: the appointment");
            assert!(!text.contains("Send the brochure") && !text.contains("Fix the flyer"), "{what}: no task's date asked");
        }
    }

    /// A turn of the agenda filter (15 December 2026: seconds on a phone): queued
    /// on the window's thread with no file read or written, then written by the
    /// writer in the order pressed: an agenda turned off then on again is shown.
    #[test]
    fn a_turn_is_queued_without_io_and_written_in_its_order() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let _ = std::fs::remove_file(view_path());
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Turned agenda", None, &["VEVENT"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        let place = sioul_core::agendas::place(&calendar);
        let shared = Shared::default();
        queue_turn(&shared, Turned { ids: vec![place.clone()], on: false, by_hand: true });
        assert!(!view_path().exists(), "pressed: nothing written yet");
        queue_turn(&shared, Turned { ids: vec![place.clone()], on: true, by_hand: true });
        queue_turn(&shared, Turned { ids: vec![place.clone()], on: false, by_hand: true });
        assert!(!view_path().exists(), "three presses: still nothing written");
        assert_eq!(write_turns(&shared), "");
        assert!(shared.agenda_turns.lock().unwrap().is_empty(), "the queue drained");
        assert!(filter_now().hidden_in_agenda_full().contains(&place), "the last press holds: off");
        queue_turn(&shared, Turned { ids: vec![place.clone()], on: true, by_hand: true });
        assert_eq!(write_turns(&shared), "");
        assert!(!filter_now().hidden_in_agenda_full().contains(&place), "on again");
        let _ = std::fs::remove_file(view_path());
    }

    /// Show's « Tasks with a date » (the person's word of 15 December 2026):
    /// off, What comes and the Month list no task; on, the person's own open
    /// task with a date asked is listed at its date in both, a task done never
    /// (another's never either: `dated::of_tasks`, tested in sioul-core).
    #[test]
    fn what_comes_lists_dated_tasks_when_show_says_so() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let _ = std::fs::remove_file(view_path());
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Comes dated", None, &["VEVENT", "VTODO"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        let base = jiff::civil::date(2093, 5, 4);
        let todo = |uid: &str, title: &str, more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\nSUMMARY:{title}\r\nDUE;VALUE=DATE:20930506\r\n{more}END:VTODO\r\nEND:VCALENDAR\r\n");
        std::fs::write(calendar.dir.join("renew-pass.ics"), todo("renew-pass", "Renew the pass", "")).unwrap();
        std::fs::write(calendar.dir.join("old-form.ics"), todo("old-form", "Fill the old form", "STATUS:COMPLETED\r\nCOMPLETED:20260102T000000Z\r\n")).unwrap();
        let shown = |days: i64, comes: bool| {
            let shared = Arc::new(Shared::default());
            if let Ok(mut state) = shared.pim.lock() {
                state.from = base;
                state.days = days;
                state.upcoming = false;
                state.comes = comes;
            }
            made(&shared).0
        };
        for (what, text) in [("What comes", shown(COMES_FIRST_DAYS, true)), ("the Month", shown(42, false))] {
            assert!(!text.contains("Renew the pass"), "{what}, off: no task");
        }
        assert_eq!(set_view(r#"{"dated_tasks": true}"#), "");
        assert!(read_view().dated_tasks);
        for (what, text) in [("What comes", shown(COMES_FIRST_DAYS, true)), ("the Month", shown(42, false))] {
            assert!(text.contains("Renew the pass"), "{what}, on: the person's task with a date asked");
            assert!(!text.contains("Fill the old form"), "{what}, on: never a task done");
        }
        let _ = std::fs::remove_file(view_path());
    }

    /// What comes, all of it (8 November 2026): never cut at two weeks; its days are
    /// those that hold something; past them, `next` names the first day of the next
    /// event for the list to load on to as it is scrolled, and "Nothing planned ahead"
    /// is said only when nothing comes later either.
    #[test]
    fn what_comes_names_the_next_day_past_its_days() {
        // Its own calendar alone: a series that repeats for ever, in any other calendar, was its
        // next day (`OwnAgenda`).
        let own = OwnAgenda::new("Comes later");
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Comes later", None, &["VEVENT"]).unwrap();
        let base = jiff::civil::date(2091, 3, 5);
        let zone = sioul_core::zone::current();
        let far = base.checked_add(jiff::Span::new().days(100)).unwrap();
        let utc = |hour: i8| far.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let file = calendar.dir.join("comes-later.ics");
        std::fs::write(&file, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:comes-later\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Far appointment\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(10), utc(11))).unwrap();
        let shown = |days: i64| {
            let shared = Arc::new(Shared::default());
            if let Ok(mut state) = shared.pim.lock() {
                state.from = base;
                state.days = days;
                state.upcoming = false;
                state.comes = true;
            }
            own.look(&shared, &[&calendar])
        };
        // A month: nothing in it, the appointment named as what comes next, nothing said empty.
        let month = shown(31);
        assert_eq!((month["comes"].clone(), month["count"].clone(), month["next"].clone()), (serde_json::json!(true), serde_json::json!(31), serde_json::json!(far.to_string())));
        assert!(month["days"].as_array().unwrap().is_empty(), "no empty day: {}", month["days"]);
        assert_eq!(month["sentence"], "", "nothing said empty while something comes later");
        // Loaded on to a month past it: its day, alone.
        let on = shown(131);
        let days: Vec<String> = on["days"].as_array().unwrap().iter().map(|d| d["date"].as_str().unwrap_or_default().to_string()).collect();
        assert_eq!(days, [far.to_string()]);
        assert!(on["days"][0]["comes"]["rows"].as_array().is_some_and(|r| r.iter().any(|r| r["item"]["title"] == "Far appointment")));
        // (Another test's dates asked, however far, may come next: never this appointment again.)
        assert_ne!(on["next"], serde_json::json!(far.to_string()), "nothing past it");
        // Nothing at all: said, and nothing next.
        std::fs::remove_file(&file).unwrap();
        let none = shown(31);
        assert_ne!(none["next"], serde_json::json!(far.to_string()));
        if none["next"].is_null() {
            assert_eq!(none["sentence"], tr().text("agenda-nothing-ahead", None).as_str());
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The grids (the ongoing round, item 3): in the Week, an event of 24 hours or
    /// more and one of several whole days is one bar across its days, out of the
    /// days' hours and heads; three lanes, then "+2"; the evening (four hours past
    /// midnight) keeps its two hour blocks, marked for the phone's list, which
    /// writes it once. The Day: its bars, its head lines. The Month: one bar a
    /// week's row, out of its cells' lines.
    #[test]
    fn the_grids_draw_one_bar_per_long_event() {
        // Its own calendar alone, whatever other tests leave in the stand-in home (`OwnAgenda`).
        let own = OwnAgenda::new("Ongoing grids");
        let _one = ONGOING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (calendar, base) = ongoing_calendar("Ongoing grids", 2093);
        let bars = |shown: &serde_json::Value| -> Vec<(String, u64, u64, u64, u64)> {
            shown["bars"].as_array().cloned().unwrap_or_default().iter().filter_map(|b| Some((b["uid"].as_str()?.strip_prefix("ongoing-")?.to_string(), b["row"].as_u64()?, b["from_column"].as_u64()?, b["to_column"].as_u64()?, b["lane"].as_u64()?))).collect()
        };
        let bar = |uid: &str, row, from, to, lane| (uid.to_string(), row, from, to, lane);
        let week = ongoing_shown(&own, &calendar, base, 7);
        assert_eq!(bars(&week), [bar("residency", 0, 0, 6, 0), bar("trip", 0, 2, 4, 1), bar("exhibition", 0, 3, 6, 2), bar("holiday", 0, 5, 6, 1)], "the course and the guests in lanes 4 and 5");
        assert_eq!(week["bars_more"], serde_json::json!([0, 0, 0, 1, 2, 2, 2]));
        // Out of the days' hours and heads: the evening's two blocks and the dentist alone there.
        let drawn = ongoing_rows(&week, &|d| [d["head"].as_array().cloned().unwrap_or_default(), d["timed"].as_array().cloned().unwrap_or_default()].concat());
        assert_eq!(drawn, [vec![], vec!["dentist".to_string(), "concert".into()], vec!["concert".to_string()], vec![], vec![], vec![], vec![]]);
        let marked: Vec<bool> = week["days"].as_array().unwrap().iter().flat_map(|d| d["timed"].as_array().cloned().unwrap_or_default()).filter(|r| !ongoing_uid(r).is_empty()).map(|r| r["spans"] == true).collect();
        assert_eq!(marked, [false, true, true], "the evening's blocks marked for the list, the dentist not");
        // The list's model there too, for a phone's Week list.
        assert!(week["days"].as_array().unwrap().iter().all(|d| d["through"]["lines"].as_array().is_some_and(|l| l.iter().any(|l| l["uid"] == "ongoing-residency"))));
        // The Day, Tuesday 10 November: its two bars, their head lines.
        let day = ongoing_shown(&own, &calendar, base.checked_add(jiff::Span::new().days(8)).unwrap(), 1);
        assert_eq!(bars(&day), [bar("residency", 0, 0, 0, 0), bar("exhibition", 0, 0, 0, 1)]);
        assert!(day["bars"].as_array().unwrap().iter().all(|b| b["cut_before"] == true && b["cut_after"] == true && b["line"].as_str().is_some_and(|l| l.contains(b["title"].as_str().unwrap_or("?")))), "{}", day["bars"]);
        // The Month, six weeks from Monday 26 October: the month-long event once per week's row.
        let month = ongoing_shown(&own, &calendar, base.checked_sub(jiff::Span::new().days(7)).unwrap(), 42);
        let residency: Vec<_> = bars(&month).into_iter().filter(|b| b.0 == "residency").map(|b| (b.1, b.2, b.3)).collect();
        assert_eq!(residency, [(1, 0, 6), (2, 0, 6), (3, 0, 6), (4, 0, 6), (5, 0, 0)]);
        let lines = ongoing_rows(&month, &|d| d["lines"].as_array().cloned().unwrap_or_default());
        assert_eq!(lines.iter().flatten().collect::<Vec<_>>(), ["dentist", "concert", "concert"], "the cells' lines: no bar's copy, the evening on its two days");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    #[test]
    fn the_days_wait_for_the_replan_after_a_write() {
        let _view = view_read();
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Replan wait", None, &["VEVENT"]).unwrap();
        let file = calendar.dir.join("moved.ics");
        vdir::write_item(&file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:replan-wait\r\nDTSTART:20991001T090000Z\r\nDTEND:20991001T100000Z\r\nSUMMARY:Moved\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let shared = Arc::new(Shared::default());
        if let Ok(mut state) = shared.pim.lock() {
            state.from = Zoned::now().date();
            state.days = 7;
        }
        shared.agenda_asked.store(true, Ordering::Relaxed);
        work::publish_now(&shared);
        assert!(run(&shared).days.is_some(), "no re-plan due: the days");
        // A drag's write after the plan, by its own writer: its re-plan due, not published yet.
        let at = |h: i8| jiff::civil::date(2099, 10, 1).at(h, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let key = file.display().to_string();
        assert!(matches!(crate::pim::move_written(&shared, &key, at(9), at(11), at(12), false), Ok(Some(_))));
        assert!(work::plan_shown().is_some_and(|p| !p.current()));
        assert!(run(&shared).days.is_none(), "the re-plan due: the days shown stay");
        shared.replan_due.store(false, Ordering::SeqCst);
        assert!(run(&shared).days.is_some(), "published: drawn again");
        work::forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The tasks read from disk while the plan is older than a write: once a
    /// write, whatever the agenda's runs meanwhile (review of 3a2fbd4, later 15).
    #[test]
    fn the_tasks_are_read_once_a_write() {
        sioul_core::config::stand_ins_only();
        let kept = std::sync::Mutex::new(None);
        let stamp = timeline::Stamp::now();
        TASK_READS.with(|n| n.set(0));
        let first = tasks_read_in(&kept, stamp);
        let again = tasks_read_in(&kept, stamp);
        assert_eq!(TASK_READS.with(std::cell::Cell::get), 1, "read once for one write");
        assert!(Arc::ptr_eq(&first, &again));
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Read once", None, &["VTODO"]).unwrap();
        let (zone, now) = (TimeZone::system(), Zoned::now());
        let edit = sioul_core::tasks::TaskEdit { title: "Read once".into(), ..sioul_core::tasks::TaskEdit::default() };
        vdir::write_item(&list.dir.join("read-once.ics"), &sioul_core::tasks::new_task(&edit, "read-once", &zone, &now).unwrap()).unwrap();
        let after = tasks_read_in(&kept, timeline::Stamp::now());
        assert_eq!(TASK_READS.with(std::cell::Cell::get), 2, "read again after a write");
        assert!(after.iter().any(|t| t.uid == "read-once"), "the new task in it");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// An event's card reads its own file, wherever it opens: the time asked
    /// of a repeating one, the next time it comes when none is asked; its
    /// notes, the time kept around it; none while its deletion waits for Undo
    /// (the unified agenda, part 3).
    #[test]
    fn an_event_s_card_reads_its_own_file() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Card file", None, &["VEVENT"]).unwrap();
        let (now, zone) = (Zoned::now(), TimeZone::system());
        let at = |date: jiff::civil::Date, hour: i8| date.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let days = |date: jiff::civil::Date, n: i64| date.checked_add(jiff::Span::new().days(n)).unwrap();
        // A hundred days ahead: never the first thing of another test's tomorrow. Its five days on
        // one clock: the series is written in UTC, so across a change to or from summer time its
        // times move an hour on the local clock, and the time asked (9:00 here) is no time of it
        // (the test failed on 16 December 2026, a hundred days before the change of 28 March 2027).
        let mut tomorrow = days(now.date(), 100);
        while at(tomorrow, 9).offset() != at(days(tomorrow, 5), 9).offset() {
            tomorrow = days(tomorrow, 7);
        }
        let utc = |z: Zoned| z.with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let file = calendar.dir.join("card-weekly.ics");
        std::fs::write(&file, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:card-weekly\r\nDTSTART:{}\r\nDTEND:{}\r\nRRULE:FREQ=DAILY;COUNT=5\r\nSUMMARY:Card standup\r\nLOCATION:Room 2\r\nCATEGORIES:Admin,visio\r\nDESCRIPTION:Bring the notes.\r\nX-SIOUL-BEFORE:10\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(at(tomorrow, 9)), utc(at(tomorrow, 10)))).unwrap();
        let shared = Arc::new(Shared::default());
        let key = file.display().to_string();
        let third = at(tomorrow.checked_add(jiff::Span::new().days(2)).unwrap(), 9).timestamp().as_second();
        let card: serde_json::Value = serde_json::from_str(&event_card(&shared, &key, third)).unwrap();
        assert_eq!(card["start"], third, "the time asked");
        assert_eq!((card["summary"].as_str(), card["location"].as_str(), card["notes"].as_str()), (Some("Card standup"), Some("Room 2"), Some("Bring the notes.")));
        assert_eq!(card["categories"], serde_json::json!(["Admin", "visio"]), "its categories, for their looks");
        assert_eq!((card["recurring"].as_bool(), card["before"].as_u64()), (Some(true), Some(10)), "it repeats; ten minutes kept before it");
        assert!(card["when"].as_str().is_some_and(|w| w.contains("09:00")), "{}", card["when"]);
        let next: serde_json::Value = serde_json::from_str(&event_card(&shared, &key, 0)).unwrap();
        assert_eq!(next["start"], at(tomorrow, 9).timestamp().as_second(), "none asked: the next time it comes");
        assert_eq!(event_card(&shared, &key, third + 60), "{}", "no time of it then");
        // That time moved "only this time" (here or on the other device): its card follows it (review of 590eb18, later 7).
        let text = std::fs::read_to_string(&file).unwrap();
        let later = third + 2 * 3_600;
        std::fs::write(&file, sioul_core::agenda::moved(&text, third, later, later + 3_600, true, &zone).unwrap()).unwrap();
        let moved: serde_json::Value = serde_json::from_str(&event_card(&shared, &key, third)).unwrap();
        assert_eq!(moved["start"], later, "the time asked, where it went: {moved}");
        crate::mail::wait_to_remove(&shared, file.clone());
        assert_eq!(event_card(&shared, &key, third), "{}", "its deletion waits for Undo: no card");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An event's card whole, as `ask("event-card")` makes it off the window's
    /// thread (the event card's step 3): its card and its reminder together; a
    /// single event moved since it opened read at its new time; gone, an empty
    /// card; and the card's QML calls none of the synchronous readers it took
    /// the place of.
    #[test]
    fn an_event_s_card_is_read_whole_off_the_window_s_thread() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Card whole", None, &["VEVENT"]).unwrap();
        let file = calendar.dir.join("card-whole.ics");
        let day = Zoned::now().date().checked_add(jiff::Span::new().days(100)).unwrap();
        let start = day.at(9, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap();
        let stamp = |z: &Zoned| z.strftime("%Y%m%dT%H%M%SZ").to_string();
        let end = start.checked_add(jiff::Span::new().hours(1)).unwrap();
        std::fs::write(&file, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:card-whole\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Whole\r\nCATEGORIES:Santé\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", stamp(&start), stamp(&end))).unwrap();
        let shared = Arc::new(Shared::default());
        let key = file.display().to_string();
        let at = start.timestamp().as_second();
        let whole: serde_json::Value = serde_json::from_str(&event_card_whole(&shared, &key, at, false)).unwrap();
        assert_eq!((whole["card"]["summary"].as_str(), whole["card"]["start"].as_i64()), (Some("Whole"), Some(at)), "{whole}");
        assert_eq!(whole["card"]["categories"], serde_json::json!(["Santé"]));
        assert_eq!(whole["form"]["edit"]["title"], "Whole", "its form's fields, for the pills' editors: {whole}");
        assert!(whole["calendars"].is_array() && whole["categories"].is_array() && whole["card"]["area"].is_string(), "{whole}");
        assert!(whole["reminder"].is_object(), "its reminder with it: {whole}");
        assert_eq!(whole["invitation"], "", "no meeting: no invitation read");
        // Asked at a time it no longer has: none, unless it moved since it opened.
        let elsewhere: serde_json::Value = serde_json::from_str(&event_card_whole(&shared, &key, at + 60, false)).unwrap();
        assert_eq!(elsewhere["card"], serde_json::json!({}));
        let moved: serde_json::Value = serde_json::from_str(&event_card_whole(&shared, &key, at + 60, true)).unwrap();
        assert_eq!(moved["card"]["start"].as_i64(), Some(at), "moved: read at its next time");
        // The card's QML reads through `ask` alone.
        let qml = include_str!("../qml/EventCard.qml");
        for reader in ["sioul.eventCard(", "sioul.eventReminder(", "sioul.eventPairing(", "sioul.appointmentView(", "sioul.invitationOf(", "sioul.refusedOf(", "sioul.invitationLine(", "sioul.eventForm(", "sioul.calendars(", "sioul.reminderChoices(", "sioul.setEventStatus(", "sioul.setEventReminder(", "sioul.setEventBusy(", "sioul.checkItem(", "sioul.saveEvent("] {
            assert!(!qml.contains(reader), "EventCard.qml calls {reader} on the window's thread");
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The time's pill: short, "today" and "tomorrow", a whole day, several days, another year.
    #[test]
    fn the_time_s_pill_is_short() {
        let zone = TimeZone::UTC;
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let now = at("2099-12-16T08:00");
        let pill = |from: &str, to: &str, whole: bool| when_pill(at(from), at(to), whole, &zone, now);
        let short = |d: &str| tr().day_short(d.parse().unwrap());
        assert_eq!(pill("2099-12-18T16:00", "2099-12-18T16:45", false), format!("{} · 16:00 – 16:45", short("2099-12-18")));
        assert_eq!(pill("2099-12-16T16:00", "2099-12-16T16:45", false), format!("{} · 16:00 – 16:45", tr().text("agenda-today", None)));
        assert_eq!(pill("2099-12-17T00:00", "2099-12-18T00:00", true), tr().text("agenda-tomorrow", None));
        assert_eq!(pill("2099-12-20T00:00", "2099-12-22T00:00", true), format!("{} – {}", short("2099-12-20"), short("2099-12-21")));
        assert_eq!(pill("2099-12-20T22:00", "2099-12-21T00:00", false), format!("{} · 22:00 – 00:00", short("2099-12-20")), "until midnight: one day");
        assert_eq!(pill("2099-12-20T22:00", "2099-12-21T01:00", false), format!("{} 22:00 – {} 01:00", short("2099-12-20"), short("2099-12-21")));
        assert!(pill("2100-01-04T09:00", "2100-01-04T10:00", false).contains("2100"));
    }

    /// An invitation you declined says so on its card, so that it offers no
    /// leg; one declined by another guest does not (review of ab7daa4, later 15).
    #[test]
    fn an_invitation_you_declined_says_so_on_its_card() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Card declined", None, &["VEVENT"]).unwrap();
        let file = calendar.dir.join("card-declined.ics");
        // A hundred days ahead, its time asked: within the card's reach whatever the day.
        let day = Zoned::now().date().checked_add(jiff::Span::new().days(100)).unwrap();
        let start = day.at(9, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap();
        let utc = |z: &Zoned| z.strftime("%Y%m%dT%H%M%SZ").to_string();
        std::fs::write(&file, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:card-declined\r\nDTSTAMP:20261020T100000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Board review\r\nORGANIZER:mailto:chair@example.org\r\nATTENDEE;PARTSTAT=DECLINED:mailto:me.home@example.org\r\nATTENDEE;PARTSTAT=ACCEPTED:mailto:other@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(&start), utc(&start.checked_add(jiff::Span::new().hours(1)).unwrap()))).unwrap();
        let (shared, key) = (Shared::default(), file.display().to_string());
        let at = start.timestamp().as_second();
        let card = |own: Vec<String>| -> serde_json::Value { serde_json::from_str(&event_card_as(&shared, &key, at, &|| own.clone())).unwrap() };
        assert_eq!(card(vec!["Me.Home@example.org".into()])["declined"], true, "declined by you");
        assert_eq!(card(vec!["other@example.org".into()])["declined"], false, "declined by someone else");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An event on another clock says both its times on its card: here, and
    /// there ("… · 15:00 – 16:00 here · 09:00 – 10:00 New York").
    #[test]
    fn an_event_card_says_both_its_times() {
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Card two clocks", None, &["VEVENT"]).unwrap();
        let file = calendar.dir.join("card-two-clocks.ics");
        let day = Zoned::now().date().checked_add(jiff::Span::new().days(100)).unwrap();
        let new_york = TimeZone::get("America/New_York").unwrap();
        let start = day.at(9, 0, 0, 0).to_zoned(new_york.clone()).unwrap();
        let edit = agenda::EventEdit { title: "Board".into(), start: format!("{day}T09:00"), end: format!("{day}T10:00"), clock: "America/New_York".into(), ..agenda::EventEdit::default() };
        std::fs::write(&file, agenda::new_event(&edit, &sioul_core::zone::current()).unwrap()).unwrap();
        let (shared, key) = (Shared::default(), file.display().to_string());
        let card: serde_json::Value = serde_json::from_str(&event_card_as(&shared, &key, start.timestamp().as_second(), &Vec::new)).unwrap();
        let when = card["when"].as_str().unwrap_or_default();
        let here = start.with_time_zone(sioul_core::zone::current());
        if sioul_core::zone::name_of(&sioul_core::zone::current(), start.timestamp()) != "America/New_York" {
            let shown = format!("{} – {}", here.strftime("%H:%M"), here.checked_add(jiff::Span::new().hours(1)).unwrap().strftime("%H:%M"));
            assert!(when.contains(&format!(" · {shown} ")) && when.ends_with(" · 09:00 – 10:00 New York"), "{when}");
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Show's file and the agenda filter (a set chosen hides every other
    /// agenda), the stand-in state's own: one test at a time writes them
    /// (`view_held`), and those that read days through them wait for it
    /// (`view_read`), so that no test's calendar is hidden by another's set.
    static VIEW: std::sync::RwLock<()> = std::sync::RwLock::new(());

    pub(crate) fn view_held() -> std::sync::RwLockWriteGuard<'static, ()> {
        VIEW.write().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn view_read() -> std::sync::RwLockReadGuard<'static, ()> {
        VIEW.read().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A test of What comes or of the days that counts what they show sees
    /// its own calendars alone (TODO 15az). They read every calendar of the
    /// stand-in home and its health file, where other tests write series that
    /// repeat for ever, events of this week and daily medicines: the Agenda's
    /// tests failed so in every full local run of 15 December 2026, and pass
    /// alone. It holds the health tests' files, the health file taken away
    /// (one a test needs is written after), and Show's file (`view_held`); it
    /// gives its thread a configuration of its own (`backend::TEST_CONFIG`)
    /// that keeps a set of the test's calendars alone, chosen again before
    /// each look (`choose`), so that a calendar another test makes meanwhile
    /// is left out too. Your word on the filter taken back when it ends.
    struct OwnAgenda {
        root: std::path::PathBuf,
        name: String,
        _view: std::sync::RwLockWriteGuard<'static, ()>,
        _health: std::sync::MutexGuard<'static, ()>,
    }

    impl OwnAgenda {
        fn new(name: &str) -> OwnAgenda {
            sioul_core::config::stand_ins_only();
            // The order every agenda test takes them in: the health tests' files, then Show's.
            let health = crate::health::health_files_held();
            let view = view_held();
            let _ = std::fs::remove_file(sioul_core::health::Health::default_path());
            let root = sioul_core::config::data_dir().join(format!("own-agenda-{}-{}", sioul_core::config::slug(name), std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let config = root.join("config.toml");
            std::fs::write(&config, "").unwrap();
            crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config));
            OwnAgenda { root, name: name.to_string(), _view: view, _health: health }
        }

        /// `calendars` alone shown from now: a set of them kept and chosen, as its button does.
        fn choose(&self, calendars: &[&sioul_core::vdir::Collection]) {
            let places = calendars.iter().map(|c| sioul_core::agendas::place(c)).collect();
            assert_eq!(keep_set(&self.name, Some(places), Vec::new()), "");
            assert_eq!(use_set(&self.name), "");
        }

        /// The agenda's JSON as the page asks for it in `shared`, `calendars` alone shown.
        fn look(&self, shared: &Shared, calendars: &[&sioul_core::vdir::Collection]) -> serde_json::Value {
            self.choose(calendars);
            serde_json::from_str(&made(shared).0).unwrap()
        }
    }

    impl Drop for OwnAgenda {
        fn drop(&mut self) {
            let _ = as_the_hours_say();
            crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// A test's calendar taken out when the test ends, whatever happened:
    /// a failure leaves nothing for the next test to read.
    struct Gone(std::path::PathBuf);

    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Show is this device's: everything shown when nothing was said (or the
    /// file does not read), what is said read back, the same said again
    /// written nothing, and nothing but its own file written.
    #[test]
    fn show_is_kept_on_this_device_and_written_only_when_it_changes() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let path = view_path();
        let _ = std::fs::remove_file(&path);
        assert_eq!(read_view(), View::default());
        let all: serde_json::Value = serde_json::from_str(&view()).unwrap();
        assert_eq!(all, serde_json::json!({ "steps": true, "needs": true, "doses": true, "legs": false, "dated_tasks": false }));
        assert_eq!(set_view(r#"{"steps": true, "needs": false, "doses": true, "calendars": [{"id": "local/club", "name": "Club"}]}"#), "");
        assert_eq!(read_view(), View { needs: false, ..View::default() }, "calendars are the filter's: an older page's left aside");
        let written = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(set_view(r#"{"needs": false}"#), "", "what is not said stays shown");
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), written, "the same said again writes nothing");
        assert_eq!(set_view("not json"), tr().text("agenda-show-not-saved", None));
        std::fs::write(&path, "steps = [").unwrap();
        assert_eq!(read_view(), View::default(), "a file that does not read shows everything");
        let _ = std::fs::remove_file(&path);
    }

    /// A reader that rewrites an older Show (the agenda's job, on any thread,
    /// holding no test's lock) never writes over a newer Show written while it
    /// read: its rewrite lands only while the file still holds what it read
    /// (the flaky "the same said again writes nothing" of 2fdbb73's final
    /// pass: such a rewrite landed 19 ms after the newer Show's write).
    #[test]
    fn a_late_rewrite_never_writes_over_a_newer_show() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let path = view_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let older = "steps = true\nneeds = true\ndoses = true\ncalendars_hidden = [\"Some name\"]\n";
        std::fs::write(&path, older).unwrap();
        // A reader reads the older Show; then Show is changed; then the reader's rewrite comes.
        let read = std::fs::read_to_string(&path).unwrap();
        write_view(&View { steps: false, ..View::default() }).unwrap();
        assert!(!write_view_over(&read, &View::default()).unwrap(), "nothing written over the newer Show");
        assert!(!read_view().steps, "the newer Show stays");
        // Still holding what it read: written.
        std::fs::write(&path, older).unwrap();
        assert!(write_view_over(older, &View::default()).unwrap());
        assert_eq!(read_view(), View::default());
        let _ = std::fs::remove_file(&path);
    }

    /// What an older Show hid, by places or by names, stays hidden for good:
    /// kept by place on this device, as Show kept it (a Sioul before reads
    /// it), whatever work's hours say, before them and after their change;
    /// ticked, one shows until work's hours change, then is hidden again;
    /// "Show again" takes it out of the list. Show's own writer, and the
    /// filter's, never touch the list.
    #[test]
    fn an_older_show_s_calendars_stay_hidden_across_the_hours() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let first = vdir::create(Kind::Calendars, vdir::LOCAL, "Twin name", None, &["VEVENT"]).unwrap();
        let second = vdir::create(Kind::Calendars, vdir::LOCAL, "Twin name", None, &["VEVENT"]).unwrap();
        let other = vdir::create(Kind::Calendars, vdir::LOCAL, "Club", None, &["VEVENT"]).unwrap();
        let place = sioul_core::agendas::place;
        std::fs::create_dir_all(view_path().parent().unwrap()).unwrap();
        std::fs::write(view_path(), format!("steps = false\nneeds = true\ndoses = true\ncalendars_hidden = [\"Twin name\"]\n[[calendars]]\nid = \"{}\"\nname = \"Club\"\n", place(&other))).unwrap();
        let mut now = filter_now();
        let all_three = |hidden: &std::collections::BTreeSet<String>| [&first, &second, &other].iter().all(|c| hidden.contains(&place(c)));
        assert!(all_three(&now.hidden()), "kept hidden: {:?}", now.hidden());
        let text = std::fs::read_to_string(view_path()).unwrap();
        assert!(!text.contains("calendars_hidden") && text.contains("[[calendars]]") && text.contains(&place(&first)) && text.contains("steps = false"), "by place, as a Sioul before reads it: {text}");
        // Across a change of work's hours, either way.
        for (work, until) in [(true, now.now + 3_600), (false, now.now + 7_200)] {
            now.hours = sioul_core::agendas::Hours { set: true, work, until: Some(until) };
            assert!(all_three(&now.hidden()), "work {work}: still hidden");
        }
        // Ticked: shown until work's hours change, then hidden again.
        assert_eq!(turn(&[place(&other)], true), "");
        let mut ticked = filter_now();
        assert!(!ticked.hidden().contains(&place(&other)), "ticked: shown");
        ticked.hours = sioul_core::agendas::Hours { work: !ticked.hours.work, ..ticked.hours };
        assert!(ticked.hidden().contains(&place(&other)), "work's hours changed: hidden again");
        // Show's writer keeps the list; "Show again" takes one out.
        assert_eq!(set_view(r#"{"steps": true, "needs": true, "doses": true}"#), "");
        assert!(kept_hidden().contains(&place(&first)), "Show's writer keeps the list");
        assert_eq!(keep_hidden(&place(&other), false), "");
        assert!(!filter_now().hidden().contains(&place(&other)) && !kept_hidden().contains(&place(&other)), "shown again");
        assert_eq!(keep_hidden(&place(&other), true), "");
        assert!(kept_hidden().contains(&place(&other)) && filter_now().hidden().contains(&place(&other)), "kept hidden again");
        let _ = std::fs::remove_file(view_path());
        for c in [first, second, other] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    /// A named set chosen by hand (part 4) shows its agendas and leaves out
    /// every other, as your word, until work's hours change; forgotten, it
    /// is gone from the list, and "As the hours say" gives the hours back.
    #[test]
    fn a_set_chosen_shows_its_agendas_alone() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let a = vdir::create(Kind::Calendars, vdir::LOCAL, "Set's own", None, &["VEVENT"]).unwrap();
        let b = vdir::create(Kind::Calendars, vdir::LOCAL, "Not in the set", None, &["VEVENT"]).unwrap();
        let place = sioul_core::agendas::place;
        assert_eq!(keep_set("Only one", Some(vec![place(&a)]), vec!["leisure".into()]), "");
        assert_eq!(use_set("Only one"), "");
        let now = filter_now();
        assert!(!now.hidden().contains(&place(&a)) && now.hidden().contains(&place(&b)), "{:?}", now.hidden());
        assert!(now.chosen(true), "your word: the set, in the Agenda's full views");
        let listed = now.shown(false).sets;
        assert!(listed.iter().any(|s| s.name == "Only one" && s.times == ["leisure"]), "{listed:?}");
        assert_eq!(keep_set("Only one", None, Vec::new()), "");
        assert!(filter_now().shown(false).sets.iter().all(|s| s.name != "Only one"));
        assert_eq!(as_the_hours_say(), "");
        assert!(!filter_now().hidden().contains(&place(&b)), "the hours again");
        let _ = std::fs::remove_file(view_path());
        for c in [a, b] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    /// The agenda's job makes its days while another thread holds every
    /// health lock (it takes none), writes no file, and reads the calendars
    /// itself once something was written after the plan it would read.
    #[test]
    fn the_agenda_job_writes_nothing_and_waits_for_no_health_lock() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Agenda job", None, &["VEVENT"]).unwrap();
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let tomorrow = now.date().tomorrow().unwrap();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let event = |uid: &str, hour: i8| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(hour), utc(hour + 1));
        std::fs::write(calendar.dir.join("dentist.ics"), event("agenda-job-dentist", 9)).unwrap();
        let shared = Arc::new(Shared::default());
        if let Ok(mut state) = shared.pim.lock() {
            // The week, which reads health's needs and doses, by pure reads, while every health lock is held.
            state.from = now.date();
            state.days = 7;
            state.upcoming = false;
            state.comes = false;
        }
        // What a reader of health could write: the health file's last-read and aside copies; and
        // this test's calendar. Other tests write elsewhere in the same folders meanwhile; the
        // health tests, which write and read these, wait (their own read once came in as this
        // job's write). Today's slots of time for you, which the Tasks job writes as it lays
        // today (other tests do it meanwhile): this thread, where the job runs, never lays it.
        let _health_tests = crate::health::health_files_held();
        let _view = view_read();
        let health = sioul_core::health::Health::default_path();
        let watched = [sioul_core::health::Health::last_read_path(&health), health.with_extension("toml.unreadable")];
        let state = |path: &std::path::Path| std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
        let seen = || (watched.iter().map(|p| state(p)).collect::<Vec<_>>(), files(&calendar.dir));
        let before = seen();
        // A run while another thread holds every health lock, for longer than a run takes.
        let unlocked = |run: &dyn Fn() -> String| {
            let (held, release) = std::sync::mpsc::channel::<()>();
            let (go, ready) = std::sync::mpsc::channel::<()>();
            let holder = crate::spawn_named("agenda", move || {
                let _locks = crate::health::every_lock_held();
                let _ = go.send(());
                let _ = release.recv_timeout(std::time::Duration::from_secs(20));
            });
            ready.recv().unwrap();
            let started = std::time::Instant::now();
            let shown = run();
            assert!(started.elapsed() < std::time::Duration::from_secs(10), "it waited for a health lock");
            let _ = held.send(());
            holder.join().unwrap();
            shown
        };
        // With no plan yet, the job reads the tasks alone, never everything, which writes the
        // mail's index (review of 1880bce, L9): counted on this thread, where the job runs.
        // Today's slots of time for you are written by their one writer (`Slots::save`),
        // counted on this thread too: other tests lay today and write them meanwhile.
        crate::work::LOADS.with(|n| n.set(0));
        let slots = sioul_core::attention::Slots::saved_here();
        let shown = unlocked(&|| {
            let (shown, _) = made(&shared);
            let _ = overlaps_now(&shared);
            shown
        });
        assert!(shown.contains("agenda-job-dentist"), "{shown}");
        let parsed: serde_json::Value = serde_json::from_str(&shown).unwrap();
        assert_eq!(parsed["version"], 3);
        assert_eq!(before, seen(), "nothing written");
        assert_eq!(sioul_core::attention::Slots::saved_here(), slots, "no slots written");
        assert_eq!(crate::work::LOADS.with(std::cell::Cell::get), 0, "the tasks alone read");
        // With the plan made (its branch: today as the Tasks job laid it, the coming days laid
        // by the plan, review of 3a2fbd4, later 5): the job still lays nothing, writes nothing.
        work::publish_now(&shared);
        crate::capacity::DRESSED.with(|n| n.set(0));
        let (slots, before) = (sioul_core::attention::Slots::saved_here(), seen());
        let shown = unlocked(&|| made(&shared).0);
        assert!(shown.contains("agenda-job-dentist"), "{shown}");
        assert_eq!(before, seen(), "nothing written, the plan made");
        assert_eq!(sioul_core::attention::Slots::saved_here(), slots, "no slots written, the plan made");
        assert_eq!(crate::capacity::DRESSED.with(std::cell::Cell::get), 0, "today never laid again by the agenda");
        // A write after the plan it reads: the calendars read again, the new event there at once.
        let written = sioul_core::timeline::written();
        vdir::write_item(&calendar.dir.join("visit.ics"), &event("agenda-job-visit", 14)).unwrap();
        assert!(sioul_core::timeline::written() > written, "a calendar write is counted");
        let (shown, _) = made(&shared);
        assert!(shown.contains("agenda-job-visit"), "{shown}");
        work::forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }
    /// A time block is marked with its task as it is now: renamed after the
    /// plan was made, its new title at once (review of 1880bce, later 4).
    #[test]
    fn a_block_is_marked_with_its_task_as_it_is_now() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Marks test", None, &["VTODO"]).unwrap();
        let (zone, now) = (TimeZone::system(), Zoned::now());
        let write = |title: &str| {
            let edit = sioul_core::tasks::TaskEdit { title: title.into(), ..sioul_core::tasks::TaskEdit::default() };
            vdir::write_item(&list.dir.join("marked.ics"), &sioul_core::tasks::new_task(&edit, "marked-task", &zone, &now).unwrap()).unwrap();
        };
        write("Marked as made");
        let shared = Arc::new(Shared::default());
        work::publish_now(&shared);
        let title = |shared: &Shared| tasks_known(shared).into_iter().find(|t| t.uid == "marked-task").map(|t| t.title);
        assert_eq!(title(&shared).as_deref(), Some("Marked as made"));
        write("Marked as renamed");
        assert_eq!(title(&shared).as_deref(), Some("Marked as renamed"), "the plan older: the tasks read again");
        work::forget_plan();
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The Porch's overlaps are made at every run, the agenda page never
    /// opened: two of today's events at once are said from the start (review of
    /// 1880bce, M2); the days wait for the page's first ask, or the first plan.
    #[test]
    fn the_porch_s_overlaps_never_wait_for_the_agenda_page() {
        let _view = view_read();
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Overlaps", None, &["VEVENT"]).unwrap();
        let now = Zoned::now();
        let utc = |minutes: i64| now.checked_add(jiff::Span::new().minutes(minutes)).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M00Z").to_string();
        for (uid, from, to) in [("overlap-dentist", 120, 180), ("overlap-bank", 150, 210)] {
            std::fs::write(calendar.dir.join(format!("{uid}.ics")), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(from), utc(to))).unwrap();
        }
        let shared = Arc::new(Shared::default());
        assert!(!shared.agenda_asked.load(Ordering::Relaxed));
        // The job's own run (review of 85da7f0, later 13): the conflicts found, and no days. Since
        // several agendas the Porch is told only those someone else's change made (none here: a
        // first look), and the cards know every one.
        let first = run(&shared);
        let dentist = calendar.dir.join("overlap-dentist.ics").display().to_string();
        let start = sioul_core::agenda::occurrences(now.timestamp().as_second(), now.timestamp().as_second() + 86_400).into_iter().find(|o| o.uid == "overlap-dentist").map(|o| o.start).unwrap();
        // Other tests' calendars meanwhile may hold events then too: the bank's is among them.
        let said = pim::conflicts_known(&dentist, start);
        assert!(said.iter().any(|s| s.contains("overlap-bank")), "found without the page: {said:?}");
        assert!(!first.overlaps.contains("overlap-dentist"), "a conflict nobody else made is said to nobody: {}", first.overlaps);
        assert!(first.days.is_none(), "no days made: the page never asked, no plan yet");
        // From the first plan, the days, again at each run until the window has
        // shown them: a newer run never drops them (review of 85da7f0, later 10).
        work::publish_now(&shared);
        let (second, third) = (run(&shared), run(&shared));
        assert!(second.days.is_some() && third.days.is_some(), "made until shown");
        assert!(third.days.as_ref().unwrap().0 > second.days.as_ref().unwrap().0, "each with its own generation");
        shared.agenda_prefilled.store(true, Ordering::Relaxed);
        assert!(run(&shared).days.is_none(), "shown once: then on the page's ask");
        work::forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A heavy week (fifteen events a day, each with a few lines of notes)
    /// stays within the phone's budget for the agenda's JSON: under 150 KB
    /// (the unified agenda, §4.9).
    #[test]
    fn a_heavy_week_stays_within_its_budget() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        // Meals, the night and four dose times a day (the unified agenda, §4.9), the health
        // tests' files held meanwhile, and its own calendar alone (`OwnAgenda`): a measure of its
        // own, never of what other tests leave in the stand-in home this week.
        let own = OwnAgenda::new("Heavy week");
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nmeals_on = true\nsleep_on = true\n\n[[medicine]]\nid = \"heavy\"\nname = \"Heavy\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"12:00\", \"16:00\", \"20:00\"]\n").unwrap();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Heavy week", None, &["VEVENT"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let monday = now.date();
        for day in 0..7 {
            let date = monday.checked_add(jiff::Span::new().days(day)).unwrap();
            for n in 0..15 {
                let utc = |minute: i64| date.at(7, 0, 0, 0).to_zoned(zone.clone()).unwrap().checked_add(jiff::Span::new().minutes(minute)).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
                let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:heavy-{day}-{n}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Appointment number {n} of a long day\r\nLOCATION:12 rue de l'Exemple, 75000 Paris\r\nDESCRIPTION:Bring the papers.\\nAsk about the next visit.\\nThe door code is on the letter.\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(n * 50), utc(n * 50 + 45));
                std::fs::write(calendar.dir.join(format!("heavy-{day}-{n}.ics")), text).unwrap();
            }
        }
        let shared = Arc::new(Shared::default());
        if let Ok(mut state) = shared.pim.lock() {
            state.from = monday;
            state.days = 7;
            state.upcoming = false;
            state.comes = false;
        }
        own.choose(&[&calendar]);
        let began = std::time::Instant::now();
        let (shown, read) = made(&shared);
        let first = began.elapsed();
        // Said for the record (the plan's aim: composed in under 20 ms on a computer, beside the
        // calendars' read): the first made, then again as each minute's turn makes it.
        let again = std::time::Instant::now();
        let _ = made(&shared);
        let took = again.elapsed();
        let ours = shown.matches("\"heavy-").count();
        assert!(ours >= 105, "{ours}");
        eprintln!("sioul-perf: a heavy week's agenda JSON: {} bytes, made in {} ms the first time, {} ms again, of which its calendars' read {} ms", shown.len(), first.as_millis(), took.as_millis(), read.as_millis());
        assert!(shown.len() < 150_000, "{} bytes", shown.len());
        // The Month (six weeks from this week's Monday), What comes' first month and a year
        // of it (loaded on as it is scrolled), said for the record.
        for (name, days, comes) in [("month", 42, false), ("list", 31, true), ("list, a year", 366, true)] {
            if let Ok(mut state) = shared.pim.lock() {
                state.from = monday;
                state.days = days;
                state.comes = comes;
            }
            own.choose(&[&calendar]);
            let began = std::time::Instant::now();
            let made = made(&shared).0;
            eprintln!("sioul-perf: a heavy {name}'s agenda JSON ({days} days, the heavy week in it): {} bytes, made in {} ms", made.len(), began.elapsed().as_millis());
        }
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(&health);
    }

    /// A time block dragged is one write, and the agenda shows it at its new
    /// time at once and after the plan is made again at that write, never
    /// back at the old one (unified agenda, plan step 7: a drag published
    /// once, at its generation; review of 1880bce, L22).
    #[test]
    fn a_drag_is_shown_once_at_its_generation() {
        let _view = view_read();
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Drag test", None, &["VEVENT", "VTODO"]).unwrap();
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let tomorrow = now.date().tomorrow().unwrap();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let edit = sioul_core::tasks::TaskEdit { title: "Drag test task".into(), estimate: 30, ..sioul_core::tasks::TaskEdit::default() };
        vdir::write_item(&calendar.dir.join("drag-task.ics"), &sioul_core::tasks::new_task(&edit, "drag-task", &zone, &now).unwrap()).unwrap();
        let block = calendar.dir.join("drag-block.ics");
        let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:drag-block\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Drag test task\r\n{}:drag-task\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(9), utc(10), sioul_core::blocks::TASK);
        vdir::write_item(&block, &text).unwrap();
        let shared = Arc::new(Shared::default());
        if let Ok(mut state) = shared.pim.lock() {
            state.from = now.date();
            state.days = 3;
            state.upcoming = false;
            state.comes = false;
        }
        work::publish_now(&shared);
        // The block's minute of the day as the agenda shows it.
        let minute = |shared: &Shared| -> Option<i64> {
            let shown: serde_json::Value = serde_json::from_str(&made(shared).0).unwrap();
            let rows: Vec<serde_json::Value> = shown["days"].as_array()?.iter().filter(|d| d["date"] == tomorrow.to_string()).flat_map(|d| d["timed"].as_array().cloned().unwrap_or_default()).collect();
            rows.iter().find(|r| r["item"]["source"].to_string().contains("\"drag-block\"")).and_then(|r| r["from_minute"].as_i64())
        };
        assert_eq!(minute(&shared), Some(9 * 60));
        // The drag: the block written at 11:00 through the door a drag takes (`blocks::moved`, then `write`).
        let generation = sioul_core::timeline::written();
        let at = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let moved = sioul_core::blocks::moved(&text, at(11), at(12), &zone).unwrap();
        vdir::write_item(&block, &moved).unwrap();
        // Other tests write beside this one (the count is the process's): counted at least once.
        assert!(sioul_core::timeline::written() > generation, "the drag is a write, counted");
        assert!(work::plan_shown().is_some_and(|p| !p.current()), "the plan made before it is older");
        assert_eq!(minute(&shared), Some(11 * 60), "shown at its new time at once");
        // The plan made again after it, current (made again while another test wrote meanwhile):
        // still at its new time, and the block as the drag wrote it.
        for _ in 0..5 {
            work::publish_now(&shared);
            if work::plan_shown().is_some_and(|p| p.current()) {
                break;
            }
        }
        assert!(work::plan_shown().is_some_and(|p| p.stamp.written > generation), "made at the drag's generation or after");
        assert_eq!(minute(&shared), Some(11 * 60), "never back at the old one");
        assert_eq!(std::fs::read_to_string(&block).unwrap(), moved, "shown, never written again");
        work::forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The Day and the Week draw every kind (the unified agenda, part 2):
    /// the events, the plan's steps, meals and the night (its parts at the
    /// edges), the doses by key and time, today's plainly being read and a
    /// day to come's plainly ahead, the hours shown and today's head line;
    /// an errand's block named by its kind, never by its prescription, and no
    /// dose by its medicine.
    #[test]
    fn the_day_and_the_week_draw_every_kind() {
        let _health_tests = crate::health::health_files_held();
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        // The head line reads the pauses where every test of this run writes them: its own, none
        // (`everywhere::FILES`, held by the tests that write them; a pause one of them holds for a
        // moment was read here as "Paused.").
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::everywhere::files_cleared();
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nmeals_on = true\nsleep_on = true\n\n[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"20:00\"]\n").unwrap();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Every kind", None, &["VEVENT", "VTODO"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        let (now, zone) = (Zoned::now(), TimeZone::system());
        let tomorrow = now.date().tomorrow().unwrap();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        std::fs::write(calendar.dir.join("kinds-event.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:kinds-event\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Kinds appointment\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(10), utc(11))).unwrap();
        // An errand is the task Sioul marked (`health::ERRAND`); a task tagged "health" is the person's own.
        let task = |uid: &str, title: &str, categories: &[&str], errand: &str| {
            let edit = sioul_core::tasks::TaskEdit { title: title.into(), estimate: 30, categories: categories.iter().map(|c| c.to_string()).collect(), errand: (!errand.is_empty()).then(|| errand.to_string()), ..sioul_core::tasks::TaskEdit::default() };
            vdir::write_item(&calendar.dir.join(format!("{uid}.ics")), &sioul_core::tasks::new_task(&edit, uid, &zone, &now).unwrap()).unwrap();
        };
        task("kinds-task", "Kinds step", &[], "");
        task("kinds-errand", "Pharmacy: Kindsoprazole 20 mg", &["health"], "refill");
        task("kinds-insurer", "Kinds letter to the insurer", &["health"], "");
        // A block of the person's own task tagged "health": named by its own title (12 December 2026).
        std::fs::write(calendar.dir.join("kinds-insurer-block.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:kinds-insurer-block\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Kinds letter to the insurer\r\n{}:kinds-insurer\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(14), utc(15), sioul_core::blocks::TASK)).unwrap();
        // The errand's block is tomorrow's first thing: the head line names it in the evening.
        std::fs::write(calendar.dir.join("kinds-errand-block.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:kinds-errand-block\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Pharmacy: Kindsoprazole 20 mg\r\n{}:kinds-errand\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(8), utc(9), sioul_core::blocks::TASK)).unwrap();
        let shared = Arc::new(Shared::default());
        if let Ok(mut state) = shared.pim.lock() {
            state.from = now.date();
            state.days = 7;
            state.upcoming = false;
            state.comes = false;
        }
        work::publish_now(&shared);
        let shown = made(&shared).0;
        let parsed: serde_json::Value = serde_json::from_str(&shown).unwrap();
        let days = parsed["days"].as_array().unwrap();
        // Every step drawn as itself, whatever the hour: no band folds any (the settings rework).
        let kinds: std::collections::BTreeSet<String> = days.iter().flat_map(|d| d["timed"].as_array().cloned().unwrap_or_default()).map(|r| r["item"]["kind"].as_str().unwrap_or("").to_string()).collect();
        for kind in ["event", "step", "meal"] {
            assert!(kinds.contains(kind), "{kind} in {kinds:?}");
        }
        assert!(days.iter().all(|d| d.get("bands").is_none() && d.get("hidden").is_none()), "no band, nothing kept apart");
        assert!(days.iter().all(|d| d["edges"].as_array().is_some_and(|e| !e.is_empty())), "the night's parts on each day");
        let doses = |d: &serde_json::Value| d["doses"].as_array().cloned().unwrap_or_default();
        let dose = tr().text("agenda-dose", None);
        assert!(doses(&days[1]).iter().all(|r| r["item"]["certainty"]["dose"]["state"] == "ahead" && r["item"]["title"] == dose.as_str()), "{}", days[1]["doses"]);
        assert_eq!(doses(&days[1]).len(), 2);
        assert!(doses(&days[0]).iter().all(|r| r["item"]["certainty"]["dose"]["state"] == "reading"));
        assert!(parsed["frame"]["from"].as_i64().is_some_and(|from| from <= 7 * 60), "{}", parsed["frame"]);
        assert!(parsed["head"].as_array().is_none_or(|head| head.iter().all(|f| f["text"].as_str().is_some_and(|t| !t.is_empty()))), "today's head line: {}", parsed["head"]);
        assert!(!shown.contains("Kindsoprazole") && !shown.contains("Lumiel"), "never a prescription's or a medicine's name");
        assert!(shown.contains(&format!("\"{}\"", tr().text("agenda-errand-refill", None))), "the errand by its kind");
        assert!(shown.contains("\"Kinds letter to the insurer\""), "a task tagged health, by its own title (a_task_tagged_health_is_not_an_errand)");
        // The head line in the evening, once today holds nothing more: tomorrow's first thing,
        // the errand's block, named by its kind as the timeline names it (review of 3a2fbd4, later 1).
        let evening = now.date().at(21, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let known = tasks_known(&shared);
        let none = std::collections::BTreeSet::new();
        let head = head_frames(&[], work::plan_shown().as_deref(), &[], (0, 0), &known, &|_| false, &none, &evening);
        let said = head.iter().map(|f| f.text.as_str()).collect::<Vec<_>>().join(" | ");
        assert!(said.contains(&tr().text("agenda-errand-refill", None)), "tomorrow's errand, said: {said}");
        assert!(!said.contains("Kindsoprazole") && !said.contains("Lumiel"), "{said}");
        // In What comes, a task's block that the hours hide now is said as work (the proposal, §4.2).
        let at = evening.timestamp().as_second() + 1800;
        let quiet_block = timeline::Item {
            id: "block:quiet".into(),
            kind: timeline::Kind::Block,
            time: timeline::Time::span(at, at + 1800),
            certainty: timeline::Certainty::Held,
            source: timeline::Source::Calendar { key: "/c/quiet.ics".into(), uid: "quiet".into(), start: at, recurring: false, calendar: "c".into(), collection: "c".into(), clock: String::new() },
            can: timeline::Can::nothing(),
            privacy: timeline::Privacy::Admin,
            title: "Quarterly report".into(),
            line: String::new(),
            said: String::new(),
            tone: timeline::Tone::Plain,
            colour: None,
            address: String::new(),
            owner: "kinds-task".into(),
            way: None,
            holds_time: true,
        };
        let quiet = head_frames(&[quiet_block], work::plan_shown().as_deref(), &[], (0, 0), &known, &|uid| uid == "kinds-task", &none, &evening);
        let said = quiet.iter().map(|f| f.text.as_str()).collect::<Vec<_>>().join(" | ");
        assert!(said.contains(&tr().text("head-work", None)) && !said.contains("Quarterly report"), "{said}");
        // An agenda the filter leaves out is left out of it, its first appointment with it.
        {
            assert_eq!(turn(&[format!("{}/{}", calendar.account, calendar.id)], false), "");
            let hidden = head_frames(&[], work::plan_shown().as_deref(), &[], (0, 0), &known, &|_| false, &filter_now().hidden_by_hand(), &evening);
            let _ = std::fs::remove_file(view_path());
            let said = hidden.iter().map(|f| f.text.as_str()).collect::<Vec<_>>().join(" | ");
            assert!(!said.contains(&tr().text("agenda-errand-refill", None)) && !said.contains("Kinds appointment"), "{said}");
        }
        work::forget_plan();
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(&health);
    }
    /// An errand's things are named by the kind its task's mark says (12
    /// December 2026, the residue of errands-by-record): the next step of a
    /// renewal, whose own words say nothing of it, is "Doctor", never
    /// "Pharmacy"; a step under a step of it too; with no mark to read, its
    /// title's words, else the pharmacy's.
    #[test]
    fn an_errand_s_step_is_named_by_its_task_s_mark() {
        let (zone, now) = (TimeZone::UTC, Zoned::now());
        let task = |uid: &str, title: &str, errand: &str, parent: &str| {
            let edit = sioul_core::tasks::TaskEdit { title: title.into(), estimate: 10, parent: parent.into(), errand: (!errand.is_empty()).then(|| errand.to_string()), ..sioul_core::tasks::TaskEdit::default() };
            sioul_core::tasks::task_of_text(&sioul_core::tasks::new_task(&edit, uid, &zone, &now).unwrap(), &zone).unwrap()
        };
        let tasks = vec![
            task("renew", "Doctor: renew the prescription for Kindsoprazole", "renew", ""),
            task("renew-call", "Call the surgery", "", "renew"),
            task("renew-card", "Find the card", "", "renew-call"),
            task("refill", "Collect the order", "refill", ""),
        ];
        assert_eq!(tasks[2].relations.first().map(|r| r.uid.as_str()), Some("renew-call"), "a step of a step");
        let item = |owner: &str, title: &str| timeline::Item {
            id: format!("step:{owner}"),
            kind: timeline::Kind::Step,
            time: timeline::Time::span(0, 600),
            certainty: timeline::Certainty::Fixed,
            source: timeline::Source::Frame,
            can: timeline::Can::nothing(),
            privacy: timeline::Privacy::Health,
            title: title.into(),
            line: String::new(),
            said: String::new(),
            tone: timeline::Tone::Plain,
            colour: None,
            address: String::new(),
            owner: owner.into(),
            way: None,
            holds_time: true,
        };
        let mut items = vec![item("renew", "Call the surgery"), item("renew-card", "Find the card"), item("refill", "Collect the order"), item("unknown", "Doctor: renew the prescription for Kindsoprazole"), item("unknown", "Something")];
        named(&mut items, &tasks);
        let (doctor, pharmacy) = (tr().text("agenda-errand-renew", None), tr().text("agenda-errand-refill", None));
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, [doctor.as_str(), doctor.as_str(), pharmacy.as_str(), doctor.as_str(), pharmacy.as_str()]);
    }

    /// A full view hides nothing (the settings rework, 18 November 2026): the
    /// Day draws today's step of a task the hours hide now, as itself, never
    /// named "Work"; What comes, the calm tab, leaves it out, and its block too
    /// (the person's word of 15 December 2026: What comes is for events). Both list the agenda filter (by hand in the Day,
    /// `FilterNow::shown_as` full; by the hours in What comes, which no hours
    /// set admit whole: `agendas::hidden_by_hand`'s own tests tell them apart).
    #[test]
    fn the_day_draws_today_s_step_the_hours_hide_and_what_comes_does_not() {
        let _health_tests = crate::health::health_files_held();
        let _view = view_read();
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Hidden today", None, &["VEVENT", "VTODO"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        if !work::work_task_pinned_today(&calendar.dir, "hidden-today", "Quarterly figures") {
            // Too close to midnight for a block today: nothing to lay.
            return;
        }
        let shared = Arc::new(Shared::default());
        work::publish_now_with(&shared, Some(work::hiding_work()));
        let ask = |days: i64, comes: bool| {
            if let Ok(mut state) = shared.pim.lock() {
                state.from = Zoned::now().date();
                state.days = days;
                state.upcoming = comes;
                state.comes = comes;
            }
            serde_json::from_str::<serde_json::Value>(&made(&shared).0).unwrap()
        };
        let steps_of = |day: &serde_json::Value, key: &str| day[key].as_array().cloned().unwrap_or_default().into_iter().filter(|r| r["item"]["kind"] == "step" && r["item"]["owner"] == "hidden-today").map(|r| r["item"]["title"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
        let day = ask(1, false);
        assert_eq!(steps_of(&day["days"][0], "timed"), ["Quarterly figures"], "the Day: today's step, as itself: {}", day["days"][0]);
        // The filter's list as the full views give it: this agenda shown, as its usual (other tests' agendas come and go).
        let place = format!("{}/{}", calendar.account, calendar.id);
        let listed = |shown: &serde_json::Value| shown["filter"]["groups"].as_array().into_iter().flatten().flat_map(|g| g["agendas"].as_array().cloned().unwrap_or_default()).find(|a| a["id"] == place.as_str()).map(|a| (a["on"].as_bool(), a["usual"].as_bool()));
        assert_eq!(listed(&day), Some((Some(true), Some(true))), "the Day's filter: {}", day["filter"]);
        let comes = ask(COMES_FIRST_DAYS, true);
        let today = comes["days"].as_array().unwrap().iter().find(|d| d["today"] == true).cloned().unwrap();
        assert!(steps_of(&today["comes"], "rows").is_empty(), "What comes: not today's step {}", today["comes"]);
        assert!(today["comes"]["rows"].as_array().into_iter().flatten().all(|r| r["item"]["owner"] != "hidden-today"), "What comes: nor its time block {}", today["comes"]);
        assert!(!today["comes"]["plan"].as_str().unwrap_or("").contains(&tr().text("head-work", None)), "nor named Work: {}", today["comes"]["plan"]);
        assert_eq!(listed(&comes), Some((Some(true), Some(true))), "What comes' filter, no hours set: {}", comes["filter"]);
        work::forget_plan();
    }

    /// The Day and the Week draw the steps of the areas ticked (the owner's
    /// word, 18 November 2026, evening): every area unless said otherwise;
    /// leisure alone ticked, a work task's step is not drawn, nothing standing
    /// in for it (its time block neither), the leisure one is; the ticks kept
    /// in Show's file until changed; "Everything" draws both again. What comes
    /// has no such filter.
    #[test]
    fn the_day_draws_the_steps_of_the_areas_ticked() {
        let _health_tests = crate::health::health_files_held();
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Steps by area", None, &["VEVENT", "VTODO"]).unwrap();
        let _gone = Gone(calendar.dir.clone());
        if !work::task_pinned_today(&calendar.dir, "area-work", "Quarterly figures", "Travail", 600) || !work::task_pinned_today(&calendar.dir, "area-joy", "Piano", "joy", 3000) {
            // Too close to midnight for blocks today: nothing to lay.
            return;
        }
        let shared = Arc::new(Shared::default());
        work::publish_now_with(&shared, None);
        let ask = |days: i64, comes: bool| {
            if let Ok(mut state) = shared.pim.lock() {
                state.from = Zoned::now().date();
                state.days = days;
                state.upcoming = comes;
                state.comes = comes;
            }
            serde_json::from_str::<serde_json::Value>(&made(&shared).0).unwrap()
        };
        let owners = |day: &serde_json::Value| {
            let mut found: Vec<String> = day["days"][0]["timed"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| matches!(r["item"]["kind"].as_str(), Some("step" | "block" | "done"))).filter_map(|r| r["item"]["owner"].as_str().map(str::to_string)).filter(|o| o.starts_with("area-")).collect();
            found.sort();
            found.dedup();
            found
        };
        let _ = std::fs::remove_file(view_path());
        let day = ask(1, false);
        assert_eq!(owners(&day), ["area-joy", "area-work"], "every area by default");
        assert_eq!((day["steps_areas"]["work"].as_bool(), day["steps_areas"]["label"].as_str()), (Some(true), Some(tr().text("area-filter-all", None).as_str())));
        assert_eq!(set_step_areas(Some(sioul_core::areas::Area::LEISURE)), "");
        assert!(std::fs::read_to_string(view_path()).unwrap().contains("step_areas = \"leisure\""), "kept on this device");
        assert_eq!(owners(&ask(1, false)), ["area-joy"], "leisure alone: the work step, and its block, not drawn");
        assert_eq!(owners(&ask(7, false)), ["area-joy"], "the Week alike");
        let comes = ask(COMES_FIRST_DAYS, true);
        assert!(comes.get("steps_areas").is_none(), "What comes: no such filter");
        assert_eq!(set_step_areas(None), "");
        assert_eq!(owners(&ask(1, false)), ["area-joy", "area-work"], "Everything");
        let _ = std::fs::remove_file(view_path());
        work::forget_plan();
    }

    /// Unticking a list in the Agenda's filter takes its tasks' steps, their
    /// time blocks and their tasks done off the Day and the Week (decided 26
    /// November 2026), the other list's staying; the filter of the Day, the
    /// Week and What comes lists the lists that take tasks only, the Month's
    /// does not (it draws no step). Ticked again, they come back.
    #[test]
    fn a_list_unticked_takes_its_steps_off_the_day_and_the_week() {
        let _health_tests = crate::health::health_files_held();
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let kept = vdir::create(Kind::Calendars, vdir::LOCAL, "List kept", None, &["VEVENT", "VTODO"]).unwrap();
        let _kept_gone = Gone(kept.dir.clone());
        let off = vdir::create(Kind::Calendars, vdir::LOCAL, "List unticked", None, &["VEVENT", "VTODO"]).unwrap();
        let _off_gone = Gone(off.dir.clone());
        let only_tasks = vdir::create(Kind::Calendars, vdir::LOCAL, "Only tasks", None, &["VTODO"]).unwrap();
        let _only_gone = Gone(only_tasks.dir.clone());
        if !work::task_pinned_today(&kept.dir, "list-kept", "Letter", "joy", 600) || !work::task_pinned_today(&off.dir, "list-off", "Issue", "joy", 3000) {
            // Too close to midnight for blocks today: nothing to lay.
            return;
        }
        let shared = Arc::new(Shared::default());
        work::publish_now_with(&shared, None);
        let ask = |days: i64, comes: bool| {
            if let Ok(mut state) = shared.pim.lock() {
                state.from = Zoned::now().date();
                state.days = days;
                state.upcoming = comes;
                state.comes = comes;
            }
            serde_json::from_str::<serde_json::Value>(&made(&shared).0).unwrap()
        };
        let owners = |shown: &serde_json::Value| {
            let mut found: Vec<String> = shown["days"][0]["timed"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| matches!(r["item"]["kind"].as_str(), Some("step" | "block" | "done"))).filter_map(|r| r["item"]["owner"].as_str().map(str::to_string)).filter(|o| o.starts_with("list-")).collect();
            found.sort();
            found.dedup();
            found
        };
        let listed = |shown: &serde_json::Value, id: &str| shown["filter"]["groups"].as_array().into_iter().flatten().flat_map(|g| g["agendas"].as_array().cloned().unwrap_or_default()).any(|a| a["id"] == id);
        let place = |c: &sioul_core::vdir::Collection| format!("{}/{}", c.account, c.id);
        let _ = std::fs::remove_file(view_path());
        let day = ask(1, false);
        assert_eq!(owners(&day), ["list-kept", "list-off"], "both lists' steps");
        assert!(listed(&day, &place(&only_tasks)), "the Day's filter lists a list of tasks only: {}", day["filter"]);
        assert!(listed(&ask(COMES_FIRST_DAYS, true), &place(&only_tasks)), "What comes' too");
        assert!(!listed(&ask(42, false), &place(&only_tasks)), "the Month's does not");
        assert_eq!(turn_by_hand(&[place(&off)], false), "");
        assert_eq!(owners(&ask(1, false)), ["list-kept"], "unticked: its step, its block and its task done not drawn");
        assert_eq!(owners(&ask(7, false)), ["list-kept"], "the Week alike");
        assert_eq!(turn_by_hand(&[place(&off)], true), "");
        assert_eq!(owners(&ask(1, false)), ["list-kept", "list-off"], "ticked again");
        let _ = std::fs::remove_file(view_path());
        work::forget_plan();
    }

    /// What comes and the Month say their own (the unified agenda, part 5):
    /// What comes' days carry their rows, today's doses by the minute, unnamed
    /// ("Dose"), another day's usual doses left out, and no `head`/`timed` of
    /// their own; the Month's days carry their lines (appointments), and no
    /// meal, step or dose; neither ever names a medicine.
    #[test]
    fn what_comes_and_the_month_say_their_own() {
        let _health_tests = crate::health::health_files_held();
        let _view = view_read();
        sioul_core::config::stand_ins_only();
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nmeals_on = true\nsleep_on = true\n\n[[medicine]]\nid = \"comprimel\"\nname = \"Comprimel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"20:00\"]\n").unwrap();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Coming", None, &["VEVENT"]).unwrap();
        let (now, zone) = (Zoned::now(), TimeZone::system());
        let later = now.date().checked_add(jiff::Span::new().days(3)).unwrap();
        let utc = |hour: i8| later.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        std::fs::write(calendar.dir.join("coming.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:coming-1\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Coming appointment\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(10), utc(11))).unwrap();
        let shared = Arc::new(Shared::default());
        let shown = |days: i64| {
            if let Ok(mut state) = shared.pim.lock() {
                state.from = now.date();
                state.days = days;
                state.upcoming = days == 15;
                state.comes = days == 15;
            }
            let text = made(&shared).0;
            (serde_json::from_str::<serde_json::Value>(&text).unwrap(), text)
        };
        let (comes, text) = shown(15);
        let days = comes["days"].as_array().unwrap();
        assert!(days.iter().all(|d| d["head"].as_array().is_some_and(Vec::is_empty) && d["timed"].as_array().is_some_and(Vec::is_empty)), "the day's things once");
        let today = &days[0]["comes"];
        let dose = tr().text("agenda-dose", None);
        assert!(today["doses"].as_array().is_some_and(|d| !d.is_empty() && d.iter().all(|l| l["title"] == dose.as_str() && l["keys"].as_array().is_some_and(|k| k.len() == 1))), "today's doses, each its minute: {today}");
        assert!(days.iter().filter(|d| d["today"] != true).all(|d| d["comes"]["doses"].as_array().is_none_or(Vec::is_empty)), "another day's usual doses left out");
        // Only the days that hold something, and today: the appointment's day by its date.
        let coming = days.iter().find(|d| d["date"] == later.to_string()).cloned().unwrap_or_default();
        assert!(coming["comes"]["rows"].as_array().is_some_and(|rows| rows.iter().any(|r| r["item"]["title"] == "Coming appointment" && r["detail"].is_object())), "{}", coming["comes"]);
        assert!(days.iter().all(|d| d["today"] == true || d["comes"]["rows"].as_array().is_some_and(|r| !r.is_empty()) || d["comes"]["doses"].as_array().is_some_and(|r| !r.is_empty()) || d["comes"]["plan"].is_string() || d["through"].is_object()), "no empty day between");
        assert_eq!(comes["comes"], true);
        // Never a medicine's name, in any case, where a thing is said (its id is in `keys` only;
        // review of 21436bf, later 9).
        let named = |v: &serde_json::Value| said(v).iter().filter(|s| s.to_lowercase().contains("comprimel")).cloned().collect::<Vec<_>>();
        assert!(named(&comes).is_empty(), "never a medicine's name: {:?}", named(&comes));
        assert!(!text.contains("Comprimel"));
        let (month, text) = shown(42);
        let days = month["days"].as_array().unwrap();
        let kinds: std::collections::BTreeSet<String> = days.iter().flat_map(|d| d["lines"].as_array().cloned().unwrap_or_default()).map(|r| r["item"]["kind"].as_str().unwrap_or("").to_string()).collect();
        assert!(kinds.contains("event") && kinds.iter().all(|k| k == "event" || k == "block" || k == "dated" || k == "step"), "{kinds:?}");
        assert!(days.iter().all(|d| d["comes"].is_null() && d["timed"].as_array().is_some_and(Vec::is_empty)));
        assert!(!text.contains("Comprimel") && named(&month).is_empty(), "{:?}", named(&month));
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(&health);
    }
    /// What the page says of a thing, wherever it sits: titles, lines, times
    /// (`when`), details and the plan's line; never ids or keys.
    fn said(v: &serde_json::Value) -> Vec<String> {
        const SAID: [&str; 8] = ["title", "line", "when", "detail", "plan", "text", "note", "place"];
        match v {
            serde_json::Value::Object(map) => map.iter().flat_map(|(k, v)| match v {
                serde_json::Value::String(s) if SAID.contains(&k.as_str()) => vec![s.clone()],
                _ => said(v),
            }).collect(),
            serde_json::Value::Array(list) => list.iter().flat_map(said).collect(),
            _ => Vec::new(),
        }
    }
    /// Part 6: a leg is a quiet line in its appointment's lead (`leg`, its
    /// appointment's UID its owner), named on the appointment's line, Leave at
    /// from it; Show's choice draws it as an event of its own.
    #[test]
    fn a_leg_is_drawn_in_its_appointment_s_lead() {
        let _view = view_held();
        sioul_core::config::stand_ins_only();
        let _ = std::fs::remove_file(view_path());
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Legs drawn", None, &["VEVENT"]).unwrap();
        let (now, zone) = (Zoned::now(), TimeZone::system());
        let later = now.date().checked_add(jiff::Span::new().days(3)).unwrap();
        let utc = |hour: i8, minute: i8| later.at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        std::fs::write(calendar.dir.join("legs-doctor.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:legs-doctor\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Doctor\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(14, 0), utc(14, 30))).unwrap();
        std::fs::write(calendar.dir.join("legs-bus.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:legs-bus\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Bus 24\r\nRELATED-TO;RELTYPE=PARENT:legs-doctor\r\nX-SIOUL-ANCHOR;GAP=PT25M;WAS={}:BEFORE\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(13, 10), utc(13, 35), utc(14, 0))).unwrap();
        let shared = Arc::new(Shared::default());
        let shown = || {
            if let Ok(mut state) = shared.pim.lock() {
                state.from = later;
                state.days = 1;
                state.upcoming = false;
                state.comes = false;
            }
            serde_json::from_str::<serde_json::Value>(&made(&shared).0).unwrap()
        };
        let day = shown();
        let timed = day["days"][0]["timed"].as_array().unwrap().clone();
        let of = |title: &str| timed.iter().find(|p| p["item"]["title"] == title).cloned().unwrap_or_default();
        assert_eq!((of("Bus 24")["item"]["kind"].as_str(), of("Bus 24")["item"]["owner"].as_str()), (Some("leg"), Some("legs-doctor")), "{timed:?}");
        let clock = |h: i8, m: i8| later.at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().strftime("%H:%M").to_string();
        assert!(of("Doctor")["item"]["line"].as_str().is_some_and(|l| l.contains(&clock(13, 10)) && l.contains("Bus 24")), "Leave at from the bus, the bus named: {}", of("Doctor"));
        assert_eq!(of("Bus 24")["column"], of("Doctor")["column"]);
        // Show: each leg as an event of its own.
        assert_eq!(set_view(r#"{"legs": true}"#), "");
        let day = shown();
        let bus = day["days"][0]["timed"].as_array().unwrap().iter().find(|p| p["item"]["title"] == "Bus 24").cloned().unwrap();
        assert_eq!(bus["item"]["kind"], "event");
        let _ = std::fs::remove_file(view_path());
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Health's list and the agenda give today's lunch the same time, pushed
    /// past an event at lunch by the one rule (`health::pushed_on`, the needs
    /// adapter); the agenda's Rust says what may move it: a meal over moves
    /// no more (`Move::None`), and its writer refuses a day gone by (review of
    /// 21436bf, later 7 and later 9).
    /// The day's band of each time for you (docs/areas.md, "Time for you"):
    /// one per day it comes, titled "Time for you", the person's words on the
    /// line under it, no box and nothing to press; one taken out of a day is
    /// not there that day, one moved is where it was moved and said changed
    /// that day; one from the evening before reaches into the first day.
    #[test]
    fn the_band_of_a_time_for_you_on_each_day() {
        use sioul_core::for_you::{Change, ForYou, stamp};
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now = "2026-10-05T08:00[Europe/Paris]".parse::<Zoned>().unwrap();
        let (monday, tuesday) = (now.date(), now.date().tomorrow().unwrap());
        let list = vec![ForYou { id: "m".into(), name: "Music".into(), from: "18:00".into(), to: "19:30".into(), ..ForYou::default() }, ForYou { id: "late".into(), from: "23:30".into(), to: "00:30".into(), ..ForYou::default() }];
        let changes = std::collections::BTreeMap::from([("m".to_string(), stamp(tuesday, Change::Off)), ("late".to_string(), stamp(monday, Change::Moved(jiff::civil::Time::constant(22, 0, 0, 0), jiff::civil::Time::constant(23, 0, 0, 0))))]);
        let items = for_you_items(&list, &changes, monday, 2, &now);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert!(ids.contains(&"for-you:2026-10-05/m") && !ids.contains(&"for-you:2026-10-06/m"), "taken out on Tuesday: {ids:?}");
        assert!(ids.contains(&"for-you:2026-10-04/late"), "Sunday's, into Monday's first half hour: {ids:?}");
        let music = items.iter().find(|i| i.id == "for-you:2026-10-05/m").unwrap();
        assert_eq!((music.kind, music.title.as_str(), music.line.as_str(), music.owner.as_str()), (timeline::Kind::ForYou, tr().text("capacity-gain-slot", None).as_str(), "Music", "for-you:m"));
        assert!(!music.can.tick && music.can.drag == timeline::Move::None && music.address.is_empty(), "no box, nothing to press");
        let late = items.iter().find(|i| i.id == "for-you:2026-10-05/late").unwrap();
        assert_eq!((late.time.whole(&zone).0, late.certainty.clone()), ("2026-10-05T22:00[Europe/Paris]".parse::<Zoned>().unwrap().timestamp().as_second(), timeline::Certainty::ThatDay));
        assert_eq!(serde_json::to_value(timeline::Kind::ForYou).unwrap(), "for-you", "the window's word for its kind");
    }

    #[test]
    fn health_s_list_and_the_agenda_give_lunch_one_time() {
        let _health_tests = crate::health::health_files_held();
        sioul_core::config::stand_ins_only();
        work::forget_plan();
        let health = sioul_core::health::Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nmeals_on = true\n").unwrap();
        let (now, zone) = (Zoned::now(), TimeZone::system());
        let later = now.date().checked_add(jiff::Span::new().days(2)).unwrap();
        let at = |hour: i8, minute: i8| later.at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        // An appointment across the usual lunch.
        let event = Occurrence { key: "/c/lunch-meeting.ics".into(), uid: "lunch-meeting".into(), summary: "Meeting".into(), start: at(12, 0), end: at(13, 30), ..Occurrence::default() };
        let needs = sioul_core::needs::Needs::read(&health);
        let days = sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path());
        let agenda_lunch = needs_items(&needs, &days, None, std::slice::from_ref(&event), later, 1, &now).into_iter().find(|i| i.id == timeline::need_id(later, "meal:1")).map(|i| i.time.whole(&zone).0);
        let card: serde_json::Value = serde_json::from_str(&crate::health::need_item_with(&later.to_string(), "meal:1", &[event.clone()])).unwrap();
        let clock = |t: i64| jiff::Timestamp::from_second(t).unwrap().to_zoned(zone.clone()).strftime("%H:%M").to_string();
        assert!(agenda_lunch.is_some_and(|t| t >= at(13, 30)), "pushed past the meeting: {agenda_lunch:?}");
        assert_eq!(card["item"]["from"].as_str(), agenda_lunch.map(clock).as_deref(), "{card}");
        // Today, both read the plan's pushes (`Settings::shifts`): a re-plan that pushes a meal
        // otherwise shows Health's list again (`work::health_follows`), as it does the agenda.
        let pushed: std::collections::BTreeMap<String, i64> = [("meal:1".to_string(), 90)].into();
        assert!(work::health_follows(Some(&std::collections::BTreeMap::new()), &pushed), "a meal pushed by the new plan");
        assert!(work::health_follows(None, &pushed), "no plan of today before");
        assert!(!work::health_follows(Some(&pushed), &pushed.clone()), "pushed as before: not again");
        // Over, its time cannot be moved here.
        let after = later.at(23, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let over = needs_items(&needs, &days, None, &[], later, 1, &after).into_iter().find(|i| i.id == timeline::need_id(later, "meal:1")).unwrap();
        assert_eq!(over.can.drag, timeline::Move::None, "a meal over moves no more");
        // A day gone by: its writer refuses the drop, and the day's file stays as it was.
        let yesterday = now.date().yesterday().unwrap();
        let days_file = sioul_core::needs::Days::default_path();
        let before = std::fs::read(&days_file).ok();
        let asked = serde_json::json!({ "date": yesterday.to_string(), "key": "meal:1", "action": "move", "from": "14:00", "to": "14:30" }).to_string();
        assert_eq!(crate::health::change_need(&crate::hours::Hours::default(), &asked), tr().text("need-past", None));
        assert_eq!(std::fs::read(&days_file).ok(), before, "nothing written for a day gone by");
        let _ = std::fs::remove_file(&health);
    }
}
