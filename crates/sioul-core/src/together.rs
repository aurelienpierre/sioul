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
    /// "person:<id>", "card:<UID>".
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
/// theirs, as it always was. Where the two name different owners the card's
/// line wins: it is the newer word. Your own mirrors are never anyone's: they
/// are made from your own events. Each owner's agendas by place, in order.
pub fn owners(agendas: &[crate::agendas::Agenda], addresses: &std::collections::BTreeMap<String, String>, contacts: &[crate::contacts::Contact], persons: &crate::persons::Persons) -> std::collections::BTreeMap<Who, Vec<String>> {
    use crate::contacts::address_key;
    let mut by_address: std::collections::BTreeMap<String, Who> = std::collections::BTreeMap::new();
    for card in contacts.iter().filter(|c| !c.uid.is_empty()) {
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
        if let Some(who) = by_card.or(by_settings) {
            out.entry(who).or_default().push(agenda.id.clone());
        }
    }
    for places in out.values_mut() {
        places.sort();
        places.dedup();
    }
    out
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
    if agenda.mirror || (agenda.whose == crate::agendas::Whose::Yours && !agenda.read_only()) {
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
        let (path, text) = writable(card)?;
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
/// (`Who::id`), and who perhaps; the colour their colours make added
/// together, so that where several are busy at once it shines more; its
/// opacity, in percent, growing with how many are busy. Your own time is no
/// layer: your events are drawn in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Layer {
    pub start: i64,
    pub end: i64,
    pub busy: Vec<String>,
    pub maybe: Vec<String>,
    pub colour: String,
    pub alpha: u8,
}

/// The layers of `people` (never you: `Who::Me` is left out) in `window`,
/// each person in `colours` (by their place in `people`; `colour_of` where
/// none is given): a busy person's colour counts whole, a person perhaps
/// busy half; the channels added, each at most 255.
pub fn layers(people: &[Known], colours: &[String], window: (i64, i64)) -> Vec<Layer> {
    let others: Vec<(usize, &Known)> = people.iter().enumerate().filter(|(_, k)| k.who != Who::Me).collect();
    let known: Vec<Known> = others.iter().map(|(_, k)| (*k).clone()).collect();
    let colour = |i: usize| -> (u8, u8, u8) {
        let at = others[i].0;
        colours.get(at).and_then(|c| rgb(c)).or_else(|| rgb(colour_of(at))).unwrap_or((128, 128, 128))
    };
    crowds(&known, window)
        .into_iter()
        .map(|c| {
            let mut sum = (0u32, 0u32, 0u32);
            for (i, weight) in c.busy.iter().map(|i| (*i, 2u32)).chain(c.maybe.iter().map(|i| (*i, 1u32))) {
                let (r, g, b) = colour(i);
                sum = (sum.0 + u32::from(r) * weight / 2, sum.1 + u32::from(g) * weight / 2, sum.2 + u32::from(b) * weight / 2);
            }
            let clamp = |v: u32| v.min(255);
            let alpha = (20 + 20 * c.busy.len() + 8 * c.maybe.len()).min(80);
            Layer {
                start: c.start,
                end: c.end,
                busy: c.busy.iter().map(|i| known[*i].who.id()).collect(),
                maybe: c.maybe.iter().map(|i| known[*i].who.id()).collect(),
                colour: format!("#{:02x}{:02x}{:02x}", clamp(sum.0), clamp(sum.1), clamp(sum.2)),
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
            said: crate::agendas::Said::default(),
            mirror: false,
            busy_time: crate::agendas::BusyTime::default(),
        }
    }

    #[test]
    fn owners_come_from_the_card_s_line_then_the_settings_and_the_card_wins() {
        let addresses: std::collections::BTreeMap<String, String> = [("a/sam".to_string(), "https://cloud.example.org/remote.php/dav/calendars/sam/busy/".to_string()), ("a/alex".to_string(), "https://cloud.example.org/alex".to_string()), ("a/mine".to_string(), "https://cloud.example.org/mine".to_string())].into();
        let sam_card = crate::contacts::Contact { uid: "c-sam".into(), busy_urls: vec!["webcal://Cloud.Example.org/remote.php/dav/calendars/sam/busy".into()], ..crate::contacts::Contact::default() };
        let lone_card = crate::contacts::Contact { uid: "c-lou".into(), calendar_urls: vec!["https://cloud.example.org/alex/".into()], ..crate::contacts::Contact::default() };
        let mirror_card = crate::contacts::Contact { uid: "c-me".into(), busy_urls: vec!["https://cloud.example.org/mine".into()], ..crate::contacts::Contact::default() };
        let mut persons = crate::persons::Persons::default();
        persons.persons.push(crate::persons::Person { id: "sam".into(), name: "Sam".into(), cards: vec!["c-sam".into()], ..crate::persons::Person::default() });
        let mirror = crate::agendas::Agenda { mirror: true, ..agenda("a/mine", "") };
        // a/alex names Sam in its settings, but a card's line says it is Lou's: the card wins.
        let agendas = [agenda("a/sam", ""), agenda("a/alex", "sam"), mirror, agenda("a/other", "sam")];
        let owners = owners(&agendas, &addresses, &[sam_card, lone_card, mirror_card], &persons);
        assert_eq!(owners.get(&Who::Person("sam".into())), Some(&vec!["a/other".to_string(), "a/sam".to_string()]));
        assert_eq!(owners.get(&Who::Card("c-lou".into())), Some(&vec!["a/alex".to_string()]));
        assert_eq!(owners.len(), 2, "a mirror is never anyone's: {owners:?}");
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
