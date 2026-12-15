// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Faces: places outside the Rules page that show and change some of the
//! rules in their own form (docs/rules.md, "Faces"; the design of 11 December
//! 2026, §1). A face is a query over the one list of rules, never a store of
//! its own: what it shows is the rules, and what it writes is an ordinary
//! rule the Rules page shows at once.
//!
//! A project's mail card is the first: its query is every rule "a message
//! arrives → tie it to this project"; its form, one block per rule, the five
//! lists a project's route had (words of the subject, the sender's domain, the
//! sender's address, words of the text, words of an attachment's name), every
//! list that is filled holding, any of its values enough. A rule of the query
//! that the form cannot say (a weekday, "one of these conditions", another
//! field, a parameter more, one a newer Sioul wrote) is listed apart, by its
//! id, for its sentence and "Edit in Rules": never hidden, never rewritten.
//! A change keeps the rule's id, its switch, where it came from and what it
//! was made from; only its conditions change.
//!
//! A budget's mail card is the second (phase 10): every rule "a message
//! arrives → plan a movement in this budget", the budgets' mail rules folded
//! into the list (`migrate::fold_mail_rules`). Its rules carry more than the
//! budget (their way, amount, label, preset, whether they propose), kept as
//! they are; a new one proposes money out, of the message's amount. Its
//! way, money out or money in, is switched on the card too (`settable`,
//! `write_with`); the rest is changed on the Rules page.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::declare;
use super::store::{Condition, Join, Param, Rule, Rules, Then, When};

/// The lists a block shows, in their order on the card: each a condition's
/// field and test, as a route's rule reads them (`readers::when_of`).
pub const LISTS: [(&str, &str); 5] = [("subject", "has-words"), ("sender-domain", "is"), ("sender", "is"), ("text", "has-words-first"), ("attachment", "contains")];

/// What a face is about: the rules where a message arrives and whose action,
/// with its one parameter, is the face's own.
#[derive(Debug, Clone, Copy)]
pub struct Face<'a> {
    /// The action's type and id ("message", "tie-to-project").
    pub kind: &'a str,
    pub action: &'a str,
    /// Its one parameter and the value that makes a rule this face's ("project", "taxes").
    pub param: &'a str,
    pub value: &'a str,
    /// The other parameters a rule of its form may carry, kept as they are.
    pub extra: &'a [&'a str],
    /// What a new rule of the face carries besides its one parameter.
    pub start: fn() -> BTreeMap<String, Param>,
}

/// Nothing besides the face's parameter.
fn nothing() -> BTreeMap<String, Param> {
    BTreeMap::new()
}

/// A budget's new mail rule: money out, of the amount the message states, proposed.
fn proposed_out() -> BTreeMap<String, Param> {
    BTreeMap::from([("direction".to_string(), Param::Text("debit".into())), ("amount".to_string(), Param::From { from: "amount".into() }), ("propose".to_string(), Param::Flag(true))])
}

impl<'a> Face<'a> {
    /// A project's mail card: what ties a message to this project.
    pub fn project(id: &'a str) -> Face<'a> {
        Face { kind: "message", action: "tie-to-project", param: "project", value: id, extra: &[], start: nothing }
    }

    /// A budget's mail card: what proposes, or plans, a line in this budget.
    pub fn budget(id: &'a str) -> Face<'a> {
        Face { kind: "movement", action: "plan", param: "budget", value: id, extra: &["direction", "amount", "label", "preset", "propose"], start: proposed_out }
    }

    /// Whether a rule is in this face's query: a message arrives, and it does
    /// the face's action for the face's value. In its form or not.
    pub fn holds(&self, rule: &Rule) -> bool {
        rule.when.kind == "message" && rule.when.event == "arrives" && rule.then.kind == self.kind && rule.then.action == self.action && rule.then.with.get(self.param).and_then(Param::text).as_deref() == Some(self.value)
    }

    /// The values a block's parameter `key` may be given on the card
    /// (`write_with`), besides its lists: a budget's way (money out, money
    /// in); none for any other parameter or face.
    pub fn settable(&self, key: &str) -> &'static [declare::Choice] {
        match (self.kind, self.action, key) {
            ("movement", "plan", "direction") => declare::PLAN_DIRECTIONS,
            _ => &[],
        }
    }

    /// What a rule made here does.
    fn then(&self) -> Then {
        let mut with = (self.start)();
        with.insert(self.param.to_string(), Param::Text(self.value.to_string()));
        Then { kind: self.kind.into(), action: self.action.into(), with }
    }
}

/// One rule in the face's form: its id, its switch, and its lists by field
/// ("subject": ["avis d'imposition"]); a list not in it is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    pub on: bool,
    pub lists: BTreeMap<String, Vec<String>>,
}

/// What a face shows: the blocks, in the list's order, and the ids of the
/// rules of its query its form cannot say, shown as their sentences.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub blocks: Vec<Block>,
    pub others: Vec<String>,
}

/// A rule of the query as a block, when the form can say all of it: nothing
/// this Sioul does not know or cannot run, the one parameter, every
/// condition holding, each one of the five lists at most once, none empty.
pub fn block_of(face: &Face, rule: &Rule) -> Option<Block> {
    if !face.holds(rule) || !rule.unknown.is_empty() || !declare::available(rule.needs) || !rule.then.with.keys().all(|k| k == face.param || face.extra.contains(&k.as_str())) {
        return None;
    }
    if rule.when.conditions.is_empty() || (rule.when.join != Join::All && rule.when.conditions.len() > 1) {
        return None;
    }
    let mut lists = BTreeMap::new();
    for condition in &rule.when.conditions {
        let values: Vec<String> = condition.value.iter().map(|v| v.trim().to_string()).collect();
        let known = LISTS.contains(&(condition.field.as_str(), condition.test.as_str()));
        if !known || !condition.until.is_empty() || values.is_empty() || values.iter().any(String::is_empty) || lists.contains_key(&condition.field) {
            return None;
        }
        lists.insert(condition.field.clone(), values);
    }
    Some(Block { id: rule.id.clone(), on: rule.on, lists })
}

/// What the face shows of the list.
pub fn read(face: &Face, rules: &Rules) -> Shown {
    let mut shown = Shown::default();
    for rule in rules.rules.iter().filter(|r| face.holds(r)) {
        match block_of(face, rule) {
            Some(block) => shown.blocks.push(block),
            None => shown.others.push(rule.id.clone()),
        }
    }
    shown
}

/// A block's lists as conditions, in the card's order: each list's values
/// trimmed, once each, an empty one left out; a field not among the five
/// ignored.
pub fn conditions(lists: &BTreeMap<String, Vec<String>>) -> Vec<Condition> {
    LISTS
        .iter()
        .filter_map(|&(field, test)| {
            let mut values: Vec<String> = Vec::new();
            for v in lists.get(field).into_iter().flatten().map(|v| v.trim().to_string()) {
                if !v.is_empty() && !values.iter().any(|w| w.eq_ignore_ascii_case(&v)) {
                    values.push(v);
                }
            }
            (!values.is_empty()).then(|| Condition { field: field.into(), test: test.into(), value: values, until: String::new() })
        })
        .collect()
}

/// The one write a face makes, inside `Rules::change`: a block's lists
/// given to its rule (`id`), or a new block's rule made at its first value
/// (`id` empty). The rule keeps its id, its switch, its origin and what it
/// was made from; only its conditions change, all of them holding. A block
/// emptied takes its rule away. Refused for a rule gone meanwhile, or one
/// the form cannot say (changed on the Rules page since): the card reads
/// the list again. Some(id) of the rule written; None when none is left.
pub fn write(rules: &mut Rules, face: &Face, id: &str, lists: &BTreeMap<String, Vec<String>>, now: i64) -> Result<Option<String>, String> {
    write_with(rules, face, id, lists, &[], now)
}

/// `write`, with parameters the card sets besides the lists (`set`: a
/// budget's way, "direction" = "debit" or "credit"), each one the face
/// lets the card set (`Face::settable`) and to one of its values, else
/// refused ("rules-face-not-settable") and nothing written. A new block's
/// rule takes them instead of what a new one starts with; a block's rule
/// keeps every other parameter as it was.
pub fn write_with(rules: &mut Rules, face: &Face, id: &str, lists: &BTreeMap<String, Vec<String>>, set: &[(&str, &str)], now: i64) -> Result<Option<String>, String> {
    if set.iter().any(|(key, value)| !face.settable(key).iter().any(|c| c.id == *value && declare::available(c.phase))) {
        return Err("rules-face-not-settable".to_string());
    }
    let given = |then: &mut Then| {
        for (key, value) in set {
            then.with.insert((*key).to_string(), Param::Text((*value).to_string()));
        }
    };
    let conditions = conditions(lists);
    if id.is_empty() {
        if conditions.is_empty() {
            return Ok(None);
        }
        let mut then = face.then();
        given(&mut then);
        let rule = Rule { on: true, when: When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions }, then, ..Rule::default() };
        return rules.put(rule, now).map(Some);
    }
    let Some(mut rule) = rules.get(id).cloned() else {
        return Err("rules-face-gone".to_string());
    };
    if block_of(face, &rule).is_none() {
        return Err("rules-face-out-of-shape".to_string());
    }
    if conditions.is_empty() {
        rules.remove(id);
        return Ok(None);
    }
    rule.when.join = Join::All;
    rule.when.conditions = conditions;
    given(&mut rule.then);
    rules.put(rule, now).map(Some)
}

#[cfg(test)]
#[path = "faces_tests.rs"]
mod tests;
