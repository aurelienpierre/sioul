// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The actions of public services' hours (docs/rules.md, "Phase 16";
//! `publicservices`): a card's hours asked of the State's directory
//! (`contact/look-up-hours`, presets H.3 and H.4), and the card of a public
//! service a task or an appointment names, made in your usual address book
//! and tied to it (`contact/office-card`, presets H.1 and H.2).
//!
//! Neither sends anything itself: each finds its answer in this device's
//! book of the directory's answers (`publicservices::Book`), or leaves its
//! question there and waits (`rules-refused-hours-asking`, tried again at
//! each pass for a week, never said). The window's and the phone's own step
//! ask the questions off the window's thread, on the networks the device
//! allows (`sioul_sync::hours::ask_due`), then raise a pass. Only a type of
//! service and a commune's code are in a question (`publicservices::Question`).
//!
//! What is written goes through the contacts' and the tasks' own writers,
//! each act recorded with what it replaced and its file's digest: Undo puts
//! it back only while the file is as the rule left it.

use crate::agentwrites::FileChange;
use crate::hourslookup::Found;
use crate::links::{self, Edge};
use crate::publicservices::{self, Book, Home, Lookup, Question, Spotted};
use crate::tasks::{ContactRef, TaskEdit};
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Undoing, untie};
use crate::wiring::engine::{self, Engine, digest};
use crate::wiring::kept::TIED;
use crate::wiring::objects;
use std::path::PathBuf;

#[allow(unused_imports)]
use crate::files::Probe as _;

/// The public service an object names, as its reader remembered it (`objects::OFFICE`).
fn spotted_of(c: &Call) -> Option<Spotted> {
    c.subject.item().and_then(|item| item.memo.get(objects::OFFICE)).and_then(|m| Spotted::of_memo(m))
}

/// The question for a service: by its hours' reference when its card has
/// one, else its type and its commune, found on the device (the town it
/// names, the place's postal code, else your home's commune).
fn question(spotted: Option<&Spotted>, reference: &str, places: &[&str]) -> Result<Question, &'static str> {
    if let Some(question) = Question::records(&[reference.to_string()]) {
        return Ok(question);
    }
    let all = crate::communes::all();
    let home = Home::at(&crate::persons::Persons::default_path());
    publicservices::question_for(spotted, reference, places, home.as_ref(), &all).ok_or("rules-refused-no-commune")
}

/// The answer to `question` in this device's book, recent enough (`days`;
/// 0: today's); waiting, the question left there unless it is a preview.
fn answer(e: &Engine, c: &Call, question: &Question, days: i64) -> Result<Vec<Found>, &'static str> {
    match publicservices::look(&Book::path(), question, e.now.date(), days, c.mode != Mode::Preview) {
        Lookup::Found(found) => Ok(found),
        Lookup::Waiting => Err("rules-refused-hours-asking"),
    }
}

/// One record alone, which is written; none or several write nothing.
fn single(found: Vec<Found>) -> Result<Found, &'static str> {
    let mut named = found.into_iter().filter(|f| !f.name.trim().is_empty());
    match (named.next(), named.next()) {
        (None, _) => Err("rules-refused-hours-none"),
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err("rules-refused-hours-several"),
    }
}

// ---------------------------------------------------------------- a card's hours

/// "Look its hours up": the card's hours from the State's directory, a single
/// match written as `publicservices::written` says (hours you typed never
/// replaced, the directory's beside them; the directory's own written again
/// only on a change). After "it names a public service" (H.3) a week's
/// answer serves; after "its hours are due" (H.4, once a day while something
/// tied to it is planned within a week) only today's.
pub fn run_look_up(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let object = objects::base_of(&c.base.object).to_string();
    if links::kind_of(&object) != links::Kind::Contact {
        return Err("rules-problem-pair");
    }
    let uid = links::id_of(&object);
    let card = crate::contacts::all().into_iter().find(|k| k.uid == uid).ok_or("rules-refused-card-gone")?;
    if card.read_only {
        return Err("rules-refused-read-only");
    }
    // Only an organisation's card, as the manual lookup (`hourslookup::Asked::of`): never a person's name.
    if card.card != "org" && card.hours.is_empty() {
        return Err("rules-refused-not-office");
    }
    let places: Vec<&str> = card.addresses.iter().map(|a| a.value.as_str()).collect();
    if places.first().is_some_and(|p| !crate::hourslookup::in_france(p, true)) {
        return Err("rules-refused-not-office");
    }
    let reference = card.hours.open.as_ref().filter(|h| h.from_directory()).map(|h| h.reference.clone()).unwrap_or_default();
    let spotted = spotted_of(c);
    if spotted.is_none() && reference.is_empty() {
        return Err("rules-refused-not-office");
    }
    let question = question(spotted.as_ref(), &reference, &places)?;
    let days = if c.event == "hours-due" { 0 } else { publicservices::KEPT_DAYS };
    let one = single(answer(e, c, &question, days)?)?;
    let today = e.now.date();
    let unchanged = || Doing { act: Act { act: "hours-found".into(), result: object.clone(), wrote: false, list: card.place.clone(), ..c.base.clone() }, ..Doing::default() };
    let Some(hours) = publicservices::written(&card.hours, &one, today) else { return Ok(vec![unchanged()]) };
    let path = PathBuf::from(&card.key);
    let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-card-gone")?;
    let Some(after) = crate::contacts::with_hours(&text, &hours) else { return Ok(vec![unchanged()]) };
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-read-only")?;
    }
    // What it replaced, for Undo: the card's hours as they were.
    let was = serde_json::to_string(&card.hours).unwrap_or_default();
    let act = Act { act: "hours-found".into(), result: object, wrote: true, list: card.place, digest: digest(after.as_bytes()), was, ..c.base.clone() };
    Ok(vec![Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() }])
}

/// A card's hours a rule wrote, put back as they were while the card is as the rule left it.
pub fn back_hours(act: &Act, _: &Undoing) -> Result<bool, String> {
    let uid = links::id_of(&act.result);
    let Some(card) = crate::contacts::all().into_iter().find(|k| k.uid == uid) else { return Ok(true) };
    let path = PathBuf::from(&card.key);
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let was: crate::opening::CardHours = serde_json::from_str(&act.was).map_err(|e| e.to_string())?;
    if let Some(back) = crate::contacts::with_hours(&text, &was) {
        crate::vdir::write_item(&path, &back)?;
    }
    Ok(true)
}

// ---------------------------------------------------------------- a service's card, made and tied

/// The UID of the card a rule makes for what an object names: the same on
/// every device, so that two devices make one card.
pub fn card_uid(rule: &str, object: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("office-card\n{rule}\n{object}"))
}

/// "Make its office's card": after a task or an appointment that names a
/// public service and is tied to no card, a single match of the directory
/// becomes that service's card in your usual address book (never a new
/// address book), with its name, address, number, site and hours, unless a
/// card of it is there already (by the record's reference, or an
/// organisation's card of its name); then the task or the appointment is
/// tied to it: a task through its contact (`CONTACT`), which its hours then
/// follow (`opening::hours_for`), an appointment in `links.toml`.
pub fn run_office_card(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().ok_or("rules-problem-pair")?;
    let object = objects::base_of(&c.base.object).to_string();
    let kind = links::kind_of(&object);
    if !matches!(kind, links::Kind::Task | links::Kind::Event) {
        return Err("rules-problem-pair");
    }
    let spotted = spotted_of(c).ok_or("rules-refused-not-office")?;
    // Tied to a card already: that card is its office (its own hours, its own lookup).
    if !item.contacts.is_empty() || !c.work.tied_of(&object, links::Kind::Contact).is_empty() {
        return Err("rules-refused-has-card");
    }
    let places: Vec<&str> = item.field("place").iter().map(String::as_str).collect();
    let question = question(Some(&spotted), "", &places)?;
    let one = single(answer(e, c, &question, publicservices::KEPT_DAYS)?)?;
    let today = e.now.date();
    let contacts = crate::contacts::all();
    let mut doings = Vec::new();
    let uid = card_uid(&c.rule.id, &object);
    let card = match contacts.iter().find(|k| k.uid == uid).or_else(|| publicservices::card_of(&contacts, &one)) {
        Some(there) => links::contact_uri(&there.uid),
        None => {
            let book = crate::contacts::default_book().ok_or("rules-refused-no-book")?;
            let text = publicservices::office_card(&one, &uid, today);
            let path = book.dir.join(format!("{uid}.vcf"));
            if c.mode != Mode::Preview {
                crate::vdir::write_item(&path, &text).map_err(|_| "rules-refused-read-only")?;
            }
            let made = links::contact_uri(&uid);
            let act = Act { act: "office-card".into(), result: made.clone(), wrote: true, list: format!("{}/{}", book.account, book.id), digest: digest(text.as_bytes()), ..c.base.clone() };
            doings.push(Doing { act, files: vec![FileChange { path, before: None, after: Some(text) }], ..Doing::default() });
            made
        }
    };
    doings.push(tie(e, c, &object, kind, &card, &one.name, &crate::hourslookup::place_words(&one))?);
    if kind == links::Kind::Event
        && let Some(placed) = place_event(e, c, &object, &card, &crate::hourslookup::place_words(&one))?
    {
        doings.push(placed);
    }
    Ok(doings)
}

/// The appointment's place set to the service's card (places §7, H.2 writes
/// the place): its pointer beside its words (the card's when it has none);
/// never a meeting with others, never over a place it points to already,
/// never in an agenda that can only be read (the tie stands either way).
fn place_event(e: &Engine, c: &Call, object: &str, card: &str, words: &str) -> Result<Option<Doing>, &'static str> {
    let uid = links::id_of(object);
    let Some((cal, path)) = super::kept::event_here(&uid) else { return Ok(None) };
    // Never an agenda only read, nor one someone else shares with the person (review 21,
    // R21-6): the pointer would name a card only the person has; the tie stands in links.toml.
    if cal.read_only || cal.shared_by().is_some() {
        return Ok(None);
    }
    let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-event")?;
    if crate::agenda::meeting_with_others(&text, &e.own) || crate::agenda::with_others(&text) {
        return Ok(None);
    }
    let Some(mut edit) = crate::agenda::edit_of_text(&text, &e.zone) else { return Ok(None) };
    if edit.place.as_ref().is_some_and(|p| !p.is_empty()) {
        return Ok(None);
    }
    edit.place = Some(crate::location::Place { contact: card.to_string(), ..crate::location::Place::default() });
    // What Undo puts back (review 21, R21-7): the words were written only when there were none.
    let words_written = edit.location.trim().is_empty();
    if words_written {
        edit.location = words.to_string();
    }
    let after = crate::agenda::apply(&text, &edit, &e.zone).map_err(|_| "rules-refused-write")?;
    if after == text {
        return Ok(None);
    }
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
    }
    let act = Act { act: "office-placed".into(), result: object.to_string(), wrote: true, list: format!("{}/{}", cal.account, cal.id), digest: digest(after.as_bytes()), was: if words_written { WORDS_WRITTEN.to_string() } else { String::new() }, ..c.base.clone() };
    Ok(Some(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() }))
}

/// The task or the appointment tied to the card: a task's contact, an
/// appointment's tie in `links.toml`; found there already, nothing written.
fn tie(e: &Engine, c: &Call, object: &str, kind: links::Kind, card: &str, name: &str, words: &str) -> Result<Doing, &'static str> {
    if kind == links::Kind::Event {
        let there = c.work.tied(object, card, None);
        let ties = if there { Vec::new() } else { vec![Edge { from: object.to_string(), to: card.to_string(), how: TIED.into() }] };
        return Ok(Doing { act: Act { act: "office-tied".into(), result: card.to_string(), wrote: !there, ..c.base.clone() }, ties, ..Doing::default() });
    }
    let uid = links::id_of(object);
    let (list, path) = engine::task_in((e.all_lists)(), &uid).ok_or("rules-refused-no-task")?;
    if list.read_only {
        return Err("rules-refused-read-only");
    }
    let list_id = format!("{}/{}", list.account, list.id);
    let text = crate::files::read_to_string(&path).map_err(|_| "rules-refused-no-task")?;
    let task = crate::tasks::task_of_text(&text, &e.zone).ok_or("rules-refused-no-task")?;
    if task.contacts.iter().any(|k| crate::contacts::same_card(&k.uri, card)) {
        return Ok(Doing { act: Act { act: "office-tied".into(), result: card.to_string(), wrote: false, list: list_id, ..c.base.clone() }, ..Doing::default() });
    }
    let mut edit = TaskEdit::of(&task);
    edit.contacts.push(ContactRef { name: name.trim().to_string(), uri: card.to_string() });
    // Its place too, for anything but a call (places §7, H.1 writes the place): an outing goes
    // there; never over a place it has. Its words kept, the card's when it has none.
    // What Undo puts back (review 21, R21-7): "place" when the place was set, "place words"
    // when its words were written too; nothing else is taken off.
    let mut was = String::new();
    if task.kind != "call" && task.place.is_empty() {
        edit.place = Some(crate::location::Place { contact: card.to_string(), ..crate::location::Place::default() });
        was = PLACE_SET.to_string();
        if edit.location.trim().is_empty() {
            edit.location = words.to_string();
            was = WORDS_WRITTEN.to_string();
        }
    }
    let after = crate::tasks::apply(&text, &edit, &e.zone, &e.stamp(c.at)).map_err(|_| "rules-refused-write")?;
    if c.mode != Mode::Preview {
        crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
    }
    let act = Act { act: "office-tied".into(), result: card.to_string(), wrote: true, list: list_id, digest: digest(after.as_bytes()), was, ..c.base.clone() };
    Ok(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() })
}

/// An act's `was` when the rule set the place it points to (H.1).
const PLACE_SET: &str = "place";
/// An act's `was` when the rule set the place and wrote its words (H.1, H.2).
const WORDS_WRITTEN: &str = "place words";

/// What "Make its office's card" wrote, put back while it is as the rule
/// left it: the card made taken out of its address book, the task's contact
/// taken off it, the appointment's tie taken apart.
pub fn back_office_card(act: &Act, u: &Undoing) -> Result<bool, String> {
    let object = crate::wiring::dispatch::object_of(act);
    if act.act == "office-card" {
        let uid = links::id_of(&act.result);
        let Some(card) = crate::contacts::all().into_iter().find(|k| k.uid == uid) else { return Ok(true) };
        let path = PathBuf::from(&card.key);
        let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if digest(text.as_bytes()) != act.digest {
            return Ok(false);
        }
        crate::vdir::remove_item(&path)?;
        return Ok(true);
    }
    // The appointment's place the rule set: taken off while the file is as the rule left it.
    if act.act == "office-placed" {
        let Some((_, path)) = super::kept::event_here(&links::id_of(&object)) else { return Ok(true) };
        let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if digest(text.as_bytes()) != act.digest {
            return Ok(false);
        }
        let zone = crate::zone::current();
        let Some(mut edit) = crate::agenda::edit_of_text(&text, &zone) else { return Ok(true) };
        edit.place = Some(crate::location::Place::default());
        if act.was == WORDS_WRITTEN {
            edit.location = String::new();
        }
        crate::vdir::write_item(&path, &crate::agenda::apply(&text, &edit, &zone)?)?;
        return Ok(true);
    }
    if links::kind_of(&object) != links::Kind::Task {
        untie(u.place, |e| !(e.how == TIED && ((e.from == object && e.to == act.result) || (e.to == object && e.from == act.result))))?;
        return Ok(true);
    }
    let uid = links::id_of(&object);
    let Some(path) = engine::task_file(&uid, &act.list, u.find_list, u.all_lists) else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let zone = crate::zone::current();
    let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let task = crate::tasks::task_of_text(&text, &zone).ok_or("no task")?;
    let mut edit = TaskEdit::of(&task);
    edit.contacts.retain(|k| !crate::contacts::same_card(&k.uri, &act.result));
    // Only what the rule wrote (review 21, R21-7): a place there before stays.
    if (act.was == PLACE_SET || act.was == WORDS_WRITTEN) && crate::contacts::same_card(&task.place.contact, &act.result) {
        edit.place = Some(crate::location::Place::default());
        if act.was == WORDS_WRITTEN {
            edit.location = String::new();
        }
    }
    let back = crate::tasks::apply(&text, &edit, &zone, &now)?;
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

// ---------------------------------------------------------------- a card's address followed

/// The words a place pointing to `card` writes now: its name and the
/// address its label names, on one line, or the address alone when the old
/// words were the address alone (« @ » writes the address alone). Only words
/// Sioul wrote from the card before its change are renewed (review 21,
/// R21-4): `former`, the marks of the card's former words; the person's own
/// words (« mairie », « Boulangerie (côté gare) ») are never replaced. None
/// when nothing is to be written.
fn renewed_words(old: &str, place: &crate::location::Place, card: &crate::contacts::Contact, former: &[String]) -> Option<String> {
    if !former.contains(&crate::location::words_mark(old.trim())) {
        return None;
    }
    let shown = crate::location::shown("", place, std::slice::from_ref(card), None);
    if !shown.found || shown.address.trim().is_empty() {
        return None;
    }
    let with_name = crate::text::fold(old.trim()).iter().collect::<String>().starts_with(&crate::text::fold(card.name.trim()).iter().collect::<String>());
    Some(if with_name && !card.name.trim().is_empty() { format!("{}, {}", card.name.trim(), shown.address.trim()) } else { shown.address.trim().to_string() })
}

/// The `LOCATION` line of a task's or an event's text replaced by `line`.
fn with_location(text: &str, line: &str, event: bool, now: &jiff::Zoned) -> Option<String> {
    if event {
        let dropped = crate::agenda::remove_lines(text, |l| crate::lines::name(l) == "LOCATION")?;
        crate::agenda::add_lines(&dropped, &[line.to_string()])
    } else {
        crate::tasks::replace_lines(text, |l| crate::lines::name(l) == "LOCATION", vec![line.to_string()], now).ok()
    }
}

/// « Its place's words follow its card » (places §7, preset
/// `place-text-follows-card`, phase 18): a card's name or address changed,
/// the open tasks and the appointments to come that point to it as their
/// place get the card's new words, their pointer kept. Never a meeting with
/// others, never a list or an agenda that can only be read, never a task
/// done or an appointment over. Each one written is its own act, with
/// what its words were, for Undo.
pub fn run_renew_place_text(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let object = objects::base_of(&c.base.object).to_string();
    if links::kind_of(&object) != links::Kind::Contact {
        return Err("rules-problem-pair");
    }
    let uid = links::id_of(&object);
    // The card's former words, carried by the event's object (R21-4); an object of an older
    // pass carries none: nothing is renewed.
    let former = objects::former_words_marks(&c.base.object).unwrap_or_default();
    if former.is_empty() {
        return Err("rules-refused-nothing-points");
    }
    let card = crate::contacts::all().into_iter().find(|k| k.uid == uid).ok_or("rules-refused-card-gone")?;
    // Stamped with the change's moment, never this device's clock (R21-5).
    let now = e.stamp(c.at);
    let mut doings = Vec::new();
    let mut write = |path: PathBuf, list: String, result: String, text: String, after: String, was: String| -> Result<(), &'static str> {
        if c.mode != Mode::Preview {
            crate::vdir::write_item(&path, &after).map_err(|_| "rules-refused-write")?;
        }
        let act = Act { act: "place-renewed".into(), result, wrote: true, list, digest: digest(after.as_bytes()), was, ..c.base.clone() };
        doings.push(Doing { act, files: vec![FileChange { path, before: Some(text), after: Some(after) }], ..Doing::default() });
        Ok(())
    };
    // Lists through the store's reading (`Collection::items`), which a sealed profile answers
    // (review 21, R21-3), never `std::fs::read_dir`.
    for list in (e.all_lists)().into_iter().filter(|l| !l.read_only) {
        for (path, text, task) in open_tasks_at(&list, &object, &e.zone) {
            let Some(words) = renewed_words(&task.location, &task.place, &card, &former).filter(|w| *w != task.location.trim()) else { continue };
            let Some(line) = crate::location::location_line(&words, &task.place, false) else { continue };
            let Some(after) = with_location(&text, &line, false, &now) else { continue };
            write(path, format!("{}/{}", list.account, list.id), links::task_uri(&task.uid), text, after, task.location.clone())?;
        }
    }
    // Each agenda's files read once (R21-5), only those naming the card parsed; never an agenda
    // only read, nor one someone else shares with the person (R21-6).
    let today = e.now.timestamp().as_second();
    for cal in crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().filter(|a| !a.read_only && a.shared_by().is_none()) {
        for path in cal.items() {
            let Ok(text) = crate::files::read_to_string(&path) else { continue };
            if !names_card(&text, &object) || crate::agenda::meeting_with_others(&text, &e.own) || crate::agenda::with_others(&text) {
                continue;
            }
            let Some(event) = crate::agenda::event_ref(&text, &path.display().to_string(), &e.zone) else { continue };
            if event.cancelled || !(event.recurring || event.start > today) {
                continue;
            }
            let Some(edit) = crate::agenda::edit_of_text(&text, &e.zone) else { continue };
            let Some(place) = edit.place.clone().filter(|p| crate::contacts::same_card(&p.contact, &object)) else { continue };
            let Some(words) = renewed_words(&edit.location, &place, &card, &former).filter(|w| *w != edit.location.trim()) else { continue };
            let Some(line) = crate::location::location_line(&words, &place, true) else { continue };
            let Some(after) = with_location(&text, &line, true, &now) else { continue };
            write(path, format!("{}/{}", cal.account, cal.id), links::event_uri(&event.uid), text, after, edit.location.clone())?;
        }
    }
    if doings.is_empty() {
        return Err("rules-refused-nothing-points");
    }
    Ok(doings)
}

/// Whether a file's text names the card `object` at all (its UID, as
/// `urn:uuid:<UID>` or `sioul:contact/<UID>` write it): a file that does not
/// is passed over before it is read as a task or an event (review 21, R21-5).
fn names_card(text: &str, object: &str) -> bool {
    let uid = links::id_of(object);
    !uid.trim().is_empty() && text.contains(uid.trim())
}

/// The open tasks of `list` whose place points to the card `object`: each
/// file, its text and the task. Listed through the store's reading
/// (`Collection::items`, `files::read_to_string`), which a sealed profile
/// answers, never `std::fs::read_dir` (review 21, R21-3).
fn open_tasks_at(list: &crate::vdir::Collection, object: &str, zone: &jiff::tz::TimeZone) -> Vec<(PathBuf, String, crate::tasks::Task)> {
    list.items()
        .into_iter()
        .filter_map(|path| {
            let text = crate::files::read_to_string(&path).ok()?;
            if !names_card(&text, object) {
                return None;
            }
            let task = crate::tasks::task_of_text(&text, zone)?;
            (task.status.is_open() && crate::contacts::same_card(&task.place.contact, object)).then_some((path, text, task))
        })
        .collect()
}

/// A place's words a rule renewed, put back while the file is as it left them.
pub fn back_place_text(act: &Act, u: &Undoing) -> Result<bool, String> {
    let event = links::kind_of(&act.result) == links::Kind::Event;
    let uid = links::id_of(&act.result);
    let path = if event { super::kept::event_here(&uid).map(|(_, p)| p) } else { engine::task_file(&uid, &act.list, u.find_list, u.all_lists) };
    let Some(path) = path else { return Ok(true) };
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if digest(text.as_bytes()) != act.digest {
        return Ok(false);
    }
    let zone = crate::zone::current();
    let now = jiff::Timestamp::from_millisecond(u.now_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let place = if event { crate::agenda::edit_of_text(&text, &zone).and_then(|e| e.place).unwrap_or_default() } else { crate::tasks::task_of_text(&text, &zone).map(|t| t.place).unwrap_or_default() };
    let Some(line) = crate::location::location_line(&act.was, &place, event) else { return Ok(true) };
    let back = with_location(&text, &line, event, &now).ok_or("no item")?;
    crate::vdir::write_item(&path, &back)?;
    Ok(true)
}

#[cfg(test)]
#[path = "offices_tests.rs"]
mod tests;
