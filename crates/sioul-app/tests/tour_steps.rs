// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The pictures' tour of the cards (`SIOUL_GRAB_STEPS=tour`, `tourCards` in main.qml), read as
//! source: it opens a message and a task card's « + » menu (the real profile's review of
//! 24 December 2026 pictured neither), and it only opens and closes: no step of it saves,
//! sends, deletes, ticks or changes anything, since it runs on the person's real profile.

use std::path::Path;

/// The body of `function tourCards()` in main.qml, up to the next function at its depth.
fn tour_cards() -> String {
    let main = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("qml/main.qml")).unwrap();
    let start = main.find("function tourCards()").expect("main.qml has the tour's cards");
    let rest = &main[start..];
    let indent = main[..start].rsplit('\n').next().unwrap_or("").len();
    let next = rest[1..].find(&format!("\n{}function ", " ".repeat(indent))).map_or(rest.len(), |at| at + 1);
    rest[..next].to_string()
}

#[test]
fn the_cards_tour_opens_a_message_and_a_task_s_menu() {
    let tour = tour_cards();
    for step in ["\"card-task\"", "\"card-task-more\"", "\"card-message\"", "\"taskAddDetail\"", "leaveMessage()"] {
        assert!(tour.contains(step), "the cards' tour misses {step}");
    }
}

#[test]
fn the_cards_tour_changes_nothing() {
    let tour = tour_cards();
    for act in ["setTaskStatus", "deleteTask", "sioul.act(", ".act(\"", "send(", "save(", "remove(", "trash", "setStatus", "complete", "check(", "tick"] {
        assert!(!tour.contains(act), "the cards' tour must only open and close; it calls {act}");
    }
}

/// main.qml's text from `from` up to the next `to` after it.
fn main_between(from: &str, to: &str) -> String {
    let main = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("qml/main.qml")).unwrap();
    let start = main.find(from).unwrap_or_else(|| panic!("main.qml has {from}"));
    let end = main[start..].find(to).map_or(main.len(), |at| start + at);
    main[start..end].to_string()
}

/// The tours of 24 and 25 December 2026 failed both steps of « What reaches you ▸ Your rules »:
/// `shown.shown.people.rows` (the circles' table the tab no longer has: « Cannot read property
/// 'rows' of undefined ») and `clicked()` on the « Start from » drop-down (a PlainComboBox has
/// none). The steps read the tab's rows (`gridRows`) and open the drop-down by its popup.
#[test]
fn the_reach_steps_read_what_the_tab_has() {
    let steps = main_between("editor(\"reach-editor-circle\"", "\"reach-card\"");
    assert!(!steps.contains("shown.shown.people"), "the circles' table is gone: {steps}");
    assert!(steps.contains("shown.gridRows") && steps.contains("openCell("), "a row of What comes when, on a computer and on a phone");
    // Through the tab's own door, which unfolds the part the step before folded again; folded
    // back after (review 45, R45-6: a phone's row was opened inside the folded part).
    assert!(steps.contains("shown.show(\"table\", row.id)") && !steps.contains("shown.rowOpen = row.id"), "the row opened by the tab's door");
    assert!(steps.contains("shown.show(\"rules\", \"\")"), "folded back after");
    assert!(steps.contains("box.popup.open()") && !steps.contains("button.clicked()"), "the drop-down opened by its popup");
    let tab = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("qml/ReachesTab.qml")).unwrap();
    for name in ["readonly property var gridRows", "function openCell(", "property string rowOpen", "readonly property bool narrow", "objectName: \"reachesStartFrom\""] {
        assert!(tab.contains(name), "ReachesTab.qml has {name}");
    }
    assert!(tab.contains("PlainComboBox {\n                        objectName: \"reachesStartFrom\""), "« Start from » is a drop-down");
}

/// The phone's tour of 25 December 2026 found no task « now » and pictured no task's card nor
/// its « + » menu: the cards' tour takes the next task, or the first of Now's other lists.
#[test]
fn the_cards_tour_finds_a_task_when_none_is_now() {
    let tour = tour_cards();
    assert!(tour.contains("const firstTask = ()"), "a task found beyond Now's own");
    for list in ["now.then", "now.others", "now.put_back"] {
        assert!(tour.contains(list), "the cards' tour looks in {list}");
    }
    assert!(!tour.contains("!tasksPage.shown.now.now"), "no step gives up when nothing is « now »");
}
