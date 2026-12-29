// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A section made ready for the window's sheet (`ManualSheet.qml`), 380
//! points wide and offline: plain Markdown, without what only the website
//! draws. A boxed note becomes a quote under its title; a picture leaves
//! (the person looks at the real thing); a link to another section of the
//! guide becomes one the sheet follows (`manual:tasks#list`), and any other
//! link inside the site, its page on the website.

use crate::sections::{Place, address_of, under};
use crate::{ENGLISH, GUIDE, Page};

/// The website, whose pages have the pictures.
pub const SITE: &str = "https://sioul.aurelienpierre.com";

/// Another section, by its heading and its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub title: String,
    pub address: String,
}

/// What the sheet shows of a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub address: String,
    /// The section's heading.
    pub title: String,
    /// The page's title.
    pub page: String,
    /// Its own words, as Markdown.
    pub markdown: String,
    /// The sections under it.
    pub links: Vec<Link>,
    /// The page on the website, at this section.
    pub web: String,
}

/// The sheet of a section.
pub fn sheet(place: &Place) -> Sheet {
    let (page, section) = (place.page, &place.section);
    Sheet {
        address: address_of(page, section),
        // A page's summary goes by the page's name: « In short » names nothing alone.
        title: plain(if section.anchor == "in-short" { page.title } else { section.title }),
        page: plain(page.title),
        markdown: plain_markdown(section.text, page),
        links: under(place).iter().map(|s| Link { title: plain(s.title), address: address_of(page, s) }).collect(),
        web: format!("{SITE}{}#{}", page.route, section.anchor),
    }
}

/// A heading's words: no marks of emphasis or code, a link's words alone.
fn plain(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some((at, words, _, end)) = link_in(rest) {
        out.push_str(&rest[..at]);
        out.push_str(words);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out.chars().filter(|c| !matches!(c, '*' | '`')).collect()
}

/// A page's Markdown without what only the website draws.
fn plain_markdown(text: &str, page: &Page) -> String {
    let mut out = String::new();
    // In a figure, left out; in a boxed note, quoted; in code, as it is.
    let (mut figure, mut boxed, mut fence) = (false, false, false);
    for line in text.lines() {
        let bare = line.trim_start();
        if figure {
            figure = !bare.contains("</figure>");
            continue;
        }
        if !fence && bare.starts_with("<figure") {
            figure = !bare.contains("</figure>");
            continue;
        }
        if boxed {
            if let Some(inside) = line.strip_prefix("    ") {
                out.push_str("> ");
                out.push_str(&shown(inside, page));
                out.push('\n');
                continue;
            }
            if bare.is_empty() {
                out.push_str(">\n");
                continue;
            }
            boxed = false;
            out.push('\n');
        }
        if bare.starts_with("```") {
            fence = !fence;
        }
        if fence || bare.starts_with("```") {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if line.starts_with("!!! ") || line.starts_with("??? ") || line.starts_with("???+ ") {
            boxed = true;
            if let Some(title) = line.split('"').nth(1).filter(|title| !title.is_empty()) {
                out.push_str(&format!("> **{}**\n>\n", plain(title)));
            }
            continue;
        }
        // Lines of the site's own markup, and an anchor before a paragraph.
        if bare.starts_with("<div") || bare.starts_with("</div") {
            continue;
        }
        let line = match (bare.starts_with("<span id="), line.rfind("></span>")) {
            (true, Some(end)) => &line[end + "></span>".len()..],
            _ => line,
        };
        out.push_str(&shown(line, page));
        out.push('\n');
    }
    // No more than one empty line at a time, a quote's trailing ones left out.
    let mut tidy: Vec<&str> = Vec::new();
    for line in out.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            while tidy.last().is_some_and(|last| *last == ">") {
                tidy.pop();
            }
            if tidy.last().is_none_or(|last| last.is_empty()) {
                continue;
            }
        }
        tidy.push(line);
    }
    while tidy.last().is_some_and(|last| last.is_empty() || *last == ">") {
        tidy.pop();
    }
    tidy.join("\n")
}

/// A line's words, its pictures left out and its links the sheet's.
fn shown(line: &str, page: &Page) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((at, words, target, end)) = link_in(rest) {
        let picture = rest[..at].ends_with('!');
        out.push_str(&rest[..at - usize::from(picture)]);
        // A picture, or a link around one, leaves with its words.
        if !picture && !words.starts_with("![") {
            out.push_str(&format!("[{words}]({})", followed(target, page)));
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The first link of a line: where it starts, its words, its target without
/// its title, where it ends. Code between `` ` `` is passed over.
fn link_in(line: &str) -> Option<(usize, &str, &str, usize)> {
    let bytes = line.as_bytes();
    let (mut code, mut depth, mut open) = (false, 0usize, None);
    for at in 0..bytes.len() {
        match bytes[at] {
            b'`' => code = !code,
            _ if code => {}
            b'[' => {
                if depth == 0 {
                    open = Some(at);
                }
                depth += 1;
            }
            b']' if depth > 0 => {
                depth -= 1;
                if depth > 0 {
                    continue;
                }
                let start = open.take()?;
                if bytes.get(at + 1) != Some(&b'(') {
                    continue;
                }
                let close = at + 2 + line[at + 2..].find(')')?;
                let target = line[at + 2..close].split_whitespace().next().unwrap_or_default();
                return Some((start, &line[start + 1..at], target, close + 1));
            }
            _ => {}
        }
    }
    None
}

/// Where a link of `page` goes from the sheet.
fn followed(target: &str, page: &Page) -> String {
    if target.contains("://") || target.starts_with("mailto:") {
        return target.to_string();
    }
    let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
    let anchor = if anchor.is_empty() { String::new() } else { format!("#{anchor}") };
    if path.is_empty() {
        return format!("manual:{}{anchor}", page.name());
    }
    // The page's folder on the website, then what the link says from there.
    let mut steps: Vec<&str> = page.route.split('/').collect();
    steps.pop();
    for step in path.split('/') {
        match step {
            "." => {}
            ".." => {
                steps.pop();
            }
            step => steps.push(step),
        }
    }
    let route = steps.join("/");
    let route = route.strip_suffix(".md").map_or(route.clone(), |route| format!("{route}.html"));
    match GUIDE.iter().find(|p| p.route == route) {
        Some(other) => format!("manual:{}{anchor}", other.name()),
        // The developers' notes are on the English site alone.
        None => format!("{SITE}{}{anchor}", if page.language == ENGLISH { route.as_str() } else { route.strip_prefix("/fr").filter(|r| r.starts_with("/dev")).unwrap_or(&route) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FRENCH, place};

    const PAGE: Page = Page { route: "/guide/settings.html", language: ENGLISH, source: "", title: "", description: "", sections: &[], text: "" };

    /// What only the website draws leaves; the words stay, links included.
    #[test]
    fn a_section_is_plain_markdown_in_the_sheet() {
        let text = "One [task](tasks.md#list \"a title\"), [here](#keys), [a note](../dev/mcp.md#x), [out](https://example.org/a).\n\n<figure markdown=\"span\">\n  [![Alt](../assets/a.png)](../assets/a.png)\n  <figcaption>Words</figcaption>\n</figure>\n\n!!! note \"A [title](why.md)\"\n    Inside.\n\n    More, `[not](a link)`.\n\nAfter.\n\n![Alone](../assets/b.png)\n<span id=\"old\"></span>Kept.\n\n```\n[code](as.md)\n```\n";
        assert_eq!(
            plain_markdown(text, &PAGE),
            "One [task](manual:tasks#list), [here](manual:settings#keys), [a note](https://sioul.aurelienpierre.com/dev/mcp.html#x), [out](https://example.org/a).\n\n> **A title**\n>\n> Inside.\n>\n> More, `[not](a link)`.\n\nAfter.\n\n\nKept.\n\n```\n[code](as.md)\n```".replace("\n\n\nKept", "\n\nKept")
        );
    }

    /// Every section of the guide, in each language: no markup of the
    /// website's left, and each link inside the guide lands on a section.
    #[test]
    fn every_section_reads_in_the_sheet_and_its_links_land() {
        let mut lost = Vec::new();
        for page in GUIDE {
            for section in page.cut() {
                let made = sheet(&Place { page, section });
                for mark in ["<figure", "</figure", "<figcaption", "![", "\n!!! ", "\n??? ", "<span id", "{#"] {
                    let outside_code: String = made.markdown.split('`').step_by(2).collect();
                    assert!(!outside_code.contains(mark), "{} still holds {mark}", made.address);
                }
                for link in made.markdown.split("](manual:").skip(1) {
                    let address = &link[..link.find(')').unwrap()];
                    if place(address, page.language).is_none() {
                        lost.push(format!("{} ({}): {address}", made.address, page.language));
                    }
                }
                for link in &made.links {
                    assert!(place(&link.address, page.language).is_some(), "{}", link.address);
                }
            }
        }
        assert!(lost.is_empty(), "links that land nowhere:\n{}", lost.join("\n"));
    }

    /// A page alone opens on its summary, with the page's sections under it;
    /// a section, with the ones right under it.
    #[test]
    fn a_place_leads_to_what_stands_under_it() {
        for language in [ENGLISH, FRENCH] {
            let made = sheet(&place("tasks", language).unwrap());
            assert_eq!(made.address, "tasks#in-short");
            assert_eq!(made.title, made.page, "the summary by its page's name");
            assert!(made.links.iter().all(|l| !l.address.ends_with("#compared-with-other-apps")), "{:?}", made.links);
            assert!(made.links.len() > 5 && made.links.iter().all(|l| l.address != made.address), "{:?}", made.links);
            assert!(made.web.ends_with("/guide/tasks.html#in-short"), "{}", made.web);
            let button = sheet(&place("notifications#the-button-and-its-card", language).unwrap());
            let under: Vec<&str> = button.links.iter().map(|l| l.address.as_str()).collect();
            assert_eq!(under, ["notifications#reachable", "notifications#let-everything-through"]);
        }
        assert!(place("tasks#nowhere", ENGLISH).is_none() && place("nowhere", ENGLISH).is_none());
    }
}
