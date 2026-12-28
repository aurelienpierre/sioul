// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Routes that make tasks, in the window (docs/notes-folder.md, "Routes that
//! make tasks"): the tasks made of mail as it arrives (`arrivals`, which the
//! core's one function makes on every device), each said once in the status
//! line (`said`); a project's models as its routes' lines say them
//! (`models`). The form of such a route (RouteTask.qml) went on 28 December
//! 2026: nothing opened it since a project's mail card became rules, and
//! a rule makes such tasks now (docs/rules.md).

use crate::backend::{QtThread, Shared, json, load_config, say, tell, tr};
use serde::Serialize;
use sioul_core::projects::{Model, ProjectStore};
use sioul_core::routetasks::{self, Outcome};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The projects as this device keeps them, their mail ties aside.
fn store() -> Option<ProjectStore> {
    load_config().places().and_then(|places| ProjectStore::open(&places).ok())
}

/// What was made, said once: one task by its title, its list and its day;
/// several by how many. Their accounts told, the plan made again.
pub(crate) fn said(qt: &QtThread, shared: &Arc<Shared>, out: &Outcome) {
    for problem in &out.problems {
        eprintln!("sioul: routetasks: {problem}");
    }
    let Some(first) = out.made.first() else { return };
    let accounts: BTreeSet<&str> = out.made.iter().map(|m| m.account.as_str()).collect();
    for account in accounts {
        crate::pim::nudge(shared, account);
    }
    let today = sioul_core::zone::now().date();
    let line = if out.made.len() == 1 {
        say("routetasks-made", &[("title", first.title.clone()), ("list", first.list.clone()), ("day", tr().day_in(first.due, today))])
    } else {
        let mut args = tr().counted(out.made.len());
        args.set("list", first.list.clone());
        tr().text("routetasks-made-many", Some(&args))
    };
    tell(qt, shared, line);
    crate::work::show_work(qt, shared);
}

/// A model as a route's line says it.
#[derive(Debug, Clone, Default, Serialize)]
struct ModelLine {
    id: String,
    name: String,
    /// "Asked 3 business days after the mail · About 15 minutes · Uses 1 Stamps · in Work".
    summary: String,
    /// The number of business days is not said (a file written by hand).
    missing: bool,
}

/// What a model makes, in words.
fn summary(model: &Model) -> String {
    let mut parts = Vec::new();
    parts.push(match model.business_days {
        Some(n) => {
            let mut args = tr().counted(usize::try_from(n).unwrap_or(0));
            args.set("n", n);
            tr().text("routetasks-days", Some(&args))
        }
        None => tr().text("routetasks-days-missing", None),
    });
    if let Some(minutes) = model.estimate {
        parts.push(sioul_core::taskview::estimate_text(tr(), minutes));
    }
    if !model.supplies.is_empty() {
        let list = load_config().records_root().and_then(|root| sioul_core::supplies::List::load(&root).ok()).unwrap_or_default();
        let what: Vec<String> = model.supplies.iter().map(|u| sioul_core::supplies::named(u, &list, tr())).collect();
        parts.push(say("supplies-task-uses", &[("what", what.join(", "))]));
    }
    let config = load_config();
    let list = routetasks::list_for(model, &config).map(|c| c.name).unwrap_or_default();
    if !list.is_empty() {
        parts.push(say("routetasks-in-list", &[("list", list)]));
    }
    parts.join(" · ")
}

/// A project's models, for its routes' lines (`SettingRow.qml`), as JSON.
pub(crate) fn models(project: &str) -> String {
    let Some(store) = store() else { return "[]".into() };
    let Some(project) = store.get(project) else { return "[]".into() };
    let lines: Vec<ModelLine> = project.models.iter().map(|m| ModelLine { id: m.id.clone(), name: m.name.clone(), summary: summary(m), missing: m.business_days.is_none() }).collect();
    json(&lines)
}
