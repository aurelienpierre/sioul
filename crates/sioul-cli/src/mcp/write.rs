// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tools that write, on this computer only: a task added or marked
//! done, an event added, a note written, a draft saved, two things tied.
//! Nothing is sent from here. A task or an event changed goes to its server
//! with the next sync, as what you change in the window does; a draft waits
//! in Drafts until you read and send it. Nothing is deleted or overwritten
//! here; an event's or a task's changes and deletions are `items`'.
//!
//! What an agent writes may come from mail it read, so it is checked as
//! mail is: a title, a place, a subject on one line; an address one address;
//! a tie to Sioul's own things or a web page only; a note inside the notes.
//!
//! Nothing is written into a project closed to agents, nor outside projects
//! while those are closed (`access`); a thing kept from agents is not tied to,
//! nor answered: each refusal says so plainly.

#[allow(unused_imports)]
use crate::files::Probe as _;
use super::access;
use super::read::{self, Desk};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::civil::{Date, DateTime};
use serde_json::json;
use sioul_core::agenda::{self, EventEdit};
use sioul_core::agentwrites::FileChange;
use sioul_core::compose::{self, Draft, DraftKind};
use sioul_core::config::Account;
use sioul_core::consent::Consent;
use sioul_core::links::{self, Kind, LocalLinks, Loaded, World};
use sioul_core::porch::Lane;
use sioul_core::tasks::{self, ContactRef, Link, Status, TaskEdit};
use sioul_core::vdir::{self, Collection};
use sioul_core::{notes, taskview};
use std::path::{Path, PathBuf};

/// The JSON shape of one automation rule, made for MCP, matched against
/// Sioul's declared types rather than handed to the TOML store unchecked.
pub(super) fn one_rule_shape(value: &serde_json::Value) -> Result<sioul_core::wiring::store::Rule, String> {
    let object = value.as_object().ok_or_else(|| "rule is one JSON object.".to_string())?;
    for key in object.keys() {
        if !["on", "when", "then"].contains(&key.as_str()) {
            return Err(format!("rule takes no field “{key}”; it takes on, when and then."));
        }
    }
    let when = object.get("when").ok_or_else(|| "rule needs “when”.".to_string())?.as_object()
        .ok_or_else(|| "rule “when” is one JSON object.".to_string())?;
    for key in when.keys() {
        if !["type", "event", "match", "if"].contains(&key.as_str()) {
            return Err(format!("rule “when” takes no field “{key}”."));
        }
    }
    let then = object.get("then").ok_or_else(|| "rule needs “then”.".to_string())?.as_object()
        .ok_or_else(|| "rule “then” is one JSON object.".to_string())?;
    for key in then.keys() {
        if !["type", "action", "with"].contains(&key.as_str()) {
            return Err(format!("rule “then” takes no field “{key}”."));
        }
    }
    if let Some(conditions) = when.get("if").and_then(serde_json::Value::as_array) {
        for condition in conditions {
            let Some(condition) = condition.as_object() else { return Err("Each rule condition is one JSON object.".into()) };
            for key in condition.keys() {
                if !["field", "test", "value", "until"].contains(&key.as_str()) {
                    return Err(format!("A rule condition takes no field “{key}”."));
                }
            }
        }
    }
    serde_json::from_value(value.clone()).map_err(|e| format!("The rule is not valid: {e}"))
}

/// Add, edit or turn off one rule an agent wrote (review of 8 December
/// 2026, B4, B5, B7). What an agent writes is saved off and marked as an
/// agent's (`Rule::by`): the person turns it on in the Rules page, after its
/// preview, and at every run it reaches only what is open to agents then
/// (`Rule::agent_scope`). An agent never turns a rule on, and never edits
/// nor turns off a rule the person wrote; a rule kept from agents
/// (`access::rule_open`) is answered as one that does not exist. Each change
/// is said in the window with Undo.
pub(super) fn edit_rule(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::wiring::store::{self, Rules};

    let action = args.needed("action")?;
    if !matches!(action.as_str(), "add" | "edit" | "set_on" | "set_stays" | "model") {
        return Err("action is add, edit, set_on, set_stays or model.".into());
    }
    let now = jiff::Timestamp::now().as_second();
    let path = store::path();
    let projects = s.config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok());
    let mut consent = Consent::new(&projects.as_ref().map(|p| p.projects.clone()).unwrap_or_default(), s.config.mcp.outside_projects());
    // The rules about texts follow the texts' switch, as the texts do (review of rules-3-4, B4).
    consent.follow(&sioul_core::agents::Access::of(&s.config));
    // A rule naming a budget is kept as that budget is, its links to projects counted.
    access::tie_budgets(s, &mut consent);
    let existing = Rules::load(&path).map_err(|e| format!("The rules cannot be read: {e}"))?;
    // A stored rule an agent may reach; one kept from it, or unknown here, answers as none.
    let stored = |id: &str| existing.get(id).filter(|rule| access::rule_open(rule, &consent)).cloned().ok_or_else(|| format!("Sioul has no rule “{}”.", one_line(id)));
    let names = sioul_core::wiring::words::Names::load(&s.config, projects.as_ref(), &existing);

    if action == "set_stays" {
        return budget_mail_stays(s, args, &consent);
    }
    if action == "model" {
        return model_put(s, args, &consent, &existing);
    }

    if action == "set_on" {
        let id = args.needed("id")?;
        let on = args.raw("on").ok_or_else(|| "set_on needs “on”: true or false.".to_string())
            .and_then(|value| value.as_bool().ok_or_else(|| "“on” is true or false.".to_string()))?;
        if let Some(preset) = id.strip_prefix("preset:") {
            return preset_set_on(s, &consent, preset, on);
        }
        let rule = stored(&id)?;
        if on {
            // A special permission of the person's (rule 4 of 15 December 2026): "Turn rules on", and
            // "Turn automatic replies on" for a rule that replies to mail by itself.
            if let Some(why) = turning_on_refusal(&sioul_core::agents::Access::of(&s.config), &rule.then) {
                return Err(why);
            }
            if rule.on {
                return Ok(Answer { text: format!("Rule {id} is already on."), data: json!({"id": id, "on": true, "changed": false}) });
            }
            let before = crate::files::read_to_string(&path).ok();
            let turned = Rules::change(&path, |rules| rules.set_on(&id, true, now)).map_err(rule_refusal)?;
            if !turned {
                return Err(format!("Rule {id} cannot be turned on as it is: the Rules page says what it still needs."));
            }
            let line = s.say("agent-rule-on", &[("rule", sioul_core::wiring::words::sentence(&rule, &names, &s.tr))]);
            super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
            return Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({"id": id, "on": true, "changed": true}) });
        }
        if !rule.by_agent() {
            return Err(format!("Rule {id} is the person's own: an agent does not turn it off. Tell the person, who can in Sioul's Rules page."));
        }
        if !rule.on {
            return Ok(Answer { text: format!("Rule {id} is already off."), data: json!({"id": id, "on": false, "changed": false}) });
        }
        let before = crate::files::read_to_string(&path).ok();
        Rules::change(&path, |rules| rules.set_on(&id, false, now)).map_err(rule_refusal)?;
        let line = s.say("agent-rule-off", &[("rule", sioul_core::wiring::words::sentence(&rule, &names, &s.tr))]);
        super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
        return Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({"id": id, "on": false, "changed": true}) });
    }

    let value = args.raw("rule").ok_or_else(|| "add or edit needs “rule”, a JSON rule object.".to_string())?;
    if value.get("on").and_then(serde_json::Value::as_bool) == Some(true) {
        return Err("An agent saves a rule off: the person turns it on in Sioul's Rules page, after its preview. Send the rule without “on”.".into());
    }
    let mut rule = one_rule_shape(value)?;
    rule.on = false;
    rule.by = store::BY_AGENT.to_string();
    if action == "edit" {
        let id = args.needed("id")?;
        let old = stored(&id)?;
        if !old.by_agent() {
            return Err(format!("Rule {id} is the person's own: an agent does not change it. Add a rule of your own, or tell the person."));
        }
        rule.id = id;
        rule.preset = old.preset;
        rule.origin = old.origin;
        rule.needs = old.needs;
    } else {
        rule.id.clear();
    }
    // What it may reach: projects open to agents alone, held by a condition, nothing that changes what reaches the person.
    if let Some(closed) = access::rule_projects(&rule).iter().find(|p| consent.knows(p) && !consent.is_open(p)) {
        return Err(access::closed_project(closed));
    }
    rule.agent_scope(&|p: &str| consent.is_open(p)).map_err(|why| s.tr.text(why, None))?;

    let before = crate::files::read_to_string(&path).ok();
    let id = Rules::change(&path, |rules| rules.put(rule, now)).map_err(rule_refusal)?.map_err(rule_refusal)?;
    let rules = Rules::load(&path).map_err(|e| format!("The rule was written but cannot be read: {e}"))?;
    let saved = rules.get(&id).ok_or_else(|| "The rule was written but Sioul could not read it back.".to_string())?;
    let line = s.say(if action == "add" { "agent-rule-added" } else { "agent-rule-changed" }, &[("rule", sioul_core::wiring::words::sentence(saved, &names, &s.tr))]);
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
    Ok(Answer {
        text: format!("{} rule {id}; it is off until the person turns it on in Sioul's Rules page. {line}{}", if action == "add" { "Added" } else { "Updated" }, saved.problem().map(|p| format!(" It cannot run yet: {}.", s.tr.text(p, None))).unwrap_or_default()),
        data: json!({"id": id, "on": false, "runs": false, "by": store::BY_AGENT, "changed": true}),
    })
}

/// The fields of a general model of task an agent gives (`edit_rule`'s `model`).
const MODEL_FIELDS: &[&str] = &["id", "name", "prefix", "list", "business_days", "estimate", "supplies", "project"];

/// A general model of task, kept with the rules, added or changed as the rule
/// editor's fold does it (`Rules::put_model_over`): `model` holds its fields;
/// with an id (`id`, or `model.id`), one of list_rules' general models, what is
/// given set over it (a field left out keeps its value, null takes it out);
/// without, a new one, which needs its name. A project's own model is changed
/// with update_project's `models`. The project its tasks go in, given or kept,
/// must be open to agents, and with none, things outside projects must be; a
/// model whose project is kept from agents answers as one that does not exist,
/// as list_rules leaves it out. Said in the window with Undo.
fn model_put(s: &Session, args: &Args, consent: &Consent, existing: &sioul_core::wiring::store::Rules) -> Result<Answer, String> {
    use sioul_core::wiring::store::{self, Rules};
    let mut given = args.raw("model").and_then(serde_json::Value::as_object).cloned().ok_or_else(|| "edit_rule's model needs “model”, one JSON object of the model's fields (id, name, prefix, list, business_days, estimate, supplies, project).".to_string())?;
    if let Some(key) = given.keys().find(|k| !MODEL_FIELDS.contains(&k.as_str())) {
        return Err(format!("A model takes no field “{}”; it takes {}.", one_line(key), MODEL_FIELDS.join(", ")));
    }
    if let Some(id) = args.text("id")?.map(|id| id.trim().to_string()).filter(|id| !id.is_empty()) {
        match given.get("id").and_then(serde_json::Value::as_str).map(str::trim) {
            Some(inner) if !inner.is_empty() && inner != id => return Err("Give the model's id once: in “id” or in “model”, not two different ones.".into()),
            _ => {
                given.insert("id".to_string(), serde_json::Value::String(id));
            }
        }
    }
    let id = given.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_string();
    let none = || format!("Sioul has no general model “{}”: list_rules gives them.", one_line(&id));
    if id.contains('/') {
        return Err(format!("“{}” is a project's own model: it is changed in its project, with update_project's models.", one_line(&id)));
    }
    let stored = existing.models.iter().find(|m| !id.is_empty() && m.id == id);
    if !id.is_empty() && stored.is_none() {
        return Err(none());
    }
    // A model whose project is kept from agents is never listed: answered as none.
    let kept = stored.map(|m| m.project.clone()).unwrap_or_default();
    if !kept.is_empty() && consent.knows(&kept) && !consent.is_open(&kept) {
        return Err(none());
    }
    let project = match given.get("project") {
        None => kept,
        Some(serde_json::Value::Null) => String::new(),
        Some(serde_json::Value::String(p)) => p.trim().to_string(),
        Some(_) => return Err("A model's “project” is a project's id, as list_projects gives it, or null for none.".into()),
    };
    may_write(consent, &[project].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>())?;

    let path = store::path();
    let before = crate::files::read_to_string(&path).ok();
    let saved = Rules::change(&path, |rules| rules.put_model_over(&given)).map_err(rule_refusal)?.map_err(|e| match e.as_str() {
        "rules-model-gone" => none(),
        "rules-model-no-name" => "A new model needs its name (“name”).".to_string(),
        "rules-problem-unknown" => "A newer Sioul wrote that model: it is kept as it is here, and changed on the devices that know it.".to_string(),
        other => format!("The model was not changed: {other}"),
    })?;
    let rules = Rules::load(&path).map_err(|e| format!("The model was written but the rules cannot be read: {e}"))?;
    let model = rules.models.iter().find(|m| m.id == saved).ok_or_else(|| "The model was written but Sioul could not read it back.".to_string())?;
    let line = s.say(if id.is_empty() { "agent-model-added" } else { "agent-model-changed" }, &[("model", one_line(&model.name))]);
    super::items::say_in_window(line.clone(), vec![FileChange::of(&path, before)]);
    Ok(Answer {
        text: format!("{} model {saved}. {line} Sioul's window says so, with Undo.", if id.is_empty() { "Added" } else { "Updated" }),
        data: json!({
            "id": saved,
            "changed": true,
            "model": {
                "id": model.id,
                "name": model.name,
                "prefix": model.prefix,
                "list": model.list,
                "business_days": model.business_days,
                "estimate": model.estimate,
                "supplies": model.supplies,
                "project": model.project,
            },
        }),
    })
}

/// A budget's mail rules still in the budgets' file (`list_rules`'s
/// `in_budgets_file`), one table (`id`, as `list_rules` gives it) or a whole
/// budget's (`budget`), kept there (`stays` true: never made rules by
/// themselves) or let go (false: the next fetch of mail makes them rules,
/// once every device runs the rules' phase 10), as the budget's card does
/// (`budget::MailRule::stays`). Nothing a rule does changes: each proposes
/// its line as before. Said in Sioul's window with Undo, which puts the
/// file back while it is as written. A budget kept from agents answers as
/// one with no mail rule in the file, a table of it as a rule that does
/// not exist.
fn budget_mail_stays(s: &Session, args: &Args, consent: &Consent) -> Result<Answer, String> {
    use sioul_core::budget;
    let table = args.text("id")?.map(|id| id.trim().trim_start_matches("read:").to_string()).filter(|id| !id.is_empty());
    let name = args.text("budget")?.map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
    if table.is_none() == name.is_none() {
        return Err("set_stays needs “budget” (all its mail rules in the budgets' file) or “id” (one of them, as list_rules gives it), not both.".into());
    }
    let stays = args.raw("stays").and_then(serde_json::Value::as_bool).ok_or_else(|| "set_stays needs “stays”: true to keep them in the budgets' file, false to let them become rules.".to_string())?;
    let none = || match (&table, &name) {
        (Some(id), _) => format!("Sioul has no rule “read:{}”.", one_line(id)),
        (None, name) => format!("The budget “{}” has no mail rule in the budgets' file.", one_line(name.as_deref().unwrap_or_default())),
    };
    let root = s.config.records_root().ok_or_else(none)?;
    let path = root.join(budget::LEDGER);
    let ledger = budget::Ledger::load(&root).map_err(|e| format!("The budgets cannot be read: {e}"))?;
    let read: Vec<_> = sioul_core::wiring::readers::of_mail_rules(&ledger)
        .into_iter()
        .filter(|r| match (&table, &name) {
            (Some(id), _) => r.rule.id.trim_start_matches("read:") == id.as_str(),
            (None, name) => name.as_deref() == Some(r.source.budget.as_str()),
        })
        .collect();
    // Each one kept from agents as its budget is (`Consent::budget_open`, through `rule_open`).
    if read.is_empty() || !read.iter().all(|r| access::rule_open(&r.rule, consent)) {
        return Err(none());
    }
    let budget_id = read[0].source.budget.clone();
    let title = ledger.budgets.iter().find(|b| b.id == budget_id).map_or_else(|| budget_id.clone(), |b| b.title.clone());
    let before = crate::files::read_to_string(&path).ok();
    let origins: Vec<String> = read.iter().map(|r| r.rule.id.trim_start_matches("read:").to_string()).collect();
    let changed = budget::set_mail_rules_stay(&path, &origins, stays)?;
    if changed.is_empty() {
        let already = if stays { "kept in the budgets' file already" } else { "not kept there: they become rules at a fetch once every device runs phase 10" };
        return Ok(Answer { text: format!("The mail rules asked for, of the budget “{}”, are {already}.", one_line(&title)), data: json!({"budget": budget_id, "stays": stays, "changed": 0}) });
    }
    let word = match (table.is_some(), stays) {
        (true, true) => "agent-budget-mail-rule-kept",
        (true, false) => "agent-budget-mail-rule-let-go",
        (false, true) => "agent-budget-mail-kept",
        (false, false) => "agent-budget-mail-let-go",
    };
    let line = s.say(word, &[("budget", one_line(&title))]);
    super::items::say_in_window(line.clone(), vec![FileChange::of(&path, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({"budget": budget_id, "stays": stays, "changed": changed.len(), "origins": changed}) })
}

/// What an agent is told while "Turn rules on" is closed.
const RULES_ON_CLOSED: &str = "Turning a rule on is a special permission the person has not given (Settings ▸ AI agents, “Turn rules on”): the person turns it on in Sioul's Rules page, or opens that permission. Nothing was changed.";

/// What an agent is told while "Turn automatic replies on" is closed.
const AUTOREPLIES_CLOSED: &str = "This rule replies to mail by itself, to other people: turning it on is a special permission the person has not given (Settings ▸ AI agents, “Turn automatic replies on”). Nothing was changed.";

/// Whether a rule's action answers mail by itself (the automatic reply).
fn replies_by_itself(then: &sioul_core::wiring::store::Then) -> bool {
    (then.kind.as_str(), then.action.as_str()) == ("message", "auto-reply")
}

/// Why an agent may not turn a rule on, by the person's special permissions
/// (the owner's rule 4 of 15 December 2026): "Turn rules on" closed, or a
/// rule that replies to mail by itself while "Turn automatic replies on" is
/// closed; none when it may.
pub(super) fn turning_on_refusal(access: &sioul_core::agents::Access, then: &sioul_core::wiring::store::Then) -> Option<String> {
    use sioul_core::agents::Protection;
    if !access.opens(Protection::RulesOn) {
        return Some(RULES_ON_CLOSED.to_string());
    }
    if replies_by_itself(then) && !access.opens(Protection::Autoreplies) {
        return Some(AUTOREPLIES_CLOSED.to_string());
    }
    None
}

/// Why an agent may not change what a rule that replies to mail by itself
/// says (a preset's `params`, written in `[presets.<id>.params]` and merged
/// into its action by `engine::preset_with_params`): the person's same
/// special permission as turning it on, "Turn automatic replies on" (a
/// hardening of 27 December 2026: its words go to other people by
/// themselves). None for any other rule.
pub(super) fn reply_words_refusal(access: &sioul_core::agents::Access, then: &sioul_core::wiring::store::Then) -> Option<String> {
    (replies_by_itself(then) && !access.opens(sioul_core::agents::Protection::Autoreplies)).then(|| AUTOREPLY_WORDS_CLOSED.to_string())
}

const AUTOREPLY_WORDS_CLOSED: &str = "This rule replies to mail by itself, to other people: what it says changes only with the person's special permission, as turning it on (Settings ▸ AI agents, “Turn automatic replies on”). Nothing was changed.";

/// Why an agent may not turn a preset of Sioul's own on (`on`) or off, in a
/// sentence; none when it may. Only a preset the rules' engine runs, whose
/// switch is its own (`[presets.<id>]`); one its module keeps has that
/// module's setting for a switch, the person's. On, only with the person's
/// special permissions (`turning_on_refusal`): an automatic reply needs
/// "Turn automatic replies on" too.
pub(super) fn preset_switch_refusal(preset: &sioul_core::wiring::declare::Preset, on: bool, access: &sioul_core::agents::Access) -> Option<String> {
    if preset.runs != "engine" {
        return Some(format!("preset:{} is kept by its own module: its switch is a setting of the person's, in Sioul's Rules page.", preset.id));
    }
    if on {
        return turning_on_refusal(access, &preset.rule.then);
    }
    None
}

/// A preset of Sioul's own turned on or off by an agent, when the person
/// asks: one open to agents as a rule naming no project is
/// (`access::rule_open`), within `preset_switch_refusal`; written as the
/// Rules page's switch writes it (`[presets.<id>]`, the moment it is turned
/// on again with it), said in the window with Undo. One kept from agents
/// answers as a rule that does not exist.
fn preset_set_on(s: &Session, consent: &Consent, id: &str, on: bool) -> Result<Answer, String> {
    use sioul_core::wiring::{call, declare, engine};
    let address = format!("preset:{id}");
    let missing = || format!("Sioul has no rule “{}”.", one_line(&address));
    let preset = declare::presets().into_iter().find(|p| p.id == id && !call::NOT_DRAWN.contains(&p.id)).ok_or_else(missing)?;
    if !access::rule_open(&engine::preset_with_params(&s.config, &preset), consent) {
        return Err(missing());
    }
    if let Some(why) = preset_switch_refusal(&preset, on, &sioul_core::agents::Access::of(&s.config)) {
        return Err(why);
    }
    if call::preset_on(&s.config, id) == on {
        return Ok(Answer { text: format!("{address} is already {}.", if on { "on" } else { "off" }), data: json!({"id": address, "on": on, "changed": false}) });
    }
    let before = crate::files::read_to_string(&s.config_path).ok();
    match declare::old_switch(id) {
        // A preset whose switch is a setting of its own (public services' hours, do-not-disturb's
        // reasons): that setting, its one truth, as the Rules page writes it.
        Some(key) => {
            sioul_core::config::set_value(&s.config_path, key, &sioul_core::config::SettingValue::Bool(on))?;
            // An "off" of the preset's own, which would keep it off whatever the switch says.
            let mut set = call::preset_settings(&s.config, id);
            if on && set.on == Some(false) {
                set.on = None;
                sioul_core::config::set_preset(&s.config_path, id, &set)?;
            }
        }
        None => {
            let mut set = call::preset_settings(&s.config, id);
            // Turned on again: from now on every device, as the settings travel (`engine::turned_on`).
            if on {
                set.since = Some(jiff::Timestamp::now().as_second());
            }
            set.on = Some(on);
            if set.ways.as_ref().is_some_and(Vec::is_empty) {
                set.ways = None;
            }
            sioul_core::config::set_preset(&s.config_path, id, &set)?;
        }
    }
    sioul_core::changes::said(sioul_core::changes::Kind::Rules);
    let sentence = s.tr.own(&format!("rule-preset-{id}")).unwrap_or_else(|| address.clone());
    let line = s.say(if on { "agent-preset-on" } else { "agent-preset-off" }, &[("sentence", sentence)]);
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&s.config_path, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({"id": address, "on": on, "changed": true}) })
}

/// A refusal of the rules' store, in a sentence.
fn rule_refusal(e: String) -> String {
    match e.as_str() {
        "rules-newer-format" => "The rules file is from a newer Sioul and is read-only here.".to_string(),
        "rules-problem-reserved" => "That rule id is reserved for Sioul's own readers or presets.".to_string(),
        "rules-problem-unknown" => "That rule names a type, event, field, test, action or parameter this Sioul does not know.".to_string(),
        "rules-problem-newer" => "That rule belongs to a newer Sioul phase and cannot be changed here.".to_string(),
        other => format!("The rule was not changed: {other}"),
    }
}

/// Read or change the settings of config.toml, every key typed by Sioul's
/// catalogue, the person's switches for agents read only (`sections`, step 6
/// of the plan of 12 December 2026: the allow-list of twelve keys before it
/// is gone).
pub(super) fn edit_config(s: &Session, args: &Args) -> Result<Answer, String> {
    super::sections::edit_config(s, args)
}

/// One setting written, and said in the window with Undo (B3): the file as
/// it was before and after, which the window's Undo puts back while it is
/// still as the agent left it (`agentwrites`). Nothing said when nothing changed.
#[cfg(test)]
pub(super) fn set_and_say(path: &Path, key: &str, literal: &str, line: String) -> Result<(), String> {
    super::settings::change_and_say(path, || sioul_core::config::set_toml_literal(path, key, literal).map_err(|e| format!("The sealed configuration was not changed: {e}")), |_| line).map(|_| ())
}

/// The longest address taken: a link, not a document.
const LONGEST_ADDRESS: usize = 2000;

/// An address as Sioul writes it, of something it knows: a message kept
/// here, a task, a note…; or a web page (`https://…`). It is written into a
/// task, an event or a note's front matter as it is, so it is one line of
/// visible characters; and the window opens it when the person clicks it, so
/// it is never a file of this computer (`file:`) nor another program's
/// scheme (`smb:`, `ms-…:`). A thing kept from agents is refused: it is not
/// tied to, whatever ties it.
pub(super) fn known(world: &World, consent: &Consent, uri: &str) -> Result<String, String> {
    let uri = uri.trim();
    let shown = || one_line(&uri.chars().take(200).collect::<String>());
    // Sioul's own addresses come out percent-encoded ("Call%20with…"); anything else as it was given.
    let canonical = world.canonical(uri);
    if canonical.chars().count() > LONGEST_ADDRESS || canonical.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("“{}” is not an address: one line without spaces, as mid:…, sioul:task/… or https://…", shown()));
    }
    let unknown = || format!("Sioul knows nothing at “{}”: find, search_mail, search_notes and list_tasks give addresses; a web page is https://…", shown());
    match links::kind_of(&canonical) {
        Kind::Web => Ok(canonical),
        Kind::File | Kind::Other => Err(unknown()),
        Kind::Project if world.describe(&canonical).found && !consent.is_open(&links::id_of(&canonical)) => Err(access::closed_project(&links::id_of(&canonical))),
        Kind::Call if !consent.calls => Err(access::CALLS_CLOSED.to_string()),
        // A text of a phone (`texts` and `search_texts` give their addresses): behind the texts'
        // switch; its archive is sealed and read by `phone::text_named` where the tool can (`link`).
        Kind::Text if !access::texts_open(consent) => Err(access::TEXTS_CLOSED.to_string()),
        Kind::Text if sioul_core::links::id_of(&canonical).len() == 32 && sioul_core::links::id_of(&canonical).chars().all(|c| c.is_ascii_hexdigit()) => Ok(canonical),
        _ if world.describe(&canonical).found && !access::allows(consent, world, &canonical) => Err(access::kept(&format!("“{}”", shown()))),
        _ if world.describe(&canonical).found => Ok(canonical),
        _ => Err(unknown()),
    }
}

/// The projects named among addresses (`sioul:project/…`, or `sioul:case/…` as written before).
pub(super) fn projects_among(uris: &[String]) -> Vec<String> {
    uris.iter().filter(|u| links::kind_of(u) == Kind::Project).map(|u| links::id_of(u)).collect()
}

/// Whether something new in these projects may be written for an agent: each
/// open; in none, while things outside projects are open.
pub(super) fn may_write(consent: &Consent, projects: &[String]) -> Result<(), String> {
    if let Some(closed) = projects.iter().find(|p| consent.knows(p) && !consent.is_open(p)) {
        return Err(access::closed_project(closed));
    }
    if consent.allows_projects(projects.iter().map(String::as_str)) { Ok(()) } else { Err(access::OUTSIDE_CLOSED.into()) }
}

/// Addresses checked, each once.
pub(super) fn known_all(world: &World, consent: &Consent, uris: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for uri in uris {
        let uri = known(world, consent, uri)?;
        if !out.contains(&uri) {
            out.push(uri);
        }
    }
    Ok(out)
}

/// A tie held by a new task, as `Loaded::tie` writes one in a task: its
/// people as CONTACT, its projects as REFID, a note as what describes it, the rest as LINK.
fn tie_in_task(edit: &mut TaskEdit, world: &World, uri: &str) {
    let link = |uri: String, rel: &str| Link { uri, label: String::new(), rel: rel.into() };
    match links::kind_of(uri) {
        Kind::Contact => edit.contacts.push(ContactRef { name: world.describe(uri).title, uri: uri.to_string() }),
        Kind::Project if edit.projects.contains(&links::id_of(uri)) => {}
        Kind::Project => edit.projects.push(links::id_of(uri)),
        Kind::Note => edit.links.push(link(uri.to_string(), "describedby")),
        Kind::Task | Kind::Event => edit.links.push(link(format!("uid:{}", links::id_of(uri)), "related")),
        _ => edit.links.push(link(uri.to_string(), "related")),
    }
}

/// The ties a task in a list others see does not carry (`links::kept_off_shared`, review 26
/// R26-3), written in the local file, tied to it: its change, for Undo; None when there are none.
pub(super) fn tied_apart(uid: &str, apart: &[String]) -> Result<Option<FileChange>, String> {
    if apart.is_empty() {
        return Ok(None);
    }
    let path = LocalLinks::default_path();
    let was = crate::files::read_to_string(&path).ok();
    let edges: Vec<links::Edge> = apart.iter().map(|to| links::Edge { from: links::task_uri(uid), to: to.clone(), how: "link".into() }).collect();
    LocalLinks::add_all(&path, &edges)?;
    Ok(Some(FileChange::of(&path, was)))
}

/// `write` (the task's own write) with the ties it keeps off a shared list
/// written first (`tied_apart`, review 27 R27-7): when `write` fails, the
/// local file is put back, so the call fails having written nothing; once
/// it succeeds, nothing is left to fail. The local file's change, for Undo.
pub(super) fn apart_then<T>(uid: &str, apart: &[String], write: impl FnOnce() -> Result<T, String>) -> Result<(T, Option<FileChange>), String> {
    let tied = tied_apart(uid, apart)?;
    match write() {
        Ok(done) => Ok((done, tied)),
        Err(e) => {
            if let Some(change) = tied {
                sioul_core::agentwrites::Said { at: 0, line: String::new(), files: vec![change] }.put_back();
            }
            Err(e)
        }
    }
}

/// What an agent's answer says of the ties kept off a shared list: "" for none.
pub(super) fn kept_off_said(s: &Session, apart: &[String]) -> String {
    if apart.is_empty() { String::new() } else { format!("\n{}", s.say("agent-kept-off-shared", &[("what", one_line(&links::kept_off_words(apart)))])) }
}

/// The list a new task goes into: the one named ("account/id"), else the first made for tasks.
pub(super) fn target_list(s: &Session, named: Option<&str>) -> Result<Collection, String> {
    match named {
        Some(id) => tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == id && !c.read_only).ok_or_else(|| s.say("task-no-such-list", &[("list", one_line(id))])),
        None => tasks::default_list().ok_or_else(|| s.tr.text("task-no-list-yet", None)),
    }
}

/// A new item's file, under a name no other file has: never over another one.
pub(super) fn free_item(mut path: PathBuf, again: impl Fn() -> PathBuf) -> PathBuf {
    while path.present() {
        path = again();
    }
    path
}

/// A file's path, as an answer gives it: only when the file is there in
/// clear. Inside the sealed store its path names no file on the disk (the
/// folder holds the store's opaque blobs), so an answer gives its address
/// alone (`uri`), never a path an agent would read in vain.
pub(super) fn clear_path(path: &Path) -> Option<String> {
    (!crate::files::is_sealed(path)).then(|| path.display().to_string())
}

pub fn add_task(s: &Session, args: &Args) -> Result<Answer, String> {
    let mut edit = TaskEdit {
        title: args.needed_line("title")?,
        notes: args.body("notes")?,
        start: args.moment("start")?.unwrap_or_default(),
        due: args.moment("due")?.unwrap_or_default(),
        estimate: args.number("estimate", 0, 1, 6000)? as u32,
        priority: args.number("priority", 0, 1, 9)? as u8,
        categories: args.list("tags")?.iter().map(|tag| one_line(tag)).filter(|tag| !tag.is_empty()).collect(),
        ..TaskEdit::default()
    };
    if let Some(kind) = args.line("kind")? {
        let kinds = s.config.task_kinds(&s.tr);
        if !kinds.iter().any(|(id, _)| *id == kind) {
            return Err(format!("“kind” is one of: {}; not “{kind}”.", kinds.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(", ")));
        }
        edit.kind = kind;
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    // Only the tasks an agent may see are found: a step of one kept from agents is never made.
    let open_tasks: Vec<tasks::Task> = loaded.tasks.iter().filter(|t| consent.allows(&links::task_uri(&t.uid))).cloned().collect();
    // `after` is the same wait as `fields.waits_for`: its tasks found first, by UID or words of
    // their titles, then given to `fields` as that field, so that a gap, a longest time or an end
    // said there goes with it (`wait_gaps`, `wait_months`, `wait_at_most`, `wait_at_end`).
    let mut after: Vec<String> = Vec::new();
    for wanted in args.list("after")? {
        let uid = read::find_named(s, &open_tasks, &loaded.tasks, &|uid| consent.allows(&links::task_uri(uid)), &wanted, "This task")?.uid.clone();
        if !after.contains(&uid) {
            after.push(uid);
        }
    }
    let mut given = super::fields::given(args)?;
    if let Some(given) = given.as_mut().filter(|_| !after.is_empty()) {
        if given.contains_key("waits_for") {
            return Err("“waits_for” is given twice, in “fields” and as “after”: give it once.".into());
        }
        given.insert("waits_for".into(), json!(after));
    }
    let mut without_after = args.joined(serde_json::Map::new());
    without_after.remove("after");
    let args = &Args::of(&without_after);
    // Every other field (`fields`), over what the arguments say; those with an argument of their own
    // (at, status, parent, list…) given as that argument. A field given both ways is refused.
    let (more, asked) = match given {
        Some(given) => super::fields::task_fields(s, &loaded, &consent, None, &given, args, &mut edit)?,
        None => {
            edit.waits_for = after;
            (serde_json::Map::new(), super::fields::TaskAsked::default())
        }
    };
    // Fields that mean nothing here are refused before anything is written (review 22 R22-24).
    super::fields::meaningful(&edit, &asked)?;
    // A delay that follows the season: the hemisphere of the weather's place, on the routine (R22-16),
    // unless the agent said it (review 23: a value given is kept, never overwritten).
    let south_given = super::fields::given(args)?.is_some_and(|given| given.contains_key("south"));
    if edit.every_winter > 0 && !south_given {
        edit.south = tasks::south_of(&s.config);
    }
    let joined = args.joined(more);
    let args = &Args::of(&joined);
    let list = target_list(s, args.text("list")?.as_deref())?;
    // "cases": the argument's name before the one name (`tools::FORMER`).
    let mut wanted = args.list("projects")?;
    wanted.extend(args.list("cases")?);
    for project in wanted {
        let Some(found) = loaded.projects.iter().find(|c| c.id == project) else {
            return Err(format!("No project “{}”: list_projects gives their ids.", one_line(&project)));
        };
        if !consent.is_open(&project) {
            return Err(access::closed_project(&project));
        }
        // Closed or archived: nothing new goes into it, unless the person opens it again.
        if !found.is_current() {
            return Err(format!("“{}” is {}: nothing new goes into it unless the person opens it again.", one_line(&found.title), s.tr.text(&format!("project-status-{}", found.state().id()), None).to_lowercase()));
        }
        if !edit.projects.contains(&project) {
            edit.projects.push(project);
        }
    }
    let mut projects = edit.projects.clone();
    if let Some(parent) = args.text("parent")? {
        let parent = read::find_named(s, &open_tasks, &loaded.tasks, &|uid| consent.allows(&links::task_uri(uid)), &parent, "This task")?;
        edit.parent = parent.uid.clone();
        // A step says the domain of its bigger task unless it says one (review 23 R23-6).
        if edit.area.is_empty() {
            edit.area = parent.area.clone();
        }
        projects.extend(consent.projects_of(&links::task_uri(&parent.uid)));
        // After the bigger task's other steps, as the window adds one.
        edit.sort_order = Some(tasks::next_in_sequence(tasks::steps_of(&loaded.tasks, &parent.uid), &sioul_core::zone::now()));
    }
    edit.assigned_to = super::items::assignees(&loaded.contacts, &|uri| consent.allows(uri), &args.list("assigned_to")?)?;
    let world = loaded.world();
    if let Some(source) = args.text("source")? {
        edit.links.push(Link { uri: known(&world, &consent, &source)?, label: String::new(), rel: "via".into() });
    }
    let tied = known_all(&world, &consent, &args.list("links")?)?;
    projects.extend(projects_among(&tied));
    may_write(&consent, &projects)?;
    for uri in tied {
        tie_in_task(&mut edit, &world, &uri);
    }
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let uid = vdir::new_name();
    // A mail's tie, a card's and the people named stay off a list others see: the local file holds them (review 26 R26-3).
    let apart = links::kept_off_shared(&mut edit, None, list.audience());
    // A supply line in a list someone shares with the person names them, unless the agent named its owner (review-2 S6).
    let list_id = format!("{}/{}", list.account, list.id);
    edit.supplies = sioul_core::supplies::owned_in(&edit.supplies, &[], &list_id, sioul_core::supplies::Stocks::here);
    let mut text = tasks::new_task(&edit, &uid, &zone, &now)?;
    // Its state (`fields.status`), as the window ticks it; how it went today (`felt`); when it was done (`done_on`).
    if let Some(status) = args.text("status")? {
        let status = status_named(&status)?;
        if status != Status::NeedsAction {
            text = tasks::set_status(&text, status, &zone, &now)?;
        }
    }
    // What people have (`fields.supplies_held`), as update_task writes it.
    if let Some(held) = asked.held.as_ref().filter(|h| !h.is_empty()) {
        text = sioul_core::supplyneeds::with_held(&text, held, &sioul_core::zone::now().timestamp()).ok_or("This task's file does not read.")?;
    }
    if let Some(felt) = &asked.felt {
        text = tasks::set_felt(&text, felt, now.date(), &now)?;
    }
    // Who takes it, in a child's list (`fields.holder`), as the child's page answers it.
    if let Some(holder) = &asked.holder {
        text = super::fields::holder_written(s, &format!("{}/{}", list.account, list.id), &text, holder.as_ref())?;
    }
    // The day it is free for (`fields.optional_on`), as the preset of a turn skipped writes it.
    if let Some(day) = asked.optional_on {
        text = tasks::set_optional_on(&text, day, &now)?;
    }
    // A new task is tied to no appointment: a window has nothing to count from (a record read given back says "").
    if asked.window_from.as_deref().is_some_and(|w| !w.is_empty()) || asked.window_by.as_deref().is_some_and(|w| !w.is_empty()) {
        return Err("A new task is tied to no appointment: tie it (attach_to_event), then give its window with update_task.".into());
    }
    // The meal it is tied « Avant » (`fields.meal`, `fields.meal_on`), as « Cuisiner… » ties it (`mealtie`).
    text = super::fields::meal_tie_written(s, &text, &asked, &loaded.tasks, &now)?;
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
    if let Some(at) = done_on(args, &now)? {
        if !tasks::task_of_text(&text, &zone).is_some_and(|t| t.status == Status::Completed) {
            return Err("“done_on” is when a task done was done: give it with its status completed.".into());
        }
        text = completed_on(&text, &at, &now)?;
    }
    // What it used (`fields.supplies_used`), for a task made done: its lines written as the window's
    // "What it used" writes them; the stock follows at the window's next look (`supplies::settle`).
    if let Some(used) = &asked.used {
        if !tasks::task_of_text(&text, &zone).is_some_and(|t| t.status == Status::Completed) {
            return Err(s.tr.text("supplies-not-done", None));
        }
        text = sioul_core::supplies::with_used(&text, used, &sioul_core::supplies::Stocks::here().owner_for(&list_id), &now)?;
    }
    // The tasks that come first, where a wait's gap is written: each one the agent may change, before anything is written.
    let mut others = Vec::new();
    for (other, gap) in &asked.others {
        let found = loaded.tasks.iter().find(|t| t.uid == *other).ok_or_else(|| format!("No task “{}”: list_tasks gives their UIDs.", one_line(other)))?;
        super::items::may_change(&consent, &links::task_uri(other))?;
        if found.read_only {
            return Err(s.tr.text("task-read-only", None));
        }
        others.push((PathBuf::from(&found.key), *gap));
    }
    let path = free_item(tasks::new_path(&list), || tasks::new_path(&list));
    // Planned at a time (`at`): its time block, as the window's "Do at…" makes it (`items::plan_pin`),
    // planned before anything is written; not given, the plan places it.
    let pin = match super::items::at_asked(args)?.flatten() {
        Some(at) => {
            let start = super::items::time_asked(&at, &zone)?;
            let mut task = tasks::task_of_text(&text, &zone).ok_or("The new task does not read.")?;
            (task.key, task.list_id) = (path.display().to_string(), format!("{}/{}", list.account, list.id));
            Some(super::items::plan_pin(s, &task, Some(start), super::items::block_minutes(args)?, None)?)
        }
        None => None,
    };
    // Its other ends and its waits checked before anything is written (review 7, S7, S8).
    super::items::other_ends_checked(s, &consent, &loaded.events, &uid, &text, &path.display().to_string(), &format!("{}/{}", list.account, list.id), &asked)?;
    let ((), tied) = apart_then(&uid, &apart, || vdir::write_item(&path, &text))?;
    let mut files = vec![FileChange { path: path.clone(), before: None, after: Some(text.clone()) }];
    files.extend(tied);
    let mut planned = serde_json::Value::Null;
    let mut said = kept_off_said(s, &apart);
    if let Some(plan) = pin {
        // Beside what was kept off a shared list, never in its place (review 28 R28-10).
        said.push_str(&format!("\n{}", plan.said(&zone)));
        planned = json!({ "at": read::instant(plan.start), "end": read::instant(plan.end) });
        for change in plan.write(&path, &now)? {
            match files.iter_mut().find(|f| f.path == change.path) {
                Some(made) => made.after = change.after,
                None => files.push(change),
            }
        }
    }
    // Its waits with a gap, written in the tasks that come first, as the window writes them.
    for (other, gap) in &others {
        let was = crate::files::read_to_string(other).map_err(|e| format!("{}: {e}", other.display()))?;
        let written = match gap {
            Some(gap) => tasks::set_gap(&was, &uid, *gap, &now)?,
            None => tasks::without_gap(&was, &uid, &now)?,
        };
        if written != was {
            vdir::write_item(other, &written)?;
            files.push(FileChange::of(other, Some(was)));
        }
    }
    // What it frees and its appointment (creation design §6), at their other ends, once it is written.
    super::items::merge_files(&mut files, super::items::other_ends(s, &consent, &loaded.events, &uid, &asked)?);
    super::items::say_in_window(s.say("agent-task-made", &[("title", one_line(&edit.title))]), files);
    let uri = links::task_uri(&uid);
    // Its path only when the file is there in clear (never inside the sealed store).
    let file = clear_path(&path);
    let saved = match &file {
        Some(path) => s.say("ui-saved", &[("path", path.clone())]),
        None => s.tr.text("task-saved", None),
    };
    // An open task named nearly so already: said, never refused (the person may want both).
    let similar: Vec<&tasks::Task> = named_nearly(&open_tasks, &edit.title);
    for task in &similar {
        said.push_str(&format!("\nAn open task has the same words in its name: “{}” <{}>.", one_line(&task.title), links::task_uri(&task.uid)));
    }
    let text = format!("{saved}\n{}  [{uid}]  <{uri}>{said}", edit.title);
    let similar: Vec<String> = similar.iter().map(|t| links::task_uri(&t.uid)).collect();
    let mut data = json!({ "uid": uid, "uri": uri, "list": format!("{}/{}", list.account, list.id), "sent": false, "planned": planned, "similar": similar });
    if let Some(file) = file {
        data["file"] = json!(file);
    }
    Ok(Answer { text, data })
}

/// The open tasks among `open` (those an agent may see) whose names have
/// the same words as `title`, accents, case, order and punctuation aside
/// (« Piano, 1 h au moins » and « piano 1 h au moins »), at most three: said
/// beside a new task, never a refusal. An agent once made the same task twice.
fn named_nearly<'a>(open: &'a [tasks::Task], title: &str) -> Vec<&'a tasks::Task> {
    let words = |text: &str| -> std::collections::BTreeSet<String> { sioul_core::matching::plain_words(text).into_iter().collect() };
    let wanted = words(title);
    if wanted.is_empty() {
        return Vec::new();
    }
    open.iter().filter(|t| t.status.is_open() && words(&t.title) == wanted).take(3).collect()
}

/// A task's state as agents name it: needs-action, in-process, completed, cancelled.
fn status_named(word: &str) -> Result<Status, String> {
    match word.trim() {
        "needs-action" => Ok(Status::NeedsAction),
        "in-process" => Ok(Status::InProcess),
        "completed" => Ok(Status::Completed),
        "cancelled" => Ok(Status::Cancelled),
        other => Err(format!("“status” is needs-action, in-process, completed or cancelled; not “{}”.", one_line(other))),
    }
}

/// When a task was done (`done_on`), never later than now: a day (a past
/// one at noon, today now) or a day and a time; None when not given.
pub(super) fn done_on(args: &Args, now: &jiff::Zoned) -> Result<Option<jiff::Zoned>, String> {
    let Some(asked) = args.moment("done_on")? else { return Ok(None) };
    let zone = now.time_zone().clone();
    let wrong = || format!("“done_on” is a day already come, as 2026-10-05, or a day and a time; not “{}”.", one_line(&asked));
    let at = if asked.contains('T') {
        asked.parse::<DateTime>().ok().and_then(|d| d.to_zoned(zone).ok()).ok_or_else(wrong)?
    } else {
        let day = asked.parse::<Date>().map_err(|_| wrong())?;
        if day == now.date() { now.clone() } else { day.at(12, 0, 0, 0).to_zoned(zone).map_err(|_| wrong())? }
    };
    if at.timestamp() > now.timestamp() {
        return Err(wrong());
    }
    Ok(Some(at))
}

/// The task's COMPLETED line set to `at`, its stamps `now`: a change made now, which the sync sends as such.
pub(super) fn completed_on(text: &str, at: &jiff::Zoned, now: &jiff::Zoned) -> Result<String, String> {
    let done = at.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string();
    tasks::replace_lines(text, |l| sioul_core::lines::name(l) == "COMPLETED", vec![format!("COMPLETED:{done}")], now)
}

/// A project closed, archived or opened again, only when the person asks
/// (the tool's description says so; docs/ai.md): one open to agents, in
/// place in the projects' file, said in the window with Undo. Its open tasks
/// are left as they are: completing or moving them is the person's choice
/// in the window, or the agent's task by task when asked.
pub fn set_project_state(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::projects::{self, State};
    let id = args.needed("project")?;
    let asked = args.needed("state")?;
    let state = State::parse(&asked).filter(|_| !asked.trim().is_empty()).ok_or_else(|| format!("“state” is open, waiting, closed or archived; not “{}”.", one_line(&asked)))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let project = loaded.projects.iter().find(|p| p.id == id).ok_or_else(|| format!("No project “{}”: list_projects gives their ids.", one_line(&id)))?;
    if !consent.is_open(&project.id) {
        return Err(access::closed_project(&project.id));
    }
    let words = s.tr.text(&format!("project-status-{}", state.id()), None);
    if project.state() == state {
        return Ok(Answer { text: format!("“{}” is {} already.", one_line(&project.title), words.to_lowercase()), data: json!({ "project": project.id, "state": state.id(), "changed": false }) });
    }
    let file = s.config.records_root().map(|root| projects::file_in(&root)).ok_or_else(|| s.tr.text("error-no-store", None))?;
    let before = crate::files::read_to_string(&file).ok();
    projects::set_state(&file, &project.id, state)?;
    let line = s.say("agent-project-state", &[("project", one_line(&project.title)), ("state", words.to_lowercase())]);
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&file, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo. Its open tasks are left as they are."), data: json!({ "project": project.id, "state": state.id(), "changed": true }) })
}

/// What could not be written after a task was marked done, in a sentence of the answer, never an
/// error: an agent told that it failed would mark it done again, and end a second turn.
pub(super) fn missed_said(missed: &[String]) -> Option<String> {
    (!missed.is_empty()).then(|| format!("It is done; do not mark it done again. Not written after it: {}", one_line(&missed.join("; "))))
}

pub fn complete_task(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed("task")?;
    let desk = Desk::read(s);
    // Only the tasks an agent may see are found: one kept from agents is never marked done by one.
    let open = desk.open_tasks();
    let task = read::find_named(s, &open, &desk.loaded.tasks, &|uid| desk.allows(uid), &wanted, "This task")?;
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    let said = s.tr.text("task-done-said", None);
    let now = sioul_core::zone::now();
    let done_at = done_on(args, &now)?;
    // « Temps passé » (tasks-availability §4.5, T6), checked before anything is written.
    let minutes = if args.has("minutes") { Some(u32::try_from(args.number("minutes", 0, 1, 1440)?).unwrap_or(1)) } else { None };
    let did = one_line(&args.text("did")?.unwrap_or_default()).chars().take(500).collect::<String>();
    let at = done_at.clone().unwrap_or_else(|| now.clone());
    let already = task.status == Status::Completed && !task.comes_back();
    // Done now, whatever it was when read: a step's time is read as of its tick.
    let done = if task.comes_back() { task.clone() } else { tasks::Task { status: Status::Completed, ..task.clone() } };
    // The last stretch the timer measured of what is done at `ticked`, its steps' with it, never one on an invoice.
    let last_timed = |sessions: &[sioul_core::timelog::Session], ticked: i64| -> Option<sioul_core::timelog::Session> {
        let held = sioul_core::turns::just_done(&sioul_core::turns::folder(), &done, &desk.loaded.tasks, sessions, ticked, at.time_zone()).0;
        held.into_iter().rfind(|x| sioul_core::timelog::Kind::timed(x.kind) && x.invoice.is_empty()).cloned()
    };
    if minutes.is_none() && !did.trim().is_empty() {
        let sessions = sioul_core::timelog::sessions();
        let ticked = if already { task.completed } else { None }.unwrap_or_else(|| at.timestamp().as_second());
        // Its timer still running, or a step's, is stopped by this call: measured too.
        let runs = !already && (done_at.is_none() || task.comes_back()) && sioul_core::timelog::running().is_some_and(|r| sioul_core::turns::family(&desk.loaded.tasks, &task.uid).contains(r.task.as_str()));
        if !runs && last_timed(&sessions, ticked).is_none() {
            return Err("“did” goes with “minutes” when the timer measured nothing that day: say the minutes too. Nothing was written.".into());
        }
    }
    // The minutes said: the stretches of what was done at `ticked` add up to them, else one typed
    // stretch until the tick (a second call replaces it); a routine's turn takes them too
    // (`turns::correct_done_in`). Never a new kind of minutes. A task done already: at the tick it has.
    let say_minutes = |ticked: i64| -> Result<(), String> {
        if let Some(m) = minutes {
            sioul_core::turns::correct_done_in(&sioul_core::timelog::folder(), &sioul_core::turns::folder(), &done, &desk.loaded.tasks, ticked, m, &did, at.time_zone()).map_err(|e| e.said(&s.tr))?;
        } else if !did.trim().is_empty()
            && let Some(last) = last_timed(&sioul_core::timelog::sessions(), ticked)
        {
            sioul_core::timelog::say_round_in(&sioul_core::timelog::folder(), &last.task, last.start, &did)?;
        }
        Ok(())
    };
    // Done already, and not one that comes back (a repeat or « quand je veux », review 18 R18-9): nothing
    // to write, unless its day done is set right (`done_on`).
    if already {
        let Some(at) = done_at.filter(|at| task.completed != Some(at.timestamp().as_second())) else {
            if minutes.is_some() || !did.trim().is_empty() {
                say_minutes(task.completed.unwrap_or_else(|| now.timestamp().as_second()))?;
                return Ok(Answer { text: format!("{said} {}  [{}]", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "changed": true, "minutes": minutes, "did": did }) });
            }
            return Ok(Answer { text: format!("{said} {}  [{}]", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "changed": false }) });
        };
        let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
        vdir::write_item(Path::new(&task.key), &completed_on(&current, &at, &now)?)?;
        let day = at.date().to_string();
        return Ok(Answer { text: format!("{said} {}  [{}]  ({day})", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "changed": true, "done_on": day }) });
    }
    // What is on an invoice already, above the minutes said: refused now, nothing written, not once the turn is ended.
    if let Some(m) = minutes {
        let ticked = if task.comes_back() { &now } else { &at }.timestamp().as_second();
        let billed = sioul_core::turns::billed_if_done(task, &desk.loaded.tasks, &sioul_core::timelog::sessions(), ticked, at.time_zone());
        if billed > m {
            return Err(sioul_core::timelog::Uncorrected::Billed(billed).said(&s.tr));
        }
    }
    let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
    let mut text = tasks::set_status(&current, Status::Completed, &sioul_core::zone::current(), &now)?;
    // Done on another day (what was done before, imported): that day, so that today's day leaves it out.
    // A repeating task's turn comes back open, its next turn counted from today.
    if let Some(at) = &done_at
        && sioul_core::composed::done_for_good(&text)
    {
        text = completed_on(&text, at, &now)?;
    }
    // Its bigger task, without an estimate of its own, done with its last step (docs/tasks.md,
    // "Composed tasks"): only for a step done for good (a repeating one's turn comes back open),
    // and as far as agents may change them, worked out before anything is written.
    let for_good = sioul_core::composed::done_for_good(&text);
    let module = for_good && sioul_core::composed::module_closes(&s.config, &desk.loaded.tasks, &task.uid, done_at.as_ref().unwrap_or(&now).timestamp().as_second());
    let (closing, too) = if module {
        super::items::closing_allowed(&desk.consent, &desk.loaded.tasks, &task.uid, &sioul_core::zone::now()).map_err(|r| r.said(&s.tr))?
    } else {
        (sioul_core::composed::Change::default(), None)
    };
    // From phase 12 Sioul's own rule closes it (preset `bigger-task-closes`), at the window's or the phone's next
    // pass, said there with Undo: nothing of it runs inside an agent's call (review of bindings-1, M6). The agent
    // is told of a bigger task it may see.
    let soon = if for_good && !module && sioul_core::composed::closes_bigger(&s.config) {
        super::items::closing_allowed(&desk.consent, &desk.loaded.tasks, &task.uid, &sioul_core::zone::now()).ok().and_then(|(_, title)| title)
    } else {
        None
    };
    vdir::write_item(Path::new(&task.key), &text)?;
    let closed = closing.write()?;
    // Done while its timer runs, or a step's: the time stops there, in the turn that ends; the
    // turn kept, its steps open again.
    let mut missed = crate::tasks::after_done(s, &desk.loaded.tasks, &task.uid).problems;
    missed.extend(crate::tasks::after_closing(s, &desk.loaded.tasks, &closed));
    // Its supplies follow at once (docs/supplies.md), as when the window finishes it.
    let used = crate::tasks::supplies_after(s, task, &text, true);
    // What finishing it changed, said once.
    let after = Desk::read(s);
    let effect = match (too.filter(|_| !closing.is_empty()), soon) {
        (Some(whole), _) => s.say("composed-done-too", &[("whole", one_line(&whole))]),
        (None, Some(whole)) => s.say("composed-closes-soon", &[("whole", one_line(&whole))]),
        (None, None) => taskview::done_effect(&after.context(s), &desk.plan, &task.uid),
    };
    let comes_back = task.comes_back();
    // At the tick its file says now: the day of the turn, or the day given.
    let ticked = tasks::task_of_text(&text, &sioul_core::zone::current()).and_then(|t| sioul_core::turns::done_at(&t, &[])).unwrap_or_else(|| at.timestamp().as_second());
    let kept = say_minutes(ticked);
    if let Err(why) = &kept {
        missed.push(format!("the minutes said (note them with add_time or update_time): {why}"));
    }
    let minutes = minutes.filter(|_| kept.is_ok());
    let text = [said, format!("{}  [{}]", one_line(&task.title), task.uid), one_line(&effect), one_line(&used), missed_said(&missed).unwrap_or_default()].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    Ok(Answer { text, data: json!({ "uid": task.uid, "changed": true, "comes_back": comes_back, "effect": effect, "used": used, "minutes": minutes, "did": did }) })
}

/// A template called for a day (« Quand je veux », TODO 15z), as the new-task
/// line calls it: its turn opens that day (today unsaid), and the plan lays it;
/// one called already keeps its turn. A routine with a rhythm: today's turn
/// opened, its next one brought to today or one more once done today
/// (« Refaire », `tasks::turn_today`). Said in the window with Undo.
pub fn call_template(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed("task")?;
    let now = sioul_core::zone::now();
    let day = match args.text("day")? {
        Some(day) => day.trim().parse::<jiff::civil::Date>().map_err(|_| format!("“day” is a day, YYYY-MM-DD; not “{}”.", one_line(&day)))?,
        None => now.date(),
    };
    let desk = Desk::read(s);
    // Only the tasks an agent may see are found: a template kept from agents is never called by one.
    let open = desk.open_tasks();
    let task = read::find_named(s, &open, &desk.loaded.tasks, &|uid| desk.allows(uid), &wanted, "This task")?;
    if !task.comes_back() {
        return Err(format!("“{}” is no routine: a routine comes back, by a rhythm (`repeat`) or when wanted (`rhythm` \"when-wanted\", update_task).", one_line(&task.title)));
    }
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
    }
    if ["note", "done_by"].iter().any(|name| args.has(name) || args.null_given(name)) || args.flag("unplan")? {
        if day != now.date() {
            return Err("“day” goes with neither “note”, “done_by” nor “unplan”: a run is planned from today, and “done_by” says by which evening it is done. Nothing was changed.".into());
        }
        return plan_run(s, args, &desk, task, &now);
    }
    // A routine with a rhythm (chores-routines §4.4): its next turn brought to today, « Faire
    // aujourd'hui », or one more turn today once done today, « Refaire »; its rhythm kept.
    if !task.template() {
        if day != now.date() {
            return Err(format!("“{}” comes back by its rhythm: only today's turn can be opened (no “day”, or today); nothing was changed.", one_line(&task.title)));
        }
        if !task.status.is_open() {
            return Err(format!("“{}” is stopped or closed: resume it first (update_task, status \"needs-action\"); nothing was changed.", one_line(&task.title)));
        }
        let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
        let text = tasks::turn_today(&current, &sioul_core::zone::current(), &now)?;
        if text == current {
            let on = tasks::turn_day(task).map(|d| d.to_string()).unwrap_or_default();
            return Ok(Answer { text: s.say("agent-template-called-already", &[("title", one_line(&task.title)), ("day", on.clone())]), data: json!({ "uid": task.uid, "changed": false, "start": on }) });
        }
        let again = tasks::done_today(task, &sioul_core::zone::current(), now.date());
        vdir::write_item(Path::new(&task.key), &text)?;
        let line = if again { s.say("routine-again-said", &[("title", one_line(&task.title))]) } else { s.say("agent-template-called", &[("title", one_line(&task.title)), ("day", s.tr.day(day))]) };
        super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(Path::new(&task.key), Some(current))]);
        return Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "uid": task.uid, "changed": true, "start": day.to_string(), "again": again }) });
    }
    if task.called() {
        let on = if task.start.is_empty() { task.due.clone() } else { task.start.clone() };
        return Ok(Answer { text: s.say("agent-template-called-already", &[("title", one_line(&task.title)), ("day", on.clone())]), data: json!({ "uid": task.uid, "changed": false, "start": on }) });
    }
    let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
    let text = tasks::call_template(&current, day, &sioul_core::zone::current(), &now)?;
    vdir::write_item(Path::new(&task.key), &text)?;
    let line = s.say("agent-template-called", &[("title", one_line(&task.title)), ("day", s.tr.day(day))]);
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(Path::new(&task.key), Some(current))]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "uid": task.uid, "changed": true, "start": day.to_string() }) })
}

/// One run of a routine planned, as « Prévoir… » plans it (`runs::plan`):
/// `note`, what it is for; `done_by`, the day by whose evening its last step
/// is done. What is not given stays as it was planned. `unplan` takes it back.
/// Said in the window with Undo.
fn plan_run(s: &Session, args: &Args, desk: &Desk, task: &tasks::Task, now: &jiff::Zoned) -> Result<Answer, String> {
    use sioul_core::runs;
    if !task.status.is_open() {
        return Err(format!("“{}” is stopped or closed: resume it first (update_task, status \"needs-action\"); nothing was changed.", one_line(&task.title)));
    }
    let zone = now.time_zone();
    let title = one_line(&task.title);
    let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
    let agent = |line: String| s.say("agent-run-said", &[("line", line)]);
    if args.flag("unplan")? {
        if args.has("note") || args.has("done_by") {
            return Err("“unplan” goes alone, without “note” or “done_by”. Nothing was changed.".into());
        }
        let running = sioul_core::timelog::running_read()?;
        let begun = runs::begun(task, &desk.loaded.tasks, &sioul_core::timelog::sessions(), running.as_ref().map(|r| r.task.as_str()), zone);
        let text = runs::unplan(&current, begun, zone, now)?;
        if text == current {
            return Ok(Answer { text: format!("No run of “{title}” is planned: nothing changed."), data: json!({ "uid": task.uid, "changed": false }) });
        }
        vdir::write_item(Path::new(&task.key), &text)?;
        let line = agent(s.say("run-unplanned-said", &[("title", title)]));
        super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(Path::new(&task.key), Some(current))]);
        return Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "uid": task.uid, "changed": true, "planned": false }) });
    }
    let before = task.run.clone().unwrap_or_default();
    let note = if args.null_given("note") { String::new() } else { args.text("note")?.unwrap_or(before.note) };
    let by = if args.null_given("done_by") { None } else { args.date("done_by")?.or(before.by) };
    if by.is_some_and(|by| by < now.date() && before.by != Some(by)) {
        return Err("“done_by” is a day already past. Nothing was changed.".into());
    }
    let said = runs::preview(task, &desk.loaded.tasks, by, &desk.settings, &s.tr, now);
    let text = runs::plan(&current, &runs::Asked { note, by }, zone, now).map_err(|e| runs::refusal(&s.tr, e))?;
    // Its note as an agent reads any, the person's own kept from before too.
    let run = tasks::task_of_text(&text, zone).and_then(|t| t.run).map(|run| runs::Run { note: super::items::masked_notes(s, &run.note), ..run });
    vdir::write_item(Path::new(&task.key), &text)?;
    let line = agent(s.say("run-planned-said", &[("title", title)]));
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(Path::new(&task.key), Some(current))]);
    let told: Vec<String> = [line, said.limit.clone(), said.place.clone()].into_iter().filter(|l| !l.is_empty()).collect();
    let optional = |text: &str| (!text.is_empty()).then(|| text.to_string());
    Ok(Answer {
        text: format!("{} Sioul's window says so, with Undo.", told.join(" ")),
        data: json!({ "uid": task.uid, "changed": true, "planned": true, "run": run, "start_by": optional(&said.start_by), "earliest_end": optional(&said.earliest_end), "too_late": said.late, "takes_place": said.takes, "usual": said.usual, "next": said.next }),
    })
}

/// "Not now" or "Not today", as the task card's Put off… says them (docs/tasks.md,
/// principle 3; the light cards, item J): `until` "later" puts the task back after the
/// day's other steps, offered again later today (`Today::put_back`); "tomorrow" puts it and
/// its stream off until tomorrow (`Today::put_off`). Only today's own choices change
/// (`today.toml`), never the task: a new day starts clean.
pub fn put_off(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed("task")?;
    let until = args.text("until")?.unwrap_or_else(|| "later".to_string());
    // An hour of today (« 16:00 », tasks-availability T7): later today, from that hour.
    let now = sioul_core::zone::now();
    // « 16:00 », « 9 h 30 » (review 33 R33-6): the hour and nothing beyond it.
    let hour = sioul_core::days::hour_first_words(&until).filter(|(_, used)| *used == until.split_whitespace().count()).map(|((h, m), _)| now.date().at(h, m, 0, 0).to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second()));
    if hour.is_none() && !matches!(until.as_str(), "later" | "tomorrow" | "now") {
        return Err("“until” is “later” (later today), an hour of today (“16:00”), “tomorrow”, or “now” (offered again now).".into());
    }
    if hour.is_some_and(|at| at <= now.timestamp().as_second()) {
        return Err(format!("{} has passed today: give an hour still to come, or “later”. Nothing was written.", one_line(&until)));
    }
    let after = args.text("after")?.unwrap_or_default();
    if !after.is_empty() && !(after.starts_with("sioul:event/") || after.starts_with("sioul:task/")) {
        return Err("“after” is what the task waits for the end of: an event's address (sioul:event/…) or a task's (sioul:task/…). Nothing was written.".into());
    }
    if !after.is_empty() && matches!(until.as_str(), "tomorrow" | "now") {
        return Err("“after” goes with “later” or an hour of today. Nothing was written.".into());
    }
    let desk = Desk::read(s);
    // Only the tasks an agent may see are found: one kept from agents is never put off by one.
    let open = desk.open_tasks();
    let task = read::find_named(s, &open, &desk.loaded.tasks, &|uid| desk.allows(uid), &wanted, "This task")?;
    // Not negotiable: it stays on its date asked, as the card says (review of the light cards, 9).
    if until == "tomorrow" && sioul_core::runs::firm(task, sioul_core::zone::now().date()) {
        return Err(s.tr.text("task-not-today-firm", None));
    }
    // A turn of a task that comes back is skipped when its next turn comes by tomorrow anyway
    // (`turns::not_today`, TODO 15m), as the card does it.
    if until == "tomorrow" && sioul_core::turns::not_today(task, sioul_core::zone::now().date()) == sioul_core::turns::NotToday::SkipTurn {
        // Worked on, this turn ends here, done with its minutes, as in the window.
        if crate::tasks::worked_before_skip(&desk.loaded.tasks, task)? {
            let asked = serde_json::Map::from_iter([("task".to_string(), json!(links::task_uri(&task.uid)))]);
            let done = complete_task(s, &Args::of(&asked))?;
            return Ok(Answer { data: json!({ "uid": task.uid, "until": until, "skipped": false, "done": true }), ..done });
        }
        let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
        let text = sioul_core::tasks::skip_turn(&current, &sioul_core::zone::current(), &sioul_core::zone::now())?;
        vdir::write_item(Path::new(&task.key), &text)?;
        crate::tasks::next_turn(&desk.loaded.tasks, task, &text)?;
        let after = sioul_core::tasks::task_of_text(&text, &sioul_core::zone::current()).unwrap_or_default();
        return Ok(Answer { text: format!("{} {}  [{}]", s.tr.text("task-turn-skipped", None), one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "until": until, "skipped": true, "due": after.due, "start": after.start }) });
    }
    // What it waits for, an address the agent may see: an event's end today, or a task of the day.
    let stamp = now.timestamp().as_second();
    let moment = if after.is_empty() {
        sioul_core::today::Until { put: stamp, from: hour.unwrap_or(0), ..Default::default() }
    } else {
        let known = known(&desk.loaded.world(), &desk.consent, &after)?;
        let id = sioul_core::links::id_of(&known);
        if known.starts_with("sioul:event/") {
            let midnight = now.date().to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
            let found = sioul_core::agenda::occurrences(stamp, midnight + 86_400).into_iter().filter(|o| o.uid == id && !o.cancelled && o.end > stamp).min_by_key(|o| o.start);
            let Some(event) = found else { return Err("That event does not end later today: give one still to come today, or an hour. Nothing was written.".into()) };
            sioul_core::today::Until { put: stamp, after: known.clone(), after_start: if event.recurring { event.start } else { 0 }, from: event.end + i64::from(event.margins.after) * 60, ..Default::default() }
        } else {
            sioul_core::today::Until { put: stamp, after: known.clone(), from: hour.unwrap_or(0), ..Default::default() }
        }
    };
    let path = sioul_core::today::Today::default_path();
    let mut today = sioul_core::today::Today::load(&path, now.date());
    // A bigger task: its open steps with it, the ones the plan proposes (5).
    for each in sioul_core::today::with_open_steps(&desk.loaded.tasks, &task.uid) {
        match until.as_str() {
            "tomorrow" => today.put_off(&each),
            "now" => today.bring_back(&each),
            _ => today.put_back_until(&each, moment.clone()),
        }
    }
    today.save(&path)?;
    let late = if until == "tomorrow" { sioul_core::runs::aside_said(&s.tr, task, &desk.loaded.tasks, now.date()) } else { None };
    let said = late.unwrap_or_else(|| s.tr.text(
        match until.as_str() {
            "tomorrow" => "task-set-aside",
            "now" => "task-offered-again",
            _ => "task-set-later",
        },
        None,
    ));
    let put_back = today.until.get(&task.uid).map(|u| json!({ "after": u.after, "from": if u.from > 0 { read::instant(u.from) } else { String::new() } }));
    Ok(Answer { text: format!("{said} {}  [{}]", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "until": until, "later": today.later.contains(&task.uid), "aside": today.aside.contains(&task.uid), "put_back": put_back }) })
}

/// How today is, at the person's word (« Comment est aujourd'hui ? », docs/tasks.md): `weather`
/// "clear", "haze" or "fog", refused without `person_asked`. Written as the window's tap writes it
/// (`Today::choose`: the person's word stands for the day, and the morning's reading of a watch
/// never sets it after), kept with the day's reviews, said in the window with Undo (today.toml put
/// back). `weather` is the sky's forecast; this is the day's own weather.
pub fn day_weather(s: &Session, args: &Args) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("How today is is the person's own word: say it only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    let word = args.needed("weather")?;
    if !matches!(word.as_str(), "clear" | "haze" | "fog") {
        return Err("“weather” is “clear”, “haze” or “fog”. Nothing was changed.".into());
    }
    let weather = sioul_core::today::Weather::parse(&word);
    let path = sioul_core::today::Today::default_path();
    let now = sioul_core::zone::now();
    let before = crate::files::read_to_string(&path).ok();
    let mut today = sioul_core::today::Today::load(&path, now.date());
    today.choose(weather);
    today.save(&path)?;
    // The morning's weather, kept with the day's reviews (docs/reviews.md), as the window's tap keeps it.
    let _ = sioul_core::reviews::note_weather(&sioul_core::reviews::Reviews::default_path(), now.date(), weather, now.timestamp().as_second(), now.time_zone());
    let line = s.say("agent-day-weather", &[("weather", s.tr.text(&format!("task-weather-{word}"), None))]);
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "weather": word, "said": today.said }) })
}

pub fn add_event(s: &Session, args: &Args) -> Result<Answer, String> {
    // A leg (part E): in its appointment's projects, so its consent is the appointment's.
    if args.has("anchor") {
        return add_leg(s, args);
    }
    let title = args.needed_line("title")?;
    let start = args.moment("start")?.ok_or("“start” is needed.")?;
    let mut edit = EventEdit {
        title,
        location: args.line("location")?.unwrap_or_default(),
        notes: args.body("notes")?,
        end: args.moment("end")?.unwrap_or_else(|| start.clone()),
        start,
        all_day: args.flag("all_day")?,
        repeat: args.text("repeat")?.unwrap_or_default(),
        every: args.number("every", 1, 1, 99)? as u32,
        clock: args.clock("clock")?.unwrap_or_default(),
        // It counts as time for you when asked (docs/areas.md, "Time for you"): an appointment all the same.
        for_you: args.flag("for_you")?,
        ..EventEdit::default()
    };
    // Every other field (`fields`), over what the arguments say; `calendar` given as its
    // argument. A field given both ways is refused. A new event is in no project, unless
    // `fields` gives it projects open to agents.
    let (more, asked) = match super::fields::given(args)? {
        Some(given) => {
            let loaded = Loaded::read(&s.config);
            let consent = access::of(s, &loaded);
            let asked = super::fields::event_fields(s, &consent, None, None, &given, args, &mut edit)?;
            may_write(&consent, asked.1.projects.as_deref().unwrap_or_default())?;
            asked
        }
        None => {
            if !s.config.mcp.outside_projects() {
                return Err(access::OUTSIDE_CLOSED.into());
            }
            (serde_json::Map::new(), super::fields::EventAsked::default())
        }
    };
    let joined = args.joined(more);
    let args = &Args::of(&joined);
    // `moment` gave days as "2026-10-05" and times as "2026-10-05T09:00".
    let timed = |m: &str| m.contains('T');
    let backwards = if edit.all_day {
        if timed(&edit.start) || timed(&edit.end) {
            return Err("A whole-day event starts and ends on days, as 2026-10-05.".into());
        }
        edit.end.parse::<Date>().ok() < edit.start.parse::<Date>().ok()
    } else {
        if !timed(&edit.start) || !timed(&edit.end) {
            return Err("An event at a time starts and ends at times, as 2026-10-05T09:00; a day alone is all_day.".into());
        }
        edit.end.parse::<DateTime>().ok() < edit.start.parse::<DateTime>().ok()
    };
    if backwards {
        return Err("“end” comes before “start”.".into());
    }
    if !matches!(edit.repeat.as_str(), "" | "daily" | "weekly" | "monthly" | "yearly") {
        return Err(format!("“repeat” is daily, weekly, monthly or yearly; not “{}”.", one_line(&edit.repeat)));
    }
    let calendar = match args.text("calendar")? {
        Some(id) => vdir::collections(vdir::Kind::Calendars)
            .into_iter()
            .find(|c| format!("{}/{}", c.account, c.id) == id && !c.read_only && c.takes("VEVENT"))
            .ok_or_else(|| format!("No calendar “{}” takes events here (account/id).", one_line(&id)))?,
        None => agenda::default_calendar().ok_or_else(|| s.tr.text("dav-no-calendar", None))?,
    };
    let zone = sioul_core::zone::current();
    // Its times given here, kept on its own clock when one is given: the same instants.
    let when = if edit.start == edit.end { edit.start.clone() } else { format!("{} – {}", edit.start, edit.end) };
    let clock = edit.clock.clone();
    let edit = agenda::on_clock(edit, &clock, &zone);
    let text = agenda::new_event(&edit, &zone)?;
    // Its status, categories and projects, as `fields` asked.
    let text = if asked.is_empty() { text } else { asked.written(&text)? };
    let path = free_item(agenda::new_path(&calendar), || agenda::new_path(&calendar));
    vdir::write_item(&path, &text)?;
    super::items::say_in_window(s.say("agent-event-made", &[("title", one_line(&edit.title))]), vec![FileChange { path: path.clone(), before: None, after: Some(text.clone()) }]);
    let uid = agenda::event_ref(&text, &path.display().to_string(), &zone).map(|e| e.uid).unwrap_or_default();
    // The event exists from here: what fails after it is said beside it, never as an error an
    // agent would answer by making it again (review 6, R6-12).
    let mut unkept: Vec<String> = Vec::new();
    // What it is for, when said and not its agenda's (16u): the person's own file, never the event's.
    if let Some(area) = asked.area.as_ref().filter(|a| !a.is_empty() && **a != sioul_core::agendas::agenda_of(&calendar, &s.config).area.id())
        && !uid.is_empty()
        && let Err(e) = sioul_core::own_time::set(&sioul_core::own_time::default_path(), &uid, Some(sioul_core::own_time::Own { area: area.clone(), ..sioul_core::own_time::Own::default() }))
    {
        unkept.push(format!("The event was made, but what it is for was not kept: {e}"));
    }
    // Self-care or chore, when said (card-unity step 7): the person's own file, never the event's.
    if let Some(meaning) = asked.meaning.as_ref().filter(|m| !m.is_empty())
        && !uid.is_empty()
    {
        let path = sioul_core::own_time::default_path();
        let mine = sioul_core::own_time::load(&path).events.get(&uid).cloned().unwrap_or_default();
        if let Err(e) = sioul_core::own_time::set(&path, &uid, Some(sioul_core::own_time::Own { meaning: meaning.clone(), ..mine })) {
            unkept.push(format!("The event was made, but self-care or chore was not kept: {e}"));
        }
    }
    // The tasks to do before it (`fields.before`, creation design §6), tied once it exists.
    if let Some(before) = asked.before.as_ref().filter(|b| !b.is_empty())
        && !uid.is_empty()
    {
        let loaded = Loaded::read(&s.config);
        let consent = access::of(s, &loaded);
        match super::items::before_written(s, &consent, &loaded.events, &uid, before) {
            Ok(files) if !files.is_empty() => super::items::say_in_window(s.say("agent-event-changed", &[("title", one_line(&edit.title))]), files),
            Ok(_) => {}
            Err(e) => unkept.push(format!("The event was made, but its tasks to do before were not tied: {e}")),
        }
    }
    let uri = links::event_uri(&uid);
    let there = if edit.clock.is_empty() { String::new() } else { format!(" ({} – {} {})", edit.start, edit.end, edit.clock) };
    // Its hours in a time for you (docs/areas.md, "Time for you"): said once, for the agent to say; the event holds.
    let falls = if edit.for_you { String::new() } else { super::items::for_you_line(s, &edit.start, &edit.end, &edit.clock) };
    let mut text = format!("{}\n{} · {when}{there}  <{uri}>{}", s.tr.text("event-saved", None), edit.title, if falls.is_empty() { String::new() } else { format!("\n{falls}") });
    for line in &unkept {
        text = format!("{text}\n{line}");
    }
    // `for_you`: whether it counts as time for you itself, as written; `for_you_line`: the notice
    // that its hours fall in one of the settings' times for you ("" for one that counts as one).
    let mut data = json!({ "uid": uid, "uri": uri, "calendar": format!("{}/{}", calendar.account, calendar.id), "clock": edit.clock, "sent": false, "for_you": edit.for_you, "for_you_line": falls, "unkept": unkept });
    // Its path only when the file is there in clear (never inside the sealed store).
    if let Some(file) = clear_path(&path) {
        data["file"] = json!(file);
    }
    Ok(Answer { text, data })
}

/// A leg (part E): a ride or a walk before or after the appointment `anchor`,
/// moving with it; in its calendar when it can be written and is no Google
/// calendar (which may not keep a leg's lines), else in the calendar for new
/// events, said; in its projects; of a series, a series of its own (journeys
/// J4). Refused for an appointment that is a leg or a task's time block, one
/// kept from agents. A journey is an event of its own, never a step's time (the
/// owner's word of 22 December; review 21, R21-13.2): `step` is no argument of add_event,
/// refused before the tool runs (review 36 R36-7).
fn add_leg(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let found = super::items::find_event(&consent, &args.needed("anchor")?)?;
    super::items::may_change(&consent, &links::event_uri(&found.uid))?;
    let zone = sioul_core::zone::current();
    if sioul_core::anchors::parse(&found.text).is_some() || sioul_core::appointments::block_of(&found.text, "") {
        return Err("A leg belongs to an appointment: not to another leg, nor to a task's time block.".into());
    }
    let appointment = sioul_core::anchors::Followed::of(&found.text, &found.path, &zone).ok_or("This event's file does not read.")?;
    let side = match args.text("side")?.as_deref() {
        None | Some("before") => sioul_core::anchors::Side::Before,
        Some("after") => sioul_core::anchors::Side::After,
        Some(other) => return Err(format!("“side” is before or after; not “{}”.", one_line(other))),
    };
    let title = args.needed_line("title")?;
    let start = args.moment("start")?.ok_or("“start” is needed.")?;
    let end = args.moment("end")?.ok_or("“end” is needed for a leg.")?;
    if !start.contains('T') || !end.contains('T') || end.parse::<DateTime>().ok() <= start.parse::<DateTime>().ok() {
        return Err("A leg starts and ends at times, as 2026-10-05T09:00, its end after its start.".into());
    }
    let projects = agenda::event_ref(&found.text, &found.path.display().to_string(), &zone).map(|r| r.projects).unwrap_or_default();
    let edit = EventEdit { title, location: args.line("location")?.unwrap_or_default(), notes: args.body("notes")?, start, end, ..EventEdit::default() };
    let mut text = sioul_core::anchors::new_leg(&edit, &appointment, &projects, side, args.flag("timetable")?, &zone).map_err(|e| s.tr.text(&e, None))?;
    // Its way (journeys J1): a line of its own.
    if let Some(word) = args.text("way")?.filter(|w| !w.trim().is_empty()) {
        let way = sioul_core::anchors::Way::parse(&word).ok_or_else(|| format!("“way” is walk, bike, car, bus, train or other; not “{}”.", one_line(&word)))?;
        text = sioul_core::anchors::with_way(&text, Some(way)).ok_or("The leg's file does not read.")?;
    }
    // Never a Google calendar: it may not keep the leg's lines (D17's else, said).
    // Nor anybody else's shared agenda (journeys J1, the window's rule: review 21, R21-8).
    let google = |c: &sioul_core::vdir::Collection| sioul_core::capabilities::provider_of_collection(s.config.account(&c.account), c) == sioul_core::capabilities::Provider::Google;
    let calendar = sioul_core::anchors::leg_calendar(&found.calendar, agenda::default_calendar(), &sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars), &google).ok_or_else(|| s.tr.text("dav-no-calendar", None))?;
    let path = free_item(agenda::new_path(&calendar), || agenda::new_path(&calendar));
    let files = sioul_core::composed::Change { made: vec![(path.clone(), text.clone())], ..sioul_core::composed::Change::default() }.write()?;
    let uid = agenda::event_ref(&text, &path.display().to_string(), &zone).map(|e| e.uid).unwrap_or_default();
    let name = agenda::edit_of_text(&found.text, &zone).map(|e| e.title).unwrap_or_default();
    let word = if side == sioul_core::anchors::Side::Before { "leg-made" } else { "leg-made-after" };
    let line = s.say(word, &[("leg", one_line(&edit.title)), ("appointment", one_line(&name))]);
    super::items::say_in_window(line.clone(), files);
    let elsewhere = if calendar.dir != found.calendar.dir { format!("\nIn {}: the appointment's calendar does not take it.", calendar.label(&s.config, &s.tr)) } else { String::new() };
    Ok(Answer { text: format!("{line}{elsewhere}  <{}>", links::event_uri(&uid)), data: json!({ "uid": uid, "uri": links::event_uri(&uid), "leg_of": links::event_uri(&found.uid), "calendar": format!("{}/{}", calendar.account, calendar.id), "sent": false }) })
}

/// The folder new notes go into: the configuration's, else "notes" (as the window does).
fn notes_folder(s: &Session) -> String {
    s.config.notes_folder.clone().filter(|f| !f.trim().is_empty()).unwrap_or_else(|| "notes".into())
}

/// A name Windows keeps for a device, whatever comes after its first dot
/// ("CON", "nul.md", "COM1"): a file or a folder of that name is no file there.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_lowercase();
    let numbered = |prefix: &str| stem.strip_prefix(prefix).is_some_and(|n| n.len() == 1 && n != "0" && n.chars().all(|c| c.is_ascii_digit()));
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul" | "conin$" | "conout$") || numbered("com") || numbered("lpt")
}

/// The folder an agent asked for, as a folder of the notes: relative, inside,
/// each name one that every system can hold (no drive as "C:", no device as
/// "CON", no name ending with a dot or a space), no hidden folder.
fn notes_folder_asked(asked: &str) -> Result<String, String> {
    let wrong = || format!("“folder” is a folder inside the notes, as admin/letters; not “{}”.", one_line(asked));
    if asked.starts_with(['/', '\\']) {
        return Err(wrong());
    }
    let folder = notes::normalize(asked).ok_or_else(wrong)?;
    let fits = |part: &str| !(part.starts_with('.') || part.ends_with(['.', ' ']) || part.contains(['<', '>', ':', '"', '|', '?', '*']) || part.chars().any(char::is_control) || reserved(part));
    if folder.split('/').all(fits) { Ok(folder) } else { Err(wrong()) }
}

/// Whether a folder of the notes is reached without a link: a symbolic
/// link or a junction on its way would take the note out of the notes.
fn inside_notes(root: &Path, folder: &str) -> bool {
    let mut at = root.to_path_buf();
    for part in folder.split('/') {
        at.push(part);
        match crate::files::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => return false,
            Ok(_) => {}
            // Not made yet: `notes::write` makes it, inside.
            Err(_) => return true,
        }
    }
    true
}

/// The title a note's file is named after: at most 120 bytes of it (a file
/// name holds 255, and a number may follow), and never a name Windows keeps.
fn file_title(title: &str) -> String {
    let mut name = String::new();
    for c in title.chars() {
        if name.len() + c.len_utf8() > 120 {
            break;
        }
        name.push(c);
    }
    if reserved(notes::file_name(&name).trim_end_matches(".md")) { format!("_{name}") } else { name }
}

pub fn add_note(s: &Session, args: &Args) -> Result<Answer, String> {
    let title = args.needed_line("title")?;
    let mut body = args.body("body")?;
    let root = s.config.notes_root_path().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let folder = match args.text("folder")? {
        Some(asked) => notes_folder_asked(&asked)?,
        None => notes_folder(s),
    };
    if !inside_notes(&root, &folder) {
        return Err(format!("“{}” leads out of the notes folder (a link): the note is not written there.", one_line(&folder)));
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let links = known_all(&loaded.world(), &consent, &args.list("links")?)?;
    // In the projects whose files hold its folder, and those it is tied to.
    let mut projects: Vec<String> = consent.note_projects(&format!("{folder}/{}", notes::file_name(&file_title(&title)))).into_iter().collect();
    projects.extend(projects_among(&links));
    may_write(&consent, &projects)?;
    // The title is written as the heading: a body starting with it again keeps one.
    if let Some(rest) = body.trim_start().strip_prefix(&format!("# {title}")).filter(|r| r.is_empty() || r.starts_with('\n')) {
        body = rest.trim_start().to_string();
    }
    // Its free name found and taken under the notes' lock: the window making a note of that title at once makes another.
    let path = notes::create(&root, &folder, &file_title(&title), &notes::new_text(&title, &[("links", links.clone())], &body))?;
    let uri = notes::uri_of(&path);
    let text = format!("{}\n{title}  <{uri}>", s.say("ui-saved", &[("path", path.clone())]));
    Ok(Answer { text, data: json!({ "uri": uri, "path": path, "links": links }) })
}

/// A draft invoice, only when the person asked for one (`draft_invoice`):
/// of a project's unbilled time, with lines of its own, or both; never
/// issued, sent nor paid here: a number and money are the person's. A
/// closed project's time is refused, as everywhere.
pub fn draft_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::invoice::{self, Line, Nature, life};
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let today = sioul_core::zone::now().date();
    // What the settings leave unsaid, from the person's own page (docs/persons.md, "Defaults").
    let settings = &life::with_household(&s.config.invoice, &sioul_core::persons::here().me());
    let project = match args.line("project")? {
        Some(asked) => {
            let id = asked.strip_prefix("sioul:project/").map(sioul_core::notes::decode).unwrap_or_else(|| asked.clone());
            Some(loaded.projects.iter().find(|p| p.id == id).cloned().ok_or_else(|| format!("No project “{}”.", one_line(&asked)))?)
        }
        None => None,
    };
    may_write(&consent, &project.iter().map(|p| p.id.clone()).collect::<Vec<_>>())?;
    let root = s.config.records_root();
    let clients = root.as_deref().and_then(|r| sioul_core::clients::Clients::load(r).ok()).unwrap_or_default();
    let reference = args.line("client")?.or_else(|| project.as_ref().and_then(|p| p.client.clone())).unwrap_or_default();
    let mut draft = life::for_client(settings, &reference, &clients, &loaded.contacts, s.tr.language(), today);
    let from_time = if args.has("from_time") { args.flag("from_time")? } else { project.is_some() };
    if let Some(project) = &project {
        draft.project = project.id.clone();
        draft.project_title = project.title.clone();
        if from_time {
            let entries = sioul_core::timereport::entries(&sioul_core::timelog::sessions(), &loaded.tasks, &loaded.projects, &sioul_core::zone::current());
            let records = invoice::all_in(&invoice::folder());
            // Never time a draft holds already, nor time taken out of one of the project's drafts (R15).
            let entries = life::untaken(entries, &invoice::drafts_in(&invoice::folder()), &project.id);
            if let Some(timed) = life::from_time(&entries, project, draft.clone(), &records, settings, today) {
                draft = timed;
            }
        }
    }
    let issuer = life::issuer_on(settings, today);
    for given in args.raw("lines").and_then(serde_json::Value::as_array).into_iter().flatten() {
        let description = given["description"].as_str().map(str::trim).filter(|d| !d.is_empty()).ok_or("Each line has a “description”.")?;
        let price = given["price"].as_f64().filter(|p| p.is_finite() && p.abs() < 1e9).ok_or("Each line has a “price”, a number.")?;
        // EN 16931 takes no unit price below zero (BR-27): less to pay is a credit note, made from the invoice.
        if price < 0.0 {
            return Err(format!("“{}”: a price below zero is no invoice line. Bill what is done; a credit note answers an invoice issued.", one_line(description)));
        }
        let quantity = given["quantity"].as_f64().filter(|q| q.is_finite() && *q > 0.0 && *q < 1e9).unwrap_or(1.0);
        // UN/ECE Recommendation 20's codes Sioul offers, from a code or a word ("hrs", "jours"); any other refused.
        let unit = match given["unit"].as_str().map(str::trim).filter(|u| !u.is_empty()) {
            None => "C62",
            Some(word) => invoice::units::code(word).ok_or_else(|| format!("“{}”: no unit Sioul knows. Use HUR (an hour), MIN, DAY, C62 (a unit), MON, KMT or LS (a lump sum).", one_line(word)))?,
        };
        let nature = if given["goods"].as_bool().unwrap_or(false) { Nature::Goods } else { Nature::Service };
        let (category, rate) = life::default_tax(&issuer, &draft.client, nature, today);
        let line = Line { quantity: (quantity * 1000.0).round() as i64, unit: unit.to_string(), price: sioul_core::money::Money::from_units(price).cents(), base: 1, nature, ..Line::of_time(description, 0, 0, &category, rate) };
        draft.lines.push(line);
    }
    if draft.lines.is_empty() {
        return Err(if project.is_some() { s.tr.text("invoice-nothing", None) } else { "Nothing to bill: give `lines`, or a `project` with time not billed yet.".into() });
    }
    // The service's day or period, when the person said it; else the day of issue.
    if let Some(from) = args.date("service_from")? {
        draft.period_from = from.to_string();
        draft.period_to = args.date("service_to")?.unwrap_or(from).to_string();
        draft.period_default = false;
    }
    life::refresh(&mut draft, settings, today);
    let saved = invoice::save_draft(&invoice::folder(), &draft)?;
    let missing: Vec<String> = life::checks(&saved, settings, today, &invoice::all_in(&invoice::folder())).into_iter().map(|c| format!("{} {}", if c.required { "Needed before issuing:" } else { "Worth adding:" }, c.text)).collect();
    let mut text = format!("Draft {} kept: {} · {}. Nothing is numbered: the person issues it from Sioul.", saved.draft, one_line(saved.client.first_line()), s.tr.money_in(saved.total(), &saved.currency));
    for line in &missing {
        text.push('\n');
        text.push_str(&one_line(line));
    }
    Ok(Answer { text, data: json!({ "draft": saved.draft, "client": saved.client.first_line(), "amount": s.tr.money_in(saved.total(), &saved.currency), "lines": saved.lines.len(), "missing": missing }) })
}

/// The account a message goes out from: the one asked or the message's,
/// else the first by priority, among those Sioul sends from.
pub(super) fn sender<'a>(s: &'a Session, asked: Option<&str>) -> Result<&'a Account, String> {
    if let Some(id) = asked {
        return s.config.account(id).filter(|a| a.syncs()).ok_or_else(|| s.say("account-unknown", &[("id", one_line(id))]));
    }
    s.config.accounts.iter().filter(|a| a.syncs()).min_by_key(|a| a.priority).ok_or_else(|| s.tr.text("mail-no-account", None))
}

/// A draft's text: needed, and in Markdown; left out only with a ready sentence (`phrase`).
fn draft_body(args: &Args) -> Result<String, String> {
    let body = args.body("body")?;
    if body.trim().is_empty() && args.line("phrase")?.is_none() {
        return Err("“body” is needed: the text of the draft, in Markdown.".into());
    }
    Ok(body)
}

/// The person's ready sentence and sheet put in a mail (`kit`), before its signature is looked
/// for: the sentence filled for it, the sheet attached. What is left to fill, given back.
fn from_kit(s: &Session, args: &Args, loaded: &Loaded, consent: &sioul_core::consent::Consent, draft: &mut Draft) -> Result<Vec<&'static str>, String> {
    let phrase = super::kit::asked(s, args, consent)?;
    let inserts = sioul_core::phrases::Inserts::own(&s.config, &draft.account).of_draft(draft, loaded, sioul_core::zone::now().date(), &s.tr);
    let (body, missing) = super::kit::with(&draft.body, phrase.as_deref(), &inserts);
    draft.body = body;
    let me = super::written::profile(s);
    if let Some((name, pdf)) = super::kit::sheet(s, args, consent, &draft.account, &super::written::context(s, &me))? {
        draft.attachments.push(sioul_core::handed::Incoming::here().keep(&name, &pdf)?);
    }
    Ok(missing)
}

/// A recipient as the agent wrote it, checked: one address
/// ("jane@example.org", or "Jane <jane@example.org>"), and a name that can
/// neither hold another address nor pass for one, nor break a header.
pub(super) fn recipient(entry: &str) -> Result<String, String> {
    let entry = entry.trim();
    let wrong = || format!("“{}” is not one address: jane@example.org, or Jane <jane@example.org>.", one_line(entry));
    let address = compose::address_of(entry).filter(|_| !entry.chars().any(char::is_control)).ok_or_else(wrong)?;
    let (local, domain) = address.split_once('@').ok_or_else(wrong)?;
    let plain = |part: &str| !part.is_empty() && !part.chars().any(|c| c.is_whitespace() || matches!(c, '@' | ',' | ';' | '<' | '>' | '"' | '(' | ')' | '[' | ']' | '\\'));
    let name = entry.rfind('<').map_or("", |at| entry[..at].trim());
    if !plain(local) || !plain(domain) || name.contains(['<', '>', '@', '"', ',', ';']) {
        return Err(wrong());
    }
    Ok(entry.to_string())
}

/// A draft saved, said as the window says it, with what it holds. Saved
/// under a name no other draft has: never over another one. Its subject as
/// mail is given to agents (`mask::message`, with `excerpt`, the text of the
/// message answered): "Re: 482913 is your verification code" gives no code.
fn draft_saved(s: &Session, draft: &Draft, excerpt: &str, missing: &[&'static str]) -> Result<Answer, String> {
    draft.save()?;
    let uri = links::draft_uri(&draft.id);
    let subject = super::mask::message_as(&sioul_core::words::Words::of(&s.config), &draft.subject, excerpt, super::mask::of(s)).0;
    let mut text = format!(
        "{}\nTo: {}\nSubject: {}\n<{uri}>\n(Not sent: the person reads it in Sioul's window and sends it themselves.)",
        s.tr.text("compose-kept", None),
        draft.to.iter().chain(&draft.cc).map(|r| one_line(r)).collect::<Vec<_>>().join(", "),
        one_line(&subject)
    );
    let mut data = json!({ "id": draft.id, "uri": uri, "account": draft.account, "to": draft.to, "cc": draft.cc, "subject": subject, "encrypt": draft.encrypt, "sent": false });
    super::kit::say(s, missing, &mut text, &mut data);
    Ok(Answer { text, data })
}

/// A new draft's own name, one no draft has yet.
pub(super) fn free_draft(draft: &mut Draft) {
    while draft.path().present() {
        draft.id = Draft::new(&draft.account).id;
    }
}

pub fn draft_reply(s: &Session, args: &Args) -> Result<Answer, String> {
    let path = read::find_message(s, &args.needed("message")?)?.path;
    let body = draft_body(args)?;
    // Mail kept from agents is not answered by one: a blocked sender, hostile mail to a shielded address.
    let (judged, _) = read::judged(s, &path)?;
    if judged.lane == Lane::Hostile {
        return Err("This message is hostile mail to a shielded address: Sioul keeps it from agents. The person can answer it from the window, if they choose to.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    // Mail kept from agents is not answered by one.
    if !consent.allows_mail(judged.card.message_id.as_deref(), Some(&judged.card)) {
        return Err(access::kept("This message"));
    }
    let kind = if args.flag("reply_all")? { DraftKind::ReplyAll } else { DraftKind::Reply };
    let links = known_all(&loaded.world(), &consent, &args.list("links")?)?;
    let (own_account, _) = read::place_of(&s.config, &path);
    let account = s.config.account(&own_account).filter(|a| a.syncs()).map_or_else(|| sender(s, None), Ok)?;
    let mut draft = compose::answer(&path, kind, &account.id, &crate::mail::own_addresses(s)).ok_or_else(|| s.tr.text("mail-message-gone", None))?;
    free_draft(&mut draft);
    // A copy of the message answered stays with the draft: it may be archived before the answer leaves.
    draft.keep_original()?;
    draft.body = body;
    draft.links = links;
    let missing = from_kit(s, args, &loaded, &consent, &mut draft)?;
    draft.quote_plain = sioul_core::standing::plain_when_quoted(sioul_core::spam::labels::said_word(&judged.card), sioul_sync::mailbox::folder_of(account, &path).map(|f| f.role), &judged.lane);
    sioul_core::mailsign::sign_below(&mut draft, Some(account));
    // An answer to encrypted mail is encrypted too; the window says when it cannot be.
    let encrypted = read::encrypted_at(&path, &judged.card);
    draft.encrypt = encrypted;
    draft_saved(s, &draft, &judged.card.words_start(), &missing)
}

pub fn draft_message(s: &Session, args: &Args) -> Result<Answer, String> {
    let to = args.list("to")?.iter().map(|entry| recipient(entry)).collect::<Result<Vec<_>, _>>()?;
    let cc = args.list("cc")?.iter().map(|entry| recipient(entry)).collect::<Result<Vec<_>, _>>()?;
    if to.is_empty() {
        return Err("“to” is needed: who it goes to.".into());
    }
    let subject = args.needed_line("subject")?;
    let body = draft_body(args)?;
    let account = sender(s, args.text("account")?.as_deref())?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let links = known_all(&loaded.world(), &consent, &args.list("links")?)?;
    // A new message is in the projects it is tied to; in none, outside them.
    may_write(&consent, &projects_among(&links))?;
    let mut draft = Draft::new(&account.id);
    free_draft(&mut draft);
    draft.to = to;
    draft.cc = cc;
    draft.subject = subject;
    draft.body = body;
    draft.links = links;
    let missing = from_kit(s, args, &loaded, &consent, &mut draft)?;
    sioul_core::mailsign::sign_below(&mut draft, Some(account));
    draft_saved(s, &draft, "", &missing)
}

/// Writes what makes a tie: a note through the notes, a task or an event as an item of its collection.
fn rewrite(s: &Session, change: &links::Rewrite) -> Result<(), String> {
    match change.kind {
        Kind::Note => {
            let root = s.config.notes_root_path().ok_or_else(|| s.tr.text("error-no-store", None))?;
            let path = change.path.strip_prefix(&root).map_err(|_| format!("{}: outside the notes", change.path.display()))?;
            notes::write(&root, &path.to_string_lossy().replace('\\', "/"), &change.text).map(|_| ())
        }
        _ => vdir::write_item(&change.path, &change.text),
    }
}

/// Ties two addresses already checked (`known`), as the window's Link does:
/// in the task, the event or the note when one can hold it; else in Sioul's
/// own file. Worked out and written with the notes' lock held, that file
/// read again first: the window writing the same note meanwhile loses
/// nothing. Returns the file written (its path), and its change, for Undo:
/// none when the tie was there already.
pub(super) fn tie(s: &Session, loaded: &Loaded, from: &str, to: &str) -> Result<(String, Option<FileChange>), String> {
    notes::with_lock(|| -> Result<(String, Option<FileChange>), String> {
        match loaded.tie(from, to, &sioul_core::zone::now()) {
            Some(change) => {
                let before = crate::files::read_to_string(&change.path).ok();
                rewrite(s, &change)?;
                let made = FileChange::of(&change.path, before);
                Ok((change.path.display().to_string(), (made.before != made.after).then_some(made)))
            }
            None => {
                let path = LocalLinks::default_path();
                let before = crate::files::read_to_string(&path).ok();
                let added = LocalLinks::add_all(&path, &[links::Edge { from: from.to_string(), to: to.to_string(), how: "link".into() }])?;
                Ok((path.display().to_string(), added.then(|| FileChange::of(&path, before))))
            }
        }
    })
}

pub fn link(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let (from, to) = (known(&world, &consent, &args.needed("from")?)?, known(&world, &consent, &args.needed("to")?)?);
    if from == to {
        return Err("A thing is not tied to itself.".into());
    }
    // A text: one the person's texts hold, of a conversation open to agents, named by whom it is with.
    let name = |uri: &str| -> Result<String, String> { if sioul_core::links::kind_of(uri) == Kind::Text { super::phone::text_named(s, uri) } else { Ok(shown_title(s, &world, uri)) } };
    let (from_name, to_name) = (name(&from)?, name(&to)?);
    // Its label and relation (`fields`, the standing rule of 12 December 2026), checked before anything is written.
    let asked = match super::fields::given(args)? {
        Some(given) => tie_asked(&loaded, &from, &to, &given)?,
        None => None,
    };
    // A tie a LINK line holds already, given a label or a relation: that line alone is written again.
    let (mut written, change) = if asked.is_some() && loaded.tie_link(&from, &to).is_some() { (String::new(), None) } else { tie(s, &loaded, &from, &to)? };
    let made = change.is_some();
    let mut files: Vec<FileChange> = change.into_iter().collect();
    if let Some((label, rel)) = &asked {
        // In the LINK line that holds the tie, as it is now that it is written.
        let fresh = Loaded::read(&s.config);
        let now = sioul_core::zone::now();
        let labelled = notes::with_lock(|| -> Result<Option<FileChange>, String> {
            let Some(line) = fresh.relabel(&from, &to, label, rel, &now) else { return Ok(None) };
            let before = crate::files::read_to_string(&line.path).ok();
            rewrite(s, &line)?;
            Ok(Some(FileChange::of(&line.path, before)))
        })?;
        match labelled {
            // One change per file, for one Undo: as it was before the tie, as it is now.
            Some(change) if written.is_empty() => {
                written = change.path.display().to_string();
                files.push(change);
            }
            Some(change) => match files.iter_mut().find(|f| f.path == change.path) {
                Some(first) => first.after = change.after,
                None => files.push(change),
            },
            None => return Err("The tie was made, but no line of a task or an event holds it to take a label: it stays without one.".into()),
        }
    }
    files.retain(|f| f.before != f.after);
    let text = s.say("link-made", &[("title", one_line(&to_name))]);
    // Said in the window with Undo, as every write of an agent's (R9 of the field audit, 12 December 2026).
    if !files.is_empty() {
        let (from_title, to_title) = (one_line(&from_name), one_line(&to_name));
        let line = if made { s.say("agent-tied", &[("from", from_title), ("to", to_title)]) } else { s.say("agent-tie-changed", &[("from", from_title), ("to", to_title)]) };
        super::items::say_in_window(line, files);
    }
    let fields = super::kept::tie_record(&Loaded::read(&s.config), &from, &to, "");
    Ok(Answer { text, data: json!({ "from": from, "to": to, "written_in": written, "fields": fields }) })
}

/// The label and the relation `fields` asks of a tie (`link`), checked
/// before anything is written: none when they are as the tie has them; a
/// tie that no task's or event's LINK line would hold (Sioul's own file, a
/// note's front matter, a contact's or a project's line) takes none; a
/// relation is a word or an address (RFC 8288), never the pairing's own.
fn tie_asked(loaded: &Loaded, from: &str, to: &str, given: &serde_json::Map<String, serde_json::Value>) -> Result<Option<(String, String)>, String> {
    let record = super::kept::tie_record(loaded, from, to, "");
    let changed = super::fields::changed("link", &record, given)?;
    if changed.is_empty() {
        return Ok(None);
    }
    let text_of = |key: &str| -> Result<String, String> {
        match changed.get(key).or_else(|| record.get(key)) {
            Some(serde_json::Value::String(text)) => Ok(one_line(text.trim())),
            Some(serde_json::Value::Null) | None => Ok(String::new()),
            Some(_) => Err(format!("“{key}” is a text.")),
        }
    };
    let (label, rel) = (text_of("label")?, text_of("rel")?);
    let rel = if rel.is_empty() { "related".to_string() } else { rel };
    if rel.chars().any(char::is_whitespace) || sioul_core::pairs::is_pair_link(&Link { uri: String::new(), label: String::new(), rel: rel.clone() }) {
        return Err(format!("“rel” is a relation, a word (related, describedby, via) or an address, never a task's pairing with its appointment (attach_to_event makes that); not “{}”.", one_line(&rel)));
    }
    // Held in a LINK line already, or about to be: the line the tie would be written as.
    let now = sioul_core::zone::now();
    let world = loaded.world();
    let held = loaded.tie_link(from, to).is_some()
        || loaded.tie(from, to, &now).is_some_and(|planned| [from, to].iter().any(|other| links::relabelled(&world, planned.kind, &planned.text, &world.canonical(other), &label, &rel, &now).is_some()));
    if !held {
        return Err("This tie is kept where no label nor relation is written (Sioul's own links file, a note's front matter, a contact's or a project's line): only a task's or an event's link holds them. Nothing was changed.".into());
    }
    Ok(Some((label, rel)))
}

/// What a thing is called where a tie is said: its title, a message's subject as an agent reads it.
fn shown_title(s: &Session, world: &World, uri: &str) -> String {
    let tied = world.describe(uri);
    if tied.kind == Kind::Mail { read::mail_shown(s, read::Shield::of(&s.config).as_ref(), Path::new(&tied.key), &tied.title, "").0 } else { tied.title }
}

/// Undoes a tie between two addresses already checked (`known`), as the
/// window's Unlink does (`work::unlink`): wherever it is written, a task's
/// or an event's line, a note's front matter (read again and written with the
/// notes' lock held), Sioul's own file. A tie written in a meeting with
/// others stays; a step, a wait, a guest or a link in a note's text are
/// changed where they are, and said. Each file changed said in the window,
/// with Undo.
pub fn unlink(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let (from, to) = (known(&world, &consent, &args.needed("from")?)?, known(&world, &consent, &args.needed("to")?)?);
    if from == to {
        return Err("A thing is not tied to itself.".into());
    }
    let now = sioul_core::zone::now();
    let kept = loaded.kept_in_meeting(&from, &to);
    let mut files: Vec<FileChange> = notes::with_lock(|| -> Result<Vec<FileChange>, String> {
        let mut files = Vec::new();
        for change in loaded.untie(&from, &to, &now) {
            let before = crate::files::read_to_string(&change.path).ok();
            rewrite(s, &change)?;
            files.push(FileChange::of(&change.path, before));
        }
        Ok(files)
    })?;
    let path = LocalLinks::default_path();
    let before = crate::files::read_to_string(&path).ok();
    if LocalLinks::change(&path, |local| local.untie(&world, &from, &to))? {
        files.push(FileChange::of(&path, before));
    }
    files.retain(|f| f.before != f.after);
    if !files.is_empty() {
        super::items::say_in_window(s.say("agent-untied", &[("from", one_line(&shown_title(s, &world, &from))), ("to", one_line(&shown_title(s, &world, &to)))]), files);
        let text = if kept { format!("{} {}", s.tr.text("link-undone", None), s.tr.text("link-kept-in-meeting", None)) } else { s.tr.text("link-undone", None) };
        return Ok(Answer { text, data: json!({ "from": from, "to": to, "undone": true, "sent": false }) });
    }
    // Nothing undone: written in a meeting with others, or elsewhere (a step, a wait, a guest, a note's text): said.
    let word = if kept {
        "link-kept-in-meeting"
    } else {
        match world.related(&from).into_iter().find(|r| r.uri == to).map(|r| r.how).unwrap_or_default().as_str() {
            "waits-for" | "unblocks" | "part-of" | "step" => "link-is-plan",
            "mentions" | "mentioned-by" => "link-in-text",
            "contact" | "involves" => "link-is-guest",
            _ => "link-not-found",
        }
    };
    Ok(Answer { text: s.tr.text(word, None), data: json!({ "from": from, "to": to, "undone": false, "sent": false }) })
}
