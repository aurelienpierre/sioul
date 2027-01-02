// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every kind of thing a tie can name opens from a link (qml/ThingOpener.qml,
//! docs/client.md, "Every link opens its thing"): a kind added to
//! `chain::KINDS` without its line there fails here, where it would otherwise
//! be a link that does nothing once pressed.

use std::collections::BTreeSet;
use std::path::Path;

fn qml(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("qml").join(name)).unwrap()
}

/// A kind as the window reads it.
fn named(kind: &sioul_core::links::Kind) -> String {
    serde_json::to_value(kind).unwrap().as_str().unwrap().to_string()
}

/// The keys of ThingOpener.qml's `routes`.
fn routes(opener: &str) -> BTreeSet<String> {
    let map = opener.split_once("readonly property var routes: ({").expect("the routes").1;
    map.lines().filter_map(|line| line.strip_prefix("        \"")?.split_once("\": ").map(|(kind, _)| kind.to_string())).collect()
}

/// The words between quotes of ThingOpener.qml's list `name`.
fn list(opener: &str, name: &str) -> BTreeSet<String> {
    let found = opener.split_once(&format!("readonly property var {name}: [")).unwrap_or_else(|| panic!("{name}")).1;
    found.split_once(']').unwrap().0.split(',').map(|word| word.trim().trim_matches('"').to_string()).collect()
}

#[test]
fn every_kind_a_tie_names_has_its_way_to_open() {
    let opener = qml("ThingOpener.qml");
    let (routes, addressed, looked, says) = (routes(&opener), list(&opener, "addressed"), list(&opener, "looked"), list(&opener, "saysItself"));
    for kind in sioul_core::chain::KINDS {
        let kind = named(&kind);
        let kind = kind.as_str();
        assert!(routes.contains(kind), "ThingOpener.qml has no route for a link to a {kind}");
        // A web address, a file's and anything else are told by their scheme.
        assert!(addressed.contains(kind) || ["web", "file", "other"].contains(&kind), "ThingOpener.qml does not read the kind {kind} from an address");
    }
    for kind in &addressed {
        assert!(sioul_core::chain::KINDS.iter().any(|k| named(k) == *kind), "{kind} is no kind of `chain::KINDS`: an address someone wrote must not open it");
    }
    // Gone, each is said: by its own view, or by the opener.
    for kind in looked.iter().chain(&says) {
        assert!(routes.contains(kind), "{kind}");
    }
}

/// No page hands one of Sioul's own addresses to the system, which knows
/// none: a link there opened nothing.
#[test]
fn links_go_through_the_one_opener() {
    let main = qml("main.qml");
    let door = main.split_once("function openThing(item, fromCard) {").expect("the door").1;
    assert!(door.trim_start().starts_with("thingOpener.open(item, fromCard)"), "openThing opens through ThingOpener.qml");
    for file in ["RelatedList.qml", "ChainPage.qml", "TextCard.qml", "NotesPage.qml", "ContactBlock.qml"] {
        for line in qml(file).lines().filter(|line| line.contains("Qt.openUrlExternally(")) {
            // A number called, a program's folder, a note's own page on its server.
            assert!(["\"tel:\" + number", "href.slice(0, href.lastIndexOf(\"/\") + 1)", "page.note.url"].iter().any(|known| line.contains(known)), "{file} hands a link to the system: {line}");
        }
    }
}

/// Back after links (docs/client.md): a door that shows another page leaves a
/// step first (`linkLeaves`), else the page counts as chosen by hand and the
/// whole way back is forgotten.
#[test]
fn every_door_to_another_page_leaves_a_step() {
    // Chosen by hand: a new thing's page, Back's own, a filter made from a search.
    let by_hand = ["backTaken", "closeChain", "newThing", "newFilterFrom"];
    let main = qml("main.qml");
    let mut doors = 0;
    for function in main.split("\n    function ").skip(1) {
        let name = function.split('(').next().unwrap();
        // Up to its own closing brace; the pictures' steps are no function of the window.
        let body = function.split("\n    }").next().unwrap();
        let Some(at) = body.find("window.page = ") else { continue };
        doors += 1;
        assert!(by_hand.contains(&name) || body[..at].contains("window.linkLeaves("), "main.qml's {name} shows another page without leaving a step");
    }
    assert!(doors > 20, "{doors}");
    for file in ["AgendaPage.qml", "HealthPage.qml", "PorchPage.qml", "SitesPage.qml", "SettingDoor.qml"] {
        let text = qml(file);
        for (at, _) in text.match_indices("indow.page = ") {
            let before: Vec<&str> = text[..at].lines().rev().take(3).collect();
            assert!(before.iter().any(|line| line.contains("indow.linkLeaves(")), "{file} shows another page without leaving a step");
        }
    }
}
