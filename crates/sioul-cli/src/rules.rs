// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul rules`: older settings into rules of the list (docs/rules.md,
//! "Older settings into rules"; `sioul_core::wiring::migrate`). `migrate
//! --dry-run` says what each older setting becomes, in the editor's words,
//! and what stays where it is and why, writing nothing; `migrate` does it,
//! one change of the list (the window's Rules page offers its Undo).
//! `twins --dry-run` lists the rules that do exactly what another rule does
//! (`Rules::twins`, never run), and `twins` removes them, the one that acts
//! kept: Sioul never removes a rule of yours by itself.

use crate::Session;
use clap::Subcommand;
use sioul_core::wiring::migrate;

#[derive(Subcommand)]
pub(crate) enum RulesCommand {
    /// Older settings (projects' routes and their tasks, topics' senders, rules
    /// an older Sioul saved) become rules of the list, each doing what it did;
    /// what cannot stays where it is, said why. Nothing changes with --dry-run.
    Migrate {
        #[arg(long)]
        dry_run: bool,
    },
    /// Rules that do exactly what another rule does (two devices converting
    /// the same settings made such twins): each said with the one kept, then
    /// removed. The one kept is the one that acts. Nothing changes with
    /// --dry-run.
    Twins {
        #[arg(long)]
        dry_run: bool,
    },
}

pub(crate) fn run(s: &Session, command: RulesCommand) -> Result<(), String> {
    let dry_run = match command {
        RulesCommand::Migrate { dry_run } => dry_run,
        RulesCommand::Twins { dry_run } => return twins(s, dry_run),
    };
    let plan = migrate::plan_here(&s.config, &s.tr)?;
    if plan.count() == 0 && plan.stays.is_empty() {
        println!("{}", s.tr.text("rules-migrate-nothing", None));
        return Ok(());
    }
    if !plan.becomes.is_empty() {
        println!("{}", s.tr.text("rules-migrate-becomes", None));
        for change in &plan.becomes {
            println!("  • {}", crate::plain_lines(&change.sentence));
        }
    }
    if !plan.stays.is_empty() {
        println!("{}", s.tr.text("rules-migrate-stays", None));
        for change in &plan.stays {
            println!("  • {}", crate::plain_lines(&change.sentence));
            println!("    {}", crate::plain_lines(&change.why));
        }
    }
    if dry_run || plan.count() == 0 {
        return Ok(());
    }
    let now = sioul_core::zone::now().timestamp().as_second();
    let applied = migrate::convert_here(&s.config, &s.tr, now)?;
    println!("{}", s.tr.text("rules-migrate-done", Some(&s.tr.counted(applied.count()))));
    Ok(())
}

/// `sioul rules twins [--dry-run]`: each twin said under the rule kept, then
/// removed in one change of the list, unless it is a dry run. A twin whose
/// rule was converted from a route that still names it in its project is
/// kept in place of its first, so that the route stays retired by its id
/// on every device (`ProjectStore::retire_converted`).
fn twins(s: &Session, dry_run: bool) -> Result<(), String> {
    use sioul_core::wiring::store::{self, Rules};
    let path = store::path();
    let list = Rules::load(&path)?;
    let projects = s.config.places().and_then(|places| sioul_core::projects::ProjectStore::open(&places).ok());
    let found = removable_twins(&list, projects.as_ref());
    if found.is_empty() {
        println!("{}", s.tr.text("rules-twins-none", None));
        return Ok(());
    }
    let names = sioul_core::wiring::words::Names::load(&s.config, projects.as_ref(), &list);
    println!("{}", s.tr.text(if dry_run { "rules-twins-would" } else { "rules-twins-removing" }, Some(&s.tr.counted(found.len()))));
    for (twin, kept) in &found {
        let Some(rule) = list.get(twin) else { continue };
        println!("  • {}", crate::plain_lines(&sioul_core::wiring::words::sentence(rule, &names, &s.tr)));
        println!("    {}", s.say("rules-twins-ids", &[("twin", twin.clone()), ("kept", kept.clone())]));
    }
    if dry_run {
        return Ok(());
    }
    let removed = Rules::change(&path, |rules| remove_twins(rules, &found, projects.as_ref()))?;
    println!("{}", s.tr.text("rules-twins-removed", Some(&s.tr.counted(removed))));
    Ok(())
}

/// The twins said (`found`) removed from the list as it is written now: only
/// those that are still twins of the same kept rule there, worked out again
/// on that list. Between the listing and the change the window or the
/// sharing may have turned the kept rule off or changed one of the pair: the
/// rule that acts then is never removed. How many were removed.
fn remove_twins(rules: &mut sioul_core::wiring::store::Rules, found: &[(String, String)], projects: Option<&sioul_core::projects::ProjectStore>) -> usize {
    let now = removable_twins(rules, projects);
    now.iter().filter(|pair| found.contains(pair)).filter(|(twin, _)| rules.remove(twin)).count()
}

/// The twins to remove, each with the rule kept for it: `Rules::twins`,
/// except that where the first's origin names no route of its project and a
/// twin's does, that twin is kept instead and the first removed.
fn removable_twins(list: &sioul_core::wiring::store::Rules, projects: Option<&sioul_core::projects::ProjectStore>) -> Vec<(String, String)> {
    let present = |origin: &str| -> bool {
        let parts: Vec<&str> = origin.split('/').collect();
        match parts.as_slice() {
            ["project", project, "route", id] | ["project", project, "route", id, "task"] => projects.and_then(|p| p.get(project)).is_some_and(|p| p.routes.iter().any(|r| r.id == *id)),
            _ => false,
        }
    };
    let origin = |id: &str| list.get(id).map(|r| r.origin.clone()).unwrap_or_default();
    // Each family: its first, and its twins.
    let mut families: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for (twin, first) in list.twins() {
        families.entry(first).or_default().push(twin);
    }
    let mut out = Vec::new();
    for (first, twins) in families {
        let mut all = vec![first.clone()];
        all.extend(twins);
        let kept = all.iter().find(|id| present(&origin(id))).cloned().unwrap_or(first);
        out.extend(all.into_iter().filter(|id| *id != kept).map(|id| (id, kept.clone())));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::wiring::store::{Condition, Param, Rule, Rules, Then, When};

    fn rule(id: &str, since: i64, origin: &str) -> Rule {
        Rule {
            id: id.into(),
            on: true,
            since,
            origin: origin.into(),
            when: When { kind: "message".into(), event: "arrives".into(), conditions: vec![Condition { field: "sender-domain".into(), test: "is".into(), value: vec!["impots.example".into()], until: String::new() }], ..When::default() },
            then: Then { kind: "message".into(), action: "tie-to-project".into(), with: [("project".to_string(), Param::Text("taxes".into()))].into_iter().collect() },
            ..Rule::default()
        }
    }

    /// Two devices converting the same route made two rules: the one whose
    /// origin names a route still in the project is kept, the other removed,
    /// whichever acts from earlier; a rule doing something else stays.
    #[test]
    fn the_twin_naming_a_route_that_is_there_is_kept() {
        let mut other = rule("other", 1, "");
        other.then.with.insert("project".into(), Param::Text("shop".into()));
        let mut list = Rules::default();
        list.rules = vec![rule("phone", 10, "project/taxes/route/p1"), rule("computer", 20, "project/taxes/route/c1"), other];
        assert_eq!(list.twins().into_iter().collect::<Vec<_>>(), [("computer".to_string(), "phone".to_string())], "the earliest acts");
        let route = sioul_core::projects::Route { id: "c1".into(), from_domains: vec!["impots.example".into()], ..sioul_core::projects::Route::default() };
        let project = sioul_core::projects::Project { id: "taxes".into(), routes: vec![route], ..sioul_core::projects::Project::default() };
        let store = sioul_core::projects::ProjectStore { root: std::env::temp_dir(), notes: std::env::temp_dir(), projects: vec![project], ties: Default::default(), people: Default::default() };
        assert_eq!(removable_twins(&list, Some(&store)), [("phone".to_string(), "computer".to_string())]);
        assert_eq!(removable_twins(&list, None), [("computer".to_string(), "phone".to_string())], "no projects: the one that acts is kept");
    }

    /// Listed, then the kept rule turned off before the change (the window
    /// or the sharing, meanwhile): the other one now acts and stays; a twin
    /// still a twin of the same rule goes.
    #[test]
    fn a_twin_that_acts_by_the_time_of_the_change_stays() {
        let mut list = Rules::default();
        list.rules = vec![rule("first", 10, ""), rule("second", 20, "")];
        let found = removable_twins(&list, None);
        assert_eq!(found, [("second".to_string(), "first".to_string())]);
        let mut changed = list.clone();
        changed.rules[0].on = false;
        assert_eq!(remove_twins(&mut changed, &found, None), 0, "the one acting now is kept");
        assert!(changed.get("second").is_some());
        let mut same = list.clone();
        assert_eq!(remove_twins(&mut same, &found, None), 1);
        assert!(same.get("second").is_none() && same.get("first").is_some());
    }
}
