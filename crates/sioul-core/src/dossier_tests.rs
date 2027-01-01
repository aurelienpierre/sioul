// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tests of a project handed to someone who helps.

use super::*;
use crate::agenda::EventRef;
use crate::contacts::Labeled;
use crate::letter::Context;
use crate::persons::{Person, Persons, Place, Reach};
use crate::tasks::ContactRef;
use jiff::civil::date;

fn noon(d: Date) -> i64 {
    d.at(12, 0, 0, 0).to_zoned(crate::zone::current()).unwrap().timestamp().as_second()
}

fn labeled(value: &str) -> Vec<Labeled> {
    vec![Labeled { label: String::new(), value: value.into() }]
}

fn task(uid: &str, title: &str) -> Task {
    Task { uid: uid.into(), title: title.into(), projects: vec!["roof".into()], ..Task::default() }
}

fn roof() -> Project {
    Project { id: "roof".into(), title: "The roof".into(), outcome: Some("The roof no longer leaks.".into()), ..Project::default() }
}

fn letter(id: &str, sender: &str, reference: &str, deadline: Option<Date>) -> Letter {
    let mut letter = Letter { id: id.into(), project: "roof".into(), received: Some(date(2026, 11, 3)), ..Letter::default() };
    letter.reading.sender = sender.into();
    letter.reading.reference = reference.into();
    letter.reading.why = "the photos".into();
    letter.reading.deadline = deadline;
    letter
}

fn loaded() -> Loaded {
    let mut call = Task { kind: "call".into(), due: "2026-12-03".into(), ..task("t1", "Call the insurer") };
    call.contacts = vec![ContactRef { name: "Harbour Mutual".into(), uri: links::contact_uri("harbour") }];
    let done = Task { status: Status::Completed, completed: Some(noon(date(2026, 12, 1))), ..task("t3", "Take photos") };
    Loaded {
        tasks: vec![call, task("t2", "Write to *the* roofer"), done, Task { projects: Vec::new(), ..task("t9", "Something else") }],
        events: vec![EventRef { uid: "e1".into(), summary: "The expert comes".into(), start: noon(date(2026, 12, 20)), projects: vec!["roof".into()], location: "At home".into(), ..EventRef::default() }],
        contacts: vec![
            Contact { uid: "harbour".into(), name: "Harbour Mutual".into(), phones: labeled("01 99 00 12 34"), emails: labeled("claims@harbour.example"), addresses: labeled("1 Quay Street\n99000 Portville"), ..Contact::default() },
            Contact { uid: "alex".into(), name: "Alex Martin".into(), given: "Alex".into(), ..Contact::default() },
        ],
        projects: vec![roof()],
        ..Loaded::default()
    }
}

fn made(loaded: &Loaded, letters: &[Letter], allowed: &dyn Fn(&str) -> bool, tr: &Translator) -> Dossier {
    let world = loaded.world();
    gather(&roof(), &links::contact_uri("alex"), &Sources { loaded, world: &world, letters, contracts: &[], plan: None, now: noon(date(2026, 12, 10)), allowed }, tr)
}

fn words(lines: &Lines) -> Vec<&str> {
    lines.lines.iter().map(|l| l.words.as_str()).collect()
}

/// Each part from what the project holds: its own tasks, events and letters, nothing of another's;
/// a date that has passed is said as its date, a letter's page of this kind is no paper of it.
#[test]
fn each_part_is_made_from_the_project() {
    let tr = Translator::new("en");
    let mut page = letter("l2", "Alex", "", None);
    page.extra.push((KEY.into(), "\"roof\"".into()));
    let dossier = made(&loaded(), &[letter("l1", "Harbour Mutual", "File 48", Some(date(2026, 12, 15))), page], &|_| true, &tr);
    assert_eq!(dossier.outcome, "The roof no longer leaks.");
    assert_eq!(words(&dossier.dates), ["Call the insurer · asked for Thursday 3 December", "Harbour Mutual · the photos · asked for Tuesday 15 December", "The expert comes · Sunday 20 December · 12:00 · At home"]);
    assert_eq!(words(&dossier.steps), ["Call the insurer · A call", "Write to *the* roofer"]);
    assert_eq!(words(&dossier.done), ["Take photos"]);
    assert_eq!(words(&dossier.people), ["Harbour Mutual · 01 99 00 12 34 · claims@harbour.example · 1 Quay Street, 99000 Portville"]);
    assert_eq!(words(&dossier.references), ["Harbour Mutual · reference File 48"]);
    // What is kept from who asks is in none of them.
    let kept = made(&loaded(), &[letter("l1", "Harbour Mutual", "File 48", None)], &|uri| !uri.contains("t1") && !uri.contains("l1"), &tr);
    assert_eq!((words(&kept.steps), kept.references.lines.len(), kept.people.lines.len()), (vec!["Write to *the* roofer"], 0, 0));
}

/// One whose card is kept from who asks is nowhere on the page, the name typed on the task neither.
#[test]
fn a_card_kept_from_who_asks_leaves_no_name() {
    let tr = Translator::new("en");
    let harbour = links::contact_uri("harbour");
    let kept = made(&loaded(), &[], &|uri| uri != harbour, &tr);
    assert!(kept.people.lines.is_empty(), "{:?}", words(&kept.people));
    // Nor beside a step it takes.
    let mut taken = loaded();
    taken.tasks[0].assigned_to = vec![crate::tasks::Assignee { name: "Harbour Mutual".into(), contact: harbour.clone(), ..Default::default() }];
    assert_eq!(words(&made(&taken, &[], &|_| true, &tr).steps)[0], "Call the insurer · A call · Harbour Mutual");
    assert_eq!(words(&made(&taken, &[], &|uri| uri != harbour, &tr).steps)[0], "Call the insurer · A call");
    // Nor by an event's place that is that card.
    let mut there = loaded();
    (there.events[0].location, there.events[0].place_card) = ("Harbour Mutual, 1 Quay".into(), harbour.clone());
    assert!(words(&made(&there, &[], &|_| true, &tr).dates).iter().any(|w| w.contains("1 Quay")));
    assert!(!words(&made(&there, &[], &|uri| uri != harbour, &tr).dates).iter().any(|w| w.contains("Quay")));
    let mut gone = loaded();
    gone.contacts.retain(|c| c.uid != "harbour");
    assert!(made(&gone, &[], &|uri| uri != harbour, &tr).people.lines.is_empty(), "its card not here: kept all the same");
    assert_eq!(words(&made(&gone, &[], &|_| true, &tr).people), ["Harbour Mutual"]);
}

/// The page says no judgement: neither late nor a count, in both languages; a part with nothing in it
/// is not printed; beyond what a page holds, « and others ».
#[test]
fn the_page_says_it_calmly_and_leaves_out_what_is_empty() {
    for (language, others, bad) in [("en", "and others", ["overdue", "late"]), ("fr", "et d’autres", ["retard", "dépassé"])] {
        let tr = Translator::new(language);
        let mut loaded = loaded();
        loaded.tasks.extend((0..12).map(|n| task(&format!("more{n}"), "Another step")));
        let dossier = made(&loaded, &[], &|_| true, &tr);
        assert!(dossier.steps.more && dossier.steps.lines.len() == MOST_STEPS);
        let text = body(&dossier, &Asked { ask: tr.text("dossier-ask-1", None), ..Asked::default() }, "Alex", "", false, &tr);
        assert!(text.contains(&format!("• {others}")), "{text}");
        assert!(!text.contains("14") && bad.iter().all(|w| !text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|t| t == *w)), "{text}");
        assert!(!text.contains(&tr.text("dossier-papers", None)), "no paper, no part: {text}");
        assert!(text.starts_with(&said(&tr, "dossier-for", "Alex")), "{text}");
        let bare = body(&Dossier { title: "The roof".into(), ..Dossier::default() }, &Asked::default(), "", "", false, &tr);
        assert_eq!(bare, "");
    }
}

/// Only the ticked parts print; a step handed over names whom it goes to, a paper that goes is said
/// enclosed; account numbers are hidden when asked, references never.
#[test]
fn the_ticks_choose_what_prints() {
    let tr = Translator::new("en");
    let mut dossier = made(&loaded(), &[letter("l1", "Harbour Mutual", "File 48", None)], &|_| true, &tr);
    dossier.outcome = "Refund to FR14 2004 1010 0505 0001 3M02 606".into();
    let asked = Asked { ask: "Can we do it together?".into(), parts: format!("outcome+steps+people+{HIDE_NUMBERS}"), handed: vec!["t1".into()], going: Vec::new() };
    let text = body(&dossier, &asked, "Alex", "", false, &tr);
    assert!(text.contains("• Call the insurer · A call · Alex") && text.contains("• Write to *the* roofer\n"), "{text}");
    assert!(!text.contains("1010") && text.contains("reference File 48"), "{text}");
    assert!(!text.contains("The dates"), "{text}");
    let marked = body(&dossier, &asked, "Alex", "", true, &tr);
    assert!(marked.contains("- Write to \\*the\\* roofer") && marked.contains("## The steps"), "{marked}");
    dossier.papers = Lines { lines: vec![Line { words: "Quote".into(), uri: "sioul:paper/q".into() }], more: false };
    assert!(body(&dossier, &Asked { going: vec!["sioul:paper/q".into()], ..Asked::default() }, "", "", false, &tr).contains("• Quote · enclosed"));
    // As the project keeps them: known words, in the page's order; every part is said by nothing.
    assert_eq!(parts_kept("steps+outcome+nothing"), "outcome+steps");
    assert_eq!(parts_kept(&PARTS.join("+")), "");
    assert_eq!(parts_kept(&format!("{}+{HIDE_NUMBERS}", PARTS.join("+"))), HIDE_NUMBERS);
}

/// The fullest page is one page, in A4 and in US Letter, and one source gives one file; words that
/// would read as Markdown or as a place to fill are printed as they are.
#[test]
fn the_fullest_page_is_one_page() {
    let tr = Translator::new("fr");
    let long = "Demander à l’assureur la copie du rapport de l’expert et du devis {signé} n° 1_2_3";
    let some = |n: usize| Lines { lines: (0..n).map(|i| Line { words: format!("{long} {i}"), uri: String::new() }).collect(), more: true };
    let dossier = Dossier { project: "roof".into(), title: "Le toit {est}".into(), outcome: long.into(), stands: some(3), dates: some(MOST_DATES), steps: some(MOST_STEPS), done: some(MOST_DONE), people: some(MOST_PEOPLE), references: some(MOST_REFERENCES), papers: some(MOST_PAPERS) };
    let mut me = Person { id: "me".into(), name: "Camille Martin".into(), ..Person::default() };
    me.places.insert("home".into(), Place { lines: vec!["12 rue des Lilas".into()], postcode: "99000".into(), city: "Portville".into(), ..Place::default() });
    me.emails.insert("home".into(), Reach { value: "camille@example.org".into(), ..Reach::default() });
    let mut persons = Persons::default();
    persons.put(me);
    let text = body(&dossier, &Asked { ask: tr.text("dossier-ask-2", None), ..Asked::default() }, "Alex", &said(&tr, "dossier-foot", "jeudi 10 décembre"), true, &tr);
    for format in ["fr", "us"] {
        let context = Context { format: format.into(), ..Context::new(date(2026, 12, 10), &persons) };
        let to = Recipient { name: "Alex Martin".into(), ..Recipient::default() };
        let (header, made) = fitted(header(&dossier, to, "fr"), &text, &context).unwrap();
        assert_eq!(made.pages, 1, "{format}");
        assert!(made.remarks.is_empty(), "{format}: {:?}", made.remarks);
        let source = letter::header::write(&header, &text);
        assert_eq!(letter::render(&source, &context).unwrap().pdf, made.pdf, "one source, one file");
        let (read, _) = letter::header::parse(&source).unwrap().unwrap();
        assert_eq!((read.shape.as_str(), read.extra.len()), (letter::PAGE, 1), "{:?}", read.extra);
    }
}

/// The page is a draft among the letters, of its project, known for what it is once read again; a
/// paper given goes after its pages.
#[test]
fn the_page_is_a_draft_letter_of_its_project() {
    use crate::letters::{Letters, State};
    let tr = Translator::new("en");
    let root = std::env::temp_dir().join(format!("sioul-dossier-letter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut all = Letters::load(&root).unwrap();
    let loaded = loaded();
    let dossier = made(&loaded, &[], &|_| true, &tr);
    let persons = Persons::default();
    let context = Context::new(date(2026, 12, 10), &persons);
    let asked = Asked { ask: "Can we do it together?".into(), ..Asked::default() };
    let (letter, rendered, text) = make(&mut all, &dossier, &asked, &loaded.contacts[1], &[], &context, &tr).unwrap();
    assert!(is_page(&letter) && letter.project == "roof" && letter.state == State::Draft && letter.file.contains("alex-martin"), "{letter:?}");
    assert!(text.starts_with("For Alex\n\nWhat I ask\nCan we do it together?") && text.contains("Made with Sioul on"), "{text}");
    let (second, _, _) = make(&mut all, &dossier, &asked, &loaded.contacts[1], &[("quote.pdf".into(), rendered.pdf)], &context, &tr).unwrap();
    assert_ne!(second.id, letter.id);
    assert!(is_page(&second));
    let (header, _) = letter::written::read(&all, &second).unwrap();
    assert_eq!(header.attachments.len(), 1);
    all.save().unwrap();
    let read = Letters::load(&root).unwrap();
    assert!(read.list.iter().all(|l| is_page(l) && l.project == "roof") && read.list.len() == 2, "{:?}", read.list);
    let _ = std::fs::remove_dir_all(&root);
}

/// Who helps and what their page holds stay on the project, its other lines untouched; the form
/// written again keeps both.
#[test]
fn the_project_remembers_who_helps() {
    use crate::projects::{ProjectEdit, ProjectStore, save_project, set_helper};
    let root = std::env::temp_dir().join(format!("sioul-dossier-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let file = crate::projects::file_in(&root);
    std::fs::write(&file, "# Mine.\n[[project]]\nid = \"roof\"\ntitle = \"The roof\" # leaking\n").unwrap();
    set_helper(&file, "roof", "sioul:contact/alex", "steps").unwrap();
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("# Mine.") && written.contains("# leaking"), "{written}");
    set_helper(&file, "roof", "sioul:contact/alex", "steps").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written, "the same again writes nothing");
    save_project(&file, "roof", &ProjectEdit { title: "The new roof".into(), ..ProjectEdit::default() }).unwrap();
    let store = ProjectStore::load(&root).unwrap();
    let roof = store.get("roof").unwrap();
    assert_eq!((roof.title.as_str(), roof.helper.as_deref(), roof.dossier_parts.as_deref()), ("The new roof", Some("sioul:contact/alex"), Some("steps")));
    let _ = std::fs::remove_dir_all(&root);
}
