// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The brands a forged message may borrow (docs/mcp.md, "The brands";
//! docs/words.md, "Brands"), read and written by an agent with `brands`:
//! every field of a brand as Sioul uses it (its names and domains, whether
//! it is an everyday word, whether its fakes move or are only marked, where
//! it comes from, and what the brand data says of it), the person's own
//! changes, and the person's own domains, which are never a brand.
//!
//! A change goes through the writers the Words tab uses (`words::set_brand`,
//! `remove_brand`, `reset_brand`), into the default profile's config.toml in
//! the sealed store, and is said in the window with Undo, as `edit_config`'s
//! changes are. Only when the person asked for it.

use super::tools::{Answer, Args, Tool, object};
use crate::Session;
use serde_json::{Value, json};
use std::path::Path;

pub const TOOLS: &[Tool] = &[Tool {
    name: "brands",
    title: "Brands forged mail borrows",
    description: "Lists, or changes in the person's own words, the brands whose names a forged message may borrow (Settings ▸ Words, “Borrowed names”): each with its names and domains, whether it is also an everyday word (then it counts only alone or beside the words of a service), whether a message borrowing it moves into the folder for forged mail or is only marked, where it comes from (Sioul's packs, the brand data gathered from public sources, the person's own words, a mail host), and the brand data's facts (countries, sources, confidence, each domain's mail records). `list` reads them, with the person's own changes and own domains (never a brand); `set` makes one brand as asked (its domains, everyday, moves), adding it when it is new; `remove` takes one out; `reset` takes the person's changes to one brand, or to all, back to what Sioul ships. A change changes config.toml as the Words tab does, and is said in Sioul's window with Undo. Only when the person asked for it; say the change first.",
    writes: true,
    idempotent: true,
    open_world: false,
    schema: || {
        object(
            json!({
                "action": { "type": "string", "enum": ["list", "set", "remove", "reset"], "description": "List the brands, set one, remove one, or reset one or all to what Sioul ships." },
                "name": { "type": "string", "description": "For list: words a brand's name or domain holds. For set, remove and reset: the brand's name, as list gives it (capitals and accents aside)." },
                "domains": { "type": "array", "items": { "type": "string" }, "description": "For set: every domain the brand sends mail from, as it should be (exemple.fr, mail.exemple.fr, or a top-level domain of its own); a sender in one of them, or below, is genuine." },
                "everyday": { "type": "boolean", "description": "For set: whether the name is also an everyday word or a place, which counts only alone or beside the words of a service." },
                "moves": { "type": "boolean", "description": "For set: whether a message borrowing it moves into the folder for forged mail (true), or is only marked where it arrived (false)." },
                "first_name": { "type": "boolean", "description": "For set: whether the name is also a first name people sign with, which never counts standing alone." },
                "genuine": { "type": "array", "items": { "type": "string" }, "description": "For set: the domains the person said genuine for this name (“It is genuine”), as they should be; an empty list takes them all back. Kept apart from the brand's own domains." },
                "limit": { "type": "integer", "description": "For list: how many brands at most (100 by default)." }
            }),
            &["action"],
        )
    },
    run: brands,
}];

/// Runs `brands`.
pub(super) fn brands(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    match action.as_str() {
        "list" => list(s, args),
        "set" | "remove" | "reset" => {
            let name = args.line("name")?;
            let domains = if args.has("domains") { Some(args.list("domains")?) } else { None };
            let everyday = if args.has("everyday") { Some(args.flag("everyday")?) } else { None };
            let moves = if args.has("moves") { Some(args.flag("moves")?) } else { None };
            let first_name = if args.has("first_name") { Some(args.flag("first_name")?) } else { None };
            let genuine = if args.has("genuine") { Some(args.list("genuine")?) } else { None };
            let change = match action.as_str() {
                "set" => Change::Set { name: name.ok_or("set needs the brand's “name”.")?, domains, everyday, moves, first_name, genuine },
                "remove" => Change::Remove { name: name.ok_or("remove needs the brand's “name”.")? },
                _ => Change::Reset { name },
            };
            let path = super::settings::writable_config(s)?;
            let said = written(&path, &change, change.line(s))?;
            Ok(Answer { text: super::settings::told(said), data: json!({ "file": "config.toml", "action": action, "updated": true, "sealed": true }) })
        }
        _ => Err("action is list, set, remove or reset.".into()),
    }
}

/// One change of the person's brands.
pub(super) enum Change {
    Set { name: String, domains: Option<Vec<String>>, everyday: Option<bool>, moves: Option<bool>, first_name: Option<bool>, genuine: Option<Vec<String>> },
    Remove { name: String },
    Reset { name: Option<String> },
}

impl Change {
    /// The window's sentence for it.
    fn line(&self, s: &Session) -> String {
        match self {
            Change::Set { name, .. } => s.say("agent-brand-set", &[("name", name.clone())]),
            Change::Remove { name } => s.say("agent-brand-removed", &[("name", name.clone())]),
            Change::Reset { name: Some(name) } => s.say("agent-brand-reset", &[("name", name.clone())]),
            Change::Reset { name: None } => s.say("agent-brands-reset", &[]),
        }
    }
}

/// `change` written into `path` by the Words tab's writers, and said in the
/// window with Undo (`settings::change_and_say`); none when nothing changed.
pub(super) fn written(path: &Path, change: &Change, line: String) -> Result<Option<String>, String> {
    super::settings::change_and_say(
        path,
        || match change {
            Change::Set { name, domains, everyday, moves, first_name, genuine } => {
                // What the person said genuine first: a name it alone names is then a brand to set.
                if let Some(genuine) = genuine {
                    sioul_core::words::set_genuine(path, name, genuine)?;
                }
                let more = domains.is_some() || everyday.is_some() || moves.is_some() || first_name.is_some();
                if more || genuine.is_none() { sioul_core::words::set_brand(path, name, domains.as_deref(), *everyday, *moves, *first_name) } else { Ok(()) }
            }
            Change::Remove { name } => sioul_core::words::remove_brand(path, name),
            Change::Reset { name } => sioul_core::words::reset_brand(path, name.as_deref()),
        },
        |_| line,
    )
}

/// Where a brand of the list comes from: the person's words, Sioul's packs, the brand data, a mail host.
fn origin(name: &str, shipped: &[(String, Vec<String>)], packs: &[String], data: &sioul_core::brands::Data) -> &'static str {
    let folded = sioul_core::words::folded(name);
    if !shipped.iter().any(|(n, _)| sioul_core::words::folded(n) == folded) {
        return "yours or a mail host";
    }
    if packs.contains(&folded) || data.claiming(name).is_none() { "packs" } else { "brand data" }
}

/// The brands as Sioul uses them for the session's configuration, with the
/// person's own changes and own domains.
fn list(s: &Session, args: &Args) -> Result<Answer, String> {
    let config = sioul_core::config::Config::load(&s.config_path).unwrap_or_else(|_| s.config.clone());
    let words = sioul_core::words::Words::of(&config);
    let compared = sioul_core::words::compared(&config);
    let shipped = sioul_core::settings::names_at(&compared.shipped, "brands.brands");
    let packs: Vec<String> = sioul_core::words::pack_brand_names(&config).iter().map(|n| sioul_core::words::folded(n)).collect();
    let data = sioul_core::brands::shipped();
    let wanted = args.text("name")?.map(|w| sioul_core::words::folded(&w));
    let limit = args.number("limit", 100, 1, 5000)? as usize;
    let is_in = |list: &[String], name: &str| list.iter().any(|n| sioul_core::words::folded(n) == sioul_core::words::folded(name));
    let matching: Vec<&(String, Vec<String>)> = words
        .brands
        .brands
        .iter()
        .filter(|(name, domains)| wanted.as_deref().is_none_or(|w| sioul_core::words::folded(name).contains(w) || domains.iter().any(|d| d.to_ascii_lowercase().contains(w))))
        .collect();
    let brands: Vec<Value> = matching
        .iter()
        .take(limit)
        .map(|(name, domains)| {
            let from = origin(name, &shipped, &packs, data);
            let mut brand = json!({
                "name": name,
                "domains": domains,
                "everyday": is_in(&words.brands.everyday, name),
                "moves": !is_in(&words.brands.marks_only, name),
                "first_name": is_in(&words.brands.first_names, name),
                "genuine": words.brands.genuine.iter().filter(|(n, _)| sioul_core::words::folded(n) == sioul_core::words::folded(name)).flat_map(|(_, d)| d.clone()).collect::<Vec<_>>(),
                "from": from,
            });
            if let Some(found) = data.claiming(name)
                && let Ok(facts) = serde_json::to_value(found)
            {
                brand["brand_data"] = facts;
            }
            brand
        })
        .collect();
    let yours = config.words.get("brands").and_then(|b| serde_json::to_value(b).ok()).unwrap_or(Value::Null);
    let own = sioul_core::lookalike::own_domains(&words.brands.shared, config.accounts.iter().filter_map(|a| a.address.as_deref()));
    let lines: Vec<String> = brands
        .iter()
        .map(|b| {
            let domains: Vec<&str> = b["domains"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let how = [(b["everyday"] == true).then_some("everyday word"), (b["first_name"] == true).then_some("a first name"), (b["moves"] == false).then_some("only marked")].into_iter().flatten().collect::<Vec<_>>();
            format!("- {}: {} ({}{})", b["name"].as_str().unwrap_or_default(), domains.join(", "), b["from"].as_str().unwrap_or_default(), if how.is_empty() { String::new() } else { format!("; {}", how.join(", ")) })
        })
        .collect();
    let more = matching.len().saturating_sub(brands.len());
    let text = format!(
        "{} brands a forged message may borrow{}{}:\n{}\nThe person's own domains, never a brand: {}.\nThe brand data: {} brands, made on {} from {}.",
        matching.len(),
        if wanted.is_some() { " match" } else { "" },
        if more > 0 { format!(", the first {} here", brands.len()) } else { String::new() },
        lines.join("\n"),
        if own.is_empty() { "none".to_string() } else { own.join(", ") },
        data.brands.len(),
        data.generated,
        data.sources.keys().cloned().collect::<Vec<_>>().join(", "),
    );
    Ok(Answer {
        text,
        data: json!({
            "brands": brands,
            "count": matching.len(),
            "yours": yours,
            "own_domains": own,
            "countries": words.countries,
            "brand_data": { "format": data.format, "generated": data.generated, "sources": data.sources, "brands": data.brands.len() },
        }),
    })
}
