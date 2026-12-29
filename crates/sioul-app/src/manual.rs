// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The window's manual (docs/manual.md): the guide's sections, built into the
//! program by `sioul-manual`, as `ManualSheet.qml` shows them. Nothing here
//! reads a file or the network: every answer is made of text the program
//! holds, so that the window's thread may ask.

use crate::backend::tr;
use sioul_manual::{Place, address_of, place, places, search_sections, sheet};

/// The sections a search gives at most.
const MOST: usize = 12;

fn spoken() -> &'static str {
    sioul_manual::language(tr().language())
}

/// One section, as the sheet shows it: `{address, title, page, html, links:
/// [{title, address}], web}`; "" when there is none at `address`.
pub(crate) fn section(address: &str) -> String {
    section_in(address, spoken())
}

fn section_in(address: &str, language: &str) -> String {
    let Some(found) = place(address, language) else { return String::new() };
    let made = sheet(&found);
    let links: Vec<serde_json::Value> = made.links.iter().map(|l| serde_json::json!({ "title": l.title, "address": l.address })).collect();
    serde_json::json!({
        "address": made.address,
        "title": made.title,
        "page": made.page,
        "html": sioul_core::compose::markdown_html(&made.markdown),
        "links": links,
        "web": made.web,
    })
    .to_string()
}

/// The best sections for a few words, best first: `[{address, title, page}]`.
pub(crate) fn found(words: &str) -> String {
    listed(&search_sections(words, spoken(), MOST))
}

/// The window's places, in the guide's order: `[{address, title, page}]`.
pub(crate) fn contents() -> String {
    listed(&places(spoken()))
}

fn listed(places: &[Place]) -> String {
    let rows: Vec<serde_json::Value> = places.iter().map(|p| serde_json::json!({ "address": address_of(p.page, &p.section), "title": sheet(p).title, "page": p.page.title })).collect();
    serde_json::Value::Array(rows).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every address the window's QML gives to a « ? » is a section of the
    /// guide, in both languages, and the guide's list of the window's places
    /// is those, none more and none missing.
    #[test]
    fn every_address_of_the_window_is_a_section_of_the_guide() {
        let mut named = std::collections::BTreeSet::new();
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/qml"))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "qml") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
                    for address in line.split('"').skip(1).step_by(2).filter(|w| is_address(w)) {
                        named.insert(address.to_string());
                        for language in ["en", "fr"] {
                            if language == "fr" && !sioul_manual::french_is_in() {
                                continue;
                            }
                            assert_ne!(section_in(address, sioul_manual::language(language)), "", "{}: {address} is no section of the guide ({language})", path.display());
                        }
                    }
                }
            }
        }
        let listed: std::collections::BTreeSet<String> = sioul_manual::PLACES.iter().map(|a| a.to_string()).collect();
        assert_eq!(named, listed, "the window's QML, then the guide's list (sioul-manual, `PLACES`)");
    }

    /// "settings#hours": a page of the guide and one of its headings.
    fn is_address(word: &str) -> bool {
        word.split_once('#').is_some_and(|(page, anchor)| {
            let plain = |part: &str| part.len() > 2 && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            plain(page) && plain(anchor)
        })
    }

    /// A section is short HTML with links the sheet follows, and the command
    /// line gives the very same words (`sioul docs --place`).
    #[test]
    fn a_section_is_said_as_the_guide_writes_it() {
        let said: serde_json::Value = serde_json::from_str(&section_in("first-steps#keys", "en")).unwrap();
        assert_eq!(said["address"], "first-steps#keys");
        assert!(said["html"].as_str().unwrap().starts_with("<p>"), "{said}");
        assert!(!said["html"].as_str().unwrap().contains("<img"), "{said}");
        assert_eq!(section_in("no-page#here", "en"), "");
        let rows: Vec<serde_json::Value> = serde_json::from_str(&listed(&search_sections("folder", "en", MOST))).unwrap();
        assert!(!rows.is_empty() && rows.len() <= MOST);
    }
}
