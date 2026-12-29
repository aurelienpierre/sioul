// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A page is for doing, the manual is for reading (docs/manual.md;
//! docs/qt-quick.md, rule 13): no QML file prints a message of the catalogs
//! longer than `ENGLISH` characters in English or `FRENCH` in French. A long
//! one goes to a « ? » (`ManualButton.qml`'s `notes: [{ text: … }]`), and the
//! page keeps a label or a short sentence (`<id>-short`). What still names one
//! is listed with its reason in tests/long-texts-allowed.txt, with how many
//! times its file does: a count that differs fails, and so does an entry that
//! matches nothing: the list only shrinks.
//!
//! What a setting says is not here: `Theme.qml`'s `settingHint` prints its
//! sentence when it is short, or its one line (`Setting::line`), whatever the
//! catalogs hold.

use std::collections::BTreeMap;
use std::path::Path;

const ENGLISH: usize = 220;
const FRENCH: usize = 280;

/// Every message of a catalog by its id, its lines joined, a plural's forms
/// counted as its longest one.
fn lengths(language: &str) -> BTreeMap<String, usize> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../sioul-core/locales/{language}/sioul.ftl"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    // The message being read, what it holds outside a plural's forms, and its longest form.
    let (mut id, mut plain, mut form) = (String::new(), 0, 0);
    for line in text.lines().chain(["end = "]) {
        let starts = line.starts_with(|c: char| c.is_ascii_lowercase());
        if starts || line.starts_with('#') {
            if !id.is_empty() {
                out.insert(std::mem::take(&mut id), plain + form);
            }
            (plain, form) = (0, 0);
        }
        if let (true, Some((name, words))) = (starts, line.split_once(" =")) {
            id = name.to_string();
            plain = words.trim().chars().count();
        } else if line.starts_with(' ') {
            let words = line.trim();
            match words.trim_start_matches('*').strip_prefix('[').and_then(|rest| rest.split_once(']')) {
                Some((_, words)) => form = form.max(words.trim().chars().count()),
                None => plain += words.chars().count(),
            }
        }
    }
    out
}

/// The messages a line of QML asks of the catalogs (`sioul.text("…")` and its like).
fn asked(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for call in [".text(\"", ".textWith(\"", ".textArgs(\"", ".textCounted(\""] {
        for rest in line.split(call).skip(1) {
            out.extend(rest.split('"').next());
        }
    }
    out
}

#[test]
fn a_page_prints_no_long_text() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (english, french) = (lengths("en"), lengths("fr"));
    assert!(english.len() > 5_000 && french.len() > 5_000, "{} and {} messages read", english.len(), french.len());
    let mut found: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut read = 0;
    for folder in ["qml", "qml/android", "qml/style", "qml-desktop"] {
        for entry in std::fs::read_dir(here.join(folder)).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "qml") {
                continue;
            }
            read += 1;
            let file = format!("{folder}/{}", entry.file_name().to_string_lossy());
            for line in std::fs::read_to_string(&path).unwrap().lines().map(str::trim) {
                // A comment; a « ? »'s notes, which the sheet shows when asked.
                if line.starts_with("//") || line.contains("{ text: ") || line.contains("{ title: ") {
                    continue;
                }
                for id in asked(line) {
                    if english.get(id).is_some_and(|n| *n > ENGLISH) || french.get(id).is_some_and(|n| *n > FRENCH) {
                        *found.entry((file.clone(), id.to_string())).or_default() += 1;
                    }
                }
            }
        }
    }
    assert!(read > 150, "{read} files read");
    let mut allowed: BTreeMap<(String, String), usize> = BTreeMap::new();
    for line in std::fs::read_to_string(here.join("tests/long-texts-allowed.txt")).unwrap().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let fields: Vec<&str> = line.splitn(4, " | ").map(str::trim).collect();
        assert!(fields.len() == 4 && !fields[3].is_empty(), "tests/long-texts-allowed.txt: an entry without its four fields or its reason: {line}");
        allowed.insert((fields[0].to_string(), fields[1].to_string()), fields[2].parse().unwrap_or_else(|_| panic!("“{}” is no count: {line}", fields[2])));
    }
    let more: Vec<String> = found.iter().filter(|(key, n)| allowed.get(*key) != Some(n)).map(|((file, id), n)| format!("{file} prints {id} {n} times")).collect();
    assert!(more.is_empty(), "a long text in the window: give the page a short one and this one to its « ? » (docs/manual.md):\n{}", more.join("\n"));
    let gone: Vec<String> = allowed.keys().filter(|key| !found.contains_key(*key)).map(|(file, id)| format!("{file}: {id}")).collect();
    assert!(gone.is_empty(), "tests/long-texts-allowed.txt names what is no longer there: remove it:\n{}", gone.join("\n"));
}

/// A message's length: its own words, or its longest plural form.
#[test]
fn a_message_is_as_long_as_its_longest_form() {
    let english = lengths("en");
    assert_eq!(english.get("ui-porch"), Some(&"Porch".len()));
    assert!(english.get("letters-link-add-ask").is_some_and(|n| *n < ENGLISH), "a plural counts one of its forms");
}
