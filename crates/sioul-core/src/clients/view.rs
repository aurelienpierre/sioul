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
use super::ties::{Index, Tie, TieHow};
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
    /// The row written on it ("<kind>/<row>"), "" none.
    pub row: String,
}

/// The view's two lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Page {
    pub visits: Vec<Visit>,
    pub clients: Vec<ListRow>,
    pub archived: Vec<ListRow>,
    /// How many of the archived have passed the keeping time set, in words ("" none).
    pub over: String,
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
    pub health: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FileLine {
    pub id: String,
    pub name: String,
    /// "3 November · 240 KB".
    pub line: String,
    pub health: bool,
}

/// A folder of the file and what it holds; the first, id "", is the file's root.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FolderFile {
    pub id: String,
    pub name: String,
    pub parent: String,
    /// "No longer in your template", "Not in this device's template yet", "".
    pub says: String,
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
    /// The other versions of what two devices changed at once (`copies::every`).
    pub others: Vec<super::copies::Other>,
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
    pub health: bool,
    /// Written with a newer template: shown, never changed here.
    pub read_only: bool,
    pub fields: Vec<FieldView>,
    pub ties: Vec<Named>,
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

    pub(super) fn day_words(&self, day: Date) -> String {
        self.tr.day_in(day, self.today)
    }

    fn at(&self, seconds: i64) -> Option<jiff::Zoned> {
        jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(self.zone.clone()))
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

/// A row's moment as it is kept: its day, or its day and time where you are.
pub fn when_of(day: Date, time: &str, zone: &TimeZone) -> String {
    let at = time.trim().split_once(':').and_then(|(h, m)| Some((h.parse::<i8>().ok()?, m.parse::<i8>().ok()?)));
    match at.and_then(|(h, m)| jiff::civil::Time::new(h, m, 0, 0).ok()).and_then(|t| day.to_datetime(t).to_zoned(zone.clone()).ok()) {
        // With its offset, so that its first ten letters are its day where it happened.
        Some(at) => at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        None => day.to_string(),
    }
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
        let (client, row, offered) = match appointment::client_of_event(event, base.index, base.clients, base.contacts) {
            appointment::Found::Tied { client, row } => (client, row.unwrap_or_default(), false),
            appointment::Found::Card(client) => (client, String::new(), false),
            appointment::Found::Offer(client) => (client, String::new(), true),
            appointment::Found::None => continue,
        };
        let Some(who) = base.client(&client).filter(|c| c.listed()) else { continue };
        out.push(Visit {
            name: who.shown_name(base.contacts),
            client,
            offered,
            title: o.summary.clone(),
            time: if o.all_day { String::new() } else { base.at(o.start).map(|at| at.strftime("%H:%M").to_string()).unwrap_or_default() },
            start: o.start,
            key: o.key.clone(),
            uri: crate::links::event_uri(&o.uid),
            tomorrow,
            row: row_part(&row),
        });
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.name.cmp(&b.name)));
    out
}

/// "<kind>/<row>" of a row's address, "" for anything else.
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

/// Every place holding all the words, the clients by name, each place said in words.
pub fn search(base: &Base, words: &str) -> Result<Search, Error> {
    let read = super::search::search(base.door, base.clients, base.contacts, words)?;
    let mut out = Search { damaged: read.damaged, ..Search::default() };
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
            Place::Attachment(_) | Place::PdfText(_) => row.place = word("clients-place-attachment"),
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
        Value::Supply(used) => format!("{} × {}", (base.describe)(&crate::links::supply_uri(&used.id)).title, base.tr.plain_number(used.quantity)),
        Value::Attachment(id) => files.get(id).cloned().unwrap_or_else(|| id.clone()),
        Value::Unknown(raw) => raw.as_str().map_or_else(|| raw.to_string(), str::to_string),
    }
}

/// A row's line: its kind's words with the fields in their place
/// ("{services} · {price}"), else the fields shown; empty parts leave no
/// separator behind.
pub(super) fn row_line(base: &Base, row: &file::Row, def: Option<&KindDef>, files: &BTreeMap<String, String>) -> String {
    let Some(def) = def else { return String::new() };
    let one = |id: &str| value_words(base, &row.value(Some(def), id), def.field.get(id), files).lines().next().unwrap_or_default().trim().to_string();
    if !def.line.trim().is_empty() {
        let mut parts = Vec::new();
        for part in def.line.split(" · ") {
            let mut filled = part.to_string();
            let mut held = !part.contains('{');
            for id in def.field.keys() {
                let mark = format!("{{{id}}}");
                if filled.contains(&mark) {
                    let words = one(id);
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
    let mut shown: Vec<(&String, &FieldDef)> = def.field.iter().filter(|(_, f)| f.shown && f.removed == 0).collect();
    shown.sort_by(|a, b| a.1.place.cmp(&b.1.place).then(a.0.cmp(b.0)));
    shown.into_iter().map(|(id, _)| one(id)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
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
            lines.push(RowLine { id: row.id.clone(), kind: kind.clone(), day: words, line });
        }
        out.push(Database { id: kind, name, adds: def.is_some_and(|d| d.archived == 0), rows: lines });
    }
    Ok(out)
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
        says: match f.state {
            FolderState::NoLongerInTemplate => base.tr.text("clients-folder-no-longer", None),
            FolderState::NotInTemplateYet => base.tr.text("clients-folder-not-yet", None),
            FolderState::Template | FolderState::Own => String::new(),
        },
        ..FolderFile::default()
    }));
    for n in notes {
        let day = made(&n.made);
        let title = if n.title.trim().is_empty() { base.tr.text("clients-note-untitled", None) } else { n.title };
        let at = out.iter().position(|f| f.id == n.folder).unwrap_or(0);
        out[at].notes.push(NoteLine { id: n.id, title, day, health: n.health });
    }
    for a in attachments {
        let line = [made(&a.made), crate::view::size(base.tr, usize::try_from(a.size).unwrap_or(0))].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        let at = out.iter().position(|f| f.id == a.folder).unwrap_or(0);
        out[at].files.push(FileLine { id: a.id, name: a.name, line, health: a.health });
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
        ..Whole::default()
    };
    if let Some((kind, def)) = session_kind(base.settings) {
        out.session = visits(base, occurrences).into_iter().filter(|v| v.client == id && !v.tomorrow && !v.offered).min_by_key(|v| (!v.row.is_empty(), v.start));
        out.session_kind = kind.clone();
        out.session_name = def.name.clone();
    }
    // What is tied, each thing once, its closest tie; the cards are said above, the file's parts below.
    let mut seen = BTreeSet::new();
    let mut ties: Vec<&Tie> = base.index.of_client(id).iter().filter(|t| t.how != TieHow::Card && super::address::Address::parse(&t.other).is_none()).collect();
    ties.sort_by_key(|t| rank(t.how));
    let mut tied: Vec<(u8, Named)> = ties.into_iter().filter(|t| seen.insert(t.other.clone())).map(|t| (rank(t.how), named(base, t))).collect();
    tied.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.when.cmp(&a.1.when)).then(a.1.title.cmp(&b.1.title)));
    out.tied = tied.into_iter().map(|(_, n)| n).collect();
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
    damaged += notes.damaged + attachments.damaged;
    let names: BTreeMap<String, String> = attachments.items.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
    out.databases = databases(base, id, &names, &mut out.history, &mut damaged)?;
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
        Value::Supply(used) => json!({ "id": used.id, "quantity": used.quantity }),
        Value::Attachment(id) => json!(id),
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
            let mut choices: Vec<(&String, &super::template::ChoiceDef)> = f.choice.iter().filter(|(c, d)| d.archived == 0 || chosen.contains(c)).collect();
            choices.sort_by(|a, b| a.1.place.cmp(&b.1.place).then(a.0.cmp(b.0)));
            FieldView {
                id: id.clone(),
                name: f.name.clone(),
                kind: f.kind.id().to_string(),
                unit: f.unit.clone(),
                value: held(&value),
                words: value_words(base, &value, Some(f), files),
                says: match &value {
                    file::Value::AsWrittenBefore(_) => base.tr.text("clients-value-as-written", None),
                    file::Value::Unknown(_) => base.tr.text("clients-fields-newer", None),
                    _ => String::new(),
                },
                choices: choices.into_iter().map(|(id, c)| ChoiceView { id: id.clone(), name: c.name.clone() }).collect(),
            }
        })
        .collect();
    for id in row.fields.keys().filter(|id| def.is_none_or(|d| !d.field.contains_key(*id))) {
        let value = row.value(def, id);
        out.push(FieldView { id: id.clone(), name: id.clone(), words: value_words(base, &value, None, files), value: held(&value), says: base.tr.text("clients-fields-newer", None), ..FieldView::default() });
    }
    out
}

/// One row as its form reads it.
pub fn row(base: &Base, id: &str, kind: &str, row_id: &str) -> Result<RowView, Error> {
    let client = base.client(id).ok_or(Error::NotFound)?;
    let row = file::row(base.door, id, kind, row_id)?.ok_or(Error::NotFound)?;
    let def = base.settings.kind.get(kind);
    let mut damaged = 0;
    let files: BTreeMap<String, String> = part(file::attachments(base.door, id), &mut damaged)?.items.into_iter().map(|a| (a.id, a.name)).collect();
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
        read_only: row.read_only(base.settings),
        fields: field_views(base, &row, def, &files),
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
    Ok(RowView {
        client: id.to_string(),
        client_name: client.shown_name(base.contacts),
        kind: kind.to_string(),
        kind_name: def.name.clone(),
        day: day.to_string(),
        time: at.map(|at| at.strftime("%H:%M").to_string()).unwrap_or_default(),
        day_words: base.day_words(day),
        health: def.health,
        fields: field_views(base, &row, Some(def), &BTreeMap::new()),
        ..RowView::default()
    })
}

/// What a field's editor holds, as the row keeps it: none for an emptied
/// one; a value its type does not read is refused by the field's name.
pub fn typed(def: &FieldDef, value: &serde_json::Value) -> Result<Option<toml::Value>, String> {
    use serde_json::Value as Json;
    let text = match value {
        Json::Null => String::new(),
        Json::String(s) => s.trim().to_string(),
        Json::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let number = |t: &str| t.replace(['\u{a0}', '\u{202f}', ' '], "").replace(',', ".").parse::<f64>().ok().filter(|f| f.is_finite());
    let refused = || def.name.clone();
    if text.is_empty() && !matches!(value, Json::Bool(_) | Json::Array(_) | Json::Object(_)) {
        return Ok(None);
    }
    match &def.kind {
        FieldType::Line => Ok(Some(toml::Value::String(text.replace(['\n', '\r'], " ")))),
        FieldType::Text => Ok(Some(toml::Value::String(value.as_str().unwrap_or(&text).trim_end().to_string()))),
        FieldType::Number => number(&text).map(|n| Some(toml::Value::Float(n))).ok_or_else(refused),
        FieldType::Amount => {
            let bare = text.replace(['€', '$', '£'], "");
            number(&bare).map(|n| Some(toml::Value::String(format!("{:.2}", crate::money::Money::from_units(n).cents() as f64 / 100.0)))).ok_or_else(refused)
        }
        FieldType::Day => text.parse::<Date>().map(|d| Some(toml::Value::String(d.to_string()))).map_err(|_| refused()),
        FieldType::Duration => crate::capture::parse_minutes(&text.replace([' ', '\u{a0}'], "")).or_else(|| text.parse().ok()).map(|m| Some(toml::Value::Integer(i64::from(m)))).ok_or_else(refused),
        FieldType::Choice => {
            let id = value.as_array().and_then(|a| a.first()).and_then(Json::as_str).map_or(text, str::to_string);
            if id.is_empty() {
                return Ok(None);
            }
            def.choice.contains_key(&id).then(|| Some(toml::Value::String(id))).ok_or_else(refused)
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
            let id = value["id"].as_str().unwrap_or_default().trim().to_string();
            if id.is_empty() {
                return Ok(None);
            }
            let quantity = value["quantity"].as_f64().or_else(|| number(value["quantity"].as_str().unwrap_or_default())).filter(|q| *q > 0.0).ok_or_else(refused)?;
            Ok(Some(toml::Value::Table(toml::Table::from_iter([("id".to_string(), toml::Value::String(id)), ("quantity".to_string(), toml::Value::Float(quantity))]))))
        }
        FieldType::Attachment => super::address::valid_id(&text).then(|| Some(toml::Value::String(text.clone()))).ok_or_else(refused),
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
        let base = Base { door: &door, settings: &settings, clients: &clients, contacts: &contacts, events: &events, index: &index, today, zone: &zone, tr: &tr, describe: &describe };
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

    /// What a form holds, as a row keeps it: an amount typed in French, a duration, an emptied
    /// field; a value its type does not read is refused, never kept as something else.
    #[test]
    fn what_is_typed_is_kept_by_its_type() {
        let settings = templates();
        let fields = &settings.kind["treatment"].field;
        let json = |v: &str| serde_json::Value::String(v.into());
        assert_eq!(typed(&fields["price"], &json("65,5")), Ok(Some(toml::Value::String("65.50".into()))));
        assert_eq!(typed(&fields["price"], &json("a lot")), Err("Price".into()));
        assert_eq!(typed(&fields["services"], &json("  ")), Ok(None));
        assert_eq!(typed(&fields["skin"], &serde_json::json!(["calm"])), Ok(Some(toml::Value::String("calm".into()))));
        assert_eq!(typed(&fields["skin"], &json("gone")), Err("Skin".into()));
        let of = |kind: FieldType| FieldDef { name: "F".into(), kind, ..FieldDef::default() };
        assert_eq!(typed(&of(FieldType::Duration), &json("1 h 30")), Ok(Some(toml::Value::Integer(90))));
        assert_eq!(typed(&of(FieldType::Day), &json("2026-11-03")), Ok(Some(toml::Value::String("2026-11-03".into()))));
        assert_eq!(typed(&of(FieldType::YesNo), &serde_json::json!(false)), Ok(Some(toml::Value::Boolean(false))));
        assert!(typed(&of(FieldType::Unknown("later".into())), &json("x")).is_err());
        // A row's moment: its day alone, or with its time, its first ten letters its day.
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let day: Date = "2026-11-03".parse().unwrap();
        assert_eq!(when_of(day, "", &zone), "2026-11-03");
        assert_eq!(when_of(day, "00:30", &zone), "2026-11-03T00:30:00+01:00");
        assert_eq!(day_and_time("2026-11-03T00:30:00+01:00", &zone), (Some(day), "00:30".to_string()));
    }
}
