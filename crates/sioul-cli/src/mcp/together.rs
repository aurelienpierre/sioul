// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `find_time` (shared availability, design §7.2): when the person and the
//! people asked are free at once, read only. Up to three times for a length,
//! or the free stretches of a window, each with whom it rests on; never
//! anyone's busy blocks, titles or agenda. A person closed to agents (their
//! own switch) is not read: named as kept from the agent, the times resting
//! on the others alone. A card that is none of the person's people has no
//! switch: its time is not read for an agent either.

use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::together::{self, Basis, Known, Who, Why};
use std::collections::BTreeMap;

/// The longest window asked: sixty days.
const MOST_DAYS: i64 = 60;

/// A local day and time ("2026-12-15T09:00", or a day: its midnight) as Unix seconds.
fn instant(text: &str, zone: &jiff::tz::TimeZone) -> Option<i64> {
    let at: jiff::civil::DateTime = if text.contains('T') { text.parse().ok()? } else { text.parse::<jiff::civil::Date>().ok()?.at(0, 0, 0, 0) };
    at.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// A moment for the agent: "2026-12-15T09:00", the person's time zone.
fn local(seconds: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(zone.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}

/// Whom a time rests on, as the agent reads it: each other person by
/// address, and how (read, perhaps, not read, kept from you, cannot come).
fn rests_on(found: &[(Who, Basis)], uri: &dyn Fn(&Who) -> String) -> Vec<Value> {
    found
        .iter()
        .map(|(who, basis)| {
            let how = match basis {
                Basis::Read { .. } => "read",
                Basis::Unread { why: Why::Kept } => "kept from you",
                Basis::Unread { .. } => "not read",
            };
            json!({ "who": uri(who), "rests": how })
        })
        .collect()
}

/// A kept event's time as agents' answers count it: from the hour it starts
/// in to the hour after it ends.
pub(super) fn widened(start: i64, end: i64) -> (i64, i64) {
    (start.div_euclid(3600) * 3600, (end + 3599).div_euclid(3600) * 3600)
}

/// A free stretch as agents read it: rounded inward to quarters of an hour,
/// none when less than half an hour is left.
pub(super) fn rounded(span: together::Span) -> Option<together::Span> {
    let (start, end) = ((span.start + 899).div_euclid(900) * 900, span.end.div_euclid(900) * 900);
    (end - start >= 1800).then_some(together::Span { start, end, ..span })
}

pub fn find_time(s: &Session, args: &Args) -> Result<Answer, String> {
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let who = args.list("who")?;
    let from = args.moment("from")?.ok_or("“from” is needed: the window's start, as 2026-12-15 or 2026-12-15T09:00.")?;
    let to = args.moment("to")?.ok_or("“to” is needed: the window's end, as 2026-12-29 or 2026-12-29T20:00.")?;
    let (from, to) = (instant(&from, &zone).ok_or("“from” is a day or a day and a time.")?, instant(&to, &zone).ok_or("“to” is a day or a day and a time.")?);
    if to <= from || to - from > MOST_DAYS * 86_400 {
        return Err(format!("The window is at most {MOST_DAYS} days long, its end after its start."));
    }
    if to <= stamp {
        return Err("The window is wholly past: times are found from now on.".into());
    }
    let minutes = if args.has("minutes") { Some(args.number("minutes", 60, 5, 24 * 60)?) } else { None };
    // Everyone named is known here, before anything is read.
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let mut asked: Vec<Who> = Vec::new();
    for text in &who {
        let found = Who::parse(text).ok_or_else(|| format!("“who” takes me, people (sioul:person/<id>) and cards (sioul:contact/<UID>); not “{}”.", one_line(text)))?;
        // A card kept from agents answers as one that is not here (review 29 R29-15).
        let known = match &found {
            Who::Me => true,
            Who::Person(id) => persons.get(id).is_some(),
            Who::Card(uid) => loaded.contacts.iter().any(|c| c.uid == *uid) && consent.allows(&sioul_core::links::contact_uri(uid)),
        };
        if !known {
            return Err(format!("“{}” is nobody here; persons and search_contacts give their addresses.", one_line(text)));
        }
        if !asked.contains(&found) {
            asked.push(found);
        }
    }
    // The person and at least one other (review 29 R29-5): one person's free stretches alone would be
    // the exact shape of their busy time.
    if !asked.contains(&Who::Me) || asked.len() < 2 {
        return Err("“who” holds me and at least one other person: times are found for the person with others, never for one person alone.".into());
    }
    let read_from = from.min(stamp) - 86_400;
    // The person's own events kept from agents still hold their time, widened to whole hours, so that
    // no answer gives their times (review 29 R29-5).
    let all: Vec<sioul_core::agenda::Occurrence> = sioul_core::agenda::occurrences(read_from, to + 86_400)
        .into_iter()
        .map(|mut o| {
            if !consent.allows(&sioul_core::links::event_uri(&o.uid)) {
                (o.start, o.end) = widened(o.start, o.end);
            }
            o
        })
        .collect();
    let collections = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars);
    let agendas: Vec<sioul_core::agendas::Agenda> = sioul_core::agendas::all(&s.config).into_iter().map(|a| a.with_persons(&persons)).collect();
    let owners = together::owners(&agendas, &sioul_core::agendas::addresses(&collections, &s.config), &loaded.contacts, &persons);
    let read = sioul_core::agendas::last_read(&collections, &s.config);
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
    let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
    let settings = sioul_core::plan::Settings::of_hours(&s.config.day_hours(), sioul_core::areas::TaskAreas::usual())
        .with_needs(&needs, BTreeMap::new())
        .with_days(sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path()))
        .with_for_you(&s.config.for_you, &overrides.for_you)
        // The blocks tasks are pinned to, as the plan reads them (review 29 R29-17).
        .with_pins(sioul_core::blocks::Blocks::of(&all, &loaded.tasks, stamp, &zone));
    let mut known: Vec<Known> = Vec::new();
    for who in &asked {
        known.push(match who {
            Who::Me => together::mine(&settings, &all, (from, to), &zone, now.date()),
            // Another person: read only once they are open to agents (their own switch); a card that is none of the people has none.
            Who::Person(id) if persons.get(id).is_some_and(|p| p.agents) => {
                let sources: Vec<(String, Option<i64>)> = owners.get(who).cloned().unwrap_or_default().into_iter().map(|p| { let at = read.get(&p).copied().flatten(); (p, at) }).collect();
                together::theirs(who.clone(), &sources, &all, (from, to))
            }
            _ => Known::unread(who.clone(), Why::Kept),
        });
    }
    let uri = |who: &Who| match who {
        Who::Me => "me".to_string(),
        Who::Person(id) => sioul_core::persons::uri(id),
        Who::Card(uid) => sioul_core::links::contact_uri(uid),
    };
    let others: Vec<(Who, Basis)> = known.iter().filter(|k| k.who != Who::Me).map(|k| (k.who.clone(), k.basis)).collect();
    let Some(minutes) = minutes else {
        // The free stretches of the window: the time free for everyone counted.
        // Rounded inward to quarters, under half an hour left out (review 29 R29-5).
        let free: Vec<together::Span> = together::free(&known, (from.max(stamp), to)).into_iter().filter_map(rounded).collect();
        let lines: Vec<String> = free.iter().map(|f| format!("{} – {}{}", local(f.start, &zone), local(f.end, &zone), if f.sure { "" } else { " (not sure)" })).collect();
        let text = if lines.is_empty() { "No time free for everyone in that window.".to_string() } else { lines.join("\n") };
        return Ok(Answer { text, data: json!({ "free": free.iter().map(|f| json!({ "start": local(f.start, &zone), "end": local(f.end, &zone), "sure": f.sure })).collect::<Vec<_>>(), "rests_on": rests_on(&others, &uri) }) });
    };
    let near = args.list("near").ok().filter(|n| n.len() == 2).and_then(|n| Some((n[0].parse::<u8>().ok()?, n[1].parse::<u16>().ok()?)));
    let request = together::Request {
        window: (from, to),
        minutes: u32::try_from(minutes).unwrap_or(60),
        before: u32::try_from(args.number("before", 0, 0, 24 * 60)?).unwrap_or(0),
        after: u32::try_from(args.number("after", 0, 0, 24 * 60)?).unwrap_or(0),
        work: args.text("hours")?.is_some_and(|h| h.trim().eq_ignore_ascii_case("work")),
        near,
        keep: None,
        ignore: Vec::new(),
    };
    let mut work_hours = Vec::new();
    let mut day = jiff::Timestamp::from_second(from).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or(now.date());
    while day.to_zoned(zone.clone()).is_ok_and(|z| z.timestamp().as_second() < to) {
        work_hours.extend(settings.hours_on(day, &zone).into_iter().filter(|h| h.2.work).map(|h| (h.0, h.1)));
        let Ok(next) = day.tomorrow() else { break };
        day = next;
    }
    let found = together::find(&request, &known, &work_hours, stamp, &zone);
    let times: Vec<Value> = found.times.iter().map(|t| json!({ "start": local(t.start, &zone), "end": local(t.end, &zone), "sure": t.sure, "in_work_hours": t.in_work_hours, "cannot": t.cannot.iter().filter_map(|id| Who::parse(id)).map(|w| uri(&w)).collect::<Vec<_>>() })).collect();
    let mut lines: Vec<String> = found.times.iter().map(|t| format!("{} – {}{}{}", local(t.start, &zone), local(t.end, &zone), if t.sure { "" } else { " (not sure)" }, if t.in_work_hours && !request.work { " (during work)" } else { "" })).collect();
    if lines.is_empty() {
        lines.push("No time fits in that window.".into());
    }
    let kept: Vec<String> = others.iter().filter(|(_, b)| matches!(b, Basis::Unread { why: Why::Kept })).map(|(w, _)| uri(w)).collect();
    if !kept.is_empty() {
        lines.push(format!("Not read, kept from you: {}; the times rest on the others alone.", kept.join(", ")));
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "times": times, "rests_on": rests_on(&others, &uri), "wider": found.wider.map(|(a, b)| json!({ "from": local(a, &zone), "to": local(b, &zone) })) }) })
}
