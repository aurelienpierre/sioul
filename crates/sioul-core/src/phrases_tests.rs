// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tests of « In writing » (docs/written-kit.md).

use super::*;
use crate::letter::{NoProfile, Part};
use jiff::civil::date;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("sioul-phrases-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("notes")).unwrap();
    std::fs::create_dir_all(folder.join("state")).unwrap();
    folder
}

/// Shown to someone: no mark of Markdown left, every word there.
#[test]
fn words_shown_have_no_marks() {
    assert_eq!(plain("## Before\n\n- Write **to me**.\n* By post\n#1 stays"), "Before\n\n• Write to me.\n• By post\n#1 stays");
}

#[test]
fn the_starting_texts_are_there_in_both_languages_and_name_no_health() {
    let (en, fr) = (starting("en"), starting("fr-FR"));
    assert_eq!((en.list.len(), fr.list.len()), (6, 6));
    assert_eq!(starting("de").folder, en.folder, "English for a language without its own");
    for texts in [&en, &fr] {
        assert!(![&texts.folder, &texts.phrases, &texts.sheet.name].iter().any(|n| n.is_empty()));
        let all = std::iter::once(&texts.sheet).chain(&texts.list).map(|t| format!("{} {}", t.name, t.text).to_lowercase()).collect::<Vec<_>>().join("\n");
        for word in ["autis", "handicap", "disab", "health", "santé", "diagnos", "trouble", "disorder", "médec", "doctor", "malad", "anxi"] {
            assert!(!all.contains(word), "{word}");
        }
        // Every insert is one Sioul fills: nothing else stands between braces.
        for piece in all.split('{').skip(1) {
            assert!(INSERTS.contains(&piece.split('}').next().unwrap()), "{piece}");
        }
    }
    // The same inserts in the same sentences, whatever the language.
    for (a, b) in en.list.iter().zip(&fr.list) {
        assert_eq!(INSERTS.map(|i| a.text.contains(&format!("{{{i}}}"))), INSERTS.map(|i| b.text.contains(&format!("{{{i}}}"))), "{}", a.name);
    }
}

#[test]
fn started_twice_nothing_is_written_over_and_nothing_comes_twice() {
    let folder = scratch("start");
    let (state, root) = (folder.join("state"), folder.join("notes"));
    let done = start(&state, &root, "admin/In writing/", "en").unwrap();
    assert_eq!(done.sheet, "admin/In writing/How to communicate with me.md");
    assert_eq!((done.phrases.as_str(), done.made.len()), ("admin/In writing/My ready sentences", 7));
    // Changed by hand, then pressed again: left as it is; one deleted comes back.
    std::fs::write(root.join(&done.sheet), "# Mine\n\nWrite to me.\n").unwrap();
    let listed = list(&root, &done.phrases, None);
    assert_eq!(listed.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Answer me in writing", "Before our appointment", "I am stuck", "I confirm what we said", "I need more time", "No calls, write to me"]);
    std::fs::remove_file(root.join(&listed[2].path)).unwrap();
    let again = start(&state, &root, "admin/In writing", "en").unwrap();
    assert_eq!(again.made, [listed[2].path.clone()]);
    assert_eq!(words(&root, &done.sheet).unwrap(), "Write to me.");
    assert!(start(&state, &root, "../outside", "en").is_err());
    assert!(!folder.join("outside").exists());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_folder_of_sentences_lists_its_own_text_notes_alone() {
    let folder = scratch("list");
    let root = folder.join("notes");
    std::fs::create_dir_all(root.join("s/below")).unwrap();
    for name in ["s/b.md", "s/A.txt", "s/sheet.md", "s/picture.png", "s/.hidden.md", "s/below/c.md"] {
        std::fs::write(root.join(name), "words").unwrap();
    }
    assert_eq!(list(&root, "s", Some("s/sheet.md")).iter().map(|p| p.path.as_str()).collect::<Vec<_>>(), ["s/A.txt", "s/b.md"]);
    assert!(list(&root, "gone", None).is_empty() && list(&root, "../notes/s", None).is_empty());
    assert!(words(&root, "s/picture.png").is_err() && words(&root, "../state").is_err());
    std::fs::write(root.join("s/b.md"), "---\ntags: [a]\n---\n\n# Its title\n\nIts words,\n\non two lines.\n").unwrap();
    assert_eq!(words(&root, "s/b.md").unwrap(), "Its words,\n\non two lines.");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn inserts_are_filled_and_what_is_not_known_is_left_to_write() {
    let known = Inserts { email: "camille@example.org".into(), task: "Call\nthe {name} office".into(), ..Inserts::default() };
    let (text, missing) = known.fill("To {email} about {task} on {date}, {date}. {other} {");
    assert_eq!(text, "To camille@example.org about Call the {name} office on …, …. {other} {", "a value is never read again, on one line; other braces stay");
    assert_eq!(missing, ["date"]);
    let tr = Translator::new("en");
    assert_eq!(to_fill_words(&missing, &tr), "To fill in: the date.");
    assert_eq!(to_fill_words(&[], &tr), "");
}

#[test]
fn a_mail_fills_a_sentence_from_whom_it_is_for_and_what_it_is_about() {
    let tr = Translator::new("en");
    let day = |d: jiff::civil::Date| d.at(12, 0, 0, 0).to_zoned(crate::zone::now().time_zone().clone()).unwrap().timestamp().as_second();
    let loaded = Loaded {
        tasks: vec![crate::tasks::Task { uid: "t 1".into(), title: "Call the town hall".into(), due: "2026-12-30".into(), completed: Some(day(date(2026, 12, 7))), projects: vec!["roof".into()], ..Default::default() }],
        events: vec![crate::agenda::EventRef { uid: "e1".into(), start: day(date(2027, 1, 4)), ..Default::default() }, crate::agenda::EventRef { uid: "e2".into(), start: day(date(2020, 1, 4)), recurring: true, ..Default::default() }],
        projects: vec![crate::projects::Project { id: "roof".into(), title: "The roof".into(), ..Default::default() }],
        ..Loaded::default()
    };
    let mut draft = crate::compose::Draft::new("work");
    draft.to = vec!["office@example.org".into(), "\"Doe, Jane\" <jane@example.org>".into()];
    draft.for_task = "t 1".into();
    let known = Inserts { name: "Camille".into(), ..Inserts::default() };
    let filled = known.clone().of_draft(&draft, &loaded, date(2026, 12, 12), &tr);
    assert_eq!((filled.name.as_str(), filled.to_name.as_str(), filled.task.as_str(), filled.project.as_str(), filled.date.as_str()), ("Camille", "Doe, Jane", "Call the town hall", "The roof", "Monday 7 December"), "the day it was done, never the date asked");
    // An appointment's day comes first; one that comes back says none, its next time not being its first.
    draft.links = vec!["sioul:event/e2".into(), "sioul:event/e1".into()];
    assert_eq!(known.clone().of_draft(&draft, &loaded, date(2026, 12, 12), &tr).date, "Monday 4 January 2027");
    draft.links.pop();
    draft.for_task.clear();
    assert_eq!(known.of_draft(&draft, &loaded, date(2026, 12, 12), &tr).date, "");
}

#[test]
fn the_sheet_is_one_page_with_nothing_of_a_letter() {
    let folder = scratch("page");
    let root = folder.join("notes");
    let context = Context::new(date(2026, 12, 12), &NoProfile);
    for language in ["en", "fr"] {
        let done = start(&folder.join("state"), &root, language, language).unwrap();
        let inserts = Inserts { email: "camille@example.org".into(), ..Inserts::default() };
        let (name, pdf) = sheet_file(&root, &done.sheet, &inserts, language, &context).unwrap();
        assert!(name.ends_with(".pdf") && pdf.starts_with(b"%PDF"), "{name}");
        assert_eq!(sheet_file(&root, &done.sheet, &inserts, language, &context).unwrap().1, pdf, "the same note, the same file");
        let made = page("A {title}", &words(&root, &done.sheet).unwrap(), language, &context).unwrap();
        assert_eq!(made.pages, 1, "{language}");
        let parts: Vec<Part> = made.placed.iter().map(|p| p.part).collect();
        assert!(parts.iter().all(|p| matches!(p, Part::Date | Part::Subject | Part::Body | Part::Sender)), "{parts:?}");
        assert!(made.remarks.iter().all(|r| matches!(r, crate::letter::Remark::NoSender)), "{:?}", made.remarks);
        assert!(made.placed.iter().filter(|p| p.part == Part::Body).all(|p| p.bottom < 272.0));
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
