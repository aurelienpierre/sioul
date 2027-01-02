// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Free together (docs/client.md, "Free together"): when are these people
//! free at the same time? One module answers, made of plain functions over
//! what its callers have already read: it opens no file, asks no server and
//! keeps nothing.
//!
//! - **Your own time** (`mine`) is what the plan already keeps: the events that
//!   hold your time with their margins and a pause, the blocks tasks are
//!   pinned to, and each day's meals, naps, night and times for you where the
//!   plan keeps them. Never the plan's steps, which move around whatever you
//!   add, and never a day off, which is free time for a personal thing.
//! - **Another person's time** (`theirs`) is read from the agendas of theirs
//!   already here: an event marks them busy unless it says free; a whole day
//!   says busy only when it says so; a tentative event, and a whole day that
//!   says neither, are « peut-être » (`Known::maybe`): the doubt is said,
//!   never guessed around. Nothing is widened: their margins are theirs.
//! - **A person not read** (`Basis::Unread`) counts for nothing in the
//!   intersection, and every answer names them.

use crate::agenda::Occurrence;
use crate::plan::Settings;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;

/// Who is counted: you, one of your people (`persons.toml`, by id), or a
/// contact who is none of your people (by the card's UID).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "id")]
pub enum Who {
    Me,
    Person(String),
    Card(String),
}

impl Who {
    /// As kept in a view's choices and given to agents: "me",
    /// `person:<id>`, `card:<UID>`.
    pub fn id(&self) -> String {
        match self {
            Who::Me => "me".to_string(),
            Who::Person(id) => format!("person:{id}"),
            Who::Card(uid) => format!("card:{uid}"),
        }
    }

    /// `id`'s reverse; also the agents' addresses `sioul:person/<id>` and
    /// `sioul:contact/<UID>`. None for anything else, or an empty id.
    pub fn parse(text: &str) -> Option<Who> {
        let text = text.trim();
        if text.eq_ignore_ascii_case("me") {
            return Some(Who::Me);
        }
        let (person, card) = (["person:", "sioul:person/"], ["card:", "sioul:contact/"]);
        if let Some(id) = person.iter().find_map(|p| text.strip_prefix(p)).map(str::trim).filter(|id| !id.is_empty()) {
            return Some(Who::Person(id.to_string()));
        }
        card.iter().find_map(|p| text.strip_prefix(p)).map(str::trim).filter(|id| !id.is_empty()).map(|id| Who::Card(id.to_string()))
    }
}

/// Why a person's time is not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// No agenda of theirs is here.
    NoAgenda,
    /// Their agendas were never read.
    NeverRead,
    /// Kept from whoever asks (an agent, for a person closed to agents).
    Kept,
}

/// What an answer rests on, for one person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum Basis {
    /// Read: `as_of` the oldest read among their agendas (Unix seconds;
    /// `i64::MAX` for your own time, always current); `until` where a source
    /// says it stops being known (its block « Pas encore connu »), none when
    /// it says nothing.
    Read { as_of: i64, until: Option<i64> },
    Unread { why: Why },
}

/// What is known of one person's time in a window: busy, perhaps busy
/// (`maybe`), each merged and in order, Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Known {
    pub who: Who,
    pub busy: Vec<(i64, i64)>,
    pub maybe: Vec<(i64, i64)>,
    pub basis: Basis,
}

impl Known {
    /// A person whose time is not known.
    pub fn unread(who: Who, why: Why) -> Known {
        Known { who, busy: Vec::new(), maybe: Vec::new(), basis: Basis::Unread { why } }
    }

    pub fn read(&self) -> bool {
        matches!(self.basis, Basis::Read { .. })
    }

    /// Where their time stops being known, if a source says so.
    pub fn until(&self) -> Option<i64> {
        match self.basis {
            Basis::Read { until, .. } => until,
            Basis::Unread { .. } => None,
        }
    }
}

/// A stretch of time, Unix seconds; `sure` when nobody is perhaps busy then,
/// everyone counted was read, and it lies before every source's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: i64,
    pub end: i64,
    pub sure: bool,
}

/// The dates a window touches, in `zone`, the day before its start included
/// (its night runs into the window's first morning).
fn dates_of(window: (i64, i64), zone: &TimeZone) -> Vec<Date> {
    let day = |s: i64| jiff::Timestamp::from_second(s).ok().map(|t| t.to_zoned(zone.clone()).date());
    let (Some(first), Some(last)) = (day(window.0), day(window.1.max(window.0))) else { return Vec::new() };
    let mut date = first.yesterday().unwrap_or(first);
    let mut out = Vec::new();
    while date <= last && out.len() < 400 {
        out.push(date);
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    out
}

/// Your own time in `window`, from the plan's settings as `plan::settings_from`
/// makes them and the events read: the events that hold your time with their
/// margins and a pause (`plan::event_spans`), your own whole days said busy,
/// the blocks tasks are pinned to with a pause around them, and each day's
/// meals, naps, night and times for you where the plan keeps them
/// (`Settings::needs_on`). Never the plan's steps, never a day off.
pub fn mine(settings: &Settings, events: &[Occurrence], window: (i64, i64), zone: &TimeZone, today: Date) -> Known {
    let pause = i64::from(settings.pause) * 60;
    let mut busy = crate::plan::event_spans(events, settings.pause);
    // A whole day of yours said busy (`TRANSP:OPAQUE`): the plan has no hours to take there, but you are away.
    busy.extend(events.iter().filter(|e| e.all_day && e.holds_time() && e.opaque).map(|e| (e.start, e.end)));
    busy.extend(settings.pins.values().map(|pin| (pin.span().0 - pause, pin.span().1 + pause)));
    // Meals move past the events with their margins, and past the pinned blocks, as the plan moves them.
    let mut held = crate::plan::event_spans(events, 0);
    held.extend(settings.pins.values().map(crate::blocks::Pin::span));
    for date in dates_of(window, zone) {
        busy.extend(settings.needs_on(date, zone, today, &held));
    }
    Known { who: Who::Me, busy: crate::busy::merged(busy, window.0, window.1), maybe: Vec::new(), basis: Basis::Read { as_of: i64::MAX, until: None } }
}

/// How one of another person's events marks them, read as Google reads
/// availability: a time is busy unless it says free; a whole day is busy
/// when it says so; never one cancelled or declined. A tentative one, and a
/// whole day that says neither busy nor free (a birthday, a week away), are
/// « peut-être ». None: it takes nothing.
pub fn mark_of(event: &Occurrence) -> Option<bool> {
    if event.cancelled || event.declined || event.own_free {
        return None;
    }
    if event.all_day && !event.own_opaque {
        return Some(false);
    }
    Some(!event.tentative)
}

/// What is known of `who`'s time in `window`, from the agendas that are
/// theirs (`agendas`: each agenda's place, "account/id", and when it was last
/// read whole, Unix seconds, none if never) and the events read (`events`,
/// any agendas': those of theirs are taken, by `Occurrence::agenda`).
/// `until`: where one of their sources says it stops being known (its first
/// block « Pas encore connu », `availability::NOT_KNOWN_UID`).
pub fn theirs(who: Who, agendas: &[(String, Option<i64>)], events: &[Occurrence], window: (i64, i64)) -> Known {
    if agendas.is_empty() {
        return Known::unread(who, Why::NoAgenda);
    }
    let Some(as_of) = agendas.iter().filter_map(|(_, read)| *read).min() else { return Known::unread(who, Why::NeverRead) };
    let (mut busy, mut maybe, mut until): (Vec<(i64, i64)>, Vec<(i64, i64)>, Option<i64>) = (Vec::new(), Vec::new(), None);
    for event in events.iter().filter(|e| agendas.iter().any(|(id, _)| *id == e.agenda)) {
        if crate::availability::not_known(event) {
            until = Some(until.map_or(event.start, |u: i64| u.min(event.start)));
            continue;
        }
        match mark_of(event) {
            Some(true) => busy.push((event.start, event.end)),
            Some(false) => maybe.push((event.start, event.end)),
            None => {}
        }
    }
    Known { who, busy: crate::busy::merged(busy, window.0, window.1), maybe: crate::busy::merged(maybe, window.0, window.1), basis: Basis::Read { as_of, until } }
}

/// Whose each agenda is, as a person or a card (design §3.2): an agenda whose
/// address (`addresses`, by place: its collection's address on its server,
/// or the address a calendar is read by) a card names in an `FBURL` or a
/// `CALURI` line is that card's, or that card's person's when one of your
/// people names the card (`Person::cards`); else an agenda whose settings
/// name one of your people (`Agenda::person_id`, after `with_persons`) is
/// theirs. Whose you said it is wins over a card's line (28 December 2026:
/// one owner, chosen in one place); the line names it while you said
/// nothing, or nobody here. Your own mirrors are never anyone's: they
/// are made from your own events. Each owner's agendas by place, in order.
pub fn owners(agendas: &[crate::agendas::Agenda], addresses: &std::collections::BTreeMap<String, String>, contacts: &[crate::contacts::Contact], persons: &crate::persons::Persons) -> std::collections::BTreeMap<Who, Vec<String>> {
    use crate::contacts::address_key;
    let mut by_address: std::collections::BTreeMap<String, Who> = std::collections::BTreeMap::new();
    for card in in_owner_order(contacts, persons) {
        let who = persons.persons.iter().find(|p| p.cards.iter().any(|u| *u == card.uid)).map_or_else(|| Who::Card(card.uid.clone()), |p| Who::Person(p.id.clone()));
        for url in card.busy_urls.iter().chain(&card.calendar_urls) {
            let key = address_key(url);
            if !key.is_empty() {
                by_address.entry(key).or_insert_with(|| who.clone());
            }
        }
    }
    let mut out: std::collections::BTreeMap<Who, Vec<String>> = std::collections::BTreeMap::new();
    for agenda in agendas.iter().filter(|a| !a.mirror && a.events) {
        let by_card = addresses.get(&agenda.id).map(|u| address_key(u)).filter(|k| !k.is_empty()).and_then(|k| by_address.get(&k).cloned());
        let by_settings = (!agenda.person_id.is_empty() && agenda.theirs()).then(|| Who::Person(agenda.person_id.clone()));
        // Said to be yours or a program's: nobody else's, whatever a card says.
        let nobody = agenda.owner_from == crate::agendas::OwnerFrom::Said && !agenda.whose.a_person();
        if let Some(who) = by_settings.or(by_card.filter(|_| !nobody)) {
            out.entry(who).or_default().push(agenda.id.clone());
        }
    }
    for places in out.values_mut() {
        places.sort();
        places.dedup();
    }
    out
}

/// The cards in the order an address two of them name is given to the
/// first (review 29 R29-11: it was whichever card loaded first, which may
/// differ between devices and between the window and agents): a card one
/// of your people names first, then by UID. Cards without a UID left out.
pub fn in_owner_order<'a>(contacts: &'a [crate::contacts::Contact], persons: &crate::persons::Persons) -> Vec<&'a crate::contacts::Contact> {
    let mut cards: Vec<&crate::contacts::Contact> = contacts.iter().filter(|c| !c.uid.is_empty()).collect();
    cards.sort_by_key(|c| (!persons.persons.iter().any(|p| p.cards.iter().any(|u| *u == c.uid)), c.uid.clone()));
    cards
}

/// What « Trouver un moment… » asks (design §2.3): a time `minutes` long in
/// `window`, with `before` and `after` kept free for you around it (getting
/// ready, getting there and back); a work thing searched inside your work
/// hours first, anything else outside them first (`work`); `near` the
/// weekday (Monday 0) and minute agreed last time, put first; `keep` a time
/// already agreed, kept when it still fits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Request {
    pub window: (i64, i64),
    pub minutes: u32,
    pub before: u32,
    pub after: u32,
    pub work: bool,
    pub near: Option<(u8, u16)>,
    pub keep: Option<(i64, i64)>,
    /// The events never counted against the time asked, by UID (design
    /// §2.3: the meeting itself): its callers take them out of the events
    /// before `mine` and `theirs` (`leaving_out`), since a span with its
    /// margins never equals `keep` (review 29 R29-17).
    pub ignore: Vec<String>,
}

/// `events` without those `ignore` names by UID (`Request::ignore`).
pub fn leaving_out(events: Vec<Occurrence>, ignore: &[String]) -> Vec<Occurrence> {
    events.into_iter().filter(|e| !ignore.iter().any(|u| !u.is_empty() && *u == e.uid)).collect()
}

/// One time proposed: `sure` when nobody is perhaps busy then and everyone
/// counted was read; `in_work_hours` when it takes some of your work hours;
/// `cannot` who is busy then, by id, when no time suits everyone (the
/// amendment: the times with the fewest people busy, naming them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Proposal {
    pub start: i64,
    pub end: i64,
    pub sure: bool,
    pub in_work_hours: bool,
    pub cannot: Vec<String>,
    /// Those whose doubt makes the time unsure (`Who::id`): perhaps busy
    /// then, not read, or past where their source stops; each said of
    /// themselves alone (review 29 R29-8).
    pub unsure_for: Vec<String>,
}

/// What « Trouver un moment… » answers: `kept` when the time agreed still
/// fits (nothing to say); three times at most; whom they rest on; a wider
/// window to offer when none suits everyone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    pub kept: bool,
    pub times: Vec<Proposal>,
    pub rests_on: Vec<(Who, Basis)>,
    pub wider: Option<(i64, i64)>,
}

/// How long ahead a time with someone else may start at the soonest: two hours.
const NOTICE: i64 = 2 * 3600;
/// Proposals start on quarters of an hour.
const QUARTER: i64 = 900;

/// One start looked at by `find`.
#[derive(Debug, Clone)]
struct Candidate {
    start: i64,
    end: i64,
    sure: bool,
    in_work: bool,
    cannot: Vec<String>,
    unsure_for: Vec<String>,
    pass: u8,
}

/// « Trouver un moment… » (design §2.3, §5 and the amendment): walks the
/// window by quarters of an hour, from now on (two hours ahead when someone
/// else is counted); a time fits when its length is free for everyone and
/// `before` and `after` are free for you as well (`Who::Me` among `people`:
/// your meals, naps, night and times for you are busy there, so never
/// offered). A personal thing outside your work hours first (`work_hours`,
/// Unix seconds), then inside, marked; a work thing the other way round. Sure
/// times first, then the nearest to `near`, then the earliest; one per free
/// stretch, so that the three differ, then further starts an hour apart.
/// None fits everyone: the times with the fewest others busy, naming them,
/// and `wider`, the window three times as long, fourteen days more at most.
pub fn find(request: &Request, people: &[Known], work_hours: &[(i64, i64)], now: i64, zone: &TimeZone) -> Found {
    let rests_on: Vec<(Who, Basis)> = people.iter().filter(|k| k.who != Who::Me).map(|k| (k.who.clone(), k.basis)).collect();
    let length = i64::from(request.minutes.max(5)) * 60;
    let (before, after) = (i64::from(request.before) * 60, i64::from(request.after) * 60);
    let me = people.iter().find(|k| k.who == Who::Me);
    let others: Vec<&Known> = people.iter().filter(|k| k.who != Who::Me).collect();
    // Another's busy time that is the time agreed itself never counts against it.
    // The time agreed itself is out of everyone's events already (`Request::ignore`, `leaving_out`).
    let busy_of = |k: &Known, from: i64, to: i64| k.busy.iter().any(|&(a, b)| a < to && b > from);
    let me_free = |from: i64, to: i64| me.is_none_or(|m| !m.busy.iter().any(|&(a, b)| a < to && b > from));
    let unsure = |from: i64, to: i64| others.iter().any(|k| !k.read() || covers(&k.maybe, from, to) || k.until().is_some_and(|u| to > u));
    let in_work = |from: i64, to: i64| covers(work_hours, from, to);
    let fits = |from: i64, to: i64| me_free(from - before, to + after) && others.iter().all(|k| !busy_of(k, from, to));
    let mut found = Found { rests_on, ..Found::default() };
    if let Some((from, to)) = request.keep
        && from >= request.window.0
        && to <= request.window.1
        && from >= now
        && fits(from, to)
    {
        found.kept = true;
        return found;
    }
    let soonest = if others.is_empty() { now } else { now + NOTICE };
    let first = (request.window.0.max(soonest) + QUARTER - 1).div_euclid(QUARTER) * QUARTER;
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut start = first;
    while start + length <= request.window.1 && candidates.len() < 20_000 {
        let end = start + length;
        if me_free(start - before, end + after) {
            let work = in_work(start, end);
            let wrong_hours = if request.work { !work_hours.is_empty() && !(work_hours.iter().any(|&(a, b)| a <= start && end <= b)) } else { work };
            let cannot: Vec<String> = others.iter().filter(|k| busy_of(k, start, end)).map(|k| k.who.id()).collect();
            let unsure_for: Vec<String> = others.iter().filter(|k| !k.read() || covers(&k.maybe, start, end) || k.until().is_some_and(|u| end > u)).map(|k| k.who.id()).collect();
            candidates.push(Candidate { start, end, sure: !unsure(start, end), in_work: work, cannot, unsure_for, pass: u8::from(wrong_hours) });
        }
        start += QUARTER;
    }
    let near_distance = |at: i64| -> i64 {
        let Some((day, minute)) = request.near else { return 0 };
        let Ok(t) = jiff::Timestamp::from_second(at) else { return 0 };
        let z = t.to_zoned(zone.clone());
        let here = i64::from(z.weekday().to_monday_zero_offset()) * 1440 + i64::from(z.hour()) * 60 + i64::from(z.minute());
        let there = i64::from(day % 7) * 1440 + i64::from(minute);
        let d = (here - there).rem_euclid(7 * 1440);
        d.min(7 * 1440 - d)
    };
    let everyone = candidates.iter().any(|c| c.cannot.is_empty());
    // The fewest others busy, when no time suits everyone.
    let fewest = candidates.iter().map(|c| c.cannot.len()).min().unwrap_or(0);
    let wanted: Vec<&Candidate> = candidates.iter().filter(|c| if everyone { c.cannot.is_empty() } else { c.cannot.len() == fewest && fewest < others.len().max(1) }).collect();
    let key = |c: &Candidate| (c.pass, !c.sure, near_distance(c.start), c.start);
    // Free stretches: candidates one quarter apart, of the same pass and the same people who cannot come.
    let mut stretches: Vec<Vec<&Candidate>> = Vec::new();
    for c in wanted {
        match stretches.last_mut() {
            Some(last) if last.last().is_some_and(|l| l.start + QUARTER == c.start && l.pass == c.pass && l.cannot == c.cannot) => last.push(c),
            _ => stretches.push(vec![c]),
        }
    }
    let mut best: Vec<&Candidate> = stretches.iter().filter_map(|s| s.iter().min_by_key(|c| key(c)).copied()).collect();
    best.sort_by_key(|c| key(c));
    let mut chosen: Vec<&Candidate> = best.into_iter().take(3).collect();
    if chosen.len() < 3 {
        let mut more: Vec<&Candidate> = stretches.iter().flatten().copied().collect();
        more.sort_by_key(|c| key(c));
        for c in more {
            if chosen.len() >= 3 {
                break;
            }
            if chosen.iter().all(|k| (k.start - c.start).abs() >= 3600) {
                chosen.push(c);
            }
        }
        chosen.sort_by_key(|c| key(c));
    }
    found.times = chosen.into_iter().map(|c| Proposal { start: c.start, end: c.end, sure: c.sure, in_work_hours: c.in_work, cannot: c.cannot.clone(), unsure_for: c.unsure_for.clone() }).collect();
    if !everyone {
        let span = request.window.1 - request.window.0;
        found.wider = Some((request.window.0, request.window.0 + (3 * span).min(span + 14 * 86_400)));
    }
    found
}

/// Why an agenda cannot be tied to a card (`owner_writes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnerRefused {
    /// One of your own agendas, or a mirror of your availability: tying it to
    /// a card would give your time to whoever reads that card.
    Yours,
    /// It has no address (kept on this device only): nothing to write in a card.
    NoAddress,
    /// No card here by that UID.
    NoCard,
    /// The card's address book cannot be written: its name.
    ReadOnly(String),
}

/// The cards written so that `agenda`, at `address`, is the card `wanted`'s
/// (its UID; none: nobody's), each as (file, its new text): the line
/// (`FBURL` for an agenda read for its availability, else `CALURI`, the
/// other line of that address taken out) added in that card, and taken out
/// of every other card that names the address (design §3.3). Nothing when
/// it holds already. Every check before any text is made: refused, nothing
/// is to be written. Reads the cards' files.
pub fn owner_writes(agenda: &crate::agendas::Agenda, address: Option<&str>, contacts: &[crate::contacts::Contact], wanted: Option<&str>) -> Result<Vec<(std::path::PathBuf, String)>, OwnerRefused> {
    use crate::contacts::{CalendarLine, address_key, with_calendar_line};
    let named = wanted.is_some_and(|w| !w.trim().is_empty());
    if agenda.mirror || (named && agenda.whose == crate::agendas::Whose::Yours && !agenda.read_only()) {
        return Err(OwnerRefused::Yours);
    }
    let address = address.map(str::trim).filter(|a| !a.is_empty()).ok_or(OwnerRefused::NoAddress)?;
    let key = address_key(address);
    let writable = |card: &crate::contacts::Contact| -> Result<(std::path::PathBuf, String), OwnerRefused> {
        let path = std::path::PathBuf::from(&card.key);
        if card.read_only || crate::vdir::address_book_read_only(&path) == Some(true) {
            return Err(OwnerRefused::ReadOnly(card.book.clone()));
        }
        crate::files::read_to_string(&path).map(|text| (path, text)).map_err(|_| OwnerRefused::NoCard)
    };
    let new = match wanted.map(str::trim).filter(|w| !w.is_empty()) {
        Some(uid) => {
            let uid = uid.strip_prefix("sioul:contact/").unwrap_or(uid);
            Some(contacts.iter().find(|c| c.uid == uid).ok_or(OwnerRefused::NoCard)?)
        }
        None => None,
    };
    let names = |card: &crate::contacts::Contact| card.busy_urls.iter().chain(&card.calendar_urls).filter(|u| address_key(u) == key).cloned().collect::<Vec<_>>();
    let mut out = Vec::new();
    for card in contacts.iter().filter(|c| !names(c).is_empty() && new.is_none_or(|n| n.uid != c.uid)) {
        // Another card that cannot be written keeps its line rather than refusing the tie
        // (review 29 R29-11); the owner is then decided by `in_owner_order`.
        let Ok((path, text)) = writable(card) else { continue };
        let mut after = text.clone();
        for url in names(card) {
            for line in [CalendarLine::Busy, CalendarLine::Calendar] {
                after = with_calendar_line(&after, line, &url, false).unwrap_or(after);
            }
        }
        if after != text {
            out.push((path, after));
        }
    }
    if let Some(card) = new {
        let (path, text) = writable(card)?;
        let line = CalendarLine::for_access(agenda.access);
        let other = if line == CalendarLine::Busy { CalendarLine::Calendar } else { CalendarLine::Busy };
        let mut after = text.clone();
        for url in names(card) {
            after = with_calendar_line(&after, other, &url, false).unwrap_or(after);
        }
        after = with_calendar_line(&after, line, address, true).unwrap_or(after);
        if after != text {
            out.push((path, after));
        }
    }
    Ok(out)
}

/// An agenda's owner as chosen (« À qui il est », 28 December 2026): Sioul's
/// words and the card's line, decided together before anything is written.
#[derive(Debug)]
pub struct OwnerChange<'a> {
    /// What the settings are to say (`agendas::set_owner`).
    pub owner: crate::agendas::Owner,
    /// The card the owner is, when one is here.
    pub card: Option<&'a crate::contacts::Contact>,
    /// The cards' files to write (`owner_writes`): the line in that card,
    /// taken out of any other.
    pub writes: Vec<(std::path::PathBuf, String)>,
    /// Why the card keeps no line, when it could not be written: the words
    /// alone then say the owner.
    pub left: Option<OwnerRefused>,
}

/// What `chosen` (« me », « program », "" for its server's word,
/// `sioul:person/<id>`, `sioul:contact/<UID>`) makes of `agenda`, at
/// `address`: a card one of your people names is that person; a person's
/// first card here gets the line. Refused for Sioul's own copy of your busy
/// times, and for a person or a card not here. Reads the cards' files.
pub fn owner_change<'a>(agenda: &crate::agendas::Agenda, address: Option<&str>, contacts: &'a [crate::contacts::Contact], persons: &crate::persons::Persons, chosen: &str) -> Result<OwnerChange<'a>, OwnerRefused> {
    use crate::agendas::Owner;
    if agenda.mirror {
        return Err(OwnerRefused::Yours);
    }
    let chosen = chosen.trim();
    let (owner, card) = if chosen.is_empty() {
        (Owner::Unsaid, None)
    } else if chosen == "me" {
        (Owner::Me, None)
    } else if chosen == "program" {
        (Owner::Program, None)
    } else if let Some(uid) = chosen.strip_prefix("sioul:contact/") {
        let card = contacts.iter().find(|c| !uid.is_empty() && c.uid == uid).ok_or(OwnerRefused::NoCard)?;
        // Your own card (`Persons::me`, never among the others): yours, and the line it may hold stays:
        // taking it out would write your card on its server for a word it already says.
        if persons.me.cards.contains(&card.uid) {
            return Ok(OwnerChange { owner: Owner::Me, card: None, writes: Vec::new(), left: None });
        }
        match persons.persons.iter().find(|p| p.cards.iter().any(|u| *u == card.uid)) {
            Some(person) => (Owner::Person(person.id.clone()), Some(card)),
            None => (Owner::Contact(card.name.clone()), Some(card)),
        }
    } else {
        let id = chosen.strip_prefix("sioul:person/").ok_or(OwnerRefused::NoCard)?;
        let person = persons.get(id).ok_or(OwnerRefused::NoCard)?;
        if person.id == crate::persons::ME {
            (Owner::Me, None)
        } else {
            let first = person.cards.iter().find_map(|uid| contacts.iter().find(|c| c.uid == *uid));
            (Owner::Person(person.id.clone()), first)
        }
    };
    let whose = match &owner {
        Owner::Me => crate::agendas::Whose::Yours,
        Owner::Person(_) | Owner::Contact(_) => crate::agendas::Whose::Someone,
        Owner::Program => crate::agendas::Whose::Shared,
        Owner::Unsaid => agenda.whose,
    };
    // The agenda as it will be: the line's kind and what refuses it follow that.
    let will_be = crate::agendas::Agenda { whose, ..agenda.clone() };
    let nobody = || owner_writes(&will_be, address, contacts, None).unwrap_or_default();
    let (writes, left) = match card {
        None => (nobody(), None),
        Some(card) => match owner_writes(&will_be, address, contacts, Some(&card.uid)) {
            Ok(writes) => (writes, None),
            // The card cannot say it: Sioul's words do, and no other card says otherwise.
            Err(refused) => (nobody(), Some(refused)),
        },
    };
    Ok(OwnerChange { owner, card, writes, left })
}

/// The card one of whose lines names `address`, in `in_owner_order`; none
/// when no card does.
pub fn card_naming<'a>(address: Option<&str>, contacts: &'a [crate::contacts::Contact], persons: &crate::persons::Persons) -> Option<&'a crate::contacts::Contact> {
    use crate::contacts::address_key;
    let key = address.map(address_key).filter(|k| !k.is_empty())?;
    in_owner_order(contacts, persons).into_iter().find(|c| c.busy_urls.iter().chain(&c.calendar_urls).any(|u| address_key(u) == key))
}

/// The agendas a card's line names while nobody said whose they are (one
/// tied before the owner had words, a card someone sent): each one's place
/// and that card's address, for `owner_change` to give it its owner once.
/// Never one already given so (`done`, by place), so that an Undo stays;
/// never one of your own agendas, nor Sioul's own copy.
pub fn owners_said_by_cards(agendas: &[crate::agendas::Agenda], addresses: &std::collections::BTreeMap<String, String>, contacts: &[crate::contacts::Contact], persons: &crate::persons::Persons, done: &std::collections::BTreeSet<String>) -> Vec<(String, String)> {
    use crate::agendas::{OwnerFrom, Whose};
    agendas
        .iter()
        .filter(|a| a.events && !a.mirror && a.owner_from != OwnerFrom::Said && !(a.whose == Whose::Yours && !a.read_only()) && !done.contains(&a.id))
        .filter_map(|a| {
            let card = card_naming(addresses.get(&a.id).map(String::as_str), contacts, persons)?;
            Some((a.id.clone(), crate::links::contact_uri(&card.uid)))
        })
        .collect()
}

/// Who reads the card an agenda's address is written into, said in the
/// change's own sentence (review 29 R29-4 as the owner corrected it: a link
/// is private or public only with regard to its audience, so nothing is
/// refused; the person sees where it goes). `seen`: the card's address book's
/// `vdir::Collection::seen_by`. None when the book is the person's alone:
/// nothing more is said than before.
pub fn audience_line(tr: &crate::i18n::Translator, name: &str, seen: &(bool, Vec<String>)) -> Option<String> {
    if !seen.0 {
        return None;
    }
    let mut args = crate::i18n::args();
    args.set("name", name.to_string());
    args.set("who", if seen.1.is_empty() { tr.text("together-book-others", None) } else { seen.1.join(", ") });
    Some(tr.text("together-book-shared", Some(&args)))
}

/// One calendar line of a card as the card shows it (design §3.2, point 5):
/// its address, its domain, whether it is a busy-time line (`FBURL`) or a
/// calendar's (`CALURI`), and the agenda here that reads that address
/// (its place), if one does. An address no agenda reads is shown by its
/// domain alone, with « Lire ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CardLine {
    pub url: String,
    pub domain: String,
    pub busy: bool,
    pub place: Option<String>,
}

/// The calendar lines of `card`, busy-time lines first, each once by its
/// normalised address, with the agenda here that reads it (`addresses`, by
/// place, as `agendas::addresses` gives them).
pub fn card_lines(card: &crate::contacts::Contact, addresses: &std::collections::BTreeMap<String, String>) -> Vec<CardLine> {
    use crate::contacts::{address_domain, address_key};
    let mut seen = std::collections::BTreeSet::new();
    let lines = card.busy_urls.iter().map(|u| (u, true)).chain(card.calendar_urls.iter().map(|u| (u, false)));
    lines
        .filter(|(url, _)| seen.insert(address_key(url)) && !address_key(url).is_empty())
        .map(|(url, busy)| {
            let key = address_key(url);
            let place = addresses.iter().find(|(_, a)| address_key(a) == key).map(|(p, _)| p.clone());
            CardLine { url: url.clone(), domain: address_domain(url), busy, place }
        })
        .collect()
}

/// The agendas « Lier à… » offers on a card (design §3.3, « From the
/// card »): those `owner_writes` would not refuse as yours or for lacking an
/// address (never your own writable agendas, never a mirror), each with
/// whether `card` names it already. By name.
pub fn attachable(agendas: &[crate::agendas::Agenda], addresses: &std::collections::BTreeMap<String, String>, card: &crate::contacts::Contact) -> Vec<(String, String, bool)> {
    use crate::contacts::address_key;
    let named: std::collections::BTreeSet<String> = card.busy_urls.iter().chain(&card.calendar_urls).map(|u| address_key(u)).collect();
    let mut out: Vec<(String, String, bool)> = agendas
        .iter()
        .filter(|a| a.events && !a.mirror && !(a.whose == crate::agendas::Whose::Yours && !a.read_only()))
        .filter_map(|a| {
            let address = addresses.get(&a.id).filter(|u| !u.trim().is_empty())?;
            Some((a.id.clone(), a.name.clone(), named.contains(&address_key(address))))
        })
        .collect();
    out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then_with(|| a.0.cmp(&b.0)));
    out
}

/// Whom the rules' act « Proposer des moments » counts for an event (design
/// §8): you, then the people its cards name (`objects::Item::contacts`,
/// their UIDs), a card one of your people names counted as that person,
/// each once, in order.
pub fn event_people(cards: &[String], persons: &crate::persons::Persons) -> Vec<Who> {
    let mut out = vec![Who::Me];
    for uid in cards.iter().map(|c| c.trim().trim_start_matches("sioul:contact/")).filter(|u| !u.is_empty()) {
        let who = persons.persons.iter().find(|p| p.cards.iter().any(|c| c == uid)).map_or_else(|| Who::Card(uid.to_string()), |p| Who::Person(p.id.clone()));
        if !out.contains(&who) {
            out.push(who);
        }
    }
    out
}

/// What « Proposer des moments » asks for an event from `start` to `end`
/// (design §8): its length (a quarter of an hour at least, a day at most),
/// from now to two weeks after the later of now and its start, near its own
/// weekday and time of day. Its own time is not kept: the act is asked
/// because that time no longer suits (a handover moved, « une autre fois »).
pub fn event_request(start: i64, end: i64, now: i64, zone: &TimeZone) -> Request {
    let minutes = u32::try_from(((end - start) / 60).clamp(15, 24 * 60)).unwrap_or(60);
    let near = jiff::Timestamp::from_second(start).ok().map(|t| t.to_zoned(zone.clone())).map(|z| (z.weekday().to_monday_zero_offset().unsigned_abs(), u16::try_from(i32::from(z.hour()) * 60 + i32::from(z.minute())).unwrap_or(0)));
    Request { window: (now, now.max(start) + 14 * 86_400), minutes, near, ..Request::default() }
}

/// The edges of every span given and of the window, in order.
fn cuts(people: &[Known], window: (i64, i64)) -> Vec<i64> {
    let mut cuts = vec![window.0, window.1];
    for known in people {
        cuts.extend(known.busy.iter().chain(&known.maybe).flat_map(|&(a, b)| [a, b]));
        cuts.extend(known.until());
    }
    cuts.retain(|c| *c >= window.0 && *c <= window.1);
    cuts.sort_unstable();
    cuts.dedup();
    cuts
}

fn covers(spans: &[(i64, i64)], from: i64, to: i64) -> bool {
    spans.iter().any(|&(a, b)| a < to && b > from)
}

/// Whether a stretch is sure for everyone: nobody perhaps busy, everyone
/// counted read, before every source's end.
fn sure_for(people: &[Known], from: i64, to: i64) -> bool {
    people.iter().all(|k| k.read() && !covers(&k.maybe, from, to) && k.until().is_none_or(|u| to <= u))
}

/// The window less everyone's busy time, in order: the time free for all
/// of `people` at once. A person not read takes nothing, and makes every
/// stretch unsure, as perhaps busy and past a source's end do. Empty with
/// nobody given? The whole window, sure.
pub fn free(people: &[Known], window: (i64, i64)) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for pair in cuts(people, window).windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if to <= from || people.iter().any(|k| covers(&k.busy, from, to)) {
            continue;
        }
        let sure = sure_for(people, from, to);
        match out.last_mut() {
            Some(last) if last.end == from && last.sure == sure => last.end = to,
            _ => out.push(Span { start: from, end: to, sure }),
        }
    }
    out
}

/// A stretch where some of the people counted are busy: who, by their
/// place in the list given (`busy`, then `maybe` for those perhaps busy).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Crowd {
    pub start: i64,
    pub end: i64,
    pub busy: Vec<usize>,
    pub maybe: Vec<usize>,
}

/// The window cut where anyone's time changes, each stretch saying who is
/// busy and who perhaps: what the planner draws (each person's busy time in
/// their colour, built up where several are busy) and what « Trouver un
/// moment… » falls back on when no time suits everyone (the least busy).
/// Stretches where nobody is busy nor perhaps busy are left out.
pub fn crowds(people: &[Known], window: (i64, i64)) -> Vec<Crowd> {
    let mut out: Vec<Crowd> = Vec::new();
    for pair in cuts(people, window).windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let busy: Vec<usize> = people.iter().enumerate().filter(|(_, k)| covers(&k.busy, from, to)).map(|(i, _)| i).collect();
        let maybe: Vec<usize> = people.iter().enumerate().filter(|(i, k)| !busy.contains(i) && covers(&k.maybe, from, to)).map(|(i, _)| i).collect();
        if to <= from || (busy.is_empty() && maybe.is_empty()) {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.end == from && last.busy == busy && last.maybe == maybe => last.end = to,
            _ => out.push(Crowd { start: from, end: to, busy, maybe }),
        }
    }
    out
}

/// The colours other people are drawn in, until one is chosen for them:
/// Okabe and Ito's eight colours for colour-blind readers (2008), black
/// left out, in an order that keeps neighbours far apart in hue and lightness.
pub const PALETTE: [&str; 7] = ["#0072b2", "#e69f00", "#009e73", "#cc79a7", "#56b4e9", "#d55e00", "#f0e442"];

/// The colour of the `n`th person ticked, when none was chosen for them.
pub fn colour_of(n: usize) -> &'static str {
    PALETTE[n % PALETTE.len()]
}

/// The first colour of the palette no one in `used` has ("#rrggbb", any
/// case): what a person gets the first time they are ticked, written then and
/// stable after (review 29 R29-6: a colour by order shifted when someone
/// gained an agenda). All used: the palette again, by how many there are.
pub fn free_colour(used: &[String]) -> &'static str {
    let taken = |c: &str| used.iter().any(|u| u.trim().eq_ignore_ascii_case(c));
    PALETTE.iter().copied().find(|c| !taken(c)).unwrap_or_else(|| colour_of(used.len()))
}

/// The colour after `current` in the palette that none of `others` has (a
/// person's swatch pressed); all taken: simply the next one.
pub fn next_colour(current: &str, others: &[String]) -> &'static str {
    let at = PALETTE.iter().position(|c| c.eq_ignore_ascii_case(current.trim()));
    let start = at.map_or(0, |i| i + 1);
    let taken = |c: &str| others.iter().any(|u| u.trim().eq_ignore_ascii_case(c));
    (0..PALETTE.len()).map(|k| PALETTE[(start + k) % PALETTE.len()]).find(|c| !taken(c) && Some(*c) != at.map(|i| PALETTE[i])).unwrap_or(PALETTE[start % PALETTE.len()])
}

/// "#rrggbb" read; none for anything else.
pub fn rgb(colour: &str) -> Option<(u8, u8, u8)> {
    let hex = colour.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some((part(0)?, part(2)?, part(4)?))
}

/// A stretch the Day and the Week draw over the hours (the amendment of 23
/// December 2026): who is busy then among the people ticked, by id
/// (`Who::id`), and who perhaps; the colour their colours make, so that
/// where several are busy at once it stands further from the page: on a dark
/// page added together (`colour`, brighter), on a light page multiplied
/// (`colour_light`, darker; review 29 R29-1: added up on a light page, the
/// busiest slots faded into the ground); its opacity, in percent, growing
/// with the share of the people ticked who are busy. Your own time is no
/// layer: your events are drawn in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Layer {
    pub start: i64,
    pub end: i64,
    pub busy: Vec<String>,
    pub maybe: Vec<String>,
    /// Among `maybe`, those whose time is not known then: never read, or
    /// past where their source stops (« Pas encore connu »; review 29 R29-2).
    pub unknown: Vec<String>,
    pub colour: String,
    pub colour_light: String,
    pub alpha: u8,
}

/// The pages' grounds the layers are drawn on (Theme.qml's `background`):
/// what `composite` is measured against.
pub const GROUND_DARK: (u8, u8, u8) = (0x1e, 0x1f, 0x1c);
pub const GROUND_LIGHT: (u8, u8, u8) = (0xf5, 0xf2, 0xec);

/// A layer's colour at `alpha` percent over `ground`, as the window draws it.
pub fn composite(colour: (u8, u8, u8), alpha: u8, ground: (u8, u8, u8)) -> (u8, u8, u8) {
    let a = f64::from(alpha.min(100)) / 100.0;
    let mix = |c: u8, g: u8| (f64::from(c) * a + f64::from(g) * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
    (mix(colour.0, ground.0), mix(colour.1, ground.1), mix(colour.2, ground.2))
}

/// How far a colour stands from the ground: the distance between them in
/// RGB, 0 the same, about 441 black on white.
pub fn distance(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let d = |x: u8, y: u8| f64::from(x) - f64::from(y);
    (d(a.0, b.0).powi(2) + d(a.1, b.1).powi(2) + d(a.2, b.2).powi(2)).sqrt()
}

/// The layers of `people` (never you: `Who::Me` is left out) in `window`,
/// each person in `colours` (by their place in `people`; `colour_of` where
/// none is given): a busy person's colour counts whole, a person perhaps
/// busy half (halfway to nothing: black on a dark page, white on a light
/// one). On a dark page the channels are added, each at most 255; on a light
/// page multiplied, each person darker. The opacity is 25 % + 55 % times the
/// share of the people ticked who are busy (a person perhaps busy counting
/// half), so that it never stops growing until everyone is.
///
/// Time that is not known is never drawn as free (review 29 R29-2): a
/// person never read is perhaps busy over the whole window, and anyone past
/// where their source stops being known (`Known::until`) from there on.
pub fn layers(people: &[Known], colours: &[String], window: (i64, i64)) -> Vec<Layer> {
    let others: Vec<(usize, &Known)> = people.iter().enumerate().filter(|(_, k)| k.who != Who::Me).collect();
    let unknown_from = |k: &Known| if k.read() { k.until().filter(|u| *u < window.1).map(|u| u.max(window.0)) } else { Some(window.0) };
    let known: Vec<Known> = others
        .iter()
        .map(|(_, k)| {
            let mut k = (*k).clone();
            if let Some(from) = unknown_from(&k) {
                k.busy = crate::busy::merged(k.busy.iter().map(|&(a, b)| (a, b.min(from))).filter(|(a, b)| a < b).collect(), window.0, window.1);
                let mut maybe = k.maybe.clone();
                maybe.push((from, window.1));
                k.maybe = crate::busy::merged(maybe, window.0, window.1);
            }
            k
        })
        .collect();
    let colour = |i: usize| -> (u8, u8, u8) {
        let at = others[i].0;
        colours.get(at).and_then(|c| rgb(c)).or_else(|| rgb(colour_of(at))).unwrap_or((128, 128, 128))
    };
    let ticked = known.len().max(1) as u32;
    let hex = |c: (u32, u32, u32)| format!("#{:02x}{:02x}{:02x}", c.0.min(255), c.1.min(255), c.2.min(255));
    crowds(&known, window)
        .into_iter()
        .map(|c| {
            let mut sum = (0u32, 0u32, 0u32);
            let mut product = (255u32, 255u32, 255u32);
            for (i, weight) in c.busy.iter().map(|i| (*i, 2u32)).chain(c.maybe.iter().map(|i| (*i, 1u32))) {
                let (r, g, b) = colour(i);
                sum = (sum.0 + u32::from(r) * weight / 2, sum.1 + u32::from(g) * weight / 2, sum.2 + u32::from(b) * weight / 2);
                // Perhaps busy: halfway to white before it darkens.
                let light = |v: u8| if weight == 2 { u32::from(v) } else { (u32::from(v) + 255) / 2 };
                product = (product.0 * light(r) / 255, product.1 * light(g) / 255, product.2 * light(b) / 255);
            }
            let halves = 2 * c.busy.len() as u32 + c.maybe.len() as u32;
            let alpha = (25 + 55 * halves / (2 * ticked)).min(80);
            Layer {
                start: c.start,
                end: c.end,
                busy: c.busy.iter().map(|i| known[*i].who.id()).collect(),
                maybe: c.maybe.iter().map(|i| known[*i].who.id()).collect(),
                unknown: c.maybe.iter().filter(|i| unknown_from(&known[**i]).is_some_and(|from| from <= c.start)).map(|i| known[*i].who.id()).collect(),
                colour: hex(sum),
                colour_light: hex(product),
                alpha: u8::try_from(alpha).unwrap_or(80),
            }
        })
        .collect()
}

/// `layers` cut to one day (`from`..`to`, its midnights): what overlaps it, its ends kept inside.
pub fn cut(layers: &[Layer], from: i64, to: i64) -> Vec<Layer> {
    layers.iter().filter(|l| l.end > from && l.start < to).map(|l| Layer { start: l.start.max(from), end: l.end.min(to), ..l.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::needs::Needs;
    use std::collections::BTreeMap;

    fn zone() -> TimeZone {
        TimeZone::UTC
    }

    /// 2026-12-14 (a Monday) at `h:m`, UTC.
    fn at(day: i8, h: i8, m: i8) -> i64 {
        jiff::civil::date(2026, 12, day).at(h, m, 0, 0).to_zoned(zone()).unwrap().timestamp().as_second()
    }

    fn day(d: i8) -> Date {
        jiff::civil::date(2026, 12, d)
    }

    fn event(agenda: &str, from: i64, to: i64) -> Occurrence {
        Occurrence { uid: format!("{agenda}-{from}"), agenda: agenda.into(), start: from, end: to, ..Occurrence::default() }
    }

    fn busy_at(known: &Known, t: i64) -> bool {
        known.busy.iter().any(|&(a, b)| a <= t && t < b)
    }

    fn needs() -> Needs {
        Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() }
    }

    fn settings() -> Settings {
        let for_you = crate::for_you::ForYou { id: "music".into(), from: "18:00".into(), to: "19:00".into(), ..crate::for_you::ForYou::default() };
        Settings::of_hours(&[], crate::areas::TaskAreas::usual()).with_needs(&needs(), BTreeMap::new()).with_for_you(&[for_you], &BTreeMap::new())
    }

    #[test]
    fn your_free_time_leaves_out_meals_naps_the_night_and_time_for_you() {
        let window = (at(15, 0, 0), at(16, 0, 0));
        let mine = mine(&settings(), &[], window, &zone(), day(14));
        // Lunch at 12:30 (made ready from 12:10), the nap at 14:00, the night from 22:00 (winding down), 18:00 for you.
        for t in [at(15, 12, 40), at(15, 14, 10), at(15, 23, 30), at(15, 3, 0), at(15, 18, 30)] {
            assert!(busy_at(&mine, t), "busy at {t}: {:?}", mine.busy);
        }
        for t in [at(15, 10, 0), at(15, 16, 0)] {
            assert!(!busy_at(&mine, t), "free at {t}: {:?}", mine.busy);
        }
        assert_eq!(mine.who, Who::Me);
    }

    #[test]
    fn your_event_holds_its_margins_and_a_pause() {
        let mut meeting = event("me/work", at(15, 10, 0), at(15, 11, 0));
        meeting.margins = crate::demands::Margins { before: 20, after: 10 };
        let settings = settings();
        let mine = mine(&settings, &[meeting], (at(15, 0, 0), at(16, 0, 0)), &zone(), day(14));
        let pause = i64::from(settings.pause) * 60;
        assert!(busy_at(&mine, at(15, 9, 40) - pause));
        assert!(busy_at(&mine, at(15, 11, 10) + pause - 1));
        assert!(!busy_at(&mine, at(15, 11, 10) + pause + 60));
    }

    #[test]
    fn a_plan_step_and_a_day_off_take_nothing() {
        let mut settings = settings();
        settings.closed.insert(day(15));
        // A task's own planned step is no event and no pin: nothing given, nothing taken.
        let mine = mine(&settings, &[], (at(15, 9, 0), at(15, 11, 0)), &zone(), day(14));
        assert!(mine.busy.is_empty(), "{:?}", mine.busy);
    }

    #[test]
    fn their_cancelled_or_free_event_takes_nothing() {
        let mut cancelled = event("a/sam", at(15, 9, 0), at(15, 10, 0));
        cancelled.cancelled = true;
        let mut free = event("a/sam", at(15, 11, 0), at(15, 12, 0));
        free.own_free = true;
        let sam = theirs(Who::Person("sam".into()), &[("a/sam".into(), Some(at(15, 8, 0)))], &[cancelled, free], (at(15, 0, 0), at(16, 0, 0)));
        assert!(sam.busy.is_empty() && sam.maybe.is_empty());
    }

    #[test]
    fn a_tentative_one_and_a_whole_day_that_says_nothing_are_maybe() {
        let mut tentative = event("a/sam", at(15, 9, 0), at(15, 10, 0));
        tentative.tentative = true;
        let mut birthday = event("a/sam", at(16, 0, 0), at(17, 0, 0));
        birthday.all_day = true;
        let mut away = event("a/sam", at(17, 0, 0), at(18, 0, 0));
        away.all_day = true;
        away.own_opaque = true;
        let sam = theirs(Who::Person("sam".into()), &[("a/sam".into(), Some(at(15, 8, 0)))], &[tentative, birthday, away], (at(15, 0, 0), at(19, 0, 0)));
        assert_eq!(sam.maybe, vec![(at(15, 9, 0), at(15, 10, 0)), (at(16, 0, 0), at(17, 0, 0))]);
        assert_eq!(sam.busy, vec![(at(17, 0, 0), at(18, 0, 0))]);
    }

    #[test]
    fn as_of_is_the_oldest_read_and_no_agenda_is_unread() {
        let sam = theirs(Who::Person("sam".into()), &[("a/one".into(), Some(200)), ("a/two".into(), Some(100)), ("a/three".into(), None)], &[], (0, 10));
        assert_eq!(sam.basis, Basis::Read { as_of: 100, until: None });
        assert_eq!(theirs(Who::Card("x".into()), &[], &[], (0, 10)).basis, Basis::Unread { why: Why::NoAgenda });
        assert_eq!(theirs(Who::Card("x".into()), &[("a/x".into(), None)], &[], (0, 10)).basis, Basis::Unread { why: Why::NeverRead });
    }

    #[test]
    fn only_their_own_agendas_events_count() {
        let sam = theirs(Who::Person("sam".into()), &[("a/sam".into(), Some(0))], &[event("a/alex", at(15, 9, 0), at(15, 10, 0))], (at(15, 0, 0), at(16, 0, 0)));
        assert!(sam.busy.is_empty());
    }

    #[test]
    fn two_people_s_busy_times_are_joined_and_the_rest_is_free() {
        let window = (at(15, 8, 0), at(15, 12, 0));
        let a = Known { who: Who::Me, busy: vec![(at(15, 9, 0), at(15, 10, 0))], maybe: vec![], basis: Basis::Read { as_of: i64::MAX, until: None } };
        let b = Known { who: Who::Person("sam".into()), busy: vec![(at(15, 9, 30), at(15, 10, 30))], maybe: vec![(at(15, 11, 0), at(15, 11, 30))], basis: Basis::Read { as_of: 0, until: None } };
        let spans = free(&[a, b], window);
        assert_eq!(
            spans,
            vec![
                Span { start: at(15, 8, 0), end: at(15, 9, 0), sure: true },
                Span { start: at(15, 10, 30), end: at(15, 11, 0), sure: true },
                Span { start: at(15, 11, 0), end: at(15, 11, 30), sure: false },
                Span { start: at(15, 11, 30), end: at(15, 12, 0), sure: true },
            ]
        );
    }

    #[test]
    fn someone_unread_takes_nothing_and_makes_it_unsure() {
        let window = (0, 100);
        let spans = free(&[Known::unread(Who::Person("sam".into()), Why::NeverRead)], window);
        assert_eq!(spans, vec![Span { start: 0, end: 100, sure: false }]);
    }

    #[test]
    fn past_a_source_s_end_nothing_is_sure() {
        let sam = Known { who: Who::Person("sam".into()), busy: vec![], maybe: vec![], basis: Basis::Read { as_of: 0, until: Some(60) } };
        assert_eq!(free(&[sam], (0, 100)), vec![Span { start: 0, end: 60, sure: true }, Span { start: 60, end: 100, sure: false }]);
    }

    #[test]
    fn crowds_say_who_is_busy_where_they_overlap() {
        let a = Known { who: Who::Person("a".into()), busy: vec![(0, 60)], maybe: vec![], basis: Basis::Read { as_of: 0, until: None } };
        let b = Known { who: Who::Person("b".into()), busy: vec![(30, 90)], maybe: vec![(90, 100)], basis: Basis::Read { as_of: 0, until: None } };
        assert_eq!(
            crowds(&[a, b], (0, 120)),
            vec![
                Crowd { start: 0, end: 30, busy: vec![0], maybe: vec![] },
                Crowd { start: 30, end: 60, busy: vec![0, 1], maybe: vec![] },
                Crowd { start: 60, end: 90, busy: vec![1], maybe: vec![] },
                Crowd { start: 90, end: 100, busy: vec![], maybe: vec![1] },
            ]
        );
    }

    fn agenda(id: &str, person_id: &str) -> crate::agendas::Agenda {
        crate::agendas::Agenda {
            id: id.into(),
            account: "a".into(),
            name: id.into(),
            colour: None,
            events: true,
            tasks: false,
            whose: if person_id.is_empty() { crate::agendas::Whose::Shared } else { crate::agendas::Whose::Partner },
            owner_from: if person_id.is_empty() { crate::agendas::OwnerFrom::Server } else { crate::agendas::OwnerFrom::Said },
            person: String::new(),
            person_id: person_id.into(),
            area: crate::areas::Area::PERSONAL,
            reaches: crate::agendas::Reaches::default(),
            access: crate::agendas::Access::Availability,
            server_read_only: true,
            parent: String::new(),
            parent_address: String::new(),
            parent_answers: crate::agendas::Answers::default(),
            parent_person: String::new(),
            standing: Default::default(),
            titles: false,
            in_plan: false,
            in_what_comes: true,
            care: false,
            said: crate::agendas::Said::default(),
            mirror: false,
            busy_time: crate::agendas::BusyTime::default(),
        }
    }

    #[test]
    fn owners_come_from_your_word_then_from_the_card_s_line() {
        let addresses: std::collections::BTreeMap<String, String> = [("a/sam".to_string(), "https://cloud.example.org/remote.php/dav/calendars/sam/busy/".to_string()), ("a/alex".to_string(), "https://cloud.example.org/alex".to_string()), ("a/mine".to_string(), "https://cloud.example.org/mine".to_string())].into();
        let sam_card = crate::contacts::Contact { uid: "c-sam".into(), busy_urls: vec!["webcal://Cloud.Example.org/remote.php/dav/calendars/sam/busy".into()], ..crate::contacts::Contact::default() };
        let lone_card = crate::contacts::Contact { uid: "c-lou".into(), calendar_urls: vec!["https://cloud.example.org/alex/".into()], ..crate::contacts::Contact::default() };
        let mirror_card = crate::contacts::Contact { uid: "c-me".into(), busy_urls: vec!["https://cloud.example.org/mine".into()], ..crate::contacts::Contact::default() };
        let mut persons = crate::persons::Persons::default();
        persons.persons.push(crate::persons::Person { id: "sam".into(), name: "Sam".into(), cards: vec!["c-sam".into()], ..crate::persons::Person::default() });
        let mirror = crate::agendas::Agenda { mirror: true, ..agenda("a/mine", "") };
        // a/alex names Sam in its settings, and a card's line says it is Lou's: your word wins.
        let agendas = [agenda("a/sam", ""), agenda("a/alex", "sam"), mirror, agenda("a/other", "sam")];
        let cards = [sam_card, lone_card, mirror_card];
        let owners = owners(&agendas, &addresses, &cards, &persons);
        assert_eq!(owners.get(&Who::Person("sam".into())), Some(&vec!["a/alex".to_string(), "a/other".to_string(), "a/sam".to_string()]));
        assert_eq!(owners.len(), 1, "a mirror is never anyone's: {owners:?}");
        // Said nothing: the card's line names it. Said a program's: nobody's.
        let unsaid = agenda("a/alex", "");
        let said = crate::agendas::Agenda { owner_from: crate::agendas::OwnerFrom::Said, ..unsaid.clone() };
        assert_eq!(super::owners(&[unsaid], &addresses, &cards, &persons).get(&Who::Card("c-lou".into())), Some(&vec!["a/alex".to_string()]));
        assert!(super::owners(&[said], &addresses, &cards, &persons).is_empty(), "made by a program, as you said");
    }

    /// Step 6, the card's side: each line once, its agenda here when one reads
    /// it, its domain alone otherwise; « Lier à… » never offers your own
    /// agendas or a mirror, and says which the card names already.
    #[test]
    fn a_card_s_lines_name_their_agendas_and_link_to_offers_only_others_agendas() {
        let addresses: BTreeMap<String, String> = [("a/sam".to_string(), "https://cloud.example.org/sam/busy/".to_string()), ("a/club".to_string(), "https://club.example.net/cal".to_string()), ("a/mine".to_string(), "https://cloud.example.org/mine".to_string())].into();
        let card = crate::contacts::Contact {
            uid: "c-sam".into(),
            busy_urls: vec!["webcal://Cloud.example.org/sam/busy".into(), "https://agenda.example.net/x".into()],
            calendar_urls: vec!["https://cloud.example.org/sam/busy".into()],
            ..crate::contacts::Contact::default()
        };
        let lines = card_lines(&card, &addresses);
        assert_eq!(lines.len(), 2, "one line per address, the busy one first: {lines:?}");
        assert_eq!((lines[0].busy, lines[0].place.as_deref(), lines[0].domain.as_str()), (true, Some("a/sam"), "cloud.example.org"));
        assert_eq!((lines[1].place.as_deref(), lines[1].domain.as_str()), (None, "agenda.example.net"), "no agenda here: its domain and « Lire »");
        let mine = crate::agendas::Agenda { whose: crate::agendas::Whose::Yours, access: crate::agendas::Access::Write, server_read_only: false, ..agenda("a/mine", "") };
        let mirror = crate::agendas::Agenda { mirror: true, ..agenda("a/mirror", "") };
        let offered = attachable(&[agenda("a/sam", ""), agenda("a/club", ""), agenda("a/local", ""), mine, mirror], &addresses, &card);
        assert_eq!(offered, vec![("a/club".to_string(), "a/club".to_string(), false), ("a/sam".to_string(), "a/sam".to_string(), true)], "without an address, yours or a mirror: not offered");
    }

    /// Step 10: the act counts you, then each card's person once (a card of
    /// one of your people is that person), and asks the event's length near
    /// its own weekday and time, from now to two weeks past its start.
    #[test]
    fn proposing_times_for_an_event_counts_its_people_near_its_own_time() {
        let mut persons = crate::persons::Persons::default();
        persons.persons.push(crate::persons::Person { id: "sam".into(), name: "Sam".into(), cards: vec!["c-sam".into(), "c-sam-work".into()], ..crate::persons::Person::default() });
        let people = event_people(&["c-sam".into(), "sioul:contact/c-lou".into(), "c-sam-work".into(), String::new()], &persons);
        assert_eq!(people, [Who::Me, Who::Person("sam".into()), Who::Card("c-lou".into())]);
        assert_eq!(event_people(&[], &persons), [Who::Me], "nobody else: you alone");
        // Tuesday 15 December 2026, 14:30–16:00, asked on Monday the 14th at noon.
        let request = event_request(at(15, 14, 30), at(15, 16, 0), at(14, 12, 0), &zone());
        assert_eq!((request.minutes, request.near, request.keep), (90, Some((1, 14 * 60 + 30)), None));
        assert_eq!(request.window, (at(14, 12, 0), at(15, 14, 30) + 14 * 86_400));
        assert_eq!(event_request(0, 60, 1000, &zone()).minutes, 15, "a quarter of an hour at least");
    }

    /// Review 29 R29-4 (as the owner corrected it): an agenda's address
    /// written into a card of a shared address book says who reads that book,
    /// in the change's own sentence; a book of the person's alone adds nothing.
    #[test]
    fn a_card_in_a_shared_book_says_who_reads_it() {
        let tr = crate::i18n::Translator::new("en");
        assert_eq!(audience_line(&tr, "Sam", &(false, vec![])), None, "the person's own book: nothing more said");
        let named = audience_line(&tr, "Sam", &(true, vec!["Lou".into(), "Kim".into()])).unwrap();
        assert!(named.contains("Sam") && named.contains("Lou, Kim"), "{named}");
        let unnamed = audience_line(&tr, "Sam", &(true, vec![])).unwrap();
        assert!(unnamed.contains(&tr.text("together-book-others", None)), "{unnamed}");
    }

    /// The amendment's test: two overlapping busy slots draw the sum of both
    /// colours, brighter than one; a time free for everyone draws nothing;
    /// you never draw a layer.
    #[test]
    fn overlapping_busy_slots_add_up_and_free_time_draws_nothing() {
        let read = Basis::Read { as_of: 0, until: None };
        let me = Known { who: Who::Me, busy: vec![(0, 100)], maybe: vec![], basis: Basis::Read { as_of: i64::MAX, until: None } };
        let sam = Known { who: Who::Person("sam".into()), busy: vec![(10, 40)], maybe: vec![], basis: read };
        let lou = Known { who: Who::Card("lou".into()), busy: vec![(30, 60)], maybe: vec![(60, 70)], basis: read };
        let colours = vec![String::new(), "#200000".to_string(), "#002000".to_string()];
        let drawn = layers(&[me, sam, lou], &colours, (0, 100));
        assert_eq!(drawn.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(), [(10, 30), (30, 40), (40, 60), (60, 70)], "nothing where everyone is free, nothing of yours");
        assert_eq!((drawn[0].colour.as_str(), drawn[2].colour.as_str()), ("#200000", "#002000"));
        assert_eq!(drawn[1].colour, "#202000", "the sum of both colours");
        assert!(drawn[1].alpha > drawn[0].alpha, "two busy shine more than one");
        assert_eq!(drawn[1].busy, ["person:sam", "card:lou"]);
        assert_eq!((drawn[3].maybe.clone(), drawn[3].colour.as_str()), (vec!["card:lou".to_string()], "#001000"), "perhaps busy: half its colour");
        assert!(drawn[3].alpha < drawn[0].alpha);
        // Many at once: each channel at most 255.
        let bright: Vec<Known> = (0..4).map(|n| Known { who: Who::Person(n.to_string()), busy: vec![(0, 10)], maybe: vec![], basis: read }).collect();
        let white = layers(&bright, &vec!["#ff8000".to_string(); 4], (0, 10));
        assert_eq!((white[0].colour.as_str(), white[0].alpha), ("#ffff00", 80));
        assert_eq!(cut(&drawn, 35, 65).iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(), [(35, 40), (40, 60), (60, 65)]);
        assert!(PALETTE.iter().all(|c| rgb(c).is_some()) && rgb("red").is_none());
    }

    /// Review 29, R29-1: on each theme's ground, a slot where more of the
    /// people ticked are busy stands further from the page, for one, two,
    /// three and four people (added on the dark page, multiplied on the light
    /// one, more opaque each time); Okabe and Ito's yellow alone still stands
    /// out on the light page.
    #[test]
    fn more_people_busy_stand_further_from_either_page() {
        let read = Basis::Read { as_of: 0, until: None };
        let people: Vec<Known> = (0..4).map(|i| Known { who: Who::Person(format!("p{i}")), busy: vec![(0, 10 * (4 - i))], maybe: vec![], basis: read }).collect();
        let drawn = layers(&people, &[], (0, 40));
        // In time order: four busy, then three, two, one.
        assert_eq!(drawn.iter().map(|l| l.busy.len()).collect::<Vec<_>>(), [4, 3, 2, 1]);
        for (ground, light) in [(GROUND_DARK, false), (GROUND_LIGHT, true)] {
            let far: Vec<f64> = drawn.iter().rev().map(|l| distance(composite(rgb(if light { &l.colour_light } else { &l.colour }).unwrap(), l.alpha, ground), ground)).collect();
            assert!(far.windows(2).all(|w| w[1] > w[0] + 20.0), "light {light}: one, two, three, four busy grow apart from the page: {far:?}");
        }
        assert!(drawn.windows(2).all(|w| w[0].alpha > w[1].alpha), "more busy, more opaque");
        // Yellow alone, among seven people ticked: still apart from the light page.
        let mut seven: Vec<Known> = (0..7).map(|i| Known { who: Who::Person(format!("p{i}")), busy: vec![], maybe: vec![], basis: read }).collect();
        seven[6].busy = vec![(0, 10)];
        let yellow = &layers(&seven, &[], (0, 10))[0];
        assert_eq!(yellow.colour_light, PALETTE[6]);
        let far = distance(composite(rgb(&yellow.colour_light).unwrap(), yellow.alpha, GROUND_LIGHT), GROUND_LIGHT);
        assert!(far > 40.0, "yellow alone on the light page: {far}");
    }

    /// Review 29 R29-11: two cards naming one address: a person's card wins,
    /// then the smaller UID, whatever order they were read in.
    #[test]
    fn two_cards_naming_one_address_give_it_the_same_owner_in_any_order() {
        let card = |uid: &str| crate::contacts::Contact { uid: uid.into(), busy_urls: vec!["https://cloud.example.org/x".into()], ..crate::contacts::Contact::default() };
        let addresses: BTreeMap<String, String> = [("a/x".to_string(), "https://cloud.example.org/x".to_string())].into();
        let none = crate::persons::Persons::default();
        let agendas = [agenda("a/x", "")];
        for cards in [vec![card("c-b"), card("c-a")], vec![card("c-a"), card("c-b")]] {
            assert_eq!(owners(&agendas, &addresses, &cards, &none).get(&Who::Card("c-a".into())), Some(&vec!["a/x".to_string()]));
        }
        let mut persons = crate::persons::Persons::default();
        persons.persons.push(crate::persons::Person { id: "sam".into(), cards: vec!["c-b".into()], ..crate::persons::Person::default() });
        assert!(owners(&agendas, &addresses, &[card("c-a"), card("c-b")], &persons).contains_key(&Who::Person("sam".into())), "a person's card first");
    }

    /// Review 29, R29-6: a person's first colour is the first the others do
    /// not have; a swatch pressed gives the next one nobody else has.
    #[test]
    fn a_colour_is_the_first_free_one_and_the_next_skips_the_others() {
        assert_eq!(free_colour(&[]), PALETTE[0]);
        assert_eq!(free_colour(&[PALETTE[0].to_uppercase(), PALETTE[2].into()]), PALETTE[1]);
        assert_eq!(next_colour(PALETTE[0], &[PALETTE[1].into()]), PALETTE[2], "another's colour skipped");
        assert_eq!(next_colour(PALETTE[6], &[]), PALETTE[0], "round again");
        assert_eq!(next_colour("#123456", &[]), PALETTE[0], "a colour of one's own: the palette from its start");
    }

    /// Review 29, R29-2: a person ticked but never read is drawn perhaps busy
    /// over the whole window, and a source that stops being known (« Pas
    /// encore connu ») from there on; never as free time.
    #[test]
    fn time_not_known_is_drawn_as_perhaps_never_as_free() {
        let unread = Known::unread(Who::Person("sam".into()), Why::NeverRead);
        let drawn = layers(&[unread], &[], (0, 100));
        assert_eq!(drawn.len(), 1);
        assert_eq!((drawn[0].start, drawn[0].end, drawn[0].maybe.clone(), drawn[0].unknown.clone()), (0, 100, vec!["person:sam".to_string()], vec!["person:sam".to_string()]));
        let until = Known { who: Who::Card("lou".into()), busy: vec![(10, 20), (55, 70)], maybe: vec![], basis: Basis::Read { as_of: 0, until: Some(60) } };
        let drawn = layers(&[until], &[], (0, 100));
        assert_eq!(drawn.iter().map(|l| (l.start, l.end, l.busy.len(), l.maybe.len(), l.unknown.len())).collect::<Vec<_>>(), [(10, 20, 1, 0, 0), (55, 60, 1, 0, 0), (60, 100, 0, 1, 1)], "busy until the source stops, not known after");
    }

    /// Step 6: tying an agenda to a card writes its line there and takes it
    /// out of the card that named it before; your own agenda, an agenda with
    /// no address, a card unknown are refused with nothing to write.
    #[test]
    fn an_agenda_is_tied_to_one_card_at_a_time() {
        let dir = std::env::temp_dir().join(format!("sioul-together-owner-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let address = "https://cloud.example.org/sam/busy/";
        let write = |name: &str, extra: &str| {
            let path = dir.join(format!("{name}.vcf"));
            std::fs::write(&path, format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{name}\r\nFN:{name}\r\n{extra}END:VCARD\r\n")).unwrap();
            let card = crate::contacts::contact(&crate::lines::unfold(&std::fs::read_to_string(&path).unwrap()), &path, &crate::vdir::Collection { kind: crate::vdir::Kind::Contacts, account: "a".into(), id: "b".into(), dir: dir.clone(), name: "Book".into(), color: None, read_only: false, components: vec![] });
            card
        };
        let old = write("old", &format!("FBURL:{address}\r\n"));
        let sam = write("sam", "");
        let theirs = agenda("a/sam", "");
        let writes = owner_writes(&theirs, Some(address), &[old.clone(), sam.clone()], Some("sam")).unwrap();
        assert_eq!(writes.len(), 2, "the old card's line out, the new one's in");
        assert!(!writes.iter().find(|(p, _)| p.ends_with("old.vcf")).unwrap().1.contains("FBURL"));
        assert!(writes.iter().find(|(p, _)| p.ends_with("sam.vcf")).unwrap().1.contains(&format!("FBURL:{address}")), "read for its availability: FBURL");
        assert_eq!(owner_writes(&theirs, Some(address), &[old.clone()], Some("old")).unwrap(), Vec::new(), "it holds already");
        let mine = crate::agendas::Agenda { whose: crate::agendas::Whose::Yours, access: crate::agendas::Access::Write, ..agenda("a/mine", "") };
        assert_eq!(owner_writes(&mine, Some(address), &[sam.clone()], Some("sam")), Err(OwnerRefused::Yours));
        assert_eq!(owner_writes(&theirs, None, &[sam.clone()], Some("sam")), Err(OwnerRefused::NoAddress));
        assert_eq!(owner_writes(&theirs, Some(address), &[sam], Some("nobody")), Err(OwnerRefused::NoCard));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One choice, one change: Sioul's words and the card's line agree; a card
    /// that cannot say it is left, the words alone deciding; a card's line
    /// names an unsaid agenda once, and never over a word.
    #[test]
    fn an_owner_chosen_says_the_words_and_the_card_s_line_together() {
        use crate::agendas::{Agenda, Owner, OwnerFrom, Whose};
        let dir = std::env::temp_dir().join(format!("sioul-owner-change-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let card = |uid: &str| {
            let path = dir.join(format!("{uid}.vcf"));
            let text = format!("BEGIN:VCARD\r\nVERSION:4.0\r\nUID:{uid}\r\nFN:{uid}\r\nEND:VCARD\r\n");
            std::fs::write(&path, text).unwrap();
            crate::contacts::Contact { uid: uid.into(), name: uid.into(), key: path.display().to_string(), ..crate::contacts::Contact::default() }
        };
        let contacts = [card("c-sam"), card("c-lou")];
        let mut persons = crate::persons::Persons::default();
        persons.persons.push(crate::persons::Person { id: "sam".into(), name: "Sam".into(), relation: "partner".into(), cards: vec!["c-sam".into()], ..Default::default() });
        let address = "https://cloud.example.org/x/";
        let theirs = agenda("a/x", "");
        let change = |chosen: &str| owner_change(&theirs, Some(address), &contacts, &persons, chosen);
        // Your own card, tied to you in the household: yours, not someone named like you.
        // As the file says it; the line that card holds stays there.
        let household: crate::persons::Persons = toml::from_str("format = 3\n[me]\nname = \"Jane\"\ncards = [\"c-sam\"]\n").unwrap();
        let mut named = contacts.clone();
        named[0].calendar_urls = vec![address.to_string()];
        let yours = owner_change(&theirs, Some(address), &named, &household, "sioul:contact/c-sam").unwrap();
        assert_eq!((yours.owner, yours.writes, yours.left), (Owner::Me, Vec::new(), None));
        for chosen in ["sioul:contact/c-sam", "sioul:person/sam"] {
            let change = change(chosen).unwrap();
            assert_eq!(change.owner, Owner::Person("sam".into()), "a card one of your people names is that person");
            assert!(change.writes.len() == 1 && change.writes[0].0.ends_with("c-sam.vcf") && change.writes[0].1.contains(address), "{:?}", change.writes);
        }
        let lou = change("sioul:contact/c-lou").unwrap();
        assert_eq!((lou.owner, lou.writes.len(), lou.left), (Owner::Contact("c-lou".into()), 1, None));
        // One of your own writable agendas becomes theirs: the line follows the choice, not what it was.
        let mine = Agenda { whose: Whose::Yours, server_read_only: false, access: crate::agendas::Access::Write, ..theirs.clone() };
        assert_eq!(owner_change(&mine, Some(address), &contacts, &persons, "sioul:person/sam").unwrap().writes.len(), 1);
        // No address to write: the words alone.
        let here = owner_change(&theirs, None, &contacts, &persons, "sioul:person/sam").unwrap();
        assert_eq!((here.writes.len(), here.left), (0, Some(OwnerRefused::NoAddress)));
        // Yours again: the line is taken out of the card that has it.
        let (path, text) = change("sioul:person/sam").unwrap().writes.remove(0);
        std::fs::write(&path, text).unwrap();
        let tied = [crate::contacts::Contact { busy_urls: vec![address.into()], ..contacts[0].clone() }, contacts[1].clone()];
        for (chosen, owner) in [("me", Owner::Me), ("program", Owner::Program), ("", Owner::Unsaid)] {
            let change = owner_change(&theirs, Some(address), &tied, &persons, chosen).unwrap();
            assert_eq!(change.owner, owner);
            assert!(change.writes.len() == 1 && !change.writes[0].1.contains(address), "{chosen}: no card says otherwise");
        }
        assert_eq!(owner_change(&Agenda { mirror: true, ..theirs.clone() }, Some(address), &contacts, &persons, "me").unwrap_err(), OwnerRefused::Yours);
        assert_eq!(change("sioul:person/nobody").unwrap_err(), OwnerRefused::NoCard);
        // A line written before: its agenda found once, while nobody said whose it is.
        let addresses: std::collections::BTreeMap<String, String> = [("a/x".to_string(), address.to_string())].into();
        let found = |agenda: Agenda, done: &[&str]| owners_said_by_cards(&[agenda], &addresses, &tied, &persons, &done.iter().map(|d| d.to_string()).collect());
        assert_eq!(found(theirs.clone(), &[]), [("a/x".to_string(), "sioul:contact/c-sam".to_string())]);
        assert!(found(theirs.clone(), &["a/x"]).is_empty(), "given once: an Undo stays");
        assert!(found(Agenda { owner_from: OwnerFrom::Said, ..theirs.clone() }, &[]).is_empty(), "never over a word");
        assert!(found(mine, &[]).is_empty(), "never your own");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn read(who: Who, busy: Vec<(i64, i64)>) -> Known {
        Known { who, busy, maybe: vec![], basis: Basis::Read { as_of: 0, until: None } }
    }

    fn ask(window: (i64, i64), minutes: u32) -> Request {
        Request { window, minutes, ..Request::default() }
    }

    /// Review 29 R29-17: the time agreed still fits once its own event (with
    /// its margins and pause) is left out by UID; counted, it never fits.
    #[test]
    fn the_time_agreed_is_kept_once_its_event_is_left_out() {
        let agreed = Occurrence { uid: "agreed".into(), agenda: "mine".into(), start: at(15, 15, 0), end: at(15, 16, 0), ..Occurrence::default() };
        let events = vec![agreed.clone()];
        let request = Request { keep: Some((agreed.start, agreed.end)), ignore: vec!["agreed".into()], ..ask((at(15, 9, 0), at(15, 18, 0)), 60) };
        let counted = mine(&settings(), &events, request.window, &zone(), day(14));
        assert!(!find(&request, &[counted], &[], at(14, 12, 0), &zone()).kept, "its own event counted: never kept");
        let left = mine(&settings(), &leaving_out(events, &request.ignore), request.window, &zone(), day(14));
        assert!(find(&request, &[left], &[], at(14, 12, 0), &zone()).kept, "left out: the time agreed still fits");
    }

    /// Review 29 R29-8: a time unsure because of one person names that person
    /// alone; another, read and free, is not in doubt.
    #[test]
    fn a_time_s_doubt_names_only_whom_it_rests_on() {
        let sam = read(Who::Person("sam".into()), vec![]);
        let lou = Known::unread(Who::Card("lou".into()), Why::NeverRead);
        let found = find(&ask((at(15, 9, 0), at(15, 12, 0)), 60), &[sam, lou], &[], at(14, 12, 0), &zone());
        assert!(!found.times.is_empty() && found.times.iter().all(|t| !t.sure && t.unsure_for == ["card:lou"]), "{found:?}");
    }

    /// Step 7: never inside a meal or the night; with a window that leaves
    /// nothing else, none fits everyone: the fewest busy offered, named, and a wider window.
    #[test]
    fn find_never_takes_a_meal_or_the_night_and_says_who_cannot_come() {
        let mine = mine(&settings(), &[], (at(15, 0, 0), at(16, 0, 0)), &zone(), day(14));
        let sam = read(Who::Person("sam".into()), vec![(at(15, 9, 0), at(15, 12, 0))]);
        let now = at(14, 12, 0);
        // 12:00–13:30: lunch from 12:10.
        let found = find(&ask((at(15, 12, 0), at(15, 13, 30)), 60), &[mine.clone(), sam.clone()], &[], now, &zone());
        assert!(found.times.is_empty() || found.times.iter().all(|t| !busy_at(&mine, t.start)), "{found:?}");
        // Sam busy all of 9:00–12:00, Lou until 10:30: no time suits everyone there; the fewest
        // busy offered, Sam named; with Sam alone, nothing to offer but a wider window.
        let lou = read(Who::Card("lou".into()), vec![(at(15, 9, 0), at(15, 10, 30))]);
        let found = find(&ask((at(15, 9, 0), at(15, 12, 0)), 60), &[mine.clone(), sam.clone(), lou], &[], now, &zone());
        assert!(!found.times.is_empty() && found.times.iter().all(|t| t.cannot == ["person:sam"]), "{found:?}");
        assert_eq!(found.wider, Some((at(15, 9, 0), at(15, 18, 0))));
        let alone = find(&ask((at(15, 9, 0), at(15, 12, 0)), 60), &[mine, sam], &[], now, &zone());
        assert!(alone.times.is_empty() && alone.wider.is_some(), "{alone:?}");
    }

    #[test]
    fn before_and_after_are_kept_free_for_you_alone() {
        let me = read(Who::Me, vec![(at(15, 9, 0), at(15, 10, 0))]);
        let sam = read(Who::Person("sam".into()), vec![(at(15, 11, 0), at(15, 12, 0))]);
        let request = Request { before: 30, after: 0, ..ask((at(15, 10, 0), at(15, 11, 0)), 30) };
        let found = find(&request, &[me, sam], &[], at(14, 0, 0), &zone());
        assert!(found.times.iter().all(|t| t.start >= at(15, 10, 30)), "your getting ready after your 9:00: {found:?}");
        assert!(found.times.iter().any(|t| t.end == at(15, 11, 0)), "Sam's 11:00 is theirs: up to it is fine");
    }

    #[test]
    fn three_times_differ_and_near_comes_first() {
        let me = read(Who::Me, vec![(at(15, 10, 0), at(15, 11, 0)), (at(15, 13, 0), at(15, 14, 0))]);
        let found = find(&ask((at(15, 8, 0), at(15, 16, 0)), 60), &[me.clone()], &[], at(14, 0, 0), &zone());
        assert_eq!(found.times.len(), 3);
        let starts: Vec<i64> = found.times.iter().map(|t| t.start).collect();
        assert_eq!(starts, [at(15, 8, 0), at(15, 11, 0), at(15, 14, 0)], "one per free stretch, the earliest first");
        // 14 December 2026 is a Monday: the 15th a Tuesday (1), 14:30 agreed last time.
        let near = Request { near: Some((1, 14 * 60 + 30)), ..ask((at(15, 8, 0), at(15, 16, 0)), 60) };
        assert_eq!(find(&near, &[me], &[], at(14, 0, 0), &zone()).times[0].start, at(15, 14, 30));
    }

    #[test]
    fn a_personal_thing_goes_outside_work_first_and_is_marked_inside() {
        let me = read(Who::Me, vec![]);
        let work = vec![(at(15, 9, 0), at(15, 17, 0))];
        let found = find(&ask((at(15, 8, 0), at(15, 18, 0)), 60), &[me.clone()], &work, at(14, 0, 0), &zone());
        assert!(!found.times[0].in_work_hours && found.times.iter().filter(|t| !t.in_work_hours).count() >= 2, "{found:?}");
        let inside = find(&ask((at(15, 9, 0), at(15, 17, 0)), 60), &[me.clone()], &work, at(14, 0, 0), &zone());
        assert!(inside.times.iter().all(|t| t.in_work_hours));
        let work_thing = find(&Request { work: true, ..ask((at(15, 8, 0), at(15, 18, 0)), 60) }, &[me], &work, at(14, 0, 0), &zone());
        assert!(work_thing.times[0].in_work_hours);
    }

    #[test]
    fn a_time_agreed_that_still_fits_is_kept_and_never_counted_against_itself() {
        let agreed = (at(15, 10, 0), at(15, 10, 15));
        // Their own copy of the handover is in their agenda: left out by its UID before anyone's
        // time is read (`Request::ignore`, `leaving_out`; review 29 R29-17), it never counts against itself.
        let sam = read(Who::Person("sam".into()), vec![]);
        let me = read(Who::Me, vec![]);
        let request = Request { keep: Some(agreed), ..ask((at(15, 8, 0), at(15, 18, 0)), 15) };
        assert!(find(&request, &[me.clone(), sam.clone()], &[], at(14, 0, 0), &zone()).kept);
        let busy_me = read(Who::Me, vec![(at(15, 10, 0), at(15, 11, 0))]);
        let moved = find(&Request { keep: Some(agreed), ..request.clone() }, &[busy_me, sam], &[], at(14, 0, 0), &zone());
        assert!(!moved.kept && !moved.times.is_empty());
    }

    #[test]
    fn someone_unread_leaves_your_times_unsure_and_named() {
        let me = read(Who::Me, vec![]);
        let found = find(&ask((at(15, 8, 0), at(15, 12, 0)), 60), &[me, Known::unread(Who::Card("lou".into()), Why::NeverRead)], &[], at(14, 0, 0), &zone());
        assert!(!found.times.is_empty() && found.times.iter().all(|t| !t.sure));
        assert_eq!(found.rests_on, [(Who::Card("lou".into()), Basis::Unread { why: Why::NeverRead })]);
        // Never in the past, and two hours ahead with someone else.
        let soon = find(&ask((at(15, 8, 0), at(15, 12, 0)), 60), &[read(Who::Me, vec![]), read(Who::Person("sam".into()), vec![])], &[], at(15, 8, 0), &zone());
        assert!(soon.times.iter().all(|t| t.start >= at(15, 10, 0)), "{soon:?}");
    }

    #[test]
    fn who_reads_back_its_ids_and_agents_addresses() {
        for who in [Who::Me, Who::Person("sam".into()), Who::Card("UID-1".into())] {
            assert_eq!(Who::parse(&who.id()), Some(who.clone()));
        }
        assert_eq!(Who::parse("sioul:person/sam"), Some(Who::Person("sam".into())));
        assert_eq!(Who::parse("sioul:contact/U"), Some(Who::Card("U".into())));
        assert_eq!(Who::parse("person:"), None);
        assert_eq!(Who::parse("nobody"), None);
    }
}
