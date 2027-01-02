// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! External invoices on invented data: their bytes, their amounts, their
//! words, what a refresh keeps and lets go.

use super::*;
use crate::extensions::reply::refresh_reply;
use serde_json::json;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-external-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn item(id: &str, changes: serde_json::Value) -> serde_json::Value {
    let mut one = json!({
        "id": id,
        "number": format!("F-2026-{id}"),
        "state": "upcoming",
        "date": "2026-11-20",
        "due": "2026-12-20",
        "currency": "EUR",
        "total": "120.00",
        "before_tax": "100.00",
        "tax": "20.00",
        "left": "120.00",
        "customer": "cust-7",
        "customer_name": "Marie Exemple",
        "lines": [{ "label": "Massage", "quantity": "2", "unit_price": "50.000000", "vat": "FR_200", "amount": "100.00" }],
        "file": { "url": format!("https://app.example.org/files/{id}.pdf"), "name": format!("F-2026-{id}.pdf") },
        "updated": "2026-11-20T10:00:00Z"
    });
    for (key, value) in changes.as_object().unwrap() {
        one[key] = value.clone();
    }
    one
}

fn set(items: Vec<serde_json::Value>, extra: serde_json::Value) -> InvoiceSet {
    let mut set = json!({ "id": "invoices", "name": "Invoices", "customers": "customers", "items": items });
    for (key, value) in extra.as_object().unwrap() {
        set[key] = value.clone();
    }
    refresh_reply(&json!({ "invoices": set }).to_string()).unwrap().invoices.unwrap()
}

fn pdf(text: &str) -> Vec<u8> {
    format!("%PDF-1.7\n{text}\n%%EOF\n").into_bytes()
}

/// The same record on two devices is the same bytes: what the service said,
/// in one order, the customer as its card's mark, nothing of the device.
#[test]
fn a_record_s_bytes_are_the_same_on_every_device() {
    let one = set(vec![item("1001", json!({}))], json!({}));
    let record = Record::of("ledger", &one, &one.items[0]);
    assert_eq!(record.bytes().unwrap(), Record::of("ledger", &one, &one.items[0]).bytes().unwrap());
    assert_eq!(record.key, key("ledger", "1001"));
    assert!(valid_key(&record.key) && record.key != key("ledger", "1002") && record.key != key("books", "1001"));
    let text = String::from_utf8(record.bytes().unwrap()).unwrap();
    assert!(text.starts_with("format = 1\nextension = \"ledger\"\nid = \"1001\"\n"), "{text}");
    assert!(!text.contains("cust-7"), "the customer's id is never written as it is: {text}");
    assert_eq!(record.customer, crate::extensions::person_mark("ledger", "customers", "cust-7"));
    assert!(!text.contains("key"), "the key is the file's name alone");
    // Written on two devices: the same bytes in each folder.
    let (a, b) = (dir("device-a"), dir("device-b"));
    let files: BTreeMap<String, Vec<u8>> = [("1001".to_string(), pdf("one"))].into();
    take_in(&a, "ledger", &one, &files).unwrap();
    take_in(&b, "ledger", &one, &files).unwrap();
    let read = |d: &Path| std::fs::read(d.join("external/ledger").join(format!("{}.toml", record.key))).unwrap();
    assert_eq!(read(&a), read(&b));
    // An address names it, and nothing else.
    assert_eq!(parse_address(&record.address()), Some(("ledger".to_string(), record.key.clone())));
    for other in ["sioul:invoice/2026-001", "sioul:external-invoice/ledger/xyz", "sioul:external-invoice/Ledger/0123456789abcdef0123456789abcdef", "sioul:external-invoice/ledger"] {
        assert_eq!(parse_address(other), None, "{other}");
    }
    for d in [a, b] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn amounts_are_read_to_the_cent() {
    assert_eq!(cents("120.00"), Some(12_000));
    assert_eq!(cents("120"), Some(12_000));
    assert_eq!(cents("0.5"), Some(50));
    assert_eq!(cents("41.666667"), Some(4_167), "rounded half away from zero");
    assert_eq!(cents("41.664"), Some(4_166));
    assert_eq!(cents("-12.505"), Some(-1_251));
    assert_eq!(cents("1,5"), None);
    assert_eq!(cents(""), None);
}

#[test]
fn vat_codes_map_to_en_16931_categories() {
    assert_eq!(vat_category("FR_200"), Some(("S", 2_000)));
    assert_eq!(vat_category("FR_55"), Some(("S", 550)));
    assert_eq!(vat_category("FR_21"), Some(("S", 210)));
    assert_eq!(vat_category("FR_0"), Some(("Z", 0)));
    assert_eq!(vat_category("exempt"), Some(("E", 0)));
    assert_eq!(vat_category("intracom_21"), Some(("K", 0)));
    assert_eq!(vat_category("extracom"), Some(("G", 0)));
    assert_eq!(vat_category("crossborder_reverse_charge"), Some(("AE", 0)));
    for unknown in ["", "special", "FRA_200", "FR_x", "FR_20000"] {
        assert_eq!(vat_category(unknown), None, "{unknown}");
    }
}

/// Sioul's calm words: a service's "late" reads "not paid yet".
#[test]
fn where_it_stands_is_said_calmly() {
    let with = |changes: serde_json::Value| {
        let one = set(vec![item("1", changes)], json!({}));
        status(&Record::of("ledger", &one, &one.items[0]))
    };
    assert_eq!(with(json!({ "state": "late" })), "unpaid");
    assert_eq!(with(json!({ "state": "upcoming" })), "unpaid");
    assert_eq!(with(json!({ "state": "paid" })), "paid");
    assert_eq!(with(json!({ "state": "partially_paid" })), "partly-paid");
    assert_eq!(with(json!({ "state": "cancelled" })), "cancelled");
    assert_eq!(with(json!({ "state": "archived", "paid": true })), "paid");
    // A state that does not say it waits for payment is never said "not paid yet" (the review of 15 December 2026, N3).
    for other in ["archived", "incomplete", "proforma", "partially_cancelled", "estimate_pending"] {
        assert_eq!(with(json!({ "state": other })), "other", "{other}");
    }
    assert_eq!(with(json!({ "draft": true, "state": "draft" })), "draft");
    assert_eq!(with(json!({ "kind": "credit-note", "state": "credit_note" })), "credit-note");
}

/// A whole read lets go of what the service no longer has: a draft removed,
/// a numbered invoice marked, never removed; a read that is not whole lets
/// nothing go; an item the service says deleted goes as a whole read's would.
#[test]
fn what_the_service_no_longer_has_is_let_go_by_the_rules() {
    let d = dir("let-go");
    let files: BTreeMap<String, Vec<u8>> = [("1001".to_string(), pdf("one"))].into();
    let first = set(vec![item("1001", json!({})), item("d-1", json!({ "draft": true, "number": null, "file": null })), item("1999", json!({ "date": "2024-06-01", "file": null }))], json!({}));
    let taken = take_in(&d, "ledger", &first, &files).unwrap();
    assert_eq!((taken.written, taken.files), (3, 1));
    assert_eq!(of_extension(&d, "ledger").len(), 3);
    // Not whole: nothing goes.
    let partial = set(vec![], json!({ "period": { "from": "2025-01-01", "until": "2026-12-14" } }));
    let taken = take_in(&d, "ledger", &partial, &BTreeMap::new()).unwrap();
    assert_eq!((taken.removed, taken.marked_gone), (0, 0));
    assert_eq!(of_extension(&d, "ledger").len(), 3);
    // Whole, both missing: the draft removed, the invoice kept and marked; the one before the period untouched.
    let whole = set(vec![], json!({ "period": { "from": "2025-01-01", "until": "2026-12-14" }, "whole": true }));
    let taken = take_in(&d, "ledger", &whole, &BTreeMap::new()).unwrap();
    assert_eq!((taken.removed, taken.marked_gone), (1, 1));
    let kept = of_extension(&d, "ledger");
    assert_eq!(kept.len(), 2);
    let numbered = kept.iter().find(|r| r.id == "1001").unwrap();
    assert!(numbered.gone && kept_file_matches(&d, numbered), "marked, its file kept");
    assert!(!kept.iter().find(|r| r.id == "1999").unwrap().gone, "outside the period read: untouched");
    // Back at the service: no longer marked.
    take_in(&d, "ledger", &set(vec![item("1001", json!({}))], json!({})), &BTreeMap::new()).unwrap();
    assert!(!find(&d, "ledger", &key("ledger", "1001")).unwrap().gone);
    // `listed` keeps what an earlier page handed; `gone` removes a draft whatever the period.
    take_in(&d, "ledger", &set(vec![item("d-2", json!({ "draft": true, "number": null, "file": null }))], json!({})), &BTreeMap::new()).unwrap();
    let paged = set(vec![], json!({ "period": { "from": "2025-01-01", "until": "2026-12-14" }, "whole": true, "listed": ["1001", "d-2"] }));
    let taken = take_in(&d, "ledger", &paged, &BTreeMap::new()).unwrap();
    assert_eq!((taken.removed, taken.marked_gone), (0, 0), "every one listed");
    let taken = take_in(&d, "ledger", &set(vec![], json!({ "gone": ["d-2"] })), &BTreeMap::new()).unwrap();
    assert_eq!(taken.removed, 1);
    let _ = std::fs::remove_dir_all(d);
}

/// A file not fetched: the one kept before stays; none kept, it is wanted
/// again; a draft keeps none; a file that is not a PDF is not kept.
#[test]
fn a_file_not_fetched_is_wanted_again() {
    let d = dir("files");
    let one = set(vec![item("1001", json!({}))], json!({}));
    let taken = take_in(&d, "ledger", &one, &BTreeMap::new()).unwrap();
    assert_eq!(taken.wanted, vec!["1001".to_string()]);
    assert!(wants_file(&d, "ledger", &one.items[0]));
    let not_pdf: BTreeMap<String, Vec<u8>> = [("1001".to_string(), b"<html>expired</html>".to_vec())].into();
    assert_eq!(take_in(&d, "ledger", &one, &not_pdf).unwrap().wanted, vec!["1001".to_string()], "not a PDF: not kept");
    let files: BTreeMap<String, Vec<u8>> = [("1001".to_string(), pdf("one"))].into();
    let taken = take_in(&d, "ledger", &one, &files).unwrap();
    assert!(taken.wanted.is_empty() && taken.files == 1);
    assert!(!wants_file(&d, "ledger", &one.items[0]), "kept for this change");
    let record = find(&d, "ledger", &key("ledger", "1001")).unwrap();
    assert_eq!(record.file_sha256, crate::invoice::kept::sha256(&pdf("one")));
    // Fetched again, the same bytes: nothing written; not fetched at all: the kept one stays.
    let taken = take_in(&d, "ledger", &one, &files).unwrap();
    assert_eq!((taken.files, taken.written, taken.unchanged), (0, 0, 1));
    let taken = take_in(&d, "ledger", &one, &BTreeMap::new()).unwrap();
    assert!(taken.wanted.is_empty() && taken.unchanged == 1, "the kept file stays: the record's bytes unchanged");
    // Changed at the service since: wanted again, the kept file staying meanwhile.
    let changed = set(vec![item("1001", json!({ "updated": "2026-11-21T09:00:00Z" }))], json!({}));
    assert!(wants_file(&d, "ledger", &changed.items[0]));
    assert_eq!(take_in(&d, "ledger", &changed, &BTreeMap::new()).unwrap().wanted, vec!["1001".to_string()]);
    assert!(kept_file_matches(&d, &find(&d, "ledger", &key("ledger", "1001")).unwrap()));
    // Not fetched then either: wanted at each refresh, until the file of that change is kept.
    assert!(wants_file(&d, "ledger", &changed.items[0]), "the record is of the change, its file is not");
    assert_eq!(take_in(&d, "ledger", &changed, &BTreeMap::new()).unwrap().wanted, vec!["1001".to_string()]);
    assert_eq!(without_file(&d, "ledger"), vec!["1001".to_string()]);
    // Handed without a link to its file: the one kept stays, still of the change before.
    let unlinked = set(vec![item("1001", json!({ "updated": "2026-11-21T09:00:00Z", "file": null }))], json!({}));
    take_in(&d, "ledger", &unlinked, &BTreeMap::new()).unwrap();
    assert!(kept_file_matches(&d, &find(&d, "ledger", &key("ledger", "1001")).unwrap()), "never lost for a link not given");
    assert!(wants_file(&d, "ledger", &changed.items[0]));
    let files: BTreeMap<String, Vec<u8>> = [("1001".to_string(), pdf("two"))].into();
    assert!(take_in(&d, "ledger", &changed, &files).unwrap().wanted.is_empty());
    assert!(!wants_file(&d, "ledger", &changed.items[0]) && without_file(&d, "ledger").is_empty());
    // A draft has no file to fetch.
    let draft = set(vec![item("d-1", json!({ "draft": true }))], json!({}));
    assert!(!wants_file(&d, "ledger", &draft.items[0]));
    assert!(take_in(&d, "ledger", &draft, &files).unwrap().wanted.is_empty());
    let _ = std::fs::remove_dir_all(d);
}

/// An older Sioul reads only the invoices' folder's top files: it never
/// takes an external invoice for one of its own.
#[test]
fn an_older_sioul_sees_no_external_invoice() {
    let d = dir("older");
    let one = set(vec![item("1001", json!({}))], json!({}));
    take_in(&d, "ledger", &one, &[("1001".to_string(), pdf("one"))].into()).unwrap();
    assert!(crate::invoice::records_in(&d).is_empty() && crate::invoice::all_in(&d).is_empty());
    assert_eq!(all_in(&d).len(), 1);
    let _ = std::fs::remove_dir_all(d);
}

/// Sioul never gives a number an external invoice holds, and says when its
/// pattern can give numbers of the service's shape.
#[test]
fn sioul_s_numbering_never_gives_a_service_s_number() {
    use crate::invoice::series::{self, Pattern, Reset};
    let d = dir("numbers");
    let one = set(vec![item("x", json!({ "number": "2026-004", "date": "2026-11-20" }))], json!({}));
    take_in(&d, "ledger", &one, &BTreeMap::new()).unwrap();
    let pattern = Pattern::parse("{YYYY}-{N:3}", Reset::Yearly).unwrap();
    let day: jiff::civil::Date = "2026-12-01".parse().unwrap();
    assert_eq!(series::next(&pattern, day, &series::Journal::default(), &[], &BTreeMap::new()).0, "2026-001", "without the guard");
    assert_eq!(series::next(&pattern, day, &series::Journal::default(), &taken_numbers(&d), &BTreeMap::new()).0, "2026-005");
    assert_eq!(crate::invoice::numbers_taken(&d).len(), 1);
    assert_eq!(overlaps(&pattern, &all_in(&d)), Some("2026-004".to_string()));
    let other = Pattern::parse("S-{YYYY}-{N:4}", Reset::Yearly).unwrap();
    assert_eq!(overlaps(&other, &all_in(&d)), None);
    let _ = std::fs::remove_dir_all(d);
}

/// A record a newer Sioul wrote is left as it is.
#[test]
fn a_newer_record_is_left_as_it_is() {
    let d = dir("newer");
    let one = set(vec![item("1001", json!({}))], json!({}));
    take_in(&d, "ledger", &one, &BTreeMap::new()).unwrap();
    let path = d.join("external/ledger").join(format!("{}.toml", key("ledger", "1001")));
    let text = std::fs::read_to_string(&path).unwrap().replace("format = 1", "format = 2");
    std::fs::write(&path, &text).unwrap();
    let changed = set(vec![item("1001", json!({ "state": "paid" }))], json!({}));
    assert_eq!(take_in(&d, "ledger", &changed, &BTreeMap::new()).unwrap().newer, 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    let _ = std::fs::remove_dir_all(d);
}

/// The person's client, tied in the client's tie files: the index finds the
/// invoice from the client's side; another client tied before is untied
/// (one client an invoice); untied again, nothing is left.
#[test]
fn a_client_is_tied_in_the_client_s_tie_files() {
    use crate::clients::door::Memory;
    use crate::clients::record::{self, Billing};
    use crate::clients::ties::{Index, Sources};
    let door = Memory::new();
    let marie = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
    let jean = record::make(&door, "Jean Exemple", &[], Billing::default()).unwrap();
    let one = set(vec![item("1001", json!({}))], json!({}));
    let r = Record::of("ledger", &one, &one.items[0]);
    let index = |door: &Memory| Index::build(door, &record::list(door).unwrap().items, &Sources::default());
    tie_client(&door, &r, &jean.id, &[]).unwrap();
    assert_eq!(index(&door).clients_of(&r.address()).into_iter().map(|(c, _)| c).collect::<Vec<_>>(), vec![jean.id.clone()]);
    tie_client(&door, &r, &marie.id, std::slice::from_ref(&jean.id)).unwrap();
    assert_eq!(index(&door).clients_of(&r.address()).into_iter().map(|(c, _)| c).collect::<Vec<_>>(), vec![marie.id.clone()], "one client an invoice");
    assert!(untie_client(&door, &r, &marie.id).unwrap());
    assert!(index(&door).clients_of(&r.address()).is_empty());
    assert!(client_tie_file(&marie.id, &r.address()).ends_with(format!("{}.toml", crate::clients::ties::tie_name(&crate::clients::address::client_uri(&marie.id), &r.address()))));
}

/// An external invoice's address reads as an invoice in Sioul's links.
#[test]
fn an_external_invoice_s_address_is_an_invoice_s() {
    assert_eq!(crate::links::kind_of(&address("ledger", &key("ledger", "1001"))), crate::links::Kind::Invoice);
}

/// What is kept without its file, in the order of the service's numbers: no
/// draft, nothing the service no longer has, nothing whose file came.
#[test]
fn the_invoices_without_their_file_are_named_in_order() {
    let d = dir("without-file");
    let all = set(vec![item("1001", json!({})), item("999", json!({})), item("1002", json!({})), item("d-1", json!({ "draft": true, "number": null, "file": null })), item("998", json!({}))], json!({}));
    let files: BTreeMap<String, Vec<u8>> = [("1001".to_string(), pdf("one"))].into();
    take_in(&d, "ledger", &all, &files).unwrap();
    assert_eq!(without_file(&d, "ledger"), ["998", "999", "1002"]);
    take_in(&d, "ledger", &set(Vec::new(), json!({ "gone": ["998"] })), &BTreeMap::new()).unwrap();
    assert_eq!(without_file(&d, "ledger"), ["999", "1002"], "one no longer at the service is asked no more");
    assert!(without_file(&d, "books").is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

/// An invoice the service gives no file for: asked for while the service may
/// still be making it, then once every four weeks, at once when the service
/// changes it, and no more remembered once a link comes.
#[test]
fn an_invoice_the_service_gives_no_file_for_is_asked_for_rarely() {
    let d = dir("no-file");
    let (day, start) = (86_400, 1_795_000_000);
    let mut notes: BTreeMap<String, NoFile> = BTreeMap::new();
    let hand = |items: Vec<serde_json::Value>, now: i64, notes: &mut BTreeMap<String, NoFile>| {
        let handed = set(items, json!({}));
        take_in(&d, "ledger", &handed, &BTreeMap::new()).unwrap();
        *notes = no_files(notes, &handed, &without_file(&d, "ledger"), now);
    };
    let bare = |updated: &str| item("1001", json!({ "file": null, "updated": updated }));
    let first = "2026-11-10T09:00:00Z";
    hand(vec![bare(first), item("1002", json!({})), item("d-1", json!({ "draft": true, "number": null, "file": null }))], start, &mut notes);
    assert_eq!(notes.keys().collect::<Vec<_>>(), ["1001"], "one with a link is only not fetched, and a draft keeps no file");
    assert!(!notes["1001"].rests(start + 3600), "its PDF may still be in the making");
    hand(vec![bare(first)], start + 2 * day, &mut notes);
    assert!(notes["1001"].rests(start + 2 * day + 3600), "asked at each refresh no longer");
    hand(vec![], start + 20 * day, &mut notes);
    assert!(notes["1001"].rests(start + 29 * day), "not handed: as it was");
    assert!(!notes["1001"].rests(start + 30 * day), "four weeks later: asked");
    hand(vec![bare(first)], start + 30 * day, &mut notes);
    assert!(notes["1001"].rests(start + 31 * day), "answered the same: four weeks more");
    assert!(!notes["1001"].rests(start), "a clock set back");
    hand(vec![bare("2026-12-20T09:00:00Z")], start + 32 * day, &mut notes);
    assert!(!notes["1001"].rests(start + 32 * day + 3600), "changed at the service: from the beginning");
    hand(vec![item("1001", json!({}))], start + 33 * day, &mut notes);
    assert!(notes.is_empty(), "a link came: an invoice as any other");
    let _ = std::fs::remove_dir_all(&d);
}
