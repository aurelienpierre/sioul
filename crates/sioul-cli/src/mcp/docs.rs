// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's documentation for agents over MCP (8 December 2026): the index
//! as the resource `sioul:documentation/index`, one page as
//! `sioul:documentation/<route>`, and the `docs` tool for a page, a section
//! or a search. The pages and the functions are `crate::docs`', shared with
//! `sioul docs`; here are only MCP's addresses and words.

use super::tools::{Answer, Args};
use crate::Session;
use crate::docs::{CAP, PAGES, capped, closest, find, language, search};
use serde_json::json;

/// The address of the index; a page's is this prefix and its route.
pub const URI_PREFIX: &str = "sioul:documentation/";
pub const INDEX_URI: &str = "sioul:documentation/index";

/// The index, in MCP's words: how to ask the tool and the resources.
pub fn index() -> String {
    crate::docs::index(
        "# Sioul's documentation, offline\n\nEach page: its address (give it to `docs` as `page`, or read the resource sioul:documentation/<address>), its title and what it says. `docs` with a few words finds the best pages; with a page and a section, that section alone. French pages are the same pages under /fr/.",
        "more pages: ask docs with a few words",
    )
}

/// The `docs` tool: a page, a section of it, or the pages for a few words; the index when nothing is asked.
pub(super) fn docs(_s: &Session, args: &Args) -> Result<Answer, String> {
    let page = args.text("page")?;
    let section = args.text("section")?;
    let words = args.text("search")?;
    if let Some(asked) = page {
        let asked = asked.trim_start_matches(URI_PREFIX);
        let found = find(asked).ok_or_else(|| {
            let near: Vec<String> = closest(asked, 3).iter().map(|p| format!("{} ({})", p.route, p.title)).collect();
            format!("No page “{}” in Sioul's documentation. The closest: {}. The index (docs without arguments) lists them all.", crate::one_line(asked), near.join(", "))
        })?;
        let text = match section.as_deref() {
            Some(name) => found.section(name).ok_or_else(|| format!("The page {} has no section “{}”; its sections: {}.", found.route, crate::one_line(name), found.sections.join("; ")))?,
            None => found.body().to_string(),
        };
        let text = capped(&found.headed(&text), Some(found), |left| match left {
            [] => "Cut here; ask for a narrower page or a few words with docs.".to_string(),
            left => format!("Cut here, at {} KB. More in its sections: {}. Ask docs with this page and one section.", CAP / 1000, left.join("; ")),
        });
        return Ok(Answer { data: json!({ "page": found.route, "title": found.title, "sections": found.sections, "text": text }), text });
    }
    if let Some(words) = words {
        let language = args.text("language")?.map(|l| language(&l));
        let found = search(&words, language);
        if found.is_empty() {
            return Ok(Answer { text: format!("No page holds all of “{}”. Try fewer or other words, or read the index (docs without arguments).", crate::one_line(&words)), data: json!({ "pages": [] }) });
        }
        let rows: Vec<serde_json::Value> = found.iter().map(|(p, score)| json!({ "page": p.route, "title": p.title, "description": p.description, "sections": p.sections, "score": score })).collect();
        let lines: Vec<String> = found.iter().map(|(p, _)| format!("- `{}` {}: {}\n  Sections: {}", p.route, p.title, p.description, p.sections.join("; "))).collect();
        let text = capped(&format!("The best pages for “{}”, best first; ask docs with a page, and a section if you like:\n{}", crate::one_line(&words), lines.join("\n")), None, |_| "Cut here; ask for a narrower page or a few words with docs.".to_string());
        return Ok(Answer { text, data: json!({ "pages": rows }) });
    }
    if section.is_some() {
        return Err("A section is asked with its page: give `page` too.".into());
    }
    let text = index();
    Ok(Answer { data: json!({ "pages": PAGES.len() }), text })
}
