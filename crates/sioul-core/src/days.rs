// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « La journée », a page one writes on (bullet journal 15o, phase 1;
//! docs/days.md): one Markdown file per written day, `2026-12-15.md`, in a
//! folder of the notes (« Journées » unless said: `Config::days_folder`),
//! Obsidian's name for a daily note, so other programs open it:
//!
//! ```markdown
//! ---
//! date: 2026-12-15
//! ---
//! - Le plombier passe plutôt le matin
//! - [Rapporter les livres](sioul:task/4f1c…)
//! - ~~Racheter des piles~~
//! ```
//!
//! - **What the person writes, alone.** What Sioul places around it (the
//!   appointments, the plan's tasks) is read afresh each time and copied
//!   nowhere. A task or an appointment stays a VTODO or a VEVENT: the page
//!   holds a link to it, never its state.
//! - **A day nobody wrote on has no file.** Writing a first line makes it;
//!   taking the last one out leaves the file (its words may be another's).
//! - **Two devices writing the same page offline** (the sharing's conflict
//!   copy, `sioul_sync::share::conflict_name`, or a sync application's):
//!   the copy's lines are joined into the page at the next reading
//!   (`joined`, `read_day`) and the copy goes. A line written on either
//!   device stays; one changed on both appears twice; nothing is lost.
//! - Each line is one line of words: no line break, no control character,
//!   at most `MOST` characters.

use std::path::{Path, PathBuf};

/// The folder the days go into when nothing says another (`Config::days_folder`).
pub const FOLDER: &str = "Journées";

/// The longest line kept, in characters: a line, never a page.
pub const MOST: usize = 1_000;

/// One line of a day.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    /// Its words: what was typed, or the title a task or an appointment had when it was linked.
    pub words: String,
    /// What it is tied to: `sioul:task/<UID>` or `sioul:event/<UID>`; "" for a plain line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// Struck out (« ~~…~~ »): done with, kept as it was.
    #[serde(default)]
    pub struck: bool,
}

impl Line {
    /// A plain line of `words`, made one line (`plain`); None when nothing is left.
    pub fn of(words: &str) -> Option<Line> {
        let words = plain(words);
        (!words.is_empty()).then_some(Line { words, ..Line::default() })
    }

    /// Its Markdown: `- words`, `- [words](link)`, struck in `~~…~~`.
    pub fn text(&self) -> String {
        let body = if self.link.is_empty() { self.words.clone() } else { format!("[{}]({})", self.words.replace(['[', ']'], ""), self.link) };
        if self.struck { format!("- ~~{body}~~") } else { format!("- {body}") }
    }
}

/// Words made one line: control characters as spaces, spaces made one, trimmed, cut to `MOST`.
pub fn plain(words: &str) -> String {
    let one: String = words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    one.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MOST).collect()
}

/// A line of the file read as a day's line; None for anything else (the
/// front matter, words another program wrote that are no list item).
pub fn line_of(text: &str) -> Option<Line> {
    let rest = text.trim_end().strip_prefix("- ").or_else(|| text.trim_end().strip_prefix("* "))?;
    // A checklist's box is another program's: read as words.
    let (body, struck) = match rest.strip_prefix("~~").and_then(|r| r.strip_suffix("~~")) {
        Some(inner) if !inner.is_empty() => (inner, true),
        _ => (rest, false),
    };
    if let Some(inner) = body.strip_prefix('[')
        && let Some((words, tail)) = inner.split_once("](")
        && let Some(link) = tail.strip_suffix(')')
        && (link.starts_with("sioul:task/") || link.starts_with("sioul:event/"))
        && !link.contains(char::is_whitespace)
    {
        return Some(Line { words: plain(words), link: link.to_string(), struck });
    }
    let words = plain(body);
    (!words.is_empty()).then_some(Line { words, link: String::new(), struck })
}

/// A day's page as read: its lines, in order, each with its line in the
/// file (from 0), so that a change names the line it means.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Page {
    pub lines: Vec<(usize, Line)>,
}

/// The day's lines, in order.
pub fn page_of(text: &str) -> Page {
    let mut in_front = false;
    let mut lines = Vec::new();
    for (i, raw) in text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).enumerate() {
        if i == 0 && raw.trim() == "---" {
            in_front = true;
            continue;
        }
        if in_front {
            in_front = raw.trim() != "---";
            continue;
        }
        if let Some(line) = line_of(raw) {
            lines.push((i, line));
        }
    }
    Page { lines }
}

/// The text of a new day's file, with its date in its front matter.
pub fn new_text(day: jiff::civil::Date) -> String {
    format!("---\ndate: {day}\n---\n")
}

/// The day's file: `<notes root>/<folder>/<YYYY-MM-DD>.md`.
pub fn path_of(root: &Path, folder: &str, day: jiff::civil::Date) -> PathBuf {
    root.join(folder_of(folder)).join(format!("{day}.md"))
}

/// The days' folder as written in the settings, made one relative folder of
/// the notes (no `..`, no leading slash); `FOLDER` when it says none.
pub fn folder_of(said: &str) -> PathBuf {
    let parts: Vec<&str> = said.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty() && *p != "." && *p != "..").collect();
    if parts.is_empty() { PathBuf::from(FOLDER) } else { parts.iter().collect() }
}

/// The folder Sioul proposes for the days, asked once at the first line: the
/// one Obsidian's daily notes use in this notes folder
/// (`.obsidian/daily-notes.json`), else `FOLDER`.
pub fn proposed_folder(root: &Path) -> String {
    crate::files::read_to_string(root.join(".obsidian").join("daily-notes.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v.get("folder").and_then(serde_json::Value::as_str).map(str::to_string))
        .map(|f| folder_of(&f).to_string_lossy().into_owned())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| FOLDER.to_string())
}

/// What a writer does to a day's page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// A line added at the end.
    Add(Line),
    /// The line at `at` (its line in the file), which must still say `was`, takes these words.
    Change { at: usize, was: String, words: String },
    /// The line at `at`, still `was`, struck or not.
    Strike { at: usize, was: String, on: bool },
    /// The line at `at`, still `was`, tied to a task or an appointment (its words kept as the title).
    Link { at: usize, was: String, link: String, title: String },
    /// The line at `at`, still `was`, taken out.
    Remove { at: usize, was: String },
}

/// Why an edit was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The line is no longer what the writer saw (another device, another program): nothing written.
    Stale,
    /// Nothing left to write (empty words).
    Empty,
}

/// `text` (a day's file, "" for one not made yet, then `new_text(day)`)
/// with `edit` made; every other line kept as it is.
pub fn edited(text: &str, day: jiff::civil::Date, edit: &Edit) -> Result<String, Refused> {
    let base = if text.trim().is_empty() { new_text(day) } else { text.to_string() };
    let mut lines: Vec<String> = base.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let still = |at: usize, was: &str| -> Result<Line, Refused> { lines.get(at).and_then(|l| line_of(l)).filter(|l| l.text() == was || l.words == was).ok_or(Refused::Stale) };
    match edit {
        Edit::Add(line) => {
            let line = Line { words: plain(&line.words), ..line.clone() };
            if line.words.is_empty() {
                return Err(Refused::Empty);
            }
            lines.push(line.text());
        }
        Edit::Change { at, was, words } => {
            let mut line = still(*at, was)?;
            line.words = plain(words);
            if line.words.is_empty() {
                return Err(Refused::Empty);
            }
            lines[*at] = line.text();
        }
        Edit::Strike { at, was, on } => {
            let mut line = still(*at, was)?;
            line.struck = *on;
            lines[*at] = line.text();
        }
        Edit::Link { at, was, link, title } => {
            let mut line = still(*at, was)?;
            line.link = link.clone();
            let title = plain(title);
            if !title.is_empty() {
                line.words = title;
            }
            lines[*at] = line.text();
        }
        Edit::Remove { at, was } => {
            still(*at, was)?;
            lines.remove(*at);
        }
    }
    Ok(lines.join("\n") + "\n")
}

/// Two versions of one day joined, line by line (two devices that wrote on
/// the same page apart): `main`'s file as it is, and each line of `other`
/// that `main` lacks put after the line before it in `other` (at the end of
/// the lines when none is in `main`). Lines compare by their whole text, each
/// counted (two equal lines on one side stay two). A line changed on both
/// sides appears twice; nothing is lost. `main` when `other` adds nothing.
pub fn joined(main: &str, other: &str) -> String {
    let mut out: Vec<String> = main.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let ours = page_of(main);
    let theirs = page_of(other);
    // How many of each line `main` has, taken as `other`'s are matched.
    let mut left: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (_, line) in &ours.lines {
        *left.entry(line.text()).or_default() += 1;
    }
    // Where the last line of `other` met so far is in `out`.
    let mut after: Option<usize> = None;
    let mut added = false;
    for (_, line) in &theirs.lines {
        let text = line.text();
        match left.get_mut(&text).filter(|n| **n > 0) {
            Some(n) => {
                *n -= 1;
                // Its place in `out`: the first such line after the last one met.
                let from = after.map_or(0, |a| a + 1);
                after = out.iter().enumerate().skip(from).find(|(_, l)| line_of(l).is_some_and(|m| m.text() == text)).map(|(i, _)| i).or(after);
            }
            None => {
                let at = match after {
                    Some(a) => a + 1,
                    // Before the first line of the page: after the front matter.
                    None => ours.lines.first().map_or(out.len(), |(i, _)| *i),
                };
                out.insert(at, text);
                after = Some(at);
                added = true;
            }
        }
    }
    if !added {
        return main.to_string();
    }
    out.join("\n") + "\n"
}

/// Whether `name` is a copy of the day `day`'s file left by a conflict: the
/// sharing's « 2026-12-15 (conflict 2026-12-15 16.05).md », a sync
/// application's « 2026-12-15 (conflicted copy …).md » (Nextcloud, Dropbox)
/// or « 2026-12-15.sync-conflict-….md » (Syncthing).
pub fn is_conflict_copy(name: &str, day: jiff::civil::Date) -> bool {
    let Some(stem) = name.strip_suffix(".md") else { return false };
    let day = day.to_string();
    let Some(rest) = stem.strip_prefix(&day) else { return false };
    let rest = rest.trim_start();
    rest.starts_with("(conflict") || rest.starts_with(".sync-conflict-") || rest.to_lowercase().starts_with("(conflicted copy")
}

/// A day's file as it is, its conflict copies (in their names' order: the
/// same join on every device), and its text with their lines joined in.
fn gathered(dir: &Path, day: jiff::civil::Date) -> (String, Vec<PathBuf>, String) {
    let text = crate::files::read_to_string(dir.join(format!("{day}.md"))).unwrap_or_default();
    let mut copies: Vec<PathBuf> = crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| is_conflict_copy(n, day))).collect();
    copies.sort();
    let mut together = text.clone();
    for copy in &copies {
        let Ok(other) = crate::files::read_to_string(copy) else { continue };
        let base = if together.trim().is_empty() { new_text(day) } else { together.clone() };
        let next = joined(&base, &other);
        if next != base {
            together = next;
        }
    }
    (text, copies, together)
}

/// A day's page as it reads with its conflict copies joined in, nothing
/// written (an agent's reading): "" for a day nobody wrote on.
pub fn day_text(dir: &Path, day: jiff::civil::Date) -> String {
    gathered(dir, day).2
}

/// A day's page read from its folder (`dir`), its conflict copies joined in
/// first (`joined`), each copy taken out once its lines are in: the file
/// written only when a copy added a line. Its text ("" for a day nobody
/// wrote on) and whether it was written. On a worker's thread: it reads and
/// writes the notes folder.
pub fn read_day(dir: &Path, day: jiff::civil::Date) -> (String, bool) {
    let (text, copies, together) = gathered(dir, day);
    if copies.is_empty() {
        return (text, false);
    }
    let written = together != text;
    if written && crate::files::write(dir.join(format!("{day}.md")), &together).is_err() {
        return (text, false);
    }
    for copy in copies {
        let _ = crate::files::remove_file(&copy);
    }
    (together, written)
}

/// The days written in `dir`, each by its date, the latest last.
pub fn written_days(dir: &Path) -> Vec<jiff::civil::Date> {
    let mut out: Vec<jiff::civil::Date> = crate::files::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".md")).and_then(|d| d.parse().ok()))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> jiff::civil::Date {
        jiff::civil::date(2026, 12, 15)
    }

    /// A line reads and writes back: plain, struck, tied to a task.
    #[test]
    fn a_line_reads_and_writes_back() {
        for text in ["- Le plombier passe le matin", "- ~~Racheter des piles~~", "- [Rapporter les livres](sioul:task/4f1c)", "- ~~[Dentiste](sioul:event/ab-1)~~"] {
            assert_eq!(line_of(text).unwrap().text(), text);
        }
        assert_eq!(line_of("- [Ailleurs](https://example.org)").unwrap().link, "", "only Sioul's own links tie a line");
        assert_eq!(line_of("not a line"), None);
        assert_eq!(line_of("-   "), None);
        assert_eq!(Line::of("deux\nlignes\u{7}").unwrap().words, "deux lignes");
        let page = page_of("---\ndate: 2026-12-15\n---\n- un\n\nUn mot d'un autre programme\n- ~~deux~~\n");
        assert_eq!(page.lines.iter().map(|(i, l)| (*i, l.words.as_str())).collect::<Vec<_>>(), [(3, "un"), (6, "deux")]);
    }

    /// Writing: a first line makes the page with its date; a change names
    /// the line it means and refuses one changed since; nothing else moves.
    #[test]
    fn a_day_is_edited_line_by_line() {
        let first = edited("", day(), &Edit::Add(Line::of("Le plombier passe").unwrap())).unwrap();
        assert_eq!(first, "---\ndate: 2026-12-15\n---\n- Le plombier passe\n");
        let two = edited(&first, day(), &Edit::Add(Line::of("Racheter des piles").unwrap())).unwrap();
        let struck = edited(&two, day(), &Edit::Strike { at: 4, was: "Racheter des piles".into(), on: true }).unwrap();
        assert!(struck.ends_with("- ~~Racheter des piles~~\n"), "{struck}");
        let linked = edited(&struck, day(), &Edit::Link { at: 3, was: "- Le plombier passe".into(), link: "sioul:task/t-1".into(), title: "Appeler le plombier".into() }).unwrap();
        assert!(linked.contains("- [Appeler le plombier](sioul:task/t-1)\n"), "{linked}");
        assert_eq!(edited(&linked, day(), &Edit::Change { at: 3, was: "Le plombier passe".into(), words: "x".into() }), Err(Refused::Stale), "changed since");
        assert_eq!(edited(&linked, day(), &Edit::Add(Line::default())), Err(Refused::Empty));
        let removed = edited(&linked, day(), &Edit::Remove { at: 4, was: "- ~~Racheter des piles~~".into() }).unwrap();
        assert_eq!(page_of(&removed).lines.len(), 1);
        assert!(removed.starts_with("---\ndate: 2026-12-15\n---\n"));
    }

    /// Two devices that wrote on the same page apart: joined in every order,
    /// no line lost; a line both have stays one; one changed on both sides
    /// appears twice; equal lines on one side stay two; joining again adds nothing.
    #[test]
    fn two_devices_lines_are_joined_in_every_order() {
        let base = "---\ndate: 2026-12-15\n---\n- un\n- deux\n";
        let a = "---\ndate: 2026-12-15\n---\n- un\n- deux\n- trois (A)\n- deux bis\n";
        let b = "---\ndate: 2026-12-15\n---\n- zéro (B)\n- un\n- ~~deux~~\n- quatre (B)\n";
        let words = |t: &str| page_of(t).lines.into_iter().map(|(_, l)| l.text()).collect::<Vec<_>>();
        for (main, other) in [(a, b), (b, a), (base, a), (a, base), (base, b)] {
            let together = joined(main, other);
            let have = words(&together);
            for line in words(main).into_iter().chain(words(other)) {
                assert!(have.contains(&line), "{line} lost joining {main:?} with {other:?}: {have:?}");
            }
            assert_eq!(joined(&together, other), together, "joined again: nothing more");
            assert_eq!(joined(&together, main), together);
        }
        let ab = words(&joined(a, b));
        assert!(ab.contains(&"- deux".to_string()) && ab.contains(&"- ~~deux~~".to_string()), "changed on both: twice");
        assert_eq!(ab.iter().filter(|l| *l == "- un").count(), 1, "both have it: once");
        let twice = "---\n---\n- même\n- même\n";
        assert_eq!(words(&joined(twice, "- même\n")).len(), 2);
        assert_eq!(words(&joined("---\n---\n- même\n", twice)).len(), 2, "two on one side stay two");
        assert_eq!(joined(a, a), a);
    }

    /// A conflict copy, the sharing's or a sync application's, is joined in
    /// at the next reading and goes; a day nobody wrote on makes no file.
    #[test]
    fn a_conflict_copy_is_joined_at_the_next_reading_and_a_blank_day_makes_nothing() {
        let dir = std::env::temp_dir().join(format!("sioul-days-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read_day(&dir, day()), (String::new(), false));
        assert!(written_days(&dir).is_empty(), "a day nobody wrote on: no file");
        std::fs::write(dir.join("2026-12-15.md"), "---\ndate: 2026-12-15\n---\n- ici\n").unwrap();
        std::fs::write(dir.join("2026-12-15 (conflict 2026-12-15 16.05).md"), "---\ndate: 2026-12-15\n---\n- là-bas\n").unwrap();
        std::fs::write(dir.join("2026-12-15.sync-conflict-20261215-160502-ABC.md"), "---\ndate: 2026-12-15\n---\n- ailleurs\n").unwrap();
        std::fs::write(dir.join("2026-12-16 (conflict 2026-12-16 09.00).md"), "- un autre jour\n").unwrap();
        let (text, written) = read_day(&dir, day());
        assert!(written);
        assert_eq!(page_of(&text).lines.len(), 3, "{text}");
        assert!(!dir.join("2026-12-15 (conflict 2026-12-15 16.05).md").exists() && dir.join("2026-12-16 (conflict 2026-12-16 09.00).md").exists());
        assert_eq!(read_day(&dir, day()), (text, false), "read again: nothing written");
        assert_eq!(written_days(&dir), [day()]);
        assert!(is_conflict_copy("2026-12-15 (conflicted copy 2026-12-15 160502).md", day()) && !is_conflict_copy("2026-12-15.md", day()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The folder: one relative folder of the notes, never out of them; the
    /// one Obsidian's daily notes use, proposed first.
    #[test]
    fn the_days_folder_stays_in_the_notes() {
        assert_eq!(folder_of(""), PathBuf::from(FOLDER));
        assert_eq!(folder_of("../../etc"), PathBuf::from("etc"));
        assert_eq!(folder_of("/Journal/Jours/"), PathBuf::from("Journal").join("Jours"));
        assert_eq!(path_of(Path::new("/n"), "", day()), PathBuf::from("/n").join(FOLDER).join("2026-12-15.md"));
        let dir = std::env::temp_dir().join(format!("sioul-days-obsidian-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".obsidian")).unwrap();
        assert_eq!(proposed_folder(&dir), FOLDER);
        std::fs::write(dir.join(".obsidian").join("daily-notes.json"), r#"{"folder": "Daily", "format": "YYYY-MM-DD"}"#).unwrap();
        assert_eq!(proposed_folder(&dir), "Daily");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
