// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What looks the same in the window is one part, used everywhere: the ✕ that closes
//! (CardClose.qml), the × that takes something off (RemoveButton.qml), the way back from what a
//! page opened (BackButton.qml), a menu (SioulMenu.qml), the ground of what opens over a page
//! (PopupGround.qml). Each rule names the files kept apart, with why; one that no longer needs
//! to be there fails too, so that the lists only shrink.

use std::path::Path;

/// Every QML file of the window (its own folder, not the style's), by its name.
fn files() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("qml"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "qml"))
        .map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&path).unwrap()))
        .collect();
    found.sort();
    assert!(found.len() > 200, "{} files", found.len());
    found
}

/// The lines that `holds` finds outside the files allowed, and those allowed for nothing.
fn only_in(allowed: &[&str], holds: impl Fn(&str) -> bool) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    for (name, text) in files() {
        for (i, line) in text.lines().enumerate().filter(|(_, line)| !line.trim_start().starts_with("//") && holds(line.trim())) {
            match allowed.iter().find(|a| **a == name) {
                Some(kept) => used.push(kept),
                None => wrong.push(format!("{name}:{}: {}", i + 1, line.trim())),
            }
        }
    }
    wrong.extend(allowed.iter().filter(|a| !used.contains(a)).map(|a| format!("{a}: no longer needs to be listed")));
    wrong
}

/// A cross closes (CardClose.qml) or takes off (RemoveButton.qml).
#[test]
fn a_cross_is_one_of_two_parts() {
    // BatchBar.qml lets go of the selection.
    let wrong = only_in(&["RemoveButton.qml", "BatchBar.qml"], |line| line == "text: \"×\"" || line == "text: \"✕\"");
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A notice put away as a card is closed (NoticeRow.qml); the selection let go (ViewHead.qml).
    let wrong = only_in(&["CardClose.qml", "NoticeRow.qml", "ViewHead.qml"], |line| line == "icon.name: \"window-close\"");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Back from what a page opened (BackButton.qml).
#[test]
fn a_way_back_is_one_part() {
    // A site's page before this one, beside its reload (SitesPage.qml); the window's bar on a phone (main.qml).
    let wrong = only_in(&["BackButton.qml", "SitesPage.qml", "main.qml"], |line| line == "icon.name: \"go-previous\"");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A menu keeps inside the window and is as wide as its longest line (SioulMenu.qml).
#[test]
fn a_menu_is_one_part() {
    // A field's own menu, made where no theme may be (FieldMenu.qml).
    let wrong = only_in(&["SioulMenu.qml", "FieldMenu.qml"], |line| line == "Menu {");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What opens over a page stands on one ground (PopupGround.qml), but the sheets.
#[test]
fn a_popup_s_ground_is_one_part() {
    // SafePopup.qml is the kind itself; the settings along a side of the window, what is shown
    // to a doctor over all of it, the guide's and a tree's sheets from the foot of a phone.
    let sheets = ["SafePopup.qml", "HealthSettings.qml", "SettingsPanel.qml", "ShowMedicines.qml", "SleepNoted.qml", "ManualSheet.qml", "TreeDrop.qml"];
    let indent = |line: &str| line.len() - line.trim_start().len();
    let (mut wrong, mut bare) = (Vec::new(), Vec::new());
    let mut seen = 0;
    for (name, text) in files() {
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate().filter(|(_, line)| matches!(line.trim(), "Popup {" | "SafePopup {")) {
            seen += 1;
            let own = indent(line) + 4;
            let grounded = lines[i + 1..].iter().take_while(|l| l.trim().is_empty() || indent(l) > indent(line)).any(|l| indent(l) == own && l.trim() == "background: PopupGround {");
            if grounded {
                continue;
            }
            bare.push(name.clone());
            if !sheets.contains(&name.as_str()) {
                wrong.push(format!("{name}:{}", i + 1));
            }
        }
    }
    assert!(seen > 40, "{seen} popups found");
    wrong.extend(sheets.iter().filter(|s| !bare.iter().any(|b| b == *s)).map(|s| format!("{s}: no longer needs to be listed")));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// No tip stays on a touch screen: one rule (qml/style/StyleToolTip.qml), given to the engine for
/// every tip (cpp/style.cpp). It lets through what has an end, so a tip that a long press asks for,
/// not a pointer, has one (`ToolTip.timeout`).
#[test]
fn a_tip_is_one_part_with_an_end_on_a_touch_screen() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |name: &str| std::fs::read_to_string(here.join(name)).unwrap();
    assert!(read("cpp/style.cpp").contains("QStringLiteral(\"ToolTip.qml\")"), "given for Basic's own");
    assert!(read("build.rs").contains("\"qml/style/StyleToolTip.qml\""), "in the program");
    let mut wrong = Vec::new();
    for (name, text) in files() {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        for (i, line) in lines.iter().enumerate() {
            let asked_by_no_pointer = line.starts_with("ToolTip.visible:") && !line.to_lowercase().contains("hover");
            // The planning's quiet bands: a pointer's place, kept by key.
            if asked_by_no_pointer && !line.contains("planning.tipKey") && !lines[i..].iter().take(4).any(|l| l.starts_with("ToolTip.timeout:")) {
                wrong.push(format!("{name}:{}: {line}", i + 1));
            }
            if line.starts_with("T.ToolTip {") {
                wrong.push(format!("{name}:{}: a tip outside the style", i + 1));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// « Undone. » is what Undo says once pressed, never what a change offers Undo with.
#[test]
fn nothing_made_is_said_undone() {
    let mut wrong = Vec::new();
    for entry in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for call in ["offer_back(", "offer_back_then(", "offer_back_quietly(", "fold_backs("] {
            for (at, _) in text.match_indices(call) {
                // The line said, before the closure that puts back.
                let said: String = text[at..].chars().take(300).collect();
                let said = said.split("move |").next().unwrap_or_default().split(";\n").next().unwrap_or_default();
                if said.contains("\"undo-done\"") {
                    wrong.push(format!("{}: {said}", path.display()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
