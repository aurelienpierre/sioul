// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every dialog stands on one frame (card-unity step 15, 28 December 2026;
//! docs/qt-quick.md, rules 15 and 16): its title in `DialogHead.qml` and its
//! buttons in `DialogFoot.qml`, which orders them alike on every system and
//! never closes the dialog by itself. This guard checks those two and nothing
//! else: a `SafeDialog` (or a plain `Dialog`) written in any QML file has
//! `footer: DialogFoot` among its own properties, and one that sets its
//! `title` shows it through `header: DialogHead`; a dialog kept otherwise is
//! named in tests/dialogs-unframed.txt with its reason. An entry that names a
//! dialog on the frame, or none at all, fails too: the list only shrinks. The
//! body (that it scrolls, that nothing passes a dialog's edges) is measured by
//! tests/qml/tst_formwidths.qml, in both languages at a phone's and a
//! computer's width.

use std::path::Path;

/// One dialog found in a file: its id (or "-"), whether it has the frame's foot and head, and a title.
struct Found {
    file: String,
    id: String,
    foot: bool,
    head: bool,
    title: bool,
}

/// The braces of one line that count, strings and comments left out; `inside` carries a string or a
/// block comment over to the next line.
fn braces(line: &str, inside: &mut Option<char>) -> i32 {
    let chars: Vec<char> = line.chars().collect();
    let mut depth = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match *inside {
            Some('*') => {
                if c == '*' && chars.get(i + 1) == Some(&'/') {
                    *inside = None;
                    i += 1;
                }
            }
            Some(quote) => {
                if c == '\\' {
                    i += 1;
                } else if c == quote {
                    *inside = None;
                }
            }
            None => match c {
                '/' if chars.get(i + 1) == Some(&'/') => break,
                '/' if chars.get(i + 1) == Some(&'*') => {
                    *inside = Some('*');
                    i += 1;
                }
                '"' | '\'' | '`' => *inside = Some(c),
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            },
        }
        i += 1;
    }
    // A string never runs past its line in QML but a template's; a quote left open is a stray one.
    if matches!(*inside, Some('"' | '\'')) {
        *inside = None;
    }
    depth
}

/// Whether a line, trimmed, opens a dialog: `SafeDialog {`, `Dialog {`, `name: SafeDialog {`,
/// `component Name: SafeDialog {`, a comment after it or not.
fn opens_dialog(line: &str) -> bool {
    // A comment after the brace (`SafeDialog { // …`) is no part of what the line opens (review 96 R96-9).
    let line = line.split_once("//").map_or(line, |(code, _)| code).trim_end();
    let Some(rest) = line.strip_suffix('{') else {
        return false;
    };
    let kind = rest.trim().rsplit(':').next().unwrap_or("").trim();
    let before = rest.trim().rsplit_once(':').map_or("", |(b, _)| b.trim());
    matches!(kind, "SafeDialog" | "Dialog") && (before.is_empty() || before.chars().all(|c| c.is_alphanumeric() || c == '_' || c == ' '))
}

/// Every dialog a file writes, with what its own top level holds.
fn dialogs(file: &str, text: &str) -> Vec<Found> {
    let lines: Vec<&str> = text.lines().collect();
    // The depth before each line.
    let mut depth_at = Vec::with_capacity(lines.len() + 1);
    let mut depth = 0;
    let mut inside = None;
    for line in &lines {
        depth_at.push(depth);
        depth += braces(line, &mut inside);
    }
    depth_at.push(depth);
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !opens_dialog(line.trim()) {
            continue;
        }
        let own = depth_at[i] + 1;
        let mut found = Found { file: file.to_string(), id: "-".to_string(), foot: false, head: false, title: false };
        for (j, l) in lines.iter().enumerate().skip(i + 1) {
            if depth_at[j] < own {
                break;
            }
            if depth_at[j] != own {
                continue;
            }
            let l = l.trim();
            if let Some(id) = l.strip_prefix("id:") {
                if found.id == "-" {
                    found.id = id.trim().to_string();
                }
            }
            found.foot |= l.starts_with("footer: DialogFoot");
            found.head |= l.starts_with("header: DialogHead");
            found.title |= l.starts_with("title:");
        }
        out.push(found);
    }
    out
}

#[test]
fn every_dialog_stands_on_the_one_frame() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listed: Vec<(String, String)> = std::fs::read_to_string(crate_dir.join("tests/dialogs-unframed.txt"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| {
            let fields: Vec<&str> = l.splitn(3, " | ").map(str::trim).collect();
            assert!(fields.len() == 3 && !fields[2].is_empty(), "tests/dialogs-unframed.txt: an entry without its file, its id or its reason: {l}");
            (fields[0].to_string(), fields[1].to_string())
        })
        .collect();

    let mut found = Vec::new();
    for folder in ["qml", "qml/android"] {
        let dir = crate_dir.join(folder);
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".qml")).collect();
        names.sort();
        for name in names {
            // The safe area's own base is no dialog of its own.
            if folder == "qml" && name == "SafeDialog.qml" {
                continue;
            }
            let text = std::fs::read_to_string(dir.join(&name)).unwrap();
            let file = if folder == "qml" { name } else { format!("android/{name}") };
            found.extend(dialogs(&file, &text));
        }
    }
    assert!(found.len() >= 60, "{} dialogs found", found.len());

    let framed = |d: &Found| d.foot && (d.head || !d.title);
    let wrong: Vec<String> = found
        .iter()
        .filter(|d| !framed(d) && !listed.iter().any(|(f, id)| *f == d.file && *id == d.id))
        .map(|d| format!("{} | {}{}{}", d.file, d.id, if d.foot { "" } else { ": no DialogFoot" }, if d.title && !d.head { ": a title without DialogHead" } else { "" }))
        .collect();
    let stale: Vec<String> = listed
        .iter()
        .filter(|(f, id)| !found.iter().any(|d| !framed(d) && d.file == *f && d.id == *id))
        .map(|(f, id)| format!("{f} | {id}"))
        .collect();
    assert!(wrong.is_empty(), "dialogs off the one frame (DialogHead, a scrolling body, DialogFoot), neither moved nor named in tests/dialogs-unframed.txt: {wrong:#?}");
    assert!(stale.is_empty(), "tests/dialogs-unframed.txt names dialogs on the frame now, or none at all: take them out: {stale:#?}");
}

#[cfg(test)]
mod reading {
    use super::*;

    #[test]
    fn a_dialog_s_own_lines_are_told_from_those_of_what_it_holds() {
        let text = "SafeDialog {\n    id: outer\n    title: \"a { b\" // }\n    contentItem: Item {\n        footer: DialogFoot {}\n    }\n    SafeDialog {\n        id: inner\n        footer: DialogFoot {\n        }\n    }\n}\n";
        let found = dialogs("X.qml", text);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].id.as_str(), found[0].foot, found[0].title), ("outer", false, true));
        assert_eq!((found[1].id.as_str(), found[1].foot, found[1].title), ("inner", true, false));
    }

    #[test]
    fn what_opens_a_dialog() {
        assert!(opens_dialog("SafeDialog {"));
        assert!(opens_dialog("Dialog {"));
        assert!(opens_dialog("component StoreCardFrame: SafeDialog {"));
        assert!(opens_dialog("x: SafeDialog {"));
        assert!(opens_dialog("SafeDialog { // a question"));
        assert!(!opens_dialog("ConfirmDialog {"));
        assert!(!opens_dialog("FileDialog {"));
        assert!(!opens_dialog("footer: DialogFoot {"));
    }
}
