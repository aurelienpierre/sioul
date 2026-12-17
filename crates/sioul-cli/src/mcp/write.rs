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
    if !matches!(action.as_str(), "add" | "edit" | "set_on" | "set_stays") {
        return Err("action is add, edit, set_on or set_stays.".into());
    }
    let now = jiff::Timestamp::now().as_second();
    let path = store::path();
    let projects = s.config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok());
    let mut consent = Consent::new(&projects.as_ref().map(|p| p.projects.clone()).unwrap_or_default(), s.config.mcp.outside_projects);
    // The rules about texts follow the texts' switch, as the texts do (review of rules-3-4, B4).
    consent.calls = s.config.mcp.texts;
    // A rule naming a budget is kept as that budget is, its links to projects counted.
    access::tie_budgets(s, &mut consent);
    let existing = Rules::load(&path).map_err(|e| format!("The rules cannot be read: {e}"))?;
    // A stored rule an agent may reach; one kept from it, or unknown here, answers as none.
    let stored = |id: &str| existing.get(id).filter(|rule| access::rule_open(rule, &consent)).cloned().ok_or_else(|| format!("Sioul has no rule “{}”.", one_line(id)));
    let names = sioul_core::wiring::words::Names::load(&s.config, projects.as_ref(), &existing);

    if action == "set_stays" {
        return budget_mail_stays(s, args, &consent);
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
            return Err("An agent does not turn a rule on: the person turns it on in Sioul's Rules page, after its preview.".into());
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

/// Why an agent may not turn a preset of Sioul's own on (`on`) or off, in a
/// sentence; none when it may (14 December 2026). Only a preset the rules'
/// engine runs, whose switch is its own (`[presets.<id>]`); one its module
/// keeps has that module's setting for a switch, the person's. Never on, a
/// preset that sends mail (the automatic reply): nothing sends mail without
/// the person's act.
pub(super) fn preset_switch_refusal(preset: &sioul_core::wiring::declare::Preset, on: bool) -> Option<String> {
    if preset.runs != "engine" {
        return Some(format!("preset:{} is kept by its own module: its switch is a setting of the person's, in Sioul's Rules page.", preset.id));
    }
    if on && (preset.rule.then.kind.as_str(), preset.rule.then.action.as_str()) == ("message", "auto-reply") {
        return Some(format!("preset:{} sends mail: an agent never turns it on. The person turns it on in Sioul's Rules page.", preset.id));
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
    if let Some(why) = preset_switch_refusal(&preset, on) {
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

/// The settings an agent may read and change through `edit_config`, each
/// with why it is safe (review of 8 December 2026, B1): how Sioul looks and
/// how it counts a day, nothing that reaches a server, a secret, a path, a
/// format, what reaches the person, a pause, health or consent. Every other
/// key is refused, one added to Sioul tomorrow included, until it is written
/// here with its reason. A key is a leaf, never a table (a table set whole
/// would drop the keys it holds).
pub(super) const AGENT_EDITABLE: &[(&str, Takes, &str)] = &[
    ("language", Takes::OneOf(&["en", "fr"]), "The language Sioul speaks; nothing leaves this computer."),
    ("theme", Takes::OneOf(&["light", "dark"]), "Sioul's light or dark look."),
    ("reading.family", Takes::Text, "The font of long text."),
    ("reading.size", Takes::Whole(8, 40), "The size of long text."),
    ("reading.spacing", Takes::Number(1.0, 3.0), "The line height of long text."),
    ("mail.threads", Takes::Bool, "Whether folders show mail by conversation."),
    ("tasks.estimate", Takes::Whole(1, 600), "The minutes counted for a task without an estimate."),
    ("planning.window_days", Takes::Whole(14, 90), "How many past days the planning learns from."),
    ("planning.pace", Takes::OneOf(&["adaptive", "steady"]), "Whether the plan follows each change at once (adaptive) or keeps today's order as first planned (steady); it moves nothing in the agenda and reaches no one."),
    ("agenda.day_start", Takes::Whole(0, 23), "The hour the day planning opens on."),
    ("agenda.between", Takes::Whole(0, 240), "The minutes kept between two events."),
    ("agenda.new_event", Takes::Whole(5, 1440), "The minutes a new event lasts."),
    // The switches of Sioul's own rules that follow a task or an appointment (phase 12, docs/rules.md):
    // each acts on the person's own tasks and appointments, never on a meeting with others, with Undo.
    ("presets.bigger-task-closes.on", Takes::Bool, "Whether a bigger task without an estimate of its own is done by itself once its last step is done (one of Sioul's rules, on the Rules page)."),
    ("presets.preparation-set-aside.on", Takes::Bool, "Whether the steps that prepared an appointment are set aside by themselves once it is over, its task closed (one of Sioul's rules, on the Rules page)."),
    ("presets.paired-task-follows.on", Takes::Bool, "Whether the tasks paired with an appointment and its journeys follow it by themselves when it moves (one of Sioul's rules, on the Rules page)."),
    ("presets.time-blocks-end-done.on", Takes::Bool, "Whether a task done frees its time blocks by itself: those to come taken out, the one under way ended (one of Sioul's rules, on the Rules page)."),
    ("presets.time-blocks-end-aside.on", Takes::Bool, "Whether a task set aside frees its time blocks by itself: those to come taken out, the one under way ended (one of Sioul's rules, on the Rules page)."),
    // A turn of a task that comes back skipped (phase 13): the person's own tasks, with Undo.
    ("presets.turn-skipped-skips-waiters.on", Takes::Bool, "Whether what waited for a turn that was skipped skips its own turn too, by itself (one of Sioul's rules, on the Rules page)."),
    ("presets.turn-skipped-frees-first.on", Takes::Bool, "Whether what a skipped turn waited for becomes optional that day, still offered and never planned, when nothing else waits for it (one of Sioul's rules, on the Rules page)."),
    // An invoice issued at another service, brought by an extension (phase 14): its ties and its client's billing details, with Undo.
    ("presets.external-invoice-client.on", Takes::Bool, "Whether an invoice from another service is tied by itself to the client its customer's details prove (one of Sioul's rules, on the Rules page)."),
    ("presets.external-invoice-project.on", Takes::Bool, "Whether an invoice from another service is tied by itself to its client's one open project (one of Sioul's rules, on the Rules page)."),
    ("presets.external-invoice-event.on", Takes::Bool, "Whether an invoice from another service is tied by itself to its client's one appointment on the days it bills (one of Sioul's rules, on the Rules page)."),
    ("presets.external-invoice-billing.on", Takes::Bool, "Whether a client's empty address and identifiers are filled by themselves from what another service says of that customer (one of Sioul's rules, on the Rules page)."),
    ("weather.air_quality", Takes::Bool, "Whether the weather shows the air quality; on, the air's forecast is asked of Open-Meteo, which already has the weather's place for the weather."),
];

/// The fields of each mail account an agent may read and change, as
/// `account.<id>.<field>` (the person's standing rule of 12 December 2026:
/// every field of what they opened ships with MCP; review of the second
/// build, SF8), each with what it does. None makes anything on a server: a
/// folder for forged mail is one the server has already (`forged::choose`).
pub(super) const AGENT_EDITABLE_ACCOUNT: &[(&str, Takes, &str)] = &[
    ("forged_folder", Takes::Text, "The folder of that address forged mail goes into when the person says a message is forged: one its server has, with no other purpose, by its server name or as it reads; \"\" for none. Never made here: the person makes one in Sioul. Choosing it moves nothing by itself."),
    ("forged_move", Takes::Bool, "Whether forged mail of that address moves into its folder by itself as it arrives, on the devices that share the part Spam filter (off unless the person turns it on)."),
    ("mark_phishing", Takes::Bool, "Whether a message the person says is forged is also marked $Phishing on the server, for other mail apps (off unless the person turns it on)."),
];

/// The account and the field of a key `account.<id>.<field>` of
/// `AGENT_EDITABLE_ACCOUNT`, among the mail accounts of `config`; what it takes.
fn account_key<'a>(config: &'a sioul_core::config::Config, key: &str) -> Option<(&'a Account, &'static str, Takes)> {
    let (id, field) = key.strip_prefix("account.")?.rsplit_once('.')?;
    let (field, takes, _) = AGENT_EDITABLE_ACCOUNT.iter().find(|(f, _, _)| *f == field)?;
    Some((config.account(id).filter(|a| a.syncs())?, *field, *takes))
}

/// The keys `account.<id>.<field>` of each mail account of `config`, the
/// fields Sioul's catalogue declares (`account[].<field>`), with what each
/// takes and why.
fn account_keys(config: &sioul_core::config::Config, declared: &[String]) -> Vec<(String, Takes, &'static str)> {
    config
        .accounts
        .iter()
        .filter(|a| a.syncs())
        .flat_map(|a| AGENT_EDITABLE_ACCOUNT.iter().filter(|(field, _, _)| declared.iter().any(|d| *d == format!("account[].{field}"))).map(move |(field, takes, why)| (format!("account.{}.{field}", a.id), *takes, *why)))
        .collect()
}

/// The values of the account fields agents read (`AGENT_EDITABLE_ACCOUNT`)
/// in a configuration's text, by `account.<id>.<field>` (null: unset,
/// Sioul's default), for the mail accounts of `config`: never anything
/// else of an account (its address, its server, its folders on disk).
fn account_values(text: &str, config: &sioul_core::config::Config) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("config.toml cannot be read as TOML: {e}"))?;
    let tables: Vec<&toml::Table> = table.get("account").and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_table).collect();
    let mut values = serde_json::Map::new();
    for account in config.accounts.iter().filter(|a| a.syncs()) {
        let written = tables.iter().find(|t| t.get("id").and_then(toml::Value::as_str) == Some(account.id.as_str()));
        for (field, _, _) in AGENT_EDITABLE_ACCOUNT {
            let value = written.and_then(|t| t.get(*field)).and_then(|v| serde_json::to_value(v).ok()).unwrap_or(serde_json::Value::Null);
            values.insert(format!("account.{}.{field}", account.id), value);
        }
    }
    Ok(values)
}

/// One field of a mail account written (`config::set_value`, its table
/// found by its id), said in the window with Undo as every setting an agent
/// changes (`set_and_say`). A folder for forged mail chosen: the folders kept
/// here take its role at once, as Sioul's own choice does.
pub(super) fn set_account_and_say(path: &Path, account: &Account, field: &str, value: &sioul_core::config::SettingValue, line: String) -> Result<(), String> {
    let key = format!("account.{}.{field}", account.id);
    super::settings::change_and_say(path, || sioul_core::config::set_value(path, &key, value).map_err(|e| format!("The sealed configuration was not changed: {e}")), |_| line)?;
    if field == "forged_folder" {
        let mut marked = account.clone();
        marked.forged_folder = match value {
            sioul_core::config::SettingValue::Text(name) if !name.is_empty() => Some(name.clone()),
            _ => None,
        };
        sioul_sync::mailbox::mark_forged(&marked).map_err(|e| format!("{key}: written; the folders kept here keep their roles until the next sync ({e:?})"))?;
    }
    Ok(())
}

/// What a field of an account takes, checked as the window checks it
/// (`Takes::refusal` first): for the folder for forged mail, one its server
/// has with no other purpose, by either name (`forged::choose`, nothing
/// made), written by its server name; "" for none.
fn account_value(account: &Account, field: &str, takes: Takes, key: &str, literal: &str, s: &Session) -> Result<sioul_core::config::SettingValue, String> {
    if let Some(refusal) = takes.refusal(key, literal) {
        return Err(refusal);
    }
    let value: toml::Value = format!("value = {literal}").parse::<toml::Table>().ok().and_then(|mut t| t.remove("value")).ok_or_else(|| format!("“{key}” takes {}; nothing was changed.", takes.said()))?;
    match (field, value) {
        ("forged_folder", toml::Value::String(typed)) if typed.trim().is_empty() => Ok(sioul_core::config::SettingValue::Text(String::new())),
        ("forged_folder", toml::Value::String(typed)) => match sioul_core::forged::choose(&sioul_sync::mailbox::folders(&account.id), &typed, false) {
            Ok(sioul_core::forged::Choice::Use(name) | sioul_core::forged::Choice::Make(name)) => Ok(sioul_core::config::SettingValue::Text(name)),
            Err(why) => Err(format!("{} Nothing was changed.", s.say(why, &[("folder", one_line(&typed))]))),
        },
        (_, toml::Value::Boolean(on)) => Ok(sioul_core::config::SettingValue::Bool(on)),
        _ => Err(format!("“{key}” takes {}; nothing was changed.", takes.said())),
    }
}

/// What a setting an agent may change takes: checked before anything is
/// written, since one value of the wrong kind would leave the whole
/// configuration unreadable to the window and to agents.
#[derive(Debug, Clone, Copy)]
pub(super) enum Takes {
    /// One of these words.
    OneOf(&'static [&'static str]),
    /// Any text of one line.
    Text,
    /// A whole number in this range.
    Whole(i64, i64),
    /// A number in this range.
    Number(f64, f64),
    /// true or false.
    Bool,
}

impl Takes {
    /// The literal checked: none when it fits, else a sentence saying what fits.
    pub(super) fn refusal(&self, key: &str, literal: &str) -> Option<String> {
        let value: Option<toml::Value> = format!("value = {literal}").parse::<toml::Table>().ok().and_then(|mut t| t.remove("value"));
        let fits = match (self, &value) {
            (Takes::OneOf(words), Some(toml::Value::String(w))) => words.contains(&w.as_str()),
            (Takes::Text, Some(toml::Value::String(w))) => !w.contains(['\n', '\r']) && w.chars().count() <= 200,
            (Takes::Whole(low, high), Some(toml::Value::Integer(n))) => (low..=high).contains(&n),
            (Takes::Number(low, high), Some(toml::Value::Float(n))) => (*low..=*high).contains(n),
            (Takes::Number(low, high), Some(toml::Value::Integer(n))) => (*low..=*high).contains(&(*n as f64)),
            (Takes::Bool, Some(toml::Value::Boolean(_))) => true,
            _ => false,
        };
        (!fits).then(|| format!("“{key}” takes {}; nothing was changed.", self.said()))
    }

    /// What it takes, in words.
    pub(super) fn said(&self) -> String {
        match self {
            Takes::OneOf(words) => format!("one of {}", words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")),
            Takes::Text => "a text in quotes, on one line".to_string(),
            Takes::Whole(low, high) => format!("a whole number from {low} to {high}"),
            Takes::Number(low, high) => format!("a number from {low} to {high}"),
            Takes::Bool => "true or false".to_string(),
        }
    }
}

/// What an agent may write at `key`: one of `AGENT_EDITABLE`, exactly.
pub(super) fn agent_may_set(key: &str) -> Option<Takes> {
    AGENT_EDITABLE.iter().find(|(allowed, _, _)| *allowed == key).map(|(_, takes, _)| *takes)
}

/// The value at a dotted key of a parsed configuration; None when unset.
fn value_at<'a>(table: &'a toml::Table, key: &str) -> Option<&'a toml::Value> {
    let mut parts = key.split('.');
    let mut value = table.get(parts.next()?)?;
    for part in parts {
        value = value.as_table()?.get(part)?;
    }
    Some(value)
}

/// The values of `AGENT_EDITABLE` in a configuration's text, as JSON (null:
/// unset, Sioul's default): never the text itself, which holds accounts,
/// sites, invoices' bank details and words of the person's own (B2).
fn agent_values(text: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("config.toml cannot be read as TOML: {e}"))?;
    Ok(AGENT_EDITABLE
        .iter()
        .map(|(key, _, _)| ((*key).to_string(), value_at(&table, key).and_then(|v| serde_json::to_value(v).ok()).unwrap_or(serde_json::Value::Null)))
        .collect())
}

/// Read or change one value in the default profile's main TOML configuration,
/// among the keys an agent may change (`AGENT_EDITABLE`). All IO goes through
/// `crate::files`, which routes profile files through the sealed-store door
/// once the profile has been sealed. A change is said in the window with Undo.
pub(super) fn edit_config(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "read" | "set") {
        return Err("action is list, read or set.".into());
    }
    if args.text("file")?.as_deref().is_some_and(|file| file != "config.toml") {
        return Err("Only config.toml is supported; other profile files are not settings.".into());
    }
    if action == "list" {
        let declared = declared_config_paths()?;
        let mut keys = editable_config_keys()?;
        let mut why: serde_json::Map<String, serde_json::Value> = AGENT_EDITABLE.iter().filter(|(k, _, _)| keys.iter().any(|key| key == k)).map(|(k, _, w)| ((*k).to_string(), json!(w))).collect();
        let mut takes: serde_json::Map<String, serde_json::Value> = AGENT_EDITABLE.iter().filter(|(k, _, _)| keys.iter().any(|key| key == k)).map(|(k, t, _)| ((*k).to_string(), json!(t.said()))).collect();
        // Each key on a line of its own, with what it takes and why it is safe: a client that
        // passes on the text alone (Claude Desktop's bridge, issue #3) gives the agent the whole list.
        let mut lines: Vec<String> = AGENT_EDITABLE.iter().filter(|(k, _, _)| keys.iter().any(|key| key == k)).map(|(k, t, w)| format!("- {k}: {}. {w}", t.said())).collect();
        // Each mail account's fields for forged mail, by its id (SF8).
        for (key, taken, said) in account_keys(&s.config, &declared) {
            lines.push(format!("- {key}: {}. {said}", taken.said()));
            why.insert(key.clone(), json!(said));
            takes.insert(key.clone(), json!(taken.said()));
            keys.push(key);
        }
        return Ok(Answer {
            text: format!(
                "An agent may read and change these settings of config.toml (the default profile), and no other:\n{}\nUse read for their values, then set one with a TOML literal. The hours, the agendas and the devices have tools of their own (hours, agenda_settings, devices). Everything else (the rest of the accounts, sites, servers, the sharing, pauses, health, consent) is changed by the person in Sioul's Settings. Each change is said in Sioul's window with Undo.",
                lines.join("\n")
            ),
            data: json!({ "files": ["config.toml"], "actions": ["list", "read", "set"], "keys": keys, "why": why, "takes": takes }),
        });
    }
    if action == "read" {
        // The values of the keys an agent may change, parsed; never the file's text.
        let source = match crate::files::read_to_string(&s.config_path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("The configuration cannot be read: {e}")),
        };
        let mut values = agent_values(&source)?;
        values.extend(account_values(&source, &s.config)?);
        let lines: Vec<String> = values.iter().map(|(key, value)| if value.is_null() { format!("{key}: unset (Sioul's default)") } else { format!("{key} = {value}") }).collect();
        return Ok(Answer {
            text: format!("The settings an agent may change, as config.toml says them now:\n{}\nOther settings are not given to agents.", lines.join("\n")),
            data: json!({ "file": "config.toml", "values": values }),
        });
    }

    let key = args.needed("key")?;
    if key == "mcp" || key.starts_with("mcp.") {
        return Err("MCP access and consent settings cannot be changed through edit_config; change them in Sioul's Settings.".into());
    }
    // A mail account's field for forged mail (SF8): checked as the window checks it, then written in its account's table.
    if let Some((account, field, takes)) = account_key(&s.config, &key) {
        let literal = args.body("body")?;
        let value = account_value(account, field, takes, &key, &literal, s)?;
        let path = super::settings::writable_config(s)?;
        let line = s.say("agent-setting-changed", &[("key", key.clone()), ("value", one_line(&literal.chars().take(80).collect::<String>()))]);
        set_account_and_say(&path, account, field, &value, line.clone())?;
        return Ok(Answer {
            text: format!("{line} Sioul's window says so, with Undo."),
            data: json!({ "file": "config.toml", "key": key, "updated": true, "sealed": true }),
        });
    }
    let Some(takes) = agent_may_set(&key) else {
        return Err(format!("“{}” is not a setting an agent may change; list says which are. The person changes it in Sioul's Settings.", one_line(&key)));
    };
    let literal = args.body("body")?;
    if let Some(refusal) = takes.refusal(&key, &literal) {
        return Err(refusal);
    }

    // A custom --config file may be outside Sioul's four profile folders and
    // therefore outside the sealed store. Refuse rather than write it in clear.
    let path = super::settings::writable_config(s)?;

    let line = s.say("agent-setting-changed", &[("key", key.clone()), ("value", one_line(&literal.chars().take(80).collect::<String>()))]);
    set_and_say(&path, &key, &literal, line.clone())?;
    Ok(Answer {
        text: format!("{line} Sioul's window says so, with Undo."),
        data: json!({ "file": "config.toml", "key": key, "updated": true, "sealed": true }),
    })
}

/// One setting written, and said in the window with Undo (B3): the file as
/// it was before and after, which the window's Undo puts back while it is
/// still as the agent left it (`agentwrites`). Nothing said when nothing changed.
pub(super) fn set_and_say(path: &Path, key: &str, literal: &str, line: String) -> Result<(), String> {
    super::settings::change_and_say(path, || sioul_core::config::set_toml_literal(path, key, literal).map_err(|e| format!("The sealed configuration was not changed: {e}")), |_| line).map(|_| ())
}

/// The keys an agent may change (`AGENT_EDITABLE`) that Sioul's configuration
/// catalogue declares: one renamed in the catalogue stops being offered.
fn editable_config_keys() -> Result<Vec<String>, String> {
    let declared = declared_config_paths()?;
    Ok(AGENT_EDITABLE.iter().map(|(key, _, _)| *key).filter(|key| declared.iter().any(|d| path_declares(d, key))).map(str::to_owned).collect())
}

/// The paths Sioul's configuration catalogue declares (`account[].forged_move`
/// for a field of each account).
fn declared_config_paths() -> Result<Vec<String>, String> {
    let catalogue: serde_json::Value = serde_json::from_str(sioul_core::config::KEY_CATALOG_JSON)
        .map_err(|e| format!("Sioul's configuration key catalogue cannot be read: {e}"))?;
    let fields = catalogue.get("fields").and_then(serde_json::Value::as_array)
        .ok_or_else(|| "Sioul's configuration key catalogue has no fields list.".to_string())?;
    Ok(fields.iter().filter_map(|field| field.get("path").and_then(serde_json::Value::as_str)).map(str::to_owned).collect())
}

/// Whether a catalogue's path declares `key`: the same, a map's own key
/// (`<key>`, as `presets.<key>.on`) standing for any one part.
pub(super) fn path_declares(path: &str, key: &str) -> bool {
    let (path, key): (Vec<&str>, Vec<&str>) = (path.split('.').collect(), key.split('.').collect());
    path.len() == key.len() && path.iter().zip(&key).all(|(p, k)| p == k || *p == "<key>")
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

/// The list a new task goes into: the one named ("account/id"), else the first made for tasks.
fn target_list(s: &Session, named: Option<&str>) -> Result<Collection, String> {
    match named {
        Some(id) => tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == id && !c.read_only).ok_or_else(|| s.say("task-no-such-list", &[("list", one_line(id))])),
        None => tasks::default_list().ok_or_else(|| s.tr.text("task-no-list-yet", None)),
    }
}

/// A new item's file, under a name no other file has: never over another one.
fn free_item(mut path: PathBuf, again: impl Fn() -> PathBuf) -> PathBuf {
    while path.present() {
        path = again();
    }
    path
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
    // Every other field (`fields`), over what the arguments say; those with an argument of their own
    // (at, status, parent, list…) given as that argument. A field given both ways is refused.
    let (more, asked) = match super::fields::given(args)? {
        Some(given) => super::fields::task_fields(s, &loaded, &consent, None, &given, args, &mut edit)?,
        None => (serde_json::Map::new(), super::fields::TaskAsked::default()),
    };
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
    // Only the tasks an agent may see are found: a step of one kept from agents is never made.
    let open_tasks: Vec<tasks::Task> = loaded.tasks.iter().filter(|t| consent.allows(&links::task_uri(&t.uid))).cloned().collect();
    let mut projects = edit.projects.clone();
    if let Some(parent) = args.text("parent")? {
        let parent = read::find_named(s, &open_tasks, &loaded.tasks, &|uid| consent.allows(&links::task_uri(uid)), &parent, "This task")?;
        edit.parent = parent.uid.clone();
        projects.extend(consent.projects_of(&links::task_uri(&parent.uid)));
        // After the bigger task's other steps, as the window adds one.
        edit.sort_order = Some(tasks::next_in_sequence(tasks::steps_of(&loaded.tasks, &parent.uid), &sioul_core::zone::now()));
    }
    for wanted in args.list("after")? {
        edit.waits_for.push(read::find_named(s, &open_tasks, &loaded.tasks, &|uid| consent.allows(&links::task_uri(uid)), &wanted, "This task")?.uid.clone());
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
    let mut text = tasks::new_task(&edit, &uid, &zone, &now)?;
    // Its state (`fields.status`), as the window ticks it; how it went today (`felt`); when it was done (`done_on`).
    if let Some(status) = args.text("status")? {
        let status = status_named(&status)?;
        if status != Status::NeedsAction {
            text = tasks::set_status(&text, status, &zone, &now)?;
        }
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
        text = sioul_core::supplies::with_used(&text, used, &now)?;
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
    vdir::write_item(&path, &text)?;
    let mut files = vec![FileChange { path: path.clone(), before: None, after: Some(text.clone()) }];
    let mut planned = serde_json::Value::Null;
    let mut said = String::new();
    if let Some(plan) = pin {
        said = format!("\n{}", plan.said(&zone));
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
    super::items::say_in_window(s.say("agent-task-made", &[("title", one_line(&edit.title))]), files);
    let uri = links::task_uri(&uid);
    let text = format!("{}\n{}  [{uid}]  <{uri}>{said}", s.say("ui-saved", &[("path", path.display().to_string())]), edit.title);
    Ok(Answer { text, data: json!({ "uid": uid, "uri": uri, "list": format!("{}/{}", list.account, list.id), "file": path, "sent": false, "planned": planned }) })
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
    // Done already, and not one that comes back: nothing to write, unless its day done is set right (`done_on`).
    if task.status == Status::Completed && task.repeat.is_empty() {
        let Some(at) = done_at.filter(|at| task.completed != Some(at.timestamp().as_second())) else {
            return Ok(Answer { text: format!("{said} {}  [{}]", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "changed": false }) });
        };
        let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
        vdir::write_item(Path::new(&task.key), &completed_on(&current, &at, &now)?)?;
        let day = at.date().to_string();
        return Ok(Answer { text: format!("{said} {}  [{}]  ({day})", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "changed": true, "done_on": day }) });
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
    closing.write()?;
    // A turn of a task that comes back ended: kept, its steps open again (TODO 15f, 15r).
    crate::tasks::next_turn(&desk.loaded.tasks, task, &text)?;
    // Its supplies follow at once (docs/supplies.md), as when the window finishes it.
    let used = crate::tasks::supplies_after(s, task, &text, true);
    // What finishing it changed, said once.
    let after = Desk::read(s);
    let effect = match (too.filter(|_| !closing.is_empty()), soon) {
        (Some(whole), _) => s.say("composed-done-too", &[("whole", one_line(&whole))]),
        (None, Some(whole)) => s.say("composed-closes-soon", &[("whole", one_line(&whole))]),
        (None, None) => taskview::done_effect(&after.context(s), &desk.plan, &task.uid),
    };
    let comes_back = !task.repeat.is_empty();
    let text = [said, format!("{}  [{}]", one_line(&task.title), task.uid), one_line(&effect), one_line(&used)].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    Ok(Answer { text, data: json!({ "uid": task.uid, "changed": true, "comes_back": comes_back, "effect": effect, "used": used }) })
}

/// A template called for a day (« Quand je veux », TODO 15z), as the new-task
/// line calls it: its turn opens that day (today unsaid), and the plan lays it;
/// one called already keeps its turn. Said in the window with Undo.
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
    if !task.template() {
        return Err(format!("“{}” is no template: a template comes back when wanted (`rhythm` \"when-wanted\", update_task).", one_line(&task.title)));
    }
    if task.read_only {
        return Err(s.tr.text("task-read-only", None));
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

/// "Not now" or "Not today", as the task card's Put off… says them (docs/tasks.md,
/// principle 3; the light cards, item J): `until` "later" puts the task back after the
/// day's other steps, offered again later today (`Today::put_back`); "tomorrow" puts it and
/// its stream off until tomorrow (`Today::put_off`). Only today's own choices change
/// (`today.toml`), never the task: a new day starts clean.
pub fn put_off(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed("task")?;
    let until = args.text("until")?.unwrap_or_else(|| "later".to_string());
    if !matches!(until.as_str(), "later" | "tomorrow" | "now") {
        return Err("“until” is “later” (later today), “tomorrow”, or “now” (offered again now).".into());
    }
    let desk = Desk::read(s);
    // Only the tasks an agent may see are found: one kept from agents is never put off by one.
    let open = desk.open_tasks();
    let task = read::find_named(s, &open, &desk.loaded.tasks, &|uid| desk.allows(uid), &wanted, "This task")?;
    // Not negotiable: it stays on its date asked, as the card says (review of the light cards, 9).
    if until == "tomorrow" && task.non_negotiable {
        return Err(s.tr.text("task-not-today-firm", None));
    }
    // A turn of a task that comes back is skipped when its next turn comes by tomorrow anyway
    // (`turns::not_today`, TODO 15m), as the card does it.
    if until == "tomorrow" && sioul_core::turns::not_today(task, sioul_core::zone::now().date()) == sioul_core::turns::NotToday::SkipTurn {
        let current = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
        let text = sioul_core::tasks::skip_turn(&current, &sioul_core::zone::current(), &sioul_core::zone::now())?;
        vdir::write_item(Path::new(&task.key), &text)?;
        crate::tasks::next_turn(&desk.loaded.tasks, task, &text)?;
        let after = sioul_core::tasks::task_of_text(&text, &sioul_core::zone::current()).unwrap_or_default();
        return Ok(Answer { text: format!("{} {}  [{}]", s.tr.text("task-turn-skipped", None), one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "until": until, "skipped": true, "due": after.due, "start": after.start }) });
    }
    let path = sioul_core::today::Today::default_path();
    let mut today = sioul_core::today::Today::load(&path, sioul_core::zone::now().date());
    // A bigger task: its open steps with it, the ones the plan proposes (5).
    for each in sioul_core::today::with_open_steps(&desk.loaded.tasks, &task.uid) {
        match until.as_str() {
            "tomorrow" => today.put_off(&each),
            "now" => today.bring_back(&each),
            _ => today.put_back(&each),
        }
    }
    today.save(&path)?;
    let said = s.tr.text(
        match until.as_str() {
            "tomorrow" => "task-set-aside",
            "now" => "task-offered-again",
            _ => "task-set-later",
        },
        None,
    );
    Ok(Answer { text: format!("{said} {}  [{}]", one_line(&task.title), task.uid), data: json!({ "uid": task.uid, "until": until, "later": today.later.contains(&task.uid), "aside": today.aside.contains(&task.uid) }) })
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
            let asked = super::fields::event_fields(s, &consent, None, &given, args, &mut edit)?;
            may_write(&consent, asked.1.projects.as_deref().unwrap_or_default())?;
            asked
        }
        None => {
            if !s.config.mcp.outside_projects {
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
    let uri = links::event_uri(&uid);
    let there = if edit.clock.is_empty() { String::new() } else { format!(" ({} – {} {})", edit.start, edit.end, edit.clock) };
    // Its hours in a time for you (docs/areas.md, "Time for you"): said once, for the agent to say; the event holds.
    let falls = if edit.for_you { String::new() } else { super::items::for_you_line(s, &edit.start, &edit.end, &edit.clock) };
    let text = format!("{}\n{} · {when}{there}  <{uri}>{}", s.tr.text("event-saved", None), edit.title, if falls.is_empty() { String::new() } else { format!("\n{falls}") });
    Ok(Answer { text, data: json!({ "uid": uid, "uri": uri, "calendar": format!("{}/{}", calendar.account, calendar.id), "clock": edit.clock, "file": path, "sent": false, "for_you_line": falls }) })
}

/// A leg (part E): a ride or a walk before or after the appointment `anchor`,
/// moving with it; in its calendar when it can be written and is no Google
/// calendar (which may not keep a leg's lines), else in the calendar for new
/// events, said; in its projects. Refused for an appointment that repeats or
/// lasts the whole day, one that is a leg or a task's time block, one kept
/// from agents. As a step's time (`step`, the unified agenda's part 7): one
/// of its preparation's open steps, pinned to it in the same change, once
/// every device keeps such a leg (`anchors::steps_offered`, as the window
/// last found it), else refused, the leg alone left to make.
fn add_leg(s: &Session, args: &Args) -> Result<Answer, String> {
    if args.has("step") && !sioul_core::anchors::steps_offered() {
        return Err("“step” waits: a leg is a step's time once every device of the person's runs a Sioul that keeps such a leg (said by the window). Add the leg alone; the step stays a step.".into());
    }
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
    // Its step (part 7): one of the preparation's open steps with no time of its own, that the agent may see.
    let mut written = Vec::new();
    if let Some(asked) = args.text("step")? {
        let reference = sioul_core::agenda::EventRef { uid: found.uid.clone(), ..sioul_core::agenda::EventRef::default() };
        let preparation = sioul_core::pairs::preparation_of(&loaded.tasks, &reference).filter(|t| t.status.is_open()).ok_or("This appointment has no task preparing it: its steps are a task's.")?;
        let id = sioul_core::links::id_of(&asked);
        let step = sioul_core::tasks::steps_of(&loaded.tasks, &preparation.uid).into_iter().find(|t| t.uid == id || t.uid == asked).ok_or("“step” names no step of the task preparing this appointment.")?;
        super::items::may_change(&consent, &links::task_uri(&step.uid))?;
        if !step.start.is_empty() || step.links.iter().any(sioul_core::blocks::is_block_link) {
            return Err("That step has a time of its own already.".into());
        }
        let step_text = crate::files::read_to_string(&step.key).map_err(|e| e.to_string())?;
        let (as_time, pinned) = sioul_core::anchors::leg_for_step(&text, step, &step_text, &sioul_core::zone::now()).map_err(|e| s.tr.text(&e, None))?;
        text = as_time;
        written.push((std::path::PathBuf::from(&step.key), pinned));
    }
    // Never a Google calendar: it may not keep the leg's lines (D17's else, said).
    let google = sioul_core::capabilities::provider_of_collection(s.config.account(&found.calendar.account), &found.calendar) == sioul_core::capabilities::Provider::Google;
    let calendar = if found.calendar.read_only || google { agenda::default_calendar().filter(|c| sioul_core::capabilities::provider_of_collection(s.config.account(&c.account), c) != sioul_core::capabilities::Provider::Google).ok_or_else(|| s.tr.text("dav-no-calendar", None))? } else { found.calendar.clone() };
    let path = free_item(agenda::new_path(&calendar), || agenda::new_path(&calendar));
    let files = sioul_core::composed::Change { made: vec![(path.clone(), text.clone())], written, ..sioul_core::composed::Change::default() }.write()?;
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
fn sender<'a>(s: &'a Session, asked: Option<&str>) -> Result<&'a Account, String> {
    if let Some(id) = asked {
        return s.config.account(id).filter(|a| a.syncs()).ok_or_else(|| s.say("account-unknown", &[("id", one_line(id))]));
    }
    s.config.accounts.iter().filter(|a| a.syncs()).min_by_key(|a| a.priority).ok_or_else(|| s.tr.text("mail-no-account", None))
}

/// A draft's text: needed, and in Markdown.
fn draft_body(args: &Args) -> Result<String, String> {
    let body = args.body("body")?;
    if body.trim().is_empty() {
        return Err("“body” is needed: the text of the draft, in Markdown.".into());
    }
    Ok(body)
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
fn draft_saved(s: &Session, draft: &Draft, excerpt: &str) -> Result<Answer, String> {
    draft.save()?;
    let uri = links::draft_uri(&draft.id);
    let subject = super::mask::message(&sioul_core::words::Words::of(&s.config), &draft.subject, excerpt).0;
    let text = format!(
        "{}\nTo: {}\nSubject: {}\n<{uri}>\n(Not sent: the person reads it in Sioul's window and sends it themselves.)",
        s.tr.text("compose-kept", None),
        draft.to.iter().chain(&draft.cc).map(|r| one_line(r)).collect::<Vec<_>>().join(", "),
        one_line(&subject)
    );
    let data = json!({ "id": draft.id, "uri": uri, "account": draft.account, "to": draft.to, "cc": draft.cc, "subject": subject, "encrypt": draft.encrypt, "sent": false });
    Ok(Answer { text, data })
}

/// A new draft's own name, one no draft has yet.
fn free_draft(draft: &mut Draft) {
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
    draft.add_signature(account.signature.as_deref());
    draft.links = links;
    // An answer to encrypted mail is encrypted too; the window says when it cannot be.
    let encrypted = sioul_core::maildir::read_one(&path).and_then(|c| c.headers.first("Content-Type").map(|t| t.trim().to_ascii_lowercase().starts_with("multipart/encrypted"))).unwrap_or(false);
    draft.encrypt = encrypted;
    draft_saved(s, &draft, &judged.card.excerpt)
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
    draft.add_signature(account.signature.as_deref());
    draft.links = links;
    draft_saved(s, &draft, "")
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
