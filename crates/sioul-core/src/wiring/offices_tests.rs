// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Public services' hours through the rules (phase 16): a task naming a
//! public service waits for the State's directory, then gets its office's
//! card made and tied, once, with Undo; several answers write nothing and
//! say nothing; an organisation's card keeps the hours you typed, the
//! directory's beside them; with the switch off nothing is asked. The
//! directory is never called: its answers are put in this device's book as
//! the window's step would (`publicservices::Book::answered`). Invented
//! offices; Grenoble only as a real commune's name, from the shipped table.

use super::*;
use crate::hourslookup::Found;
use crate::i18n::Translator;
use crate::publicservices::{Book, Question};
use crate::wiring::acts::Acts;
use crate::wiring::engine::{Engine, Place};
use crate::wiring::objects::{Item, Memory};
use crate::wiring::store::Rules;
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

/// The device's book of the directory's answers is one file: one test at a time writes it.
fn book_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-offices-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A list of tasks in `dir`.
fn list(dir: &Path, id: &str) -> crate::vdir::Collection {
    std::fs::create_dir_all(dir.join(id)).unwrap();
    crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: id.into(), dir: dir.join(id), name: id.into(), color: None, read_only: false, components: vec!["VTODO".into()] }
}

/// The tasks of `lists` as rules read them, each with the public service it names.
fn tasks_in(lists: &[crate::vdir::Collection]) -> Vec<Item> {
    let zone = jiff::tz::TimeZone::UTC;
    let tasks: Vec<crate::tasks::Task> = lists.iter().flat_map(|l| std::fs::read_dir(&l.dir).unwrap().filter_map(|f| crate::tasks::read(&f.ok()?.path(), l, &zone))).collect();
    let words = crate::words::Words::builtin().offices.clone();
    let mut items = crate::wiring::objects::steps_counted(&tasks);
    for item in &mut items {
        crate::wiring::objects::tasks_office(item, &words);
    }
    items
}

/// An engine of `device` over `lists`, every other preset off; public
/// services' hours as `config` says (on unless said).
fn engine(dir: &Path, device: &str, lists: Vec<crate::vdir::Collection>, mut config: crate::config::Config) -> Engine<'static> {
    // A preset the test's config turns on itself stays on (`place-hours-followed`, phase 18).
    let off: Vec<&str> = crate::wiring::declare::BY_ENGINE.iter().copied().filter(|id| !crate::wiring::declare::PUBLIC_HOURS_PRESETS.contains(id) && config.presets.get(*id).and_then(|p| p.on) != Some(true)).collect();
    for id in off {
        config.presets.insert(id.to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine.presets_since = 0;
    engine.moved = crate::wiring::engine::Moved::at(0);
    engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
    engine.tells_here = true;
    let (a, b, c) = (lists.clone(), lists.clone(), lists);
    engine.find_list = Box::new(move |id: &str| a.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned());
    engine.all_lists = Box::new(move || b.clone());
    engine.reread = Box::new(move |_| tasks_in(&c));
    engine
}

/// An address book of the test's own, among the device's (the stand-in folders').
fn book(name: &str) -> TestBook {
    let id = format!("offices-{name}-{}", std::process::id());
    crate::vdir::prepare(crate::vdir::Kind::Contacts, "local", &id, &id, None).unwrap();
    TestBook(crate::vdir::collections(crate::vdir::Kind::Contacts).into_iter().find(|c| c.account == "local" && c.id == id).unwrap())
}

/// A test's own address book, taken out with its state when the test ends, failed or not:
/// a card it leaves (a town hall's, with its office) is never read by the next test, which
/// would find a second service where it made one (CI 51373292242: the H.2 test passed alone
/// and failed after the hours test, whose card stayed in the shared stand-in folders).
struct TestBook(crate::vdir::Collection);

impl std::ops::Deref for TestBook {
    type Target = crate::vdir::Collection;
    fn deref(&self) -> &crate::vdir::Collection {
        &self.0
    }
}

impl Drop for TestBook {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.dir);
        let _ = std::fs::remove_file(self.0.state_path());
    }
}

/// An agenda of the device's own, made under the stand-in data folder; `shared`: someone
/// else's, shared with the person (`State::owned` false, as its server says).
fn agenda(name: &str, shared: bool) -> crate::vdir::Collection {
    let id = format!("offices-{name}-{}", std::process::id());
    crate::vdir::prepare(crate::vdir::Kind::Calendars, "local", &id, &id, None).unwrap();
    let cal = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().find(|c| c.account == "local" && c.id == id).unwrap();
    if shared {
        let mut state = crate::vdir::State::load(&cal.state_path());
        state.owned = Some(false);
        state.save(&cal.state_path()).unwrap();
        assert!(cal.shared_by().is_some());
    }
    cal
}

/// The directory's record of an invented town hall.
fn town_hall(reference: &str) -> Found {
    Found {
        source: crate::opening::DIRECTORY.into(),
        name: format!("Mairie - Exemple {reference}"),
        address: "1 place de l'Exemple\n38000 Grenoble".into(),
        phone: "01 23 45 67 89".into(),
        hours: "Mo-Fr 08:00-17:00; PH off".into(),
        updated: "2026-05-05".into(),
        reference: reference.into(),
        page: format!("https://lannuaire.service-public.gouv.fr/example/{reference}"),
        site: "https://mairie.example.org".into(),
        ..Found::default()
    }
}

/// The book's answer to `question`, as the window's step writes it after asking the directory.
fn answered(question: &Question, found: Vec<Found>) {
    let path = Book::path();
    let mut book = Book::load(&path);
    book.answered(question, found, noon().date());
    book.save(&path).unwrap();
}

fn no_list(_: &str) -> Option<crate::vdir::Collection> {
    None
}

fn no_lists() -> Vec<crate::vdir::Collection> {
    Vec::new()
}

/// A task naming a public service with no card: the directory asked by
/// type and commune's code, quietly waiting; once answered, its office's
/// card made in an address book of yours with its hours, source, dates and
/// reference, and the task tied to it; once; Undo takes both back.
#[test]
fn a_task_naming_a_public_service_gets_its_card_once_the_directory_answered() {
    let _book_file = book_lock();
    let dir = scratch("task");
    let _book = book("task");
    let errands = list(&dir, "errands");
    let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:t-hall\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Déposer le formulaire à la mairie de Grenoble\r\nLOCATION:Place de l'Exemple\\, 38000 Grenoble\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    std::fs::write(errands.dir.join("t-hall.ics"), task).unwrap();
    let items = tasks_in(std::slice::from_ref(&errands));
    assert_eq!(items[0].field("office"), ["mairie".to_string()], "{:?}", items[0]);
    let question = Question::serving("mairie", "38185").unwrap();
    // Nothing asked yet: the rule leaves its question in the book and waits, saying nothing.
    let path = Book::path();
    let _ = std::fs::remove_file(&path);
    let kinds: std::collections::BTreeSet<&'static str> = ["task"].into();
    let mut memory = Memory::load(&dir.join("memory.json"));
    let tr = Translator::new("en");
    let first = engine(&dir, "desk", vec![errands.clone()], crate::config::Config::default()).on_items(&items, &kinds, &mut memory, &tr);
    assert!(first.done.is_empty(), "{:?}", first.done);
    assert!(first.refused.iter().any(|r| r.why == "rules-refused-hours-asking" && r.waits), "{:?}", first.refused);
    assert!(first.refused.iter().all(|r| crate::wiring::dispatch::quiet(r.why)), "a lookup says nothing until it writes");
    assert_eq!(Book::load(&path).wanted, vec![question.clone()], "only a type and a commune's code");
    // The answer comes: the card made and the task tied, said once with Undo.
    answered(&question, vec![town_hall("ex-hall-1")]);
    let second = engine(&dir, "desk", vec![errands.clone()], crate::config::Config::default()).on_items(&items, &kinds, &mut memory, &tr);
    let done: Vec<(&str, bool)> = second.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect();
    assert_eq!(done, [("office-card", true), ("office-tied", true)], "{:?}", second.refused);
    let card_uri = second.done[0].act.result.clone();
    let card = crate::contacts::all().into_iter().find(|c| crate::links::contact_uri(&c.uid) == card_uri).expect("the card made");
    let open = card.hours.open.clone().unwrap();
    assert_eq!((open.source.as_str(), open.updated.as_str(), open.reference.as_str(), open.checked.as_str()), (crate::opening::DIRECTORY, "2026-05-05", "ex-hall-1", "2026-11-23"));
    assert_eq!(card.card, "org", "an organisation's card");
    let tied = crate::tasks::read(&errands.dir.join("t-hall.ics"), &errands, &jiff::tz::TimeZone::UTC).unwrap();
    assert!(tied.contacts.iter().any(|c| crate::contacts::names_card(&c.uri, &card.uid)), "{:?}", tied.contacts);
    // Its place too (places §7, H.1 writes the place): the card's pointer beside the task's own words.
    assert!(crate::contacts::names_card(&tied.place.contact, &card.uid) && tied.location.contains("Place de l'Exemple"), "{:?} {}", tied.place, tied.location);
    let line = crate::wiring::words::act_line(&second.done[0].act, &Default::default(), &tr);
    assert!(line.contains("State's directory") && !line.contains("rule-"), "{line}");
    // Once: the next pass writes nothing.
    let again = tasks_in(std::slice::from_ref(&errands));
    assert!(engine(&dir, "desk", vec![errands.clone()], crate::config::Config::default()).on_items(&again, &kinds, &mut memory, &tr).done.is_empty());
    // Undo: the task's contact taken off, the card taken out, each while as the rule left it.
    let here = engine(&dir, "desk", vec![errands.clone()], crate::config::Config::default());
    let lists = vec![errands.clone()];
    let find = |id: &str| lists.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned();
    let all = || lists.clone();
    let u = crate::wiring::dispatch::Undoing { place: &here.place, places: None, find_list: &find, all_lists: &all, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&second.done[1].act, &u).unwrap());
    assert!(crate::wiring::dispatch::put_back(&second.done[0].act, &u).unwrap());
    let undone = crate::tasks::read(&errands.dir.join("t-hall.ics"), &errands, &jiff::tz::TimeZone::UTC).unwrap();
    assert!(undone.contacts.is_empty() && undone.place.is_empty(), "the contact and the place taken off");
    assert_eq!(undone.location, "Place de l'Exemple, 38000 Grenoble", "its own words kept: the rule did not write them (review 21, R21-7)");
    assert!(!crate::contacts::all().iter().any(|c| crate::links::contact_uri(&c.uid) == card_uri), "the card taken out");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Places §7, H.2 writes the place (review 21, R21-6 and R21-7): an appointment naming a public
/// service in the person's own agenda gets the card as its place, beside its own words; the
/// same appointment in an agenda someone else shares with the person is never written (the
/// tie stands); Undo takes the pointer off and keeps the words the rule did not write.
#[test]
fn an_appointment_s_place_is_written_in_the_person_s_own_agenda_alone() {
    let _book_file = book_lock();
    let dir = scratch("h2");
    let _book = book("h2");
    let mine = agenda("h2-mine", false);
    let theirs = agenda("h2-theirs", true);
    let event = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nDTSTART:20961002T090000Z\r\nDTEND:20961002T093000Z\r\nSUMMARY:Rendez-vous à la mairie de Grenoble\r\nLOCATION:Place de l'Exemple\\, 38000 Grenoble\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let uid_mine = format!("e-mine-{}", std::process::id());
    let uid_theirs = format!("e-theirs-{}", std::process::id());
    std::fs::write(mine.dir.join(format!("{uid_mine}.ics")), event(&uid_mine)).unwrap();
    let theirs_file = theirs.dir.join(format!("{uid_theirs}.ics"));
    std::fs::write(&theirs_file, event(&uid_theirs)).unwrap();
    let ours = |a: &str| a.ends_with(&uid_mine) || a.ends_with(&uid_theirs);
    // The office each names, read with every pack's words as the tasks' are (`tasks_in`): the
    // device's own pack follows its country, which `events_here` reads from LANG, French here and
    // none on CI's runners, where « mairie » named nothing and the rule never saw an office
    // (CI 51572591975, 51612479251: « [] [] »).
    let words = crate::words::Words::builtin().offices.clone();
    let items: Vec<Item> = crate::wiring::objects::events_here()
        .into_iter()
        .filter(|i| ours(&i.address))
        .map(|mut item| {
            crate::wiring::objects::events_office(&mut item, &words);
            item
        })
        .collect();
    assert_eq!(items.len(), 2);
    answered(&Question::serving("mairie", "38185").unwrap(), vec![town_hall("ex-hall-h2")]);
    let kinds: std::collections::BTreeSet<&'static str> = ["event"].into();
    let mut memory = Memory::load(&dir.join("memory.json"));
    let tr = Translator::new("en");
    let pass = engine(&dir, "desk", Vec::new(), crate::config::Config::default()).on_items(&items, &kinds, &mut memory, &tr);
    let placed: Vec<&crate::wiring::acts::Act> = pass.done.iter().map(|d| &d.act).filter(|a| a.act == "office-placed").collect();
    assert_eq!(placed.iter().map(|a| a.result.ends_with(&uid_mine)).collect::<Vec<_>>(), [true], "the person's own agenda alone: {:?} {:?}", pass.done, pass.refused);
    assert_eq!(std::fs::read_to_string(&theirs_file).unwrap(), event(&uid_theirs), "someone else's shared agenda: byte for byte");
    let written = std::fs::read_to_string(mine.dir.join(format!("{uid_mine}.ics"))).unwrap();
    assert!(written.contains("ALTREP=") && written.contains("Place de l'Exemple"), "{written}");
    // Undo: the pointer off, the words that were there kept.
    let here = engine(&dir, "desk", Vec::new(), crate::config::Config::default());
    let u = crate::wiring::dispatch::Undoing { place: &here.place, places: None, find_list: &no_list, all_lists: &no_lists, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(placed[0], &u).unwrap());
    let undone = std::fs::read_to_string(mine.dir.join(format!("{uid_mine}.ics"))).unwrap();
    assert!(!undone.contains("ALTREP=") && undone.contains("Place de l'Exemple"), "{undone}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&mine.dir);
    let _ = std::fs::remove_dir_all(&theirs.dir);
}

/// Several services answer: nothing written, nothing said, never asked
/// again for that task (the card offers the choice); with the switch off,
/// nothing is even asked.
#[test]
fn several_answers_write_nothing_and_the_switch_off_asks_nothing() {
    let _book_file = book_lock();
    let dir = scratch("several");
    let _book = book("several");
    let errands = list(&dir, "errands");
    let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:t-caf\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Appeler la CAF de Grenoble\r\nLOCATION:38000 Grenoble\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    std::fs::write(errands.dir.join("t-caf.ics"), task).unwrap();
    let items = tasks_in(std::slice::from_ref(&errands));
    let kinds: std::collections::BTreeSet<&'static str> = ["task"].into();
    let tr = Translator::new("en");
    let path = Book::path();
    let _ = std::fs::remove_file(&path);
    // The switch off (Contacts ⚙): no rule runs, no question is left.
    let mut off = crate::config::Config::default();
    off.contacts.public_hours = Some(false);
    let quiet = engine(&dir, "desk", vec![errands.clone()], off).on_items(&items, &kinds, &mut Memory::load(&dir.join("memory-off.json")), &tr);
    assert!(quiet.done.is_empty() && quiet.refused.is_empty(), "{:?}", quiet.refused);
    assert!(Book::load(&path).wanted.is_empty(), "nothing to ask");
    // On: two offices serve the commune; nothing written, nothing said aloud, never tried again.
    let question = Question::serving("caf", "38185").unwrap();
    answered(&question, vec![town_hall("ex-caf-1"), town_hall("ex-caf-2")]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let out = engine(&dir, "desk", vec![errands.clone()], crate::config::Config::default()).on_items(&items, &kinds, &mut memory, &tr);
    assert!(out.done.is_empty(), "{:?}", out.done);
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-hours-several" && !r.waits && crate::wiring::dispatch::quiet(r.why)), "{:?}", out.refused);
    assert!(!crate::wiring::dispatch::retried("rules-refused-hours-several"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An organisation's card naming a public service, hours typed on it: they
/// stay as they are; the directory's, which differ, go beside them, with
/// their source and their day there.
#[test]
fn hours_you_typed_stay_and_the_directory_s_show_beside_them() {
    let _book_file = book_lock();
    let dir = scratch("card");
    let book = book("card");
    let uid = format!("c-hall-{}", std::process::id());
    let neighbour = format!("c-other-{}", std::process::id());
    let kinds: std::collections::BTreeSet<&'static str> = ["contact"].into();
    let tr = Translator::new("en");
    let words = crate::words::Words::builtin().offices.clone();
    let mine = |item: &Item| crate::links::id_of(&item.address) == uid;
    let read = || -> Vec<Item> {
        crate::contacts::all()
            .iter()
            .filter(|c| c.uid == uid || c.uid == neighbour)
            .map(|c| {
                let mut item = crate::wiring::objects::of_contact(c);
                crate::wiring::objects::contacts_office(&mut item, c, &words);
                item
            })
            .collect()
    };
    // The first look at cards, the book holding one card already: what is there was there before.
    let other = book.dir.join(format!("{neighbour}.vcf"));
    crate::vdir::write_item(&other, &format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{neighbour}\r\nFN:Camille Exemple\r\nN:Exemple;Camille;;;\r\nEND:VCARD\r\n")).unwrap();
    let mut memory = Memory::load(&dir.join("memory.json"));
    let _ = engine(&dir, "desk", Vec::new(), crate::config::Config::default()).on_items(&read(), &kinds, &mut memory, &tr);
    let card = format!(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:Mairie de Grenoble\r\nORG:Mairie de Grenoble\r\nADR;TYPE=work:;;1 place de l'Exemple;Grenoble;;38000;France\r\nX-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=typed;X-SIOUL-CHECKED=2026-11-01:Mo-Fr 09:00-12:00\\; PH off\r\nEND:VCARD\r\n"
    );
    let file = book.dir.join(format!("{uid}.vcf"));
    crate::vdir::write_item(&file, &card).unwrap();
    let items = read();
    assert!(items.iter().any(|i| mine(i) && i.field("office") == ["mairie".to_string()]), "{items:?}");
    let question = Question::serving("mairie", "38185").unwrap();
    answered(&question, vec![town_hall("ex-hall-9")]);
    let out = engine(&dir, "desk", Vec::new(), crate::config::Config::default()).on_items(&items, &kinds, &mut memory, &tr);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("hours-found", true)], "{:?}", out.refused);
    let after = crate::contacts::all().into_iter().find(|c| c.uid == uid).unwrap();
    let open = after.hours.open.clone().unwrap();
    assert_eq!((open.source.as_str(), open.value.as_str()), ("typed", "Mo-Fr 09:00-12:00; PH off"), "yours stay");
    let directory = after.hours.other.clone().expect("the directory's beside them");
    assert_eq!((directory.source.as_str(), directory.updated.as_str(), directory.reference.as_str()), (crate::opening::DIRECTORY, "2026-05-05", "ex-hall-9"));
    assert!(directory.value.contains("08:00-17:00"));
    // Undo: the card's hours as they were.
    let here = engine(&dir, "desk", Vec::new(), crate::config::Config::default());
    let u = crate::wiring::dispatch::Undoing { place: &here.place, places: None, find_list: &no_list, all_lists: &no_lists, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&out.done[0].act, &u).unwrap());
    assert!(crate::contacts::all().into_iter().find(|c| c.uid == uid).unwrap().hours.other.is_none());
    let _ = crate::vdir::remove_item(&file);
    let _ = crate::vdir::remove_item(&other);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The four presets, run by the engine, on until you turn them off, with one switch.
#[test]
fn the_four_presets_share_one_switch() {
    let on = crate::config::Config::default();
    let mut off = crate::config::Config::default();
    off.contacts.public_hours = Some(false);
    for id in crate::wiring::declare::PUBLIC_HOURS_PRESETS {
        assert!(crate::wiring::declare::BY_ENGINE.contains(id), "{id}");
        assert!(crate::wiring::call::preset_on(&on, id) && !crate::wiring::call::preset_on(&off, id), "{id}");
        let preset = crate::wiring::declare::presets().into_iter().find(|p| p.id == *id).unwrap();
        assert!(preset.offered && preset.runs == "engine" && preset.rule.problem().is_none(), "{id}: {:?}", preset.rule.problem());
        assert_eq!(preset.setting, Some(crate::wiring::declare::PUBLIC_HOURS_SWITCH));
    }
    assert!(crate::wiring::declare::follows("task", "names-office", "contact", "office-card") && !crate::wiring::declare::follows("contact", "names-office", "contact", "office-card"));
    assert_eq!(objects::base_of("sioul:task/t-1#names-office-0a1b"), "sioul:task/t-1");
}

/// Places §7, preset H.5 `place-hours-followed` (phase 18): a call tied to a card with
/// opening hours is ticked « Seulement quand c'est ouvert » by the rules, once, said with
/// Undo; an untick by the person holds (the same card never ticks again); Undo unticks; the
/// preset turned off ticks nothing. No code ticks it any more (`opening::ticks` is gone).
#[test]
fn a_task_following_a_card_with_hours_is_ticked_once_and_an_untick_holds() {
    let _book_file = book_lock();
    let dir = scratch("follows");
    let book = book("follows");
    let card = crate::contacts::with_hours(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-office\r\nFN:Zz Office\r\nORG:Zz Office\r\nEND:VCARD\r\n",
        &crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo-Fr 09:00-12:00; PH off".into(), source: crate::opening::TYPED.into(), ..Default::default() }), ..Default::default() },
    )
    .unwrap();
    std::fs::write(book.dir.join("zz-office.vcf"), card).unwrap();
    let calls = list(&dir, "calls");
    let kind = crate::tasks::concept_line(&format!("{}call", crate::tasks::KIND_CONCEPT));
    let task = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:t-call\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Call the office\r\n{kind}\r\nCONTACT;ALTREP=\"urn:uuid:zz-office\":Zz Office\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
    let file = calls.dir.join("t-call.ics");
    std::fs::write(&file, &task).unwrap();
    let zone = jiff::tz::TimeZone::UTC;
    let read = || {
        let tasks: Vec<crate::tasks::Task> = std::fs::read_dir(&calls.dir).unwrap().filter_map(|f| crate::tasks::read(&f.ok()?.path(), &calls, &zone)).collect();
        let mut items = crate::wiring::objects::steps_counted(&tasks);
        crate::wiring::objects::mark_follows(&mut items, &tasks, &crate::opening::Cards::of(&crate::contacts::all()));
        items
    };
    let ticked = || crate::tasks::read(&file, &calls, &zone).unwrap().office_hours;
    let items = read();
    assert_eq!(items[0].memo.get(crate::wiring::objects::FOLLOWS).map(String::as_str), Some("zz-office"));
    let mut config = crate::config::Config::default();
    config.contacts.public_hours = Some(false);
    let on = |config: &crate::config::Config| engine(&dir, "desk", vec![calls.clone()], config.clone());
    let mut with_preset = config.clone();
    let kinds: std::collections::BTreeSet<&'static str> = ["task"].into();
    let tr = Translator::new("en");
    // Off (as `engine` sets every other preset): nothing ticked.
    let mut memory = Memory::load(&dir.join("memory-off.json"));
    assert!(on(&config).on_items(&items, &kinds, &mut memory, &tr).done.is_empty());
    assert!(!ticked());
    // On: ticked once, said with Undo.
    with_preset.presets.insert("place-hours-followed".into(), crate::config::PresetSettings { on: Some(true), ..Default::default() });
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = on(&with_preset).on_items(&items, &kinds, &mut memory, &tr);
    let done: Vec<(&str, bool)> = first.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect();
    assert_eq!(done, [("hours-followed", true)], "{:?}", first.refused);
    assert!(ticked());
    let line = crate::wiring::words::act_line(&first.done[0].act, &Default::default(), &tr);
    assert!(line.contains("Only while it is open") && !line.contains("rule-"), "{line}");
    // Unticked by the person: the same card never ticks it again.
    let text = std::fs::read_to_string(&file).unwrap();
    let task_now = crate::tasks::task_of_text(&text, &zone).unwrap();
    let unticked = crate::tasks::apply(&text, &crate::tasks::TaskEdit { office_hours: false, ..crate::tasks::TaskEdit::of(&task_now) }, &zone, &noon()).unwrap();
    std::fs::write(&file, &unticked).unwrap();
    let again = on(&with_preset).on_items(&read(), &kinds, &mut memory, &tr);
    assert!(again.done.is_empty() && !ticked(), "an untick holds: {:?}", again.done);
    // Undo of the first act unticks (the file as the rule left it).
    std::fs::write(&file, &text).unwrap();
    let here = on(&with_preset);
    let lists = vec![calls.clone()];
    let find = |id: &str| lists.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned();
    let all = || lists.clone();
    let u = crate::wiring::dispatch::Undoing { place: &here.place, places: None, find_list: &find, all_lists: &all, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&first.done[0].act, &u).unwrap());
    assert!(!ticked());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&book.dir);
}

/// Review 21, R21-2 and the coordinator's decision of 23 December: H.5 ticks only by the
/// person's act, and an untick always holds, whoever ticked. A call ticked when first seen
/// (by hand in the window, by a Sioul of phase 17, by another program: the file says the
/// same), then unticked, is never ticked again; a call whose card gets hours from another
/// program (source unsaid) is not ticked; the same card given hours typed in Sioul ticks it.
#[test]
fn an_untick_holds_whoever_ticked_and_only_hours_written_in_sioul_tick() {
    let _book_file = book_lock();
    let dir = scratch("untick");
    let book = book("untick");
    let calls = list(&dir, "calls");
    let zone = jiff::tz::TimeZone::UTC;
    let kind = crate::tasks::concept_line(&format!("{}call", crate::tasks::KIND_CONCEPT));
    let office = crate::tasks::concept_line(crate::tasks::OFFICE_CONCEPT);
    let card_file = book.dir.join("zz-desk.vcf");
    let card = |source: &str| {
        crate::contacts::with_hours(
            "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-desk\r\nFN:Zz Desk\r\nORG:Zz Desk\r\nEND:VCARD\r\n",
            &crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Mo-Fr 09:00-12:00; PH off".into(), source: source.into(), ..Default::default() }), ..Default::default() },
        )
        .unwrap()
    };
    std::fs::write(&card_file, card(crate::opening::TYPED)).unwrap();
    let call = |uid: &str, ticked: bool| {
        let tick = if ticked { format!("{office}\r\n") } else { String::new() };
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Call the desk\r\n{kind}\r\n{tick}CONTACT;ALTREP=\"urn:uuid:zz-desk\":Zz Desk\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")
    };
    let ticked_file = calls.dir.join("t-ticked.ics");
    std::fs::write(&ticked_file, call("t-ticked", true)).unwrap();
    let read = || {
        let tasks: Vec<crate::tasks::Task> = std::fs::read_dir(&calls.dir).unwrap().filter_map(|f| crate::tasks::read(&f.ok()?.path(), &calls, &zone)).collect();
        let mut items = crate::wiring::objects::steps_counted(&tasks);
        crate::wiring::objects::mark_follows(&mut items, &tasks, &crate::opening::Cards::of(&crate::contacts::all()));
        items
    };
    let ticked = |file: &Path| crate::tasks::read(file, &calls, &zone).unwrap().office_hours;
    let mut config = crate::config::Config::default();
    config.contacts.public_hours = Some(false);
    config.presets.insert("place-hours-followed".into(), crate::config::PresetSettings { on: Some(true), ..Default::default() });
    let kinds: std::collections::BTreeSet<&'static str> = ["task"].into();
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("memory.json"));
    let on = || engine(&dir, "desk", vec![calls.clone()], config.clone());
    // Seen once ticked: the memo says its card all the same, and the act writes nothing.
    let items = read();
    assert_eq!(items[0].memo.get(crate::wiring::objects::FOLLOWS).map(String::as_str), Some("zz-desk"), "the card said whatever the tick");
    assert!(on().on_items(&items, &kinds, &mut memory, &tr).done.iter().all(|d| !d.act.wrote));
    // Unticked by the person: never ticked again, at this pass nor the next.
    let text = std::fs::read_to_string(&ticked_file).unwrap();
    let task_now = crate::tasks::task_of_text(&text, &zone).unwrap();
    std::fs::write(&ticked_file, crate::tasks::apply(&text, &crate::tasks::TaskEdit { office_hours: false, ..crate::tasks::TaskEdit::of(&task_now) }, &zone, &noon()).unwrap()).unwrap();
    for pass in 0..2 {
        let again = on().on_items(&read(), &kinds, &mut memory, &tr);
        assert!(again.done.iter().all(|d| !d.act.wrote) && !ticked(&ticked_file), "pass {pass}: the untick holds: {:?}", again.done);
    }
    // A call seen with no card with hours, then the card's hours arrive from another program: nothing.
    std::fs::remove_file(&ticked_file).unwrap();
    std::fs::write(&card_file, "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-desk\r\nFN:Zz Desk\r\nORG:Zz Desk\r\nEND:VCARD\r\n").unwrap();
    let plain_file = calls.dir.join("t-plain.ics");
    std::fs::write(&plain_file, call("t-plain", false)).unwrap();
    let mut memory = Memory::load(&dir.join("memory-sync.json"));
    on().on_items(&read(), &kinds, &mut memory, &tr);
    let ticked_now = ticked(&plain_file);
    std::fs::write(&card_file, card("")).unwrap();
    let synced = on().on_items(&read(), &kinds, &mut memory, &tr);
    assert!(synced.done.iter().all(|d| !d.act.wrote) && ticked(&plain_file) == ticked_now, "hours from another program tick nothing: {:?}", synced.done);
    // The same card's hours then typed in Sioul (the person's act): ticked once.
    std::fs::write(&card_file, card(crate::opening::TYPED)).unwrap();
    let typed = on().on_items(&read(), &kinds, &mut memory, &tr);
    assert_eq!(typed.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("hours-followed", true)], "{:?}", typed.refused);
    assert!(ticked(&plain_file));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&book.dir);
}

/// Places §7, preset H.6 `place-text-follows-card` (phase 18): a card's address changes, the
/// open task pointing to it as its place gets the card's new words, its pointer kept, said with
/// Undo; a card first seen raises nothing; off, nothing written.
#[test]
fn a_place_s_words_follow_its_card() {
    let _book_file = book_lock();
    let dir = scratch("words");
    let book = book("words");
    let card_file = book.dir.join("zz-shop.vcf");
    std::fs::write(&card_file, "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-shop\r\nFN:Zz Shop\r\nADR;TYPE=work:;;1 Old Street;Exempleville;;99999;\r\nEND:VCARD\r\n").unwrap();
    let errands = list(&dir, "errands");
    let place = crate::location::Place { contact: "sioul:contact/zz-shop".into(), ..Default::default() };
    let zone = jiff::tz::TimeZone::UTC;
    let edit = crate::tasks::TaskEdit { title: "Buy bread".into(), location: "Zz Shop, 1 Old Street, 99999 Exempleville".into(), place: Some(place), ..Default::default() };
    let task_file = errands.dir.join("t-bread.ics");
    std::fs::write(&task_file, crate::tasks::new_task(&edit, "t-bread", &zone, &noon()).unwrap()).unwrap();
    // Words of the person's own beside the same pointer (review 21, R21-4): never replaced.
    let own_edit = crate::tasks::TaskEdit { title: "Buy cake".into(), location: "Boulangerie (côté gare)".into(), ..edit.clone() };
    let own_file = errands.dir.join("t-cake.ics");
    std::fs::write(&own_file, crate::tasks::new_task(&own_edit, "t-cake", &zone, &noon()).unwrap()).unwrap();
    // An appointment to come in the person's own agenda, and one in an agenda someone else
    // shares with the person (review 21, R21-6), both pointing to the card with its words.
    let mine = agenda("words-mine", false);
    let theirs = agenda("words-theirs", true);
    let line = crate::location::location_line("Zz Shop, 1 Old Street, 99999 Exempleville", &crate::location::Place { contact: "sioul:contact/zz-shop".into(), ..Default::default() }, true).unwrap();
    let event = |uid: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261122T090000Z\r\nDTSTART:20961002T090000Z\r\nDTEND:20961002T093000Z\r\nSUMMARY:Pick up the order\r\n{line}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let mine_file = mine.dir.join("e-order.ics");
    std::fs::write(&mine_file, event("e-order-mine")).unwrap();
    let theirs_file = theirs.dir.join("e-order.ics");
    std::fs::write(&theirs_file, event("e-order-theirs")).unwrap();
    let kinds: std::collections::BTreeSet<&'static str> = ["contact"].into();
    let tr = Translator::new("en");
    let mut config = crate::config::Config::default();
    config.contacts.public_hours = Some(false);
    config.presets.insert("place-text-follows-card".into(), crate::config::PresetSettings { on: Some(true), ..Default::default() });
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = engine(&dir, "desk", vec![errands.clone()], config.clone()).on_items(&crate::wiring::objects::contacts_here(), &kinds, &mut memory, &tr);
    assert!(first.done.is_empty(), "first seen: nothing: {:?}", first.done);
    // The shop moved.
    std::fs::write(&card_file, "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-shop\r\nFN:Zz Shop\r\nADR;TYPE=work:;;5 New Square;Exempleville;;99999;\r\nEND:VCARD\r\n").unwrap();
    let second = engine(&dir, "desk", vec![errands.clone()], config.clone()).on_items(&crate::wiring::objects::contacts_here(), &kinds, &mut memory, &tr);
    let done: Vec<(&str, &str)> = second.done.iter().filter(|d| d.act.wrote).map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(done, [("place-renewed", "sioul:task/t-bread"), ("place-renewed", "sioul:event/e-order-mine")], "{:?}", second.refused);
    assert!(second.done[0].act.object.contains("#address-changes-"), "{}", second.done[0].act.object);
    let task = crate::tasks::read(&task_file, &errands, &zone).unwrap();
    assert_eq!(task.location, "Zz Shop, 5 New Square, 99999 Exempleville");
    assert_eq!(crate::tasks::read(&own_file, &errands, &zone).unwrap().location, "Boulangerie (côté gare)", "the person's own words stay");
    // Its LOCATION line, unfolded: a long line with its ALTREP is folded at 75 octets.
    assert!(crate::lines::unfold(&std::fs::read_to_string(&mine_file).unwrap()).iter().any(|l| l.contains("5 New Square")), "{}", std::fs::read_to_string(&mine_file).unwrap());
    assert_eq!(std::fs::read_to_string(&theirs_file).unwrap(), event("e-order-theirs"), "someone else's shared agenda: byte for byte");
    assert!(crate::contacts::same_card(&task.place.contact, "sioul:contact/zz-shop"), "the pointer kept: {:?}", task.place);
    // Undo: its words back, the pointer still there.
    let here = engine(&dir, "desk", vec![errands.clone()], config);
    let lists = vec![errands.clone()];
    let find = |id: &str| lists.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned();
    let all = || lists.clone();
    let u = crate::wiring::dispatch::Undoing { place: &here.place, places: None, find_list: &find, all_lists: &all, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&second.done[0].act, &u).unwrap());
    let back = crate::tasks::read(&task_file, &errands, &zone).unwrap();
    assert_eq!(back.location, "Zz Shop, 1 Old Street, 99999 Exempleville");
    assert!(!back.place.contact.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&book.dir);
    let _ = std::fs::remove_dir_all(&mine.dir);
    let _ = std::fs::remove_dir_all(&theirs.dir);
}

/// Review 21, R21-3: H.6 lists a list's tasks through the store's reading, which a sealed
/// profile answers; a raw listing of the folder finds nothing there.
#[test]
fn the_tasks_pointing_to_a_card_are_found_on_a_sealed_profile() {
    let base = std::env::temp_dir().join(format!("sioul-wiring-offices-sealed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let store = std::sync::Arc::new(crate::sealed::Store::create(&crate::sealed::Folders::under(&base), &crate::sealed::RootKey::test(), crate::sealed::Options::default()).unwrap());
    let _mounted = crate::sealed::files::mount(store);
    let dir = base.join("data").join("calendars").join("local").join("errands");
    crate::files::create_dir_all(&dir).unwrap();
    let errands = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "errands".into(), dir: dir.clone(), name: "errands".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
    let zone = jiff::tz::TimeZone::UTC;
    let place = crate::location::Place { contact: "sioul:contact/zz-sealed".into(), ..Default::default() };
    let edit = crate::tasks::TaskEdit { title: "Buy bread".into(), location: "Zz Shop".into(), place: Some(place), ..Default::default() };
    crate::files::write(dir.join("t-sealed.ics"), crate::tasks::new_task(&edit, "t-sealed", &zone, &noon()).unwrap()).unwrap();
    let other = crate::tasks::TaskEdit { title: "Elsewhere".into(), ..Default::default() };
    crate::files::write(dir.join("t-other.ics"), crate::tasks::new_task(&other, "t-other", &zone, &noon()).unwrap()).unwrap();
    assert!(std::fs::read_dir(&dir).map_or(true, |d| d.count() == 0), "the folder is not on the disk in clear");
    let found: Vec<String> = super::open_tasks_at(&errands, "sioul:contact/zz-sealed", &zone).into_iter().map(|(_, _, t)| t.uid).collect();
    assert_eq!(found, ["t-sealed"]);
    let _ = std::fs::remove_dir_all(&base);
}
