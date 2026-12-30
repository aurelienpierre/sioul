// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul docs`: Sioul's documentation from a shell, offline and by topic
//! (8 December 2026), never the person's data. The pages and the functions
//! that read them are `sioul-manual`'s, which the MCP server's `docs` tool
//! (`mcp::docs`) and the window's manual use too; here are only the shell's
//! arguments and words.
//!
//! - **an index** of the pages, or of the window's places (`--places`);
//! - **one page**, or **one section** of it by its heading;
//! - **one place** of the window (`--place settings#extensions`, or its name
//!   as the window writes it): the section its « ? » opens, alone;
//! - **a search**: the best sections and the pages for a few words.
//!
//! Every answer is cut at `CAP` bytes (`capped`), with the sections left to
//! ask for.

use crate::Session;
pub use sioul_manual::{CAP, INDEX_CAP, Page, Place, address_of, bare, capped, closest, find, in_language, index, language, pages, place, places, places_named, search, search_sections, sheet};

/// The places' index: `intro`, then every place of the window by page of
/// the guide, each with its address, its name and its first sentence.
pub fn places_index(intro: &str, language: &str) -> String {
    let mut out = format!("{}\n", intro.trim_end());
    let mut page = "";
    for found in places(language) {
        if page != found.page.route {
            page = found.page.route;
            out.push_str(&format!("\n## {} (`{page}`)\n", found.page.title));
        }
        let line = format!("- `{}` {}: {}\n", address_of(found.page, &found.section), found.section.title, first_sentence(&sheet(&found).markdown));
        if out.len() + line.len() > INDEX_CAP - 200 {
            out.push_str("- …\n");
            break;
        }
        out.push_str(&line);
    }
    out
}

/// A section's first sentence, at most 140 characters.
fn first_sentence(markdown: &str) -> String {
    let flat = markdown.split("\n\n").next().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let sentence = flat.split_inclusive(". ").next().unwrap_or(&flat).trim();
    if sentence.chars().count() > 140 { format!("{}…", sentence.chars().take(139).collect::<String>()) } else { sentence.to_string() }
}

/// What a place's address or its name leads to: one section, several of that
/// name, or none.
pub fn asked_place(asked: &str, language: &str) -> Vec<Place> {
    match place(asked, language) {
        Some(found) => vec![found],
        None => places_named(asked, language),
    }
}

/// A place's section as it is read alone: its title, its page and its
/// address, its own words, then the sections under it with their addresses.
pub fn place_said(found: &Place) -> String {
    let made = sheet(found);
    let mut out = format!("{} · {} (`{}`)\n\n{}", made.title, made.page, made.address, made.markdown);
    if !made.links.is_empty() {
        out.push_str("\n");
        for link in &made.links {
            out.push_str(&format!("\n- {}: `{}`", link.title, link.address));
        }
    }
    out
}

/// `sioul docs`: Sioul's documentation from a shell, for an agent without
/// MCP or a person, on the same pages and functions as the MCP tool.
#[derive(clap::Args)]
pub(crate) struct DocsArgs {
    /// A page's address from the index (/guide/settings.html, guide/settings, /fr/guide/settings.html) or its file; without one, the index.
    route: Option<String>,
    /// With a page: one of its sections, by its heading.
    #[arg(long, requires = "route")]
    section: Option<String>,
    /// A few words: the sections and the pages that hold all of them, best first.
    #[arg(long, num_args = 1.., conflicts_with = "route")]
    search: Vec<String>,
    /// A place of the window: the section its « ? » opens, by its address (settings#extensions) or its name.
    #[arg(long, conflicts_with_all = ["route", "search"])]
    place: Option<String>,
    /// The index of the window's places.
    #[arg(long, conflicts_with_all = ["route", "search", "place"])]
    places: bool,
    /// en or fr: with --search, only this language; with a page or a place, its version in this language (a place's: Sioul's own when not said).
    #[arg(long, value_parser = ["en", "fr"])]
    lang: Option<String>,
}

pub(crate) fn run(s: &Session, args: DocsArgs) -> Result<(), String> {
    println!("{}", answer(s, &args)?);
    Ok(())
}

/// What `sioul docs` prints, or why it cannot.
fn answer(s: &Session, args: &DocsArgs) -> Result<String, String> {
    let kb = (CAP / 1000).to_string();
    let spoken = args.lang.as_deref().map_or_else(|| language(s.tr.language()), language);
    if args.places {
        let intro = format!("# {}\n\n{}", s.say("docs-cli-places-title", &[]), s.say("docs-cli-places-intro", &[]));
        return Ok(places_index(&intro, spoken));
    }
    if let Some(asked) = args.place.as_deref() {
        return match asked_place(asked, spoken).as_slice() {
            [] => Err(s.say("docs-cli-no-place", &[("asked", crate::one_line(asked))])),
            [found] => Ok(capped(&place_said(found), None, |_| s.say("docs-cli-cut-narrower", &[("kb", kb)]))),
            several => Ok(format!("{}\n{}", s.say("docs-cli-places-named", &[("asked", crate::one_line(asked))]), several.iter().map(|p| format!("- `{}` {}: {}", address_of(p.page, &p.section), p.page.title, p.section.title)).collect::<Vec<_>>().join("\n"))),
        };
    }
    if !args.search.is_empty() {
        let words = crate::one_line(&args.search.join(" "));
        let found = search(&words, args.lang.as_deref().map(language));
        if found.is_empty() {
            return Err(s.say("docs-cli-none-found", &[("words", words)]));
        }
        let lines: Vec<String> = found.iter().map(|(p, _)| format!("- `{}` {}: {}\n  {}", p.route, p.title, p.description, s.say("docs-cli-sections", &[("sections", p.sections.join("; "))]))).collect();
        let sections: Vec<String> = search_sections(&words, spoken, 6).iter().map(|p| format!("- `{}` {}: {}", address_of(p.page, &p.section), p.page.title, p.section.title)).collect();
        let sections = if sections.is_empty() { String::new() } else { format!("\n\n{}\n{}", s.say("docs-cli-found-sections", &[]), sections.join("\n")) };
        let text = format!("{}\n\n{}{sections}", s.say("docs-cli-found", &[("words", words)]), lines.join("\n"));
        return Ok(capped(&text, None, |_| s.say("docs-cli-cut-narrower", &[("kb", kb)])));
    }
    let Some(asked) = args.route.as_deref() else {
        let intro = format!("# {}\n\n{}", s.say("docs-cli-title", &[]), s.say("docs-cli-intro", &[]));
        return Ok(index(&intro, &s.say("docs-cli-more-pages", &[])));
    };
    let page = in_language(asked, args.lang.as_deref()).ok_or_else(|| {
        let near: Vec<String> = closest(asked, 3).iter().map(|p| format!("`{}` ({})", p.route, p.title)).collect();
        s.say("docs-cli-no-page", &[("asked", crate::one_line(asked)), ("closest", near.join(", "))])
    })?;
    let text = match args.section.as_deref() {
        None => page.body().to_string(),
        Some(name) => page.section(name).ok_or_else(|| match page.sections {
            [] => s.say("docs-cli-no-sections", &[("route", page.route.to_string()), ("asked", crate::one_line(name))]),
            all => s.say("docs-cli-no-section", &[("route", page.route.to_string()), ("asked", crate::one_line(name)), ("sections", all.join("; "))]),
        })?,
    };
    Ok(capped(&page.headed(&text), Some(page), |left| match left {
        [] => s.say("docs-cli-cut-narrower", &[("kb", kb)]),
        left => s.say("docs-cli-cut", &[("kb", kb), ("sections", left.join("; ")), ("route", page.route.to_string())]),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::config::Config;
    use sioul_core::i18n::Translator;

    fn session(language: &str) -> Session {
        Session { config: Config::default(), config_path: std::path::PathBuf::new(), tr: Translator::new(language) }
    }

    fn ask(s: &Session, route: Option<&str>, section: Option<&str>, search: &[&str], lang: Option<&str>) -> Result<String, String> {
        let args = DocsArgs { route: route.map(str::to_string), section: section.map(str::to_string), search: search.iter().map(|w| w.to_string()).collect(), place: None, places: false, lang: lang.map(str::to_string) };
        answer(s, &args)
    }

    /// `sioul docs`: the index, a page, a section, a search, in the
    /// running language's words; an unknown page or section is an error
    /// that names what exists.
    #[test]
    fn sioul_docs_prints_the_index_a_page_a_section_and_a_search() {
        for language in ["en", "fr"] {
            let s = session(language);
            let index = ask(&s, None, None, &[], None).unwrap();
            assert!(index.starts_with(&format!("# {}\n\n{}\n", s.say("docs-cli-title", &[]), s.say("docs-cli-intro", &[]))), "{index}");
            assert!(index.contains("`/guide/settings.html`") && index.len() <= INDEX_CAP, "{index}");

            let page = ask(&s, Some("guide/bookmarks"), None, &[], None).unwrap();
            assert!(page.starts_with("Bookmarks · English (`/guide/bookmarks.html`)\n\n# Bookmarks"), "{}", &page[..200]);
            assert!(page.len() <= CAP + 2_000);
            let french = ask(&s, Some("guide/bookmarks"), None, &[], Some("fr")).unwrap();
            assert!(french.contains("(`/fr/guide/bookmarks.html`)"), "{}", &french[..200]);
            let back = ask(&s, Some("/fr/guide/bookmarks.html"), None, &[], Some("en")).unwrap();
            assert!(back.contains("(`/guide/bookmarks.html`)"), "{}", &back[..200]);

            let section = ask(&s, Some("/guide/bookmarks.html"), Some("In short"), &[], None).unwrap();
            assert!(section.contains("\n\n## In short") && section.matches("\n## ").count() == 1, "{section}");

            let found = ask(&s, None, None, &["capture", "whole", "website"], Some("en")).unwrap();
            assert!(found.starts_with(&s.say("docs-cli-found", &[("words", "capture whole website".into())])), "{found}");
            assert!(found.contains("- `/guide/bookmarks.html` Bookmarks: "), "{found}");
            let none = ask(&s, None, None, &["zzzqqq"], None).unwrap_err();
            assert_eq!(none, s.say("docs-cli-none-found", &[("words", "zzzqqq".into())]));

            let unknown = ask(&s, Some("/guide/bookmarsk.html"), None, &[], None).unwrap_err();
            let near: Vec<String> = closest("/guide/bookmarsk.html", 3).iter().map(|p| format!("`{}` ({})", p.route, p.title)).collect();
            assert_eq!(unknown, s.say("docs-cli-no-page", &[("asked", "/guide/bookmarsk.html".into()), ("closest", near.join(", "))]));
            assert!(unknown.contains("`/guide/bookmarks.html` (Bookmarks)"), "{unknown}");
            let page = find("/guide/bookmarks.html").unwrap();
            let no_section = ask(&s, Some("/guide/bookmarks.html"), Some("No such heading"), &[], None).unwrap_err();
            assert_eq!(no_section, s.say("docs-cli-no-section", &[("route", page.route.into()), ("asked", "No such heading".into()), ("sections", page.sections.join("; "))]));
        }
    }

    /// A page longer than an answer stops at the cap and says which
    /// sections are left, and how to print one.
    #[test]
    fn sioul_docs_cuts_a_long_page_and_names_the_sections_left() {
        let longest = pages().filter(|p| p.sections.len() > 3).max_by_key(|p| p.body().len()).unwrap();
        assert!(longest.body().len() > CAP, "{}", longest.route);
        for language in ["en", "fr"] {
            let s = session(language);
            let text = ask(&s, Some(longest.route), None, &[], None).unwrap();
            assert!(text.len() <= CAP + 2_000, "{}", text.len());
            let note = text.rsplit("\n\n").next().unwrap();
            let shown = &text[..text.len() - note.len()];
            let left: Vec<&str> = longest.sections.iter().filter(|h| !shown.contains(&format!("## {h}"))).copied().collect();
            assert!(!left.is_empty() && left.contains(longest.sections.last().unwrap()), "{left:?}");
            assert_eq!(note, format!("[{}]", s.say("docs-cli-cut", &[("kb", "30".into()), ("sections", left.join("; ")), ("route", longest.route.into())])));
        }
    }

    /// A place of the window by its address or its name: its section alone,
    /// the very words the window's « ? » shows; several of one name are
    /// listed; none is an error that says how to find one.
    #[test]
    fn sioul_docs_gives_a_place_alone() {
        for language in ["en", "fr"] {
            let s = session(language);
            let ask = |place: Option<&str>, places: bool| answer(&s, &DocsArgs { route: None, section: None, search: vec![], place: place.map(str::to_string), places, lang: None });
            let said = ask(Some("notifications#the-button-and-its-card"), false).unwrap();
            let shown = sheet(&place("notifications#the-button-and-its-card", super::language(language)).unwrap());
            assert!(said.starts_with(&format!("{} · {} (`notifications#the-button-and-its-card`)\n\n{}", shown.title, shown.page, shown.markdown)), "{said}");
            assert!(said.contains("`notifications#let-everything-through`"), "{said}");
            assert_eq!(ask(Some(&shown.title), false).unwrap().contains("notifications#the-button-and-its-card"), true, "by its name");
            assert_eq!(ask(Some("no such place"), false).unwrap_err(), s.say("docs-cli-no-place", &[("asked", "no such place".into())]));
            let index = ask(None, true).unwrap();
            assert!(index.len() <= INDEX_CAP && index.starts_with(&format!("# {}\n", s.say("docs-cli-places-title", &[]))), "{index}");
            for found in places(super::language(language)) {
                assert!(index.contains(&format!("- `{}` ", address_of(found.page, &found.section))), "{found:?} is not in the index");
            }
        }
    }
}
