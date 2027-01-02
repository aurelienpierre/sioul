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
    // A part with ':' (a Windows drive, « C: ») would take the path out of the notes (review 28 R28-15).
    let parts: Vec<&str> = said.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty() && *p != "." && *p != ".." && !p.contains(':')).collect();
    if parts.is_empty() { PathBuf::from(FOLDER) } else { parts.iter().collect() }
}

/// A name in Unicode's composed form (NFC): a folder « Journées » a sync
/// application gave back decomposed (NFD) still reads as the days' folder
/// (review 28 R28-15), as the plain sync compares names.
pub fn nfc(name: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(name).into_owned()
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

/// A file's lines, its line breaks taken off (a last empty line dropped).
fn raw_lines(text: &str) -> Vec<String> {
    // A byte order mark before the front matter is no part of its first line (review 28 R28-13).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// Where a file's front matter is: the line of its closing `---`, when its
/// first line opens one and a later line closes it.
fn front_end(lines: &[String]) -> Option<usize> {
    if lines.first().is_none_or(|l| l.trim() != "---") {
        return None;
    }
    lines.iter().enumerate().skip(1).find(|(_, l)| l.trim() == "---").map(|(i, _)| i)
}

/// A line as two versions are compared: its text as written, trailing
/// spaces included (review 28 R28-13: two trailing spaces are a Markdown
/// line break, kept).
fn key_of(line: &str) -> String {
    line.to_string()
}

/// The lines that hold something: not blank, and not the two `---` marks of
/// the front matter (a `---` in the body is a thematic break, and counts:
/// review 28 R28-13).
fn holding(lines: &[String]) -> impl Iterator<Item = &String> {
    let end = front_end(lines);
    lines.iter().enumerate().filter(move |(i, l)| !l.trim().is_empty() && !(end.is_some() && (*i == 0 || Some(*i) == end))).map(|(_, l)| l)
}

/// A front matter line's key and value (`tags: [a, b]` → ("tags", "[a, b]")):
/// top level alone, never a comment, a list item or an indented line.
fn yaml_pair(line: &str) -> Option<(&str, &str)> {
    if line.starts_with([' ', '\t', '#', '-']) {
        return None;
    }
    let (key, value) = line.split_once(':')?;
    (!key.trim().is_empty() && (value.is_empty() || value.starts_with(' '))).then(|| (key.trim(), value.trim()))
}

/// A flow list's items (`[a, b]` → ["a", "b"]); none for any other value.
fn flow_list(value: &str) -> Option<Vec<String>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    Some(inner.split(',').map(|i| i.trim().to_string()).filter(|i| !i.is_empty()).collect())
}

/// The key a copy's value of `key` is kept under when both sides changed it.
fn copy_key(key: &str) -> String {
    format!("{key} (copie)")
}

/// Whether `page`'s front matter holds `line` of a copy's front matter in
/// another way than as written: its key's flow list holds every item, or its
/// value stands under the copy's own key (`copy_key`, `joined`).
fn front_holds(page: &[String], line: &str) -> bool {
    let Some(end) = front_end(page) else { return false };
    let Some((key, value)) = yaml_pair(line) else { return false };
    let front = &page[1..end];
    let copy = copy_key(key);
    front.iter().filter_map(|l| yaml_pair(l)).any(|(k, v)| k == copy && v == value)
        || flow_list(value).is_some_and(|items| front.iter().filter_map(|l| yaml_pair(l)).filter(|(k, _)| *k == key).any(|(_, v)| flow_list(v).is_some_and(|have| items.iter().all(|i| have.contains(i)))))
}

/// Two versions of one day joined (two devices that wrote on the same page
/// apart): `main`'s file as it is, and every line of `other` that `main`
/// lacks, as `other` wrote it (raw: nothing normalised nor cut), so that
/// nothing `other` held is lost (review 27 R27-1): list lines, paragraphs,
/// headings, indented items, long lines. A body line goes after the line
/// before it in `other` (at the start of the body when none is in `main`),
/// with the blank line before it when `other` had one; a front matter line
/// goes into `main`'s front matter (under the text when `main` has none).
/// Lines compare by their text as written, each counted (two
/// equal lines on one side stay two); blank lines and the front matter's
/// two `---` marks hold nothing and are not matched (a `---` in the body is
/// a break, and is). A line changed on both sides appears twice, but a
/// property of the front matter: two flow lists joined, else the page's value
/// and the other's under a key of its own, « key (copie) » (review 29 R29-10).
/// `main` when `other` adds nothing.
pub fn joined(main: &str, other: &str) -> String {
    let mut out = raw_lines(main);
    let theirs = raw_lines(other);
    // How many of each line `main` has, taken as `other`'s are matched.
    let mut left: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for line in holding(&out) {
        *left.entry(key_of(line)).or_default() += 1;
    }
    let mut take = |line: &str| -> bool {
        match left.get_mut(&key_of(line)).filter(|n| **n > 0) {
            Some(n) => {
                *n -= 1;
                true
            }
            None => false,
        }
    };
    let mut added = false;
    // The other's front matter first: its lines `main` lacks, into `main`'s, each after the line
    // before it in `other`, as body lines go (review 29 R29-10: an indented list item put before
    // the closing mark went under whatever key came last).
    let their_end = front_end(&theirs);
    let mut tail: Vec<String> = Vec::new();
    if let Some(end) = their_end {
        let mut after: Option<usize> = None;
        for line in theirs[1..end].iter().filter(|l| !l.trim().is_empty()) {
            let Some(at_end) = front_end(&out) else {
                tail.push(line.clone());
                added = true;
                continue;
            };
            let find = |out: &[String], from: usize| (from.max(1)..at_end).find(|i| out[*i] == *line);
            if take(line) {
                after = find(&out, after.map_or(1, |a| a + 1)).or_else(|| find(&out, 1)).or(after);
                continue;
            }
            let pair = yaml_pair(line);
            if front_holds(&out, line) {
                if let Some((key, _)) = pair {
                    let copy = copy_key(key);
                    after = (1..at_end).rev().find(|i| yaml_pair(&out[*i]).is_some_and(|(k, _)| k == key || k == copy)).or(after);
                }
                continue;
            }
            // A property changed on both sides: two flow lists joined; else the page's value
            // and the other's as a key of its own beside it, « key (copie) », which every YAML
            // reader and Obsidian's Properties keep (review 29 R29-10: a comment was dropped).
            if let Some((key, value)) = pair
                && let Some(i) = (1..at_end).find(|i| yaml_pair(&out[*i]).is_some_and(|(k, v)| k == key && !v.is_empty())).filter(|_| !value.is_empty())
            {
                let mine = yaml_pair(&out[i]).map(|(_, v)| v.to_string()).unwrap_or_default();
                match (flow_list(&mine), flow_list(value)) {
                    (Some(mut items), Some(more)) => {
                        items.extend(more.into_iter().filter(|m| !items.contains(m)).collect::<Vec<_>>());
                        out[i] = format!("{key}: [{}]", items.join(", "));
                        after = Some(i);
                    }
                    _ => {
                        out.insert(i + 1, format!("{}: {value}", copy_key(key)));
                        after = Some(i + 1);
                    }
                }
                added = true;
                continue;
            }
            let mut at = after.map_or(at_end, |a| a + 1).min(at_end);
            // A key of its own never lands among another key's indented items.
            if pair.is_some() {
                while at < at_end && out[at].starts_with([' ', '\t', '-']) {
                    at += 1;
                }
            }
            out.insert(at, line.clone());
            after = Some(at);
            added = true;
        }
    }
    let body_from = their_end.map_or(0, |e| e + 1);
    // Where the last line of `other` met so far is in `out`.
    let mut after: Option<usize> = None;
    let start = front_end(&out).map_or(0, |e| e + 1);
    let mut blank_before = false;
    for line in &theirs[body_from..] {
        if line.trim().is_empty() {
            blank_before = true;
            continue;
        }
        let key = key_of(line);
        if take(line) {
            let from = after.map_or(start, |a| a + 1);
            after = out.iter().enumerate().skip(from).find(|(_, l)| key_of(l) == key).map(|(i, _)| i).or(after);
        } else {
            let mut at = after.map_or_else(|| front_end(&out).map_or(0, |e| e + 1), |a| a + 1);
            if blank_before && at > 0 && out.get(at - 1).is_some_and(|l| !l.trim().is_empty()) {
                out.insert(at, String::new());
                at += 1;
            }
            out.insert(at, line.clone());
            after = Some(at);
            added = true;
        }
        blank_before = false;
    }
    if !added {
        return main.to_string();
    }
    out.extend(tail);
    out.join("\n") + "\n"
}

/// Whether every line of `copy` that holds anything is in `page` as many
/// times (a front matter property also when the page holds it as one key:
/// `front_holds`): only then may the copy go.
pub fn holds_all(page: &str, copy: &str) -> bool {
    let page = raw_lines(page);
    let mut have: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for line in holding(&page) {
        *have.entry(key_of(line)).or_default() += 1;
    }
    let copy = raw_lines(copy);
    let front = front_end(&copy).unwrap_or(0);
    let in_front = |line: &String| copy.iter().take(front).any(|l| std::ptr::eq(l, line));
    holding(&copy).all(|line| match have.get_mut(&key_of(line)).filter(|n| **n > 0) {
        Some(n) => {
            *n -= 1;
            true
        }
        None => in_front(line) && front_holds(&page, line),
    })
}

/// Whether `name` is a copy of the day `day`'s file left by a conflict, by
/// the known names alone (review 27 R27-1), never a note the person named:
/// the sharing's « 2026-12-15 (conflict 2026-12-15 16.05).md » (and « … 2 »
/// when that name was taken), Nextcloud's « 2026-12-15 (conflicted copy
/// 2026-12-15 160502).md » and its older « 2026-12-15_conflict-20261215-160502.md »,
/// Syncthing's « 2026-12-15.sync-conflict-20261215-160502-ABCDEFG.md »,
/// Sioul's plain-files sync's « 2026-12-15 (conflict, Phone, 2026-12-15
/// 16.05).md » (review 28 R28-1), Dropbox's « 2026-12-15 (Sam's conflicted
/// copy 2026-12-15).md ».
pub fn is_conflict_copy(name: &str, day: jiff::civil::Date) -> bool {
    // As its sync handed it back: a device's name with an accent may come decomposed (NFD; review 29 R29-20).
    let name = nfc(name);
    let Some(stem) = name.strip_suffix(".md") else { return false };
    let Some(rest) = stem.strip_prefix(&day.to_string()) else { return false };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    // « (conflict 2026-12-15 16.05) », a number after it when that name was taken.
    if let Some(inner) = rest.strip_prefix(" (conflict ") {
        let Some((when, after)) = inner.split_once(')') else { return false };
        let (date, time) = when.split_once(' ').unwrap_or((when, ""));
        let date_ok = date.len() == 10 && date.parse::<jiff::civil::Date>().is_ok();
        let time_ok = time.split_once('.').is_some_and(|(h, m)| digits(h, 2) && digits(m, 2));
        let after_ok = after.is_empty() || after.strip_prefix(' ').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        return date_ok && time_ok && after_ok;
    }
    // Sioul's own plain-files sync (sioul-sync `plain::conflict_name`): « (conflict, Phone, 2026-12-15 16.05) »,
    // the device's name of letters, digits, spaces, hyphens and underscores (« Phone 2 » when that name was taken).
    if let Some(inner) = rest.strip_prefix(" (conflict, ") {
        let Some(inner) = inner.strip_suffix(')') else { return false };
        let Some((device, when)) = inner.rsplit_once(", ") else { return false };
        let device_ok = !device.trim().is_empty() && device.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
        let (date, time) = when.split_once(' ').unwrap_or((when, ""));
        let date_ok = date.len() == 10 && date.parse::<jiff::civil::Date>().is_ok();
        let time_ok = time.split_once('.').is_some_and(|(h, m)| digits(h, 2) && digits(m, 2));
        return device_ok && date_ok && time_ok;
    }
    // « (conflicted copy …) », as the last thing of the name.
    if let Some(inner) = rest.strip_prefix(" (conflicted copy ") {
        return inner.strip_suffix(')').is_some_and(|i| !i.is_empty() && !i.contains(['(', ')']));
    }
    // Dropbox's « (Sam's conflicted copy 2026-12-15) », « (1) » after it when that name was taken.
    if let Some(inner) = rest.strip_prefix(" (") {
        let (inner, after) = inner.split_once(')').unwrap_or((inner, "~"));
        let after_ok = after.is_empty() || after.strip_prefix(" (").and_then(|n| n.strip_suffix(')')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if let Some((who, date)) = inner.split_once(" conflicted copy ") {
            let who_ok = (who.ends_with("'s") || who.ends_with("’s")) && who.chars().count() > 2 && !who.contains('(');
            return who_ok && date.len() == 10 && date.parse::<jiff::civil::Date>().is_ok() && after_ok;
        }
    }
    // Nextcloud's older « _conflict-YYYYMMDD-HHMMSS ».
    if let Some(inner) = rest.strip_prefix("_conflict-") {
        return inner.split_once('-').is_some_and(|(d, t)| digits(d, 8) && digits(t, 6));
    }
    // « .sync-conflict-YYYYMMDD-HHMMSS-DEVICE ».
    if let Some(inner) = rest.strip_prefix(".sync-conflict-") {
        let parts: Vec<&str> = inner.split('-').collect();
        return parts.len() == 3 && digits(parts[0], 8) && digits(parts[1], 6) && !parts[2].is_empty() && parts[2].bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    }
    false
}

/// The names in a days' folder, read once (review 28 R28-15: the day's page
/// reads several days at a time, each looking for its copies).
pub fn names_in(dir: &Path) -> Vec<String> {
    crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok).filter_map(|e| e.file_name().to_str().map(str::to_string)).collect()
}

/// A day's conflict copies among `names` of `dir`, in their names' order (the same join on every device).
fn copies_among(dir: &Path, names: &[String], day: jiff::civil::Date) -> Vec<PathBuf> {
    let mut copies: Vec<PathBuf> = names.iter().filter(|n| is_conflict_copy(n, day)).map(|n| dir.join(n)).collect();
    copies.sort();
    copies
}

/// A day's page and its conflict copies, read: the page as it is (`page`),
/// each copy with its text, and the page with their lines joined in
/// (`text`), nothing written.
#[derive(Debug, Clone, Default)]
pub struct Join {
    pub page: String,
    pub copies: Vec<(PathBuf, String)>,
    pub text: String,
}

/// `Join` of `day` in `dir`, its copies among `names` (`names_in`).
pub fn join_among(dir: &Path, names: &[String], day: jiff::civil::Date) -> Join {
    let page = crate::files::read_to_string(dir.join(format!("{day}.md"))).unwrap_or_default();
    let copies: Vec<(PathBuf, String)> = copies_among(dir, names, day).into_iter().filter_map(|p| crate::files::read_to_string(&p).ok().map(|t| (p, t))).collect();
    let mut text = page.clone();
    for (_, other) in &copies {
        let base = if text.trim().is_empty() { new_text(day) } else { text.clone() };
        let next = joined(&base, other);
        if next != base {
            text = next;
        }
    }
    Join { page, copies, text }
}

/// `Join` of `day` in `dir`.
pub fn join_of(dir: &Path, day: jiff::civil::Date) -> Join {
    join_among(dir, &names_in(dir), day)
}

/// A day's page as it reads with its conflict copies joined in, nothing
/// written (an agent's reading): "" for a day nobody wrote on.
pub fn day_text(dir: &Path, day: jiff::civil::Date) -> String {
    join_of(dir, day).text
}

/// A join (`join`, read under the notes' lock) written with the page made
/// `page` (the joined text, or the joined text edited): the page written once,
/// when it changed; then each copy taken out only once every line it held is
/// in that page (review 27 R27-1), else it stays as it is, an ordinary note.
/// All the checks that may refuse come before this (review 28 R28-3): what
/// is written here is all in the changes, for one Undo (the page as it was
/// before, then each copy taken out: its text before, none after). Refused
/// when the page cannot be written: nothing removed.
pub fn write_join(dir: &Path, day: jiff::civil::Date, join: &Join, page: &str) -> Result<Vec<crate::agentwrites::FileChange>, String> {
    let path = dir.join(format!("{day}.md"));
    let mut changes = Vec::new();
    if page != join.page {
        crate::files::write(&path, page).map_err(|e| format!("{}: {e}", path.display()))?;
        changes.push(crate::agentwrites::FileChange { path, before: (!join.page.is_empty()).then(|| join.page.clone()), after: Some(page.to_string()) });
    }
    for (copy, held) in &join.copies {
        if holds_all(page, held) && crate::files::remove_file(copy).is_ok() {
            changes.push(crate::agentwrites::FileChange { path: copy.clone(), before: Some(held.clone()), after: None });
        }
    }
    Ok(changes)
}

/// A day's conflict copies joined into its page; to be called with the
/// notes' lock held (`read_day` takes it). Its text ("" for a day nobody
/// wrote on) and what was changed, for an Undo.
pub fn join_copies(dir: &Path, day: jiff::civil::Date) -> (String, Vec<crate::agentwrites::FileChange>) {
    let join = join_of(dir, day);
    if join.copies.is_empty() {
        return (join.page, Vec::new());
    }
    match write_join(dir, day, &join, &join.text) {
        Ok(changes) => (join.text, changes),
        Err(_) => (join.page, Vec::new()),
    }
}

/// A day's page read from its folder (`dir`), its conflict copies joined in
/// first under the notes' lock (`notes::with_lock_in(state)`, the lock every
/// writer of notes and the plain sync take; review 28 R28-2: never a lock
/// file in the notes folder). Its text ("" for a day nobody wrote on) and
/// whether anything was written. On a worker's thread: it reads and writes
/// the notes folder.
pub fn read_day(state: &Path, dir: &Path, day: jiff::civil::Date) -> (String, bool) {
    read_day_among(state, dir, &names_in(dir), day)
}

/// `read_day`, the folder's names read once (`names_in`).
pub fn read_day_among(state: &Path, dir: &Path, names: &[String], day: jiff::civil::Date) -> (String, bool) {
    let path = dir.join(format!("{day}.md"));
    if copies_among(dir, names, day).is_empty() {
        return (crate::files::read_to_string(&path).unwrap_or_default(), false);
    }
    let joined: Result<(String, bool), crate::filelock::LockRefused> = crate::notes::with_lock_in(state, || {
        let (text, changes) = join_copies(dir, day);
        Ok((text, !changes.is_empty()))
    });
    joined.unwrap_or_else(|_| (day_text(dir, day), false))
}

/// The days written in `dir`, each by its date, the latest last.
pub fn written_days(dir: &Path) -> Vec<jiff::civil::Date> {
    written_days_among(&names_in(dir))
}

/// `written_days`, from the folder's names read once (`names_in`).
pub fn written_days_among(names: &[String]) -> Vec<jiff::civil::Date> {
    let mut out: Vec<jiff::civil::Date> = names.iter().filter_map(|n| n.strip_suffix(".md")).filter_map(|d| d.parse().ok()).collect();
    out.sort();
    out.dedup();
    out
}

/// The hour a line starts with (« 15:00 appeler la banque », « 9h30 … »,
/// « 9 h 30 … », « 9 h … »): its first word read as `time_in` reads an hour,
/// or its first two or three words as French writes an hour; None when the
/// line starts otherwise (an hour further in does not count), or with a
/// length (« 2h de ménage », « 3h30 de route », « 1h pour le dossier »:
/// the next word « de », « d'… », « of », « pour » or « min », review 32
/// R32-9). The page puts such a line among its timed rows (tasks-availability
/// T3, the decision of 23 December 2026); the line is never rewritten.
pub fn hour_first(words: &str) -> Option<(i8, i8)> {
    hour_first_words(words).map(|(hour, _)| hour)
}

/// `hour_first`, with how many words the hour took (1 to 3): what reads an hour alone
/// (put_off's `until`) refuses words beyond it.
pub fn hour_first_words(words: &str) -> Option<((i8, i8), usize)> {
    let parts: Vec<&str> = words.split_whitespace().collect();
    let first = *parts.first()?;
    let digits = |w: &str, most: usize| !w.is_empty() && w.len() <= most && w.chars().all(|c| c.is_ascii_digit());
    // « 9 h 30 », « 9 h »: the hour over two or three words (a narrow space splits them too).
    let spaced = || -> Option<((i8, i8), usize)> {
        let hour: i8 = Some(first).filter(|w| digits(w, 2))?.parse().ok().filter(|h| *h < 24)?;
        parts.get(1).filter(|w| w.eq_ignore_ascii_case("h"))?;
        // « 9 h 5 » is 9:05 (review 33 R33-6), as « 9h5 » is.
        match parts.get(2).filter(|w| digits(w, 2)).and_then(|w| w.parse::<i8>().ok()).filter(|m| *m < 60) {
            Some(minute) => Some(((hour, minute), 3)),
            None => Some(((hour, 0), 2)),
        }
    };
    let (hour, used) = match time_in(first).1 {
        Some(hour) => (hour, 1),
        None => spaced()?,
    };
    let next = parts.get(used).map(|w| w.to_lowercase()).unwrap_or_default();
    let length = ["de", "of", "pour", "min"].contains(&next.as_str()) || next.starts_with("d'") || next.starts_with("d’");
    (!length).then_some((hour, used))
}

/// An hour said in a line (« 14:00 », « 14h », « 14h30 », « 9h05 »): the
/// line without it (and without a « à », « at », « vers », « um » just
/// before it), and the hour and minutes. The first such word only; the line
/// as it is with None when it says none. For « Rendez-vous jeudi, 14:00 »:
/// what the line's appointment button says before it makes one.
pub fn time_in(words: &str) -> (String, Option<(i8, i8)>) {
    let parts: Vec<&str> = words.split_whitespace().collect();
    let read = |word: &str| -> Option<(i8, i8)> {
        let word = word.trim_end_matches([',', '.', ';', ')']).trim_start_matches('(');
        let (h, m) = word.split_once(':').or_else(|| word.split_once(['h', 'H']))?;
        if h.is_empty() || h.len() > 2 || !h.chars().all(|c| c.is_ascii_digit()) || m.len() > 2 || !m.chars().all(|c| c.is_ascii_digit()) || (word.contains(':') && m.len() != 2) {
            return None;
        }
        let hour: i8 = h.parse().ok()?;
        let minute: i8 = if m.is_empty() { 0 } else { m.parse().ok()? };
        (hour < 24 && minute < 60).then_some((hour, minute))
    };
    let Some(at) = parts.iter().position(|w| read(w).is_some()) else { return (plain(words), None) };
    let time = read(parts[at]);
    let before = at.checked_sub(1).filter(|b| ["à", "a", "at", "vers", "um", "alle"].contains(&parts[*b].to_lowercase().as_str()));
    let kept: Vec<&str> = parts.iter().enumerate().filter(|(i, _)| *i != at && Some(*i) != before).map(|(_, w)| *w).collect();
    let line = kept.join(" ");
    (plain(line.trim_end_matches([',', ' '])), time)
}

/// What Sioul places on a day above the lines written, one list by time
/// (tasks-availability §6.1): an appointment at its hour, a task of the day
/// at the hour the day lays it (`of_the_day`), whole days first, then by
/// their time; then the tasks the hours do not hold, in the plan's order.
/// Read afresh each time, copied nowhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Placed {
    /// "event" or "task".
    pub kind: &'static str,
    /// `sioul:event/<UID>` or `sioul:task/<UID>`.
    pub uri: String,
    /// An event's file, a task's UID: what opens its card.
    pub key: String,
    pub title: String,
    /// An appointment's start, or where the day lays a task (Unix seconds);
    /// 0 for a task at no time.
    pub start: i64,
    /// Its end, the same way; 0 for a task at no time.
    #[serde(default)]
    pub end: i64,
    /// A whole day's appointment.
    #[serde(default)]
    pub all_day: bool,
    /// A task done today, kept in view as the plan keeps it.
    #[serde(default)]
    pub done: bool,
    /// A task's facts as the day has them (`OfDay`); for an appointment, nothing.
    #[serde(default)]
    pub by: i64,
    #[serde(default)]
    pub dated: bool,
    #[serde(default)]
    pub minutes: u32,
    #[serde(default)]
    pub put_back: bool,
    #[serde(default)]
    pub fits: bool,
    /// A task put back: its moment in words (« après Four, 09:15 »), set by
    /// the window from the plan (`taskview::put_back_words`); "" otherwise.
    #[serde(default)]
    pub put_back_said: String,
    /// A task « Non négociable »: its menu has no « Pas aujourd'hui » (review 32 R32-13).
    #[serde(default)]
    pub firm: bool,
    /// A routine whose turn « Pas aujourd'hui » skips, or ends done once worked on (`turns::enough_ends_done`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skips: bool,
    /// Minutes are on that turn already, set by the window.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worked: bool,
    /// A task whose date asked is behind (`OfDay::asked_before`): that date, "2026-12-14"; "" otherwise.
    #[serde(default)]
    pub asked: String,
    /// That date in words (« demandé le lundi 14 décembre »), set by the window; "" otherwise.
    #[serde(default)]
    pub asked_said: String,
}

/// A task of the day with its facts (tasks-availability §4.1, T2): an open
/// task that the day owns by a fact (its date asked or its start is that
/// day, it is pinned or laid there by the plan), or one done that day the
/// plan keeps in view. One list for « La journée » (`placed`), the agents
/// (`list_tasks`, view `today`) and Today (`DayView::of_the_day`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct OfDay {
    pub uid: String,
    /// Where the day lays it (Unix seconds); 0: at no time (the hours do not
    /// hold it today, or the day is not today).
    pub at: i64,
    pub end: i64,
    /// The hour it is asked by on that day, its own or its bigger task's
    /// (`Task::due_at`); 0: none.
    pub by: i64,
    /// Its date asked, the nearest up its chain, is that day.
    pub dated_today: bool,
    /// The day lays it at a time.
    pub fits: bool,
    /// Its minutes there: the block's, else its estimate (0: none said).
    pub minutes: u32,
    /// Put back for later today (« Pas maintenant », `today::Today::later`).
    pub put_back: bool,
    /// Done (or given up) that day, kept in view.
    pub done: bool,
    /// Left out of « D'ici … » (`by_the_hour`, review 32 R32-8): an optional task, one assigned
    /// to others alone, or a bigger task whose open steps count instead.
    pub uncounted: bool,
    /// Open today with its date asked, the nearest up its chain, behind: that date (TODO 15ed).
    pub asked_before: Option<jiff::civil::Date>,
}

/// The date asked of an open task when it is before `today`, its own or its bigger task's: what
/// the filter « Date passée » shows, hides or keeps alone. Never said "late": a date that was.
pub fn asked_before(task: &crate::tasks::Task, tasks: &[crate::tasks::Task], today: jiff::civil::Date) -> Option<jiff::civil::Date> {
    if !task.status.is_open() {
        return None;
    }
    asked_up_chain(task, tasks, &jiff::tz::TimeZone::UTC).map(|(date, _)| date).filter(|date| *date < today)
}

/// Whether `task` or a bigger task up its chain is optional (`plan::is_optional`).
fn optional_up_chain(task: &crate::tasks::Task, tasks: &[crate::tasks::Task]) -> bool {
    let mut at = Some(task);
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    while let Some(t) = at {
        if !seen.insert(t.uid.as_str()) {
            break;
        }
        if crate::plan::is_optional(t) {
            return true;
        }
        at = t.parent().and_then(|p| tasks.iter().find(|o| o.uid == p));
    }
    false
}

/// The nearest date asked up `task`'s chain and its hour: its own, else its
/// bigger task's, and so on.
fn asked_up_chain(task: &crate::tasks::Task, tasks: &[crate::tasks::Task], zone: &jiff::tz::TimeZone) -> Option<(jiff::civil::Date, Option<i64>)> {
    let mut at = Some(task);
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    while let Some(t) = at {
        if !seen.insert(t.uid.as_str()) {
            break;
        }
        if let Some(asked) = crate::runs::asked_of(t, zone) {
            return Some(asked);
        }
        at = t.parent().and_then(|p| tasks.iter().find(|o| o.uid == p));
    }
    None
}

/// The tasks of `day` with their facts, in the day's order: those `laid`
/// (today's layout as the plan made it, when `day` is today) lays, done ones
/// kept, then those it could not fit (`DayView::unlaid`), then the open tasks
/// due or starting that day it neither lays nor keeps (`not_laid`). `later`:
/// the tasks put back for later today.
pub fn of_the_day(day: jiff::civil::Date, zone: &jiff::tz::TimeZone, laid: Option<&crate::dayview::DayView>, tasks: &[crate::tasks::Task], later: &std::collections::BTreeSet<String>) -> Vec<OfDay> {
    let task_of = |uid: &str| tasks.iter().find(|t| t.uid == uid);
    let mut out: Vec<OfDay> = Vec::new();
    let mut push = |task: &crate::tasks::Task, at: i64, end: i64, done: bool, fits: bool| {
        if let Some(had) = out.iter_mut().find(|o| o.uid == task.uid) {
            // A task laid in two parts: from its first part's start to its last part's end.
            if at > 0 && had.at > 0 {
                had.end = had.end.max(end);
                had.minutes = had.minutes.saturating_add(u32::try_from((end - at).max(0) / 60).unwrap_or(0));
            }
            return;
        }
        let asked = asked_up_chain(task, tasks, zone).filter(|(date, _)| *date == day);
        let minutes = if at > 0 && end > at { u32::try_from((end - at) / 60).unwrap_or(0) } else { task.estimate };
        // A bigger task beside one of its open steps listed: marked below, once every one is known.
        let uncounted = task.not_yours || optional_up_chain(task, tasks);
        out.push(OfDay { uid: task.uid.clone(), at, end, by: asked.and_then(|(_, by)| by).unwrap_or(0), dated_today: asked.is_some(), fits, minutes, put_back: later.contains(&task.uid), done: done || !task.status.is_open(), uncounted, asked_before: laid.and_then(|_| asked_before(task, tasks, day)) });
    };
    if let Some(laid) = laid {
        for block in laid.blocks.iter().filter(|b| b.kind == "task" || b.kind == "done") {
            if let Some(task) = task_of(&block.key) {
                push(task, block.start, block.end, block.kind == "done", true);
            }
        }
        for uid in &laid.unlaid {
            if let Some(task) = task_of(uid) {
                push(task, 0, 0, false, false);
            }
        }
    }
    for uid in not_laid(day, laid, tasks) {
        if let Some(task) = task_of(&uid) {
            push(task, 0, 0, false, false);
        }
    }
    // A bigger task listed beside one of its open steps is counted by its steps; with none of
    // them listed, it stands for them and counts (review 33 R33-3: the departure « avant 18:15 »,
    // its steps not laid that day, was left out of « D'ici »).
    let listed: std::collections::BTreeSet<String> = out.iter().map(|o| o.uid.clone()).collect();
    for fact in &mut out {
        if crate::tasks::steps_of(tasks, &fact.uid).iter().any(|s| s.status.is_open() && listed.contains(&s.uid)) {
            fact.uncounted = true;
        }
    }
    out
}

/// « D'avant » (TODO 15ed): the person's open tasks whose own date asked was
/// before `day`, today, that the day neither lays nor keeps, the oldest date
/// first. They stay on the day's page until they are done, moved to another
/// date or a later start, or put off for the day (`aside`); nothing counts them.
/// A task whose step the day shows is left to the plan, as in `not_laid`; one
/// that waits for an open task is there, as nothing else of the day says it.
/// A child's task someone else takes (`Task::elsewhere`) is not, nor one of a
/// list kept out of the plan (`out_of_plan`, `agendas::out_of_plan`).
pub fn from_before(day: jiff::civil::Date, laid: Option<&crate::dayview::DayView>, tasks: &[crate::tasks::Task], later: &std::collections::BTreeSet<String>, aside: &std::collections::BTreeSet<String>, out_of_plan: &std::collections::BTreeSet<String>) -> Vec<OfDay> {
    let today = day.to_string();
    // Listed with the day already: starting today, or a step laid.
    let wanted = |t: &crate::tasks::Task| !t.resting() && !t.not_yours && !t.elsewhere && !out_of_plan.contains(&t.list_id) && !aside.contains(&t.uid) && t.asked_by().is_some_and(|due| due < day) && t.start.get(..10).is_none_or(|start| start < today.as_str());
    let mut out: Vec<OfDay> = unlaid_where(laid, tasks, wanted)
        .iter()
        .filter_map(|uid| tasks.iter().find(|t| &t.uid == uid))
        .map(|task| OfDay { uid: task.uid.clone(), minutes: task.estimate, put_back: later.contains(&task.uid), uncounted: true, asked_before: task.asked_by(), ..OfDay::default() })
        .collect();
    out.sort_by_key(|of| of.asked_before);
    out
}

/// `from_before` as the page's rows (`Placed`), at no time.
pub fn placed_from_before(day: jiff::civil::Date, laid: Option<&crate::dayview::DayView>, tasks: &[crate::tasks::Task], later: &std::collections::BTreeSet<String>, aside: &std::collections::BTreeSet<String>, out_of_plan: &std::collections::BTreeSet<String>) -> Vec<Placed> {
    from_before(day, laid, tasks, later, aside, out_of_plan).iter().filter_map(|of| tasks.iter().find(|t| t.uid == of.uid).map(|task| placed_task(day, task, of))).collect()
}

/// A task of `day` as a row of the page.
fn placed_task(day: jiff::civil::Date, task: &crate::tasks::Task, of: &OfDay) -> Placed {
    Placed { kind: "task", uri: crate::links::task_uri(&task.uid), key: task.uid.clone(), title: task.named(), start: of.at, end: of.end, all_day: false, done: of.done, by: of.by, dated: of.dated_today, minutes: of.minutes, put_back: of.put_back, fits: of.fits, put_back_said: String::new(), firm: crate::runs::firm(task, day), skips: crate::turns::enough_ends_done(task, 1), worked: false, asked: of.asked_before.map(|d| d.to_string()).unwrap_or_default(), asked_said: String::new() }
}

/// The time budget to an hour of today (tasks-availability §4.6, T8): the
/// latest hour asked today among the open tasks dated today with an hour
/// (`at`), the minutes of those asked by then (`need`), and the room of the
/// day's hours from `now` to that hour less its appointments, meals, naps and
/// what keeps time around them (`room`). None on a day with no task dated
/// today with an hour still to come: the line is said only then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ByHour {
    pub at: i64,
    pub need: u32,
    pub room: u32,
}

/// `ByHour` from today's layout (`laid`) and its tasks' facts (`of_the_day`).
pub fn by_the_hour(laid: &crate::dayview::DayView, facts: &[OfDay], now: i64) -> Option<ByHour> {
    let open: Vec<&OfDay> = facts.iter().filter(|f| !f.done && !f.uncounted && f.dated_today && f.by > now).collect();
    let at = open.iter().map(|f| f.by).max()?;
    let need: u32 = open.iter().filter(|f| f.by <= at).map(|f| f.minutes).sum();
    let busy: Vec<(i64, i64)> = laid.blocks.iter().filter(|b| !matches!(b.kind, "task" | "done" | "gain" | "slack")).map(|b| (b.start, b.end)).collect();
    let hours: Vec<(i64, i64, crate::areas::Area)> = laid.hours.iter().map(|h| (h.start.max(now), h.end.min(at), crate::areas::Area::ALL)).filter(|h| h.1 > h.0).collect();
    // Overlapping hours of several kinds count once.
    let mut merged: Vec<(i64, i64, crate::areas::Area)> = Vec::new();
    let mut sorted = hours;
    sorted.sort_by_key(|h| h.0);
    for h in sorted {
        match merged.last_mut() {
            Some(last) if h.0 <= last.1 => last.1 = last.1.max(h.1),
            _ => merged.push(h),
        }
    }
    let room = crate::plan::less(&merged, &busy).iter().map(|r| (r.1 - r.0) / 60).sum::<i64>();
    Some(ByHour { at, need, room: u32::try_from(room.max(0)).unwrap_or(0) })
}

/// What Sioul places on `day`, one list by time: its appointments
/// (`events`, that day's occurrences as the agenda reads them; not a task's
/// time block, not cancelled) and its tasks (`of_the_day`), whole days first,
/// then what has a time by its start, then the tasks at no time in the day's
/// order. `laid` is today's layout as the plan made it, when `day` is today;
/// `later` the tasks put back for later today. A task the hours did not lay
/// is still on its day (bullet journal choice 7).
pub fn placed(day: jiff::civil::Date, zone: &jiff::tz::TimeZone, laid: Option<&crate::dayview::DayView>, events: &[crate::agenda::Occurrence], tasks: &[crate::tasks::Task], later: &std::collections::BTreeSet<String>) -> Vec<Placed> {
    let on_day = |at: i64| jiff::Timestamp::from_second(at).ok().is_some_and(|t| t.to_zoned(zone.clone()).date() == day);
    let midnight = day.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let mut out: Vec<Placed> = events
        .iter()
        .filter(|e| e.task.is_empty() && !e.cancelled && (on_day(e.start) || (e.start < midnight && e.end > midnight)))
        .map(|e| Placed { kind: "event", uri: crate::links::event_uri(&e.uid), key: e.key.clone(), title: e.summary.clone(), start: e.start, end: e.end, all_day: e.all_day, ..Placed::default() })
        .collect();
    for of in of_the_day(day, zone, laid, tasks, later) {
        let Some(task) = tasks.iter().find(|t| t.uid == of.uid) else { continue };
        out.push(placed_task(day, task, &of));
    }
    // Whole days, then by time, then at no time; the sort keeps the day's order within each.
    out.sort_by_key(|p| match (p.all_day, p.start > 0) {
        (true, _) => (0, 0),
        (false, true) => (1, p.start),
        (false, false) => (2, 0),
    });
    out
}

/// The open tasks due or starting on `day` that the plan's layout of it
/// (`laid`, when there is one) neither lays nor keeps among those it could
/// not fit (`DayView::unlaid`), by UID, in the tasks' order: a task the
/// hours did not lay is still on its day (review 27 R27-6). One list for
/// « La journée » (`placed`) and Today (`DayView::of_the_day`).
///
/// A task one of whose open steps (however deep) the plan lays or keeps is
/// laid already: its next step is what the day shows, one next step (review
/// 28 R28-8). A task that waits for an open task (`DEPENDS-ON`: « Rentrer »
/// after « Sortir ») is not shown while the day shows one it waits for,
/// directly or through others: the plan holds it back on purpose. When the day
/// shows none of them (someone else's, one of a later day), it is listed: nothing else would say it.
pub fn not_laid(day: jiff::civil::Date, laid: Option<&crate::dayview::DayView>, tasks: &[crate::tasks::Task]) -> Vec<String> {
    let today = day.to_string();
    let open: std::collections::BTreeMap<&str, &crate::tasks::Task> = tasks.iter().filter(|t| t.status.is_open()).map(|t| (t.uid.as_str(), t)).collect();
    let of_today = |t: &crate::tasks::Task| t.due.get(..10) == Some(today.as_str()) || t.start.get(..10) == Some(today.as_str());
    let waited = |t: &crate::tasks::Task| t.depends_on().filter_map(|r| open.get(r.uid.as_str()).copied()).collect::<Vec<_>>();
    if !open.values().any(|t| of_today(t) && !waited(t).is_empty()) {
        return unlaid_where(laid, tasks, of_today);
    }
    // What the day shows without this list, or by it as a task that waits for nothing.
    let unshown: std::collections::BTreeSet<String> = unlaid_where(laid, tasks, |_| true).into_iter().collect();
    let shown = |t: &crate::tasks::Task| !unshown.contains(&t.uid) || (of_today(t) && waited(t).is_empty());
    let after_one_shown = |task: &crate::tasks::Task| {
        let (mut front, mut seen) = (waited(task), std::collections::BTreeSet::from([task.uid.as_str()]));
        while let Some(one) = front.pop() {
            if shown(one) {
                return true;
            }
            if seen.insert(one.uid.as_str()) {
                front.extend(waited(one));
            }
        }
        false
    };
    unlaid_where(laid, tasks, |t| of_today(t) && !after_one_shown(t))
}

/// The open tasks `wanted` that the day's layout neither lays nor keeps, nor
/// any of their open steps, in the tasks' order.
fn unlaid_where(laid: Option<&crate::dayview::DayView>, tasks: &[crate::tasks::Task], wanted: impl Fn(&crate::tasks::Task) -> bool) -> Vec<String> {
    let in_plan = |uid: &str| laid.is_some_and(|l| l.unlaid.iter().any(|u| u == uid) || l.blocks.iter().any(|b| (b.kind == "task" || b.kind == "done") && b.key == uid));
    // Each task's open steps, however deep.
    let mut steps: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
    for task in tasks.iter().filter(|t| t.status.is_open()) {
        if let Some(parent) = task.parent() {
            steps.entry(parent).or_default().push(task.uid.as_str());
        }
    }
    let step_laid = |uid: &str| {
        let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        let mut stack: Vec<&str> = steps.get(uid).cloned().unwrap_or_default();
        while let Some(step) = stack.pop() {
            if !seen.insert(step) {
                continue;
            }
            if in_plan(step) {
                return true;
            }
            stack.extend(steps.get(step).cloned().unwrap_or_default());
        }
        false
    };
    let mut out: Vec<String> = Vec::new();
    for task in tasks.iter().filter(|t| t.status.is_open() && wanted(t)) {
        if !in_plan(&task.uid) && !step_laid(&task.uid) && !out.contains(&task.uid) {
            out.push(task.uid.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> jiff::civil::Date {
        jiff::civil::date(2026, 12, 15)
    }

    /// A state folder beside a test's notes folder, never in it: the notes' lock lives there.
    fn state_of(dir: &Path) -> PathBuf {
        let state = dir.with_extension("state");
        std::fs::create_dir_all(&state).unwrap();
        state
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
        let _ = std::fs::remove_dir_all(dir.with_extension("state"));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read_day(&state_of(&dir), &dir, day()), (String::new(), false));
        assert!(written_days(&dir).is_empty(), "a day nobody wrote on: no file");
        std::fs::write(dir.join("2026-12-15.md"), "---\ndate: 2026-12-15\n---\n- ici\n").unwrap();
        std::fs::write(dir.join("2026-12-15 (conflict 2026-12-15 16.05).md"), "---\ndate: 2026-12-15\n---\n- là-bas\n").unwrap();
        std::fs::write(dir.join("2026-12-15.sync-conflict-20261215-160502-ABC.md"), "---\ndate: 2026-12-15\n---\n- ailleurs\n").unwrap();
        std::fs::write(dir.join("2026-12-16 (conflict 2026-12-16 09.00).md"), "- un autre jour\n").unwrap();
        let (text, written) = read_day(&state_of(&dir), &dir, day());
        assert!(written);
        assert_eq!(page_of(&text).lines.len(), 3, "{text}");
        assert!(!dir.join("2026-12-15 (conflict 2026-12-15 16.05).md").exists() && dir.join("2026-12-16 (conflict 2026-12-16 09.00).md").exists());
        assert_eq!(read_day(&state_of(&dir), &dir, day()), (text, false), "read again: nothing written");
        assert_eq!(written_days(&dir), [day()]);
        // Review 28 R28-2: the notes' own lock, in the state folder; no lock file left in the notes.
        assert!(!names_in(&dir).iter().any(|n| n.starts_with('.')), "{:?}", names_in(&dir));
        assert!(is_conflict_copy("2026-12-15 (conflicted copy 2026-12-15 160502).md", day()) && !is_conflict_copy("2026-12-15.md", day()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 28 R28-3: a join read and then refused writes nothing and
    /// removes nothing; written, the page once and the copy it holds taken
    /// out, both in the changes for Undo.
    #[test]
    fn a_join_is_read_first_and_written_only_with_its_edit() {
        let dir = std::env::temp_dir().join(format!("sioul-days-join-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let page = "---\ndate: 2026-12-15\n---\n- ici\n";
        let copy = dir.join("2026-12-15 (conflict, Phone, 2026-12-15 16.05).md");
        std::fs::write(dir.join("2026-12-15.md"), page).unwrap();
        std::fs::write(&copy, "---\ndate: 2026-12-15\n---\n- là-bas\n").unwrap();
        let join = join_of(&dir, day());
        assert_eq!(join.copies.len(), 1);
        // The edit refused: nothing was written by reading the join.
        assert!(edited(&join.text, day(), &Edit::Change { at: 99, was: "nowhere".into(), words: "x".into() }).is_err());
        assert_eq!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap(), page);
        assert!(copy.exists(), "the copy stays while the edit is refused");
        let after = edited(&join.text, day(), &Edit::Add(Line::of("encore").unwrap())).unwrap();
        let changes = write_join(&dir, day(), &join, &after).unwrap();
        assert_eq!(changes.len(), 2, "the page and the copy, for one Undo");
        assert_eq!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap(), after);
        assert!(!copy.exists() && after.contains("là-bas") && after.contains("encore"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The folder: one relative folder of the notes, never out of them; the
    /// one Obsidian's daily notes use, proposed first.
    #[test]
    fn the_days_folder_stays_in_the_notes() {
        assert_eq!(folder_of(""), PathBuf::from(FOLDER));
        assert_eq!(folder_of("../../etc"), PathBuf::from("etc"));
        assert_eq!(folder_of("/Journal/Jours/"), PathBuf::from("Journal").join("Jours"));
        assert_eq!(folder_of("C:\\Users\\Journal"), PathBuf::from("Users").join("Journal"), "a Windows drive never takes the path out (R28-15)");
        assert_eq!(nfc("Journe\u{301}es"), "Journées");
        assert_eq!(path_of(Path::new("/n"), "", day()), PathBuf::from("/n").join(FOLDER).join("2026-12-15.md"));
        let dir = std::env::temp_dir().join(format!("sioul-days-obsidian-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".obsidian")).unwrap();
        assert_eq!(proposed_folder(&dir), FOLDER);
        std::fs::write(dir.join(".obsidian").join("daily-notes.json"), r#"{"folder": "Daily", "format": "YYYY-MM-DD"}"#).unwrap();
        assert_eq!(proposed_folder(&dir), "Daily");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An hour said in a line is read, and taken out of the title with the
    /// little word before it; a line with none is kept whole.
    #[test]
    fn an_hour_said_in_a_line_is_read() {
        assert_eq!(time_in("Dentiste jeudi à 14h"), ("Dentiste jeudi".to_string(), Some((14, 0))));
        assert_eq!(time_in("Dentist Thursday at 9:05"), ("Dentist Thursday".to_string(), Some((9, 5))));
        assert_eq!(time_in("Réunion 14h30, salle B"), ("Réunion salle B".to_string(), Some((14, 30))));
        assert_eq!(time_in("Acheter 3 piles"), ("Acheter 3 piles".to_string(), None));
        assert_eq!(time_in("Voir 25h"), ("Voir 25h".to_string(), None), "no such hour");
        assert_eq!(time_in("ratio 3:2:1"), ("ratio 3:2:1".to_string(), None));
        assert_eq!(time_in("Train 7:5"), ("Train 7:5".to_string(), None), "minutes are two digits after a colon");
    }

    /// What Sioul places on a day: its appointments by their time (not a
    /// task's own, not cancelled), the plan's tasks in its order with those
    /// it could not fit, then the open tasks due or starting that day the
    /// plan did not lay; each once.
    #[test]
    fn a_day_places_its_appointments_then_the_plan_s_tasks_then_the_others() {
        let zone = jiff::tz::TimeZone::UTC;
        let at = |h: i8| day().at(h, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let event = |uid: &str, start: i64, task: &str, cancelled: bool| crate::agenda::Occurrence { key: format!("/c/{uid}.ics"), uid: uid.into(), summary: uid.into(), start, end: start + 3600, task: task.into(), cancelled, ..crate::agenda::Occurrence::default() };
        let events = [event("late", at(16), "", false), event("early", at(9), "", false), event("own", at(10), "t-own", false), event("off", at(11), "", true), event("other-day", at(9) + 86_400, "", false)];
        let task = |uid: &str, due: &str, open: bool| crate::tasks::Task { uid: uid.into(), title: uid.into(), due: due.into(), status: if open { crate::tasks::Status::NeedsAction } else { crate::tasks::Status::Completed }, ..crate::tasks::Task::default() };
        let tasks = [task("laid", "", true), task("unfit", "", true), task("due", "2026-12-15", true), task("done-today", "", false), task("due-closed", "2026-12-15", false), task("later", "2026-12-16", true)];
        let block = |kind: &'static str, key: &str| crate::dayview::Block { kind, key: key.into(), ..crate::dayview::Block::default() };
        let laid = crate::dayview::DayView { blocks: vec![block("meal", "lunch"), block("done", "done-today"), block("task", "laid"), block("task", "laid"), block("event", "/c/early.ics")], unlaid: vec!["unfit".into(), "laid".into()], ..crate::dayview::DayView::default() };
        let keys = |placed: &[Placed]| placed.iter().map(|p| (p.kind, p.key.clone(), p.done)).collect::<Vec<_>>();
        let none = std::collections::BTreeSet::new();
        let today = placed(day(), &zone, Some(&laid), &events, &tasks, &none);
        assert_eq!(keys(&today), [("event", "/c/early.ics".to_string(), false), ("event", "/c/late.ics".to_string(), false), ("task", "done-today".to_string(), true), ("task", "laid".to_string(), false), ("task", "unfit".to_string(), false), ("task", "due".to_string(), false)]);
        assert_eq!(today[0].uri, "sioul:event/early");
        let other = placed(day(), &zone, None, &events, &tasks, &none);
        assert_eq!(keys(&other), [("event", "/c/early.ics".to_string(), false), ("event", "/c/late.ics".to_string(), false), ("task", "due".to_string(), false)], "another day: what is due on it");
    }

    /// Tasks-availability T2: each task of the day carries its facts. A task laid
    /// in two parts is one row from its first start to its last end; one the
    /// hours do not hold has no time and does not fit; a step takes its bigger
    /// task's date and hour; a task put back says so; the list by time puts an
    /// appointment between two tasks and the task at no time last.
    #[test]
    fn the_day_s_tasks_carry_their_facts() {
        let zone = jiff::tz::TimeZone::UTC;
        let at = |h: i8| day().at(h, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let task = |uid: &str, due: &str| crate::tasks::Task { uid: uid.into(), title: uid.into(), due: due.into(), estimate: 20, ..crate::tasks::Task::default() };
        let step = crate::tasks::Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "leave".into(), ..Default::default() }], ..task("bags", "") };
        let tasks = [task("shop", "2026-12-15T19:00"), task("call", ""), task("leave", "2026-12-15T18:15"), step, task("unfit", "2026-12-15")];
        let block = |key: &str, from: i64, to: i64| crate::dayview::Block { kind: "task", key: key.into(), start: from, end: to, ..crate::dayview::Block::default() };
        let laid = crate::dayview::DayView { blocks: vec![block("call", at(9), at(10)), block("shop", at(14), at(14) + 900), block("shop", at(15), at(15) + 900), block("bags", at(17), at(17) + 1200)], unlaid: vec!["unfit".into()], ..crate::dayview::DayView::default() };
        let later: std::collections::BTreeSet<String> = ["shop".to_string()].into();
        let facts = of_the_day(day(), &zone, Some(&laid), &tasks, &later);
        let of = |uid: &str| facts.iter().find(|f| f.uid == uid).cloned().unwrap();
        let shop = of("shop");
        assert_eq!((shop.at, shop.end, shop.minutes, shop.by, shop.dated_today, shop.fits, shop.put_back), (at(14), at(15) + 900, 30, at(19), true, true, true), "{shop:?}");
        assert_eq!((of("call").dated_today, of("call").by, of("call").minutes), (false, 0, 60));
        assert_eq!((of("bags").dated_today, of("bags").by), (true, at(18) + 900), "the step takes its bigger task's date and hour");
        let unfit = of("unfit");
        assert_eq!((unfit.at, unfit.fits, unfit.dated_today, unfit.minutes), (0, false, true, 20));
        assert_eq!(facts.iter().filter(|f| f.uid == "shop").count(), 1, "one row a task");
        // One list by time: an appointment between two tasks, the task at no time last.
        let events = [crate::agenda::Occurrence { key: "/c/doctor.ics".into(), uid: "doctor".into(), summary: "doctor".into(), start: at(11), end: at(12), ..crate::agenda::Occurrence::default() }];
        let placed = placed(day(), &zone, Some(&laid), &events, &tasks, &later);
        let keys: Vec<&str> = placed.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["call", "/c/doctor.ics", "shop", "bags", "unfit"], "{placed:?}");
        assert!(placed[2].dated && placed[2].put_back && placed[2].by == at(19) && !placed[4].fits);
        // What « D'ici … » leaves out (review 32 R32-8): the bigger task beside its open step, an
        // optional task, a task assigned to others alone; the step and an ordinary task count.
        let joy = crate::tasks::Task { categories: vec!["joy".into()], ..task("joy", "2026-12-15T19:00") };
        let theirs = crate::tasks::Task { not_yours: true, ..task("theirs", "2026-12-15T19:00") };
        let all = [&tasks[..], &[joy, theirs]].concat();
        let facts = of_the_day(day(), &zone, Some(&laid), &all, &later);
        let uncounted = |uid: &str| facts.iter().find(|f| f.uid == uid).map(|f| f.uncounted);
        assert_ne!(uncounted("leave"), Some(false), "the bigger task, when listed, beside its step: {facts:?}");
        assert_eq!((uncounted("bags"), uncounted("shop"), uncounted("joy"), uncounted("theirs")), (Some(false), Some(false), Some(true), Some(true)), "{facts:?}");
        // Review 33 R33-3: none of its steps listed, the bigger task stands for them and counts;
        // listed beside its open step, it does not.
        let alone = crate::dayview::DayView { blocks: vec![block("call", at(9), at(10))], ..crate::dayview::DayView::default() };
        let facts = of_the_day(day(), &zone, Some(&alone), &all, &later);
        assert_eq!(facts.iter().find(|f| f.uid == "leave").map(|f| f.uncounted), Some(false), "the departure listed alone counts: {facts:?}");
        assert!(facts.iter().all(|f| f.uid != "bags"), "its step not listed: {facts:?}");
        let both = crate::dayview::DayView { blocks: vec![block("leave", at(16), at(16) + 600), block("bags", at(17), at(17) + 1200)], ..crate::dayview::DayView::default() };
        let facts = of_the_day(day(), &zone, Some(&both), &all, &later);
        let uncounted = |uid: &str| facts.iter().find(|f| f.uid == uid).map(|f| f.uncounted);
        assert_eq!((uncounted("leave"), uncounted("bags")), (Some(true), Some(false)), "the step counts, its bigger task not twice: {facts:?}");
    }

    /// Tasks-availability T8 (§4.6): « D'ici 18:15 : environ 1 h 35 d'étapes, 2 h 40 de place. »
    /// The latest hour asked today, the minutes of the tasks asked by then, the hours' room to
    /// it less an appointment and a meal; nothing on a day with no task dated with an hour.
    #[test]
    fn the_time_budget_until_an_hour_of_today() {
        let zone = jiff::tz::TimeZone::UTC;
        let at = |h: i8, m: i8| day().at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let stretch = |from: i64, to: i64| crate::dayview::Stretch { start: from, end: to, kind: "admin".into() };
        let block = |kind: &'static str, from: i64, to: i64| crate::dayview::Block { kind, start: from, end: to, ..crate::dayview::Block::default() };
        let laid = crate::dayview::DayView { hours: vec![stretch(at(9, 0), at(19, 0)), stretch(at(14, 0), at(17, 0))], blocks: vec![block("event", at(15, 0), at(16, 0)), block("meal", at(12, 0), at(13, 0)), block("task", at(10, 0), at(11, 0))], ..crate::dayview::DayView::default() };
        let fact = |uid: &str, by: i64, minutes: u32| OfDay { uid: uid.into(), by, dated_today: true, minutes, ..OfDay::default() };
        let facts = [fact("pack", at(18, 15), 60), fact("water", at(18, 15), 35), fact("early", at(11, 0), 20), OfDay { done: true, ..fact("done", at(18, 15), 30) }, OfDay { dated_today: false, ..fact("other", 0, 45) }];
        let line = by_the_hour(&laid, &facts, at(14, 0)).unwrap();
        assert_eq!(line, ByHour { at: at(18, 15), need: 95, room: 255 - 60 }, "from 14:00 to 18:15 less the appointment");
        // An optional task, another's, a bigger task beside its steps: not counted (review 32 R32-8).
        let more = [&facts[..], &[OfDay { uncounted: true, ..fact("joy", at(18, 15), 40) }]].concat();
        assert_eq!(by_the_hour(&laid, &more, at(14, 0)).unwrap().need, 95, "the optional one left out");
        let morning = by_the_hour(&laid, &facts, at(9, 0)).unwrap();
        assert_eq!((morning.need, morning.room), (115, 555 - 60 - 60), "the early one too; the meal and the appointment out");
        assert_eq!(by_the_hour(&laid, &facts[4..], at(9, 0)), None, "no task dated today with an hour: no line");
    }

    /// A conflict copy holding more than list lines (review 27 R27-1): a
    /// paragraph, a heading, an indented item, a front matter property and a
    /// line of 1,200 characters are all joined into the page, as written, and
    /// only then the copy goes.
    #[test]
    fn a_copy_s_whole_content_is_joined_before_it_goes() {
        let dir = std::env::temp_dir().join(format!("sioul-days-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let long = format!("- {}", "mot ".repeat(300).trim_end());
        std::fs::write(dir.join("2026-12-15.md"), "---\ndate: 2026-12-15\n---\n- ici\n").unwrap();
        let copy = format!("---\ndate: 2026-12-15\ntags: [journal]\n---\n- ici\n  - un détail\n\tencore un\n\n## Le soir\n\nDeux phrases d'un paragraphe.\nSa suite.\n{long}\n");
        std::fs::write(dir.join("2026-12-15 (conflict 2026-12-15 16.05).md"), &copy).unwrap();
        let (text, written) = read_day(&state_of(&dir), &dir, day());
        assert!(written);
        for held in ["tags: [journal]", "  - un détail", "\tencore un", "## Le soir", "Deux phrases d'un paragraphe.", "Sa suite.", long.as_str()] {
            assert!(text.lines().any(|l| l == held), "{held:?} kept in {text}");
        }
        assert!(text.starts_with("---\ndate: 2026-12-15\ntags: [journal]\n---\n"), "the property in the front matter: {text}");
        assert!(holds_all(&text, &copy));
        assert!(!dir.join("2026-12-15 (conflict 2026-12-15 16.05).md").exists(), "everything it held is in the page: it goes");
        assert_eq!(joined(&text, &copy), text, "joined again: nothing more");
        assert!(!holds_all("---\n---\n- ici\n", "- ici\nAutre chose\n"), "a line missing: the copy stays");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 28 R28-13: a byte order mark before the front matter, a `---`
    /// break in the body, a line's two trailing spaces (a line break), and a
    /// property changed on both sides (one key: two lists joined, else the
    /// other value as a comment under the page's); the copy goes only once
    /// the page holds all of it.
    #[test]
    fn a_copy_s_breaks_spaces_mark_and_properties_are_kept() {
        let page = "\u{feff}---\ndate: 2026-12-15\ntags: [a]\nmood: calme\n---\n- ici\n";
        let copy = "\u{feff}---\ndate: 2026-12-15\ntags: [a, b]\nmood: fatigué\n---\n- ici\n\n---\n\nLa fin  \nde la ligne\n";
        let together = joined(page, copy);
        let lines: Vec<&str> = together.lines().collect();
        assert_eq!(lines[0], "---", "the mark no part of the front matter: {together:?}");
        assert_eq!(lines.iter().filter(|l| l.starts_with("tags:")).count(), 1, "one key: {together}");
        assert!(lines.contains(&"tags: [a, b]") && lines.contains(&"mood: calme") && lines.contains(&"mood (copie): fatigué"), "{together}");
        assert!(lines.iter().skip(6).any(|l| *l == "---"), "the break kept in the body: {together}");
        assert!(lines.contains(&"La fin  "), "its two trailing spaces kept: {together:?}");
        assert!(holds_all(&together, copy), "{together}");
        assert!(!holds_all(page, copy));
        assert_eq!(joined(&together, copy), together, "joined again: nothing more");
    }

    /// Review 29 R29-10: a block list gaining an item on the other side gets
    /// it under its own key, the YAML still valid; a value changed on both
    /// sides survives a round trip through a YAML reader that drops comments
    /// (as Obsidian's Properties rewrite the front matter), under its own key.
    #[test]
    fn a_copy_s_front_matter_stays_valid_yaml_through_obsidian() {
        let page = "---\ntags:\n  - travail\ndate: 2026-12-15\nmood: calme\n---\n- ici\n";
        let copy = "---\ntags:\n  - travail\n  - santé\ndate: 2026-12-15\nmood: fatigué\nnew: oui\n---\n- ici\n";
        let together = joined(page, copy);
        let front: Vec<&str> = together.lines().skip(1).take_while(|l| *l != "---").collect();
        let docs = yaml_rust2::YamlLoader::load_from_str(&front.join("\n")).expect("valid YAML");
        let map = &docs[0];
        assert_eq!(map["tags"].as_vec().map(|v| v.iter().filter_map(|i| i.as_str()).collect::<Vec<_>>()), Some(vec!["travail", "santé"]), "{together}");
        assert_eq!((map["date"].as_str(), map["mood"].as_str(), map["mood (copie)"].as_str(), map["new"].as_str()), (Some("2026-12-15"), Some("calme"), Some("fatigué"), Some("oui")), "{together}");
        // Obsidian rewrites the front matter, comments gone: every value of the copy still there.
        let rewritten: String = together.lines().filter(|l| !l.trim_start().starts_with('#')).map(|l| format!("{l}\n")).collect();
        assert!(holds_all(&rewritten, copy), "{rewritten}");
        assert_eq!(joined(&together, copy), together, "joined again: nothing more");
    }

    /// Review 28 R28-1: Sioul's own plain-files sync names a copy by its
    /// device (`sioul_sync::plain::conflict_name`, « Phone 2 » when the name
    /// was taken); Dropbox and Nextcloud's older names are copies too; a note
    /// named alike is not.
    #[test]
    fn the_plain_sync_s_dropbox_s_and_nextcloud_s_older_copies_are_copies() {
        for copy in ["2026-12-15 (conflict, Pixel 7, 2026-12-15 16.05).md", "2026-12-15 (conflict, Phone 2, 2026-12-15 16.05).md", "2026-12-15 (conflict, this device, 2026-12-15 16.05).md", "2026-12-15 (Sam's conflicted copy 2026-12-15).md", "2026-12-15 (Sam’s conflicted copy 2026-12-15) (1).md", "2026-12-15_conflict-20261215-160502.md"] {
            assert!(is_conflict_copy(copy, day()), "{copy}");
        }
        // Review 29 R29-20: a device's name with an accent, handed back decomposed (NFD).
        assert!(is_conflict_copy("2026-12-15 (conflict, Te\u{301}le\u{301}phone, 2026-12-15 16.05).md", day()), "NFD device name");
        for note in ["2026-12-15 (conflict, avec la banque).md", "2026-12-15 (conflict, Phone, hier).md", "2026-12-15 (Sam conflicted copy 2026-12-15).md", "2026-12-15 (Sam's conflicted copy).md", "2026-12-15_conflict-notes.md", "2026-12-15 (conflict, (x), 2026-12-15 16.05).md"] {
            assert!(!is_conflict_copy(note, day()), "{note}");
        }
    }

    /// A note the person named like a copy is never taken for one: only the
    /// sharing's, Nextcloud's and Syncthing's names are.
    #[test]
    fn a_note_named_like_a_copy_is_never_touched() {
        for copy in ["2026-12-15 (conflict 2026-12-15 16.05).md", "2026-12-15 (conflict 2026-12-15 16.05) 2.md", "2026-12-15 (conflicted copy 2026-12-15 160502).md", "2026-12-15.sync-conflict-20261215-160502-ABCDEFG.md"] {
            assert!(is_conflict_copy(copy, day()), "{copy}");
        }
        for note in ["2026-12-15 (conflicts avec la banque).md", "2026-12-15 (conflict).md", "2026-12-15 (conflict 2026-12-15 16.05) suite.md", "2026-12-15 (conflicted copy) (2).md", "2026-12-15.sync-conflict-notes.md", "2026-12-15.md", "2026-12-16 (conflict 2026-12-16 09.00).md"] {
            assert!(!is_conflict_copy(note, day()), "{note}");
        }
        let dir = std::env::temp_dir().join(format!("sioul-days-alike-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("2026-12-15.md"), "---\ndate: 2026-12-15\n---\n- ici\n").unwrap();
        std::fs::write(dir.join("2026-12-15 (conflicts avec la banque).md"), "- appeler la banque\n").unwrap();
        assert_eq!(read_day(&state_of(&dir), &dir, day()), ("---\ndate: 2026-12-15\n---\n- ici\n".to_string(), false));
        assert!(dir.join("2026-12-15 (conflicts avec la banque).md").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A task of today that waits is left out while the day shows what it waits for, directly or
    /// through another; when the day shows none of it (someone else's task, one of tomorrow, two that
    /// wait for each other), it is listed, at no hour.
    #[test]
    fn a_task_of_today_that_waits_is_on_the_page_once() {
        use crate::tasks::{Relation, Task};
        let after = |uid: &str| vec![Relation { kind: "DEPENDS-ON".into(), uid: uid.into(), ..Default::default() }];
        let task = |uid: &str, due: &str| Task { uid: uid.into(), due: due.into(), ..Task::default() };
        let tasks = [
            Task { not_yours: true, ..task("figures", "") },
            Task { relations: after("figures"), ..task("send", "2026-12-15") },
            Task { relations: after("send"), ..task("file", "2026-12-15") },
            task("tomorrow", "2026-12-16"),
            Task { relations: after("tomorrow"), ..task("early", "2026-12-15") },
            task("out", ""),
            Task { relations: after("out"), ..task("back", "2026-12-15") },
            Task { relations: after("back"), ..task("rest", "2026-12-15") },
            Task { relations: after("loop-b"), ..task("loop-a", "2026-12-15") },
            Task { relations: after("loop-a"), ..task("loop-b", "2026-12-15") },
        ];
        let laid = crate::dayview::DayView { blocks: vec![crate::dayview::Block { kind: "task", key: "out".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(not_laid(day(), Some(&laid), &tasks), ["send", "file", "early", "loop-a", "loop-b"]);
        let facts = of_the_day(day(), &jiff::tz::TimeZone::UTC, Some(&laid), &tasks, &Default::default());
        assert!(facts.iter().any(|f| f.uid == "send" && f.at == 0 && f.dated_today), "{facts:?}");
        // A day to come, nothing laid: the one that waits is left to the one it waits for.
        let pair = [task("out", "2026-12-15"), Task { relations: after("out"), ..task("back", "2026-12-15") }];
        assert_eq!(not_laid(day(), None, &pair), ["out"]);
    }

    /// TODO 15ed: what was asked before today and is still open stays on today's page, the oldest
    /// first; not once done, moved to a later start, put off for the day, given an hour by the day
    /// (its row then says the date), at rest, nor someone else's, a child's task another takes and a
    /// list kept out of the plan with them; one that waits for an open task is. Another day has none of it.
    #[test]
    fn what_was_asked_before_today_stays_on_the_page() {
        use crate::tasks::{Status, Task};
        let task = |uid: &str, due: &str| Task { uid: uid.into(), title: uid.into(), due: due.into(), estimate: 20, ..Task::default() };
        let tasks = [
            task("form", "2026-12-14"),
            task("older", "2026-12-01"),
            Task { status: Status::Completed, ..task("done", "2026-12-10") },
            Task { start: "2026-12-18".into(), ..task("moved", "2026-12-10") },
            task("aside", "2026-12-10"),
            task("laid", "2026-12-12"),
            Task { not_yours: true, ..task("theirs", "2026-12-12") },
            Task { elsewhere: true, ..task("school", "2026-12-12") },
            Task { list_id: "local/github".into(), ..task("kept out", "2026-12-12") },
            Task { relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: "form".into(), ..Default::default() }], ..task("waiting", "2026-12-13") },
            task("today", "2026-12-15"),
            task("ahead", "2026-12-20"),
            task("undated", ""),
        ];
        let laid = crate::dayview::DayView { blocks: vec![crate::dayview::Block { kind: "task", key: "laid".into(), start: 100, end: 700, ..crate::dayview::Block::default() }], ..crate::dayview::DayView::default() };
        let (none, aside) = (std::collections::BTreeSet::new(), ["aside".to_string()].into());
        let rows = placed_from_before(day(), Some(&laid), &tasks, &none, &aside, &["local/github".to_string()].into());
        assert_eq!(rows.iter().map(|r| (r.key.as_str(), r.asked.as_str(), r.start)).collect::<Vec<_>>(), [("older", "2026-12-01", 0), ("waiting", "2026-12-13", 0), ("form", "2026-12-14", 0)]);
        let zone = jiff::tz::TimeZone::UTC;
        let placed_today = placed(day(), &zone, Some(&laid), &[], &tasks, &none);
        assert_eq!(placed_today.iter().map(|r| (r.key.as_str(), r.asked.as_str())).collect::<Vec<_>>(), [("laid", "2026-12-12"), ("today", "")], "the one given an hour keeps it, its date said");
        assert!(placed(jiff::civil::date(2026, 12, 20), &zone, None, &[], &tasks, &none).iter().all(|r| r.asked.is_empty()), "another day says none");
        // A step follows its bigger task's date; a task done has none.
        let step = Task { uid: "step".into(), relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "form".into(), ..Default::default() }], ..Task::default() };
        let with_step = [tasks[0].clone(), tasks[2].clone(), step];
        let of = |uid: &str| asked_before(with_step.iter().find(|t| t.uid == uid).unwrap(), &with_step, day()).map(|d| d.to_string());
        assert_eq!((of("step").as_deref(), of("done")), (Some("2026-12-14"), None));
    }

    /// The copies joined under the page's lock say what changed: the page as
    /// it was, and each copy taken out, for one Undo (review 27 R27-2).
    #[test]
    fn joining_a_copy_says_what_it_changed() {
        let dir = std::env::temp_dir().join(format!("sioul-days-said-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let page = "---\ndate: 2026-12-15\n---\n- ici\n";
        std::fs::write(dir.join("2026-12-15.md"), page).unwrap();
        std::fs::write(dir.join("2026-12-15.sync-conflict-20261215-160502-ABCDEFG.md"), "- là-bas\n").unwrap();
        let (text, changes) = join_copies(&dir, day());
        assert_eq!(changes.len(), 2);
        assert_eq!((changes[0].before.as_deref(), changes[0].after.as_deref()), (Some(page), Some(text.as_str())));
        assert_eq!((changes[1].before.as_deref(), changes[1].after.as_deref()), (Some("- là-bas\n"), None));
        assert!(crate::agentwrites::Said { at: 0, line: String::new(), files: changes }.put_back());
        assert_eq!(std::fs::read_to_string(dir.join("2026-12-15.md")).unwrap(), page);
        assert!(dir.join("2026-12-15.sync-conflict-20261215-160502-ABCDEFG.md").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
