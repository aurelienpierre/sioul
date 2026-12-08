// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's documentation for agents, offline and by topic (8 December 2026):
//! the website's Markdown pages in English and French and the developers'
//! notes, built into the program (`build.rs`), never the person's data.
//! Before, one resource held every page at once, about 8 MB, more than any
//! agent can read. Now:
//!
//! - **an index** (`sioul:documentation/index`, `index`): each page's
//!   address, title and one line, grouped, under `INDEX_CAP`;
//! - **one resource per page** (`sioul:documentation/<route>`, `page`);
//! - **the `docs` tool**: one page, one section of a page by its heading,
//!   or the pages that best match a few words (`search`, a plain word count
//!   over titles, headings and text).
//!
//! Every answer is cut at `CAP` bytes, with the sections left to ask for.

use super::tools::{Answer, Args};
use crate::Session;
use serde_json::json;

/// One page, as `build.rs` bundles it.
pub struct Page {
    /// Its address on the website ("/guide/bookmarks.html", "/dev/mcp.html", "/fr/guide/…").
    pub route: &'static str,
    pub language: &'static str,
    /// Its file in the repository.
    pub source: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Its second-level headings, in order.
    pub sections: &'static [&'static str],
    /// Its Markdown, front matter included (`body` leaves it out).
    pub text: &'static str,
}

/// Every page bundled.
pub const PAGES: &[Page] = include!(concat!(env!("OUT_DIR"), "/docs-pages.rs"));

/// The most an answer holds, in bytes.
pub const CAP: usize = 30_000;
/// The most the index holds, in bytes.
pub const INDEX_CAP: usize = 24_000;
/// The address of the index; a page's is this prefix and its route.
pub const URI_PREFIX: &str = "sioul:documentation/";
pub const INDEX_URI: &str = "sioul:documentation/index";

impl Page {
    /// Its Markdown without the front matter.
    pub fn body(&self) -> &'static str {
        let Some(rest) = self.text.strip_prefix("---\n") else { return self.text };
        rest.find("\n---\n").map_or(self.text, |end| &rest[end + 5..])
    }

    /// The section under the second- or third-level heading `name` (case
    /// aside, its `{#anchor}` too), to the next heading of its level or above.
    pub fn section(&self, name: &str) -> Option<String> {
        let wanted = fold(name.trim().trim_start_matches('#').trim());
        let lines: Vec<&str> = self.body().lines().collect();
        let (start, level) = lines.iter().enumerate().find_map(|(at, line)| {
            let level = line.chars().take_while(|c| *c == '#').count();
            let words = line[level..].split(" {#").next().unwrap_or_default().trim();
            ((2..=3).contains(&level) && (fold(words) == wanted || line.contains(&format!("{{#{}}}", name.trim())))).then_some((at, level))
        })?;
        let end = lines.iter().enumerate().skip(start + 1).find(|(_, line)| {
            let marks = line.chars().take_while(|c| *c == '#').count();
            marks > 0 && marks <= level && line[marks..].starts_with(' ')
        }).map_or(lines.len(), |(at, _)| at);
        Some(lines[start..end].join("\n"))
    }
}

/// Lower case, accents aside, for comparing words.
fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).map(|c| match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        '’' => '\'',
        other => other,
    }).collect()
}

/// A page by its route, its source path, or its route without ".html" or the leading "/".
pub fn find(asked: &str) -> Option<&'static Page> {
    let asked = asked.trim().trim_start_matches(URI_PREFIX);
    let bare = |r: &str| r.trim_start_matches('/').trim_end_matches(".html").trim_end_matches('/').to_string();
    PAGES.iter().find(|p| p.route == asked || p.source == asked || bare(p.route) == bare(asked))
}

/// `text` cut at `CAP` on a line's end, saying what was left out and how to ask for it.
pub fn capped(text: &str, page: Option<&Page>) -> String {
    if text.len() <= CAP {
        return text.to_string();
    }
    let mut end = CAP;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let cut = text[..end].rfind('\n').unwrap_or(end);
    let shown = &text[..cut];
    let left: Vec<&str> = page.map(|p| p.sections.iter().filter(|s| !shown.contains(&format!("## {s}"))).copied().collect()).unwrap_or_default();
    let more = if left.is_empty() {
        "Cut here; ask for a narrower page or a few words with docs.".to_string()
    } else {
        format!("Cut here, at {} KB. More in its sections: {}. Ask docs with this page and one section.", CAP / 1000, left.join("; "))
    };
    format!("{shown}\n\n[{more}]")
}

/// The index: every page's address, title and one line, grouped by part, under `INDEX_CAP`.
pub fn index() -> String {
    let mut out = String::from("# Sioul's documentation, offline\n\nEach page: its address (give it to `docs` as `page`, or read the resource sioul:documentation/<address>), its title and what it says. `docs` with a few words finds the best pages; with a page and a section, that section alone. French pages are the same pages under /fr/.\n");
    let parts = [("The user guide (English)", "English", false), ("Developers' notes (English)", "English", true), ("Le guide (français)", "Français", false)];
    for (heading, language, dev) in parts {
        out.push_str(&format!("\n## {heading}\n"));
        for page in PAGES.iter().filter(|p| p.language == language && p.route.starts_with("/dev") == dev) {
            // The French pages by title alone: their lines are the English ones'.
            let line = if language == "Français" { format!("- `{}` {}\n", page.route, page.title) } else { format!("- `{}` {}: {}\n", page.route, page.title, page.description) };
            if out.len() + line.len() > INDEX_CAP - 200 {
                out.push_str("- … (more pages: ask docs with a few words)\n");
                return out;
            }
            out.push_str(&line);
        }
    }
    out
}

/// The pages that best match `words`: each word counted in the title (10),
/// a heading (5) and the text (1, at most 20 a word), the best first.
pub fn search(words: &str, language: Option<&str>) -> Vec<(&'static Page, usize)> {
    let words: Vec<String> = fold(words).split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| w.chars().count() > 2).map(str::to_string).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(&Page, usize)> = PAGES
        .iter()
        .filter(|p| language.is_none_or(|l| p.language == l))
        .map(|page| {
            let (title, body) = (fold(page.title), fold(page.body()));
            let sections: Vec<String> = page.sections.iter().map(|s| fold(s)).collect();
            let score = words.iter().map(|w| {
                let found = body.matches(w.as_str()).count().min(20);
                if found == 0 { return 0 }
                10 * usize::from(title.contains(w.as_str())) + 5 * sections.iter().filter(|s| s.contains(w.as_str())).count() + found
            }).collect::<Vec<_>>();
            // Every word somewhere, or nothing.
            (page, if score.contains(&0) { 0 } else { score.iter().sum() })
        })
        .filter(|(_, score)| *score > 0)
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.route.cmp(b.0.route)));
    scored.truncate(8);
    scored
}

/// The `docs` tool: a page, a section of it, or the pages for a few words; the index when nothing is asked.
pub(super) fn docs(_s: &Session, args: &Args) -> Result<Answer, String> {
    let page = args.text("page")?;
    let section = args.text("section")?;
    let words = args.text("search")?;
    if let Some(asked) = page {
        let found = find(&asked).ok_or_else(|| format!("No page “{}” in Sioul's documentation; the index (docs without arguments) lists them.", crate::one_line(&asked)))?;
        let text = match section.as_deref() {
            Some(name) => found.section(name).ok_or_else(|| format!("The page {} has no section “{}”; its sections: {}.", found.route, crate::one_line(name), found.sections.join("; ")))?,
            None => found.body().trim().to_string(),
        };
        let text = capped(&format!("{} · {} (`{}`)\n\n{}", found.title, found.language, found.route, text), Some(found));
        return Ok(Answer { data: json!({ "page": found.route, "title": found.title, "sections": found.sections, "text": text }), text });
    }
    if let Some(words) = words {
        let language = args.text("language")?.map(|l| if l.starts_with("fr") { "Français" } else { "English" });
        let found = search(&words, language);
        if found.is_empty() {
            return Ok(Answer { text: format!("No page holds all of “{}”. Try fewer or other words, or read the index (docs without arguments).", crate::one_line(&words)), data: json!({ "pages": [] }) });
        }
        let rows: Vec<serde_json::Value> = found.iter().map(|(p, score)| json!({ "page": p.route, "title": p.title, "description": p.description, "sections": p.sections, "score": score })).collect();
        let lines: Vec<String> = found.iter().map(|(p, _)| format!("- `{}` {}: {}\n  Sections: {}", p.route, p.title, p.description, p.sections.join("; "))).collect();
        let text = capped(&format!("The best pages for “{}”, best first; ask docs with a page, and a section if you like:\n{}", crate::one_line(&words), lines.join("\n")), None);
        return Ok(Answer { text, data: json!({ "pages": rows }) });
    }
    if section.is_some() {
        return Err("A section is asked with its page: give `page` too.".into());
    }
    let text = index();
    Ok(Answer { data: json!({ "pages": PAGES.len() }), text })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The index stays small; every page is a resource; no answer passes the cap.
    #[test]
    fn the_documentation_comes_by_topic_and_never_whole() {
        assert!(PAGES.len() > 100, "the pages are bundled");
        assert!(PAGES.iter().all(|p| !p.source.starts_with("docs/research/")), "the research notes are left out");
        let index = index();
        assert!(index.len() <= INDEX_CAP, "{}", index.len());
        assert!(index.contains("`/guide/bookmarks.html`"), "{index}");
        let longest = PAGES.iter().max_by_key(|p| p.text.len()).unwrap();
        assert!(longest.text.len() > CAP, "some page is longer than an answer: {}", longest.route);
        let cut = capped(longest.body(), Some(longest));
        assert!(cut.len() <= CAP + 2_000 && cut.contains("More in its sections"), "{}", &cut[cut.len().saturating_sub(300)..]);
    }

    /// A page by its address, its file or a shorter spelling; a section by its heading.
    #[test]
    fn a_page_and_a_section_are_given_by_name() {
        let page = find("/guide/bookmarks.html").expect("the bookmarks guide");
        assert_eq!(find("guide/bookmarks").map(|p| p.route), Some(page.route));
        assert_eq!(find("website/docs/guide/bookmarks.md").map(|p| p.route), Some(page.route));
        assert_eq!(page.title, "Bookmarks");
        assert!(page.sections.contains(&"In short"), "{:?}", page.sections);
        let section = page.section("in short").unwrap();
        assert!(section.starts_with("## In short") && !section.contains("\n## "), "{section}");
        assert!(page.section("No such heading").is_none());
    }

    /// A few words find the pages about them, best first; nothing found says so.
    #[test]
    fn a_search_finds_the_pages_about_its_words() {
        let found = search("capture whole website", Some("English"));
        let routes: Vec<&str> = found.iter().map(|(p, _)| p.route).collect();
        assert!(routes.contains(&"/guide/bookmarks.html") && routes.contains(&"/dev/bookmarks.html"), "{routes:?}");
        let french = search("capturer tout le site", Some("Français"));
        assert!(french.iter().all(|(p, _)| p.language == "Français") && !french.is_empty());
        assert!(search("zzzqqq", None).is_empty());
    }
}
