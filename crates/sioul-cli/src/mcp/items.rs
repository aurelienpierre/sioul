// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Events and tasks, read and changed one by one (25 October 2026): get by
//! address, update (time, title, place, calendar or list, reminder,
//! margins, status), move, delete, and a task made an appointment or an
//! appointment a task. The window's own ways: an event's lines changed as
//! its editor changes them (`agenda::apply`), a task's as its form does
//! (`tasks::apply`), a move through the move journal (`vdir::move_item`),
//! a conversion as the agenda's (`appointments`), never twice, never lost.
//!
//! Refused as in the window: a meeting with others (a guest who is not you, or an organizer who is not you beside a guest)
//! is never moved nor deleted, since its server would cancel it for them;
//! a calendar or a list that can only be read is never written. Refused as
//! for every agent: nothing kept from agents is found, nothing is changed in
//! a project closed to them (`access`, `Consent`).
//!
//! Each change is said in the window, with Undo, for as long as its files
//! stay as the agent left them (`agentwrites`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use super::access;
use super::mask;
use super::read::{self, Desk};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::Zoned;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use sioul_core::agenda::{self, EventEdit};
use sioul_core::agentwrites::{FileChange, Said};
use sioul_core::appointments;
use sioul_core::checklist::{self, Mark};
use sioul_core::consent::Consent;
use sioul_core::links::{self, Loaded};
use sioul_core::tasks::{self, Status, Task, TaskEdit};
use sioul_core::vdir::{self, Collection, Kind};
use std::path::{Path, PathBuf};

/// An event found for an agent: its file, its calendar, its text, its UID.
pub(super) struct Found {
    pub(super) path: PathBuf,
    pub(super) calendar: Collection,
    pub(super) text: String,
    pub(super) uid: String,
}

/// An event by its address (`sioul:event/<UID>`) or its UID, in any
/// calendar; refused when it is kept from agents, or the block of a task kept from them.
pub(super) fn find_event(consent: &Consent, wanted: &str) -> Result<Found, String> {
    let wanted = wanted.trim();
    let uid = if wanted.starts_with("sioul:event/") { links::id_of(wanted) } else { wanted.to_string() };
    let gone = || format!("No event “{}” here: agenda and find give events' addresses (sioul:event/…).", one_line(wanted));
    // A calendar you may write first: a twin in a subscribed copy, read only, is never the one changed.
    let mut calendars = vdir::collections(Kind::Calendars);
    calendars.sort_by_key(|c| (c.account == vdir::SUBSCRIBED, c.read_only));
    for calendar in calendars {
        for path in calendar.items() {
            let Ok(text) = crate::files::read_to_string(&path) else { continue };
            if !text.contains("BEGIN:VEVENT") || appointments::uid_in(&path) != uid {
                continue;
            }
            let task = sioul_core::lines::unfold(&text).iter().find(|l| sioul_core::lines::name(l) == sioul_core::blocks::TASK).map(|l| sioul_core::lines::value(l).trim().to_string()).unwrap_or_default();
            if !consent.allows(&links::event_uri(&uid)) || (!task.is_empty() && !consent.allows(&links::task_uri(&task))) {
                return Err(access::kept("This event"));
            }
            return Ok(Found { path, calendar, text, uid });
        }
    }
    Err(gone())
}

/// Whether something in these projects may be changed for an agent: each open; in none, while things outside projects are open.
pub(super) fn may_change(consent: &Consent, uri: &str) -> Result<(), String> {
    // Health kept from agents (the person's errands, their steps and blocks, while their own
    // health is closed; a household member's while theirs is): never written for an agent,
    // whatever its projects.
    if consent.is_health(uri) {
        return Err(access::kept(if uri.starts_with("sioul:event/") { "This event" } else { "This task" }));
    }
    let projects = consent.projects_of(uri);
    if let Some(closed) = projects.iter().find(|p| consent.knows(p) && !consent.is_open(p)) {
        return Err(access::closed_project(closed));
    }
    if consent.allows_projects(projects.iter().map(String::as_str)) { Ok(()) } else { Err(access::OUTSIDE_CLOSED.into()) }
}

/// A change said in the window, with Undo while its files stay as they are now.
pub(super) fn say_in_window(line: String, files: Vec<FileChange>) {
    let said = Said { at: sioul_core::zone::now().timestamp().as_millisecond(), line, files };
    if let Err(e) = sioul_core::agentwrites::note(&said) {
        eprintln!("sioul mcp: {e}");
    }
}

/// The calendar named ("account/id") that takes events; "": the agenda's usual one.
fn calendar_named(id: &str, s: &Session) -> Result<Collection, String> {
    if id.is_empty() {
        return agenda::default_calendar().ok_or_else(|| s.tr.text("dav-no-calendar", None));
    }
    vdir::collections(Kind::Calendars)
        .into_iter()
        .find(|c| format!("{}/{}", c.account, c.id) == id && !c.read_only && c.takes("VEVENT"))
        .ok_or_else(|| format!("No calendar “{}” takes events here (account/id).", one_line(id)))
}

fn event_json(found: &Found, edit: &EventEdit, s: &Session) -> Value {
    json!({
        "uri": links::event_uri(&found.uid),
        "uid": found.uid,
        "title": edit.title,
        "start": edit.start,
        "end": edit.end,
        "all_day": edit.all_day,
        "location": edit.location,
        // Whole, their lists where they are written; `checklist`, each item with the number check_item takes.
        "notes": edit.notes,
        "checklist": checklist_json(&edit.notes),
        "repeat": edit.repeat,
        "every": edit.every.max(1),
        "remind": edit.remind,
        "before": edit.margins.before,
        "after": edit.margins.after,
        "calendar": format!("{}/{}", found.calendar.account, found.calendar.id),
        "calendar_name": found.calendar.label(&s.config, &s.tr),
        "read_only": found.calendar.read_only,
        "with_others": agenda::with_others(&found.text),
        // Its guests as the rule reads them, never an email alarm's recipient (review of 36002ea, low 26).
        "guests": agenda::guests(&found.text),
        "task_block": appointments::block_of(&found.text, ""),
        // It counts as time for you (docs/areas.md, "Time for you"): an appointment all the same;
        // a meeting with others keeps it in the person's own file.
        "for_you": edit.for_you,
    })
}

/// An event as get_event shows it (`event_shown`).
pub(super) struct Shown<'a> {
    /// Its form in the person's time zone: a meeting's own time from the
    /// person's own file, its time kept around it from the legs the agent
    /// may see, its notes masked.
    pub(super) edit: EventEdit,
    /// Its own clock ("" the person's time zone), and its times there.
    pub(super) clock: String,
    clock_start: String,
    clock_end: String,
    shown_legs: Vec<&'a sioul_core::agenda::EventRef>,
    kept_legs: Vec<&'a sioul_core::agenda::EventRef>,
}

/// An event as an agent reads it, `get_event` and `update_event` alike: a
/// field given back as it reads then changes nothing.
pub(super) fn event_shown<'a>(s: &Session, loaded: &'a Loaded, consent: &Consent, found: &Found) -> Result<Shown<'a>, String> {
    let zone = sioul_core::zone::current();
    // Its times in the person's time zone; its own clock, and its times there, beside.
    let read = agenda::edit_of_text(&found.text, &zone).ok_or("This event's file does not read.")?;
    let (clock, clock_start, clock_end) = (read.clock.clone(), read.start.clone(), read.end.clone());
    let mut edit = agenda::on_zone(read, &zone);
    // A meeting with others: yours about it as your own file keeps it (`own_time`), as the
    // window, the plan and the reminders read it (review of part 4, later 3).
    if agenda::with_others(&found.text)
        && let Some(own) = sioul_core::own_time::current().events.get(&found.uid)
    {
        (edit.margins, edit.demands, edit.remind, edit.for_you) = (own.margins(), own.demands, own.remind.clone(), own.for_you);
    }
    // A meeting's place pointer: in the person's own store (`meeting_lines`), never in the meeting.
    if agenda::with_others(&found.text) {
        edit.place = Some(agenda::place_of(&sioul_core::meeting_lines::merged(&found.text))).filter(|p| !p.is_empty());
    }
    // Its time kept before and after from the legs the agent may see (part E3, `anchors::mark`),
    // else its own (D18): a leg kept from agents counts for nothing here (review of 4d7bab4, later 13).
    let reference = loaded.events.iter().find(|e| e.uid == found.uid);
    let legs = sioul_core::anchors::legs_of(&found.uid, &loaded.events);
    let (shown_legs, kept_legs): (Vec<&sioul_core::agenda::EventRef>, Vec<&sioul_core::agenda::EventRef>) = legs.into_iter().partition(|l| consent.allows(&links::event_uri(&l.uid)));
    if let Some((start, end)) = agenda::first_times(&found.text, &zone).filter(|_| !edit.all_day && !shown_legs.is_empty()) {
        let own = agenda::Occurrence { uid: found.uid.clone(), start, end, margins: edit.margins, recurring: reference.is_some_and(|r| r.recurring), ..agenda::Occurrence::default() };
        let mut read: Vec<agenda::Occurrence> = vec![own];
        read.extend(shown_legs.iter().map(|l| agenda::Occurrence { uid: l.uid.clone(), start: l.start, end: l.end, anchor: l.anchor.clone(), cancelled: l.cancelled, recurring: l.recurring, ..agenda::Occurrence::default() }));
        sioul_core::anchors::mark(&mut read);
        edit.margins = read[0].margins;
    }
    // Its notes as an agent reads any text: a code or a password in them masked, as `agenda` masks them.
    edit.notes = masked_notes(s, &edit.notes);
    Ok(Shown { edit, clock, clock_start, clock_end, shown_legs, kept_legs })
}

pub fn get_event(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let found = find_event(&consent, &args.needed("event")?)?;
    let zone = sioul_core::zone::current();
    let Shown { edit, clock, clock_start, clock_end, shown_legs, kept_legs } = event_shown(s, &loaded, &consent, &found)?;
    let reference = loaded.events.iter().find(|e| e.uid == found.uid);
    let mut data = event_json(&found, &edit, s);
    // Every field of the event, as update_event and add_event take them (the standing rule of 12 December 2026).
    data["fields"] = Value::Object(super::fields::event_record(s, &consent, &loaded.world(), &found, &edit, &clock));
    // A card kept from agents: its words neither (review 33 R33-4).
    data["location"] = json!(super::fields::location_shown(&consent, edit.place.as_ref(), &edit.location));
    // Whose agenda it is, as `agenda` says it (24 November 2026): another person's reminds the
    // person of nothing, whatever `remind` says (review of 3346ff96).
    let agenda = sioul_core::agendas::agenda_of(&found.calendar, &s.config);
    let named = matches!(agenda.whose, sioul_core::agendas::Whose::Child | sioul_core::agendas::Whose::Partner | sioul_core::agendas::Whose::Parent | sioul_core::agendas::Whose::Someone);
    data["whose"] = json!(if named { agenda.whose.id() } else { "" });
    data["whose_said"] = json!(agenda.whose_words(&s.tr));
    // By your own answer, as `agenda` says it (`Occurrence::another_persons`): an invitation there that you declined or left unanswered stays theirs.
    let own = agenda::own_addresses();
    let accepted = agenda::participants(&found.text).iter().any(|p| matches!(p.answer.as_str(), "accepted" | "tentative") && own.iter().any(|o| o.trim().eq_ignore_ascii_case(p.address.trim())));
    data["another_persons"] = json!(agenda.whose.another_person() && !accepted);
    data["clock"] = json!(clock);
    if !clock.is_empty() {
        data["clock_start"] = json!(clock_start);
        data["clock_end"] = json!(clock_end);
    }
    // The task that prepares it, with its steps and list, when the agent may see it (`pairs`).
    data["preparation"] = reference.and_then(|e| sioul_core::pairs::preparation_of(&loaded.tasks, e)).filter(|t| consent.allows(&links::task_uri(&t.uid))).map_or(Value::Null, |t| Value::String(links::task_uri(&t.uid)));
    // Its legs (part E), those kept from agents counted, never named; or, for a leg, the
    // appointment it is before or after.
    data["legs"] = Value::Array(shown_legs.into_iter().filter_map(|l| leg_json(l, &zone)).collect());
    data["legs_kept_back"] = json!(kept_legs.len());
    // What a leg is before or after, only when the agent may see that appointment (review of ab7daa4, M2).
    if let Some(anchor) = sioul_core::anchors::parse(&found.text).filter(|a| consent.allows(&links::event_uri(&a.appointment))) {
        data["leg_of"] = json!({ "event": links::event_uri(&anchor.appointment), "side": anchor.side, "timetable": anchor.timetable, "unconfirmed": anchor.unconfirmed.is_some(), "way": sioul_core::anchors::way_of(&found.text).map_or("", sioul_core::anchors::Way::id) });
    }
    let mut when = if edit.start == edit.end { edit.start.clone() } else { format!("{} – {}", edit.start, edit.end) };
    if !clock.is_empty() {
        when = format!("{when} ({clock_start} – {clock_end} {clock})");
    }
    let kept = access::left_out(kept_legs.len()).map(|l| format!("\n{l}")).unwrap_or_default();
    Ok(Answer { text: format!("{} · {when} · {}  <{}>{kept}", one_line(&edit.title), data["calendar_name"].as_str().unwrap_or_default(), links::event_uri(&found.uid)), data })
}

/// A leg as get_event gives it: its address, title, times, side, and whether its timetable was not checked.
fn leg_json(leg: &sioul_core::agenda::EventRef, zone: &TimeZone) -> Option<Value> {
    let text = crate::files::read_to_string(&leg.key).ok()?;
    let edit = agenda::on_zone(agenda::edit_of_text(&text, zone)?, zone);
    let anchor = sioul_core::anchors::parse(&text)?;
    Some(json!({ "uri": links::event_uri(&leg.uid), "title": edit.title, "start": edit.start, "end": edit.end, "side": anchor.side, "timetable": anchor.timetable, "unconfirmed": anchor.unconfirmed.is_some(), "way": sioul_core::anchors::way_of(&text).map_or("", sioul_core::anchors::Way::id) }))
}

/// A number of minutes given, 0 to a day; none when absent.
fn minutes(args: &Args, name: &str) -> Result<Option<u32>, String> {
    Ok(args.has(name).then(|| args.number(name, 0, 0, 1440)).transpose()?.map(|m| m as u32))
}

/// Refuses a text an agent gives back holding one of the masks' own marks
/// ("[code hidden]", "[link hidden]", the password sentence, "[IBAN …"): it
/// was shown the masked text, and writing it would put the marks in the
/// person's event or task and erase what they hide (second review of
/// leaks-money, item 3). The hidden parts are changed in the window.
fn refuse_marks(args: &Args, fields: &[&str]) -> Result<(), String> {
    fn strings<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
        match value {
            Value::String(s) => out.push(s),
            Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
            Value::Object(map) => map.values().for_each(|v| strings(v, out)),
            _ => {}
        }
    }
    for field in fields {
        let mut found = Vec::new();
        if let Some(value) = args.raw(field) {
            strings(value, &mut found);
        }
        if let Some(mark) = found.iter().find_map(|text| mask::mark_in(text)) {
            return Err(format!("“{field}” holds “{mark}”, what Sioul hides from agents: written, it would replace what it hides. Give the text without it, or leave “{field}” as it is; the hidden parts are changed in Sioul's window."));
        }
    }
    Ok(())
}

/// The arguments, each of `names` an agent gave back as `record` reads it, or
/// masked as it went out (`mask::json`), left out: the person's own text
/// stays as it is (review 82). `notes`, the person's own, take back the
/// lines given as read, masked (`notes_unmasked`). Any other of them holding a mask's mark is
/// refused (`refuse_marks`), nothing written.
fn named_as_read(s: &Session, args: &Args, names: &[&str], record: &serde_json::Map<String, Value>, notes: &str) -> Result<serde_json::Map<String, Value>, String> {
    let mut named = args.joined(serde_json::Map::new());
    for name in names {
        if let (Some(given), Some(read)) = (named.get(*name), record.get(*name))
            && (given == read || *given == mask::json(read.clone()))
        {
            named.remove(*name);
        }
    }
    if let Some(given) = named.get("notes").and_then(Value::as_str) {
        let given = super::tools::text_lines(given);
        // The ticks of the items still there stay, looked for in the agent's own words alone.
        let ticked = checklist::with_ticks(notes, given.trim_end(), &hidden_lines(s, notes));
        let own = notes_unmasked(s, &ticked, notes)?;
        named.insert("notes".into(), json!(own));
    }
    // The notes are checked already: a mark they still hold is the person's own words.
    refuse_marks(&Args::of(&named), &names.iter().copied().filter(|n| *n != "notes").collect::<Vec<_>>())?;
    Ok(named)
}

pub fn update_event(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let found = find_event(&consent, &args.needed("event")?)?;
    may_change(&consent, &links::event_uri(&found.uid))?;
    let notes = agenda::edit_of_text(&found.text, &sioul_core::zone::current()).map(|e| e.notes).unwrap_or_default();
    let moved = notes_from_fields(s, args, &notes)?;
    let args = &Args::of(&moved);
    // What the agent reads of it (`get_event`'s `fields`): a field given back as it reads changes nothing.
    let given = super::fields::given(args)?;
    let shown = event_shown(s, &loaded, &consent, &found)?;
    let record = super::fields::event_record(s, &consent, &loaded.world(), &found, &shown.edit, &shown.clock);
    // Its title, place and notes given back as they were read, masked: as they are (review 82).
    let named = named_as_read(s, args, &["title", "location", "notes"], &record, &notes)?;
    let lists = lists_said(s, args, &notes);
    let args = &Args::of(&named);
    // What it is for (16u): the person's own word, in their own file (`own_time`) for any
    // event, never the event's file. Checked first, written last: a call refused for the
    // rest leaves the person's file as it was (review 6, R6-2).
    let mut given = given;
    let area = match given.as_mut().and_then(|g| g.remove("area")) {
        Some(value) if record.get("area") != Some(&value) => {
            // Another person's own event: what it is for is theirs, as on its card.
            if sioul_core::agendas::agenda_of(&found.calendar, &s.config).whose.another_person() && !agenda::with_others(&found.text) {
                return Err("This event is another person's own: what it is for is theirs to say, as on its card.".into());
            }
            let area = super::fields::area_given(&value)?;
            // Its agenda's area said again: none of the person's own.
            Some(if area == sioul_core::agendas::agenda_of(&found.calendar, &s.config).area.id() { String::new() } else { area })
        }
        _ => None,
    };
    // Self-care or chore (card-unity step 7): the person's own word, in their own file as the
    // area; one that does not repeat says it for itself (`meaning`), a repeating one for each of
    // its times (`meaning_on`), whether it repeats read as the agenda reads it (review 38 R38-4).
    // Unsaid passes on either kind, so that a word an older write left can be taken away (R38-1);
    // only a word said on the wrong kind is refused. Checked first, written last, as the area.
    let recurring = agenda::repeats_in(&found.text);
    let theirs = sioul_core::agendas::agenda_of(&found.calendar, &s.config).whose.another_person() && !agenda::with_others(&found.text);
    // What the person's own file holds of it: a repeating event's record reads "" for a word an
    // older write left, which "" takes away all the same (docs/mcp.md; review 39 R39-9).
    let stored = sioul_core::own_time::load(&sioul_core::own_time::default_path()).events.get(&found.uid).cloned().unwrap_or_default();
    let meaning = match given.as_mut().and_then(|g| g.remove("meaning")) {
        Some(value) if record.get("meaning") != Some(&value) || (value.as_str() == Some("") && !stored.meaning.is_empty()) => {
            if theirs {
                return Err("This event is another person's own: self-care or chore is theirs to say, as on its card.".into());
            }
            let meaning = super::fields::meaning_given(&value)?;
            if recurring && !meaning.is_empty() {
                return Err("A repeating event says self-care or chore for one of its times: “meaning_on” {\"<rid>\": \"care\"}. Nothing was written.".into());
            }
            Some(meaning)
        }
        _ => None,
    };
    let meaning_on = match given.as_mut().and_then(|g| g.remove("meaning_on")) {
        Some(value) if record.get("meaning_on") != Some(&value) => {
            if theirs {
                return Err("This event is another person's own: self-care or chore is theirs to say, as on its card.".into());
            }
            let said = super::fields::meaning_on_given(&value, &found.text)?;
            if !recurring && said.as_ref().is_some_and(|times| times.iter().any(|(_, word)| !word.is_empty())) {
                return Err("“meaning_on” says one time of a repeating event; this one does not repeat: “meaning”. Nothing was written.".into());
            }
            Some(said)
        }
        _ => None,
    };
    if area.is_none() && meaning.is_none() && meaning_on.is_none() {
        return update_event_rest(s, args, &loaded, &consent, found, &record, given, lists);
    }
    let more = args.given().iter().any(|name| !matches!(*name, "event" | "fields")) || given.as_ref().is_some_and(|g| g.iter().any(|(k, v)| record.get(k) != Some(v)));
    let uid = found.uid.clone();
    let title = agenda::edit_of_text(&found.text, &sioul_core::zone::current()).map(|e| e.title).unwrap_or_default();
    let path = sioul_core::own_time::default_path();
    // The person's own file checked before the event's is written: one that does not read
    // refuses the whole call, nothing written (review 39 R39-3); so is a time's word that a
    // later Sioul's shape would refuse (R39-1).
    sioul_core::own_time::writable(&path).map_err(|_| OWN_UNREADABLE.to_string())?;
    if let Some(Some(times)) = &meaning_on {
        let mut probe = stored.clone();
        for (rid, word) in times {
            probe = probe.with_meaning(true, rid, word)?;
        }
    }
    let rest = if more { Some(update_event_rest(s, args, &loaded, &consent, found, &record, given, lists)?) } else { None };
    let was = crate::files::read_to_string(&path).ok();
    // The entry as the file holds it under its lock: the rest may have written the meeting's own
    // time there, the window another field (review 38 R38-9). Each time through `with_meaning`,
    // the others kept (R38-5); null takes every time's away.
    let (_, changed) = sioul_core::own_time::try_update(&path, &uid, |mine| {
        let mine = mine.cloned().unwrap_or_default();
        let mut new = sioul_core::own_time::Own { area: area.clone().unwrap_or_else(|| mine.area.clone()), ..mine };
        if let Some(meaning) = &meaning {
            new.meaning = meaning.clone();
        }
        match &meaning_on {
            Some(Some(times)) => {
                for (rid, word) in times {
                    new = new.with_meaning(true, rid, word)?;
                }
            }
            Some(None) => new.meaning_on = sioul_core::own_time::MeaningOn::default(),
            None => {}
        }
        Ok((new != sioul_core::own_time::Own::default()).then_some(new))
    })?;
    if changed {
        say_in_window(s.say("agent-event-changed", &[("title", one_line(&title))]), vec![FileChange::of(&path, was)]);
    }
    Ok(match rest {
        // The rest changed nothing: the area alone says the answer.
        Some(answer) if !changed || answer.data["changed"] != json!(false) => answer,
        _ => {
            let text = if changed { s.say("agent-event-changed", &[("title", one_line(&title))]) } else { "Nothing changed: the event already says so.".into() };
            Answer { text, data: json!({ "uri": links::event_uri(&uid), "changed": changed, "sent": false }) }
        }
    })
}

/// `update_event` past what it is for: the tasks before it, a meeting's own
/// time, categories in the person's own file, then the event's own fields.
#[allow(clippy::too_many_arguments)]
fn update_event_rest(s: &Session, args: &Args, loaded: &Loaded, consent: &Consent, found: Found, record: &serde_json::Map<String, Value>, given: Option<serde_json::Map<String, Value>>, lists: Vec<String>) -> Result<Answer, String> {
    let mut given = given;
    // The tasks to do before it (« À faire avant », creation design §6): tied and untied at
    // the tasks' end (a meeting's file is never written), whatever its calendar. Checked
    // first, written once the rest of the call is accepted (review 7, S7), from the event's
    // file as it is then.
    let before = match given.as_mut().and_then(|g| g.remove("before")) {
        Some(value) if record.get("before") != Some(&value) => Some(super::fields::before_given(consent, &value)?),
        _ => None,
    };
    let Some(before) = before else { return update_event_fields(s, args, loaded, consent, found, record, given, lists) };
    before_checked(s, consent, &loaded.events, &found.uid, &before)?;
    let more = args.given().iter().any(|name| !matches!(*name, "event" | "fields")) || given.as_ref().is_some_and(|g| g.iter().any(|(k, v)| record.get(k) != Some(v)));
    let uid = found.uid.clone();
    let title = agenda::edit_of_text(&found.text, &sioul_core::zone::current()).map(|e| e.title).unwrap_or_default();
    let rest = if more { Some(update_event_fields(s, args, loaded, consent, found, record, given, lists)?) } else { None };
    let files = before_written(s, consent, &loaded.events, &uid, &before)?;
    let changed = !files.is_empty();
    if changed {
        say_in_window(s.say("agent-event-changed", &[("title", one_line(&title))]), files);
    }
    Ok(match rest {
        Some(answer) if !changed || answer.data["changed"] != json!(false) => answer,
        _ => {
            let text = if changed { s.say("agent-event-changed", &[("title", one_line(&title))]) } else { "Nothing changed: the event already says so.".into() };
            Answer { text, data: json!({ "uri": links::event_uri(&uid), "changed": changed, "sent": false }) }
        }
    })
}

/// The words of a `frees` refused for the task `u` (`tasks::frees_written`): one asked that
/// can take no wait, or one taken away whose line sits where it can only be read (review 9 N9-c).
fn frees_refused(asked: &[String], u: &str) -> String {
    // A file that did not read comes as "UID: why": said as the task asked's.
    if asked.iter().any(|a| a == u || u.starts_with(&format!("{a}: "))) || u.contains(": ") {
        format!("“frees”: “{}” can take no wait (its list and this one only read or Google Tasks), or is no longer there.", one_line(u))
    } else {
        format!("“frees”: the wait of “{}” is held in a list only read: it cannot be taken away.", one_line(u))
    }
}

/// What `before_written` would refuse, checked before anything is written
/// (review 7, S7): each task untied or tied one the agent may change and the
/// pairing accepts, on the files as they are now.
pub(super) fn before_checked(s: &Session, consent: &Consent, events: &[agenda::EventRef], event_uid: &str, asked: &[String]) -> Result<(), String> {
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let found = find_event(consent, event_uid)?;
    let reference = agenda::event_ref(&found.text, &found.path.display().to_string(), &zone).ok_or("This event's file does not read.")?;
    let all = tasks::all(&zone);
    let tied: Vec<String> = sioul_core::pairs::preparations_of(&all, &reference).into_iter().map(|t| t.uid.clone()).filter(|u| consent.allows(&links::task_uri(u))).collect();
    for gone in tied.iter().filter(|u| !asked.contains(u)) {
        let Some(task) = all.iter().find(|t| t.uid == *gone) else { continue };
        may_change(consent, &links::task_uri(gone))?;
        sioul_core::pairs::untie(task, &found.uid, Some(&event_file(&found)), &now).map_err(|r| r.said(&s.tr))?;
    }
    // A repeating event's tasks before it are tied one time at a time, and listed by that time:
    // `before` on the series would tie its next time, never listed here again, and tied once more
    // at each call (review 7 N8). Refused with the way that works.
    if reference.recurring && asked.iter().any(|u| !tied.contains(u)) {
        return Err("A repeating event's tasks before it are tied one time at a time: use attach_to_event with the task, the event and its `occurrence`.".into());
    }
    for new in asked.iter().filter(|u| !tied.contains(u)) {
        may_change(consent, &links::task_uri(new))?;
        sioul_core::pairs::attach_turn(&all, new, &event_file(&found), None, events, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|r| r.said(&s.tr))?;
    }
    Ok(())
}

/// An event's needs, sums to pay and categories written in the person's own file
/// (`home` the own file: an event that may not take them), each when given:
/// the file's change, for Undo; none when nothing changed.
fn own_written(found: &Found, home: sioul_core::event_categories::Home, needs: Option<&[sioul_core::supplyneeds::Need]>, pays: Option<&[sioul_core::pay::Pay]>, categories: Option<&[String]>) -> Result<Vec<FileChange>, String> {
    if needs.is_none() && pays.is_none() && categories.is_none() {
        return Ok(Vec::new());
    }
    let path = sioul_core::own_time::default_path();
    let was = crate::files::read_to_string(&path).ok();
    let mut changed = false;
    if let Some(needs) = needs {
        changed |= sioul_core::supplyneeds::set_event_needs(&found.path, home, &path, needs, &jiff::Timestamp::now())?;
    }
    if let Some(pays) = pays {
        changed |= sioul_core::pay::set_event_pays(&found.path, home, &path, pays, &jiff::Timestamp::now())?;
    }
    if let Some(categories) = categories {
        changed |= sioul_core::event_categories::set(&found.path, home, &path, categories)?;
    }
    Ok(if changed { vec![FileChange::of(&path, was)] } else { Vec::new() })
}

/// `update_event` past its area and its tasks before: a meeting's own time,
/// categories in the person's own file, then the event's own fields.
#[allow(clippy::too_many_arguments)]
fn update_event_fields(s: &Session, args: &Args, loaded: &Loaded, consent: &Consent, found: Found, record: &serde_json::Map<String, Value>, given: Option<serde_json::Map<String, Value>>, lists: Vec<String>) -> Result<Answer, String> {
    let mut given = given;
    // A meeting with others is never written nor moved here: only the person's own time around
    // it, kept in their own file (`own_time`), whatever its calendar; anything else refused
    // before anything is written.
    if agenda::with_others(&found.text) {
        return own_time_of_meeting(s, args, &found, record, given.as_ref());
    }
    // Its categories where the event may not take them (a calendar read only, a Google
    // calendar): the person's own file, through the one door (`event_categories`).
    let home = event_categories_home(s, &found);
    // Its needs and its categories where the event may not take them: the person's own file, by
    // the one door (B1). Read and checked first; written only once every other field given is
    // checked too, beside the event's own change, one Undo (review 26 R26-14).
    let mut own_needs: Option<Vec<sioul_core::supplyneeds::Need>> = None;
    let mut own_pays: Option<Vec<sioul_core::pay::Pay>> = None;
    let mut own_categories: Option<Vec<String>> = None;
    if home == sioul_core::event_categories::Home::OwnFile {
        if let Some(value) = given.as_mut().and_then(|g| g.remove("supplies_needed"))
            && record.get("supplies_needed") != Some(&value)
        {
            own_needs = Some(super::fields::needs_given(&value)?);
        }
        // What there is to pay, the same.
        if let Some(value) = given.as_mut().and_then(|g| g.remove("to_pay"))
            && record.get("to_pay") != Some(&value)
        {
            own_pays = Some(super::fields::pays_given(&value)?);
        }
        let categories_asked = match given.as_mut().and_then(|g| g.remove("categories")) {
            Some(value) => {
                if record.get("categories") != Some(&value) {
                    own_categories = Some(categories_given(&value)?);
                }
                true
            }
            None => false,
        };
        let more = args.given().iter().any(|name| !matches!(*name, "event" | "fields")) || given.as_ref().is_some_and(|g| g.iter().any(|(k, v)| record.get(k) != Some(v)));
        if more && found.calendar.read_only && (own_needs.is_some() || own_pays.is_some() || categories_asked) {
            return Err(s.tr.text("agenda-read-only", None));
        }
        if !more && (own_needs.is_some() || own_pays.is_some() || categories_asked) {
            let title = agenda::edit_of_text(&found.text, &sioul_core::zone::current()).map(|e| e.title).unwrap_or_default();
            let files = own_written(&found, home, own_needs.as_deref(), own_pays.as_deref(), own_categories.as_deref())?;
            let changed = !files.is_empty();
            if changed {
                say_in_window(s.say("agent-event-changed", &[("title", one_line(&title))]), files);
            }
            if !categories_asked {
                return Ok(Answer { text: "What it needs and what there is to pay are kept in the person's own file.".into(), data: json!({ "uri": links::event_uri(&found.uid), "changed": changed, "sent": false }) });
            }
            let text = if changed { s.say("agent-event-changed", &[("title", one_line(&title))]) } else { "Nothing changed: the event already says so.".into() };
            return Ok(Answer { text, data: json!({ "uri": links::event_uri(&found.uid), "changed": changed, "categories_from": home.word(), "sent": false }) });
        }
    }
    if found.calendar.read_only {
        return Err(s.tr.text("agenda-read-only", None));
    }
    let zone = sioul_core::zone::current();
    let before = agenda::edit_of_text(&found.text, &zone).ok_or("This event's file does not read.")?;
    // Its times read and given in the person's time zone, its own clock beside: as `fields` reads it.
    let own_clock = before.clock.clone();
    let mut edit = agenda::on_zone(before, &zone);
    edit.clock = own_clock;
    // Every field (`fields`), merged over it; `calendar` given as its argument.
    let (more, asked) = match &given {
        Some(given) => super::fields::event_fields(s, consent, Some(record), Some(sioul_core::anchors::parse(&found.text).is_some()), given, args, &mut edit)?,
        None => (serde_json::Map::new(), super::fields::EventAsked::default()),
    };
    let joined = args.joined(more);
    let args = &Args::of(&joined);
    // Its own clock kept, or the one given.
    let clock = args.clock("clock")?.unwrap_or_else(|| edit.clock.clone());
    if let Some(title) = args.line("title")? {
        edit.title = title;
    }
    if let Some(start) = args.moment("start")? {
        edit.all_day = !start.contains('T');
        edit.start = start;
    }
    if let Some(end) = args.moment("end")? {
        edit.end = end;
    }
    if args.has("all_day") {
        edit.all_day = args.flag("all_day")?;
    }
    if args.has("location") {
        let words = args.line("location")?.unwrap_or_default();
        // Words over a card kept from agents, which they read as none: refused (review 33 R33-2).
        if words != super::fields::location_shown(consent, edit.place.as_ref(), &edit.location) {
            super::fields::refuse_kept_place(consent, edit.place.as_ref(), "event")?;
            edit.location = words;
        }
    }
    if args.has("notes") {
        edit.notes = args.body("notes")?;
    }
    if let Some(repeat) = args.text("repeat")? {
        if !matches!(repeat.as_str(), "none" | "daily" | "weekly" | "monthly" | "yearly") {
            return Err(format!("“repeat” is none, daily, weekly, monthly or yearly; not “{}”.", one_line(&repeat)));
        }
        edit.repeat = if repeat == "none" { String::new() } else { repeat };
    }
    if args.has("every") {
        edit.every = args.number("every", 1, 1, 99)? as u32;
    }
    if let Some(remind) = args.text("remind")? {
        if !(remind == "usual" || remind == "none" || remind.parse::<u32>().is_ok_and(|m| m <= 10_080)) {
            return Err("“remind” is usual, none, or minutes before it (\"15\").".into());
        }
        edit.remind = if remind == "usual" { String::new() } else { remind };
    }
    if let Some(m) = minutes(args, "before")? {
        edit.margins.before = m;
    }
    if let Some(m) = minutes(args, "after")? {
        edit.margins.after = m;
    }
    // It counts as time for you (docs/areas.md, "Time for you"): its own line, Sioul's.
    if args.has("for_you") {
        edit.for_you = args.flag("for_you")?;
    }
    let timed = |m: &str| m.contains('T');
    if (edit.all_day && (timed(&edit.start) || timed(&edit.end))) || (!edit.all_day && (!timed(&edit.start) || !timed(&edit.end))) {
        return Err("A whole-day event starts and ends on days, as 2026-10-05; one at a time, at times, as 2026-10-05T09:00.".into());
    }
    let edit = agenda::on_clock(edit, &clock, &zone);
    let calendar = args.text("calendar")?;
    let moving = calendar.as_deref().is_some_and(|c| c != format!("{}/{}", found.calendar.account, found.calendar.id));
    // The calendar asked, found and able to take it before anything is written; the move is
    // part of the one change (review of 4d7bab4, later 3).
    let target = match calendar.as_deref() {
        Some(id) if moving => Some(calendar_named(id, s)?),
        _ => None,
    };
    let legs_stay = match args.text("legs")?.as_deref() {
        None | Some("follow") => false,
        Some("stay") => true,
        Some(other) => return Err(format!("“legs” is follow or stay; not “{}”.", one_line(other))),
    };
    let text = agenda::apply(&found.text, &edit, &zone)?;
    // Its status, categories and projects, as `fields` asked, on its main event.
    let text = if asked.is_empty() { text } else { asked.written(&text)? };
    let mut legs_moved: Vec<String> = Vec::new();
    let mut kept_back = 0usize;
    let mut written: Vec<(PathBuf, String)> = Vec::new();
    let mut own = found.text.clone();
    if text != found.text {
        // Its legs in the same change (part E2): moved with it, or, asked, kept where they are.
        // Never a leg kept from agents: left as it is, counted, never named; the window's next
        // pass sets it right, as a move this device saw (review of ab7daa4, M2).
        let allowed = |path: &Path| loaded.events.iter().find(|e| Path::new(&e.key) == path).is_some_and(|e| consent.allows(&links::event_uri(&e.uid)));
        // Counted only when its times change, and only the legs to come: a title alone moves no
        // leg, and one over stays as it was (review of 4d7bab4, later 13).
        let times_changed = agenda::first_times(&found.text, &zone) != agenda::first_times(&text, &zone);
        kept_back = if times_changed { sioul_core::anchors::to_come(&found.uid, &loaded.events, sioul_core::zone::now().timestamp().as_second(), &zone).iter().filter(|p| !allowed(p)).count() } else { 0 };
        let mut gesture = sioul_core::anchors::gesture(&found.path, &found.text, &text, &loaded.events, &zone);
        gesture.legs.retain(|(path, _)| allowed(path));
        let legs: Vec<(PathBuf, String)> = if legs_stay {
            let instants = agenda::first_times(&text, &zone).map(|(start, end)| sioul_core::moves::Instants { start, end });
            sioul_core::anchors::legs_of(&found.uid, &loaded.events)
                .into_iter()
                .filter(|leg| allowed(Path::new(&leg.key)))
                .filter_map(|leg| {
                    let path = PathBuf::from(&leg.key);
                    let leg_text = crate::files::read_to_string(&path).ok()?;
                    sioul_core::anchors::set_by_hand(&leg_text, instants?, &zone).map(|t| (path, t))
                })
                .collect()
        } else {
            legs_moved = gesture.legs.iter().map(|(_, t)| sioul_core::anchors::moved_name(t, &s.tr)).collect();
            gesture.legs
        };
        own = gesture.own;
        written.extend(legs);
    }
    let mut at = found.path.clone();
    let mut line = s.say("agent-event-changed", &[("title", one_line(&edit.title))]);
    if !legs_moved.is_empty() {
        line = format!("{line} {}", s.say("legs-moved-with", &[("legs", legs_moved.join(", "))]));
    }
    // A leg kept from agents follows its appointment at the window's pass whatever `legs` says:
    // an agent never decides for it (review of 4d7bab4, later 13).
    let kept_word = if legs_stay { "legs-kept-back-follow" } else { "legs-kept-back" };
    let kept_line = if kept_back > 0 { format!("\n{}", s.tr.text(kept_word, Some(&s.tr.counted(kept_back)))) } else { String::new() };
    // One change: the appointment written or moved (there before, the old file gone), its legs.
    let mut change = sioul_core::composed::Change { written, ..sioul_core::composed::Change::default() };
    if let Some(target) = &target {
        at = agenda::new_path(target);
        change.moved.push((found.path.clone(), at.clone(), own));
        line = s.say("agent-event-moved", &[("title", one_line(&edit.title)), ("calendar", target.label(&s.config, &s.tr))]);
    } else if own != found.text {
        change.written.insert(0, (found.path.clone(), own));
    }
    // Its needs and categories in the person's own file, now that every field is checked (R26-14), written
    // first and put back if the event's write fails: no error after a write (review 27 R27-7).
    let own_files = own_written(&found, home, own_needs.as_deref(), own_pays.as_deref(), own_categories.as_deref())?;
    let mut files = if change.is_empty() {
        Vec::new()
    } else {
        match change.write() {
            Ok(files) => files,
            Err(e) => {
                sioul_core::agentwrites::Said { at: 0, line: String::new(), files: own_files }.put_back();
                return Err(e);
            }
        }
    };
    files.extend(own_files);
    // Its categories written in the event: the person's own for it, which would hide them, taken out.
    if let Some(categories) = asked.categories.as_ref().filter(|_| home == sioul_core::event_categories::Home::Event)
        && sioul_core::own_time::current().events.get(&found.uid).is_some_and(|o| !o.categories.is_empty())
    {
        let path = sioul_core::own_time::default_path();
        let was = crate::files::read_to_string(&path).ok();
        if sioul_core::event_categories::set(&at, home, &path, categories)? {
            files.push(FileChange::of(&path, was));
        }
    }
    if files.is_empty() {
        return Ok(Answer { text: "Nothing changed: the event already says so.".into(), data: json!({ "uri": links::event_uri(&found.uid), "changed": false }) });
    }
    say_in_window(line.clone(), files);
    let calendar = pim_collection(&at).unwrap_or(found.calendar.clone());
    let text = std::iter::once(format!("{line}{kept_line}")).chain(lists).collect::<Vec<_>>().join("\n");
    Ok(Answer { text, data: json!({ "uri": links::event_uri(&found.uid), "changed": true, "calendar": format!("{}/{}", calendar.account, calendar.id), "legs_moved": legs_moved, "legs_kept_back": kept_back, "sent": false }) })
}

/// A meeting with others asked to change: only the person's own time
/// around it (`fields::OWN_TIME`: its margins, costs and gain, reminder,
/// whether it counts as time for you; or the arguments before, after,
/// remind, for_you), written in the person's own file,
/// never in the meeting (`own_time`, as the window's "Your time around it");
/// anything else asked refused before anything is written, the meeting's
/// file never touched (its server would tell every guest).
/// Where an event's categories are written (`event_categories::home`): its calendar's mark
/// and who keeps it; a meeting with others is told apart by its caller.
fn event_categories_home(s: &Session, found: &Found) -> sioul_core::event_categories::Home {
    let provider = sioul_core::capabilities::provider_of_collection(s.config.account(&found.calendar.account), &found.calendar);
    sioul_core::event_categories::home(agenda::with_others(&found.text), found.calendar.read_only, sioul_core::event_categories::keeps(provider))
}

/// A list of categories as `fields` gives it: null or a list of texts, each on one line.
fn categories_given(value: &Value) -> Result<Vec<String>, String> {
    if value.is_null() {
        return Ok(Vec::new());
    }
    let list: Vec<String> = serde_json::from_value(value.clone()).map_err(|e| format!("“categories”: {e}"))?;
    Ok(list.iter().map(|c| one_line(c)).collect())
}

/// What `update_event` answers when the person's own file for events does not read: nothing
/// written, neither there nor in the event (review 39 R39-3).
const OWN_UNREADABLE: &str = "The person's own file for events does not read: nothing was written, neither there nor in the event. It needs mending by hand, or moving aside, before this can change.";

fn own_time_of_meeting(s: &Session, args: &Args, found: &Found, record: &serde_json::Map<String, Value>, given: Option<&serde_json::Map<String, Value>>) -> Result<Answer, String> {
    let refused = || s.tr.text("agent-meeting-never-written", None);
    if args.given().iter().any(|name| !matches!(*name, "event" | "before" | "after" | "remind" | "for_you" | "fields")) {
        return Err(refused());
    }
    let zone = sioul_core::zone::current();
    let file = agenda::edit_of_text(&found.text, &zone).ok_or("This event's file does not read.")?;
    // As the person's own file holds it, else as an older Sioul wrote it into the meeting.
    let mut own = sioul_core::own_time::current().events.get(&found.uid).cloned().unwrap_or_else(|| sioul_core::own_time::Own { before: file.margins.before, after: file.margins.after, demands: file.demands, remind: file.remind.clone(), for_you: false, ..sioul_core::own_time::Own::default() });
    let first = own.clone();
    // Its place's pointer (places design §2.2): the person's own store, never the meeting. Checked
    // here, written last, after every other field is checked (review 19, R19-5).
    let mut new_place: Option<sioul_core::location::Place> = None;
    if let Some(value) = given.and_then(|g| g.get("place")).filter(|v| record.get("place") != Some(*v)) {
        // A handle names words too, and a meeting's words are its guests' (review 20, R20-9.7).
        if value.is_string() {
            return Err("A meeting with others takes its place as {\"mine\": [\"me/<id>\"]} (profile gives the ids) or {\"contact\": \"sioul:contact/<UID>\", \"address\": \"<its label>\"}: a handle such as « @maison » is read for a task or an event of the person's own alone, as it writes the place's words, which a meeting's guests own.".into());
        }
        super::fields::place_keys_known(value)?;
        let mut place: Option<sioul_core::location::Place> = if value.is_null() { None } else { Some(serde_json::from_value(value.clone()).map_err(|e| format!("“place”: {e}"))?) };
        let loaded = Loaded::read(&s.config);
        let consent = access::of(s, &loaded);
        // A meeting's words are its guests' LOCATION, never written here.
        let mut words = file.location.clone();
        super::fields::place_checked(&loaded.world(), &consent, &mut place, &mut words, true, true)?;
        new_place = Some(place.unwrap_or_default());
    }
    let remind_of = |remind: &str| -> Result<String, String> {
        let remind = remind.trim();
        if remind.is_empty() || remind == "usual" {
            Ok(String::new())
        } else if remind == "none" || remind.parse::<u32>().is_ok_and(|m| m <= 10_080) {
            Ok(remind.to_string())
        } else {
            Err("“remind” is usual, none, or minutes before it (\"15\").".into())
        }
    };
    for (key, value) in given.into_iter().flatten() {
        if record.get(key) == Some(value) || key == "place" {
            continue;
        }
        if !super::fields::OWN_TIME.contains(&key.as_str()) {
            return Err(refused());
        }
        match key.as_str() {
            "margins" => {
                let merged = sioul_core::fields::merged(&json!(own.margins()), value);
                let margins: sioul_core::demands::Margins = serde_json::from_value(merged).map_err(|e| format!("“margins”: {e}"))?;
                (own.before, own.after) = (margins.before.min(1440), margins.after.min(1440));
            }
            "demands" => {
                let merged = sioul_core::fields::merged(&json!(own.demands), value);
                let demands: sioul_core::demands::Demands = serde_json::from_value(merged).map_err(|e| format!("“demands”: {e}"))?;
                own.demands = demands.bounded();
            }
            "remind" => own.remind = remind_of(value.as_str().ok_or("“remind” is a text: usual, none, or minutes before it.")?)?,
            // It counts as time for you (docs/areas.md, "Time for you"): the person's own, never the meeting's.
            "for_you" => own.for_you = value.as_bool().ok_or("“for_you” is true or false.")?,
            // The person's categories for it: their own file, never the meeting (`event_categories`).
            "categories" => own.categories = sioul_core::event_categories::once(&categories_given(value)?),
            // What it needs for the person: their own file, never the meeting (shared supplies B1).
            "to_pay" => own = own.with_pays(&super::fields::pays_given(value)?),
            "supplies_needed" => own.needs = super::fields::needs_given(value)?.iter().map(sioul_core::supplyneeds::Need::text).collect(),
            _ => return Err(refused()),
        }
    }
    if let Some(m) = minutes(args, "before")? {
        own.before = m;
    }
    if let Some(m) = minutes(args, "after")? {
        own.after = m;
    }
    if let Some(remind) = args.text("remind")? {
        own.remind = remind_of(&remind)?;
    }
    if args.has("for_you") {
        own.for_you = args.flag("for_you")?;
    }
    // Its mark alone changed: said as such (docs/areas.md, "Time for you").
    let for_you = own.for_you;
    let mark_alone = sioul_core::own_time::Own { for_you: first.for_you, ..own.clone() } == first;
    let words = match (mark_alone, for_you) {
        (true, true) => "agent-event-for-you",
        (true, false) => "agent-event-not-for-you",
        (false, _) => "agent-own-time-changed",
    };
    let mut place_files: Vec<FileChange> = Vec::new();
    // The person's own file checked before the place is written, so that a file that does not
    // read refuses the whole call and nothing is written (review 39 R39-3).
    sioul_core::own_time::writable(&sioul_core::own_time::default_path()).map_err(|_| OWN_UNREADABLE.to_string())?;
    if let Some(place) = &new_place {
        let store = sioul_core::meeting_lines::default_path();
        let was = crate::files::read_to_string(&store).ok();
        let merged = sioul_core::meeting_lines::merged(&found.text);
        if sioul_core::meeting_lines::set_from(&store, &found.uid, &agenda::with_own_place(&merged, place))? {
            place_files.push(FileChange::of(&store, was));
        }
    }
    let path = sioul_core::own_time::default_path();
    let was = crate::files::read_to_string(&path).ok();
    // Only the fields this call changed, set over the entry as the file holds it under its lock:
    // a word the window said meanwhile (its area, its self-care or chore) stays (review 39 R39-2).
    let changed_over = |now: Option<&sioul_core::own_time::Own>| {
        let mut next = now.cloned().unwrap_or_else(|| first.clone());
        if own.before != first.before || own.after != first.after {
            (next.before, next.after) = (own.before, own.after);
        }
        if own.demands != first.demands {
            next.demands = own.demands;
        }
        if own.remind != first.remind {
            next.remind = own.remind.clone();
        }
        if own.for_you != first.for_you {
            next.for_you = own.for_you;
        }
        if own.categories != first.categories {
            next.categories = own.categories.clone();
        }
        if own.needs != first.needs {
            next.needs = own.needs.clone();
        }
        if own.pays != first.pays {
            next.pays = own.pays.clone();
        }
        (next != sioul_core::own_time::Own::default()).then_some(next)
    };
    let own_changed = match sioul_core::own_time::update(&path, &found.uid, changed_over).map(|(_, changed)| changed) {
        Ok(changed) => changed,
        Err(e) => {
            // The place written, the time around it not: the place is said with Undo all the same.
            if !place_files.is_empty() {
                say_in_window(s.say("agent-meeting-place", &[("title", one_line(&file.title))]), place_files);
            }
            return Err(e);
        }
    };
    if !own_changed && place_files.is_empty() {
        return Ok(Answer { text: "Nothing changed: the person's own time around this meeting says so already.".into(), data: json!({ "uri": links::event_uri(&found.uid), "changed": false }) });
    }
    let words = if own_changed { words } else { "agent-meeting-place" };
    let line = s.say(words, &[("title", one_line(&file.title))]);
    let mut files = place_files;
    if own_changed {
        files.push(FileChange::of(&path, was));
    }
    say_in_window(line.clone(), files);
    Ok(Answer { text: line, data: json!({ "uri": links::event_uri(&found.uid), "changed": true, "own_time": true, "for_you": for_you, "sent": false }) })
}

/// The line said once when an event's times (a form's, on `clock`: "" the
/// person's time zone) fall in a time for you of the settings
/// (`for_you::falls_line`): "This falls in your time for you (18:00 to
/// 19:30)."; "" otherwise. The event holds; nothing is asked.
pub(super) fn for_you_line(s: &Session, start: &str, end: &str, clock: &str) -> String {
    let zone = sioul_core::zone::current();
    let own = agenda::clock_zone(clock).unwrap_or_else(|| zone.clone());
    let changes = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path()).for_you;
    sioul_core::for_you::falls_line(&s.config.for_you, &changes, start, end, &own, &zone, &s.tr)
}

/// The collection a file is in.
fn pim_collection(path: &Path) -> Option<Collection> {
    let dir = path.parent()?;
    vdir::collections(Kind::Calendars).into_iter().find(|c| c.dir == dir)
}

pub fn delete_event(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let found = find_event(&consent, &args.needed("event")?)?;
    may_change(&consent, &links::event_uri(&found.uid))?;
    if found.calendar.read_only {
        return Err(s.tr.text("agenda-read-only", None));
    }
    // Deleted, a meeting with others would be cancelled or declined for them by its server.
    if agenda::with_others(&found.text) {
        return Err(s.tr.text("event-delete-with-others", None));
    }
    let zone = sioul_core::zone::current();
    let title = agenda::edit_of_text(&found.text, &zone).map(|e| e.title).unwrap_or_default();
    let mut kept_back = 0usize;
    let mut line;
    let files = match args.moment("occurrence")? {
        // One time of a repeating event left out (EXDATE), as the agenda's "This time only".
        Some(when) => {
            let start = when.parse::<jiff::civil::DateTime>().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).or_else(|| when.parse::<jiff::civil::Date>().ok().and_then(|d| d.to_zoned(zone.clone()).ok())).map(|z| z.timestamp().as_second()).ok_or("“occurrence” is the time it starts, as 2026-10-05T09:00.")?;
            let text = agenda::skip_occurrence(&found.text, start).ok_or("This event does not repeat, or has no time then: delete it whole.")?;
            vdir::write_item(&found.path, &text)?;
            line = s.say("agent-event-skipped", &[("title", one_line(&title)), ("when", when)]);
            vec![FileChange::of(&found.path, Some(found.text.clone()))]
        }
        None => {
            // Its legs to come with it, unless asked to keep them (part E2); those over stay.
            let keep = match args.text("legs")?.as_deref() {
                None | Some("delete") => false,
                Some("keep") => true,
                Some(other) => return Err(format!("“legs” is delete or keep; not “{}”.", one_line(other))),
            };
            // Never a leg kept from agents: it stays, as an event of its own (review of ab7daa4, M2).
            let allowed = |path: &PathBuf| loaded.events.iter().find(|e| Path::new(&e.key) == path.as_path()).is_some_and(|e| consent.allows(&links::event_uri(&e.uid)));
            let to_come = if keep { Vec::new() } else { sioul_core::anchors::to_come(&found.uid, &loaded.events, sioul_core::zone::now().timestamp().as_second(), &zone) };
            // Those kept from agents stay, counted, never named (review of 4d7bab4, later 13).
            kept_back = to_come.iter().filter(|p| !allowed(p)).count();
            let legs: Vec<PathBuf> = to_come.into_iter().filter(allowed).collect();
            let count = legs.len();
            // The legs and the appointment in one change: one that fails, none gone (review of ab7daa4, later 5).
            let mut gone = vec![found.path.clone()];
            gone.extend(legs);
            let files = sioul_core::composed::Change { gone, ..sioul_core::composed::Change::default() }.write()?;
            line = if count == 0 { s.say("agent-event-deleted", &[("title", one_line(&title))]) } else { s.tr.text("legs-deleted-with", Some(&s.tr.counted(count))) };
            if kept_back > 0 {
                line = format!("{line}\n{}", s.tr.text("legs-kept-back-stay", Some(&s.tr.counted(kept_back))));
            }
            files
        }
    };
    say_in_window(line.clone(), files);
    Ok(Answer { text: line, data: json!({ "uri": links::event_uri(&found.uid), "deleted": true, "sent": false, "legs_kept_back": kept_back }) })
}

/// Notes as an agent is given them: masked as a message is (`mask::message`):
/// a code, a code or a password after its word, a sign-in link hidden.
pub(super) fn masked_notes(s: &Session, notes: &str) -> String {
    if notes.trim().is_empty() {
        return notes.to_string();
    }
    mask::message_as(&sioul_core::words::Words::of(&s.config), "", notes, mask::of(s)).1
}

/// A checklist as data: its lines (`checklist_lines`), in place of an object
/// an item, a third lighter to read.
fn checklist_json(notes: &str) -> Value {
    json!(checklist_lines(notes))
}

/// One item of a checklist in a line: `1. [x] Carte Vitale (Bring)`, its
/// number as check_item takes it, its tick, its words, its group; then the
/// words below it, when it has some.
fn checklist_line(i: &checklist::Item) -> String {
    let group = if i.group.is_empty() { String::new() } else { format!(" ({})", one_line(&i.group)) };
    let detail = if i.detail.is_empty() { String::new() } else { format!(": {}", one_line(&i.detail.join(" "))) };
    format!("{}. [{}] {}{group}{detail}", i.number, i.mark.char(), one_line(&i.text))
}

/// A checklist in lines.
fn checklist_lines(notes: &str) -> Vec<String> {
    checklist::items(notes).iter().map(checklist_line).collect()
}

/// Notes as an agent reads them in an answer (`masked_notes`, then every answer's own mask).
fn read_as(s: &Session, notes: &str) -> String {
    mask::json_as(json!(masked_notes(s, notes)), mask::of(s)).as_str().unwrap_or_default().to_string()
}

/// The lines of `notes` an agent reads otherwise than they are; all of them when the mask hides
/// across lines (a password hides the whole text).
fn hidden_lines(s: &Session, notes: &str) -> Vec<bool> {
    let shown = read_as(s, notes);
    let (real, read): (Vec<&str>, Vec<&str>) = (notes.split('\n').collect(), shown.split('\n').collect());
    if real.len() != read.len() {
        return vec![true; real.len()];
    }
    real.iter().zip(read).map(|(real, read)| *real != read).collect()
}

/// An item named by an agent: by its number; by its words, among those it reads alone (else a code
/// is found by trying them all).
fn item_named(s: &Session, notes: &str, wanted: &str) -> Result<checklist::Item, Vec<checklist::Item>> {
    if wanted.trim().parse::<usize>().is_ok() {
        return checklist::find(notes, wanted);
    }
    let hidden = hidden_lines(s, notes);
    let all = checklist::items(notes);
    let folded = sioul_core::words::folded(wanted.trim());
    let found: Vec<&checklist::Item> = all.iter().filter(|i| !hidden.get(i.line).copied().unwrap_or(false) && sioul_core::words::folded(&i.text) == folded).collect();
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        _ => Err(all),
    }
}

/// Whether notes hide anything from agents. Their items are then made tasks or steps, and a step
/// made one of them, in the window alone: a line taken out or put in can part a code from the words
/// that hide it, in more ways than can be counted.
fn hides(s: &Session, notes: &str) -> bool {
    read_as(s, notes) != notes
}

/// The numbers and words of a text that could be a code, by their letters and figures: four
/// figures or more, together or apart as a code is printed (« 73 19 », one on each line), or
/// capitals and figures. More than the mask takes for one: said of a right guess and a wrong one alike.
fn like_codes(text: &str) -> std::collections::BTreeSet<String> {
    let mut found = std::collections::BTreeSet::new();
    let mut figures = String::new();
    for c in text.chars().chain(std::iter::once('a')) {
        if c.is_ascii_digit() {
            figures.push(c);
        } else if c.is_alphanumeric() || (c.is_ascii_punctuation() && !matches!(c, '-' | '.')) {
            if figures.len() >= 4 {
                found.insert(figures.clone());
            }
            figures.clear();
        }
    }
    for word in text.split(|c: char| !(c.is_alphanumeric() || c == '-')) {
        let bare: String = word.chars().filter(|c| c.is_alphanumeric()).collect();
        if bare.chars().count() >= 4 && bare.chars().any(|c| c.is_ascii_digit()) && bare.chars().any(char::is_uppercase) {
            found.insert(bare);
        }
    }
    // Capitals and figures printed apart (« K7Q 2M9 »).
    let mut joined = String::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '-' | '.')).filter(|w| !w.is_empty()).chain(std::iter::once("a")) {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        if !bare.is_empty() && bare.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
            joined.push_str(bare);
            continue;
        }
        let figures = joined.chars().filter(char::is_ascii_digit).count();
        if figures >= 2 && joined.len() - figures >= 2 {
            found.insert(std::mem::take(&mut joined));
        }
        joined.clear();
    }
    found
}

/// A task as agents find it by a query: its title and notes as they read them, else a hidden code is
/// found by asking for its figures one after the other.
pub(super) fn as_read(s: &Session, task: &Task) -> Task {
    let title = mask::text_as(&task.title, mask::of(s));
    let run = task.run.clone().map(|run| sioul_core::runs::Run { note: masked_notes(s, &run.note), ..run });
    Task { title, notes: read_as(s, &task.notes), run_note: masked_notes(s, &task.run_note), run, ..task.clone() }
}

/// A task's past turns as agents read them. An item ticked in one is its words alone, out of the
/// notes that may have hidden them: shown when the notes show it now, or when it can be no secret.
pub(super) fn turns_read(s: &Session, task: &Task, mut turns: Vec<sioul_core::turns::Ended>) -> Vec<sioul_core::turns::Ended> {
    let words = |notes: &str| -> std::collections::BTreeSet<String> { checklist::items(notes).iter().map(|i| sioul_core::words::folded(&i.text)).collect() };
    let (real, read) = (words(&task.notes), words(&read_as(s, &task.notes)));
    for item in turns.iter_mut().flat_map(|t| t.ticked.iter_mut()) {
        let folded = sioul_core::words::folded(item);
        let hidden = !read.contains(&folded) && (real.contains(&folded) || (mask::of(s).codes && !like_codes(item).is_empty()) || hides(s, item));
        if hidden {
            *item = mask::CODE.to_string();
        }
    }
    // What each was for, the person's own words.
    for turn in &mut turns {
        turn.note = masked_notes(s, &turn.note);
    }
    turns
}

/// Said when a hidden part of the notes would be read, moved or taken out.
const HIDDEN_STAYS: &str = "These notes hold what Sioul hides from agents. Give each of those lines back as it was read, in the same order, and add or change the other lines. What is hidden is changed in Sioul's window. Nothing was written.";

/// Said when several of them read alike.
const HIDDEN_ALIKE: &str = "These notes hold several parts that Sioul hides from agents and that read alike: nothing tells which is which. Give back every line as it was read, in the same order, and only add lines. The rest is changed in Sioul's window. Nothing was written.";

/// Said when what hides a part of the notes would no longer, or would hide what was added: the same
/// for any number, or a refusal would tell the right one from the others.
const HIDDEN_AROUND: &str = "These notes hold what Sioul hides from agents. The words that say what it is stay beside it, and an agent adds no link there, no number of four figures or more (figures with only spaces, dots or hyphens between them, as in a date or 14:30-15:30, are one number), and no word of capitals and figures: leave those out, or say them to the person, to be written in Sioul's window. Nothing was written.";

/// The notes an agent gives, each line it read masked taken back to the person's own. Those lines
/// are all there, as read and in their order: never one erased, moved to other words (two codes
/// read alike) or given twice. Hidden across lines, the whole text as read stands for it, once.
/// Refused too when the notes written so would then be read otherwise: what hid a code taken out.
fn notes_unmasked(s: &Session, given: &str, real: &str) -> Result<String, String> {
    let shown = read_as(s, real);
    if given == shown {
        return Ok(real.to_string());
    }
    if shown.contains(mask::CODE) && !like_codes(given).is_subset(&like_codes(&shown)) {
        return Err(HIDDEN_AROUND.into());
    }
    let (real_lines, shown_lines): (Vec<&str>, Vec<&str>) = (real.split('\n').collect(), shown.split('\n').collect());
    let own = if real_lines.len() == shown_lines.len() {
        // The marks the person's own words quote count as the others: they stay where they are.
        let marked: Vec<(&str, &str)> = shown_lines.iter().zip(&real_lines).filter(|(shown, real)| shown != real || mask::mark_in(shown).is_some()).map(|(shown, real)| (*shown, *real)).collect();
        let bare = |line: &str| line.strip_suffix('\r').unwrap_or(line).to_string();
        // Two hidden parts read alike are told apart by the words around them: every line read stays in
        // its order then, words only added, else a code would pass under another's label.
        if marked.iter().enumerate().any(|(i, (shown, real))| marked[..i].iter().any(|(other, own)| other == shown && own != real)) {
            let mut lines = given.split('\n');
            if !shown_lines.iter().all(|line| line.trim().is_empty() || lines.any(|l| l == bare(line))) {
                return Err(HIDDEN_ALIKE.into());
            }
        }
        let mut waiting = marked.iter();
        let mut out = Vec::new();
        for line in given.split('\n') {
            if mask::mark_in(line).is_none() && !marked.iter().any(|(shown, _)| bare(shown) == line) {
                out.push(line.to_string());
                continue;
            }
            match waiting.next() {
                Some((shown, real)) if bare(shown) == line => out.push(bare(real)),
                _ => return Err(HIDDEN_STAYS.into()),
            }
        }
        if waiting.next().is_some() {
            return Err(HIDDEN_STAYS.into());
        }
        out.join("\n")
    } else {
        if given.matches(shown.as_str()).count() != 1 || mask::mark_in(&given.replacen(&shown, "", 1)).is_some() {
            return Err(HIDDEN_STAYS.into());
        }
        given.replacen(&shown, real, 1)
    };
    // What agents read next is what was given, or the same words hiding it all. New words the mask hides by themselves are the agent's own.
    let read = read_as(s, &own);
    if !hides(s, real) || read == given || read == shown { Ok(own) } else { Err(HIDDEN_AROUND.into()) }
}

/// What is said of the lists of notes written whole over `before`: the items taken out, those
/// whose tick was kept though given to do. Both are looked for in the agent's own words (`given`,
/// its marks in them), never in what is hidden from it: an answer would tell a code guessed.
fn lists_said(s: &Session, args: &Args, before: &str) -> Vec<String> {
    let Ok(Some(given)) = args.has("notes").then(|| args.body("notes")).transpose() else { return Vec::new() };
    let named = |items: Vec<String>| items.iter().map(|i| format!("“{}”", one_line(i))).collect::<Vec<_>>().join(", ");
    let hidden = hidden_lines(s, before);
    let gone = checklist::gone(before, &given, &hidden);
    let after = checklist::with_ticks(before, &given, &hidden);
    let kept: Vec<String> = checklist::items(&given).into_iter().zip(checklist::items(&after)).filter(|(g, a)| g.mark != a.mark).map(|(_, a)| a.text).collect();
    let mut said = Vec::new();
    if !gone.is_empty() {
        said.push(format!("Items no longer in the notes: {}. Say so to the person; Undo is in Sioul's window.", named(gone)));
    }
    if !kept.is_empty() {
        said.push(format!("Ticks kept, though given to do: {}. check_item, with open, takes one away.", named(kept)));
    }
    // Ticked before, still there and to do now: lists of the same words, told apart by nothing.
    let after = checklist::items(&after);
    let counted = |items: &[checklist::Item], text: &str, ticked: bool| items.iter().filter(|i| (!ticked || i.mark != Mark::Open) && sioul_core::words::folded(&i.text) == sioul_core::words::folded(text)).count();
    let was: Vec<checklist::Item> = checklist::items(before).into_iter().filter(|i| !hidden.get(i.line).copied().unwrap_or(false)).collect();
    let mut lost: Vec<String> = Vec::new();
    for item in was.iter().filter(|i| i.mark != Mark::Open) {
        if counted(&after, &item.text, false) >= counted(&was, &item.text, false) && counted(&after, &item.text, true) < counted(&was, &item.text, true) && !lost.contains(&item.text) {
            lost.push(item.text.clone());
        }
    }
    if !lost.is_empty() {
        said.push(format!("Ticked before, to do now as given: {}. check_item ticks one again.", named(lost)));
    }
    said
}

/// The arguments with `notes` of `fields` as the named one: the same text, by one way; null is none.
/// Given back there as read, and never as it is (an answer would tell a hidden code guessed), beside notes given by name, it says nothing.
fn notes_from_fields(s: &Session, args: &Args, real: &str) -> Result<serde_json::Map<String, Value>, String> {
    let mut out = args.joined(serde_json::Map::new());
    let Some(Value::Object(fields)) = out.get_mut("fields") else { return Ok(out) };
    if !fields.get("notes").is_some_and(|notes| notes.is_string() || notes.is_null()) {
        return Ok(out);
    }
    if args.has("notes") {
        if fields.get("notes").and_then(Value::as_str).is_some_and(|notes| notes == read_as(s, real)) {
            fields.remove("notes");
            return Ok(out);
        }
        return Err("“notes” is given twice, in “fields” and as “notes”: give it once.".into());
    }
    let notes = fields.remove("notes").filter(Value::is_string).unwrap_or_else(|| json!(""));
    out.insert("notes".into(), notes);
    Ok(out)
}

/// Files changed twice in one call: the first before, the last after (Undo
/// puts back the first). A file made, then moved on within the call, was
/// never there before nor after: nothing to put back, left out.
pub(super) fn merge_files(files: &mut Vec<FileChange>, more: Vec<FileChange>) {
    FileChange::joined(files, more);
    files.retain(|f| f.before.is_some() || f.after.is_some());
}

/// The bigger tasks a step done closes with it (`composed::close_with`), as
/// far up as an agent may change them (`may_change`): one kept from it is
/// never written, nor named, nor any above it. Worked out before anything
/// is written; the change and the first title said.
pub(super) fn closing_allowed(consent: &Consent, all: &[Task], uid: &str, now: &Zoned) -> Result<(sioul_core::composed::Change, Option<String>), sioul_core::composed::Refusal> {
    let wholes = sioul_core::composed::closing_with(all, uid);
    let allowed: Vec<&Task> = wholes.into_iter().take_while(|t| may_change(consent, &links::task_uri(&t.uid)).is_ok()).collect();
    let mut closing = sioul_core::composed::close_with(all, uid, now)?;
    let keys: Vec<PathBuf> = allowed.iter().map(|t| PathBuf::from(&t.key)).collect();
    closing.written.retain(|(path, _)| keys.contains(path));
    Ok((closing, allowed.first().map(|t| t.title.clone())))
}

/// A composed task's change refused, said; what it would lose, with how to go on.
fn refused(s: &Session, refusal: sioul_core::composed::Refusal) -> String {
    match refusal {
        sioul_core::composed::Refusal::Losses(_) => format!("{} Give “confirm”: true to go on.", refusal.said(&s.tr)),
        refusal => refusal.said(&s.tr),
    }
}

pub fn convert_item(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::composed;
    let desk = Desk::read(s);
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let to = args.needed("to")?;
    // The files as they are, for what is written; what reaches the agent, found through the desk.
    let all = tasks::all(&zone);
    let (change, line) = match to.as_str() {
        "item" => {
            let step = find_open_task(s, &desk, &args.needed("step")?)?;
            may_change(&desk.consent, &links::task_uri(&step.uid))?;
            if hides(s, &step.notes) {
                return Err("This step's notes hold something Sioul hides from agents: it is made an item in Sioul's window. Nothing was written.".into());
            }
            // The bigger task's list is written too: never one kept from agents.
            if let Some(whole) = step.parent() {
                may_change(&desk.consent, &links::task_uri(whole))?;
            }
            let bigger = step.parent().and_then(|p| all.iter().find(|t| t.uid == p));
            let whole = bigger.map(|t| t.title.clone()).unwrap_or_default();
            if bigger.is_some_and(|t| hides(s, &t.notes)) {
                return Err("The bigger task's notes hold something Sioul hides from agents: the step is made an item in Sioul's window. Nothing was written.".into());
            }
            let chosen = s.config.tasks.blocks.clone().unwrap_or_default();
            let blocks = sioul_core::blocks::to_come_of(&step.uid, &chosen, now.timestamp().as_second(), &zone);
            let change = composed::step_to_item(&all, &step.uid, &blocks, args.flag("confirm")?, &now).map_err(|r| refused(s, r))?;
            (change, s.say("agent-folded", &[("title", one_line(&step.title)), ("whole", one_line(&whole))]))
        }
        "step" | "task" => {
            let holder = holder(s, &desk, &args.needed("of")?)?;
            let notes = holder.notes();
            let wanted = args.needed("item")?;
            let item = item_named(s, &notes, &wanted).map_err(|_| format!("No item “{}” alone in the list of “{}”: its items now: {}.", one_line(&wanted), one_line(&holder.title()), checklist_lines(&masked_notes(s, &notes)).join("; ")))?;
            if hides(s, &notes) {
                return Err("These notes hold something Sioul hides from agents: an item of theirs is made a step or a task in Sioul's window. Nothing was written.".into());
            }
            let said = s.say(if to == "step" { "agent-item-step" } else { "agent-item-task" }, &[("title", one_line(&item.text))]);
            let planned = match (&holder, to.as_str()) {
                (Holder::Task(task), "step") => composed::item_to_step(&all, &task.uid, item.line, sioul_core::capabilities::one_level(&s.config, &task.list_id), &now),
                (Holder::Event(_), "step") => return Err("An event's item becomes a task (“to”: “task”): steps are a task's.".into()),
                (Holder::Task(task), _) => {
                    let list = tasks::default_list().ok_or_else(|| s.tr.text("task-no-list-yet", None))?;
                    let task = all.iter().find(|t| t.uid == task.uid).ok_or_else(|| s.tr.text("task-gone", None))?;
                    composed::item_to_task(&composed::Holder::Task(task), item.line, &list, &now)
                }
                (Holder::Event(found), _) => {
                    if found.calendar.read_only {
                        return Err(s.tr.text("agenda-read-only", None));
                    }
                    if agenda::with_others(&found.text) {
                        return Err(s.tr.text("checklist-with-others", None));
                    }
                    let list = tasks::default_list().ok_or_else(|| s.tr.text("task-no-list-yet", None))?;
                    composed::item_to_task(&composed::Holder::Event { path: &found.path, text: &found.text, uid: &found.uid }, item.line, &list, &now)
                }
            };
            (planned.map(|(change, _)| change).map_err(|r| refused(s, r))?, said)
        }
        other => return Err(format!("“to” is step, task or item; not “{}”.", one_line(other))),
    };
    let files = change.write()?;
    say_in_window(line.clone(), files);
    Ok(Answer { text: line, data: json!({ "changed": true, "sent": false }) })
}

/// What holds a checklist, found for an agent: a task, or an event.
enum Holder {
    Task(Task),
    Event(Found),
}

/// A task (its address, UID or words of its title) or an event (its address,
/// sioul:event/…), whose checklist an agent may change.
fn holder(s: &Session, desk: &Desk, wanted: &str) -> Result<Holder, String> {
    if wanted.trim().starts_with("sioul:event/") {
        let found = find_event(&desk.consent, wanted)?;
        may_change(&desk.consent, &links::event_uri(&found.uid))?;
        return Ok(Holder::Event(found));
    }
    let task = find_open_task(s, desk, wanted)?;
    may_change(&desk.consent, &links::task_uri(&task.uid))?;
    Ok(Holder::Task(task))
}

impl Holder {
    fn title(&self) -> String {
        match self {
            Holder::Task(task) => task.title.clone(),
            Holder::Event(found) => agenda::edit_of_text(&found.text, &sioul_core::zone::current()).map(|e| e.title).unwrap_or_default(),
        }
    }

    fn notes(&self) -> String {
        match self {
            Holder::Task(task) => task.notes.clone(),
            Holder::Event(found) => agenda::edit_of_text(&found.text, &sioul_core::zone::current()).map(|e| e.notes).unwrap_or_default(),
        }
    }

    fn uri(&self) -> String {
        match self {
            Holder::Task(task) => links::task_uri(&task.uid),
            Holder::Event(found) => links::event_uri(&found.uid),
        }
    }

    /// Its notes written as `notes`, their line alone; what it was, to undo.
    /// Refused where the window refuses: a list or a calendar that can only be
    /// read, a meeting with others (its organizer's words), notes Google
    /// Tasks would cut.
    fn write_notes(&self, s: &Session, notes: &str) -> Result<Option<FileChange>, String> {
        let zone = sioul_core::zone::current();
        let (path, current, text) = match self {
            Holder::Task(task) => {
                if task.read_only {
                    return Err(s.tr.text("task-read-only", None));
                }
                let provider = tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == task.list_id).map(|c| sioul_core::capabilities::provider_of_collection(s.config.account(&c.account), &c));
                if provider.is_some_and(|p| sioul_core::capabilities::notes_too_long(p, notes)) {
                    return Err(s.tr.text("notes-google-too-long", None));
                }
                let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
                let edit = TaskEdit { notes: notes.to_string(), ..TaskEdit::of(task) };
                let text = tasks::apply(&current, &edit, &zone, &sioul_core::zone::now())?;
                (PathBuf::from(&task.key), current, text)
            }
            Holder::Event(found) => {
                if found.calendar.read_only {
                    return Err(s.tr.text("agenda-read-only", None));
                }
                if agenda::with_others(&found.text) {
                    return Err(s.tr.text("checklist-with-others", None));
                }
                let mut edit = agenda::edit_of_text(&found.text, &zone).ok_or("This event's file does not read.")?;
                edit.notes = notes.to_string();
                (found.path.clone(), found.text.clone(), agenda::apply(&found.text, &edit, &zone)?)
            }
        };
        if text == current {
            return Ok(None);
        }
        vdir::write_item(&path, &text)?;
        Ok(Some(FileChange::of(&path, Some(current))))
    }
}

pub fn check_item(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let holder = holder(s, &desk, &args.needed("of")?)?;
    let state = args.needed("state")?;
    let mark = Mark::parse(&state).ok_or_else(|| format!("“state” is done, open or skipped; not “{}”.", one_line(&state)))?;
    let notes = holder.notes();
    let wanted = args.needed("item")?;
    // Named by its words or its place in the list as it is now: never a guess on a stale reading.
    let item = item_named(s, &notes, &wanted).map_err(|now| {
        let listed = if now.is_empty() { "it has no list".to_string() } else { format!("its items now: {}", checklist_lines(&masked_notes(s, &notes)).join("; ")) };
        format!("No item “{}” alone in the list of “{}”: {listed}. Name one by its words or its number.", one_line(&wanted), one_line(&holder.title()))
    })?;
    let ticked = checklist::ticked(&notes, item.line, mark).map_err(|_| "The list changed while it was read: read it again.".to_string())?;
    let title = holder.title();
    let mut lines = Vec::new();
    // A task's notes are shown by its cards alone: its write names that task for them
    // (`changes::for_its_cards`), and the window makes no list, plan or agenda again.
    let written = match &holder {
        Holder::Task(task) => sioul_core::changes::for_its_cards(sioul_core::changes::Kind::Calendars, &task.uid, || holder.write_notes(s, &ticked))?,
        Holder::Event(_) => holder.write_notes(s, &ticked)?,
    };
    // The agent is given the list as it reads it, its codes and sign-in links hidden; the window says the item's own words.
    let now = checklist::items(&masked_notes(s, &ticked));
    let shown = now.iter().find(|i| i.number == item.number).map(|i| one_line(&i.text)).unwrap_or_default();
    match written {
        Some(change) => {
            let line = |words: String| s.say("agent-item-checked", &[("item", words), ("state", mark.id().to_string()), ("title", one_line(&title))]);
            say_in_window(line(one_line(&item.text)), vec![change]);
            lines.push(line(shown));
        }
        None => lines.push("Nothing changed: the item says so already.".into()),
    }
    // What changed alone, and what is left: the whole list back at each tick was the heaviest answer agents got.
    let line = now.iter().find(|i| i.number == item.number).map(checklist_line).unwrap_or_default();
    // Counted in the list itself: notes that hold a password are shown hidden whole.
    let all = checklist::items(&ticked);
    let open = all.iter().filter(|i| i.mark == Mark::Open).count();
    lines.push(line.clone());
    lines.push(format!("{open} of {} still open.", all.len()));
    Ok(Answer { text: lines.join("\n"), data: json!({ "uri": holder.uri(), "item": item.number, "state": mark.id(), "line": line, "open": open, "of": all.len(), "sent": false }) })
}

fn find_open_task(s: &Session, desk: &Desk, wanted: &str) -> Result<Task, String> {
    let open = desk.open_tasks();
    // Asked for by its address, a task kept from agents (a closed project's, health) is refused, saying so.
    read::find_named(s, &open, &desk.loaded.tasks, &|uid| desk.allows(uid), wanted, "This task").cloned()
}

/// Whom a task is assigned to, as agents read it: those whose card is kept from them left out
/// (`fields::assignee_kept`), counted.
pub(super) fn assignees_shown(loaded: &links::Loaded, consent: &Consent, people: &[tasks::Assignee]) -> (Vec<tasks::Assignee>, usize) {
    let shown: Vec<tasks::Assignee> = people.iter().filter(|a| !super::fields::assignee_kept(consent, &loaded.contacts, a)).cloned().collect();
    let kept = people.len() - shown.len();
    (shown, kept)
}

/// Whom a task is assigned to, as data: `[{name, address, contact}]`, the
/// card as Sioul's own address (`sioul:contact/<UID>`) when it names one.
pub(super) fn assignees_json(people: &[tasks::Assignee]) -> Value {
    Value::Array(people.iter().map(|a| json!({ "name": a.name, "address": a.address, "contact": (!a.contact.is_empty()).then(|| contact_address(&a.contact)) })).collect())
}

/// A card's address in Sioul's form, `sioul:contact/<UID>`, from either form.
pub(super) fn contact_address(uri: &str) -> String {
    let uri = uri.trim();
    match uri.get(..9).filter(|p| p.eq_ignore_ascii_case("urn:uuid:")) {
        Some(_) => links::contact_uri(&uri[9..]),
        None => uri.to_string(),
    }
}

/// Their names, or addresses, joined for a line.
pub(super) fn assignee_names(people: &[tasks::Assignee]) -> String {
    people.iter().map(|a| one_line(if !a.name.is_empty() { &a.name } else if !a.address.is_empty() { &a.address } else { &a.contact })).collect::<Vec<_>>().join(", ")
}

/// The people an agent names for `assigned_to`, each as one assignee: a
/// card's address (`sioul:contact/<UID>`, `urn:uuid:<UID>`), a mail address
/// (its card's when one holds it, else the address alone), or a name that
/// matches one card alone. Only cards agents may see (`allows`, by the
/// card's address); a card kept from them is refused as unknown.
pub(super) fn assignees(contacts: &[sioul_core::contacts::Contact], allows: &dyn Fn(&str) -> bool, wanted: &[String]) -> Result<Vec<tasks::Assignee>, String> {
    use sioul_core::contacts::Contact;
    let open: Vec<&Contact> = contacts.iter().filter(|c| allows(&links::contact_uri(&c.uid))).collect();
    let of = |card: &Contact, address: Option<String>| tasks::Assignee {
        name: card.name.clone(),
        address: address.or_else(|| card.emails.first().map(|e| e.value.trim().to_lowercase())).unwrap_or_default(),
        contact: links::contact_uri(&card.uid),
    };
    let mut out = Vec::new();
    for wanted in wanted.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
        let lower = wanted.to_lowercase();
        let address = lower.strip_prefix("mailto:").unwrap_or(&lower).trim().to_string();
        let person = if lower.starts_with("sioul:contact/") || lower.starts_with("urn:") {
            let card = open.iter().copied().find(|c| links::contact_uri(&c.uid) == wanted || sioul_core::contacts::same_card(&links::contact_uri(&c.uid), wanted));
            of(card.ok_or_else(|| format!("No contact “{}”: search_contacts gives their addresses.", one_line(wanted)))?, None)
        } else if address.contains('@') {
            match open.iter().copied().find(|c| c.emails.iter().any(|e| e.value.trim().eq_ignore_ascii_case(&address))) {
                Some(card) => of(card, Some(address)),
                None => tasks::Assignee { name: String::new(), address, contact: String::new() },
            }
        } else {
            let named: Vec<&Contact> = open.iter().copied().filter(|c| c.name.trim().eq_ignore_ascii_case(wanted)).collect();
            let found: Vec<&Contact> = if named.is_empty() { open.iter().copied().filter(|c| c.name.to_lowercase().contains(&lower)).collect() } else { named };
            match found.as_slice() {
                [card] => of(card, None),
                [] => return Err(format!("No contact named “{}”: give a contact's address (search_contacts) or a mail address.", one_line(wanted))),
                many => return Err(format!("“{}” names several contacts ({}): give one's address (search_contacts).", one_line(wanted), many.iter().take(5).map(|c| one_line(&c.name)).collect::<Vec<_>>().join(", "))),
            }
        };
        out.push(person);
    }
    Ok(out)
}

fn task_json(task: &Task) -> Value {
    json!({
        "uri": links::task_uri(&task.uid),
        "uid": task.uid,
        "title": task.title,
        "notes": task.notes,
        "checklist": checklist_json(&task.notes),
        "location": task.location,
        "status": match task.status { Status::NeedsAction => "needs-action", Status::InProcess => "in-process", Status::Completed => "completed", Status::Cancelled => "cancelled" },
        "start": task.start,
        "due": task.due,
        "estimate": task.estimate,
        "priority": task.priority,
        "before": task.margins.before,
        "after": task.margins.after,
        "kind": task.kind,
        "tags": task.categories,
        "assigned_to": assignees_json(&task.assigned_to),
        "projects": task.projects,
        "repeat": task.repeat,
        "list": task.list_id,
        "list_name": task.list,
        "read_only": task.read_only,
        "parent": task.parent(),
        // The appointment it prepares (`pairs`).
        "appointment": sioul_core::pairs::appointment_of(task).map(|uid| links::event_uri(&uid)),
        // Which time of a repeating appointment, when it names one (`pairs::OCCURRENCE`).
        "occurrence": Some(task.occurrence.as_str()).filter(|o| !o.is_empty()),
        // A pharmacy or renewal errand Sioul made, by its own mark (`health::ERRAND`): "refill", "renew"; null for any other task.
        "errand": Some(task.errand.as_str()).filter(|e| !e.is_empty()),
    })
}

/// The steps of a bigger task an agent may see, in their sequence: one line
/// each, and as data.
fn steps_shown(desk: &Desk, parent: &str) -> (Vec<String>, Value) {
    let steps: Vec<&Task> = tasks::steps_of(&desk.loaded.tasks, parent).into_iter().filter(|t| desk.allows(&t.uid)).collect();
    let lines = steps.iter().enumerate().map(|(k, t)| format!("{}. {}  [{}]", k + 1, one_line(&t.title), t.uid)).collect();
    let data = steps.iter().map(|t| json!({ "uid": t.uid, "uri": links::task_uri(&t.uid), "title": t.title, "status": task_json(t)["status"] })).collect();
    (lines, Value::Array(data))
}

pub fn get_task(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let task = find_open_task(s, &desk, &args.needed("task")?)?;
    // Its steps in their order, those kept from agents left out.
    let (lines, steps) = steps_shown(&desk, &task.uid);
    // Every field of the task, as update_task and add_task take them (the standing rule of 12 December 2026).
    let (record, _) = super::fields::task_record(s, &desk.loaded, &desk.consent, &task);
    // Its notes as an agent reads any text: a code or a password in them masked.
    let (assigned_to, unnamed) = assignees_shown(&desk.loaded, &desk.consent, &task.assigned_to);
    let whole = task.clone();
    let task = Task { notes: masked_notes(s, &task.notes), assigned_to, ..task };
    let mut data = task_json(&task);
    // Those kept from agents, counted and never named.
    data["assigned_kept_from_agents"] = json!(unnamed);
    // A card kept from agents: its words neither (review 33 R33-4).
    data["location"] = record.get("location").cloned().unwrap_or_default();
    data["steps"] = steps;
    // Why the plan gives it no time today ("" when it does).
    data["why_not_today"] = json!(super::read::why_not_today(&desk, &task.uid).unwrap_or(""));
    // Whether it can be done now, and if not why and until when.
    super::read::say_possible(&mut data, &desk, Some(&task), &desk.hours_to_come(s));
    data["errand_by"] = json!(super::read::errand_by(&desk, &task.uid));
    let (on_way, done_at) = super::read::trip_of(&desk, &task);
    data["on_way"] = on_way;
    data["done_at"] = json!(done_at);
    // Its time planned (its block), and when it was done, as add_task, update_task and complete_task take them.
    for name in ["at", "block_minutes", "done_on"] {
        data[name] = record.get(name).cloned().unwrap_or(Value::Null);
    }
    // A task that comes back says when its last turn was done (TODO 15f), as the window's
    // « Done this week » shows it; `fields.done_on` stays its COMPLETED time, for a task done.
    if data["done_on"].as_str().is_none_or(str::is_empty)
        && task.comes_back()
        && let Some(turn) = task.turn.filter(|t| t.how == sioul_core::tasks::TurnEnd::Done)
    {
        data["done_on"] = json!(super::fields::local_time(turn.at));
    }
    let mut record = record;
    // Its turns in the record are the newest twenty; `turns_before` pages back, the twenty before that
    // instant (review 23: every turn readable, not only the last twenty).
    if let Some(before) = args.raw("turns_before").and_then(Value::as_i64) {
        let all: Vec<sioul_core::turns::Ended> = sioul_core::turns::all_in(&sioul_core::turns::folder()).into_iter().filter(|t| t.task == task.uid && t.at < before).collect();
        record.insert("turns".into(), json!(turns_read(s, &whole, all[all.len().saturating_sub(20)..].to_vec()).iter().map(|t| super::fields::turn_shown(t, &|uri| desk.consent.allows(uri))).collect::<Vec<_>>()));
    }
    data["fields"] = Value::Object(record);
    // Its supplies (docs/supplies.md): what it plans, and done, what it used, each with its supply's name.
    let (supplies, used, supply_lines) = supplies_shown(s, &task);
    data["supplies"] = supplies;
    data["supplies_used"] = used;
    data["call"] = json!(super::kit::call_card(s, &desk.loaded, &desk.consent, &task));
    // An appointment kept from agents: not even its address.
    if data["appointment"].as_str().is_some_and(|uri| !desk.consent.allows(uri)) {
        data["appointment"] = Value::Null;
    }
    let text = std::iter::once(format!("{} · {}  <{}>", one_line(&task.title), one_line(&task.list), links::task_uri(&task.uid))).chain(supply_lines).chain(lines).chain(checklist_lines(&task.notes)).collect::<Vec<_>>().join("\n");
    Ok(Answer { text, data })
}

/// A task's supplies for an agent: what it plans, and, done, what it used
/// (null while it is open), each {supply, name, quantity, unit}; and the
/// lines that say them.
fn supplies_shown(s: &Session, task: &Task) -> (Value, Value, Vec<String>) {
    use sioul_core::supplies::{self, Use};
    if task.supplies.is_empty() && !task.used_said {
        return (json!([]), Value::Null, Vec::new());
    }
    let list = s.config.records_root().and_then(|root| supplies::List::load(&root).ok()).unwrap_or_default();
    let data = |uses: &[Use]| Value::Array(uses.iter().map(|u| json!({ "supply": u.id, "name": list.get(&u.id).map_or(u.id.as_str(), |x| x.name_shown()), "quantity": u.quantity, "unit": list.get(&u.id).map_or("", |x| x.unit.as_str()) })).collect());
    let words = |uses: &[Use]| uses.iter().map(|u| supplies::named(u, &list, &s.tr)).collect::<Vec<_>>().join(", ");
    let mut lines = Vec::new();
    if !task.supplies.is_empty() {
        lines.push(one_line(&s.say("supplies-task-uses", &[("what", words(&task.supplies))])));
    }
    let used = if task.status == Status::Completed {
        lines.push(one_line(&s.say("supplies-task-used", &[("what", words(supplies::used_by(task)))])));
        data(supplies::used_by(task))
    } else {
        Value::Null
    };
    (data(&task.supplies), used, lines)
}

/// The most steps one call adds: a composed task is a few small steps.
pub const MOST_STEPS: usize = 30;

/// The steps asked: a title each, or {title, estimate}, in order.
fn steps_asked(args: &Args) -> Result<Vec<(String, u32)>, String> {
    let wrong = || "“steps” is a list of titles, or of {title, estimate}.".to_string();
    let items = args.raw("steps").and_then(Value::as_array).ok_or_else(wrong)?;
    if items.is_empty() || items.len() > MOST_STEPS {
        return Err(format!("“steps” holds 1 to {MOST_STEPS} steps."));
    }
    items
        .iter()
        .map(|item| {
            let (title, estimate) = match item {
                Value::String(title) => (title.as_str(), None),
                Value::Object(fields) => {
                    if let Some(other) = fields.keys().find(|k| !matches!(k.as_str(), "title" | "estimate")) {
                        return Err(format!("A step takes “title” and “estimate”, not “{}”.", one_line(other)));
                    }
                    (fields.get("title").and_then(Value::as_str).ok_or_else(wrong)?, fields.get("estimate"))
                }
                _ => return Err(wrong()),
            };
            let title = one_line(title).trim().to_string();
            if title.is_empty() {
                return Err("A step has a title.".into());
            }
            let minutes = match estimate {
                None | Some(Value::Null) => 0,
                Some(value) => value.as_u64().filter(|m| (1..=600).contains(m)).ok_or("A step's “estimate” is a whole number of minutes, 1 to 600.")? as u32,
            };
            Ok((title, minutes))
        })
        .collect()
}

pub fn add_steps(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let whole = find_open_task(s, &desk, &args.needed("task")?)?;
    may_change(&desk.consent, &links::task_uri(&whole.uid))?;
    if !whole.status.is_open() {
        return Err(format!("“{}” is done: steps of it would never be offered. Open it again first (update_task).", one_line(&whole.title)));
    }
    let asked = steps_asked(args)?;
    // In the bigger task's list, when it can be written; else where new tasks go.
    let list = tasks::lists().into_iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == whole.list_id).or_else(tasks::default_list).ok_or_else(|| s.tr.text("task-no-list-yet", None))?;
    let (zone, now) = (sioul_core::zone::current(), sioul_core::zone::now());
    let mut place = tasks::next_in_sequence(tasks::steps_of(&desk.loaded.tasks, &whole.uid), &now);
    let mut files = Vec::new();
    for (title, estimate) in &asked {
        // A step says the domain of its bigger task (review 23 R23-6).
        let edit = TaskEdit { title: title.clone(), estimate: *estimate, parent: whole.uid.clone(), sort_order: Some(place), area: whole.area.clone(), ..TaskEdit::default() };
        place = place.saturating_add(tasks::SEQUENCE_GAP);
        let mut path = tasks::new_path(&list);
        while path.present() {
            path = tasks::new_path(&list);
        }
        let text = tasks::new_task(&edit, &vdir::new_name(), &zone, &now)?;
        vdir::write_item(&path, &text)?;
        files.push(FileChange { path, before: None, after: Some(text) });
    }
    let mut counted = s.tr.counted(asked.len());
    counted.set("title", one_line(&whole.title));
    let line = s.tr.text("agent-steps-added", Some(&counted));
    say_in_window(line.clone(), files);
    let after = Desk::read(s);
    let (lines, steps) = steps_shown(&after, &whole.uid);
    Ok(Answer { text: std::iter::once(line).chain(lines).collect::<Vec<_>>().join("\n"), data: json!({ "uri": links::task_uri(&whole.uid), "steps": steps, "sent": false }) })
}

pub fn move_step(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let step = find_open_task(s, &desk, &args.needed("step")?)?;
    may_change(&desk.consent, &links::task_uri(&step.uid))?;
    let Some(parent) = step.parent().map(str::to_string) else {
        return Err(s.say("task-not-a-step", &[("title", one_line(&step.title))]));
    };
    let whole = desk.loaded.tasks.iter().find(|t| t.uid == parent).map_or_else(|| parent.clone(), |t| t.title.clone());
    let before = match args.text("before")? {
        Some(wanted) => {
            let other = find_open_task(s, &desk, &wanted)?;
            if other.parent() != Some(parent.as_str()) {
                return Err(s.say("task-not-a-step-of", &[("title", one_line(&other.title)), ("whole", one_line(&whole))]));
            }
            Some(other.uid)
        }
        None => None,
    };
    let steps = tasks::steps_of(&desk.loaded.tasks, &parent);
    let writes = tasks::reorder(&steps, &step.uid, before.as_deref())?;
    let file_of = |uid: &str| steps.iter().find(|t| t.uid == uid).copied();
    // Renumbered, every step written is one the agent may change, in a list that can be written.
    for (uid, _) in &writes {
        let Some(other) = file_of(uid) else { continue };
        if other.read_only {
            return Err(s.tr.text("task-read-only", None));
        }
        if !desk.allows(uid) {
            return Err(access::kept("Another step of this task"));
        }
    }
    let mut files = Vec::new();
    for (uid, place) in &writes {
        let Some(other) = file_of(uid) else { continue };
        let current = crate::files::read_to_string(&other.key).map_err(|e| format!("{}: {e}", other.key))?;
        let text = tasks::set_sequence(&current, *place, &sioul_core::zone::now())?;
        if text != current {
            vdir::write_item(Path::new(&other.key), &text)?;
            files.push(FileChange::of(Path::new(&other.key), Some(current)));
        }
    }
    let after = Desk::read(s);
    let (lines, steps) = steps_shown(&after, &parent);
    if files.is_empty() {
        return Ok(Answer { text: std::iter::once("Nothing changed: the step is there already.".to_string()).chain(lines).collect::<Vec<_>>().join("\n"), data: json!({ "uri": links::task_uri(&step.uid), "changed": false, "steps": steps }) });
    }
    let line = s.say("agent-step-moved", &[("title", one_line(&step.title)), ("whole", one_line(&whole))]);
    say_in_window(line.clone(), files);
    Ok(Answer { text: std::iter::once(line).chain(lines).collect::<Vec<_>>().join("\n"), data: json!({ "uri": links::task_uri(&step.uid), "changed": true, "steps": steps, "sent": false }) })
}

/// What `at` asks of a task: None, nothing (not given); Some(None), left to
/// the plan again ("" or "none"); Some(Some(time)), planned at that time
/// ("2026-12-12T15:05", the person's time zone).
pub(super) fn at_asked(args: &Args) -> Result<Option<Option<String>>, String> {
    if !args.has("at") {
        return Ok(None);
    }
    match args.text("at")? {
        None => Ok(Some(None)),
        Some(text) if text.eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(_) => Ok(Some(args.moment("at")?)),
    }
}

/// The time `at` names, in Unix seconds: a day and a time; a day alone is no time.
pub(super) fn time_asked(at: &str, zone: &TimeZone) -> Result<i64, String> {
    Some(at)
        .filter(|at| at.contains('T'))
        .and_then(|at| at.parse::<jiff::civil::DateTime>().ok())
        .and_then(|d| d.to_zoned(zone.clone()).ok())
        .map(|z| z.timestamp().as_second())
        .ok_or_else(|| format!("“at” is a day and a time, as 2026-10-05T09:00; not “{}”.", one_line(at)))
}

/// The time a task is planned at, as agents read it: its block to come or
/// under way ("2026-12-12T15:05", the person's time zone) and its minutes;
/// else a time given in the day view before blocks (`Task::at`), with no
/// length; ("", 0) for none.
pub(super) fn planned_of(s: &Session, task: &Task) -> (String, u32) {
    let zone = sioul_core::zone::current();
    let stamp = sioul_core::zone::now().timestamp().as_second();
    let found = blocks_of(s, &task.uid, stamp, &zone);
    match sioul_core::blocks::Blocks::of(&found, std::slice::from_ref(task), stamp, &zone).pins.remove(&task.uid) {
        Some(pin) => (jiff::Timestamp::from_second(pin.start).map(|t| t.to_zoned(zone.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default(), pin.minutes()),
        None => (task.at.clone(), 0),
    }
}

/// The length asked of a task's time block (`block_minutes`), 0 when not given.
pub(super) fn block_minutes(args: &Args) -> Result<u32, String> {
    Ok(args.number("block_minutes", 0, i64::from(sioul_core::blocks::SHORTEST), 1440)? as u32)
}

/// A task's time blocks where the plan reads them (the weeks of events, and
/// the calendars for blocks further ahead), each file once, from a day ago
/// on; never one given a guest (a meeting with others now) nor one another
/// application made repeat: those stay as they are, as in the window.
fn blocks_of(s: &Session, uid: &str, stamp: i64, zone: &TimeZone) -> Vec<agenda::Occurrence> {
    let chosen = s.config.tasks.blocks.clone().unwrap_or_default();
    let mut found = agenda::occurrences(stamp - 86_400, stamp + 60 * 86_400);
    found.extend(sioul_core::blocks::read(&sioul_core::blocks::calendars(&chosen), stamp - 86_400, stamp + sioul_core::blocks::AHEAD_DAYS * 86_400, zone));
    let mut seen = std::collections::BTreeSet::new();
    found.retain(|b| b.task == uid && !b.with_others && !b.recurring && seen.insert(b.key.clone()));
    found
}

/// A task's time, planned before anything is written (`plan_pin`), then
/// written (`PinPlan::write`): the time block the window's "Do at…" and
/// `event_to_task` make, so that the task shows at that time in Today and on
/// the agenda's day, and can be ticked and timed there.
pub(super) struct PinPlan {
    /// Unix seconds.
    pub start: i64,
    pub end: i64,
    /// Its block: its file, its text before (None: made now), its text
    /// after, its UID. None: no calendar can take it, and the time is kept
    /// on the task itself (`blocks::given_at`), nothing made anywhere.
    block: Option<(PathBuf, Option<String>, String, String)>,
}

impl PinPlan {
    /// Written: the block, then the task (its file at `task_path`, read as
    /// it is now) tied to that block alone. The files changed, for Undo.
    pub(super) fn write(self, task_path: &Path, now: &Zoned) -> Result<Vec<FileChange>, String> {
        let mut files = Vec::new();
        let task_before = crate::files::read_to_string(task_path).map_err(|e| format!("{}: {e}", task_path.display()))?;
        let task_text = match self.block {
            Some((path, before, text, uid)) => {
                if before.as_deref() != Some(text.as_str()) {
                    vdir::write_item(&path, &text)?;
                    files.push(FileChange::of(&path, before));
                }
                sioul_core::blocks::task_pinned(&task_before, Some(&uid), now)?
            }
            None => sioul_core::blocks::given_at(&task_before, self.start, now)?,
        };
        if task_text != task_before {
            vdir::write_item(task_path, &task_text)?;
            files.push(FileChange::of(task_path, Some(task_before)));
        }
        Ok(files)
    }

    /// "Planned at 2026-12-12 15:05–15:35.", for the answer.
    pub(super) fn said(&self, zone: &TimeZone) -> String {
        let at = |seconds: i64, form: &str| jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(zone.clone()).strftime(form).to_string()).unwrap_or_default();
        let kept = if self.block.is_none() { " No calendar takes its time blocks: the time is kept on the task itself (Tasks ⚙ chooses a calendar for them)." } else { "" };
        format!("Planned at {}–{}.{kept}", at(self.start, "%Y-%m-%d %H:%M"), at(self.end, "%H:%M"))
    }
}

/// A task planned at `start` (Unix seconds; None: its block's own start, to
/// change its length) for `minutes` (0: its block's own length, else what
/// the plan lays for it, `laid`, else its estimate), as the window's "Do
/// at…" plans it (`sioul-app`'s `blocks::pin`, from the same pieces of
/// `sioul_core::blocks`): its block to come moved there, else one made in
/// the calendar its blocks go into (`blocks::place_of`, never one made by
/// Sioul); none can take it, the time kept on the task itself. Never before
/// the current five minutes, except a block under way keeping its start.
/// Nothing written.
pub(super) fn plan_pin(s: &Session, task: &Task, start: Option<i64>, minutes: u32, laid: Option<u32>) -> Result<PinPlan, String> {
    use sioul_core::blocks::{self, Blocks, Place};
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    if !task.status.is_open() {
        return Err("A task done or dropped is given no time: open it again first (“status”).".into());
    }
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let found = blocks_of(s, &task.uid, stamp, &zone);
    let current = Blocks::of(&found, std::slice::from_ref(task), stamp, &zone).pins.remove(&task.uid).filter(|p| Path::new(&p.key).present_file());
    let Some(start) = start.or(current.as_ref().map(|p| p.start)) else {
        return Err("“block_minutes” needs “at”: this task has no time yet.".into());
    };
    if start < stamp.div_euclid(300) * 300 && current.as_ref().is_none_or(|p| p.start != start) {
        return Err(s.tr.text("task-pin-before-now", None));
    }
    if current.as_ref().is_some_and(|p| p.read_only) {
        return Err(s.tr.text("task-pinned-read-only", None));
    }
    let minutes = match (minutes, &current) {
        (0, Some(pin)) => pin.minutes(),
        (0, None) => blocks::default_minutes(task, laid, s.config.tasks.estimate.unwrap_or(30)),
        (m, _) => m,
    }
    .max(blocks::SHORTEST);
    let end = start + i64::from(minutes) * 60;
    let block = match current {
        Some(pin) => {
            let path = PathBuf::from(&pin.key);
            let before = crate::files::read_to_string(&path).map_err(|_| s.tr.text("agenda-gone", None))?;
            let text = blocks::moved(&before, start, end, &zone)?;
            let text = blocks::titled(&text, &task.title, &zone).unwrap_or(text);
            Some((path, Some(before), text, pin.uid))
        }
        None => match blocks::place_of(&s.config, task) {
            Place::Nowhere => None,
            Place::Found(calendar) => {
                let uid = vdir::new_name();
                let text = blocks::new_block(task, &uid, start, end, s.config.tasks.block_alarms, &now)?;
                Some((calendar.dir.join(format!("{uid}.ics")), None, text, uid))
            }
        },
    };
    Ok(PinPlan { start, end, block })
}

/// A task left to the plan again (`at` cleared), as the window's "Let the
/// plan place it" does (`sioul-app`'s `blocks::unpin`): its blocks not begun
/// deleted, one under way ending now, those over kept (the record of the
/// work done); its tie to a block, and a time kept on the task itself, taken
/// out. Written; the files changed, for Undo.
pub(super) fn unpin(s: &Session, task: &Task) -> Result<Vec<FileChange>, String> {
    use sioul_core::blocks::{self, Closing};
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let mut files = Vec::new();
    // A leg (`anchors`) belongs to its appointment: it stays.
    for block in blocks_of(s, &task.uid, stamp, &zone).iter().filter(|b| !b.read_only && b.anchor.is_none()) {
        let path = PathBuf::from(&block.key);
        let Ok(before) = crate::files::read_to_string(&path) else { continue };
        match blocks::closing(block.start, block.end, stamp) {
            Closing::Keep => {}
            Closing::Delete => {
                vdir::remove_item(&path)?;
                files.push(FileChange { path, before: Some(before), after: None });
            }
            Closing::EndAt(end) => {
                let text = blocks::ended(&before, end, &zone)?;
                vdir::write_item(&path, &text)?;
                files.push(FileChange::of(&path, Some(before)));
            }
        }
    }
    let task_path = PathBuf::from(&task.key);
    let before = crate::files::read_to_string(&task_path).map_err(|e| format!("{}: {e}", task.key))?;
    let text = blocks::task_pinned(&before, None, &now)?;
    if text != before {
        vdir::write_item(&task_path, &text)?;
        files.push(FileChange::of(&task_path, Some(before)));
    }
    Ok(files)
}

pub fn update_task(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let task = find_open_task(s, &desk, &args.needed("task")?)?;
    may_change(&desk.consent, &links::task_uri(&task.uid))?;
    let moved = notes_from_fields(s, args, &task.notes)?;
    let args = &Args::of(&moved);
    // Its title, place and notes given back as they were read, masked: as they are (review 82).
    let named = named_as_read(s, args, &["title", "location", "notes"], &super::fields::task_record(s, &desk.loaded, &desk.consent, &task).0, &task.notes)?;
    let lists = lists_said(s, args, &task.notes);
    let args = &Args::of(&named);
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    // Every field (`fields`), merged over the task as the agent reads it (`get_task`'s `fields`);
    // those with an argument of their own (at, status, parent, list…) given as that argument.
    let mut edit = TaskEdit::of(&task);
    let (more, asked) = match super::fields::given(args)? {
        Some(given) => {
            let (record, hidden) = super::fields::task_record(s, &desk.loaded, &desk.consent, &task);
            super::fields::task_fields(s, &desk.loaded, &desk.consent, Some((&record, &hidden)), &given, args, &mut edit)?
        }
        None => (serde_json::Map::new(), super::fields::TaskAsked::default()),
    };
    // Fields that mean nothing here are refused before anything is written (review 22 R22-24).
    super::fields::meaningful(&edit, &asked)?;
    // A delay that follows the season: the hemisphere of the weather's place, on the routine (R22-16),
    // unless the agent said it (review 23: a value given is kept, never overwritten).
    let south_given = super::fields::given(args)?.is_some_and(|given| given.contains_key("south"));
    if edit.every_winter > 0 && !south_given {
        edit.south = tasks::south_of(&s.config);
    }
    // The tasks that come first, where a wait's gap is written: each one the agent may change, before anything is written.
    let others: Vec<(Task, Option<tasks::Gap>)> = asked.others.iter().map(|(uid, gap)| others_task(s, &desk, uid).map(|t| (t, *gap))).collect::<Result<_, _>>()?;
    let joined = args.joined(more);
    let args = &Args::of(&joined);
    // Moved to another list, its steps go with it: never one kept from agents
    // (an errand made a step of it), refused before anything is written, as
    // `move_step` refuses it (review of 36002ea, low 27).
    // Made a step of another (`composed::demote` moves it and its steps into
    // that task's list) or a task of its own again: the same (the check of
    // ef8c0ca, item 2).
    let moves_steps = args.text("list")?.is_some_and(|l| l != task.list_id) || args.has("parent");
    let kept_below = || {
        let (mut seen, mut below) = (std::collections::BTreeSet::new(), vec![task.uid.clone()]);
        while let Some(at) = below.pop() {
            for step in desk.loaded.tasks.iter().filter(|t| t.parent() == Some(at.as_str())) {
                if !desk.allows(&step.uid) {
                    return true;
                }
                if seen.insert(step.uid.clone()) {
                    below.push(step.uid.clone());
                }
            }
        }
        false
    };
    if moves_steps && kept_below() {
        return Err(access::kept("A step of this task"));
    }
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
    if let Some(title) = args.line("title")? {
        edit.title = title;
    }
    if args.has("notes") {
        edit.notes = args.body("notes")?;
    }
    if args.has("location") {
        let words = args.line("location")?.unwrap_or_default();
        // Words over a card kept from agents, which they read as none: refused (review 33 R33-2).
        if words != super::fields::location_shown(&desk.consent, edit.place.as_ref(), &edit.location) {
            super::fields::refuse_kept_place(&desk.consent, edit.place.as_ref(), "task")?;
            edit.location = words;
        }
    }
    if args.has("start") {
        edit.start = args.moment("start")?.unwrap_or_default();
    }
    if args.has("due") {
        edit.due = args.moment("due")?.unwrap_or_default();
    }
    if args.has("estimate") {
        edit.estimate = args.number("estimate", 0, 0, 6000)? as u32;
    }
    if args.has("priority") {
        edit.priority = args.number("priority", 0, 0, 9)? as u8;
    }
    if args.has("tags") {
        edit.categories = args.list("tags")?.iter().map(|tag| one_line(tag)).filter(|tag| !tag.is_empty()).collect();
    }
    if args.has("assigned_to") {
        // Those kept from agents, which they read as nobody, stay assigned.
        let kept: Vec<tasks::Assignee> = edit.assigned_to.iter().filter(|a| super::fields::assignee_kept(&desk.consent, &desk.loaded.contacts, a)).cloned().collect();
        edit.assigned_to = assignees(&desk.loaded.contacts, &|uri| desk.consent.allows(uri), &args.list("assigned_to")?)?;
        edit.assigned_to.extend(kept);
    }
    if let Some(m) = minutes(args, "before")? {
        edit.margins.before = m;
    }
    if let Some(m) = minutes(args, "after")? {
        edit.margins.after = m;
    }
    // Sioul's mark of a health errand (`health::ERRAND`): set, changed or taken away when said.
    if args.has("errand") {
        let word = args.line("errand")?.unwrap_or_default();
        edit.errand = Some(sioul_core::health::errand_edit_of(&word).ok_or_else(|| format!("errand: \"{word}\" is neither refill, renew nor none."))?);
    }
    // Notes its list would cut (Google Tasks keeps 8,192 characters): said, nothing written.
    if edit.notes != task.notes {
        let provider = tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == task.list_id).map(|c| sioul_core::capabilities::provider_of_collection(s.config.account(&c.account), &c));
        if provider.is_some_and(|p| sioul_core::capabilities::notes_too_long(p, &edit.notes)) {
            return Err(s.tr.text("notes-google-too-long", None));
        }
    }
    // A supply line new to the task, in a list someone shares with the person, names them, unless the
    // agent named its owner (review-2 S6); a line it had keeps its own (`supplies::owned`).
    edit.supplies = sioul_core::supplies::owned_in(&edit.supplies, &task.supplies, &task.list_id, sioul_core::supplies::Stocks::here);
    // A mail's tie, a card's and the people named, new to a task of a list others see, go to the local file (review 26 R26-3).
    let audience = tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == task.list_id).map_or(1, |c| c.audience());
    let apart = links::kept_off_shared(&mut edit, Some(&task), audience);
    let mut text = tasks::apply(&current, &edit, &zone, &now)?;
    // Finished by this change: its supplies follow once it is written (docs/supplies.md).
    let mut finished = false;
    if let Some(status) = args.text("status")? {
        let status = match status.as_str() {
            "needs-action" => Status::NeedsAction,
            "in-process" => Status::InProcess,
            "completed" => Status::Completed,
            "cancelled" => Status::Cancelled,
            other => return Err(format!("“status” is needs-action, in-process, completed or cancelled; not “{}”.", one_line(other))),
        };
        if status != task.status {
            finished = status == Status::Completed;
            text = tasks::set_status(&text, status, &zone, &now)?;
        }
    }
    // How it went today (`fields.felt`), as the window's "How was it?" writes it.
    if let Some(felt) = &asked.felt {
        text = tasks::set_felt(&text, felt, now.date(), &now)?;
    }
    // What people have (`fields.supplies_held`), each that person's word on that thing.
    if let Some(held) = asked.held.as_ref().filter(|h| !h.is_empty()) {
        text = sioul_core::supplyneeds::with_held(&text, held, &now.timestamp()).ok_or("This task's file does not read.")?;
    }
    // Who takes a child's task (`fields.holder`), as the child's page answers it.
    if let Some(holder) = &asked.holder {
        text = super::fields::holder_written(s, &task.list_id, &text, holder.as_ref())?;
    }
    // The day it is free for (`fields.optional_on`), as the preset of a turn skipped writes it.
    if let Some(day) = asked.optional_on {
        text = tasks::set_optional_on(&text, day, &now)?;
    }
    // The tie's window (`fields.appointment_from`, `fields.appointment_by`): its start and its
    // date asked written from its appointment's time, as the window says (`pairs::set_window`).
    if asked.window_from.is_some() || asked.window_by.is_some() {
        let from = asked.window_from.clone().unwrap_or_else(|| task.tie_from.clone());
        let by = asked.window_by.clone().unwrap_or_else(|| task.tie_by.clone());
        if (from.as_str(), by.as_str()) != (task.tie_from.as_str(), task.tie_by.as_str()) {
            let window = sioul_core::tiewindow::Window::of_words(&from, &by)?;
            let uid = sioul_core::pairs::appointment_of(&task).ok_or("This task is tied to no appointment: tie it first (attach_to_event), then give its window.")?;
            let found = find_event(&desk.consent, &uid)?;
            let now_task = Task { read_only: task.read_only, key: task.key.clone(), ..tasks::task_of_text(&text, &zone).ok_or("This task's file does not read.")? };
            text = sioul_core::pairs::set_window(&now_task, &text, &found.text, window, &now)?;
        }
    }
    // The meal it is tied « Avant » (`fields.meal`, `fields.meal_on`), as « Cuisiner… » ties it (`mealtie`).
    text = super::fields::meal_tie_written(s, &text, &asked, &desk.loaded.tasks, &now)?;
    // A turn's self-care or chore and its version (`fields.meaning_on`, `fields.long_on`), as the card's pills write them.
    if let Some(said) = asked.meaning_on {
        let (day, meaning) = said.unwrap_or((now.date(), tasks::Meaning::Unsaid));
        text = tasks::set_meaning_on(&text, day, meaning, &now)?;
    }
    if let Some(said) = asked.long_on {
        text = match said {
            Some((day, long)) => tasks::set_long_on(&text, day, Some(long), &now)?,
            None => tasks::set_long_on(&text, now.date(), None, &now)?,
        };
    }
    // What waits of a routine that adds up, as said (`fields.amount_on`).
    if let Some(said) = asked.amount_on {
        text = tasks::set_amount_on(&text, said, &now)?;
    }
    // When it was done (`fields.done_on`, or `done_on`), for a task done once this change is made.
    if let Some(at) = super::write::done_on(args, &now)? {
        if !tasks::task_of_text(&text, &zone).is_some_and(|t| t.status == Status::Completed) {
            return Err("“done_on” is when a task done was done: give it with its status completed, or use complete_task.".into());
        }
        text = super::write::completed_on(&text, &at, &now)?;
    }
    // What it used (`fields.supplies_used`), as the window's "What it used" puts it right: for a
    // task done once this change is made; the stock follows once it is written (`supplies_after`).
    if let Some(used) = &asked.used {
        if !tasks::task_of_text(&text, &zone).is_some_and(|t| t.status == Status::Completed) {
            return Err(s.tr.text("supplies-not-done", None));
        }
        text = sioul_core::supplies::with_used(&text, used, &sioul_core::supplies::Stocks::here().owner_for(&task.list_id), &now)?;
    }
    // A time asked (`at`, `block_minutes`): planned before anything is written, from the task as
    // this change leaves it, written last (`PinPlan`, `unpin`). Cleared: left to the plan again.
    let at = at_asked(args)?;
    let length = block_minutes(args)?;
    let clear = matches!(at, Some(None));
    let start = match &at {
        Some(Some(at)) => Some(Some(time_asked(at, &zone)?)),
        None if length > 0 => Some(None),
        _ => None,
    };
    let pin = match start {
        Some(start) => {
            let mut edited = tasks::task_of_text(&text, &zone).ok_or("This task's file does not read.")?;
            (edited.key, edited.list_id, edited.read_only) = (task.key.clone(), task.list_id.clone(), task.read_only);
            Some(plan_pin(s, &edited, start, length, desk.plan.items.get(&task.uid).map(|p| p.laid))?)
        }
        None => None,
    };
    // Done for good (a repeating one's turn comes back open), its bigger tasks with it when it
    // was the last step, as far as agents may change them (docs/tasks.md, "Composed tasks"):
    // worked out before anything is written.
    let for_good = task.status != Status::Completed && sioul_core::composed::done_for_good(&text);
    let module = for_good && sioul_core::composed::module_closes(&s.config, &desk.loaded.tasks, &task.uid, now.timestamp().as_second());
    let closing = if module { Some(closing_allowed(&desk.consent, &tasks::all(&zone), &task.uid, &now).map_err(|r| r.said(&s.tr))?) } else { None };
    // From phase 12 Sioul's own rule closes it (preset `bigger-task-closes`), at the window's or the phone's next
    // pass, said there with Undo: nothing of it runs inside an agent's call (review of bindings-1, M6). The agent
    // is told of a bigger task it may see.
    let soon = if for_good && !module && sioul_core::composed::closes_bigger(&s.config) { closing_allowed(&desk.consent, &tasks::all(&zone), &task.uid, &now).ok().and_then(|(_, title)| title) } else { None };
    // Its other ends and its new waits checked before anything is written (review 7, S7, S8).
    other_ends_checked(s, &desk.consent, &desk.loaded.events, &task.uid, &text, &task.key, &task.list_id, &asked)?;
    let mut files = Vec::new();
    let mut used = String::new();
    let mut missed = Vec::new();
    // The ties kept off a shared list written first, put back if the task's write fails (review 27 R27-7).
    let ((), tied) = super::write::apart_then(&task.uid, &apart, || if text != current { vdir::write_item(Path::new(&task.key), &text) } else { Ok(()) })?;
    if text != current {
        files.push(FileChange::of(Path::new(&task.key), Some(current.clone())));
        used = crate::tasks::supplies_after(s, &task, &text, finished);
        // Its timer, its turn and its steps, as complete_task.
        if finished {
            let after = crate::tasks::after_done(s, &desk.loaded.tasks, &task.uid);
            merge_files(&mut files, after.files);
            missed = after.problems;
        }
    }
    files.extend(tied);
    let mut line = s.say("agent-task-changed", &[("title", one_line(&edit.title))]);
    line.push_str(&super::write::kept_off_said(s, &apart));
    if !used.is_empty() {
        line = format!("{line} {}", one_line(&used));
    }
    if let Some((closing, Some(whole))) = closing {
        let closed = closing.write()?;
        missed.extend(crate::tasks::after_closing(s, &desk.loaded.tasks, &closed));
        merge_files(&mut files, closed);
        line = format!("{line} {}", s.say("composed-done-too", &[("whole", one_line(&whole))]));
    } else if let Some(whole) = soon {
        line = format!("{line} {}", s.say("composed-closes-soon", &[("whole", one_line(&whole))]));
    }
    if let Some(said) = super::write::missed_said(&missed) {
        line = format!("{line} {said}");
    }
    if let Some(list) = args.text("list")?.filter(|l| *l != task.list_id) {
        let target = tasks::lists().into_iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == list).ok_or_else(|| s.tr.text("task-list-no-tasks", None))?;
        // What the list would not keep (Google Tasks'), said first, as the window asks.
        let provider = sioul_core::capabilities::provider_of_collection(s.config.account(&target.account), &target);
        let family: Vec<&Task> = std::iter::once(&task).chain(desk.loaded.tasks.iter().filter(|t| t.parent() == Some(task.uid.as_str()))).collect();
        let mut losses: Vec<&str> = family.iter().flat_map(|t| sioul_core::capabilities::task_losses(t, provider)).collect();
        losses.sort_unstable();
        losses.dedup();
        if !losses.is_empty() && !args.flag("confirm")? {
            return Err(format!("{}: {}. Give “confirm”: true to move it all the same.", s.tr.text("task-list-would-lose", None), losses.iter().map(|l| s.tr.text(&format!("loss-{l}"), None)).collect::<Vec<_>>().join(", ")));
        }
        if family.iter().any(|t| t.read_only) {
            return Err(s.tr.text("task-read-only", None));
        }
        // The task and its steps, each through the move journal, in one change; into a list that
        // keeps no link (Google Tasks), a tie to an appointment undone in that same change (part
        // E0.9): a move that fails unties nothing (review of ab7daa4, later 5).
        let was: Vec<(PathBuf, String)> = family.iter().filter_map(|t| Some((PathBuf::from(&t.key), if t.uid == task.uid { current.clone() } else { crate::files::read_to_string(&t.key).ok()? }))).collect();
        // Each supply line kept in the stock it was in (review-2 S5).
        let change = sioul_core::pairs::moved_into(&family, &target.dir, &list, &sioul_core::supplies::Stocks::here(), &desk.loaded.events, provider == sioul_core::capabilities::Provider::GoogleTasks, &now)?;
        let mut written = change.write()?;
        // As a move: there before (the task as it was before this call), the old file gone.
        for f in written.iter_mut() {
            if let Some((_, before)) = was.iter().find(|(p, _)| *p == f.path) {
                f.before = Some(before.clone());
            }
        }
        for f in &written {
            files.retain(|g| g.path != f.path);
        }
        files.extend(written);
        line = s.say("agent-task-moved", &[("title", one_line(&edit.title)), ("list", target.label(&s.config, &s.tr))]);
    }
    // A step of another, or a task of its own again: after the rest, from the files as they are now.
    if let Some(parent) = args.text("parent")? {
        let all = tasks::all(&zone);
        let keeper = |c: &Collection| sioul_core::capabilities::provider_of_collection(s.config.account(&c.account), c);
        let (planned, said) = if parent.eq_ignore_ascii_case("none") {
            (sioul_core::composed::promote(&all, &task.uid, &now), s.say("agent-made-own", &[("title", one_line(&edit.title))]))
        } else {
            let open = desk.open_tasks();
            let whole = read::find_named(s, &open, &desk.loaded.tasks, &|uid| desk.allows(uid), &parent, "This task")?;
            may_change(&desk.consent, &links::task_uri(&whole.uid))?;
            (sioul_core::composed::demote(&all, &task.uid, &whole.uid, &tasks::lists(), &keeper, args.flag("confirm")?, &now), s.say("agent-made-step", &[("title", one_line(&edit.title)), ("whole", one_line(&whole.title))]))
        };
        let change = planned.map_err(|r| refused(s, r))?;
        if !change.is_empty() {
            merge_files(&mut files, change.write()?);
            line = said;
        }
    }
    // Its time last, on the task's file as it is now (moved to another list, or made a step, it may be another).
    let mut planned = Value::Null;
    if pin.is_some() || clear {
        let fresh = tasks::all(&zone).into_iter().find(|t| t.uid == task.uid).ok_or("This task is no longer there.")?;
        match pin {
            Some(plan) => {
                let said = plan.said(&zone);
                planned = json!({ "at": read::instant(plan.start), "end": read::instant(plan.end) });
                merge_files(&mut files, plan.write(Path::new(&fresh.key), &now)?);
                line = format!("{line} {said}");
            }
            None => merge_files(&mut files, unpin(s, &fresh)?),
        }
    }
    // Its waits with a gap, written in the tasks that come first, as the window writes them (`work::set_waits`).
    for (other, gap) in &others {
        let was = crate::files::read_to_string(&other.key).map_err(|e| format!("{}: {e}", other.key))?;
        let written = match gap {
            Some(gap) => tasks::set_gap(&was, &task.uid, *gap, &now)?,
            None => tasks::without_gap(&was, &task.uid, &now)?,
        };
        if written != was {
            vdir::write_item(Path::new(&other.key), &written)?;
            merge_files(&mut files, vec![FileChange::of(Path::new(&other.key), Some(was))]);
        }
    }
    // What it frees and its appointment (creation design §6), at their other ends.
    merge_files(&mut files, other_ends(s, &desk.consent, &desk.loaded.events, &task.uid, &asked)?);
    if files.is_empty() {
        return Ok(Answer { text: "Nothing changed: the task already says so.".into(), data: json!({ "uri": links::task_uri(&task.uid), "changed": false }) });
    }
    say_in_window(line.clone(), files);
    let text = std::iter::once(line).chain(lists).collect::<Vec<_>>().join("\n");
    Ok(Answer { text, data: json!({ "uri": links::task_uri(&task.uid), "changed": true, "sent": false, "planned": planned }) })
}

/// What `other_ends` and the task's own waits would refuse, checked before
/// anything is written (review 7, S7 and S8): the task as it will read
/// (`text`, at `key` in `list_id`), a wait it gains that would close a loop
/// (either way: a task it waits for already waiting for it, or a task it
/// frees that it already waits for), what it frees each able to take the
/// wait and open to the agent, its appointment found and, for a task already
/// written, accepted by the pairing as it is. Refused, nothing is written and
/// the agent is told why: it never makes the task twice by trying again.
pub(super) fn other_ends_checked(s: &Session, consent: &Consent, events: &[agenda::EventRef], uid: &str, text: &str, key: &str, list_id: &str, asked: &super::fields::TaskAsked) -> Result<(), String> {
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let before = tasks::all(&zone);
    let was = before.iter().find(|t| t.uid == uid).cloned();
    let mut all: Vec<Task> = before.iter().filter(|t| t.uid != uid).cloned().collect();
    let mut me = tasks::task_of_text(text, &zone).ok_or("The task's file does not read.")?;
    (me.key, me.list_id, me.read_only) = (key.to_string(), list_id.to_string(), was.as_ref().is_some_and(|t| t.read_only));
    all.push(me);
    let title = |u: &str| before.iter().find(|t| t.uid == u).map(|t| t.title.clone()).unwrap_or_else(|| u.to_string());
    let waited_before = tasks::waits_of(&before, uid).0;
    if let Some(other) = tasks::waits_of(&all, uid).0.into_iter().filter(|w| !waited_before.contains(w)).find(|w| tasks::would_loop(&all, uid, w)) {
        return Err(s.say("task-waits-loop", &[("title", one_line(&title(&other)))]));
    }
    if let Some(frees) = &asked.frees {
        let freed_before = tasks::frees_of(&before, uid);
        let fresh: Vec<String> = frees.iter().filter(|f| !freed_before.contains(f)).cloned().collect();
        if let Some(other) = tasks::loop_among(&all, uid, &fresh, true) {
            return Err(s.say("task-waits-loop", &[("title", one_line(&title(&other)))]));
        }
        let kept = |u: &str| !consent.allows(&links::task_uri(u));
        let (_, others) = tasks::frees_written(&all, uid, text, frees, &kept, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|u| frees_refused(frees, &u))?;
        for (other, _) in &others {
            may_change(consent, &links::task_uri(other))?;
        }
    }
    if let Some(Some(event)) = &asked.appointment {
        let found = find_event(consent, event)?;
        // The task as it will read (its list, its state as asked), new or not: a refusal the
        // pairing would give after the write is given now (review 8 R8-3).
        let me = all.iter().find(|t| t.uid == uid).ok_or("The task's file does not read.")?;
        sioul_core::pairs::attach_checked(&all, me, text, &event_file(&found), None, events, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|r| r.said(&s.tr))?;
    }
    Ok(())
}

/// What a task's `fields` ask of its other ends (creation design §6), once
/// the task `uid` is written, from the files as they are now: the tasks it
/// frees (`frees`), as « Libère » writes them (`tasks::frees_written`: the
/// wait in each, or in this one when that one's list only reads), those
/// kept from agents left as they are; its appointment (`appointment`), tied
/// as attach_to_event ties it, beside any other task before it, or untied as
/// detach_from_event. The files changed, to say with the task's.
pub(super) fn other_ends(s: &Session, consent: &Consent, events: &[agenda::EventRef], uid: &str, asked: &super::fields::TaskAsked) -> Result<Vec<FileChange>, String> {
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let mut files = Vec::new();
    if let Some(frees) = &asked.frees {
        let all = tasks::all(&zone);
        let task = all.iter().find(|t| t.uid == uid).ok_or("This task is no longer there.")?;
        let own = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
        let kept = |u: &str| !consent.allows(&links::task_uri(u));
        let (text, others) = tasks::frees_written(&all, uid, &own, frees, &kept, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|u| frees_refused(frees, &u))?;
        // Each task written one the agent may change, before anything is written.
        for (other, _) in &others {
            may_change(consent, &links::task_uri(other))?;
        }
        if text != own {
            vdir::write_item(Path::new(&task.key), &text)?;
            files.push(FileChange::of(Path::new(&task.key), Some(own)));
        }
        for (other, text) in others {
            let Some(found) = all.iter().find(|t| t.uid == other) else { continue };
            let was = crate::files::read_to_string(&found.key).ok();
            vdir::write_item(Path::new(&found.key), &text)?;
            files.push(FileChange::of(Path::new(&found.key), was));
        }
    }
    if let Some(appointment) = &asked.appointment {
        let all = tasks::all(&zone);
        let task = all.iter().find(|t| t.uid == uid).cloned().ok_or("This task is no longer there.")?;
        let change = match appointment {
            Some(event) => {
                let found = find_event(consent, event)?;
                sioul_core::pairs::attach_turn(&all, uid, &event_file(&found), None, events, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|r| r.said(&s.tr))?
            }
            None => match sioul_core::pairs::appointment_of(&task) {
                Some(event) => {
                    let found = find_event(consent, &event).ok();
                    let file = found.as_ref().map(event_file);
                    sioul_core::pairs::detach(&task, file.as_ref(), &now).map_err(|r| r.said(&s.tr))?
                }
                None => sioul_core::composed::Change::default(),
            },
        };
        if !change.is_empty() {
            merge_files(&mut files, change.write()?);
        }
    }
    Ok(files)
}

/// The tasks before the event `event_uid` as `before` asks (creation design
/// §6): each new one tied as attach_to_event ties it (the next time of a
/// repeating one), beside the others; each taken out untied as
/// detach_from_event, never deleted; those kept from agents left as they
/// are. One at a time, from the files as they are then. The files changed.
pub(super) fn before_written(s: &Session, consent: &Consent, events: &[agenda::EventRef], event_uid: &str, asked: &[String]) -> Result<Vec<FileChange>, String> {
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let read_now = || -> Result<(Vec<Task>, Found, agenda::EventRef), String> {
        let found = find_event(consent, event_uid)?;
        let reference = agenda::event_ref(&found.text, &found.path.display().to_string(), &zone).ok_or("This event's file does not read.")?;
        Ok((tasks::all(&zone), found, reference))
    };
    let (all, _, reference) = read_now()?;
    let tied: Vec<String> = sioul_core::pairs::preparations_of(&all, &reference).into_iter().map(|t| t.uid.clone()).filter(|u| consent.allows(&links::task_uri(u))).collect();
    let mut files = Vec::new();
    for gone in tied.iter().filter(|u| !asked.contains(u)) {
        let (all, found, _) = read_now()?;
        let Some(task) = all.iter().find(|t| t.uid == *gone) else { continue };
        may_change(consent, &links::task_uri(gone))?;
        let change = sioul_core::pairs::untie(task, &found.uid, Some(&event_file(&found)), &now).map_err(|r| r.said(&s.tr))?;
        merge_files(&mut files, change.write()?);
    }
    for new in asked.iter().filter(|u| !tied.contains(u)) {
        let (all, found, _) = read_now()?;
        let change = sioul_core::pairs::attach_turn(&all, new, &event_file(&found), None, events, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|r| r.said(&s.tr))?;
        merge_files(&mut files, change.write()?);
    }
    Ok(files)
}

/// A task that comes first, where a wait's gap is written (`fields.wait_gaps`):
/// one the agent may change, in a list that can be written.
pub(super) fn others_task(s: &Session, desk: &Desk, uid: &str) -> Result<Task, String> {
    let task = desk.loaded.tasks.iter().find(|t| t.uid == uid).cloned().ok_or_else(|| format!("No task “{}”: list_tasks gives their UIDs.", one_line(uid)))?;
    may_change(&desk.consent, &links::task_uri(uid))?;
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    Ok(task)
}

pub fn delete_task(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let task = find_open_task(s, &desk, &args.needed("task")?)?;
    may_change(&desk.consent, &links::task_uri(&task.uid))?;
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    let now = sioul_core::zone::now();
    // Its time blocks to come go with it, as the window deletes them.
    let chosen = s.config.tasks.blocks.clone().unwrap_or_default();
    let blocks = sioul_core::blocks::to_come_of(&task.uid, &chosen, now.timestamp().as_second(), now.time_zone());
    let gone: Vec<PathBuf> = std::iter::once(PathBuf::from(&task.key)).chain(blocks).collect();
    // Each through the one rule first (`agenda::guard`): one refused, none taken out.
    let change = agenda::Change::Delete;
    if let Some(refusal) = gone.iter().find_map(|path| agenda::guard(path, change).err()) {
        return Err(s.tr.text(refusal.word(&change), None));
    }
    let mut files = Vec::new();
    for path in gone {
        let Ok(text) = crate::files::read_to_string(&path) else { continue };
        vdir::remove_item(&path)?;
        files.push(FileChange { path, before: Some(text), after: None });
    }
    let line = s.say("agent-task-deleted", &[("title", one_line(&task.title))]);
    say_in_window(line.clone(), files);
    Ok(Answer { text: line, data: json!({ "uri": links::task_uri(&task.uid), "deleted": true, "sent": false }) })
}

/// The other tasks that name `old`, as they are now: what a conversion's
/// ties change, to undo them. Searched in the lines unfolded: a long line
/// (a wait under Sioul's own name, `X-SIOUL-RELATED-TO`) may fold inside a
/// UID (the interop check of 49a9978, #3: Undo then lost the tie).
fn naming(tasks: &[Task], old: &str) -> Vec<(PathBuf, Option<String>)> {
    tasks
        .iter()
        .filter(|t| t.uid != old)
        .filter_map(|t| crate::files::read_to_string(&t.key).ok().filter(|text| sioul_core::lines::unfold(text).iter().any(|line| line.contains(old))).map(|text| (PathBuf::from(&t.key), Some(text))))
        .collect()
}

/// Every file a replacement touches, before it is written: to say it and undo it.
fn before_of(plan: &appointments::Replacement) -> Vec<(PathBuf, Option<String>)> {
    plan.files().into_iter().map(|p| (p.clone(), crate::files::read_to_string(&p).ok())).collect()
}

fn after_of(before: Vec<(PathBuf, Option<String>)>) -> Vec<FileChange> {
    before.into_iter().map(|(path, was)| FileChange::of(&path, was)).collect()
}

/// An event found for an agent, as the pairing reads it.
fn event_file(found: &Found) -> sioul_core::pairs::EventFile<'_> {
    sioul_core::pairs::EventFile { path: &found.path, text: &found.text, writable: !found.calendar.read_only }
}

pub fn attach_to_event(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let task = find_open_task(s, &desk, &args.needed("task")?)?;
    may_change(&desk.consent, &links::task_uri(&task.uid))?;
    let found = find_event(&desk.consent, &args.needed("event")?)?;
    may_change(&desk.consent, &links::event_uri(&found.uid))?;
    let zone = sioul_core::zone::current();
    let all = tasks::all(&zone);
    // One time of a repeating event, as asked; its next by default (`pairs::attach_turn`).
    let asked = args.text("occurrence")?.filter(|o| !o.trim().is_empty());
    let recurring = agenda::event_ref(&found.text, "", &zone).is_some_and(|r| r.recurring);
    let turn = match asked.as_ref().filter(|_| recurring) {
        Some(asked) => Some(sioul_core::pairs::turn_asked(&found.text, asked, &zone).ok_or_else(|| format!("This event has no time “{}”: give one of its coming dates (2026-11-10) or times (2026-11-10T11:00).", one_line(asked)))?),
        None => None,
    };
    let change = sioul_core::pairs::attach_turn(&all, &task.uid, &event_file(&found), turn.as_ref().map(|t| t.rid.as_str()), &desk.loaded.events, &sioul_core::pairs::links_kept(&s.config), &sioul_core::zone::now()).map_err(|r| r.said(&s.tr))?;
    // Tied already, as it is: nothing written, nothing said in the window.
    if change.is_empty() {
        return Ok(Answer { text: "Nothing changed: the task is tied to this appointment already.".into(), data: json!({ "uri": links::task_uri(&task.uid), "event": links::event_uri(&found.uid), "due": task.due, "occurrence": Some(task.occurrence.as_str()).filter(|o| !o.is_empty()), "changed": false, "sent": false }) });
    }
    let files = change.write()?;
    let task = tasks::all(&zone).into_iter().find(|t| t.uid == task.uid).unwrap_or(task);
    let summary = agenda::edit_of_text(&found.text, &zone).map(|e| e.title).unwrap_or_default();
    let tied_to = Some(task.occurrence.as_str()).filter(|o| !o.is_empty()).and_then(|rid| agenda::turn_named(&found.text, rid, &zone));
    let line = match &tied_to {
        Some(turn) => s.say("agent-attached-time", &[("title", one_line(&task.title)), ("event", one_line(&summary)), ("when", sioul_core::pairs::turn_when(turn.start, turn.all_day, &s.tr, &zone))]),
        None => s.say("agent-attached", &[("title", one_line(&task.title)), ("event", one_line(&summary))]),
    };
    say_in_window(line.clone(), files);
    Ok(Answer { text: line, data: json!({ "uri": links::task_uri(&task.uid), "event": links::event_uri(&found.uid), "due": task.due, "occurrence": Some(task.occurrence.as_str()).filter(|o| !o.is_empty()), "sent": false }) })
}

pub fn detach_from_event(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let task = find_open_task(s, &desk, &args.needed("task")?)?;
    may_change(&desk.consent, &links::task_uri(&task.uid))?;
    let found = sioul_core::pairs::appointment_of(&task).and_then(|uid| find_event(&desk.consent, &uid).ok());
    let file = found.as_ref().map(event_file);
    let change = sioul_core::pairs::detach(&task, file.as_ref(), &sioul_core::zone::now()).map_err(|r| r.said(&s.tr))?;
    let files = change.write()?;
    let line = s.say("agent-detached", &[("title", one_line(&task.title))]);
    say_in_window(line.clone(), files);
    Ok(Answer { text: line, data: json!({ "uri": links::task_uri(&task.uid), "sent": false }) })
}

pub fn task_to_event(s: &Session, args: &Args) -> Result<Answer, String> {
    let desk = Desk::read(s);
    let task = find_open_task(s, &desk, &args.needed("task")?)?;
    may_change(&desk.consent, &links::task_uri(&task.uid))?;
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let chosen = s.config.tasks.blocks.clone().unwrap_or_default();
    let blocks = sioul_core::blocks::to_come_of(&task.uid, &chosen, now.timestamp().as_second(), &zone);
    // Its time: its block's, else its own; what the agent gives over it.
    let block_time = blocks.first().and_then(|p| agenda::edit_of(p)).map(|e| agenda::on_zone(e, &zone)).and_then(|e| {
        let at = |m: &str| m.parse::<jiff::civil::DateTime>().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second());
        Some((at(&e.start)?, at(&e.end)?))
    });
    let mut edit = appointments::event_of(&task, appointments::time_of(&task, block_time, &zone), now.date(), &zone);
    if let Some(start) = args.moment("start")? {
        if !start.contains('T') {
            return Err("“start” is a time, as 2026-10-05T09:00.".into());
        }
        // Its length kept, from its new start.
        let length = edit.end.parse::<jiff::civil::DateTime>().ok().zip(edit.start.parse::<jiff::civil::DateTime>().ok()).and_then(|(e, b)| e.since(b).ok());
        edit.start = start.clone();
        edit.end = length.and_then(|l| start.parse::<jiff::civil::DateTime>().ok()?.checked_add(l).ok()).map(|e| e.strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or(start);
    }
    if let Some(end) = args.moment("end")? {
        edit.end = end;
    }
    let target = calendar_named(&args.text("calendar")?.unwrap_or_default(), s)?;
    // With steps, or asked: the task stays, paired with the appointment it prepares (`pairs`).
    let all = tasks::all(&zone);
    let has_steps = all.iter().any(|t| t.status.is_open() && t.parent() == Some(task.uid.as_str()));
    if has_steps || args.flag("keep_task")? {
        let (mut change, path) = sioul_core::pairs::appointment_for(&all, &task.uid, &edit, &target, &sioul_core::pairs::links_kept(&s.config), &now).map_err(|r| r.said(&s.tr))?;
        // The block whose time the appointment takes, as the window removes the one it was opened
        // from (part E0.8): its block to come at the very same times; never one repeating, nor one
        // with guests (`blocks::to_come_of` gives neither).
        let times = agenda::first_times(&change.made.iter().map(|(_, t)| t.clone()).next().unwrap_or_default(), &zone);
        change.gone.extend(blocks.iter().filter(|b| crate::files::read_to_string(b).ok().and_then(|t| agenda::first_times(&t, &zone)) == times && times.is_some()).cloned());
        let files = change.write()?;
        let new_uid = appointments::uid_in(&path);
        let line = s.say("agent-attached", &[("title", one_line(&task.title)), ("event", one_line(&edit.title))]);
        say_in_window(line.clone(), files);
        let falls = for_you_line(s, &edit.start, &edit.end, &edit.clock);
        return Ok(Answer { text: format!("{line}\n<{}>{}", links::event_uri(&new_uid), if falls.is_empty() { String::new() } else { format!("\n{falls}") }), data: json!({ "uri": links::event_uri(&new_uid), "task": links::task_uri(&task.uid), "kept": true, "sent": false, "for_you_line": falls }) });
    }
    let plan = appointments::task_to_event(&task, &desk.loaded.tasks, &blocks, &edit, &target, &appointments::held_in(&desk.loaded.tasks, &desk.loaded.events), &zone).map_err(|r| r.said(&s.tr))?;
    let mut before = before_of(&plan);
    let tied = naming(&desk.loaded.tasks, &task.uid);
    plan.write()?;
    let new_uid = appointments::uid_in(&plan.to);
    let retied = appointments::retie(&desk.loaded.tasks, &task.uid, &new_uid, true, &now);
    before.extend(tied.into_iter().filter(|(p, _)| retied.contains(p)));
    let files = after_of(before);
    let line = s.say("agent-task-to-event", &[("title", one_line(&task.title)), ("calendar", target.label(&s.config, &s.tr))]);
    say_in_window(line.clone(), files.into_iter().filter(|f| f.before.is_some() || f.after.is_some()).collect());
    // Its hours in a time for you (docs/areas.md, "Time for you"): said once, for the agent to say; the event holds.
    let falls = for_you_line(s, &edit.start, &edit.end, &edit.clock);
    Ok(Answer { text: format!("{line}\n<{}>{}", links::event_uri(&new_uid), if falls.is_empty() { String::new() } else { format!("\n{falls}") }), data: json!({ "uri": links::event_uri(&new_uid), "was": links::task_uri(&task.uid), "sent": false, "for_you_line": falls }) })
}

pub fn event_to_task(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let found = find_event(&consent, &args.needed("event")?)?;
    may_change(&consent, &links::event_uri(&found.uid))?;
    if found.calendar.read_only {
        return Err(s.tr.text("agenda-read-only", None));
    }
    let list = match args.text("list")? {
        Some(id) => tasks::lists().into_iter().find(|c| !c.read_only && format!("{}/{}", c.account, c.id) == id).ok_or_else(|| s.tr.text("task-list-no-tasks", None))?,
        None => tasks::default_list().ok_or_else(|| s.tr.text("task-no-list-yet", None))?,
    };
    let now = sioul_core::zone::now();
    let place = |task: &Task| sioul_core::blocks::calendar_of(&s.config, task, &s.tr);
    let plan = appointments::event_to_task(&found.path, &list, &place, s.config.tasks.block_alarms, &appointments::held_in(&loaded.tasks, &loaded.events), &now).map_err(|r| r.said(&s.tr))?;
    let mut before = before_of(&plan);
    let tied = naming(&loaded.tasks, &found.uid);
    plan.write()?;
    let new_uid = appointments::uid_in(&plan.to);
    let retied = appointments::retie(&loaded.tasks, &found.uid, &new_uid, false, &now);
    before.extend(tied.into_iter().filter(|(p, _)| retied.contains(p)));
    let files = after_of(before);
    let title = agenda::edit_of_text(&found.text, now.time_zone()).map(|e| e.title).unwrap_or_default();
    let line = s.say("agent-event-to-task", &[("title", one_line(&title)), ("list", list.label(&s.config, &s.tr))]);
    say_in_window(line.clone(), files.into_iter().filter(|f| f.before.is_some() || f.after.is_some()).collect());
    Ok(Answer { text: format!("{line}\n<{}>", links::task_uri(&new_uid)), data: json!({ "uri": links::task_uri(&new_uid), "was": links::event_uri(&found.uid), "sent": false }) })
}

#[cfg(test)]
mod frees_words_tests {
    /// A `frees` refused says which way (review 9 N9-c): one asked that can take no wait, or one
    /// taken away whose line can only be read.
    #[test]
    fn a_frees_refused_says_which_way() {
        let asked = vec!["b".to_string()];
        assert!(super::frees_refused(&asked, "b").contains("can take no wait"));
        assert!(super::frees_refused(&asked, "c").contains("cannot be taken away"));
        assert!(super::frees_refused(&asked, "c: not read").contains("can take no wait"));
    }
}
