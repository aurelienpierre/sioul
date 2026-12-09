// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's documentation for agents, offline and by topic (8 December 2026):
//! the website's Markdown pages in English and French and the developers'
//! notes, built into the program (`build.rs`), never the person's data.
//! Before, one resource held every page at once, about 8 MB, more than any
//! agent can read. Now, for the MCP server's `docs` tool and resources
//! (`mcp::docs`) and for `sioul docs` (9 December 2026, for an agent that
//! has a shell and no MCP) alike:
//!
//! - **an index** (`index`): each page's address, title and one line,
//!   grouped, under `INDEX_CAP`;
//! - **one page** (`find`, `Page::body`), or **one section** of it by its
//!   heading (`Page::section`); an address not found gets the closest ones
//!   (`closest`);
//! - **a search** (`search`): the pages that best match a few words, a plain
//!   word count over titles, headings and text.
//!
//! Every answer is cut at `CAP` bytes (`capped`), with the sections left to
//! ask for; each caller says how to ask, in its own words.

use crate::Session;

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

    /// `text` (the page, or a section of it) under the line that names the
    /// page: its title, its language and its address.
    pub fn headed(&self, text: &str) -> String {
        format!("{} · {} (`{}`)\n\n{}", self.title, self.language, self.route, text.trim())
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

/// A route as people may write it: no leading "/", no ".html" or ".md", no trailing "/".
fn bare(route: &str) -> String {
    route.trim().trim_start_matches('/').trim_end_matches(".html").trim_end_matches(".md").trim_end_matches('/').to_string()
}

/// A page by its route, its source path, or its route without ".html" (or with ".md") or the leading "/".
pub fn find(asked: &str) -> Option<&'static Page> {
    let asked = asked.trim();
    PAGES.iter().find(|p| p.route == asked || p.source == asked || bare(p.route) == bare(asked))
}

/// The pages whose address is nearest to `asked`, the nearest first, at most
/// `how_many`: a slip of a letter, a missing folder, the other language;
/// the guide first at the same distance.
pub fn closest(asked: &str, how_many: usize) -> Vec<&'static Page> {
    let asked = fold(&bare(asked));
    let last = |route: &str| route.rsplit('/').next().unwrap_or_default().to_string();
    let french = asked.starts_with("fr/");
    let mut scored: Vec<(usize, &Page)> = PAGES
        .iter()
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
    let parts = [("The user guide (English)", "English", false), ("Developers' notes (English)", "English", true), ("Le guide (français)", "Français", false)];
    for (heading, language, dev) in parts {
        out.push_str(&format!("\n## {heading}\n"));
        for page in PAGES.iter().filter(|p| p.language == language && p.route.starts_with("/dev") == dev) {
            // The French pages by title alone: their lines are the English ones'.
            let line = if language == "Français" { format!("- `{}` {}\n", page.route, page.title) } else { format!("- `{}` {}: {}\n", page.route, page.title, page.description) };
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

/// A language as `--lang` and the MCP tool give it ("en", "fr"), in the pages' own words.
pub fn language(code: &str) -> &'static str {
    if code.starts_with("fr") { "Français" } else { "English" }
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
    /// A few words: the pages that hold all of them, best first.
    #[arg(long, num_args = 1.., conflicts_with = "route")]
    search: Vec<String>,
    /// en or fr: with --search, only the pages in this language; with a page, its version in this language.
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
    if !args.search.is_empty() {
        let words = crate::one_line(&args.search.join(" "));
        let found = search(&words, args.lang.as_deref().map(language));
        if found.is_empty() {
            return Err(s.say("docs-cli-none-found", &[("words", words)]));
        }
        let lines: Vec<String> = found.iter().map(|(p, _)| format!("- `{}` {}: {}\n  {}", p.route, p.title, p.description, s.say("docs-cli-sections", &[("sections", p.sections.join("; "))]))).collect();
        let text = format!("{}\n\n{}", s.say("docs-cli-found", &[("words", words)]), lines.join("\n"));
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

/// The page `asked`, in the language `lang` when it has a version in it
/// (the French pages are the English ones under /fr/), else as asked.
fn in_language(asked: &str, lang: Option<&str>) -> Option<&'static Page> {
    let rest = bare(asked);
    let other = match lang {
        Some("fr") if !rest.starts_with("fr/") => Some(format!("fr/{rest}")),
        Some("en") => rest.strip_prefix("fr/").map(str::to_string),
        _ => None,
    };
    other.and_then(|route| find(&route)).or_else(|| find(asked))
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
        let args = DocsArgs { route: route.map(str::to_string), section: section.map(str::to_string), search: search.iter().map(|w| w.to_string()).collect(), lang: lang.map(str::to_string) };
        answer(s, &args)
    }

    /// The index stays small; no answer passes the cap.
    #[test]
    fn the_documentation_comes_by_topic_and_never_whole() {
        assert!(PAGES.len() > 100, "the pages are bundled");
        assert!(PAGES.iter().all(|p| !p.source.starts_with("docs/research/")), "the research notes are left out");
        let index = index("# Intro", "more");
        assert!(index.len() <= INDEX_CAP, "{}", index.len());
        assert!(index.starts_with("# Intro\n") && index.contains("`/guide/bookmarks.html`"), "{index}");
        let longest = PAGES.iter().max_by_key(|p| p.text.len()).unwrap();
        assert!(longest.text.len() > CAP, "some page is longer than an answer: {}", longest.route);
        let cut = capped(longest.body(), Some(longest), |left| format!("left: {}", left.join("; ")));
        assert!(cut.len() <= CAP + 2_000 && cut.ends_with(']') && cut.contains("[left: "), "{}", &cut[cut.len().saturating_sub(300)..]);
        assert_eq!(capped("short", None, |_| unreachable!()), "short");
    }

    /// A page by its address, its file or a shorter spelling; a section by its heading.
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
        let found = search("capture whole website", Some("English"));
        let routes: Vec<&str> = found.iter().map(|(p, _)| p.route).collect();
        assert!(routes.contains(&"/guide/bookmarks.html") && routes.contains(&"/dev/bookmarks.html"), "{routes:?}");
        let french = search("capturer tout le site", Some("Français"));
        assert!(french.iter().all(|(p, _)| p.language == "Français") && !french.is_empty());
        assert!(search("zzzqqq", None).is_empty());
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
        let longest = PAGES.iter().filter(|p| p.sections.len() > 3).max_by_key(|p| p.body().len()).unwrap();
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
}
