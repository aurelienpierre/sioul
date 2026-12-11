// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A project's mail card over the rules (design of 11 December 2026, part 9):
//! a rule in its form is a block; one edited out of it, or written by a newer
//! Sioul, is listed apart, never rewritten; another project's rule is not
//! shown; a change keeps the rule's id, origin and switch, and leaves every
//! other rule's table as it was. Invented names only.

use super::*;
use crate::wiring::store::FILE;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-wiring-faces-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn condition(field: &str, test: &str, values: &[&str]) -> Condition {
    Condition { field: field.into(), test: test.into(), value: values.iter().map(|v| (*v).to_string()).collect(), until: String::new() }
}

fn mapping(id: &str, project: &str, conditions: Vec<Condition>) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        when: When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions },
        then: Then { kind: "message".into(), action: "tie-to-project".into(), with: BTreeMap::from([("project".to_string(), Param::Text(project.into()))]) },
        ..Rule::default()
    }
}

fn lists(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    pairs.iter().map(|(field, values)| ((*field).to_string(), values.iter().map(|v| (*v).to_string()).collect())).collect()
}

/// A mapping in the card's form is one block: its lists by field, its switch.
#[test]
fn a_mapping_in_shape_is_a_block() {
    let mut rules = Rules::default();
    rules.rules.push(mapping("m1", "taxes", vec![condition("subject", "has-words", &["tax notice", "property tax"]), condition("sender-domain", "is", &["impots.example"])]));
    let mut off = mapping("m2", "taxes", vec![condition("sender", "is", &["notary@office.example"])]);
    off.on = false;
    rules.rules.push(off);
    let shown = read(&Face::project("taxes"), &rules);
    assert!(shown.others.is_empty(), "{shown:?}");
    assert_eq!(shown.blocks.len(), 2);
    assert_eq!(shown.blocks[0], Block { id: "m1".into(), on: true, lists: lists(&[("subject", &["tax notice", "property tax"]), ("sender-domain", &["impots.example"])]) });
    assert_eq!((shown.blocks[1].on, shown.blocks[1].lists.get("sender").map(Vec::len)), (false, Some(1)), "its switch, off");
    // One condition alone reads the same whichever way it joins.
    rules.rules[1].when.join = Join::Any;
    assert_eq!(read(&Face::project("taxes"), &rules).blocks.len(), 2);
}

/// A rule edited on the Rules page into something the card cannot say is
/// listed apart, by its id: one of its conditions enough, a field the card
/// does not show, a field twice, a second parameter. Brought back, a block.
#[test]
fn a_rule_edited_out_of_shape_is_a_sentence() {
    let face = Face::project("taxes");
    let base = mapping("m1", "taxes", vec![condition("subject", "has-words", &["notice"]), condition("sender-domain", "is", &["impots.example"])]);
    let mut any = base.clone();
    any.when.join = Join::Any;
    let mut weekday = base.clone();
    weekday.when.conditions.push(condition("day", "is", &["monday"]));
    let mut twice = base.clone();
    twice.when.conditions.push(condition("subject", "has-words", &["reminder"]));
    let mut other_test = base.clone();
    other_test.when.conditions[0].test = "contains".into();
    let mut more = base.clone();
    more.then.with.insert("also".into(), Param::Flag(true));
    let mut nothing = base.clone();
    nothing.when.conditions.clear();
    for (why, rule) in [("one of them enough", any), ("a weekday", weekday), ("a field twice", twice), ("another test", other_test), ("a parameter more", more), ("no condition", nothing)] {
        assert!(face.holds(&rule), "{why}: still the project's");
        assert!(block_of(&face, &rule).is_none(), "{why}");
        let mut rules = Rules::default();
        rules.rules.push(rule);
        let shown = read(&face, &rules);
        assert_eq!((shown.blocks.len(), shown.others.as_slice()), (0, ["m1".to_string()].as_slice()), "{why}");
    }
    let mut rules = Rules::default();
    rules.rules.push(base.clone());
    assert_eq!(read(&face, &rules).blocks.len(), 1, "back in shape: a block again");
    // Never written from the card while out of shape.
    let mut weekday = base;
    weekday.when.conditions.push(condition("day", "is", &["monday"]));
    rules.rules[0] = weekday.clone();
    assert_eq!(write(&mut rules, &face, "m1", &lists(&[("subject", &["notice"])]), 1_795_000_000), Err("rules-face-out-of-shape".to_string()));
    assert_eq!(rules.rules[0], weekday);
}

/// Another project's mappings, a rule that makes a task, a rule about a
/// call: none of them on this project's card.
#[test]
fn another_project_s_rule_is_not_shown() {
    let mut rules = Rules::default();
    rules.rules.push(mapping("mine", "taxes", vec![condition("sender-domain", "is", &["impots.example"])]));
    rules.rules.push(mapping("theirs", "shop", vec![condition("sender-domain", "is", &["shop.example"])]));
    let mut task = mapping("task", "taxes", vec![condition("sender-domain", "is", &["impots.example"])]);
    task.then = Then { kind: "task".into(), action: "make".into(), with: BTreeMap::from([("project".to_string(), Param::Text("taxes".into()))]) };
    rules.rules.push(task);
    let mut call = mapping("call", "taxes", vec![]);
    call.when = When { kind: "call".into(), event: "is-missed".into(), ..When::default() };
    rules.rules.push(call);
    let shown = read(&Face::project("taxes"), &rules);
    assert_eq!(shown.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["mine"]);
    assert!(shown.others.is_empty(), "{shown:?}");
    assert_eq!(read(&Face::project("shop"), &rules).blocks[0].id, "theirs");
}

/// A chip added keeps the rule's id, its switch, where it came from and its
/// preset; a new block makes its rule at its first value; a block emptied
/// takes its rule away; every other rule's table stays as it was written,
/// a key this Sioul does not know included.
#[test]
fn a_change_keeps_id_origin_and_unknown_keys() {
    let dir = scratch("keeps");
    let path = dir.join(FILE);
    let text = "version = 1\n\n[[rule]]\nid = \"m1\"\non = false\nsince = 1795000000\norigin = \"project/taxes/route/r1\"\npreset = \"\"\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [\n    { field = \"sender-domain\", test = \"is\", value = [\"impots.example\"] },\n]\nthen.type = \"message\"\nthen.action = \"tie-to-project\"\nthen.with.project = \"taxes\"\n\n[[rule]]\nid = \"other\"\non = true\nsince = 1795000000\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [ { field = \"subject\", test = \"has-words\", value = [\"x\"] } ]\nthen.type = \"none\"\nthen.action = \"tell\"\ncolour = \"blue\"   # a newer Sioul's\n";
    std::fs::write(&path, text).unwrap();
    let face = Face::project("taxes");
    let written = Rules::change(&path, |rules| write(rules, &face, "m1", &lists(&[("sender-domain", &["impots.example", " dgfip.example "]), ("subject", &["notice"])]), 1_796_000_000)).unwrap();
    assert_eq!(written, Ok(Some("m1".to_string())));
    let rules = Rules::load(&path).unwrap();
    let rule = rules.get("m1").unwrap();
    assert_eq!((rule.id.as_str(), rule.on, rule.origin.as_str()), ("m1", false, "project/taxes/route/r1"), "its id, its switch, its origin");
    assert_eq!(rule.when.conditions, vec![condition("subject", "has-words", &["notice"]), condition("sender-domain", "is", &["impots.example", "dgfip.example"])], "in the card's order, trimmed");
    assert_eq!(rule.then, mapping("m1", "taxes", vec![]).then);
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("colour = \"blue\"   # a newer Sioul's"), "{after}");
    assert!(rules.get("other").is_some_and(|r| !r.unknown.is_empty()));
    // A new block: its rule at its first value, on, the project's; nothing for an empty one.
    assert_eq!(Rules::change(&path, |rules| write(rules, &face, "", &lists(&[("subject", &["  "])]), 1_796_000_000)).unwrap(), Ok(None));
    let made = Rules::change(&path, |rules| write(rules, &face, "", &lists(&[("attachment", &["invoice"])]), 1_796_000_000)).unwrap().unwrap().unwrap();
    let rules = Rules::load(&path).unwrap();
    let block = read(&face, &rules).blocks.into_iter().find(|b| b.id == made).unwrap();
    assert_eq!((block.on, block.lists), (true, lists(&[("attachment", &["invoice"])])));
    // Emptied: the rule taken away; gone meanwhile: said.
    assert_eq!(Rules::change(&path, |rules| write(rules, &face, &made, &BTreeMap::new(), 1_796_000_000)).unwrap(), Ok(None));
    assert!(Rules::load(&path).unwrap().get(&made).is_none());
    assert_eq!(Rules::change(&path, |rules| write(rules, &face, &made, &lists(&[("subject", &["x"])]), 1_796_000_000)).unwrap(), Err("rules-face-gone".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A mapping a newer Sioul wrote (a key or a field this one does not know)
/// is listed apart and never written from the card.
#[test]
fn a_rule_a_newer_sioul_wrote_is_a_sentence() {
    let dir = scratch("newer");
    let path = dir.join(FILE);
    let text = "version = 1\n\n[[rule]]\nid = \"newer\"\non = true\nsince = 1795000000\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [ { field = \"sender-domain\", test = \"is\", value = [\"impots.example\"], weight = 2 } ]\nthen.type = \"message\"\nthen.action = \"tie-to-project\"\nthen.with.project = \"taxes\"\n";
    std::fs::write(&path, text).unwrap();
    let face = Face::project("taxes");
    let rules = Rules::load(&path).unwrap();
    assert!(!rules.rules[0].unknown.is_empty());
    let shown = read(&face, &rules);
    assert_eq!((shown.blocks.len(), shown.others.as_slice()), (0, ["newer".to_string()].as_slice()));
    let refused = Rules::change(&path, |rules| write(rules, &face, "newer", &lists(&[("subject", &["x"])]), 1_796_000_000)).unwrap();
    assert_eq!(refused, Err("rules-face-out-of-shape".to_string()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "byte for byte");
    let _ = std::fs::remove_dir_all(&dir);
}
