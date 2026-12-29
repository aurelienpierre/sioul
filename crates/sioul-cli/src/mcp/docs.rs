// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's documentation for agents over MCP (8 December 2026): the index
//! as the resource `sioul:documentation/index`, one page as
//! `sioul:documentation/<route>`, and the `docs` tool for a page, a section
//! a place of the window or a search. The pages and the functions are
//! `sioul-manual`'s, shared with `sioul docs` and the window's manual; here
//! are only MCP's addresses and words.

use super::tools::{Answer, Args};
use crate::Session;
use crate::docs::{CAP, address_of, asked_place, capped, closest, find, language, pages, place_said, places_index, search, search_sections, sheet};
use serde_json::json;

/// The address of the index; a page's is this prefix and its route.
pub const URI_PREFIX: &str = "sioul:documentation/";
pub const INDEX_URI: &str = "sioul:documentation/index";
/// The address of the places' index: the window's places, each with its section.
pub const PLACES_URI: &str = "sioul:documentation/places";

/// The index, in MCP's words: how to ask the tool and the resources.
pub fn index() -> String {
    crate::docs::index(
        "# Sioul's documentation, offline\n\nEach page: its address (give it to `docs` as `page`, or read the resource sioul:documentation/<address>), its title and what it says. `docs` with a few words finds the best pages; with a page and a section, that section alone. French pages are the same pages under /fr/.",
        "more pages: ask docs with a few words",
    )
}

/// The places' index, in MCP's words.
pub fn places() -> String {
    places_index(
        "# The places of Sioul's window\n\nEach place: its address (give it to `docs` as `place`), its name as the window writes it, and its first sentence. A place's section is the very one the window's « ? » opens there: short, and complete for what is done there. French: `language: \"fr\"`, the same addresses.",
        language("en"),
    )
}

/// The `docs` tool: a page, a section of it, a place of the window, or the
/// sections and the pages for a few words; the index when nothing is asked.
pub(super) fn docs(_s: &Session, args: &Args) -> Result<Answer, String> {
    if let Some(asked) = args.text("place")? {
        let spoken = args.text("language")?.map_or(language("en"), |l| language(&l));
        let found = asked_place(asked.trim_start_matches(URI_PREFIX), spoken);
        return match found.as_slice() {
            [] => Err(format!("No place “{}” in Sioul's guide. `docs` with index: \"places\" lists them; with search, the best sections for a few words.", crate::one_line(&asked))),
            [place] => {
                let made = sheet(place);
                let text = capped(&place_said(place), None, |_| "Cut here; ask for a section under it by its address.".to_string());
                let under: Vec<serde_json::Value> = made.links.iter().map(|l| json!({ "place": l.address, "title": l.title })).collect();
                Ok(Answer { data: json!({ "place": made.address, "title": made.title, "page": place.page.route, "under": under, "text": text }), text })
            }
            several => {
                let rows: Vec<serde_json::Value> = several.iter().map(|p| json!({ "place": address_of(p.page, &p.section), "title": p.section.title, "page": p.page.route })).collect();
                let lines: Vec<String> = several.iter().map(|p| format!("- `{}` {}: {}", address_of(p.page, &p.section), p.page.title, p.section.title)).collect();
                Ok(Answer { text: format!("Several places are named “{}”; ask for one by its address:\n{}", crate::one_line(&asked), lines.join("\n")), data: json!({ "places": rows }) })
            }
        };
    }
    if args.text("index")?.as_deref() == Some("places") {
        let text = places();
        return Ok(Answer { data: json!({ "places": crate::docs::places(language("en")).len() }), text });
    }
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
        // The sections first: a few hundred words each, where a page may hold 30 KB.
        let best = search_sections(&words, language.unwrap_or(crate::docs::language("en")), 8);
        let sections: Vec<serde_json::Value> = best.iter().map(|p| json!({ "place": address_of(p.page, &p.section), "title": p.section.title, "page": p.page.route, "length": p.section.text.len() })).collect();
        let first: Vec<String> = best.iter().map(|p| format!("- `{}` {}: {} ({} characters)", address_of(p.page, &p.section), p.page.title, p.section.title, p.section.text.chars().count())).collect();
        let first = if first.is_empty() { String::new() } else { format!("The best sections for “{}”, best first; ask docs with place:\n{}\n\n", crate::one_line(&words), first.join("\n")) };
        let text = capped(&format!("{first}The best pages for “{}”, best first; ask docs with a page, and a section if you like:\n{}", crate::one_line(&words), lines.join("\n")), None, |_| "Cut here; ask for a narrower page or a few words with docs.".to_string());
        return Ok(Answer { text, data: json!({ "sections": sections, "pages": rows }) });
    }
    if section.is_some() {
        return Err("A section is asked with its page: give `page` too.".into());
    }
    let text = index();
    Ok(Answer { data: json!({ "pages": pages().count() }), text })
}
