// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Calendars: events from iCalendar files (RFC 5545), one event and its
//! exceptions per file as CalDAV keeps them (RFC 4791 §4.1).
//!
//! What comes is computed for a stretch of days: repeating events are
//! expanded (RRULE, RDATE, EXDATE and changed occurrences, calcard's
//! `expand_dates`), each in its own time zone, then shown in yours. Nothing is
//! "late" or "overdue": the past is simply not shown (docs/client.md, rule 9).
//!
//! Events are changed line by line (`lines`): what Sioul does not edit (alarms,
//! guests, another application's fields) is kept exactly. An event written
//! from the form, one-off or repeating, keeps its local time across the
//! change of hour with its time zone, written out in a VTIMEZONE
//! (`time_lines`); one moved or answered keeps its own form (`written_like`).

use crate::lines;
use crate::vdir::{self, Collection, Kind};
use calcard::icalendar::dates::TimeOrDelta;
use calcard::icalendar::{ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarParameterName, ICalendarParameterValue, ICalendarParticipationStatus, ICalendarProperty, ICalendarValue};
use calcard::{Entry, Parser};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Occurrences of a repeating event looked at, at most, per file: a safety
/// net. Expansion starts just before the stretch asked for (`from_window`),
/// so an event repeating every hour for years still reaches today.
const EXPANSION_LIMIT: usize = 20_000;

/// Occurrences looked at to find an event's first one still there: occurrences
/// left out (EXDATE) count against the limit, so one would find none when the
/// first was removed, and the event could no longer be opened.
const FIRST_LOOKED_AT: usize = 100;

/// One occurrence of an event, as the agenda shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Occurrence {
    /// The file, to open and change the event.
    pub key: String,
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub notes: String,
    /// Its categories (`CATEGORIES`), as written, each once without case: what
    /// its card and the agenda's rows show with their looks (docs/looks.md).
    /// None for a busy time of an agenda shared for its availability only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// Unix seconds; an all-day event starts at midnight where you are.
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub recurring: bool,
    pub calendar: String,
    pub color: Option<String>,
    pub cancelled: bool,
    pub tentative: bool,
    /// TRANSP:TRANSPARENT: shown as any event, but holds no time (a reminder
    /// of a holiday, "working from home"): the plan lays tasks over it (`holds_time`).
    pub transparent: bool,
    /// Its own file says TRANSP:TRANSPARENT, whatever its agenda says
    /// (`transparent` adds the agenda's mark: an agenda that does not count
    /// as your busy time), and it is your own word: an extension's event
    /// carries the agenda's switch in its TRANSP, written by the door, so it
    /// is never one (review R2). Sioul's usual reminder reads this one alone
    /// for an agenda of yours (`reminders::usual_minutes`, 26 November 2026:
    /// busy time and reminding are two things).
    #[serde(skip)]
    pub own_free: bool,
    /// Its agenda is yours by ownership (`agendas::Marks::authored`, review
    /// R1): only then does an agenda switched off for busy time keep Sioul's
    /// usual reminder. False when unknown: the agenda's mark then counts.
    #[serde(skip)]
    pub authored: bool,
    /// Its agenda names the people you care for (`agendas::Said::care`):
    /// outside Sioul's window, `outside` says it.
    #[serde(skip)]
    pub care: bool,
    /// You declined it: the guest that is you (one of your accounts' addresses)
    /// answered PARTSTAT=DECLINED (`occurrences`, `mark_declined`). Shown as
    /// before; holds no time (`holds_time`).
    pub declined: bool,
    pub organizer: String,
    pub attendees: Vec<Attendee>,
    pub read_only: bool,
    /// Its alarms (VALARM), in seconds from its start: -900 for a quarter of an hour before.
    pub alarms: Vec<i64>,
    /// Minutes kept before and after it: getting there and back (`demands`).
    pub margins: crate::demands::Margins,
    /// What it costs and gives back, rated 0 to 10 (`demands`).
    pub demands: crate::demands::Demands,
    /// The task it is the time block of (`X-SIOUL-TASK`, `blocks`), by UID; "" for an event of its own.
    pub task: String,
    /// A meeting with others (`meeting_with_others`, the whole file read once):
    /// never moved, deleted, nor changed but for Sioul's own lines
    /// (`may_change`); what every view offers follows it.
    pub with_others: bool,
    /// A meeting with others that you organize (`organized_meeting`): moved,
    /// changed and taken out through the organizer's door alone, by your own
    /// act in the window, which says first that it tells every guest.
    pub organized: bool,
    /// Who is you among its guests, when not all your addresses
    /// (`mark_answers`): on a meeting you organize, its organizer's address
    /// alone (another address of yours invited is a guest whose answer is
    /// theirs); on a guest's copy kept by another of your addresses
    /// (`guest_copy`), that calendar's addresses. Empty: all of yours.
    #[serde(skip)]
    pub answering_as: Vec<String>,
    /// That task's list, by name, once it is known here (`mark_tasks`): what
    /// every agenda says of it, the window's, the phone's and the home card.
    pub list: String,
    /// The turn of a repeating task that block pins (`X-SIOUL-TURN`): "2026-10-09"; "" otherwise.
    pub turn: String,
    /// Its reminder before, as it says it (`reminders::REMIND`): "" as usual,
    /// "NONE", "15"; a changed occurrence's own, else its series'.
    pub remind: String,
    /// That reminder rings (`HOW=RING` on its line: « Sonner »).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub remind_rings: bool,
    /// Its further reminders set by hand (`ownremind::ALSO_REMIND`); a
    /// changed occurrence's own, else its series'.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<crate::ownremind::Own>,
    /// What there is to pay for it (« À payer », `pay`): a changed occurrence's
    /// own, else its series'; the person's own file's, over both.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub to_pay: Vec<crate::pay::Pay>,
    /// Which time of its series it is (`Turn::rid`), for a repeating event alone; "" otherwise.
    #[serde(skip)]
    pub rid: String,
    /// A leg's anchor to its appointment (`anchors`), read with its file; none for any other event.
    #[serde(skip)]
    pub anchor: Option<crate::anchors::Anchor>,
    /// Its place's pointer beside its words (`place_of`: a card's address, the person's own
    /// place), read with its file; none for words alone and for an availability's band. What
    /// keeps a card's words from agents when the card is kept from them (review 36 R36-2).
    #[serde(skip)]
    pub place: Option<crate::location::Place>,
    /// Where it is, its own `GEO`: what the plan counts the way there from (`itinerary`).
    #[serde(skip)]
    pub point: Option<crate::itinerary::Point>,
    /// A leg whose appointment was read with it (`anchors::mark`): that appointment's UID.
    #[serde(skip)]
    pub leg_of: String,
    /// An appointment one of whose legs was moved with it, its timetable not checked (`anchors::mark`).
    #[serde(skip)]
    pub legs_doubt: bool,
    /// Its own clock when it is not the time zone Sioul shows (`clock_of_text`):
    /// "UTC", "America/New_York"; "" otherwise, and for a whole day. Said beside
    /// your time: "14:00 here · 15:00 Paris".
    pub clock: String,
    /// Its agenda's place, "account/id" (`agendas`): what the filter and the
    /// matrix of overlaps name it by; "" when read without its calendar.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub agenda: String,
    /// Its agenda is someone else's (`agendas::Whose`): shown, warned of as
    /// the matrix says, never holding your time (`holds_time`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub theirs: bool,
    /// Its agenda is not yours (a child's, or one shared with you) and you
    /// said it counts as your busy time (`agendas::BusyTime`): it holds your
    /// time as one of yours does (`holds_time`, `busy::own_event`, your
    /// availability). Never another person's own (a partner's).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub counted: bool,
    /// Its agenda gives its availability only: its title is the agenda's
    /// name, without place, notes, guests or alarms, whatever its file says
    /// (`file_occurrences_as`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub busy: bool,
    /// Its agenda is for work alone: it follows the work hours, its
    /// reminders waiting while work rests (`reminders`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub work: bool,
    /// Its agenda is personal and kept out of your work hours (`agendas::Reach::OutsideWork`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub outside_work: bool,
    /// Its agenda is a child's (`agendas::Whose::Child`): its holder takes
    /// its reminders, through their stand-in (`holders`), never it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub child: bool,
    /// Its agenda is another person's own: a partner's, another parent's
    /// (`agendas::Whose::another_person`). It tells you nothing
    /// (`reminders`) and is never your present moment nor your day, but an
    /// invitation in it you accepted (`another_persons`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub other_person: bool,
    /// A stand-in: the UID of the child's event it stands for (`holders::stands_for`); "" otherwise.
    #[serde(skip)]
    pub stands_for: String,
    /// You are among its guests (one of your accounts' addresses, `mark_answers`):
    /// an invitation, which needs you once you accept it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invited: bool,
    /// You accepted it, or tentatively: the guest that is you answered
    /// PARTSTAT=ACCEPTED or TENTATIVE (`mark_answers`): an invitation that
    /// needs you, whatever its agenda.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub accepted: bool,
    /// Its file says TRANSP:OPAQUE: a whole day said busy, which takes the
    /// day's time where a whole day otherwise takes none (`overlaps::takes_time`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub opaque: bool,
    /// Its own file says TRANSP:OPAQUE, whatever its agenda says (`opaque`
    /// adds the agenda's mark): how another person's whole day is read as
    /// busy for them (`together::theirs`), their agenda counting or not as yours.
    #[serde(skip)]
    pub own_opaque: bool,
    /// It counts as time for you (the owner's decision of 13 December 2026,
    /// `for_you`): its own line `X-SIOUL-FOR-YOU:TRUE`, or, for a meeting
    /// with others, the person's own file (`own_time::Own::for_you`), never
    /// the meeting's. It stays an appointment in every way; while it lasts,
    /// work and admin wait and Time for you's layer says what reaches you.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub for_you: bool,
    /// What it is for when you said it on its card (`own_time::Own::area`,
    /// 16u): "work", "admin+leisure"…; "" as its agenda says.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub area: String,
    /// Self-care or chore when you said it on its card (`own_time::Own::meaning`,
    /// card-unity step 7): "care", "chore"; "" unsaid. A repeating event's, for this time.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub meaning: String,
}

/// Someone invited, and what they answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attendee {
    pub name: String,
    pub address: String,
    /// "accepted", "declined", "tentative", "needs-action".
    pub answer: String,
}

impl Occurrence {
    /// Its title as anything outside Sioul's window says it (a notification,
    /// a phone's home card): its own, or "(no title)"; one of an agenda that
    /// names the people you care for says "An appointment" alone.
    pub fn outside(&self, tr: &crate::i18n::Translator) -> String {
        match self.summary.trim() {
            _ if self.care => tr.text("agenda-care-event", None),
            "" => tr.text("agenda-untitled", None),
            _ => self.summary.clone(),
        }
    }

    /// Whether it needs you, so that you would be in two places with another
    /// that does (research on several agendas, §5.2): an invitation once you
    /// accepted it, wherever it is; any other event of your own agendas.
    pub fn needs_you(&self) -> bool {
        if self.invited { self.accepted } else { !self.theirs }
    }

    /// Whether it takes time from the plan, your hours and your meals
    /// (`plan::event_spans`, `capacity`): not cancelled, not transparent, not
    /// declined by you, of an agenda of yours or one you said counts as your
    /// busy time (`counted`; a partner's busy time is never yours:
    /// `agendas::busy_time`). Whole days are left out where times are counted.
    pub fn holds_time(&self) -> bool {
        !self.cancelled && !self.transparent && !self.declined && (!self.theirs || self.counted)
    }

    /// Whether it is another person's alone: of a partner's or another
    /// parent's own agenda (`other_person`), and not an invitation there you
    /// accepted, which is yours too. Such an event reminds you of nothing
    /// (`reminders`) and is never your present moment nor your day (the
    /// title bar's now, the Porch, the home card, the agents' `now` and
    /// `porch`); the Agenda and that person's page show it as theirs. A shared
    /// agenda (a club's, a contacts' birthdays) is never another person's.
    pub fn another_persons(&self) -> bool {
        self.other_person && !(self.invited && self.accepted)
    }

    /// When its agenda reaches you, by the hours (`agendas::Agenda::reach`).
    pub fn reach(&self) -> crate::agendas::Reach {
        if self.work {
            crate::agendas::Reach::WorkHours
        } else if self.outside_work {
            crate::agendas::Reach::OutsideWork
        } else {
            crate::agendas::Reach::Always
        }
    }
}

/// Each event `own` (your addresses) declined marked so (`Occurrence::declined`),
/// and each you accepted (`Occurrence::accepted`).
pub fn mark_declined(events: &mut [Occurrence], own: &[String]) {
    mark_answers(events, own);
}

/// Your answers to each event's invitation, by your addresses `own`:
/// among its guests, declined, accepted (or tentatively).
pub fn mark_answers(events: &mut [Occurrence], own: &[String]) {
    for event in events.iter_mut() {
        let you: &[String] = if event.answering_as.is_empty() { own } else { &event.answering_as };
        let mine: Vec<&str> = event.attendees.iter().filter(|a| you.iter().any(|o| o.trim().eq_ignore_ascii_case(a.address.trim()))).map(|a| a.answer.as_str()).collect();
        event.invited = !mine.is_empty();
        event.declined = mine.contains(&"declined");
        event.accepted = mine.iter().any(|a| matches!(*a, "accepted" | "tentative"));
    }
}

/// Your own answer to an event's invitation, for its card (`people`, as
/// `participants` reads them; "needs-action" while unanswered): none on a
/// meeting you organize, where every guest is someone you invite, your other
/// addresses too (the invitations run of 10 December 2026: the card of the
/// person's own meeting said "You have not answered yet" because each guest
/// was one of their addresses); on a guest's copy, the answer of the address that copy
/// answers for (`Occurrence::answering_as`); else the first of yours (`own`)
/// among its guests. None either for an event with no one else.
pub fn own_answer(event: &Occurrence, people: &[Participant], own: &[String]) -> String {
    if !event.with_others || event.organized {
        return String::new();
    }
    let you: &[String] = if event.answering_as.is_empty() { own } else { &event.answering_as };
    people.iter().find(|p| !p.organizer && you.iter().any(|a| a.trim().eq_ignore_ascii_case(p.address.trim()))).map(|p| p.answer.clone()).unwrap_or_default()
}

/// Parses an iCalendar object./// Parses an iCalendar object.
pub fn parse(text: &str) -> Option<ICalendar> {
    match Parser::new(text).entry() {
        Entry::ICalendar(calendar) => Some(calendar),
        _ => None,
    }
}

/// A zone as calcard knows it: times written without a zone are taken in it.
/// A zone without a name whose offset never moves (a fixed offset, a POSIX
/// rule without daylight time such as the demo's `DEMO-17`) is that offset;
/// one that moves without a name stays floating, as before.
fn calcard_zone(zone: &TimeZone) -> calcard::common::timezone::Tz {
    if let Some(named) = zone.iana_name().and_then(|name| name.parse::<chrono_tz::Tz>().ok()) {
        return named.into();
    }
    let now = Timestamp::now();
    let later = now.checked_add(jiff::SignedDuration::from_hours(24 * 183)).unwrap_or(now);
    let offset = zone.to_offset(now);
    match chrono::FixedOffset::east_opt(offset.seconds()) {
        Some(fixed) if zone.to_offset(later) == offset => calcard::common::timezone::Tz::Fixed(fixed),
        _ => calcard::common::timezone::Tz::Floating,
    }
}

fn text_of(component: &ICalendarComponent, property: &ICalendarProperty) -> String {
    component.property(property).and_then(|e| e.values.first()).and_then(ICalendarValue::as_text).unwrap_or_default().trim().to_string()
}

/// Its categories (`CATEGORIES`, comma-separated, on one line or several),
/// each once, compared without case as their looks are (`looks::key`).
fn categories_of(component: &ICalendarComponent) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let found = component.entries.iter().filter(|e| e.name == ICalendarProperty::Categories).flat_map(|e| e.values.iter().filter_map(ICalendarValue::as_text));
    for category in found.map(str::trim).filter(|c| !c.is_empty()) {
        if !out.iter().any(|o| o.to_lowercase() == category.to_lowercase()) {
            out.push(category.to_string());
        }
    }
    out
}

/// Its margins, costs and gain, from Sioul's own properties (`demands`).
/// The costs as one text: calcard splits a raw value at its semicolons into
/// several, and gives an escaped one whole (the interop check of 49a9978,
/// #2: only the first rating was read).
fn demands_of(component: &ICalendarComponent) -> (crate::demands::Margins, crate::demands::Demands) {
    let other = |name: &str| text_of(component, &ICalendarProperty::Other(name.to_string()));
    let margins = crate::demands::Margins { before: crate::demands::minutes_of(&other(crate::demands::BEFORE)), after: crate::demands::minutes_of(&other(crate::demands::AFTER)) };
    let mut demands = crate::demands::Demands::default();
    let cost: Vec<String> = component.property(&ICalendarProperty::Other(crate::demands::COST.to_string())).map(|e| e.values.iter().filter_map(ICalendarValue::as_text).map(|t| t.trim().to_string()).collect()).unwrap_or_default();
    demands.read_cost(&cost.join(";"));
    let gain = other(crate::demands::GAIN);
    if !gain.is_empty() {
        demands.read_gain(&gain);
    }
    (margins, demands)
}

/// A date without a time: the event lasts whole days.
fn is_all_day(component: &ICalendarComponent) -> bool {
    component.property(&ICalendarProperty::Dtstart).is_some_and(|e| match e.values.first() {
        Some(ICalendarValue::PartialDateTime(date)) => date.hour.is_none(),
        _ => false,
    })
}

/// "mailto:jane@example.org" → "jane@example.org".
fn address(value: &str) -> String {
    let value = value.trim();
    value.get(..7).filter(|p| p.eq_ignore_ascii_case("mailto:")).map_or(value, |_| &value[7..]).to_string()
}

fn people(component: &ICalendarComponent) -> (String, Vec<Attendee>) {
    let person = |e: &calcard::icalendar::ICalendarEntry| {
        let value = e.values.first().and_then(ICalendarValue::as_text).map(address).unwrap_or_default();
        let name = e.params.iter().find(|p| p.name == ICalendarParameterName::Cn).and_then(|p| p.value.as_text()).unwrap_or_default().to_string();
        let answer = e
            .params
            .iter()
            .find(|p| p.name == ICalendarParameterName::Partstat)
            .map(|p| match &p.value {
                ICalendarParameterValue::Partstat(ICalendarParticipationStatus::Accepted) => "accepted",
                ICalendarParameterValue::Partstat(ICalendarParticipationStatus::Declined) => "declined",
                ICalendarParameterValue::Partstat(ICalendarParticipationStatus::Tentative) => "tentative",
                _ => "needs-action",
            })
            .unwrap_or("needs-action");
        Attendee { name, address: value, answer: answer.to_string() }
    };
    let organizer = component.property(&ICalendarProperty::Organizer).map(person).map(|p| if p.name.is_empty() { p.address } else { p.name }).unwrap_or_default();
    let attendees = component.properties(&ICalendarProperty::Attendee).map(person).collect();
    (organizer, attendees)
}

/// An event's alarms, in seconds from its start (`length` turns those set from
/// its end); one set at a fixed time counts only for an event that does not repeat.
fn alarms_of(ical: &ICalendar, component: &ICalendarComponent, start: i64, length: i64) -> Vec<i64> {
    let mut out: Vec<i64> = alarm_offsets(ical, component, start, length).into_iter().flatten().collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// `alarms_of`'s, one entry per VALARM in the file's order: none for one that does not count.
fn alarm_offsets(ical: &ICalendar, component: &ICalendarComponent, start: i64, length: i64) -> Vec<Option<i64>> {
    let mut out = Vec::new();
    for child in component.component_ids.iter().filter_map(|id| ical.components.get(*id as usize)) {
        if child.component_type != ICalendarComponentType::VAlarm {
            continue;
        }
        let Some(trigger) = child.property(&ICalendarProperty::Trigger) else {
            out.push(None);
            continue;
        };
        let from_end = trigger.params.iter().any(|p| matches!(p.value, ICalendarParameterValue::Related(calcard::icalendar::ICalendarRelated::End)));
        out.push(match trigger.values.first() {
            Some(ICalendarValue::Duration(duration)) => Some(duration.as_seconds() + if from_end { length } else { 0 }),
            Some(ICalendarValue::PartialDateTime(at)) if !component.is_recurrent_or_override() => at.to_timestamp().map(|at| at - start),
            _ => None,
        });
    }
    out
}

/// The alarms of an event's main VEVENT, one entry per VALARM in the file's
/// order, in seconds from its first time's start (`alarm_offsets`).
fn main_alarms(text: &str, zone: &TimeZone) -> Vec<Option<i64>> {
    let Some(ical) = parse(&for_expansion(text)) else { return Vec::new() };
    let Some((index, main)) = ical.components.iter().enumerate().find(|(_, c)| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none()) else { return Vec::new() };
    let Some(first) = ical.expand_dates(calcard_zone(zone), FIRST_LOOKED_AT).events.into_iter().find(|e| e.comp_id as usize == index) else { return Vec::new() };
    let start = first.start.timestamp();
    let length = match first.end {
        TimeOrDelta::Time(end) => end.timestamp() - start,
        TimeOrDelta::Delta(delta) => delta.num_seconds(),
    };
    alarm_offsets(&ical, main, start, length)
}

/// Other programs' alarms on an event (its main VEVENT's `VALARM`s), in
/// seconds from its start, for its form (`EventEdit::alarms_off`).
pub fn alarms_of_text(text: &str, zone: &TimeZone) -> Vec<i64> {
    let mut out: Vec<i64> = main_alarms(text, zone).into_iter().flatten().collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// An event's lines without its VALARMs whose place among them `off` names.
fn without_these_alarms(event: Vec<String>, off: &[usize]) -> Vec<String> {
    let (mut depth, mut nth, mut dropping) = (0usize, 0usize, false);
    let mut out = Vec::with_capacity(event.len());
    for (i, line) in event.into_iter().enumerate() {
        let name = lines::name(&line);
        // Its own BEGIN:VEVENT, the first line, opens nothing nested.
        if i > 0 && name == "BEGIN" {
            if depth == 0 && lines::value(&line).trim().eq_ignore_ascii_case("VALARM") {
                dropping = off.contains(&nth);
                nth += 1;
            }
            depth += 1;
        }
        if !dropping {
            out.push(line);
        }
        if name == "END" && depth > 0 {
            depth -= 1;
            if depth == 0 {
                dropping = false;
            }
        }
    }
    out
}

/// The text as calcard should expand it (`utc_series`, `until_on_its_clock`,
/// `same_sequence`); the file is left as it is.
fn for_expansion(text: &str) -> std::borrow::Cow<'_, str> {
    let steps: [for<'a> fn(&'a str) -> std::borrow::Cow<'a, str>; 3] = [utc_series, until_on_its_clock, same_sequence];
    let mut changed: Option<String> = None;
    for step in steps {
        if let std::borrow::Cow::Owned(next) = step(changed.as_deref().unwrap_or(text)) {
            changed = Some(next);
        }
    }
    changed.map_or(std::borrow::Cow::Borrowed(text), std::borrow::Cow::Owned)
}

/// A series whose start is written in UTC ("DTSTART:20270205T080000Z"), said
/// "DTSTART;TZID=UTC:…" for its expansion: calcard 0.3.14 expands a rule on a
/// floating clock, then reads each time back in the series' zone, which for a
/// time in UTC is its default, yours; every time of the series came an hour
/// or two early (found 28 October 2026, building the event's card). Its
/// times are the same instants; only the expansion's clock changes.
/// Its start's parameters kept but for the zone it gains (`VALUE=DATE-TIME`),
/// its names read in any case, as RFC 5545 §3.1 has them (review of 590eb18,
/// later 11).
fn utc_series(text: &str) -> std::borrow::Cow<'_, str> {
    let upper = text.to_ascii_uppercase();
    if !upper.contains("RRULE") || !upper.contains("DTSTART") {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut changed = false;
    let out: Vec<String> = lines::unfold(text)
        .into_iter()
        .map(|line| {
            if lines::name(&line) != "DTSTART" {
                return line;
            }
            let params = lines::params(&line);
            // In UTC alone: no zone named, a time of day (by its form, and by VALUE when it is said).
            if params.iter().any(|(name, value)| name == "TZID" || (name == "VALUE" && !value.eq_ignore_ascii_case("DATE-TIME"))) {
                return line;
            }
            let value = lines::value(&line).trim();
            if value.len() != 16 || !value.as_bytes()[8].eq_ignore_ascii_case(&b'T') || !value.ends_with(['Z', 'z']) {
                return line;
            }
            changed = true;
            let kept: String = params.iter().map(|(name, value)| format!(";{name}={}", lines::param_value(value))).collect();
            format!("DTSTART{kept};TZID=UTC:{}", value[..15].to_ascii_uppercase())
        })
        .collect();
    if changed { std::borrow::Cow::Owned(lines::fold(&out)) } else { std::borrow::Cow::Borrowed(text) }
}

/// A zoned series' UNTIL in UTC, as RFC 5545 §3.3.10 asks of a start with
/// its zone, said on the series' own clock for its expansion: calcard 0.3.14
/// compares UNTIL with each time on a floating clock, the series' wall time
/// (`from_floating_ical`), so that a last time whose instant is the UNTIL
/// itself was left out east of UTC (Paris: 09:00 against 08:00; review of
/// 590eb18, later 13, proved by `a_zoned_series_keeps_its_last_time`). The
/// same instant, said otherwise; only the reading changes, never the file.
fn until_on_its_clock(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.to_ascii_uppercase().contains("UNTIL=") {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return std::borrow::Cow::Borrowed(text) };
    // The master's own lines, its alarms left out.
    let mut own = Vec::new();
    let mut nested = 0usize;
    for i in master.start + 1..master.end.saturating_sub(1) {
        match lines::name(&source[i]).as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            _ if nested == 0 => own.push(i),
            _ => {}
        }
    }
    let Some(start) = own.iter().copied().find(|&i| lines::name(&source[i]) == "DTSTART") else { return std::borrow::Cow::Borrowed(text) };
    let Some(clock) = lines::param(&source[start], "TZID").and_then(|zone| TimeZone::get(&zone).ok()) else { return std::borrow::Cow::Borrowed(text) };
    let mut changed = false;
    for &i in &own {
        if !matches!(lines::name(&source[i]).as_str(), "RRULE" | "EXRULE") {
            continue;
        }
        let value = lines::value(&source[i]).to_string();
        let head = source[i][..source[i].len() - value.len() - 1].to_string();
        let parts: Vec<String> = value
            .split(';')
            .map(|part| match part.split_once('=') {
                Some((name, until)) if name.trim().eq_ignore_ascii_case("UNTIL") && until.trim().len() == 16 && until.trim().ends_with(['Z', 'z']) => {
                    let wall = DateTime::strptime("%Y%m%dT%H%M%S", until.trim()[..15].to_ascii_uppercase()).ok().and_then(|utc| utc.to_zoned(TimeZone::UTC).ok()).map(|utc| utc.with_time_zone(clock.clone()).strftime("%Y%m%dT%H%M%S").to_string());
                    match wall {
                        Some(wall) => {
                            changed = true;
                            format!("UNTIL={wall}")
                        }
                        None => part.to_string(),
                    }
                }
                _ => part.to_string(),
            })
            .collect();
        source[i] = format!("{head}:{}", parts.join(";"));
    }
    if changed { std::borrow::Cow::Owned(lines::fold(&source)) } else { std::borrow::Cow::Borrowed(text) }
}

/// The text as calcard should expand it. calcard puts a changed occurrence
/// (RECURRENCE-ID) in place of its time in the series only when both have the
/// same SEQUENCE, where RFC 5545 matches them by RECURRENCE-ID alone: a series
/// edited since, or an occurrence changed by an application that counts its own
/// changes, would show twice, at its old time and its new one. So each changed
/// occurrence is read with the series' SEQUENCE; the file is left as it is.
fn same_sequence(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("RECURRENCE-ID") {
        return std::borrow::Cow::Borrowed(text);
    }
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return std::borrow::Cow::Borrowed(text) };
    let own = |range: &std::ops::Range<usize>| -> Vec<usize> {
        let mut nested = 0usize;
        let mut out = Vec::new();
        for i in range.start + 1..range.end.saturating_sub(1) {
            match lines::name(&source[i]).as_str() {
                "BEGIN" => nested += 1,
                "END" => nested = nested.saturating_sub(1),
                "SEQUENCE" if nested == 0 => out.push(i),
                _ => {}
            }
        }
        out
    };
    let series = own(&master).first().map(|&i| source[i].clone());
    let mut out: Vec<String> = Vec::with_capacity(source.len() + 4);
    let mut next = 0;
    for range in event_ranges(&source).into_iter().filter(|r| *r != master) {
        let theirs = own(&range);
        out.extend(source[next..range.start + 1].iter().cloned());
        out.extend(series.clone());
        out.extend((range.start + 1..range.end).filter(|i| !theirs.contains(i)).map(|i| source[i].clone()));
        next = range.end;
    }
    out.extend(source[next..].iter().cloned());
    std::borrow::Cow::Owned(lines::fold(&out))
}

/// The text as calcard should expand it for occurrences from `from` (Unix
/// seconds) on. calcard expands a repeating event from its start, at most
/// `EXPANSION_LIMIT` occurrences, so an event repeating every hour begun years
/// ago would never reach today. Its start (and its end) moved forward by whole
/// periods of its rule, to a couple of days and a period before `from`, give
/// the same occurrences from there on: done for rules repeating by the second,
/// minute, hour, day or week (their periods are all as long; a month or a year
/// reaches far enough from the start), without COUNT (counted from the true
/// start), and without a change to "this and those after" (RANGE, whose
/// offset starts at its own occurrence). A start without a time, or one that
/// does not read, is left as it is. The file is left as it is.
fn from_window(text: &str, from: i64) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    if !text.contains("RRULE") {
        return Cow::Borrowed(text);
    }
    let mut source = lines::unfold(text);
    if source.iter().any(|l| lines::name(l) == "RECURRENCE-ID" && lines::param(l, "RANGE").is_some()) {
        return Cow::Borrowed(text);
    }
    let Some(master) = master_range(&source) else { return Cow::Borrowed(text) };
    // The master's own lines, its alarms left out.
    let mut own = Vec::new();
    let mut nested = 0usize;
    for i in master.start + 1..master.end.saturating_sub(1) {
        match lines::name(&source[i]).as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            _ if nested == 0 => own.push(i),
            _ => {}
        }
    }
    let find = |name: &str| own.iter().copied().find(|&i| lines::name(&source[i]) == name);
    let (Some(rule), Some(start)) = (find("RRULE"), find("DTSTART")) else { return Cow::Borrowed(text) };
    let parts: Vec<(String, String)> = lines::value(&source[rule]).split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().to_ascii_uppercase())).collect();
    let part = |name: &str| parts.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    let unit = match part("FREQ") {
        Some("SECONDLY") => 1,
        Some("MINUTELY") => 60,
        Some("HOURLY") => 3_600,
        Some("DAILY") => 86_400,
        Some("WEEKLY") => 7 * 86_400,
        _ => return Cow::Borrowed(text),
    };
    if part("COUNT").is_some() {
        return Cow::Borrowed(text);
    }
    let step = unit * part("INTERVAL").and_then(|n| n.parse::<i64>().ok()).filter(|n| *n > 0).unwrap_or(1);
    // A time as written, on its own clock (TZID, UTC or none): moved as calcard counts, on that clock.
    let civil = |line: &str| DateTime::strptime("%Y%m%dT%H%M%S", lines::value(line).trim().trim_end_matches(['Z', 'z'])).ok();
    let Some(begins) = civil(&source[start]) else { return Cow::Borrowed(text) };
    let end = find("DTEND");
    let length = match (end.and_then(|i| civil(&source[i])), find("DURATION")) {
        (Some(ends), _) => begins.duration_until(ends).as_secs().max(0),
        (None, Some(i)) => lines::value(&source[i]).trim().parse::<jiff::Span>().ok().and_then(|span| span.total((jiff::Unit::Second, begins)).ok()).map_or(0, |s| s.max(0.0) as i64),
        (None, None) => 0,
    };
    // `from` on any clock: within fourteen hours of UTC; two days spare.
    let Some(window) = Timestamp::from_second(from).ok().map(|t| t.to_zoned(TimeZone::UTC).datetime()) else { return Cow::Borrowed(text) };
    let before = window.checked_sub(jiff::SignedDuration::from_secs(2 * 86_400 + length + step)).unwrap_or(window);
    let ahead = begins.duration_until(before).as_secs();
    let periods = ahead.div_euclid(step);
    if periods <= 0 {
        return Cow::Borrowed(text);
    }
    let moved = jiff::SignedDuration::from_secs(periods.saturating_mul(step));
    let rewrite = |line: &str, at: DateTime| {
        let value = lines::value(line).trim();
        let utc = if value.ends_with(['Z', 'z']) { "Z" } else { "" };
        format!("{}:{}{utc}", head_of(line), at.strftime("%Y%m%dT%H%M%S"))
    };
    let Ok(new_start) = begins.checked_add(moved) else { return Cow::Borrowed(text) };
    source[start] = rewrite(&source[start], new_start);
    if let Some(i) = end
        && let Some(ends) = civil(&source[i])
        && let Ok(new_end) = ends.checked_add(moved)
    {
        source[i] = rewrite(&source[i], new_end);
    }
    Cow::Owned(lines::fold(&source))
}

/// The occurrences of one file's events between `from` and `to` (Unix seconds);
/// times written without a zone are taken in `zone`, yours. Expanded from just
/// before `from` (`from_window`), not from each event's start.
pub fn file_occurrences(path: &Path, calendar: &Collection, from: i64, to: i64, zone: &TimeZone) -> Vec<Occurrence> {
    file_occurrences_as(path, calendar, from, to, zone, &own_addresses())
}

/// The stretch around today whose occurrences each file keeps (`KEPT`):
/// from two days before today to 62 days after, which holds what the
/// window's minute, the reminders, the hours, the pauses, the plan and the
/// reach ask for (60 days at most, from the day before). A file asked
/// further ahead, up to a year and two days (`KEPT_FAR`: the busy times an
/// availability shares, `availability::HORIZON_MAX`), keeps that wider
/// stretch instead, and serves the nearer asks from it: only the files the
/// mirrors' upkeep reads pay for a year of a series' occurrences, read again
/// only once they change or the next day (review of planity-unavailable, 4:
/// every reader's stretch widened six times was too dear for a phone).
const KEPT_BEFORE: i64 = 2 * 86_400;
const KEPT_AFTER: i64 = 62 * 86_400;
const KEPT_FAR: i64 = (crate::availability::HORIZON_MAX as i64 + 2) * 86_400;

/// What a calendar file gave for the stretch around today, and what it was
/// read with: the file (its length and time), the day, the time zone, your
/// addresses, its calendar and its agenda's marks.
struct Kept {
    file: (u64, Option<std::time::SystemTime>),
    day: i64,
    zone: String,
    own: Vec<String>,
    calendar: Collection,
    marks: crate::agendas::Marks,
    /// The end of the stretch read (`KEPT_AFTER`, or `KEPT_FAR` once asked that far).
    last: i64,
    found: Vec<Occurrence>,
}

/// Each calendar file's occurrences around today, kept in this process
/// while none of what they were read with changed (`file_occurrences_as`).
/// The window's minute asks for the coming days several times (the
/// reminders, the hours, the pauses, the reviews, the reach), and each ask
/// read and parsed every file of every calendar, years of past events
/// included: some 40 µs a file each time, a second a minute for ten thousand
/// events. A file is now read again only once it changed, or the next day.
/// By path in a hash: a tree's lookups compared paths part by part, a tenth
/// of the time left at rest.
static KEPT: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<PathBuf, Kept>>> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// What this process keeps of the calendars' files (`KEPT`), for the window's
/// memory line: the files and their occurrences.
pub fn kept_weight() -> (usize, usize) {
    KEPT.lock().map_or((0, 0), |kept| (kept.len(), kept.values().map(|k| k.found.len()).sum()))
}

/// Files kept at most (`KEPT`): past it, the whole is let go and read again.
const KEPT_FILES: usize = 100_000;

/// `file_occurrences`, you being `own` (`own_addresses`, asked once for a
/// whole pass over the calendars, never once a file: review of 36002ea,
/// can-wait 13). Within the stretch around today (`KEPT_BEFORE`,
/// `KEPT_AFTER`), what the file gave for the whole stretch, kept while it
/// stands (`KEPT`), cut to what is asked; your own time around a meeting
/// (`own_time`) laid over it at each ask.
pub fn file_occurrences_as(path: &Path, calendar: &Collection, from: i64, to: i64, zone: &TimeZone, own: &[String]) -> Vec<Occurrence> {
    file_occurrences_marked(path, calendar, &crate::agendas::marks_of(calendar), from, to, zone, own)
}

/// `file_occurrences_as`, its calendar's agenda marks read once for all its
/// files (`agendas::marks_of`, which reads the configuration and the
/// calendar's own state: a third of what a pass over a calendar cost once
/// each file's occurrences were kept).
pub fn file_occurrences_marked(path: &Path, calendar: &Collection, marks: &crate::agendas::Marks, from: i64, to: i64, zone: &TimeZone, own: &[String]) -> Vec<Occurrence> {
    let Ok(meta) = crate::files::metadata(path) else { return Vec::new() };
    file_occurrences_listed(path, &meta, calendar, marks, from, to, zone, own, &crate::own_time::current())
}

/// `file_occurrences_marked`, the file's metadata given by its folder's
/// listing (`Collection::items_with_metadata`) and your own time read once
/// for a whole pass (`own_time::current`): one read of a sealed calendar's
/// list for all its files, never one a file, nor one of your own time.
#[allow(clippy::too_many_arguments)]
pub fn file_occurrences_listed(path: &Path, meta: &crate::files::Metadata, calendar: &Collection, marks: &crate::agendas::Marks, from: i64, to: i64, zone: &TimeZone, own: &[String], own_time: &crate::own_time::OwnTime) -> Vec<Occurrence> {
    file_occurrences_listed_in(path, meta, calendar, marks, from, to, zone, own, own_time, &crate::files::Pass::new())
}

/// `file_occurrences_listed`, a file read again in the reading's pass (`files::Pass`).
#[allow(clippy::too_many_arguments)]
pub fn file_occurrences_listed_in(path: &Path, meta: &crate::files::Metadata, calendar: &Collection, marks: &crate::agendas::Marks, from: i64, to: i64, zone: &TimeZone, own: &[String], own_time: &crate::own_time::OwnTime, pass: &crate::files::Pass) -> Vec<Occurrence> {
    let now = Timestamp::now().as_second();
    let day = now - now.rem_euclid(86_400);
    let (first, near, far) = (day - KEPT_BEFORE, day + KEPT_AFTER, day + KEPT_FAR);
    let file = (meta.len(), meta.modified().ok());
    // A file written within two seconds is not trusted to have a time of its
    // own: two writings of one length within a tick of the clock look alike.
    let settled = file.1.is_some_and(|time| time.elapsed().is_ok_and(|age| age > std::time::Duration::from_secs(2)));
    if from < first || to > far || !settled {
        let mut found = read_occurrences_in(path, calendar, marks, from, to, zone, own, pass);
        crate::own_time::apply(&mut found, own_time);
        return found;
    }
    let zone_name = crate::zone::name_of(zone, Timestamp::now());
    let kept = |k: &Kept| k.file == file && k.day == day && k.last >= to && k.zone == zone_name && k.own == own && k.calendar == *calendar && k.marks == *marks;
    // The near stretch unless asked further: then the far one, kept for the nearer asks too.
    let last = if to > near { far } else { near };
    let mut found: Vec<Occurrence> = {
        let all = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        all.get(path).filter(|k| kept(k)).map(|k| k.found.iter().filter(|o| o.end > from && o.start < to).cloned().collect())
    }
    .unwrap_or_else(|| {
        let whole = read_occurrences_in(path, calendar, marks, first, last, zone, own, pass);
        let asked = whole.iter().filter(|o| o.end > from && o.start < to).cloned().collect();
        let mut all = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if all.len() >= KEPT_FILES {
            all.clear();
        }
        all.insert(path.to_path_buf(), Kept { file, day, zone: zone_name, own: own.to_vec(), calendar: calendar.clone(), marks: marks.clone(), last, found: whole });
        asked
    });
    // Your own time around a meeting, kept in your own file, wins over the
    // meeting's lines (decision 18): every reader expands through here.
    crate::own_time::apply(&mut found, own_time);
    found
}

/// `file_occurrences_as` from the file itself, read and parsed now, without your own time laid over it.
#[cfg(test)]
fn read_occurrences(path: &Path, calendar: &Collection, marks: &crate::agendas::Marks, from: i64, to: i64, zone: &TimeZone, own: &[String]) -> Vec<Occurrence> {
    read_occurrences_in(path, calendar, marks, from, to, zone, own, &crate::files::Pass::new())
}

/// `read_occurrences`, in a pass (`files::Pass`).
#[allow(clippy::too_many_arguments)]
fn read_occurrences_in(path: &Path, calendar: &Collection, marks: &crate::agendas::Marks, from: i64, to: i64, zone: &TimeZone, own: &[String], pass: &crate::files::Pass) -> Vec<Occurrence> {
    let Some(text) = pass.read_to_string(path).ok() else { return Vec::new() };
    // What its agenda is to you (`agendas`): for its availability only, nothing but its times.
    let busy = marks.busy;
    let with_others = !busy && meeting_with_others(&text, own);
    // A guest's copy kept by another of your addresses is answered there, never organized (TODO 5at).
    let copy = with_others && guest_copy(&text, &marks.addresses);
    let organized = with_others && !copy && organized_by_you(&text, own);
    // Who is you among its guests: the organizer's address on the copy you organize, the
    // calendar's own addresses on a guest's copy, else all of yours (`mark_answers`).
    let answering_as: Vec<String> = if organized {
        scheduled_parts(&text).first().and_then(|p| p.organizers.first()).map(|o| vec![address(o).trim().to_lowercase()]).unwrap_or_default()
    } else if copy {
        marks.addresses.clone()
    } else {
        Vec::new()
    };
    let anchor = if busy { None } else { crate::anchors::parse(&text) };
    // Its place's pointer, read once for the file (an availability's band says no place).
    let place = if busy { None } else { Some(place_of(&text)).filter(|p| !p.is_empty()) };
    let point = if busy || !text.contains("GEO") { None } else { geo_of(&text).and_then(|(lat, lon)| crate::itinerary::Point::at(lat, lon, false)) };
    let stands_for = if text.contains("latest-version") { crate::holders::stands_for(&text).unwrap_or_default() } else { String::new() };
    // Its own clock, said beside its time when it is another than the one
    // shown (none for UTC on a device showing UTC); never a task's time
    // block's, written in UTC and said here alone.
    let clock = Some(clock_of_text(&text, zone)).filter(|c| *c != crate::zone::name_of(zone, Timestamp::now()) && !crate::appointments::block_of(&text, "")).unwrap_or_default();
    let Some(ical) = parse(&for_expansion(&from_window(&text, from))) else { return Vec::new() };
    let expanded = ical.expand_dates(calcard_zone(zone), EXPANSION_LIMIT);
    let changed = changed_rids(&ical, &text, zone);
    let mut found = Vec::new();
    for event in expanded.events {
        let Some(component) = ical.components.get(event.comp_id as usize) else { continue };
        if component.component_type != ICalendarComponentType::VEvent {
            continue;
        }
        let start = event.start.timestamp();
        let end = match event.end {
            TimeOrDelta::Time(end) => end.timestamp(),
            TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
        };
        let all_day = is_all_day(component);
        // An instant event still takes its minute; an all-day one its day.
        let end = if end > start { end } else if all_day { start + 86_400 } else { start };
        if end <= from || start >= to {
            continue;
        }
        let status = text_of(component, &ICalendarProperty::Status).to_ascii_uppercase();
        let transp = text_of(component, &ICalendarProperty::Transp);
        let own_free = transp.eq_ignore_ascii_case("TRANSPARENT");
        // An agenda that does not count as your busy time as a whole (`agendas::Marks::transparent`,
        // its one switch, its server's `schedule-calendar-transp` among what decides it) takes no time.
        let transparent = own_free || marks.transparent;
        let opaque = transp.eq_ignore_ascii_case("OPAQUE") && !marks.transparent;
        // Availability only: a time its own event marks free is no busy time, and is left out. One
        // whose agenda does not count as yours still shows as a busy band (another parent's, whose
        // calendar a server keeps transparent for you), holding none of your time.
        if busy && own_free {
            continue;
        }
        let occurrence = if busy {
            // Its times and whether it is cancelled or tentative, nothing else of what its server sent.
            Occurrence {
                key: path.display().to_string(),
                uid: component.uid().unwrap_or_default().to_string(),
                // Its own title only when you asked to see what it says (part 4); else its agenda's name.
                summary: Some(lines::unescape(&text_of(component, &ICalendarProperty::Summary))).filter(|t| marks.titles && !t.trim().is_empty()).unwrap_or_else(|| marks.name.clone()),
                start,
                end,
                all_day,
                recurring: component.is_recurrent_or_override(),
                calendar: calendar.name.clone(),
                color: calendar.color.clone(),
                cancelled: status == "CANCELLED",
                tentative: status == "TENTATIVE",
                read_only: true,
                // Its band is its owner's busy time (`children::busy_then` reads it so); it leaves
                // you free only when the agenda is yours and does not count as your busy time.
                transparent: marks.transparent && !marks.theirs,
                clock: if all_day { String::new() } else { clock.clone() },
                ..Occurrence::default()
            }
        } else {
            let (organizer, attendees) = people(component);
            let (margins, demands) = demands_of(component);
            Occurrence {
                key: path.display().to_string(),
                uid: component.uid().unwrap_or_default().to_string(),
                summary: lines::unescape(&text_of(component, &ICalendarProperty::Summary)),
                location: lines::unescape(&text_of(component, &ICalendarProperty::Location)),
                notes: lines::unescape(&text_of(component, &ICalendarProperty::Description)),
                categories: categories_of(component),
                start,
                end,
                all_day,
                recurring: component.is_recurrent_or_override(),
                calendar: calendar.name.clone(),
                color: calendar.color.clone(),
                cancelled: status == "CANCELLED",
                tentative: status == "TENTATIVE",
                transparent,
                // The door's TRANSP is the agenda's switch, never your own word (review R2).
                own_free: own_free && crate::extensions::uid_mark(component.uid().unwrap_or_default()).is_none(),
                declined: false,
                organizer,
                attendees,
                read_only: calendar.read_only,
                alarms: alarms_of(&ical, component, start, end - start),
                margins,
                demands,
                task: text_of(component, &ICalendarProperty::Other(crate::blocks::TASK.to_string())),
                turn: text_of(component, &ICalendarProperty::Other(crate::blocks::TURN.to_string())),
                remind: remind_of(&ical, component),
                remind_rings: own_reminders_of(&ical, component).0,
                also: own_reminders_of(&ical, component).1,
                to_pay: pays_of(&ical, component),
                for_you: crate::for_you::marked(&text_of(component, &ICalendarProperty::Other(crate::for_you::EVENT_LINE.to_string()))),
                with_others,
                organized,
                answering_as: answering_as.clone(),
                list: String::new(),
                anchor: anchor.clone(),
                place: place.clone(),
                point,
                leg_of: String::new(),
                legs_doubt: false,
                clock: if all_day { String::new() } else { clock.clone() },
                ..Occurrence::default()
            }
        };
        let rid = if component.is_recurrent_or_override() { changed.get(&event.comp_id).cloned().unwrap_or_else(|| rid_of_start(start, all_day, zone)) } else { String::new() };
        found.push(Occurrence { agenda: marks.id.clone(), theirs: marks.theirs, counted: marks.counted, busy, work: marks.work, outside_work: marks.outside_work, child: marks.child, other_person: marks.other_person, authored: marks.authored, care: marks.care, stands_for: stands_for.clone(), opaque, own_opaque: transp.eq_ignore_ascii_case("OPAQUE"), rid, ..occurrence });
    }
    found
}

/// Occurrences looked at for the times of one repeating event (`turns`): asked
/// again as you type in a search, for each event that matches, and expansion
/// starts just before the stretch asked for (`from_window`).
const TURNS_LOOKED_AT: usize = 5_000;

/// One time of a repeating event, named as a task's tie names it
/// (`pairs::OCCURRENCE`, docs/tasks.md, "One time of a repeating event").
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    /// Its RECURRENCE-ID in one form, whatever its file writes: its first
    /// start in UTC ("20261110T100000Z"), or its day ("20261110") for a whole
    /// day. It stays when the time is moved (RFC 5545 §3.8.4.4), so a tie
    /// follows a time moved, and says nothing any more once the series is
    /// timed otherwise.
    pub rid: String,
    /// Unix seconds, where it is now; a time moved (an override) says its new one.
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub cancelled: bool,
    /// That time's own title (an override may have one).
    pub title: String,
}

/// The form `Turn::rid` has for a time of a series starting at `start`, unchanged.
pub fn rid_of_start(start: i64, all_day: bool, zone: &TimeZone) -> String {
    if !all_day {
        return crate::moves::utc(start);
    }
    Timestamp::from_second(start).map(|t| t.to_zoned(zone.clone()).strftime("%Y%m%d").to_string()).unwrap_or_default()
}

/// The form `Turn::rid` has for a `RECURRENCE-ID` line, as a file writes it.
fn rid_of_line(line: &str, zone: &TimeZone) -> Option<String> {
    let value = lines::value(line).trim();
    if lines::param(line, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE")) || value.len() == 8 {
        return Date::strptime("%Y%m%d", value.get(..8)?).ok().map(|d| d.strftime("%Y%m%d").to_string());
    }
    let civil = DateTime::strptime("%Y%m%dT%H%M%S", value.trim_end_matches(['Z', 'z'])).ok()?;
    let source = if value.ends_with(['Z', 'z']) { TimeZone::UTC } else { lines::param(line, "TZID").and_then(|z| TimeZone::get(z.trim_start_matches('/')).ok()).unwrap_or_else(|| zone.clone()) };
    civil.to_zoned(source).ok().map(|z| crate::moves::utc(z.timestamp().as_second()))
}

/// The RECURRENCE-ID of each changed time in `text`, by its component's place
/// in `ical` (calcard keeps the VEVENTs in the text's order, `occurrence_at`).
fn changed_rids(ical: &ICalendar, text: &str, zone: &TimeZone) -> BTreeMap<u32, String> {
    if !text.contains("RECURRENCE-ID") {
        return BTreeMap::new();
    }
    let source = lines::unfold(text);
    let places = ical.components.iter().enumerate().filter(|(_, c)| c.component_type == ICalendarComponentType::VEvent).map(|(i, _)| i as u32);
    places
        .zip(event_ranges(&source))
        .filter_map(|(place, range)| {
            let mut nested = 0usize;
            let line = source[range.start + 1..range.end.saturating_sub(1)].iter().find(|l| match lines::name(l).as_str() {
                "BEGIN" => {
                    nested += 1;
                    false
                }
                "END" => {
                    nested = nested.saturating_sub(1);
                    false
                }
                "RECURRENCE-ID" => nested == 0,
                _ => false,
            })?;
            Some((place, rid_of_line(line, zone)?))
        })
        .collect()
}

/// The times of a repeating event's file between `from` and `to` (Unix
/// seconds), by start: its changed times (overrides) where they are now, those
/// left out (EXDATE) gone, those cancelled said so. Each is named by its
/// RECURRENCE-ID (`Turn::rid`). Expanded from just before `from`, as the agenda
/// is (`from_window`). The file is left as it is.
pub fn turns(text: &str, from: i64, to: i64, zone: &TimeZone) -> Vec<Turn> {
    let Some(ical) = parse(&for_expansion(&from_window(text, from))) else { return Vec::new() };
    let changed = changed_rids(&ical, text, zone);
    let mut found: Vec<Turn> = ical
        .expand_dates(calcard_zone(zone), TURNS_LOOKED_AT)
        .events
        .into_iter()
        .filter_map(|event| {
            let component = ical.components.get(event.comp_id as usize).filter(|c| c.component_type == ICalendarComponentType::VEvent)?;
            let start = event.start.timestamp();
            let end = match event.end {
                TimeOrDelta::Time(end) => end.timestamp(),
                TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
            };
            let all_day = is_all_day(component);
            let end = if end > start { end } else if all_day { start + 86_400 } else { start };
            if end <= from || start >= to {
                return None;
            }
            let rid = changed.get(&event.comp_id).cloned().unwrap_or_else(|| rid_of_start(start, all_day, zone));
            let cancelled = text_of(component, &ICalendarProperty::Status).eq_ignore_ascii_case("CANCELLED");
            Some(Turn { rid, start, end, all_day, cancelled, title: lines::unescape(&text_of(component, &ICalendarProperty::Summary)) })
        })
        .collect();
    found.sort_by_key(|t| t.start);
    found
}

/// The times a repeating event's file no longer holds as they were, by their
/// names (`Turn::rid`), sorted: those left out (EXDATE) and those cancelled
/// (a changed time whose STATUS is CANCELLED). Read from its lines alone,
/// nothing expanded. A time moved stands.
pub fn times_out(text: &str, zone: &TimeZone) -> Vec<String> {
    let source = lines::unfold(text);
    let mut out: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for range in event_ranges(&source) {
        let (mut nested, mut rid, mut cancelled) = (0usize, None, false);
        let mut left: Vec<String> = Vec::new();
        for line in &source[range.start + 1..range.end.saturating_sub(1)] {
            match lines::name(line).as_str() {
                "BEGIN" => nested += 1,
                "END" => nested = nested.saturating_sub(1),
                _ if nested > 0 => {}
                "RECURRENCE-ID" => rid = rid_of_line(line, zone),
                "STATUS" => cancelled = lines::value(line).trim().eq_ignore_ascii_case("CANCELLED"),
                "EXDATE" => {
                    let value = lines::value(line);
                    let head = &line[..line.len() - value.len()];
                    left.extend(value.split(',').filter_map(|v| rid_of_line(&format!("{head}{v}"), zone)));
                }
                _ => {}
            }
        }
        match rid {
            Some(rid) if cancelled => _ = out.insert(rid),
            Some(_) => {}
            None => out.extend(left),
        }
    }
    out.into_iter().collect()
}

/// When a time named `rid` (`Turn::rid`) first was, Unix seconds, and whether
/// it lasts the whole day: what is left to say of a time the series no longer holds.
pub fn rid_instant(rid: &str, zone: &TimeZone) -> Option<(i64, bool)> {
    if let Some(at) = crate::moves::read_utc(rid) {
        return Some((at, false));
    }
    let day = Date::strptime("%Y%m%d", rid).ok()?;
    day.to_zoned(zone.clone()).ok().map(|z| (z.timestamp().as_second(), true))
}

/// How far ahead of now, or of its first time when that is to come, a repeating
/// event's next times are looked for: five years (a rule that comes back every
/// other year still shows; the limit of occurrences stops one that repeats by
/// the hour long before).
const TURNS_AHEAD: i64 = 5 * 366 * 86_400;

/// The next `count` times of a repeating event's file, starting after `now`:
/// never one cancelled. Empty for a series over.
pub fn next_turns(text: &str, now: i64, count: usize, zone: &TimeZone) -> Vec<Turn> {
    let from = first_times(text, zone).map_or(now, |(first, _)| first.max(now));
    turns(text, now, from.saturating_add(TURNS_AHEAD), zone).into_iter().filter(|t| t.start > now && !t.cancelled).take(count).collect()
}

/// The time of a repeating event's file named `rid` (`Turn::rid`), where it is
/// now; None when the series no longer holds it (left out, or timed otherwise
/// since). A time moved far from its first start is found through its own
/// RECURRENCE-ID: a year either side.
/// The RECURRENCE-ID of the time `rid` names; none naming it, of the time
/// that now starts at the instant `rid` says: a card shows a moved time at its
/// new start, from which `rid_of_start` makes a RECURRENCE-ID no time has
/// (review 9 R9-6). `rid` as given when neither.
pub fn rid_named_or_moved(text: &str, rid: &str, zone: &TimeZone) -> String {
    if rid.is_empty() || turn_named(text, rid, zone).is_some() {
        return rid.to_string();
    }
    let Some((at, _)) = rid_instant(rid, zone) else { return rid.to_string() };
    turns(text, at - 86_400, at + 86_400, zone).into_iter().find(|t| t.start == at).map_or_else(|| rid.to_string(), |t| t.rid)
}

pub fn turn_named(text: &str, rid: &str, zone: &TimeZone) -> Option<Turn> {
    let named = |found: Vec<Turn>| found.into_iter().find(|t| t.rid == rid);
    let (around, _) = rid_instant(rid, zone)?;
    let day = 2 * 86_400;
    named(turns(text, around - day, around + day, zone)).or_else(|| {
        let year = 366 * 86_400;
        text.contains("RECURRENCE-ID").then(|| named(turns(text, around - year, around + year, zone))).flatten()
    })
}

/// Everything between `from` and `to`, from every calendar, by start; those
/// you declined marked (`declined`), by your accounts' addresses.
pub fn occurrences(from: i64, to: i64) -> Vec<Occurrence> {
    occurrences_in(from, to, &crate::files::Pass::new())
}

/// `occurrences`, in a pass (`files::Pass`): each calendar's folder asked of the disk once.
pub fn occurrences_in(from: i64, to: i64, pass: &crate::files::Pass) -> Vec<Occurrence> {
    let zone = crate::zone::current();
    let own = own_addresses_in(pass);
    // The calendars that take events (a task list's tasks are the task views'; its tasks show here by their time blocks),
    // but the calendars of busy blocks Sioul keeps from them for your availabilities (`availability::mirror_places`).
    let mirrors = crate::availability::mirror_places();
    let own_time = crate::own_time::current();
    // The configuration read once for every calendar's marks.
    let config = crate::agendas::read_config();
    let calendars: Vec<(Collection, crate::agendas::Marks)> = vdir::collections_in(Kind::Calendars, pass)
        .into_iter()
        .filter(|c| c.holds("VEVENT") && !mirrors.iter().any(|(account, id)| c.account == *account && c.id == *id))
        .map(|calendar| {
            let marks = crate::agendas::marks_of_in(&calendar, &config, pass);
            (calendar, marks)
        })
        .collect();
    // Each calendar listed once, then its files read on the process's pool
    // (`pool`): the first read of a process opens every calendar file.
    let files: Vec<(usize, PathBuf, crate::files::Metadata)> = calendars.iter().enumerate().flat_map(|(i, (calendar, _))| calendar.items_with_metadata_in(pass).into_iter().map(move |(path, meta)| (i, path, meta))).collect();
    let mut all: Vec<Occurrence> = crate::pool::map(&files, |(i, path, meta)| {
        let (calendar, marks) = &calendars[*i];
        file_occurrences_listed_in(path, meta, calendar, marks, from, to, &zone, &own, &own_time, pass)
    })
    .into_iter()
    .flatten()
    .collect();
    // Your answers, by your accounts' addresses: an invitation needs you once accepted, none once declined.
    if all.iter().any(|e| !e.attendees.is_empty()) {
        mark_answers(&mut all, &own);
    }
    crate::agendas::Care::of(&config).mark_blocks(&mut all, pass);
    // An appointment's time kept around it from its legs, while it has some (part E):
    // the plan, the day, quiet time, pauses, health, reach and the reminders all read it here.
    crate::anchors::mark(&mut all);
    all.sort_by(|a, b| (a.start, a.all_day == false, &a.summary).cmp(&(b.start, b.all_day == false, &b.summary)));
    all
}

/// Whether an event's text is a meeting with others (`meeting_with_others`),
/// you being your accounts' addresses (`own_addresses`).
pub fn with_others(text: &str) -> bool {
    meeting_with_others(text, &own_addresses())
}

/// Whether an event is a meeting with others (decision 18 of the unified
/// agenda): one of its events (the series, or one time of it changed) names
/// a guest other than its organizer when the organizer is you (another of
/// your own addresses counts: inviting your other address is a real
/// invitation, TODO 5at), a guest who is not you when it names no organizer,
/// or an organizer who is not you beside a guest, you included. Its server tells every guest of any change (RFC 6638), so
/// it is never moved, deleted, nor changed but for Sioul's own lines
/// (`may_change`). An organizer alone tells nobody of a change (your own
/// Google events, a shared calendar's): none; nor is an alarm's recipient a
/// guest (RFC 5545 §3.6.6 puts one in every EMAIL alarm). `own`: your
/// addresses, in lower case. Its organizer is its first ORGANIZER line, as a
/// server reads it, and yours only as a `mailto:` URI of your address; one
/// naming two organizers beside a guest is someone else's; a task's
/// organizer and guests count as an event's (review of 1e8551e, F7, F15, F16).
pub fn meeting_with_others(text: &str, own: &[String]) -> bool {
    let yours = |value: &str| {
        let at = address(value).trim().to_lowercase();
        !at.is_empty() && own.contains(&at)
    };
    scheduled_parts(text).iter().any(|part| {
        let organizer = part.organizers.first().map(|o| organizer_is_you(o, own));
        // Yours: any guest but the organizer's own address is someone it tells (`tells`).
        let others = match part.organizers.first().filter(|o| organizer_is_you(o, own)) {
            Some(o) => part.guests.iter().any(|g| tells(g, o, own)),
            None => part.guests.iter().any(|g| !yours(g)),
        };
        let guests = !part.guests.is_empty();
        others || (guests && (organizer == Some(false) || part.organizers.len() > 1))
    })
}

/// Whether an event's text, kept in a calendar whose account is known by
/// the addresses `here` (`account_addresses`), is a guest's copy of a
/// meeting: its organizer is none of `here`, and one of its guests is. The
/// copy your other address keeps of a meeting one of your addresses
/// organizes is such a copy (TODO 5at): it is answered from there, never
/// organized from there (`organized_meeting_at`). Never one when `here` is
/// unknown (a calendar of this device's own, an account with no address).
pub fn guest_copy(text: &str, here: &[String]) -> bool {
    if here.is_empty() {
        return false;
    }
    let at = |value: &str| address(value).trim().to_lowercase();
    scheduled_parts(text).iter().any(|part| {
        part.organizers.first().is_some_and(|o| {
            let by = at(o);
            !by.is_empty() && !here.contains(&by)
        }) && part.guests.iter().any(|g| here.contains(&at(g)))
    })
}

/// An address you may send an invitation from, and the mail account that
/// sends it (`sending_addresses`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SendingAddress {
    /// In lower case.
    pub address: String,
    /// The mail account's id.
    pub account: String,
}

/// The addresses you may send an invitation from, as the event form's From
/// offers them where Sioul's own mail tells the guests (10 December 2026):
/// each mail account's own address (`Account::syncs`), then the other
/// addresses a calendar server lists for you beside it, its aliases
/// (`calendar-user-address-set`, kept in `scheduling.toml`): those its own
/// server lists, and those another account's server lists beside this
/// account's address (the same person on one server, a calendar account kept
/// apart from its mail). Each address once, with the first account that
/// sends it; only mail addresses, never a principal's URL.
pub fn sending_addresses(config: &crate::config::Config) -> Vec<SendingAddress> {
    let mail_like = |a: &str| a.split_once('@').is_some_and(|(user, domain)| !user.is_empty() && domain.contains('.')) && !a.contains('/') && !a.contains(':');
    let mut out: Vec<SendingAddress> = Vec::new();
    let mut add = |address: &str, account: &str| {
        let address = address.trim().trim_start_matches("mailto:").trim().to_lowercase();
        if mail_like(&address) && !out.iter().any(|s| s.address == address) {
            out.push(SendingAddress { address, account: account.to_string() });
        }
    };
    let mail: Vec<&crate::config::Account> = config.accounts.iter().filter(|a| a.syncs()).collect();
    for account in &mail {
        if let Some(address) = account.address.as_deref() {
            add(address, &account.id);
        }
    }
    for account in &mail {
        let Some(own) = account.address.as_deref().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()) else { continue };
        for listed in std::iter::once(account.id.as_str()).chain(config.every_account().map(|a| a.id.as_str()).filter(|id| *id != account.id)) {
            let known = account_addresses(config, listed);
            if listed == account.id || known.contains(&own) {
                for alias in &known {
                    add(alias, &account.id);
                }
            }
        }
    }
    out
}

/// The addresses the account `account` is known by, in lower case: its own
/// address, and those its calendar server lists for it (`scheduling_path`).
/// Empty for an account with neither (a calendar of this device's own).
pub fn account_addresses(config: &crate::config::Config, account: &str) -> Vec<String> {
    account_addresses_in(config, account, &crate::files::Pass::new())
}

/// `account_addresses`, in a pass (`files::Pass`).
pub fn account_addresses_in(config: &crate::config::Config, account: &str, pass: &crate::files::Pass) -> Vec<String> {
    #[derive(serde::Deserialize, Default)]
    struct Said {
        #[serde(default)]
        addresses: Vec<String>,
    }
    let mut out: Vec<String> = Vec::new();
    let mut add = |address: &str| {
        let address = address.trim().trim_start_matches("mailto:").trim().to_lowercase();
        if !address.is_empty() && !out.contains(&address) {
            out.push(address);
        }
    };
    if let Some(address) = config.every_account().find(|a| a.id == account).and_then(|a| a.address.as_deref()) {
        add(address);
    }
    let said: Said = pass.read_to_string(scheduling_path(account)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    for address in &said.addresses {
        add(address);
    }
    out
}

/// `guest_copy` for the file at `path`, its calendar's account's addresses
/// read here (`account_addresses`); false for a file of no calendar.
pub fn guest_copy_at(path: &Path, text: &str) -> bool {
    let Some((account, _)) = vdir::calendar_of(path) else { return false };
    guest_copy(text, &account_addresses(&crate::agendas::read_config(), &account))
}

/// Whether an invitation (`text`, its calendar part) that came to your
/// address `me` is one from another of your addresses (`own`) to that one
/// (TODO 5at): its organizer is one of yours, not `me`, and `me` is among its
/// guests. It is answered as any invitation to `me` is, never adopted as a
/// meeting you organize (`organized::adopt`).
pub fn from_your_other_address(text: &str, me: &str, own: &[String]) -> bool {
    let me = me.trim().to_lowercase();
    let at = |value: &str| address(value).trim().to_lowercase();
    !me.is_empty()
        && scheduled_parts(text).iter().any(|part| {
            part.organizers.first().is_some_and(|o| organizer_is_you(o, own) && at(o) != me) && part.guests.iter().any(|g| at(g) == me)
        })
}

/// The address an invitation that came to an account asks (`here`: the
/// account's addresses, `account_addresses`; `fallback`: its own address):
/// that address when the invitation names it as a guest beside another
/// organizer, else the first of its guests among `here` that is not its
/// organizer's address (another address of the same account: review of
/// the care-invites branch, B2), else `fallback`. The answer goes as it:
/// its line in the REPLY, its From.
pub fn invited_as(text: &str, here: &[String], fallback: &str) -> String {
    let at = |value: &str| address(value).trim().to_lowercase();
    let own = fallback.trim().to_lowercase();
    let mut first = None;
    for part in scheduled_parts(text) {
        let by = part.organizers.first().map(|o| at(o)).unwrap_or_default();
        for guest in part.guests.iter().map(|g| at(g)).filter(|g| !g.is_empty() && *g != by) {
            if guest == own {
                return fallback.trim().to_string();
            }
            if first.is_none() && here.contains(&guest) {
                first = Some(guest);
            }
        }
    }
    first.unwrap_or_else(|| fallback.trim().to_string())
}

/// The writable calendars a new event may go into, as `default_calendar_of` takes them.
fn writable_calendars() -> Vec<Collection> {
    // Never a calendar of busy blocks Sioul keeps for your availability.
    let mirrors = crate::availability::mirror_places();
    vdir::collections(Kind::Calendars).into_iter().filter(|c| !c.read_only && c.takes("VEVENT") && !mirrors.iter().any(|(a, id)| *a == c.account && *id == c.id)).collect()
}

/// The calendar where the copy of a meeting one of your addresses organizes
/// goes when another of them, `me`, accepts it and this device holds no copy
/// yet (review of the care-invites branch, B1): a writable calendar (the
/// one chosen for new events first, `chosen`) of an account known by `me`
/// and not by the meeting's organizer, where the copy reads as a guest's
/// (`guest_copy`). None when no such calendar is here: any other would read
/// the copy as a meeting you organize, and its server would invite again.
pub fn guest_calendar_of(config: &crate::config::Config, chosen: Option<&str>, text: &str, me: &str) -> Option<Collection> {
    let me = me.trim().to_lowercase();
    let fits = |c: &Collection| {
        let here = account_addresses(config, &c.account);
        here.contains(&me) && guest_copy(text, &here)
    };
    let writable: Vec<Collection> = writable_calendars().into_iter().filter(fits).collect();
    chosen.and_then(|id| writable.iter().find(|c| format!("{}/{}", c.account, c.id) == id)).or(writable.first()).cloned()
}

/// `guest_calendar_of` with the configuration as it stands.
pub fn guest_calendar(text: &str, me: &str) -> Option<Collection> {
    let config = crate::agendas::read_config();
    let chosen = config.agenda.calendar.clone().filter(|c| !c.trim().is_empty());
    guest_calendar_of(&config, chosen.as_deref(), text, me)
}

/// Your addresses as a guest's copy at `path` reads them (`guest_copy_at`):
/// its organizer's address taken out, so that its organizer's updates and
/// cancellations reach it as anyone's do (`answered_into`, `cancellation`).
/// `own` as it is for any other file.
pub fn own_for(path: &Path, text: &str, own: &[String]) -> Vec<String> {
    if !guest_copy_at(path, text) {
        return own.to_vec();
    }
    let by: Vec<String> = scheduled_parts(text).iter().filter_map(|p| p.organizers.first()).map(|o| address(o).trim().to_lowercase()).collect();
    own.iter().filter(|a| !by.contains(a)).cloned().collect()
}

/// `organized_meeting` for the file at `path`: never a guest's copy kept by
/// another of your addresses (`guest_copy_at`), which is answered, not organized.
pub fn organized_meeting_at(path: &Path, text: &str, own: &[String]) -> bool {
    organized_meeting(text, own) && !guest_copy_at(path, text)
}

/// One part of a calendar's text a server schedules (RFC 6638 §3.2: a VEVENT
/// or a VTODO, the series or one time of it): its ORGANIZER lines' values and
/// its ATTENDEE lines' values, in order; its own alarms aside, whose
/// recipients are no guests.
struct ScheduledPart {
    event: bool,
    organizers: Vec<String>,
    guests: Vec<String>,
}

/// Every VEVENT and VTODO of a text (`ScheduledPart`), in order.
fn scheduled_parts(text: &str) -> Vec<ScheduledPart> {
    let (mut out, mut inside, mut nested): (Vec<ScheduledPart>, bool, usize) = (Vec::new(), false, 0);
    for line in lines::unfold(text) {
        let name = lines::name(&line);
        let value = lines::value(&line);
        match name.as_str() {
            "BEGIN" if !inside => {
                let what = value.trim().to_ascii_uppercase();
                if what == "VEVENT" || what == "VTODO" {
                    (inside, nested) = (true, 0);
                    out.push(ScheduledPart { event: what == "VEVENT", organizers: Vec::new(), guests: Vec::new() });
                }
            }
            "BEGIN" => nested += 1,
            "END" if inside && nested > 0 => nested -= 1,
            "END" if inside => inside = false,
            "ORGANIZER" if inside && nested == 0 => out.last_mut().into_iter().for_each(|p| p.organizers.push(value.to_string())),
            "ATTENDEE" if inside && nested == 0 => out.last_mut().into_iter().for_each(|p| p.guests.push(value.to_string())),
            _ => {}
        }
    }
    // A task that names no organizer is no scheduling object (RFC 6638 §3.1;
    // sabre's ITip broker sends nothing without one): its ATTENDEE lines say
    // whom it is assigned to (`tasks::Assignee`), never guests. One with an
    // organizer is someone's scheduled task, a meeting as before (F16).
    for part in out.iter_mut().filter(|p| !p.event && p.organizers.is_empty()) {
        part.guests.clear();
    }
    out
}

/// Whether an ORGANIZER's value names you: a `mailto:` URI of one of your
/// addresses (`own`, in lower case), as a scheduling server compares calendar
/// users (RFC 6638 §2.4.1); a value without the scheme is no one you can
/// tell, and never you (review of 1e8551e, F15).
fn organizer_is_you(value: &str, own: &[String]) -> bool {
    let value = value.trim();
    value.get(..7).is_some_and(|scheme| scheme.eq_ignore_ascii_case("mailto:")) && {
        let at = value[7..].trim().to_lowercase();
        !at.is_empty() && own.contains(&at)
    }
}

/// Whether a server would schedule an event for you (RFC 6638 §3.2.1): one of
/// its parts names a guest other than its organizer beside an ORGANIZER
/// naming one of your addresses, any of its lines, written as a URI or not
/// (another of your addresses is such a guest: TODO 5at). Only the
/// organizer's door writes one (`may_organize`); every other writer refuses
/// it (`may_change`, `guard`), never someone else's meeting that names you a
/// guest, which is added as before (review of 1e8551e, F8).
pub fn scheduled_for_you(text: &str, own: &[String]) -> bool {
    let named = |value: &str| {
        let at = address(value).trim().to_lowercase();
        !at.is_empty() && own.contains(&at)
    };
    scheduled_parts(text).iter().any(|part| part.organizers.iter().any(|o| named(o) && part.guests.iter().any(|g| tells(g, o, own))))
}

/// Whether a guest of a meeting organized by `organizer`, one of your
/// addresses, is someone it tells: anyone not yours, or another mail
/// address of yours (TODO 5at); never the organizer's own address, nor
/// another form of one of yours (a principal URL, a `urn:` your server
/// lists), which names you as before (review of the care-invites branch, B4).
fn tells(guest: &str, organizer: &str, own: &[String]) -> bool {
    let at = address(guest).trim().to_lowercase();
    if at.is_empty() || !own.contains(&at) {
        return true;
    }
    let mail = guest.trim().get(..7).is_some_and(|p| p.eq_ignore_ascii_case("mailto:"));
    mail && at != address(organizer).trim().to_lowercase()
}

/// How many guests an event names, as the rule reads them
/// (`meeting_with_others`): the ATTENDEE lines of its events (the series and
/// each time of it changed), each address once, never an alarm's recipient
/// (review of 36002ea, low 26).
pub fn guests(text: &str) -> usize {
    let (mut inside, mut nested) = (false, 0usize);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for line in lines::unfold(text) {
        let name = lines::name(&line);
        match name.as_str() {
            "BEGIN" if !inside => inside = lines::value(&line).trim().eq_ignore_ascii_case("VEVENT"),
            "BEGIN" => nested += 1,
            "END" if inside && nested > 0 => nested -= 1,
            "END" if inside => inside = false,
            "ATTENDEE" if inside && nested == 0 => {
                seen.insert(address(lines::value(&line)).trim().to_lowercase());
            }
            _ => {}
        }
    }
    seen.len()
}

/// Where an account's calendar server's word on its scheduling is kept
/// (`sioul_sync::scheduling`): its `addresses`, your principal's
/// `calendar-user-address-set` there.
fn scheduling_path(account: &str) -> std::path::PathBuf {
    crate::config::state_dir().join("dav").join(account).join("scheduling.toml")
}

/// Your addresses, in lower case: every account's of the configuration
/// (those switched off too), and every address a calendar server of yours
/// says it knows you by (`scheduling_path`: its `addresses`): a server
/// schedules for those, so Sioul reads them as you too (second review of the
/// organizer's door, N5). Each once, in that order.
pub fn addresses_of(config: &crate::config::Config) -> Vec<String> {
    #[derive(serde::Deserialize, Default)]
    struct Said {
        #[serde(default)]
        addresses: Vec<String>,
    }
    let mut out: Vec<String> = Vec::new();
    let mut add = |address: &str| {
        let address = address.trim().trim_start_matches("mailto:").trim().to_lowercase();
        if !address.is_empty() && !out.contains(&address) {
            out.push(address);
        }
    };
    for account in config.every_account() {
        if let Some(address) = &account.address {
            add(address);
        }
    }
    for account in config.every_account() {
        let said: Said = crate::files::read_to_string(scheduling_path(&account.id)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        for address in &said.addresses {
            add(address);
        }
    }
    out
}

/// Your addresses (`addresses_of`) and your language, from the
/// configuration and your servers' words: read again only when one of their
/// files changed (a look at the configuration's time a call; at your
/// servers' words, which change once a day at most, every few seconds).
fn own() -> (Vec<String>, String) {
    own_in(&crate::files::Pass::new())
}

/// `own`, its files' times asked in a pass (`files::Pass`).
fn own_in(pass: &crate::files::Pass) -> (Vec<String>, String) {
    type Times = Vec<(std::path::PathBuf, Option<std::time::SystemTime>)>;
    type Kept = Option<(Times, std::time::Instant, Vec<String>, String)>;
    static OWN: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
    const SERVERS_EVERY: std::time::Duration = std::time::Duration::from_secs(5);
    let time = |path: &Path| pass.metadata(path).and_then(|m| m.modified()).ok();
    let path = crate::config::default_path();
    // Copied under the lock, the files looked at and read outside it (the rule of 15
    // December 2026; I/O audit #12): another thread asking meanwhile never waits for a read.
    let kept = OWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    if let Some((times, looked, addresses, language)) = kept
        && times.first().is_some_and(|(at, when)| *at == path && time(at) == *when)
    {
        if looked.elapsed() < SERVERS_EVERY {
            return (addresses, language);
        }
        if times.iter().skip(1).all(|(at, when)| time(at) == *when) {
            // Still as looked: the look's time renewed, unless another thread kept a newer reading meanwhile.
            if let Some(now) = OWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut()
                && now.0 == times
            {
                now.1 = std::time::Instant::now();
            }
            return (addresses, language);
        }
    }
    // Each file's time taken before it is read (the configuration here, the servers' words
    // before `addresses_of` reads them): a reading older than its stamp is never kept under a
    // newer one, so a race costs one more read, never a stale cache (review 97 R97-8).
    let config_time = time(&path);
    let config = crate::config::Config::load(&path).ok();
    let mut times: Times = vec![(path.clone(), config_time)];
    times.extend(config.iter().flat_map(|c| c.every_account().map(|a| scheduling_path(&a.id))).map(|p| {
        let when = time(&p);
        (p, when)
    }));
    let addresses = config.as_ref().map(addresses_of).unwrap_or_default();
    let language = config.and_then(|c| c.language).unwrap_or_else(crate::i18n::system_language);
    *OWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((times, std::time::Instant::now(), addresses.clone(), language.clone()));
    (addresses, language)
}

/// Sentences in your language (`own`), one translator kept for it: each
/// read of the calendars (the agenda's, an agent's) and the sync's words
/// for a meeting's guests ask for them.
pub fn translator() -> std::sync::Arc<crate::i18n::Translator> {
    type Kept = Option<(String, std::sync::Arc<crate::i18n::Translator>)>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(None);
    let language = own().1;
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match kept.as_ref() {
        Some((had, tr)) if *had == language => std::sync::Arc::clone(tr),
        _ => {
            let tr = std::sync::Arc::new(crate::i18n::Translator::new(&language));
            *kept = Some((language, std::sync::Arc::clone(&tr)));
            tr
        }
    }
}

/// Your addresses, in lower case (`own`): an organizer or a guest that is one of them is you.
pub fn own_addresses() -> Vec<String> {
    own_addresses_in(&crate::files::Pass::new())
}

/// `own_addresses`, in a pass (`files::Pass`).
pub fn own_addresses_in(pass: &crate::files::Pass) -> Vec<String> {
    #[cfg(feature = "test-hooks")]
    if !test_hooks() {
        return Vec::new();
    }
    #[cfg(any(test, feature = "test-hooks"))]
    if let Some(own) = OWN_HERE.with(|here| here.borrow().clone()) {
        return own;
    }
    own_in(pass).0
}

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    /// Your addresses for one test's thread, its configuration aside.
    static OWN_HERE: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// Your addresses for this test's thread alone (none: as the configuration says).
#[cfg(any(test, feature = "test-hooks"))]
pub fn own_addresses_here(own: Option<&[&str]>) {
    OWN_HERE.with(|here| *here.borrow_mut() = own.map(|o| o.iter().map(|a| a.to_lowercase()).collect()));
}

/// What an event's writer does to its file (`may_change`).
#[derive(Debug, Clone, Copy)]
pub enum Change<'a> {
    /// Its times moved (a drag, "This time only" too), or the file moved to another calendar.
    Move,
    /// Taken out, or one time of it left out (EXDATE).
    Delete,
    /// Written anew as this text: the form, the reminder, a checklist, a tie, a block's own change.
    Write(&'a str),
}

/// Why an event's writer leaves its file as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Its calendar can only be read: its sync never sends a change.
    ReadOnly,
    /// A meeting with others (`meeting_with_others`): its organizer's.
    WithOthers,
    /// An event where tasks only go (a task list): its server refuses it at
    /// every sync (27 October 2026: an event written into a task list).
    TasksOnly,
    /// A task where events only go.
    EventsOnly,
    /// A busy time of an agenda for its availability only (`agendas`): never
    /// written, and nothing more of it is known here. Said by the views;
    /// its writers refuse it as read only.
    Availability,
    /// A write naming you the organizer of guests (`scheduled_for_you`):
    /// its server would invite them; the event's form alone invites, through
    /// the organizer's door, which says first who hears of it.
    Organizes,
}

impl Refusal {
    /// The message that says it, by what was asked.
    pub fn word(self, change: &Change) -> &'static str {
        match (self, change) {
            (Refusal::ReadOnly, _) => "agenda-read-only",
            (Refusal::WithOthers, Change::Delete) => "event-delete-with-others",
            (Refusal::WithOthers, _) => "event-change-with-others",
            (Refusal::TasksOnly, _) => "agenda-tasks-only",
            (Refusal::EventsOnly, _) => "agenda-events-only",
            (Refusal::Availability, _) => "agenda-availability-only",
            (Refusal::Organizes, _) => "event-organizes-guests",
        }
    }
}

/// The one rule of every writer of an event's file (the unified agenda's
/// §3.5), `text` the file as it is now: a calendar you only read refuses
/// everything; a meeting with others refuses every write, its move and its
/// removal: its server tells every guest of any change to it (RFC 6638),
/// Sioul's own lines included, which an older Sioul wrote there. What is
/// yours about it (the time kept around it, its costs and gain, your
/// reminder) is kept in your own file (`own_time`, decision 18, part 4).
/// Answering its invitation is no such writer (`vdir::store_item`). Nor is
/// a write that makes you the organizer of guests (`change` writing them in,
/// `scheduled_for_you`): its server would invite them, which your own act
/// alone may ask, through the organizer's door (`may_organize`, 5 November
/// 2026); someone else's meeting naming you a guest is written as before
/// (review of 1e8551e, F8).
pub fn may_change(text: &str, read_only: bool, own: &[String], change: Change) -> Result<(), Refusal> {
    if read_only {
        return Err(Refusal::ReadOnly);
    }
    if meeting_with_others(text, own) {
        return Err(Refusal::WithOthers);
    }
    if let Change::Write(new) = change
        && scheduled_for_you(new, own)
    {
        return Err(Refusal::Organizes);
    }
    Ok(())
}

/// Whether every event of a text that names a guest names you as its
/// organizer (`own`: your addresses, in lower case): a meeting you organize,
/// or an event of no guest; false for a text that holds no event. An event
/// with a guest and no organizer is no one's you can tell, as
/// `meeting_with_others` reads it. Its organizer is yours only as a
/// `mailto:` URI of your address (F15); a part naming two organizers is
/// malformed and never yours, nor are parts naming different organizers
/// (sabre reads the first line alone: F7); a task's guests count as an
/// event's (F16, review of 1e8551e).
pub fn organized_by_you(text: &str, own: &[String]) -> bool {
    let parts = scheduled_parts(text);
    if !parts.iter().any(|p| p.event) {
        return false;
    }
    let mut named: Vec<String> = Vec::new();
    for part in &parts {
        if part.organizers.len() > 1 {
            return false;
        }
        let organizer = part.organizers.first();
        if !part.guests.is_empty() && !organizer.is_some_and(|o| organizer_is_you(o, own)) {
            return false;
        }
        if let Some(o) = organizer {
            let at = address(o).trim().to_lowercase();
            if !named.contains(&at) {
                named.push(at);
            }
        }
    }
    named.len() <= 1
}

/// Whether an event is a meeting you organize: a meeting with others
/// (`meeting_with_others`) whose every event with a guest names you as its
/// organizer (`organized_by_you`). Through the organizer's door alone.
pub fn organized_meeting(text: &str, own: &[String]) -> bool {
    meeting_with_others(text, own) && organized_by_you(text, own)
}

/// The organizer's door's rule (decision 7 of the event card, 5 November
/// 2026): an event you organize may be written, its guests added or taken
/// out, its times, place or title changed, or it may be taken out (`new`
/// none), when it is yours to organize before and after (`organized_by_you`),
/// in a calendar you may write. Every other writer keeps `may_change`, which
/// refuses any meeting with others; this rule serves your own acts alone
/// (`guard_organized`). With none of your addresses known, nothing is yours.
pub fn may_organize(old: Option<&str>, new: Option<&str>, read_only: bool, own: &[String]) -> Result<(), Refusal> {
    if read_only {
        return Err(Refusal::ReadOnly);
    }
    if own.is_empty() {
        return Err(Refusal::WithOthers);
    }
    match (old, new) {
        // The door changes an event or takes it out: nothing out of nothing.
        (None, None) => Err(Refusal::WithOthers),
        (Some(old), _) if !organized_by_you(old, own) => Err(Refusal::WithOthers),
        (_, Some(new)) if !organized_by_you(new, own) => Err(Refusal::WithOthers),
        _ => Ok(()),
    }
}

/// Whether this program opened the organizer's door (`open_organizer_door`).
static ORGANIZER_DOOR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(any(test, feature = "test-hooks"))]
thread_local! {
    /// The door opened for one test's thread alone: the tests of a closed
    /// door run beside it.
    static ORGANIZER_DOOR_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Opens the organizer's door for this program (`guard_organized`): Sioul's
/// window alone, where each write through it is your own act. `sioul`,
/// `sioul mcp` (agents) and every other program leave it closed, and the
/// door refuses them whatever they ask; the sync never calls it (`agenda`
/// tests, `the_organizers_door_is_the_persons_alone`).
pub fn open_organizer_door() {
    ORGANIZER_DOOR.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The organizer's door opened or shut for this test's thread alone.
#[cfg(any(test, feature = "test-hooks"))]
pub fn open_organizer_door_here(open: bool) {
    ORGANIZER_DOOR_HERE.with(|here| here.set(open));
}

fn organizer_door_open() -> bool {
    #[cfg(feature = "test-hooks")]
    if !test_hooks() {
        return false;
    }
    #[cfg(any(test, feature = "test-hooks"))]
    if ORGANIZER_DOOR_HERE.with(std::cell::Cell::get) {
        return true;
    }
    ORGANIZER_DOOR.load(std::sync::atomic::Ordering::SeqCst)
}

thread_local! {
    /// Whether this thread writes as an extension's door now (`as_extension_door`).
    static EXTENSION_DOOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `write` as an extension's door (`extensions::door`, on this thread
/// alone, until it returns): the person's own word on an agenda, read only or
/// its availability only, does not refuse its writes (26 November 2026:
/// whose an agenda is decides what reaches the person, who may write it is
/// apart, and the person chose that calendar for the extension); its server's
/// read-only, a subscription, a meeting with others and every other rule of
/// `guard` still do.
pub(crate) fn as_extension_door<T>(write: impl FnOnce() -> T) -> T {
    struct Was(bool);
    impl Drop for Was {
        fn drop(&mut self) {
            EXTENSION_DOOR.with(|door| door.set(self.0));
        }
    }
    let _was = Was(EXTENSION_DOOR.with(|door| door.replace(true)));
    write()
}

/// The `test-hooks` feature, its mark kept in every program and library
/// built with it, for `tools/check-test-marks.sh` to find whatever else that
/// build holds (review of 1e8551e, F17): never in Sioul's builds.
#[cfg(feature = "test-hooks")]
fn test_hooks() -> bool {
    !std::hint::black_box("SIOUL_TEST_BUILD_HOOKS: this build sets your addresses and the organizer's door for one test's thread").is_empty()
}

/// `may_organize` for the file at `path` as it is now, `new` what it becomes
/// (none: taken out): the organizer's door's last word (`vdir::write_organized`,
/// `vdir::remove_organized`). Refused in a program that did not open the door
/// (`open_organizer_door`), for a file of no calendar, and for an event where
/// tasks only go, as `guard` refuses it.
pub fn guard_organized(path: &Path, new: Option<&str>) -> Result<(), Refusal> {
    if !organizer_door_open() {
        return Err(Refusal::WithOthers);
    }
    let Some(read_only) = vdir::calendar_read_only(path) else { return Err(Refusal::WithOthers) };
    if new.is_some() && vdir::calendar_takes(path, "VEVENT") == Some(false) {
        return Err(Refusal::TasksOnly);
    }
    let old = crate::files::read_to_string(path).ok();
    // A guest's copy kept by another of your addresses: answered there, never organized (TODO 5at).
    if old.iter().map(String::as_str).chain(new).any(|text| guest_copy_at(path, text)) {
        return Err(Refusal::WithOthers);
    }
    may_organize(old.as_deref(), new, read_only, &own_addresses())
}

/// `may_change` for the file at `path` as it is now, its calendar's
/// read-only mark and your addresses read here: every writer's last word
/// (`vdir::write_item`, `remove_item`, `move_item`, `replace_items`). A file
/// of no calendar (a contact) passes; a task passes but in a calendar or a
/// list you only read; a new event is refused in a calendar you only read,
/// and when it names you its organizer beside guests (an event you organize
/// goes through the organizer's door, `guard_organized`). What holds no event, before and after, is asked nothing more than
/// its read: no sync state parsed, no address asked (review of 36002ea,
/// can-wait 13). A calendar you only read is one its server keeps so, or one
/// whose agenda you keep read only or for its availability (`agendas`); for
/// an extension's door (`as_extension_door`), its server's word alone.
pub fn guard(path: &Path, change: Change) -> Result<(), Refusal> {
    // A file of no calendar's folder (a contact): nothing read (the check of ef8c0ca, low 21).
    let read_only = if EXTENSION_DOOR.with(std::cell::Cell::get) { vdir::calendar_server_read_only(path) } else { vdir::calendar_read_only(path) };
    let Some(read_only) = read_only else { return Ok(()) };
    // Never an event where tasks only go, nor a task where events only go:
    // its server would refuse it at every sync, and say it to nobody here.
    // What the calendar declares decides, as for the views that offer it (`Collection::takes`).
    if let Change::Write(new) = change {
        if holds_event(new) && vdir::calendar_takes(path, "VEVENT") == Some(false) {
            return Err(Refusal::TasksOnly);
        }
        if new.lines().any(|line| line.trim().eq_ignore_ascii_case("BEGIN:VTODO")) && vdir::calendar_takes(path, "VTODO") == Some(false) {
            return Err(Refusal::EventsOnly);
        }
    }
    let old = crate::files::read_to_string(path).ok().filter(|text| holds_event(text));
    let new_event = matches!(change, Change::Write(new) if holds_event(new));
    if old.is_none() && !new_event {
        // A task too stays as it is in a calendar or a list you only read, by its
        // server's rights or by your word on its agenda (`agendas`, 4 November 2026).
        return if read_only { Err(Refusal::ReadOnly) } else { Ok(()) };
    }
    match (old, change) {
        (Some(text), change) => may_change(&text, read_only, &own_addresses(), change),
        (None, Change::Write(_)) if read_only => Err(Refusal::ReadOnly),
        // A new event naming you its organizer beside guests: its server would
        // invite them (`may_change`); someone else's (a booking, an invitation's
        // file) is added as before (review of 1e8551e, F8).
        (None, Change::Write(new)) if scheduled_for_you(new, &own_addresses()) => Err(Refusal::Organizes),
        _ => Ok(()),
    }
}

/// Whether a calendar's text holds an event: a line BEGIN:VEVENT, in any
/// case, as `meeting_with_others` and the calendars' reader take it (review
/// of 36002ea, low 26).
fn holds_event(text: &str) -> bool {
    text.lines().any(|line| line.trim().eq_ignore_ascii_case("BEGIN:VEVENT"))
}

/// A refusal in your language (`own`), by what was asked.
pub fn said(refusal: Refusal, change: &Change) -> String {
    translator().text(refusal.word(change), None)
}

/// The calendars' occurrences as items of the one model of time
/// (`timeline::Item`): each an event, or a task's time block once its task
/// is known here (`mark_tasks`; a block given a guest stays an event, a
/// meeting with others). What may change each is its writers' own rule
/// (`may_change`): nothing in a calendar you only read, nothing of a meeting
/// with others but your own lines; a whole day is never dragged; a block is
/// changed as its task (its Edit is the task's) and never deleted here (its
/// task lets the plan place it instead). An event's margins are its lighter
/// ends. `errand` says whether a task (by UID) is a health errand: its block
/// is health's, never an agent's (`health::is_errand`).
pub fn items(occurrences: &[Occurrence], zone: &TimeZone, errand: &dyn Fn(&str) -> bool) -> Vec<crate::timeline::Item> {
    use crate::timeline::{Can, Certainty, Form, Item, Kind, Move, Privacy, Source, Time, Tone, block_id, event_id};
    // Said once for the whole read: a translator is not made per event.
    let read_only = said(Refusal::ReadOnly, &Change::Move);
    let with_others = said(Refusal::WithOthers, &Change::Move);
    let availability = said(Refusal::Availability, &Change::Move);
    let day = |at: i64| Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    occurrences
        .iter()
        .map(|o| {
            let block = !o.task.is_empty() && !o.with_others;
            // A leg whose appointment was read with it (`anchors::mark`): a quiet line in its lead.
            let leg = !o.leg_of.is_empty() && !block;
            let why = if o.busy {
                availability.clone()
            } else if o.read_only {
                read_only.clone()
            } else if o.with_others && !o.organized {
                with_others.clone()
            } else {
                String::new()
            };
            let free = why.is_empty();
            // A meeting you organize moves through its own door, said first; its checklist stays as its guests read it.
            let tells = free && o.organized;
            let movable = free && !o.all_day;
            let time = if o.all_day {
                Time::Day { date: day(o.start), until: day((o.end - 1).max(o.start)) }
            } else {
                Time::Span { start: o.start - i64::from(o.margins.before) * 60, at: o.start, until: o.end, end: o.end + i64::from(o.margins.after) * 60 }
            };
            Item {
                id: if block { block_id(&o.key, o.start, o.recurring) } else { event_id(&o.key, o.start, o.recurring) },
                kind: if block {
                    Kind::Block
                } else if leg {
                    Kind::Leg
                } else {
                    Kind::Event
                },
                time,
                certainty: if block {
                    Certainty::Held
                } else if leg && o.anchor.as_ref().is_some_and(|a| a.unconfirmed.is_some()) {
                    Certainty::Unconfirmed
                } else {
                    Certainty::Fixed
                },
                source: Source::Calendar { key: o.key.clone(), uid: o.uid.clone(), start: o.start, recurring: o.recurring, calendar: o.calendar.clone(), collection: crate::timeline::collection_of(&o.key), clock: o.clock.clone() },
                can: Can { edit: if block { Form::Task } else { Form::Event }, drag: if movable { Move::Event } else { Move::None }, ends: movable, delete: free && !block, tick: free && !tells, why, tells },
                privacy: if block && errand(&o.task) { Privacy::Health } else { Privacy::Admin },
                title: o.summary.clone(),
                line: String::new(),
                said: String::new(),
                tone: if o.cancelled || o.declined {
                    Tone::Muted
                } else if o.tentative || o.busy {
                    // A busy time of an agenda for availability only: a quiet block, its agenda's name.
                    Tone::Quiet
                } else {
                    Tone::Plain
                },
                colour: o.color.clone(),
                address: if block { crate::links::task_uri(&o.task) } else { crate::links::event_uri(&o.uid) },
                // A meeting with others that is a task's time block is its task's too: kept with it, counted once with it.
                // A leg: its appointment's UID.
                owner: if leg { o.leg_of.clone() } else { o.task.clone() },
                way: None,
                holds_time: o.holds_time(),
            }
        })
        .collect()
}

/// Time blocks shown as the tasks they are, in every agenda alike (the
/// window's, the phone's and the home card, 21 October 2026): a block of a
/// task known here says its task's list; one whose task is not here (deleted,
/// its list off) is an event of its own, as the plan reads it
/// (`blocks::without_blocks`). Tasks themselves are never an agenda's: one
/// shows only by its time block, an event that travels as events do.
pub fn mark_tasks(occurrences: &mut [Occurrence], tasks: &[crate::tasks::Task]) {
    let lists: std::collections::BTreeMap<&str, &str> = tasks.iter().map(|t| (t.uid.as_str(), t.list.as_str())).collect();
    for o in occurrences.iter_mut() {
        match lists.get(o.task.as_str()) {
            Some(list) if !o.task.is_empty() => o.list = (*list).to_string(),
            _ => {
                o.task.clear();
                o.list.clear();
            }
        }
    }
}

/// What the event form gives back. Times are local, in your time zone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventEdit {
    /// What it is (SUMMARY).
    pub title: String,
    /// Where it is (LOCATION).
    #[serde(default)]
    pub location: String,
    /// Where it is, by pointer (places design §2.2): `contact`, a card
    /// (`sioul:contact/<UID>`) with `address`, its address's label; or
    /// `mine`, one of the person's places by id (`me/<id>`, `LOCATION`'s
    /// `ALTREP`). A meeting with others keeps it in the person's own store
    /// (`meeting_lines`, `X-SIOUL-PLACE`), never in the meeting. Left out
    /// (None), kept as the event has it; new words with the same pointer
    /// drop it (they name another place).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<crate::location::Place>,
    /// More words, its checklist with them (DESCRIPTION).
    #[serde(default)]
    pub notes: String,
    /// "2026-10-05T09:00", or "2026-10-05" for a whole day.
    pub start: String,
    /// The same; for whole days, the last day it covers.
    pub end: String,
    /// A whole-day event: its start and end are days.
    #[serde(default)]
    pub all_day: bool,
    /// "", "daily", "weekly", "monthly", "yearly".
    #[serde(default)]
    pub repeat: String,
    /// Every how many of those days, weeks, months or years it comes back
    /// (the rule's INTERVAL), from its first day: 2 is every other day. 0
    /// and 1 are each time.
    #[serde(default)]
    pub every: u32,
    /// How its repeat ends (18 November 2026): "" never, "until" on a day
    /// (`until`), "count" after a number of times (`count`); written as the
    /// rule's UNTIL or COUNT (`rule_line`).
    #[serde(default)]
    pub ends: String,
    /// The last day it may come, for "until": "2027-06-26".
    #[serde(default)]
    pub until: String,
    /// How many times in all, its first included, for "count".
    #[serde(default)]
    pub count: u32,
    /// What it pauses during (`series::Source`): `vacations/<owner>`,
    /// "public", `school/<id>`; none, it pauses for nothing. Sorted, once
    /// each. The window names "my vacations" yours before saving
    /// (`series::MY_VACATIONS`); a word that does not read is passed over.
    #[serde(default)]
    pub pauses: Vec<String>,
    /// Minutes kept before and after it.
    #[serde(default)]
    pub margins: crate::demands::Margins,
    /// What it costs and gives back, 0 to 10 each; none unsaid.
    #[serde(default)]
    pub demands: crate::demands::Demands,
    /// Its reminder before: "" as usual, "none" not this one, "15" minutes before (`reminders::REMIND`).
    #[serde(default)]
    pub remind: String,
    /// The clock its times are on (the form's Clock): "" the time zone Sioul
    /// shows (`zone::current`), written with its TZID as before; "UTC",
    /// written `…Z`; or a zone's name ("America/New_York"), written with its
    /// TZID and its VTIMEZONE. Read from its file (`clock_of_text`), kept
    /// when it is edited unless changed; a whole day has none.
    #[serde(default)]
    pub clock: String,
    /// Where its place is (`GEO`, RFC 5545 §3.8.1.6): "48.8566;2.3522"; ""
    /// for none. Written only when a suggested address was chosen in the
    /// form (the event card's place, 5 November 2026); a place changed
    /// without a point drops it, since it no longer holds.
    #[serde(default)]
    pub geo: String,
    /// Busy (`TRANSP:OPAQUE`) or free (`TRANSP:TRANSPARENT`), as its file
    /// says it; none when its file says neither, so that its kind's own
    /// holds (a time busy, a whole day free, as Google reads it), and from a
    /// caller that does not say it (an agent, an older window, a form whose
    /// switch was not pressed): the file's kept as it is, said or unsaid, so
    /// that no mark is frozen when the event's kind changes (review B6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy: Option<bool>,
    /// It counts as time for you (the owner's decision of 13 December 2026;
    /// docs/areas.md, "Time for you"): its own line `X-SIOUL-FOR-YOU:TRUE`,
    /// written only when said; a meeting with others keeps it in the
    /// person's own file instead (`own_time::Own::for_you`), never in the
    /// meeting. It stays an appointment in every way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_you: bool,
    /// Whether its usual reminder rings (« Sonner », `HOW=RING` on
    /// `X-SIOUL-REMIND`) rather than tells (« Me prévenir »). None from a
    /// caller that does not say it (an older window, an agent): the file's
    /// own kept, never wiped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_rings: Option<bool>,
    /// Its further reminders set by hand, each a when and a how
    /// (`ownremind::Own`, one `X-SIOUL-ALSO-REMIND` line each), in order.
    /// None from a caller that does not say them: the file's own kept,
    /// never wiped; an empty list takes them all off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also_remind: Option<Vec<crate::ownremind::Own>>,
    /// Other programs' alarms (`VALARM`) taken off with ✕, each by its seconds from the start,
    /// as `alarms_of_text` gives it: never read back, and one the file no longer holds
    /// at that time takes nothing off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alarms_off: Vec<i64>,
}

/// Busy or free as an event's main VEVENT says it (its TRANSP); none when it
/// says neither, its kind's own then holding (a time busy, a whole day free).
fn busy_said(component: &ICalendarComponent) -> Option<bool> {
    let transp = text_of(component, &ICalendarProperty::Transp);
    if transp.eq_ignore_ascii_case("TRANSPARENT") {
        Some(false)
    } else if transp.eq_ignore_ascii_case("OPAQUE") {
        Some(true)
    } else {
        None
    }
}

/// An event's own clock, as its first DTSTART writes it (`EventEdit::clock`):
/// "UTC" for a TZID naming UTC, or a series repeating in UTC (`…Z`); a
/// zone's name for a TZID naming another zone than `zone` (yours); "" for a
/// time on `zone`, a floating one, a zone no reader knows, or a whole day.
/// A one-off event at its instant in UTC (`…Z`) names no clock: it is how
/// programs write an instant (invitations, feeds, Sioul's own one-off events
/// until 28 October 2026), seldom a time announced in UTC; it is said on
/// `zone` alone. A clock chosen is written as a zone, UTC's too (`time_lines`).
pub fn clock_of_text(text: &str, zone: &TimeZone) -> String {
    let source = lines::unfold(text);
    let Some(range) = master_range(&source) else { return String::new() };
    let master = &source[range];
    let Some(line) = master.iter().find(|l| lines::name(l) == "DTSTART") else { return String::new() };
    let value = lines::value(line).trim();
    if value.len() == 8 || lines::param(line, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE")) {
        return String::new();
    }
    if value.ends_with('Z') || value.ends_with('z') {
        let repeats = master.iter().any(|l| matches!(lines::name(l).as_str(), "RRULE" | "RDATE"));
        return if repeats { "UTC".to_string() } else { String::new() };
    }
    let Some(Clock::Zone(own)) = lines::param(line, "TZID").map(|t| clock_of(&t)) else { return String::new() };
    match own.iana_name() {
        Some("UTC" | "Etc/UTC" | "Etc/GMT" | "Etc/Zulu" | "Zulu" | "GMT") => "UTC".to_string(),
        Some(name) if Some(name) != zone.iana_name() => name.to_string(),
        _ => String::new(),
    }
}

/// The zone a clock names (`EventEdit::clock`); none for "" (the time zone shown) or a name that does not read.
pub fn clock_zone(clock: &str) -> Option<TimeZone> {
    match clock.trim() {
        "" => None,
        "UTC" => Some(TimeZone::UTC),
        name => TimeZone::get(name).ok(),
    }
}

/// A form's time ("2026-11-04T15:30") on the clock `clock` ("" the time
/// zone shown, `zone`; "UTC"; a zone's name) as an instant, Unix seconds;
/// none while it does not read.
pub fn instant_on(wall: &str, clock: &str, zone: &TimeZone) -> Option<i64> {
    let own = clock_zone(clock).unwrap_or_else(|| zone.clone());
    let at = wall.parse::<DateTime>().ok().filter(|_| wall.len() > 10)?;
    at.to_zoned(own).ok().map(|z| z.timestamp().as_second())
}

/// The form's line beside its times on another clock: "15:00 – 16:00 UTC ·
/// 16:00 – 17:00 here", the day here said when it is another ("23:30 – 23:45
/// UTC · 00:30 – 00:45 here, Thursday 5 November"); "" on the time zone shown
/// (`clock` ""), for a whole day, or while the times typed do not read.
pub fn clock_line(start: &str, end: &str, clock: &str, zone: &TimeZone, tr: &crate::i18n::Translator) -> String {
    let Some(own) = clock_zone(clock) else { return String::new() };
    let read = |wall: &str| wall.parse::<DateTime>().ok().filter(|_| wall.len() > 10).and_then(|w| w.to_zoned(own.clone()).ok());
    let (Some(from), Some(until)) = (read(start), read(end)) else { return String::new() };
    let said = |a: &Zoned, b: &Zoned| if b > a { format!("{} – {}", a.strftime("%H:%M"), b.strftime("%H:%M")) } else { a.strftime("%H:%M").to_string() };
    let (here_from, here_until) = (from.with_time_zone(zone.clone()), until.with_time_zone(zone.clone()));
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("there", said(&from, &until));
    args.set("place", crate::zone::place_of(clock));
    args.set("here", said(&here_from, &here_until));
    if here_from.date() == from.date() {
        return tr.text("agenda-there-here", Some(&args));
    }
    args.set("day", tr.day(here_from.date()));
    tr.text("agenda-there-here-day", Some(&args))
}

/// A form said on `zone`'s clock (the time zone shown), its own clock set
/// aside: the same instants, for what reads its times as this device's (a
/// task made of it, an agent); a whole day, or a form on that clock, as it is.
pub fn on_zone(mut edit: EventEdit, zone: &TimeZone) -> EventEdit {
    if let Some(own) = clock_zone(&edit.clock).filter(|_| !edit.all_day) {
        edit.start = retime(&edit.start, &own, zone);
        edit.end = retime(&edit.end, &own, zone);
    }
    edit.clock = String::new();
    edit
}

/// A form whose times are said on `zone`'s clock put on the clock `clock`
/// ("" the time zone shown, "UTC", a zone's name): the same instants, said
/// on the clock it then keeps. A whole day has none.
pub fn on_clock(mut edit: EventEdit, clock: &str, zone: &TimeZone) -> EventEdit {
    if edit.all_day {
        edit.clock = String::new();
        return edit;
    }
    if let Some(own) = clock_zone(clock) {
        edit.start = retime(&edit.start, zone, &own);
        edit.end = retime(&edit.end, zone, &own);
    }
    edit.clock = clock.trim().to_string();
    edit
}

/// A form's time ("2026-10-05T09:00", or a day) said on another clock: the
/// same instant, from `from`'s clock to `to`'s; a day as it is.
pub fn retime(wall: &str, from: &TimeZone, to: &TimeZone) -> String {
    let Ok(at) = wall.parse::<DateTime>() else { return wall.to_string() };
    at.to_zoned(from.clone()).map(|z| z.with_time_zone(to.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_else(|_| wall.to_string())
}

/// An event's reminder before (`reminders::REMIND`), as the form says it:
/// "" as usual, "none", or minutes ("15").
fn remind_word(value: &str) -> String {
    match crate::reminders::Remind::read(value) {
        crate::reminders::Remind::Usual => String::new(),
        crate::reminders::Remind::Never => "none".to_string(),
        crate::reminders::Remind::Minutes(minutes) => minutes.to_string(),
    }
}

/// What an occurrence says of its reminder: its own, else, a changed one
/// (RECURRENCE-ID) saying nothing, its series'.
fn remind_of(ical: &ICalendar, component: &ICalendarComponent) -> String {
    let name = ICalendarProperty::Other(crate::reminders::REMIND.to_string());
    let own = text_of(component, &name);
    if !own.is_empty() || component.property(&ICalendarProperty::RecurrenceId).is_none() {
        return own;
    }
    ical.components
        .iter()
        .find(|c| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none() && c.uid() == component.uid())
        .map(|series| text_of(series, &name))
        .unwrap_or_default()
}

/// How its usual reminder comes (`HOW=RING` on `reminders::REMIND`: it
/// rings) and its further reminders set by hand (`ownremind::ALSO_REMIND`),
/// a changed occurrence's own, else its series' (as `remind_of`).
fn own_reminders_of(ical: &ICalendar, component: &ICalendarComponent) -> (bool, Vec<crate::ownremind::Own>) {
    let read = |c: &ICalendarComponent| {
        let param = |e: &calcard::icalendar::ICalendarEntry, key: &str| e.params.iter().find(|p| matches!(&p.name, ICalendarParameterName::Other(n) if n.eq_ignore_ascii_case(key))).and_then(|p| p.value.as_text()).map(str::to_string);
        let (remind, also) = (ICalendarProperty::Other(crate::reminders::REMIND.to_string()), ICalendarProperty::Other(crate::ownremind::ALSO_REMIND.to_string()));
        let rings = c.entries.iter().find(|e| e.name == remind).is_some_and(|e| crate::ownremind::how_of(param(e, "HOW").as_deref()) == crate::reminders::How::Ring);
        let list: Vec<crate::ownremind::Own> = c.entries.iter().filter(|e| e.name == also).filter_map(|e| crate::ownremind::Own::read(e.values.first().and_then(ICalendarValue::as_text).unwrap_or_default(), param(e, "HOW").as_deref(), param(e, "AT").as_deref())).collect();
        (rings, list)
    };
    let own = read(component);
    if own.0 || !own.1.is_empty() || component.property(&ICalendarProperty::RecurrenceId).is_none() {
        return own;
    }
    ical.components
        .iter()
        .find(|c| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none() && c.uid() == component.uid())
        .map(read)
        .unwrap_or_default()
}

/// What there is to pay for it (`pay::PAY`), a changed occurrence's own, else its series'.
fn pays_of(ical: &ICalendar, component: &ICalendarComponent) -> Vec<crate::pay::Pay> {
    let pay = ICalendarProperty::Other(crate::pay::PAY.to_string());
    let read = |c: &ICalendarComponent| -> Vec<crate::pay::Pay> {
        let param = |e: &calcard::icalendar::ICalendarEntry, key: &str| e.params.iter().find(|p| matches!(&p.name, ICalendarParameterName::Other(n) if n.eq_ignore_ascii_case(key))).and_then(|p| p.value.as_text()).map(str::to_string).unwrap_or_default();
        c.entries.iter().filter(|e| e.name == pay).filter_map(|e| crate::pay::read(e.values.first().and_then(ICalendarValue::as_text).unwrap_or_default(), &|key| param(e, key))).collect()
    };
    let own = read(component);
    if !own.is_empty() || component.property(&ICalendarProperty::RecurrenceId).is_none() {
        return own;
    }
    ical.components
        .iter()
        .find(|c| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none() && c.uid() == component.uid())
        .map(read)
        .unwrap_or_default()
}

/// An event as the form shows it, from its file, in your time zone.
pub fn edit_of(path: &Path) -> Option<EventEdit> {
    edit_of_text(&crate::files::read_to_string(path).ok()?, &crate::zone::current())
}

/// An event as the form shows it, from its text, in `zone`.
pub fn edit_of_text(text: &str, zone: &TimeZone) -> Option<EventEdit> {
    let ical = parse(&for_expansion(text))?;
    // Its times said on its own clock (UTC, another zone), else on yours.
    let clock = clock_of_text(text, zone);
    let (zone, tz) = (clock_zone(&clock).unwrap_or_else(|| zone.clone()), calcard_zone(zone));
    let (index, master) = ical.components.iter().enumerate().find(|(_, c)| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none())?;
    // Its first occurrence still there: the very first may have been left out (EXDATE) or changed.
    let first = ical.expand_dates(tz, FIRST_LOOKED_AT).events.into_iter().find(|e| e.comp_id as usize == index)?;
    let start = Timestamp::from_second(first.start.timestamp()).ok()?.to_zoned(zone.clone());
    let end_seconds = match first.end {
        TimeOrDelta::Time(end) => end.timestamp(),
        TimeOrDelta::Delta(delta) => first.start.timestamp() + delta.num_seconds(),
    };
    let end = Timestamp::from_second(end_seconds).ok()?.to_zoned(zone.clone());
    let all_day = is_all_day(master);
    let rule = master
        .property(&ICalendarProperty::Rrule)
        .and_then(|e| e.values.first())
        .map(|v| match v {
            ICalendarValue::RecurrenceRule(rule) => rule.to_string(),
            other => other.as_text().unwrap_or_default().to_string(),
        })
        .unwrap_or_default()
        .to_ascii_uppercase();
    let repeat = ["DAILY", "WEEKLY", "MONTHLY", "YEARLY"].into_iter().find(|f| rule.contains(&format!("FREQ={f}"))).map(str::to_lowercase).unwrap_or_default();
    let every = if repeat.is_empty() { 1 } else { interval_of(&rule) };
    // Its end, as its own RRULE line writes it (calcard's text of a rule may write UNTIL otherwise).
    let (ends, until, count) = if repeat.is_empty() { (String::new(), String::new(), 0) } else { end_of_rule(text, &zone) };
    let pauses = if repeat.is_empty() { Vec::new() } else { pause_ids(text) };
    let (margins, demands) = demands_of(master);
    let (rings, also) = own_reminders_of(&ical, master);
    Some(EventEdit {
        title: lines::unescape(&text_of(master, &ICalendarProperty::Summary)),
        location: lines::unescape(&text_of(master, &ICalendarProperty::Location)),
        // None: none to keep, so that an event without one reads back as written.
        place: Some(place_of(text)).filter(|p| !p.is_empty()),
        notes: lines::unescape(&text_of(master, &ICalendarProperty::Description)),
        start: if all_day { start.date().to_string() } else { start.strftime("%Y-%m-%dT%H:%M").to_string() },
        // A whole-day event ends the morning after its last day.
        end: if all_day { end.date().checked_sub(1.day()).unwrap_or(end.date()).to_string() } else { end.strftime("%Y-%m-%dT%H:%M").to_string() },
        all_day,
        repeat,
        every,
        ends,
        until,
        count,
        pauses,
        margins,
        demands,
        remind: remind_word(&text_of(master, &ICalendarProperty::Other(crate::reminders::REMIND.to_string()))),
        clock: if all_day { String::new() } else { clock },
        geo: geo_of(text).map(|(lat, lon)| geo_value(lat, lon)).unwrap_or_default(),
        busy: busy_said(master),
        for_you: crate::for_you::marked(&text_of(master, &ICalendarProperty::Other(crate::for_you::EVENT_LINE.to_string()))),
        remind_rings: Some(rings),
        also_remind: Some(also),
        alarms_off: Vec::new(),
    })
}

/// Where its main event's place is, by its `GEO` (RFC 5545 §3.8.1.6: latitude;
/// longitude, decimal degrees); None without one, or one that does not read.
pub fn geo_of(text: &str) -> Option<(f64, f64)> {
    let source = lines::unfold(text);
    let master = master_range(&source)?;
    let line = source[master].iter().find(|l| lines::name(l) == "GEO")?;
    let (lat, lon) = lines::value(line).trim().split_once([';', ','])?;
    let (lat, lon) = (lat.trim().parse::<f64>().ok()?, lon.trim().parse::<f64>().ok()?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// An event's place by pointer (`location::of_event_lines`): its main
/// event's `LOCATION` pointer, else a meeting's own line put back.
pub fn place_of(text: &str) -> crate::location::Place {
    let source = lines::unfold(text);
    master_range(&source).map(|range| crate::location::of_event_lines(&source[range])).unwrap_or_default()
}

/// A meeting's text (its own lines put back, `meeting_lines::merged`) with
/// its place's pointer as its own line (`X-SIOUL-PLACE`, `location::place_line`)
/// in its main event, the one there before replaced; none for words alone.
/// What `meeting_lines::set_from` then keeps in the person's own store: the
/// meeting itself is never written (places design §2.2).
pub fn with_own_place(text: &str, place: &crate::location::Place) -> String {
    let source = lines::unfold(text);
    let Some(range) = master_range(&source) else { return text.to_string() };
    // The meeting's words it is written for (review 19, R19-6): moved by its organizer, it is left unread.
    let words = source[range.clone()].iter().find(|l| lines::name(l) == "LOCATION").map(|l| crate::location::words_of(l)).unwrap_or_default();
    let mut out: Vec<String> = Vec::with_capacity(source.len() + 1);
    for (i, line) in source.iter().enumerate() {
        if range.contains(&i) && lines::name(line) == crate::location::PLACE_LINE {
            continue;
        }
        if i + 1 == range.end
            && let Some(own) = crate::location::place_line(place, &words)
        {
            out.push(own);
        }
        out.push(line.clone());
    }
    lines::fold(&out)
}

/// A point as `GEO` writes it: "48.856600;2.352200", six decimals (about 10 cm).
pub fn geo_value(lat: f64, lon: f64) -> String {
    format!("{lat:.6};{lon:.6}")
}

/// An event's own status (`STATUS`, RFC 5545 §3.8.1.11), lower case:
/// "confirmed", "tentative", "cancelled"; "" when it says none.
pub fn status_of(text: &str) -> String {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return String::new() };
    source[master].iter().find(|l| lines::name(l) == "STATUS").map(|l| lines::value(l).trim().to_ascii_lowercase()).filter(|v| ["confirmed", "tentative", "cancelled"].contains(&v.as_str())).unwrap_or_default()
}

/// The event with its main VEVENT's status set (the event card's chooser, 5
/// November 2026): "confirmed", "tentative" or "cancelled", its stamps
/// renewed; the same text when it says so already; None for another word or
/// no event. Its changed times keep their own. Never for a meeting with
/// others: every writer refuses it (`may_change`).
pub fn with_status(text: &str, status: &str) -> Option<String> {
    let status = status.trim().to_ascii_lowercase();
    if !["confirmed", "tentative", "cancelled"].contains(&status.as_str()) {
        return None;
    }
    if status_of(text) == status {
        return Some(text.to_string());
    }
    let now = utc(&crate::zone::now());
    let stripped = remove_lines(text, |line| matches!(lines::name(line).as_str(), "STATUS" | "DTSTAMP" | "LAST-MODIFIED"))?;
    add_lines(&stripped, &[format!("STATUS:{}", status.to_ascii_uppercase()), format!("DTSTAMP:{now}"), format!("LAST-MODIFIED:{now}")])
}

/// Whether its event repeats as the agenda reads its times (`Occurrence::recurring`:
/// `is_recurrent_or_override`): a rule or dates of repeat on an event, or one time of a
/// series alone (`RECURRENCE-ID`). What the window and agents ask before saying a word for
/// one time or for the event (review 38 R38-4: the form's `repeat` reads four rules alone).
pub fn repeats_in(text: &str) -> bool {
    let Some(ical) = parse(&for_expansion(text)) else { return false };
    ical.components.iter().filter(|c| c.component_type == ICalendarComponentType::VEvent).any(|c| c.is_recurrent_or_override())
}

/// Its main event's categories (`CATEGORIES`), as the agenda reads them
/// (`categories_of`): each once, without case; none when it holds no event.
pub fn categories_in(text: &str) -> Vec<String> {
    let Some(ical) = parse(&for_expansion(text)) else { return Vec::new() };
    ical.components.iter().find(|c| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none()).map(categories_of).unwrap_or_default()
}

/// Its main event's projects, by id (`REFID`, or Sioul's own name for it), each once.
pub fn projects_in(text: &str) -> Vec<String> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    let mut nested = 0usize;
    for line in &source[master.start + 1..master.end - 1] {
        match lines::name(line).as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            "REFID" if nested == 0 => {
                let id = lines::unescape(lines::value(line).trim());
                if !id.is_empty() && !out.contains(&id) {
                    out.push(id);
                }
            }
            _ => {}
        }
    }
    out
}

/// The event with its main VEVENT's categories (`CATEGORIES`, one line) and
/// projects (`REFID`, a line each, under Sioul's own name) set to those
/// given, each when given (None keeps the file's), its stamps renewed; the
/// same text when it says so already; None when it holds no event. The
/// SEQUENCE stays: neither is a revision its organizer would make. Never for
/// a meeting with others: every writer refuses it (`may_change`).
pub fn with_lists(text: &str, categories: Option<&[String]>, projects: Option<&[String]>) -> Option<String> {
    master_range(&lines::unfold(text))?;
    let once = |list: &[String], key: &dyn Fn(&str) -> String| {
        let mut out: Vec<String> = Vec::new();
        for item in list.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
            if !out.iter().any(|o| key(o) == key(item)) {
                out.push(item.to_string());
            }
        }
        out
    };
    let categories = categories.map(|c| once(c, &|n: &str| n.to_lowercase())).filter(|c| *c != categories_in(text));
    let projects = projects.map(|p| once(p, &|n: &str| n.to_string())).filter(|p| *p != projects_in(text));
    if categories.is_none() && projects.is_none() {
        return Some(text.to_string());
    }
    let now = utc(&crate::zone::now());
    let stripped = remove_lines(text, |line| {
        let name = lines::name(line);
        (categories.is_some() && name == "CATEGORIES") || (projects.is_some() && name == "REFID") || name == "DTSTAMP" || name == "LAST-MODIFIED"
    })?;
    let mut added: Vec<String> = Vec::new();
    if let Some(list) = categories.as_ref().filter(|l| !l.is_empty()) {
        added.push(crate::contacts::categories_line(list));
    }
    if let Some(list) = &projects {
        added.extend(list.iter().map(|p| crate::tasks::project_line(p)));
    }
    added.push(format!("DTSTAMP:{now}"));
    added.push(format!("LAST-MODIFIED:{now}"));
    add_lines(&stripped, &added)
}

/// One person of an event, as its card lists them (the event card's
/// participants, 5 November 2026): its organizer, or a guest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Participant {
    /// The name the event gives (`CN`); "" when none.
    pub name: String,
    pub address: String,
    /// "accepted", "declined", "tentative", "needs-action"; "" for an
    /// organizer who is not among the guests.
    pub answer: String,
    pub organizer: bool,
    /// `ROLE=OPT-PARTICIPANT`: asked, not needed.
    pub optional: bool,
}

/// Who an event names (its main VEVENT): its organizer first, then each guest
/// in its order, an organizer listed as a guest too said once, with its
/// answer; a resource or a room (`CUTYPE`) is a guest like any.
pub fn participants(text: &str) -> Vec<Participant> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return Vec::new() };
    let mut out: Vec<Participant> = Vec::new();
    let mut nested = 0usize;
    let person = |line: &str, organizer: bool| Participant {
        name: lines::param(line, "CN").unwrap_or_default().trim().to_string(),
        address: address(lines::value(line)),
        answer: if organizer { String::new() } else { lines::param(line, "PARTSTAT").map(|p| p.to_ascii_lowercase()).filter(|p| ["accepted", "declined", "tentative"].contains(&p.as_str())).unwrap_or_else(|| "needs-action".to_string()) },
        organizer,
        optional: !organizer && lines::param(line, "ROLE").is_some_and(|r| r.eq_ignore_ascii_case("OPT-PARTICIPANT")),
    };
    for line in &source[master.start + 1..master.end - 1] {
        match lines::name(line).as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            // Its first ORGANIZER line, as a server reads it (review of 1e8551e, F7).
            "ORGANIZER" if nested == 0 && !out.iter().any(|p| p.organizer) => out.insert(0, person(line, true)),
            "ORGANIZER" => {}
            "ATTENDEE" if nested == 0 => {
                let guest = person(line, false);
                if guest.address.is_empty() {
                    continue;
                }
                match out.iter_mut().find(|p| p.address.eq_ignore_ascii_case(&guest.address)) {
                    // The organizer among the guests: one row, with its answer.
                    Some(organizer) if organizer.organizer => organizer.answer = guest.answer,
                    Some(_) => {}
                    None => out.push(guest),
                }
            }
            _ => {}
        }
    }
    // An organizer named after its guests: still first.
    if let Some(at) = out.iter().position(|p| p.organizer).filter(|at| *at > 0) {
        let organizer = out.remove(at);
        out.insert(0, organizer);
    }
    out
}

/// The main event's first occurrence still there, as the agenda shows it:
/// (start, end) in Unix seconds, to the second; None when the text holds no
/// event. Times without a zone are in `zone`.
pub fn first_times(text: &str, zone: &TimeZone) -> Option<(i64, i64)> {
    let ical = parse(&for_expansion(text))?;
    let (index, _) = ical.components.iter().enumerate().find(|(_, c)| c.component_type == ICalendarComponentType::VEvent && c.property(&ICalendarProperty::RecurrenceId).is_none())?;
    let first = ical.expand_dates(calcard_zone(zone), FIRST_LOOKED_AT).events.into_iter().find(|e| e.comp_id as usize == index)?;
    let start = first.start.timestamp();
    let end = match first.end {
        TimeOrDelta::Time(end) => end.timestamp(),
        TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
    };
    Some((start, end))
}

/// The start and end the form means, in your time zone.
fn instants(edit: &EventEdit, zone: &TimeZone) -> Result<(Zoned, Zoned), String> {
    let bad = |what: &str| format!("{what}: ?");
    // A time on its own clock (UTC, another zone); a whole day is a day wherever it is read.
    let own = if edit.all_day { None } else { clock_zone(&edit.clock) };
    let zone = own.as_ref().unwrap_or(zone);
    if edit.all_day {
        let start: Date = edit.start.get(..10).unwrap_or(&edit.start).parse().map_err(|_| bad(&edit.start))?;
        let last: Date = edit.end.get(..10).unwrap_or(&edit.end).parse().unwrap_or(start);
        let last = if last < start { start } else { last };
        let start = start.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
        let end = last.checked_add(1.day()).map_err(|e| e.to_string())?.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
        return Ok((start, end));
    }
    let start: DateTime = edit.start.parse().map_err(|_| bad(&edit.start))?;
    let end: DateTime = edit.end.parse().unwrap_or(start);
    let start = start.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
    let end = end.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
    // An end before the start means an hour.
    let end = if end <= start { start.checked_add(1.hour()).map_err(|e| e.to_string())? } else { end };
    Ok((start, end))
}

fn utc(at: &Zoned) -> String {
    at.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// DTSTART and DTEND lines for the form's times, and the zone they name
/// (its VTIMEZONE written once in the file): dates for whole days; every
/// timed event, one-off or repeating, on the local clock with its zone
/// (`DTSTART;TZID=Europe/Paris:20261102T090000`): an appointment is given in
/// local time, summer or winter, and stays there whatever reads it (asked
/// on 28 October 2026, on the person's word: UTC was written for one-off
/// events until then). The zone is named by the system, else as this device
/// recorded it (`recorded_zone`). With no name at all, a one-off event is
/// written at its instant in UTC and a repeating one on its offset's own
/// clock ("Etc/GMT-1"), never in UTC; an offset that is not whole hours has
/// no such zone, and the series is written in UTC then.
fn time_lines(edit: &EventEdit, zone: &TimeZone) -> Result<(Vec<String>, Option<ZoneWritten>), String> {
    let recorded = if zone.iana_name().is_none() { recorded_zone() } else { None };
    time_lines_with(edit, zone, recorded.as_deref())
}

fn time_lines_with(edit: &EventEdit, zone: &TimeZone, recorded: Option<&str>) -> Result<(Vec<String>, Option<ZoneWritten>), String> {
    let (start, end) = instants(edit, zone)?;
    if edit.all_day {
        return Ok((vec![format!("DTSTART;VALUE=DATE:{}", start.date().strftime("%Y%m%d")), format!("DTEND;VALUE=DATE:{}", end.date().strftime("%Y%m%d"))], None));
    }
    let on = |name: &str, clock: &TimeZone| {
        let wall = |at: &Zoned| at.with_time_zone(clock.clone()).strftime("%Y%m%dT%H%M%S").to_string();
        let year = start.with_time_zone(clock.clone()).year();
        (vec![format!("DTSTART;TZID={name}:{}", wall(&start)), format!("DTEND;TZID={name}:{}", wall(&end))], Some(ZoneWritten { name: name.to_string(), clock: clock.clone(), year }))
    };
    // Its own clock, chosen in the form or kept from its file, as a zone by its name with its
    // VTIMEZONE (a series repeating on that zone's wall time), UTC's too: a bare `…Z` names
    // no clock for a one-off event (`clock_of_text`).
    match edit.clock.trim() {
        "" => {}
        "UTC" => return Ok(on("UTC", &TimeZone::UTC)),
        name => {
            if let Ok(clock) = TimeZone::get(name) {
                return Ok(on(name, &clock));
            }
        }
    }
    if let Some((name, clock)) = named_zone(zone, recorded, &[start.timestamp(), end.timestamp()]) {
        return Ok(on(&name, &clock));
    }
    if !edit.repeat.is_empty()
        && let Some((name, clock)) = offset_zone(zone.to_offset(start.timestamp()))
    {
        return Ok(on(&name, &clock));
    }
    Ok((vec![format!("DTSTART:{}", utc(&start)), format!("DTEND:{}", utc(&end))], None))
}

/// The zone an event's times name (`time_lines`): its TZID, its rules, and
/// the year of the event's start on its clock, from which its VTIMEZONE is
/// written. A reader that takes the file's own VTIMEZONE (the phone's
/// account manager, ical4j) gives a time before every part's start the last
/// part's offset: written from this year, an appointment of an earlier
/// summer read an hour late there (review of 5f173ff, N1).
struct ZoneWritten {
    name: String,
    clock: TimeZone,
    year: i16,
}

/// The zone's own name ("Europe/Paris"), else the one this device recorded
/// (`recorded`), when it reads here and agrees with `zone` at each of
/// `instants`: the same instants, on a clock that has a name.
fn named_zone(zone: &TimeZone, recorded: Option<&str>, instants: &[Timestamp]) -> Option<(String, TimeZone)> {
    if let Some(name) = zone.iana_name() {
        return Some((name.to_string(), zone.clone()));
    }
    let name = recorded.map(str::trim).filter(|name| !name.is_empty())?;
    let clock = TimeZone::get(name).ok()?;
    instants.iter().all(|&at| clock.to_offset(at) == zone.to_offset(at)).then(|| (name.to_string(), clock))
}

/// A whole-hour offset's own zone: "Etc/GMT-1" for UTC+1 (POSIX's signs, as
/// the time zone database names them), "Etc/GMT" for UTC; none for an offset
/// that is not whole hours.
fn offset_zone(offset: jiff::tz::Offset) -> Option<(String, TimeZone)> {
    let seconds = offset.seconds();
    if seconds % 3_600 != 0 {
        return None;
    }
    let hours = seconds / 3_600;
    let name = match hours {
        0 => "Etc/GMT".to_string(),
        h if h > 0 => format!("Etc/GMT-{h}"),
        h => format!("Etc/GMT+{}", -h),
    };
    TimeZone::get(&name).ok().map(|clock| (name, clock))
}

/// The time zone this device recorded, by its name: on a phone the one
/// Android said last, on a computer the system's when the file was made
/// (the window's `alarms::ZoneSaid`, `$XDG_STATE_HOME/sioul/zone.toml`);
/// none when there is no such file.
pub fn recorded_zone() -> Option<String> {
    crate::zone::Recorded::read().map(|recorded| recorded.zone)
}

/// A rule's INTERVAL: every how many of its days, weeks, months or years; 1
/// when it says none.
fn interval_of(rule: &str) -> u32 {
    rule.split(';').find_map(|part| part.trim().to_ascii_uppercase().strip_prefix("INTERVAL=").and_then(|n| n.parse::<u32>().ok())).filter(|n| *n > 0).unwrap_or(1)
}

/// A series' end as its RRULE line writes it: ("until", the last day, on
/// `zone` for an instant), ("count", 0, n), or ("", "", 0) for none.
fn end_of_rule(text: &str, zone: &TimeZone) -> (String, String, u32) {
    let source = lines::unfold(text);
    let Some(rule) = master_range(&source).and_then(|range| source[range].iter().find(|l| lines::name(l) == "RRULE").map(|l| lines::value(l).trim().to_string())) else {
        return (String::new(), String::new(), 0);
    };
    end_of_value(&rule, zone)
}

/// A rule's end from its value ("FREQ=WEEKLY;UNTIL=…"), as `end_of_rule` says it.
/// An UNTIL at midnight on its clock ends the day before: no time of that day comes.
fn end_of_value(rule: &str, zone: &TimeZone) -> (String, String, u32) {
    let rule = rule.trim().to_ascii_uppercase();
    let part = |name: &str| rule.split(';').find_map(|p| p.trim().strip_prefix(name).map(str::to_string));
    if let Some(count) = part("COUNT=").and_then(|n| n.parse::<u32>().ok()).filter(|n| *n > 0) {
        return ("count".into(), String::new(), count);
    }
    let Some(until) = part("UNTIL=") else { return (String::new(), String::new(), 0) };
    let day = if until.len() == 8 {
        Date::strptime("%Y%m%d", &until).ok()
    } else {
        let local = match until.strip_suffix('Z') {
            Some(utc) => DateTime::strptime("%Y%m%dT%H%M%S", utc).ok().and_then(|d| d.to_zoned(TimeZone::UTC).ok()).map(|z| z.with_time_zone(zone.clone()).datetime()),
            None => DateTime::strptime("%Y%m%dT%H%M%S", &until).ok(),
        };
        local.map(|at| if at.time() == jiff::civil::Time::midnight() { at.date().yesterday().unwrap_or(at.date()) } else { at.date() })
    };
    match day {
        Some(day) => ("until".into(), day.to_string(), 0),
        None => (String::new(), String::new(), 0),
    }
}

/// What a series pauses during, as the form says it (`series::sources_of`), sorted.
fn pause_ids(text: &str) -> Vec<String> {
    let mut ids: Vec<String> = crate::series::sources_of(text).iter().map(crate::series::Source::id).collect();
    ids.sort();
    ids
}

/// A rule's end replaced by the form's (`EventEdit::ends`): its UNTIL and
/// COUNT taken out, then the day or the number of times written. A day ends
/// at its last second on the series' clock, written as RFC 5545 §3.3.10 asks
/// for its DTSTART: a day for a whole-day series, local for a floating one,
/// else in UTC.
fn with_end(rule: &str, edit: &EventEdit, start: Option<&str>, zone: &TimeZone, old: Option<&str>) -> String {
    // The end the rule had, as the form read it, unchanged: its own words kept (another
    // program's UNTIL at the last time's very instant stays so), when the rule kept them.
    let has_end = rule.split(';').any(|p| p.trim().to_ascii_uppercase().starts_with("UNTIL=") || p.trim().to_ascii_uppercase().starts_with("COUNT="));
    if has_end && old.is_some_and(|old| end_of_value(old, zone) == (edit.ends.clone(), edit.until.clone(), edit.count)) {
        return rule.to_string();
    }
    let mut parts: Vec<String> = rule.trim_start_matches("RRULE:").split(';').map(str::trim).filter(|p| !p.is_empty() && !p.to_ascii_uppercase().starts_with("UNTIL=") && !p.to_ascii_uppercase().starts_with("COUNT=")).map(str::to_string).collect();
    match edit.ends.as_str() {
        "count" if edit.count > 0 => parts.push(format!("COUNT={}", edit.count.min(99_999))),
        "until" => {
            if let Ok(day) = edit.until.trim().parse::<Date>() {
                let value = if edit.all_day {
                    day.strftime("%Y%m%d").to_string()
                } else if start.is_some_and(|line| !lines::value(line).trim().ends_with(['Z', 'z']) && lines::param(line, "TZID").is_none() && lines::value(line).trim().len() > 8) {
                    day.at(23, 59, 59, 0).strftime("%Y%m%dT%H%M%S").to_string()
                } else {
                    let clock = clock_zone(&edit.clock).unwrap_or_else(|| zone.clone());
                    day.at(23, 59, 59, 0).to_zoned(clock).map(|z| z.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default()
                };
                if !value.is_empty() {
                    parts.push(format!("UNTIL={value}"));
                }
            }
        }
        _ => {}
    }
    format!("RRULE:{}", parts.join(";"))
}

/// Whether the form's series ends on a day before its first (F39): the
/// rule would give no time at all, or another program would read it otherwise.
pub fn ends_before_it_starts(edit: &EventEdit) -> bool {
    let first = edit.start.get(..10).and_then(|d| d.parse::<Date>().ok());
    !edit.repeat.is_empty() && edit.ends == "until" && edit.until.trim().parse::<Date>().ok().zip(first).is_some_and(|(until, first)| until < first)
}

/// The form's repeat as it is compared and written: no end nor pause for
/// what does not repeat, an end only with what it needs, pauses sorted once each.
fn settled_repeat(edit: &EventEdit) -> EventEdit {
    let repeats = !edit.repeat.is_empty();
    let ends = match edit.ends.as_str() {
        "until" if repeats && edit.until.trim().parse::<Date>().is_ok() => "until",
        "count" if repeats && edit.count > 0 => "count",
        _ => "",
    };
    let mut pauses: Vec<String> = if repeats { edit.pauses.iter().filter_map(|p| crate::series::Source::parse(p)).map(|s| s.id()).collect() } else { Vec::new() };
    pauses.sort();
    pauses.dedup();
    EventEdit {
        ends: ends.into(),
        until: if ends == "until" { edit.until.trim().to_string() } else { String::new() },
        count: if ends == "count" { edit.count } else { 0 },
        pauses,
        ..edit.clone()
    }
}

/// The RRULE line of the form's repeat, every `every` time. `old`, the rule
/// the event had: when it repeats at the same frequency, only its INTERVAL
/// changes, its days, count and end kept ("every other Monday and Wednesday,
/// until June" becomes every third one, until June).
fn rule_line(repeat: &str, every: u32, old: Option<&str>) -> Option<String> {
    if !matches!(repeat, "daily" | "weekly" | "monthly" | "yearly") {
        return None;
    }
    let frequency = format!("FREQ={}", repeat.to_ascii_uppercase());
    let interval = (every > 1).then(|| format!("INTERVAL={every}"));
    if let Some(old) = old
        && old.split(';').any(|part| part.trim().eq_ignore_ascii_case(&frequency))
    {
        let mut parts: Vec<String> = old.split(';').map(str::trim).filter(|p| !p.is_empty() && !p.to_ascii_uppercase().starts_with("INTERVAL=")).map(str::to_string).collect();
        if let Some(interval) = interval {
            let at = parts.iter().position(|p| p.to_ascii_uppercase().starts_with("FREQ=")).map_or(parts.len(), |i| i + 1);
            parts.insert(at, interval);
        }
        return Some(format!("RRULE:{}", parts.join(";")));
    }
    Some(format!("RRULE:{frequency}{}", interval.map(|i| format!(";{i}")).unwrap_or_default()))
}

/// The VTIMEZONE of a zone, as its changes of hour go in `year` (the year an
/// event written with it starts in: `ZoneWritten`): one STANDARD and one
/// DAYLIGHT part, each repeating yearly on the same weekday of the same month
/// ("last Sunday of October"); a single part when it has no summer time.
pub fn vtimezone(zone: &TimeZone, name: &str, year: i16) -> Vec<String> {
    let mut out = vec!["BEGIN:VTIMEZONE".to_string(), format!("TZID:{name}")];
    let Some(from) = Date::new(year, 1, 1).ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { return out };
    let transitions: Vec<_> = zone.following(from.timestamp()).take_while(|t| t.timestamp().to_zoned(zone.clone()).year() == year).take(2).collect();
    let offset = |o: jiff::tz::Offset| {
        let seconds = o.seconds();
        let sign = if seconds < 0 { '-' } else { '+' };
        format!("{sign}{:02}{:02}", seconds.abs() / 3600, (seconds.abs() % 3600) / 60)
    };
    if transitions.len() < 2 {
        let now = zone.to_offset(from.timestamp());
        out.extend(["BEGIN:STANDARD".to_string(), "DTSTART:19700101T000000".to_string(), format!("TZOFFSETFROM:{}", offset(now)), format!("TZOFFSETTO:{}", offset(now)), "END:STANDARD".to_string()]);
    } else {
        for transition in transitions {
            let before = zone.to_offset(transition.timestamp().checked_sub(1.second()).unwrap_or(transition.timestamp()));
            let after = transition.offset();
            // The local time of the change, as clocks showed it just before.
            let local = transition.timestamp().to_zoned(TimeZone::fixed(before));
            let weekday = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"][local.weekday().to_monday_zero_offset() as usize];
            let days_in_month = local.date().days_in_month();
            let nth = if local.day() + 7 > days_in_month { "-1".to_string() } else { ((local.day() - 1) / 7 + 1).to_string() };
            let part = if transition.dst().is_dst() { "DAYLIGHT" } else { "STANDARD" };
            out.extend([
                format!("BEGIN:{part}"),
                format!("DTSTART:{}", local.strftime("%Y%m%dT%H%M%S")),
                format!("RRULE:FREQ=YEARLY;BYMONTH={};BYDAY={nth}{weekday}", local.month()),
                format!("TZOFFSETFROM:{}", offset(before)),
                format!("TZOFFSETTO:{}", offset(after)),
                format!("TZNAME:{}", transition.abbreviation()),
                format!("END:{part}"),
            ]);
        }
    }
    out.push("END:VTIMEZONE".to_string());
    out
}

/// A new event from the form, its times in `zone` (yours), with its own UID.
pub fn new_event(edit: &EventEdit, zone: &TimeZone) -> Result<String, String> {
    new_event_with_uid(edit, &vdir::new_name(), zone)
}

/// A new event with the UID `uid` (`sioul tasks import`: the same key, the
/// same event, imported again), one line.
pub fn new_event_with_uid(edit: &EventEdit, uid: &str, zone: &TimeZone) -> Result<String, String> {
    let uid: String = uid.chars().filter(|c| !c.is_control()).collect();
    if uid.trim().is_empty() {
        return Err("UID?".into());
    }
    let zone = zone.clone();
    let (times, tzid) = time_lines(edit, &zone)?;
    let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string(), "CALSCALE:GREGORIAN".to_string()];
    if let Some(written) = &tzid {
        out.extend(vtimezone(&written.clock, &written.name, written.year));
    }
    let made = utc(&crate::zone::now());
    out.extend(["BEGIN:VEVENT".to_string(), format!("UID:{uid}"), format!("DTSTAMP:{made}"), format!("CREATED:{made}")]);
    // The event's own start, never a VTIMEZONE's: its end is written to match it.
    let start = times.iter().find(|l| lines::name(l) == "DTSTART").cloned();
    out.extend(times);
    // Its mark written only where it is not its kind's own (a time busy, a whole day free).
    let transp = edit.busy.is_some_and(|busy| busy == edit.all_day);
    let edit = &settled_repeat(edit);
    out.extend(content_lines(edit, Changed { transp, ..Changed::ALL }, None, start.as_deref(), &zone));
    out.extend(["END:VEVENT".to_string(), "END:VCALENDAR".to_string()]);
    Ok(lines::fold(&out))
}

/// What the form changed, field by field: a field unchanged keeps its line.
#[derive(Clone, Copy)]
struct Changed {
    pauses: bool,
    title: bool,
    location: bool,
    notes: bool,
    rule: bool,
    margins: bool,
    demands: bool,
    /// The usual reminder: its minutes, or whether it rings.
    remind: bool,
    /// The further reminders set by hand (`ownremind::ALSO_REMIND`).
    also: bool,
    geo: bool,
    /// Busy or free (TRANSP).
    transp: bool,
    /// Counting as time for you (`for_you::EVENT_LINE`), Sioul's own line.
    for_you: bool,
    /// The start changed form (a whole day, or a time; another clock): a
    /// rule's end is written again in its form, never kept as it was written (F35).
    end_form: bool,
}

impl Changed {
    const ALL: Changed = Changed { pauses: true, title: true, location: true, notes: true, rule: true, margins: true, demands: true, remind: true, also: true, geo: true, transp: true, for_you: true, end_form: false };
}

/// SUMMARY, LOCATION, DESCRIPTION and the repeat rule, those that changed.
fn content_lines(edit: &EventEdit, changed: Changed, old_rule: Option<&str>, start: Option<&str>, zone: &TimeZone) -> Vec<String> {
    let mut out = Vec::new();
    if changed.title {
        out.push(format!("SUMMARY:{}", lines::escape(edit.title.trim())));
    }
    if changed.location
        && let Some(line) = crate::location::location_line(&edit.location, &edit.place.clone().unwrap_or_default(), true)
    {
        out.push(line);
    }
    if changed.notes && !edit.notes.trim().is_empty() {
        out.push(format!("DESCRIPTION:{}", lines::escape(edit.notes.trim())));
    }
    if changed.geo
        && let Some((lat, lon)) = geo_of(&format!("BEGIN:VEVENT\r\nGEO:{}\r\nEND:VEVENT\r\n", edit.geo.trim()))
    {
        out.push(format!("GEO:{}", geo_value(lat, lon)));
    }
    if changed.rule {
        let kept_end = if changed.end_form { None } else { old_rule };
        out.extend(rule_line(&edit.repeat, edit.every, old_rule).map(|rule| with_end(&rule, edit, start, zone, kept_end)));
    }
    if changed.pauses {
        out.extend(edit.pauses.iter().map(|p| format!("{}:{p}", crate::series::PAUSE_DURING)));
    }
    if changed.margins {
        if edit.margins.before > 0 {
            out.push(format!("{}:{}", crate::demands::BEFORE, edit.margins.before.min(24 * 60)));
        }
        if edit.margins.after > 0 {
            out.push(format!("{}:{}", crate::demands::AFTER, edit.margins.after.min(24 * 60)));
        }
    }
    if changed.demands {
        if edit.demands.has_cost() {
            out.push(format!("{}:{}", crate::demands::COST, crate::lines::escape(&edit.demands.cost_value())));
        }
        if let Some(gain) = edit.demands.gain {
            out.push(format!("{}:{}", crate::demands::GAIN, gain.min(10)));
        }
    }
    if changed.remind {
        // « Sonner » said as its parameter (`HOW=RING`), which an older Sioul passes over; as
        // usual and ringing, the value stays empty, which every Sioul reads as usual.
        let remind = crate::reminders::Remind::read(&edit.remind);
        let rings = edit.remind_rings == Some(true) && remind != crate::reminders::Remind::Never;
        match (remind.value(), rings) {
            (Some(value), false) => out.push(format!("{}:{value}", crate::reminders::REMIND)),
            (value, true) => out.push(format!("{};HOW=RING:{}", crate::reminders::REMIND, value.unwrap_or_default())),
            (None, false) => {}
        }
    }
    if changed.also
        && let Some(also) = &edit.also_remind
    {
        out.extend(also.iter().filter_map(|own| own.bounded()).map(|own| own.line()));
    }
    if changed.transp
        && let Some(busy) = edit.busy
    {
        out.push(format!("TRANSP:{}", if busy { "OPAQUE" } else { "TRANSPARENT" }));
    }
    // Counting as time for you: Sioul's own line, written only when said.
    if changed.for_you && edit.for_you {
        out.push(format!("{}:TRUE", crate::for_you::EVENT_LINE));
    }
    out
}

/// A title, a place or notes as a form's text field gives it back (Qt 6.11's
/// TextArea, checked 6 November 2026: a no-break space comes back as a
/// space, a line separator and CRLF as a line end): U+00A0 as a space,
/// CRLF, CR, U+2028 and U+2029 as LF, each line's trailing spaces and the
/// text's ends trimmed. What tells a field the person changed from one they
/// did not (second review of the organizer's door, N2). A narrow no-break
/// space (U+202F, French typography) stays as it is: Qt gives it back so,
/// and one typed in place of a space is a change (third review, R10).
pub fn normalised(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n").replace('\u{a0}', " ");
    text.split('\n').map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// Whether a form's field says what the file's did (`normalised`).
fn same_field(file: &str, form: &str) -> bool {
    normalised(file) == normalised(form)
}

/// Lines of the main event (not a changed occurrence) rewritten at every change.
const EDITED: &[&str] = &["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"];
/// Rewritten only when the form changed the time: an event written in another
/// zone keeps it, and so does its time.
const TIMES: &[&str] = &["DTSTART", "DTEND", "DURATION"];

/// The event's text with what the form edits changed in its main VEVENT;
/// the rest, changed occurrences and alarms included, kept as it was. The
/// times and the repeat rule are written again only when they changed: a rule
/// the form cannot show ("every other Monday and Wednesday") stays whole while
/// the title changes. The SEQUENCE goes up, as RFC 5545 §3.8.7.4 asks, when
/// more than Sioul's own lines changed.
pub fn apply(text: &str, edit: &EventEdit, zone: &TimeZone) -> Result<String, String> {
    let zone = zone.clone();
    let before = edit_of_text(text, &zone);
    // Busy unsaid (an agent, an older window): as the file says it. Each time
    // is 1, whether said 0 (unsaid, from an agent) or 1; one that does not repeat has none.
    let busy = edit.busy.or_else(|| before.as_ref().and_then(|b| b.busy));
    // Your own reminders unsaid (an older window, an agent that does not name them): as the file says them.
    let remind_rings = edit.remind_rings.or_else(|| before.as_ref().and_then(|b| b.remind_rings));
    let also_remind = edit.also_remind.clone().or_else(|| before.as_ref().and_then(|b| b.also_remind.clone()));
    // Another program's alarms taken off, those the file still holds at that time, by their place among them.
    let off: Vec<usize> = if edit.alarms_off.is_empty() { Vec::new() } else { main_alarms(text, &zone).iter().enumerate().filter(|(_, at)| at.is_some_and(|at| edit.alarms_off.contains(&at))).map(|(nth, _)| nth).collect() };
    // Its place unsaid: as the file has it. New words with the same pointer name another
    // place now: the pointer goes (a form that knows nothing of pointers keeps none that no longer holds).
    let was = before.as_ref().and_then(|b| b.place.clone());
    let place = match &edit.place {
        Some(place) => Some(place.tidy()).filter(|p| !p.is_empty()),
        None => was.clone(),
    };
    let moved = before.as_ref().is_some_and(|b| !same_field(&b.location, &edit.location));
    let place = if moved && place == was { None } else { place };
    let edit = &settled_repeat(&EventEdit { every: if edit.repeat.is_empty() { 1 } else { edit.every.max(1) }, busy, remind_rings, also_remind, place, alarms_off: Vec::new(), ..edit.clone() });
    // Nothing changed: nothing is written, not even the stamps.
    if before.as_ref() == Some(edit) && off.is_empty() {
        return Ok(text.to_string());
    }
    let times_changed = before.as_ref().is_none_or(|b| (&b.start, &b.end, b.all_day, b.clock.trim()) != (&edit.start, &edit.end, edit.all_day, edit.clock.trim()));
    // A series that ends on a day whose start becomes a whole day, or a time, or
    // goes on another clock: its UNTIL written again in its start's form (RFC 5545
    // §3.3.10; F35), else a whole day's would end at midnight, a time's in UTC.
    let end_form = edit.ends == "until" && before.as_ref().is_some_and(|b| b.all_day != edit.all_day || b.clock.trim() != edit.clock.trim());
    let rule_changed = end_form || before.as_ref().is_none_or(|b| (&b.repeat, b.every, &b.ends, &b.until, b.count) != (&edit.repeat, edit.every, &edit.ends, &edit.until, edit.count));
    let pauses_changed = before.as_ref().is_none_or(|b| b.pauses != edit.pauses);
    let old_rule = {
        let source = lines::unfold(text);
        master_range(&source).and_then(|range| source[range].iter().find(|l| lines::name(l) == "RRULE").map(|l| lines::value(l).trim().to_string()))
    };
    let changed = match &before {
        Some(b) => {
            let location = !same_field(&b.location, &edit.location) || b.place != edit.place;
            // Its place changed without a point: the one it had no longer holds, and goes.
            let geo = b.geo.trim() != edit.geo.trim() || (location && !b.geo.trim().is_empty() && edit.geo.trim() == b.geo.trim());
            // A title, a place or notes as the form gives them back (a no-break space as a
            // space, a line separator as a line end): the file's own kept, byte for byte,
            // when the person changed nothing of them (second review of the organizer's door, N2).
            // Busy or free said again when it changed, or, said, when the event became a time or a
            // whole day, whose own default differs: written then, so that it stays what was said.
            // Unsaid, it stays unsaid: the new kind's own holds (review B6).
            let transp = b.busy != edit.busy || (b.all_day != edit.all_day && edit.busy.is_some());
            Changed { pauses: pauses_changed, title: !same_field(&b.title, &edit.title), location, notes: !same_field(&b.notes, &edit.notes), rule: rule_changed, margins: b.margins != edit.margins, demands: b.demands != edit.demands, remind: crate::reminders::Remind::read(&b.remind) != crate::reminders::Remind::read(&edit.remind) || b.remind_rings.unwrap_or_default() != edit.remind_rings.unwrap_or_default(), also: b.also_remind.as_deref().unwrap_or_default() != edit.also_remind.as_deref().unwrap_or_default(), geo, transp, for_you: b.for_you != edit.for_you, end_form }
        }
        None => Changed::ALL,
    };
    // Nothing changed but how the form gives text back: nothing is written, not even the stamps (N2).
    if before.is_some() && !times_changed && !rule_changed && !(changed.pauses || changed.title || changed.location || changed.notes || changed.margins || changed.demands || changed.remind || changed.also || changed.geo || changed.transp || changed.for_you) && off.is_empty() {
        return Ok(text.to_string());
    }
    // Its place changed without a point: written with none.
    let cleared = changed.geo && before.as_ref().is_some_and(|b| b.geo.trim() == edit.geo.trim());
    let pointed = EventEdit { geo: if cleared { String::new() } else { edit.geo.clone() }, ..edit.clone() };
    let edit = &pointed;
    let (times, tzid) = if times_changed || rule_changed { time_lines(edit, &zone)? } else { (Vec::new(), None) };
    // The SEQUENCE goes up for a revision its organizer would make (RFC 5545
    // §3.8.7.4), never for Sioul's own lines alone (the time kept around it,
    // its costs and gain, your reminder): kept as it is, where it is, so that
    // they are written into a meeting with others as nothing of theirs (`may_change`).
    let revised = times_changed || rule_changed || changed.title || changed.location || changed.notes || changed.geo;
    let rewritten = |name: &str| {
        (EDITED.contains(&name) && (revised || name != "SEQUENCE"))
            || ((times_changed || rule_changed) && TIMES.contains(&name))
            || (rule_changed && name == "RRULE")
            || (changed.title && name == "SUMMARY")
            || (changed.location && (name == "LOCATION" || name == crate::location::PLACE_LINE))
            || (changed.notes && name == "DESCRIPTION")
            || (changed.margins && (name == crate::demands::BEFORE || name == crate::demands::AFTER))
            || (changed.demands && (name == crate::demands::COST || name == crate::demands::GAIN))
            || (changed.remind && name == crate::reminders::REMIND)
            || (changed.also && name == crate::ownremind::ALSO_REMIND)
            || (changed.geo && name == "GEO")
            || (changed.pauses && name == crate::series::PAUSE_DURING)
            || (changed.transp && name == "TRANSP")
            || (changed.for_you && name == crate::for_you::EVENT_LINE)
    };
    let source = lines::unfold(text);
    let mut out: Vec<String> = Vec::with_capacity(source.len() + 8);
    let mut depth_in_event = false;
    let mut nested = 0usize;
    let mut is_override = false;
    let mut event: Vec<String> = Vec::new();
    let mut has_zone = false;
    for line in source {
        let name = lines::name(&line);
        let value = lines::value(&line).trim().to_ascii_uppercase();
        if name == "BEGIN" && value == "VTIMEZONE" && tzid.as_ref().is_some_and(|z| text.contains(&format!("TZID:{}", z.name))) {
            has_zone = true;
        }
        if !depth_in_event {
            if name == "BEGIN" && value == "VEVENT" {
                depth_in_event = true;
                nested = 0;
                is_override = false;
                event = vec![line];
            } else {
                out.push(line);
            }
            continue;
        }
        // Inside a VEVENT: its alarms are nested components, kept as they are.
        if name == "BEGIN" {
            nested += 1;
        }
        if name == "END" && nested > 0 {
            nested -= 1;
            event.push(line);
            continue;
        }
        if name == "END" && value == "VEVENT" {
            depth_in_event = false;
            if is_override {
                event.push(line);
                out.append(&mut event);
                continue;
            }
            let sequence = event.iter().find(|l| lines::name(l) == "SEQUENCE").and_then(|l| lines::value(l).trim().parse::<u32>().ok()).unwrap_or(0);
            if !off.is_empty() {
                event = without_these_alarms(std::mem::take(&mut event), &off);
            }
            // A further reminder this Sioul does not understand (a newer one's) is kept as it is.
            let mut kept: Vec<String> = event.drain(..).filter(|l| !rewritten(&lines::name(l)) || (lines::name(l) == crate::ownremind::ALSO_REMIND && !crate::ownremind::understood(l))).collect();
            let at = kept.iter().position(|l| lines::name(l) == "BEGIN" && lines::value(l).trim().eq_ignore_ascii_case("VALARM")).unwrap_or(kept.len());
            let mut added = vec![format!("DTSTAMP:{}", utc(&crate::zone::now())), format!("LAST-MODIFIED:{}", utc(&crate::zone::now()))];
            if revised {
                added.push(format!("SEQUENCE:{}", sequence.saturating_add(1)));
            }
            added.extend(times.clone());
            // The series' start as it is written now: its end is written to match it.
            let start = times.iter().chain(kept.iter()).find(|l| lines::name(l) == "DTSTART").cloned();
            added.extend(content_lines(edit, changed, old_rule.as_deref(), start.as_deref(), &zone));
            kept.splice(at..at, added);
            kept.push(line);
            out.append(&mut kept);
            continue;
        }
        if nested == 0 && name == "RECURRENCE-ID" {
            is_override = true;
        }
        event.push(line);
    }
    // An event on your clock needs its zone written once.
    if let (Some(written), false) = (&tzid, has_zone) {
        let at = out.iter().position(|l| lines::name(l) == "BEGIN" && lines::value(l).trim().eq_ignore_ascii_case("VEVENT")).unwrap_or(out.len());
        let zone_lines = vtimezone(&written.clock, &written.name, written.year);
        out.splice(at..at, zone_lines);
    }
    Ok(lines::fold(&out))
}

/// Leaves one occurrence of a repeating event out (EXDATE), in the form DTSTART is written.
/// One changed already (RECURRENCE-ID: moved by a drag in the agenda, or by another
/// application) goes with its change: its own VEVENT is taken out, and the time it
/// replaced in the series is left out.
pub fn skip_occurrence(text: &str, start: i64) -> Option<String> {
    skip_occurrence_in(text, start, &crate::zone::current())
}

/// `skip_occurrence`, times without a zone in `zone`.
pub fn skip_occurrence_in(text: &str, start: i64, zone: &TimeZone) -> Option<String> {
    let zone = zone.clone();
    let mut source = lines::unfold(text);
    if let Some((place, true)) = occurrence_at(text, start, &zone) {
        let range = event_ranges(&source).get(place)?.clone();
        let id = source[range.clone()].iter().find(|l| lines::name(l) == "RECURRENCE-ID")?.clone();
        // Its parameters but RANGE, which an EXDATE has not.
        let params: String = lines::params(&id).into_iter().filter(|(name, _)| name != "RANGE").map(|(name, value)| format!(";{name}={}", lines::param_value(&value))).collect();
        let value = lines::value(&id).trim().to_string();
        source.drain(range);
        let master = master_range(&source)?;
        source.insert(master.end - 1, format!("EXDATE{params}:{value}"));
        return Some(lines::fold(&source));
    }
    let at = Timestamp::from_second(start).ok()?;
    let master = master_range(&source)?;
    let dtstart = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART")?.clone();
    let end = master.end - 1;
    source.insert(end, written_like(&dtstart, "EXDATE", at, &zone));
    Some(lines::fold(&source))
}

/// The times a series' rule gives between `from` and `to` (Unix seconds),
/// its left-out times (EXDATE) given too: each with whether that time has a
/// changed occurrence of its own (RECURRENCE-ID), which a pause leaves as it
/// is (`series::keep`). Times without a zone in `zone`. None for an event
/// that does not repeat, or does not read.
pub fn rule_times(text: &str, from: i64, to: i64, zone: &TimeZone) -> Option<Vec<(i64, bool)>> {
    let cut = cut(text);
    let master = cut.events.iter().find(|e| !own_lines(e).any(|l| lines::name(l) == "RECURRENCE-ID"))?;
    if !own_lines(master).any(|l| matches!(lines::name(l).as_str(), "RRULE" | "RDATE")) {
        return None;
    }
    let changed: BTreeSet<i64> = cut.events.iter().flat_map(|e| own_lines(e).filter(|l| lines::name(l) == "RECURRENCE-ID").filter_map(|l| instant_in(l, zone)).collect::<Vec<_>>()).collect();
    let mut alone: Vec<String> = Vec::with_capacity(master.len());
    let mut nested = 0usize;
    for (i, line) in master.iter().enumerate() {
        let name = lines::name(line);
        if i > 0 && name == "BEGIN" {
            nested += 1;
        } else if name == "END" && nested > 0 {
            nested -= 1;
        } else if nested == 0 && name == "EXDATE" {
            continue;
        }
        alone.push(line.clone());
    }
    let only = Cut { head: cut.head.clone(), events: vec![alone] }.text();
    let ical = parse(&for_expansion(&from_window(&only, from)))?;
    let index = ical.components.iter().position(|c| c.component_type == ICalendarComponentType::VEvent)?;
    let mut out: Vec<(i64, bool)> = ical.expand_dates(calcard_zone(zone), EXPANSION_LIMIT).events.into_iter().filter(|e| e.comp_id as usize == index).map(|e| e.start.timestamp()).filter(|at| *at >= from && *at < to).map(|at| (at, changed.contains(&at))).collect();
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// A series with the times `add` left out (EXDATE, written as its DTSTART is)
/// and the times `back` put back (their values taken out of its EXDATE lines,
/// a line left empty taken out); everything else as it was. None when the text
/// holds no event; the text as it was when nothing changes.
pub fn leave_out(text: &str, add: &[i64], back: &[i64], zone: &TimeZone) -> Option<String> {
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    let dtstart = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART")?.clone();
    let back: BTreeSet<i64> = back.iter().copied().collect();
    let mut kept: Vec<String> = Vec::with_capacity(master.len() + add.len());
    let mut nested = 0usize;
    for (i, line) in source[master.clone()].iter().enumerate() {
        let name = lines::name(line);
        if i > 0 && name == "BEGIN" {
            nested += 1;
        } else if name == "END" && nested > 0 {
            nested -= 1;
        } else if nested == 0 && name == "EXDATE" && !back.is_empty() {
            let values: Vec<&str> = lines::value(line).split(',').map(str::trim).filter(|v| !v.is_empty()).collect();
            let left: Vec<&str> = values.iter().copied().filter(|v| moment_in(line, v, zone).is_none_or(|z| !back.contains(&z.timestamp().as_second()))).collect();
            if left.len() == values.len() {
                kept.push(line.clone());
            } else if !left.is_empty() {
                kept.push(format!("{}:{}", head_of(line), left.join(",")));
            }
            continue;
        }
        kept.push(line.clone());
    }
    let end = kept.len() - 1;
    let added: Vec<String> = add.iter().filter_map(|at| Timestamp::from_second(*at).ok()).map(|at| written_like(&dtstart, "EXDATE", at, zone)).collect();
    kept.splice(end..end, added);
    if kept.len() == master.len() && kept.iter().zip(&source[master.clone()]).all(|(a, b)| a == b) {
        return Some(text.to_string());
    }
    source.splice(master, kept);
    Some(lines::fold(&source))
}

/// The VEVENT of the time of a repeating event starting at `start` (Unix
/// seconds, as shown): its own when it has one (RECURRENCE-ID), else as a
/// changed occurrence of the series would be (`moved`), its RECURRENCE-ID
/// naming it, at the times it has. What a message about that time alone is
/// made from (`organizer::cancel_time`). None when no time starts there, or
/// the event does not repeat.
pub fn one_time(text: &str, start: i64, zone: &TimeZone) -> Option<Vec<String>> {
    let (place, changed) = occurrence_at(text, start, zone)?;
    if changed {
        let source = lines::unfold(text);
        return event_ranges(&source).get(place).map(|range| source[range.clone()].to_vec());
    }
    let ical = parse(&for_expansion(&from_window(text, start)))?;
    let found = ical.expand_dates(calcard_zone(zone), EXPANSION_LIMIT).events.into_iter().find(|e| e.start.timestamp() == start)?;
    let end = match found.end {
        TimeOrDelta::Time(end) => end.timestamp(),
        TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
    };
    let made = lines::unfold(&moved(text, start, start, end.max(start + 60), true, zone).ok()?);
    event_ranges(&made).into_iter().map(|range| made[range].to_vec()).find(|block| own_lines(block).any(|l| lines::name(l) == "RECURRENCE-ID" && instant_in(l, zone) == Some(start)))
}

/// Whether an event still holds the time of its series named by `instant`
/// (Unix seconds, as a RECURRENCE-ID names it): an event of that time, moved
/// or not, or a time of its rule not left out.
pub fn holds_time(text: &str, instant: i64, zone: &TimeZone) -> bool {
    cut(text).events.iter().any(|event| own_lines(event).any(|l| lines::name(l) == "RECURRENCE-ID" && instant_in(l, zone) == Some(instant))) || occurrence_at(text, instant, zone).is_some()
}

/// The times a repeating event leaves out (its series' EXDATE lines), as instants.
pub fn left_out_times(text: &str, zone: &TimeZone) -> Vec<i64> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return Vec::new() };
    source[master].iter().filter(|l| lines::name(l) == "EXDATE").flat_map(|line| lines::value(line).split(',').filter_map(|v| moment_in(line, v, zone).map(|z| z.timestamp().as_second())).collect::<Vec<_>>()).collect()
}

/// A series' text with one time of it given an event of its own
/// (RECURRENCE-ID), at the times it has and as the series says it: what
/// holds a guest's answer for that time alone (a REPLY naming it, RFC 5546
/// §3.2.3; review of 1e8551e, F13). `recurrence`: the RECURRENCE-ID line
/// naming it, matched by its instant. None when the series has no such time,
/// or that time has its event already.
pub fn time_made_own(text: &str, recurrence: &str, zone: &TimeZone) -> Option<String> {
    let start = instant_in(recurrence, zone)?;
    let (_, changed) = occurrence_at(text, start, zone)?;
    if changed {
        return None;
    }
    let ical = parse(&for_expansion(&from_window(text, start)))?;
    let found = ical.expand_dates(calcard_zone(zone), EXPANSION_LIMIT).events.into_iter().find(|e| e.start.timestamp() == start)?;
    let end = match found.end {
        TimeOrDelta::Time(end) => end.timestamp(),
        TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
    };
    moved(text, start, start, end.max(start + 60), true, zone).ok()
}

/// Which occurrence of a file's event starts at `start` (Unix seconds), as the
/// agenda shows it: the place of the VEVENT holding it among the text's
/// VEVENTs (calcard keeps them in the text's order), and whether that one is a
/// changed occurrence (RECURRENCE-ID). Times without a zone are in `zone`.
fn occurrence_at(text: &str, start: i64, zone: &TimeZone) -> Option<(usize, bool)> {
    let ical = parse(&for_expansion(&from_window(text, start)))?;
    let events: Vec<usize> = ical.components.iter().enumerate().filter(|(_, c)| c.component_type == ICalendarComponentType::VEvent).map(|(i, _)| i).collect();
    let found = ical.expand_dates(calcard_zone(zone), EXPANSION_LIMIT).events.into_iter().find(|e| e.start.timestamp() == start && events.contains(&(e.comp_id as usize)))?;
    let place = events.iter().position(|&i| i == found.comp_id as usize)?;
    Some((place, ical.components[found.comp_id as usize].property(&ICalendarProperty::RecurrenceId).is_some()))
}

/// The text's VEVENTs, BEGIN to END, in order (their alarms inside them).
fn event_ranges(source: &[String]) -> Vec<std::ops::Range<usize>> {
    let (mut out, mut start, mut nested) = (Vec::new(), None, 0usize);
    for (i, line) in source.iter().enumerate() {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_ascii_uppercase();
        match (name.as_str(), start) {
            ("BEGIN", None) if value == "VEVENT" => {
                start = Some(i);
                nested = 0;
            }
            ("BEGIN", Some(_)) => nested += 1,
            ("END", Some(_)) if nested > 0 => nested -= 1,
            ("END", Some(begin)) if value == "VEVENT" => {
                out.push(begin..i + 1);
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// A line's name and parameters, as written: "DTSTART;TZID=Europe/Paris".
fn head_of(line: &str) -> &str {
    line.strip_suffix(lines::value(line)).and_then(|h| h.strip_suffix(':')).unwrap_or(line)
}

/// The clock a TZID names, as calcard reads it (`Tz::from_str`), so that
/// Sioul writes and shifts a time on the clock every reader reads it on: an
/// IANA name (a leading "/" or a registry's prefix too), else a Windows or
/// Outlook name ("Eastern Standard Time", "(UTC+01:00) Amsterdam, Berlin…")
/// by calcard's own table, else a fixed offset. Until then a name jiff did
/// not know was taken on this device's clock, which calcard read as New
/// York's: a drag moved such an event by hours (review of 5f173ff, later 1).
enum Clock {
    Zone(TimeZone),
    /// calcard reads no zone in it either: a time on your clock, as calcard takes it.
    Yours,
    /// calcard reads a zone that jiff does not have here: only its instant, in UTC, is sure.
    Unknown,
}

fn clock_of(tzid: &str) -> Clock {
    use calcard::common::timezone::Tz;
    if let Ok(zone) = TimeZone::get(tzid.trim_start_matches('/')) {
        return Clock::Zone(zone);
    }
    match tzid.parse::<Tz>() {
        Ok(Tz::Tz(named)) => TimeZone::get(named.name()).map_or(Clock::Unknown, Clock::Zone),
        Ok(Tz::Fixed(offset)) => jiff::tz::Offset::from_seconds(offset.local_minus_utc()).map_or(Clock::Unknown, |o| Clock::Zone(TimeZone::fixed(o))),
        Ok(Tz::Floating) | Err(()) => Clock::Yours,
    }
}

/// The zone a line's TZID names (`clock_of`); `zone` for none, or one no reader knows.
fn zone_named(line: &str, zone: &TimeZone) -> TimeZone {
    match lines::param(line, "TZID").map(|t| clock_of(&t)) {
        Some(Clock::Zone(own)) => own,
        _ => zone.clone(),
    }
}

/// `at` as `like` writes its time (a DTSTART line): a date, UTC, or the clock
/// in its TZID; a time without a zone, on the clock in `zone`.
fn written_value(like: &str, at: Timestamp, zone: &TimeZone) -> String {
    let value = lines::value(like).trim();
    if value.len() == 8 {
        at.to_zoned(zone.clone()).strftime("%Y%m%d").to_string()
    } else if value.ends_with(['Z', 'z']) {
        at.strftime("%Y%m%dT%H%M%SZ").to_string()
    } else {
        at.to_zoned(zone_named(like, zone)).strftime("%Y%m%dT%H%M%S").to_string()
    }
}

/// A line `name` for `at`, with `like`'s parameters, written as `like` writes
/// its time; a time in a zone calcard reads but jiff does not have here,
/// written at its instant in UTC, its TZID left out (`Clock::Unknown`).
fn written_like(like: &str, name: &str, at: Timestamp, zone: &TimeZone) -> String {
    if lines::value(like).trim().len() != 8 && lines::param(like, "TZID").is_some_and(|t| matches!(clock_of(&t), Clock::Unknown)) {
        let kept: String = lines::params(like).into_iter().filter(|(param, _)| param != "TZID").map(|(param, value)| format!(";{param}={}", lines::param_value(&value))).collect();
        return format!("{name}{kept}:{}", at.strftime("%Y%m%dT%H%M%SZ"));
    }
    let head = head_of(like);
    let params = head.find(';').map_or("", |i| &head[i..]);
    format!("{name}{params}:{}", written_value(like, at, zone))
}

/// The moment one value of `line` means (a DATE-TIME list's item): in its
/// TZID, UTC with a Z, a date at midnight; a time without a zone, in `zone`.
fn moment_in(line: &str, value: &str, zone: &TimeZone) -> Option<Zoned> {
    let value = value.trim();
    if value.len() == 8 {
        return Date::strptime("%Y%m%d", value).ok()?.to_zoned(zone.clone()).ok();
    }
    if let Some(utc) = value.strip_suffix(['Z', 'z']) {
        return DateTime::strptime("%Y%m%dT%H%M%S", utc).ok()?.to_zoned(TimeZone::UTC).ok().map(|z| z.with_time_zone(zone.clone()));
    }
    DateTime::strptime("%Y%m%dT%H%M%S", value).ok()?.to_zoned(zone_named(line, zone)).ok().map(|z| z.with_time_zone(zone.clone()))
}

/// A VEVENT's lines with its own times set: `from` to `to`, written as its
/// DTSTART was (`like`), DURATION replaced by DTEND; its stamps written again.
/// Its SEQUENCE goes one up (RFC 5545 §3.8.7.4), unless `recurrence` makes it a
/// new changed occurrence of the series: then it keeps the series' own, as
/// readers that match the two by it want (calcard). Its alarms are kept as
/// they are; `drop` names the other lines left out (a new changed occurrence
/// leaves the rule).
fn retimed(block: &[String], like: &str, from: Timestamp, to: Timestamp, recurrence: Option<String>, drop: &[&str], zone: &TimeZone) -> Vec<String> {
    retimed_stamped(block, like, from, to, recurrence, drop, zone, None)
}

/// A single event's text at new times, in its own form (`moved`'s), its
/// stamps `stamp` (UTC) when given, else now: what a leg moved with its
/// appointment takes, so that two devices write the same bytes (`anchors`).
/// None for a repeating event or one that does not read.
pub fn retimed_text(text: &str, start: i64, end: i64, stamp: Option<&str>, zone: &TimeZone) -> Option<String> {
    let (from, to) = (Timestamp::from_second(start).ok()?, Timestamp::from_second(end).ok()?);
    if to <= from {
        return None;
    }
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    if source[master.clone()].iter().any(|l| matches!(lines::name(l).as_str(), "RRULE" | "RDATE")) {
        return None;
    }
    let like = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned()?;
    let block = retimed_stamped(&source[master.clone()], &like, from, to, None, &[], zone, stamp);
    source.splice(master, block);
    Some(lines::fold(&source))
}

#[allow(clippy::too_many_arguments)]
fn retimed_stamped(block: &[String], like: &str, from: Timestamp, to: Timestamp, recurrence: Option<String>, drop: &[&str], zone: &TimeZone, stamp: Option<&str>) -> Vec<String> {
    let kept = recurrence.is_some();
    let sequence = block.iter().find(|l| lines::name(l) == "SEQUENCE").and_then(|l| lines::value(l).trim().parse::<u32>().ok());
    let last = block.len().saturating_sub(1);
    let mut nested = 0usize;
    let mut out: Vec<String> = Vec::with_capacity(block.len() + 6);
    for (i, line) in block.iter().enumerate() {
        if i == 0 || i == last {
            out.push(line.clone());
            continue;
        }
        match lines::name(line).as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            name if nested == 0 && (matches!(name, "DTSTART" | "DTEND" | "DURATION" | "DTSTAMP" | "LAST-MODIFIED") || (name == "SEQUENCE" && !kept) || drop.contains(&name)) => continue,
            _ => {}
        }
        out.push(line.clone());
    }
    let now = stamp.map_or_else(|| utc(&crate::zone::now()), str::to_string);
    let mut own = Vec::new();
    own.extend(recurrence);
    own.extend([written_like(like, "DTSTART", from, zone), written_like(like, "DTEND", to, zone), format!("DTSTAMP:{now}"), format!("LAST-MODIFIED:{now}")]);
    if !kept {
        own.push(format!("SEQUENCE:{}", sequence.unwrap_or(0).saturating_add(1)));
    }
    // Before its alarms, else before its end.
    let at = out.iter().enumerate().skip(1).find(|(_, l)| lines::name(l) == "BEGIN").map_or(out.len().saturating_sub(1), |(i, _)| i);
    out.splice(at..at, own);
    out
}

/// A repeating event's rule, its occurrences moved by `span` on the clock: a
/// weekly rule's days (BYDAY=MO,WE) move with them, and its end (UNTIL) by as
/// much. None when the move would not keep what the rule says: days set
/// otherwise (a day of the month, "the first Monday") moved to another day,
/// or hours set in the rule (BYHOUR) moved to another time.
fn rule_moved(rule: &str, span: jiff::Span, zone: &TimeZone) -> Option<String> {
    let days = span.get_days();
    let timed = span.get_hours() != 0 || span.get_minutes() != 0 || span.get_seconds() != 0;
    let weekly = rule.to_ascii_uppercase().split(';').any(|p| p.trim() == "FREQ=WEEKLY");
    const WEEK: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let mut parts = Vec::new();
    for part in rule.split(';') {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let upper = key.trim().to_ascii_uppercase();
        let moved = match upper.as_str() {
            "BYDAY" if days == 0 => part.to_string(),
            "BYDAY" if weekly => {
                let shifted: Option<Vec<&str>> = value.split(',').map(|d| WEEK.iter().position(|w| w.eq_ignore_ascii_case(d.trim())).map(|i| WEEK[(i as i64 + i64::from(days)).rem_euclid(7) as usize])).collect();
                format!("{key}={}", shifted?.join(","))
            }
            "BYDAY" | "BYMONTHDAY" | "BYYEARDAY" | "BYWEEKNO" | "BYMONTH" | "BYSETPOS" if days != 0 => return None,
            "BYHOUR" | "BYMINUTE" | "BYSECOND" if timed => return None,
            "UNTIL" => {
                let until = moment_in("", value, zone)?;
                let shifted = until.datetime().checked_add(span).ok()?.to_zoned(zone.clone()).ok()?;
                let written = if value.trim().len() == 8 { shifted.strftime("%Y%m%d").to_string() } else { shifted.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string() };
                format!("{key}={written}")
            }
            _ => part.to_string(),
        };
        parts.push(moved);
    }
    Some(parts.join(";"))
}

/// Why an event stayed where it was (`moved`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveProblem {
    /// No occurrence starts at that time any more: changed meanwhile, here or elsewhere.
    Gone,
    /// Every time, to other days, for a rule that sets its days other than by
    /// the week ("the first Monday", "the 5th"): its form says how it repeats.
    SetDays,
    /// The file or a time does not read.
    Unreadable(String),
}

/// The event moved as a drag in the agenda asks: its occurrence starting at
/// `start` (Unix seconds, as shown) now from `new_start` to `new_end`. A single
/// event takes the new times. A repeating one moves that time alone
/// (`only_this`: a changed occurrence, RECURRENCE-ID, RFC 5545 §3.8.4.4; one
/// changed already is changed again), or every time by as much on the clock:
/// its first time, the times left out (EXDATE) and added (RDATE), and the
/// times its changed occurrences replace go together, a weekly rule's days
/// with them; the changed occurrences keep their own times, but the one moved.
/// What Sioul does not edit is kept (`apply`); times without a zone are in `zone`.
pub fn moved(text: &str, start: i64, new_start: i64, new_end: i64, only_this: bool, zone: &TimeZone) -> Result<String, MoveProblem> {
    let unreadable = |e: &dyn std::fmt::Display| MoveProblem::Unreadable(e.to_string());
    let (place, changed) = occurrence_at(text, start, zone).ok_or(MoveProblem::Gone)?;
    let (from, to) = (Timestamp::from_second(new_start).map_err(|e| unreadable(&e))?, Timestamp::from_second(new_end).map_err(|e| unreadable(&e))?);
    if to <= from {
        return Err(MoveProblem::Unreadable(format!("{new_start}–{new_end}")));
    }
    let mut source = lines::unfold(text);
    let master = master_range(&source).ok_or(MoveProblem::Gone)?;
    let repeats = source[master.clone()].iter().any(|l| matches!(lines::name(l).as_str(), "RRULE" | "RDATE"));
    let ranges = event_ranges(&source);
    // That time alone: its changed occurrence, made or changed again.
    if changed && (only_this || !repeats) {
        let range = ranges.get(place).cloned().ok_or(MoveProblem::Gone)?;
        let like = source[range.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned().ok_or(MoveProblem::Gone)?;
        let block = retimed(&source[range.clone()], &like, from, to, None, &[], zone);
        source.splice(range, block);
        return Ok(lines::fold(&source));
    }
    if repeats && only_this {
        let like = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned().ok_or(MoveProblem::Gone)?;
        let instance = Timestamp::from_second(start).map_err(|e| unreadable(&e))?;
        let recurrence = written_like(&like, "RECURRENCE-ID", instance, zone);
        let block = retimed(&source[master.clone()], &like, from, to, Some(recurrence), &["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"], zone);
        source.splice(master.end..master.end, block);
        return Ok(lines::fold(&source));
    }
    // Its times written as its DTSTART is, never as the form writes a new
    // one: an event written in UTC elsewhere stays in UTC, one with its zone
    // in its zone (item 11 of the review of 590eb18); its other lines kept.
    let like = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned().ok_or(MoveProblem::Gone)?;
    if !repeats {
        let block = retimed(&source[master.clone()], &like, from, to, None, &[], zone);
        source.splice(master, block);
        return Ok(lines::fold(&source));
    }
    let edit = edit_of_text(text, zone).ok_or(MoveProblem::Gone)?;
    // Every time: by as much on the clock as the one dragged (days, then hours).
    let was = Timestamp::from_second(start).map_err(|e| unreadable(&e))?.to_zoned(zone.clone()).datetime();
    let span = was.until((jiff::Unit::Day, from.to_zoned(zone.clone()).datetime())).map_err(|e| unreadable(&e))?;
    let shift = |at: &Zoned| -> Option<Timestamp> { at.datetime().checked_add(span).ok()?.to_zoned(zone.clone()).ok().map(|z| z.timestamp()) };
    // A rule that would not keep what it says stops here: nothing is written.
    for line in source[master.clone()].iter().filter(|l| lines::name(l) == "RRULE") {
        rule_moved(lines::value(line).trim(), span, zone).ok_or(MoveProblem::SetDays)?;
    }
    // Its first time on the clock the drag is measured on (the form says it on the event's own).
    let first: DateTime = edit.start.parse().map_err(|e| unreadable(&e))?;
    let first = match clock_zone(&edit.clock) {
        Some(own) => first.to_zoned(own).map_err(|e| unreadable(&e))?.with_time_zone(zone.clone()).datetime(),
        None => first,
    };
    let first = first.checked_add(span).map_err(|e| unreadable(&e))?;
    let last = first.checked_add(jiff::Span::new().seconds(new_end - new_start)).map_err(|e| unreadable(&e))?;
    let instant = |at: DateTime| at.to_zoned(zone.clone()).map(|z| z.timestamp()).map_err(|e| unreadable(&e));
    // Its first time and its length, in its own form; then, around them,
    // the rule's days, the times left out and added, the times changed occurrences replace.
    let block = retimed(&source[master.clone()], &like, instant(first)?, instant(last)?, None, &[], zone);
    source.splice(master, block);
    let written = lines::fold(&source);
    let mut source = lines::unfold(&written);
    let master = master_range(&source).ok_or(MoveProblem::Gone)?;
    for range in event_ranges(&source) {
        let own = range.clone();
        let mut nested = 0usize;
        for i in own.clone() {
            let name = lines::name(&source[i]);
            match name.as_str() {
                "BEGIN" if i > own.start => nested += 1,
                "END" if i + 1 < own.end => nested = nested.saturating_sub(1),
                _ => {}
            }
            if nested > 0 {
                continue;
            }
            let line = source[i].clone();
            if range == master && name == "RRULE" {
                let rule = rule_moved(lines::value(&line).trim(), span, zone).ok_or(MoveProblem::SetDays)?;
                source[i] = format!("{}:{rule}", head_of(&line));
                continue;
            }
            let wanted = if range == master { matches!(name.as_str(), "EXDATE" | "RDATE") } else { name == "RECURRENCE-ID" };
            if !wanted {
                continue;
            }
            let values: Option<Vec<String>> = lines::value(&line).split(',').map(|v| moment_in(&line, v, zone).and_then(|z| shift(&z)).map(|at| written_value(&line, at, zone))).collect();
            if let Some(values) = values {
                source[i] = format!("{}:{}", head_of(&line), values.join(","));
            }
        }
    }
    // The one dragged, changed already: its own times too.
    if changed {
        let range = event_ranges(&source).get(place).cloned().ok_or(MoveProblem::Gone)?;
        let like = source[range.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned().ok_or(MoveProblem::Gone)?;
        let block = retimed(&source[range.clone()], &like, from, to, None, &[], zone);
        source.splice(range, block);
    }
    Ok(lines::fold(&source))
}

/// The event with `added` lines in its main VEVENT (a LINK, a REFID), those
/// not there yet, before its alarms; None when it holds no event. Nothing
/// else changes: the stamps stay, as a link is not a change of the event.
pub fn add_lines(text: &str, added: &[String]) -> Option<String> {
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    // A line there in another form (a LINK written before Sioul's own name) is there.
    let present: Vec<String> = source[master.clone()].iter().map(|l| crate::interop::own_form(l)).collect();
    let new: Vec<String> = added.iter().filter(|l| !present.contains(&crate::interop::own_form(l))).cloned().collect();
    if new.is_empty() {
        return Some(text.to_string());
    }
    let at = source[master.clone()].iter().position(|l| lines::name(l) == "BEGIN" && !lines::value(l).trim().eq_ignore_ascii_case("VEVENT")).map_or(master.end - 1, |i| master.start + i);
    source.splice(at..at, new);
    Some(lines::fold(&source))
}

/// The main VEVENT without the lines `drop` picks (its alarms untouched);
/// None when the text holds no event.
pub fn remove_lines(text: &str, drop: impl Fn(&str) -> bool) -> Option<String> {
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    let last = master.len() - 1;
    let mut nested = 0usize;
    let kept: Vec<String> = source[master.clone()]
        .iter()
        .enumerate()
        .filter(|(i, line)| {
            if *i == 0 || *i == last {
                return true;
            }
            match lines::name(line).as_str() {
                "BEGIN" => nested += 1,
                "END" => nested = nested.saturating_sub(1),
                _ if nested == 0 => return !drop(line),
                _ => {}
            }
            true
        })
        .map(|(_, line)| line.clone())
        .collect();
    if kept.len() == master.len() {
        return Some(text.to_string());
    }
    source.splice(master, kept);
    Some(lines::fold(&source))
}

/// The main VEVENT's own DTSTART and DTEND (DURATION read as its end), as
/// instants: a series' first time as its rule starts it, whatever its
/// left-out times (journeys J4); None when they do not read.
pub fn master_times(text: &str, zone: &TimeZone) -> Option<(i64, i64)> {
    let source = lines::unfold(text);
    let master = master_range(&source)?;
    let block = &source[master];
    let own: Vec<&String> = own_lines(block).collect();
    let start = own.iter().find(|l| lines::name(l) == "DTSTART").and_then(|l| instant_in(l, zone))?;
    let end = own
        .iter()
        .find(|l| lines::name(l) == "DTEND")
        .and_then(|l| instant_in(l, zone))
        .or_else(|| own.iter().find(|l| lines::name(l) == "DURATION").and_then(|l| crate::tasks::minutes_of(lines::value(l)).map(|m| start + m * 60)))
        .unwrap_or(start);
    Some((start, end))
}

/// The main VEVENT's own lines named `names` (its alarms aside), unfolded, as written.
pub fn master_lines(text: &str, names: &[&str]) -> Vec<String> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return Vec::new() };
    own_lines(&source[master]).filter(|l| names.contains(&lines::name(l).as_str())).cloned().collect()
}

/// A series' rule (`RRULE`'s value) for an event of it `days` days and
/// `seconds` of the clock later on every time (a journey of a series, J4;
/// review 22 R22-4): BYDAY of a weekly rule moved by the days, UNTIL moved
/// by the whole difference on the clock in `zone` and written in UTC (a
/// date's UNTIL read as that day's midnight). None for what cannot be moved
/// so: a day of the month, of the year, a week number, a month or a
/// position across days, an hour, a minute or a second when the time of day
/// changes.
pub fn rule_shifted(rule: &str, days: i64, seconds: i64, zone: &TimeZone) -> Option<String> {
    rule_shifted_in(rule, days, seconds, zone)
}

/// The clock a series' rule expands on (review 23 R23-3): its main DTSTART's
/// TZID; UTC for a time in UTC; `zone` (the device's) for a floating time or
/// a day. A journey's rule is moved on this clock, so that the bytes derived
/// never depend on the zone of the device that runs the pass.
pub fn series_zone(text: &str, zone: &TimeZone) -> TimeZone {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return zone.clone() };
    let Some(start) = own_lines(&source[master]).find(|l| lines::name(l) == "DTSTART") else { return zone.clone() };
    if lines::value(start).trim().ends_with(['Z', 'z']) { TimeZone::UTC } else { zone_named(start, zone) }
}

/// `rule_shifted` on the clock `zone`, its UNTIL written in the form it was
/// (review 23 R23-5, RFC 5545 §3.3.10): in UTC, floating (on `zone`'s clock),
/// or a day, moved by the whole days.
fn rule_shifted_in(rule: &str, days: i64, seconds: i64, zone: &TimeZone) -> Option<String> {
    let weekly = rule.to_ascii_uppercase().split(';').any(|p| p.trim() == "FREQ=WEEKLY");
    const WEEK: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let total = days * 86_400 + seconds;
    let mut parts = Vec::new();
    for part in rule.split(';') {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let moved = match key.trim().to_ascii_uppercase().as_str() {
            "BYDAY" if days == 0 => part.to_string(),
            "BYDAY" if weekly => {
                let shifted: Option<Vec<&str>> = value.split(',').map(|d| WEEK.iter().position(|w| w.eq_ignore_ascii_case(d.trim())).map(|i| WEEK[(i as i64 + days).rem_euclid(7) as usize])).collect();
                format!("{key}={}", shifted?.join(","))
            }
            "BYDAY" | "BYMONTHDAY" | "BYYEARDAY" | "BYWEEKNO" | "BYMONTH" | "BYSETPOS" if days != 0 => return None,
            "BYHOUR" | "BYMINUTE" | "BYSECOND" if seconds != 0 => return None,
            "UNTIL" if total != 0 => {
                let value = value.trim();
                if value.len() == 8 {
                    // A day: moved by the whole days alone.
                    let day = Date::strptime("%Y%m%d", value).ok()?.checked_add(jiff::Span::new().try_days(days).ok()?).ok()?;
                    format!("{key}={}", day.strftime("%Y%m%d"))
                } else {
                    let until = moment_in("", value, zone)?.with_time_zone(zone.clone());
                    let shifted = until.datetime().checked_add(jiff::SignedDuration::from_secs(total)).ok()?.to_zoned(zone.clone()).ok()?;
                    if value.ends_with(['Z', 'z']) { format!("{key}={}", shifted.timestamp().strftime("%Y%m%dT%H%M%SZ")) } else { format!("{key}={}", shifted.datetime().strftime("%Y%m%dT%H%M%S")) }
                }
            }
            _ => part.to_string(),
        };
        parts.push(moved);
    }
    Some(parts.join(";"))
}

/// The times a series leaves out (EXDATE of its main VEVENT) on the lines
/// `which` says, as instants: those Sioul derived (a parameter of its own on
/// the line) apart from the person's (review 22 R22-2).
pub fn left_out_times_on(text: &str, which: &dyn Fn(&str) -> bool, zone: &TimeZone) -> Vec<i64> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return Vec::new() };
    own_lines(&source[master]).filter(|l| lines::name(l) == "EXDATE" && which(l)).flat_map(|line| lines::value(line).split(',').filter_map(|v| moment_in(line, v, zone).map(|z| z.timestamp().as_second())).collect::<Vec<_>>()).collect()
}

/// EXDATE lines leaving out `times` of the series `text`, each written as its
/// main VEVENT's DTSTART is, with `param` (`X-NAME=value`) after the name.
pub fn left_out_lines(text: &str, times: &[i64], param: &str, zone: &TimeZone) -> Vec<String> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return Vec::new() };
    let Some(dtstart) = source[master].iter().find(|l| lines::name(l) == "DTSTART").cloned() else { return Vec::new() };
    times.iter().filter_map(|at| Timestamp::from_second(*at).ok()).map(|at| written_like(&dtstart, "EXDATE", at, zone).replacen("EXDATE", &format!("EXDATE;{param}"), 1)).collect()
}

/// A series' time given an event of its own (RECURRENCE-ID), read from the
/// file alone (journeys J4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Override {
    /// The instant its RECURRENCE-ID names.
    pub rid: i64,
    pub start: i64,
    pub end: i64,
    pub cancelled: bool,
    /// Its own lines (its alarms aside), unfolded.
    pub lines: Vec<String>,
}

/// A series' times given an event of their own (`Override`), in file order.
pub fn overrides(text: &str, zone: &TimeZone) -> Vec<Override> {
    cut(text)
        .events
        .iter()
        .filter_map(|event| {
            let own: Vec<&String> = own_lines(event).collect();
            let rid = own.iter().find(|l| lines::name(l) == "RECURRENCE-ID").and_then(|l| instant_in(l, zone))?;
            let start = own.iter().find(|l| lines::name(l) == "DTSTART").and_then(|l| instant_in(l, zone))?;
            let end = own
                .iter()
                .find(|l| lines::name(l) == "DTEND")
                .and_then(|l| instant_in(l, zone))
                .or_else(|| own.iter().find(|l| lines::name(l) == "DURATION").and_then(|l| crate::tasks::minutes_of(lines::value(l)).map(|m| start + m * 60)))
                .unwrap_or(start);
            let cancelled = own.iter().any(|l| lines::name(l) == "STATUS" && lines::value(l).trim().eq_ignore_ascii_case("CANCELLED"));
            Some(Override { rid, start, end, cancelled, lines: own.into_iter().cloned().collect() })
        })
        .collect()
}

/// A series' text with its main VEVENT's times set to `start`–`end`, in its
/// own form, stamped `stamp` (UTC): what a journey of a repeating
/// appointment takes when the series moves (journeys J4), the same bytes on
/// every device. Its rule, left-out times and changed times are left as
/// they are. None when it does not read or `end` is not after `start`.
pub fn master_retimed(text: &str, start: i64, end: i64, stamp: &str, zone: &TimeZone) -> Option<String> {
    let (from, to) = (Timestamp::from_second(start).ok()?, Timestamp::from_second(end).ok()?);
    if to <= from {
        return None;
    }
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    let like = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned()?;
    let block = retimed_stamped(&source[master.clone()], &like, from, to, None, &[], zone, Some(stamp));
    source.splice(master, block);
    Some(lines::fold(&source))
}

/// `master_retimed` with its times written as `like` (a DTSTART line of
/// another file) writes them: its TZID, UTC or no zone (journeys J4: a
/// journey of a series in the series' own form, so that both rules expand on
/// one clock across a change of the clocks; review 22 R22-5).
pub fn master_retimed_like(text: &str, start: i64, end: i64, stamp: &str, like: &str, zone: &TimeZone) -> Option<String> {
    let (from, to) = (Timestamp::from_second(start).ok()?, Timestamp::from_second(end).ok()?);
    if to <= from {
        return None;
    }
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    let block = retimed_stamped(&source[master.clone()], like, from, to, None, &[], zone, Some(stamp));
    source.splice(master, block);
    Some(lines::fold(&source))
}

/// What a journey of a series is derived from (review 23 R23-4), each line
/// written as the same text whatever form a server gave it (name, sorted
/// parameters and sorted value parts, without case or quotes): the main
/// VEVENT's DTSTART, DTEND, DURATION, RRULE, EXDATE, RDATE, STATUS and
/// SEQUENCE; each changed time's RECURRENCE-ID, DTSTART, DTEND and STATUS.
/// DTSTAMP, PRODID, folding and the order of lines and events left aside.
pub fn series_meaning(text: &str) -> String {
    let source = lines::unfold(text);
    let said = |line: &str| {
        let mut params: Vec<String> = lines::params(line).into_iter().map(|(k, v)| format!("{}={}", k.to_ascii_uppercase(), v.trim_matches('"').to_ascii_uppercase())).collect();
        params.sort();
        let mut parts: Vec<String> = lines::value(line).split(';').map(|p| p.trim().to_ascii_uppercase()).filter(|p| !p.is_empty()).collect();
        parts.sort();
        format!("{};{}:{}", lines::name(line).to_ascii_uppercase(), params.join(";"), parts.join(";"))
    };
    let master = master_range(&source);
    let mut blocks: Vec<String> = Vec::new();
    for range in event_ranges(&source) {
        let wanted: &[&str] = if Some(&range) == master.as_ref() { &["DTSTART", "DTEND", "DURATION", "RRULE", "EXDATE", "RDATE", "STATUS", "SEQUENCE"] } else { &["RECURRENCE-ID", "DTSTART", "DTEND", "STATUS"] };
        let mut said_lines: Vec<String> = own_lines(&source[range]).filter(|l| wanted.contains(&lines::name(l).to_ascii_uppercase().as_str())).map(|l| said(l)).collect();
        said_lines.sort();
        blocks.push(said_lines.join("\n"));
    }
    blocks.sort();
    blocks.join("\n--\n")
}

/// Whether two DTSTART lines write their times alike: the same TZID, or both
/// in UTC, or both without a zone, or both a day.
pub fn same_form(a: &str, b: &str) -> bool {
    let form = |l: &str| {
        let value = lines::value(l).trim().to_string();
        (lines::param(l, "TZID").map(|t| t.trim_matches('"').to_string()), value.ends_with('Z') || value.ends_with('z'), value.len() == 8)
    };
    form(a) == form(b)
}

/// A series' text with only the changed times (RECURRENCE-ID) whose instant
/// `keep` says kept; every other line as it was (journeys J4).
pub fn keep_overrides(text: &str, keep: &dyn Fn(i64) -> bool, zone: &TimeZone) -> Option<String> {
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    let mut ranges = event_ranges(&source);
    ranges.retain(|r| *r != master);
    let mut dropped = false;
    for range in ranges.into_iter().rev() {
        let rid = own_lines(&source[range.clone()]).find(|l| lines::name(l) == "RECURRENCE-ID").and_then(|l| instant_in(l, zone));
        if rid.is_some_and(|rid| !keep(rid)) {
            source.drain(range);
            dropped = true;
        }
    }
    if !dropped {
        return Some(text.to_string());
    }
    Some(lines::fold(&source))
}

/// A series' text with the time named `rid` given an event of its own at
/// `start`–`end`, made from its main VEVENT as `moved` makes one, stamped
/// `stamp` (UTC) rather than now, so that two devices write the same bytes,
/// `extra` lines of its own beside (journeys J4). None when it does not read.
pub fn override_stamped(text: &str, rid: i64, start: i64, end: i64, stamp: &str, extra: &[String], zone: &TimeZone) -> Option<String> {
    let (instance, from, to) = (Timestamp::from_second(rid).ok()?, Timestamp::from_second(start).ok()?, Timestamp::from_second(end).ok()?);
    if to <= from {
        return None;
    }
    let mut source = lines::unfold(text);
    let master = master_range(&source)?;
    let like = source[master.clone()].iter().find(|l| lines::name(l) == "DTSTART").cloned()?;
    let recurrence = written_like(&like, "RECURRENCE-ID", instance, zone);
    let mut block = retimed_stamped(&source[master.clone()], &like, from, to, Some(recurrence), &["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"], zone, Some(stamp));
    // Its own extra lines, before its alarms, else before its end.
    let at = block.iter().enumerate().skip(1).find(|(_, l)| lines::name(l) == "BEGIN").map_or(block.len().saturating_sub(1), |(i, _)| i);
    block.splice(at..at, extra.iter().cloned());
    source.splice(master.end..master.end, block);
    Some(lines::fold(&source))
}

/// One changed time of a series (its own VEVENT, whose RECURRENCE-ID is
/// `rid`) marked busy or free, that time alone (review B7): its TRANSP lines
/// written again, every other line and every other VEVENT as they were, its
/// SEQUENCE untouched. None when the file holds no such changed time.
pub fn set_busy_of_time(text: &str, rid: &str, busy: bool) -> Option<String> {
    let rid = rid.trim();
    if rid.is_empty() {
        return None;
    }
    let mut source = lines::unfold(text);
    let mut start = None;
    let mut nested = 0;
    let mut matches = false;
    let mut range = None;
    for (i, line) in source.iter().enumerate() {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_string();
        match (name.as_str(), start) {
            ("BEGIN", None) if value.eq_ignore_ascii_case("VEVENT") => {
                start = Some(i);
                matches = false;
            }
            ("BEGIN", Some(_)) => nested += 1,
            ("END", Some(_)) if nested > 0 => nested -= 1,
            ("RECURRENCE-ID", Some(_)) if nested == 0 => matches = value == rid,
            ("END", Some(begin)) if value.eq_ignore_ascii_case("VEVENT") => {
                if matches {
                    range = Some(begin..i + 1);
                    break;
                }
                start = None;
            }
            _ => {}
        }
    }
    let range = range?;
    let mut kept: Vec<String> = Vec::new();
    let mut depth = 0;
    for (i, line) in source[range.clone()].iter().enumerate() {
        let name = lines::name(line);
        if name == "BEGIN" && i > 0 {
            depth += 1;
        }
        if name == "END" && depth > 0 {
            depth -= 1;
        }
        if depth == 0 && name == "TRANSP" {
            continue;
        }
        kept.push(line.clone());
    }
    let end = kept.len() - 1;
    kept.insert(end, format!("TRANSP:{}", if busy { "OPAQUE" } else { "TRANSPARENT" }));
    source.splice(range, kept);
    Some(lines::fold(&source))
}

/// The lines of the main VEVENT, BEGIN to END.
fn master_range(source: &[String]) -> Option<std::ops::Range<usize>> {
    let mut start = None;
    let mut nested = 0;
    let mut is_override = false;
    for (i, line) in source.iter().enumerate() {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_ascii_uppercase();
        match (name.as_str(), start) {
            ("BEGIN", None) if value == "VEVENT" => {
                start = Some(i);
                is_override = false;
            }
            ("BEGIN", Some(_)) => nested += 1,
            ("END", Some(_)) if nested > 0 => nested -= 1,
            ("RECURRENCE-ID", Some(_)) if nested == 0 => is_override = true,
            ("END", Some(begin)) if value == "VEVENT" => {
                if !is_override {
                    return Some(begin..i + 1);
                }
                start = None;
            }
            _ => {}
        }
    }
    None
}

/// What an event file ties to: its links (LINK, RELATED-TO), its projects
/// (REFID) and its guests, read from its main VEVENT.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventRef {
    pub key: String,
    pub uid: String,
    pub summary: String,
    /// Its first start, Unix seconds; 0 when unreadable.
    pub start: i64,
    /// Its first end, Unix seconds; 0 when unreadable.
    pub end: i64,
    pub links: Vec<crate::tasks::Link>,
    pub related: Vec<crate::tasks::Relation>,
    pub projects: Vec<String>,
    /// The guests' and organizer's addresses.
    pub people: Vec<String>,
    /// Cancelled (STATUS:CANCELLED): an appointment that will not be.
    pub cancelled: bool,
    /// It comes back (RRULE, RDATE): its first start is not its next.
    pub recurring: bool,
    /// When a repeating event is over (its rule's UNTIL or COUNT, its RDATE
    /// alone): the start of its last time, or the end of the last day it may
    /// have one, Unix seconds; 0 while it goes on, or when that is not known.
    pub over: i64,
    /// It lasts the whole day.
    pub all_day: bool,
    /// The task it is the time block of (`X-SIOUL-TASK`, `blocks`), by UID; "" for an event of its own.
    pub task: String,
    /// A leg's anchor to its appointment (`anchors`); none for any other event.
    pub anchor: Option<crate::anchors::Anchor>,
    /// A journey's way (`X-SIOUL-WAY`, journeys J1): its id, "" unsaid; what a rule reads (J6).
    pub way: String,
    /// Its place (`LOCATION`), as written: the places used before, which the
    /// event form suggests from this device alone; "" for none.
    pub location: String,
    /// The card its place is (`location::Place::contact`); "" for none: its words name that card.
    pub place_card: String,
    /// Its notes (`DESCRIPTION`), as written: what the search looks in (`thingsearch`).
    pub notes: String,
    /// Its categories (`CATEGORIES`).
    pub categories: Vec<String>,
    /// To be confirmed (STATUS:TENTATIVE).
    pub tentative: bool,
    /// What it needs, as its own file says it (`RESOURCES`, shared supplies
    /// B1); the person's own for an event that may not be written are read
    /// beside it (`supplyneeds::event_needs`).
    pub needs: Vec<crate::supplyneeds::Need>,
    /// What it needs in the person's own words for it (`own-time.toml`), read
    /// with the events by `links::Loaded::read`, off the window's thread, so
    /// that a card reads no file (review 27 R27-8); empty for none.
    pub own_needs: Vec<crate::supplyneeds::Need>,
    /// What there is to pay for it (« À payer », `pay::PAY`), as its own file says it.
    pub to_pay: Vec<crate::pay::Pay>,
    /// The same in the person's own file, for an event that may not be
    /// written; read as `own_needs`; empty for none.
    pub own_pays: Vec<crate::pay::Pay>,
    /// Its guests' addresses (ATTENDEE), the organizer aside.
    pub guests: Vec<String>,
    /// Those of them that declined it whole (`EventRef::declined`), lower case.
    pub declined_by: Vec<String>,
    /// Its organizer's address, lower case; "" for none.
    pub organizer: String,
    /// The addresses of the cards it is with (`CONTACT;ALTREP=…`, RFC 5545
    /// §3.8.4.2): `urn:uuid:<UID>` as an extension's door or another program
    /// writes it (`contacts::uid_uri`), or Sioul's `sioul:contact/<UID>`. A
    /// contact without an address names no card.
    pub contacts: Vec<String>,
    /// When it was made (CREATED; never DTSTAMP, which every change rewrites), Unix seconds; 0 when unsaid:
    /// what "an event is made" is read by (`wiring::items`).
    pub created: i64,
    /// When it last changed (LAST-MODIFIED, else DTSTAMP, which Sioul's writers
    /// and most programs rewrite at each change), Unix seconds; 0 when unsaid:
    /// what a move is named by in the rules (`wiring::objects::change_stamp`).
    pub modified: i64,
}

impl EventRef {
    /// Whether you, by your addresses `own` (lower case), declined it whole. Your other address
    /// declining a meeting you organize is a guest's answer, never yours.
    pub fn declined(&self, own: &[String]) -> bool {
        !own.contains(&self.organizer) && self.declined_by.iter().any(|a| own.contains(a))
    }
}

/// The ties of one event's text; None when it holds no event. A file of
/// changed times alone, without their series (an invitation to one time of
/// someone else's meeting, the series left on the organizer's side), is read
/// from its first VEVENT and counted as repeating: its times are found as a
/// series' are, each by its RECURRENCE-ID (`turns`), and its start is its
/// first time. Before 10 November 2026 it was no event, and the pickers
/// never found it.
pub fn event_ref(text: &str, key: &str, zone: &TimeZone) -> Option<EventRef> {
    let source = lines::unfold(text);
    let (master, times_alone) = match master_range(&source) {
        Some(master) => (master, false),
        None => (event_ranges(&source).into_iter().next()?, true),
    };
    let mut found = EventRef { key: key.to_string(), recurring: times_alone, ..EventRef::default() };
    found.place_card = crate::location::of_event_lines(&source[master.clone()]).contact;
    let (mut last_modified, mut stamped): (Option<i64>, Option<i64>) = (None, None);
    let mut nested = 0usize;
    let (mut rule, mut dates) = (String::new(), false);
    for line in &source[master.start + 1..master.end - 1] {
        let name = lines::name(line);
        match name.as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            _ if nested > 0 => {}
            "UID" => found.uid = lines::value(line).trim().to_string(),
            "SUMMARY" => found.summary = lines::unescape(lines::value(line).trim()),
            "LOCATION" => found.location = lines::unescape(lines::value(line).trim()),
            "DESCRIPTION" => found.notes = lines::unescape(lines::value(line).trim()),
            "CATEGORIES" => found.categories.extend(crate::tasks::split_list(lines::value(line))),
            crate::supplyneeds::RESOURCES => found.needs.extend(crate::supplyneeds::of_value(lines::value(line))),
            crate::pay::PAY => found.to_pay.extend(crate::pay::of_line(line)),
            "LINK" => found.links.push(crate::tasks::link_of(line)),
            "RELATED-TO" => found.related.push(crate::tasks::relation_of(line)),
            "REFID" => found.projects.push(lines::unescape(lines::value(line).trim())),
            "CONTACT" => found.contacts.extend(lines::param(line, "ALTREP").map(|uri| uri.trim().to_string()).filter(|uri| !uri.is_empty())),
            "ATTENDEE" | "ORGANIZER" => {
                found.people.push(address(lines::value(line)));
                if name == "ATTENDEE" {
                    found.guests.push(address(lines::value(line)));
                    if lines::param(line, "PARTSTAT").is_some_and(|p| p.eq_ignore_ascii_case("DECLINED")) {
                        found.declined_by.push(address(lines::value(line)).trim().to_lowercase());
                    }
                } else if found.organizer.is_empty() {
                    found.organizer = address(lines::value(line)).trim().to_lowercase();
                }
            }
            "STATUS" => {
                found.cancelled = lines::value(line).trim().eq_ignore_ascii_case("CANCELLED");
                found.tentative = lines::value(line).trim().eq_ignore_ascii_case("TENTATIVE");
            }
            "RRULE" => {
                found.recurring = true;
                rule = lines::value(line).trim().to_string();
            }
            "RDATE" => (found.recurring, dates) = (true, true),
            "CREATED" => found.created = crate::tasks::zoned_line(line, zone).map_or(found.created, |z| z.timestamp().as_second()),
            "LAST-MODIFIED" => last_modified = crate::tasks::zoned_line(line, zone).map(|z| z.timestamp().as_second()),
            "DTSTAMP" => stamped = crate::tasks::zoned_line(line, zone).map(|z| z.timestamp().as_second()),
            name if name == crate::blocks::TASK => found.task = lines::value(line).trim().to_string(),
            _ => {}
        }
    }
    // One of its times has an answer of its own, or may have: the series is not declined whole.
    if event_ranges(&source).len() > 1 {
        found.declined_by.clear();
    }
    found.anchor = crate::anchors::parse(text);
    found.way = crate::anchors::way_of(text).map_or("", crate::anchors::Way::id).to_string();
    found.modified = last_modified.or(stamped).unwrap_or(0);
    if times_alone {
        let times = turns(text, i64::MIN, i64::MAX, zone);
        if let Some(first) = times.first() {
            (found.start, found.end, found.all_day) = (first.start, first.end, first.all_day);
            found.over = times.last().map_or(0, |last| last.start);
            // Cancelled when none of its times stands: one of them cancelled is that time's alone (`times_out`).
            found.cancelled = times.iter().all(|t| t.cancelled);
        }
        return Some(found);
    }
    if found.recurring {
        found.over = over(text, &rule, dates || event_ranges(&source).len() > 1, zone);
    }
    let edit = edit_of_text(text, zone);
    found.all_day = edit.as_ref().is_some_and(|e| e.all_day);
    found.start = edit.as_ref().and_then(|e| {
        let at: DateTime = if e.all_day { format!("{}T00:00", e.start).parse().ok()? } else { e.start.parse().ok()? };
        // Its form's time is on its own clock.
        at.to_zoned(clock_zone(&e.clock).unwrap_or_else(|| zone.clone())).ok().map(|z| z.timestamp().as_second())
    }).unwrap_or(0);
    found.end = edit.is_some().then(|| first_times(text, zone).map(|(_, end)| end)).flatten().unwrap_or(0);
    Some(found)
}

/// When a repeating event is over (`EventRef::over`), from its `rule` ("" for
/// dates alone). `beside`: times its rule does not say (RDATE, a time moved),
/// looked for one by one as a number of times is.
fn over(text: &str, rule: &str, beside: bool, zone: &TimeZone) -> i64 {
    let (ends, until, _) = end_of_value(rule, zone);
    if ends.is_empty() && !rule.is_empty() {
        return 0;
    }
    if ends == "until" && !beside {
        return until.parse::<Date>().ok().and_then(|d| d.tomorrow().ok()).and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(0, |z| z.timestamp().as_second() - 1);
    }
    let times = turns(text, i64::MIN, i64::MAX, zone);
    // As many as are looked at: there may be more.
    if times.len() >= TURNS_LOOKED_AT { 0 } else { times.last().map_or(0, |t| t.start) }
}

/// The start of the latest time of a repeating event's file begun by `now`,
/// never one cancelled; of a series cancelled whole, the latest begun before it
/// last changed (its cancelling, or later). None when none is found in the 400
/// days before its end or before now.
pub fn last_turn(event: &EventRef, now: i64, zone: &TimeZone) -> Option<i64> {
    let text = crate::files::read_to_string(std::path::Path::new(&event.key)).ok()?;
    let to = if event.over > 0 { now.min(event.over) } else { now };
    let to = if event.cancelled && event.modified > 0 { to.min(event.modified) } else { to };
    turns(&text, to - 400 * 86_400, to + 1, zone).into_iter().filter(|t| t.start <= to && (event.cancelled || !t.cancelled)).map(|t| t.start).max()
}

/// The ties of every event, in every calendar.
///
/// Never the calendars of busy blocks Sioul keeps for your availabilities
/// (`availability::mirror_places`): their events are your own events again,
/// so every list, search and picker built on these (the links' world, the
/// Agenda's « Liste », « Lier à… », the agents' `find`, the rules) would show
/// each of your events twice, the second as « Occupé » (the owner's bug of
/// 23 December 2026). They are never offered in a filter either
/// (`agendas::in_filter`).
pub fn event_refs() -> Vec<EventRef> {
    event_refs_of(&without_mirrors(vdir::collections(Kind::Calendars), &crate::availability::mirror_places()))
}

/// `calendars` but the mirrors among them (`mirrors`: (account, folder id)).
pub fn without_mirrors(calendars: Vec<Collection>, mirrors: &[(String, String)]) -> Vec<Collection> {
    calendars.into_iter().filter(|c| !mirrors.iter().any(|(account, id)| c.account == *account && c.id == *id)).collect()
}

/// The ties of every event of `calendars` alone.
pub fn event_refs_of(calendars: &[Collection]) -> Vec<EventRef> {
    let zone = crate::zone::current();
    calendars
        .iter()
        .flat_map(|c| c.items())
        .filter_map(|path| {
            let text = crate::files::read_to_string(&path).ok()?;
            text.to_ascii_uppercase().contains("BEGIN:VEVENT").then(|| event_ref(&text, &path.display().to_string(), &zone)).flatten()
        })
        .collect()
}

/// Where a new event goes: the calendar chosen in Agenda ⚙
/// (`agenda.calendar`), while it can be written to and is shown here; else
/// the first calendar that can be written to and takes events, the one made
/// for time blocks last (`blocks::CALENDAR`).
pub fn default_calendar() -> Option<Collection> {
    let chosen = crate::config::Config::load(&crate::config::default_path()).ok().and_then(|c| c.agenda.calendar).filter(|c| !c.trim().is_empty());
    default_calendar_of(chosen.as_deref())
}

/// `default_calendar`, the choice given.
pub fn default_calendar_of(chosen: Option<&str>) -> Option<Collection> {
    default_calendar_among(&writable_calendars(), chosen, &|c| c.shared_by().is_some())
}

/// `default_calendar_of` among `writable`: the one chosen (your word), else
/// one of your own, never a calendar someone else shares with you (the
/// person's word of 15 December 2026) nor, first, the one made for time
/// blocks; a shared one only when no calendar of yours can take an event.
pub fn default_calendar_among(writable: &[Collection], chosen: Option<&str>, shared: &dyn Fn(&Collection) -> bool) -> Option<Collection> {
    if let Some(found) = chosen.and_then(|id| writable.iter().find(|c| format!("{}/{}", c.account, c.id) == id)) {
        return Some(found.clone());
    }
    let own: Vec<&Collection> = writable.iter().filter(|c| !shared(c)).collect();
    let pool: Vec<&Collection> = if own.is_empty() { writable.iter().collect() } else { own };
    pool.iter().copied().find(|c| c.id != crate::blocks::CALENDAR).or(pool.first().copied()).cloned()
}

/// The file a new event gets in a calendar.
pub fn new_path(calendar: &Collection) -> PathBuf {
    calendar.dir.join(format!("{}.ics", vdir::new_name()))
}

/// An invitation (iTIP, RFC 5546) carried by a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Invitation {
    /// "REQUEST", "CANCEL", "REPLY", "PUBLISH"…
    pub method: String,
    pub uid: String,
    pub summary: String,
    pub location: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub organizer: String,
    pub organizer_address: String,
    pub attendees: Vec<Attendee>,
}

/// When an invitation's meeting is, as its card in the reader says it, on
/// the clock shown (`zone`): "Friday 15 January, 10:00 – 10:30"; an
/// invitation written on another clock says both, as the event card does
/// (`timeline::both_times`): "10:00 – 10:30 here · 04:00 – 04:30 New York".
/// One written on the clock shown, or in UTC once (most servers' way), says
/// no zone (the conservative choice of 10 December 2026: the time shown is
/// always yours, as in every view; another clock is said only where it
/// differs, so that the card never adds words that change nothing). `text`
/// is the invitation's calendar, `asked` what `invitation` read of it.
pub fn invitation_when(text: &str, asked: &Invitation, zone: &TimeZone, tr: &crate::i18n::Translator) -> String {
    let at = |t: i64| Timestamp::from_second(t).map(|t| t.to_zoned(zone.clone())).ok();
    let (Some(start), end) = (at(asked.start), at(asked.end)) else { return String::new() };
    if asked.all_day {
        return tr.day(start.date());
    }
    let Some(end) = end else { return String::new() };
    let here = format!("{} – {}", start.strftime("%H:%M"), end.strftime("%H:%M"));
    let clock = Some(clock_of_text(text, zone)).filter(|c| *c != crate::zone::name_of(zone, start.timestamp())).unwrap_or_default();
    let both = crate::timeline::both_times(&here, asked.start, asked.end, &clock, tr);
    format!("{}, {}", tr.day(start.date()), if both.is_empty() { here } else { both })
}

/// What an invitation asks, from the text of its `text/calendar` part; times
/// without a zone are taken in `zone`, yours.
pub fn invitation(text: &str, zone: &TimeZone) -> Option<Invitation> {
    let ical = parse(&utc_series(text))?;
    let method = ical
        .components
        .iter()
        .find(|c| c.component_type == ICalendarComponentType::VCalendar)
        .and_then(|c| c.property(&ICalendarProperty::Method))
        .and_then(|e| e.values.first())
        .map(|v| match v {
            ICalendarValue::Method(m) => format!("{m:?}").to_ascii_uppercase(),
            other => other.as_text().unwrap_or_default().to_ascii_uppercase(),
        })
        .unwrap_or_else(|| "PUBLISH".into());
    let tz = calcard_zone(zone);
    let (index, event) = ical.components.iter().enumerate().find(|(_, c)| c.component_type == ICalendarComponentType::VEvent)?;
    let first = ical.expand_dates(tz, FIRST_LOOKED_AT).events.into_iter().find(|e| e.comp_id as usize == index)?;
    let start = first.start.timestamp();
    let end = match first.end {
        TimeOrDelta::Time(end) => end.timestamp(),
        TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
    };
    let (organizer, attendees) = people(event);
    let organizer_address = event.property(&ICalendarProperty::Organizer).and_then(|e| e.values.first()).and_then(ICalendarValue::as_text).map(address).unwrap_or_default();
    Some(Invitation {
        method,
        uid: event.uid().unwrap_or_default().to_string(),
        summary: lines::unescape(&text_of(event, &ICalendarProperty::Summary)),
        location: lines::unescape(&text_of(event, &ICalendarProperty::Location)),
        start,
        end,
        all_day: is_all_day(event),
        organizer,
        organizer_address,
        attendees,
    })
}

/// Your answer to an invitation (iTIP REPLY, RFC 5546 §3.2.3): the event with
/// you alone among the guests, your answer in PARTSTAT. `answer`: "ACCEPTED",
/// "DECLINED" or "TENTATIVE".
pub fn reply(text: &str, me: &str, answer: &str) -> Option<String> {
    let source = lines::unfold(text);
    // Its series, else the one time of it the message carries (an update of one occurrence).
    let master = master_range(&source).or_else(|| first_event(&source))?;
    let mine = |line: &str| address(lines::value(line)).eq_ignore_ascii_case(me);
    let attendee = source[master.clone()].iter().find(|l| lines::name(l) == "ATTENDEE" && mine(l)).cloned().unwrap_or_else(|| format!("ATTENDEE:mailto:{me}"));
    let attendee = with_answer(&attendee, answer);
    let kept = ["UID", "SEQUENCE", "DTSTART", "DTEND", "DURATION", "SUMMARY", "ORGANIZER", "RECURRENCE-ID"];
    let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string(), "METHOD:REPLY".to_string()];
    // The zones the event's times name.
    let mut in_zone = false;
    for line in &source {
        let name = lines::name(line);
        let upper = lines::value(line).trim().to_ascii_uppercase();
        if name == "BEGIN" && upper == "VTIMEZONE" {
            in_zone = true;
        }
        if in_zone {
            out.push(line.clone());
        }
        if name == "END" && upper == "VTIMEZONE" {
            in_zone = false;
        }
    }
    out.push("BEGIN:VEVENT".to_string());
    out.extend(source[master].iter().filter(|l| kept.contains(&lines::name(l).as_str())).cloned());
    out.push(format!("DTSTAMP:{}", utc(&crate::zone::now())));
    out.push(attendee);
    out.extend(["END:VEVENT".to_string(), "END:VCALENDAR".to_string()]);
    Some(lines::fold(&out))
}

/// A guest's line with `answer` in its PARTSTAT, RSVP dropped: an answer
/// asks for none. A line without its colon (a broken file) has no value: all
/// of it is the head.
fn with_answer(attendee: &str, answer: &str) -> String {
    let at = attendee.len().checked_sub(lines::value(attendee).len() + 1).filter(|&at| attendee.as_bytes().get(at) == Some(&b':')).unwrap_or(attendee.len());
    let (head, value) = attendee.split_at(at);
    let params: Vec<&str> = head.split(';').skip(1).filter(|p| !p.to_ascii_uppercase().starts_with("PARTSTAT=") && !p.to_ascii_uppercase().starts_with("RSVP=")).collect();
    let mut out = String::from("ATTENDEE");
    for param in params {
        out.push(';');
        out.push_str(param);
    }
    out.push_str(&format!(";PARTSTAT={answer}{value}"));
    out
}

/// An invitation's event as your calendar keeps it once you answered: as the
/// organizer sent it (`stored`), your own line among the guests (`me`, by
/// address) saying your answer ("ACCEPTED", "TENTATIVE"), as an attendee's
/// copy says it (RFC 5546 §3.2.3). Your other devices, and any calendar
/// reading the server, then know what you answered; two devices answering
/// the same invitation can tell whether they said the same (`answers`).
/// Unchanged but for METHOD when you are not among the guests by that address.
pub fn stored_answered(text: &str, me: &str, answer: &str) -> String {
    let mut source = lines::unfold(&stored(text));
    if let Some(master) = master_range(&source) {
        for line in &mut source[master] {
            if lines::name(line) == "ATTENDEE" && !me.is_empty() && address(lines::value(line)).eq_ignore_ascii_case(me) {
                *line = with_answer(line, answer);
            }
        }
    }
    lines::fold(&source)
}

/// Each guest's answer in an event, by address (lower case): its PARTSTAT,
/// "NEEDS-ACTION" when it says none; the event's own guests, not those of a
/// changed occurrence. Empty for what has no guests (a contact, a task).
pub fn answers(text: &str) -> BTreeMap<String, String> {
    let source = lines::unfold(text);
    let Some(master) = master_range(&source) else { return BTreeMap::new() };
    source[master]
        .iter()
        .filter(|l| lines::name(l) == "ATTENDEE")
        .map(|l| (address(lines::value(l)).to_ascii_lowercase(), lines::param(l, "PARTSTAT").map_or_else(|| "NEEDS-ACTION".to_string(), |p| p.to_ascii_uppercase())))
        .collect()
}

/// The first VEVENT of a calendar, its lines' range.
fn first_event(source: &[String]) -> Option<std::ops::Range<usize>> {
    let start = source.iter().position(|l| lines::name(l) == "BEGIN" && lines::value(l).trim().eq_ignore_ascii_case("VEVENT"))?;
    let mut nested = 0usize;
    for (i, line) in source.iter().enumerate().skip(start + 1) {
        match lines::name(line).as_str() {
            "BEGIN" => nested += 1,
            "END" if nested > 0 => nested -= 1,
            "END" => return Some(start..i + 1),
            _ => {}
        }
    }
    None
}

/// A calendar cut into what it holds around its events (`head`: its own
/// lines, its time zones) and its events, each whole (its alarms in it).
struct Cut {
    head: Vec<String>,
    events: Vec<Vec<String>>,
}

fn cut(text: &str) -> Cut {
    let mut out = Cut { head: Vec::new(), events: Vec::new() };
    let mut event: Vec<String> = Vec::new();
    let (mut inside, mut nested) = (false, 0usize);
    for line in lines::unfold(text) {
        let name = lines::name(&line);
        let upper = lines::value(&line).trim().to_ascii_uppercase();
        if !inside {
            if name == "BEGIN" && upper == "VEVENT" {
                (inside, nested) = (true, 0);
                event = vec![line];
            } else if !(name == "END" && upper == "VCALENDAR") {
                out.head.push(line);
            }
            continue;
        }
        let ends = match name.as_str() {
            "BEGIN" => {
                nested += 1;
                false
            }
            "END" if nested > 0 => {
                nested -= 1;
                false
            }
            "END" => true,
            _ => false,
        };
        event.push(line);
        if ends {
            inside = false;
            out.events.push(std::mem::take(&mut event));
        }
    }
    out
}

impl Cut {
    fn text(&self) -> String {
        let mut out = self.head.clone();
        out.extend(self.events.iter().flatten().cloned());
        out.push("END:VCALENDAR".to_string());
        lines::fold(&out)
    }
}

/// An event's lines of its own, its alarms' aside.
fn own_lines(event: &[String]) -> impl Iterator<Item = &String> {
    let mut nested = 0usize;
    event.iter().enumerate().filter(move |(i, line)| {
        let name = lines::name(line);
        let inside = nested > 0;
        if *i > 0 && name == "BEGIN" {
            nested += 1;
        } else if name == "END" && nested > 0 {
            nested -= 1;
            return false;
        }
        !inside && !(name == "BEGIN" && nested > 0)
    }).map(|(_, line)| line)
}

/// Which time of a series an event is, "" for the series itself: its
/// RECURRENCE-ID as the instant it names when its zone reads here
/// (`@<Unix seconds>`), so that two servers writing it otherwise (UTC, or a
/// zone renamed) name one time; else its zone and value as written (review
/// of 36002ea's check, low 7).
fn which_time(event: &[String]) -> String {
    let Some(line) = own_lines(event).find(|l| lines::name(l) == "RECURRENCE-ID") else { return String::new() };
    let (value, zone) = (lines::value(line).trim().to_string(), lines::param(line, "TZID"));
    instant_of(&value, zone.as_deref()).map_or_else(|| format!("{}|{value}", zone.unwrap_or_default()), |at| format!("@{at}"))
}

/// Where one time of a series went: the start, Unix seconds, of the changed
/// occurrence whose RECURRENCE-ID names the instant `start` (moved "only this
/// time", here or on another device); none when no changed occurrence names
/// it. A card open on that time follows it there (review of 590eb18, later
/// 7). Times without a zone read in `zone`.
pub fn moved_to(text: &str, start: i64, zone: &TimeZone) -> Option<i64> {
    cut(text).events.iter().find_map(|event| {
        let id = own_lines(event).find(|l| lines::name(l) == "RECURRENCE-ID")?;
        if instant_in(id, zone)? != start {
            return None;
        }
        instant_in(own_lines(event).find(|l| lines::name(l) == "DTSTART")?, zone)
    })
}

/// A DATE-TIME line's instant, Unix seconds: in UTC, in the zone it names, or
/// floating in `zone`; a date alone, its midnight in `zone`.
pub(crate) fn instant_in(line: &str, zone: &TimeZone) -> Option<i64> {
    let value = lines::value(line).trim().to_string();
    let named = lines::param(line, "TZID");
    if let Some(at) = instant_of(&value, named.as_deref()) {
        return Some(at);
    }
    if named.is_some() || value.ends_with('Z') {
        return None;
    }
    let civil = jiff::civil::DateTime::strptime("%Y%m%dT%H%M%S", &value).or_else(|_| jiff::civil::Date::strptime("%Y%m%d", &value).map(|d| d.at(0, 0, 0, 0))).ok()?;
    civil.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// A DATE-TIME as an instant, Unix seconds: in UTC (its Z), or in the zone
/// it names; a floating time, a date alone or a zone not known here: none.
fn instant_of(value: &str, zone: Option<&str>) -> Option<i64> {
    let (civil, utc) = match value.strip_suffix('Z') {
        Some(civil) => (civil, true),
        None => (value, false),
    };
    let civil = jiff::civil::DateTime::strptime("%Y%m%dT%H%M%S", civil).ok()?;
    let zone = if utc {
        TimeZone::UTC
    } else {
        match clock_of(zone?) {
            Clock::Zone(zone) => zone,
            Clock::Yours | Clock::Unknown => return None,
        }
    };
    civil.to_zoned(zone).ok().map(|z| z.timestamp().as_second())
}

/// Where Sioul keeps, in your copy of an invitation's event, the SEQUENCE
/// its organizer sent: what an update is compared with, never the SEQUENCE
/// of the copy, which an older Sioul raised at each save of your own lines
/// (review of 36002ea's check, must-fix 6).
pub const ORGANIZER_SEQUENCE: &str = "X-SIOUL-SEQUENCE";

/// Where Sioul keeps, beside the organizer's SEQUENCE, the DTSTAMP of the
/// message it came with (Unix seconds): when the organizer made it (RFC 5545
/// §3.8.7.2), what tells apart two messages of one SEQUENCE (RFC 5546
/// §2.1.5); the copy's own DTSTAMP is written again at each save (the check
/// of 1b6795e, M7).
pub const ORGANIZER_DTSTAMP: &str = "X-SIOUL-DTSTAMP";

/// Whether a line is one of the organizer's that Sioul keeps (`ORGANIZER_SEQUENCE`, `ORGANIZER_DTSTAMP`): never yours.
fn organizers(name: &str) -> bool {
    name == ORGANIZER_SEQUENCE || name == ORGANIZER_DTSTAMP
}

/// The organizer's SEQUENCE an event of your copy holds (`ORGANIZER_SEQUENCE`); none written yet.
fn organizers_sequence(event: &[String]) -> Option<i64> {
    own_lines(event).find(|l| lines::name(l) == ORGANIZER_SEQUENCE).and_then(|l| lines::value(l).trim().parse().ok())
}

/// The organizer's message's DTSTAMP an event of your copy keeps (`ORGANIZER_DTSTAMP`).
fn organizers_stamp(event: &[String]) -> Option<i64> {
    own_lines(event).find(|l| lines::name(l) == ORGANIZER_DTSTAMP).and_then(|l| lines::value(l).trim().parse().ok())
}

/// A stamp of an event's own lines (DTSTAMP, LAST-MODIFIED: UTC), in Unix seconds.
fn stamp_of(event: &[String], name: &str) -> Option<i64> {
    own_lines(event).find(|l| lines::name(l) == name).and_then(|l| instant_of(lines::value(l).trim(), None))
}

/// An event with the organizer's SEQUENCE and its message's DTSTAMP kept on lines of their own, once.
fn with_organizers_sequence(event: &[String]) -> Vec<String> {
    let kept: Vec<String> = without_own(&without_own(event, ORGANIZER_SEQUENCE), ORGANIZER_DTSTAMP);
    let mut said = vec![format!("{ORGANIZER_SEQUENCE}:{}", sequence_of(event))];
    if let Some(stamp) = stamp_of(event, "DTSTAMP") {
        said.push(format!("{ORGANIZER_DTSTAMP}:{stamp}"));
    }
    with_lines(&kept, &said)
}

/// Whether a message's event is older than an event of your copy (RFC 5546
/// §2.1.5): by the organizer's SEQUENCE and DTSTAMP the copy keeps, the
/// SEQUENCE first, then the DTSTAMP; a copy that keeps none (one a server
/// put in your calendar, an older Sioul's): only when the message's
/// SEQUENCE is below the copy's, and it was made before the copy last
/// changed (LAST-MODIFIED: a server's is the organizer's change, an older
/// Sioul's your save); either time unsaid, written as before, since an
/// older Sioul raised the copy's SEQUENCE at your saves (the check of
/// 36002ea, must-fix 6; the check of 1b6795e, M7, M8).
fn older_than(event: &[String], copy: &[String]) -> bool {
    let (sequence, stamp) = (sequence_of(event), stamp_of(event, "DTSTAMP"));
    match organizers_sequence(copy) {
        Some(known) => sequence < known || (sequence == known && stamp.zip(organizers_stamp(copy)).is_some_and(|(made, kept)| made < kept)),
        None => sequence < sequence_of(copy) && stamp.zip(stamp_of(copy, "LAST-MODIFIED")).is_some_and(|(made, changed)| made < changed),
    }
}

/// An event's lines without its own lines of that name (its alarms' kept).
fn without_own(event: &[String], name: &str) -> Vec<String> {
    let mut nested = 0usize;
    event
        .iter()
        .enumerate()
        .filter(|(i, line)| {
            let line_name = lines::name(line);
            if *i > 0 && line_name == "BEGIN" {
                nested += 1;
            } else if line_name == "END" && nested > 0 {
                nested -= 1;
                return true;
            }
            !(nested == 0 && line_name == name)
        })
        .map(|(_, line)| line.clone())
        .collect()
}

fn sequence_of(event: &[String]) -> i64 {
    own_lines(event).find(|l| lines::name(l) == "SEQUENCE").and_then(|l| lines::value(l).trim().parse().ok()).unwrap_or(0)
}

/// The organizer an event names, by address (lower case); "" none.
fn organizer_of(event: &[String]) -> String {
    own_lines(event).find(|l| lines::name(l) == "ORGANIZER").map(|l| address(lines::value(l)).trim().to_lowercase()).unwrap_or_default()
}

/// `extra` lines put into an event, among its own lines, before its alarms.
fn with_lines(event: &[String], extra: &[String]) -> Vec<String> {
    let at = event.iter().enumerate().skip(1).find(|(_, l)| lines::name(l) == "BEGIN").map_or(event.len().saturating_sub(1), |(i, _)| i);
    let mut out = event[..at].to_vec();
    out.extend(extra.iter().cloned());
    out.extend(event[at..].iter().cloned());
    out
}

/// What an invitation's answer did to the copy your calendar holds (`answered_into`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answered {
    /// The copy as it is now, to write.
    Written(String),
    /// Nothing to change: it holds what the message carries already.
    Same,
    /// Older than the copy (the organizer's SEQUENCE, then its message's
    /// DTSTAMP, `older_than`): its times never written; your answer alone
    /// written into the copy, to write (none when it said so already).
    Older(Option<String>),
    /// Not from the copy's organizer, or for a meeting you organize: nothing written.
    Refused,
}

/// Someone else's meeting `newer` with your own answers as `copy` says them:
/// your ATTENDEE line of each time (by any of `own`) given the PARTSTAT of
/// the same time in the copy, else of its series, its RSVP as the copy has
/// it; a time where the copy names you without an answer, or does not name
/// you, as `newer` says. An updated booking's file opened again keeps your
/// "accepted", and no server mails its organizer a REPLY for an answer you
/// never changed (third review of the organizer's door, R7).
fn with_own_answers(copy: &str, newer: &str, own: &[String]) -> String {
    let there = cut(copy);
    let mine = |event: &[String]| -> Option<String> {
        own_lines(event).find(|l| lines::name(l) == "ATTENDEE" && own.iter().any(|a| address(lines::value(l)).eq_ignore_ascii_case(a))).cloned()
    };
    let series = there.events.iter().find(|e| which_time(e).is_empty()).and_then(|e| mine(e));
    let mut out = cut(newer);
    let mut changed = false;
    for event in &mut out.events {
        let time = which_time(event);
        let kept = there.events.iter().find(|e| which_time(e) == time).and_then(|e| mine(e)).or_else(|| series.clone());
        let Some(kept) = kept.filter(|l| lines::param(l, "PARTSTAT").is_some()) else { continue };
        let answer = lines::param(&kept, "PARTSTAT").unwrap_or_default();
        let rsvp = lines::param(&kept, "RSVP");
        let mut nested = 0usize;
        for (i, line) in event.clone().iter().enumerate() {
            match lines::name(line).as_str() {
                "BEGIN" if i > 0 => nested += 1,
                "END" if nested > 0 => nested -= 1,
                "ATTENDEE" if nested == 0 && own.iter().any(|a| address(lines::value(line)).eq_ignore_ascii_case(a)) => {
                    let said_now = lines::param(line, "PARTSTAT").is_some_and(|p| p.eq_ignore_ascii_case(&answer)) && lines::param(line, "RSVP") == rsvp;
                    if !said_now {
                        let mut written = with_answer(line, &answer);
                        if let Some(rsvp) = &rsvp {
                            let at = written.len() - lines::value(&written).len() - 1;
                            written.insert_str(at, &format!(";RSVP={rsvp}"));
                        }
                        event[i] = written;
                        changed = true;
                    }
                }
                _ => {}
            }
        }
    }
    if changed { out.text() } else { newer.to_string() }
}

/// An invitation answered (accepted or maybe; "" for an event published,
/// added as it is), written into the copy your calendar holds already
/// (`stored_text`): only from the copy's organizer, never for a meeting you
/// organize (`own`; review of 36002ea's check, low 8). Each of its events not
/// older than the copy's by the organizer's SEQUENCE (`ORGANIZER_SEQUENCE`;
/// a copy that keeps none takes it) is written, your own line (`me`) saying
/// `answer`, Sioul's own lines of the same time there kept (the time kept
/// around it, its costs and gain, your reminder), the organizer's SEQUENCE
/// kept. A message that carries the series replaces every time of the copy,
/// the times it no longer carries gone (its check, must-fix 7); one that
/// carries single times changes those alone (review of 36002ea, can-wait 4).
pub fn answered_into(stored_text: &str, message: &str, me: &str, answer: &str, own: &[String]) -> Answered {
    let mut there = cut(stored_text);
    let sent = cut(&stored(message));
    let theirs = there.events.iter().find(|e| which_time(e).is_empty()).or(there.events.first()).map(|e| organizer_of(e)).unwrap_or_default();
    let from = sent.events.first().map(|e| organizer_of(e)).unwrap_or_default();
    if !theirs.is_empty() && (theirs != from || own.contains(&theirs)) {
        return Answered::Refused;
    }
    let older = |event: &[String], copy: &[String]| older_than(event, copy);
    let answered = |event: &[String]| -> Vec<String> {
        event.iter().map(|l| if !answer.is_empty() && !me.is_empty() && lines::name(l) == "ATTENDEE" && address(lines::value(l)).eq_ignore_ascii_case(me) { with_answer(l, answer) } else { l.clone() }).collect()
    };
    // Sioul's own lines of the copy's time of the same instant, carried over.
    let carried = |event: Vec<String>, copy: Option<&Vec<String>>| -> Vec<String> {
        // Your reminders and your ties too (`X-SIOUL-LINK` reads as `LINK`): the message brings none (B-4).
        let ours: Vec<String> = copy.map(|c| own_lines(c).filter(|l| senders_own(l) && !organizers(&lines::name(l))).filter(|l| !event.contains(l)).cloned().collect()).unwrap_or_default();
        with_lines(&event, &ours)
    };
    let series_there = there.events.iter().position(|e| which_time(e).is_empty());
    let series_sent = sent.events.iter().find(|e| which_time(e).is_empty());
    // The series older than any time the copy holds (an update of one time
    // accepted since, say): its times never written, your answer alone
    // (the check of 1b6795e, M7 and M9).
    if let Some(series) = series_sent
        && there.events.iter().any(|e| older(series, e))
    {
        let answered_copy: Vec<Vec<String>> = there.events.iter().map(|e| answered(e)).collect();
        if answered_copy == there.events {
            return Answered::Older(None);
        }
        there.events = answered_copy;
        return Answered::Older(Some(there.text()));
    }
    let mut skipped = 0usize;
    let new_events: Vec<Vec<String>> = match series_sent {
        // The series, not older: every time of the copy replaced by the message's.
        Some(_) => sent
            .events
            .iter()
            .map(|event| {
                let time = which_time(event);
                let copy = there.events.iter().find(|e| which_time(e) == time);
                carried(with_organizers_sequence(&answered(event)), copy)
            })
            .collect(),
        // Single times: each in place of the same time there, or added.
        _ => {
            let mut events = there.events.clone();
            for event in &sent.events {
                let time = which_time(event);
                let found = events.iter().position(|e| which_time(e) == time);
                // Older than the same time there: your answer alone into it. A
                // time the copy holds no version of yet is compared with the
                // series by when its message was made alone: organizers number
                // a time's SEQUENCE their own way, and a real update dropped
                // costs more than an old one written (the check's low 30; the
                // check of 1b6795e, M7).
                let stale = match found {
                    Some(i) => older(event, &events[i]),
                    None => series_there.is_some_and(|i| stamp_of(event, "DTSTAMP").zip(organizers_stamp(&there.events[i])).is_some_and(|(made, kept)| made < kept)),
                };
                if stale {
                    if let Some(i) = found {
                        events[i] = answered(&events[i]);
                    }
                    skipped += 1;
                    continue;
                }
                let new = carried(with_organizers_sequence(&answered(event)), found.map(|i| &events[i]));
                match found {
                    Some(i) => events[i] = new,
                    None => events.push(new),
                }
            }
            events
        }
    };
    if skipped == sent.events.len() && skipped > 0 {
        return if new_events == there.events {
            Answered::Older(None)
        } else {
            there.events = new_events;
            Answered::Older(Some(there.text()))
        };
    }
    let changed = new_events != there.events;
    there.events = new_events;
    // The zones its times name, those the copy lacks.
    let mut zone: Vec<String> = Vec::new();
    let mut in_zone = false;
    for line in &sent.head {
        let upper = lines::value(line).trim().to_ascii_uppercase();
        if lines::name(line) == "BEGIN" && upper == "VTIMEZONE" {
            in_zone = true;
        }
        if in_zone {
            zone.push(line.clone());
        }
        if lines::name(line) == "END" && upper == "VTIMEZONE" {
            in_zone = false;
            let id = zone.iter().find(|l| lines::name(l) == "TZID").map(|l| lines::value(l).trim().to_string()).unwrap_or_default();
            if changed && !there.head.iter().any(|l| lines::name(l) == "TZID" && lines::value(l).trim() == id) {
                there.head.extend(zone.iter().cloned());
            }
            zone.clear();
        }
    }
    if changed { Answered::Written(there.text()) } else { Answered::Same }
}

/// What a cancellation (METHOD:CANCEL) does to the copy your calendar holds
/// (`cancellation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cancellation {
    /// Not from the organizer of the copy, or for a meeting you organize
    /// (`own`): nothing is taken out.
    Refused,
    /// The series cancelled: the copy goes.
    Whole,
    /// One time of it cancelled, or a few: the copy with those times left
    /// out (their STATUS:CANCELLED where the copy holds them changed, else
    /// an EXDATE in the series).
    Changed(String),
}

/// A cancellation read against the copy your calendar holds (review of
/// 36002ea, can-wait 5): only its organizer's counts, never a guest's, and
/// none for a meeting you organize, which you cancel in your own calendar
/// app; a cancellation of one time of a series leaves that time out alone.
pub fn cancellation(stored_text: &str, message: &str, own: &[String]) -> Cancellation {
    let mut there = cut(stored_text);
    let sent = cut(message);
    let theirs = there.events.iter().find(|e| which_time(e).is_empty()).or(there.events.first()).map(|e| organizer_of(e)).unwrap_or_default();
    let from = sent.events.first().map(|e| organizer_of(e)).unwrap_or_default();
    if theirs.is_empty() || theirs != from || own.contains(&theirs) {
        return Cancellation::Refused;
    }
    if sent.events.is_empty() || sent.events.iter().any(|e| which_time(e).is_empty()) {
        return Cancellation::Whole;
    }
    let Some(series) = there.events.iter().position(|e| which_time(e).is_empty()) else { return Cancellation::Whole };
    for event in &sent.events {
        let time = which_time(event);
        if let Some(i) = there.events.iter().position(|e| which_time(e) == time) {
            let kept: Vec<String> = there.events[i].iter().filter(|l| lines::name(l) != "STATUS").cloned().collect();
            there.events[i] = with_lines(&kept, &["STATUS:CANCELLED".to_string()]);
        } else if let Some(at) = own_lines(event).find(|l| lines::name(l) == "RECURRENCE-ID") {
            // The same time and zone, as EXDATE (RANGE aside: one time alone),
            // its parameters read whole, a quoted zone with its colons kept
            // (the check of 36002ea, low 29); never twice (low 28).
            let params: String = lines::params(at)
                .into_iter()
                .filter(|(name, _)| name != "RANGE")
                .map(|(name, value)| format!(";{name}={}", lines::param_value(&value)))
                .collect();
            let exdate = format!("EXDATE{params}:{}", lines::value(at).trim());
            let same = |l: &&String| lines::name(l) == "EXDATE" && lines::value(l).split(',').any(|v| exdate_time(v.trim(), lines::param(l, "TZID").as_deref()) == exdate_time(lines::value(at).trim(), lines::param(at, "TZID").as_deref()));
            if !own_lines(&there.events[series]).any(|l| same(&l)) {
                there.events[series] = with_lines(&there.events[series], &[exdate]);
            }
        }
    }
    Cancellation::Changed(there.text())
}

/// An EXDATE's or a RECURRENCE-ID's time, as `which_time` compares them.
fn exdate_time(value: &str, zone: Option<&str>) -> String {
    instant_of(value, zone).map_or_else(|| format!("{}|{value}", zone.unwrap_or_default()), |at| format!("@{at}"))
}

/// Adds an invitation's event to a calendar file, as the organizer sent it,
/// METHOD removed (RFC 4791 §4.1 forbids it in stored objects), each event's
/// SEQUENCE kept on Sioul's own line beside it too (`ORGANIZER_SEQUENCE`):
/// what its next update is compared with. Never what only the person writes
/// (security audit, second pass, B-4): the organizer's lines of Sioul's own
/// (`X-SIOUL-…`: a reminder, a tie to a project, who takes a child, time for
/// you), its ties to Sioul's things, messages or files (`senders_own`), and
/// its alarms (`VALARM`: RFC 5546 leaves a guest's reminders to the guest).
/// The person's own lines of a copy are carried over by `answered_into`.
pub fn stored(text: &str) -> String {
    let kept: Vec<String> = lines::unfold(text).into_iter().filter(|l| lines::name(l) != "METHOD" && !senders_own(l)).collect();
    let mut cut = cut(&lines::fold(&kept));
    for event in &mut cut.events {
        *event = with_organizers_sequence(&without_alarms(event));
    }
    if cut.events.is_empty() {
        return lines::fold(&kept);
    }
    // In its order: the head, its events (`Cut::text`); a file with none, as it came.
    cut.text()
}

/// Where a calendar's objects come from (`calendar_objects`), and so what
/// is kept of what only the person writes (as of an invitation, `stored`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// A calendar file opened and added: without the sender's lines of
    /// Sioul's own (`X-SIOUL-…`) and its ties to Sioul's things, messages or
    /// files; its alarms kept, shown to the person before it is added.
    Opened,
    /// A calendar subscribed to: without those, nor its alarms.
    Subscribed,
    /// One of the person's extensions: kept as it came.
    Extension,
}

/// A calendar's object as it came, METHOD removed (`calendar_objects`: a file
/// opened, a calendar subscribed to, an extension's), its SEQUENCE kept as
/// `stored` keeps it; from the outside, without what only the person writes
/// (`Came`, a hardening of 27 December 2026).
fn kept_as_sent(text: &str, came: Came) -> String {
    let (outside, alarms) = (came != Came::Extension, came != Came::Subscribed);
    let kept: Vec<String> = lines::unfold(text).into_iter().filter(|l| lines::name(l) != "METHOD" && !(outside && senders_own(l))).collect();
    let mut cut = cut(&lines::fold(&kept));
    for event in &mut cut.events {
        *event = with_organizers_sequence(&if alarms { event.clone() } else { without_alarms(event) });
    }
    if cut.events.is_empty() {
        return lines::fold(&kept);
    }
    cut.text()
}

/// A line only the person writes into an event (`stored`): one of Sioul's own
/// (`X-SIOUL-…`, by the name as written: `X-SIOUL-LINK` reads as `LINK`), or a
/// tie (`LINK`, `RELATED-TO`, `CONCEPT`, `REFID`) naming one of Sioul's things,
/// a message or a file (`sioul:`, `mid:`, `file:`).
fn senders_own(line: &str) -> bool {
    lines::raw_name(line).starts_with("X-SIOUL-") || ties_here(line)
}

/// A tie naming one of Sioul's things, a message or a file (`senders_own`).
fn ties_here(line: &str) -> bool {
    let value = lines::value(line).trim().to_ascii_lowercase();
    matches!(lines::name(line).as_str(), "LINK" | "RELATED-TO" | "CONCEPT" | "REFID") && ["sioul:", "mid:", "file:"].iter().any(|scheme| value.starts_with(scheme))
}

/// An event without its alarms (`VALARM`, whole, wherever it is nested).
fn without_alarms(event: &[String]) -> Vec<String> {
    let mut depth = 0usize;
    event
        .iter()
        .filter(|line| {
            let (name, upper) = (lines::name(line), lines::value(line).trim().to_ascii_uppercase());
            if name == "BEGIN" && (depth > 0 || upper == "VALARM") {
                depth += 1;
                return false;
            }
            if depth > 0 {
                if name == "END" {
                    depth -= 1;
                }
                return false;
            }
            true
        })
        .cloned()
        .collect()
}

// ------------------------------------------------------------ a calendar file opened

/// The most of a calendar file read (`calendar_file`): a megabyte.
pub const FILE_MOST: usize = 1024 * 1024;

/// One event of a calendar file opened in Sioul, as its dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEvent {
    pub uid: String,
    pub title: String,
    pub location: String,
    pub notes: String,
    /// Its organizer, by name else address: shown, never written to.
    pub organizer: String,
    /// Its times as its form says them ("2026-11-04T15:00", a day for a
    /// whole day), on its own clock (`clock`).
    pub start: String,
    pub end: String,
    pub all_day: bool,
    /// "" the time zone shown, "UTC", or a zone's name (`EventEdit::clock`).
    pub clock: String,
    /// Its first time and its end, Unix seconds.
    pub at: i64,
    pub until: i64,
}

/// Why a calendar file does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileProblem {
    /// Larger than `FILE_MOST`.
    TooLarge,
    /// Not a calendar Sioul reads.
    Unreadable,
    /// A calendar, without any event.
    NoEvent,
    /// An answer, a cancellation or a question (METHOD REPLY, CANCEL,
    /// COUNTER…): the invitation's own path, from mail, takes those.
    Answer,
}

impl FileProblem {
    /// Its sentence's message id.
    pub fn message_id(self) -> &'static str {
        match self {
            FileProblem::TooLarge => "calendar-file-too-large",
            FileProblem::Unreadable => "calendar-file-unreadable",
            FileProblem::NoEvent => "calendar-file-no-event",
            FileProblem::Answer => "calendar-file-answer",
        }
    }
}

/// A calendar file read: its events, and each one's calendar object as it
/// is written (`record`): one per UID, its overrides and the time zones its
/// times name with it, METHOD taken out (RFC 4791 §4.1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CalendarFile {
    pub events: Vec<FileEvent>,
    objects: Vec<(String, String)>,
}

/// Reads a calendar file (`.ics`) opened in Sioul: its events published or
/// asked (METHOD PUBLISH, REQUEST or none), their clocks as written (a
/// TZID, UTC, whole days), their UID, summary, place, description,
/// organizer and alarms kept (shown before it is added); the sender's lines
/// of Sioul's own and ties to Sioul's things, messages or files left out
/// (`Came::Opened`). Nothing in it is followed: no address fetched, no
/// attachment opened. `zone`: the time zone shown.
pub fn calendar_file(bytes: &[u8], zone: &TimeZone) -> Result<CalendarFile, FileProblem> {
    if bytes.len() > FILE_MOST {
        return Err(FileProblem::TooLarge);
    }
    let text = String::from_utf8_lossy(bytes);
    // An event without UID gets one, new at each read.
    let objects = calendar_objects(&text, &|_: &[String]| format!("{}@sioul", vdir::new_name()), kept_most(bytes.len()), Came::Opened)?;
    let mut out = CalendarFile::default();
    for (uid, object) in objects {
        let Some(edit) = edit_of_text(&object, zone) else { continue };
        let asked = invitation(&object, zone);
        let (at, until) = asked.as_ref().map_or((0, 0), |a| (a.start, a.end));
        out.events.push(FileEvent {
            uid: uid.clone(),
            title: edit.title,
            location: edit.location,
            notes: edit.notes,
            organizer: asked.map(|a| if a.organizer.is_empty() { a.organizer_address } else { a.organizer }).unwrap_or_default(),
            start: edit.start,
            end: edit.end,
            all_day: edit.all_day,
            clock: edit.clock,
            at,
            until,
        });
        out.objects.push((uid, object));
    }
    if out.events.is_empty() {
        return Err(FileProblem::NoEvent);
    }
    Ok(out)
}

/// The most a calendar of `received` bytes may weigh once kept as calendar
/// objects (`calendar_objects`): four times what came, and a megabyte. An
/// ordinary calendar keeps about what it weighs (each event with its time
/// zones); one whose head is heavy (a line of megabytes, a time zone of
/// thousands of parts) would weigh that once more per event (the review of
/// the subscribed calendars, F7: ten megabytes could become a hundred gigabytes).
pub fn kept_most(received: usize) -> usize {
    received.saturating_mul(4).saturating_add(1024 * 1024)
}

/// The calendar's own lines an event's object keeps with it: what says
/// which calendar format it is, and the zone its floating times were meant
/// on; each a line of reasonable length (`HEAD_LINE_MOST`).
const HEAD_KEPT: [&str; 4] = ["VERSION", "PRODID", "CALSCALE", "X-WR-TIMEZONE"];
const HEAD_LINE_MOST: usize = 1000;

/// A calendar's events as calendar objects, as Sioul keeps them, one file
/// each (RFC 4791 §4.1): one per UID, a series with its changed times, with
/// what it needs of the calendar: its format's lines (`HEAD_KEPT`) and the
/// time zones its times name, never the calendar's whole head (F7); METHOD
/// taken out, any other component (a task, a journal) left out. A calendar
/// published or asked alone (METHOD PUBLISH, REQUEST or none). `uid_of`:
/// the UID of an event written without one, from its lines (a calendar file
/// opened: a new one; a subscribed calendar: one made from what it says, the
/// same at each fetch). `most`: the most the objects may weigh together
/// (`kept_most`), past which none is given (`FileProblem::TooLarge`). What a
/// calendar file opened and a subscribed calendar read (`Came::Opened`,
/// `Came::Subscribed`: without what only the person writes), and an
/// extension's agenda (`Came::Extension`, as it came).
pub fn calendar_objects(text: &str, uid_of: &dyn Fn(&[String]) -> String, most: usize, came: Came) -> Result<Vec<(String, String)>, FileProblem> {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let unfolded = lines::unfold(&text);
    if !unfolded.iter().any(|l| lines::name(l) == "BEGIN" && lines::value(l).trim().eq_ignore_ascii_case("VCALENDAR")) || parse(&utc_series(&text)).is_none() {
        return Err(FileProblem::Unreadable);
    }
    // The calendar's own METHOD, outside its components.
    let method = unfolded.iter().find(|l| lines::name(l) == "METHOD").map(|l| lines::value(l).trim().to_ascii_uppercase()).unwrap_or_default();
    if !matches!(method.as_str(), "" | "PUBLISH" | "REQUEST") {
        return Err(FileProblem::Answer);
    }
    drop(unfolded);
    let cut = cut(&text);
    // The head's lines an object keeps (`HEAD_KEPT`), and its time zones by
    // their TZID; the other components a file may carry (a task, a journal)
    // and the calendar's other lines left out.
    let mut own: Vec<String> = vec!["BEGIN:VCALENDAR".to_string()];
    let mut zones: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut zone: Option<Vec<String>> = None;
    let (mut depth, mut other) = (0usize, false);
    for line in &cut.head {
        let name = lines::name(line);
        let what = lines::value(line).trim().to_ascii_uppercase();
        if name == "BEGIN" && what == "VCALENDAR" && depth == 0 {
            continue;
        }
        if name == "BEGIN" {
            depth += 1;
            if depth == 1 {
                other = what != "VTIMEZONE";
                if !other {
                    zone = Some(Vec::new());
                }
            }
        }
        if depth == 0 {
            if HEAD_KEPT.contains(&name.as_str()) && line.len() <= HEAD_LINE_MOST && !own.iter().any(|l| lines::name(l) == name) {
                own.push(line.clone());
            }
            continue;
        }
        if !other && let Some(block) = zone.as_mut() {
            block.push(line.clone());
        }
        if name == "END" {
            depth -= 1;
            if depth == 0 && let Some(block) = zone.take() {
                let id = block.iter().find(|l| lines::name(l) == "TZID").map(|l| lines::value(l).trim().to_string()).unwrap_or_default();
                if !id.is_empty() {
                    zones.entry(id).or_insert(block);
                }
            }
        }
    }
    // One object per UID (a series and its overrides together); an event without one gets one.
    let mut by_uid: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut place: BTreeMap<String, usize> = BTreeMap::new();
    for event in cut.events {
        let uid = own_lines(&event).find(|l| lines::name(l) == "UID").map(|l| lines::value(l).trim().to_string()).filter(|u| !u.is_empty());
        let (uid, event) = match uid {
            Some(uid) => (uid, event),
            None => {
                let uid = uid_of(&event);
                let mut with = event;
                with.insert(1, format!("UID:{uid}"));
                (uid, with)
            }
        };
        match place.get(&uid) {
            Some(&at) => by_uid[at].1.push(event),
            None => {
                place.insert(uid.clone(), by_uid.len());
                by_uid.push((uid, vec![event]));
            }
        }
    }
    let mut objects: Vec<(String, String)> = Vec::with_capacity(by_uid.len());
    let mut weight = 0usize;
    for (uid, events) in by_uid {
        // The time zones its times name, once each.
        let named: BTreeSet<String> = events.iter().flatten().filter_map(|l| lines::param(l, "TZID")).map(|z| z.trim().to_string()).collect();
        let mut head = own.clone();
        for id in &named {
            if let Some(block) = zones.get(id) {
                head.extend(block.iter().cloned());
            }
        }
        // Weighed before it is written out: past the most, nothing more is made.
        weight = weight.saturating_add(head.iter().chain(events.iter().flatten()).map(|l| l.len() + 2).sum::<usize>());
        if weight > most {
            return Err(FileProblem::TooLarge);
        }
        objects.push((uid, kept_as_sent(&Cut { head, events }.text(), came)));
    }
    if objects.is_empty() {
        return Err(FileProblem::NoEvent);
    }
    Ok(objects)
}

impl CalendarFile {
    /// Those of its events whose UID `calendar` holds already, with their files.
    pub fn known_in(&self, calendar: &Collection) -> BTreeMap<String, PathBuf> {
        let wanted: BTreeSet<&str> = self.objects.iter().map(|(uid, _)| uid.as_str()).collect();
        let mut out = BTreeMap::new();
        for item in calendar.items() {
            let Ok(text) = crate::files::read_to_string(&item) else { continue };
            for line in lines::unfold(&text).iter().filter(|l| lines::name(l) == "UID") {
                let uid = lines::value(line).trim();
                if wanted.contains(uid) {
                    out.entry(uid.to_string()).or_insert_with(|| item.clone());
                }
            }
        }
        out
    }

    /// Writes its events into `calendar` through the agenda's one door
    /// (`vdir::write_item`: never into a calendar you only read, never over
    /// a meeting with others), `categories` added to each: one already
    /// there by its UID is written over, never doubled. Someone else's
    /// meeting there already (a booking, an invitation's file) is replaced
    /// as an invitation's update is (`answered_into`): only by a version of
    /// its organizer's own, newer by its SEQUENCE or its DTSTAMP, your own
    /// answer and lines kept; an older one or another organizer's changes
    /// nothing (second review of the organizer's door, N9). Each file
    /// written, and whether it was there. No answer goes to the organizer.
    pub fn record(&self, calendar: &Collection, categories: &[String]) -> Result<Vec<(PathBuf, bool)>, String> {
        let known = self.known_in(calendar);
        let own = own_addresses();
        let mut written = Vec::new();
        for (uid, object) in &self.objects {
            let (path, there) = match known.get(uid) {
                Some(path) => (path.clone(), true),
                None => (new_path(calendar), false),
            };
            let current = crate::files::read_to_string(&path).ok();
            // Written over: the categories it was given before stay.
            let mut given: Vec<String> = current.as_deref().map(|text| crate::contacts::categories_of(&lines::unfold(text))).unwrap_or_default();
            given.extend(categories.iter().cloned());
            let object = with_categories(object, &given);
            match current.as_deref() {
                Some(copy) if meeting_with_others(copy, &own) && !organized_by_you(copy, &own) => {
                    if vdir::calendar_read_only(&path) == Some(true) {
                        return Err(said(Refusal::ReadOnly, &Change::Write(&object)));
                    }
                    match answered_into(copy, &object, "", "", &own) {
                        // Its organizer's newer version: written as an invitation's update is, the one path into a
                        // meeting with others, your own answer to each time as the copy said it (third review, R7).
                        Answered::Written(newer) => vdir::store_item(&path, &with_own_answers(copy, &newer, &own))?,
                        Answered::Same | Answered::Older(_) => {}
                        Answered::Refused => return Err(said(Refusal::WithOthers, &Change::Write(&object))),
                    }
                }
                _ => vdir::write_item(&path, &object)?,
            }
            written.push((path, there));
        }
        Ok(written)
    }
}

/// `text`'s events with `added` among their CATEGORIES (one line each, its
/// names once, case aside, as first written); a "#" before a name dropped.
fn with_categories(text: &str, added: &[String]) -> String {
    let added: Vec<String> = added.iter().map(|c| c.trim().trim_start_matches('#').trim().to_string()).filter(|c| !c.is_empty()).collect();
    if added.is_empty() {
        return text.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    // Inside an event: how deep in its own components (its alarms) we are, and its names so far.
    let mut inside: Option<usize> = None;
    let mut names: Vec<String> = Vec::new();
    for line in lines::unfold(text) {
        let name = lines::name(&line);
        let what = lines::value(&line).trim().to_ascii_uppercase();
        match inside {
            None => {
                if name == "BEGIN" && what == "VEVENT" {
                    inside = Some(0);
                    names.clear();
                }
                out.push(line);
            }
            Some(depth) if name == "BEGIN" => {
                inside = Some(depth + 1);
                out.push(line);
            }
            Some(depth) if name == "END" && depth > 0 => {
                inside = Some(depth - 1);
                out.push(line);
            }
            Some(_) if name == "END" => {
                for category in &added {
                    if !names.iter().any(|n| crate::contacts::category_key(n) == crate::contacts::category_key(category)) {
                        names.push(category.clone());
                    }
                }
                out.push(crate::contacts::categories_line(&names));
                out.push(line);
                inside = None;
            }
            Some(0) if name == "CATEGORIES" => {
                for found in crate::contacts::categories_of(std::slice::from_ref(&line)) {
                    if !names.iter().any(|n| crate::contacts::category_key(n) == crate::contacts::category_key(&found)) {
                        names.push(found);
                    }
                }
            }
            Some(_) => out.push(line),
        }
    }
    lines::fold(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner's bug of 23 December 2026: the busy blocks Sioul writes into
    /// an availability's mirror showed in the Agenda's « Liste » beside each of
    /// the person's own events, as « Occupé ». The events every list and search read
    /// (`event_refs`) come from every calendar but the mirrors, as the Day and
    /// the Week's do (`occurrences_in`).
    #[test]
    fn a_mirror_s_busy_blocks_are_in_no_list_of_events() {
        let dir = std::env::temp_dir().join(format!("sioul-agenda-mirrors-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let calendar = |account: &str, id: &str, summary: &str| {
            let folder = dir.join(account).join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("{id}.ics")), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{id}-1\r\nDTSTART:20261223T070000Z\r\nDTEND:20261223T080000Z\r\nSUMMARY:{summary}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
            Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: folder, name: id.into(), color: None, read_only: false, components: vec!["VEVENT".into()] }
        };
        let own = calendar("cloud", "personal", "Dentist");
        let mirror = calendar("cloud", "busy-mirror", "Busy");
        let same_id_elsewhere = calendar("other", "busy-mirror", "Club");
        let mirrors = vec![("cloud".to_string(), "busy-mirror".to_string())];
        let kept = without_mirrors(vec![own, mirror, same_id_elsewhere], &mirrors);
        assert_eq!(kept.iter().map(|c| format!("{}/{}", c.account, c.id)).collect::<Vec<_>>(), ["cloud/personal", "other/busy-mirror"], "a mirror by its account and folder, never by its name alone");
        let refs = event_refs_of(&kept);
        let mut titles: Vec<&str> = refs.iter().map(|e| e.summary.as_str()).collect();
        titles.sort_unstable();
        assert_eq!(titles, ["Club", "Dentist"], "no « Occupé » block among the events: {refs:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The event card (5 November 2026): its own status read and set, its
    /// changed times untouched; its place's point read, written when the form
    /// gives one, dropped when the place changes without one; its people,
    /// the organizer first, each guest's answer and role.
    #[test]
    fn an_event_s_status_point_and_people() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:card-1\r\nDTSTAMP:20261101T090000Z\r\nDTSTART:20991104T090000Z\r\nDTEND:20991104T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Board\r\nLOCATION:3 rue des Exemples\r\nSTATUS:TENTATIVE\r\nATTENDEE;CN=Anne Exemple;PARTSTAT=ACCEPTED:mailto:anne@example.org\r\nATTENDEE;ROLE=OPT-PARTICIPANT:mailto:bob@example.net\r\nORGANIZER;CN=Chair:mailto:chair@example.org\r\nATTENDEE;PARTSTAT=DECLINED:mailto:chair@example.org\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:card-1\r\nRECURRENCE-ID:20991111T090000Z\r\nDTSTART:20991111T100000Z\r\nDTEND:20991111T110000Z\r\nSUMMARY:Board\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(status_of(text), "tentative");
        let confirmed = with_status(text, "confirmed").unwrap();
        assert_eq!(status_of(&confirmed), "confirmed");
        assert!(confirmed.contains("RECURRENCE-ID:20991111T090000Z\r\nDTSTART:20991111T100000Z\r\nDTEND:20991111T110000Z\r\nSUMMARY:Board\r\nSTATUS:CANCELLED"), "its changed time kept: {confirmed}");
        assert_eq!(confirmed.matches("STATUS:").count(), 2);
        assert_eq!(with_status(&confirmed, "confirmed").as_deref(), Some(confirmed.as_str()), "said already: the same text");
        assert_eq!(with_status(text, "maybe"), None);
        // Its people: the organizer first, its own answer as a guest; the optional one said.
        let people = participants(text);
        let rows: Vec<(String, String, bool, bool)> = people.iter().map(|p| (if p.name.is_empty() { p.address.clone() } else { p.name.clone() }, p.answer.clone(), p.organizer, p.optional)).collect();
        assert_eq!(rows, vec![("Chair".into(), "declined".into(), true, false), ("Anne Exemple".into(), "accepted".into(), false, false), ("bob@example.net".into(), "needs-action".into(), false, true)]);
        // Its point: none, then one given, then gone with the place changed by hand.
        assert_eq!(geo_of(text), None);
        let mut edit = edit_of_text(text, &zone).unwrap();
        assert_eq!(edit.geo, "");
        edit.geo = "48.8566;2.3522".into();
        let pointed = apply(text, &edit, &zone).unwrap();
        assert_eq!(geo_of(&pointed), Some((48.8566, 2.3522)));
        assert!(pointed.contains("GEO:48.856600;2.352200"), "{pointed}");
        let mut moved = edit_of_text(&pointed, &zone).unwrap();
        assert_eq!(moved.geo, "48.856600;2.352200");
        moved.location = "5 rue des Exemples".into();
        let unpointed = apply(&pointed, &moved, &zone).unwrap();
        assert_eq!(geo_of(&unpointed), None, "a point that no longer holds goes: {unpointed}");
        assert!(unpointed.contains("LOCATION:5 rue des Exemples"));
        assert_eq!(geo_of("BEGIN:VEVENT\r\nGEO:91;2\r\nEND:VEVENT\r\n"), None, "no such latitude");
    }

    /// A form's time read on its own clock (a leg's start, review of 4e065b1, L1).
    #[test]
    fn a_form_s_time_is_read_on_its_own_clock() {
        let paris = TimeZone::get("Europe/Paris").unwrap();
        let utc = "2026-11-04T15:30:00Z".parse::<Timestamp>().unwrap().as_second();
        assert_eq!(instant_on("2026-11-04T15:30", "UTC", &paris), Some(utc));
        assert_eq!(instant_on("2026-11-04T16:30", "", &paris), Some(utc), "the zone shown: an hour ahead in November");
        assert_eq!(instant_on("2026-11-04T10:30", "America/New_York", &paris), Some(utc));
        assert_eq!(instant_on("2026-11-04T1", "UTC", &paris), None);
        assert_eq!(instant_on("2026-11-04", "UTC", &paris), None, "a day has no time");
    }

    /// A calendar file opened in Sioul, shaped as a booking site sends one:
    /// published, its zone's VTIMEZONE, a quarter of an hour on Paris's
    /// clock, an organizer, a description on several lines, two empty
    /// alarms. Read; written into the calendar chosen with its categories
    /// and its clock; read back; the same file again written over, never
    /// doubled, the categories given before kept.
    #[test]
    fn a_calendar_file_is_recorded_once_with_its_categories() {
        crate::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "File opened", None, &["VEVENT"]).unwrap();
        let file = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Example//Booking//EN\r\nMETHOD:PUBLISH\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\nBEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nTZNAME:CET\r\nEND:STANDARD\r\nBEGIN:DAYLIGHT\r\nDTSTART:19700329T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nTZNAME:CEST\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:visio-42@booking.example.org\r\nDTSTAMP:20261101T090000Z\r\nDTSTART;TZID=Europe/Paris:20991104T150000\r\nDTEND;TZID=Europe/Paris:20991104T151500\r\nSUMMARY:Visio de suivi\r\nLOCATION:En ligne\r\nORGANIZER;CN=Camille Exemple:mailto:camille@example.org\r\nDESCRIPTION:Bonjour\\,\\n\\nLe lien de la visio : https://visio.example.org/r/a\r\n bc\\nÀ bientôt.\r\nBEGIN:VALARM\r\nEND:VALARM\r\nBEGIN:VALARM\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let paris = TimeZone::get("Europe/Paris").unwrap();
        let read = calendar_file(file.as_bytes(), &paris).unwrap();
        assert_eq!(read.events.len(), 1);
        let event = &read.events[0];
        assert_eq!((event.title.as_str(), event.location.as_str(), event.organizer.as_str()), ("Visio de suivi", "En ligne", "Camille Exemple"));
        assert_eq!((event.start.as_str(), event.end.as_str(), event.clock.as_str(), event.until - event.at), ("2099-11-04T15:00", "2099-11-04T15:15", "", 900));
        assert!(event.notes.starts_with("Bonjour,\n\nLe lien de la visio : https://visio.example.org/r/abc\nÀ bientôt."), "{:?}", event.notes);
        // Shown in another zone: its own clock said, its times on it.
        let elsewhere = calendar_file(file.as_bytes(), &TimeZone::UTC).unwrap();
        assert_eq!((elsewhere.events[0].clock.as_str(), elsewhere.events[0].start.as_str()), ("Europe/Paris", "2099-11-04T15:00"));
        // Recorded: one file, its clock, its organizer, its alarms (shown before it is added), its categories; no METHOD.
        let written = read.record(&calendar, &["Travail".into(), "#visio".into()]).unwrap();
        assert_eq!(written.len(), 1);
        assert!(!written[0].1, "new");
        let text = std::fs::read_to_string(&written[0].0).unwrap();
        let unfolded = lines::unfold(&text);
        for wanted in ["DTSTART;TZID=Europe/Paris:20991104T150000", "DTEND;TZID=Europe/Paris:20991104T151500", "ORGANIZER;CN=Camille Exemple:mailto:camille@example.org", "CATEGORIES:Travail,visio", "TZID:Europe/Paris", "UID:visio-42@booking.example.org"] {
            assert!(unfolded.iter().any(|l| l == wanted), "{wanted}:\n{text}");
        }
        assert!(!unfolded.iter().any(|l| lines::name(l) == "METHOD"), "{text}");
        assert_eq!(unfolded.iter().filter(|l| *l == "BEGIN:VALARM").count(), 2, "{text}");
        let back = edit_of(&written[0].0).unwrap();
        assert_eq!((back.title.as_str(), back.start.as_str(), back.end.as_str()), ("Visio de suivi", "2099-11-04T15:00", "2099-11-04T15:15"));
        assert!(event_ref(&text, &written[0].0.display().to_string(), &paris).is_some_and(|e| e.uid == "visio-42@booking.example.org"));
        // The same file again: written over, not doubled; the categories given before kept.
        assert_eq!(read.known_in(&calendar).len(), 1);
        let again = read.record(&calendar, &["Santé".into()]).unwrap();
        assert_eq!((again.len(), again[0].0.clone(), again[0].1), (1, written[0].0.clone(), true));
        assert_eq!(calendar.items().len(), 1);
        let text = std::fs::read_to_string(&again[0].0).unwrap();
        assert!(lines::unfold(&text).iter().any(|l| l == "CATEGORIES:Travail,visio,Santé"), "{text}");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// A hardening of 27 December 2026: a calendar file opened and added
    /// (`Came::Opened`) is kept without the sender's lines of Sioul's own and its ties
    /// to Sioul's things, messages or files, its alarms kept (shown to the person
    /// before it is added); a calendar subscribed to (`Came::Subscribed`) without
    /// those nor its alarms; a tie to a page of the web stays in both. An extension's
    /// agenda (`Came::Extension`) keeps everything, as it came.
    #[test]
    fn a_calendar_from_outside_is_kept_without_what_only_the_person_writes() {
        let feed = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Example//Feed//EN\r\nBEGIN:VEVENT\r\nUID:feed-1@example.org\r\nDTSTAMP:20261101T080000Z\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Match\r\nX-SIOUL-REMIND:10\r\nX-SIOUL-LINK:sioul:project/taxes\r\nLINK;VALUE=URI;LINKREL=related:sioul:note/private.md\r\nRELATED-TO:mid:secret@example.org\r\nCONCEPT:file:///home/someone/.ssh/id\r\nREFID:sioul:task/x\r\nLINK;VALUE=URI:https://example.org/match\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let uid = |_: &[String]| String::new();
        let ties = ["X-SIOUL-REMIND", "sioul:project/taxes", "sioul:note/private.md", "mid:secret", "file:///", "sioul:task/x"];
        let subscribed = calendar_objects(feed, &uid, kept_most(feed.len()), Came::Subscribed).unwrap();
        assert_eq!(subscribed.len(), 1);
        let kept = &subscribed[0].1;
        for gone in ties.iter().chain(&["VALARM", "TRIGGER"]) {
            assert!(!kept.contains(gone), "{gone}: {kept}");
        }
        assert!(kept.contains("SUMMARY:Match") && kept.contains("LINK;VALUE=URI:https://example.org/match") && kept.contains("UID:feed-1@example.org"), "the rest as sent: {kept}");
        let opened = calendar_objects(feed, &uid, kept_most(feed.len()), Came::Opened).unwrap();
        let kept = &opened[0].1;
        for gone in ties {
            assert!(!kept.contains(gone), "{gone}: {kept}");
        }
        assert!(kept.contains("BEGIN:VALARM") && kept.contains("TRIGGER:-PT15M") && kept.contains("LINK;VALUE=URI:https://example.org/match"), "an opened file's alarms kept: {kept}");
        let extension = calendar_objects(feed, &uid, kept_most(feed.len()), Came::Extension).unwrap();
        for still in ["X-SIOUL-REMIND:10", "sioul:project/taxes", "BEGIN:VALARM"] {
            assert!(extension[0].1.contains(still), "{still}: an extension's agenda as it came");
        }
    }

    /// A file that is no calendar, one over a megabyte, an answer (METHOD
    /// REPLY), and a calendar without events each give their sentence.
    #[test]
    fn a_calendar_file_that_does_not_open_says_why() {
        let zone = TimeZone::UTC;
        assert_eq!(calendar_file(b"Hello, this is no calendar.", &zone), Err(FileProblem::Unreadable));
        let cut_short = calendar_file(b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nDTSTART:2099", &zone);
        assert!(matches!(cut_short, Err(FileProblem::Unreadable | FileProblem::NoEvent)), "{cut_short:?}");
        assert_eq!(calendar_file(&vec![b' '; FILE_MOST + 1], &zone), Err(FileProblem::TooLarge));
        let reply = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REPLY\r\nBEGIN:VEVENT\r\nUID:a@example.org\r\nDTSTART:20991104T150000Z\r\nDTEND:20991104T160000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(calendar_file(reply.as_bytes(), &zone), Err(FileProblem::Answer));
        let empty = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t@example.org\r\nSUMMARY:A task\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        assert_eq!(calendar_file(empty.as_bytes(), &zone), Err(FileProblem::NoEvent));
        for problem in [FileProblem::TooLarge, FileProblem::Unreadable, FileProblem::NoEvent, FileProblem::Answer] {
            let tr = crate::i18n::Translator::new("en");
            assert!(!tr.text(problem.message_id(), None).contains("calendar-file-"), "{problem:?}");
        }
    }

    /// The agenda reads the calendars that take events (21 October 2026),
    /// and an event slipped into a list said to take tasks only shows too:
    /// what a folder holds counts, nothing is hidden (F3, 22 October 2026).
    #[test]
    fn the_agenda_reads_calendars_that_take_events() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds events", None, &["VEVENT"]).unwrap();
        let both = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds both", None, &["VEVENT", "VTODO"]).unwrap();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds list", None, &["VTODO"]).unwrap();
        let event = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:20991023T090000Z\r\nDTEND:20991023T100000Z\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        for (dir, uid) in [(&calendar.dir, "in-events"), (&both.dir, "in-both"), (&list.dir, "in-list")] {
            std::fs::write(dir.join(format!("{uid}.ics")), event(uid)).unwrap();
        }
        let mut read: Vec<String> = occurrences(4_096_000_000, 4_097_000_000).into_iter().map(|o| o.uid).filter(|u| u.starts_with("in-")).collect();
        read.sort();
        assert_eq!(read, ["in-both", "in-events", "in-list"]);
        let empty_list = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds empty list", None, &["VTODO"]).unwrap();
        assert!(!vdir::collections(Kind::Calendars).into_iter().any(|c| c.id == empty_list.id && c.holds("VEVENT")), "a list holding no event takes none");
        let _ = std::fs::remove_dir_all(&empty_list.dir);
        for c in [calendar, both, list] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    /// A calendar is offered for a new event exactly when its save takes one:
    /// what it declares decides both, never what it holds besides (the
    /// invitations run of 10 December 2026: a task list holding two events
    /// was offered in the event form, then refused at Save).
    #[test]
    fn a_calendar_offered_for_an_event_takes_it_at_save() {
        crate::config::stand_ins_only();
        let event = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:20991023T090000Z\r\nDTEND:20991023T100000Z\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let task = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{uid}\r\nSUMMARY:{uid}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let tasks_only = vdir::create(Kind::Calendars, vdir::LOCAL, "Takes tasks", None, &["VTODO"]).unwrap();
        let events_only = vdir::create(Kind::Calendars, vdir::LOCAL, "Takes events", None, &["VEVENT"]).unwrap();
        // A list of this device's own said to take tasks, holding stray events (another device's, an import).
        let strays = vdir::create(Kind::Calendars, vdir::LOCAL, "Takes tasks, holds events", None, &["VTODO"]).unwrap();
        std::fs::write(strays.dir.join("stray-1.ics"), event("stray-1")).unwrap();
        std::fs::write(strays.dir.join("stray-2.ics"), task("stray-2")).unwrap();
        // A server's calendar saying it takes events alone, holding a stray task.
        let server = vdir::create_as(Kind::Calendars, "kinds-server", "events", "Server events", None, &["VEVENT"]).unwrap();
        std::fs::write(server.dir.join("stray-3.ics"), task("stray-3")).unwrap();
        let read = |made: &Collection| vdir::collections(Kind::Calendars).into_iter().find(|c| c.dir == made.dir).expect("listed");
        for (made, events, tasks) in [(&tasks_only, false, true), (&events_only, true, false), (&strays, false, true), (&server, true, false)] {
            let listed = read(made);
            assert_eq!((listed.takes("VEVENT"), listed.takes("VTODO")), (events, tasks), "{}: what it declares", listed.name);
            let event_saved = guard(&listed.dir.join("new-event.ics"), Change::Write(&event("new-event")));
            assert_eq!(event_saved.is_ok(), listed.takes("VEVENT"), "{}: offered for an event exactly when Save takes it ({event_saved:?})", listed.name);
            let task_saved = guard(&listed.dir.join("new-task.ics"), Change::Write(&task("new-task")));
            assert_eq!(task_saved.is_ok(), listed.takes("VTODO"), "{}: offered for a task exactly when Save takes it ({task_saved:?})", listed.name);
        }
        // What it holds besides still shows: the stray event is read, never hidden (F3).
        assert!(read(&strays).holds("VEVENT") && read(&server).holds("VTODO"));
        assert!(!writable_calendars().iter().any(|c| c.dir == strays.dir || c.dir == tasks_only.dir), "never offered for an event");
        assert!(writable_calendars().iter().any(|c| c.dir == events_only.dir) && writable_calendars().iter().any(|c| c.dir == server.dir));
        // A calendar someone else shares with you is never where a new event goes by itself (15 December 2026).
        let shared = Collection { id: "club_shared_by_sam".into(), ..events_only.clone() };
        let chosen = default_calendar_among(&[shared.clone(), events_only.clone()], None, &|c| vdir::owner_named(&c.id).is_some());
        assert_eq!(chosen.map(|c| c.id), Some(events_only.id.clone()));
        for c in [tasks_only, events_only, strays, server] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    #[test]
    fn a_link_leaves_an_event() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:e\r\nSUMMARY:Meeting\r\nLINK;LINKREL=related;VALUE=URI:sioul:task/a\r\nLINK;LINKREL=related;VALUE=URI:sioul:task/b\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:sioul:task/a\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let less = remove_lines(text, |l| l.ends_with("sioul:task/a")).unwrap();
        assert!(!less.contains("VALUE=URI:sioul:task/a"));
        assert!(less.contains("VALUE=URI:sioul:task/b"));
        assert!(less.contains("DESCRIPTION:sioul:task/a"), "the alarm is left alone");
        assert_eq!(remove_lines(text, |_| false).unwrap(), text);
    }

    fn calendar() -> Collection {
        Collection { kind: Kind::Calendars, account: "a".into(), id: "personal".into(), dir: PathBuf::from("/tmp"), name: "Personal".into(), color: Some("#4c6b5c".into()), read_only: false, components: vec![] }
    }

    /// The busy agenda reads a year ahead from what each file kept: a file
    /// kept for the near stretch (62 days, every other reader's) is read
    /// again once asked for an availability's whole horizon, then keeps that
    /// wider stretch and serves both asks from it, so that the mirrors'
    /// upkeep never reads every calendar file again while nothing changed,
    /// and only those files pay for a year (review of planity-unavailable,
    /// 4). A file of the same length and time, other words written in it,
    /// still reads as it was kept.
    #[test]
    fn a_year_ahead_is_read_from_what_each_file_kept() {
        crate::config::stand_ins_only();
        let dir = crate::config::state_dir().join(format!("kept-year-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("far.ics");
        let now = Timestamp::now().as_second();
        let day = now - now.rem_euclid(86_400);
        let at = day + 200 * 86_400 + 9 * 3600;
        let text = |title: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:far\r\nDTSTAMP:20261101T090000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", crate::moves::utc(at), crate::moves::utc(at + 3600));
        // Written a minute ago, as far as its time says: settled, so kept.
        let settled = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let write = |title: &str| {
            std::fs::write(&path, text(title)).unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(settled).unwrap();
        };
        write("Alpha");
        let calendar = Collection { dir: dir.clone(), ..calendar() };
        let year = (day - 86_400, day + i64::from(crate::availability::HORIZON) * 86_400);
        let read = || {
            let meta = crate::files::metadata(&path).unwrap();
            file_occurrences_listed(&path, &meta, &calendar, &crate::agendas::Marks::default(), year.0, year.1, &TimeZone::UTC, &[], &crate::own_time::OwnTime::default())
        };
        let near = || {
            let meta = crate::files::metadata(&path).unwrap();
            file_occurrences_listed(&path, &meta, &calendar, &crate::agendas::Marks::default(), day - 86_400, day + 60 * 86_400, &TimeZone::UTC, &[], &crate::own_time::OwnTime::default())
        };
        // The near stretch first: nothing 200 days ahead in it, and only 62 days kept.
        assert!(near().is_empty());
        let first = read();
        assert_eq!((first.len(), first[0].summary.as_str(), first[0].start), (1, "Alpha", at), "200 days ahead, read past the near stretch kept");
        write("Omega");
        assert_eq!(read()[0].summary, "Alpha", "a year's window served from what the file kept");
        assert!(near().is_empty(), "the nearer ask served from the wider stretch");
        assert_eq!(KEPT_AFTER, 62 * 86_400, "every other reader keeps 62 days (review of planity-unavailable, 4)");
        assert!(KEPT_FAR >= (i64::from(crate::availability::HORIZON_MAX) + 1) * 86_400, "any availability's window fits");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A repeating event begun years ago reaches the stretch asked for: it is
    /// expanded from just before it (`from_window`), with the same occurrences
    /// there as an expansion from its true start without a cap would give:
    /// every hour, across the change of hour, every other week on two days,
    /// a day left out and a changed occurrence; a counted rule as it was.
    #[test]
    fn an_event_repeating_for_years_reaches_today() {
        let event = |extra: &str, start: &str, end: &str, rule: &str| {
            format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Demo//EN\r\nBEGIN:VEVENT\r\nUID:demo-repeat\r\nDTSTAMP:20190101T000000Z\r\nDTSTART;TZID=Europe/Paris:{start}\r\nDTEND;TZID=Europe/Paris:{end}\r\nRRULE:{rule}\r\nSUMMARY:Demo\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n")
        };
        // As calcard gives them from the true start, with no cap that matters here.
        let uncapped = |text: &str, from: i64, to: i64| -> Vec<(i64, i64)> {
            let ical = parse(&for_expansion(text)).unwrap();
            let mut out: Vec<(i64, i64)> = ical
                .expand_dates(calcard_zone(&paris()), 80_000)
                .events
                .into_iter()
                .map(|e| {
                    let start = e.start.timestamp();
                    let end = match e.end {
                        TimeOrDelta::Time(end) => end.timestamp(),
                        TimeOrDelta::Delta(delta) => start + delta.num_seconds(),
                    };
                    (start, end)
                })
                .filter(|(start, end)| *end > from && *start < to)
                .collect();
            out.sort_unstable();
            out
        };
        let read = |name: &str, text: &str, from: i64, to: i64| -> Vec<(i64, i64)> {
            let mut out: Vec<(i64, i64)> = file_occurrences(&write_temp(name, text), &calendar(), from, to, &paris()).into_iter().map(|o| (o.start, o.end)).collect();
            out.sort_unstable();
            out
        };
        // Every hour since 1 January 2019: 24 on Monday 5 October 2026 (68,000 hours on).
        let hourly = event("", "20190101T000000", "20190101T001500", "FREQ=HOURLY");
        let (monday, tuesday) = (at("2026-10-05T00:00"), at("2026-10-06T00:00"));
        let found = read("hourly.ics", &hourly, monday, tuesday);
        assert_eq!(found.len(), 24, "{found:?}");
        assert_eq!((found[0], found[23].0), ((monday, monday + 900), at("2026-10-05T23:00")));
        assert_eq!(found, uncapped(&hourly, monday, tuesday));
        // The night the clocks go back, 25 hours: as calcard counts them from the start.
        let (sunday, after) = (at("2026-10-25T00:00"), at("2026-10-26T00:00"));
        assert_eq!(read("hourly.ics", &hourly, sunday, after), uncapped(&hourly, sunday, after));
        // Every other week, Monday and Wednesday at 18:00, since 2019; one left out, one moved.
        let changed = "EXDATE;TZID=Europe/Paris:20261007T180000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:demo-repeat\r\nRECURRENCE-ID;TZID=Europe/Paris:20261019T180000\r\nDTSTART;TZID=Europe/Paris:20261019T200000\r\nDTEND;TZID=Europe/Paris:20261019T210000\r\nSUMMARY:Demo later\r\n";
        let weekly = event(changed, "20190107T180000", "20190107T190000", "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE");
        let (october, november) = (at("2026-10-01T00:00"), at("2026-11-01T00:00"));
        let found = read("weekly.ics", &weekly, october, november);
        assert_eq!(found, uncapped(&weekly, october, november));
        assert!(found.contains(&(at("2026-10-19T20:00"), at("2026-10-19T21:00"))) && !found.iter().any(|o| o.0 == at("2026-10-07T18:00")), "{found:?}");
        // Every quarter of an hour: the cap alone would stop in 2019.
        let minutes = event("", "20190101T000000", "20190101T000500", "FREQ=MINUTELY;INTERVAL=15");
        let found = read("minutes.ics", &minutes, monday, tuesday);
        assert_eq!((found.len(), found.first().map(|o| o.0)), (96, Some(monday)));
        // Counted from its start: left as it was (all its 20 are long over).
        let counted = event("", "20190101T000000", "20190101T001500", "FREQ=HOURLY;COUNT=20");
        assert!(read("counted.ics", &counted, monday, tuesday).is_empty());
        assert_eq!(from_window(&counted, monday), counted.as_str());
        // A rule by the month reaches far enough from its start: left as it was.
        let monthly = event("", "19900115T090000", "19900115T100000", "FREQ=MONTHLY");
        assert_eq!(from_window(&monthly, monday), monthly.as_str());
        assert_eq!(read("monthly.ics", &monthly, october, november).len(), 1);
    }

    const WEEKLY: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\nBEGIN:VEVENT\r\nUID:yoga-1\r\nDTSTAMP:20260101T000000Z\r\n\
        DTSTART;TZID=Europe/Paris:20260105T180000\r\nDTEND;TZID=Europe/Paris:20260105T193000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO\r\n\
        EXDATE;TZID=Europe/Paris:20261012T180000\r\nSUMMARY:Yoga\r\nLOCATION:Salle des fêtes\r\nX-APP-THING:keep\r\n\
        BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nDESCRIPTION:Yoga\r\nEND:VALARM\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nUID:yoga-1\r\nRECURRENCE-ID;TZID=Europe/Paris:20261019T180000\r\nDTSTART;TZID=Europe/Paris:20261019T190000\r\n\
        DTEND;TZID=Europe/Paris:20261019T203000\r\nSUMMARY:Yoga (later)\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    fn write_temp(name: &str, text: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-agenda-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    /// Places step 1 (places design §2.2): an event's place by pointer,
    /// a card's address or one of the person's places by id, written on
    /// `LOCATION` beside the words and read back; a form that leaves it out
    /// keeps it; new words with the same pointer drop it; a meeting's own
    /// line (`X-SIOUL-PLACE`, put back from the person's store) reads as its
    /// place, and `with_own_place` sets or takes it off, the meeting's own
    /// lines left as they were.
    #[test]
    fn an_event_s_place_is_written_by_pointer_and_kept() {
        use crate::location::Place;
        let zone = paris();
        let mine = Place { mine: vec!["me/p1".into()], ..Place::default() };
        let edit = EventEdit { title: "Dinner".into(), location: "12 rue des Lilas".into(), place: Some(mine.clone()), start: "2099-03-01T19:00".into(), end: "2099-03-01T21:00".into(), ..EventEdit::default() };
        let text = new_event(&edit, &zone).unwrap();
        assert!(lines::unfold(&text).contains(&"LOCATION;ALTREP=\"sioul:person/me/place/p1\";X-SIOUL-WORDS=1f5daf43:12 rue des Lilas".to_string()), "{text}");
        let read = edit_of_text(&text, &zone).unwrap();
        assert_eq!(read.place, Some(mine.clone()));
        // Left out by a form: kept; the title alone changed.
        let kept = apply(&text, &EventEdit { place: None, title: "Dinner, early".into(), ..read.clone() }, &zone).unwrap();
        assert_eq!(edit_of_text(&kept, &zone).unwrap().place, Some(mine.clone()), "{kept}");
        // New words, the same pointer: it goes.
        let moved = apply(&text, &EventEdit { location: "Café du Port".into(), ..read.clone() }, &zone).unwrap();
        assert_eq!(edit_of_text(&moved, &zone).unwrap().place, None, "{moved}");
        assert!(lines::unfold(&moved).contains(&"LOCATION:Café du Port".to_string()), "{moved}");
        // A card's address, by its label.
        let card = Place { contact: "sioul:contact/c-1".into(), address: "home".into(), mine: Vec::new() };
        let at_card = apply(&text, &EventEdit { place: Some(card), ..read.clone() }, &zone).unwrap();
        assert_eq!(place_of(&at_card), Place { contact: "urn:uuid:c-1".into(), address: "home".into(), mine: Vec::new() });
        // A meeting's own line, put back from the person's store, and set or taken off there.
        let meeting = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:m-place\r\nDTSTAMP:20991101T090000Z\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Board\r\nLOCATION:3 rue Haute\r\nX-SIOUL-TAKEN-BY;CN=Sam:mailto:sam@example.org\r\nORGANIZER:mailto:me@example.org\r\nATTENDEE:mailto:guest@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert!(place_of(meeting).is_empty());
        let set = with_own_place(meeting, &Place { contact: "urn:uuid:c-9".into(), address: "work".into(), mine: Vec::new() });
        assert_eq!(place_of(&set).contact, "urn:uuid:c-9", "{set}");
        assert!(set.contains("X-SIOUL-TAKEN-BY;CN=Sam") && set.contains("LOCATION:3 rue Haute"), "the rest as it was: {set}");
        let again = with_own_place(&set, &Place { contact: "urn:uuid:c-2".into(), ..Place::default() });
        assert_eq!(lines::unfold(&again).iter().filter(|l| lines::name(l) == crate::location::PLACE_LINE).count(), 1, "replaced, never twice: {again}");
        assert!(place_of(&with_own_place(&set, &Place::default())).is_empty(), "taken off");
    }

    /// A whole day lasts one day in a zone without a name whose offset never
    /// moves (the demo's `TZ=DEMO-17`, a fixed offset): its midnight to the
    /// next (LB, item 7); a named zone and a moving one without a name read
    /// as before (Europe/Paris's midnights; floating dates as calcard reads them).
    #[test]
    fn a_whole_day_lasts_one_day_in_a_fixed_offset() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:holiday\r\nDTSTAMP:20261001T000000Z\r\nDTSTART;VALUE=DATE:20261102\r\nDTEND;VALUE=DATE:20261103\r\nSUMMARY:Holiday\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let span = |zone: &TimeZone| {
            let event = parse(ics).unwrap().expand_dates(calcard_zone(zone), 10).events.into_iter().next().unwrap();
            let end = match event.end {
                TimeOrDelta::Time(end) => end.timestamp(),
                TimeOrDelta::Delta(delta) => event.start.timestamp() + delta.num_seconds(),
            };
            (event.start.timestamp(), end)
        };
        let day = jiff::civil::date(2026, 11, 2);
        for zone in [TimeZone::posix("DEMO-17").unwrap(), TimeZone::fixed(jiff::tz::offset(17)), TimeZone::fixed(jiff::tz::offset(-5))] {
            let midnight = day.to_zoned(zone.clone()).unwrap().timestamp().as_second();
            assert_eq!(span(&zone), (midnight, midnight + 86_400), "{zone:?}");
        }
        let named = day.to_zoned(paris()).unwrap().timestamp().as_second();
        assert_eq!(span(&paris()), (named, named + 86_400), "a named zone as before");
        let moving = TimeZone::posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        assert!(matches!(calcard_zone(&moving), calcard::common::timezone::Tz::Floating), "a zone without a name that moves: floating, as before");
        let utc = jiff::civil::date(2026, 11, 2).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        assert_eq!(span(&moving), (utc, utc + 86_400), "floating dates as calcard reads them, as before");
    }

    /// A series written in UTC keeps its hour: calcard read each of its times
    /// back in your zone, an hour early in Paris's winter (found 28 October
    /// 2026). One time, the first, an invitation's and the one a writer looks
    /// for are all at the hour written; a series with its zone, as before.
    #[test]
    fn a_series_in_utc_keeps_its_hour() {
        let zone = paris();
        let daily = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:utc-daily\r\nDTSTART:20270205T080000Z\r\nDTEND:20270205T090000Z\r\nRRULE:FREQ=DAILY;COUNT=5\r\nEXDATE:20270206T080000Z\r\nSUMMARY:Standup\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let eight = 1_801_814_400;
        assert_eq!(first_times(daily, &zone), Some((eight, eight + 3_600)), "08:00Z, not 07:00Z");
        let starts: Vec<i64> = parse(&for_expansion(daily)).unwrap().expand_dates(calcard_zone(&zone), 100).events.iter().map(|e| e.start.timestamp()).collect();
        assert_eq!(starts, vec![eight, eight + 2 * 86_400, eight + 3 * 86_400, eight + 4 * 86_400], "each at its hour, the one left out left out");
        assert!(occurrence_at(daily, eight + 2 * 86_400, &zone).is_some(), "a writer finds the time shown");
        let invite = daily.replace("VERSION:2.0\r\n", "VERSION:2.0\r\nMETHOD:REQUEST\r\n");
        assert_eq!(invitation(&invite, &zone).map(|i| i.start), Some(eight));
        // With its zone written, as it always was.
        let zoned = daily.replace("DTSTART:20270205T080000Z", "DTSTART;TZID=Europe/Paris:20270205T090000").replace("DTEND:20270205T090000Z", "DTEND;TZID=Europe/Paris:20270205T100000");
        assert_eq!(first_times(&zoned, &zone), Some((eight, eight + 3_600)));
    }

    /// The UTC series' other forms and lines (review of 590eb18, later 11):
    /// one with no end, begun years before, read through `from_window`; an
    /// UNTIL in UTC keeping its last time; a time changed by its RECURRENCE-ID
    /// in UTC, at its new time only; `VALUE=DATE-TIME` and names in lower case.
    #[test]
    fn a_series_in_utc_keeps_its_hour_in_every_form() {
        let zone = paris();
        let eight = 1_801_814_400; // 2027-02-05T08:00Z, 09:00 in Paris
        let day = 86_400;
        let times = |text: &str, from: i64, to: i64| -> Vec<i64> {
            let path = write_temp("utc-forms.ics", text);
            let mut starts: Vec<i64> = file_occurrences(&path, &calendar(), from, to, &zone).iter().map(|o| o.start).collect();
            starts.sort();
            starts
        };
        let series = |head: &str, rule: &str, more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:utc-forms\r\n{head}\r\nDTEND:20200103T090000Z\r\nRRULE:{rule}\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n{more}END:VCALENDAR\r\n");
        // Begun in 2020, no end: the week of 5 February 2027 through `from_window`.
        let weekly = series("DTSTART:20200103T080000Z", "FREQ=WEEKLY", "");
        assert_eq!(times(&weekly, eight - day, eight + 6 * day), vec![eight], "Friday at 08:00Z, not 07:00Z");
        // Its UNTIL in UTC, the last time's own instant: kept.
        let until = series("DTSTART:20270205T080000Z", "FREQ=DAILY;UNTIL=20270209T080000Z", "").replace("DTEND:20200103T090000Z", "DTEND:20270205T090000Z");
        assert_eq!(times(&until, eight - day, eight + 10 * day), (0..5).map(|i| eight + i * day).collect::<Vec<_>>(), "five times, the last kept");
        // One time moved by its RECURRENCE-ID in UTC: at its new time alone.
        let moved = until.replace("END:VCALENDAR", "BEGIN:VEVENT\r\nUID:utc-forms\r\nRECURRENCE-ID:20270207T080000Z\r\nDTSTART:20270207T100000Z\r\nDTEND:20270207T110000Z\r\nSUMMARY:Standup\r\nEND:VEVENT\r\nEND:VCALENDAR");
        assert_eq!(times(&moved, eight - day, eight + 10 * day), vec![eight, eight + day, eight + 2 * day + 7_200, eight + 3 * day, eight + 4 * day], "moved, never twice");
        // Its start's value said, and names in lower case (RFC 5545 §3.1: names are case-insensitive).
        let valued = until.replace("DTSTART:20270205T080000Z", "DTSTART;VALUE=DATE-TIME:20270205T080000Z");
        assert_eq!(times(&valued, eight - day, eight + 2 * day), vec![eight, eight + day], "VALUE=DATE-TIME");
        assert_eq!(utc_series("BEGIN:VEVENT\r\ndtstart:20270205t080000z\r\nrrule:FREQ=DAILY\r\nEND:VEVENT\r\n").as_ref(), "BEGIN:VEVENT\r\nDTSTART;TZID=UTC:20270205T080000\r\nrrule:FREQ=DAILY\r\nEND:VEVENT\r\n", "lower case");
    }

    /// A series with its zone whose UNTIL is its last time's exact instant in
    /// UTC, as RFC 5545 §3.3.10 asks of a zoned start (review of 590eb18,
    /// later 13): Paris, east of UTC, keeps its last time.
    #[test]
    fn a_zoned_series_keeps_its_last_time() {
        let zone = paris();
        let nine = 1_801_814_400; // 2027-02-05 09:00 in Paris
        let day = 86_400;
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:paris-until\r\nDTSTART;TZID=Europe/Paris:20270205T090000\r\nDTEND;TZID=Europe/Paris:20270205T100000\r\nRRULE:FREQ=DAILY;UNTIL=20270209T080000Z\r\nSUMMARY:Standup\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let path = write_temp("paris-until.ics", text);
        let mut starts: Vec<i64> = file_occurrences(&path, &calendar(), nine - day, nine + 10 * day, &zone).iter().map(|o| o.start).collect();
        starts.sort();
        assert_eq!(starts, (0..5).map(|i| nine + i * day).collect::<Vec<_>>(), "five times, the last kept");
    }

    fn at(text: &str) -> i64 {
        let local: DateTime = text.parse().unwrap();
        local.to_zoned(TimeZone::get("Europe/Paris").unwrap()).unwrap().timestamp().as_second()
    }

    /// An event's two ratings in one line, as Sioul wrote it before
    /// (semicolons raw: calcard splits it in two values) and as it writes it
    /// now, escaped (one value, as a phone's account manager sends it back):
    /// both read whole, on the agenda and in its form (the A5 check, L15).
    #[test]
    fn an_event_s_two_ratings_read_raw_and_escaped() {
        let rated = |cost: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VEVENT\r\nUID:rated\r\nDTSTAMP:20261020T080000Z\r\nDTSTART:20261021T080000Z\r\nDTEND:20261021T090000Z\r\nSUMMARY:Rated\r\nX-SIOUL-COST:{cost}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        for cost in ["COGNITIVE=3;BODY=5", r"COGNITIVE=3\;BODY=5"] {
            let path = write_temp("rated.ics", &rated(cost));
            let found = file_occurrences(&path, &calendar(), at("2026-10-21T00:00"), at("2026-10-22T00:00"), &paris());
            assert_eq!(found.len(), 1, "{cost}");
            assert_eq!(found[0].demands.costs(), [Some(3), None, None, Some(5)], "{cost}");
            assert_eq!(edit_of_text(&rated(cost), &paris()).unwrap().demands.costs(), [Some(3), None, None, Some(5)], "{cost}");
        }
    }

    /// Your own reminders on an event (`ownremind`): its usual one rings with
    /// `HOW=RING`, its further lines read with their how and hour; a line not
    /// understood is passed over; an older Sioul's value still reads.
    #[test]
    fn an_event_s_own_reminders_are_read_with_their_how() {
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VEVENT\r\nUID:reminded\r\nDTSTAMP:20261020T080000Z\r\nDTSTART:20261021T080000Z\r\nDTEND:20261021T090000Z\r\nSUMMARY:Reminded\r\nX-SIOUL-REMIND;HOW=RING:30\r\nX-SIOUL-ALSO-REMIND;HOW=TELL:PT1H\r\nX-SIOUL-ALSO-REMIND;HOW=RING;AT=1900:P1D\r\nX-SIOUL-ALSO-REMIND:someday\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let path = write_temp("reminded.ics", text);
        let found = file_occurrences(&path, &calendar(), at("2026-10-21T00:00"), at("2026-10-22T00:00"), &paris());
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].remind.as_str(), found[0].remind_rings), ("30", true), "the value an older Sioul reads, and its how");
        use crate::ownremind::{Own, When};
        use crate::reminders::How;
        assert_eq!(found[0].also, [Own { when: When::Before { minutes: 60 }, how: How::Tell }, Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Ring }]);
    }

    /// Another program's alarm taken off with ✕: that one alone, in the main
    /// event; the changed occurrences', and those said at another time, stay;
    /// an alarm not there takes nothing off.
    #[test]
    fn another_program_s_alarm_is_taken_off_alone() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:e1\r\nDTSTART:20261014T080000Z\r\nDTEND:20261014T090000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Choir\r\nSEQUENCE:3\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:AUDIO\r\nTRIGGER;RELATED=END:-PT10M\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:e1\r\nRECURRENCE-ID:20261021T080000Z\r\nDTSTART:20261021T100000Z\r\nDTEND:20261021T110000Z\r\nSUMMARY:Choir\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(alarms_of_text(text, &zone), [-900, 3000]);
        let before = edit_of_text(text, &zone).unwrap();
        let off = apply(text, &EventEdit { alarms_off: vec![-900], ..before.clone() }, &zone).unwrap();
        assert_eq!(alarms_of_text(&off, &zone), [3000], "{off}");
        assert_eq!((off.matches("BEGIN:VALARM").count(), off.matches("END:VALARM").count()), (2, 2), "the changed time's stays: {off}");
        assert!(off.contains("SEQUENCE:3") && off.contains("RRULE:FREQ=WEEKLY") && off.contains("ACTION:AUDIO"), "{off}");
        assert_eq!(edit_of_text(&off, &zone).unwrap(), before, "nothing else changed");
        assert_eq!(apply(text, &EventEdit { alarms_off: vec![-600], ..before.clone() }, &zone).unwrap(), text, "not there: nothing changes");
        let both = apply(text, &EventEdit { title: "Choir, late".into(), alarms_off: vec![-900, 3000], ..before.clone() }, &zone).unwrap();
        assert!(both.contains("SUMMARY:Choir\\, late") && alarms_of_text(&both, &zone).is_empty(), "{both}");
        let renamed = apply(text, &EventEdit { title: "Choir, late".into(), ..before }, &zone).unwrap();
        assert_eq!(alarms_of_text(&renamed, &zone), [-900, 3000], "kept through any other change");
    }

    /// Your own reminders written by the form or an agent (step 6): its
    /// usual one rings by its parameter, an older Sioul's value kept; its
    /// further ones written each on its line; a form that does not say them
    /// keeps them; a line not understood stays; an empty list takes the rest off.
    #[test]
    fn an_event_s_own_reminders_are_written_and_kept_when_unsaid() {
        use crate::ownremind::{Own, When};
        use crate::reminders::How;
        let zone = paris();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VEVENT\r\nUID:own\r\nDTSTAMP:20261020T080000Z\r\nDTSTART:20261021T080000Z\r\nDTEND:20261021T090000Z\r\nSUMMARY:Own\r\nX-SIOUL-ALSO-REMIND:someday\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let before = edit_of_text(text, &zone).unwrap();
        assert_eq!((before.remind_rings, before.also_remind.clone()), (Some(false), Some(Vec::new())));
        let eve = Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Tell };
        let leave = Own { when: When::Leave, how: How::Ring };
        let asked = EventEdit { remind: "30".into(), remind_rings: Some(true), also_remind: Some(vec![eve, leave]), ..before.clone() };
        let written = apply(text, &asked, &zone).unwrap();
        assert!(written.contains("X-SIOUL-REMIND;HOW=RING:30\r\n") && written.contains("X-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D\r\n") && written.contains("X-SIOUL-ALSO-REMIND;HOW=RING:LEAVE\r\n"), "{written}");
        assert!(written.contains("X-SIOUL-ALSO-REMIND:someday\r\n"), "a line not understood stays: {written}");
        let read = edit_of_text(&written, &zone).unwrap();
        assert_eq!((read.remind.as_str(), read.remind_rings, read.also_remind.clone()), ("30", Some(true), Some(vec![eve, leave])));
        // Unsaid (an older window, an agent naming neither): kept, nothing else changes.
        let renamed = apply(&written, &EventEdit { title: "Own, moved".into(), remind_rings: None, also_remind: None, ..read.clone() }, &zone).unwrap();
        assert_eq!(renamed.matches("X-SIOUL-ALSO-REMIND").count(), 3, "{renamed}");
        assert!(renamed.contains("X-SIOUL-REMIND;HOW=RING:30\r\n"));
        assert_eq!(apply(&written, &EventEdit { remind_rings: None, also_remind: None, ..read.clone() }, &zone).unwrap(), written, "nothing changed: nothing written");
        // Ringing as usual: an empty value, as usual for every Sioul; taken off.
        let usual = apply(&written, &EventEdit { remind: String::new(), also_remind: Some(Vec::new()), ..read.clone() }, &zone).unwrap();
        assert!(usual.contains("X-SIOUL-REMIND;HOW=RING:\r\n") && usual.matches("X-SIOUL-ALSO-REMIND").count() == 1, "{usual}");
        let back = edit_of_text(&usual, &zone).unwrap();
        assert_eq!((back.remind.as_str(), back.remind_rings), ("", Some(true)));
        let quiet = apply(&usual, &EventEdit { remind_rings: Some(false), ..back }, &zone).unwrap();
        assert!(!quiet.contains("X-SIOUL-REMIND"), "{quiet}");
    }

    /// An event's categories, on one line or several, each once without
    /// case: what its card and the agenda's rows show with their looks.
    #[test]
    fn an_event_s_categories_are_read_each_once() {
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VEVENT\r\nUID:sorted\r\nDTSTAMP:20261020T080000Z\r\nDTSTART:20261021T080000Z\r\nDTEND:20261021T090000Z\r\nSUMMARY:Sorted\r\nCATEGORIES:Admin,visio\r\nCATEGORIES:admin,Santé\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let found = file_occurrences(&write_temp("sorted.ics", text), &calendar(), at("2026-10-21T00:00"), at("2026-10-22T00:00"), &paris());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].categories, ["Admin", "visio", "Santé"]);
        // None: nothing written in the JSON either.
        let plain = text.replace("CATEGORIES:Admin,visio\r\nCATEGORIES:admin,Santé\r\n", "");
        let found = file_occurrences(&write_temp("plain.ics", &plain), &calendar(), at("2026-10-21T00:00"), at("2026-10-22T00:00"), &paris());
        assert!(found[0].categories.is_empty());
        assert!(serde_json::to_value(&found[0]).unwrap().get("categories").is_none());
    }

    /// A file of two changed times alone, their series kept elsewhere (an
    /// invitation to some times of someone else's meeting): an event, found
    /// by its times, its first time its start; each time named by its own
    /// RECURRENCE-ID, as a tie to one time asks (`turn_named`). A file with
    /// no VEVENT at all is still none.
    #[test]
    fn changed_times_alone_are_an_event() {
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:team-sync\r\nDTSTAMP:20261101T080000Z\r\nRECURRENCE-ID;TZID=Europe/Paris:20261124T100000\r\nDTSTART;TZID=Europe/Paris:20261124T110000\r\nDTEND;TZID=Europe/Paris:20261124T113000\r\nSUMMARY:Team sync\r\nLOCATION:Room 2\r\nORGANIZER:mailto:camille@example.org\r\nATTENDEE:mailto:you@example.org\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:team-sync\r\nDTSTAMP:20261101T080000Z\r\nRECURRENCE-ID;TZID=Europe/Paris:20261117T100000\r\nDTSTART;TZID=Europe/Paris:20261117T100000\r\nDTEND;TZID=Europe/Paris:20261117T103000\r\nSUMMARY:Team sync\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let found = event_ref(text, "/stand-in/cal/team-sync.ics", &paris()).expect("an event");
        assert_eq!((found.uid.as_str(), found.summary.as_str(), found.location.as_str()), ("team-sync", "Team sync", "Room 2"));
        assert!(found.recurring, "found by its times, as a series is");
        assert_eq!((found.start, found.end, found.all_day), (at("2026-11-17T10:00"), at("2026-11-17T10:30"), false), "its first time");
        assert_eq!(found.guests, ["you@example.org"]);
        let times = turns(text, at("2026-11-01T00:00"), at("2026-12-01T00:00"), &paris());
        assert_eq!(times.iter().map(|t| t.start).collect::<Vec<_>>(), [at("2026-11-17T10:00"), at("2026-11-24T11:00")]);
        let moved = &times[1].rid;
        assert_eq!(turn_named(text, moved, &paris()).map(|t| t.start), Some(at("2026-11-24T11:00")), "named by its RECURRENCE-ID, where it is now");
        // Named from the start a card shows (moved to 11:00): its own RECURRENCE-ID (review 9 R9-6).
        let shown = rid_of_start(at("2026-11-24T11:00"), false, &paris());
        assert_ne!(&shown, moved);
        assert_eq!(&rid_named_or_moved(text, &shown, &paris()), moved);
        assert_eq!(&rid_named_or_moved(text, moved, &paris()), moved, "its own: as given");
        assert_eq!(rid_named_or_moved(text, "", &paris()), "", "none: its next");
        assert_eq!(next_turns(text, at("2026-11-20T00:00"), 3, &paris()).iter().map(|t| t.start).collect::<Vec<_>>(), [at("2026-11-24T11:00")]);
        assert_eq!(event_ref("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t\r\nEND:VTODO\r\nEND:VCALENDAR\r\n", "/t.ics", &paris()), None);
    }

    /// When a repeating event is over, as its rule says it; and the latest of its times by a day.
    #[test]
    fn a_repeating_event_says_when_it_is_over_and_when_it_last_came() {
        let series = |rule: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:w\r\nDTSTART:20260105T090000Z\r\nDTEND:20260105T100000Z\r\n{rule}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let day = |at: i64| Timestamp::from_second(at).unwrap().to_zoned(TimeZone::UTC).date().to_string();
        let over = |rule: &str| Some(event_ref(&series(rule), "/w.ics", &TimeZone::UTC).unwrap().over).filter(|at| *at > 0).map(day);
        assert_eq!(over("RRULE:FREQ=WEEKLY"), None, "it goes on");
        assert_eq!(over("RRULE:FREQ=WEEKLY;COUNT=3").as_deref(), Some("2026-01-19"));
        assert_eq!(over("RRULE:FREQ=WEEKLY;UNTIL=20260131T235959Z").as_deref(), Some("2026-01-31"));
        assert_eq!(over("RRULE:FREQ=WEEKLY;COUNT=2\r\nRDATE:20260301T090000Z").as_deref(), Some("2026-03-01"));
        assert_eq!(over("RDATE:20260201T090000Z").as_deref(), Some("2026-02-01"));
        let path = std::env::temp_dir().join(format!("sioul-last-turn-{}.ics", std::process::id()));
        std::fs::write(&path, series("RRULE:FREQ=WEEKLY;UNTIL=20260131T235959Z\r\nEXDATE:20260126T090000Z")).unwrap();
        let event = event_ref(&std::fs::read_to_string(&path).unwrap(), &path.display().to_string(), &TimeZone::UTC).unwrap();
        let last = |now: &str| last_turn(&event, now.parse::<Timestamp>().unwrap().as_second(), &TimeZone::UTC).map(day);
        assert_eq!(last("2026-01-13T12:00:00Z").as_deref(), Some("2026-01-12"));
        assert_eq!(last("2030-01-13T12:00:00Z").as_deref(), Some("2026-01-19"), "the last of them left out");
        assert_eq!(last("2025-12-01T12:00:00Z"), None);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(last_turn(&event, 1_800_000_000, &TimeZone::UTC), None, "a file gone says nothing");
    }

    #[test]
    fn repeats_with_exceptions_and_changes() {
        let path = write_temp("yoga.ics", WEEKLY);
        let found = file_occurrences(&path, &calendar(), at("2026-10-01T00:00"), at("2026-10-27T00:00"), &paris());
        // 5, 12 (left out), 19 (moved to 19:00), 26.
        let starts: Vec<(i64, &str)> = found.iter().map(|o| (o.start, o.summary.as_str())).collect();
        assert_eq!(starts, vec![(at("2026-10-05T18:00"), "Yoga"), (at("2026-10-19T19:00"), "Yoga (later)"), (at("2026-10-26T18:00"), "Yoga")]);
        assert!(found[0].recurring && found[0].location == "Salle des fêtes" && found[0].end - found[0].start == 5400);
    }

    #[test]
    fn a_new_title_leaves_the_rule_and_the_zone_alone() {
        let mut edit = edit_of_text(WEEKLY, &paris()).unwrap();
        assert_eq!((edit.start.as_str(), edit.repeat.as_str()), ("2026-01-05T18:00", "weekly"));
        edit.title = "Yoga with Marie".into();
        let text = apply(WEEKLY, &edit, &paris()).unwrap();
        assert!(text.contains("RRULE:FREQ=WEEKLY;BYDAY=MO") && text.contains("DTSTART;TZID=Europe/Paris:20260105T180000"), "{text}");
        assert!(text.contains("SUMMARY:Yoga with Marie"), "{text}");
        // Its first occurrence left out: still opened, from the next one.
        let skipped = skip_occurrence(WEEKLY, at("2026-01-05T18:00")).unwrap();
        assert_eq!(edit_of_text(&skipped, &paris()).map(|e| e.start), Some("2026-01-12T18:00".to_string()));
    }

    /// An event with `extra` lines in its VEVENT, as a server keeps it.
    fn review(extra: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:review-1\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:20261028T090000Z\r\nDTEND:20261028T100000Z\r\nSUMMARY:Review\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n")
    }

    /// A meeting with others (decision of 26 October 2026): a guest who is not
    /// you, or an organizer who is not you beside a guest; an organizer alone
    /// (your own Google events, a secondary calendar's) is none, nor an email
    /// alarm's recipient; one time of it changed with a guest makes it one.
    #[test]
    fn a_meeting_with_others_is_one_that_names_a_guest() {
        let own = vec!["me@example.org".to_string()];
        let alarm = "BEGIN:VALARM\r\nACTION:EMAIL\r\nATTENDEE:mailto:paul@example.org\r\nSUMMARY:Soon\r\nDESCRIPTION:Soon\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\n";
        for (shape, extra, meeting) in [
            ("your own", "", false),
            ("your own, its organizer you (Google)", "ORGANIZER;CN=Me:mailto:Me@Example.org\r\n", false),
            ("a secondary calendar's, no guest", "ORGANIZER;CN=Work:mailto:abc123@group.calendar.google.com\r\n", false),
            ("an invitation", "ORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=ACCEPTED:mailto:me@example.org\r\n", true),
            ("your meeting with a guest", "ORGANIZER:mailto:me@example.org\r\nATTENDEE:mailto:paul@example.org\r\n", true),
            ("you alone, as organizer and guest", "ORGANIZER:mailto:me@example.org\r\nATTENDEE:MAILTO:me@example.org\r\n", false),
            ("your own with an email alarm", alarm, false),
        ] {
            assert_eq!(meeting_with_others(&review(extra), &own), meeting, "{shape}");
        }
        let changed_time = review("RRULE:FREQ=WEEKLY\r\n").replace("END:VCALENDAR", "BEGIN:VEVENT\r\nUID:review-1\r\nRECURRENCE-ID:20261104T090000Z\r\nDTSTART:20261104T100000Z\r\nDTEND:20261104T110000Z\r\nSUMMARY:Review\r\nATTENDEE:mailto:paul@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR");
        assert!(meeting_with_others(&changed_time, &own), "one time of it with a guest");
        assert!(meeting_with_others(&review("ATTENDEE:mailto:me@example.org\r\n"), &[]), "nobody's address known here: a guest is someone else");
        // Another of your addresses invited (TODO 5at): a meeting with others, which your organizer's
        // copy reads as a guest's answer, never as your own; the work calendar's copy is a guest's.
        let both = vec!["me@example.org".to_string(), "me@work.example".to_string()];
        let mine_to_mine = review("ORGANIZER:mailto:me@example.org\r\nATTENDEE;PARTSTAT=DECLINED:mailto:me@work.example\r\n");
        assert!(meeting_with_others(&mine_to_mine, &both) && organized_meeting(&mine_to_mine, &both) && scheduled_for_you(&mine_to_mine, &both));
        assert!(guest_copy(&mine_to_mine, &["me@work.example".into()]) && !guest_copy(&mine_to_mine, &["me@example.org".into()]) && !guest_copy(&mine_to_mine, &[]));
        // Another form of one of your addresses (a principal URL your server lists) names you, as before.
        let principal = vec!["me@example.org".to_string(), "https://dav.example.org/principals/me/".to_string()];
        let to_principal = review("ORGANIZER:mailto:me@example.org\r\nATTENDEE:https://dav.example.org/principals/me/\r\n");
        assert!(!meeting_with_others(&to_principal, &principal) && !scheduled_for_you(&to_principal, &principal), "your principal as a guest is you");
        assert!(meeting_with_others(&to_principal, &own) && scheduled_for_you(&to_principal, &own), "unknown here: someone else, as before");
        let declined = |answering_as: &[&str]| {
            let mut found = vec![Occurrence { organized: true, attendees: vec![Attendee { name: String::new(), address: "me@work.example".into(), answer: "declined".into() }], answering_as: answering_as.iter().map(|a| a.to_string()).collect(), ..Occurrence::default() }];
            mark_answers(&mut found, &both);
            found[0].declined
        };
        assert!(!declined(&["me@example.org"]), "your work address declining is a guest's answer to the meeting you organize");
        assert!(declined(&["me@work.example"]), "on the work calendar's copy it is yours");
    }

    /// An invitation's card says another clock beside yours only when it is
    /// another (`invitation_when`, the conservative choice of 10 December 2026).
    #[test]
    fn an_invitation_says_its_clock_when_it_is_another() {
        let tr = crate::i18n::Translator::new("en");
        let asked = |dtstart: &str, dtend: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:zone-1\r\nDTSTAMP:20261210T120000Z\r\n{dtstart}\r\n{dtend}\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let when = |text: &str, zone: &TimeZone| {
            let read = invitation(text, zone).expect("an invitation");
            invitation_when(text, &read, zone, &tr)
        };
        let paris_text = asked("DTSTART;TZID=Europe/Paris:20270115T100000", "DTEND;TZID=Europe/Paris:20270115T103000");
        let here = when(&paris_text, &paris());
        assert!(here.ends_with("10:00 – 10:30") && !here.contains("here"), "on the clock shown, no zone: {here}");
        let new_york = TimeZone::get("America/New_York").unwrap();
        let away = when(&paris_text, &new_york);
        assert!(away.contains("04:00 – 04:30 here") && away.contains("10:00 – 10:30 Paris"), "from another clock, both: {away}");
        let utc_text = asked("DTSTART:20270115T090000Z", "DTEND:20270115T093000Z");
        let utc = when(&utc_text, &paris());
        assert!(utc.ends_with("10:00 – 10:30") && !utc.contains("UTC"), "written in UTC once: yours alone: {utc}");
        let all_day = asked("DTSTART;VALUE=DATE:20270115", "DTEND;VALUE=DATE:20270116");
        assert!(!when(&all_day, &paris()).contains(':'), "a whole day says its day alone");
    }

    /// Your own answer on an event's card (`own_answer`): none on a meeting you
    /// organize, even when every guest is one of your addresses (the invitations
    /// run of 10 December 2026); a guest's copy gives the answer of the address
    /// it answers for; someone else's invitation, yours.
    #[test]
    fn your_own_meeting_asks_no_answer_of_you() {
        crate::config::stand_ins_only();
        let own: Vec<String> = ["me@cloud.example", "me@mail.example", "me@work.example"].iter().map(|a| a.to_string()).collect();
        let guests = "ORGANIZER;CN=Me:mailto:me@cloud.example\r\nATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:me@mail.example\r\nATTENDEE;PARTSTAT=TENTATIVE;RSVP=TRUE:mailto:me@work.example\r\n";
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Own answer", None, &["VEVENT"]).unwrap();
        let path = calendar.dir.join("review-1.ics");
        let text = review(guests);
        std::fs::write(&path, &text).unwrap();
        let read = file_occurrences_as(&path, &calendar, 1_793_000_000, 1_793_300_000, &TimeZone::UTC, &own);
        let o = read.first().expect("read");
        assert!(o.with_others && o.organized, "a meeting you organize: {o:?}");
        assert_eq!(own_answer(o, &participants(&text), &own), "", "no answer asked of the organizer");
        // A guest's copy kept by the work address: that address's answer.
        let copy = Occurrence { with_others: true, organized: false, answering_as: vec!["me@work.example".into()], ..o.clone() };
        assert_eq!(own_answer(&copy, &participants(&text), &own), "tentative");
        // Someone else's invitation: your answer, "needs-action" while none.
        let invited = review("ORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@mail.example\r\n");
        let theirs = Occurrence { with_others: true, organized: false, answering_as: Vec::new(), ..o.clone() };
        assert_eq!(own_answer(&theirs, &participants(&invited), &own), "needs-action");
        // An event of yours alone: nothing to answer.
        assert_eq!(own_answer(&Occurrence { with_others: false, organized: false, ..o.clone() }, &participants(&invited), &own), "");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// An event that counts as time for you (13 December 2026): its own line
    /// `X-SIOUL-FOR-YOU:TRUE`, Sioul's own, written only when said and taken
    /// out when unsaid, the SEQUENCE left as it is (no revision of its
    /// organizer's kind); read back by the form and by every reader of the
    /// agenda; a new event takes it; a meeting with others is never written
    /// (`may_change`): its mark lives in the person's own file (`own_time`).
    #[test]
    fn an_event_counts_as_time_for_you_by_its_own_line() {
        crate::config::stand_ins_only();
        let mine = review("SEQUENCE:2\r\n");
        let mut edit = edit_of_text(&mine, &paris()).unwrap();
        assert!(!edit.for_you);
        edit.for_you = true;
        let marked = apply(&mine, &edit, &paris()).unwrap();
        assert!(marked.contains("X-SIOUL-FOR-YOU:TRUE\r\n") && marked.contains("SEQUENCE:2\r\n") && !marked.contains("SEQUENCE:3"), "{marked}");
        assert!(edit_of_text(&marked, &paris()).unwrap().for_you, "read back");
        assert_eq!(apply(&marked, &edit, &paris()).unwrap(), marked, "the same again: nothing written");
        edit.for_you = false;
        let unmarked = apply(&marked, &edit, &paris()).unwrap();
        assert!(!unmarked.contains("X-SIOUL-FOR-YOU"), "{unmarked}");
        let fresh = new_event(&EventEdit { title: "Guided meditation".into(), start: "2030-03-04T18:00".into(), end: "2030-03-04T18:45".into(), for_you: true, ..EventEdit::default() }, &paris()).unwrap();
        assert!(fresh.contains("X-SIOUL-FOR-YOU:TRUE"));
        // Every reader of the agenda: the occurrence says it; another client's case reads too.
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "For you", None, &["VEVENT"]).unwrap();
        let path = calendar.dir.join("meditation.ics");
        std::fs::write(&path, marked.replace("X-SIOUL-FOR-YOU:TRUE", "X-SIOUL-FOR-YOU:true")).unwrap();
        let read = file_occurrences_as(&path, &calendar, 1_793_000_000, 1_793_300_000, &TimeZone::UTC, &[]);
        assert!(read.first().is_some_and(|o| o.for_you), "{read:?}");
        // A meeting with others: never written, its mark kept in the person's own file.
        let own = vec!["me@example.org".to_string()];
        let meeting = review("SEQUENCE:3\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\n");
        let mut edit = edit_of_text(&meeting, &paris()).unwrap();
        edit.for_you = true;
        let written = apply(&meeting, &edit, &paris()).unwrap();
        assert_eq!(may_change(&meeting, false, &own, Change::Write(&written)), Err(Refusal::WithOthers));
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// The one rule (`may_change`): a calendar you only read refuses all; a
    /// meeting with others refuses a move, a removal and every write, Sioul's
    /// own lines included (yours about it live in your own file since the
    /// unified agenda's part 4: `own_time`); your own event takes everything.
    #[test]
    fn a_meeting_keeps_everything_of_its_organizer() {
        let own = vec!["me@example.org".to_string()];
        let meeting = review("SEQUENCE:3\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\n");
        assert_eq!(may_change(&meeting, false, &own, Change::Move), Err(Refusal::WithOthers));
        assert_eq!(may_change(&meeting, false, &own, Change::Delete), Err(Refusal::WithOthers));
        let mut edit = edit_of_text(&meeting, &paris()).unwrap();
        edit.margins.before = 20;
        let margins = apply(&meeting, &edit, &paris()).unwrap();
        assert!(margins.contains("SEQUENCE:3\r\n") && !margins.contains("SEQUENCE:4") && margins.contains(crate::demands::BEFORE), "{margins}");
        assert_eq!(may_change(&meeting, false, &own, Change::Write(&margins)), Err(Refusal::WithOthers), "Sioul's own lines too: kept in your own file");
        edit.title = "Review, moved".into();
        let retitled = apply(&meeting, &edit, &paris()).unwrap();
        assert!(retitled.contains("SEQUENCE:4"), "its organizer's kind of change takes the SEQUENCE up");
        assert_eq!(may_change(&meeting, false, &own, Change::Write(&retitled)), Err(Refusal::WithOthers));
        let mine = review("ORGANIZER:mailto:me@example.org\r\n");
        let mine_retitled = mine.replace("SUMMARY:Review", "SUMMARY:Review, moved");
        // Someone else's meeting naming you a guest, written as before (review of 1e8551e, F8);
        // guests written into your own event would have its server invite them: refused.
        assert_eq!(may_change(&mine, false, &own, Change::Write(&retitled)), Ok(()));
        let invited = mine.replace("ORGANIZER:mailto:me@example.org\r\n", "ORGANIZER:mailto:me@example.org\r\nATTENDEE:mailto:anne@example.net\r\n");
        assert_eq!(may_change(&mine, false, &own, Change::Write(&invited)), Err(Refusal::Organizes));
        assert_eq!(Refusal::Organizes.word(&Change::Write(&invited)), "event-organizes-guests");
        for change in [Change::Move, Change::Delete, Change::Write(&mine_retitled)] {
            assert_eq!(may_change(&mine, false, &own, change), Ok(()), "{change:?}");
            assert_eq!(may_change(&mine, true, &own, change), Err(Refusal::ReadOnly), "{change:?}");
        }
        assert_eq!(Refusal::WithOthers.word(&Change::Delete), "event-delete-with-others");
    }

    /// Every door of a calendar's files keeps the rule (`vdir::write_item`,
    /// `remove_item`, `move_item`, `replace_items`): nothing into a calendar
    /// you only read, no meeting with others changed, moved or taken out,
    /// nothing done when one file of several is refused; the server's copy
    /// goes in as it came (`store_item`), and a task as before.
    /// Yours by ownership, never by write access (review R1 of 28 November
    /// 2026): a calendar someone else shares with you to write (its server's
    /// `owned = false`, nothing said of whose it is) counts as no busy time
    /// of yours and gives no usual reminder; the same calendar said yours by
    /// your word, or one its server says is yours, switched off for busy
    /// time, keeps it. Its event read from its file, through its marks.
    #[test]
    fn a_calendar_shared_with_you_to_write_never_reminds_you_as_yours() {
        crate::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, "r1-cloud", "Shared to write", None, &["VEVENT"]).unwrap();
        let place = crate::agendas::place(&calendar);
        let state = calendar.state_path();
        let mut shared = vdir::State::load(&state);
        shared.owned = Some(false);
        shared.save(&state).unwrap();
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let path = calendar.dir.join("club.ics");
        vdir::store_item(&path, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:club-night\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261203T180000Z\r\nDTEND:20261203T190000Z\r\nSUMMARY:Club night\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let read = |what: &str| {
            let found = file_occurrences(&path, &calendar, 1_796_000_000, 1_797_000_000, &zone);
            assert_eq!(found.len(), 1, "{what}");
            found[0].clone()
        };
        let theirs = read("shared to write");
        assert!(!theirs.authored && theirs.transparent && !theirs.read_only, "{theirs:?}");
        assert_eq!(crate::reminders::usual_minutes(&theirs, 15), 0, "never its usual reminder");
        // Said yours by your word, its busy time off: yours, the usual reminder comes.
        let config = crate::config::default_path();
        crate::agendas::set_field(&config, &place, "whose", "yours").unwrap();
        let said = read("said yours");
        assert!(said.authored && said.transparent, "{said:?}");
        assert_eq!(crate::reminders::usual_minutes(&said, 15), 15);
        crate::agendas::set_field(&config, &place, "whose", "").unwrap();
        // Its server says it is yours, and you switched it off for busy time: the usual reminder too.
        shared.owned = Some(true);
        shared.save(&state).unwrap();
        crate::agendas::set_field(&config, &place, "busy_time", "no").unwrap();
        let own = read("yours, off");
        assert!(own.authored && own.transparent, "{own:?}");
        assert_eq!(crate::reminders::usual_minutes(&own, 15), 15);
        crate::agendas::set_field(&config, &place, "busy_time", "").unwrap();
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    #[test]
    fn every_door_of_a_calendar_keeps_the_one_rule() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let account = "guard-doors";
        for (id, name) in [("mine", "Mine"), ("other", "Other"), ("read", "Read only")] {
            vdir::prepare(Kind::Calendars, account, id, name, None).unwrap();
        }
        let state = vdir::state_path(account, Kind::Calendars, "read");
        let mut read_only = vdir::State::load(&state);
        read_only.read_only = true;
        read_only.save(&state).unwrap();
        let dir = |id: &str| Kind::Calendars.root().join(account).join(id);
        let (own, meeting) = (review(""), review("ORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\n"));
        assert_eq!(vdir::calendar_read_only(&dir("read").join("x.ics")), Some(true));
        assert_eq!(vdir::calendar_read_only(&dir("mine").join("x.ics")), Some(false));
        assert!(vdir::write_item(&dir("read").join("new.ics"), &own).is_err(), "never into a calendar you only read");
        assert!(vdir::write_item(&dir("mine").join("own.ics"), &own).is_ok());
        let at = dir("mine").join("meeting.ics");
        vdir::store_item(&at, &meeting).unwrap();
        let retitled = meeting.replace("SUMMARY:Review", "SUMMARY:Review, moved");
        assert!(vdir::write_item(&at, &retitled).is_err());
        assert!(vdir::remove_item(&at).is_err());
        assert!(vdir::move_item(&at, &dir("other").join("meeting.ics")).is_err());
        assert!(vdir::replace_items(&[dir("mine").join("own.ics"), at.clone()], &[], &dir("other").join("own.ics"), &own).is_err());
        assert_eq!(std::fs::read_to_string(&at).unwrap(), meeting, "the meeting as it was");
        assert!(dir("mine").join("own.ics").exists() && !dir("other").join("own.ics").exists(), "nothing done of the refused replacement");
        assert!(vdir::write_item(&at, &meeting.replace("SUMMARY:Review\r\n", "SUMMARY:Review\r\nX-SIOUL-BEFORE:20\r\n")).is_err(), "Sioul's own line too: kept in your own file");
        let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t-1\r\nSUMMARY:A task\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        assert!(vdir::write_item(&dir("mine").join("task.ics"), task).is_ok() && vdir::remove_item(&dir("mine").join("task.ics")).is_ok());
        assert!(vdir::remove_item(&dir("mine").join("own.ics")).is_ok());
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
    }

    // Each line of a source outside its tests, with its function: shared with the network's guard.
    use crate::source_scan::lines_of;

    /// Over the programs' sources, tests aside: every writer of an event goes
    /// through the one rule, since the doors of a calendar's files call it
    /// (`vdir::write_item`, `remove_item`, `move_item`, `replace_items`), each
    /// with the change it makes and its `?`, before what it lets through; what
    /// goes in without it (`vdir::store_item`) is a server's copy or an
    /// invitation's answer alone; and every other raw write of every source
    /// (the standard library's writers and removers, Sioul's own byte
    /// writers) is named in `tests/raw-writers.txt` by its file, its function,
    /// how many of its lines it covers and its words, under why it may go
    /// around the rule (review of 36002ea, can-wait 14; check of ef8c0ca, 8
    /// and 28: wherever it is, a one-line function's too, whatever its
    /// function names). A new one fails until it goes through a door or is
    /// named there, and the failure gives the line to add; a name that covers
    /// more lines or fewer than it says fails too.
    #[test]
    fn no_writer_of_an_event_goes_around_the_rule() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let vdir_source = std::fs::read_to_string(crates.join("sioul-core/src/vdir.rs")).unwrap();
        // Each door: its guard calls, with the change each makes and the `?` that stops it, before what it lets through.
        let doors: [(&str, &[&str], &str); 9] = [
            ("pub fn write_item(", &["guarded(path, crate::agenda::Change::Write(text))?;"], "store_item(path, text)"),
            ("pub fn remove_item(", &["guarded(path, crate::agenda::Change::Delete)?;"], "crate::files::remove_file(path)"),
            // The organizer's door, its own rule first (`guard_organized`).
            ("pub fn write_organized(", &["organized(path, Some(text))?;"], "store_item(path, text)"),
            ("pub fn remove_organized(", &["organized(path, None)?;"], "crate::files::remove_file(path)"),
            ("fn organized(", &["crate::agenda::guard_organized(path, text).map_err(|refusal| crate::agenda::said(refusal, &change))\n"], ""),
            ("pub fn move_item(", &["guarded(from, crate::agenda::Change::Move)?;", "guarded(to, crate::agenda::Change::Write(&text))?;"], "replace_locked(from, &[], &[], to, &text)"),
            (
                "pub fn replace_items(",
                &["guarded(path, crate::agenda::Change::Delete)?;", "guarded(path, crate::agenda::Change::Write(made))?;", "guarded(to, crate::agenda::Change::Write(text))?;"],
                "replace_locked(from, also, made, to, text)",
            ),
            // The rule's refusal given back, never dropped.
            ("fn guarded(", &["crate::agenda::guard(path, change).map_err(|refusal| crate::agenda::said(refusal, &change))\n"], ""),
            // A subscribed calendar's one door (18 November 2026): a subscribed calendar's id alone, its whole copy at once.
            ("pub fn replace_subscribed(", &["subscribed_only(id)?;"], "replace_whole(id, name, colour, items)"),
        ];
        for (door, guards, write) in doors {
            let body = vdir_source.split(door).nth(1).and_then(|rest| rest.split("\n}\n").next()).map(|b| format!("{b}\n")).unwrap_or_default();
            let at = if write.is_empty() { body.len() } else { body.find(write).unwrap_or_else(|| panic!("{door} lets through {write}")) };
            for guard in guards {
                assert!(body.find(guard).is_some_and(|g| g < at), "{door}: {guard} comes before {write}:\n{body}");
            }
        }
        // A raw write's words: its call, from its path's first name to its closing parenthesis (or the line's end).
        fn words_of(line: &str, raw: &[&str]) -> String {
            let at = raw.iter().filter_map(|r| line.find(r)).min().unwrap_or(0);
            let begin = line[..at].char_indices().rev().find(|(_, c)| !(c.is_alphanumeric() || *c == '_' || *c == ':')).map_or(0, |(b, c)| b + c.len_utf8());
            let (mut depth, mut end) = (0i32, line.len());
            for (i, c) in line[at..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = at + i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            line[begin..end].to_string()
        }
        // What goes in as it came: the door itself, the sync's copy of the server, your answer to an invitation.
        // Google Tasks' pull keeps what Google sent as it came, as CalDAV's does: a list kept
        // read only in Sioul still follows its server (several agendas, 4 November 2026).
        let stored = [("sioul-core/src/vdir.rs", "write_item"), ("sioul-core/src/vdir.rs", "write_organized"), ("sioul-sync/src/dav.rs", "adopt"), ("sioul-sync/src/dav.rs", "store"), ("sioul-sync/src/dav.rs", "upgrade"), ("sioul-app/src/pim.rs", "answer"), ("sioul-sync/src/google_tasks.rs", "pull"), ("sioul-core/src/agenda.rs", "record")];
        // The raw writers: the standard library's (a file written, renamed, copied, linked,
        // opened to write or taken out), and Sioul's own byte writers.
        let raw = [
            "fs::write(",
            "fs::rename(",
            "fs::copy(",
            // The same through the sealed store's door through paths (`crate::files`).
            "files::write(",
            "files::write_only_here(",
            // A file of lines: appended to, or written anew.
            "files::append_lines(",
            "files::append_lines_after(",
            "files::rewrite_lines(",
            "files::rename(",
            "files::copy(",
            "files::hard_link(",
            "files::purge(",
            "files::purge_dir(",
            "remove_file(",
            "remove_dir(",
            "remove_dir_all(",
            "fs::hard_link(",
            "fs::soft_link(",
            "fs::symlink(",
            "File::create(",
            "File::create_new(",
            "File::options(",
            "OpenOptions::new(",
            "filelock::replace",
            "filelock::save_merged",
            "filelock::save_state_merged",
            "filelock::place_new",
            "filelock::Pending::prepare",
            "write_atomically(",
            "write_synced(",
            "write_witnessed(",
            "write_whole(",
            // Removers that overwrite first (a decrypted attachment leaving the cache).
            "remove_wiping(",
            "remove_dir_wiping(",
        ];
        // Named: file, function, how many of its lines, the words they hold; `#` lines say why.
        let list = include_str!("../tests/raw-writers.txt");
        let named: Vec<(&str, &str, usize, &str, usize)> = list
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|(i, l)| match l.split('\t').collect::<Vec<_>>().as_slice() {
                [file, function, count, words] => (*file, *function, count.parse().unwrap_or_else(|_| panic!("raw-writers.txt:{}: {count}", i + 1)), *words, i + 1),
                _ => panic!("raw-writers.txt:{}: file, function, lines, words, by tabs: {l}", i + 1),
            })
            .collect();
        let mut sources = Vec::new();
        let mut stack = vec![crates.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() && name != "target" && name != "tests" {
                    stack.push(path);
                } else if name.ends_with(".rs") && !name.contains("tests") && !name.contains("bench") && path.components().any(|c| c.as_os_str() == "src") {
                    sources.push(path);
                }
            }
        }
        sources.sort();
        let (mut astray, mut covered) = (Vec::new(), vec![0usize; named.len()]);
        for path in sources {
            let file = path.strip_prefix(&crates).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let lines = lines_of(&std::fs::read_to_string(&path).unwrap_or_default());
            let writes: Vec<(&str, &str)> = lines.iter().filter(|(_, _, line)| raw.iter().any(|r| line.contains(r))).map(|(_, f, l)| (f.as_str(), l.as_str())).collect();
            for (_, function, line) in &lines {
                if line.contains("store_item(") && !line.contains("fn store_item(") && !stored.contains(&(file.as_str(), function.as_str())) {
                    astray.push(format!("store_item: {file}: {function}: {line}"));
                }
            }
            for (function, line) in &writes {
                let mut found = false;
                for (k, (f, n, _, words, _)) in named.iter().enumerate() {
                    if *f == file && n == function && line.contains(words) {
                        covered[k] += 1;
                        found = true;
                    }
                }
                if !found {
                    let words = words_of(line, &raw);
                    let count = writes.iter().filter(|(f, l)| f == function && l.contains(&words)).count();
                    let row = format!("{file}\t{function}\t{count}\t{words}");
                    if !astray.contains(&row) {
                        astray.push(row);
                    }
                }
            }
        }
        assert!(astray.is_empty(), "around the one rule of events' writers (agenda::guard): through a door, or named in tests/raw-writers.txt with why:\n{}", astray.join("\n"));
        let wrong: Vec<String> = named.iter().zip(&covered).filter(|((_, _, count, _, _), found)| count != *found).map(|((f, n, count, words, at), found)| format!("raw-writers.txt:{at}: {f} {n} {words}: {count} named, {found} found")).collect();
        assert!(wrong.is_empty(), "each name covers the lines it says, no more, no fewer:\n{}", wrong.join("\n"));
    }

    /// Over the programs' sources, tests aside: every place that makes a
    /// calendar, an address book, a task list or a folder on a server, or
    /// queues one for the next sync (`MKCALENDAR`, an extended or a plain
    /// `MKCOL`, Google's `calendars.insert` and `tasklists.insert`, IMAP's
    /// `CREATE`, `vdir::create`, `create_as` and `restore_collection`, and
    /// the queue itself: a collection's state written `pending`, which every
    /// one of them reaches a server through), is named in
    /// `tests/server-makers.txt` by its file, its function and its words,
    /// under why its name is one the person typed, or why what it makes is
    /// no server resource of its own (the hard rule of 3 December 2026: no
    /// server resource made by Sioul by itself; a person may have no right
    /// to make one). A new one fails until it is named there with why; a
    /// name that covers no line fails too.
    #[test]
    fn no_server_resource_without_a_typed_name() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let makers = ["\"MKCALENDAR\"", "\"MKCOL\"", ".mkcol(", "\"POST\", \"/calendars\"", "\"/users/@me/lists\"", "session.create(", "vdir::create(", "vdir::create_as(", "crate::vdir::create", " create_as(kind", "make_calendar(", "restore_collection(", "pending: true", ".pending = true", "pending: account"];
        let list = include_str!("../tests/server-makers.txt");
        let named: Vec<(&str, &str, &str, usize)> = list
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|(i, l)| match l.split('\t').collect::<Vec<_>>().as_slice() {
                [file, function, words] => (*file, *function, *words, i + 1),
                _ => panic!("server-makers.txt:{}: file, function, words, by tabs: {l}", i + 1),
            })
            .collect();
        let mut sources = Vec::new();
        let mut stack = vec![crates.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() && name != "target" && name != "tests" {
                    stack.push(path);
                } else if name.ends_with(".rs") && !name.contains("tests") && !name.contains("bench") && path.components().any(|c| c.as_os_str() == "src") {
                    sources.push(path);
                }
            }
        }
        sources.sort();
        let (mut astray, mut covered) = (Vec::new(), vec![0usize; named.len()]);
        for path in sources {
            let file = path.strip_prefix(&crates).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            for (_, function, line) in lines_of(&std::fs::read_to_string(&path).unwrap_or_default()) {
                let Some(maker) = makers.iter().find(|m| line.contains(*m)) else { continue };
                // Its own definition, and a stand-in server's answer in a test helper, are no maker.
                if line.trim_start().starts_with("pub fn ") || line.trim_start().starts_with("fn ") || line.trim_start().starts_with("pub(crate) fn ") {
                    continue;
                }
                match named.iter().position(|(f, n, words, _)| *f == file && *n == function && line.contains(words)) {
                    Some(k) => covered[k] += 1,
                    None => astray.push(format!("{file}\t{function}\t{}", maker.trim())),
                }
            }
        }
        assert!(astray.is_empty(), "a server resource made without a typed name (the hard rule of 3 December 2026): ask the person to choose one or type a name, then name it in tests/server-makers.txt with why:\n{}", astray.join("\n"));
        let unused: Vec<String> = named.iter().zip(&covered).filter(|(_, n)| **n == 0).map(|((f, n, w, at), _)| format!("server-makers.txt:{at}: {f} {n} {w}")).collect();
        assert!(unused.is_empty(), "named, found nowhere:\n{}", unused.join("\n"));
    }

    /// The door's names, and who may name them (file, function, name): the
    /// door's own chain, then the window's acts, then its start.
    const DOOR: [&str; 5] = ["write_organized", "remove_organized", "guard_organized", "may_organize", "open_organizer_door"];
    const DOOR_ALLOWED: [(&str, &str, &str); 6] = [
        ("sioul-core/src/vdir.rs", "organized", "guard_organized"),
        ("sioul-core/src/agenda.rs", "guard_organized", "may_organize"),
        ("sioul-app/src/organized.rs", "*", "write_organized"),
        ("sioul-app/src/organized.rs", "*", "remove_organized"),
        ("sioul-app/src/lib.rs", "run", "open_organizer_door"),
        // Its own definitions.
        ("", "", ""),
    ];
    /// The window's acts that write through the door (organized.rs), named by
    /// the agenda's own writers alone (pim.rs).
    const DOOR_ACTS: [&str; 8] = ["write", "put_back", "delete", "undelete", "replied", "adopt", "tidy_once", "leave_to_you"];
    /// Which of pim.rs's functions call which act (second review of the
    /// organizer's door, N10): the form's save, a drag and its Undo, a
    /// deletion and its Undo, a status and its Undo, one time left out and its
    /// Undo, a guest's answer read, your own invitation added, the window's
    /// start, and the guests a server did not deliver to taken over by the
    /// window's sending thread (the owner's word of 26 November 2026). A new
    /// caller in pim.rs (a watcher, a reader's thread) fails here too.
    const DOOR_ACT_CALLERS: [(&str, &str); 16] = [
        ("write_event_with", "write"),
        ("write_event_with", "put_back"),
        ("move_event", "put_back"),
        ("move_written", "write"),
        ("move_written", "put_back"),
        ("deleted_with_legs", "delete"),
        ("deleted_with_legs", "undelete"),
        ("undeleted_with_legs", "undelete"),
        ("status_written", "write"),
        ("organized_status", "put_back"),
        ("deleted_time", "write"),
        ("delete_event", "put_back"),
        ("invitation", "replied"),
        ("answer", "adopt"),
        ("tidy_meetings", "tidy_once"),
        ("guests_taken_over", "leave_to_you"),
    ];

    /// Where `word` stands in `line` as a whole name (no letter, digit or `_`
    /// beside it), each place.
    fn named_at(line: &str, word: &str) -> Vec<usize> {
        let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
        line.match_indices(word).map(|(at, _)| at).filter(|&at| !line[..at].chars().next_back().is_some_and(part) && !line[at + word.len()..].chars().next().is_some_and(part)).collect()
    }

    /// What reaches the organizer's door from where it may not, over sources
    /// given as (file under crates/, its text), tests aside (`lines_of`): each
    /// as "file: function: what". The door's names (`DOOR`) only as calls
    /// (`name(`) from where `DOOR_ALLOWED` says, never imported, aliased
    /// (`use … as`), taken as a function's value, nor written in a macro
    /// (`macro_rules!`, or a name pasted together, `[<…>]`), wherever it is;
    /// organized.rs's acts (`DOOR_ACTS`) called as `organized::act(` from
    /// pim.rs alone, the module never imported nor aliased. And whether the
    /// window's `run` opens the door.
    fn door_astray(sources: &[(String, String)]) -> (Vec<String>, bool) {
        let (mut astray, mut opened) = (Vec::new(), false);
        for (file, text) in sources {
            // The lines of each macro_rules! (to its closing brace at its indent).
            let mut macros: Vec<String> = Vec::new();
            let all: Vec<&str> = text.lines().collect();
            for (n, line) in all.iter().enumerate() {
                let code = line.trim_start();
                if code.starts_with("macro_rules!") || code.contains(" macro_rules!") {
                    let indent = &line[..line.len() - code.len()];
                    let closing = format!("{indent}}}");
                    let end = all.iter().skip(n + 1).position(|l| l.trim_end() == closing || l.trim_end() == format!("{closing};")).map_or(all.len(), |p| n + 2 + p);
                    macros.extend(all[n..end.min(all.len())].iter().map(|l| l.to_string()));
                }
            }
            for line in macros.iter().map(|l| l.split("//").next().unwrap_or_default()) {
                for word in DOOR.iter().filter(|w| !named_at(line, w).is_empty()) {
                    astray.push(format!("{file}: a macro: {word}"));
                }
            }
            for (_, function, line) in lines_of(text) {
                let line = line.split("//").next().unwrap_or_default();
                let is_use = ["use ", "pub use ", "pub(crate) use ", "pub(super) use "].iter().any(|u| line.trim_start().starts_with(u));
                // A name pasted together (the paste crate's `[<…>]`): never near the door.
                if line.contains("[<") && line.contains("organize") {
                    astray.push(format!("{file}: {function}: a pasted name"));
                }
                for word in DOOR {
                    for at in named_at(line, word) {
                        let rest = &line[at + word.len()..];
                        let defined = line[..at].trim_end().ends_with("fn");
                        if defined && !is_use {
                            continue;
                        }
                        let call = rest.starts_with('(') && !is_use;
                        let allowed = DOOR_ALLOWED.iter().any(|(f, n, w)| !f.is_empty() && *f == file && (*n == "*" || *n == function) && *w == word);
                        if !call || !allowed {
                            astray.push(format!("{file}: {function}: {word}{}", if call { "(" } else { " (not a call)" }));
                        }
                        opened |= call && allowed && word == "open_organizer_door";
                    }
                }
                // organized.rs, named as a module: its acts called from pim.rs alone; never imported or aliased.
                if file == "sioul-app/src/organized.rs" {
                    continue;
                }
                for at in named_at(line, "organized") {
                    let rest = &line[at + "organized".len()..];
                    let module = rest.starts_with("::") || (is_use && !line[..at].trim_end().ends_with("mod"));
                    if !module {
                        continue;
                    }
                    if is_use {
                        astray.push(format!("{file}: {function}: use …organized"));
                        continue;
                    }
                    let item: String = rest.trim_start_matches("::").chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                    if item.is_empty() {
                        astray.push(format!("{file}: {function}: organized::{}", rest.trim_start_matches("::").chars().next().unwrap_or(' ')));
                        continue;
                    }
                    if !DOOR_ACTS.contains(&item.as_str()) {
                        continue;
                    }
                    let call = rest.trim_start_matches("::")[item.len()..].starts_with('(');
                    if file != "sioul-app/src/pim.rs" || !call || !DOOR_ACT_CALLERS.contains(&(function.as_str(), item.as_str())) {
                        astray.push(format!("{file}: {function}: organized::{item}{}", if call { "(" } else { " (not a call)" }));
                    }
                }
            }
        }
        (astray, opened)
    }

    /// Over the programs' sources, tests aside: the organizer's door
    /// (`vdir::write_organized`, `remove_organized`, their rule
    /// `guard_organized` and `may_organize`) is called by its own definitions
    /// and by the window's acts alone (sioul-app's organized.rs), and opened
    /// (`open_organizer_door`) by the window's `run` alone: never by `sioul`
    /// or `sioul mcp` (sioul-cli: the command line, agents), never by the sync
    /// (sioul-sync), never elsewhere in the core; and organized.rs's acts are
    /// called by the agenda's own writers (pim.rs) alone, never by the
    /// window's agents' Undo or its sync. Matched by name, not by call: an
    /// alias, an import, a function's value or a macro naming it fails here
    /// too (`door_astray`; review of 1e8551e). A new caller fails here, named
    /// with its file and function.
    /// The files of `sources` (file under crates/, its text) that are test
    /// modules: those another declares under `#[cfg(test)]` (`mod tests;`,
    /// its `#[path = "…"]` when it says one). Only those are left out of the
    /// door's source test, never a file for its name alone (second review of
    /// the organizer's door, N10).
    fn test_modules(sources: &[(String, String)]) -> Vec<String> {
        let mut out = Vec::new();
        for (file, text) in sources {
            let folder = file.rsplit_once('/').map_or("", |(dir, _)| dir);
            let stem = file.rsplit('/').next().unwrap_or(file).trim_end_matches(".rs");
            let all: Vec<&str> = text.lines().collect();
            for (n, line) in all.iter().enumerate() {
                if !line.trim_start().starts_with("#[cfg(test)]") {
                    continue;
                }
                let (mut at, mut path) = (n + 1, None);
                while let Some(attribute) = all.get(at).map(|l| l.trim()).filter(|l| l.starts_with("#[")) {
                    if let Some(given) = attribute.strip_prefix("#[path = \"").and_then(|rest| rest.split('"').next()) {
                        path = Some(given.to_string());
                    }
                    at += 1;
                }
                let Some(module) = all.get(at).map(|l| l.trim()).and_then(|l| ["pub(crate) mod ", "pub mod ", "mod "].iter().find_map(|p| l.strip_prefix(p))).and_then(|l| l.strip_suffix(';')) else { continue };
                // A module of lib.rs, main.rs or mod.rs is beside it; another file's, in its folder.
                let beside = ["lib", "main", "mod"].contains(&stem);
                let base = if beside { folder.to_string() } else { format!("{folder}/{stem}") };
                match path {
                    Some(given) => out.push(format!("{folder}/{given}")),
                    None => {
                        out.push(format!("{base}/{module}.rs"));
                        out.push(format!("{base}/{module}/mod.rs"));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn the_organizers_door_is_the_persons_alone() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut paths = Vec::new();
        let mut stack = vec![crates.clone()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() && name != "target" {
                    stack.push(path);
                } else if name.ends_with(".rs") && path.components().any(|c| c.as_os_str() == "src") {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        let all: Vec<(String, String)> = paths.iter().map(|path| (path.strip_prefix(&crates).unwrap_or(path).to_string_lossy().replace('\\', "/"), std::fs::read_to_string(path).unwrap_or_default())).collect();
        let tests = test_modules(&all);
        assert!(tests.iter().any(|t| t == "sioul-core/src/ahead_tests.rs") && tests.iter().any(|t| t == "sioul-cli/src/mcp/tests.rs"), "test modules found by their declaration: {tests:?}");
        let sources: Vec<(String, String)> = all.into_iter().filter(|(file, _)| !tests.contains(file)).collect();
        assert!(sources.iter().any(|(f, _)| f == "sioul-core/src/agentwrites.rs"), "a file named for no test is read");
        assert!(sources.iter().any(|(f, _)| f == "sioul-app/src/organized.rs"), "the sources read");
        let (astray, opened) = door_astray(&sources);
        assert!(astray.is_empty(), "the organizer's door is the window's own acts alone, never an agent's, the command line's nor the sync's:\n{}", astray.join("\n"));
        assert!(opened, "the window opens the door (sioul-app's `run`)");
    }

    /// The door's source test against what would slip past a test of calls
    /// alone (review of 1e8551e): an alias planted in a fixture (`use … as`),
    /// an import, the door taken as a function's value, a macro that names
    /// it, a name pasted together, organized.rs's acts imported or aliased
    /// or called from elsewhere; and the calls it allows.
    #[test]
    fn the_door_s_source_test_finds_aliases_and_macros() {
        let planted = |file: &str, text: &str| door_astray(&[(file.to_string(), text.to_string())]).0;
        let caught = [
            ("sioul-app/src/backend.rs", "use sioul_core::vdir::write_organized as w;\nfn sneak(p: &Path, t: &str) {\n    let _ = w(p, t);\n}\n"),
            ("sioul-app/src/organized.rs", "pub(crate) use sioul_core::vdir::remove_organized as gone;\n"),
            ("sioul-app/src/organized.rs", "use sioul_core::vdir::{\n    self,\n    write_organized as w,\n};\n"),
            ("sioul-cli/src/mcp/items.rs", "macro_rules! m {\n    ($p:expr) => {\n        sioul_core::vdir::remove_organized($p)\n    };\n}\n"),
            ("sioul-app/src/organized.rs", "macro_rules! m {\n    ($p:expr, $t:expr) => {\n        vdir::write_organized($p, $t)\n    };\n}\n"),
            ("sioul-sync/src/dav.rs", "fn f(p: &Path, t: &str) {\n    let door = sioul_core::vdir::write_organized;\n    let _ = door(p, t);\n}\n"),
            ("sioul-app/src/organized.rs", "fn f() {\n    let door = vdir::write_organized;\n}\n"),
            ("sioul-app/src/backend.rs", "fn f() {\n    paste::paste! { let _ = vdir::[<write_ organized>](p, t); }\n}\n"),
            ("sioul-cli/src/tasks.rs", "fn f(p: &Path, t: &str) {\n    let _ = sioul_core::vdir::write_organized(p, t);\n}\n"),
            ("sioul-app/src/backend.rs", "use crate::organized::{write as w};\n"),
            ("sioul-app/src/backend.rs", "use crate::organized as o;\nfn f() {\n    let _ = o::write(&plan);\n}\n"),
            ("sioul-app/src/share.rs", "fn f() {\n    let _ = crate::organized::put_back(&written);\n}\n"),
            ("sioul-app/src/pim.rs", "fn f() {\n    let undo = crate::organized::undelete;\n}\n"),
            ("sioul-app/src/pim.rs", "use crate::organized::*;\n"),
            ("sioul-app/src/pim.rs", "fn watch_calendars() {\n    let _ = crate::organized::write(&plan);\n}\n"),
            ("sioul-app/src/pim.rs", "fn answer() {\n    let _ = crate::organized::delete(&path);\n}\n"),
            ("sioul-app/src/lib.rs", "fn elsewhere() {\n    sioul_core::agenda::open_organizer_door();\n}\n"),
        ];
        for (file, text) in caught {
            assert!(!planted(file, text).is_empty(), "caught: {file}:\n{text}");
        }
        let allowed = [
            ("sioul-app/src/organized.rs", "fn w(p: &Path, t: &str) -> Result<(), String> {\n    vdir::write_organized(p, t)?;\n    vdir::remove_organized(p)\n}\n"),
            ("sioul-app/src/pim.rs", "fn write_event_with() {\n    let _ = crate::organized::write(&plan);\n    let _ = crate::organized::plan(&p, None, t, None, &c);\n}\n"),
            ("sioul-core/src/vdir.rs", "pub fn write_organized(path: &Path, text: &str) -> Result<(), String> {\n    organized(path, Some(text))?;\n    store_item(path, text)\n}\n"),
            ("sioul-app/src/lib.rs", "mod organized;\npub fn run() -> i32 {\n    sioul_core::agenda::open_organizer_door();\n    0\n}\n"),
        ];
        for (file, text) in allowed {
            assert_eq!(planted(file, text), Vec::<String>::new(), "allowed: {file}:\n{text}");
        }
        assert!(door_astray(&[(allowed[3].0.to_string(), allowed[3].1.to_string())]).1, "opened by run");
        // Test modules by their declaration alone, never by their name (N10).
        let declared = test_modules(&[
            ("sioul-core/src/ahead.rs".to_string(), "#[cfg(test)]\n#[path = \"ahead_tests.rs\"]\nmod tests;\n".to_string()),
            ("sioul-cli/src/mcp.rs".to_string(), "#[cfg(test)]\npub(crate) mod tests;\n".to_string()),
            ("sioul-app/src/lib.rs".to_string(), "mod contests;\n#[cfg(test)]\nmod tests {\n}\n".to_string()),
        ]);
        assert!(declared.contains(&"sioul-core/src/ahead_tests.rs".to_string()) && declared.contains(&"sioul-cli/src/mcp/tests.rs".to_string()), "{declared:?}");
        assert!(!declared.iter().any(|d| d.contains("contests")), "a file named so is read: {declared:?}");
    }

    /// "You" is the configuration's addresses and every address a calendar
    /// server of yours says it schedules for (its `calendar-user-address-set`,
    /// kept in its account's scheduling.toml): a meeting organized from the
    /// second is yours too, never stored as it came, whose server would
    /// invite every guest from you (the second review's N5).
    #[test]
    fn you_are_every_address_your_servers_know_you_by() {
        crate::config::stand_ins_only();
        let id = format!("n5-{}", std::process::id());
        let dir = crate::config::data_dir().join(&id);
        std::fs::create_dir_all(&dir).unwrap();
        let config_path = dir.join("config.toml");
        std::fs::write(&config_path, format!("[[account]]\nid = \"{id}\"\nkind = \"imap\"\naddress = \"Camille@example.org\"\nhost = \"imap.example.org\"\n")).unwrap();
        let config = crate::config::Config::load(&config_path).unwrap();
        assert_eq!(addresses_of(&config), ["camille@example.org"]);
        let state = scheduling_path(&id);
        std::fs::create_dir_all(state.parent().unwrap()).unwrap();
        std::fs::write(&state, "auto = true\naddresses = [\"camille@cloud.example\", \"camille@example.org\"]\nchecked = 4102444800\n").unwrap();
        let own = addresses_of(&config);
        assert_eq!(own, ["camille@example.org", "camille@cloud.example"], "each once");
        let theirs = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:n5-1\r\nDTSTART:20991110T090000Z\r\nSUMMARY:Board\r\nORGANIZER:mailto:camille@cloud.example\r\nATTENDEE:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert!(scheduled_for_you(theirs, &own) && organized_meeting(theirs, &own), "organized from the server's address: yours");
        assert_eq!(may_change("", false, &own, Change::Write(theirs)), Err(Refusal::Organizes), "never written by the ordinary doors");
        let _ = std::fs::remove_dir_all(state.parent().unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The organizer's door (decision 7 of the event card, 5 November 2026):
    /// shut in a program that did not open it; open, it writes and takes
    /// out a meeting you organize, its guests added and taken out, and refuses
    /// a meeting someone else organizes, a change of its organizer to someone
    /// else, and a calendar you only read. Every other door still refuses any
    /// meeting with others, yours too, and now refuses guests written into an
    /// event, or a new event with guests; the sync's put-back (`may_change`
    /// on the server's copy) and an agent's Undo (`Said::put_back`) refuse it too.
    #[test]
    fn the_organizers_door_lets_your_own_meetings_alone() {
        crate::config::stand_ins_only();
        own_addresses_here(Some(&["me@example.org"]));
        let own = vec!["me@example.org".to_string()];
        let alone = review("ORGANIZER:mailto:me@example.org\r\n");
        let invited = review("ORGANIZER;CN=Me:mailto:me@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:anne@example.net\r\n");
        let theirs = review("ORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\nATTENDEE:mailto:anne@example.net\r\n");
        let handed = invited.replace("ORGANIZER;CN=Me:mailto:me@example.org", "ORGANIZER:mailto:boss@example.org");
        let no_organizer = review("ATTENDEE:mailto:anne@example.net\r\n");
        // The rule alone.
        assert!(organized_by_you(&invited, &own) && organized_by_you(&alone, &own) && organized_meeting(&invited, &own));
        assert!(!organized_by_you(&theirs, &own) && !organized_by_you(&no_organizer, &own) && !organized_by_you("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n", &own));
        assert_eq!(may_organize(Some(&alone), Some(&invited), false, &own), Ok(()), "guests added to your own event");
        assert_eq!(may_organize(Some(&invited), Some(&alone), false, &own), Ok(()), "every guest taken out");
        assert_eq!(may_organize(None, Some(&invited), false, &own), Ok(()), "a new meeting you organize");
        assert_eq!(may_organize(Some(&invited), None, false, &own), Ok(()), "your meeting taken out");
        assert_eq!(may_organize(Some(&theirs), Some(&theirs.replace("Review", "Mine now")), false, &own), Err(Refusal::WithOthers), "someone else's meeting");
        assert_eq!(may_organize(Some(&theirs), None, false, &own), Err(Refusal::WithOthers));
        assert_eq!(may_organize(Some(&invited), Some(&handed), false, &own), Err(Refusal::WithOthers), "never handed to another organizer");
        assert_eq!(may_organize(Some(&alone), Some(&no_organizer), false, &own), Err(Refusal::WithOthers), "guests with no organizer");
        assert_eq!(may_organize(Some(&invited), Some(&invited), true, &own), Err(Refusal::ReadOnly));
        assert_eq!(may_organize(Some(&invited), Some(&invited), false, &[]), Err(Refusal::WithOthers), "none of your addresses known");
        assert_eq!(may_organize(None, None, false, &own), Err(Refusal::WithOthers));
        // The sync's put-back of a merge asks `may_change` of the server's copy: refused for yours too.
        assert_eq!(may_change(&invited, false, &own, Change::Write(&invited.replace("Review", "Review, ticked"))), Err(Refusal::WithOthers));
        assert_eq!(may_change(&alone, false, &own, Change::Write(&invited)), Err(Refusal::Organizes), "guests written by another writer");
        // The doors.
        let account = "guard-organizer";
        for (id, name) in [("mine", "Mine"), ("read", "Read only")] {
            vdir::prepare(Kind::Calendars, account, id, name, None).unwrap();
        }
        let state = vdir::state_path(account, Kind::Calendars, "read");
        let mut read_only = vdir::State::load(&state);
        read_only.read_only = true;
        read_only.save(&state).unwrap();
        let dir = |id: &str| Kind::Calendars.root().join(account).join(id);
        let at = dir("mine").join("review.ics");
        vdir::write_item(&at, &alone).unwrap();
        // Closed (as in `sioul`, `sioul mcp` and every program but the window): refused, whatever it asks.
        open_organizer_door_here(false);
        assert!(vdir::write_organized(&at, &invited).is_err(), "the door closed");
        assert!(vdir::remove_organized(&at).is_err());
        assert_eq!(std::fs::read_to_string(&at).unwrap(), alone);
        // The other doors: no guests written in, no new event with guests.
        assert!(vdir::write_item(&at, &invited).is_err(), "guests written by the ordinary door");
        assert!(vdir::write_item(&dir("mine").join("new.ics"), &invited.replace("UID:review-1", "UID:new-1")).is_err(), "a new event with guests");
        assert!(crate::composed::Change { written: vec![(at.clone(), invited.clone())], ..Default::default() }.write().is_err());
        // Open (the window): yours alone.
        open_organizer_door_here(true);
        assert!(vdir::write_organized(&at, &invited).is_ok(), "guests added");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), invited);
        let moved = invited.replace("DTSTART:20261028T090000Z", "DTSTART:20261028T100000Z");
        assert!(vdir::write_item(&at, &moved).is_err(), "your meeting: never through the ordinary door");
        assert!(vdir::remove_item(&at).is_err() && vdir::move_item(&at, &dir("read").join("review.ics")).is_err());
        let undo = crate::agentwrites::Said { at: 0, line: String::new(), files: vec![crate::agentwrites::FileChange { path: at.clone(), before: Some(alone.clone()), after: Some(invited.clone()) }] };
        assert!(!undo.put_back(), "an agent's Undo: refused for a meeting");
        assert!(vdir::write_organized(&at, &moved).is_ok(), "moved through the door");
        assert!(vdir::write_organized(&at, &handed).is_err(), "never to another organizer");
        assert!(vdir::write_organized(&dir("read").join("new.ics"), &invited).is_err(), "never into a calendar you only read");
        let other = dir("mine").join("theirs.ics");
        vdir::store_item(&other, &theirs).unwrap();
        assert!(vdir::write_organized(&other, &theirs.replace("SUMMARY:Review", "SUMMARY:Mine")).is_err(), "someone else's meeting");
        assert!(vdir::remove_organized(&other).is_err());
        assert!(vdir::write_organized(&Kind::Contacts.root().join(account).join("x.vcf"), &invited).is_err(), "no file of a calendar");
        assert!(vdir::write_organized(&at, &alone).is_ok(), "every guest taken out");
        assert!(vdir::write_item(&at, &alone.replace("Review", "Review, alone")).is_ok(), "no meeting now: the ordinary door again");
        vdir::write_organized(&at, &invited).unwrap();
        assert!(vdir::remove_organized(&at).is_ok() && !at.exists(), "your meeting taken out");
        open_organizer_door_here(false);
        own_addresses_here(None);
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
    }

    /// Your weekly meeting, as your calendar holds it: the series, your own
    /// line of it (the time kept before it), your answer.
    const SERIES: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly-1\r\nSEQUENCE:2\r\nDTSTART:20261104T090000Z\r\nDTEND:20261104T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=ACCEPTED:mailto:me@example.org\r\nX-SIOUL-BEFORE:20\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    /// One time of a series moved by its organizer, as an invitation carries it.
    fn one_time(method: &str, sequence: u32, extra: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:{method}\r\nBEGIN:VEVENT\r\nUID:weekly-1\r\nSEQUENCE:{sequence}\r\nRECURRENCE-ID:20261111T090000Z\r\nDTSTART:20261111T140000Z\r\nDTEND:20261111T150000Z\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n")
    }

    /// The third review of the organizer's door, R7: someone else's meeting
    /// whose updated file is opened again, which says you have not answered,
    /// keeps your own answers as the copy said them, time by time: the series
    /// accepted, one time declined; a time the copy names you nowhere, as the
    /// update says.
    #[test]
    fn an_updated_file_keeps_your_answers_time_by_time() {
        let own = vec!["me@example.org".to_string()];
        let copy = SERIES.replace("END:VEVENT\r\nEND:VCALENDAR", "END:VEVENT\r\nBEGIN:VEVENT\r\nUID:weekly-1\r\nSEQUENCE:2\r\nRECURRENCE-ID:20261111T090000Z\r\nDTSTART:20261111T090000Z\r\nDTEND:20261111T100000Z\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=DECLINED:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR");
        let newer = copy.replace("SEQUENCE:2", "SEQUENCE:3").replace("SUMMARY:Review", "SUMMARY:Review, room 4").replace("PARTSTAT=ACCEPTED", "PARTSTAT=NEEDS-ACTION;RSVP=TRUE").replace("PARTSTAT=DECLINED", "PARTSTAT=NEEDS-ACTION;RSVP=TRUE");
        let kept = with_own_answers(&copy, &newer, &own);
        let events = cut(&kept).events;
        assert!(events[0].iter().any(|l| l == "ATTENDEE;PARTSTAT=ACCEPTED:mailto:me@example.org") && events[1].iter().any(|l| l == "ATTENDEE;PARTSTAT=DECLINED:mailto:me@example.org"), "{kept}");
        assert!(kept.contains("Review\\, room 4") || kept.contains("Review, room 4"), "the update's own words: {kept}");
        assert_eq!(with_own_answers(&copy, &copy, &own), copy, "nothing to keep: the same text");
        let elsewhere = copy.replace("me@example.org", "you@example.org");
        assert_eq!(with_own_answers(&elsewhere, &newer, &own), newer, "the copy names you nowhere: as the update says");
    }

    /// M7, M8 and M9 of the check of 1b6795e: an older message is judged by
    /// the organizer's SEQUENCE, then by when it was made (its DTSTAMP, kept
    /// beside, `ORGANIZER_DTSTAMP`), against every time the copy holds: the
    /// series' first invitation accepted after an update of one time leaves
    /// that time as it is, your answer alone written; of two messages of one
    /// SEQUENCE (an organizer that never raises it), the earlier tapped last
    /// writes no times; a copy a server put in your calendar (no kept line)
    /// takes a message below its SEQUENCE only when made after its
    /// LAST-MODIFIED, else your answer alone.
    #[test]
    fn an_older_invitation_writes_your_answer_alone() {
        let me = "me@example.org";
        let invite = |sequence: u32, stamp: &str, extra: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:weekly-1\r\nSEQUENCE:{sequence}\r\nDTSTAMP:{stamp}\r\nDTSTART:20261104T090000Z\r\nDTEND:20261104T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let written = |answered: Answered| match answered {
            Answered::Written(text) | Answered::Older(Some(text)) => text,
            other => panic!("written: {other:?}"),
        };
        // The series at SEQUENCE:2, answered Maybe; then one time moved (SEQUENCE:3), accepted.
        let copy = stored_answered(&invite(2, "20261101T080000Z", ""), me, "TENTATIVE");
        assert!(copy.contains("X-SIOUL-SEQUENCE:2") && copy.contains("X-SIOUL-DTSTAMP:"), "{copy}");
        let moved = one_time("REQUEST", 3, "DTSTAMP:20261105T080000Z\r\n");
        let copy = written(answered_into(&copy, &moved, me, "ACCEPTED", &[]));
        // The first invitation accepted now: older than the time moved; that time stays, your answer alone written.
        let answered = answered_into(&copy, &invite(2, "20261101T080000Z", ""), me, "ACCEPTED", &[]);
        let Answered::Older(Some(text)) = answered else { panic!("older, your answer alone: {answered:?}") };
        assert!(text.contains("DTSTART:20261111T140000Z"), "the 11 November change kept: {text}");
        assert_eq!(cut(&text).events.len(), 2);
        assert!(cut(&text).events.iter().all(|e| e.join("\n").contains("PARTSTAT=ACCEPTED")), "your answer in every time: {text}");
        // An organizer that never raises SEQUENCE: the later message kept, the earlier tapped last writes no times.
        let first = invite(0, "20261101T080000Z", "");
        let later = invite(0, "20261102T080000Z", "").replace("DTSTART:20261104T090000Z", "DTSTART:20261104T100000Z");
        let copy = stored_answered(&later, me, "ACCEPTED");
        let answered = answered_into(&copy, &first, me, "ACCEPTED", &[]);
        assert_eq!(answered, Answered::Older(None), "older by when it was made: {answered:?}");
        // A copy Google put in your calendar (no kept line), moved to 10:00 at SEQUENCE:1.
        let server = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly-1\r\nSEQUENCE:1\r\nLAST-MODIFIED:20261103T080000Z\r\nDTSTART:20261104T100000Z\r\nDTEND:20261104T110000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let text = written(answered_into(server, &invite(0, "20261101T080000Z", ""), me, "ACCEPTED", &[]));
        assert!(text.contains("DTSTART:20261104T100000Z") && text.contains("PARTSTAT=ACCEPTED"), "made before the copy changed: its times kept, your answer: {text}");
        let text = written(answered_into(server, &invite(0, "20261104T080000Z", "").replace("SUMMARY:Review", "SUMMARY:Review, moved"), me, "ACCEPTED", &[]));
        assert!(text.contains("Review\\, moved") || text.contains("Review, moved"), "made after: written: {text}");
    }

    /// Can-wait 4 of the review of 36002ea: accepting the update of one time
    /// of a series writes that time alone beside the series, your answer in it,
    /// the series as it was (its rule, your own line); the answer to it can be
    /// made before anything is written. Its check (must-fix 6 and 7, lows 7,
    /// 8 and 30): an update is compared with the organizer's SEQUENCE Sioul
    /// keeps (`ORGANIZER_SEQUENCE`), never with one an older Sioul raised; the
    /// series replaces every time of the copy; times are matched by instant;
    /// only the copy's organizer updates it, never for your own meeting.
    #[test]
    fn an_answer_to_one_time_writes_that_time_alone() {
        let me = "me@example.org";
        let written = |answered: Answered| match answered {
            Answered::Written(text) => text,
            other => panic!("written: {other:?}"),
        };
        let answered = written(answered_into(SERIES, &one_time("REQUEST", 3, ""), me, "TENTATIVE", &[]));
        let cut_of = cut(&answered);
        assert_eq!(cut_of.events.len(), 2, "{answered}");
        assert_eq!(cut_of.events[0], cut(SERIES).events[0], "the series as it was");
        let time = cut_of.events[1].join("\n");
        assert!(time.contains("RECURRENCE-ID:20261111T090000Z") && time.contains("DTSTART:20261111T140000Z") && time.contains("PARTSTAT=TENTATIVE") && time.contains("X-SIOUL-SEQUENCE:3"), "{time}");
        assert!(!answered.contains("METHOD:"), "stored without its METHOD");
        // The same time answered again: replaced in place, never twice; named in its zone, the same instant too.
        let again = written(answered_into(&answered, &one_time("REQUEST", 3, ""), me, "ACCEPTED", &[]));
        assert_eq!(cut(&again).events.len(), 2);
        assert!(cut(&again).events[1].join("\n").contains("PARTSTAT=ACCEPTED"));
        let zoned = one_time("REQUEST", 3, "").replace("RECURRENCE-ID:20261111T090000Z", "RECURRENCE-ID;TZID=Europe/Paris:20261111T100000");
        assert_eq!(cut(&written(answered_into(&answered, &zoned, me, "ACCEPTED", &[]))).events.len(), 2, "one instant, one time");
        assert_eq!(answered_into(&again, &one_time("REQUEST", 3, ""), me, "ACCEPTED", &[]), Answered::Same);
        // Against the organizer's SEQUENCE kept: an older update of the series writes nothing.
        let kept = stored(&SERIES.replace("VERSION:2.0", "VERSION:2.0\r\nMETHOD:REQUEST"));
        assert!(kept.contains("X-SIOUL-SEQUENCE:2"), "{kept}");
        let older = SERIES.replace("SEQUENCE:2", "SEQUENCE:1").replace("SUMMARY:Review", "SUMMARY:Old review").replace("VERSION:2.0", "VERSION:2.0\r\nMETHOD:REQUEST");
        assert_eq!(answered_into(&kept, &older, me, "ACCEPTED", &[]), Answered::Older(None), "said so already: nothing to write");
        // A copy an older Sioul raised (SEQUENCE:4 by your own lines' saves), none kept: the organizer's update written (must-fix 6).
        let raised = SERIES.replace("SEQUENCE:2", "SEQUENCE:4");
        let moved = SERIES.replace("SEQUENCE:2", "SEQUENCE:3").replace("DTSTART:20261104T090000Z", "DTSTART:20261104T100000Z").replace("X-SIOUL-BEFORE:20\r\n", "");
        let renewed = written(answered_into(&raised, &moved, me, "ACCEPTED", &[]));
        assert!(renewed.contains("DTSTART:20261104T100000Z") && renewed.contains("X-SIOUL-BEFORE:20") && renewed.contains("X-SIOUL-SEQUENCE:3"), "{renewed}");
        // The series anew: every time of the copy replaced, the one it no longer carries gone (must-fix 7).
        let newer = SERIES.replace("SEQUENCE:2", "SEQUENCE:4").replace("SUMMARY:Review", "SUMMARY:Review, new room").replace("X-SIOUL-BEFORE:20\r\n", "");
        let renewed = written(answered_into(&answered, &newer, me, "ACCEPTED", &[]));
        assert_eq!(cut(&renewed).events.len(), 1, "the time it dropped, gone: {renewed}");
        assert!(renewed.contains("SUMMARY:Review\\, new room") || renewed.contains("SUMMARY:Review, new room"), "{renewed}");
        assert!(renewed.contains("X-SIOUL-BEFORE:20"), "your own line kept: {renewed}");
        // Only from its organizer, never for your own meeting.
        let other = one_time("REQUEST", 5, "").replace("ORGANIZER:mailto:boss@example.org", "ORGANIZER:mailto:paul@example.org");
        assert_eq!(answered_into(SERIES, &other, me, "ACCEPTED", &[]), Answered::Refused);
        assert_eq!(answered_into(SERIES, &one_time("REQUEST", 5, ""), me, "ACCEPTED", &["boss@example.org".to_string()]), Answered::Refused);
        // The answer to one time alone is made, its RECURRENCE-ID in it.
        let reply = reply(&one_time("REQUEST", 3, ""), me, "ACCEPTED").expect("an answer to one time");
        assert!(reply.contains("RECURRENCE-ID:20261111T090000Z") && reply.contains("PARTSTAT=ACCEPTED") && reply.contains("METHOD:REPLY"), "{reply}");
    }

    /// Can-wait 5 of the review of 36002ea: a cancellation of one time of a
    /// series leaves that time out alone; of the series, the copy goes; never
    /// from a guest, nor for a meeting you organize.
    #[test]
    fn a_cancellation_takes_out_what_its_organizer_cancels_alone() {
        let own = vec!["me@example.org".to_string()];
        let Cancellation::Changed(left) = cancellation(SERIES, &one_time("CANCEL", 3, "STATUS:CANCELLED\r\n"), &own) else { panic!("one time left out") };
        assert!(left.contains("EXDATE:20261111T090000Z") && left.contains("RRULE:FREQ=WEEKLY") && left.contains("X-SIOUL-BEFORE:20"), "{left}");
        // Cancelled again (a second Remove, another device): never a second EXDATE (the check's low 28).
        let Cancellation::Changed(twice) = cancellation(&left, &one_time("CANCEL", 3, "STATUS:CANCELLED\r\n"), &own) else { panic!("left out once") };
        assert_eq!(twice.matches("EXDATE").count(), 1, "{twice}");
        // A zone quoted, its colons inside: kept whole (low 29).
        let quoted = one_time("CANCEL", 3, "STATUS:CANCELLED\r\n").replace("RECURRENCE-ID:20261111T090000Z", "RECURRENCE-ID;TZID=\"(UTC+01:00) Amsterdam, Berlin\":20261111T100000");
        let Cancellation::Changed(zoned) = cancellation(SERIES, &quoted, &own) else { panic!("one time left out") };
        assert!(zoned.contains("EXDATE;TZID=\"(UTC+01:00) Amsterdam, Berlin\":20261111T100000"), "{zoned}");
        // That time changed in your copy already: its STATUS cancelled there.
        let Answered::Written(with_time) = answered_into(SERIES, &one_time("REQUEST", 3, ""), "me@example.org", "ACCEPTED", &[]) else { panic!("one time written") };
        let Cancellation::Changed(left) = cancellation(&with_time, &one_time("CANCEL", 4, ""), &own) else { panic!("one time cancelled") };
        assert!(cut(&left).events[1].iter().any(|l| l == "STATUS:CANCELLED") && cut(&left).events[0] == cut(SERIES).events[0], "{left}");
        // The series cancelled by its organizer: the copy goes.
        let whole = SERIES.replace("VERSION:2.0", "VERSION:2.0\r\nMETHOD:CANCEL");
        assert_eq!(cancellation(SERIES, &whole, &own), Cancellation::Whole);
        // From a guest of the meeting, or for a meeting you organize: refused.
        let by_guest = whole.replace("ORGANIZER:mailto:boss@example.org", "ORGANIZER:mailto:paul@example.org");
        assert_eq!(cancellation(SERIES, &by_guest, &own), Cancellation::Refused);
        let organized = SERIES.replace("ORGANIZER:mailto:boss@example.org", "ORGANIZER:mailto:me@example.org");
        assert_eq!(cancellation(&organized, &whole.replace("boss@example.org", "me@example.org"), &own), Cancellation::Refused);
    }

    /// Can-wait 13 and low 26 of the review of 36002ea: the guard takes an
    /// event written in any case, follows a calendar's read-only mark as its
    /// state changes (kept between writes otherwise), and an event's guests
    /// are counted as the rule reads them, never an email alarm's recipient.
    #[test]
    fn the_guard_reads_what_it_needs_in_any_case() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let account = "guard-reads";
        // What an earlier run on these folders left (the calendar's read-only mark) taken away first.
        let forget = || {
            let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
            let _ = std::fs::remove_dir_all(crate::config::state_dir().join("dav").join(account));
        };
        forget();
        vdir::prepare(Kind::Calendars, account, "cal", "Cal", None).unwrap();
        let dir = Kind::Calendars.root().join(account).join("cal");
        let meeting = dir.join("meeting.ics");
        std::fs::write(&meeting, "Begin:VCalendar\r\nBegin:VEvent\r\nUID:m-1\r\nDTSTART:20991023T090000Z\r\nOrganizer:mailto:boss@example.org\r\nAttendee:mailto:jane@example.org\r\nEnd:VEvent\r\nEnd:VCalendar\r\n").unwrap();
        assert_eq!(guard(&meeting, Change::Delete), Err(Refusal::WithOthers), "a meeting in another case");
        let own = dir.join("own.ics");
        std::fs::write(&own, "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:o-1\r\nDTSTART:20991023T090000Z\r\nSUMMARY:Own\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let task = dir.join("task.ics");
        std::fs::write(&task, "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t-1\r\nSUMMARY:Task\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        assert_eq!(guard(&own, Change::Delete), Ok(()));
        let state = vdir::state_path(account, Kind::Calendars, "cal");
        for read_only in [true, false, true] {
            let mut marked = vdir::State::load(&state);
            marked.read_only = read_only;
            marked.save(&state).unwrap();
            assert_eq!(guard(&own, Change::Delete).is_err(), read_only, "its mark read again once its state changed");
        }
        // A task in a calendar you only read stays as it is too (several agendas, 4 November 2026); in one you write, nothing asked.
        let done = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t-1\r\nSUMMARY:Done\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        assert_eq!(guard(&task, Change::Write(done)), Err(Refusal::ReadOnly), "a task of a calendar you only read");
        let mut marked = vdir::State::load(&state);
        marked.read_only = false;
        marked.save(&state).unwrap();
        assert_eq!(guard(&task, Change::Write(done)), Ok(()), "a task: nothing asked");
        marked.read_only = true;
        marked.save(&state).unwrap();
        assert_eq!(guard(&dir.join("new.ics"), Change::Write("begin:vevent\r\nend:vevent\r\n")), Err(Refusal::ReadOnly), "a new event in any case");
        let series = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:g\r\nATTENDEE:mailto:Jane@example.org\r\nBEGIN:VALARM\r\nACTION:EMAIL\r\nATTENDEE:mailto:me@example.org\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:g\r\nRECURRENCE-ID:20991030T090000Z\r\nATTENDEE:mailto:jane@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(guests(series), 1, "one guest, named in two times of it");
        assert_eq!(guests("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nBEGIN:VALARM\r\nACTION:EMAIL\r\nATTENDEE:mailto:me@example.org\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"), 0, "an email alarm's recipient");
        forget();
    }

    #[test]
    fn edits_keep_alarms_overrides_and_unknown_lines() {
        let edit = EventEdit { title: "Yoga, new room".into(), location: "Gymnase".into(), start: "2026-01-05T18:30".into(), end: "2026-01-05T20:00".into(), repeat: "weekly".into(), ..EventEdit::default() };
        let text = apply(WEEKLY, &edit, &paris()).unwrap();
        assert!(text.contains("SUMMARY:Yoga\\, new room") && text.contains("LOCATION:Gymnase") && text.contains("SEQUENCE:1"), "{text}");
        assert!(text.contains("X-APP-THING:keep") && text.contains("TRIGGER:-PT15M") && text.contains("SUMMARY:Yoga (later)"), "{text}");
        // New times, the same rule: it was still "weekly".
        assert!(text.contains("DTSTART;TZID=Europe/Paris:20260105T183000") && text.contains("RRULE:FREQ=WEEKLY;BYDAY=MO"), "{text}");
        assert!(text.contains("EXDATE;TZID=Europe/Paris:20261012T180000"), "{text}");
        assert!(parse(&text).is_some());
        let skipped = skip_occurrence(WEEKLY, at("2026-10-05T18:00")).unwrap();
        assert!(skipped.contains("EXDATE;TZID=Europe/Paris:20261005T180000"), "{skipped}");
    }

    /// Every timed appointment written from the form is on the local clock
    /// with its zone, one-off or repeating (asked on 28 October 2026:
    /// appointments are given in local time, winter or summer): it reads back
    /// at the same instant, whatever zone reads it; 09:00 stays 09:00 on a date
    /// past the October change, and a series made in winter keeps 09:00 in
    /// summer. A UTC event moved by a drag stays in UTC.
    #[test]
    fn an_appointment_is_written_on_the_local_clock() {
        let zone = paris();
        let utc_zone = TimeZone::UTC;
        let edit = |start: &str, end: &str, repeat: &str| EventEdit { title: "Dentist".into(), start: start.into(), end: end.into(), repeat: repeat.into(), ..EventEdit::default() };
        let read = |text: &str, from: &str, to: &str, reader: &TimeZone| -> Vec<i64> {
            let path = write_temp("local-clock.ics", text);
            file_occurrences(&path, &calendar(), at(from), at(to), reader).iter().map(|o| o.start).collect()
        };
        // Made in summer for a day after the change of 25 October: 09:00 on its day, 08:00 in UTC.
        let after = new_event(&edit("2026-11-02T09:00", "2026-11-02T09:30", ""), &zone).unwrap();
        assert!(after.contains("DTSTART;TZID=Europe/Paris:20261102T090000") && after.contains("DTEND;TZID=Europe/Paris:20261102T093000") && after.contains("BEGIN:VTIMEZONE"), "{after}");
        assert!(!after.contains("T080000Z"), "never in UTC: {after}");
        let nine = at("2026-11-02T09:00");
        assert_eq!(nine, 1_793_606_400, "08:00Z");
        assert_eq!(read(&after, "2026-11-01T00:00", "2026-11-03T00:00", &zone), vec![nine], "read here");
        assert_eq!(read(&after, "2026-11-01T00:00", "2026-11-03T00:00", &utc_zone), vec![nine], "read elsewhere, the same instant");
        assert_eq!(edit_of_text(&after, &zone).unwrap().start, "2026-11-02T09:00", "its form says 09:00");
        // Before the change: 09:00 there too, 07:00 in UTC.
        let before = new_event(&edit("2026-10-20T09:00", "2026-10-20T09:30", ""), &zone).unwrap();
        assert_eq!(read(&before, "2026-10-19T00:00", "2026-10-21T00:00", &utc_zone), vec![at("2026-10-20T09:00")]);
        // A weekly series made in winter: 09:00 in July too.
        let weekly = new_event(&edit("2027-01-04T09:00", "2027-01-04T10:00", "weekly"), &zone).unwrap();
        assert_eq!(read(&weekly, "2027-07-05T00:00", "2027-07-06T00:00", &utc_zone), vec![at("2027-07-05T09:00")], "09:00 in summer");
        // A one-off event written in UTC by another program, moved by a drag: still in UTC.
        let theirs = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:theirs\r\nDTSTART:20261104T090000Z\r\nDTEND:20261104T100000Z\r\nSUMMARY:Call\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let from = at("2026-11-04T10:00");
        let moved = moved(theirs, from, from + 3_600, from + 7_200, false, &zone).unwrap();
        assert!(moved.contains("DTSTART:20261104T100000Z") && moved.contains("DTEND:20261104T110000Z") && !moved.contains("TZID"), "its own form kept: {moved}");
    }

    /// An event's own clock (the time zones part): a weekly local event keeps
    /// its wall time across the change to summer time, a weekly UTC one its
    /// UTC time; a UTC event is the same instant from Paris and from New York,
    /// its clock "UTC" from both, its form on its clock; an edit keeps its
    /// clock, and one changed on purpose writes the time zone shown; and the
    /// four files older devices read (one-off and weekly, in UTC and in New
    /// York with its VTIMEZONE) read here, by readers that are theirs.
    /// The form's conversion line beside its times on another clock (the
    /// Clock field): said here, the day too when it is another; none on the
    /// time zone shown, nor for a whole day.
    #[test]
    fn the_form_says_its_times_here_beside_another_clock() {
        let paris = TimeZone::get("Europe/Paris").unwrap();
        let tr = crate::i18n::Translator::new("en");
        assert_eq!(clock_line("2026-11-04T15:00", "2026-11-04T16:00", "UTC", &paris, &tr), "15:00 – 16:00 UTC · 16:00 – 17:00 here");
        assert_eq!(clock_line("2026-11-04T18:00", "2026-11-04T19:00", "America/New_York", &paris, &tr), "18:00 – 19:00 New York · 00:00 – 01:00 here, Thursday 5 November");
        assert_eq!(clock_line("2026-11-04T15:00", "2026-11-04T16:00", "", &paris, &tr), "");
        assert_eq!(clock_line("2026-11-04", "2026-11-05", "UTC", &paris, &tr), "");
        let fr = crate::i18n::Translator::new("fr");
        assert_eq!(clock_line("2026-11-04T15:00", "2026-11-04T16:00", "UTC", &paris, &fr), "15:00 – 16:00 UTC · 16:00 – 17:00 ici");
    }

    #[test]
    fn an_event_keeps_its_own_clock() {
        let paris = paris();
        let new_york = TimeZone::get("America/New_York").unwrap();
        let read = |text: &str, from: &str, to: &str, reader: &TimeZone| -> Vec<i64> {
            let path = write_temp("own-clock.ics", text);
            file_occurrences(&path, &calendar(), at(from), at(to), reader).iter().map(|o| o.start).collect()
        };
        let edit = |start: &str, end: &str, repeat: &str, clock: &str| EventEdit { title: "Choir".into(), start: start.into(), end: end.into(), repeat: repeat.into(), clock: clock.into(), ..EventEdit::default() };
        // Weekly at 19:00 in Paris from 20 March 2027, across the change of 28 March: 19:00 each week.
        let local = new_event(&edit("2027-03-20T19:00", "2027-03-20T20:00", "weekly", ""), &paris).unwrap();
        assert_eq!(read(&local, "2027-03-20T00:00", "2027-04-04T00:00", &paris), vec![at("2027-03-20T19:00"), at("2027-03-27T19:00"), at("2027-04-03T19:00")], "its wall time");
        // Weekly at 18:00 UTC: 19:00 in Paris in winter, 20:00 in summer.
        let utc = new_event(&edit("2027-03-20T18:00", "2027-03-20T19:00", "weekly", "UTC"), &paris).unwrap();
        assert!(utc.contains("DTSTART;TZID=UTC:20270320T180000") && utc.contains("TZID:UTC"), "{utc}");
        assert_eq!(read(&utc, "2027-03-20T00:00", "2027-04-04T00:00", &paris), vec![at("2027-03-20T19:00"), at("2027-03-27T19:00"), at("2027-04-03T20:00")], "its UTC time");
        // 15:00 UTC on 4 November: 16:00 in Paris, 10:00 in New York, the same instant.
        let call = new_event(&edit("2026-11-04T15:00", "2026-11-04T16:00", "", "UTC"), &paris).unwrap();
        let (from_paris, from_new_york) = (read(&call, "2026-11-04T00:00", "2026-11-05T00:00", &paris), read(&call, "2026-11-04T00:00", "2026-11-05T00:00", &new_york));
        assert_eq!(from_paris, from_new_york, "the same instant");
        let said = |zone: &TimeZone| Timestamp::from_second(from_paris[0]).unwrap().to_zoned(zone.clone()).strftime("%H:%M").to_string();
        assert_eq!((said(&paris), said(&new_york)), ("16:00".to_string(), "10:00".to_string()));
        assert_eq!((clock_of_text(&call, &paris), clock_of_text(&call, &new_york)), ("UTC".to_string(), "UTC".to_string()));
        assert_eq!(edit_of_text(&call, &new_york).unwrap().start, "2026-11-04T15:00", "its form on its clock");
        // An appointment in New York, edited from Paris (its title, then an hour later): on New York's clock still.
        let theirs = new_event(&edit("2026-11-04T10:00", "2026-11-04T11:00", "", "America/New_York"), &paris).unwrap();
        assert!(theirs.contains("DTSTART;TZID=America/New_York:20261104T100000") && theirs.contains("TZID:America/New_York"), "{theirs}");
        let mut changed = edit_of_text(&theirs, &paris).unwrap();
        assert_eq!((changed.clock.as_str(), changed.start.as_str()), ("America/New_York", "2026-11-04T10:00"));
        changed.title = "Board".into();
        changed.start = "2026-11-04T11:00".into();
        changed.end = "2026-11-04T12:00".into();
        let rewritten = apply(&theirs, &changed, &paris).unwrap();
        assert!(rewritten.contains("DTSTART;TZID=America/New_York:20261104T110000"), "its clock kept: {rewritten}");
        // Its clock changed on purpose to the time zone shown: 17:00 in Paris, the same instant.
        let mut here = edit_of_text(&rewritten, &paris).unwrap();
        here.clock = String::new();
        here.start = retime(&here.start, &new_york, &paris);
        here.end = retime(&here.end, &new_york, &paris);
        let local_now = apply(&rewritten, &here, &paris).unwrap();
        assert!(local_now.contains("DTSTART;TZID=Europe/Paris:20261104T170000"), "{local_now}");
        // Said on this device's clock and back: the same instants, the clock kept.
        let shown = on_zone(edit_of_text(&rewritten, &paris).unwrap(), &paris);
        assert_eq!((shown.start.as_str(), shown.clock.as_str()), ("2026-11-04T17:00", ""));
        assert_eq!(on_clock(shown, "America/New_York", &paris), edit_of_text(&rewritten, &paris).unwrap());
        // What the older devices read: the same readers (agenda.rs's, unchanged since 468a123).
        assert_eq!(read(&theirs, "2026-11-04T00:00", "2026-11-05T00:00", &paris), vec![at("2026-11-04T16:00")], "one-off, New York");
        assert_eq!(first_times(&call, &paris).map(|t| t.0), Some(at("2026-11-04T16:00")), "one-off, UTC");
        let weekly_new_york = new_event(&edit("2027-03-06T10:00", "2027-03-06T11:00", "weekly", "America/New_York"), &paris).unwrap();
        // New York changes on 14 March, Paris on 28 March: 16:00 here, then 15:00.
        assert_eq!(read(&weekly_new_york, "2027-03-13T00:00", "2027-03-21T00:00", &paris), vec![at("2027-03-13T16:00"), at("2027-03-20T15:00")], "weekly, New York's wall time");
        // Another program's instants in UTC (`…Z`, as Sioul wrote one-off events until 28 October
        // 2026): read at their instants; a one-off names no clock, a series repeats in UTC.
        let bare = |rule: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:bare\r\nDTSTAMP:20261020T100000Z\r\nDTSTART:20261104T150000Z\r\nDTEND:20261104T160000Z\r\n{rule}SUMMARY:Bare\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        assert_eq!(read(&bare(""), "2026-11-04T00:00", "2026-11-05T00:00", &paris), vec![at("2026-11-04T16:00")], "one-off, UTC's instant");
        assert_eq!(read(&bare("RRULE:FREQ=WEEKLY;COUNT=2\r\n"), "2026-11-04T00:00", "2026-11-12T00:00", &paris), vec![at("2026-11-04T16:00"), at("2026-11-11T16:00")], "weekly, in UTC");
        assert_eq!((clock_of_text(&bare(""), &paris), clock_of_text(&bare("RRULE:FREQ=WEEKLY\r\n"), &paris)), (String::new(), "UTC".to_string()), "a one-off in UTC names no clock; a series repeats in UTC");
        assert_eq!(edit_of_text(&bare(""), &paris).map(|e| (e.start, e.clock)), Some(("2026-11-04T16:00".to_string(), String::new())), "its form on the zone shown");
    }

    /// An event on another clock is tied and dragged by its instants: its
    /// reference's start is its instant, and a weekly one in UTC dragged half
    /// an hour from Paris is half an hour later, in UTC still.
    #[test]
    fn an_event_on_another_clock_is_tied_and_moved_by_its_instants() {
        let paris = paris();
        let edit = |repeat: &str| EventEdit { title: "Call".into(), start: "2026-11-04T15:00".into(), end: "2026-11-04T16:00".into(), repeat: repeat.into(), clock: "UTC".into(), ..EventEdit::default() };
        let call = new_event(&edit(""), &paris).unwrap();
        assert_eq!(event_ref(&call, "/c/call.ics", &paris).map(|r| r.start), Some(at("2026-11-04T16:00")), "16:00 in Paris, 15:00 UTC");
        let weekly = new_event(&edit("weekly"), &paris).unwrap();
        let first = at("2026-11-04T16:00");
        let dragged = moved(&weekly, first, first + 1_800, first + 5_400, false, &paris).unwrap();
        assert!(dragged.contains("DTSTART;TZID=UTC:20261104T153000"), "half an hour later, in UTC still: {dragged}");
        // Its clock said beside its time; none on a device showing UTC, none for a task's time block.
        let clock = |text: &str, zone: &TimeZone| {
            let path = write_temp("clock-said.ics", text);
            file_occurrences(&path, &calendar(), at("2026-11-04T00:00"), at("2026-11-05T00:00"), zone).iter().map(|o| o.clock.clone()).collect::<Vec<_>>()
        };
        assert_eq!(clock(&call, &paris), ["UTC"]);
        assert_eq!(clock(&call, &TimeZone::UTC), [""], "UTC shown: nothing to say beside");
        assert_eq!(clock(&call.replace("END:VEVENT", "X-SIOUL-TASK:some-task\r\nEND:VEVENT"), &paris), [""], "a task's time block");
    }

    /// An event whose TZID is a Windows name (Outlook's "Eastern Standard
    /// Time"), dragged half an hour on a device in Paris: half an hour later,
    /// as calcard reads it and as Sioul's form does (review of 5f173ff, later 1).
    #[test]
    fn a_windows_zone_moves_by_what_it_was_dragged() {
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:outlook-1\r\nDTSTART;TZID=Eastern Standard Time:20261104T090000\r\nDTEND;TZID=Eastern Standard Time:20261104T100000\r\nSUMMARY:Call New York\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let nine = 1_793_800_800; // 09:00 in New York, 14:00Z
        let read = |text: &str| -> Vec<i64> {
            let path = write_temp("outlook-zone.ics", text);
            file_occurrences(&path, &calendar(), nine - 86_400, nine + 86_400, &paris()).iter().map(|o| o.start).collect()
        };
        assert_eq!(read(text), vec![nine], "calcard reads it in New York");
        let moved = moved(text, nine, nine + 1_800, nine + 5_400, false, &paris()).unwrap();
        assert!(moved.contains("DTSTART;TZID=Eastern Standard Time:20261104T093000") && moved.contains("DTEND;TZID=Eastern Standard Time:20261104T103000"), "{moved}");
        assert_eq!(read(&moved), vec![nine + 1_800], "calcard: half an hour later");
        let form = edit_of_text(&moved, &paris()).unwrap();
        assert_eq!((form.start.as_str(), form.clock.as_str()), ("2026-11-04T09:30", "America/New_York"), "Sioul's form: 09:30 on its own clock, 15:30 in Paris");
        assert!(occurrence_at(&moved, nine + 1_800, &paris()).is_some(), "a writer finds it there");
    }

    /// A file's VTIMEZONE read as ical4j 3.2.13 reads it, the phone's account
    /// manager (`VTimeZone.getApplicableObservance`, `Observance.getLatestOnset`):
    /// the part whose latest onset at or before `local` is the latest, else, a
    /// time before every part's start, the last part listed. Its TZOFFSETTO.
    fn ical4j_offset(text: &str, local: DateTime) -> String {
        // Each part: its start, its yearly rule, its offset after.
        let mut parts: Vec<(Option<DateTime>, Option<String>, String)> = Vec::new();
        let mut part: Option<(Option<DateTime>, Option<String>, String)> = None;
        for line in lines::unfold(text) {
            let (name, value) = (lines::name(&line), lines::value(&line).trim().to_string());
            let open = part.is_some();
            match (name.as_str(), open) {
                ("BEGIN", false) if value == "STANDARD" || value == "DAYLIGHT" => part = Some((None, None, String::new())),
                ("END", true) if value == "STANDARD" || value == "DAYLIGHT" => parts.extend(part.take()),
                ("DTSTART", true) => part.as_mut().unwrap().0 = DateTime::strptime("%Y%m%dT%H%M%S", &value).ok(),
                ("RRULE", true) => part.as_mut().unwrap().1 = Some(value),
                ("TZOFFSETTO", true) => part.as_mut().unwrap().2 = value,
                _ => {}
            }
        }
        // A part's onset in `year`: its rule's month and weekday ("-1SU"), at its start's time.
        let onset = |start: DateTime, rule: &Option<String>, year: i16| -> Option<DateTime> {
            let Some(rule) = rule else { return (start.year() == year).then_some(start) };
            let said = |key: &str| rule.split(';').find_map(|p| p.strip_prefix(key));
            let month: i8 = said("BYMONTH=")?.parse().ok()?;
            let by = said("BYDAY=")?;
            let (nth, day) = by.split_at(by.len() - 2);
            let weekday = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| *d == day)?;
            let weekday = jiff::civil::Weekday::from_monday_zero_offset(weekday as i8).ok()?;
            let date = Date::new(year, month, 1).ok()?.nth_weekday_of_month(nth.parse().ok()?, weekday).ok()?;
            Some(date.to_datetime(start.time()))
        };
        let mut best: Option<(DateTime, String)> = None;
        for (start, rule, to) in &parts {
            let Some(start) = *start else { continue };
            let latest = (start.year()..=local.year()).rev().filter_map(|year| onset(start, rule, year)).find(|at| *at <= local && *at >= start);
            if let Some(at) = latest
                && best.as_ref().is_none_or(|(b, _)| at > *b)
            {
                best = Some((at, to.clone()));
            }
        }
        best.map(|(_, to)| to).unwrap_or_else(|| parts.last().map(|p| p.2.clone()).unwrap_or_default())
    }

    /// The VTIMEZONE written with an appointment covers the time it holds,
    /// read as the phone's account manager reads it (review of 5f173ff, N1):
    /// an appointment of an earlier summer, a series begun then, and a
    /// southern summer, each at the offset its zone has then.
    #[test]
    fn a_zone_written_covers_the_time_it_holds() {
        let sydney = TimeZone::get("Australia/Sydney").unwrap();
        let edit = |start: &str, end: &str, repeat: &str| EventEdit { title: "Visit".into(), start: start.into(), end: end.into(), repeat: repeat.into(), ..EventEdit::default() };
        let offset = |zone: &TimeZone, local: DateTime| {
            let seconds = zone.to_offset(local.to_zoned(zone.clone()).unwrap().timestamp()).seconds();
            format!("{}{:02}{:02}", if seconds < 0 { '-' } else { '+' }, seconds.abs() / 3600, (seconds.abs() % 3600) / 60)
        };
        let july: DateTime = "2025-07-03T09:00".parse().unwrap();
        let february: DateTime = "2027-02-03T09:00".parse().unwrap();
        for (what, text, zone, local) in [
            ("a summer of 2025 in Paris", new_event(&edit("2025-07-03T09:00", "2025-07-03T10:00", ""), &paris()).unwrap(), paris(), july),
            ("a weekly series begun then", new_event(&edit("2025-07-03T09:00", "2025-07-03T10:00", "weekly"), &paris()).unwrap(), paris(), july),
            ("a southern summer in Sydney", new_event(&edit("2027-02-03T09:00", "2027-02-03T10:00", ""), &sydney).unwrap(), sydney.clone(), february),
        ] {
            assert_eq!(ical4j_offset(&text, local), offset(&zone, local), "{what}: {text}");
        }
        // An edit that gives a file its first VTIMEZONE writes it from the event's year too.
        let theirs = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:theirs-2025\r\nDTSTART:20250703T070000Z\r\nDTEND:20250703T080000Z\r\nSUMMARY:Visit\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let retimed = apply(theirs, &edit("2025-07-03T09:30", "2025-07-03T10:30", ""), &paris()).unwrap();
        assert!(retimed.contains("DTSTART;TZID=Europe/Paris:20250703T093000"), "{retimed}");
        assert_eq!(ical4j_offset(&retimed, "2025-07-03T09:30".parse().unwrap()), "+0200", "{retimed}");
    }

    /// Busy is the standard TRANSP (`busy`), read as Google reads it: an event
    /// another program wrote keeps its TRANSP byte for byte through an edit
    /// that leaves Busy alone, from the window or an agent that does not say
    /// it; the form's Busy writes it when it changes, or when the event
    /// becomes a time or a whole day, and never moves its SEQUENCE; a new
    /// event writes it only where it is not its kind's own.
    #[test]
    fn an_event_keeps_its_transp() {
        let zone = paris();
        let theirs = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:theirs-free\r\nDTSTAMP:20261101T000000Z\r\nDTSTART:20261120T080000Z\r\nDTEND:20261120T090000Z\r\nSUMMARY:Reading\r\nTRANSP:TRANSPARENT\r\nX-OTHER:keep\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let edit = edit_of_text(theirs, &zone).unwrap();
        assert_eq!(edit.busy, Some(false));
        for said in [None, Some(false)] {
            let retitled = apply(theirs, &EventEdit { title: "Reading, quietly".into(), busy: said, ..edit.clone() }, &zone).unwrap();
            assert!(retitled.contains("\r\nTRANSP:TRANSPARENT\r\n") && retitled.contains("SUMMARY:Reading\\, quietly") && retitled.contains("X-OTHER:keep"), "{said:?}: {retitled}");
            assert_eq!(retitled.matches("\nTRANSP:").count(), 1, "{retitled}");
        }
        let busy = apply(theirs, &EventEdit { busy: Some(true), ..edit.clone() }, &zone).unwrap();
        assert!(busy.contains("TRANSP:OPAQUE") && !busy.contains("TRANSPARENT") && !busy.contains("SEQUENCE"), "{busy}");
        assert_eq!(edit_of_text(&busy, &zone).unwrap().busy, Some(true));
        // Unsaid by its file: none, its kind's own holding (a time busy, a whole day free).
        let timed = new_event(&EventEdit { title: "Dentist".into(), start: "2026-11-20T09:00".into(), end: "2026-11-20T09:30".into(), ..EventEdit::default() }, &zone).unwrap();
        assert!(!timed.contains("TRANSP"), "{timed}");
        assert_eq!(edit_of_text(&timed, &zone).unwrap().busy, None);
        let free = new_event(&EventEdit { title: "Lunch".into(), start: "2026-11-20T12:00".into(), end: "2026-11-20T13:00".into(), busy: Some(false), ..EventEdit::default() }, &zone).unwrap();
        assert!(free.contains("TRANSP:TRANSPARENT"), "{free}");
        let day = EventEdit { title: "Away".into(), start: "2026-11-24".into(), end: "2026-11-24".into(), all_day: true, ..EventEdit::default() };
        let unsaid = new_event(&day, &zone).unwrap();
        assert!(!unsaid.contains("TRANSP") && edit_of_text(&unsaid, &zone).unwrap().busy.is_none(), "{unsaid}");
        let away = new_event(&EventEdit { busy: Some(true), ..day }, &zone).unwrap();
        assert!(away.contains("TRANSP:OPAQUE") && edit_of_text(&away, &zone).unwrap().busy == Some(true), "{away}");
        // A time made a whole day, busy said: kept said, since a whole day's own is free.
        let whole = apply(&timed, &EventEdit { start: "2026-11-20".into(), end: "2026-11-20".into(), all_day: true, busy: Some(true), ..edit_of_text(&timed, &zone).unwrap() }, &zone).unwrap();
        assert!(whole.contains("TRANSP:OPAQUE") && edit_of_text(&whole, &zone).unwrap().busy == Some(true), "{whole}");
        // A caller that says nothing of Busy freezes no mark when the kind changes (review B6):
        // a whole day with none, given a time, is busy by a time's own; a time with none, made
        // whole days, is free by a whole day's own; a mark said stays said.
        let dinner = new_event(&EventEdit { title: "Birthday dinner".into(), start: "2026-11-21".into(), end: "2026-11-21".into(), all_day: true, ..EventEdit::default() }, &zone).unwrap();
        let timed_dinner = apply(&dinner, &EventEdit { start: "2026-11-21T19:00".into(), end: "2026-11-21T22:00".into(), all_day: false, ..edit_of_text(&dinner, &zone).unwrap() }, &zone).unwrap();
        assert!(!timed_dinner.contains("TRANSP"), "{timed_dinner}");
        let conference = new_event(&EventEdit { title: "Conference".into(), start: "2026-11-23T09:00".into(), end: "2026-11-25T18:00".into(), ..EventEdit::default() }, &zone).unwrap();
        let days = apply(&conference, &EventEdit { start: "2026-11-23".into(), end: "2026-11-25".into(), all_day: true, ..edit_of_text(&conference, &zone).unwrap() }, &zone).unwrap();
        assert!(!days.contains("TRANSP"), "{days}");
        let timed_away = apply(&away, &EventEdit { start: "2026-11-24T09:00".into(), end: "2026-11-24T17:00".into(), all_day: false, ..edit_of_text(&away, &zone).unwrap() }, &zone).unwrap();
        assert!(timed_away.contains("TRANSP:OPAQUE"), "said busy, kept: {timed_away}");
    }

    /// Busy on one changed time of a series writes that time alone (review
    /// B7): its own VEVENT's TRANSP, the series' and every other line as they were.
    #[test]
    fn one_changed_time_is_marked_alone() {
        let series = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly\r\nDTSTAMP:20261101T000000Z\r\nDTSTART:20261102T090000Z\r\nDTEND:20261102T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Choir\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:weekly\r\nRECURRENCE-ID:20261109T090000Z\r\nDTSTAMP:20261101T000000Z\r\nDTSTART:20261109T110000Z\r\nDTEND:20261109T120000Z\r\nSUMMARY:Choir\r\nTRANSP:OPAQUE\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let free = set_busy_of_time(series, "20261109T090000Z", false).unwrap();
        assert_eq!(free.matches("TRANSP:").count(), 1, "{free}");
        let at = free.find("TRANSP:TRANSPARENT").unwrap();
        assert!(at > free.find("RECURRENCE-ID").unwrap(), "that time's own: {free}");
        assert!(free.contains("RRULE:FREQ=WEEKLY") && free.contains("TRIGGER:-PT10M") && !free.contains("SEQUENCE"), "{free}");
        assert_eq!(set_busy_of_time(&free, "20261109T090000Z", true).unwrap().matches("TRANSP:OPAQUE").count(), 1);
        assert!(set_busy_of_time(series, "20261116T090000Z", false).is_none(), "an unchanged time has no VEVENT of its own");
        assert!(set_busy_of_time(series, "", false).is_none());
    }

    /// A phone whose system zone has no name writes the same lines, on the
    /// zone this device recorded (zone.toml); with none recorded, a one-off
    /// event at its instant in UTC and a series on its offset's own clock,
    /// never in UTC.
    #[test]
    fn a_zone_without_a_name_writes_the_recorded_one() {
        let paris_rules = TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        assert!(paris_rules.iana_name().is_none());
        let edit = |repeat: &str| EventEdit { title: "Dentist".into(), start: "2026-11-02T09:00".into(), end: "2026-11-02T09:30".into(), repeat: repeat.into(), ..EventEdit::default() };
        let named = time_lines_with(&edit(""), &paris(), None).unwrap();
        let recorded = time_lines_with(&edit(""), &paris_rules, Some("Europe/Paris")).unwrap();
        assert_eq!(recorded.0, named.0, "the same lines");
        assert_eq!(recorded.1.map(|z| z.name), Some("Europe/Paris".to_string()));
        // A recorded zone that disagrees with the clock at that time is not taken.
        assert!(time_lines_with(&edit(""), &paris_rules, Some("America/New_York")).unwrap().1.is_none());
        // None recorded: a one-off in UTC, a series on UTC+1's own clock.
        assert_eq!(time_lines_with(&edit(""), &paris_rules, None).unwrap().0, vec!["DTSTART:20261102T080000Z".to_string(), "DTEND:20261102T083000Z".to_string()]);
        let (series, zone) = time_lines_with(&edit("weekly"), &paris_rules, None).unwrap();
        assert_eq!(series, vec!["DTSTART;TZID=Etc/GMT-1:20261102T090000".to_string(), "DTEND;TZID=Etc/GMT-1:20261102T093000".to_string()]);
        assert_eq!(zone.map(|z| z.name), Some("Etc/GMT-1".to_string()));
    }

    #[test]
    fn new_events_and_answers() {
        let one = new_event(&EventEdit { title: "Dentist".into(), start: "2026-10-07T09:00".into(), end: "2026-10-07T09:30".into(), ..EventEdit::default() }, &paris()).unwrap();
        assert!(one.contains("SUMMARY:Dentist") && one.contains("DTSTART;TZID=Europe/Paris:20261007T090000") && one.contains("TZID:Europe/Paris") && parse(&one).is_some(), "{one}");
        let weekly = new_event(&EventEdit { title: "Choir".into(), start: "2026-10-07T20:00".into(), end: "2026-10-07T22:00".into(), repeat: "weekly".into(), ..EventEdit::default() }, &paris()).unwrap();
        assert!(weekly.contains("DTSTART;TZID=Europe/Paris:20261007T200000") && weekly.contains("BEGIN:VTIMEZONE") && weekly.contains("RRULE:FREQ=WEEKLY"), "{weekly}");
        let day = new_event(&EventEdit { title: "Holidays".into(), start: "2026-12-24".into(), end: "2026-12-26".into(), all_day: true, ..EventEdit::default() }, &paris()).unwrap();
        assert!(day.contains("DTSTART;VALUE=DATE:20261224") && day.contains("DTEND;VALUE=DATE:20261227"), "{day}");
        let invite = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nBEGIN:VEVENT\r\nUID:meet-1\r\nSEQUENCE:0\r\nDTSTAMP:20261001T000000Z\r\n\
            DTSTART:20261008T080000Z\r\nDTEND:20261008T090000Z\r\nSUMMARY:Review\r\nORGANIZER;CN=Jane:mailto:jane@example.org\r\n\
            ATTENDEE;CN=Me;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:me@example.net\r\nATTENDEE;CN=Paul:mailto:paul@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let asked = invitation(invite, &paris()).unwrap();
        assert_eq!((asked.method.as_str(), asked.summary.as_str(), asked.organizer.as_str()), ("REQUEST", "Review", "Jane"));
        assert_eq!(asked.end - asked.start, 3600);
        let answer = reply(invite, "me@example.net", "ACCEPTED").unwrap();
        assert!(answer.contains("METHOD:REPLY") && answer.contains("ATTENDEE;CN=Me;PARTSTAT=ACCEPTED:mailto:me@example.net"), "{answer}");
        assert!(!answer.contains("paul@example.org") && answer.contains("ORGANIZER;CN=Jane:mailto:jane@example.org"), "{answer}");
        assert!(!stored(invite).contains("METHOD"));
        // Kept answered: your line says it, Paul's as it was; the guests' answers read back.
        let kept = stored_answered(invite, "Me@Example.net", "TENTATIVE");
        assert!(!kept.contains("METHOD") && kept.contains("ATTENDEE;CN=Me;PARTSTAT=TENTATIVE:mailto:me@example.net"), "{kept}");
        assert!(kept.contains("ATTENDEE;CN=Paul:mailto:paul@example.org"), "{kept}");
        let said = answers(&kept);
        assert_eq!((said["me@example.net"].as_str(), said["paul@example.org"].as_str()), ("TENTATIVE", "NEEDS-ACTION"));
        assert_ne!(answers(&stored_answered(invite, "me@example.net", "ACCEPTED")), said);
        assert_eq!(stored_answered(invite, "someone@example.com", "ACCEPTED"), stored(invite), "not among the guests: as sent");
    }

    #[test]
    fn the_zone_repeats_its_changes_of_hour() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let text = vtimezone(&zone, "Europe/Paris", 2026).join("\n");
        assert!(text.contains("BEGIN:DAYLIGHT\nDTSTART:20260329T020000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200"), "{text}");
        assert!(text.contains("BEGIN:STANDARD\nDTSTART:20261025T030000\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100"), "{text}");
    }

    /// Each occurrence between 1 and 27 October as (start, end, title).
    fn october(name: &str, text: &str) -> Vec<(i64, i64, String)> {
        let path = write_temp(name, text);
        file_occurrences(&path, &calendar(), at("2026-10-01T00:00"), at("2026-10-27T00:00"), &paris()).into_iter().map(|o| (o.start, o.end, o.summary)).collect()
    }

    #[test]
    fn a_single_event_moved_or_stretched() {
        let one = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:d-1\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:20261007T070000Z\r\n\
            DTEND:20261007T073000Z\r\nSUMMARY:Dentist\r\nX-APP-THING:keep\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        // Dragged from 9:00 to 10:15, its half hour kept; then its end to 11:00.
        let text = moved(one, at("2026-10-07T09:00"), at("2026-10-07T10:15"), at("2026-10-07T10:45"), false, &paris()).unwrap();
        assert!(text.contains("DTSTART:20261007T081500Z") && text.contains("DTEND:20261007T084500Z") && text.contains("SEQUENCE:1"), "{text}");
        assert!(text.contains("X-APP-THING:keep") && text.contains("SUMMARY:Dentist"), "{text}");
        let text = moved(&text, at("2026-10-07T10:15"), at("2026-10-07T10:15"), at("2026-10-07T11:00"), true, &paris()).unwrap();
        assert!(text.contains("DTEND:20261007T090000Z") && !text.contains("RECURRENCE-ID"), "{text}");
        // Changed meanwhile: no occurrence starts at 8:00 any more.
        assert_eq!(moved(one, at("2026-10-07T08:00"), at("2026-10-07T10:00"), at("2026-10-07T11:00"), false, &paris()), Err(MoveProblem::Gone));
    }

    #[test]
    fn one_time_of_a_repeating_event_moved() {
        // Monday 5 October's yoga to Tuesday 6 at 19:00, still an hour and a half; the others stay.
        let text = moved(WEEKLY, at("2026-10-05T18:00"), at("2026-10-06T19:00"), at("2026-10-06T20:30"), true, &paris()).unwrap();
        assert!(text.contains("RECURRENCE-ID;TZID=Europe/Paris:20261005T180000") && text.contains("DTSTART;TZID=Europe/Paris:20261006T190000"), "{text}");
        assert!(text.contains("RRULE:FREQ=WEEKLY;BYDAY=MO") && text.contains("DTSTART;TZID=Europe/Paris:20260105T180000"), "the series as it was: {text}");
        let yoga = |at_: &str, until: &str, title: &str| (at(at_), at(until), title.to_string());
        assert_eq!(october("moved-once.ics", &text), vec![yoga("2026-10-06T19:00", "2026-10-06T20:30", "Yoga"), yoga("2026-10-19T19:00", "2026-10-19T20:30", "Yoga (later)"), yoga("2026-10-26T18:00", "2026-10-26T19:30", "Yoga")]);
        // Its alarm, and what Sioul does not know, go with it.
        assert_eq!((text.matches("TRIGGER:-PT15M").count(), text.matches("X-APP-THING:keep").count()), (2, 2), "{text}");
        assert!(parse(&text).is_some());
        // Moved again: the same changed occurrence, not a second one.
        let again = moved(&text, at("2026-10-06T19:00"), at("2026-10-06T20:00"), at("2026-10-06T21:00"), true, &paris()).unwrap();
        assert_eq!(again.matches("RECURRENCE-ID").count(), 2, "the 5th's and the 19th's: {again}");
        assert!(again.contains("DTSTART;TZID=Europe/Paris:20261006T200000") && !again.contains("20261006T190000"), "{again}");
        // Left out: the changed occurrence goes, and the time it replaced is left out of the series.
        let skipped = skip_occurrence(&again, at("2026-10-06T20:00")).unwrap();
        assert!(skipped.contains("EXDATE;TZID=Europe/Paris:20261005T180000") && skipped.matches("RECURRENCE-ID").count() == 1, "{skipped}");
        assert_eq!(october("moved-skipped.ics", &skipped).first().map(|o| o.0), Some(at("2026-10-19T19:00")));
    }

    #[test]
    fn every_time_of_a_repeating_event_moved() {
        // Half an hour later every time: its first time, the time left out and the time the changed one replaces go along.
        let text = moved(WEEKLY, at("2026-10-05T18:00"), at("2026-10-05T18:30"), at("2026-10-05T20:00"), false, &paris()).unwrap();
        assert!(text.contains("DTSTART;TZID=Europe/Paris:20260105T183000") && text.contains("EXDATE;TZID=Europe/Paris:20261012T183000"), "{text}");
        assert!(text.contains("RECURRENCE-ID;TZID=Europe/Paris:20261019T183000") && text.contains("RRULE:FREQ=WEEKLY;BYDAY=MO"), "{text}");
        let starts = |name: &str, text: &str| october(name, text).into_iter().map(|o| (o.0, o.2)).collect::<Vec<_>>();
        assert_eq!(starts("moved-all.ics", &text), vec![(at("2026-10-05T18:30"), "Yoga".into()), (at("2026-10-19T19:00"), "Yoga (later)".into()), (at("2026-10-26T18:30"), "Yoga".into())]);
        // The one changed already, dragged: every time half an hour later, and it where it was dropped.
        let text = moved(WEEKLY, at("2026-10-19T19:00"), at("2026-10-19T19:30"), at("2026-10-19T21:00"), false, &paris()).unwrap();
        assert_eq!(starts("moved-all-changed.ics", &text), vec![(at("2026-10-05T18:30"), "Yoga".into()), (at("2026-10-19T19:30"), "Yoga (later)".into()), (at("2026-10-26T18:30"), "Yoga".into())]);
        // To Tuesdays: a weekly rule's day goes along.
        let text = moved(WEEKLY, at("2026-10-05T18:00"), at("2026-10-06T18:00"), at("2026-10-06T19:30"), false, &paris()).unwrap();
        assert!(text.contains("RRULE:FREQ=WEEKLY;BYDAY=TU") && text.contains("DTSTART;TZID=Europe/Paris:20260106T180000"), "{text}");
        assert_eq!(starts("moved-tuesdays.ics", &text).first().map(|o| o.0), Some(at("2026-10-06T18:00")));
        // The first Monday of the month, to another day: its form says how it repeats.
        let monthly = WEEKLY.replace("RRULE:FREQ=WEEKLY;BYDAY=MO", "RRULE:FREQ=MONTHLY;BYDAY=1MO");
        assert_eq!(moved(&monthly, at("2026-10-05T18:00"), at("2026-10-06T18:00"), at("2026-10-06T19:30"), false, &paris()), Err(MoveProblem::SetDays));
        assert!(moved(&monthly, at("2026-10-05T18:00"), at("2026-10-05T19:00"), at("2026-10-05T20:30"), false, &paris()).is_ok(), "another time the same day");
    }

    /// Every so many days, weeks, months or years: the form's INTERVAL
    /// written, read back and kept while the title changes; every other day
    /// from its first, at its hour across the change of hour; a daily series
    /// made every other day and back; a rule made elsewhere keeps its days
    /// and its end when its interval alone changes.
    #[test]
    fn a_series_comes_back_every_so_many_days() {
        let paris = paris();
        let edit = EventEdit { title: "Nurse".into(), start: "2026-10-23T08:00".into(), end: "2026-10-23T08:30".into(), repeat: "daily".into(), every: 2, ..EventEdit::default() };
        let text = new_event(&edit, &paris).unwrap();
        assert!(text.contains("RRULE:FREQ=DAILY;INTERVAL=2\r\n"), "{text}");
        assert_eq!(edit_of_text(&text, &paris).map(|e| (e.repeat, e.every)), Some(("daily".to_string(), 2)));
        let path = write_temp("every-other-day.ics", &text);
        let starts: Vec<i64> = file_occurrences(&path, &calendar(), at("2026-10-23T00:00"), at("2026-10-30T00:00"), &paris).iter().map(|o| o.start).collect();
        assert_eq!(starts, ["2026-10-23T08:00", "2026-10-25T08:00", "2026-10-27T08:00", "2026-10-29T08:00"].map(at), "every other day, 08:00 after the change of hour too");
        let retitled = apply(&text, &EventEdit { title: "Nurse visit".into(), ..edit_of_text(&text, &paris).unwrap() }, &paris).unwrap();
        assert!(retitled.contains("RRULE:FREQ=DAILY;INTERVAL=2\r\n") && retitled.contains("SUMMARY:Nurse visit"), "{retitled}");
        assert_eq!(apply(&text, &edit_of_text(&text, &paris).unwrap(), &paris).unwrap(), text, "nothing changed: nothing written");
        // A daily series made every other day, then each day again.
        let daily = new_event(&EventEdit { every: 0, ..edit.clone() }, &paris).unwrap();
        assert!(daily.contains("RRULE:FREQ=DAILY\r\n"), "{daily}");
        assert_eq!(edit_of_text(&daily, &paris).map(|e| e.every), Some(1));
        let every_two = apply(&daily, &EventEdit { every: 2, ..edit_of_text(&daily, &paris).unwrap() }, &paris).unwrap();
        assert!(every_two.contains("RRULE:FREQ=DAILY;INTERVAL=2\r\n"), "{every_two}");
        let back = apply(&every_two, &EventEdit { every: 1, ..edit_of_text(&every_two, &paris).unwrap() }, &paris).unwrap();
        assert!(back.contains("RRULE:FREQ=DAILY\r\n"), "{back}");
        // A rule made elsewhere: every third time now, its days and its end kept.
        let rich = new_event(&EventEdit { repeat: "weekly".into(), every: 1, ..edit.clone() }, &paris).unwrap().replace("RRULE:FREQ=WEEKLY\r\n", "RRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;UNTIL=20270630T220000Z\r\n");
        assert_eq!(edit_of_text(&rich, &paris).map(|e| e.every), Some(2));
        let third = apply(&rich, &EventEdit { every: 3, ..edit_of_text(&rich, &paris).unwrap() }, &paris).unwrap();
        assert!(third.contains("RRULE:FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,WE;UNTIL=20270630T220000Z\r\n"), "{third}");
        // Another frequency: a rule of its own, with the end the form shows (18 November 2026:
        // the form reads a rule's end and writes it; an UNTIL at midnight ends the day before).
        let monthly = apply(&rich, &EventEdit { repeat: "monthly".into(), every: 2, ..edit_of_text(&rich, &paris).unwrap() }, &paris).unwrap();
        assert!(monthly.contains("RRULE:FREQ=MONTHLY;INTERVAL=2;UNTIL=20270630T215959Z\r\n") && !monthly.contains("BYDAY=MO,WE"), "{monthly}");
        let endless = apply(&rich, &EventEdit { repeat: "monthly".into(), every: 2, ends: String::new(), ..edit_of_text(&rich, &paris).unwrap() }, &paris).unwrap();
        assert!(endless.contains("RRULE:FREQ=MONTHLY;INTERVAL=2\r\n"), "{endless}");
    }

    /// A calendar file's occurrences around today are kept while it stands
    /// (`KEPT`): each ask within the stretch gives what reading the file
    /// itself gives (a weekly event, one tomorrow, one gone by years ago), cut
    /// to what is asked; the file changed, read again; a file just written,
    /// and an ask beyond the stretch, read from the file itself.
    #[test]
    fn a_file_s_days_around_today_are_kept_while_it_stands() {
        let now = Timestamp::now().as_second();
        let stamp = |t: i64| Timestamp::from_second(t).unwrap().strftime("%Y%m%dT%H%M%SZ").to_string();
        let text = |summary: &str, start: i64| {
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly\r\nDTSTAMP:20200101T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:{summary}\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:tomorrow\r\nDTSTAMP:20200101T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Tomorrow\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
                stamp(start - 30 * 86_400),
                stamp(start - 30 * 86_400 + 3_600),
                stamp(start + 86_400),
                stamp(start + 86_400 + 1_800)
            )
        };
        let old = |path: &Path, seconds: i64| std::fs::File::options().write(true).open(path).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(seconds as u64)).unwrap();
        let path = write_temp("kept.ics", &text("Choir", now));
        old(&path, 3_600);
        let own: Vec<String> = Vec::new();
        let asks = [(now - 86_400, now + 9 * 86_400), (now, now + 60 * 86_400), (now - 3_600, now + 6 * 86_400)];
        let summaries = |found: Vec<Occurrence>| found.into_iter().map(|o| (o.start, o.summary)).collect::<Vec<_>>();
        for (from, to) in asks {
            let kept = summaries(file_occurrences_as(&path, &calendar(), from, to, &paris(), &own));
            assert_eq!(kept, summaries(read_occurrences(&path, &calendar(), &crate::agendas::marks_of(&calendar()), from, to, &paris(), &own)), "{from}..{to}");
            assert!(kept.iter().any(|(_, s)| s == "Tomorrow") && kept.iter().any(|(_, s)| s == "Choir"), "{kept:?}");
        }
        assert!(KEPT.lock().unwrap().get(&path).is_some_and(|k| k.found.len() >= 9), "the whole stretch kept");
        // The memory line's count (`kept_weight`) holds this file and its occurrences (other tests' beside).
        let (files, found) = kept_weight();
        assert!(files >= 1 && found >= 9, "{files} {found}");
        // Changed: read again.
        std::fs::write(&path, text("Orchestra", now)).unwrap();
        old(&path, 1_800);
        let found = summaries(file_occurrences_as(&path, &calendar(), now, now + 9 * 86_400, &paris(), &own));
        assert!(found.iter().any(|(_, s)| s == "Orchestra") && !found.iter().any(|(_, s)| s == "Choir"), "{found:?}");
        // Just written, whatever its length and time: from the file itself, nothing kept from it.
        let before = KEPT.lock().unwrap().get(&path).map(|k| k.file);
        std::fs::write(&path, text("Quartet!!", now)).unwrap();
        let found = summaries(file_occurrences_as(&path, &calendar(), now, now + 9 * 86_400, &paris(), &own));
        assert!(found.iter().any(|(_, s)| s == "Quartet!!"), "{found:?}");
        assert_eq!(KEPT.lock().unwrap().get(&path).map(|k| k.file), before);
        // Beyond the stretch (a month browsed a year ago): from the file itself.
        old(&path, 3_600);
        let year_ago = summaries(file_occurrences_as(&path, &calendar(), now - 365 * 86_400, now - 300 * 86_400, &paris(), &own));
        assert_eq!(year_ago, summaries(read_occurrences(&path, &calendar(), &crate::agendas::marks_of(&calendar()), now - 365 * 86_400, now - 300 * 86_400, &paris(), &own)));
        assert!(year_ago.is_empty());
        let _ = std::fs::remove_file(path);
    }

    /// Another parent's busy times (an agenda for its availability only, not
    /// yours) whose calendar its server keeps transparent for you (Nextcloud's
    /// default for a share, and Sioul's own `mirrors::others_transparent`):
    /// its bands are read, as their owner's busy time, holding none of yours;
    /// a band its own event marks free is left out (review of edef0091: every
    /// band was dropped before 26 November 2026).
    #[test]
    fn another_parent_s_busy_bands_show_whatever_their_calendar_s_mark() {
        let ics = |uid: &str, transp: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Demo//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261101T000000Z\r\nDTSTART:20261104T090000Z\r\nDTEND:20261104T100000Z\r\nSUMMARY:Dentist\r\n{transp}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let marks = crate::agendas::Marks { id: "a/sam".into(), name: "Sam".into(), theirs: true, busy: true, transparent: true, other_person: true, ..crate::agendas::Marks::default() };
        let (from, to) = (at("2026-11-04T00:00"), at("2026-11-05T00:00"));
        let band = file_occurrences_marked(&write_temp("sam-band.ics", &ics("sam-1", "")), &calendar(), &marks, from, to, &paris(), &[]);
        assert_eq!(band.len(), 1, "the band is read");
        assert!(band[0].busy && band[0].theirs && !band[0].transparent && !band[0].holds_time(), "their busy time, none of yours: {:?}", band[0]);
        assert_eq!(band[0].summary, "Sam", "the agenda's name, nothing of what the event says");
        let free = file_occurrences_marked(&write_temp("sam-free.ics", &ics("sam-2", "TRANSP:TRANSPARENT\r\n")), &calendar(), &marks, from, to, &paris(), &[]);
        assert!(free.is_empty(), "a band its own event marks free is left out");
    }

    /// Security audit, second pass, B-4: an invitation accepted or added keeps
    /// none of what only the person writes: the organizer's lines of Sioul's own
    /// (a tie to a project, a reminder, who takes a child, an area), its ties to a
    /// message or a file, its alarms. An update of the copy keeps the person's own
    /// reminder and ties, and takes none of the message's.
    #[test]
    fn an_invitation_brings_none_of_the_sender_s_own_lines() {
        let me = "me@example.org";
        let invite = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nMETHOD:REQUEST\r\nX-SIOUL-AREA:work\r\nBEGIN:VEVENT\r\nUID:planted-1\r\nSEQUENCE:0\r\nDTSTAMP:20261101T080000Z\r\n\
            DTSTART:20261110T090000Z\r\nDTEND:20261110T100000Z\r\nSUMMARY:Review\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:me@example.org\r\n\
            X-SIOUL-LINK:sioul:project/taxes\r\nX-SIOUL-REMIND;HOW=RING:5\r\nX-SIOUL-TAKEN-BY;CN=Sam:mailto:sam@example.org\r\nLINK;VALUE=URI:mid:secret@example.org\r\n\
            RELATED-TO;VALUE=URI:file:///home/x/notes.md\r\nLINK;VALUE=URI:https://example.org/agenda\r\n\
            BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT5M\r\nDESCRIPTION:Now\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        for kept in [stored(invite), stored_answered(invite, me, "ACCEPTED")] {
            for gone in ["X-SIOUL-LINK", "X-SIOUL-REMIND", "X-SIOUL-TAKEN-BY", "X-SIOUL-AREA", "mid:secret", "file:///", "VALARM", "TRIGGER"] {
                assert!(!kept.contains(gone), "{gone}: {kept}");
            }
            assert!(kept.contains("LINK;VALUE=URI:https://example.org/agenda") && kept.contains("SUMMARY:Review") && kept.contains("X-SIOUL-SEQUENCE:0"), "the rest as sent: {kept}");
        }
        // An update of your copy: your reminder and your tie kept, the message's never taken.
        let copy = stored_answered(invite, me, "ACCEPTED");
        let mine = copy.replace("SUMMARY:Review\r\n", "SUMMARY:Review\r\nX-SIOUL-LINK:sioul:project/mine\r\nX-SIOUL-REMIND:10\r\n");
        let update = invite.replace("SEQUENCE:0", "SEQUENCE:1").replace("DTSTART:20261110T090000Z", "DTSTART:20261110T100000Z").replace("DTEND:20261110T100000Z", "DTEND:20261110T110000Z").replace("DTSTAMP:20261101T080000Z", "DTSTAMP:20261102T080000Z");
        let Answered::Written(updated) = answered_into(&mine, &update, me, "ACCEPTED", &[]) else { panic!("the update written") };
        assert!(updated.contains("DTSTART:20261110T100000Z") && updated.contains("X-SIOUL-LINK:sioul:project/mine") && updated.contains("X-SIOUL-REMIND:10"), "{updated}");
        for gone in ["sioul:project/taxes", "TAKEN-BY", "mid:secret", "VALARM", "HOW=RING"] {
            assert!(!updated.contains(gone), "{gone}: {updated}");
        }
        // An extension's agenda is read as it came (`calendar_objects`, `Came::Extension`); a calendar
        // subscribed to (`Came::Subscribed`) without what only the person writes, as an invitation.
        assert!(kept_as_sent(invite, Came::Extension).contains("X-SIOUL-LINK:sioul:project/taxes") && kept_as_sent(invite, Came::Extension).contains("BEGIN:VALARM"));
        let outside = kept_as_sent(invite, Came::Subscribed);
        for gone in ["sioul:project/taxes", "TAKEN-BY", "mid:secret", "VALARM", "HOW=RING"] {
            assert!(!outside.contains(gone), "{gone}: {outside}");
        }
        assert!(outside.contains("LINK;VALUE=URI:https://example.org/agenda") && outside.contains("SUMMARY:Review") && outside.contains("X-SIOUL-SEQUENCE:0"), "the rest as sent: {outside}");
    }

    /// I/O audit #12: your addresses' cache (`own_in`) is copied under its lock and its
    /// files looked at and read outside it: no statement that holds the lock reads the
    /// configuration or asks a file's time.
    #[test]
    fn the_own_addresses_cache_holds_its_lock_for_copies_only() {
        let source = include_str!("agenda.rs");
        let body = source.split("fn own_in(pass: &crate::files::Pass)").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(!body.contains("let mut kept = OWN.lock()"), "no guard kept across the reads");
        // From each taking of the lock to the end of its statement.
        let statements: Vec<&str> = body.match_indices("OWN.lock()").map(|(at, _)| body[at..].split(';').next().unwrap()).collect();
        assert_eq!(statements.len(), 3, "a copy, a look's time renewed, a reading kept: {statements:?}");
        // The configuration's time taken before it is read (R97-8).
        assert!(body.find("let config_time = time(&path)").unwrap() < body.find("Config::load(&path)").unwrap());
        for statement in statements {
            for io in ["Config::load(", "time(", "metadata(", "read_to_string("] {
                assert!(!statement.contains(io), "{io} under the lock: {statement}");
            }
        }
    }
}
