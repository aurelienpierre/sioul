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
