// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every object's card takes its geometry from one place (card-unity, 24
//! December 2026): the frame (CardFrame.qml) and the theme's names
//! (`cardPadding`, `cardBar`, `cardBarInset`, `cardTitleGap`, `cardHeadGap`,
//! `pillGap`, `cardFoot`). A card's file, any file whose root is `CardFrame`
//! and those named in tests/cards.txt while they move onto it, sets no side
//! margin or padding, nor a top or bottom one (review 38 R38-6), by a number
//! of its own, no title's size by hand, and has
//! no `Panel` for its root. No file but the frame makes a bar, a title or a
//! links' bar of its own (`CardBar {`, `CardTitle {`, `ThingActions {`), a
//! detail's heading of its own (`component DetailHead`) or a domain's pill of
//! its own (`iconName: "sioul-areas"`), and the note and the contact are no
//! boxed `Panel`. What is kept for now is listed with its reason in
//! tests/card-margins-allowed.txt with how many times the file holds it: a
//! count that differs fails, and so does an entry that matches nothing: the
//! list only shrinks. QML's own measure of the cards is
//! tests/qml/tst_cardunity.qml.

use std::collections::BTreeSet;
use std::path::Path;

/// The first line of a QML file that is neither a comment, an import nor a pragma: its root.
fn root_of(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with("import ") && !l.starts_with("pragma "))
        .unwrap_or("")
}

/// Whether a value written in QML holds a number other than 0 (`24`, `pad - 4`, `-4`, `2.5`).
fn has_number(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        // A digit that starts a number: not inside a name (`h1`) nor after a dot (`a.5`).
        let starts = c.is_ascii_digit() && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_' || bytes[i - 1] == b'.'));
        if starts {
            let mut j = i;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                j += 1;
            }
            if value[i..j].parse::<f64>().is_ok_and(|n| n != 0.0) {
                return true;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    false
}

/// A margin or padding set by a number: `Layout.leftMargin: 22`, `anchors.margins: 4`, `padding: 10`,
/// `Layout.topMargin: 8` (the heights of the frame too, review 38 R38-3 and R38-6).
fn literal_margin(line: &str) -> bool {
    let Some((name, value)) = line.split_once(':') else {
        return false;
    };
    let name = name.trim();
    let bare = name.strip_prefix("Layout.").or_else(|| name.strip_prefix("anchors.")).unwrap_or(name);
    matches!(bare, "leftMargin" | "rightMargin" | "leftPadding" | "rightPadding" | "horizontalPadding" | "padding" | "margins" | "topMargin" | "bottomMargin" | "topPadding" | "bottomPadding" | "verticalPadding") && has_number(value)
}

/// What one file holds that the rules refuse, each as (file, the line as written, or a name for it).
fn findings(name: &str, text: &str, card: bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if card && root_of(text) == "Panel {" {
        out.push((name.to_string(), "Panel {".to_string()));
    }
    for (i, line) in lines.iter().enumerate() {
        if card && (literal_margin(line) || matches!(*line, "font.pixelSize: 19" | "font.pixelSize: 20")) {
            out.push((name.to_string(), (*line).to_string()));
        }
        if name != "CardFrame.qml" {
            for part in ["ThingActions", "CardBar", "CardTitle"] {
                if line.strip_prefix(part).is_some_and(|rest| rest.trim() == "{") {
                    out.push((name.to_string(), format!("{part} {{")));
                }
            }
        }
        if name != "DetailHead.qml" && line.starts_with("component DetailHead") {
            out.push((name.to_string(), (*line).to_string()));
        }
        if !matches!(name, "AreaPill.qml" | "FilterIcons.qml") && line.contains("iconName: \"sioul-areas\"") {
            out.push((name.to_string(), (*line).to_string()));
        }
        // A boxed note or contact: a Panel named so within its first lines.
        if *line == "Panel {" {
            for named in ["notePanel", "contactCard"] {
                if lines[i + 1..(i + 6).min(lines.len())].iter().any(|l| *l == format!("objectName: \"{named}\"")) {
                    out.push((name.to_string(), format!("Panel {{ {named}")));
                }
            }
        }
    }
    out
}

#[test]
fn every_card_takes_its_geometry_from_the_frame_and_the_theme() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let qml = crate_dir.join("qml");
    let moving: Vec<String> = std::fs::read_to_string(crate_dir.join("tests/cards.txt"))
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect();
    for name in &moving {
        assert!(qml.join(name).is_file(), "tests/cards.txt names {name}, which is not in qml/");
    }
    let allowed: Vec<(String, String, usize)> = std::fs::read_to_string(crate_dir.join("tests/card-margins-allowed.txt"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| {
            let fields: Vec<&str> = l.splitn(4, " | ").map(str::trim).collect();
            assert!(fields.len() == 4 && !fields[3].is_empty(), "tests/card-margins-allowed.txt: an entry without its four fields or its reason: {l}");
            let count = fields[2].parse::<usize>().unwrap_or_else(|_| panic!("tests/card-margins-allowed.txt: “{}” is no count: {l}", fields[2]));
            (fields[0].to_string(), fields[1].to_string(), count)
        })
        .collect();

    let mut names: Vec<String> = std::fs::read_dir(&qml).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".qml")).collect();
    names.sort();
    let mut cards = 0;
    let mut found = Vec::new();
    for name in &names {
        let text = std::fs::read_to_string(qml.join(name)).unwrap();
        let card = root_of(&text) == "CardFrame {" || moving.contains(name);
        cards += usize::from(card);
        found.extend(findings(name, &text, card));
    }
    // The event, the side card, a call, a date asked, a phone's text, a dose, a need; the task and the message.
    assert!(cards >= 9, "{cards} cards' files found");

    let wrong: Vec<String> = found.iter().filter(|(f, t)| !allowed.iter().any(|(af, at, _)| af == f && at == t)).map(|(f, t)| format!("{f}: {t}")).collect();
    let unused: BTreeSet<String> = allowed.iter().filter(|(af, at, _)| !found.iter().any(|(f, t)| af == f && at == t)).map(|(f, t, _)| format!("{f} | {t}")).collect();
    // Each entry as many times as it says, never one more (review 38 R38-6).
    let counted: Vec<String> = allowed
        .iter()
        .filter_map(|(af, at, count)| {
            let held = found.iter().filter(|(f, t)| af == f && at == t).count();
            (held > 0 && held != *count).then(|| format!("{af} | {at}: {held} times, listed {count}"))
        })
        .collect();
    assert!(counted.is_empty(), "tests/card-margins-allowed.txt counts otherwise (a new line like an excused one needs its own reason, or the count said): {counted:#?}");
    assert!(
        wrong.is_empty(),
        "a card's geometry written by hand (take the theme's names and the frame's parts, docs/qt-quick.md rules 16 and 17; or list it with its reason in tests/card-margins-allowed.txt): {wrong:#?}"
    );
    assert!(unused.is_empty(), "tests/card-margins-allowed.txt lists what is no longer there: remove {unused:#?}");
}

#[test]
fn a_number_is_told_from_a_name() {
    assert!(literal_margin("Layout.leftMargin: 22"));
    assert!(literal_margin("anchors.leftMargin: panel.pad - 4"));
    assert!(literal_margin("Layout.rightMargin: -4"));
    assert!(literal_margin("padding: 2.5"));
    assert!(!literal_margin("padding: 0"));
    assert!(!literal_margin("Layout.leftMargin: frame.pad"));
    assert!(!literal_margin("anchors.margins: reader.pad"));
    assert!(!literal_margin("Layout.leftMargin: h1.width"));
    assert!(literal_margin("Layout.topMargin: 10"), "a top margin is the frame's height (R38-6)");
    assert!(literal_margin("bottomPadding: 4") && literal_margin("verticalPadding: 2") && literal_margin("anchors.bottomMargin: 1"));
    assert!(!literal_margin("Layout.topMargin: frame.theme.cardTitleGap"));
    assert!(!literal_margin("spacing: 6"));
    let boxed = "Item {\n    Panel {\n        objectName: \"notePanel\"\n    }\n}\n";
    assert_eq!(findings("NotesPage.qml", boxed, false), vec![("NotesPage.qml".to_string(), "Panel { notePanel".to_string())]);
    let card = "// a card\nimport QtQuick\nPanel {\n    CardBar {\n    }\n    font.pixelSize: 19\n}\n";
    let said: Vec<String> = findings("New.qml", card, true).into_iter().map(|(_, t)| t).collect();
    assert_eq!(said, vec!["Panel {", "CardBar {", "font.pixelSize: 19"]);
}
