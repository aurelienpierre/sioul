// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an agent gives back as it read it, masked ("[link hidden]", "[code
//! hidden]", "[IBAN …0189]"), keeps what the mask hides; a mask's mark that
//! matches nothing read is refused, nothing written (review 82): on every
//! type MCP writes, through `fields` (`fields::changed`), the named
//! arguments a tool reads back (`items::named_as_read`) and every other
//! argument of a writing tool (`tools::call`).

use super::super::fields::{changed, unmasked};
use super::{call, home, home_lock, server, session, text};
use serde_json::{Map, Value, json};
use sioul_core::vdir::{self, Kind};

/// A link that signs in, as `mask::text` hides it.
const LINK: &str = "https://example.org/s?token=9fK2abcdEFGH1234";
const LINK_TWO: &str = "https://example.org/s?token=7qW3zyxwVUTS9876";
/// An IBAN, as `mask::text` hides it: "[IBAN …0189]".
const IBAN: &str = "FR76 3000 6000 0112 3456 7890 189";

fn shown(value: &Value) -> Value {
    super::super::mask::json(value.clone())
}

/// The pure part: a whole value, a list's entries in order, an object's
/// fields, a list's objects by id; several entries masked alike given back
/// another number of times refused; a mark that matches nothing left for
/// `refuse_marks`, which `changed` says.
#[test]
fn what_was_read_masked_is_taken_back_to_what_it_hides() {
    home();
    let notes = json!(format!("Account {IBAN}."));
    assert_eq!(shown(&notes), json!("Account [IBAN …0189]."), "precondition: the IBAN masked");
    assert_eq!(unmasked("notes", &shown(&notes), Some(&shown(&notes)), Some(&notes)).unwrap(), notes, "the whole text given back as read");
    let urls = json!(["https://example.org/a", LINK]);
    assert_eq!(shown(&urls), json!(["https://example.org/a", "[link hidden]"]), "precondition: the link masked");
    let back = |given: Value| unmasked("urls", &given, Some(&shown(&urls)), Some(&urls));
    assert_eq!(back(json!(["https://example.org/a", "[link hidden]", "https://example.org/n"])).unwrap(), json!(["https://example.org/a", LINK, "https://example.org/n"]), "an entry added");
    assert_eq!(back(json!(["[link hidden]", "https://example.org/a"])).unwrap(), json!([LINK, "https://example.org/a"]), "the entries moved");
    assert_eq!(back(json!(["[link hidden]"])).unwrap(), json!([LINK]), "another entry taken out");
    // Two links masked alike: in order when both come back; one alone is not known.
    let two = json!([LINK, "https://example.org/a", LINK_TWO]);
    let both = unmasked("urls", &json!(["[link hidden]", "https://example.org/a", "[link hidden]", "https://example.org/n"]), Some(&shown(&two)), Some(&two)).unwrap();
    assert_eq!(both, json!([LINK, "https://example.org/a", LINK_TWO, "https://example.org/n"]));
    // A new one first: the two masked alike still in the order they were read (review 83 R83-N3).
    let pair = json!([LINK, LINK_TWO]);
    let after_new = unmasked("urls", &json!(["https://example.org/n", "[link hidden]", "[link hidden]"]), Some(&shown(&pair)), Some(&pair)).unwrap();
    assert_eq!(after_new, json!(["https://example.org/n", LINK, LINK_TWO]));
    let one = unmasked("urls", &json!(["https://example.org/a", "[link hidden]"]), Some(&shown(&two)), Some(&two)).unwrap_err();
    assert!(one.contains("which one is meant") && one.contains("Nothing was written"), "{one}");
    // The same link twice: either is the one.
    let same = json!([LINK, LINK]);
    assert_eq!(unmasked("urls", &json!(["[link hidden]"]), Some(&shown(&same)), Some(&same)).unwrap(), json!([LINK]));
    // An object's field, a list's object by its id, another field of it changed.
    let entry = json!({ "id": "a1", "label": "bank", "notes": format!("Account {IBAN}.") });
    let given = json!([{ "id": "b2", "label": "new", "notes": "" }, { "id": "a1", "label": "the bank", "notes": "Account [IBAN …0189]." }]);
    let list = json!([entry.clone(), { "id": "b2", "label": "old", "notes": "" }]);
    let taken = unmasked("entries", &given, Some(&shown(&list)), Some(&list)).unwrap();
    assert_eq!(taken[1], json!({ "id": "a1", "label": "the bank", "notes": format!("Account {IBAN}.") }), "{taken}");
    // A mark read nowhere stays: `changed` refuses it, nothing out.
    assert_eq!(back(json!(["[code hidden]"])).unwrap(), json!(["[code hidden]"]));
    let record: Map<String, Value> = json!({ "urls": urls, "notes": notes }).as_object().unwrap().clone();
    let asked = |given: Value| changed("contact", &record, given.as_object().unwrap());
    assert!(asked(json!({ "urls": shown(&urls), "notes": shown(&notes) })).unwrap().is_empty(), "given back as read: nothing changes");
    let added = asked(json!({ "urls": ["[link hidden]", "https://example.org/a", "https://example.org/n"] })).unwrap();
    assert_eq!(added["urls"], json!([LINK, "https://example.org/a", "https://example.org/n"]));
    for given in [json!({ "urls": ["[code hidden]"] }), json!({ "notes": "Account [IBAN …0189]. Call them." }), json!({ "categories": ["[link hidden]"] })] {
        let refused = asked(given.clone()).unwrap_err();
        assert!(refused.contains("what Sioul hides from agents"), "{given}: {refused}");
    }
}

/// A contact's web addresses and notes (review 82's finding): « [link
/// hidden] » given back in `fields.urls` with a new address keeps the link;
/// notes given back as read beside another field keep the IBAN; notes
/// changed around a mark, two links masked alike given back once, a mark
/// read nowhere: refused, the file as it was.
#[test]
fn a_contact_s_masked_link_and_notes_given_back_keep_what_they_hide() {
    let _home = home_lock();
    home();
    let mut server = server();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let file = book.dir.join("zz-masked-back.vcf");
    let card = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-masked-back\r\nFN:Zz Masked Back\r\nN:Back;Zz Masked;;;\r\nURL:https://example.org/a\r\nURL:{LINK}\r\nNOTE:Account {IBAN}.\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n");
    vdir::write_item(&file, &card).unwrap();
    let uri = "sioul:contact/zz-masked-back";
    let read = call(&mut server, "get_contact", json!({ "contact": uri }))["structuredContent"]["fields"].clone();
    assert_eq!(read["urls"], json!(["https://example.org/a", "[link hidden]"]), "{read}");
    assert_eq!(read["notes"], json!("Account [IBAN …0189]."), "{read}");
    let urls = || sioul_core::contacts::card_fields(&std::fs::read_to_string(&file).unwrap())["urls"].clone();
    // A web address added beside the masked link: the link kept, never « [link hidden] ».
    let added = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "urls": ["https://example.org/a", "[link hidden]", "https://example.org/n"] } }));
    assert_eq!(added["isError"], false, "{added}");
    assert_eq!(urls(), json!(["https://example.org/a", LINK, "https://example.org/n"]));
    assert!(!std::fs::read_to_string(&file).unwrap().contains("hidden"));
    // The whole record read again, given back with the name changed: the notes keep the IBAN.
    let mut whole = call(&mut server, "get_contact", json!({ "contact": uri }))["structuredContent"]["fields"].as_object().unwrap().clone();
    assert_eq!(whole["urls"], json!(["https://example.org/a", "[link hidden]", "https://example.org/n"]));
    whole.insert("name".into(), json!("Zz Masked Again"));
    whole.remove("parts");
    let renamed = call(&mut server, "update_contact", json!({ "contact": uri, "fields": whole }));
    assert_eq!(renamed["isError"], false, "{renamed}");
    let now = std::fs::read_to_string(&file).unwrap();
    assert!(now.contains("FN:Zz Masked Again") && now.contains(&format!("NOTE:Account {IBAN}.")) && now.contains(LINK), "{now}");
    // Refused, nothing written: notes changed around the mark; two links masked alike given back
    // once; a mark read nowhere.
    let two = now.replace("URL:https://example.org/n", &format!("URL:{LINK_TWO}"));
    assert_ne!(two, now, "precondition: the new address's line: {now}");
    vdir::write_item(&file, &two).unwrap();
    for (fields, why) in [
        (json!({ "notes": "Account [IBAN …0189]. Call them first." }), "what Sioul hides from agents"),
        (json!({ "urls": ["https://example.org/a", "[link hidden]"] }), "which one is meant"),
        (json!({ "categories": ["[link hidden]"] }), "what Sioul hides from agents"),
    ] {
        let refused = call(&mut server, "update_contact", json!({ "contact": uri, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains(why), "{fields}: {refused}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), two, "{fields}: nothing written");
    }
    let _ = std::fs::remove_file(&file);
}

/// A task's and an event's notes, with a code masked: given back as read
/// in `notes` beside a change of another field, written with the code kept
/// (they were refused before); words added on other lines, written too; the mark's own line changed,
/// or what hides it taken out, refused. Its titles
/// hold no comma: iCalendar writes one as « \, », and the file is read as text.
#[test]
fn a_task_s_and_an_event_s_notes_given_back_as_read_keep_their_code() {
    let _home = home_lock();
    home();
    let mut server = server();
    let notes = "Door at the back.\nCode: 7319";
    let task = call(&mut server, "add_task", json!({ "title": "Zz masked fetch the keys", "notes": notes }));
    assert_eq!(task["isError"], false, "{task}");
    let task_uri = task["structuredContent"]["uri"].clone();
    let task_file = std::path::PathBuf::from(task["structuredContent"]["file"].as_str().unwrap());
    let read = call(&mut server, "get_task", json!({ "task": task_uri }))["structuredContent"]["fields"]["notes"].as_str().unwrap().to_string();
    assert!(read.contains("[code hidden]") && !read.contains("7319"), "precondition: {read}");
    let ics = || std::fs::read_to_string(&task_file).unwrap().replace("\r\n ", "");
    let renamed = call(&mut server, "update_task", json!({ "task": task_uri, "title": "Zz masked fetch the keys early", "notes": read }));
    assert_eq!(renamed["isError"], false, "{renamed}");
    assert!(ics().contains("Zz masked fetch the keys early") && ics().contains("7319") && !ics().contains("hidden"), "{}", ics());
    let fielded = call(&mut server, "update_task", json!({ "task": task_uri, "fields": { "title": "Zz masked the keys", "notes": read } }));
    assert_eq!(fielded["isError"], false, "{fielded}");
    assert!(ics().contains("Zz masked the keys") && ics().contains("7319"), "{}", ics());
    let before = ics();
    let refused = call(&mut server, "update_task", json!({ "task": task_uri, "notes": read.replace("Code: [code hidden]", "For the door: [code hidden]") }));
    assert!(refused["isError"] == true && text(&refused).contains("what Sioul hides from agents"), "{refused}");
    assert_eq!(ics(), before, "nothing written");
    // The line above the code taken out: still hidden by its own label. Its label alone on a line, taken out: refused.
    let apart = "The door.\nYour access code:\n7319";
    let file_as = |notes: &str| vdir::write_item(&task_file, &sioul_core::tasks::apply(&std::fs::read_to_string(&task_file).unwrap(), &sioul_core::tasks::TaskEdit { notes: notes.into(), ..sioul_core::tasks::TaskEdit::of(&sioul_core::tasks::all(&jiff::tz::TimeZone::system()).into_iter().find(|t| std::path::Path::new(&t.key) == task_file).unwrap()) }, &jiff::tz::TimeZone::system(), &sioul_core::zone::now()).unwrap()).unwrap();
    file_as(apart);
    let shown = call(&mut server, "get_task", json!({ "task": task_uri }))["structuredContent"]["notes"].as_str().unwrap().to_string();
    assert!(!shown.contains("7319"), "precondition: {shown}");
    let bared = call(&mut server, "update_task", json!({ "task": task_uri, "notes": shown.replace("Your access code:\n", "") }));
    assert!(bared["isError"] == true && ics().contains("Your access code:"), "{bared}");
    file_as(notes);
    // Words added beside it: written, the code kept and still hidden.
    let beside = call(&mut server, "update_task", json!({ "task": task_uri, "notes": format!("{read}\nBring a torch.") }));
    assert_eq!(beside["isError"], false, "{beside}");
    assert!(ics().contains("7319") && ics().contains("Bring a torch.") && !ics().contains("hidden"), "{}", ics());
    // An event: its notes given back as read beside a new place.
    let event = call(&mut server, "add_event", json!({ "title": "Zz masked keys", "start": "2026-12-03T09:30", "end": "2026-12-03T10:00", "notes": notes }));
    assert_eq!(event["isError"], false, "{event}");
    let event_uri = event["structuredContent"]["uri"].clone();
    let event_file = std::path::PathBuf::from(event["structuredContent"]["file"].as_str().unwrap());
    let read = call(&mut server, "get_event", json!({ "event": event_uri }))["structuredContent"]["fields"]["notes"].as_str().unwrap().to_string();
    assert!(read.contains("[code hidden]"), "precondition: {read}");
    let moved = call(&mut server, "update_event", json!({ "event": event_uri, "location": "Zz the hall", "notes": read }));
    assert_eq!(moved["isError"], false, "{moved}");
    let event_text = std::fs::read_to_string(&event_file).unwrap().replace("\r\n ", "");
    assert!(event_text.contains("Zz the hall") && event_text.contains("7319") && !event_text.contains("hidden"), "{event_text}");
    let _ = call(&mut server, "delete_task", json!({ "task": task_uri }));
    let _ = call(&mut server, "delete_event", json!({ "event": event_uri }));
}

/// A paper's notes with an IBAN (masked as read): given back as the named
/// argument `notes`, refused before anything runs (they were written over
/// the IBAN before); given back in `fields` beside a new title, the IBAN
/// kept; a tag masked given back beside a new one, kept. A new draft's body
/// holding a mark: refused, as it hides nothing.
#[test]
fn a_mark_outside_fields_is_refused_and_a_paper_keeps_its_iban() {
    use sioul_core::papers::{Kind, MANIFEST, Paper, Wallet};
    let _home = home_lock();
    home();
    let mut server = server();
    let places = session().config.places().expect("the lists' places");
    let sample = Paper { id: "zz-masked-paper".into(), kind: Kind::Procuration, title: "Zz masked, the account".into(), notes: format!("Account {IBAN}."), tags: vec!["bank".into(), IBAN.into()], ..Paper::default() };
    Wallet::change_at(&places, |w| w.put(sample.clone())).unwrap();
    let list = places.records.join(MANIFEST);
    let paper = "sioul:paper/zz-masked-paper";
    let read = call(&mut server, "get_paper", json!({ "paper": paper }))["structuredContent"]["fields"].clone();
    assert_eq!((read["notes"].clone(), read["tags"].clone()), (json!("Account [IBAN …0189]."), json!(["bank", "[IBAN …0189]"])), "{read}");
    let before = std::fs::read_to_string(&list).unwrap();
    let refused = call(&mut server, "update_paper", json!({ "paper": paper, "notes": read["notes"] }));
    assert!(refused["isError"] == true && text(&refused).contains("what Sioul hides from agents") && text(&refused).contains("Nothing was written"), "{refused}");
    assert_eq!(std::fs::read_to_string(&list).unwrap(), before, "nothing written");
    let fielded = call(&mut server, "update_paper", json!({ "paper": paper, "fields": { "notes": read["notes"], "title": "Zz masked, the account again", "tags": ["[IBAN …0189]", "bank", "papers"] } }));
    assert_eq!(fielded["isError"], false, "{fielded}");
    let kept = Wallet::load_at(&places).unwrap().papers.into_iter().find(|p| p.id == "zz-masked-paper").unwrap();
    assert_eq!((kept.title.as_str(), kept.notes.clone(), kept.tags.clone()), ("Zz masked, the account again", format!("Account {IBAN}."), vec![IBAN.to_string(), "bank".to_string(), "papers".to_string()]));
    Wallet::change_at(&places, |w| w.remove("zz-masked-paper")).unwrap();
    // A new draft's text: a mark there hides nothing of the person's; refused before it is made.
    let drafted = call(&mut server, "draft_message", json!({ "to": ["office@example.org"], "subject": "Zz masked", "body": "Here it is: [code hidden]." }));
    assert!(drafted["isError"] == true && text(&drafted).contains("what Sioul hides from agents"), "{drafted}");
}

/// An external invoice's note holding an IBAN (review 83 R83-1): given back
/// as `external_invoices` read it, masked, beside a project tied, the note
/// keeps the IBAN (it was written as « [IBAN …0189] » over the person's
/// words); changed around the mark, refused, nothing written.
#[test]
fn an_external_invoice_s_note_given_back_masked_keeps_its_iban() {
    let _home = home_lock();
    home();
    let mut server = server();
    let folder = sioul_core::invoice::folder();
    let set = sioul_core::extensions::reply::refresh_reply(
        &json!({ "invoices": { "id": "invoices", "name": "Invoices", "customers": "customers", "items": [
            { "id": "zz-9", "number": "ZZ-0099", "state": "late", "date": "2026-11-20", "currency": "EUR", "total": "120.00", "customer": "c-9", "customer_name": "North Studio" }
        ] } })
        .to_string(),
    )
    .unwrap()
    .invoices
    .unwrap();
    sioul_core::invoice::external::take_in(&folder, "zz-masked", &set, &std::collections::BTreeMap::new()).unwrap();
    let address = sioul_core::invoice::external::address("zz-masked", &sioul_core::invoice::external::key("zz-masked", "zz-9"));
    let note = format!("Paid from {IBAN}.");
    let first = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "note": note } }));
    assert_eq!(first["isError"], false, "{first}");
    let read = call(&mut server, "external_invoices", json!({ "address": address }))["structuredContent"]["fields"].clone();
    assert_eq!(read["note"], json!("Paid from [IBAN …0189]."), "precondition: the IBAN masked: {read}");
    let stored = || sioul_core::invoice::lives::Lives::load(&folder).notes.get(&address).cloned().unwrap_or_default();
    let tied = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "note": read["note"], "project": "sioul:project/housing" } }));
    assert_eq!(tied["isError"], false, "{tied}");
    assert_eq!(stored(), note, "the note as the person wrote it, never the mask");
    let refused = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "note": "Paid from [IBAN …0189], twice." } }));
    assert!(refused["isError"] == true && text(&refused).contains("what Sioul hides from agents"), "{refused}");
    assert_eq!(stored(), note, "nothing written");
    sioul_core::invoice::external::forget(&folder, "zz-masked");
}

/// Every writing tool that takes `fields` checks them for marks itself
/// (`tools::FIELDS_CHECKED`, its fields through `fields::changed`); any other
/// tool's `fields` holding a mark is refused before it runs (review 83 R83-1).
#[test]
fn a_tool_s_fields_are_checked_for_marks_or_refused() {
    use super::super::tools::{FIELDS_CHECKED, all, marks_refused};
    for tool in all().filter(|t| t.writes && (t.schema)()["properties"].get("fields").is_some()) {
        assert!(FIELDS_CHECKED.contains(&tool.name), "{}: its fields go through fields::changed, then it joins FIELDS_CHECKED", tool.name);
    }
    for name in FIELDS_CHECKED {
        assert!(all().any(|t| t.name == *name), "{name}: no such tool");
    }
    let given: Map<String, Value> = json!({ "fields": { "note": "Paid from [IBAN …0189]." } }).as_object().unwrap().clone();
    assert!(marks_refused("update_external_invoice", &given).is_none(), "left to the tool, which takes it back");
    assert!(marks_refused("a_tool_not_listed", &given).is_some_and(|why| why.contains("what Sioul hides from agents")), "refused before it runs");
    // A selector is left to its tool, which matches the real text (review 83 R83-N2).
    let selector: Map<String, Value> = json!({ "of": "sioul:task/zz", "item": "Call [code hidden]", "state": "done" }).as_object().unwrap().clone();
    assert!(marks_refused("check_item", &selector).is_none(), "check_item's item names, never writes");
}

/// Two sign-in links of a task's `links`, masked alike (review 83 R83-2):
/// the first taken out and the second relabelled, it was written as the
/// first link under the second's label, the second gone. Now an object that
/// matches no read entry whole is taken as given, never by its place: its
/// mark refused, nothing written; reordered as well, refused; an object
/// given with its `id` is still taken back by it.
#[test]
fn an_entry_changed_never_takes_another_s_hidden_value_by_its_place() {
    home();
    let links = json!([{ "uri": LINK, "label": "Facture", "rel": "" }, { "uri": LINK_TWO, "label": "Payer", "rel": "" }]);
    assert_eq!((shown(&links)[0]["uri"].clone(), shown(&links)[1]["uri"].clone()), (json!("[link hidden]"), json!("[link hidden]")), "precondition: both masked alike");
    let renamed = json!([{ "uri": "[link hidden]", "label": "Payer en ligne", "rel": "" }]);
    assert_eq!(unmasked("links", &renamed, Some(&shown(&links)), Some(&links)).unwrap(), renamed, "as given, never the first link by its place");
    let record: Map<String, Value> = json!({ "links": links }).as_object().unwrap().clone();
    let asked = |given: Value| changed("task", &record, json!({ "links": given }).as_object().unwrap());
    let refused = asked(renamed).unwrap_err();
    assert!(refused.contains("what Sioul hides from agents"), "{refused}");
    let swapped = json!([{ "uri": "[link hidden]", "label": "Payer en ligne", "rel": "" }, { "uri": "[link hidden]", "label": "Facture", "rel": "" }]);
    assert!(asked(swapped).unwrap_err().contains("what Sioul hides from agents"), "never the first link twice");
    // Given back as read, beside a new one: kept, in order.
    let kept = asked(json!([shown(&links)[0].clone(), shown(&links)[1].clone(), { "uri": "https://example.org/n", "label": "New", "rel": "" }])).unwrap();
    assert_eq!(kept["links"], json!([links[0].clone(), links[1].clone(), { "uri": "https://example.org/n", "label": "New", "rel": "" }]));
    // An object with its id: taken back by it, once.
    let with_ids = json!([{ "id": "l1", "uri": LINK, "label": "Facture" }, { "id": "l2", "uri": LINK_TWO, "label": "Payer" }]);
    let by_id = unmasked("entries", &json!([{ "id": "l2", "uri": "[link hidden]", "label": "Payer en ligne" }]), Some(&shown(&with_ids)), Some(&with_ids)).unwrap();
    assert_eq!(by_id, json!([{ "id": "l2", "uri": LINK_TWO, "label": "Payer en ligne" }]));
}

/// A card changed on another device between `Loaded::read` and the file's
/// read that the write goes over (review 83 R83-6): `update_contact`'s guard
/// says so, and the write is refused rather than built from the older card;
/// the same text says nothing.
#[test]
fn a_card_changed_between_its_two_reads_is_never_written_back() {
    let _home = home_lock();
    home();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let path = book.dir.join("zz-two-reads.vcf");
    let before = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-two-reads\r\nFN:Zz Two Reads\r\nN:Reads;Zz Two;;;\r\nTEL;TYPE=cell:+33 6 00 00 00 01\r\nEND:VCARD\r\n";
    let read = sioul_core::contacts::of_text(&path, before, &book).expect("a card");
    assert!(!super::super::contacts::changed_since_read(&path, before, &book, &read), "the same text: nothing changed");
    let synced = before.replace("+33 6 00 00 00 01", "+33 6 00 00 00 02");
    assert!(super::super::contacts::changed_since_read(&path, &synced, &book, &read), "another device's number came in between: refused");
    assert!(!super::super::contacts::changed_since_read(&path, "not a card", &book, &read), "a text that reads as no card says nothing");
}
