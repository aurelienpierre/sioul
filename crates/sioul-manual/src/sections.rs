// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A page cut into its sections, each with its own words alone, and the
//! places of the window: a section by its address, `page#anchor`, the same
//! in both languages (the French pages keep the English anchors).

use crate::{ENGLISH, FRENCH, GUIDE, Page, bare, fold, words_of};

/// One section of a page, cut at its headings (levels 1 to 4, outside code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// 1 for the page's title, 2 to 4 under it.
    pub level: usize,
    /// Its `{#anchor}`, else the one the website gives its heading.
    pub anchor: String,
    /// Its heading's words, marks aside.
    pub title: &'static str,
    /// Its own words: what stands between its heading and the next one.
    pub text: &'static str,
    /// What a « ? » of the window opens (`PLACES`).
    pub place: bool,
    /// Where its heading starts in `Page::body`.
    pub start: usize,
}

/// A section and the page it is of.
#[derive(Clone)]
pub struct Place {
    pub page: &'static Page,
    pub section: Section,
}

impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{}", self.page.route, self.section.anchor)
    }
}

impl Page {
    /// Its sections, in order. What stands before the first heading is none's.
    pub fn cut(&self) -> Vec<Section> {
        let body = self.body();
        let name = self.name();
        let mut cut: Vec<Section> = Vec::new();
        // Where the section being read starts its own words.
        let mut from = 0;
        let (mut at, mut fence) = (0, false);
        for line in body.split_inclusive('\n') {
            if line.starts_with("```") || line.starts_with("~~~") {
                fence = !fence;
            }
            if let Some((level, title, marks)) = (!fence).then(|| heading(line)).flatten() {
                if let Some(last) = cut.last_mut() {
                    last.text = body[from..at].trim();
                }
                let mut anchor = marks.split_whitespace().find_map(|m| m.strip_prefix('#')).map_or_else(|| slug(title), str::to_string);
                let wanted = anchor.clone();
                let mut n = 0;
                while cut.iter().any(|s| s.anchor == anchor) {
                    n += 1;
                    anchor = format!("{wanted}_{n}");
                }
                let place = PLACES.contains(&format!("{name}#{anchor}").as_str());
                cut.push(Section { level, anchor, title, text: "", place, start: at });
                from = at + line.len();
            }
            at += line.len();
        }
        if let Some(last) = cut.last_mut() {
            last.text = body[from..].trim();
        }
        cut
    }

    /// Its name in an address of a place: "settings", "terms".
    pub fn name(&self) -> String {
        let route = bare(self.route);
        let route = route.strip_prefix("fr/").unwrap_or(&route);
        route.strip_prefix("guide/").unwrap_or(route).to_string()
    }
}

/// A heading's level, its words, and what its `{…}` holds.
fn heading(line: &'static str) -> Option<(usize, &'static str, &'static str)> {
    let level = line.bytes().take_while(|b| *b == b'#').count();
    let rest = line[level..].strip_prefix(' ').filter(|_| (1..=4).contains(&level))?.trim();
    let (title, marks) = match rest.rfind(" {").filter(|_| rest.ends_with('}')) {
        Some(at) => (rest[..at].trim(), &rest[at + 2..rest.len() - 1]),
        None => (rest, ""),
    };
    (!title.is_empty()).then_some((level, title, marks))
}

/// The anchor the website gives a heading without one (Python-Markdown's
/// `slugify`, as `website/i18n.py` gives it to the French pages).
fn slug(title: &str) -> String {
    let kept: String = fold(title).chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' ')).collect();
    kept.split([' ', '-']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

/// The page of a place's address, in `language`, else in English.
fn page_of(name: &str, language: &str) -> Option<&'static Page> {
    let name = bare(name);
    let name = name.strip_prefix("fr/").unwrap_or(&name);
    let name = name.strip_prefix("guide/").unwrap_or(name);
    let of = |language: &str| GUIDE.iter().find(|p| p.language == language && p.name() == name);
    of(language).or_else(|| of(ENGLISH))
}

/// The section a place's address names (`settings#extensions`), in
/// `language`, or in English while the page is not translated. A page alone
/// (`tasks`): its summary (« In short »), else its first words.
pub fn place(address: &str, language: &str) -> Option<Place> {
    let (name, anchor) = address.trim().split_once('#').unwrap_or((address.trim(), ""));
    let page = page_of(name, language)?;
    let mut cut = page.cut();
    let at = if anchor.is_empty() {
        cut.iter().position(|s| s.anchor == "in-short").or_else(|| cut.iter().position(|s| !s.text.is_empty()))?
    } else {
        cut.iter().position(|s| s.anchor == anchor)?
    };
    Some(Place { page, section: cut.swap_remove(at) })
}

/// A section's address: its page's name and its anchor, the same in every language.
pub fn address_of(page: &Page, section: &Section) -> String {
    format!("{}#{}", page.name(), section.anchor)
}

/// A page's sections that explain no use of it: why it is so, the comparison
/// with other apps, the technical part.
const ASIDE: &[&str] = &["why-it-works-this-way", "compared-with-other-apps", "for-technical-readers"];

/// The sections right under `of`, in order: a level or more below it, none
/// between; under a page's summary or its title, the page's own sections, but
/// for what the website alone is the place of (`ASIDE`).
pub(crate) fn under(of: &Place) -> Vec<Section> {
    let cut = of.page.cut();
    if of.section.level == 1 || of.section.anchor == "in-short" {
        return cut.into_iter().filter(|s| s.level == 2 && s.anchor != of.section.anchor && !ASIDE.contains(&s.anchor.as_str())).collect();
    }
    let below: Vec<Section> = cut.into_iter().skip_while(|s| s.start <= of.section.start).take_while(|s| s.level > of.section.level).collect();
    let next = below.iter().map(|s| s.level).min().unwrap_or(0);
    below.into_iter().filter(|s| s.level == next).collect()
}

/// The sections the window's « ? » open, page by page as the window lists
/// them. `sioul-app` holds this list to its QML (`manual.rs`): an address of
/// the window is here, and every address here is the window's.
pub static PLACES: &[&str] = &[
    "porch#in-short",
    "tasks#in-short", "tasks#a-task-open", "tasks#routines",
    "mail#in-short", "mail#reading",
    "agenda#in-short", "agenda#events", "agenda#a-dose-s-card", "agenda#dates",
    "contacts#in-short", "contacts#household", "contacts#a-contact",
    "notes#in-short", "notes#reading-and-writing",
    "projects#in-short", "projects#a-projects-page",
    "time#the-time-page", "time#invoices", "time#an-issued-invoice", "time#your-clients", "time#where-time-comes-from",
    "budgets#in-short", "budgets#movements", "budgets#a-budget-open", "budgets#reserves", "budgets#contracts-and-subscriptions",
    "health#in-short", "health#meals-rest-and-sleep",
    "papers#in-short", "papers#papers", "papers#paper-letters", "papers#the-card",
    "texts#what-you-see", "texts#setting-it-up",
    "calls#call-card", "calls#setting-it-up",
    "sites#in-short", "sites#a-site-open",
    "ties#in-short",
    "supplies#in-short", "supplies#a-supply",
    "client-files#in-short", "client-files#a-clients-file",
    "bookmarks#in-short", "bookmarks#the-page",
    "rules#in-short",
    "accounts#in-short",
    "settings#in-short", "settings#display", "settings#hours", "settings#what-reaches-you", "settings#words", "settings#reminders", "settings#pauses", "settings#your-folder-and-sharing", "settings#sealing", "settings#calls", "settings#devices", "settings#invoices", "settings#extensions", "settings#ai-agents", "settings#keys", "settings#problems", "settings#features",
    "notifications#other-apps-on-a-phone", "notifications#do-not-disturb-on-every-device",
    "sharing#setting-it-up", "sharing#how-it-works",
];

/// The window's places, in `language`, in their order.
pub fn places(language: &str) -> Vec<Place> {
    PLACES.iter().filter_map(|address| place(address, language)).collect()
}

/// The sections a place's name as the window writes it may mean
/// (« Extensions », « Settings ▸ Extensions »): the places first, else any section.
pub fn places_named(name: &str, language: &str) -> Vec<Place> {
    let steps: Vec<String> = name.split(['▸', '>', '›']).map(|step| fold(step.trim())).filter(|step| !step.is_empty()).collect();
    let Some((last, above)) = steps.split_last() else { return Vec::new() };
    let found: Vec<Place> = GUIDE
        .iter()
        .filter(|p| p.language == language)
        .flat_map(|page| page.cut().into_iter().filter(|s| fold(s.title) == *last).map(move |section| Place { page, section }))
        .filter(|p| above.first().is_none_or(|page| fold(p.page.title) == *page || fold(&p.page.name()) == *page))
        .collect();
    let places: Vec<Place> = found.iter().filter(|p| p.section.place).cloned().collect();
    if places.is_empty() { found } else { places }
}

/// The sections that hold every one of `words`, the best first, at most
/// `most`: a word in the section's heading (10), its page's title (4), its
/// own words (1, at most 10 a word); a place's counts double.
pub fn search_sections(words: &str, language: &str, most: usize) -> Vec<Place> {
    let words = words_of(words);
    if words.is_empty() {
        return Vec::new();
    }
    let language = if GUIDE.iter().any(|p| p.language == language) { language } else { ENGLISH };
    let mut scored: Vec<(usize, Place)> = Vec::new();
    for page in GUIDE.iter().filter(|p| p.language == language) {
        let named = fold(page.title);
        for section in page.cut() {
            let (title, text) = (fold(section.title), fold(section.text));
            let mut score = 0;
            let every = words.iter().all(|w| {
                let (heading, own) = (title.contains(w.as_str()), text.matches(w.as_str()).count().min(10));
                score += 10 * usize::from(heading) + own + 4 * usize::from(named.contains(w.as_str()));
                heading || own > 0
            });
            if every && !section.text.is_empty() {
                score *= if section.place { 2 } else { 1 };
                scored.push((score, Place { page, section }));
            }
        }
    }
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.truncate(most);
    scored.into_iter().map(|(_, place)| place).collect()
}

/// Whether the French guide is in: a build without Python bundles none.
pub fn french_is_in() -> bool {
    GUIDE.iter().any(|p| p.language == FRENCH)
}
