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

/// The budgets' mail rules as written in the budgets' file (made up): one by
/// a sender's domain and words of its subject, with a preset; one by words
/// of its text, money in; one without a condition, which stays in its file.
const MAIL_RULES: &str = "[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n\n[[mail_rule]]\nbudget = 'home'\ndirection = 'debit'\nfrom_domains = ['phone.example']\nsubject_contains = ['your bill']\npreset = 'phone'\n\n[[mail_rule]]\nbudget = 'home'\ndirection = 'credit'\ntext_contains = ['refund']\nautomatic = true\n\n[[mail_rule]]\nbudget = 'home'\ndirection = 'debit'\n";

/// Folded once every device runs phase 10: each mail rule with a condition
/// becomes a rule that proposes its line (one marked `automatic` too: no
/// mail rule ever added a line by itself), saying all it said, read by the
/// money mail exactly as the file's was; taken out of the file, the rule
/// without a condition left there; a second fold adds nothing; a closed gate
/// writes nothing.
#[test]
fn budgets_mail_rules_fold_into_rules_that_propose() {
    let dir = scratch("budget-fold");
    let records = dir.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let ledger_path = records.join(crate::budget::LEDGER);
    std::fs::write(&ledger_path, MAIL_RULES).unwrap();
    let rules_path = dir.join(FILE);
    let before = crate::budget::Ledger::load(&records).unwrap();
    assert_eq!(crate::wiring::migrate::fold_mail_rules(&records, &rules_path, false, 1_000).unwrap(), None, "not every device runs phase 10");
    assert_eq!(std::fs::read_to_string(&ledger_path).unwrap(), MAIL_RULES);
    assert_eq!(crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 1_000).unwrap().map(|f| (f.added, f.rules.len(), f.taken.len())), Some((2, 2, 2)));
    let rules = Rules::load(&rules_path).unwrap();
    assert_eq!(rules.rules.len(), 2);
    for rule in &rules.rules {
        assert!(declare::proposes(&rule.then.kind, &rule.then.action, &rule.then.with), "{rule:?}");
        assert_eq!(rule.needs, declare::PROPOSES, "kept and never run by a Sioul of phase 9");
        assert!(rule.on && rule.origin.starts_with("budget/mail-rule/"));
        assert_eq!(rule.problem(), None, "the money mail reads it");
    }
    assert_eq!(rules.rules[0].then.with.get("preset").and_then(Param::text).as_deref(), Some("phone"));
    // Read by the money mail as the file's were, in the same order.
    let from_rules = crate::budget::mail_rules_of(&crate::budget::Ledger::load(&records).unwrap(), &rules);
    let shape = |r: &crate::budget::MailRule| format!("{} {:?} {:?} {:?} {:?} {:?} {:?}", r.budget, r.direction, r.route.from_domains, r.route.subject_contains, r.route.text_contains, r.amount, r.preset);
    let kept: Vec<String> = before.mail_rules.iter().filter(|r| !r.route.from_domains.is_empty() || !r.route.text_contains.is_empty()).map(shape).collect();
    let mut read: Vec<String> = from_rules.iter().filter(|r| !r.route.from_domains.is_empty() || !r.route.text_contains.is_empty()).map(shape).collect();
    read.sort();
    let mut kept_sorted = kept.clone();
    kept_sorted.sort();
    assert_eq!(read, kept_sorted);
    // Out of the file, but the one without a condition.
    let after = crate::budget::Ledger::load(&records).unwrap();
    assert_eq!(after.mail_rules.len(), 1);
    assert!(after.mail_rules[0].route.from_domains.is_empty() && after.mail_rules[0].route.text_contains.is_empty());
    assert!(std::fs::read_to_string(&ledger_path).unwrap().contains("[[budget]]"), "the rest of the file as it was");
    // Once.
    assert_eq!(crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 2_000).unwrap(), None);
    assert_eq!(Rules::load(&rules_path).unwrap().rules.len(), 2);
    // Switched off, a rule proposes nothing.
    let mut off = rules.clone();
    off.rules[0].on = false;
    assert!(crate::budget::mail_rule_of(&off.rules[0]).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The budgets' mail rules of a shared file (their ids given by the
/// sharing, made up), one table with a comment of its own.
const SHARED_MAIL_RULES: &str = "[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n\n[[mail_rule]]\n# The phone's bill, each month.\nid = 'mr-1'\nbudget = 'home'\ndirection = 'debit'\nfrom_domains = ['phone.example']\nsubject_contains = ['your bill']\npreset = 'phone'\n\n[[mail_rule]]\nid = 'mr-2'\nbudget = 'home'\ndirection = 'credit'\ntext_contains = ['refund']\n\n[[mail_rule]]\nid = 'mr-3'\nbudget = 'home'\ndirection = 'debit'\n";

/// The fold's Undo, whole: every mail rule back in the budgets' file as it
/// was, its comment too, marked to stay there, the rules standing for them
/// removed, the money mail reading the same mail rules as before the fold;
/// the next fold leaves them where they are, the Rules page says why; the
/// budget's card lets them fold again (with its own Undo) into the same
/// rules. A rule changed since the fold refuses the Undo, and nothing
/// changes; a table the sharing brought back meanwhile is marked, never doubled.
#[test]
fn a_fold_of_budget_mail_rules_is_undone_and_stays_undone() {
    let dir = scratch("budget-unfold");
    let records = dir.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let ledger_path = records.join(crate::budget::LEDGER);
    std::fs::write(&ledger_path, SHARED_MAIL_RULES).unwrap();
    let rules_path = dir.join(FILE);
    let shape = |r: &crate::budget::MailRule| format!("{} {:?} {:?} {:?} {:?} {:?}", r.budget, r.direction, r.route.from_domains, r.route.subject_contains, r.route.text_contains, r.preset);
    // In the order the money mail asks them, which the first that matches wins: never sorted.
    let proposed = || crate::budget::mail_rules_at(&crate::budget::Ledger::load(&records).unwrap(), &rules_path).0.iter().filter(|r| !r.route.from_domains.is_empty() || !r.route.text_contains.is_empty()).map(shape).collect::<Vec<String>>();
    let before = proposed();
    assert_eq!(before.len(), 2);
    let folded = crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 1_000).unwrap().expect("a fold");
    assert_eq!((folded.added, folded.rules.len(), folded.taken.len()), (2, 2, 2));
    assert_eq!(proposed(), before, "the rules propose what the file did");
    let first_ids: Vec<String> = folded.rules.iter().map(|r| r.id.clone()).collect();
    // Undone: back in the file, marked, the rules gone, the same proposals.
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &folded).unwrap(), 2);
    assert!(Rules::load(&rules_path).unwrap().rules.is_empty());
    let back = crate::budget::Ledger::load(&records).unwrap();
    assert_eq!(back.mail_rules.iter().map(|r| (r.route.id.as_str(), r.stays)).collect::<Vec<_>>(), [("mr-1", true), ("mr-2", true), ("mr-3", false)], "each in its place");
    let text = std::fs::read_to_string(&ledger_path).unwrap();
    assert!(text.contains("# The phone's bill, each month.") && text.contains("[[budget]]"), "each table as it was, the rest of the file too: {text}");
    assert_eq!(proposed(), before, "proposing from the file as before the fold");
    // Never folded again by itself; the Rules page says why it stays.
    assert!(crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 2_000).unwrap().is_none());
    assert_eq!(std::fs::read_to_string(&ledger_path).unwrap(), text);
    let read = crate::wiring::readers::of_mail_rules(&back);
    assert_eq!(read.iter().filter(|r| r.source.stays).count(), 2);
    let tr = crate::i18n::Translator::new("en");
    let plan = crate::wiring::migrate::plan(&read, &Rules::default(), &crate::wiring::words::Names::default(), &tr);
    assert!(plan.rules.is_empty());
    assert!(plan.stays.iter().all(|c| c.why == tr.text("rules-stays-mail-rule-kept", None)), "{:?}", plan.stays);
    // The card lets them fold again; its Undo keeps them once more.
    let let_go = crate::budget::let_mail_rules_fold(&ledger_path, "home").unwrap();
    assert_eq!(let_go, ["budget/mail-rule/mr-1", "budget/mail-rule/mr-2"]);
    assert_eq!(crate::budget::keep_mail_rules(&ledger_path, &let_go).unwrap(), let_go);
    assert_eq!(std::fs::read_to_string(&ledger_path).unwrap(), text, "kept again, byte for byte");
    assert!(crate::budget::let_mail_rules_fold(&ledger_path, "leisure").unwrap().is_empty(), "another budget's: none");
    crate::budget::let_mail_rules_fold(&ledger_path, "home").unwrap();
    let again = crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 3_000).unwrap().expect("folded again");
    assert_eq!(again.rules.iter().map(|r| r.id.clone()).collect::<Vec<_>>(), first_ids, "the same rules as the first fold");
    assert_eq!(proposed(), before);
    // Changed since: the Undo is refused, nothing changes.
    Rules::change(&rules_path, |rules| rules.set_on(&first_ids[0], false, 4_000)).unwrap();
    let (list, file) = (std::fs::read_to_string(&rules_path).unwrap(), std::fs::read_to_string(&ledger_path).unwrap());
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &again), Err("undo-too-late".to_string()));
    assert_eq!((std::fs::read_to_string(&rules_path).unwrap(), std::fs::read_to_string(&ledger_path).unwrap()), (list, file));
    // Switched back as the fold left it: the Undo goes; a table the sharing brought back meanwhile is marked, not doubled.
    Rules::change(&rules_path, |rules| rules.set_on(&first_ids[0], true, 5_000)).unwrap();
    let mut changed = std::fs::read_to_string(&ledger_path).unwrap();
    changed.push_str("\n[[mail_rule]]\nid = 'mr-2'\nbudget = 'home'\ndirection = 'credit'\ntext_contains = ['refund']\n");
    std::fs::write(&ledger_path, changed).unwrap();
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &again).unwrap(), 2);
    let ids: Vec<(String, bool)> = crate::budget::Ledger::load(&records).unwrap().mail_rules.iter().map(|r| (r.route.id.clone(), r.stays)).collect();
    assert_eq!(ids, [("mr-1".to_string(), true), ("mr-3".to_string(), false), ("mr-2".to_string(), true)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fold's Undo puts each table back in the place it was taken from,
/// so that the money mail, which takes the first mail rule that matches,
/// reads them in the same order: behind a table kept in front of them, and
/// in a file never shared, whose tables have no id, without marking a table
/// added there since, which now holds one of their old places
/// (review of rules-leftovers, 3 and 4).
#[test]
fn an_undone_fold_puts_each_mail_rule_back_in_its_place() {
    let dir = scratch("budget-unfold-places");
    let records = dir.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let ledger_path = records.join(crate::budget::LEDGER);
    let rules_path = dir.join(FILE);
    let table = |id: &str, domain: &str, stays: bool| format!("[[mail_rule]]\n{}budget = 'home'\ndirection = 'debit'\nfrom_domains = ['{domain}']\n{}\n", if id.is_empty() { String::new() } else { format!("id = '{id}'\n") }, if stays { "stays = true\n" } else { "" });
    let order = || crate::budget::Ledger::load(&records).unwrap().mail_rules.iter().map(|r| (r.route.from_domains.join(","), r.stays)).collect::<Vec<_>>();
    let proposed = || crate::budget::mail_rules_at(&crate::budget::Ledger::load(&records).unwrap(), &rules_path).0.iter().map(|r| r.route.from_domains.join(",")).collect::<Vec<_>>();
    // A table kept in the file in front of two that fold.
    std::fs::write(&ledger_path, format!("[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n\n{}{}{}", table("k-0", "shop.example", true), table("f-1", "phone.example", false), table("f-2", "power.example", false))).unwrap();
    let before = proposed();
    assert_eq!(before, ["shop.example", "phone.example", "power.example"]);
    let folded = crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 1_000).unwrap().expect("a fold");
    assert_eq!(folded.taken.iter().map(|t| (t.at, t.id.as_str())).collect::<Vec<_>>(), [(1, "f-1"), (2, "f-2")]);
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &folded).unwrap(), 2);
    assert_eq!(order(), [("shop.example".to_string(), true), ("phone.example".to_string(), true), ("power.example".to_string(), true)]);
    assert_eq!(proposed(), before, "read in the same order, the first that matches still the first");
    // A file never shared: no ids, each table named by its place.
    std::fs::write(&ledger_path, format!("[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n\n{}{}[[mail_rule]]\nbudget = 'home'\ndirection = 'debit'\n", table("", "phone.example", false), table("", "power.example", false))).unwrap();
    let _ = std::fs::remove_file(&rules_path);
    let folded = crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 2_000).unwrap().expect("a fold");
    assert_eq!(folded.rules.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["budget/mail-rule/0", "budget/mail-rule/1"]);
    assert!(folded.ids.is_empty());
    // A table added by hand in front since: it holds place 0 now.
    let text = std::fs::read_to_string(&ledger_path).unwrap();
    std::fs::write(&ledger_path, text.replacen("[[mail_rule]]", &format!("{}[[mail_rule]]", table("", "bakery.example", false)), 1)).unwrap();
    crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &folded).unwrap();
    assert_eq!(order(), [("phone.example".to_string(), true), ("power.example".to_string(), true), ("bakery.example".to_string(), false), (String::new(), false)], "back in their places; the one added since never marked");
    // Marking by id never reaches a table without one.
    assert!(crate::budget::keep_mail_rules_of_ids(&ledger_path, &[String::new(), "0".to_string()]).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fold's Undo is « too late », and changes nothing, when the budgets'
/// file is gone (never a new file holding mail rules alone) or when the
/// rules' list was written meanwhile by a newer Sioul (read-only here)
/// (review of rules-leftovers, 6 and 7).
#[test]
fn the_fold_s_undo_is_too_late_without_the_file_or_with_a_newer_list() {
    let dir = scratch("budget-unfold-late");
    let records = dir.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let ledger_path = records.join(crate::budget::LEDGER);
    let rules_path = dir.join(FILE);
    std::fs::write(&ledger_path, SHARED_MAIL_RULES).unwrap();
    let folded = crate::wiring::migrate::fold_mail_rules(&records, &rules_path, true, 1_000).unwrap().expect("a fold");
    let (list, file) = (std::fs::read_to_string(&rules_path).unwrap(), std::fs::read_to_string(&ledger_path).unwrap());
    std::fs::remove_file(&ledger_path).unwrap();
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &folded), Err("undo-too-late".to_string()));
    assert!(!ledger_path.exists(), "no file holding mail rules alone");
    assert_eq!(std::fs::read_to_string(&rules_path).unwrap(), list, "the rules as they were");
    assert_eq!(crate::budget::give_back_mail_rules(&ledger_path, &folded.taken), Err("undo-too-late".to_string()));
    assert!(!ledger_path.exists());
    // A newer Sioul's list: read-only here, nothing written anywhere.
    std::fs::write(&ledger_path, &file).unwrap();
    assert!(list.contains("version = 1"), "{list}");
    std::fs::write(&rules_path, list.replacen("version = 1", "version = 99", 1)).unwrap();
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &folded), Err("rules-newer-format".to_string()));
    assert_eq!(std::fs::read_to_string(&ledger_path).unwrap(), file, "the budgets' file as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A budget's card makes its own kept mail rules rules (`fold_mail_rules_of`):
/// another budget's, kept or waiting, stay where they are, and the Undo
/// takes back that budget's alone (review of rules-leftovers, 5).
#[test]
fn make_them_rules_folds_its_own_budget_alone() {
    let dir = scratch("budget-fold-one");
    let records = dir.join("records");
    std::fs::create_dir_all(&records).unwrap();
    let ledger_path = records.join(crate::budget::LEDGER);
    let rules_path = dir.join(FILE);
    let table = |id: &str, budget: &str, domain: &str, stays: bool| format!("[[mail_rule]]\nid = '{id}'\nbudget = '{budget}'\ndirection = 'debit'\nfrom_domains = ['{domain}']\n{}\n", if stays { "stays = true\n" } else { "" });
    std::fs::write(&ledger_path, format!("{}{}{}", table("h-1", "home", "phone.example", true), table("l-1", "leisure", "cinema.example", true), table("l-2", "leisure", "theatre.example", false))).unwrap();
    assert_eq!(crate::budget::let_mail_rules_fold(&ledger_path, "home").unwrap(), ["budget/mail-rule/h-1"]);
    let folded = crate::wiring::migrate::fold_mail_rules_of(&records, &rules_path, true, 1_000, Some("home")).unwrap().expect("a fold");
    assert_eq!((folded.rules.len(), folded.ids.as_slice()), (1, ["h-1".to_string()].as_slice()));
    let state = || crate::budget::Ledger::load(&records).unwrap().mail_rules.iter().map(|r| (r.route.id.clone(), r.stays)).collect::<Vec<_>>();
    assert_eq!(state(), [("l-1".to_string(), true), ("l-2".to_string(), false)], "the other budget's, kept or waiting, where they were");
    assert_eq!(crate::wiring::migrate::unfold_mail_rules(&records, &rules_path, &folded).unwrap(), 1);
    assert_eq!(state(), [("h-1".to_string(), true), ("l-1".to_string(), true), ("l-2".to_string(), false)]);
    assert!(Rules::load(&rules_path).unwrap().rules.is_empty());
    // One table at a time too (`set_mail_rules_stay`), each only when its mark differs.
    assert_eq!(crate::budget::set_mail_rules_stay(&ledger_path, &["budget/mail-rule/l-1".to_string()], false).unwrap(), ["budget/mail-rule/l-1"]);
    assert!(crate::budget::set_mail_rules_stay(&ledger_path, &["budget/mail-rule/l-1".to_string()], false).unwrap().is_empty());
    assert_eq!(state(), [("h-1".to_string(), true), ("l-1".to_string(), false), ("l-2".to_string(), false)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The money mail's rules come from the list it is given: a list that
/// cannot be read leaves the file's mail rules alone, and says why.
#[test]
fn the_money_mail_says_when_the_rules_cannot_be_read() {
    let dir = scratch("budget-unread");
    let ledger: crate::budget::Ledger = toml::from_str(MAIL_RULES).unwrap();
    let missing = dir.join("none.toml");
    let (rules, unread) = crate::budget::mail_rules_at(&ledger, &missing);
    assert_eq!((rules.len(), unread), (3, None), "no list yet: the file's rules");
    let broken = dir.join(FILE);
    std::fs::write(&broken, "[[rule]\nid =").unwrap();
    let (rules, unread) = crate::budget::mail_rules_at(&ledger, &broken);
    assert_eq!(rules.len(), 3);
    assert!(unread.is_some(), "said");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shared file's mail rules are named by their ids: the same rule on
/// every device whatever order its file holds them in; and taking them out
/// reads the file again, so that a table moved, changed or added since the
/// fold read it stays.
#[test]
fn a_budget_mail_rule_is_folded_by_its_id() {
    let dir = scratch("budget-fold-ids");
    let path = dir.join(crate::budget::LEDGER);
    let a = "[[mail_rule]]\nid = 'a-1'\nbudget = 'home'\ndirection = 'debit'\nfrom_domains = ['phone.example']\n\n";
    let b = "[[mail_rule]]\nid = 'b-2'\nbudget = 'home'\ndirection = 'credit'\ntext_contains = ['refund']\n\n";
    let bare = "[[mail_rule]]\nid = 'c-3'\nbudget = 'home'\ndirection = 'debit'\n\n";
    let later = "[[mail_rule]]\nid = 'd-4'\nbudget = 'home'\ndirection = 'debit'\nsubject_contains = ['invoice']\n\n";
    let read = |text: &str| -> crate::budget::Ledger { toml::from_str(text).unwrap() };
    let one = crate::wiring::migrate::mail_rules_folded(&read(&format!("{a}{b}{bare}")), 0);
    let other = crate::wiring::migrate::mail_rules_folded(&read(&format!("{bare}{b}{a}")), 0);
    assert_eq!(one.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["budget/mail-rule/a-1", "budget/mail-rule/b-2"]);
    let ids = |rules: &[Rule]| rules.iter().map(|r| r.id.clone()).collect::<std::collections::BTreeSet<String>>();
    assert_eq!(ids(&one), ids(&other), "the same rules on a device whose file holds them in another order");
    // The sharing rewrote the file between the fold's two writes: another order, one more rule.
    std::fs::write(&path, format!("{bare}{later}{b}{a}")).unwrap();
    crate::budget::take_mail_rules(&path, &ids(&one)).unwrap();
    let left = crate::budget::Ledger::load_file(&path).unwrap();
    assert_eq!(left.mail_rules.iter().map(|r| r.route.id.as_str()).collect::<Vec<_>>(), ["c-3", "d-4"], "only what was folded is taken");
    // A table changed since is not the rule folded from it: it stays.
    std::fs::write(&path, format!("{}{b}", a.replace("phone.example", "mobile.example"))).unwrap();
    crate::budget::take_mail_rules(&path, &ids(&one)).unwrap();
    assert_eq!(crate::budget::Ledger::load_file(&path).unwrap().mail_rules.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A budget's mail card: its rules in the five lists, their way and the
/// rest kept as they are; a new block proposes money out, of the message's
/// amount; a rule of another budget is not shown.
#[test]
fn a_budget_s_mail_card_keeps_what_its_rules_say() {
    let face = Face::budget("home");
    let mut rules = Rules::default();
    let id = write(&mut rules, &face, "", &lists(&[("sender-domain", &["shop.example"])]), 1_000).unwrap().unwrap();
    let made = rules.get(&id).cloned().unwrap();
    assert!(declare::proposes(&made.then.kind, &made.then.action, &made.then.with));
    assert_eq!(made.then.with.get("direction").and_then(Param::text).as_deref(), Some("debit"));
    assert!(made.on, "whole: {:?}", made.problem());
    // Its label given on the Rules page: still a block, the label kept through a change here.
    let mut labelled = made.clone();
    labelled.then.with.insert("label".into(), Param::Text("Shop".into()));
    rules.put(labelled, 2_000).unwrap();
    assert_eq!(read(&face, &rules).blocks.len(), 1);
    write(&mut rules, &face, &id, &lists(&[("sender-domain", &["shop.example"]), ("subject", &["order"])]), 3_000).unwrap();
    assert_eq!(rules.get(&id).unwrap().then.with.get("label").and_then(Param::text).as_deref(), Some("Shop"));
    assert!(read(&Face::budget("leisure"), &rules).blocks.is_empty());
    // A project's card never takes a budget's rule, nor the reverse.
    assert!(read(&Face::project("home"), &rules).blocks.is_empty() && read(&Face::project("home"), &rules).others.is_empty());
}

/// A budget's block switches its way on the card (`write_with`): a new
/// block made as money in at its first value; a block's rule switched to
/// money out keeps its id, its origin, its lists, its label and its
/// proposing, and the money mail reads the new way; a way the card does
/// not know, or a parameter it does not set, is refused and writes
/// nothing; a project's card sets no way.
#[test]
fn a_budget_s_block_switches_its_way() {
    let face = Face::budget("home");
    let mut rules = Rules::default();
    let way = |rules: &Rules, id: &str| rules.get(id).and_then(|r| r.then.with.get("direction").and_then(Param::text));
    let id = write_with(&mut rules, &face, "", &lists(&[("text", &["refund"])]), &[("direction", "credit")], 1_000).unwrap().unwrap();
    assert_eq!(way(&rules, &id).as_deref(), Some("credit"), "made as money in");
    let made = rules.get(&id).cloned().unwrap();
    assert!(declare::proposes(&made.then.kind, &made.then.action, &made.then.with), "still proposing");
    assert_eq!(made.then.with.get("amount"), Some(&Param::From { from: "amount".into() }));
    assert_eq!(crate::budget::mail_rule_of(&made).map(|m| m.direction), Some(crate::budget::Direction::Credit));
    // Given an origin and a label elsewhere (a folded mail rule, the Rules page): both kept.
    let mut folded = made.clone();
    folded.origin = "budget/mail-rule/r-1".into();
    folded.then.with.insert("label".into(), Param::Text("Refunds".into()));
    rules.put(folded, 2_000).unwrap();
    assert_eq!(write_with(&mut rules, &face, &id, &lists(&[("text", &["refund"])]), &[("direction", "debit")], 3_000).unwrap().as_deref(), Some(id.as_str()));
    let switched = rules.get(&id).cloned().unwrap();
    assert_eq!(way(&rules, &id).as_deref(), Some("debit"));
    assert_eq!((switched.origin.as_str(), switched.then.with.get("label").and_then(Param::text).as_deref()), ("budget/mail-rule/r-1", Some("Refunds")));
    assert_eq!(read(&face, &rules).blocks[0].lists, lists(&[("text", &["refund"])]), "its lists as they were");
    assert!(declare::proposes(&switched.then.kind, &switched.then.action, &switched.then.with));
    assert_eq!(crate::budget::mail_rule_of(&switched).map(|m| m.direction), Some(crate::budget::Direction::Debit), "the money mail reads the new way");
    // Refused, nothing written.
    let before = rules.get(&id).cloned();
    for set in [[("direction", "sideways")], [("budget", "leisure")], [("propose", "false")]] {
        assert_eq!(write_with(&mut rules, &face, &id, &lists(&[("text", &["refund"])]), &set, 4_000), Err("rules-face-not-settable".to_string()), "{set:?}");
    }
    assert_eq!(rules.get(&id).cloned(), before);
    assert_eq!(write_with(&mut rules, &Face::project("taxes"), "", &lists(&[("subject", &["tax"])]), &[("direction", "credit")], 5_000), Err("rules-face-not-settable".to_string()));
    // A plain write keeps the way.
    write(&mut rules, &face, &id, &lists(&[("text", &["refund", "credit note"])]), 6_000).unwrap();
    assert_eq!(way(&rules, &id).as_deref(), Some("debit"));
}
