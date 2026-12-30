// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Temps libre commun » in the Day and the Week (shared availability,
//! design §4 and its amendment of 23 December 2026): the other people with
//! an agenda here (`together::owners`), each in their colour, and, for those
//! ticked on this device, their busy time drawn over the hours, built up
//! where several are busy at once. Made on the agenda's job, from the events
//! it read before the agendas' filter took any out: a person's agenda may be
//! unticked in « Agendas » and still count here.

use crate::backend::{load_config, tr};
use serde::Serialize;
use sioul_core::agenda::Occurrence;
use sioul_core::together::{self, Basis, Known, Layer, Who};
use std::collections::BTreeMap;

/// One person as the drop-down lists them.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct PersonShown {
    /// `Who::id`: `person:<id>`, `card:<UID>`.
    pub id: String,
    pub name: String,
    /// "#rrggbb": theirs as chosen, else the palette's.
    pub colour: String,
    /// Ticked on this device.
    pub on: bool,
    /// What their time rests on, in one or two words: "" read today, « lu hier », « non lu ».
    pub said: String,
    /// Their cards' mail addresses, lower case: what tells an event's guests
    /// among them (« Trouver un moment… » ticks the event's own people;
    /// review 29 R29-7).
    pub addresses: Vec<String>,
}

/// The people and the layers over `window`, for the people ticked
/// (`ticked`, their colours `colours`), from `all` (every agenda's events
/// read for the days shown) and the cards and persons loaded (`loaded`).
/// Nobody: nothing, and the drop-down stays hidden.
pub(crate) fn made(all: &[Occurrence], window: (i64, i64), ticked: &[String], colours: &BTreeMap<String, String>, loaded: &sioul_core::links::Loaded, now: i64) -> (Vec<PersonShown>, Vec<Layer>) {
    let config = load_config();
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let agendas: Vec<sioul_core::agendas::Agenda> = sioul_core::agendas::all(&config).into_iter().map(|a| a.with_persons(&persons)).collect();
    let collections = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars);
    // Each calendar's sync state read once per reload (review 29 R29-19).
    let (addresses, read) = sioul_core::agendas::addresses_and_read(&collections, &config);
    let owners = together::owners(&agendas, &addresses, &loaded.contacts, &persons);
    if owners.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let name_of = |who: &Who| match who {
        Who::Person(id) => persons.get(id).map(|p| p.name.clone()).unwrap_or_default(),
        Who::Card(uid) => loaded.contacts.iter().find(|c| c.uid == *uid).map(|c| c.name.clone()).unwrap_or_default(),
        Who::Me => String::new(),
    };
    let mut people = Vec::new();
    let mut known: Vec<Known> = Vec::new();
    let mut chosen: Vec<String> = Vec::new();
    // Kept colours are each person's own (written at their first tick, review 29 R29-6); one not
    // ticked yet shows the first colour nobody has.
    let kept: Vec<String> = colours.values().filter(|c| together::rgb(c).is_some()).cloned().collect();
    for (who, places) in &owners {
        let id = who.id();
        let colour = colours.get(&id).filter(|c| together::rgb(c).is_some()).cloned().unwrap_or_else(|| together::free_colour(&kept).to_string());
        let on = ticked.contains(&id);
        let mut said = String::new();
        if on {
            let sources: Vec<(String, Option<i64>)> = places.iter().map(|p| (p.clone(), read.get(p).copied().flatten())).collect();
            let theirs = together::theirs(who.clone(), &sources, all, window);
            said = said_of(&theirs.basis, now);
            known.push(theirs);
            chosen.push(colour.clone());
        }
        let cards: Vec<&str> = match who {
            Who::Person(id) => persons.get(id).map(|p| p.cards.iter().map(String::as_str).collect()).unwrap_or_default(),
            Who::Card(uid) => vec![uid.as_str()],
            Who::Me => Vec::new(),
        };
        let addresses: Vec<String> = loaded.contacts.iter().filter(|c| cards.contains(&c.uid.as_str())).flat_map(|c| c.emails.iter().map(|e| e.value.trim().to_lowercase())).filter(|a| !a.is_empty()).collect();
        people.push(PersonShown { id, name: name_of(who), colour, on, said, addresses });
    }
    (people, together::layers(&known, &chosen, window))
}

/// The other people with an agenda here, each in their colour, ticked or not
/// on this device: what « Trouver un moment… » offers in « Avec ».
pub(crate) fn people(shared: &crate::backend::Shared) -> Vec<PersonShown> {
    let (ticked, colours) = sioul_core::agendaview::together_in(&sioul_core::agendaview::path());
    made(&[], (0, 0), &[], &colours, &crate::work::loaded(shared), 0).0.into_iter().map(|p| PersonShown { on: ticked.contains(&p.id), ..p }).collect()
}

/// « Trouver un moment… » (design §5): up to three times for the event's
/// length within a window, free for you and for the people asked, from what
/// the plan keeps of your time and the agendas of theirs here
/// (`together::find`), each with whom it rests on in a few words; none:
/// what to say, and a wider window to search. `asked`: {with: \[ids\],
/// minutes, from, to (Unix seconds; to 0: fourteen days), before, after,
/// work, near: [weekday, minute] | null, keep: [start, end] | null, ignore:
/// the event's own UID}. Off the window's thread: it reads every agenda.
pub(crate) fn find_view(shared: &crate::backend::Shared, asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let from = asked["from"].as_i64().filter(|f| *f > 0).unwrap_or(stamp);
    let to = asked["to"].as_i64().filter(|t| *t > from).unwrap_or(from + 14 * 86_400).min(from + 60 * 86_400);
    let with: Vec<String> = asked["with"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let ignore = asked["ignore"].as_str().unwrap_or_default().to_string();
    let pair = |key: &str| asked[key].as_array().and_then(|a| Some((a.first()?.as_i64()?, a.get(1)?.as_i64()?)));
    let request = together::Request {
        window: (from, to),
        minutes: u32::try_from(asked["minutes"].as_u64().unwrap_or(60)).unwrap_or(60).clamp(5, 24 * 60),
        before: u32::try_from(asked["before"].as_u64().unwrap_or(0)).unwrap_or(0),
        after: u32::try_from(asked["after"].as_u64().unwrap_or(0)).unwrap_or(0),
        work: asked["work"].as_bool().unwrap_or(false),
        near: pair("near").and_then(|(d, m)| Some((u8::try_from(d).ok()?, u16::try_from(m).ok()?))),
        keep: pair("keep"),
        ignore: vec![ignore.clone()],
    };
    let loaded = crate::work::loaded(shared);
    // Every agenda's events, the one being planned never counted against itself.
    let all: Vec<Occurrence> = together::leaving_out(crate::agenda::every_event_between(shared, from - 86_400, to + 86_400), &request.ignore);
    let (people, _) = made(&all, (from, to), &with, &BTreeMap::new(), &loaded, stamp);
    let config = load_config();
    // Without a plan: the hours with meals, naps, nights, today's changes to the times for you and
    // the pinned blocks, as the plan reads them (review 29 R29-17).
    let settings = crate::work::plan_shown().map(|p| p.settings().clone()).unwrap_or_else(|| {
        let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
        let overrides = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path());
        sioul_core::plan::Settings::of_hours(&config.day_hours(), sioul_core::areas::TaskAreas::usual())
            .with_needs(&needs, BTreeMap::new())
            .with_days(sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path()))
            .with_for_you(&config.for_you, &overrides.for_you)
            .with_pins(sioul_core::blocks::Blocks::of(&all, &loaded.tasks, stamp, &zone))
    });
    let mut known = vec![together::mine(&settings, &all, (from, to), &zone, now.date())];
    let collections = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars);
    let read = sioul_core::agendas::last_read(&collections, &config);
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let agendas: Vec<sioul_core::agendas::Agenda> = sioul_core::agendas::all(&config).into_iter().map(|a| a.with_persons(&persons)).collect();
    let owners = together::owners(&agendas, &sioul_core::agendas::addresses(&collections, &config), &loaded.contacts, &persons);
    for id in &with {
        let Some(who) = Who::parse(id).filter(|w| *w != Who::Me) else { continue };
        let places = owners.get(&who).cloned().unwrap_or_default();
        let sources: Vec<(String, Option<i64>)> = places.iter().map(|p| (p.clone(), read.get(p).copied().flatten())).collect();
        known.push(together::theirs(who, &sources, &all, (from, to)));
    }
    // Your work hours over the window, day by day.
    let mut work_hours = Vec::new();
    let mut day = jiff::Timestamp::from_second(from).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or(now.date());
    while day.to_zoned(zone.clone()).map_or(false, |z| z.timestamp().as_second() < to) {
        work_hours.extend(settings.hours_on(day, &zone).into_iter().filter(|h| h.2.work).map(|h| (h.0, h.1)));
        let Ok(next) = day.tomorrow() else { break };
        day = next;
    }
    let found = together::find(&request, &known, &work_hours, stamp, &zone);
    let name = |id: &str| people.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
    let words = |p: &together::Proposal| rests_on_words(p, &found.rests_on, &name, stamp, request.work);
    // Each time's day and hours in Sioul's own time zone (review 29 R29-16: the window's clock may be another).
    let when = |p: &together::Proposal| -> String {
        let at = |s: i64| jiff::Timestamp::from_second(s).map(|t| t.to_zoned(zone.clone())).ok();
        match (at(p.start), at(p.end)) {
            (Some(a), Some(b)) => format!("{}  {}–{}", tr().day_short(a.date()), a.strftime("%H:%M"), b.strftime("%H:%M")),
            _ => String::new(),
        }
    };
    let times: Vec<serde_json::Value> = found.times.iter().map(|p| serde_json::json!({ "start": p.start, "end": p.end, "sure": p.sure, "in_work_hours": p.in_work_hours, "said": words(p), "when": when(p) })).collect();
    let none = if found.times.is_empty() && !found.kept {
        let at = |s: i64| jiff::Timestamp::from_second(s).map(|t| t.to_zoned(zone.clone()).strftime("%a %H:%M").to_string()).unwrap_or_default();
        let mut args = sioul_core::i18n::args();
        args.set("from", at(from));
        args.set("to", at(to));
        tr().text("together-none", Some(&args))
    } else {
        String::new()
    };
    serde_json::json!({ "people": people, "kept": found.kept, "times": times, "none": none, "wider": found.wider.map(|(a, b)| serde_json::json!({ "from": a, "to": b })) }).to_string()
}

/// Whom a time rests on, at the end of its line (design §5): « vous et Sam »,
/// « vous · Sam peut-être », « vous · Sam non lu », « lu hier », « Sam ne
/// peut pas », « pendant le travail ».
/// Each person's doubt is said of them alone (review 29 R29-8): « peut-être »
/// only for those perhaps busy then (`Proposal::unsure_for`); « pendant le
/// travail » only for a thing that is not work (`work`).
pub(crate) fn rests_on_words(time: &together::Proposal, rests_on: &[(Who, Basis)], name: &dyn Fn(&str) -> String, now: i64, work: bool) -> String {
    let say = |key: &str, who: &str| {
        let mut args = sioul_core::i18n::args();
        args.set("who", who.to_string());
        tr().text(key, Some(&args))
    };
    let mut with = vec![tr().text("together-you", None)];
    let mut after: Vec<String> = Vec::new();
    for (who, basis) in rests_on {
        let id = who.id();
        let named = name(&id);
        if time.cannot.contains(&id) {
            after.push(say("together-cannot", &named));
            continue;
        }
        match basis {
            Basis::Unread { .. } => after.push(say("together-person-unread", &named)),
            _ if time.unsure_for.contains(&id) => after.push(say("together-person-maybe", &named)),
            _ => {
                with.push(named);
                let read = said_of(basis, now);
                if !read.is_empty() {
                    after.push(read);
                }
            }
        }
    }
    let mut line = if with.len() > 1 {
        let mut args = sioul_core::i18n::args();
        args.set("first", with[..with.len() - 1].join(", "));
        args.set("last", with[with.len() - 1].clone());
        tr().text("together-and", Some(&args))
    } else {
        with.remove(0)
    };
    if time.in_work_hours && !work {
        after.push(tr().text("together-during-work", None));
    }
    for part in after {
        line.push_str(" · ");
        line.push_str(&part);
    }
    line
}

/// What a person's time rests on, in one or two words: nothing when read
/// within a day; « lu hier », « lu il y a 3 jours »; « non lu » when not read.
pub(crate) fn said_of(basis: &Basis, now: i64) -> String {
    match basis {
        Basis::Unread { .. } => tr().text("together-unread", None),
        Basis::Read { as_of, .. } if now - as_of > 86_400 && *as_of != i64::MAX => {
            let days = ((now - as_of) / 86_400).max(1);
            tr().text("together-read-days", Some(&tr().counted(usize::try_from(days).unwrap_or(1))))
        }
        Basis::Read { .. } => String::new(),
    }
}

/// The card `words` name, as typed in the agenda's « Un contact… » (an
/// address field's « `Name <address>` », an address, or a name): by its
/// address first, else the one card of that name, case aside. None when no
/// card, or several, answer.
pub(crate) fn card_named<'a>(contacts: &'a [sioul_core::contacts::Contact], words: &str) -> Option<&'a sioul_core::contacts::Contact> {
    let words = words.trim().trim_end_matches([',', ';']).trim();
    // A card's own address (« Lier à… » on the card, design §3.3): by its UID alone.
    if let Some(uid) = words.strip_prefix("sioul:contact/") {
        return contacts.iter().find(|c| !uid.is_empty() && c.uid == uid);
    }
    let address = words.rsplit_once('<').map(|(_, a)| a.trim_end_matches('>').trim()).unwrap_or(words);
    if address.contains('@') {
        return sioul_core::contacts::by_address(contacts, address);
    }
    let name = words.split('<').next().unwrap_or(words).trim();
    let mut found = contacts.iter().filter(|c| !name.is_empty() && c.name.trim().eq_ignore_ascii_case(name));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// What a choice of an agenda's owner wrote, for its line and its Undo.
#[derive(Debug, Clone)]
pub(crate) struct OwnerChosen {
    pub line: String,
    place: String,
    /// The agenda's words before.
    was: sioul_core::agendas::Said,
    /// The cards it wrote.
    cards: sioul_core::agentwrites::Said,
}

impl OwnerChosen {
    /// Its Undo: the cards as they were while each is still as the choice
    /// left it, then the agenda's four words; what went wrong, else "".
    pub(crate) fn put_back(&self, config: &std::path::Path) -> String {
        if !self.cards.files.is_empty() && !self.cards.put_back() {
            return tr().text("undo-too-late", None);
        }
        sioul_core::agendas::restore_owner(config, &self.place, &self.was).err().unwrap_or_default()
    }
}

/// Whose the agenda at `place` is, chosen (« À qui il est »): `words` « me »,
/// « program », "" for what its server says, one of your people
/// (`sioul:person/<id>`), or a contact (`sioul:contact/<UID>`, or as typed in
/// « Un contact… »: `card_named`). Sioul's words and the card's line, for
/// other programs, in one change (`together::owner_change`). On a thread of
/// its own: it reads and writes the cards.
pub(crate) fn choose_owner(place: &str, words: &str, contacts: &[sioul_core::contacts::Contact]) -> Result<OwnerChosen, String> {
    let config = load_config();
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let agenda = sioul_core::agendas::all(&config).into_iter().find(|a| a.id == place).ok_or_else(|| tr().text("together-no-agenda", None))?;
    let words = words.trim();
    let chosen = if words.is_empty() || matches!(words, "me" | "program") || words.starts_with("sioul:person/") {
        words.to_string()
    } else {
        sioul_core::links::contact_uri(&card_named(contacts, words).ok_or_else(|| tr().text("together-no-card", None))?.uid)
    };
    let addresses = sioul_core::agendas::addresses(&sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars), &config);
    let change = together::owner_change(&agenda, addresses.get(place).map(String::as_str), contacts, &persons, &chosen).map_err(|refused| match refused {
        together::OwnerRefused::NoCard if chosen.starts_with("sioul:person/") => tr().text("person-gone", None),
        together::OwnerRefused::NoCard => tr().text("together-no-card", None),
        _ => tr().text("agenda-owner-copy", None),
    })?;
    let line = owner_line(&agenda.name, &change, &persons);
    let was = config.agenda.calendars.get(place).cloned().unwrap_or_default();
    // Sioul's words first: they decide; a card that cannot be written then takes them back.
    let path = crate::backend::config_path();
    sioul_core::agendas::set_owner(&path, place, &change.owner, &persons)?;
    let files = match (sioul_core::composed::Change { written: change.writes, ..sioul_core::composed::Change::default() }).write() {
        Ok(files) => files,
        Err(problem) => {
            let _ = sioul_core::agendas::restore_owner(&path, place, &was);
            return Err(problem);
        }
    };
    Ok(OwnerChosen { line, place: place.to_string(), was, cards: sioul_core::agentwrites::Said { at: 0, line: String::new(), files } })
}

/// What the status line says of an owner chosen, and who reads the card it
/// was written in when its book is shared (review 29 R29-4 as corrected).
fn owner_line(agenda: &str, change: &together::OwnerChange, persons: &sioul_core::persons::Persons) -> String {
    use sioul_core::agendas::Owner;
    let mut args = sioul_core::i18n::args();
    args.set("agenda", agenda.to_string());
    let name = match &change.owner {
        Owner::Me => return tr().text("agenda-owner-me", Some(&args)),
        Owner::Program => return tr().text("agenda-owner-program", Some(&args)),
        Owner::Unsaid => return tr().text("agenda-owner-unsaid", Some(&args)),
        Owner::Person(id) => persons.get(id).map(|p| p.name.clone()).unwrap_or_default(),
        Owner::Contact(name) => name.clone(),
    };
    args.set("name", name);
    let line = tr().text("together-attached", Some(&args));
    match (change.card, &change.left) {
        // A book that cannot be written: Sioul alone keeps it.
        (Some(_), Some(together::OwnerRefused::ReadOnly(_))) => format!("{line} {}", tr().text("agenda-owner-card-left", None)),
        (Some(card), None) => match together::audience_line(tr(), &card.name, &sioul_core::contacts::book_seen_by(std::path::Path::new(&card.key))) {
            Some(said) => format!("{line} {said}"),
            None => line,
        },
        _ => line,
    }
}

/// An owner chosen, said with its Undo.
pub(crate) fn offer_owner_back(qt: &crate::backend::QtThread, shared: &std::sync::Arc<crate::backend::Shared>, chosen: OwnerChosen) {
    crate::mail::offer_back(qt, shared, chosen.line.clone(), move |qt, shared| {
        let problem = chosen.put_back(&crate::backend::config_path());
        crate::agenda::show_agenda(qt, shared);
        problem
    });
}

/// The agendas nobody said whose they are and that a card's line names (one
/// tied by « Un contact… » in 0.6.0, a card someone sent): each given its
/// owner's words once on this device, said with Undo
/// (`together::owners_said_by_cards`). Off the window's thread, once the
/// cards are read; nothing when no card names one.
pub(crate) fn owners_from_cards(qt: &crate::backend::QtThread, shared: &std::sync::Arc<crate::backend::Shared>) {
    let Some(loaded) = crate::work::loaded_known(shared) else { return };
    if !loaded.contacts.iter().any(|c| !c.busy_urls.is_empty() || !c.calendar_urls.is_empty()) {
        return;
    }
    let config = load_config();
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let addresses = sioul_core::agendas::addresses(&sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars), &config);
    let view = sioul_core::agendaview::path();
    let done = sioul_core::agendaview::owners_given_in(&view);
    for (place, card) in together::owners_said_by_cards(&sioul_core::agendas::all(&config), &addresses, &loaded.contacts, &persons, &done) {
        // Kept first: an owner taken back is never given again.
        if let Err(problem) = sioul_core::agendaview::owner_given_in(&view, &place) {
            eprintln!("sioul: an agenda's owner: {problem}");
            continue;
        }
        match choose_owner(&place, &card, &loaded.contacts) {
            Ok(mut chosen) => {
                chosen.line = format!("{} {}", chosen.line, tr().text("agenda-owner-from-card", None));
                offer_owner_back(qt, shared, chosen);
            }
            Err(problem) => eprintln!("sioul: an agenda's owner: {problem}"),
        }
    }
}

/// One calendar line of a card, as its card shows it: the agenda here that
/// reads it (its name), or none (its domain alone, with « Lire »).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct LineShown {
    pub url: String,
    pub domain: String,
    pub busy: bool,
    pub place: String,
    pub name: String,
    /// « non lu », « lu hier »…; "" read within the day.
    pub said: String,
}

/// An agenda « Lier à… » offers on a card.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct AgendaOffered {
    pub place: String,
    pub name: String,
    /// This card names it already.
    pub linked: bool,
}

/// What a contact card shows of its calendars and what its « Lier à… »
/// offers among agendas (design §3.2–3.3), by {uid}: {lines, agendas}.
/// Off the window's thread (`ask("card-agendas")`): it reads the settings
/// and every calendar's state.
pub(crate) fn card_view(shared: &crate::backend::Shared, asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let uid = asked["uid"].as_str().unwrap_or_default();
    let loaded = crate::work::loaded(shared);
    let Some(card) = loaded.contacts.iter().find(|c| !uid.is_empty() && c.uid == uid) else {
        return serde_json::json!({ "lines": [], "agendas": [] }).to_string();
    };
    let config = load_config();
    let collections = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars);
    let addresses = sioul_core::agendas::addresses(&collections, &config);
    let read = sioul_core::agendas::last_read(&collections, &config);
    let agendas = sioul_core::agendas::all(&config);
    let (lines, offered) = card_shown(card, &agendas, &addresses, &read, sioul_core::zone::now().timestamp().as_second());
    serde_json::json!({ "lines": lines, "agendas": offered }).to_string()
}

/// `card_view`'s making, from what was read.
pub(crate) fn card_shown(card: &sioul_core::contacts::Contact, agendas: &[sioul_core::agendas::Agenda], addresses: &BTreeMap<String, String>, read: &BTreeMap<String, Option<i64>>, now: i64) -> (Vec<LineShown>, Vec<AgendaOffered>) {
    let name_of = |place: &str| agendas.iter().find(|a| a.id == place).map(|a| a.name.clone()).unwrap_or_default();
    let lines = together::card_lines(card, addresses)
        .into_iter()
        .map(|line| {
            let place = line.place.clone().unwrap_or_default();
            let basis = match read.get(&place).copied().flatten() {
                Some(as_of) if !place.is_empty() => Basis::Read { as_of, until: None },
                _ => Basis::Unread { why: if place.is_empty() { together::Why::NoAgenda } else { together::Why::NeverRead } },
            };
            LineShown { name: name_of(&place), said: said_of(&basis, now), url: line.url, domain: line.domain, busy: line.busy, place }
        })
        .collect();
    let offered = together::attachable(agendas, addresses, card).into_iter().map(|(place, name, linked)| AgendaOffered { place, name, linked }).collect();
    (lines, offered)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// « Un contact… »'s words: a card by its address, else by its one name.
    #[test]
    fn a_card_is_named_by_its_address_or_its_one_name() {
        let card = |uid: &str, name: &str, email: &str| sioul_core::contacts::Contact { uid: uid.into(), name: name.into(), emails: vec![sioul_core::contacts::Labeled { label: String::new(), value: email.into() }], ..sioul_core::contacts::Contact::default() };
        let cards = vec![card("a", "Sam Exemple", "sam@example.org"), card("b", "Lou", "lou@example.org"), card("c", "Lou", "lou2@example.org")];
        assert_eq!(card_named(&cards, "Sam Exemple <sam@example.org>, ").map(|c| c.uid.as_str()), Some("a"));
        assert_eq!(card_named(&cards, "sam exemple").map(|c| c.uid.as_str()), Some("a"));
        assert_eq!(card_named(&cards, "Lou"), None, "two of that name: none guessed");
        assert_eq!(card_named(&cards, "lou2@example.org").map(|c| c.uid.as_str()), Some("c"));
        assert_eq!(card_named(&cards, "Nobody"), None);
        // « Lier à… » on a card names it by its own address.
        assert_eq!(card_named(&cards, "sioul:contact/c").map(|c| c.uid.as_str()), Some("c"));
        assert_eq!(card_named(&cards, "sioul:contact/"), None);
    }

    /// The card's « Disponibilités »: an address an agenda reads says how
    /// fresh it is; one no agenda reads says « non lu » (and gets « Lire »).
    #[test]
    fn a_card_s_calendar_lines_say_whether_they_are_read_here() {
        let now = 10 * 86_400;
        let card = sioul_core::contacts::Contact { uid: "c".into(), busy_urls: vec!["https://cloud.example.org/sam/".into(), "https://agenda.example.net/x".into()], ..sioul_core::contacts::Contact::default() };
        let addresses: BTreeMap<String, String> = [("a/sam".to_string(), "https://cloud.example.org/sam".to_string())].into();
        let read: BTreeMap<String, Option<i64>> = [("a/sam".to_string(), Some(now - 3 * 86_400))].into();
        let (lines, offered) = card_shown(&card, &[], &addresses, &read, now);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].place.as_str(), lines[0].said.is_empty()), ("a/sam", false), "read three days ago: said");
        assert_eq!((lines[1].place.as_str(), lines[1].domain.as_str(), lines[1].said.clone()), ("", "agenda.example.net", tr().text("together-unread", None)));
        assert!(offered.is_empty(), "no agenda here: nothing offered");
    }

    /// Whom a time rests on, at the end of its line (design §5).
    #[test]
    fn whom_a_time_rests_on_is_said_at_the_end_of_its_line() {
        let now = 10 * 86_400;
        let name = |id: &str| if id == "person:sam" { "Sam".to_string() } else { "Lou".to_string() };
        let time = |sure: bool, work: bool, cannot: &[&str]| together::Proposal { start: 0, end: 1, sure, in_work_hours: work, cannot: cannot.iter().map(|c| c.to_string()).collect(), unsure_for: if sure { vec![] } else { vec!["card:lou".to_string()] } };
        let read = Basis::Read { as_of: now, until: None };
        let sam = (Who::Person("sam".into()), read);
        let lou = (Who::Card("lou".into()), Basis::Unread { why: sioul_core::together::Why::NeverRead });
        let words = rests_on_words(&time(true, false, &[]), std::slice::from_ref(&sam), &name, now, false);
        assert!(words.contains("Sam") && !words.contains(" · "), "{words}");
        let words = rests_on_words(&time(false, true, &[]), &[sam.clone(), lou.clone()], &name, now, false);
        assert!(words.contains("Lou") && words.matches(" · ").count() >= 2, "{words}");
        // Review 29 R29-8: Sam, read and free, is with you; only Lou's doubt is said.
        assert!(!words.contains(&tr().text("together-person-maybe", Some(&{ let mut a = sioul_core::i18n::args(); a.set("who", "Sam"); a }))), "{words}");
        assert!(words.contains(&tr().text("together-during-work", None)), "a personal thing in work hours: said");
        let work = rests_on_words(&time(false, true, &[]), &[sam.clone(), lou.clone()], &name, now, true);
        assert!(!work.contains(&tr().text("together-during-work", None)), "a work thing in work hours: nothing to say: {work}");
        let words = rests_on_words(&time(true, false, &["person:sam"]), &[sam], &name, now, false);
        assert!(words.contains("Sam") && words.contains(" · "), "{words}");
    }

    /// The words of what a time rests on: nothing today, days after, « non lu ».
    #[test]
    fn what_a_time_rests_on_is_said_in_a_word_or_two() {
        let now = 10 * 86_400;
        assert_eq!(said_of(&Basis::Read { as_of: now - 3600, until: None }, now), "");
        assert_eq!(said_of(&Basis::Read { as_of: i64::MAX, until: None }, now), "");
        assert!(!said_of(&Basis::Read { as_of: now - 2 * 86_400, until: None }, now).is_empty());
        assert_eq!(said_of(&Basis::Unread { why: sioul_core::together::Why::NeverRead }, now), tr().text("together-unread", None));
    }
}
