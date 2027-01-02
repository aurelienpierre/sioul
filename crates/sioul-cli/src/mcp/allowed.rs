// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an agent may do here (docs/mcp.md, "What an agent may do"): the page
//! Settings ▸ AI agents as it stands now, in the person's own words for its
//! rows, and why a tool is refused. Read only: no tool changes that page.
//!
//! It names what is open. Of what is kept it says the row, as every refusal
//! does, and how many projects are closed, never which.

use super::reach;
use super::tools::{Answer, Args, Tool, find, object};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::agents::{Access, Protection, Reach, TYPES};
use sioul_core::links::Loaded;

pub const TOOLS: [Tool; 1] = [Tool {
    name: "access",
    title: "What an agent may do here",
    description: "What the person opens to agents now, by the names of their rows in Settings ▸ AI agents: each type of thing (off, read, write), each protection and special permission, things in no project, the projects open to you (the closed ones counted). With `tool`: whether that tool may run, and if not, why. Read it before you say that something cannot be done, to name the row that keeps it. Read-only: the person alone changes that page.",
    writes: false,
    idempotent: true,
    open_world: false,
    schema: || object(json!({ "tool": { "type": "string", "description": "A tool's name." }, "action": { "type": "string", "description": "Its action, if it has several." } }), &[]),
    run: access,
}];

fn word(reach: Reach) -> &'static str {
    match reach {
        Reach::Off => "off",
        Reach::Read => "read",
        Reach::Write => "write",
    }
}

fn access(s: &Session, args: &Args) -> Result<Answer, String> {
    let access = Access::of(&s.config);
    if let Some(name) = args.line("tool")? {
        return of_tool(s, &access, &name, args.line("action")?);
    }
    let types: Vec<Value> = TYPES.iter().map(|t| json!({ "type": t.id, "name": s.tr.text(&format!("set-ai-type-{}", t.id), None), "reach": word(access.reach(t.id)) })).collect();
    let protections: Vec<Value> = Protection::ALL.iter().map(|p| json!({ "id": p.id(), "name": s.tr.text(&format!("set-ai-{}", p.id()), None), "open": access.opens(*p) })).collect();
    // The projects open by name, the others counted; nothing of them while their row is off.
    let projects = if access.reach("projects").reads() {
        let loaded = Loaded::read(&s.config);
        let consent = super::access::of(s, &loaded);
        let open: Vec<Value> = loaded.projects.iter().filter(|p| consent.is_open(&p.id)).map(|p| json!({ "id": p.id, "name": p.title })).collect();
        let closed = loaded.projects.len() - open.len();
        json!({ "open": open, "closed": closed })
    } else {
        Value::Null
    };
    let named = |reach: &str| types.iter().filter(|t| t["reach"] == reach).filter_map(|t| t["name"].as_str()).collect::<Vec<_>>().join(", ");
    let some = |names: String| if names.is_empty() { "nothing".to_string() } else { names };
    let marked = |open: bool| some(protections.iter().filter(|p| p["open"] == open).filter_map(|p| p["name"].as_str()).collect::<Vec<_>>().join(", "));
    let outside = s.config.mcp.outside_projects();
    let mut text = vec![
        format!("Read and written: {}.", some(named("write"))),
        format!("Read only: {}.", some(named("read"))),
        format!("Kept from agents: {}.", some(named("off"))),
        format!("Protections and special permissions open: {}. Closed: {}.", marked(true), marked(false)),
        format!("Things in no project: {}.", if outside { "open" } else { "kept from agents" }),
    ];
    if let Some(open) = projects["open"].as_array() {
        text.push(format!("Projects open: {}. Closed: {}.", some(open.iter().filter_map(|p| p["name"].as_str()).map(one_line).collect::<Vec<_>>().join(", ")), projects["closed"]));
    }
    text.push("The person changes this in Settings ▸ AI agents, alone.".into());
    Ok(Answer { text: text.join("\n"), data: json!({ "types": types, "protections": protections, "whereabouts": access.whereabouts, "outside_projects": outside, "projects": projects }) })
}

/// Whether one tool may run now, with its action, as the server asks it before each call.
fn of_tool(s: &Session, access: &Access, name: &str, action: Option<String>) -> Result<Answer, String> {
    let tool = find(name).ok_or_else(|| format!("Sioul has no tool “{}”: tools/list gives them.", one_line(name)))?;
    let arguments = action.map_or_else(|| json!({}), |action| json!({ "action": action }));
    let why = reach::refusal(tool, &arguments, access).or_else(|| reach::feature_off(tool.name, &s.config));
    let writes = reach::writes(tool, &arguments);
    let text = match &why {
        Some(why) => why.clone(),
        None => format!("“{name}” may run here{}. What it is asked for may still be kept: a project closed to agents, a person, a protection.", if writes { ", and writes" } else { "" }),
    };
    Ok(Answer { text, data: json!({ "tool": tool.name, "may_run": why.is_none(), "writes": writes, "why": why }) })
}
