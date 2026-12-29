// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's guide and developers' notes, offline and by topic, built into the
//! programs (`build.rs`): the website's Markdown pages in English and French
//! and the notes of `docs/`, never the person's data. One text for everyone:
//! the window's manual (« ? », F1), `sioul docs` and the MCP server's `docs`
//! tool read the same section through the same functions.
//!
//! - **an index** (`index`): each page's address, title and one line,
//!   grouped, under `INDEX_CAP`;
//! - **one page** (`find`, `Page::body`), or **one section** of it by its
//!   heading (`Page::section`); an address not found gets the closest ones
//!   (`closest`);
//! - **one place** (`place`, `settings#extensions`): the section a place of
//!   the window opens (`PLACES`), its own words alone, and the sections under it;
//! - **a search**, by page (`search`) and by section (`search_sections`): a
//!   plain word count over titles, headings and text.
//!
//! Every answer to an agent is cut at `CAP` bytes (`capped`), with the
//! sections left to ask for; each caller says how to ask, in its own words.
//!
//! Two lists, so that a program carries only what it names: the guide
//! (`GUIDE`: the command line and the window) and the developers' notes
//! (`NOTES`: the command line alone).

mod sections;
mod sheet;

pub use sections::{PLACES, Place, Section, address_of, french_is_in, place, places, places_named, search_sections};
pub use sheet::{Link, SITE, Sheet, sheet};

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

/// The guide's pages, in English, then in French.
pub static GUIDE: &[Page] = include!(concat!(env!("OUT_DIR"), "/guide-pages.rs"));
/// The developers' notes, in English.
pub static NOTES: &[Page] = include!(concat!(env!("OUT_DIR"), "/notes-pages.rs"));

/// Every page: the English guide, the developers' notes, the French guide.
pub fn pages() -> impl Iterator<Item = &'static Page> {
    let english = |p: &&Page| p.language == ENGLISH;
    GUIDE.iter().filter(english).chain(NOTES).chain(GUIDE.iter().filter(|p| p.language != ENGLISH))
}

pub const ENGLISH: &str = "English";
pub const FRENCH: &str = "Français";

/// The most an answer holds, in bytes.
pub const CAP: usize = 30_000;
/// The most the index holds, in bytes.
pub const INDEX_CAP: usize = 24_000;

impl Page {
    /// Its Markdown without the front matter.
    pub fn body(&self) -> &'static str {
        let Some(rest) = self.text.strip_prefix("---\n") else { return self.text };
        rest.find("\n---\n").map_or(self.text, |end| &rest[end + 5..])
    }

    /// The section under the heading `name` (case aside, or its `{#anchor}`),
    /// with everything under it, to the next heading of its level or above.
    pub fn section(&self, name: &str) -> Option<String> {
        let wanted = fold(name.trim().trim_start_matches('#').trim());
        let cut = self.cut();
        let at = cut.iter().position(|s| s.level > 1 && (fold(s.title) == wanted || s.anchor == wanted))?;
        let end = cut[at + 1..].iter().find(|s| s.level <= cut[at].level).map_or(self.body().len(), |s| s.start);
        Some(self.body()[cut[at].start..end].trim_end().to_string())
    }

    /// `text` (the page, or a section of it) under the line that names the
    /// page: its title, its language and its address.
    pub fn headed(&self, text: &str) -> String {
        format!("{} · {} (`{}`)\n\n{}", self.title, self.language, self.route, text.trim())
    }
}

/// Lower case, accents aside, for comparing words.
pub(crate) fn fold(text: &str) -> String {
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

/// The words of a search: folded, two letters and fewer left out.
pub(crate) fn words_of(text: &str) -> Vec<String> {
    fold(text).split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| w.chars().count() > 2).map(str::to_string).collect()
}

/// A route as people may write it: no leading "/", no ".html" or ".md", no trailing "/".
pub fn bare(route: &str) -> String {
    route.trim().trim_start_matches('/').trim_end_matches(".html").trim_end_matches(".md").trim_end_matches('/').to_string()
}

/// A page by its route, its source path, or its route without ".html" (or with ".md") or the leading "/".
pub fn find(asked: &str) -> Option<&'static Page> {
    let asked = asked.trim();
    pages().find(|p| p.route == asked || p.source == asked || bare(p.route) == bare(asked))
}

/// The page `asked`, in the language `lang` ("en", "fr") when it has a
/// version in it (the French pages are the English ones under /fr/), else as asked.
pub fn in_language(asked: &str, lang: Option<&str>) -> Option<&'static Page> {
    let rest = bare(asked);
    let other = match lang {
        Some("fr") if !rest.starts_with("fr/") => Some(format!("fr/{rest}")),
        Some("en") => rest.strip_prefix("fr/").map(str::to_string),
        _ => None,
    };
    other.and_then(|route| find(&route)).or_else(|| find(asked))
}

/// The pages whose address is nearest to `asked`, the nearest first, at most
/// `how_many`: a slip of a letter, a missing folder, the other language;
/// the guide first at the same distance.
pub fn closest(asked: &str, how_many: usize) -> Vec<&'static Page> {
    let asked = fold(&bare(asked));
    let last = |route: &str| route.rsplit('/').next().unwrap_or_default().to_string();
    let french = asked.starts_with("fr/");
    let mut scored: Vec<(usize, &Page)> = pages()
        .map(|page| {
            let route = fold(&bare(page.route));
            let distance = edits(&asked, &route).min(edits(&last(&asked), &last(&route)) + 1);
            (distance + usize::from(route.starts_with("fr/") != french), page)
        })
        .collect();
    // At the same distance, the guide before the developers' notes.
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.route.starts_with("/dev").cmp(&b.1.route.starts_with("/dev"))).then_with(|| a.1.route.cmp(b.1.route)));
    scored.into_iter().take(how_many).map(|(_, page)| page).collect()
}

/// How many letters to add, remove or change to make `a` into `b`.
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(ca != *cb)).min(above + 1).min(row[j] + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// `text` cut at `CAP` on a line's end, then `note` in brackets: what was
/// left out and how to ask for it, phrased by the caller from the page's
/// sections not shown (none when the text is not a page, or no heading is left).
pub fn capped(text: &str, page: Option<&Page>, note: impl FnOnce(&[&str]) -> String) -> String {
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
    format!("{shown}\n\n[{}]", note(&left))
}

/// The index: `intro`, then every page's address, title and one line,
/// grouped by part, under `INDEX_CAP`; past it, one line that says `more`.
pub fn index(intro: &str, more: &str) -> String {
    let mut out = format!("{}\n", intro.trim_end());
    let parts = [("The user guide (English)", ENGLISH, false), ("Developers' notes (English)", ENGLISH, true), ("Le guide (français)", FRENCH, false)];
    for (heading, language, dev) in parts {
        out.push_str(&format!("\n## {heading}\n"));
        for page in pages().filter(|p| p.language == language && p.route.starts_with("/dev") == dev) {
            // The French pages by title alone: their lines are the English ones'.
            let line = if language == FRENCH { format!("- `{}` {}\n", page.route, page.title) } else { format!("- `{}` {}: {}\n", page.route, page.title, page.description) };
            if out.len() + line.len() > INDEX_CAP - 200 {
                out.push_str(&format!("- … ({more})\n"));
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
    let words = words_of(words);
    if words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(&Page, usize)> = pages()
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

/// A language as `--lang` and the MCP tool give it ("en", "fr"), in the pages' own words.
pub fn language(code: &str) -> &'static str {
    if code.starts_with("fr") { FRENCH } else { ENGLISH }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The index stays small; no answer passes the cap.
    #[test]
    fn the_documentation_comes_by_topic_and_never_whole() {
        assert!(pages().count() > 100, "the pages are bundled");
        assert!(pages().all(|p| !p.source.starts_with("docs/research/")), "the research notes are left out");
        assert!(GUIDE.iter().all(|p| !p.route.starts_with("/dev")) && NOTES.iter().all(|p| p.route.starts_with("/dev")), "the window's list holds the guide alone");
        let index = index("# Intro", "more");
        assert!(index.len() <= INDEX_CAP, "{}", index.len());
        assert!(index.starts_with("# Intro\n") && index.contains("`/guide/bookmarks.html`"), "{index}");
        let longest = pages().max_by_key(|p| p.text.len()).unwrap();
        assert!(longest.text.len() > CAP, "some page is longer than an answer: {}", longest.route);
        let cut = capped(longest.body(), Some(longest), |left| format!("left: {}", left.join("; ")));
        assert!(cut.len() <= CAP + 2_000 && cut.ends_with(']') && cut.contains("[left: "), "{}", &cut[cut.len().saturating_sub(300)..]);
        assert_eq!(capped("short", None, |_| unreachable!()), "short");
    }

    /// A page by its address, its file or a shorter spelling; a section by its heading or its anchor.
    #[test]
    fn a_page_and_a_section_are_given_by_name() {
        let page = find("/guide/bookmarks.html").expect("the bookmarks guide");
        assert_eq!(find("guide/bookmarks").map(|p| p.route), Some(page.route));
        assert_eq!(find("guide/bookmarks.md").map(|p| p.route), Some(page.route));
        assert_eq!(find("website/docs/guide/bookmarks.md").map(|p| p.route), Some(page.route));
        assert_eq!(page.title, "Bookmarks");
        assert!(page.sections.contains(&"In short"), "{:?}", page.sections);
        let section = page.section("in short").unwrap();
        assert!(section.starts_with("## In short") && !section.contains("\n## "), "{section}");
        assert_eq!(page.section("in-short").as_deref(), Some(section.as_str()));
        assert!(page.section("No such heading").is_none());
    }

    /// A slip in an address still finds the page meant, first.
    #[test]
    fn an_address_not_found_gets_the_closest_ones() {
        assert!(find("/guide/bookmarsk.html").is_none());
        let near = closest("/guide/bookmarsk.html", 3);
        assert_eq!(near.len(), 3);
        assert_eq!(near[0].route, "/guide/bookmarks.html");
        assert_eq!(closest("bookmark", 1)[0].route, "/guide/bookmarks.html", "a missing folder");
        assert_eq!(closest("fr/guide/bookmark", 1)[0].route, "/fr/guide/bookmarks.html", "the language asked");
    }

    /// A few words find the pages about them, best first; nothing found says so.
    #[test]
    fn a_search_finds_the_pages_about_its_words() {
        let found = search("capture whole website", Some(ENGLISH));
        let routes: Vec<&str> = found.iter().map(|(p, _)| p.route).collect();
        assert!(routes.contains(&"/guide/bookmarks.html") && routes.contains(&"/dev/bookmarks.html"), "{routes:?}");
        let french = search("capturer tout le site", Some(FRENCH));
        assert!(french.iter().all(|(p, _)| p.language == FRENCH) && !french.is_empty());
        assert!(search("zzzqqq", None).is_empty());
    }
}
