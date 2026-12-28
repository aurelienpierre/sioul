// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Older settings into rules: what each becomes or why it stays, said in
//! English and French; the conversion as one change, its Undo whole; twice,
//! nothing more; a blank profile offered nothing; a rule an older Sioul
//! saved brought to this one's shape. Invented names only.

use super::*;
use crate::projects::{Model, Project, ProjectStore, Route};
use crate::topics::labels;
use crate::wiring::readers;
use crate::wiring::store::{Condition, Join, Then, When, FILE};

fn store() -> ProjectStore {
    let route = Route { id: "r1".into(), from_domains: vec!["impots.example".into()], makes: "pay".into(), ..Route::default() };
    let project = Project { id: "taxes".into(), title: "Taxes".into(), routes: vec![route], models: vec![Model { id: "pay".into(), name: "Pay a bill".into(), prefix: "Pay:".into(), ..Model::default() }], ..Project::default() };
    ProjectStore { root: std::env::temp_dir(), notes: std::env::temp_dir(), projects: vec![project], ties: Default::default(), people: Default::default() }
}

fn read_all() -> Vec<readers::ReadRule> {
    let mut said = labels::Said::default();
    said.senders.entry("ann@shop.example".into()).or_default().push(("shop".into(), labels::Rule::Always));
    said.senders.entry("ads@shop.example".into()).or_default().push(("shop".into(), labels::Rule::Never));
    let filter: crate::rules::Filter = toml::from_str("name = \"Receipts\"\nif = [{ field = \"from\", test = \"contains\", value = \"shop.example\" }]\nthen = [{ do = \"move\", folder = \"Receipts\" }]\n").unwrap();
    readers::read_all(Some(&store()), None, &[filter], &said)
}

fn names() -> Names {
    let mut names = Names::default();
    names.projects.insert("taxes".into(), "Taxes".into());
    names.topics.insert("shop".into(), "Shop".into());
    names.models.insert("taxes/pay".into(), "Pay a bill".into());
    names
}

/// The plan: a route, its task and an Always sender rule become rules; a
/// filter and a Never stay, said why; in both languages; a blank profile is
/// offered nothing.
#[test]
fn each_older_setting_becomes_a_rule_or_says_why_it_stays() {
    let read = read_all();
    let plan = plan(&read, &Rules::default(), &names(), &Translator::new("en"));
    let kinds: Vec<&str> = plan.becomes.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, ["project-route", "route-task", "topic-sender"], "{plan:#?}");
    assert_eq!(plan.count(), 3);
    assert!(plan.rules.iter().all(|r| !r.origin.is_empty() && r.id == id_of(&r.origin) && r.problem().is_none()), "{:?}", plan.rules);
    let stays: Vec<(&str, &str)> = plan.stays.iter().map(|c| (c.kind, c.why.as_str())).collect();
    assert!(stays.iter().any(|(k, why)| *k == "mail-filter" && why.contains("fetch")), "{stays:?}");
    assert!(stays.iter().any(|(k, _)| *k == "topic-sender"), "Never this topic stays");
    assert!(plan.becomes[0].sentence.contains("Taxes"), "{}", plan.becomes[0].sentence);
    let fr = super::plan(&read, &Rules::default(), &names(), &Translator::new("fr"));
    assert!(fr.becomes[0].sentence.starts_with("Quand"), "{}", fr.becomes[0].sentence);
    assert!(fr.stays.iter().all(|c| !c.why.is_empty() && !c.why.contains("rules-")));
    // A blank profile: nothing.
    let blank = super::plan(&readers::read_all(None, None, &[], &labels::Said::default()), &Rules::default(), &names(), &Translator::new("en"));
    assert_eq!((blank.count(), blank.stays.len()), (0, 0));
}

/// Applied as one change of the list, undone whole, done twice nothing more;
/// a rule an older Sioul saved (a call's ring followed by a notice) is
/// brought to this one's shape, and put back by Undo.
#[test]
fn a_conversion_is_one_act_undone_whole_and_done_once() {
    let dir = std::env::temp_dir().join(format!("sioul-wiring-migrate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(FILE);
    let older = Rule {
        id: "mine".into(),
        on: true,
        when: When { kind: "call".into(), event: "rings".into(), join: Join::All, conditions: vec![Condition { field: "card".into(), test: "exists".into(), ..Condition::default() }] },
        then: Then { kind: "none".into(), action: "tell".into(), with: Default::default() },
        ..Rule::default()
    };
    // As an older Sioul wrote it: no needs, its ring.
    std::fs::write(&path, "version = 1\n\n[[rule]]\nid = \"mine\"\non = false\nsince = 1795000000\nwhen.type = \"call\"\nwhen.event = \"rings\"\nwhen.if = [{ field = \"card\", test = \"exists\" }]\nthen.type = \"none\"\nthen.action = \"tell\"\n").unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    let read = read_all();
    let list = Rules::load(&path).unwrap();
    let plan = plan(&read, &list, &names(), &Translator::new("en"));
    assert_eq!(plan.updated.len(), 1);
    assert_eq!((plan.updated[0].when.event.as_str(), plan.updated[0].needs), ("comes-in", 2));
    let _ = older;
    let applied = Rules::change(&path, |rules| apply(rules, &plan, 1_795_100_000)).unwrap().unwrap();
    let after = Rules::load(&path).unwrap();
    assert_eq!(after.rules.len(), 4, "three converted and yours");
    assert_eq!(after.get("mine").unwrap().when.event, "comes-in");
    assert!(after.rules.iter().filter(|r| !r.origin.is_empty()).all(|r| r.since == 1_795_100_000));
    // Twice: nothing more.
    let again = super::plan(&read, &after, &names(), &Translator::new("en"));
    assert_eq!(again.count(), 0, "{again:#?}");
    // Undo: the list as it was.
    // Changed since: the Undo refuses, and nothing moves.
    let mut edited = after.get("mine").unwrap().clone();
    edited.on = !edited.on;
    Rules::change(&path, |rules| rules.put(edited.clone(), 1_795_150_000)).unwrap().unwrap();
    assert_eq!(Rules::change(&path, |rules| undo(rules, &applied)).unwrap(), Err("undo-too-late".to_string()));
    assert_eq!(Rules::load(&path).unwrap().rules.len(), 4);
    edited.on = !edited.on;
    Rules::change(&path, |rules| rules.put(edited, 1_795_160_000)).unwrap().unwrap();
    Rules::change(&path, |rules| undo(rules, &applied)).unwrap().unwrap();
    let undone = Rules::load(&path).unwrap();
    assert_eq!(undone.rules.len(), 1);
    assert_eq!((undone.get("mine").unwrap().when.event.as_str(), undone.get("mine").unwrap().needs), ("rings", 0));
    assert_eq!(undone.get("mine").unwrap().when, Rules::parse(&path, &before).unwrap().get("mine").unwrap().when);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Identity first: routes written without an id are given one in the same
/// act, and a converted rule names its route by that id alone; editing the
/// route afterwards (which gives no new id) offers nothing again and makes
/// no duplicate; the route a rule names is retired, never run as a route,
/// whether its rule is on or off; Undo takes the ids off again.
#[test]
fn routes_get_their_identity_first_and_are_retired_by_their_rule() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-migrate-ids-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(crate::projects::FILE);
    std::fs::write(&file, "[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n\n[[project.route]]\nfrom_domains = [\"impots.example\"]\n\n[[project.route]]\nfrom_domains = [\"urssaf.example\"]\n").unwrap();
    let rules_path = dir.join(FILE);
    let tr = Translator::new("en");
    // Before: no ids; the dry run counts both.
    let store = ProjectStore::load(&dir).unwrap();
    assert!(store.projects[0].routes.iter().all(|r| r.id.is_empty()));
    let read = readers::of_projects(&store);
    assert_eq!(plan(&read, &Rules::default(), &names(), &tr).count(), 2);
    // The act: ids first, then the rules, by id.
    let given = crate::projects::give_route_ids(&file).unwrap();
    assert_eq!(given.len(), 2);
    let store = ProjectStore::load(&dir).unwrap();
    let read = readers::of_projects(&store);
    let list = Rules::load(&rules_path).unwrap();
    let the_plan = plan(&read, &list, &names(), &tr);
    let applied = Rules::change(&rules_path, |rules| apply(rules, &the_plan, 1_795_000_000)).unwrap().unwrap();
    let list = Rules::load(&rules_path).unwrap();
    assert!(list.rules.iter().all(|r| given.iter().any(|(_, id)| r.origin == format!("project/taxes/route/{id}"))), "by id alone: {:?}", list.rules);
    // Retired: never run as a route, its rule on or off.
    let mut store = ProjectStore::load(&dir).unwrap();
    store.retire_converted(&list);
    assert!(store.projects[0].routes.iter().all(|r| r.retired));
    let card = crate::card::Card::from_bytes(b"From: avis@impots.example\r\nSubject: Avis\r\n\r\nText.\r\n").unwrap();
    assert!(store.route(&card).is_empty(), "the rule alone acts now");
    let mut off = list.clone();
    for rule in &mut off.rules {
        rule.on = false;
    }
    store.retire_converted(&off);
    assert!(store.route(&card).is_empty(), "off, the route still does not act");
    // Edited in its project (ids kept): nothing offered again, no duplicate.
    let routes: Vec<crate::projects::RouteValue> = ProjectStore::load(&dir).unwrap().projects[0].routes.iter().map(crate::projects::RouteValue::from).map(|mut r| {
        r.subject_contains = vec!["avis".into()];
        r
    }).collect();
    crate::projects::set_routes(&file, "taxes", &routes).unwrap();
    let read = readers::of_projects(&ProjectStore::load(&dir).unwrap());
    assert_eq!(plan(&read, &list, &names(), &tr).count(), 0, "converted, by id");
    // Undo: the rules out, the ids off.
    Rules::change(&rules_path, |rules| undo(rules, &applied)).unwrap().unwrap();
    crate::projects::take_route_ids(&file, &given).unwrap();
    assert!(ProjectStore::load(&dir).unwrap().projects[0].routes.iter().all(|r| r.id.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two devices converting the same routes, each before the other's ids
/// arrived (3 December 2026: a computer and a phone within a minute): each
/// gives the routes the same ids, so their rules are one rule per route once
/// the sharing joins the lists. Random ids made every route two rules.
#[test]
fn two_devices_converting_the_same_routes_make_one_rule_each() {
    crate::config::stand_ins_only();
    let base = std::env::temp_dir().join(format!("sioul-wiring-migrate-two-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let text = "[[project]]\nid = \"taxes\"\ntitle = \"Taxes\"\n\n[[project.route]]\nfrom_domains = [\"impots.example\"]\n\n[[project.route]]\nfrom_domains = [\"impots.example\"]\n\n[[project.route]]\nsubject_contains = [\"avis\"]\n";
    let tr = Translator::new("en");
    let mut lists = Vec::new();
    for device in ["computer", "phone"] {
        let dir = base.join(device);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(crate::projects::FILE);
        // The same routes, laid out apart (the sharing writes its own layout).
        let laid = if device == "phone" { text.replace(" = ", "=") } else { text.to_string() };
        std::fs::write(&file, laid).unwrap();
        let given = crate::projects::give_route_ids(&file).unwrap();
        assert_eq!(given.len(), 3);
        let ids: std::collections::BTreeSet<&String> = given.iter().map(|(_, id)| id).collect();
        assert_eq!(ids.len(), 3, "two routes saying the same are still two: {given:?}");
        let read = readers::of_projects(&ProjectStore::load(&dir).unwrap());
        let rules_path = dir.join(FILE);
        let list = Rules::load(&rules_path).unwrap();
        let the_plan = plan(&read, &list, &names(), &tr);
        Rules::change(&rules_path, |rules| apply(rules, &the_plan, 1_795_000_000)).unwrap().unwrap();
        lists.push(Rules::load(&rules_path).unwrap());
    }
    // The sharing joins the two lists by id.
    let mut joined: std::collections::BTreeMap<String, Rule> = std::collections::BTreeMap::new();
    for list in &lists {
        for rule in &list.rules {
            joined.entry(rule.id.clone()).or_insert_with(|| rule.clone());
        }
    }
    assert_eq!(joined.len(), 3, "one rule per route on both devices: {:#?}", joined.keys());
    let _ = std::fs::remove_dir_all(&base);
}

/// The doubled state as a list held it on 3 December 2026: each converted
/// route twice, the second naming a route id its project does not have. The
/// list runs one of each pair (`Rules::twins`, the earliest), and a route is
/// retired by the rule saying what it says, whatever id names it.
#[test]
fn a_doubled_conversion_acts_once_and_keeps_its_routes_retired() {
    let mine = |id: &str, since: i64, route: &str| Rule {
        id: id.into(),
        on: true,
        since,
        origin: format!("project/taxes/route/{route}"),
        when: When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions: vec![Condition { field: "sender-domain".into(), test: "is".into(), value: vec!["impots.example".into()], until: String::new() }] },
        then: Then { kind: "message".into(), action: "tie-to-project".into(), with: [("project".to_string(), crate::wiring::store::Param::Text("taxes".into()))].into_iter().collect() },
        ..Rule::default()
    };
    let mut list = Rules::default();
    list.rules = vec![mine("from-computer", 100, "r1"), mine("from-phone", 153, "elsewhere")];
    let running: Vec<&str> = list.running().map(|r| r.id.as_str()).collect();
    assert_eq!(running, ["from-computer"], "each mail acted on once");
    assert_eq!(list.twins().get("from-phone").map(String::as_str), Some("from-computer"));
    // A route whose id no rule names is retired by the rule that says what it says.
    let mut store = store();
    store.projects[0].routes[0].id = "given-elsewhere".into();
    store.retire_converted(&list);
    assert!(store.projects[0].routes[0].retired, "the same route, under another id");
    let card = crate::card::Card::from_bytes(b"From: avis@impots.example\r\nSubject: Avis\r\n\r\nText.\r\n").unwrap();
    assert!(store.route(&card).is_empty(), "the rule alone acts");
    // A route saying something else stays a route.
    store.projects[0].routes[0].from_domains = vec!["urssaf.example".into()];
    store.retire_converted(&list);
    assert!(!store.projects[0].routes[0].retired);
}
