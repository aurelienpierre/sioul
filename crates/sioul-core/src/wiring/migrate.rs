// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Older settings converted into rules of the list (docs/rules.md, "Older
//! settings into rules"; the design's phase 4 brought forward): what the
//! readers show (`readers`) becomes rules the engine runs, each doing exactly
//! what its setting did, and the rules an older Sioul saved are brought to
//! this one's shape. `plan` says what each setting becomes and what stays
//! where it is and why (`sioul rules migrate --dry-run`, the Rules page ▸
//! "See what changes"); `apply` does it as one change of the list, which
//! `undo` takes back whole. Three kinds fold by themselves, each once every
//! device that shares your rules runs the phase that reads them as rules:
//! projects' routes and their tasks (phase 2, `fold_routes_here`), mail's
//! filters (phase 7, `fold_here`) and the budgets' mail rules (phase 10,
//! `fold_mail_rules`); each fold is said once, with its own Undo.
//!
//! One converter per older format:
//! - **a project's route** ("tie it to this project"): a rule of the same
//!   conditions and action; the tie is the one the route writes, found when
//!   it is there, so that route and rule tie once; folded by itself once
//!   every device runs phase 2, which retires a converted route
//!   (`fold_routes_here`; its Undo, `unfold_routes_here`, keeps them routes,
//!   `projects::Route::stays`);
//! - **a route's task** ("make a task from its model"): a rule naming the
//!   project's model, whose task keeps the route's identifier
//!   (`routetasks::uid`), so that the route on a device that still runs it
//!   and the rule here make one task; folded with its route;
//! - **a topic's sender rule**: "Always this topic" becomes "give it this
//!   topic"; "Never this topic" stays (an action of phase 4);
//! - **Mail's filters** stay, in their order, run at each fetch by the
//!   filters themselves, until every device runs phase 7; then they are
//!   folded into the list once, by themselves (`fold`): the word of 9
//!   December 2026, "Email filters should now be merged with the rules";
//! - **a budget's mail rule** stays in its file until every device runs
//!   phase 10; then they are folded into the list once, by themselves
//!   (`fold_mail_rules`), each proposing its line as it did; the fold's
//!   Undo (`unfold_mail_rules`) puts them back in the file, each kept there
//!   (`budget::MailRule::stays`) until its budget's card lets it fold again;
//! - **a rule an older Sioul saved**: the phase it needs written (`needs`),
//!   a call's ring followed by an action of the engine read as the call
//!   coming in.
//!
//! Each converted rule says where it came from (`Rule::origin`), and its id
//! is worked out from that place, so that two devices converting write one
//! rule, and a second conversion finds nothing left to do. The older
//! settings stay written: a Sioul before this one runs them as before (it
//! keeps a rule with `origin` as written, unknown, never run), and here the
//! rule and its setting write the same thing, once.

use crate::i18n::Translator;
use crate::wiring::readers::ReadRule;
use crate::wiring::store::{Rule, Rules};
use crate::wiring::words::{self, Names};
use serde::Serialize;

/// What one older setting becomes, or why it stays.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    /// "project-route", "route-task", "topic-sender", "mail-filter", "budget-mail-rule", "rule".
    pub kind: &'static str,
    /// Where it is (`Rule::origin`).
    pub origin: String,
    /// The setting, said as a rule.
    pub sentence: String,
    /// Why it stays where it is, in words; "" when it becomes a rule.
    pub why: String,
}

/// What a conversion would do.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Plan {
    /// The rules it adds.
    #[serde(skip)]
    pub rules: Vec<Rule>,
    /// Your rules it brings to this Sioul's shape.
    #[serde(skip)]
    pub updated: Vec<Rule>,
    /// What becomes a rule, said.
    pub becomes: Vec<Change>,
    /// What stays where it is, and why.
    pub stays: Vec<Change>,
}

impl Plan {
    /// How many older settings can become rules (what the list offers).
    pub fn count(&self) -> usize {
        self.rules.len() + self.updated.len()
    }
}

/// The id of the rule converted from a setting: the same on every device.
pub fn id_of(origin: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("migrated\n{origin}"))
}

/// Where a read rule comes from, as `Rule::origin` says it: its id without "read:".
fn origin_of(read: &ReadRule) -> String {
    read.rule.id.strip_prefix("read:").unwrap_or(&read.rule.id).to_string()
}

/// What converting would do: each older setting the readers show (`read`),
/// either a rule (none converted already: a rule of the list says that
/// origin) or why it stays; each rule of yours an older Sioul saved, brought
/// to this one's shape.
pub fn plan(read: &[ReadRule], own: &Rules, names: &Names, tr: &Translator) -> Plan {
    let mut out = Plan::default();
    if own.read_only() {
        return out;
    }
    let converted: std::collections::BTreeSet<&str> = own.rules.iter().map(|r| r.origin.as_str()).filter(|o| !o.is_empty()).collect();
    for r in read {
        let origin = origin_of(r);
        if converted.contains(origin.as_str()) {
            continue;
        }
        let sentence = words::sentence(&r.rule, names, tr);
        let why = match (r.source.kind, r.rule.then.action.as_str()) {
            ("project-route" | "route-task", _) | ("topic-sender", "give-topic") => None,
            ("topic-sender", _) => Some("rules-stays-never-topic"),
            ("mail-filter", _) => Some("rules-stays-filter"),
            ("budget-mail-rule", _) if r.source.stays => Some("rules-stays-mail-rule-kept"),
            ("budget-mail-rule", _) => Some("rules-stays-mail-rule"),
            _ => Some("rules-stays-unknown"),
        };
        let change = Change { kind: r.source.kind, origin: origin.clone(), sentence, why: why.map(|w| tr.text(w, None)).unwrap_or_default() };
        match why {
            Some(_) => out.stays.push(change),
            None => {
                let rule = Rule { id: id_of(&origin), on: r.rule.on, origin, when: r.rule.when.clone(), then: r.rule.then.clone(), ..Rule::default() };
                // A setting that could not run as a rule here (a model gone, a value of the wrong shape) stays, said.
                if let Some(problem) = (Rule { on: true, ..rule.clone() }).problem() {
                    out.stays.push(Change { why: tr.text(problem, None), ..change });
                    continue;
                }
                out.becomes.push(change);
                out.rules.push(rule);
            }
        }
    }
    for rule in own.rules.iter().filter(|r| r.unknown.is_empty() && crate::wiring::declare::available(r.needs)) {
        let mut shaped = rule.clone();
        // A call's ring followed by something the engine does: what such a rule meant is a call coming in.
        if shaped.when.kind == "call" && shaped.when.event == "rings" && crate::wiring::declare::by_engine(&shaped.then.kind, &shaped.then.action) {
            shaped.when.event = "comes-in".into();
        }
        let needed = shaped.needed();
        if needed > 1 && shaped.needs < needed {
            shaped.needs = needed;
        }
        if shaped != *rule {
            out.becomes.push(Change { kind: "rule", origin: rule.id.clone(), sentence: words::sentence(&shaped, names, tr), why: String::new() });
            out.updated.push(shaped);
        }
    }
    out
}

/// What a conversion did, for its Undo: each rule as it wrote it, your rules
/// before and after, the ids it gave routes.
#[derive(Debug, Clone, Default)]
pub struct Applied {
    /// The rules it added, as written.
    pub added: Vec<Rule>,
    /// Your rules as they were before it changed them, and as it left them.
    pub before: Vec<Rule>,
    pub after: Vec<Rule>,
    /// The ids it gave routes written without one (`projects::give_route_ids`): (project, id).
    pub ids: Vec<(String, String)>,
}

impl Applied {
    pub fn count(&self) -> usize {
        self.added.len() + self.before.len()
    }
}

/// The conversion done in one change of the list (`Rules::change`), each
/// rule added acting from `now`; a rule another device added meanwhile
/// (the same id, the same origin) left as it is.
pub fn apply(rules: &mut Rules, plan: &Plan, now: i64) -> Result<Applied, String> {
    let mut applied = Applied::default();
    for rule in &plan.rules {
        if rules.get(&rule.id).is_some() {
            continue;
        }
        let id = rules.put(rule.clone(), now)?;
        applied.added.extend(rules.get(&id).cloned());
    }
    for rule in &plan.updated {
        let Some(was) = rules.get(&rule.id).cloned() else { continue };
        // Its stored `needs` raised by `put` itself, never lowered; a ring read as a call coming in.
        let mut changed = rule.clone();
        changed.kept = was.kept.clone();
        rules.put(changed, now)?;
        if let Some(now_there) = rules.get(&rule.id).filter(|r| **r != was) {
            applied.after.push(now_there.clone());
            applied.before.push(was);
        }
    }
    Ok(applied)
}

/// A rule as an Undo compares it: what it does and whether it is on.
fn same(a: &Rule, b: &Rule) -> bool {
    (a.on, &a.when, &a.then, &a.origin, a.needs) == (b.on, &b.when, &b.then, &b.origin, b.needs)
}

/// A conversion taken back whole, only while everything it wrote is as it
/// left it: the rules it added removed, yours put back as they were. A rule
/// changed since (here or on another device) refuses the whole Undo,
/// `undo-too-late`, and nothing changes.
pub fn undo(rules: &mut Rules, applied: &Applied) -> Result<(), String> {
    let untouched = applied.added.iter().all(|r| rules.get(&r.id).is_none_or(|now| same(now, r))) && applied.after.iter().all(|r| rules.get(&r.id).is_some_and(|now| same(now, r)));
    if !untouched {
        return Err("undo-too-late".to_string());
    }
    for rule in &applied.added {
        rules.remove(&rule.id);
    }
    for rule in &applied.before {
        if let Some(place) = rules.rules.iter_mut().find(|r| r.id == rule.id) {
            let kept = place.kept.clone();
            *place = Rule { kept, ..rule.clone() };
        }
    }
    Ok(())
}

/// What the readers show on this device: projects' routes (each marked
/// retired where a rule does its work), budgets' mail rules, Mail's
/// filters, topics' sender rules.
pub fn read_here(config: &crate::config::Config) -> Vec<ReadRule> {
    let projects = config.places().and_then(|places| crate::projects::ProjectStore::open(&places).ok());
    let ledger = config.records_root().and_then(|root| crate::budget::Ledger::load(&root).ok());
    let said = crate::topics::labels::Said::load();
    crate::wiring::readers::read_all(projects.as_ref(), ledger.as_ref(), &config.mail.filters, &said)
}

/// What converting would do on this device (the dry run).
pub fn plan_here(config: &crate::config::Config, tr: &Translator) -> Result<Plan, String> {
    let rules = Rules::load(&crate::wiring::store::path())?;
    let projects = config.places().and_then(|places| crate::projects::ProjectStore::open(&places).ok());
    let names = Names::load(config, projects.as_ref(), &rules);
    Ok(plan(&read_here(config), &rules, &names, tr))
}

/// The conversion on this device, as one act: first an id for every route
/// without one (their identity: a converted rule names a route by its id
/// alone, `projects::give_route_ids`), then the rules added in one change of
/// the list. Undone whole by `undo_here`.
pub fn convert_here(config: &crate::config::Config, tr: &Translator, now: i64) -> Result<Applied, String> {
    let file = config.places().and_then(|places| crate::projects::ProjectStore::open(&places).ok()).map(|s| s.file());
    let ids = match &file {
        Some(file) if crate::files::Probe::present(file.as_path()) => crate::projects::give_route_ids(file)?,
        _ => Vec::new(),
    };
    let read = read_here(config);
    let projects = config.places().and_then(|places| crate::projects::ProjectStore::open(&places).ok());
    let done = Rules::change(&crate::wiring::store::path(), |rules| {
        let names = Names::load(config, projects.as_ref(), rules);
        let plan = plan(&read, rules, &names, tr);
        apply(rules, &plan, now)
    })
    .and_then(|r| r);
    match done {
        Ok(mut applied) => {
            applied.ids = ids;
            Ok(applied)
        }
        Err(e) => {
            // Nothing converted: the routes' ids taken off again, as they were.
            if let Some(file) = &file {
                let _ = crate::projects::take_route_ids(file, &ids);
            }
            Err(e)
        }
    }
}

/// A conversion undone on this device: its rules (`undo`), then the ids it gave routes.
pub fn undo_here(config: &crate::config::Config, applied: &Applied) -> Result<(), String> {
    Rules::change(&crate::wiring::store::path(), |rules| undo(rules, applied)).and_then(|r| r)?;
    if let Some(file) = config.places().and_then(|places| crate::projects::ProjectStore::open(&places).ok()).map(|s| s.file()) {
        crate::projects::take_route_ids(&file, &applied.ids)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- projects' routes, folded (phase 2)

/// The project and the route a converted rule names (`Rule::origin`:
/// `project/<project>/route/<id>`, or its task's, `…/task`).
fn route_of(origin: &str) -> Option<(String, String)> {
    match origin.split('/').collect::<Vec<_>>().as_slice() {
        ["project", project, "route", id] | ["project", project, "route", id, "task"] if !id.is_empty() => Some(((*project).to_string(), (*id).to_string())),
        _ => None,
    }
}

/// The projects at `root` with the routes a fold takes: those that say
/// something, are not retired by a rule of `rules` already, and are not kept
/// routes by your word (`Route::stays`); none when no route is left to fold.
fn routes_to_fold(root: &std::path::Path, rules: &Rules) -> Option<crate::projects::ProjectStore> {
    let mut store = crate::projects::ProjectStore::load(root).ok()?;
    store.retire_converted(rules);
    for project in &mut store.projects {
        project.routes.retain(|route| !route.retired && !route.stays && !crate::wiring::readers::when_of(route).conditions.is_empty());
    }
    store.projects.iter().any(|p| !p.routes.is_empty()).then_some(store)
}

/// Whether a route of this device's projects is left to fold
/// (`fold_routes_here`): read before the sharing is asked.
pub fn routes_left_here(config: &crate::config::Config) -> bool {
    let (Some(places), Ok(rules)) = (config.places(), Rules::load(&crate::wiring::store::path())) else { return false };
    routes_to_fold(&places.records, &rules).is_some()
}

/// The fold of projects' routes and their tasks into the rules' list on this
/// device (`fold_routes_at`), once every device that counts runs phase 2
/// (`open`: the sharing's word; alone, open).
pub fn fold_routes_here(config: &crate::config::Config, tr: &Translator, open: bool, now: i64) -> Result<Option<Applied>, String> {
    let Some(places) = config.places() else { return Ok(None) };
    fold_routes_at(&places.records, &crate::wiring::store::path(), &|store, rules| Names::load(config, Some(store), rules), tr, open, now)
}

/// The routes of the projects at `root` folded into the rules' list at
/// `rules_path`, by themselves, as a person's conversion would make them
/// (`plan`, `apply`): first an id for every route without one
/// (`projects::give_route_ids`), then one rule per route and one per route
/// that makes tasks, in one change of the list. A route already retired by a
/// rule, or kept a route by your word (`Route::stays`), is left alone, and
/// nothing else of the list is touched (no older rule of yours brought to
/// this shape). Once folded, a route is retired here (its rule alone acts),
/// and an older device still running it writes the same tie and the same
/// task. None when there is nothing to fold or it is not time yet; what it
/// did otherwise, for its Undo (`unfold_routes_at`).
pub fn fold_routes_at(root: &std::path::Path, rules_path: &std::path::Path, names: &dyn Fn(&crate::projects::ProjectStore, &Rules) -> Names, tr: &Translator, open: bool, now: i64) -> Result<Option<Applied>, String> {
    if !open {
        return Ok(None);
    }
    let list = Rules::load(rules_path)?;
    if list.read_only() {
        return Ok(None);
    }
    let Some(store) = routes_to_fold(root, &list) else { return Ok(None) };
    let file = store.file();
    let ids = if crate::files::Probe::present(file.as_path()) { crate::projects::give_route_ids(&file)? } else { Vec::new() };
    let Some(store) = routes_to_fold(root, &list) else { return Ok(None) };
    let read = crate::wiring::readers::of_projects(&store);
    let done = Rules::change(rules_path, |rules| {
        let mut plan = plan(&read, rules, &names(&store, rules), tr);
        // Only the routes: an older rule of yours is brought to this shape by your own conversion.
        plan.updated.clear();
        apply(rules, &plan, now)
    })
    .and_then(|r| r);
    match done {
        // Nothing to add (another device's rules came first): the ids given stay, as an edit gives them.
        Ok(applied) if applied.added.is_empty() => Ok(None),
        Ok(mut applied) => {
            applied.ids = ids;
            Ok(Some(applied))
        }
        Err(e) => {
            // Nothing folded: the routes' ids taken off again, as they were.
            let _ = crate::projects::take_route_ids(&file, &ids);
            Err(e)
        }
    }
}

/// The routes' fold taken back on this device (`unfold_routes_at`).
pub fn unfold_routes_here(config: &crate::config::Config, applied: &Applied) -> Result<(), String> {
    let Some(places) = config.places() else { return Err("undo-too-late".into()) };
    unfold_routes_at(&places.records, &crate::wiring::store::path(), applied)
}

/// A fold of routes taken back whole (the Undo of its line), only while
/// every rule it added is as it wrote it or gone (one changed since:
/// `undo-too-late`, nothing changes). The routes it folded are marked to
/// stay routes first (`projects::keep_routes`), so that no fetch folds them
/// again by itself; then its rules are taken out (`undo`). The ids it gave
/// stay: worked out from each route's words, the same on every device, they
/// are how a later edit of the project's routes finds each route's table and
/// keeps its mark (without them every route is written new, the mark lost,
/// and the next fetch would fold it again after the person said no). The
/// rules not taken out (changed meanwhile, a list of a newer format), the
/// marks are taken off again and nothing has changed.
pub fn unfold_routes_at(root: &std::path::Path, rules_path: &std::path::Path, applied: &Applied) -> Result<(), String> {
    if applied.added.is_empty() {
        return Err("undo-too-late".into());
    }
    // Read first, nothing written: a rule changed since refuses the whole Undo.
    let rules = Rules::load(rules_path)?;
    if applied.added.iter().any(|rule| rules.get(&rule.id).is_some_and(|now| !same(now, rule))) {
        return Err("undo-too-late".into());
    }
    let file = crate::projects::file_in(root);
    let mut routes: Vec<(String, String)> = applied.added.iter().filter_map(|rule| route_of(&rule.origin)).collect();
    routes.sort();
    routes.dedup();
    crate::projects::keep_routes(&file, &routes, true)?;
    if let Err(e) = Rules::change(rules_path, |rules| undo(rules, applied)).and_then(|r| r) {
        let _ = crate::projects::keep_routes(&file, &routes, false);
        return Err(e);
    }
    Ok(())
}

// ---------------------------------------------------------------- mail's filters, folded (phase 7)

/// Where a filter's rule comes from (`Rule::origin`): the filter's place in
/// the list, its action's place, and for a filter split by its accounts,
/// its condition's ("mail-filter/2/0", "mail-filter/2/0/1").
fn filter_origin(at: usize, n: usize, part: Option<usize>) -> String {
    match part {
        Some(c) => format!("mail-filter/{at}/{n}/{c}"),
        None => format!("mail-filter/{at}/{n}"),
    }
}

/// Mail's filters as rules of the list, in their order: one rule per action
/// of a filter (one action per rule), each "a message arrives … → move it,
/// mark it…"; its accounts a condition "account is …" joined to the others;
/// a filter that asks one condition of several on some accounts alone, one
/// rule per condition, so that "on this account" still holds for each; the
/// filter's `stop` on its last action's rules; off when the filter is. Its
/// id worked out from its place and its words (`id_of`), so that two
/// devices folding the same filters write one rule, and a filter made later
/// at the same place another. A filter this Sioul does not know (`Filter::unknown`) is left out.
pub fn folded(filters: &[crate::rules::Filter], now: i64) -> Vec<Rule> {
    use crate::wiring::readers::{field_of_filter, then_of_filter};
    use crate::wiring::store::{Condition, Join, Param, When};
    let mut out = Vec::new();
    for (at, filter) in filters.iter().enumerate().filter(|(_, f)| !f.unknown() && !f.stays) {
        let conditions: Vec<Condition> = filter
            .conditions
            .iter()
            .map(|c| {
                let values: Vec<String> = if c.field == crate::rules::Field::Weekday { c.value.split(',').map(|d| d.trim().to_string()).collect() } else { vec![c.value.clone()] };
                Condition { field: field_of_filter(c.field).into(), test: c.test.id().into(), value: values.into_iter().filter(|v| !v.trim().is_empty()).collect(), until: c.until.clone() }
            })
            .collect();
        let account = (!filter.accounts.is_empty()).then(|| Condition { field: "account".into(), test: "is".into(), value: filter.accounts.clone(), until: String::new() });
        let any = filter.join == crate::rules::Join::Any && conditions.len() > 1;
        // Each "when" the filter becomes: itself; split by condition when it asks one of several on some accounts.
        let whens: Vec<(Option<usize>, When)> = match (&account, any) {
            (Some(account), true) => conditions.iter().enumerate().map(|(c, one)| (Some(c), When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions: vec![one.clone(), account.clone()] })).collect(),
            (Some(account), false) => vec![(None, When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions: conditions.iter().cloned().chain([account.clone()]).collect() })],
            (None, _) => vec![(None, When { kind: "message".into(), event: "arrives".into(), join: if any { Join::Any } else { Join::All }, conditions: conditions.clone() })],
        };
        let last = filter.actions.len().saturating_sub(1);
        for (part, when) in whens {
            for (n, act) in filter.actions.iter().enumerate() {
                let mut then = then_of_filter(act);
                if filter.stop && n == last {
                    then.with.insert("stop".into(), Param::Flag(true));
                }
                let origin = filter_origin(at, n, part);
                // Its id from its place and its words: a filter made later at the same place is another rule.
                let id = id_of(&format!("{origin}\n{}", toml::to_string(filter).unwrap_or_default()));
                out.push(Rule { id, on: filter.enabled, since: now, origin, when: when.clone(), then, ..Rule::default() });
            }
        }
    }
    out
}

/// The budgets' mail rules as rules of the list (phase 10): each one the
/// readers show (`readers::of_mail_rule`: one without a condition stays in
/// its file) with what it says (its budget, its way, its amount, its label,
/// its preset) and as it worked, proposing its line among the money mail
/// (`declare::proposes`). One marked `automatic` proposes too: that key was
/// read by nothing, so no mail rule ever added a line without asking; a rule
/// that plans by itself is the person's choice, made on the Rules page
/// (`propose` off). Its origin from the mail rule's id (`budget::mail_rule_origin`),
/// its id from that origin and its words, the same on every device. With
/// the place in the file each comes from. One kept in the file by your
/// choice (`stays`: the fold's Undo) is not among them.
pub fn mail_rules_placed(ledger: &crate::budget::Ledger) -> Vec<(usize, Rule)> {
    use crate::wiring::store::Param;
    ledger
        .mail_rules
        .iter()
        .enumerate()
        .filter(|(_, mail)| !mail.stays)
        .filter_map(|(at, mail)| {
            let r = crate::wiring::readers::of_mail_rule(at, mail)?;
            let origin = origin_of(&r);
            let mut then = r.rule.then.clone();
            then.with.insert("propose".into(), Param::Flag(true));
            let id = id_of(&format!("{origin}\n{}", serde_json::to_string(&(&r.rule.when, &then)).unwrap_or_default()));
            Some((at, Rule { id, on: true, origin, when: r.rule.when.clone(), then, ..Rule::default() }))
        })
        .collect()
}

/// `mail_rules_placed`, each rule made at `now`.
pub fn mail_rules_folded(ledger: &crate::budget::Ledger, now: i64) -> Vec<Rule> {
    mail_rules_placed(ledger).into_iter().map(|(_, rule)| Rule { since: now, ..rule }).collect()
}

/// One fold at a time in this process: each account's fetch ends on a
/// thread of its own, and they end together.
static FOLDING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What a fold of the budgets' mail rules did, for its Undo
/// (`unfold_mail_rules`): every rule that stands for a mail rule it took, as
/// the list holds it (added now, or by another device's fold before:
/// the same ids), how many it added, each table it took out of the
/// budgets' file, with its place and its text (`budget::take_mail_rules`),
/// and the sharing's ids of every table it folded, taken out or not.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldedMail {
    pub rules: Vec<Rule>,
    pub added: usize,
    pub taken: Vec<crate::budget::TakenMailRule>,
    pub ids: Vec<String>,
}

/// The budgets' mail rules folded into the list, once every device that
/// counts runs phase 10 (`open`: the sharing's word, `devices::Entry::wiring`;
/// alone, open): the rules written first, then those mail rules taken out
/// of the budgets' file (`budget::take_mail_rules`, which reads each table
/// again and takes only one that still folds into a rule written here), so
/// that a rule removed later stays removed. Stopped between the two, the
/// next fold finds every rule there (the same ids), adds none, and takes
/// them out. One fold at a time (`FOLDING`): a second one waiting reads the
/// file again and finds nothing left. What it did, for its Undo; none when
/// there is nothing to fold or it is not time yet.
pub fn fold_mail_rules(records: &std::path::Path, rules_path: &std::path::Path, open: bool, now: i64) -> Result<Option<FoldedMail>, String> {
    fold_mail_rules_of(records, rules_path, open, now, None)
}

/// `fold_mail_rules` for one budget's mail rules alone (`only`), as its
/// card's « Make them rules » asks: another budget's are left where they
/// are, and so is the Undo's reach. None: every budget's.
pub fn fold_mail_rules_of(records: &std::path::Path, rules_path: &std::path::Path, open: bool, now: i64, only: Option<&str>) -> Result<Option<FoldedMail>, String> {
    if !open {
        return Ok(None);
    }
    let _one = FOLDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Ok(ledger) = crate::budget::Ledger::load(records) else { return Ok(None) };
    let placed: Vec<(usize, Rule)> = mail_rules_placed(&ledger).into_iter().filter(|(_, rule)| only.is_none_or(|b| rule.then.with.get("budget").and_then(crate::wiring::store::Param::text).as_deref() == Some(b))).collect();
    let ids: Vec<String> = placed.iter().map(|(at, _)| ledger.mail_rules[*at].route.id.trim().to_string()).filter(|id| !id.is_empty()).collect();
    let folded: Vec<Rule> = placed.into_iter().map(|(_, rule)| Rule { since: now, ..rule }).collect();
    if folded.is_empty() {
        return Ok(None);
    }
    let (added, rules) = Rules::change(rules_path, |rules| {
        let mut added = 0;
        for rule in &folded {
            if rules.get(&rule.id).is_some() {
                continue;
            }
            rules.put(rule.clone(), now)?;
            added += 1;
        }
        let standing: Vec<Rule> = folded.iter().filter_map(|rule| rules.get(&rule.id).cloned()).collect();
        Ok::<(usize, Vec<Rule>), String>((added, standing))
    })
    .and_then(|r| r)?;
    let folded_ids: std::collections::BTreeSet<String> = folded.into_iter().map(|rule| rule.id).collect();
    let taken = crate::budget::take_mail_rules(&records.join(crate::budget::LEDGER), &folded_ids)?;
    Ok(Some(FoldedMail { rules, added, taken, ids }))
}

/// A fold of the budgets' mail rules taken back (`fold_mail_rules`'s
/// Undo), whole or not at all: only while every rule standing for a mail
/// rule it took is in the list as the fold left it (a rule changed, switched
/// or removed since, here or on another device, refuses it:
/// `undo-too-late`, and nothing changes). Each table it took is put back in
/// the budgets' file first, marked to stay there (`budget::give_back_mail_rules`),
/// then those rules are removed, in one change of the list: the mail rules
/// then propose their lines from the file as before the fold, and are never
/// folded again by themselves. How many mail rules are back in the file.
pub fn unfold_mail_rules(records: &std::path::Path, rules_path: &std::path::Path, folded: &FoldedMail) -> Result<usize, String> {
    let _one = FOLDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let ledger_path = records.join(crate::budget::LEDGER);
    Rules::change(rules_path, |rules| {
        if !folded.rules.iter().all(|rule| rules.get(&rule.id).is_some_and(|now| same(now, rule))) {
            return Err("undo-too-late".to_string());
        }
        // The budgets' file gone meanwhile: nothing to put them back into.
        if !matches!(crate::files::read_list(&ledger_path), Ok(Some(_))) {
            return Err("undo-too-late".to_string());
        }
        let given = crate::budget::give_back_mail_rules(&ledger_path, &folded.taken)?;
        // A table the fold could not take (the sharing rewrote the file meanwhile) is still there:
        // kept too, found by its sharing id alone, never by a place another table may hold now.
        let kept = crate::budget::keep_mail_rules_of_ids(&ledger_path, &folded.ids)?;
        for rule in &folded.rules {
            rules.remove(&rule.id);
        }
        Ok(given + kept.len())
    })
    .and_then(|r| r)
}

/// What a fold did, for its Undo: the rules it added, and the filters as they were.
#[derive(Debug, Clone, Default)]
pub struct Folded {
    pub added: Vec<Rule>,
    pub filters: Vec<crate::rules::Filter>,
}

impl Folded {
    /// Whether this fold has an Undo: only when it added a rule on this
    /// device. Another device's fold, whose rules were here already, only
    /// emptied the filters here: its Undo is that device's.
    pub fn undoable(&self) -> bool {
        !self.added.is_empty()
    }
}

/// The filters folded into `rules` (`folded`), before the first rule of
/// yours that acts on the server, so that they keep running first as they
/// did; a rule another device folded already (the same id) left as it is,
/// but moved into its place: every folded rule present, by its filter's
/// place (`fetch::folded_place`), so that the list reads in one order on
/// every device (a rule that arrives from another device is appended at the
/// end of the list).
pub fn fold(rules: &mut Rules, filters: &[crate::rules::Filter], now: i64) -> Result<Vec<Rule>, String> {
    let mut added = Vec::new();
    for rule in folded(filters, now) {
        if rules.get(&rule.id).is_some() {
            continue;
        }
        let id = rules.put(rule, now)?;
        if let Some(put) = rules.get(&id) {
            added.push(put.clone());
        }
    }
    place_folded(rules);
    Ok(added)
}

/// The folded rules of `rules`, taken out and put back in one block, in
/// their filters' order, before the first other rule that acts on the
/// server (the end of the list when there is none).
fn place_folded(rules: &mut Rules) {
    let (mut taken, kept): (Vec<Rule>, Vec<Rule>) = std::mem::take(&mut rules.rules).into_iter().partition(|r| crate::wiring::fetch::folded_place(r).is_some());
    rules.rules = kept;
    taken.sort_by_key(|r| crate::wiring::fetch::folded_place(r).unwrap_or_default());
    let place = rules.rules.iter().position(crate::wiring::fetch::on_server).unwrap_or(rules.rules.len());
    rules.rules.splice(place..place, taken);
}

/// The fold on this device, once every device that counts runs phase 7
/// (`open`: the sharing's word, `devices::Entry::wiring`; alone, open): the
/// filters of `config` folded into the rules' list in one change, then
/// `[[mail.filter]]` emptied (a filter a newer Sioul wrote stays). None when
/// there is nothing to fold or it is not time yet.
pub fn fold_here(config: &crate::config::Config, config_path: &std::path::Path, open: bool, now: i64) -> Result<Option<Folded>, String> {
    fold_at(config, config_path, &crate::wiring::store::path(), open, now)
}

/// `fold_here` on the rules' list at `rules_path`. The rules are written
/// first, the filters emptied after: stopped between the two, the next
/// fold finds every rule there (the same ids), adds none, and empties the
/// filters. A filter a newer Sioul wrote, or one your word keeps a filter
/// (`Filter::stays`, the fold's Undo), stays as it is.
pub fn fold_at(config: &crate::config::Config, config_path: &std::path::Path, rules_path: &std::path::Path, open: bool, now: i64) -> Result<Option<Folded>, String> {
    let filters = config.mail.filters.clone();
    if !open || filters.iter().all(|f| f.unknown() || f.stays) {
        return Ok(None);
    }
    let added = Rules::change(rules_path, |rules| fold(rules, &filters, now)).and_then(|r| r)?;
    let kept: Vec<crate::rules::Filter> = filters.iter().filter(|f| f.unknown() || f.stays).cloned().collect();
    crate::config::set_filters(config_path, &kept)?;
    Ok(Some(Folded { added, filters }))
}

/// A fold taken back (the Undo of its line, as the budgets' mail rules'
/// fold's), only while every rule it added is as it wrote it or gone (one
/// changed since: `undo-too-late`, nothing changes). The filters are
/// written again first, as they were, each it folded marked to stay a
/// filter (`Filter::stays`), so that no fetch folds them again by itself;
/// then the rules it added are removed. Stopped between the two writes (the
/// rules' list not written, of a newer format, or a rule changed meanwhile),
/// the filters are back beside the rules, never neither: `undo-filters-rules-stay` says so,
/// and « Make them rules » (`let_filters_fold`) keeps the rules alone. A
/// fold that added no rule here has no Undo (`Folded::undoable`): nothing
/// is written.
pub fn unfold_here(config_path: &std::path::Path, folded: &Folded) -> Result<(), String> {
    unfold_at(config_path, &crate::wiring::store::path(), folded)
}

/// `unfold_here` on the rules' list at `rules_path`.
pub fn unfold_at(config_path: &std::path::Path, rules_path: &std::path::Path, folded: &Folded) -> Result<(), String> {
    if !folded.undoable() {
        return Err("undo-too-late".into());
    }
    let changed = |rules: &Rules| folded.added.iter().any(|rule| rules.get(&rule.id).is_some_and(|now| !same(now, rule)));
    // Read first, nothing written: a rule changed since refuses the whole Undo.
    if changed(&Rules::load(rules_path)?) {
        return Err("undo-too-late".into());
    }
    let back: Vec<crate::rules::Filter> = folded.filters.iter().map(|f| crate::rules::Filter { stays: f.stays || !f.unknown(), ..f.clone() }).collect();
    crate::config::set_filters(config_path, &back)?;
    let removed = Rules::change(rules_path, |rules| {
        if changed(&*rules) {
            return false;
        }
        for rule in &folded.added {
            rules.remove(&rule.id);
        }
        true
    });
    match removed {
        Ok(true) => Ok(()),
        Ok(false) => Err("undo-filters-rules-stay".into()),
        Err(e) => {
            eprintln!("sioul: the filters are back, their rules not taken out: {e}");
            Err("undo-filters-rules-stay".into())
        }
    }
}

/// The filters your word kept (`Filter::stays`) let go: made rules by the
/// next fold (`fold_here`, at a fetch once every device that shares your
/// rules runs phase 7). Whether any was kept.
pub fn let_filters_fold(config: &crate::config::Config, config_path: &std::path::Path) -> Result<bool, String> {
    if !config.mail.filters.iter().any(|f| f.stays) {
        return Ok(false);
    }
    let free: Vec<crate::rules::Filter> = config.mail.filters.iter().map(|f| crate::rules::Filter { stays: false, ..f.clone() }).collect();
    crate::config::set_filters(config_path, &free)?;
    Ok(true)
}

#[cfg(test)]
#[path = "migrate_tests.rs"]
mod tests;
