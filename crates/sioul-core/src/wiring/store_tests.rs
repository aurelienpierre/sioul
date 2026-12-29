// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The rules' list: a round trip; a rule or a part of a rule this Sioul does
//! not know kept byte for byte and never run; a newer format read-only; a
//! rule that cannot run kept off; models, general and a project's. Invented
//! names only.

use super::store::*;
use std::collections::BTreeMap;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-wiring-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tax_rule() -> Rule {
    Rule {
        on: true,
        when: When {
            kind: "message".into(),
            event: "arrives".into(),
            join: Join::All,
            conditions: vec![Condition { field: "sender-domain".into(), test: "is".into(), value: vec!["impots.example".into()], until: String::new() }, Condition { field: "kind".into(), test: "is".into(), value: vec!["bill".into()], until: String::new() }],
        },
        then: Then { kind: "message".into(), action: "keep-attachments".into(), with: BTreeMap::from([("type".to_string(), Param::Text("pdf".into())), ("title".to_string(), Param::Text("{sender} bill, {month}".into()))]) },
        ..Rule::default()
    }
}

/// Written and read again, the same rule: its "when" and "then" as dotted
/// keys, its conditions one per line, an id and the moment it acts from
/// given; every view of rules told.
#[test]
fn a_rule_is_written_and_read_again() {
    let dir = scratch("round");
    let path = dir.join(FILE);
    let (id, said) = crate::changes::heard(|| Rules::change(&path, |rules| rules.put(tax_rule(), 1_795_000_000)).unwrap().unwrap());
    assert_eq!(said, [crate::changes::Kind::Rules]);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# Your rules"), "{text}");
    assert!(text.contains("version = 2") && text.contains("when.type = \"message\"") && text.contains("\n    { field = \"sender-domain\", test = \"is\", value = [\"impots.example\"] },"), "{text}");
    let read = Rules::load(&path).unwrap();
    let rule = read.get(&id).unwrap();
    assert_eq!((rule.since, rule.on, rule.unknown.is_empty()), (1_795_000_000, true, true));
    assert_eq!(rule.when, tax_rule().when);
    assert_eq!(rule.then, tax_rule().then);
    assert!(rule.runs(), "{:?}", rule.problem());
    // Nothing changed: nothing written.
    let before = std::fs::read_to_string(&path).unwrap();
    let ((), said) = crate::changes::heard(|| Rules::change(&path, |_| ()).unwrap());
    assert!(said.is_empty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    // As JSON, the window's shape.
    let json = serde_json::to_value(rule).unwrap();
    assert_eq!(json["when"]["if"][0]["field"], "sender-domain");
    assert_eq!(json["then"]["with"]["title"], "{sender} bill, {month}");
    let back: Rule = serde_json::from_value(json).unwrap();
    assert_eq!(back.when, rule.when);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a newer Sioul wrote (an event this one does not know, a key of its
/// own, an action it does not know in a rule written as tables) is kept
/// byte for byte when another rule changes, never run, never edited here;
/// turned off, its `on` alone is written into it. Comments and other keys
/// of the file stay.
#[test]
fn what_this_sioul_does_not_know_is_kept_byte_for_byte() {
    let dir = scratch("unknown");
    let path = dir.join(FILE);
    let newer = "[[rule]]\nid = \"newer\"\non = true\nsince = 1795000000\nwhen.type = \"message\"\nwhen.event = \"is-forwarded\"   # a later event\nwhen.if = [ { field = \"subject\", test = \"has-words\", value = [\"x\"] } ]\nthen.type = \"none\"\nthen.action = \"tell\"\ncolour = \"blue\"\n";
    let tables = "[[rule]]\nid = \"tables\"\non = true\nsince = 1795000000\n\n[rule.when]\ntype = \"message\"\nevent = \"arrives\"\nif = [{ field = \"subject\", test = \"has-words\", value = [\"y\"] }]\n\n[rule.then]\ntype = \"message\"\naction = \"paint\"\n";
    let text = format!("# Mine.\nversion = 1\nlater = {{ kept = true }}\n\n{newer}\n{tables}");
    std::fs::write(&path, &text).unwrap();
    let rules = Rules::load(&path).unwrap();
    assert_eq!(rules.rules.len(), 2);
    assert!(rules.rules[0].unknown.iter().any(|u| u.contains("is-forwarded")) && rules.rules[0].unknown.iter().any(|u| u == "colour"), "{:?}", rules.rules[0].unknown);
    assert!(rules.rules[1].unknown.iter().any(|u| u.contains("paint")), "{:?}", rules.rules[1].unknown);
    assert!(rules.running().next().is_none(), "never run here");
    // Another rule added, the newer one turned off, an edit of it refused.
    let mut edited = rules.rules[0].clone();
    edited.then.action = "give-topic".into();
    let refused = Rules::change(&path, |rules| {
        rules.put(tax_rule(), 1_795_100_000).unwrap();
        assert!(rules.set_on("newer", false, 1_795_100_000));
        rules.put(edited, 1_795_100_000)
    })
    .unwrap();
    assert_eq!(refused, Err("rules-problem-unknown".to_string()), "an unknown rule is never edited here");
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.starts_with("# Mine.\nversion = 2\nlater = { kept = true }\n"), "{after}");
    assert!(after.contains(&newer.replace("on = true", "on = false")), "{after}");
    assert!(after.contains("[rule.when]\ntype = \"message\"\nevent = \"arrives\"\nif = [{ field = \"subject\", test = \"has-words\", value = [\"y\"] }]\n"), "{after}");
    assert!(after.contains("[rule.then]\ntype = \"message\"\naction = \"paint\"\n"), "{after}");
    let again = Rules::load(&path).unwrap();
    assert_eq!(again.rules.len(), 3);
    assert!(!again.get("newer").unwrap().on);
    // One removed, the others stay as they were.
    Rules::change(&path, |rules| rules.remove("tables")).unwrap();
    let last = std::fs::read_to_string(&path).unwrap();
    assert!(!last.contains("paint") && last.contains("colour = \"blue\""), "{last}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A list a newer format wrote is read and shown, and nothing in it runs
/// nor is written here; a file that does not read is never written over.
#[test]
fn a_newer_format_is_read_only() {
    let dir = scratch("newer");
    let path = dir.join(FILE);
    let text = format!("version = {}\n\n[[rule]]\nid = \"a\"\non = true\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [{{ field = \"subject\", test = \"has-words\", value = [\"x\"] }}]\nthen.type = \"none\"\nthen.action = \"tell\"\n", FORMAT + 1);
    std::fs::write(&path, &text).unwrap();
    let rules = Rules::load(&path).unwrap();
    assert!(rules.read_only() && rules.running().next().is_none());
    assert_eq!(Rules::change(&path, |rules| rules.remove("a")).unwrap_err(), "rules-newer-format");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    std::fs::write(&path, "[[rule]\nid =").unwrap();
    assert!(Rules::change(&path, |rules| rules.put(tax_rule(), 1)).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[[rule]\nid =");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule that cannot run is kept off, and says why; one of a later phase
/// waits; turned on again, it acts from then on; a model of its own and a
/// project's are both read as models.
#[test]
fn a_rule_that_cannot_run_is_kept_off() {
    let dir = scratch("off");
    let path = dir.join(FILE);
    let no_condition = Rule { when: When { conditions: Vec::new(), ..tax_rule().when }, ..tax_rule() };
    assert_eq!(no_condition.problem(), Some("rules-problem-no-condition"));
    let later = Rule { when: When { event: "is-said-spam".into(), ..tax_rule().when }, ..tax_rule() };
    assert_eq!(later.problem(), Some("rules-problem-coming"));
    // Into its trash, mail only, since phase 7 (the word of 9 December 2026); sending stays refused, an automatic reply aside.
    let trash = Rule { then: Then { kind: "message".into(), action: "trash".into(), with: BTreeMap::new() }, ..tax_rule() };
    assert_eq!(trash.problem(), None);
    let leave = Rule { then: Then { kind: "message".into(), action: "leave-list".into(), with: BTreeMap::new() }, ..tax_rule() };
    assert_eq!(leave.problem(), Some("rules-problem-forbidden"));
    let no_topic = Rule { then: Then { kind: "message".into(), action: "give-topic".into(), with: BTreeMap::new() }, ..tax_rule() };
    assert_eq!(no_topic.problem(), Some("rules-problem-param"));
    let id = Rules::change(&path, |rules| rules.put(no_topic.clone(), 10)).unwrap().unwrap();
    assert!(!Rules::load(&path).unwrap().get(&id).unwrap().on, "kept off");
    let mut fixed = no_topic;
    fixed.id = id.clone();
    fixed.on = false;
    fixed.then.with.insert("topic".into(), Param::Text("taxes".into()));
    Rules::change(&path, |rules| rules.put(fixed, 20).unwrap()).unwrap();
    assert!(Rules::change(&path, |rules| rules.set_on(&id, true, 30)).unwrap());
    let rule = Rules::load(&path).unwrap().get(&id).cloned().unwrap();
    assert_eq!((rule.on, rule.since), (true, 30), "turned on, it acts from then on");
    let model = Model { name: "Pay a bill".into(), prefix: "Pay:".into(), business_days: Some(3), ..Model::default() };
    let model_id = Rules::change(&path, |rules| rules.put_model(model)).unwrap().unwrap();
    assert_eq!(model_id, "pay-a-bill");
    // A reader's or a preset's rule is never stored as yours: theirs run in their own modules.
    for id in ["read:project/p/route/r1/task", "preset:codes-told"] {
        assert_eq!(Rules::change(&path, |rules| rules.put(Rule { id: id.into(), ..tax_rule() }, 40)).unwrap(), Err("rules-problem-reserved".to_string()));
    }
    let rules = Rules::load(&path).unwrap();
    assert_eq!(rules.models[0].prefix, "Pay:");
    let project = crate::projects::Project { id: "flat".into(), title: "Flat".into(), models: vec![crate::projects::Model { id: "visit".into(), name: "Visit".into(), ..crate::projects::Model::default() }], ..crate::projects::Project::default() };
    let store = crate::projects::ProjectStore { root: dir.clone(), notes: dir.clone(), projects: vec![project], ties: Default::default(), people: Default::default() };
    let all = models(&rules, Some(&store));
    assert_eq!(all.iter().map(|m| (m.id.as_str(), m.editable)).collect::<Vec<_>>(), [("pay-a-bill", true), ("flat/visit", false)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A value of the wrong shape never matches, so the rule is kept off with a
/// sentence that says how it reads: an address under "its sender's domain",
/// a domain under "its sender", "18" for a time, a day, a size; the end of
/// a "between" read too; the right shapes pass.
#[test]
fn values_of_the_wrong_shape_are_refused() {
    let with = |field: &str, test: &str, value: &str, until: &str| {
        let condition = Condition { field: field.into(), test: test.into(), value: vec![value.into()], until: until.into() };
        Rule { when: When { conditions: vec![condition], ..tax_rule().when }, ..tax_rule() }
    };
    assert_eq!(with("sender-domain", "is", "ann@impots.example", "").problem(), Some("rules-problem-domain"));
    assert_eq!(with("sender", "is", "impots.example", "").problem(), Some("rules-problem-address"));
    assert_eq!(with("hour", "after", "18", "").problem(), Some("rules-problem-time"));
    assert_eq!(with("date", "after", "1 Oct", "").problem(), Some("rules-problem-date"));
    assert_eq!(with("size", "above", "big", "").problem(), Some("rules-problem-size"));
    assert_eq!(with("hour", "between", "08:00", "18").problem(), Some("rules-problem-time"), "the end read too");
    for (field, test, value, until) in [("sender-domain", "is", "impots.example", ""), ("sender", "is", "ann@impots.example", ""), ("hour", "between", "8:30", "18h"), ("date", "before", "2026-10-01", ""), ("size", "above", "5 MB", "")] {
        assert_eq!(with(field, test, value, until).problem(), None, "{field} {value}");
    }
}

/// A rule of yours changed (the editor's Save): put in its own place as one
/// change, its id, its place in the list and its history kept; it acts from
/// the moment it changed; every other entry's table byte for byte as it
/// was; its earlier version put back the same way (Undo). A rule of a pair
/// phase 1 never ran (a notice after a call) says the phase it needs, which
/// a Sioul of phase 1 does not know: it keeps the rule as written and never
/// edits it. Put back to what phase 1 runs, the key goes.
#[test]
fn a_rule_is_changed_in_its_place_and_put_back() {
    let dir = scratch("edit");
    let path = dir.join(FILE);
    let first = Rules::change(&path, |rules| rules.put(tax_rule(), 1_795_000_000)).unwrap().unwrap();
    let other = Rule { then: Then { kind: "none".into(), action: "tell".into(), with: BTreeMap::new() }, ..tax_rule() };
    let second = Rules::change(&path, |rules| rules.put(other, 1_795_000_000)).unwrap().unwrap();
    // A comment of yours above the second rule stays where it is.
    let text = std::fs::read_to_string(&path).unwrap().replacen("[[rule]]", "[[rule]]", 1);
    let marked = {
        let at = text.rfind("[[rule]]").unwrap();
        format!("{}# mine\n{}", &text[..at], &text[at..])
    };
    std::fs::write(&path, &marked).unwrap();
    let second_table = marked[marked.rfind("# mine").unwrap()..].to_string();
    let read = Rules::load(&path).unwrap();
    let before = read.get(&first).unwrap().clone();
    let mut changed = before.clone();
    changed.then = Then { kind: "message".into(), action: "give-topic".into(), with: BTreeMap::from([("topic".to_string(), Param::Text("taxes".into()))]) };
    let (id, was) = Rules::change(&path, |rules| {
        let was = rules.get(&first).cloned();
        rules.put(changed.clone(), 1_795_100_000).map(|id| (id, was))
    })
    .unwrap()
    .unwrap();
    assert_eq!(id, first, "the same rule, not a second one");
    let read = Rules::load(&path).unwrap();
    assert_eq!(read.rules.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), [first.as_str(), second.as_str()], "in its place");
    assert_eq!(read.get(&first).unwrap().then, changed.then);
    assert_eq!(read.get(&first).unwrap().since, 1_795_100_000, "it acts from the moment it changed");
    assert!(std::fs::read_to_string(&path).unwrap().ends_with(&second_table), "the other rule's table as it was");
    // Undo: the version before, in the same place.
    Rules::change(&path, |rules| rules.put(was.clone().unwrap(), 1_795_200_000)).unwrap().unwrap();
    let read = Rules::load(&path).unwrap();
    assert_eq!(read.get(&first).unwrap().then, before.then);
    assert_eq!(read.rules.len(), 2);
    // A pair phase 1 never ran: its phase said, for older devices.
    let mut call = read.get(&first).unwrap().clone();
    call.when = When { kind: "call".into(), event: "is-missed".into(), join: Join::All, conditions: vec![Condition { field: "card".into(), test: "exists".into(), value: Vec::new(), until: String::new() }] };
    call.then = Then { kind: "none".into(), action: "tell".into(), with: BTreeMap::new() };
    assert_eq!(call.needed(), 2);
    Rules::change(&path, |rules| rules.put(call.clone(), 1_795_300_000)).unwrap().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("needs = 2"), "{text}");
    let read = Rules::load(&path).unwrap();
    assert_eq!(read.get(&first).unwrap().needs, 2);
    assert_eq!(read.get(&first).unwrap().runs(), crate::wiring::declare::available(2), "{:?}", read.get(&first).unwrap().problem());
    // What a Sioul of phase 1 makes of it: a key it does not know, so the rule is kept and never run nor edited.
    let mut older = read.get(&first).unwrap().clone();
    older.needs = crate::wiring::declare::PHASE + 1;
    assert_eq!(older.problem(), Some("rules-problem-newer"), "a later phase's rule is never run here");
    Rules::change(&path, |rules| rules.put(before.clone(), 1_795_400_000)).unwrap().unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("needs = 2"), "back to what phase 1 runs, the key stays: never lowered");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule a later phase wrote (`needs` above this Sioul's phase) is never
/// changed here: `put` refuses it, whatever is sent, and switching it alone
/// writes; a save never lowers `needs`, keeping the higher of what was
/// stored and what this Sioul computes.
#[test]
fn a_later_phase_s_rule_is_never_rewritten_nor_lowered() {
    let dir = scratch("later");
    let path = dir.join(FILE);
    let id = Rules::change(&path, |rules| rules.put(tax_rule(), 1_795_000_000)).unwrap().unwrap();
    // A newer Sioul marks it as of its own phase.
    let newer = crate::wiring::declare::PHASE + 1;
    let text = std::fs::read_to_string(&path).unwrap().replacen(&format!("id = \"{id}\"\n"), &format!("id = \"{id}\"\nneeds = {newer}\n"), 1);
    std::fs::write(&path, &text).unwrap();
    let read = Rules::load(&path).unwrap();
    let later = read.get(&id).unwrap().clone();
    assert_eq!((later.needs, later.problem()), (newer, Some("rules-problem-newer")));
    let mut edited = later.clone();
    edited.then = Then { kind: "none".into(), action: "tell".into(), with: BTreeMap::new() };
    assert_eq!(Rules::change(&path, |rules| rules.put(edited.clone(), 1_795_100_000)).unwrap(), Err("rules-problem-newer".to_string()));
    edited.needs = 0;
    assert_eq!(Rules::change(&path, |rules| rules.put(edited, 1_795_100_000)).unwrap(), Err("rules-problem-newer".to_string()), "whatever the editor sends");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "nothing written");
    // Of this phase: kept at 2 though phase 1 would do.
    let text = text.replace(&format!("needs = {newer}"), "needs = 2");
    std::fs::write(&path, &text).unwrap();
    let two = Rules::load(&path).unwrap().get(&id).unwrap().clone();
    assert_eq!(two.needed(), 1);
    Rules::change(&path, |rules| rules.put(two, 1_795_200_000)).unwrap().unwrap();
    assert_eq!(Rules::load(&path).unwrap().get(&id).unwrap().needs, 2, "never lowered");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule asking what no reader gives yet (« a reply to something you sent ») is kept off and
/// said « coming », never « written by a newer Sioul »: saved again, it keeps a phase this Sioul
/// runs, and a change that takes that condition out is still written, and runs.
#[test]
fn a_rule_asking_what_no_reader_gives_yet_stays_changeable() {
    let dir = scratch("not-read-yet");
    let path = dir.join(FILE);
    let mut reply = tax_rule();
    reply.when.conditions[1].value = vec!["reply".into()];
    let id = Rules::change(&path, |rules| rules.put(reply.clone(), 1_795_000_000)).unwrap().unwrap();
    let kept = Rules::load(&path).unwrap().get(&id).unwrap().clone();
    assert!(crate::wiring::declare::available(kept.needs), "needs {}", kept.needs);
    assert_eq!((kept.on, kept.problem()), (false, Some("rules-problem-coming")));
    // Saved once more (another condition changed): still this Sioul's to change.
    let mut again = kept.clone();
    again.when.conditions[0].value = vec!["other.example".into()];
    Rules::change(&path, |rules| rules.put(again, 1_795_100_000)).unwrap().unwrap();
    let kept = Rules::load(&path).unwrap().get(&id).unwrap().clone();
    assert!(crate::wiring::declare::available(kept.needs), "needs {}", kept.needs);
    assert_eq!(kept.problem(), Some("rules-problem-coming"));
    // The condition taken out: written, and it can run.
    let mut bill = kept.clone();
    bill.when.conditions[1].value = vec!["bill".into()];
    bill.on = true;
    Rules::change(&path, |rules| rules.put(bill, 1_795_200_000)).unwrap().unwrap();
    let kept = Rules::load(&path).unwrap().get(&id).unwrap().clone();
    assert_eq!((kept.on, kept.problem()), (true, None));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Twins: a rule doing exactly what an earlier one does is never run; off,
/// or doing something else, it is no twin; the earliest of a family acts.
#[test]
fn a_twin_is_never_run() {
    let rule = |id: &str, since: i64, on: bool, domain: &str| Rule {
        id: id.into(),
        on,
        since,
        when: When { kind: "message".into(), event: "arrives".into(), conditions: vec![Condition { field: "sender-domain".into(), test: "is".into(), value: vec![domain.into()], until: String::new() }], ..When::default() },
        then: Then { kind: "none".into(), action: "tell".into(), with: Default::default() },
        ..Rule::default()
    };
    let mut list = Rules::default();
    list.rules = vec![rule("b", 5, true, "a.example"), rule("a", 5, true, "a.example"), rule("c", 1, false, "a.example"), rule("d", 9, true, "b.example"), rule("e", 7, true, "a.example")];
    let running: Vec<&str> = list.running().map(|r| r.id.as_str()).collect();
    assert_eq!(running, ["a", "d"], "same moment: the smallest id acts; off is no twin");
    let twins: Vec<(String, String)> = list.twins().into_iter().collect();
    assert_eq!(twins, [("b".to_string(), "a".to_string()), ("e".to_string(), "a".to_string())]);
}

/// A rule an AI agent wrote (`by = "agent"`) runs only within the projects
/// open to agents when the rules run (review of 8 December 2026, B4): held
/// by a condition to an open project, it runs; that project closed since, or
/// no project given at all (a list read from the file alone), it does not;
/// the person's own rule beside it runs either way. Written and read again,
/// it keeps its mark, which this Sioul knows.
#[test]
fn an_agents_rule_runs_only_within_projects_open_to_agents() {
    let dir = scratch("agent");
    let path = dir.join(FILE);
    let held = When { kind: "task".into(), event: "is-made".into(), join: Join::All, conditions: vec![Condition { field: "project".into(), test: "is".into(), value: vec!["housing".into()], until: String::new() }] };
    let tell = Then { kind: "none".into(), action: "tell".into(), with: BTreeMap::from([("level".to_string(), Param::Text("quiet".into()))]) };
    let agents = Rule { on: true, by: BY_AGENT.into(), when: held.clone(), then: tell.clone(), ..Rule::default() };
    let mine = Rule { on: true, when: When { conditions: vec![Condition { field: "title".into(), test: "has-words".into(), value: vec!["rent".into()], until: String::new() }], ..held.clone() }, then: tell.clone(), ..Rule::default() };
    let agent_id = Rules::change(&path, |rules| rules.put(agents, 1)).unwrap().unwrap();
    let mine_id = Rules::change(&path, |rules| rules.put(mine, 1)).unwrap().unwrap();
    let mut rules = Rules::load(&path).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("by = \"agent\""));
    let agents = rules.get(&agent_id).unwrap();
    assert!(agents.by_agent() && agents.unknown.is_empty() && agents.runs(), "{agents:?}");
    let ids = |rules: &Rules| rules.running().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&rules), vec![mine_id.clone()], "read from the file alone: no project open, the agent's rule does not run");
    rules.open_to_agents.insert("housing".into());
    assert_eq!(ids(&rules), vec![agent_id.clone(), mine_id.clone()]);
    rules.open_to_agents.clear();
    rules.open_to_agents.insert("taxes".into());
    assert_eq!(ids(&rules), vec![mine_id], "its project closed since: it stops");
    // Held by "any", or by no project, or doing what changes what reaches the person: never in scope.
    let open = |p: &str| p == "housing";
    let any = Rule { when: When { join: Join::Any, conditions: vec![held.conditions[0].clone(), Condition { field: "title".into(), test: "has-words".into(), value: vec!["rent".into()], until: String::new() }], ..held.clone() }, ..rules.get(&agent_id).unwrap().clone() };
    assert_eq!(any.agent_scope(&open), Err("rules-agent-unheld"));
    let hides = Rule { when: When { kind: "message".into(), event: "arrives".into(), ..held.clone() }, then: Then { kind: "message".into(), action: "mark-read".into(), with: BTreeMap::new() }, ..any.clone() };
    assert_eq!(hides.agent_scope(&open), Err("rules-agent-reach"));
    let elsewhere = Rule { when: held.clone(), then: Then { kind: "message".into(), action: "tie-to-project".into(), with: BTreeMap::from([("project".to_string(), Param::Text("taxes".into()))]) }, ..any };
    assert_eq!(elsewhere.agent_scope(&open), Err("rules-agent-closed"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Decision 6 of 11 December 2026: a rule that only tells may have no
/// condition about a letter, a text or a site ("tell me of every new
/// letter"); mail and calls keep needing one, and so does anything else a
/// rule does to a letter. Such a rule needs phase 9, so that a Sioul of
/// phase 8, which would call it faulty, keeps it byte for byte and never
/// runs it (`rules-problem-newer`).
#[test]
fn a_rule_that_only_tells_of_a_letter_needs_no_condition() {
    use crate::wiring::declare;
    let rule = |kind: &str, event: &str, then: (&str, &str)| Rule {
        on: true,
        when: When { kind: kind.into(), event: event.into(), join: Join::All, conditions: Vec::new() },
        then: Then { kind: then.0.into(), action: then.1.into(), with: BTreeMap::new() },
        ..Rule::default()
    };
    let letter = rule("letter", "scan-arrives", ("none", "tell"));
    assert_eq!(letter.problem(), None);
    assert_eq!(letter.needed(), declare::TELLS_ALONE);
    assert!(declare::available(declare::TELLS_ALONE) && !declare::available(declare::NOT_PLANNED));
    assert_eq!(rule("site", "notifies", ("none", "tell")).problem(), None);
    assert_eq!(rule("message", "arrives", ("none", "tell")).problem(), Some("rules-problem-no-condition"), "new mail has its own notice");
    assert_eq!(rule("call", "is-missed", ("none", "tell")).problem(), Some("rules-problem-no-condition"), "a call's is the phone's");
    assert_eq!(rule("letter", "scan-arrives", ("task", "make")).problem(), Some("rules-problem-no-condition"));
    // Saved: it carries its phase, which a Sioul of phase 8 refuses to run and keeps.
    let dir = scratch("tells-alone");
    let path = dir.join(FILE);
    let id = Rules::change(&path, |rules| rules.put(letter.clone(), 1_795_000_000)).unwrap().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(&format!("needs = {}", declare::TELLS_ALONE)), "{text}");
    assert_eq!(Rules::load(&path).unwrap().get(&id).unwrap().problem(), None);
    // With a condition, it is a rule phase 4 runs, as before.
    let mut with = letter;
    with.when.conditions.push(Condition { field: "type".into(), test: "is".into(), value: vec!["tax-notice".into()], until: String::new() });
    assert!(with.needed() < declare::TELLS_ALONE);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule about a type whose optional feature is off does nothing (the owner's
/// decision 6 of 22 December 2026): as its subject (a movement arrives) or
/// as what it makes (a mail that makes a movement), while Budgets is off; it
/// stays written, and runs again once Budgets is on. The presets the same.
#[test]
fn a_rule_of_a_feature_off_does_nothing_and_stays() {
    // Four rules that run once every feature is on: each "when" and "then" as the catalogue has them.
    let rule = |id: &str, when: (&str, &str), conditions: Vec<Condition>, then: (&str, &str), with: BTreeMap<String, Param>| Rule {
        id: id.into(),
        on: true,
        since: 1,
        when: When { kind: when.0.into(), event: when.1.into(), join: Join::All, conditions },
        then: Then { kind: then.0.into(), action: then.1.into(), with },
        ..Rule::default()
    };
    let from = || vec![Condition { field: "sender-domain".into(), test: "is".into(), value: vec!["shop.example".into()], until: String::new() }];
    let plan = BTreeMap::from([("budget".to_string(), Param::Text("food".into())), ("direction".to_string(), Param::Text("debit".into())), ("amount".to_string(), Param::From { from: "amount".into() })]);
    let mut list = Rules::default();
    list.rules = vec![
        rule("a", ("message", "arrives"), from(), ("none", "tell"), BTreeMap::new()),
        rule("b", ("movement", "appears"), Vec::new(), ("none", "tell"), BTreeMap::new()),
        rule("c", ("message", "arrives"), from(), ("movement", "plan"), plan),
        rule("d", ("paper", "is-made"), Vec::new(), ("none", "tell"), BTreeMap::new()),
    ];
    assert!(list.rules.iter().all(|r| r.problem().is_none()), "{:?}", list.rules.iter().map(|r| (&r.id, r.problem())).collect::<Vec<_>>());
    let off: crate::config::Config = toml::from_str("[features]\nbudgets = false\n").unwrap();
    list.types_off = types_off(&off);
    assert!(list.types_off.contains("movement") && list.types_off.contains("contract") && !list.types_off.contains("paper"), "{:?}", list.types_off);
    let running: Vec<&str> = list.running().map(|r| r.id.as_str()).collect();
    assert_eq!(running, ["a", "d"]);
    assert_eq!(list.rules.len(), 4, "every rule stays written");
    list.types_off = types_off(&crate::config::Config::default());
    assert!(list.types_off.is_empty(), "never set: every feature on");
    assert_eq!(list.running().count(), 4);
    let presets = |config: &crate::config::Config| super::engine::presets_from(config, 0, &super::engine::Moved::default()).into_iter().filter(|r| r.when.kind == "movement" || r.then.kind == "movement").count();
    assert_eq!(presets(&off), 0, "no preset about movements while Budgets is off");
}

/// Review 16 R16-9: a list read for a configuration (`load_for`) leaves out of `running` the rules
/// about a type whose feature is off, as `Engine::of` does.
#[test]
fn a_list_read_for_a_configuration_knows_the_features_off() {
    let off: crate::config::Config = toml::from_str("[features]\nbudgets = false\n").unwrap();
    let path = std::env::temp_dir().join(format!("sioul-rules-load-for-{}.toml", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let rules = Rules::load_for(&path, &off).unwrap();
    assert!(rules.types_off.contains("movement"), "{:?}", rules.types_off);
    assert!(Rules::load_for(&path, &crate::config::Config::default()).unwrap().types_off.is_empty());
}

/// A general model changed from the rule editor's fold or by an agent
/// (`put_model_over`): what is given is set over the stored model, so a
/// field not given (its project, its prefix) is kept, and one given as null
/// is taken out; its estimate and supplies written; a new one made without
/// an id. Refused: a model this Sioul does not know (kept byte for byte), an
/// id no general model has, a model without a name, a value of the wrong
/// kind. The rest of the file stays as it was.
#[test]
fn a_model_saved_from_the_window_keeps_what_the_form_does_not_show() {
    let dir = scratch("model-over");
    let path = dir.join(FILE);
    let text = "# Mine.\nversion = 1\n\n[[model]]\nid = \"nails\"\nname = \"Nails\"\nprefix = \"Nails:\"\nestimate = 45\nproject = \"salon\"\nsupplies = [{ id = \"polish\", quantity = 1 }]\n\n[[model]]\nid = \"newer\"\nname = \"Newer\"\ncolour = \"blue\"\n";
    std::fs::write(&path, text).unwrap();
    let given = |value: serde_json::Value| value.as_object().cloned().unwrap();
    let put = |value: serde_json::Value| Rules::change(&path, |rules| rules.put_model_over(&given(value))).unwrap();
    let nails = || Rules::load(&path).unwrap().models.into_iter().find(|m| m.id == "nails").unwrap();

    assert_eq!(put(serde_json::json!({"id": "nails", "name": "Nails", "estimate": 30, "supplies": [{"id": "polish", "quantity": 2}, {"id": "files", "quantity": 1}]})), Ok("nails".to_string()));
    let changed = nails();
    assert_eq!((changed.project.as_str(), changed.prefix.as_str(), changed.estimate), ("salon", "Nails:", Some(30)), "its project and prefix kept");
    assert_eq!(changed.supplies, vec![crate::supplies::Use::of("polish", crate::supplies::Qty::whole(2)), crate::supplies::Use::of("files", crate::supplies::Qty::whole(1))]);

    assert_eq!(put(serde_json::json!({"id": "nails", "estimate": null})), Ok("nails".to_string()));
    let taken = nails();
    assert_eq!((taken.name.as_str(), taken.estimate, taken.supplies.len()), ("Nails", None, 2), "null takes the estimate out, the rest stays");

    assert_eq!(put(serde_json::json!({"id": "newer", "name": "Changed"})), Err("rules-problem-unknown".to_string()));
    assert_eq!(put(serde_json::json!({"id": "no-such-model", "name": "Visit"})), Err("rules-model-gone".to_string()));
    assert_eq!(put(serde_json::json!({"name": "  "})), Err("rules-model-no-name".to_string()));
    let wrong = put(serde_json::json!({"id": "nails", "estimate": "soon"}));
    assert!(wrong.as_ref().is_err_and(|e| !e.starts_with("rules-")), "{wrong:?}");

    assert_eq!(put(serde_json::json!({"name": "Wax", "estimate": 20, "supplies": [{"id": "wax", "quantity": 1.5}]})), Ok("wax".to_string()));
    let rules = Rules::load(&path).unwrap();
    let wax = rules.models.iter().find(|m| m.id == "wax").unwrap();
    assert_eq!((wax.estimate, wax.supplies[0].quantity), (Some(20), crate::supplies::Qty::of_f64(1.5).unwrap()));
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.starts_with("# Mine.\nversion = 2\n"), "{after}");
    assert!(after.contains("[[model]]\nid = \"newer\"\nname = \"Newer\"\ncolour = \"blue\"\n"), "a newer Sioul's model byte for byte: {after}");
    // Its supplies under it, never under a model written before it in the file.
    assert_eq!(nails().supplies.len(), 2, "{after}");
    assert!(after.contains("quantity = 1.5") && !after.contains("[[model.supplies]]"), "written inline, in its model's table: {after}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A list an older Sioul wrote says format 1: read and run as it is, it says
/// 2 from its next change, and at the engine's settling without one; nothing
/// else of it changes, what a comment says beside the number included.
#[test]
fn a_rules_list_that_says_1_is_read_and_saved_as_2() {
    let dir = scratch("format-1");
    let path = dir.join(FILE);
    Rules::change(&path, |rules| rules.put(tax_rule(), 1_795_000_000)).unwrap().unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    for (says, then) in [("version = 1   # mine", "version = 2   # mine"), ("", "version = 2")] {
        let older = written.replacen("version = 2", says, 1);
        std::fs::write(&path, &older).unwrap();
        let rules = Rules::load(&path).unwrap();
        assert!(!rules.read_only() && rules.running().count() == 1, "read and run as it is");
        // A change saves it with the format said.
        let id = rules.rules[0].id.clone();
        Rules::change(&path, |rules| rules.set_on(&id, false, 1_795_100_000)).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains(then));
        // Without a change, the engine's settling says it, once, and no view is told.
        std::fs::write(&path, &older).unwrap();
        let rules = Rules::load(&path).unwrap();
        let (wrote, said) = crate::changes::heard(|| rules.say_format());
        assert_eq!((wrote, said), (Ok(true), vec![]));
        let now = std::fs::read_to_string(&path).unwrap();
        assert!(now.contains(then), "{now}");
        let without = |text: &str| text.lines().filter(|l| !l.starts_with("version") && !l.trim().is_empty()).map(str::to_string).collect::<Vec<_>>();
        assert_eq!(without(&now), without(&older), "nothing else of it changed");
        assert_eq!(rules.say_format(), Ok(false), "said already, by whoever wrote it meanwhile");
        assert_eq!(Rules::load(&path).unwrap().say_format(), Ok(false));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_device_without_a_rules_list_writes_none() {
    let dir = scratch("format-none");
    let path = dir.join(FILE);
    assert_eq!(Rules::load(&path).unwrap().say_format(), Ok(false));
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// On a sealed profile Sioul's own rules act without a list, and an older
/// Sioul there reads their record as empty: a list with no rule says the
/// format, once, so that it runs none of them a second time.
#[test]
fn a_sealed_profile_without_a_rules_list_says_the_format() {
    use crate::sealed::{Folders, Options, RootKey, Store, files};
    let dir = scratch("format-none-sealed");
    let store = std::sync::Arc::new(Store::create(&Folders::under(&dir), &RootKey::test(), Options::default()).unwrap());
    let mounted = files::mount(store);
    let path = dir.join("data").join(FILE);
    let rules = Rules::load(&path).unwrap();
    let (wrote, said) = crate::changes::heard(|| rules.say_format());
    assert_eq!((wrote, said), (Ok(true), vec![]));
    let text = files::read_to_string(&path).unwrap();
    let written: Vec<&str> = text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()).collect();
    assert_eq!(written, ["version = 2"], "{text}");
    assert_eq!(rules.say_format(), Ok(false), "said already");
    let read = Rules::load(&path).unwrap();
    assert!(read.rules.is_empty() && !read.read_only());
    assert_eq!(read.say_format(), Ok(false));
    drop(mounted);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The guard an older Sioul has against this one's list, this one has against
/// the next's: shown, nothing of it run, nothing written.
#[test]
fn a_list_that_says_3_is_read_only() {
    let dir = scratch("format-3");
    let path = dir.join(FILE);
    Rules::change(&path, |rules| rules.put(tax_rule(), 1_795_000_000)).unwrap().unwrap();
    let newer = std::fs::read_to_string(&path).unwrap().replacen("version = 2", "version = 3", 1);
    std::fs::write(&path, &newer).unwrap();
    let rules = Rules::load(&path).unwrap();
    assert!(rules.read_only() && rules.rules.len() == 1 && rules.running().next().is_none());
    assert_eq!(rules.say_format(), Ok(false));
    assert_eq!(Rules::change(&path, |rules| rules.rules.clear()), Err("rules-newer-format".to_string()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
    let _ = std::fs::remove_dir_all(&dir);
}
