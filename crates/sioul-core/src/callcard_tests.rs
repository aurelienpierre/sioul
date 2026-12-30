// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tests of a call's card.

use super::*;
use crate::tasks::{ContactRef, Turn};
use jiff::civil::date;

fn noon(d: jiff::civil::Date) -> i64 {
    d.at(12, 0, 0, 0).to_zoned(crate::zone::now().time_zone().clone()).unwrap().timestamp().as_second()
}

fn call() -> Task {
    Task { uid: "c1".into(), title: "Call the town hall".into(), kind: CALL.into(), projects: vec!["roof".into()], contacts: vec![ContactRef { name: "Water Board".into(), uri: String::new() }], ..Task::default() }
}

fn loaded(task: &Task) -> Loaded {
    Loaded { tasks: vec![task.clone()], projects: vec![crate::projects::Project { id: "roof".into(), title: "The roof".into(), ..Default::default() }], ..Loaded::default() }
}

fn letter(id: &str, sender: &str, reference: &str, project: &str, received: i8) -> Letter {
    let mut letter = Letter { id: id.into(), project: project.into(), received: Some(date(2026, 11, received)), ..Letter::default() };
    letter.reading.sender = sender.into();
    letter.reading.reference = reference.into();
    letter
}

/// What to say first names who calls and what about; the references are those of the letters and
/// contracts it is about, each once, the newest letter first, and none of anything else.
#[test]
fn a_call_s_card_says_who_calls_and_the_references_it_is_about() {
    let tr = Translator::new("en");
    let task = call();
    let loaded = loaded(&task);
    let letters = [letter("l1", "Town hall", "File 12", "roof", 3), letter("l2", "Town hall", "File 48", "roof", 9), letter("l3", "Tax office", "Tax number: 9", "", 2), letter("l4", "Insurer", "P-7", "", 4), letter("l5", "Town hall", "", "roof", 5)];
    let contracts = [
        Contract { id: "w".into(), party: "water board".into(), reference: "C-100".into(), ..Contract::default() },
        Contract { id: "p".into(), party: "Phone".into(), title: "Mobile".into(), reference: "N-1".into(), ..Contract::default() },
        Contract { id: "i".into(), party: "Insurer".into(), reference: "p-7".into(), ..Contract::default() },
    ];
    let tied = BTreeSet::from([links::letter_uri("l4"), links::contract_uri("i")]);
    let me = Inserts { name: "Camille".into(), ..Inserts::default() };
    let card = of(&task, &tied, &letters, &contracts, &loaded, &me, None, &tr).unwrap();
    assert_eq!(card.say_first, "Hello, I am Camille. It is about: The roof.");
    let said: Vec<(&str, &str)> = card.references.iter().map(|r| (r.what.as_str(), r.reference.as_str())).collect();
    assert_eq!(said, [("water board", "C-100"), ("Insurer", "p-7"), ("Town hall", "File 48"), ("Town hall", "File 12")]);
    // No name, no project: the task itself. Their own opening takes the place of both lines.
    let bare = Task { projects: Vec::new(), ..task.clone() };
    assert_eq!(of(&bare, &BTreeSet::new(), [], [], &Loaded::default(), &Inserts::default(), None, &tr).unwrap().say_first, "Hello. It is about: Call the town hall.");
    assert_eq!(of(&task, &tied, [], [], &loaded, &me, Some("{name}, for {project}."), &tr).unwrap().say_first, "Camille, for The roof.");
    // Nothing on any other task.
    assert!(of(&Task { kind: "write".into(), ..task }, &tied, &letters, &contracts, &loaded, &me, None, &tr).is_none());
}

/// Confirmed in writing: the day the call was done, what the notes say in the place left for it,
/// a question left without its answer kept out; the person's own sentence before the starting one.
#[test]
fn a_call_is_confirmed_with_its_day_and_its_notes() {
    let tr = Translator::new("en");
    let done = Task { completed: Some(noon(date(2020, 12, 7))), notes: "They send the form.\n- [x] By post, this week\n- [ ] Ask for the price".into(), ..call() };
    let written = phrases::WrittenSettings::default();
    let (subject, words) = confirmation(&done, None, &written, Inserts::default(), &loaded(&done), &tr);
    assert_eq!(subject, "Our conversation of Monday 7 December 2020: The roof");
    assert_eq!(words, "Following our conversation of Monday 7 December 2020, here is what I understood:\n\nThey send the form.\n- By post, this week\n\nPlease correct me in writing if anything is wrong.");
    // One that comes back is open again: its last turn's day. Nothing noted: the line left to fill.
    let turn = Task { turn: Some(Turn { how: TurnEnd::Done, at: noon(date(2020, 12, 8)), day: None }), ..call() };
    let (_, words) = confirmation(&turn, None, &written, Inserts::default(), &loaded(&turn), &tr);
    assert!(words.contains("of Tuesday 8 December 2020, ") && words.contains("\n- …\n"), "{words}");
    let (subject, words) = confirmation(&call(), None, &written, Inserts::default(), &loaded(&call()), &tr);
    assert!(subject == "Our conversation: The roof" && words.contains("conversation of …,"), "{subject}\n{words}");
    // Their own words, as they keep them.
    let root = std::env::temp_dir().join(format!("sioul-callcard-{}", std::process::id()));
    std::fs::create_dir_all(root.join("S")).unwrap();
    std::fs::write(root.join("S/I confirm what we said.md"), "On {date} we said:").unwrap();
    let written = phrases::WrittenSettings { phrases: Some("S".into()), ..Default::default() };
    let (_, words) = confirmation(&done, Some(&root), &written, Inserts::default(), &loaded(&done), &tr);
    assert_eq!(words, "On Monday 7 December 2020 we said:\n\nThey send the form.\n- By post, this week");
    let _ = std::fs::remove_dir_all(&root);
}
