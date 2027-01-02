// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the Clients view shows (docs/clients.md, "The view"): the clients of
//! today's and tomorrow's appointments, every client by name, one client's
//! whole page (who they are, what is tied to them, their file, their
//! history), one row of a database as its form reads it, and one search over
//! every file. Read from what the caller gives (`Base`), never written; a
//! part that does not open is counted, never taken for none.

use super::door::Door;
use super::record::Client;
use super::search::Place;
use super::template::{FieldDef, FieldType, FolderState, KindDef, Settings};
use super::ties::{Index, KeptIn, Tie, TieHow};
use super::{Error, appointment, file};
use crate::agenda::{EventRef, Occurrence};
use crate::contacts::Contact;
use crate::i18n::Translator;
use crate::links::{self, Related};
use crate::projectview::{Moment, Named};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// What the view reads beside the files.
#[derive(Clone, Copy)]
pub struct Base<'a> {
    pub door: &'a dyn Door,
    pub settings: &'a Settings,
    pub clients: &'a [Client],
    /// How many clients' records do not open: none of them is among `clients`.
    pub unread: usize,
    pub contacts: &'a [Contact],
    pub events: &'a [EventRef],
    pub index: &'a Index,
    pub today: Date,
    pub zone: &'a TimeZone,
    pub tr: &'a Translator,
    /// What an address names (`links::World::describe`).
    pub describe: &'a dyn Fn(&str) -> Related,
}

/// A client in a list.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ListRow {
    pub id: String,
    pub name: String,
    /// "Last on 3 November", "" when nothing says it.
    pub line: String,
}

/// An appointment of today or tomorrow with a client.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Visit {
    pub client: String,
    pub name: String,
    /// The client's name is in the title alone: offered, never tied by itself.
    pub offered: bool,
    pub title: String,
    /// "14:00", "" for a whole day.
    pub time: String,
    pub start: i64,
    /// Its file, to open its card.
    pub key: String,
    pub uri: String,
    pub tomorrow: bool,
    /// Its day in words, "Monday 2 November", for one of the past; "" else.
    pub day: String,
    /// The row written on it (`<kind>/<row>`), "" none.
    pub row: String,
    /// Which time of a repeating appointment (`agenda::Turn::rid`), for the row's tie; "" for any other.
    pub rid: String,
}

/// The view's two lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Page {
    pub visits: Vec<Visit>,
    pub clients: Vec<ListRow>,
    pub archived: Vec<ListRow>,
    /// How many of the archived have passed the keeping time set, in words ("" none).
    pub over: String,
    /// How many clients do not open, so are in neither list, in words ("" none).
    pub unread: String,
}

/// A folder a file can go into, by its path in words: "Contracts ▸ 2026".
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FolderName {
    pub id: String,
    pub name: String,
}

/// A client something can be filed with, and the folders of their file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub line: String,
    pub folders: Vec<FolderName>,
}

/// A place of a file where words were found.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FoundRow {
    pub client: String,
    pub name: String,
    /// "Treatment of 3 November · Skin".
    pub place: String,
    /// The line holding the words.
    pub line: String,
    /// What to open in the file: "row", "note", "" the client.
    pub opens: String,
    /// A row's kind; "file" for an attachment.
    pub kind: String,
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Search {
    pub found: Vec<FoundRow>,
    pub damaged: usize,
}

/// A row of a database in its list.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RowLine {
    pub id: String,
    pub kind: String,
    /// "Monday 2 November", with its year when it is not this one.
    pub day: String,
    pub line: String,
    /// Its own mark, or what its kind and the fields filled say.
    pub health: bool,
}

/// A database of the file: a kind and its rows, the newest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Database {
    pub id: String,
    pub name: String,
    /// A row can be added (the kind is in the template, not archived).
    pub adds: bool,
    pub rows: Vec<RowLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct NoteLine {
    pub id: String,
    pub title: String,
    pub day: String,
    /// Its own mark, or its folder's.
    pub health: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FileLine {
    pub id: String,
    pub name: String,
    /// "3 November · 240 KB".
    pub line: String,
    /// Its own mark, or its folder's.
    pub health: bool,
    /// Its own mark alone, and the words for its folder's, "" none.
    pub marked: bool,
    pub health_by: String,
    /// The generation its description was read at, as a text: what a mark goes over.
    pub read: String,
}

/// A folder of the file and what it holds; the first, id "", is the file's root.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FolderFile {
    pub id: String,
    pub name: String,
    pub parent: String,
    /// "No longer in your template", "Not in this device's template yet", "".
    pub says: String,
    /// What it holds is health by it, or by the folder it is in, in words; "" else.
    pub health_by: String,
    /// So only because this device's template cannot tell: no mark is known.
    pub health_unknown: bool,
    pub notes: Vec<NoteLine>,
    pub files: Vec<FileLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CardLine {
    pub uid: String,
    pub name: String,
    /// Its numbers and addresses.
    pub line: String,
    pub key: String,
}

/// A client's page whole.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Whole {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub archived: bool,
    /// "Client since March 2025 · last on 3 November · next on 1 December".
    pub line: String,
    pub cards: Vec<CardLine>,
    /// The billing identity, a line each.
    pub billing: Vec<String>,
    /// Today's appointment a session can be written on.
    pub session: Option<Visit>,
    /// The kind it is written as: the default one of those appointments make.
    pub session_kind: String,
    pub session_name: String,
    /// What is tied to them, invoices first, then projects, appointments, the rest.
    pub tied: Vec<Named>,
    /// The times of each tied appointment that are over, by its address, the latest first
    /// (`past`): what a session is written on, or the one written.
    pub past: BTreeMap<String, Vec<Visit>>,
    /// The file holds something.
    pub used: bool,
    /// It is not on this device: nothing of it is read nor written here.
    pub elsewhere: bool,
    pub description: String,
    /// The generation it was read at, as a text (a number of 64 bits is more than the page's numbers hold); "" none.
    pub description_generation: String,
    pub databases: Vec<Database>,
    pub folders: Vec<FolderFile>,
    pub history: Vec<Moment>,
    /// Parts of the file that do not open.
    pub damaged: usize,
    /// It stands by itself again after another device erased the client it
    /// was joined into, some of its file not found (`Client::freed`), in words; "" none.
    pub freed: String,
    /// The other versions of what two devices changed at once (`copies::every`).
    pub others: Vec<super::copies::Other>,
    /// What a file holding a health mark still asks: "profession", the question of the clients'
    /// settings while it has no answer; "agreed", the day the client agreed, once the answer is no
    /// and none is noted; "" else.
    pub asks: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ChoiceView {
    pub id: String,
    pub name: String,
}

/// A field of a row, as its form shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FieldView {
    pub id: String,
    pub name: String,
    /// `FieldType::id`.
    #[serde(rename = "type")]
    pub kind: String,
    pub unit: String,
    /// What its editor holds: a text, a number, a yes or no, a list of ids; null for none.
    pub value: serde_json::Value,
    /// Its value in words, "" for none.
    pub words: String,
    /// "as written before", "Fields of a newer template", "" for a value that fits.
    pub says: String,
    pub choices: Vec<ChoiceView>,
    /// What a record says once this field is filled ("Health, by “Skin”"), for a marked one; "" else.
    pub health_by: String,
}

/// One row, or a new one's blank form.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RowView {
    pub client: String,
    pub client_name: String,
    pub id: String,
    pub kind: String,
    pub kind_name: String,
    /// Its day and its time: "2026-11-03", "14:00" ("" none).
    pub day: String,
    pub time: String,
    pub day_words: String,
    /// Its own mark.
    pub health: bool,
    /// Its kind marks every record of it, or this device's template cannot tell, in words; "" else.
    pub health_by: String,
    /// The generation it was read at, as a text; "" for one not written yet.
    pub read: String,
    /// Written with a newer template: shown, never changed here.
    pub read_only: bool,
    pub fields: Vec<FieldView>,
    pub ties: Vec<Named>,
    /// The appointment it was written on; its `key` "" when that one is no longer there to open.
    pub appointment: Option<Visit>,
    /// The attachments of the client's file, which a field of them chooses among; none without such a field.
    pub files: Vec<ChoiceView>,
}

impl Base<'_> {
    fn client(&self, id: &str) -> Option<&Client> {
        self.clients.iter().find(|c| c.id == id)
    }

    fn say(&self, id: &str, name: &str, value: String) -> String {
        let mut args = crate::i18n::args();
        args.set(name.to_string(), value);
        self.tr.text(id, Some(&args))
    }

    pub fn day_words(&self, day: Date) -> String {
        self.tr.day_in(day, self.today)
    }

    fn at(&self, seconds: i64) -> Option<jiff::Zoned> {
        jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(self.zone.clone()))
    }

    /// Now, no later than the end of the day shown.
    fn now(&self) -> i64 {
        crate::zone::now().timestamp().as_second().min(self.start_of(self.today) + 86_400)
    }

    fn start_of(&self, day: Date) -> i64 {
        day.to_zoned(self.zone.clone()).map_or(0, |z| z.timestamp().as_second())
    }
}

/// A day, and a time when one is written: "2026-11-03T14:00:00+01:00", "2026-11-03".
pub(super) fn day_and_time(when: &str, zone: &TimeZone) -> (Option<Date>, String) {
    if let Ok(at) = when.trim().parse::<jiff::Timestamp>() {
        let at = at.to_zoned(zone.clone());
        return (Some(at.date()), at.strftime("%H:%M").to_string());
    }
    let day = when.trim().get(..10).and_then(|d| d.parse().ok());
    // A local time without an offset ("2026-11-03T14:00").
    let time = when.trim().get(11..16).filter(|t| t.as_bytes().get(2) == Some(&b':')).unwrap_or_default().to_string();
    (day, time)
}

/// An hour as it is typed: "14:30", "14h30", "14 h 30", "14h"; never one half typed ("14:3").
fn hour_of(text: &str) -> Option<jiff::civil::Time> {
    let bare: String = text.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let (h, m) = bare.split_once([':', 'h'])?;
    let digits = |t: &str| (1..=2).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
    let m = if m.is_empty() && bare.ends_with('h') { "00" } else { m };
    if !digits(h) || !digits(m) || m.len() != 2 {
        return None;
    }
    jiff::civil::Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok()
}

/// A row's moment as it is kept: its day, or its day and time where you are.
/// None for an hour that does not read: never taken for none.
pub fn when_of(day: Date, time: &str, zone: &TimeZone) -> Option<String> {
    if time.trim().is_empty() {
        return Some(day.to_string());
    }
    let at = day.to_datetime(hour_of(time)?).to_zoned(zone.clone()).ok()?;
    // With its offset, so that its first ten letters are its day where it happened.
    Some(at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string())
}

/// "Client since March 2025 · last on 3 November · next on 1 December".
fn facts_line(base: &Base, id: &str) -> String {
    let facts = base.index.facts(id, base.today);
    let day = |d: Date| base.day_words(d);
    [
        facts.since.map(|d| base.say("clients-since", "month", format!("{} {}", base.tr.text(&format!("month-{}", d.month()), None), d.year()))),
        facts.last.map(|d| base.say("clients-last", "day", day(d))),
        facts.next.map(|d| base.say("clients-next", "day", day(d))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// The row written on `event`'s time `o`, on `day`, among the rows of
/// `client` tied to it. A repeating event has one for each of its times: the
/// row tied to that very time (its `rid`, which stays when the time is moved),
/// else the one tied for the day that time was first on, or for the day it is
/// on, else, tied without a time's name, the one whose own day it is. A row
/// tied to another time shown (`shown`) is that one's. "" when that time has none.
fn row_on(base: &Base, event: &EventRef, client: &str, o: &Occurrence, day: Date, shown: &[Occurrence]) -> String {
    let at = links::event_uri(&event.uid);
    let ties = base.index.ties_to(&at);
    let rows = || ties.iter().filter(|t| t.client == client && t.kept == KeptIn::TieFile && t.at != t.client_uri());
    let first = crate::agenda::rid_instant(&o.rid, base.zone).and_then(|(at, _)| base.at(at)).map(|at| at.date());
    let of_another = |t: &Tie| !t.rid.is_empty() && shown.iter().any(|s| s.uid == o.uid && s.rid == t.rid);
    let found = if event.recurring {
        let free = || rows().filter(|t| !of_another(t));
        rows()
            .find(|t| !o.rid.is_empty() && t.rid == o.rid)
            .or_else(|| free().find(|t| first.is_some() && t.day == first))
            .or_else(|| free().find(|t| t.day == Some(day)))
            .or_else(|| free().find(|t| t.rid.is_empty() && base.index.row_day(&t.at) == Some(day)))
    } else { rows().find(|t| base.index.row_exists(&t.at)).or_else(|| rows().next()) };
    found.map(|t| row_part(&t.at)).unwrap_or_default()
}

/// Today's and tomorrow's appointments with a client, in their order, by the
/// agenda's `occurrences`; an offered one (its title names one client) said so.
fn visits(base: &Base, occurrences: &[Occurrence]) -> Vec<Visit> {
    let mut out: Vec<Visit> = Vec::new();
    for o in occurrences.iter().filter(|o| !o.cancelled && !o.declined && !o.busy) {
        let Some(day) = base.at(o.start).map(|at| at.date()) else { continue };
        let tomorrow = Some(day) == base.today.tomorrow().ok();
        if day != base.today && !tomorrow {
            continue;
        }
        let Some(event) = base.events.iter().find(|e| e.uid == o.uid) else { continue };
        let (client, offered) = match appointment::client_of_event(event, base.index, base.clients, base.contacts) {
            appointment::Found::Tied { client, .. } | appointment::Found::Card(client) => (client, false),
            appointment::Found::Offer(client) => (client, true),
            appointment::Found::None => continue,
        };
        let Some(who) = base.client(&client).filter(|c| c.listed()) else { continue };
        out.push(Visit {
            name: who.shown_name(base.contacts),
            row: row_on(base, event, &client, o, day, occurrences),
            rid: o.rid.clone(),
            client,
            offered,
            title: o.summary.clone(),
            time: if o.all_day { String::new() } else { base.at(o.start).map(|at| at.strftime("%H:%M").to_string()).unwrap_or_default() },
            start: o.start,
            key: o.key.clone(),
            uri: crate::links::event_uri(&o.uid),
            tomorrow,
            day: String::new(),
        });
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.name.cmp(&b.name)));
    out
}

/// How many times of one repeating appointment are offered, the latest ones, and how far back they are looked for.
const PAST_TIMES: usize = 12;
const PAST_DAYS: i64 = 400;

/// The times of the appointment tied by `tie` that are over by `now`, the latest first, each with
/// its record when one is written on it. One without a record only where a session could be
/// written: never a time to come, cancelled, or declined, nor one whose event is not here.
fn past(base: &Base, tie: &Tie, client: &Client, now: i64) -> Vec<Visit> {
    let visit = |o: &Occurrence, row: String| Visit {
        client: client.id.clone(),
        name: client.shown_name(base.contacts),
        title: o.summary.clone(),
        time: if o.all_day { String::new() } else { base.at(o.start).map(|at| at.strftime("%H:%M").to_string()).unwrap_or_default() },
        start: o.start,
        key: o.key.clone(),
        uri: tie.other.clone(),
        day: base.at(o.start).map(|at| base.day_words(at.date())).unwrap_or_default(),
        row,
        rid: o.rid.clone(),
        ..Visit::default()
    };
    let Some(event) = base.events.iter().find(|e| links::event_uri(&e.uid) == tie.other) else {
        // Its records stay: each says the day its tie kept.
        let mut rows: Vec<Visit> = base.index.ties_to(&tie.other).into_iter().filter(|t| t.client == client.id && base.index.row_exists(&t.at)).map(|t| visit(&Occurrence { start: t.day.or_else(|| base.index.row_day(&t.at)).map_or(0, |d| base.start_of(d)), all_day: true, summary: t.title.clone(), rid: t.rid.clone(), ..Occurrence::default() }, row_part(&t.at))).collect();
        rows.sort_by_key(|v| -v.start);
        return rows;
    };
    times_over(base, event, &client.id, now - PAST_DAYS * 86_400, now).into_iter().map(|(o, row)| visit(&o, row)).take(PAST_TIMES).collect()
}

/// The times of `event` over by `now`, those of a repeating one since `from`, the latest first,
/// each with the record of `client` written on it ("" none): one without a record only when it is
/// neither cancelled nor declined, each time by its own answer.
fn times_over(base: &Base, event: &EventRef, client: &str, from: i64, now: i64) -> Vec<(Occurrence, String)> {
    let over = |end: i64, start: i64| start > 0 && end.max(start) <= now;
    let one = |rid: String, start: i64, end: i64, all_day: bool, cancelled: bool, title: &str| Occurrence { uid: event.uid.clone(), key: event.key.clone(), summary: title.to_string(), start, end, all_day, cancelled, rid, ..Occurrence::default() };
    let text = if event.recurring || !event.guests.is_empty() { crate::files::read_to_string(std::path::Path::new(&event.key)).unwrap_or_default() } else { String::new() };
    let mut times: Vec<Occurrence> = if event.recurring {
        crate::agenda::turns(&text, from, now, base.zone).into_iter().map(|t| Occurrence { attendees: t.attendees, ..one(t.rid, t.start, t.end, t.all_day, t.cancelled, if t.title.trim().is_empty() { &event.summary } else { &t.title }) }).collect()
    } else {
        let guests = crate::agenda::participants(&text).into_iter().map(|p| crate::agenda::Attendee { name: p.name, address: p.address, answer: p.answer }).collect();
        vec![Occurrence { attendees: guests, ..one(String::new(), event.start, event.end, event.all_day, event.cancelled, &event.summary) }]
    };
    times.retain(|o| over(o.end, o.start));
    times.sort_by_key(|o| -o.start);
    // Who organizes it has no answer to give, listed among its guests or not.
    let organizer = crate::agenda::participants(&text).into_iter().find(|p| p.organizer).map(|p| p.address);
    for o in &mut times {
        o.attendees.retain(|a| organizer.as_ref().is_none_or(|by| !by.eq_ignore_ascii_case(a.address.trim())));
    }
    crate::agenda::mark_declined(&mut times, &crate::agenda::own_addresses());
    times
        .iter()
        .filter_map(|o| {
            let day = base.at(o.start)?.date();
            let row = row_on(base, event, client, o, day, &times);
            (!row.is_empty() || !(o.cancelled || event.cancelled || o.declined)).then(|| (o.clone(), row))
        })
        .collect()
}

/// The times of each client's appointments that ended after `from` and by `now` and have no
/// record, by the event's address: what « Write the session » tells (docs/rules.md, phase 39).
/// One with several clients stays while one of them has no record. A client named by an
/// appointment's title alone is no client of it.
fn unwritten(base: &Base, from: i64, now: i64) -> BTreeMap<String, Vec<Occurrence>> {
    let mut out: BTreeMap<String, Vec<Occurrence>> = BTreeMap::new();
    for event in base.events {
        let uri = links::event_uri(&event.uid);
        let clients: BTreeSet<&str> = base.index.ties_to(&uri).into_iter().filter(|t| t.how == TieHow::Appointment).map(|t| t.client.as_str()).filter(|id| base.client(id).is_some_and(Client::listed)).collect();
        let mut times: Vec<Occurrence> = Vec::new();
        for client in clients {
            for (o, row) in times_over(base, event, client, from, now) {
                if row.is_empty() && o.end.max(o.start) > from && !times.iter().any(|t| (t.start, &t.rid) == (o.start, &o.rid)) {
                    times.push(o);
                }
            }
        }
        if !times.is_empty() {
            times.sort_by_key(|o| -o.start);
            out.insert(uri, times);
        }
    }
    out
}

/// Those of `events` with a time over after `from` and by `now`: their own files alone are read.
fn over_within(events: Vec<EventRef>, from: i64, now: i64, zone: &TimeZone) -> Vec<EventRef> {
    let came = |e: &EventRef| {
        if !e.recurring {
            return e.end.max(e.start) > from && e.end.max(e.start) <= now;
        }
        // Over for longer than that: `over` is the start of its last time, or later.
        if e.over > 0 && e.over + (e.end - e.start).max(0) <= from {
            return false;
        }
        let text = crate::files::read_to_string(std::path::Path::new(&e.key)).unwrap_or_default();
        crate::agenda::turns(&text, from, now, zone).iter().any(|t| !t.cancelled && t.end > from && t.end <= now)
    };
    events.into_iter().filter(|e| e.task.is_empty() && !e.uid.is_empty() && !e.cancelled && e.start > 0 && e.start <= now && came(e)).collect()
}

/// `unwritten` on this device: none while its clients' files are not open, nor while no kind of
/// record is written on an appointment.
pub fn unwritten_here(from: i64, now: i64) -> BTreeMap<String, Vec<Occurrence>> {
    let none = BTreeMap::new();
    let Ok(config) = crate::config::Config::load(&crate::config::default_path()) else { return none };
    let Ok(door) = super::door::opened() else { return none };
    if session_kind(&config.clients).is_none() {
        return none;
    }
    unwritten_of(door.as_ref(), &config.clients, crate::agenda::event_refs(), &crate::contacts::all, from, now)
}

/// `unwritten_here`'s work: nothing of the clients' files nor of the contacts (`contacts`) is read
/// while none of `events` has a time over after `from`.
fn unwritten_of(door: &dyn Door, settings: &Settings, events: Vec<EventRef>, contacts: &dyn Fn() -> Vec<Contact>, from: i64, now: i64) -> BTreeMap<String, Vec<Occurrence>> {
    let none = BTreeMap::new();
    let zone = crate::zone::current();
    let events = over_within(events, from, now, &zone);
    if events.is_empty() {
        return none;
    }
    let every = match super::record::every(door) {
        Ok(read) => read.items,
        Err(e) => {
            eprintln!("sioul: the clients' records were not read for the rules: {e}");
            return none;
        }
    };
    if every.is_empty() {
        return none;
    }
    let loaded = links::Loaded { events, contacts: contacts(), local: links::LocalLinks::load(&links::LocalLinks::default_path()), ..links::Loaded::default() };
    let linked = super::linked::links(&loaded);
    let index = Index::build(door, &every, &super::ties::Sources { contacts: &loaded.contacts, events: &loaded.events, links: &linked, ..super::ties::Sources::default() });
    let clients: Vec<Client> = every.into_iter().filter(Client::listed).collect();
    let (tr, world) = (Translator::new("en"), loaded.world());
    let describe = |uri: &str| world.describe(uri);
    let today = crate::zone::now().date();
    unwritten(&Base { door, settings, clients: &clients, unread: 0, contacts: &loaded.contacts, events: &loaded.events, index: &index, today, zone: &zone, tr: &tr, describe: &describe }, from, now)
}

/// The appointment a record was written on, its own time of a repeating one. One that is no longer
/// there, or whose calendar is not on this device, by the day and the title its tie kept, without a
/// file to open (`key` ""); None when nothing is left to say of it.
fn appointment_of(base: &Base, client: &Client, row_uri: &str) -> Option<Visit> {
    let tie = base.index.of_row(row_uri).find(|t| t.how == TieHow::Appointment)?;
    let said = |title: &str, start: i64, all_day: bool, key: &str| {
        let at = base.at(start).filter(|_| start > 0);
        Visit {
            client: client.id.clone(),
            title: title.trim().to_string(),
            day: at.as_ref().map(|at| base.day_words(at.date())).unwrap_or_default(),
            time: at.filter(|_| !all_day).map(|at| at.strftime("%H:%M").to_string()).unwrap_or_default(),
            start,
            key: key.to_string(),
            uri: tie.other.clone(),
            row: row_part(row_uri),
            rid: tie.rid.clone(),
            ..Visit::default()
        }
    };
    let here = base.events.iter().find(|e| links::event_uri(&e.uid) == tie.other).and_then(|event| {
        let words = |own: &str| if !tie.words().trim().is_empty() && tie.shown.is_some() { tie.words().to_string() } else if own.trim().is_empty() { event.summary.clone() } else { own.to_string() };
        if !event.recurring {
            return Some(said(&words(""), event.start, event.all_day, &event.key));
        }
        let text = crate::files::read_to_string(std::path::Path::new(&event.key)).ok()?;
        let turn = match tie.day {
            _ if !tie.rid.is_empty() => crate::agenda::turn_named(&text, &tie.rid, base.zone),
            Some(day) => crate::agenda::turns(&text, base.start_of(day), base.start_of(day) + 86_400, base.zone).into_iter().next(),
            None => None,
        }?;
        Some(said(&words(&turn.title), turn.start, turn.all_day, &event.key))
    });
    let gone = || said(tie.words(), tie.day.or_else(|| base.index.row_day(row_uri)).map_or(0, |d| base.start_of(d)), true, "");
    Some(here.unwrap_or_else(gone)).filter(|v| !(v.title.is_empty() && v.key.is_empty() && v.day.is_empty()))
}

/// A record written on an appointment, as the appointment's card names it: "Treatment · Marie Exemple".
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RecordOn {
    pub client: String,
    /// `<kind>/<row>`.
    pub row: String,
    pub words: String,
}

/// The records written on the time of the event `uri` that starts at `start`, one by client.
pub fn records_on(base: &Base, uri: &str, start: i64) -> Vec<RecordOn> {
    let Some(event) = base.events.iter().find(|e| links::event_uri(&e.uid) == uri) else { return Vec::new() };
    let mut clients: Vec<&str> = base.index.ties_to(uri).iter().filter(|t| t.at != t.client_uri()).map(|t| t.client.as_str()).collect();
    clients.sort_unstable();
    clients.dedup();
    if clients.is_empty() {
        return Vec::new();
    }
    let near: Vec<Occurrence> = if event.recurring {
        let text = crate::files::read_to_string(std::path::Path::new(&event.key)).unwrap_or_default();
        crate::agenda::turns(&text, start - 2 * 86_400, start + 2 * 86_400, base.zone).into_iter().map(|t| Occurrence { uid: event.uid.clone(), rid: t.rid, start: t.start, ..Occurrence::default() }).collect()
    } else {
        vec![Occurrence { uid: event.uid.clone(), start: event.start, ..Occurrence::default() }]
    };
    let Some(time) = near.iter().find(|o| !event.recurring || o.start == start) else { return Vec::new() };
    let Some(day) = base.at(time.start).map(|at| at.date()) else { return Vec::new() };
    clients
        .into_iter()
        .filter_map(|id| {
            let client = base.client(id).filter(|c| c.listed())?;
            let row = row_on(base, event, id, time, day, &near);
            let (kind, row_id) = row.split_once('/')?;
            if !base.index.row_exists(&super::address::row_uri(id, kind, row_id)) {
                return None;
            }
            let name = base.settings.kind.get(kind).map_or(kind, |k| k.name.as_str());
            Some(RecordOn { client: id.to_string(), words: format!("{name} · {}", client.shown_name(base.contacts)), row })
        })
        .collect()
}

/// `<kind>/<row>` of a row's address, "" for anything else.
fn row_part(uri: &str) -> String {
    match super::address::Address::parse(uri) {
        Some(super::address::Address::Row { kind, row, .. }) => format!("{kind}/{row}"),
        _ => String::new(),
    }
}

/// The organisation a client is billed as, or the one of their card, when the name shown is another
/// (a business listed under the name of the person met there).
fn organisation(base: &Base, client: &Client, name: &str) -> Option<String> {
    let of_card = client.cards.iter().filter_map(|uid| base.contacts.iter().find(|c| c.uid == *uid)).map(|c| c.org.as_str());
    std::iter::once(client.billing.name.as_str()).chain(of_card).map(str::trim).find(|o| !o.is_empty()).filter(|o| *o != name.trim()).map(str::to_string)
}

/// The name a record that does not open still says: each line of its text that reads is read.
fn name_left(text: &str, contacts: &[Contact]) -> Option<String> {
    let mut good = String::new();
    for line in text.lines().take(500) {
        let more = format!("{good}{line}\n");
        if more.parse::<toml::Table>().is_ok() {
            good = more;
        }
    }
    let read: toml::Table = good.parse().ok()?;
    let name = |t: &toml::Table| t.get("name").and_then(toml::Value::as_str).map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    let of_card = || {
        let uids: Vec<&str> = match read.get("cards")? {
            toml::Value::Table(t) => t.keys().map(String::as_str).collect(),
            toml::Value::Array(a) => a.iter().filter_map(toml::Value::as_str).collect(),
            _ => Vec::new(),
        };
        contacts.iter().find(|c| uids.contains(&c.uid.as_str())).map(|c| if c.name.trim().is_empty() { c.org.trim() } else { c.name.trim() }.to_string()).filter(|n| !n.is_empty())
    };
    name(&read).or_else(of_card).or_else(|| read.get("billing").and_then(toml::Value::as_table).and_then(name))
}

/// Which clients' records do not open, in one line, "" when every one does. Each by the name its
/// record still says, else the one another device's version of it says, else the one an invoice
/// (`invoices`) bills; by its folder when nothing does, which a backup holds it under.
pub fn which_unread(door: &dyn Door, tr: &Translator, invoices: &[crate::invoice::Invoice], contacts: &[Contact]) -> Result<String, Error> {
    let mut which: Vec<String> = Vec::new();
    for id in super::record::ids(door)? {
        if !matches!(super::record::read(door, &id), Err(Error::Damaged(_))) {
            continue;
        }
        let path = super::record::record_path(&id);
        let here = || door.read_text(&path).ok().flatten().and_then(|(text, _)| name_left(&text, contacts));
        let elsewhere = || door.copies(&super::record::folder(&id)).ok()?.iter().filter(|c| super::copies::original(c).is_some_and(|(of, _)| of == path)).find_map(|c| name_left(&String::from_utf8(door.read_copy(c).ok()??).ok()?, contacts));
        let billed = || invoices.iter().filter(|i| super::address::Address::parse(&i.client_ref).is_some_and(|a| a.client() == id)).map(|i| i.client.name.trim().to_string()).find(|n| !n.is_empty());
        which.push(here().or_else(elsewhere).or_else(billed).unwrap_or_else(|| {
            let mut args = crate::i18n::args();
            args.set("folder", super::record::folder(&id));
            tr.text("clients-unread-folder", Some(&args))
        }));
    }
    which.sort_by_cached_key(|n| crate::text::fold(n).into_iter().collect::<String>());
    Ok(if which.is_empty() { String::new() } else { which.join(" · ") })
}

/// The view's lists: who comes today and tomorrow, every client by name, the archived apart.
pub fn page(base: &Base, occurrences: &[Occurrence]) -> Page {
    let mut out = Page { visits: visits(base, occurrences), ..Page::default() };
    let over = super::keep::reached_end(base.clients, base.index, base.settings, base.today);
    let years = base.settings.protect.kept_years;
    if !over.is_empty() {
        let mut args = crate::i18n::args();
        args.set("n", over.len());
        args.set("years", i64::from(years));
        out.over = base.tr.text("clients-kept-over", Some(&args));
    }
    if base.unread > 0 {
        out.unread = base.tr.text("clients-unread", Some(&base.tr.counted(base.unread)));
    }
    for c in base.clients.iter().filter(|c| c.listed()) {
        let past = over.contains(&c.id).then(|| base.tr.text("clients-kept-past", None));
        let last = base.index.facts(&c.id, base.today).last.map(|d| base.say("clients-last-on", "day", base.day_words(d)));
        let name = c.shown_name(base.contacts);
        let line = organisation(base, c, &name).into_iter().chain(last).chain(past).collect::<Vec<_>>().join(" · ");
        let row = ListRow { id: c.id.clone(), name, line };
        if c.archived.is_some() { out.archived.push(row) } else { out.clients.push(row) }
    }
    let by_name = |row: &ListRow| crate::text::fold(&row.name).into_iter().collect::<String>();
    out.clients.sort_by_cached_key(by_name);
    out.archived.sort_by_cached_key(by_name);
    out
}

/// The clients something can be filed with (a download's card): those of
/// today's and tomorrow's appointments first, in their order, as « Aujourd'hui »
/// shows them, then every other by name, the archived last. Nothing of their
/// files is read: the folders are the template's and each client's own.
pub fn choices(base: &Base, occurrences: &[Occurrence]) -> Vec<Choice> {
    let lists = page(base, occurrences);
    let mut out: Vec<Choice> = Vec::new();
    for v in &lists.visits {
        if out.iter().all(|c| c.id != v.client) {
            let day = base.at(v.start).map(|at| base.day_words(at.date())).unwrap_or_default();
            out.push(Choice { id: v.client.clone(), name: v.name.clone(), line: [day, v.time.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "), folders: Vec::new() });
        }
    }
    let archived = base.tr.text("clients-archived", None);
    let rest = lists.clients.into_iter().map(|c| (c, false)).chain(lists.archived.into_iter().map(|c| (c, true)));
    for (row, away) in rest {
        if out.iter().all(|c| c.id != row.id) {
            let line = away.then(|| archived.clone()).into_iter().chain(Some(row.line).filter(|l| !l.is_empty())).collect::<Vec<_>>().join(" · ");
            out.push(Choice { id: row.id, name: row.name, line, folders: Vec::new() });
        }
    }
    for choice in &mut out {
        choice.folders = base.client(&choice.id).map(|c| folder_names(c, base.settings)).unwrap_or_default();
    }
    out
}

/// The folders a client's file offers now, one in another by its path in words; those no longer in the template left out.
pub fn folder_names(client: &Client, settings: &Settings) -> Vec<FolderName> {
    let all = super::template::folders_of(&client.own_folders, settings, &BTreeSet::new());
    let within = |f: &super::template::FolderView| all.iter().find(|up| !f.parent.is_empty() && up.id == f.parent).map(|up| format!("{} ▸ ", up.name)).unwrap_or_default();
    all.iter().map(|f| FolderName { id: f.id.clone(), name: format!("{}{}", within(f), f.name) }).collect()
}

/// Every place holding all the words, the clients by name, each place said in words.
pub fn search(base: &Base, words: &str) -> Result<Search, Error> {
    let read = super::search::search(base.door, base.clients, base.contacts, base.settings, &|id| supply_name(base, id), words)?;
    let mut out = Search { damaged: read.damaged + base.unread, ..Search::default() };
    for hit in read.items {
        let Some(client) = base.client(&hit.client) else { continue };
        let word = |id: &str| base.tr.text(id, None);
        let mut row = FoundRow { client: hit.client.clone(), name: client.shown_name(base.contacts), line: hit.line.clone(), ..FoundRow::default() };
        match &hit.place {
            Place::Name => row.line = String::new(),
            Place::Card(_) => row.place = word("clients-place-card"),
            Place::Description => row.place = word("clients-place-description"),
            Place::Note(id) => {
                row.place = word("clients-place-note");
                row.opens = "note".into();
                row.id = id.clone();
            }
            Place::Row(kind, id, field) => {
                let def = base.settings.kind.get(kind);
                let day = file::row(base.door, &hit.client, kind, id).ok().flatten().and_then(|r| day_and_time(&r.when, base.zone).0);
                let name = def.map_or(kind.as_str(), |k| k.name.as_str()).to_string();
                let of_day = match day {
                    Some(d) => {
                        let mut args = crate::i18n::args();
                        args.set("kind", name);
                        args.set("day", base.day_words(d));
                        base.tr.text("clients-place-row", Some(&args))
                    }
                    None => name,
                };
                let field = def.and_then(|k| k.field.get(field)).map_or(field.as_str(), |f| f.name.as_str());
                row.place = format!("{of_day} · {field}");
                row.opens = "row".into();
                row.kind = kind.clone();
                row.id = id.clone();
            }
            Place::Attachment(id) | Place::PdfText(id) => {
                row.place = word("clients-place-attachment");
                row.kind = "file".into();
                row.id = id.clone();
            }
        }
        out.found.push(row);
    }
    out.found.sort_by_cached_key(|r| crate::text::fold(&r.name).into_iter().collect::<String>());
    Ok(out)
}

/// A field's value in words; "" for none.
pub(super) fn value_words(base: &Base, value: &file::Value, def: Option<&FieldDef>, files: &BTreeMap<String, String>) -> String {
    use file::Value;
    let choice = |id: &String| def.and_then(|d| d.choice.get(id)).map_or(id.clone(), |c| c.name.clone());
    match value {
        Value::Empty => String::new(),
        Value::Line(t) | Value::Text(t) | Value::AsWrittenBefore(t) => t.trim().to_string(),
        Value::Number { value, unit } => format!("{} {}", base.tr.plain_number(*value), unit).trim().to_string(),
        Value::Amount(m) => base.tr.money_cents(*m),
        Value::Day(d) => base.day_words(*d),
        Value::Duration(minutes) => crate::timereport::duration(u32::try_from(*minutes).unwrap_or(0)),
        Value::Choices(ids) => ids.iter().map(choice).collect::<Vec<_>>().join(", "),
        Value::YesNo(yes) => base.tr.text(if *yes { "clients-yes" } else { "clients-no" }, None),
        Value::Supply(used) => used.iter().map(|u| format!("{} × {}", supply_name(base, &u.id), base.tr.plain_number(u.quantity))).collect::<Vec<_>>().join(", "),
        Value::Attachment(ids) => ids.iter().map(|id| files.get(id).cloned().unwrap_or_else(|| base.tr.text("clients-file-gone", None))).collect::<Vec<_>>().join(", "),
        Value::Unknown(raw) => raw.as_str().map_or_else(|| raw.to_string(), str::to_string),
    }
}

/// A supply by its name, else its id.
pub(super) fn supply_name(base: &Base, id: &str) -> String {
    Some((base.describe)(&crate::links::supply_uri(id)).title).filter(|name| !name.is_empty()).unwrap_or_else(|| id.to_string())
}

/// How many fields a row's line is made of when the person chose none.
const LINE_FIELDS: usize = 3;

/// A row's line: its kind's words with the fields in their place
/// ("{services} · {price}"), else the fields shown; empty parts leave no
/// separator behind. A kind that says neither has its first fields that hold
/// something, in their order, a long text only when nothing else says
/// anything. A field removed never shows.
pub(super) fn row_line(base: &Base, row: &file::Row, def: Option<&KindDef>, files: &BTreeMap<String, String>) -> String {
    let Some(def) = def else { return String::new() };
    let words = |id: &str| value_words(base, &row.value(Some(def), id), def.field.get(id), files);
    let first = |text: &str| text.lines().next().unwrap_or_default().trim().to_string();
    let one = |id: &str| first(&words(id));
    if let Some(line) = def.line_words() {
        let mut parts = Vec::new();
        for part in line.split(" · ") {
            let mut filled = part.to_string();
            let mut held = !part.contains('{');
            for (id, field) in &def.field {
                let mark = super::template::mark(id);
                if filled.contains(&mark) {
                    let words = if field.removed == 0 { one(id) } else { String::new() };
                    held |= !words.is_empty();
                    filled = filled.replace(&mark, &words);
                }
            }
            if held && !filled.trim().is_empty() {
                parts.push(filled.trim().to_string());
            }
        }
        return parts.join(" · ");
    }
    let used: Vec<(&String, &FieldDef)> = def.fields().into_iter().filter(|(_, f)| f.removed == 0).collect();
    if def.line_chosen() {
        return used.iter().filter(|(_, f)| f.shown).map(|(id, _)| one(id)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    let (mut short, mut long) = (Vec::new(), None);
    for (id, f) in used.iter().filter(|(_, f)| !matches!(f.kind, FieldType::Unknown(_))) {
        let words = words(id);
        let Some(line) = words.lines().map(first).find(|l| !l.is_empty()) else { continue };
        // Words of several lines, left by a change of type, are a long text too.
        if f.kind == FieldType::Text || words.lines().count() > 1 {
            long = long.or(Some(line));
        } else if short.len() < LINE_FIELDS {
            short.push(line);
        }
    }
    if short.is_empty() { long.unwrap_or_default() } else { short.join(" · ") }
}

/// A tie as the page names it: the thing as it is now, else what the tie kept of it.
fn named(base: &Base, tie: &Tie) -> Named {
    let found = (base.describe)(&tie.other);
    let here = found.found;
    let title = if tie.how == TieHow::Appointment && tie.shown.is_some() && !tie.words().trim().is_empty() {
        tie.words().to_string()
    } else if here && !found.title.trim().is_empty() {
        found.title.clone()
    } else {
        tie.words().to_string()
    };
    let when = found.when.or_else(|| tie.day.map(|d| base.start_of(d))).unwrap_or(0);
    let kind = serde_json::to_value(found.kind).ok().and_then(|k| k.as_str().map(str::to_string)).unwrap_or_default();
    // A project's state in your words: its file holds an id ("open").
    let detail = match found.detail.as_str() {
        state @ ("open" | "waiting" | "closed") if found.kind == links::Kind::Project => base.tr.text(&format!("project-status-{state}"), None),
        _ => found.detail,
    };
    Named {
        title: if title.trim().is_empty() { found.title } else { title },
        detail,
        date: base.at(when).filter(|_| when > 0).map(|at| base.day_words(at.date())).unwrap_or_default(),
        when,
        kind: if here { kind } else { String::new() },
        uri: found.uri,
        key: found.key,
        ..Named::default()
    }
}

/// In which order a tie shows: invoices, projects, appointments, tasks, messages, the rest.
fn rank(how: TieHow) -> u8 {
    match how {
        TieHow::Invoice | TieHow::InvoiceLine => 0,
        TieHow::Project => 1,
        TieHow::Appointment => 2,
        TieHow::Task => 3,
        TieHow::Message => 4,
        _ => 5,
    }
}

/// A part read: what it holds, or nothing and one more that does not open.
fn part<T: Default>(read: Result<T, Error>, damaged: &mut usize) -> Result<T, Error> {
    match read {
        Err(Error::Damaged(_)) => {
            *damaged += 1;
            Ok(T::default())
        }
        other => other,
    }
}

pub(super) fn card_lines(base: &Base, client: &Client) -> Vec<CardLine> {
    client
        .cards
        .iter()
        .map(|uid| match base.contacts.iter().find(|c| &c.uid == uid) {
            Some(c) => CardLine {
                uid: uid.clone(),
                name: if c.name.trim().is_empty() { c.org.trim().to_string() } else { c.name.trim().to_string() },
                line: c.phones.iter().chain(&c.emails).map(|l| l.value.trim()).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                key: c.key.clone(),
            },
            None => CardLine { uid: uid.clone(), name: base.tr.text("clients-card-gone", None), ..CardLine::default() },
        })
        .collect()
}

pub(super) fn billing_lines(client: &Client, profiles: &super::Clients) -> Vec<String> {
    let b = client.billing_of(profiles);
    let address = b.address.lines.iter().map(|l| l.trim().to_string()).chain([format!("{} {}", b.address.postcode.trim(), b.address.city.trim()).trim().to_string()]).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
    [b.name.trim().to_string(), address, b.email.trim().to_string()].into_iter().chain(b.ids.iter().map(|i| i.value.trim().to_string())).filter(|l| !l.is_empty()).collect()
}

/// The databases: each kind of the template in use, and each other kind the file holds rows of.
fn databases(base: &Base, id: &str, files: &BTreeMap<String, String>, history: &mut Vec<Moment>, damaged: &mut usize) -> Result<Vec<Database>, Error> {
    let heads = part(file::rows(base.door, id), damaged)?;
    *damaged += heads.damaged;
    let held: BTreeSet<&str> = heads.items.iter().map(|h| h.kind.as_str()).collect();
    let mut kinds: Vec<(String, Option<&KindDef>)> = base.settings.kinds().into_iter().filter(|(k, d)| d.archived == 0 || held.contains(k.as_str())).map(|(k, d)| (k.clone(), Some(d))).collect();
    kinds.extend(held.iter().filter(|k| !base.settings.kind.contains_key(**k)).map(|k| (k.to_string(), None)));
    let mut out = Vec::new();
    for (kind, def) in kinds {
        let mut rows = if held.contains(kind.as_str()) { part(file::rows_of_kind(base.door, id, &kind), damaged)? } else { super::Read::default() };
        *damaged += rows.damaged;
        rows.items.sort_by(|a, b| b.when.cmp(&a.when).then(a.id.cmp(&b.id)));
        let name = def.map_or(kind.clone(), |d| d.name.clone());
        let mut lines = Vec::new();
        for row in &rows.items {
            let (day, _) = day_and_time(&row.when, base.zone);
            let line = row_line(base, row, def, files);
            let words = day.map(|d| base.day_words(d)).unwrap_or_default();
            if let Some(d) = day {
                history.push(Moment { when: base.start_of(d), date: words.clone(), kind: "row".into(), title: name.clone(), detail: line.clone(), uri: row.uri(id), key: format!("{kind}/{}", row.id), coming: d > base.today });
            }
            lines.push(RowLine { id: row.id.clone(), kind: kind.clone(), day: words, line, health: row.health || file::row_health_by(base.settings, row).is_some() });
        }
        out.push(Database { id: kind, name, adds: def.is_some_and(|d| d.archived == 0), rows: lines });
    }
    Ok(out)
}

/// What a record says of its health by its kind: marked, or one this device's template does not
/// have; "" for none, and for what a field it fills says (`FieldView::health_by`).
fn kind_words(base: &Base, row: &file::Row) -> String {
    let def = base.settings.kind.get(&row.kind);
    match file::row_health_by(base.settings, row) {
        Some(file::RowHealth::Kind) => base.say("clients-health-by-kind", "kind", def.map(|d| d.name.clone()).unwrap_or_default()),
        Some(file::RowHealth::Unknown) if def.is_none() => base.tr.text("clients-health-unknown", None),
        _ => String::new(),
    }
}

/// Whether an attachment is too large to go with the rest, where clients' files travel (`door::travels`).
fn stays_here(size: u64, travels: bool) -> bool {
    travels && size > file::LARGEST_SHARED
}

/// The folders, the file's root first: the loose notes and attachments, then each folder's.
fn folders(base: &Base, client: &Client, notes: Vec<file::NoteHead>, attachments: Vec<file::Attachment>) -> Vec<FolderFile> {
    let used: BTreeSet<String> = notes.iter().map(|n| n.folder.clone()).chain(attachments.iter().map(|a| a.folder.clone())).collect();
    let made = |text: &str| day_and_time(text, base.zone).0.map(|d| base.day_words(d)).unwrap_or_default();
    let mut out = vec![FolderFile::default()];
    out.extend(super::template::folders_of(&client.own_folders, base.settings, &used).into_iter().map(|f| FolderFile {
        id: f.id,
        name: f.name,
        parent: f.parent,
        health_by: String::new(),
        says: match f.state {
            FolderState::NoLongerInTemplate => base.tr.text("clients-folder-no-longer", None),
            FolderState::NotInTemplateYet => base.tr.text("clients-folder-not-yet", None),
            FolderState::Template | FolderState::Own => String::new(),
        },
        ..FolderFile::default()
    }));
    for f in &mut out {
        let by = file::folder_health_by(base.settings, &client.own_folders, &f.id);
        f.health_unknown = by == Some(file::FolderHealth::Unknown);
        f.health_by = match by {
            Some(file::FolderHealth::Marked) => base.tr.text("clients-health-by-folder", None),
            Some(file::FolderHealth::Unknown) => base.tr.text("clients-health-unknown", None),
            None => String::new(),
        };
    }
    for n in notes {
        let day = made(&n.made);
        let title = if n.title.trim().is_empty() { base.tr.text("clients-note-untitled", None) } else { n.title };
        let at = out.iter().position(|f| f.id == n.folder).unwrap_or(0);
        let health = n.health || !out[at].health_by.is_empty();
        out[at].notes.push(NoteLine { id: n.id, title, day, health });
    }
    for a in attachments {
        let stays = if stays_here(a.size, super::door::travels()) { base.tr.text("clients-file-stays-here", None) } else { String::new() };
        let line = [made(&a.made), crate::view::size(base.tr, usize::try_from(a.size).unwrap_or(0)), stays].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        let at = out.iter().position(|f| f.id == a.folder).unwrap_or(0);
        let by = out[at].health_by.clone();
        out[at].files.push(FileLine { id: a.id, name: a.name, line, health: a.health || !by.is_empty(), marked: a.health, health_by: by, read: a.generation.to_string() });
    }
    out
}

/// One client's page. A part of the file that does not open is counted;
/// anything else that stops the reading is the error said.
pub fn whole(base: &Base, id: &str, profiles: &super::Clients, occurrences: &[Occurrence]) -> Result<Whole, Error> {
    let client = base.client(id).ok_or(Error::NotFound)?;
    let mut out = Whole {
        id: client.id.clone(),
        uri: client.uri(),
        name: client.shown_name(base.contacts),
        archived: client.archived.is_some(),
        line: facts_line(base, id),
        cards: card_lines(base, client),
        billing: billing_lines(client, profiles),
        freed: client.freed.as_ref().filter(|f| !f.read).map(|f| f.missing.map_or_else(|| base.tr.text("clients-freed-unknown", None), |n| if n == 0 { String::new() } else { base.tr.text("clients-freed-missing", Some(&base.tr.counted(n))) })).unwrap_or_default(),
        ..Whole::default()
    };
    if let Some((kind, def)) = session_kind(base.settings) {
        out.session = visits(base, occurrences).into_iter().filter(|v| v.client == id && !v.tomorrow && !v.offered).min_by_key(|v| (!v.row.is_empty(), v.start));
        out.session_kind = kind.clone();
        out.session_name = def.name.clone();
    }
    // What is tied, each thing once, its closest tie; the cards are said above, the file's parts below.
    let mut seen = BTreeSet::new();
    let mut ties: Vec<&Tie> = base.index.of_client(id).iter().filter(|t| t.kept != KeptIn::Record && super::address::Address::parse(&t.other).is_none()).collect();
    ties.sort_by_key(|t| rank(t.how));
    let mut tied: Vec<(u8, Named)> = ties.into_iter().filter(|t| seen.insert(t.other.clone())).map(|t| (rank(t.how), named(base, t))).collect();
    tied.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.when.cmp(&a.1.when)).then(a.1.title.cmp(&b.1.title)));
    out.tied = tied.into_iter().map(|(_, n)| n).collect();
    for named in out.tied.iter().filter(|n| links::kind_of(&n.uri) == links::Kind::Event) {
        let Some(tie) = base.index.of_client(id).iter().find(|t| t.how == TieHow::Appointment && t.other == named.uri) else { continue };
        // The one the page's own button is for is not said twice.
        let at_hand = |v: &Visit| out.session.as_ref().is_some_and(|s| s.uri == v.uri && s.start == v.start);
        let times: Vec<Visit> = past(base, tie, client, base.now()).into_iter().filter(|v| !at_hand(v) && (!v.row.is_empty() || !out.session_kind.is_empty())).collect();
        if !times.is_empty() {
            out.past.insert(named.uri.clone(), times);
        }
    }
    let now = base.start_of(base.today);
    out.history = out.tied.iter().filter(|n| n.when > 0).map(|n| Moment { when: n.when, date: n.date.clone(), kind: n.kind.clone(), title: n.title.clone(), detail: n.detail.clone(), uri: n.uri.clone(), key: n.key.clone(), coming: n.when >= now + 86_400 }).collect();
    // The file.
    match file::has_file(base.door, id) {
        Ok(used) => out.used = used,
        Err(Error::NotHere) => {
            out.elsewhere = true;
            out.history.sort_by_key(|m| -m.when);
            return Ok(out);
        }
        Err(e) => return Err(e),
    }
    out.others = super::copies::every(base, id, profiles)?;
    let mut damaged = 0;
    if let Some(d) = part(file::description(base.door, id), &mut damaged)? {
        out.description = d.text;
        out.description_generation = d.generation.to_string();
    }
    let notes = part(file::notes(base.door, id), &mut damaged)?;
    let attachments = part(file::attachments(base.door, id), &mut damaged)?;
    let by_folder = |folder: &str| file::folder_health(base.settings, &client.own_folders, folder);
    let mut health = notes.items.iter().any(|n| n.health || by_folder(&n.folder)) || attachments.items.iter().any(|a| a.health || by_folder(&a.folder));
    damaged += notes.damaged + attachments.damaged;
    let names: BTreeMap<String, String> = attachments.items.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
    out.databases = databases(base, id, &names, &mut out.history, &mut damaged)?;
    health |= out.databases.iter().flat_map(|d| &d.rows).any(|r| r.health);
    out.asks = match base.settings.protect.health_profession.as_str() {
        "" if health => "profession".into(),
        "no" if health && client.agreed.is_none() => "agreed".into(),
        _ => String::new(),
    };
    for n in &notes.items {
        if let (Some(d), _) = day_and_time(&n.made, base.zone) {
            out.history.push(Moment { when: base.start_of(d), date: base.day_words(d), kind: "client-note".into(), title: if n.title.trim().is_empty() { base.tr.text("clients-note-untitled", None) } else { n.title.clone() }, detail: String::new(), uri: String::new(), key: n.id.clone(), coming: false });
        }
    }
    out.history.sort_by(|a, b| b.when.cmp(&a.when).then(a.title.cmp(&b.title)));
    // A note about a row shows on that row, not among the loose ones.
    out.folders = folders(base, client, notes.items.into_iter().filter(|n| n.row.is_empty()).collect(), attachments.items.into_iter().filter(|a| a.row.is_empty()).collect());
    out.damaged = damaged;
    Ok(out)
}

/// The kind an appointment's session is written as: the default one of those
/// appointments make, else the first.
pub fn session_kind(settings: &Settings) -> Option<(&String, &KindDef)> {
    let made: Vec<(&String, &KindDef)> = settings.kinds().into_iter().filter(|(_, d)| d.appointments && d.archived == 0).collect();
    made.iter().find(|(_, d)| d.default).or(made.first()).copied()
}

/// What a field's editor holds of its value, by its type.
fn held(value: &file::Value) -> serde_json::Value {
    use file::Value;
    use serde_json::json;
    match value {
        Value::Empty => serde_json::Value::Null,
        Value::Line(t) | Value::Text(t) | Value::AsWrittenBefore(t) => json!(t),
        Value::Number { value, .. } => json!(value.to_string()),
        Value::Amount(m) => json!(format!("{:.2}", m.cents() as f64 / 100.0)),
        Value::Day(d) => json!(d.to_string()),
        Value::Duration(minutes) => json!(crate::timereport::duration(u32::try_from(*minutes).unwrap_or(0))),
        Value::Choices(ids) => json!(ids),
        Value::YesNo(yes) => json!(yes),
        Value::Supply(used) => json!(used),
        Value::Attachment(ids) => json!(ids),
        Value::Unknown(raw) => serde_json::to_value(raw).unwrap_or(serde_json::Value::Null),
    }
}

/// A row's fields as its form shows them: the template's in their order, then those it holds
/// that the template no longer shows, or not yet.
pub(super) fn field_views(base: &Base, row: &file::Row, def: Option<&KindDef>, files: &BTreeMap<String, String>) -> Vec<FieldView> {
    let mut shown: Vec<(&String, &FieldDef)> = def.map(|d| d.field.iter().filter(|(id, f)| f.removed == 0 || row.fields.contains_key(*id)).collect()).unwrap_or_default();
    shown.sort_by(|a, b| (a.1.removed > 0, a.1.place, a.0).cmp(&(b.1.removed > 0, b.1.place, b.0)));
    let mut out: Vec<FieldView> = shown
        .into_iter()
        .map(|(id, f)| {
            let value = row.value(def, id);
            let chosen: Vec<&String> = match &value {
                file::Value::Choices(ids) => ids.iter().collect(),
                _ => Vec::new(),
            };
            FieldView {
                id: id.clone(),
                name: f.name.clone(),
                kind: f.kind.id().to_string(),
                unit: if f.kind == FieldType::Number || f.kind == FieldType::Amount && f.in_euros() { f.unit.clone() } else { String::new() },
                value: match &value {
                    // Of several choices with one that is none: the others, still ticked.
                    file::Value::AsWrittenBefore(_) if f.kind == FieldType::Choices => serde_json::json!(row.fields[id].as_array().into_iter().flatten().filter_map(toml::Value::as_str).filter(|c| f.choice.contains_key(*c)).collect::<Vec<_>>()),
                    file::Value::Supply(used) => used.iter().map(|u| serde_json::json!({ "id": u.id, "quantity": u.quantity, "name": supply_name(base, &u.id) })).collect(),
                    value => held(value),
                },
                words: value_words(base, &value, Some(f), files),
                says: match &value {
                    file::Value::AsWrittenBefore(_) => base.tr.text("clients-value-as-written", None),
                    file::Value::Unknown(_) => base.tr.text("clients-fields-newer", None),
                    _ => String::new(),
                },
                choices: f.choices().into_iter().filter(|(c, d)| d.archived == 0 || chosen.contains(c)).map(|(id, c)| ChoiceView { id: id.clone(), name: c.name.clone() }).collect(),
                health_by: if f.health { base.say("clients-health-by-field", "field", f.name.clone()) } else { String::new() },
            }
        })
        .collect();
    for id in row.fields.keys().filter(|id| def.is_none_or(|d| !d.field.contains_key(*id))) {
        let value = row.value(def, id);
        out.push(FieldView { id: id.clone(), name: id.clone(), words: value_words(base, &value, None, files), value: held(&value), says: base.tr.text("clients-fields-newer", None), health_by: base.tr.text("clients-health-unknown", None), ..FieldView::default() });
    }
    out
}

/// The attachments a form chooses among, where its kind has a field of them.
fn files_to_choose(def: Option<&KindDef>, files: &[file::Attachment]) -> Vec<ChoiceView> {
    if !def.is_some_and(|d| d.field.values().any(|f| f.kind == FieldType::Attachment)) {
        return Vec::new();
    }
    files.iter().map(|a| ChoiceView { id: a.id.clone(), name: a.name.clone() }).collect()
}

/// One row as its form reads it.
pub fn row(base: &Base, id: &str, kind: &str, row_id: &str) -> Result<RowView, Error> {
    let client = base.client(id).ok_or(Error::NotFound)?;
    let row = file::row(base.door, id, kind, row_id)?.ok_or(Error::NotFound)?;
    let def = base.settings.kind.get(kind);
    let mut damaged = 0;
    let attachments = part(file::attachments(base.door, id), &mut damaged)?.items;
    let files: BTreeMap<String, String> = attachments.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
    let (day, time) = day_and_time(&row.when, base.zone);
    let uri = row.uri(id);
    let mut seen = BTreeSet::new();
    Ok(RowView {
        client: id.to_string(),
        client_name: client.shown_name(base.contacts),
        id: row.id.clone(),
        kind: kind.to_string(),
        kind_name: def.map_or(kind.to_string(), |d| d.name.clone()),
        day: day.map(|d| d.to_string()).unwrap_or_default(),
        time,
        day_words: day.map(|d| base.day_words(d)).unwrap_or_default(),
        health: row.health,
        health_by: kind_words(base, &row),
        read: row.generation.to_string(),
        read_only: row.read_only(base.settings),
        fields: field_views(base, &row, def, &files),
        appointment: appointment_of(base, client, &uri),
        files: files_to_choose(def, &attachments),
        ties: base.index.of_row(&uri).filter(|t| super::address::Address::parse(&t.other).is_none() && seen.insert(t.other.clone())).map(|t| named(base, t)).collect(),
    })
}

/// A new row's blank form: its kind's fields, its day and time given (a
/// session's appointment's), nothing written until it is saved.
pub fn blank_row(base: &Base, id: &str, kind: &str, start: i64) -> Result<RowView, Error> {
    let client = base.client(id).ok_or(Error::NotFound)?;
    let def = base.settings.kind.get(kind).filter(|k| k.archived == 0).ok_or(Error::NotFound)?;
    let at = (start > 0).then(|| base.at(start)).flatten();
    let day = at.as_ref().map_or(base.today, |at| at.date());
    let row = file::Row { kind: kind.to_string(), ..file::Row::default() };
    let attachments = if def.field.values().any(|f| f.kind == FieldType::Attachment) { part(file::attachments(base.door, id), &mut 0)?.items } else { Vec::new() };
    Ok(RowView {
        client: id.to_string(),
        client_name: client.shown_name(base.contacts),
        kind: kind.to_string(),
        kind_name: def.name.clone(),
        day: day.to_string(),
        time: at.map(|at| at.strftime("%H:%M").to_string()).unwrap_or_default(),
        day_words: base.day_words(day),
        health_by: kind_words(base, &row),
        fields: field_views(base, &row, Some(def), &BTreeMap::new()),
        files: files_to_choose(Some(def), &attachments),
        ..RowView::default()
    })
}

/// Whether an amount typed reads one way for who writes in `language`: its
/// thousands by threes, its cents after its last mark, one or two figures. A
/// lone mark before three figures parts the thousands only as the language
/// writes it, a comma in English, and never after a zero: "1,500" in French,
/// "1.500" or "0,125" in any language, is refused, never read a thousand times
/// too large nor too small. The bank's files keep their own reading
/// (`bank::parse_amount`).
fn reads_one_way(text: &str, language: &str) -> bool {
    let figures = |part: &str| part.chars().filter(char::is_ascii_digit).count();
    // Thousands parted by spaces: one to three figures, then threes.
    let by_threes = |groups: &[&str]| groups.iter().skip(1).all(|g| figures(g) == 3) && groups.first().is_none_or(|g| (1..=3).contains(&figures(g)) && !g.trim_start_matches(|c: char| !c.is_ascii_digit()).starts_with('0'));
    let spaced = |part: &str| part.split_whitespace().filter(|g| figures(g) > 0).map(str::to_string).collect::<Vec<_>>();
    let marks: Vec<char> = text.chars().filter(|c| matches!(c, ',' | '.')).collect();
    let parts: Vec<&str> = text.split([',', '.']).collect();
    let Some((last, before)) = marks.split_last() else {
        let groups = spaced(text);
        return groups.len() < 2 || by_threes(&groups.iter().map(String::as_str).collect::<Vec<_>>());
    };
    let (Some((end, whole)), true) = (parts.split_last(), before.windows(2).all(|two| two[0] == two[1])) else { return false };
    if spaced(end).len() > 1 {
        return false;
    }
    if figures(end) <= 2 {
        // Its cents: before them no mark, spaces, or one other mark by threes.
        return match whole {
            [one] => {
                let groups = spaced(one);
                groups.len() < 2 || by_threes(&groups.iter().map(String::as_str).collect::<Vec<_>>())
            }
            _ => before[0] != *last && whole.iter().all(|g| spaced(g).len() == 1) && by_threes(whole),
        };
    }
    // No cents: every mark parts thousands, and a lone one as the language writes it.
    before.iter().all(|mark| mark == last) && parts.iter().all(|g| spaced(g).len() == 1) && by_threes(&parts) && (marks.len() > 1 || (*last == ',' && language.starts_with("en")))
}

/// Supplies or attachments as a field keeps them: one alone as it is, which a Sioul that knows
/// no list of them reads, else a list; None for none.
fn one_or_several(mut all: Vec<toml::Value>) -> Option<toml::Value> {
    if all.len() > 1 { Some(toml::Value::Array(all)) } else { all.pop() }
}

/// What a field's editor holds, as the row keeps it: none for an emptied
/// one; a value its type does not read is refused by the field's name, and so
/// is one that reads two ways: a number "1,500" in English, an amount "1,500"
/// in French (`reads_one_way`, `language`).
pub fn typed(def: &FieldDef, value: &serde_json::Value, language: &str) -> Result<Option<toml::Value>, String> {
    use serde_json::Value as Json;
    let text = match value {
        Json::Null => String::new(),
        Json::String(s) => s.trim().to_string(),
        Json::Number(n) => n.to_string(),
        _ => String::new(),
    };
    // In English a comma before three figures parts the thousands.
    let thousands = |t: &str| language.starts_with("en") && t.split_once(',').is_some_and(|(_, after)| after.len() == 3 && after.bytes().all(|b| b.is_ascii_digit()));
    let number = |t: &str| {
        let bare = t.replace(['\u{a0}', '\u{202f}', ' '], "");
        if thousands(&bare) { None } else { bare.replace(',', ".").parse::<f64>().ok().filter(|f| f.is_finite()) }
    };
    let refused = || def.name.clone();
    if text.is_empty() && !matches!(value, Json::Bool(_) | Json::Array(_) | Json::Object(_)) {
        return Ok(None);
    }
    match &def.kind {
        FieldType::Line => Ok(Some(toml::Value::String(text.replace(['\n', '\r'], " ")))),
        FieldType::Text => Ok(Some(toml::Value::String(value.as_str().unwrap_or(&text).trim_end().to_string()))),
        FieldType::Number => number(&text).map(|n| Some(toml::Value::Float(n))).ok_or_else(refused),
        FieldType::Amount => {
            let read = crate::bank::parse_amount(&text).filter(|_| reads_one_way(&text, language));
            read.map(|m| Some(toml::Value::String(format!("{:.2}", m.cents() as f64 / 100.0)))).ok_or_else(refused)
        }
        FieldType::Day => text.parse::<Date>().map(|d| Some(toml::Value::String(d.to_string()))).map_err(|_| refused()),
        FieldType::Duration => crate::capture::parse_minutes(&text.replace([' ', '\u{a0}'], "")).or_else(|| text.parse().ok()).map(|m| Some(toml::Value::Integer(i64::from(m)))).ok_or_else(refused),
        FieldType::Choice => {
            let id = value.as_array().and_then(|a| a.first()).and_then(Json::as_str).map_or(text, str::to_string);
            if id.is_empty() {
                return Ok(None);
            }
            def.choice.contains_key(&id).then_some(Some(toml::Value::String(id))).ok_or_else(refused)
        }
        FieldType::Choices => {
            let ids: Vec<String> = value.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            if ids.iter().any(|id| !def.choice.contains_key(id)) {
                return Err(refused());
            }
            Ok((!ids.is_empty()).then(|| toml::Value::Array(ids.into_iter().map(toml::Value::String).collect())))
        }
        FieldType::YesNo => value.as_bool().map(|b| Some(toml::Value::Boolean(b))).ok_or_else(refused),
        FieldType::Supply => {
            // Each supply once; none of one is no use of it.
            let mut used: Vec<file::SupplyUse> = Vec::new();
            for line in value.as_array().map_or_else(|| std::slice::from_ref(value), Vec::as_slice) {
                let id = line["id"].as_str().unwrap_or_default().trim().to_string();
                if id.is_empty() {
                    continue;
                }
                let quantity = line["quantity"].as_f64().or_else(|| number(line["quantity"].as_str().unwrap_or_default())).filter(|q| *q >= 0.0).ok_or_else(refused)?;
                match used.iter_mut().find(|u| u.id == id) {
                    Some(there) => there.quantity += quantity,
                    None => used.push(file::SupplyUse { id, quantity }),
                }
            }
            let held = used.into_iter().filter(|u| u.quantity > 0.0).map(|u| toml::Value::try_from(u).map_err(|_| refused())).collect::<Result<Vec<_>, _>>()?;
            Ok(one_or_several(held))
        }
        FieldType::Attachment => {
            let mut ids: Vec<String> = Vec::new();
            for id in value.as_array().map_or_else(|| vec![text.clone()], |a| a.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect()) {
                if !super::address::valid_id(&id) {
                    return Err(refused());
                }
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            Ok(one_or_several(ids.into_iter().map(toml::Value::String).collect()))
        }
        FieldType::Unknown(_) => Err(refused()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::address::Address;
    use crate::clients::door::Memory;
    use crate::clients::record::{self, Billing};
    use crate::clients::ties::{self, Said, Sources};
    use crate::links;

    fn templates() -> Settings {
        let table: toml::Value = toml::from_str(
            r#"
            kinds_version = 1
            folders_version = 1
            [folder.consents]
            name = "Consents"
            [kind.treatment]
            name = "Treatment"
            appointments = true
            default = true
            line = "{services} · {price}"
            [kind.treatment.field.services]
            name = "Services"
            type = "line"
            place = 1
            [kind.treatment.field.price]
            name = "Price"
            type = "amount"
            place = 2
            [kind.treatment.field.skin]
            name = "Skin"
            type = "choice"
            place = 3
            [kind.treatment.field.skin.choice.calm]
            name = "Calm"
            "#,
        )
        .unwrap();
        Settings::of(&table)
    }

    fn card(uid: &str, name: &str) -> Contact {
        Contact { uid: uid.into(), name: name.into(), phones: vec![crate::contacts::Labeled { label: String::new(), value: "+33 1 99 00 11 22".into() }], ..Contact::default() }
    }

    /// What an address names here: an appointment by its name, a client's row as it is, nothing else.
    fn describe(uri: &str) -> Related {
        Related { uri: uri.into(), kind: links::kind_of(uri), title: "Facial".into(), detail: String::new(), when: None, key: "k".into(), how: String::new(), found: uri.starts_with("sioul:event/"), program: false, rid: String::new() }
    }

    /// What is health says so on the page and in its form, by its own mark or by what it is in;
    /// then the page asks the one question left, and nothing once it is answered.
    #[test]
    fn what_is_health_says_so_and_why() {
        let door = Memory::new();
        let tr = Translator::new("en");
        let plain = templates();
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let fields = BTreeMap::from([("services".to_string(), toml::Value::from("Facial")), ("skin".to_string(), toml::Value::from("calm"))]);
        let row = file::add_row(&door, &marie.id, "treatment", "2026-11-03", fields, &plain).unwrap();
        file::write_note(&door, &marie.id, &file::Note { title: "Signed".into(), folder: "consents".into(), text: "x".into(), ..Default::default() }, &plain).unwrap();
        let pdf = file::attach(&door, &marie.id, "Plan.pdf", "", "", "application/pdf", b"%PDF", &plain).unwrap();
        let read = |settings: &Settings, clients: &[Client]| {
            let index = Index::build(&door, clients, &Sources::default());
            let base = Base { door: &door, settings, clients, unread: 0, contacts: &[], events: &[], index: &index, today: "2026-11-24".parse().unwrap(), zone: &TimeZone::UTC, tr: &tr, describe: &describe };
            let whole = whole(&base, &marie.id, &crate::clients::Clients::default(), &[]).unwrap();
            let form = super::row(&base, &marie.id, "treatment", &row.id).unwrap();
            let blank = blank_row(&base, &marie.id, "treatment", 0).unwrap();
            let at = |id: &str| whole.folders.iter().find(|f| f.id == id).unwrap().clone();
            let said = (whole.databases[0].rows[0].health, at("consents").notes[0].health, at("").files[0].health);
            (said, whole.asks.clone(), form, blank, at("").files[0].clone(), at("consents"))
        };
        let read_row = |settings: &Settings, clients: &[Client]| {
            let index = Index::build(&door, clients, &Sources::default());
            super::row(&Base { door: &door, settings, clients, unread: 0, contacts: &[], events: &[], index: &index, today: "2026-11-24".parse().unwrap(), zone: &TimeZone::UTC, tr: &tr, describe: &describe }, &marie.id, "treatment", &row.id).unwrap()
        };
        let clients = || record::list(&door).unwrap().items;
        let (said, asks, form, blank, ..) = read(&plain, &clients());
        assert_eq!((said, asks.as_str(), form.health, form.health_by.as_str(), blank.health), ((false, false, false), "", false, "", false));
        assert!(form.fields.iter().all(|f| f.health_by.is_empty()) && !form.read.is_empty() && blank.read.is_empty());

        let mut marked = plain.clone();
        marked.folder.get_mut("consents").unwrap().health = true;
        marked.kind.get_mut("treatment").unwrap().field.get_mut("skin").unwrap().health = true;
        let (said, asks, form, _, _, folder) = read(&marked, &clients());
        assert_eq!((said, asks.as_str(), folder.health_by.as_str(), folder.health_unknown), ((true, true, false), "profession", "Health, by its folder", false));
        assert_eq!(form.fields.iter().map(|f| f.health_by.as_str()).collect::<Vec<_>>(), ["", "", "Health, by “Skin”"]);
        marked.kind.get_mut("treatment").unwrap().health = true;
        let (_, _, form, blank, ..) = read(&marked, &clients());
        assert_eq!((form.health_by.as_str(), blank.health_by.as_str(), form.health), ("Health, as every “Treatment”", "Health, as every “Treatment”", false));

        // A template this device does not have whole: said, on the page and in the form.
        let mut short = plain.clone();
        short.folder.remove("consents");
        short.kind.get_mut("treatment").unwrap().field.remove("skin");
        let unknown = "Health, while this device does not have your whole template";
        let (said, asks, form, _, _, folder) = read(&short, &clients());
        assert_eq!((said, asks.as_str(), folder.health_by.as_str(), form.health_by.as_str()), ((true, true, false), "profession", unknown, ""));
        assert!(folder.health_unknown);
        assert_eq!(form.fields.last().map(|f| (f.id.as_str(), f.health_by.as_str())), Some(("skin", unknown)));
        short.kind.remove("treatment");
        assert_eq!(read_row(&short, &clients()).health_by, unknown);

        // A version gone back while the template is whole says nothing.
        let back = Settings { kinds_version: 0, ..plain.clone() };
        let (said, asks, form, ..) = read(&back, &clients());
        assert_eq!((said, asks.as_str(), form.health_by.as_str()), ((false, false, false), "", ""));

        // Its own mark; then the question's answer, and the day they agreed.
        let generation = file::attachments(&door, &marie.id).unwrap().items[0].generation;
        file::set_health(&door, &Address::File { client: marie.id.clone(), file: pdf.id.clone() }, true, generation, &plain).unwrap();
        let (said, asks, _, _, line, _) = read(&plain, &clients());
        assert_eq!((said, asks.as_str(), line.marked, line.health_by.as_str()), ((false, false, true), "profession", true, ""));
        let mut answered = plain.clone();
        answered.protect.health_profession = "yes".into();
        assert_eq!(read(&answered, &clients()).1, "");
        answered.protect.health_profession = "no".into();
        assert_eq!(read(&answered, &clients()).1, "agreed");
        record::change(&door, &marie.id, &record::Change { agreed: Some(Some("2026-11-20".parse().unwrap())), ..Default::default() }).unwrap();
        assert_eq!(read(&answered, &clients()).1, "");
    }

    /// A session is written on any appointment that is over, each time of a repeating one by
    /// itself, and the one written is offered instead; never on one to come, cancelled, declined or
    /// not here. The record says its appointment, and the appointment its record.
    #[test]
    fn a_session_is_written_on_any_past_day() {
        let (door, settings, tr, zone) = (Memory::new(), templates(), Translator::new("en"), TimeZone::UTC);
        let today: Date = "2026-11-24".parse().unwrap();
        let dir = std::env::temp_dir().join(format!("sioul-past-sessions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let at = |day: &str, hour: i8| day.parse::<Date>().unwrap().at(hour, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let ics = |name: &str, more: &str| {
            let path = dir.join(format!("{name}.ics"));
            let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//t//EN\r\nBEGIN:VEVENT\r\nUID:{name}\r\nDTSTAMP:20261001T000000Z\r\nSUMMARY:Massage\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n");
            std::fs::write(&path, &text).unwrap();
            crate::agenda::event_ref(&text, &path.display().to_string(), &TimeZone::UTC).unwrap()
        };
        let guest = "ORGANIZER:mailto:host@example.org\r\nATTENDEE;PARTSTAT=DECLINED:mailto:me@example.org\r\n";
        let events = vec![
            ics("once", "DTSTART:20261103T140000Z\r\nDTEND:20261103T150000Z\r\n"),
            ics("weekly", "DTSTART:20261102T090000Z\r\nDTEND:20261102T100000Z\r\nRRULE:FREQ=WEEKLY\r\nEXDATE:20261109T090000Z\r\n"),
            ics("coming", "DTSTART:20261201T140000Z\r\nDTEND:20261201T150000Z\r\n"),
            ics("cancelled", "DTSTART:20261104T140000Z\r\nDTEND:20261104T150000Z\r\nSTATUS:CANCELLED\r\n"),
            ics("declined", &format!("DTSTART:20261105T140000Z\r\nDTEND:20261105T150000Z\r\n{guest}")),
        ];
        crate::agenda::own_addresses_here(Some(&["me@example.org"]));
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        for uid in ["once", "weekly", "coming", "cancelled", "declined", "elsewhere"] {
            ties::tie(&door, &Address::Client { id: marie.id.clone() }, &format!("sioul:event/{uid}"), &Said::default()).unwrap();
        }
        let clients = record::list(&door).unwrap().items;
        let read = |f: &dyn Fn(&Base)| {
            let index = Index::build(&door, &clients, &Sources { events: &events, ..Sources::default() });
            f(&Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &events, index: &index, today, zone: &zone, tr: &tr, describe: &describe });
        };
        let past = |base: &Base| super::whole(base, &marie.id, &crate::clients::Clients::default(), &[]).unwrap().past;
        read(&|base| {
            let past = past(base);
            assert_eq!(past.keys().map(String::as_str).collect::<Vec<_>>(), ["sioul:event/once", "sioul:event/weekly"]);
            let once = &past["sioul:event/once"][0];
            assert_eq!((once.start, once.day.as_str(), once.time.as_str(), once.rid.as_str(), once.row.as_str()), (at("2026-11-03", 14), "Tuesday 3 November", "14:00", "", ""));
            let weekly: Vec<_> = past["sioul:event/weekly"].iter().map(|v| (v.start, v.rid.clone(), v.row.clone())).collect();
            assert_eq!(weekly, [("2026-11-23", "20261123T090000Z"), ("2026-11-16", "20261116T090000Z"), ("2026-11-02", "20261102T090000Z")].map(|(d, rid)| (at(d, 9), rid.to_string(), String::new())), "each time, the one left out aside");
        });
        // What a rule is told: the times over within the week, each once; never one to come, cancelled or declined.
        let told = |base: &Base, now: i64| super::unwritten(base, now - 7 * 86_400, now).into_iter().flat_map(|(uri, times)| times.into_iter().map(move |o| (uri.clone(), o.start))).collect::<Vec<_>>();
        read(&|base| {
            assert_eq!(told(base, at("2026-11-06", 12)), [("sioul:event/once".to_string(), at("2026-11-03", 14)), ("sioul:event/weekly".to_string(), at("2026-11-02", 9))]);
            assert_eq!(told(base, at("2026-11-16", 9)), [], "under way, and the one before left out");
            assert_eq!(told(base, at("2026-11-16", 10)), [("sioul:event/weekly".to_string(), at("2026-11-16", 9))], "over at its end");
        });
        // Written on one of its times: that one opens it, the others are still to write.
        let fields = BTreeMap::from([("services".to_string(), toml::Value::from("Massage"))]);
        let kept = file::add_row(&door, &marie.id, "treatment", "2026-11-16", fields.clone(), &settings).unwrap();
        let row = Address::Row { client: marie.id.clone(), kind: "treatment".into(), row: kept.id.clone() };
        ties::tie(&door, &row, "sioul:event/weekly", &Said { day: Some("2026-11-16".parse().unwrap()), title: "Massage".into(), rid: "20261116T090000Z".into() }).unwrap();
        let lost = file::add_row(&door, &marie.id, "treatment", "2026-10-05", fields, &settings).unwrap();
        ties::tie(&door, &Address::Row { client: marie.id.clone(), kind: "treatment".into(), row: lost.id.clone() }, "sioul:event/elsewhere", &Said { day: Some("2026-10-05".parse().unwrap()), title: "Sauna".into(), rid: String::new() }).unwrap();
        read(&|base| {
            let past = past(base);
            let written = format!("treatment/{}", kept.id);
            assert_eq!(past["sioul:event/weekly"].iter().map(|v| v.row.as_str()).collect::<Vec<_>>(), ["", written.as_str(), ""]);
            assert_eq!(past["sioul:event/elsewhere"].iter().map(|v| v.row.clone()).collect::<Vec<_>>(), [format!("treatment/{}", lost.id)], "a record stays when its event is not here");
            assert_eq!(told(base, at("2026-11-17", 12)), [], "its session is written");
            let about = super::row(base, &marie.id, "treatment", &kept.id).unwrap().appointment.unwrap();
            assert_eq!((about.day.as_str(), about.time.as_str(), about.title.as_str(), about.start), ("Monday 16 November", "09:00", "Massage", at("2026-11-16", 9)));
            assert_eq!(about.key, events[1].key);
            let gone = super::row(base, &marie.id, "treatment", &lost.id).unwrap().appointment.unwrap();
            assert_eq!((gone.day.as_str(), gone.time.as_str(), gone.title.as_str(), gone.key.as_str()), ("Monday 5 October", "", "Sauna", ""));
            let on = |day: &str| records_on(base, "sioul:event/weekly", at(day, 9)).into_iter().map(|r| (r.words, r.row)).collect::<Vec<_>>();
            assert_eq!(on("2026-11-16"), [("Treatment · Marie Exemple".to_string(), written.clone())]);
            assert!(on("2026-11-23").is_empty() && records_on(base, "sioul:event/once", at("2026-11-03", 14)).is_empty());
        });
        crate::agenda::own_addresses_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A client's page: their session offered today, their databases and folders, what is tied
    /// and their history; a damaged part counted, the rest shown.
    #[test]
    fn a_client_s_page_gathers_what_is_theirs() {
        let door = Memory::new();
        let settings = templates();
        let tr = Translator::new("en");
        let zone = TimeZone::UTC;
        let today: Date = "2026-11-24".parse().unwrap();
        let contacts = vec![Contact { org: "Atelier Exemple".into(), ..card("c-1", "Marie Exemple") }];
        let marie = record::make(&door, "", &["c-1".into()], Billing::default()).unwrap();
        let robin = record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap();
        record::archive(&door, &robin.id, Some(today)).unwrap();
        let at = |day: &str, hour: i8| day.parse::<Date>().unwrap().at(hour, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let event = EventRef { uid: "e-1".into(), summary: "Facial".into(), start: at("2026-11-24", 14), ..EventRef::default() };
        ties::tie(&door, &Address::Client { id: marie.id.clone() }, "sioul:event/e-1", &Said::default()).unwrap();
        file::write_description(&door, &marie.id, "Allergic to latex.", None, &settings).unwrap();
        let fields = BTreeMap::from([("services".to_string(), toml::Value::String("Facial, massage".into())), ("price".to_string(), toml::Value::String("65.00".into()))]);
        let kept = file::add_row(&door, &marie.id, "treatment", "2026-11-03", fields, &settings).unwrap();
        file::write_note(&door, &marie.id, &file::Note { title: "First visit".into(), text: "Came on time.".into(), folder: "consents".into(), ..Default::default() }, &settings).unwrap();
        let lost = file::write_note(&door, &marie.id, &file::Note { title: "Lost".into(), text: "x".into(), ..Default::default() }, &settings).unwrap();
        door.damage(&file::note_path(&marie.id, &lost.id));

        let clients = record::list(&door).unwrap().items;
        let events = vec![event];
        let index = Index::build(&door, &clients, &Sources { contacts: &contacts, events: &events, ..Sources::default() });
        let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &contacts, events: &events, index: &index, today, zone: &zone, tr: &tr, describe: &describe };
        let occurrences = vec![Occurrence { uid: "e-1".into(), summary: "Facial".into(), start: at("2026-11-24", 14), end: at("2026-11-24", 15), ..Occurrence::default() }];

        let lists = page(&base, &occurrences);
        assert!(lists.clients[0].line.starts_with("Atelier Exemple · "), "under a person's name, whose business: {}", lists.clients[0].line);
        assert_eq!(lists.visits.iter().map(|v| (v.name.as_str(), v.time.as_str(), v.offered, v.tomorrow)).collect::<Vec<_>>(), [("Marie Exemple", "14:00", false, false)]);
        assert_eq!((lists.clients.len(), lists.archived.len()), (1, 1), "the archived apart");
        assert_eq!(lists.over, "", "no keeping time set");
        // The keeping time set: only those put away, once it is over.
        let gone = Client { archived: Some("2010-01-01".parse().unwrap()), ..marie.clone() };
        let mut keeps = settings.clone();
        keeps.protect.kept_years = 20;
        let away = |today: &str| page(&Base { settings: &keeps, clients: std::slice::from_ref(&gone), today: today.parse().unwrap(), ..base }, &[]);
        assert_eq!(away("2046-11-02").over, "");
        let past = away("2046-11-30");
        assert!(past.over.starts_with("An archived client") && past.archived[0].line.ends_with("past the time you keep"), "{} / {}", past.over, past.archived[0].line);

        // Where a download can be filed: whom today's appointment is with first, the archived last,
        // each with the folders of their file, one in another by its path, a removed one left out.
        let mut nested = settings.clone();
        nested.folder.insert("signed".into(), super::super::template::FolderDef { name: "Signed".into(), parent: "consents".into(), place: 2, ..Default::default() });
        nested.folder.insert("old".into(), super::super::template::FolderDef { name: "Old".into(), removed: 2, ..Default::default() });
        let zoe = record::make(&door, "Zoé Exemple", &[], Billing::default()).unwrap();
        let abel = record::make(&door, "Abel Exemple", &[], Billing::default()).unwrap();
        let every = record::list(&door).unwrap().items;
        let offered = choices(&Base { settings: &nested, clients: &every, ..base }, &[occurrences[0].clone(), Occurrence { start: at("2026-11-24", 17), ..occurrences[0].clone() }]);
        assert_eq!(offered.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), [&marie.id, &abel.id, &zoe.id, &robin.id]);
        assert!(offered[0].line.ends_with("· 14:00") && offered[1].line.is_empty() && offered[3].line.starts_with("Archived"), "{offered:?}");
        assert_eq!(offered[0].folders.iter().map(|f| (f.id.as_str(), f.name.as_str())).collect::<Vec<_>>(), [("consents", "Consents"), ("signed", "Consents ▸ Signed")]);

        let whole = super::whole(&base, &marie.id, &crate::clients::Clients::default(), &occurrences).unwrap();
        assert_eq!((whole.name.as_str(), whole.used, whole.damaged), ("Marie Exemple", true, 1), "the damaged note counted, the rest read");
        assert_eq!(whole.description, "Allergic to latex.");
        assert_eq!(whole.cards[0].line, "+33 1 99 00 11 22");
        assert_eq!((whole.session_kind.as_str(), whole.session.as_ref().map(|v| v.uri.as_str())), ("treatment", Some("sioul:event/e-1")));
        let base_row = &whole.databases[0].rows[0];
        assert!(base_row.id == kept.id && base_row.line.starts_with("Facial, massage · ") && base_row.line.contains("65"), "{}", base_row.line);
        assert_eq!(whole.folders.iter().map(|f| (f.id.as_str(), f.notes.len())).collect::<Vec<_>>(), [("", 0), ("consents", 1)]);
        assert_eq!(whole.tied.iter().map(|t| t.uri.as_str()).collect::<Vec<_>>(), ["sioul:event/e-1"]);
        assert!(whole.history.iter().any(|m| m.kind == "row") && whole.history.windows(2).all(|w| w[0].when >= w[1].when), "one line of time, the newest first");
        let state = |uri: &str| Related { kind: links::Kind::Project, detail: "open".into(), ..describe(uri) };
        let french = Translator::new("fr");
        let project = named(&Base { describe: &state, tr: &french, ..base }, &Tie { other: "sioul:project/site".into(), ..base.index.of_client(&marie.id)[0].clone() });
        assert_eq!(project.detail, "Ouvert", "a project's state in words, not its id");
        assert_eq!(super::whole(&base, "gone", &crate::clients::Clients::default(), &[]), Err(Error::NotFound));

        // The search says where the words are, in words.
        let found = search(&base, "massage").unwrap().found;
        assert_eq!(found.len(), 1);
        assert!(found[0].place.contains("Treatment") && found[0].place.ends_with("· Services") && found[0].opens == "row" && found[0].id == kept.id, "{}", found[0].place);

        // Its row, and a new one's blank form on the appointment.
        let row = super::row(&base, &marie.id, "treatment", &kept.id).unwrap();
        assert_eq!(row.fields.iter().map(|f| (f.id.as_str(), f.kind.as_str())).collect::<Vec<_>>(), [("services", "line"), ("price", "amount"), ("skin", "choice")]);
        assert_eq!((row.day.as_str(), row.time.as_str(), row.read_only, row.fields[1].value.as_str()), ("2026-11-03", "", false, Some("65.00")));
        let blank = blank_row(&base, &marie.id, "treatment", at("2026-11-24", 14)).unwrap();
        assert_eq!((blank.id.as_str(), blank.day.as_str(), blank.time.as_str()), ("", "2026-11-24", "14:00"));
        assert!(blank.fields.iter().all(|f| f.value.is_null()), "nothing filled by itself");
    }

    /// A base on a client alone, for what one record says.
    fn with_settings<T>(door: &Memory, settings: &Settings, f: impl FnOnce(&Base) -> T) -> T {
        let clients = record::list(door).unwrap().items;
        let index = Index::build(door, &clients, &Sources::default());
        let (zone, tr) = (TimeZone::UTC, Translator::new("en"));
        f(&Base { door, settings, clients: &clients, unread: 0, contacts: &[], events: &[], index: &index, today: "2026-11-24".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe })
    }

    /// Fields of supplies and of attachments, from the form to the file and back: their names beside
    /// what is chosen, several or one, each once; counted by the supply, and named by the export.
    #[test]
    fn what_a_record_used_and_shows_is_chosen_read_counted_and_exported() {
        use crate::clients::count;
        let door = Memory::new();
        let settings = Settings::of(&toml::from_str("kinds_version = 1\n[kind.care]\nname = \"Care\"\n[kind.care.field.oils]\nname = \"Oils\"\ntype = \"supply\"\n[kind.care.field.photos]\nname = \"Photos\"\ntype = \"attachment\"\n").unwrap());
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
        let file_named = |name: &str| file::attach(&door, &marie, name, "", "", "image/jpeg", b"x", &settings).unwrap().id;
        let (before, after) = (file_named("before.jpg"), file_named("after.jpg"));
        let def = &settings.kind["care"].field;
        let typed = |field: &str, value: serde_json::Value| super::typed(&def[field], &value, "fr");
        // One alone is written as an older Sioul reads it; the same twice is one; none is no use.
        let one = typed("oils", serde_json::json!([{ "id": "oil", "quantity": "2,5" }, { "id": "clay", "quantity": 0 }])).unwrap().unwrap();
        assert_eq!(one.get("id").and_then(toml::Value::as_str), Some("oil"));
        let several = typed("oils", serde_json::json!([{ "id": "oil", "quantity": 2 }, { "id": "clay", "quantity": 1 }, { "id": "oil", "quantity": 0.5 }])).unwrap().unwrap();
        assert_eq!(several.as_array().map(Vec::len), Some(2));
        assert_eq!((typed("oils", serde_json::json!([])), typed("photos", serde_json::json!([]))), (Ok(None), Ok(None)));
        assert!(typed("oils", serde_json::json!([{ "id": "oil", "quantity": -1 }])).is_err() && typed("photos", serde_json::json!(["../x"])).is_err());
        assert_eq!(typed("photos", serde_json::json!([before.clone()])), Ok(Some(before.as_str().into())));
        let photos = typed("photos", serde_json::json!([before.clone(), after.clone(), before.clone()])).unwrap().unwrap();
        let row = file::add_row(&door, &marie, "care", "2026-11-03", [("oils".to_string(), several), ("photos".to_string(), photos)].into(), &settings).unwrap();
        file::add_row(&door, &marie, "care", "2026-11-04", [("oils".to_string(), one)].into(), &settings).unwrap();
        let names = |uri: &str| Related { title: if uri == "sioul:supply/oil" { "Jojoba oil".into() } else { String::new() }, ..describe(uri) };
        with_settings(&door, &settings, |base| {
            let base = &Base { describe: &names, ..*base };
            let shown = super::row(base, &marie, "care", &row.id).unwrap();
            assert_eq!(shown.fields[0].value, serde_json::json!([{ "id": "oil", "quantity": 2.5, "name": "Jojoba oil" }, { "id": "clay", "quantity": 1.0, "name": "clay" }]));
            assert_eq!((shown.fields[0].words.as_str(), shown.fields[1].words.as_str()), ("Jojoba oil × 2.5, clay × 1", "before.jpg, after.jpg"));
            assert_eq!(shown.fields[1].value, serde_json::json!([before, after]));
            let offered = |view: &RowView| view.files.iter().map(|f| f.name.clone()).collect::<BTreeSet<_>>();
            assert_eq!(offered(&shown), ["before.jpg".to_string(), "after.jpg".into()].into());
            assert_eq!(offered(&blank_row(base, &marie, "care", 0).unwrap()), offered(&shown));
            let by = count::Question { kind: "care".into(), by: "field".into(), by_field: "oils".into(), ..count::Question::default() };
            let lines: Vec<(String, String)> = count::answer(base, &by).unwrap().lines.into_iter().map(|l| (l.name, l.words)).collect();
            assert_eq!(lines, [("clay".to_string(), "1".to_string()), ("Jojoba oil".into(), "2".into())]);
        });
        let out = crate::clients::keep::export(&door, &marie, &settings, &crate::clients::Clients::default(), &[], &|id| format!("the {id}")).unwrap();
        let rows = out.files.iter().filter_map(|(_, bytes)| serde_json::from_slice::<serde_json::Value>(bytes).ok()).map(|v| v.to_string()).collect::<String>();
        for said in [r#"{"name":"the oil","quantity":2.5}"#, r#"["before.jpg","after.jpg"]"#, r#""supplies":["#] {
            assert!(rows.contains(said), "{said} in {rows}");
        }
        // An attachment taken away is said, by the records that show it.
        file::remove_attachment(&door, &marie, &after).unwrap();
        with_settings(&door, &settings, |base| assert_eq!(super::row(base, &marie, "care", &row.id).unwrap().fields[1].words, "before.jpg, attachment no longer here"));
    }

    /// The line of a kind whose person chose no field for it: its first fields that hold
    /// something, three at most, in their order; a long text only alone; never a field removed.
    #[test]
    fn a_record_of_a_kind_made_by_hand_says_what_it_holds() {
        let door = Memory::new();
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let of = |more: &str| {
            let text = format!(
                r#"
                [kind.visit]
                name = "Visit"
                {more}
                [kind.visit.field]
                said = {{ name = "Said", type = "text", place = 1 }}
                what = {{ name = "What", type = "line", place = 2 }}
                old = {{ name = "Old", type = "line", place = 3, removed = 4 }}
                mood = {{ name = "Mood", type = "choice", place = 4, choice = {{ calm = {{ name = "Calm" }} }} }}
                day = {{ name = "Day", type = "day", place = 6 }}
                time = {{ name = "Time", type = "number", unit = "min", place = 5 }}
                later = {{ name = "Later", type = "hologram", place = 0 }}
                "#
            );
            Settings::of(&toml::from_str(&text).unwrap())
        };
        let line = |settings: &Settings, fields: &str| {
            let fields: toml::Table = toml::from_str(fields).unwrap();
            let row = file::Row { kind: "visit".into(), fields: fields.into_iter().collect(), ..file::Row::default() };
            let said = with_settings(&door, settings, |base| row_line(base, &row, settings.kind.get("visit"), &BTreeMap::new()));
            said.replace(['\u{2068}', '\u{2069}'], "").replace(['\u{a0}', '\u{202f}'], " ")
        };
        let plain = of("");
        let every = "said = \"\\nA long talk.\\nAnd more.\"\nwhat = \"Hedge\"\nold = \"gone\"\nmood = \"calm\"\ntime = 45\nday = \"2026-11-03\"\nlater = \"x\"";
        assert_eq!(line(&plain, every), "Hedge · Calm · 45 min", "three, in their order");
        assert_eq!(line(&plain, "said = \"\\nA long talk.\\nAnd more.\"\nold = \"gone\""), "A long talk.", "a long text alone: its first words");
        assert_eq!(line(&plain, "said = \"Talk\"\ntime = 45"), "45 min");
        assert_eq!(line(&plain, "old = \"gone\""), "", "a field removed never");
        // A number in several lines, written before its type changed, is a long text.
        assert_eq!(line(&plain, "what = \"Hedge\"\ntime = \"about\\nan hour\""), "Hedge");
        // Chosen by the person: these alone, even where they hold nothing.
        let mut chosen = plain.clone();
        chosen.kind.get_mut("visit").unwrap().field.get_mut("mood").unwrap().shown = true;
        assert_eq!((line(&chosen, every), line(&chosen, "what = \"Hedge\"")), ("Calm".into(), String::new()));
        // One chosen, then removed, chooses nothing any more.
        chosen.kind.get_mut("visit").unwrap().field.get_mut("mood").unwrap().removed = 5;
        assert_eq!(line(&chosen, every), "Hedge · 45 min · Tuesday 3 November");
        // The kind's own words, a field removed left out of them; none of their fields left, as no words.
        assert_eq!(line(&of("line = \"{what} · {old} · {time}\""), every), "Hedge · 45 min");
        assert_eq!(line(&of("line = \"{old} · {unheard}\""), every), "Hedge · Calm · 45 min");
        // The client's page and its history say it too.
        let row = file::add_row(&door, &marie.id, "visit", "2026-11-03", [("what".to_string(), toml::Value::from("Hedge"))].into(), &plain).unwrap();
        let whole = with_settings(&door, &plain, |base| whole(base, &marie.id, &crate::clients::Clients::default(), &[]).unwrap());
        assert_eq!((whole.databases[0].rows[0].id.as_str(), whole.databases[0].rows[0].line.as_str()), (row.id.as_str(), "Hedge"));
        assert_eq!(whole.history[0].detail, "Hedge");
    }

    /// A record that holds a choice put away, or a value its field no longer takes, shows it
    /// in its form, and is saved without losing it while that field is not touched.
    #[test]
    fn what_a_record_held_before_stays_through_its_form() {
        let door = Memory::new();
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let of = |skin: &str| {
            let text = format!(
                r#"
                kinds_version = 9
                [kind.visit]
                name = "Visit"
                [kind.visit.field]
                what = {{ name = "What", type = "line", place = 1 }}
                [kind.visit.field.skin]
                name = "Skin"
                place = 2
                {skin}
                [kind.visit.field.skin.choice]
                oily = {{ name = "Oily", place = 1 }}
                dry = {{ name = "Very dry", place = 2, archived = 3 }}
                calm = {{ name = "Calm", place = 3, archived = 3 }}
                "#
            );
            Settings::of(&toml::from_str(&text).unwrap())
        };
        let choice = of("type = \"choice\"");
        let fields = |skin: toml::Value| BTreeMap::from([("what".to_string(), toml::Value::from("Hedge")), ("skin".to_string(), skin)]);
        let dry = file::add_row(&door, &marie.id, "visit", "2026-11-03", fields("dry".into()), &choice).unwrap();
        let form = |settings: &Settings, id: &str| with_settings(&door, settings, |base| super::row(base, &marie.id, "visit", id).unwrap());
        let seen = form(&choice, &dry.id);
        let names: Vec<&str> = seen.fields[1].choices.iter().map(|c| c.name.as_str()).collect();
        assert_eq!((names, &seen.fields[1].value, seen.fields[1].words.as_str()), (vec!["Oily", "Very dry"], &serde_json::json!(["dry"]), "Very dry"), "the one it holds, no other put away");
        // That very field saved again as it is.
        let skin = &choice.kind["visit"].field["skin"];
        assert_eq!(typed(skin, &seen.fields[1].value, "en"), Ok(Some("dry".into())));
        // Another field saved: this one stays to the letter, whatever its type is now.
        for kind in ["line", "text", "number", "amount", "day", "duration", "choice", "choices", "yes-no"] {
            let settings = of(&format!("type = \"{kind}\"\nretyped = 8"));
            for value in [toml::Value::from("dry"), toml::Value::from("forty winks"), toml::Value::from(vec!["dry", "oily"]), toml::Value::from(45), toml::Value::from(true)] {
                let row = file::add_row(&door, &marie.id, "visit", "2026-11-04", fields(value.clone()), &choice).unwrap();
                let seen = form(&settings, &row.id);
                assert!(!seen.read_only && !seen.fields[1].words.is_empty(), "{kind}: {value} shows and its record can be changed");
                let change = file::RowChange { fields: vec![("what".into(), Some("Path".into()))], ..file::RowChange::default() };
                let after = file::change_row(&door, &marie.id, "visit", &row.id, &change, &settings).unwrap();
                assert_eq!((after.fields["what"].as_str(), &after.fields["skin"]), (Some("Path"), &value), "{kind}");
                assert!(!form(&settings, &row.id).read_only, "{kind}: once saved too");
            }
        }
        // One choice reads as several, and a list of one as a choice; two keep their names.
        let row = |schema: u32, value: toml::Value| file::Row { kind: "visit".into(), schema, fields: fields(value), ..file::Row::default() };
        let read = |kind: &str, value: toml::Value| row(1, value).value(of(&format!("type = \"{kind}\"\nretyped = 8")).kind.get("visit"), "skin");
        assert_eq!(read("choices", "dry".into()), file::Value::Choices(vec!["dry".into()]));
        assert_eq!(read("choice", vec!["dry"].into()), file::Value::Choices(vec!["dry".into()]));
        assert_eq!(read("choice", vec!["dry", "oily"].into()), file::Value::AsWrittenBefore("Very dry, Oily".into()));
        // A choice another device added is a newer template's whatever its field was before, in a list
        // or alone; its record is read only, so that no tick drops it.
        for kind in ["type = \"choices\"", "type = \"choices\"\nretyped = 8", "type = \"choice\"\nretyped = 8"] {
            for value in [toml::Value::from("itchy"), toml::Value::from(vec!["dry", "itchy"])] {
                for schema in [1, 8, 12] {
                    assert!(row(schema, value.clone()).read_only(&of(kind)), "{kind}: {value} written at {schema}");
                }
            }
        }
        // Of several choices beside words that are none, those the list has stay ticked.
        let odd = file::add_row(&door, &marie.id, "visit", "2026-11-05", fields(vec!["dry", "Not one"].into()), &choice).unwrap();
        assert_eq!(form(&of("type = \"choices\""), &odd.id).fields[1].value, serde_json::json!(["dry"]));
    }

    /// The types a field can become, written by hand: those where no value already written would
    /// say something else. `keeps`: every one of its values still reads.
    const BECOMES: [(FieldType, FieldType, bool); 15] = [
        (FieldType::Line, FieldType::Text, true),
        (FieldType::Line, FieldType::Number, false),
        (FieldType::Line, FieldType::Amount, false),
        (FieldType::Line, FieldType::Day, false),
        (FieldType::Number, FieldType::Line, true),
        (FieldType::Number, FieldType::Text, true),
        (FieldType::Number, FieldType::Amount, false),
        (FieldType::Amount, FieldType::Line, true),
        (FieldType::Amount, FieldType::Text, true),
        (FieldType::Amount, FieldType::Number, true),
        (FieldType::Day, FieldType::Line, true),
        (FieldType::Day, FieldType::Text, true),
        (FieldType::Choice, FieldType::Choices, true),
        (FieldType::Choices, FieldType::Choice, false),
        (FieldType::YesNo, FieldType::YesNo, true),
    ];

    /// A field becomes another type only where its values keep what they say, and the window is told
    /// whether some may be left as written before.
    #[test]
    fn a_field_changes_type_only_where_its_values_keep_their_meaning() {
        for (from, to) in FieldType::KNOWN.into_iter().flat_map(|from| FieldType::KNOWN.into_iter().map(move |to| (from.clone(), to))) {
            let listed = BECOMES.iter().find(|(f, t, _)| *f == from && *t == to);
            let def = FieldDef { kind: from.clone(), ..FieldDef::default() };
            assert_eq!(def.becomes(&to), from == to || listed.is_some(), "{from:?} to {to:?}");
            if let Some((_, _, keeps)) = listed {
                assert_eq!(file::still_reads(&from, &to), *keeps, "{from:?} to {to:?}");
            }
        }
        // A number of minutes is no amount; one of euros is.
        for (unit, can) in [("min", false), ("$", false), ("€", true), (" EUR ", true)] {
            for (from, to) in [(FieldType::Number, FieldType::Amount), (FieldType::Amount, FieldType::Number)] {
                assert_eq!(FieldDef { kind: from, unit: unit.into(), ..FieldDef::default() }.becomes(&to), can, "{unit}");
            }
        }
    }

    /// Each value typed in a field reads, once the field is of each type it can become, as what was
    /// typed, or as written before; never as another figure.
    #[test]
    fn a_value_reads_the_same_after_its_field_changed_type() {
        use file::Value::{Amount, AsWrittenBefore, Day, Line, Number, Text};
        let read = |from: FieldType, unit: &str, value: &str, to: FieldType| {
            let def = |kind: FieldType| FieldDef { name: "F".into(), kind, unit: unit.into(), retyped: 4, ..FieldDef::default() };
            assert!(def(from.clone()).becomes(&to));
            let value = typed(&def(from), &serde_json::Value::String(value.into()), "en").unwrap().unwrap();
            let kind = KindDef { field: [("f".to_string(), def(to))].into(), ..KindDef::default() };
            file::Row { fields: [("f".to_string(), value)].into(), ..file::Row::default() }.value(Some(&kind), "f")
        };
        let number = |value: f64| Number { value, unit: String::new() };
        let before = |words: &str| AsWrittenBefore(words.to_string());
        use FieldType as T;
        assert_eq!(read(T::Number, "min", "45", T::Line), Line("45 min".into()));
        assert_eq!(read(T::Number, "", "36.6", T::Text), Text("36.6".into()));
        assert_eq!(read(T::Number, "", "36.6", T::Amount), Amount(crate::money::Money(3660)));
        assert_eq!(read(T::Number, "", "36.625", T::Amount), before("36.625"), "never rounded");
        assert_eq!(read(T::Amount, "", "-1.50", T::Number), number(-1.5));
        assert_eq!(read(T::Amount, "", "65", T::Line), Line("65.00".into()));
        assert_eq!(read(T::Day, "", "2026-11-03", T::Line), Line("2026-11-03".into()));
        for (words, said) in [("12.5", Some(12.5)), ("-5", Some(-5.0)), ("65,50", Some(65.5)), ("0", Some(0.0)), ("1,500", None), ("1.500", None), ("007", None), ("1e3", None), ("inf", None), ("45 min", None), ("12345678901234567", None)] {
            assert_eq!(read(T::Line, "", words, T::Number), said.map_or_else(|| before(words), number), "{words}");
            assert_eq!(read(T::Line, "", words, T::Amount), said.map_or_else(|| before(words), |n| Amount(crate::money::Money::from_units(n))), "{words}");
        }
        assert_eq!(read(T::Line, "", "0.125", T::Number), number(0.125));
        assert_eq!(read(T::Line, "", "0.125", T::Amount), before("0.125"));
        assert_eq!(read(T::Line, "", "2026-11-03", T::Day), Day("2026-11-03".parse().unwrap()));
        for words in ["2026-11-03 put off", "2026-11-03 2 sessions, bring the file", "2026-11-03 15 min late", "2026-11-03 15", "2026-11-03 10:30 late", "2026-11-03 10:30-11:30", "2026-11-03, 10:30"] {
            assert_eq!(read(T::Line, "", words, T::Day), before(words), "no word is hidden");
        }
        for words in ["2026-11-03 10:30", "2026-11-03T10:30:00+01:00", "2026-11-03T10:30:00Z"] {
            assert_eq!(read(T::Line, "", words, T::Day), Day("2026-11-03".parse().unwrap()), "{words}");
        }
    }

    /// A field whose type changed before words and lists were kept apart: a word typed is never
    /// taken for a choice, a choice's id never for a figure, a duration never for an amount.
    #[test]
    fn a_field_retyped_before_the_rule_shows_no_other_figure() {
        use file::Value::{Amount, AsWrittenBefore, Duration, Line, Number};
        let door = Memory::new();
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let of = |kind: &str, more: &str| {
            let text = format!(
                r#"
                kinds_version = 9
                [kind.visit]
                name = "Visit"
                [kind.visit.field]
                what = {{ name = "What", type = "line", place = 1 }}
                [kind.visit.field.fix]
                name = "Correction"
                type = "{kind}"
                {more}
                choice = {{ "5" = {{ name = "-5" }}, "7" = {{ name = "7" }}, calm = {{ name = "Calm" }} }}
                "#
            );
            Settings::of(&toml::from_str(&text).unwrap())
        };
        let read = |kind: &str, schema: u32, value: toml::Value| {
            let settings = of(kind, "retyped = 8");
            file::Row { kind: "visit".into(), schema, fields: [("fix".to_string(), value)].into(), ..file::Row::default() }.value(settings.kind.get("visit"), "fix")
        };
        // Typed as words since.
        assert_eq!(read("line", 8, "5".into()), Line("5".into()));
        assert_eq!(read("line", 9, "calm".into()), Line("calm".into()));
        // Left from before: the choice, and what is written where it is named otherwise.
        assert_eq!(read("line", 3, "5".into()), AsWrittenBefore("-5 (5)".into()));
        assert_eq!(read("line", 3, "calm".into()), Line("Calm".into()));
        assert_eq!(read("line", 3, "Hedge".into()), Line("Hedge".into()));
        for kind in ["number", "amount", "day", "yes-no", "duration"] {
            for schema in [3, 9] {
                assert_eq!(read(kind, schema, "5".into()), AsWrittenBefore("-5 (5)".into()), "{kind}");
            }
        }
        assert_eq!(read("number", 3, "7".into()), Number { value: 7.0, unit: String::new() });
        // A duration's minutes.
        assert_eq!((read("amount", 3, 90.into()), read("number", 3, 90.into()), read("line", 3, 90.into())), (AsWrittenBefore("90".into()), AsWrittenBefore("90".into()), AsWrittenBefore("90".into())));
        assert_eq!(read("duration", 3, 90.into()), Duration(90));
        // A number of minutes made an amount.
        let minutes = of("amount", "retyped = 8\nunit = \"min\"");
        let value = |v: toml::Value| file::Row { kind: "visit".into(), fields: [("fix".to_string(), v)].into(), ..file::Row::default() }.value(minutes.kind.get("visit"), "fix");
        assert_eq!((value(90.0.into()), value("90.00".into())), (AsWrittenBefore("90 min".into()), Amount(crate::money::Money(9000))));

        // Another field saved: the one left alone still says so; that one typed again says what is typed.
        let was = Settings { kinds_version: 3, ..of("choice", "") };
        let now = of("line", "retyped = 8");
        let row = file::add_row(&door, &marie.id, "visit", "2026-11-03", [("fix".to_string(), toml::Value::from("5")), ("what".to_string(), "Hedge".into())].into(), &was).unwrap();
        let save = |field: &str, value: &str| {
            let change = file::RowChange { fields: vec![(field.into(), Some(value.into()))], ..file::RowChange::default() };
            file::change_row(&door, &marie.id, "visit", &row.id, &change, &now).unwrap().value(now.kind.get("visit"), "fix")
        };
        assert_eq!(save("what", "Path"), AsWrittenBefore("-5 (5)".into()));
        assert_eq!(save("fix", "5"), Line("5".into()));
        assert_eq!(save("what", "Hedge"), Line("5".into()));
        let lasted = file::add_row(&door, &marie.id, "visit", "2026-11-04", [("fix".to_string(), toml::Value::from(90))].into(), &Settings { kinds_version: 3, ..of("duration", "") }).unwrap();
        let amounts = of("amount", "retyped = 8");
        let change = file::RowChange { fields: vec![("what".into(), Some("Path".into()))], ..file::RowChange::default() };
        assert_eq!(file::change_row(&door, &marie.id, "visit", &lasted.id, &change, &amounts).unwrap().value(amounts.kind.get("visit"), "fix"), AsWrittenBefore("90".into()));
        file::remove_row(&door, &marie.id, "visit", &lasted.id).unwrap();
        // The search and the export say the same.
        let clients = record::list(&door).unwrap().items;
        let found = |words: &str| crate::clients::search::search(&door, &clients, &[], &now, &str::to_string, words).unwrap().items.iter().filter(|h| matches!(h.place, crate::clients::search::Place::Row(..))).count();
        assert_eq!((found("-5"), found("5")), (0, 1));
        let out = crate::clients::keep::export(&door, &marie.id, &now, &crate::clients::Clients::default(), &[], &|id| id.to_string()).unwrap();
        let rows: serde_json::Value = serde_json::from_slice(&out.files.last().unwrap().1).unwrap();
        assert_eq!(rows["rows"][0]["fields"]["Correction"], "5");
    }

    /// Two fields of a record that were lists before words and lists were kept apart: what is typed
    /// in one reads as typed while the other keeps its choice, in a new record too where the
    /// template's version went back; and no longer once another device wrote something else there.
    #[test]
    fn what_is_typed_in_one_field_reads_so_whatever_the_other_holds() {
        use file::Value::{AsWrittenBefore, Line};
        let door = Memory::new();
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let of = |version: u32, kind: &str| {
            let field = |id: &str| format!("[kind.visit.field.{id}]\nname = \"{id}\"\n{kind}\nchoice = {{ \"5\" = {{ name = \"-5\" }}, \"7\" = {{ name = \"7\" }}, calm = {{ name = \"Calm\" }} }}\n");
            Settings::of(&toml::from_str(&format!("kinds_version = {version}\n[kind.visit]\nname = \"Visit\"\n{}{}", field("one"), field("two"))).unwrap())
        };
        let fields = |one: &str, two: &str| BTreeMap::from([("one".to_string(), toml::Value::from(one)), ("two".to_string(), toml::Value::from(two))]);
        let (was, now) = (of(3, "type = \"choice\""), of(9, "type = \"line\"\nretyped = 8"));
        let row = file::add_row(&door, &marie.id, "visit", "2026-11-03", fields("5", "7"), &was).unwrap();
        let read = |row: &file::Row, settings: &Settings| ["one", "two"].map(|f| row.value(settings.kind.get("visit"), f));
        let save = |two: Option<&str>| file::change_row(&door, &marie.id, "visit", &row.id, &file::RowChange { fields: vec![("two".into(), two.map(Into::into))], ..Default::default() }, &now).unwrap();
        for word in ["5", "calm", "Hedge"] {
            assert_eq!(read(&save(Some(word)), &now), [AsWrittenBefore("-5 (5)".into()), Line(word.into())]);
        }
        assert!(save(Some("calm")).typed.contains_key("two") && save(None).typed.is_empty(), "emptied, nothing of it stays");
        // The type changed once more: what was typed since the first change still reads so.
        save(Some("5"));
        let text = of(12, "type = \"text\"\nretyped = 12");
        let kept = file::row(&door, &marie.id, "visit", &row.id).unwrap().unwrap();
        assert_eq!(read(&kept, &text)[1], file::Value::Text("5".into()));
        // A device that still has the list chose there: its choice is not what was typed.
        let path = file::row_path(&marie.id, "visit", &row.id);
        let text = file::part_text(&door, &path).unwrap().unwrap();
        assert!(text.contains("two = \"5\"\n\n[typed]"), "{text}");
        let other = file::parse_row(&path, "visit", &row.id, &text.replacen("two = \"5\"\n\n[typed]", "two = \"calm\"\n\n[typed]", 1), 0).unwrap();
        assert_eq!(read(&other, &now)[1], Line("Calm".into()));
        // What is noted does not read: the record still opens.
        assert!(file::parse_row(&path, "visit", &row.id, &text.replace("[typed]\ntwo = \"5\"", "[typed]\ntwo = 5"), 0).unwrap().typed.is_empty());
        // A new record while the template's version is behind.
        let behind = of(5, "type = \"line\"\nretyped = 8");
        let new = file::add_row(&door, &marie.id, "visit", "2026-11-04", fields("5", "calm"), &behind).unwrap();
        assert_eq!(read(&new, &behind), [Line("5".into()), Line("calm".into())]);
        assert_eq!(file::row(&door, &marie.id, "visit", &new.id).unwrap().unwrap(), file::Row { generation: new.generation, ..new });
    }

    /// What a form holds, as a row keeps it: an amount typed in French, a duration, an emptied
    /// field; a value its type does not read is refused, never kept as something else.
    #[test]
    fn what_is_typed_is_kept_by_its_type() {
        let settings = templates();
        let fields = &settings.kind["treatment"].field;
        let json = |v: &str| serde_json::Value::String(v.into());
        assert_eq!(typed(&fields["price"], &json("65,5"), "fr"), Ok(Some(toml::Value::String("65.50".into()))));
        assert_eq!(typed(&fields["price"], &json("a lot"), "fr"), Err("Price".into()));
        // The thousands parted as each language writes them; what reads two ways is refused, never guessed.
        let price = |v: &str, language: &str| typed(&fields["price"], &json(v), language).map(|v| v.and_then(|v| v.as_str().map(str::to_string)));
        for (text, kept) in [("1,500", "1500.00"), ("1,234.56", "1234.56"), ("1 234,5 €", "1234.50"), ("-12", "-12.00")] {
            assert_eq!(price(text, "en"), Ok(Some(kept.to_string())), "{text}");
        }
        assert!(price("1.2.3", "en").is_err() && price("12,3456", "fr").is_err());
        for (text, language) in [("1,500", "fr"), ("1.500", "fr"), ("1.500", "en"), ("0,125", "fr"), ("0,125", "en"), ("0.125", "en"), ("12 5", "fr"), ("1 50", "fr"), ("1,234.567", "en"), ("1234,567", "en"), ("1,5 00", "en"), ("1,23.45", "en"), ("1.234.56", "fr")] {
            assert_eq!(price(text, language), Err("Price".into()), "{text} in {language}: refused, never a thousand times off");
        }
        for (text, language, kept) in [("1,50", "fr", "1.50"), ("1.5", "fr", "1.50"), ("0,12", "en", "0.12"), ("1 500", "fr", "1500.00"), ("1\u{202f}500,50", "fr", "1500.50"), ("1.234,56 €", "fr", "1234.56"), ("1.234.567", "fr", "1234567.00"), ("1,234,567.8", "en", "1234567.80"), ("€ 65", "en", "65.00"), ("-1,500", "en", "-1500.00"), ("1500", "fr", "1500.00"), ("0", "fr", "0.00")] {
            assert_eq!(price(text, language), Ok(Some(kept.to_string())), "{text} in {language}");
        }
        let number = FieldDef { name: "N".into(), kind: FieldType::Number, ..FieldDef::default() };
        assert_eq!(typed(&number, &json("1,500"), "en"), Err("N".into()));
        assert_eq!(typed(&number, &json("1,500"), "fr"), Ok(Some(toml::Value::Float(1.5))));
        assert_eq!(typed(&number, &json("36,6"), "en"), Ok(Some(toml::Value::Float(36.6))));
        assert_eq!(typed(&fields["services"], &json("  "), "fr"), Ok(None));
        assert_eq!(typed(&fields["skin"], &serde_json::json!(["calm"]), "fr"), Ok(Some(toml::Value::String("calm".into()))));
        assert_eq!(typed(&fields["skin"], &json("gone"), "fr"), Err("Skin".into()));
        let of = |kind: FieldType| FieldDef { name: "F".into(), kind, ..FieldDef::default() };
        assert_eq!(typed(&of(FieldType::Duration), &json("1 h 30"), "fr"), Ok(Some(toml::Value::Integer(90))));
        assert_eq!(typed(&of(FieldType::Day), &json("2026-11-03"), "fr"), Ok(Some(toml::Value::String("2026-11-03".into()))));
        assert_eq!(typed(&of(FieldType::YesNo), &serde_json::json!(false), "fr"), Ok(Some(toml::Value::Boolean(false))));
        assert!(typed(&of(FieldType::Unknown("later".into())), &json("x"), "fr").is_err());
        // A row's moment: its day alone, or with its time, its first ten letters its day.
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let day: Date = "2026-11-03".parse().unwrap();
        assert_eq!(when_of(day, "", &zone).as_deref(), Some("2026-11-03"));
        assert_eq!(when_of(day, "00:30", &zone).as_deref(), Some("2026-11-03T00:30:00+01:00"));
        for typed in ["14h30", "14 h 30", "14:30", "14\u{a0}H\u{a0}30"] {
            assert_eq!(when_of(day, typed, &zone).as_deref(), Some("2026-11-03T14:30:00+01:00"), "{typed}");
        }
        assert_eq!(when_of(day, "9h", &zone).as_deref(), Some("2026-11-03T09:00:00+01:00"));
        for typed in ["25:00", "14:", "h30", "soon", "14", "14:3x", "14:3", "14h3"] {
            assert_eq!(when_of(day, typed, &zone), None, "{typed}: never taken for no hour");
        }
        assert_eq!(day_and_time("2026-11-03T00:30:00+01:00", &zone), (Some(day), "00:30".to_string()));
    }

    /// A repeating appointment: each of its times has its own session, found by its day; one
    /// written on a time opens on that time alone. And its client was last seen at its last time.
    #[test]
    fn each_time_of_a_repeating_appointment_has_its_own_session() {
        let door = Memory::new();
        let (settings, tr, zone) = (templates(), Translator::new("en"), TimeZone::UTC);
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let at = |day: &str| day.parse::<Date>().unwrap().at(14, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let event = EventRef { uid: "e-1".into(), summary: "Facial".into(), start: at("2026-11-17"), recurring: true, ..EventRef::default() };
        let (first, second): (Date, Date) = ("2026-11-17".parse().unwrap(), "2026-11-24".parse().unwrap());
        let write = |day: Date| {
            let row = file::add_row(&door, &marie.id, "treatment", &day.to_string(), BTreeMap::from([("services".to_string(), toml::Value::from("Facial"))]), &settings).unwrap();
            ties::tie(&door, &Address::Row { client: marie.id.clone(), kind: "treatment".into(), row: row.id.clone() }, "sioul:event/e-1", &Said { day: Some(day), title: "Facial".into(), ..Said::default() }).unwrap();
            row.id
        };
        ties::tie(&door, &Address::Client { id: marie.id.clone() }, "sioul:event/e-1", &Said::default()).unwrap();
        let of_first = write(first);
        let clients = record::list(&door).unwrap().items;
        let on = |event: &EventRef, today: Date| {
            let events = vec![event.clone()];
            let index = Index::build(&door, &clients, &Sources { events: &events, ..Sources::default() });
            let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &events, index: &index, today, zone: &zone, tr: &tr, describe: &describe };
            let found = visits(&base, &[Occurrence { uid: "e-1".into(), start: at(&today.to_string()), end: at(&today.to_string()) + 3_600, ..Occurrence::default() }]);
            (found[0].row.clone(), index.facts(&marie.id, "2026-12-31".parse().unwrap()).last)
        };
        assert_eq!(on(&event, first).0, format!("treatment/{of_first}"), "its own session");
        assert_eq!(on(&event, second).0, "", "the next time has none yet: never the earlier one's");
        let of_second = write(second);
        assert_eq!(on(&event, second).0, format!("treatment/{of_second}"));
        assert_eq!(on(&event, first).0, format!("treatment/{of_first}"));
        // An event of one time moved to another day keeps its session.
        assert_ne!(on(&EventRef { recurring: false, ..event.clone() }, "2026-11-25".parse().unwrap()).0, "");
        // It goes on: seen as late as today; over, no later than its end.
        assert_eq!(on(&event, first).1, "2026-12-31".parse().ok());
        assert_eq!(on(&EventRef { over: at("2026-12-01"), ..event.clone() }, first).1, "2026-12-01".parse().ok());
        assert_eq!(on(&EventRef { cancelled: true, ..event }, first).1, Some(second));
    }

    /// A time moved to another day after its record was written keeps that record, and a record
    /// whose day was corrected to another time's never opens there.
    #[test]
    fn a_time_moved_keeps_its_record() {
        let door = Memory::new();
        let (settings, tr, zone) = (templates(), Translator::new("en"), TimeZone::UTC);
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let at = |day: &str| day.parse::<Date>().unwrap().at(14, 0, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let event = EventRef { uid: "e-1".into(), start: at("2026-11-17"), recurring: true, ..EventRef::default() };
        let write = |when: &str, tied: &str, named: bool| {
            let row = file::add_row(&door, &marie.id, "treatment", when, BTreeMap::from([("services".to_string(), toml::Value::from("Facial"))]), &settings).unwrap();
            let rid = if named { crate::agenda::rid_of_start(at(tied), false, &zone) } else { String::new() };
            ties::tie(&door, &Address::Row { client: marie.id.clone(), kind: "treatment".into(), row: row.id.clone() }, "sioul:event/e-1", &Said { day: tied.parse().ok(), title: String::new(), rid }).unwrap();
            format!("treatment/{}", row.id)
        };
        // Each time shown: the day it was first on, and the day it is on now.
        let on = |times: &[(&str, &str)]| {
            let clients = record::list(&door).unwrap().items;
            let events = vec![event.clone()];
            let index = Index::build(&door, &clients, &Sources { events: &events, ..Sources::default() });
            let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &events, index: &index, today: "2026-11-24".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
            let shown: Vec<Occurrence> = times.iter().map(|(first, now)| Occurrence { uid: "e-1".into(), rid: crate::agenda::rid_of_start(at(first), false, &zone), start: at(now), end: at(now) + 3_600, recurring: true, ..Occurrence::default() }).collect();
            visits(&base, &shown).into_iter().map(|v| v.row).collect::<Vec<_>>()
        };
        for named in [true, false] {
            let of_24 = write("2026-11-24", "2026-11-24", named);
            assert_eq!(on(&[("2026-11-24", "2026-11-25")]), [of_24.as_str()], "moved to the 25th: its own");
            assert_eq!(on(&[("2026-11-24", "2026-11-25"), ("2026-11-25", "2026-11-25")]), [of_24.as_str(), ""], "the time of the 25th has none yet");
            // Another record, its day corrected to the 24th by mistake.
            let of_25 = write("2026-11-24", "2026-11-25", named);
            assert_eq!(on(&[("2026-11-24", "2026-11-24"), ("2026-11-25", "2026-11-25")]), [of_24.as_str(), of_25.as_str()]);
            for row in [of_24, of_25] {
                file::remove_row(&door, &marie.id, "treatment", row.split_once('/').unwrap().1).unwrap();
            }
            for tie in ties::ties_of(&door, &marie.id).unwrap().items {
                ties::untie(&door, &Address::parse(&tie.at).unwrap(), &tie.other).unwrap();
            }
        }
    }

    /// A client whose record does not open is said, on the list and in the search: never taken for none.
    #[test]
    fn a_client_that_does_not_open_is_said() {
        let door = Memory::new();
        let (settings, tr, zone) = (templates(), Translator::new("en"), TimeZone::UTC);
        record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap();
        let lost = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        door.damage(&record::record_path(&lost.id));
        let read = record::list(&door).unwrap();
        let index = Index::build(&door, &read.items, &Sources::default());
        let base = Base { door: &door, settings: &settings, clients: &read.items, unread: read.damaged, contacts: &[], events: &[], index: &index, today: "2026-11-24".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
        let lists = page(&base, &[]);
        assert_eq!(lists.clients.len(), 1);
        assert!(lists.unread.starts_with("One client does not open"), "{}", lists.unread);
        assert_eq!(page(&Base { unread: 0, ..base }, &[]).unread, "");
        assert_eq!(search(&base, "robin").unwrap().damaged, 1);
    }

    /// Which client's record does not open: by what its text still says, by another device's
    /// version, by an invoice of theirs, else by its folder; none while every one opens.
    #[test]
    fn a_client_that_does_not_open_is_named() {
        let (door, tr) = (Memory::new(), Translator::new("en"));
        let named = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let carded = record::make(&door, "", &["c-1".into()], Billing::default()).unwrap();
        let billed = record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap();
        let other = record::make(&door, "Sam Exemple", &[], Billing::default()).unwrap();
        let lost = record::make(&door, "Zoe Exemple", &[], Billing::default()).unwrap();
        let contacts = vec![card("c-1", "Anne Exemple")];
        let which = |invoices: &[crate::invoice::Invoice]| which_unread(&door, &tr, invoices, &contacts).unwrap();
        assert_eq!(which(&[]), "");
        for id in [&named.id, &carded.id] {
            let path = record::record_path(id);
            let text = door.read_text(&path).unwrap().unwrap().0;
            door.write(&path, format!("{text}\n= cut").as_bytes(), crate::clients::door::Expect::Any).unwrap();
        }
        let copy = format!("{}/client (conflict 2026-11-24 10.00).toml", record::folder(&other.id));
        assert_eq!(super::super::copies::original(&copy).unwrap().0, record::record_path(&other.id));
        door.write_copy(&copy, b"name = \"Sam Exemple\"\n").unwrap();
        for id in [&billed.id, &other.id, &lost.id] {
            door.damage(&record::record_path(id));
        }
        let invoice = crate::invoice::Invoice { client_ref: billed.uri(), client: crate::invoice::Client { name: "Robin Exemple SARL".into(), ..Default::default() }, ..Default::default() };
        assert_eq!(which(&[invoice]), format!("Anne Exemple · Marie Exemple · Robin Exemple SARL · Sam Exemple · the one kept in data/clients/{}", lost.id));
    }

    /// Each time of a series has its own answer: one declined alone is not to write, one accepted
    /// alone is.
    #[test]
    fn a_time_declined_alone_is_not_to_write() {
        let (door, settings, tr, zone) = (Memory::new(), templates(), Translator::new("en"), TimeZone::UTC);
        let dir = std::env::temp_dir().join(format!("sioul-own-answers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let guest = |answer: &str| format!("ORGANIZER:mailto:host@example.org\r\nATTENDEE;PARTSTAT={answer}:mailto:me@example.org\r\n");
        let series = |uid: &str, all: &str, one: &str| {
            let head = format!("BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261001T000000Z\r\nSUMMARY:Massage\r\n");
            let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//t//EN\r\n{head}DTSTART:20261103T080000Z\r\nDTEND:20261103T090000Z\r\nRRULE:FREQ=WEEKLY\r\n{}END:VEVENT\r\n{head}RECURRENCE-ID:20261110T080000Z\r\nDTSTART:20261110T080000Z\r\nDTEND:20261110T090000Z\r\n{}END:VEVENT\r\nEND:VCALENDAR\r\n", guest(all), guest(one));
            let path = dir.join(format!("{uid}.ics"));
            std::fs::write(&path, &text).unwrap();
            crate::agenda::event_ref(&text, &path.display().to_string(), &TimeZone::UTC).unwrap()
        };
        let events = vec![series("yes", "ACCEPTED", "DECLINED"), series("no", "DECLINED", "ACCEPTED")];
        crate::agenda::own_addresses_here(Some(&["me@example.org"]));
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        for uid in ["yes", "no"] {
            ties::tie(&door, &Address::Client { id: marie.id.clone() }, &format!("sioul:event/{uid}"), &Said::default()).unwrap();
        }
        let clients = record::list(&door).unwrap().items;
        let index = Index::build(&door, &clients, &Sources { events: &events, ..Sources::default() });
        let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &events, index: &index, today: "2026-11-18".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
        let now = "2026-11-18T12:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        let told: BTreeMap<String, Vec<String>> = unwritten(&base, now - 20 * 86_400, now).into_iter().map(|(uri, times)| (uri, times.into_iter().map(|o| o.rid).collect())).collect();
        assert_eq!(told, [("sioul:event/no", vec!["20261110T080000Z"]), ("sioul:event/yes", vec!["20261117T080000Z", "20261103T080000Z"])].map(|(uri, rids)| (uri.to_string(), rids.into_iter().map(String::from).collect())).into());
        crate::agenda::own_addresses_here(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An appointment with several clients waits while one of them has no record; one with no title
    /// still says its day, and opens, in its record's form.
    #[test]
    fn an_appointment_waits_for_each_of_its_clients() {
        let (door, settings, tr, zone) = (Memory::new(), templates(), Translator::new("en"), TimeZone::UTC);
        let start = "2026-11-03T14:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        let events = vec![EventRef { uid: "pair".into(), key: "pair.ics".into(), start, end: start + 3600, ..EventRef::default() }];
        let fields = BTreeMap::from([("services".to_string(), toml::Value::from("Massage"))]);
        let two = ["Marie Exemple", "Robin Exemple"].map(|name| record::make(&door, name, &[], Billing::default()).unwrap());
        for client in &two {
            ties::tie(&door, &Address::Client { id: client.id.clone() }, "sioul:event/pair", &Said::default()).unwrap();
        }
        let clients = record::list(&door).unwrap().items;
        let told = || {
            let index = Index::build(&door, &clients, &Sources { events: &events, ..Sources::default() });
            let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &events, index: &index, today: "2026-11-04".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
            unwritten(&base, start, start + 7200).values().map(Vec::len).sum::<usize>()
        };
        assert_eq!(told(), 1);
        let rows = two.each_ref().map(|client| {
            let row = file::add_row(&door, &client.id, "treatment", "2026-11-03", fields.clone(), &settings).unwrap();
            (client, row)
        });
        let write = |at: usize| ties::tie(&door, &Address::Row { client: rows[at].0.id.clone(), kind: "treatment".into(), row: rows[at].1.id.clone() }, "sioul:event/pair", &Said { day: "2026-11-03".parse().ok(), ..Said::default() }).unwrap();
        write(0);
        assert_eq!(told(), 1, "the second one's is still to write");
        write(1);
        assert_eq!(told(), 0);
        let index = Index::build(&door, &clients, &Sources { events: &events, ..Sources::default() });
        let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &events, index: &index, today: "2026-11-04".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
        let about = super::row(&base, &two[0].id, "treatment", &rows[0].1.id).unwrap().appointment.unwrap();
        assert_eq!((about.title.as_str(), about.key.as_str(), about.day.as_str()), ("", "pair.ics", "Tuesday 3 November"));
    }

    /// Nothing of the clients' files nor of the contacts is read while no appointment was over in
    /// the time asked: a series over for long, one with no time then, one of it cancelled.
    #[test]
    fn with_nothing_over_no_client_s_file_is_read() {
        let (door, settings) = (Memory::new(), templates());
        let dir = std::env::temp_dir().join(format!("sioul-nothing-over-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ics = |name: &str, more: &str| {
            let path = dir.join(format!("{name}.ics"));
            let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//t//EN\r\nBEGIN:VEVENT\r\nUID:{name}\r\nDTSTAMP:20261001T000000Z\r\nSUMMARY:Lesson\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n");
            std::fs::write(&path, &text).unwrap();
            crate::agenda::event_ref(&text, &path.display().to_string(), &TimeZone::UTC).unwrap()
        };
        let quiet = vec![
            ics("over", "DTSTART:20200106T090000Z\r\nDTEND:20200106T100000Z\r\nRRULE:FREQ=WEEKLY;UNTIL=20200601T000000Z\r\n"),
            ics("yearly", "DTSTART:20200601T090000Z\r\nDTEND:20200601T100000Z\r\nRRULE:FREQ=YEARLY\r\n"),
            ics("left-out", "DTSTART:20261110T090000Z\r\nDTEND:20261110T100000Z\r\nRRULE:FREQ=WEEKLY\r\nEXDATE:20261117T090000Z\r\n"),
        ];
        let weekly = ics("weekly", "DTSTART:20261110T090000Z\r\nDTEND:20261110T100000Z\r\nRRULE:FREQ=WEEKLY\r\n");
        let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        for uid in ["over", "yearly", "left-out", "weekly"] {
            ties::tie(&door, &Address::Client { id: marie.id.clone() }, &format!("sioul:event/{uid}"), &Said::default()).unwrap();
        }
        let now = "2026-11-18T12:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second();
        let read = std::cell::Cell::new(0);
        let contacts = || {
            read.set(read.get() + 1);
            Vec::new()
        };
        door.asked.lock().unwrap().clear();
        assert!(unwritten_of(&door, &settings, quiet.clone(), &contacts, now - 6 * 86_400, now).is_empty());
        assert_eq!((door.asked.lock().unwrap().len(), read.get()), (0, 0));
        let mut all = quiet;
        all.push(weekly);
        assert_eq!(unwritten_of(&door, &settings, all, &contacts, now - 6 * 86_400, now).into_keys().collect::<Vec<_>>(), ["sioul:event/weekly"]);
        assert_eq!(read.get(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file larger than what the sharing carries says that it stays here, only where files travel.
    #[test]
    fn a_file_too_large_to_travel_stays_here() {
        assert!(stays_here(file::LARGEST_SHARED + 1, true) && !stays_here(file::LARGEST_SHARED, true) && !stays_here(u64::MAX, false));
    }
}
