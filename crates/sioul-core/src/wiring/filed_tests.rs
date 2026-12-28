// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Papers, letters, contracts and sites as rules read them and act on them
//! (phase 4): each new field, holding and its turned test not; the first
//! look acts on nothing; a letter's scan kept as one paper from two
//! devices, never twice; a paper filled in since never taken back; a
//! letter's task carrying its date asked; a site's file through the
//! antivirus before it is kept (preset G.3 from a secure mailbox alone); a
//! rule's own write no change; Undo only while things are as the rule left
//! them; presets G.2 and F.6 told once, from when they moved into the
//! engine. Invented names only.

use crate::i18n::Translator;
use crate::letters::{Letter, Letters, Reading};
use crate::papers::{Paper, Wallet};
use crate::projects::{Project, ProjectStore};
use crate::storage::Places;
use crate::wiring::acts::Acts;
use crate::wiring::dispatch::Undoing;
use crate::wiring::engine::{Engine, Place, Scanned};
use crate::wiring::objects::{Item, Memory, holds};
use crate::wiring::store::{Condition, Join, Model, Param, Rule, Rules, Then, When};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn at(day_time: &str) -> i64 {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second()
}

fn day(text: &str) -> jiff::civil::Date {
    text.parse().unwrap()
}

fn rule(id: &str, kind: &str, event: &str, conditions: Vec<Condition>, then: (&str, &str), with: &[(&str, &str)]) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        since: at("2026-11-20T00:00"),
        when: When { kind: kind.into(), event: event.into(), join: Join::All, conditions },
        then: Then { kind: then.0.into(), action: then.1.into(), with: with.iter().map(|(k, v)| ((*k).to_string(), Param::Text((*v).to_string()))).collect() },
        ..Rule::default()
    }
}

fn condition(field: &str, test: &str, value: &[&str]) -> Condition {
    Condition { field: field.into(), test: test.into(), value: value.iter().map(|v| (*v).to_string()).collect(), until: String::new() }
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-filed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shared")).unwrap();
    dir
}

/// Where papers and letters are, shared by every device of a test (the sharing carries them).
fn places(dir: &Path) -> Places {
    Places::under(&dir.join("shared"))
}

/// A letter received on `received`, its scan in the letters' folder.
fn letter(dir: &Path, id: &str, received: &str, scan: &[u8], reading: Reading) -> Letter {
    let folder = dir.join("shared").join("letters");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{id}.pdf")), scan).unwrap();
    let letter = Letter { id: id.into(), file: format!("letters/{id}.pdf"), source: format!("{id}.pdf:1:1"), received: Some(day(received)), reading, status: "new".into(), ..Letter::default() };
    Letters::change_at(&places(dir), |l| l.put(letter.clone())).unwrap();
    letter
}

/// The letters and papers of a test as rules read them, from their files.
fn read_here(dir: &Path) -> Vec<Item> {
    let zone = jiff::tz::TimeZone::UTC;
    let places = places(dir);
    let mut items: Vec<Item> = Letters::load_at(&places).map(|l| l.list.iter().map(|l| super::of_letter(l, &[], &zone)).collect()).unwrap_or_default();
    items.extend(Wallet::load_at(&places).map(|w| w.papers.iter().map(|p| super::of_paper(p, &[], &zone)).collect::<Vec<_>>()).unwrap_or_default());
    items
}

/// An engine of `device` over the test's places, its own record in
/// `acts`, its rules `rules`, the presets as `config` says (all of the
/// engine's off unless named in `on`), its antivirus saying `scan`.
fn engine_with(dir: &Path, device: &str, acts: &str, rules: Vec<Rule>, on: &[&str], scan: Scanned, config: crate::config::Config) -> Engine<'static> {
    let mut all = Rules::default();
    all.rules = rules;
    all.models = vec![Model { id: "follow".into(), name: "Follow up".into(), prefix: "Follow up:".into(), ..Model::default() }];
    let mut config = config;
    for id in crate::wiring::declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(on.contains(id)), ..Default::default() });
    }
    let store = ProjectStore { root: dir.to_path_buf(), notes: dir.to_path_buf(), projects: vec![Project { id: "taxes".into(), title: "Taxes".into(), ..Project::default() }, Project { id: "home".into(), title: "Home".into(), ..Project::default() }], ties: Default::default(), people: Default::default() };
    let mut engine = Engine::of(&config, device, &noon(), all, Some(store), crate::porch::Senders::default(), Vec::new());
    engine.acts = Acts::read(&dir.join(acts));
    engine.place = Place { device: device.into(), acts: dir.join(acts), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine.places = Some(places(dir));
    engine.scratch = dir.join("scratch");
    engine.presets_since = 0;
    engine.moved = crate::wiring::engine::Moved::at(0);
    engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
    engine.tells_here = true;
    engine.can_scan = scan != Scanned::NoAntivirus;
    engine.scan = Box::new(move |_: &Path| scan.clone());
    let tasks = dir.join("tasks");
    std::fs::create_dir_all(&tasks).unwrap();
    let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "tasks".into(), dir: tasks, name: "Tasks".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
    let (a, b, c) = (list.clone(), list.clone(), list);
    engine.lists = Box::new(move |_: &Model| Some(a.clone()));
    engine.find_list = Box::new(move |_: &str| Some(b.clone()));
    engine.all_lists = Box::new(move || vec![c.clone()]);
    let here = dir.to_path_buf();
    engine.reread = Box::new(move |_| read_here(&here));
    engine
}

fn engine(dir: &Path, device: &str, rules: Vec<Rule>) -> Engine<'static> {
    engine_with(dir, device, "acts", rules, &[], Scanned::Clean, crate::config::Config::default())
}

fn pass(engine: &Engine, dir: &Path, memory: &mut Memory) -> crate::wiring::engine::Outcome {
    let items = read_here(dir);
    engine.on_items(&items, &["letter", "paper"].into(), memory, &Translator::new("en"))
}

fn no_list(_: &str) -> Option<crate::vdir::Collection> {
    None
}

fn no_lists() -> Vec<crate::vdir::Collection> {
    Vec::new()
}

fn undoing<'u>(place: &'u Place, places: &'u Places) -> Undoing<'u> {
    Undoing { place, places: Some(places), find_list: &no_list, all_lists: &no_lists, now_ms: noon().timestamp().as_millisecond() }
}

const BANK: &str = "[[account]]\nid = \"bank\"\nkind = \"portal\"\nname = \"Example Bank\"\nurl = \"https://bank.example.org\"\nsite = \"mailbox\"\n\n[[account]]\nid = \"chat\"\nkind = \"portal\"\nname = \"Example Chat\"\nurl = \"https://chat.example.org\"\nsite = \"chat\"\n";

/// Each field of each new type holds on an object that has it, and its
/// turned test does not; papers and contracts are yours (no condition
/// needed), letters and sites are not.
#[test]
fn each_new_field_is_read() {
    let zone = jiff::tz::TimeZone::UTC;
    let paper = super::of_paper(&Paper { id: "p-id".into(), kind: crate::papers::Kind::Identity, title: "Identity card".into(), file: "papers/id.pdf".into(), until: Some(day("2027-01-10")), ..Paper::default() }, &["ann".into()], &zone);
    let mine = super::of_paper(&Paper { id: "p-bill".into(), kind: crate::papers::Kind::Warranty, title: "Kettle".into(), ..Paper::default() }, &[], &zone);
    let reading = Reading { sender: "Tax office".into(), kind: crate::letters::Kind::TaxNotice, amount: Some(crate::money::Money(4_200)), deadline: Some(day("2026-12-15")), registered: true, reference: "123 456".into(), ..Reading::default() };
    let letter = super::of_letter(&Letter { id: "l-tax".into(), file: "letters/l-tax.pdf".into(), reading, project: "taxes".into(), ..Letter::default() }, &["ann".into()], &zone);
    let bare = super::of_letter(&Letter { id: "l-bare".into(), file: "letters/l-bare.pdf".into(), ..Letter::default() }, &[], &zone);
    let contract = super::of_contract(&crate::contracts::Contract { id: "c-home".into(), title: "Home insurance".into(), party: "Insure Example".into(), ..Default::default() }, day("2026-11-23"));
    let config: crate::config::Config = toml::from_str(BANK).unwrap();
    let sites = crate::sites::sites(&config);
    let notice = super::of_site_notice(&sites[0], &crate::sites::Notice { site: "bank".into(), title: "New statement".into(), text: "Your November statement is ready".into(), at: at("2026-11-23T08:00"), told: false, seen: 0 });
    let file = super::of_site_file(&sites[0], Path::new("/held/statement.pdf"), "statement-november.pdf", "application/pdf", "abc");
    let chat = super::of_site(&sites[1]);
    let cases: Vec<(&Item, &str, &str, &[&str], &str)> = vec![
        (&paper, "type", "is", &["identity"], "is-not"),
        (&paper, "family", "is", &["identity"], "is-not"),
        (&paper, "for", "is", &["ann"], "is-not"),
        (&mine, "for", "is", &["me"], "is-not"),
        (&paper, "title", "has-words", &["identity"], ""),
        (&paper, "file", "exists", &[], "missing"),
        (&paper, "date", "exists", &[], "missing"),
        (&mine, "date", "missing", &[], "exists"),
        (&letter, "sender", "contains", &["tax"], "not-contains"),
        (&letter, "type", "is", &["tax-notice"], "is-not"),
        (&letter, "amount", "above", &["40"], "below"),
        (&letter, "date", "exists", &[], "missing"),
        (&letter, "registered", "exists", &[], "missing"),
        (&letter, "reference", "is", &["123 456"], ""),
        (&letter, "for", "is", &["ann"], "is-not"),
        (&letter, "project", "is", &["taxes"], "is-not"),
        (&bare, "project", "missing", &[], "exists"),
        (&bare, "reference", "missing", &[], "exists"),
        (&contract, "title", "has-words", &["insurance"], ""),
        (&contract, "party", "contains", &["insure"], "not-contains"),
        (&notice, "site", "is", &["example bank"], "is-not"),
        (&notice, "site", "is", &["bank"], "is-not"),
        (&notice, "type", "is", &["mailbox"], "is-not"),
        (&chat, "type", "is", &["chat"], "is-not"),
        (&notice, "area", "is", &["admin"], "is-not"),
        (&notice, "title", "has-words", &["statement"], ""),
        (&notice, "text", "has-words", &["november"], ""),
        (&file, "file", "contains", &["statement"], "not-contains"),
        (&file, "file-type", "is", &["pdf"], "is-not"),
    ];
    for (item, field, test, value, turned) in cases {
        let when = |test: &str| When { conditions: vec![condition(field, test, value)], ..When::default() };
        assert!(holds(&when(test), item), "{} {field} {test}", item.kind);
        if !turned.is_empty() {
            assert!(!holds(&when(turned), item), "{} {field} {turned}", item.kind);
        }
    }
    assert!(holds(&When::default(), &paper) && holds(&When::default(), &contract), "yours: no condition needed");
    assert!(!holds(&When::default(), &letter) && !holds(&When::default(), &notice), "from others: a condition needed");
    assert_eq!(letter.title, "Tax office", "a letter by its sender");
    assert_ne!(notice.address, super::of_site_notice(&sites[0], &crate::sites::Notice { site: "bank".into(), title: "Another".into(), text: String::new(), at: 1, told: false, seen: 0 }).address, "one object for each news");
    assert_eq!(crate::wiring::objects::base_of(&notice.address), "sioul:site/bank", "tied to its site");
}

/// The first look records what is there and acts on nothing older than
/// the week: a paper kept and a letter read long ago; a letter come since
/// is scanned and read, a paper changed since is a change.
#[test]
fn the_first_look_acts_on_nothing() {
    let dir = scratch("first");
    letter(&dir, "l-old", "2026-10-01", b"%PDF old letter", Reading { sender: "Town hall".into(), ..Reading::default() });
    Wallet::change_at(&places(&dir), |w| w.put(Paper { id: "p-old".into(), title: "Old card".into(), added: Some(day("2026-10-01")), ..Paper::default() })).unwrap();
    let quiet = [("level", "quiet")];
    let town = || vec![condition("sender", "contains", &["town"])];
    let rules = vec![
        rule("r-scan", "letter", "scan-arrives", town(), ("none", "tell"), &quiet),
        rule("r-read", "letter", "is-read", town(), ("none", "tell"), &quiet),
        rule("r-made", "paper", "is-made", Vec::new(), ("none", "tell"), &quiet),
        rule("r-changed", "paper", "changes", Vec::new(), ("none", "tell"), &quiet),
    ];
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = pass(&engine(&dir, "desk", rules.clone()), &dir, &mut memory);
    assert!(first.done.is_empty() && first.refused.is_empty(), "{:?} {:?}", first.done, first.refused);
    letter(&dir, "l-new", "2026-11-23", b"%PDF new letter", Reading { sender: "Town hall".into(), ..Reading::default() });
    Wallet::change_at(&places(&dir), |w| {
        let mut paper = w.get("p-old").cloned().unwrap();
        paper.title = "Old card, renewed".into();
        w.put(paper);
    })
    .unwrap();
    let second = pass(&engine(&dir, "desk", rules), &dir, &mut memory);
    let mut did: Vec<(&str, &str)> = second.done.iter().map(|d| (d.act.rule.as_str(), crate::wiring::objects::base_of(&d.act.object))).collect();
    did.sort_unstable();
    assert_eq!(did, [("r-changed", "sioul:paper/p-old"), ("r-read", "sioul:letter/l-new"), ("r-scan", "sioul:letter/l-new")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A letter's scan kept as a paper by two devices that each act before
/// the other's record came: one paper, its id from the rule, the letter
/// and the bytes; the second device ties it, writes nothing; a pass again
/// does nothing.
#[test]
fn a_paper_is_kept_once_from_two_devices() {
    let dir = scratch("twice");
    letter(&dir, "l-tax", "2026-11-23", b"%PDF tax notice", Reading { sender: "Tax office".into(), kind: crate::letters::Kind::TaxNotice, ..Reading::default() });
    let keep = rule("r-keep", "letter", "is-read", vec![condition("type", "is", &["tax-notice"])], ("paper", "keep"), &[]);
    let mut desk_memory = Memory::load(&dir.join("desk-memory.json"));
    let desk = pass(&engine_with(&dir, "desk", "desk-acts", vec![keep.clone()], &[], Scanned::Clean, Default::default()), &dir, &mut desk_memory);
    assert_eq!(desk.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("paper-kept", true)], "{:?}", desk.refused);
    let mut phone_memory = Memory::load(&dir.join("phone-memory.json"));
    let phone = pass(&engine_with(&dir, "phone", "phone-acts", vec![keep.clone()], &[], Scanned::NoAntivirus, Default::default()), &dir, &mut phone_memory);
    assert_eq!(phone.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("paper-kept", false)], "found kept: tied, never kept again");
    assert_eq!(desk.done[0].act.result, phone.done[0].act.result, "the same paper");
    let wallet = Wallet::load_at(&places(&dir)).unwrap();
    assert_eq!(wallet.papers.len(), 1);
    let paper = &wallet.papers[0];
    assert_eq!((paper.kind, paper.title.as_str(), paper.unchecked), (crate::papers::Kind::TaxNotice, "Tax office", false), "its type from the letter's, its title its sender, checked on the desk");
    assert_eq!(std::fs::read(wallet.file_path(paper).unwrap()).unwrap(), b"%PDF tax notice");
    let again = pass(&engine_with(&dir, "desk", "desk-acts", vec![keep], &[], Scanned::Clean, Default::default()), &dir, &mut desk_memory);
    assert!(again.done.is_empty(), "{:?}", again.done);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Undo takes a paper the rule kept out with its file while it is as the
/// rule left it; one you filled in since (a date it holds until) stays.
#[test]
fn a_paper_filled_in_since_is_never_taken_back() {
    let dir = scratch("filled");
    letter(&dir, "l-one", "2026-11-23", b"%PDF first", Reading { sender: "Tax office".into(), ..Reading::default() });
    letter(&dir, "l-two", "2026-11-23", b"%PDF second", Reading { sender: "Tax office".into(), ..Reading::default() });
    let keep = rule("r-keep", "letter", "scan-arrives", vec![condition("sender", "contains", &["tax"])], ("paper", "keep"), &[("title", "Notice")]);
    let desk = engine(&dir, "desk", vec![keep]);
    let out = pass(&desk, &dir, &mut Memory::load(&dir.join("memory.json")));
    assert_eq!(out.done.len(), 2, "{:?}", out.refused);
    let (one, two) = (out.done[0].act.clone(), out.done[1].act.clone());
    let filled = crate::links::id_of(&two.result);
    Wallet::change_at(&places(&dir), |w| {
        let mut paper = w.get(&filled).cloned().unwrap();
        paper.until = Some(day("2027-11-23"));
        w.put(paper);
    })
    .unwrap();
    let all = places(&dir);
    let u = undoing(&desk.place, &all);
    assert!(!crate::wiring::dispatch::put_back(&two, &u).unwrap(), "filled in since: it stays");
    assert!(crate::wiring::dispatch::put_back(&one, &u).unwrap());
    let wallet = Wallet::load_at(&all).unwrap();
    assert_eq!(wallet.papers.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [filled.as_str()]);
    assert_eq!(std::fs::read_dir(dir.join("shared").join("papers")).unwrap().count(), 1, "its file gone with it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A task made from a letter carries the date the letter asks; a rule that
/// names its days keeps its own.
#[test]
fn a_letter_s_task_carries_its_date_asked() {
    let dir = scratch("asked");
    letter(&dir, "l-fine", "2026-11-23", b"%PDF fine", Reading { sender: "Town hall".into(), deadline: Some(day("2026-12-15")), ..Reading::default() });
    let task = rule("r-task", "letter", "is-read", vec![condition("date", "exists", &[])], ("task", "make"), &[("model", "follow")]);
    let out = pass(&engine(&dir, "desk", vec![task]), &dir, &mut Memory::load(&dir.join("memory.json")));
    assert_eq!(out.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["task"], "{:?}", out.refused);
    let files: Vec<PathBuf> = std::fs::read_dir(dir.join("tasks")).unwrap().map(|e| e.unwrap().path()).collect();
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains("DUE;VALUE=DATE:20261215"), "{text}");
    assert!(text.contains("SUMMARY:Follow up: Town hall"), "{text}");
    // Its days said: the rule's.
    let dir2 = scratch("asked-days");
    letter(&dir2, "l-fine", "2026-11-23", b"%PDF fine", Reading { sender: "Town hall".into(), deadline: Some(day("2026-12-15")), ..Reading::default() });
    let days = rule("r-days", "letter", "is-read", vec![condition("date", "exists", &[])], ("task", "make"), &[("model", "follow"), ("days", "2")]);
    pass(&engine(&dir2, "desk", vec![days]), &dir2, &mut Memory::load(&dir2.join("memory.json")));
    let files: Vec<PathBuf> = std::fs::read_dir(dir2.join("tasks")).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(!std::fs::read_to_string(&files[0]).unwrap().contains("20261215"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

/// A site's file goes through the antivirus before it is kept: refused,
/// never kept, never tried again; clean, kept and checked; where none can
/// be asked, kept marked unchecked. Preset G.3, once turned on, keeps the
/// files of a secure mailbox, never a chat's.
#[test]
fn a_site_s_file_passes_the_antivirus_before_it_is_kept() {
    let dir = scratch("site");
    let config: crate::config::Config = toml::from_str(BANK).unwrap();
    let sites = crate::sites::sites(&config);
    let held = dir.join("held");
    std::fs::create_dir_all(&held).unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = held.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let tr = Translator::new("en");
    let keep = rule("r-site", "site", "offers-file", vec![condition("type", "is", &["mailbox"])], ("paper", "keep"), &[]);
    let asked: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let with = |scan: Scanned, rules: Vec<Rule>, on: &[&str]| {
        let mut engine = engine_with(&dir, "desk", "acts", rules, on, scan.clone(), config.clone());
        let seen = Arc::clone(&asked);
        engine.scan = Box::new(move |path: &Path| {
            seen.lock().unwrap().push(path.to_path_buf());
            scan.clone()
        });
        engine
    };
    let bad = file("statement.pdf", b"%PDF infected");
    let out = with(Scanned::Infected("Eicar".into()), vec![keep.clone()], &[]).on_site_file(&sites[0], &bad, "statement.pdf", "application/pdf", &tr);
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-infected-file" && !r.waits), "{out:?}");
    assert_eq!(*asked.lock().unwrap(), [bad.clone()], "the antivirus asked first");
    assert!(Wallet::load_at(&places(&dir)).unwrap().papers.is_empty(), "never kept");
    let again = with(Scanned::Clean, vec![keep.clone()], &[]).on_site_file(&sites[0], &bad, "statement.pdf", "application/pdf", &tr);
    assert!(again.done.is_empty(), "never tried again: {again:?}");
    let good = file("receipt.pdf", b"%PDF clean receipt");
    let out = with(Scanned::Clean, vec![keep.clone()], &[]).on_site_file(&sites[0], &good, "receipt.pdf", "application/pdf", &tr);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("paper-kept", true)], "{out:?}");
    let wallet = Wallet::load_at(&places(&dir)).unwrap();
    assert_eq!(wallet.papers.len(), 1);
    assert!(!wallet.papers[0].unchecked && wallet.papers[0].title == "receipt");
    // A chat's file: the rule's condition does not hold.
    let chat = file("photo.pdf", b"%PDF chat");
    assert!(with(Scanned::Clean, vec![keep], &[]).on_site_file(&sites[1], &chat, "photo.pdf", "application/pdf", &tr).done.is_empty());
    // No antivirus here: kept, marked unchecked. Preset G.3 alone, turned on.
    let phone = file("letter.pdf", b"%PDF from the phone");
    let out = with(Scanned::NoAntivirus, Vec::new(), &["site-file-kept"]).on_site_file(&sites[0], &phone, "letter.pdf", "application/pdf", &tr);
    assert_eq!(out.done.iter().map(|d| (d.act.rule.as_str(), d.act.act.as_str())).collect::<Vec<_>>(), [("preset:site-file-kept", "paper-kept")], "{out:?}");
    assert!(Wallet::load_at(&places(&dir)).unwrap().papers.iter().any(|p| p.title == "letter" && p.unchecked));
    assert!(with(Scanned::Clean, Vec::new(), &["site-file-kept"]).on_site_file(&sites[1], &chat, "photo.pdf", "application/pdf", &tr).done.is_empty(), "G.3: a secure mailbox's files alone");
    assert!(!crate::wiring::call::preset_on(&crate::config::Config::default(), "site-file-kept") && crate::wiring::call::preset_on(&crate::config::Config::default(), "paper-renewal-told"), "G.3 off until said, G.2 on");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A letter tied to a project by a rule: its own write is no change for the
/// next pass; a change of yours afterwards is one. Undo puts its project
/// back while it is the one the rule set, never over yours; a project set
/// by you is never replaced at a date's nearing.
#[test]
fn a_letter_s_project_its_own_write_and_its_undo() {
    let dir = scratch("project");
    letter(&dir, "l-tax", "2026-11-23", b"%PDF tax", Reading { sender: "Tax office".into(), deadline: Some(day("2026-11-27")), ..Reading::default() });
    letter(&dir, "l-home", "2026-11-23", b"%PDF home", Reading { sender: "Tax office".into(), ..Reading::default() });
    let tie = rule("r-tie", "letter", "scan-arrives", vec![condition("sender", "contains", &["tax"])], ("letter", "tie-to-project"), &[("project", "taxes")]);
    let changed = rule("r-changed", "letter", "changes", vec![condition("sender", "contains", &["tax"])], ("none", "tell"), &[("level", "quiet")]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let desk = engine(&dir, "desk", vec![tie.clone(), changed.clone()]);
    let out = pass(&desk, &dir, &mut memory);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("letter-project", true), ("letter-project", true)], "{:?}", out.refused);
    let lines: Vec<String> = out.done.iter().map(|d| crate::wiring::words::act_line(&d.act, &desk.names(&[]), &Translator::new("en"))).collect();
    assert!(lines.iter().all(|l| l.contains("Taxes")), "{lines:?}");
    let again = pass(&engine(&dir, "desk", vec![tie.clone(), changed.clone()]), &dir, &mut memory);
    assert!(again.done.is_empty(), "the rule's own write is no change: {:?}", again.done);
    // You move one letter to Home: a change, told; Undo leaves it in Home, puts the other back.
    Letters::change_at(&places(&dir), |l| l.list.iter_mut().filter(|l| l.id == "l-home").for_each(|l| l.project = "home".into())).unwrap();
    let yours = pass(&engine(&dir, "desk", vec![tie.clone(), changed]), &dir, &mut memory);
    assert_eq!(yours.done.iter().map(|d| (d.act.rule.as_str(), crate::wiring::objects::base_of(&d.act.object))).collect::<Vec<_>>(), [("r-changed", "sioul:letter/l-home")]);
    let all = places(&dir);
    let u = undoing(&desk.place, &all);
    let act = |id: &str| out.done.iter().find(|d| d.act.result.ends_with(id)).unwrap().act.clone();
    assert!(!crate::wiring::dispatch::put_back(&act("l-home"), &u).unwrap());
    assert!(crate::wiring::dispatch::put_back(&act("l-tax"), &u).unwrap());
    let letters = Letters::load_at(&all).unwrap();
    assert_eq!((letters.get("l-home").unwrap().project.as_str(), letters.get("l-tax").unwrap().project.as_str()), ("home", ""));
    // A date nearing never replaces a project you set.
    let near = rule("r-near", "letter", "date-nears", vec![condition("sender", "contains", &["tax"])], ("letter", "tie-to-project"), &[("project", "taxes")]);
    Letters::change_at(&all, |l| l.list.iter_mut().filter(|l| l.id == "l-tax").for_each(|l| l.project = "home".into())).unwrap();
    let out = pass(&engine(&dir, "desk", vec![near]), &dir, &mut memory);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("letter-project", false)]);
    assert_eq!(Letters::load_at(&all).unwrap().get("l-tax").unwrap().project, "home");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whom a paper is for, set by a rule: Undo says nobody again while its
/// holder is the one the rule wrote, never once you wrote another.
#[test]
fn whom_a_paper_is_for_comes_back_only_as_left() {
    let dir = scratch("holder");
    let all = places(&dir);
    Wallet::change_at(&all, |w| {
        w.put(Paper { id: "p-one".into(), title: "One".into(), holder: "Ann Example".into(), ..Paper::default() });
        w.put(Paper { id: "p-two".into(), title: "Two".into(), holder: "Bob Example, by hand".into(), ..Paper::default() });
    })
    .unwrap();
    let act = |id: &str| crate::wiring::acts::Act { act: "paper-for".into(), result: crate::links::paper_uri(id), wrote: true, digest: crate::wiring::engine::digest(b"Ann Example"), ..Default::default() };
    let place = Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
    let u = undoing(&place, &all);
    assert!(crate::wiring::dispatch::put_back(&act("p-one"), &u).unwrap());
    assert!(!crate::wiring::dispatch::put_back(&act("p-two"), &u).unwrap());
    let wallet = Wallet::load_at(&all).unwrap();
    assert_eq!((wallet.get("p-one").unwrap().holder.as_str(), wallet.get("p-two").unwrap().holder.as_str()), ("", "Bob Example, by hand"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Presets G.2 and F.6, moved into the engine: a paper's renewal and a
/// contract's notice told once, when they begin after the device first ran
/// phase 4; one that began before is the reminders' (told then), never
/// told again here.
#[test]
fn renewals_and_notices_told_once_from_when_they_moved() {
    let dir = scratch("moved");
    let zone = jiff::tz::TimeZone::UTC;
    // An identity card renews from 90 days before its end: from 20 November; another from 18 November, before the move.
    let card = |id: &str, until: &str| super::of_paper(&Paper { id: id.into(), kind: crate::papers::Kind::Identity, title: format!("Card {id}"), until: Some(day(until)), added: Some(day("2026-01-01")), ..Paper::default() }, &[], &zone);
    let items = vec![card("p-new", "2027-02-18"), card("p-old", "2027-02-16")];
    // A contract renewing each year on 5 January, 31 days' notice: its last day is 5 December, told from 21 November.
    let contract = crate::contracts::Contract { id: "c-home".into(), title: "Home insurance".into(), renews: Some(day("2027-01-05")), every: "year".into(), notice_days: 31, ..Default::default() };
    let mut all = items.clone();
    all.push(super::of_contract(&contract, day("2026-11-23")));
    let run = |memory: &mut Memory| {
        let mut engine = engine_with(&dir, "desk", "acts", Vec::new(), &["paper-renewal-told", "contract-notice-told"], Scanned::Clean, Default::default());
        engine.moved = crate::wiring::engine::Moved::at(at("2026-11-19T00:00"));
        engine.on_items(&all, &["paper", "contract"].into(), memory, &Translator::new("en"))
    };
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = run(&mut memory);
    let mut told: Vec<(&str, &str)> = first.done.iter().map(|d| (d.act.rule.as_str(), crate::wiring::objects::base_of(&d.act.object))).collect();
    told.sort_unstable();
    assert_eq!(told, [("preset:contract-notice-told", "sioul:contract/c-home"), ("preset:paper-renewal-told", "sioul:paper/p-new")], "{:?}", first.refused);
    let mut bodies: Vec<&str> = first.notices.iter().map(|n| n.body.as_str()).collect();
    bodies.sort_unstable();
    assert_eq!(bodies, ["A contract's last day of notice nears: Home insurance", "A paper is soon to renew: Card p-new"], "told now");
    assert!(first.notices.iter().all(|n| n.title == "For one of your rules"));
    assert!(run(&mut memory).done.is_empty(), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A letter's date asked, a paper's renewal and a contract's notice wake
/// the pass at the start of their day.
#[test]
fn the_next_moment_names_the_new_days() {
    let dir = scratch("next");
    let zone = jiff::tz::TimeZone::UTC;
    let mut memory = Memory::load(&dir.join("memory.json"));
    let letter = super::of_letter(&Letter { id: "l".into(), reading: Reading { deadline: Some(day("2026-12-15")), ..Reading::default() }, ..Letter::default() }, &[], &zone);
    memory.seen.insert(letter.address.clone(), crate::wiring::objects::Mark::of(&letter, false));
    assert_eq!(memory.next_moment(at("2026-11-23T12:00"), &zone), Some(at("2026-12-08T00:00")));
    let paper = super::of_paper(&Paper { id: "p".into(), kind: crate::papers::Kind::Identity, until: Some(day("2027-02-18")), ..Paper::default() }, &[], &zone);
    memory.seen.insert(paper.address.clone(), crate::wiring::objects::Mark::of(&paper, false));
    assert_eq!(memory.next_moment(at("2026-11-23T12:00"), &zone), Some(at("2026-12-08T00:00")), "the renewal began already: the letter's day comes first");
    assert_eq!(memory.next_moment(at("2026-12-20T12:00"), &zone), Some(at("2027-02-19T00:00")), "the day after it ends");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- the 0.3.0 review's proofs

/// Review R2: a paper whose end is filled in after its renewal began (more
/// than a week ago, after the device moved to phase 4) is told by nobody:
/// the reminders leave it to the engine (`reminders.rs` `by_rules`), and the
/// engine drops it as older than `NEWEST`.
#[test]
fn review_a_renewal_whose_end_is_filled_in_late_is_told() {
    let dir = scratch("review-late");
    let zone = jiff::tz::TimeZone::UTC;
    let card = |until: Option<&str>| super::of_paper(&Paper { id: "p-late".into(), kind: crate::papers::Kind::Identity, title: "Card".into(), until: until.map(day), added: Some(day("2026-01-01")), ..Paper::default() }, &[], &zone);
    let run = |items: &[Item], memory: &mut Memory| {
        let mut engine = engine_with(&dir, "desk", "acts", Vec::new(), &["paper-renewal-told"], Scanned::Clean, Default::default());
        engine.moved = crate::wiring::engine::Moved::at(at("2026-11-01T00:00"));
        engine.on_items(items, &["paper"].into(), memory, &Translator::new("en"))
    };
    let mut memory = Memory::load(&dir.join("memory.json"));
    assert!(run(&[card(None)], &mut memory).done.is_empty(), "no end yet: nothing to renew");
    // On 23 November the end is filled in: 8 February 2027, so renewing began on 10 November.
    let reminders_leave_it = day("2026-11-10").to_zoned(zone.clone()).unwrap().timestamp().as_second() >= at("2026-11-01T00:00");
    assert!(reminders_leave_it, "the reminders' own test (`by_rules`): theirs no longer");
    let second = run(&[card(Some("2027-02-08"))], &mut memory);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!second.done.is_empty(), "the renewal is told by nobody: {:?}", second.refused);
}

/// Review S1: changing a preset's parameters when its switch is unsaid
/// writes `on = true` (`config::set_preset`, as `wiring.rs` `save_preset`
/// passes the settings it read): G.3, off until turned on, is turned on.
#[test]
fn review_a_preset_s_parameters_leave_its_switch_as_it_was() {
    let dir = scratch("review-switch");
    let path = dir.join("config.toml");
    std::fs::write(&path, "").unwrap();
    let before = crate::wiring::call::preset_settings(&crate::config::Config::load(&path).unwrap(), "site-file-kept");
    assert!(!crate::wiring::call::preset_on(&crate::config::Config::load(&path).unwrap(), "site-file-kept"), "off until said");
    let mut set = before.clone();
    set.params.insert("kind".into(), "bank-statement".into());
    crate::config::set_preset(&path, "site-file-kept", &set).unwrap();
    let on = crate::wiring::call::preset_on(&crate::config::Config::load(&path).unwrap(), "site-file-kept");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!on, "its parameters changed, its switch turned on");
}

// ---------------------------------------------------------------- batch 2's leftovers (rules batches 3 and 4, part A)

/// S2: a file larger than a rule keeps is never read whole: it is named by
/// its size and time, and keeping it is refused before any byte is read.
#[test]
fn a_large_file_is_never_read_whole() {
    let dir = scratch("large");
    let big = dir.join("big.pdf");
    // A sparse file: its length said, no byte written.
    std::fs::File::create(&big).unwrap().set_len(crate::wiring::engine::LARGEST_FILE as u64 + 1).unwrap();
    let sum = super::file_sum(&big);
    assert_eq!(sum.len(), 64);
    let small = dir.join("small.pdf");
    std::fs::write(&small, b"%PDF small").unwrap();
    assert_eq!(super::file_sum(&small), crate::wiring::engine::digest(b"%PDF small"), "a small one by its bytes");
    assert_eq!(super::file_sum(&dir.join("gone.pdf")), "", "none: no object");
    let config: crate::config::Config = toml::from_str(BANK).unwrap();
    let sites = crate::sites::sites(&config);
    let keep = rule("r-site", "site", "offers-file", vec![condition("type", "is", &["mailbox"])], ("paper", "keep"), &[]);
    let out = engine_with(&dir, "desk", "acts", vec![keep], &[], Scanned::Clean, config.clone()).on_site_file(&sites[0], &big, "big.pdf", "application/pdf", &Translator::new("en"));
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-too-large"), "{out:?}");
    // No rule about a site's file: nothing read, nothing done.
    assert!(engine_with(&dir, "desk", "acts", Vec::new(), &[], Scanned::Clean, config).on_site_file(&sites[0], &big, "big.pdf", "application/pdf", &Translator::new("en")).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// S3: a letter whose scan lies in the papers' folder, kept as a paper by a
/// rule: the paper has its own copy, and Undo takes that copy away, never
/// the scan.
#[test]
fn undo_of_a_kept_paper_never_takes_a_file_it_did_not_write() {
    let dir = scratch("own-copy");
    let papers = dir.join("shared").join("papers");
    std::fs::create_dir_all(&papers).unwrap();
    std::fs::write(papers.join("l-in.pdf"), b"%PDF scan in the papers' folder").unwrap();
    let letter = Letter { id: "l-in".into(), file: "papers/l-in.pdf".into(), source: "l-in.pdf:1:1".into(), received: Some(day("2026-11-23")), reading: Reading { sender: "Tax office".into(), ..Reading::default() }, status: "new".into(), ..Letter::default() };
    Letters::change_at(&places(&dir), |l| l.put(letter.clone())).unwrap();
    let keep = rule("r-keep", "letter", "scan-arrives", vec![condition("sender", "contains", &["tax"])], ("paper", "keep"), &[]);
    let desk = engine(&dir, "desk", vec![keep]);
    let out = pass(&desk, &dir, &mut Memory::load(&dir.join("memory.json")));
    assert_eq!(out.done.len(), 1, "{:?}", out.refused);
    let wallet = Wallet::load_at(&places(&dir)).unwrap();
    assert_ne!(wallet.papers[0].file, "papers/l-in.pdf", "its own copy");
    let all = places(&dir);
    assert!(crate::wiring::dispatch::put_back(&out.done[0].act, &undoing(&desk.place, &all)).unwrap());
    assert_eq!(std::fs::read(papers.join("l-in.pdf")).unwrap(), b"%PDF scan in the papers' folder", "the scan stays");
    assert!(Wallet::load_at(&all).unwrap().papers.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// S4: a moved preset turned off and on again acts from the moment it was
/// turned on again: what the module showed meanwhile is never told twice.
/// Never named before (the upgrade), it acts from its phase's first moment.
#[test]
fn a_preset_turned_on_again_acts_from_then() {
    let dir = scratch("on-again");
    let path = dir.join("presets-on.toml");
    let phases = std::collections::BTreeMap::from([(4u8, 100)]);
    let with = |on: bool| {
        let mut config = crate::config::Config::default();
        config.presets.insert("paper-renewal-told".into(), crate::config::PresetSettings { on: Some(on), ..Default::default() });
        config
    };
    let first = crate::wiring::engine::turned_on(&path, &with(true), &phases, 500);
    assert_eq!(first.get("paper-renewal-told"), Some(&100), "on from the move");
    assert_eq!(crate::wiring::engine::turned_on(&path, &with(true), &phases, 600).get("paper-renewal-told"), Some(&100), "kept");
    assert!(!crate::wiring::engine::turned_on(&path, &with(false), &phases, 700).contains_key("paper-renewal-told"), "off");
    let again = crate::wiring::engine::turned_on(&path, &with(true), &phases, 800);
    assert_eq!(again.get("paper-renewal-told"), Some(&800), "on again: from then");
    let moved = crate::wiring::engine::Moved { phases: phases.clone(), on: again, back: None };
    assert_eq!(moved.since("paper-renewal-told"), Some(800));
    assert_eq!(moved.since("contract-notice-told"), Some(100), "on, never touched: from the move");
    assert_eq!(crate::wiring::engine::Moved { phases, on: Default::default(), back: None }.since("paper-renewal-told"), None, "off: the engine never tells it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A2 (review of rules-3-4): a phone that did not run while a moved preset
/// was off (its own record still says on from the move) acts from the moment
/// the switch was turned on again elsewhere, which the settings carry.
#[test]
fn a_preset_turned_on_again_elsewhere_acts_from_then_here_too() {
    let dir = scratch("on-again-elsewhere");
    let path = dir.join("presets-on.toml");
    let phases = std::collections::BTreeMap::from([(4u8, 100)]);
    let with = |since: Option<i64>| {
        let mut config = crate::config::Config::default();
        config.presets.insert("paper-renewal-told".into(), crate::config::PresetSettings { on: Some(true), since, ..Default::default() });
        config
    };
    assert_eq!(crate::wiring::engine::turned_on(&path, &with(None), &phases, 500).get("paper-renewal-told"), Some(&100), "the phone: on from the move");
    // Off and on again on the computer, the phone asleep meanwhile: the settings say when.
    assert_eq!(crate::wiring::engine::turned_on(&path, &with(Some(900)), &phases, 1000).get("paper-renewal-told"), Some(&900), "from the switch's moment");
    let _ = std::fs::remove_dir_all(&dir);
}

/// M1: a letter's project tried again (the rule's project missing at first)
/// is set only where the letter has none: one chosen meanwhile stays.
#[test]
fn a_letter_s_project_tried_again_never_replaces_yours() {
    let dir = scratch("retry-project");
    letter(&dir, "l-tax", "2026-11-23", b"%PDF tax", Reading { sender: "Tax office".into(), ..Reading::default() });
    let tie = rule("r-tie", "letter", "scan-arrives", vec![condition("sender", "contains", &["tax"])], ("letter", "tie-to-project"), &[("project", "later")]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = pass(&engine(&dir, "desk", vec![tie.clone()]), &dir, &mut memory);
    assert!(first.refused.iter().any(|r| r.why == "rules-refused-no-project" && r.waits), "{first:?}");
    // Meanwhile you put it in Home; then the project "later" is made.
    Letters::change_at(&places(&dir), |l| l.list.iter_mut().for_each(|l| l.project = "home".into())).unwrap();
    let mut desk = engine(&dir, "desk", vec![tie]);
    if let Some(store) = desk.store.as_mut() {
        store.projects.push(Project { id: "later".into(), title: "Later".into(), ..Project::default() });
    }
    let out = pass(&desk, &dir, &mut memory);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("letter-project", false)], "{out:?}");
    assert_eq!(Letters::load_at(&places(&dir)).unwrap().get("l-tax").unwrap().project, "home");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A1 (review of rules-3-4): a project you chose on a linked scan, before
/// or while it was read, is never replaced by a rule on its arrival; the
/// reading's own guess from its words is.
#[test]
fn a_letter_s_project_you_chose_is_never_replaced_on_its_arrival() {
    let dir = scratch("chosen-project");
    letter(&dir, "l-mine", "2026-11-23", b"%PDF mine", Reading { sender: "Tax office".into(), ..Reading::default() });
    letter(&dir, "l-guess", "2026-11-23", b"%PDF guess", Reading { sender: "Home insurance".into(), ..Reading::default() });
    Letters::change_at(&places(&dir), |l| l.list.iter_mut().for_each(|l| l.project = "home".into())).unwrap();
    let tie = rule("r-tie", "letter", "scan-arrives", vec![condition("sender", "contains", &["o"])], ("letter", "tie-to-project"), &[("project", "taxes")]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let out = pass(&engine(&dir, "desk", vec![tie]), &dir, &mut memory);
    let letters = Letters::load_at(&places(&dir)).unwrap();
    let project = |id: &str| letters.get(id).unwrap().project.clone();
    assert_eq!((project("l-mine"), project("l-guess")), ("home".to_string(), "taxes".to_string()), "{out:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// M2: a paper of the same id written meanwhile is never replaced.
#[test]
fn a_paper_written_meanwhile_is_never_replaced() {
    let dir = scratch("put-once");
    let all = places(&dir);
    Wallet::change_at(&all, |w| w.put(Paper { id: "p-same".into(), title: "Kept by the phone".into(), file: "papers/phone.pdf".into(), ..Paper::default() })).unwrap();
    let there = super::put_once(&all, Paper { id: "p-same".into(), title: "Kept by the desk".into(), file: "papers/desk.pdf".into(), ..Paper::default() }).unwrap();
    assert_eq!(there, Err("papers/phone.pdf".to_string()));
    assert_eq!(Wallet::load_at(&all).unwrap().get("p-same").unwrap().title, "Kept by the phone");
    assert_eq!(super::put_once(&all, Paper { id: "p-new".into(), ..Paper::default() }).unwrap(), Ok(()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// M3: a renewal begins at the same moment whatever the device's zone, the
/// moment the reminders compare too (`lasting_from`).
#[test]
fn a_renewal_begins_at_one_moment_in_every_zone() {
    let paper = super::of_paper(&Paper { id: "p".into(), kind: crate::papers::Kind::Identity, until: Some(day("2027-02-18")), added: Some(day("2026-01-01")), ..Paper::default() }, &[], &jiff::tz::TimeZone::UTC);
    let in_zone = |zone: &str| {
        let zone = jiff::tz::TimeZone::get(zone).unwrap();
        let moment = crate::wiring::objects::Moment { now: at("2026-11-23T12:00"), today: day("2026-11-23"), zone };
        super::paper_happened(&paper, None, &moment).into_iter().find(|h| h.event == "renewal-nears").unwrap().at
    };
    assert_eq!(in_zone("Pacific/Kiritimati"), in_zone("America/Los_Angeles"));
    assert_eq!(in_zone("Europe/Paris"), super::lasting_from(day("2026-11-20")));
}

/// A site's news seen (its site opened) before the rules' pass still reaches
/// a rule about it for an hour, as the same object; then it is forgotten.
#[test]
fn a_site_s_news_seen_at_once_still_reaches_the_rules() {
    let config: crate::config::Config = toml::from_str(BANK).unwrap();
    let sites = crate::sites::sites(&config);
    let mut notices = crate::sites::Notices::default();
    notices.add(crate::sites::Notice { site: "bank".into(), title: "New statement".into(), text: String::new(), at: 1_000, told: false, seen: 0 });
    let before = super::site_notices_of(&sites, &notices);
    notices.seen_at("bank", 2_000);
    assert!(notices.notices.is_empty(), "the Porch's row gone");
    let after = super::site_notices_of(&sites, &notices);
    assert_eq!(before.iter().map(|i| &i.address).collect::<Vec<_>>(), after.iter().map(|i| &i.address).collect::<Vec<_>>(), "the same object for the rules");
    notices.seen_at("chat", 2_000 + crate::sites::GONE_KEPT + 1);
    assert!(super::site_notices_of(&sites, &notices).is_empty(), "forgotten after an hour");
}

/// Preset G.4 (14 December 2026: a request whose task was done stayed on
/// the Porch): the task made for a letter done, the letter is dealt with
/// (its status done, its scan where it was), once; a letter sent and a
/// draft the same task names, and a task made for no letter, are left as
/// they are. Undo puts it back waiting while it is as the rule left it,
/// never once you filed it since. The task opened again leaves the letter
/// dealt with, and done again acts no more. The preview says it and
/// writes nothing; the preset off does nothing.
#[test]
fn a_letter_is_dealt_with_once_the_task_made_for_it_is_done() {
    use crate::letters::State;
    use crate::tasks::{Status, Task};
    let dir = scratch("letter-done");
    let all = places(&dir);
    letter(&dir, "l-request", "2026-11-17", b"%PDF request", Reading { sender: "Health insurer".into(), deadline: Some(day("2026-12-16")), ..Reading::default() });
    letter(&dir, "l-reply", "2026-11-21", b"%PDF reply", Reading { sender: "Health insurer".into(), ..Reading::default() });
    letter(&dir, "l-draft", "2026-11-22", b"%PDF draft", Reading { sender: "Town hall".into(), ..Reading::default() });
    letter(&dir, "l-other", "2026-11-22", b"%PDF other", Reading { sender: "Water board".into(), ..Reading::default() });
    Letters::change_at(&all, |l| {
        for letter in l.list.iter_mut() {
            match letter.id.as_str() {
                "l-request" => letter.task = "t-send".into(),
                "l-reply" => {
                    letter.task = "t-send".into();
                    letter.state = State::Sent;
                }
                "l-draft" => {
                    letter.task = "t-send".into();
                    letter.state = State::Draft;
                }
                _ => {}
            }
        }
    })
    .unwrap();
    let task = |uid: &str, title: &str, done: bool| Task { uid: uid.into(), title: title.into(), status: if done { Status::Completed } else { Status::NeedsAction }, completed: done.then(|| at("2026-11-23T10:00")), created: at("2026-11-17T09:00"), ..Task::default() };
    // The tasks and letters of the test, as the readers give them: a task made for a letter marked so.
    let items = |tasks: &[Task]| {
        let mut items = crate::wiring::objects::steps_counted(tasks);
        crate::wiring::objects::made_for_letters(&mut items, &super::tasks_of_letters(&Letters::load_at(&all).unwrap().list));
        items.extend(read_here(&dir));
        items
    };
    let kinds: std::collections::BTreeSet<&'static str> = ["letter", "paper", "task"].into();
    let status = |id: &str| Letters::load_at(&all).unwrap().get(id).unwrap().status.clone();
    let done_tasks = [task("t-send", "Hand the answer in", true), task("t-other", "Water the plants", true)];
    let made = items(&done_tasks);
    assert!(made.iter().any(|i| i.address == "sioul:task/t-send" && !i.field("letter").is_empty()), "made for a letter");
    assert!(made.iter().any(|i| i.address == "sioul:task/t-other" && i.field("letter").is_empty()), "made for none");
    // The preset off: nothing.
    let mut memory = Memory::load(&dir.join("memory-off.json"));
    let off = engine_with(&dir, "desk", "acts-off", vec![], &[], Scanned::Clean, crate::config::Config::default());
    assert!(off.on_items(&made, &kinds, &mut memory, &Translator::new("en")).done.is_empty());
    // The preview: what it would do, written nowhere. Each pass by a new engine, which reads the record of acts again.
    let desk = || engine_with(&dir, "desk", "acts", vec![], &["letter-task-done"], Scanned::Clean, crate::config::Config::default());
    let preset = crate::wiring::declare::presets().into_iter().find(|p| p.id == "letter-task-done").unwrap();
    assert!(preset.offered && preset.runs == "engine" && crate::wiring::call::preset_on(&crate::config::Config::default(), preset.id), "on until you turn it off");
    let mut memory = Memory::load(&dir.join("memory.json"));
    let would = desk().preview_items(&Rule { since: 0, ..preset.rule.clone() }, &made, &memory, &Translator::new("en"));
    assert_eq!(would.iter().filter(|w| w.refused.is_none() && !w.done_already).map(|w| (w.act.act.as_str(), w.act.result.as_str(), w.act.wrote)).collect::<Vec<_>>(), [("letter-done", "sioul:letter/l-request", true)], "{would:?}");
    assert!(would.iter().all(|w| w.line.contains("dealt with")), "{would:?}");
    assert_eq!(status("l-request"), "new", "a preview writes nothing");
    // The pass: the request dealt with, once; the reply sent, the draft and the other letter left as they are.
    let out = desk().on_items(&made, &kinds, &mut memory, &Translator::new("en"));
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.object.as_str(), d.act.result.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("letter-done", "sioul:task/t-send", "sioul:letter/l-request", true)], "{:?}", out.refused);
    assert_eq!((status("l-request").as_str(), status("l-reply").as_str(), status("l-draft").as_str(), status("l-other").as_str()), ("done", "new", "new", "new"));
    let kept = Letters::load_at(&all).unwrap();
    assert_eq!(kept.get("l-request").unwrap().file, "letters/l-request.pdf", "its scan where it was");
    assert!(!kept.get("l-request").unwrap().waits_on_porch(), "off the Porch");
    let line = crate::wiring::words::act_line(&out.done[0].act, &desk().names(&[("sioul:task/t-send".into(), "Hand the answer in".into())]), &Translator::new("en"));
    assert!(line.contains("Hand the answer in") && line.contains("dealt with"), "{line}");
    let french = crate::wiring::words::act_line(&out.done[0].act, &desk().names(&[]), &Translator::new("fr"));
    assert!(french.contains("traitée") && !french.contains("rule-"), "{french}");
    assert!(desk().on_items(&made, &kinds, &mut memory, &Translator::new("en")).done.is_empty(), "once");
    // Another device that acts before it reads the first's record: it finds the letter done and writes nothing.
    let phone = engine_with(&dir, "phone", "acts-phone", vec![], &["letter-task-done"], Scanned::Clean, crate::config::Config::default());
    let elsewhere = phone.on_items(&made, &kinds, &mut Memory::load(&dir.join("memory-phone.json")), &Translator::new("en"));
    assert_eq!(elsewhere.done.iter().map(|d| (d.act.result.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("sioul:letter/l-request", false)]);
    // The task opened again: the letter stays dealt with; done again: nothing more.
    let reopened = items(&[task("t-send", "Hand the answer in", false)]);
    assert!(desk().on_items(&reopened, &kinds, &mut memory, &Translator::new("en")).done.is_empty());
    assert_eq!(status("l-request"), "done", "left to you: the rule's Undo is in its history");
    assert!(desk().on_items(&made, &kinds, &mut memory, &Translator::new("en")).done.is_empty(), "never twice on one task");
    // Undo: waiting again while it is as the rule left it.
    let here = desk();
    let u = undoing(&here.place, &all);
    let act = out.done[0].act.clone();
    assert!(crate::wiring::dispatch::put_back(&act, &u).unwrap());
    assert_eq!(status("l-request"), "new");
    assert!(Letters::load_at(&all).unwrap().get("l-request").unwrap().waits_on_porch(), "back on the Porch");
    // Filed by you since (its scan moved): Undo leaves it filed.
    Letters::change_at(&all, |l| {
        for letter in l.list.iter_mut().filter(|l| l.id == "l-request") {
            letter.status = "done".into();
            letter.file = "received/2026/2026-11-17 health-insurer other.pdf".into();
        }
    })
    .unwrap();
    assert!(!crate::wiring::dispatch::put_back(&act, &u).unwrap());
    assert_eq!(status("l-request"), "done");
    // A rule of yours with no letter tied to its task: said once, never tried again.
    let yours = rule("r-yours", "task", "is-done", vec![condition("title", "has-words", &["plants"])], ("letter", "mark-done"), &[]);
    let alone = engine_with(&dir, "desk", "acts-yours", vec![yours], &[], Scanned::Clean, crate::config::Config::default());
    let refused = alone.on_items(&made, &kinds, &mut Memory::load(&dir.join("memory-yours.json")), &Translator::new("en"));
    assert!(refused.done.is_empty() && refused.refused.iter().any(|r| r.why == "rules-refused-no-letter" && !r.waits), "{:?}", refused.refused);
    assert!(!crate::wiring::dispatch::retried("rules-refused-no-letter"));
    let _ = std::fs::remove_dir_all(&dir);
}
