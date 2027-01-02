// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::invoice::all::{self, Word as Same};
use crate::invoice::filed::{Offer, Outcome, set_fields};
use crate::invoice::life::{self, NotIssued, Numbering, Steps};
use crate::invoice::series::{Journal, Last, Reset};
use crate::invoice::{external, samples, save_draft};
use crate::words::Words;
use std::path::PathBuf;

const NOW: i64 = 1_800_000_000_000;
const SHOP: (&str, &str) = ("Exemple Fournitures", "404833048");
const ME: (&str, &str) = ("Studio Exemple", "732829320");

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-elsewhere-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn day() -> Date {
    "2026-12-01".parse().unwrap()
}

/// The settings of someone whose SIRET is the older key's.
fn settings() -> InvoiceSettings {
    InvoiceSettings { siret: format!("{}00074", ME.1), ids: Vec::new(), ..samples::french("franchise", true) }
}

fn xml(number: &str, seller: (&str, &str), buyer: (&str, &str)) -> Vec<u8> {
    let party = |tag: &str, (name, siren): (&str, &str)| format!("<{tag}><Party><PartyLegalEntity><RegistrationName>{name}</RegistrationName><CompanyID schemeID=\"0002\">{siren}</CompanyID></PartyLegalEntity></Party></{tag}>");
    format!(
        "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"><ID>{number}</ID><IssueDate>2026-11-05</IssueDate><InvoiceTypeCode>380</InvoiceTypeCode><DocumentCurrencyCode>EUR</DocumentCurrencyCode>{}{}<LegalMonetaryTotal><TaxInclusiveAmount currencyID=\"EUR\">120.00</TaxInclusiveAmount><PayableAmount currencyID=\"EUR\">120.00</PayableAmount></LegalMonetaryTotal></Invoice>",
        party("AccountingSupplierParty", seller),
        party("AccountingCustomerParty", buyer)
    )
    .into_bytes()
}

/// Filed on `device`, by someone whose settings are `s`.
fn put(dir: &Path, device: &str, bytes: &[u8], s: &InvoiceSettings) -> String {
    match filed::file(dir, device, &Offer { bytes, name: "facture", ..Offer::default() }, s, &Words::builtin(), day(), NOW).unwrap() {
        Outcome::Filed(address) => address,
        other => panic!("{other:?}"),
    }
}

fn numbers(dir: &Path, s: &InvoiceSettings) -> Vec<String> {
    held(dir, s, &[]).unwrap().into_iter().map(|h| h.number).collect()
}

fn draft(dir: &Path) -> String {
    let mut draft = samples::without_xml().invoice;
    (draft.number, draft.date) = (String::new(), String::new());
    save_draft(dir, &draft).unwrap().draft
}

fn issue(dir: &Path, id: &str) -> Result<Invoice, NotIssued> {
    let here = Numbering { device: "desk".into(), ..Numbering::default() };
    let time = dir.join("time");
    life::issue_as_read(dir, id, &crate::invoice::draft_revision(dir, id), &settings(), day(), &here, &Steps { time: Some(&time), ..Steps::default() }, &Translator::new("en"))
}

/// A number given elsewhere, far or near, never moves Sioul's series nor is
/// announced as missing.
#[test]
fn a_filed_number_never_moves_the_series() {
    let dir = dir("far");
    for number in ["2026-9999", "2026-18446744073709551615", "2026-002"] {
        put(&dir, "desk", &xml(number, ME, SHOP), &settings());
    }
    assert_eq!(issue(&dir, &draft(&dir)).unwrap().number, "2026-001");
    let journal = Journal::load(&dir);
    assert_eq!(journal.series["2026-{N:3}"].last, 1);
    assert!(crate::invoice::missing_in(&dir, &settings(), &crate::invoice::records_in(&dir)).unwrap().is_empty());
}

/// The next number held elsewhere: issuing stops, in words, and nothing is
/// written; each of the two answers opens it again.
#[test]
fn the_next_number_held_elsewhere_stops_and_says_so() {
    let dir = dir("next");
    let address = put(&dir, "desk", &xml("2026-001", ME, SHOP), &settings());
    let id = draft(&dir);
    let Err(NotIssued::Held { words, draft: named, held }) = issue(&dir, &id) else { panic!("issued") };
    assert!(words.contains("2026-001") && words.contains("facture"), "{words}");
    assert_eq!((named.clone(), held.address.as_str()), (crate::links::draft_uri(&id), address.as_str()));
    assert!(crate::invoice::records_in(&dir).is_empty() && Journal::load(&dir).series.is_empty() && crate::invoice::draft_in(&dir, &id).is_some(), "nothing written, the draft kept");
    // Not theirs, or misread; taken back, it is held again.
    say(&dir, "desk", &address, Word::NotMine, NOW).unwrap();
    assert!(numbers(&dir, &settings()).is_empty());
    say(&dir, "phone", &address, Word::Unsaid, NOW - 5).unwrap();
    assert!(matches!(issue(&dir, &id), Err(NotIssued::Held { .. })));
    // This same invoice: it takes that number, and the two are one line.
    all::say(&dir, "desk", &[named], &[address.clone()], Same::TheSame, NOW).unwrap();
    let issued = issue(&dir, &id).unwrap();
    assert_eq!(issued.number, "2026-001");
    let every = all::every(&dir, &settings(), None);
    assert_eq!(every.lines.len(), 1, "{:#?}", every.lines);
    assert_eq!(every.lines[0].addresses(), ["sioul:invoice/2026-001".to_string(), address]);
}

/// A number written beside the file (an agent writes so), or read from its
/// text, counts once the person confirms it; a word on one number says
/// nothing of the next one.
#[test]
fn a_number_written_beside_counts_once_confirmed() {
    let dir = dir("confirmed");
    let scan = put(&dir, "desk", b"%PDF-1.7 no data", &settings());
    set_fields(&dir, "desk", &scan, &[("number", "2026-001"), ("direction", "issued")], NOW + 1).unwrap();
    assert!(numbers(&dir, &settings()).is_empty());
    let asks = || all::every(&dir, &settings(), None).lines[0].confirm.clone();
    assert_eq!(asks(), scan);
    say(&dir, "desk", &scan, Word::Mine, NOW).unwrap();
    assert_eq!((numbers(&dir, &settings()), asks()), (vec!["2026-001".to_string()], String::new()));
    set_fields(&dir, "desk", &scan, &[("number", "2026-002")], NOW + 2).unwrap();
    assert!(numbers(&dir, &settings()).is_empty());
    // What the data says stays, whatever is written over it.
    let data = put(&dir, "desk", &xml("2026-007", ME, SHOP), &settings());
    set_fields(&dir, "desk", &data, &[("number", "2026-008"), ("direction", "received")], NOW + 3).unwrap();
    assert_eq!(numbers(&dir, &settings()), ["2026-007"]);
    // A supplier's is not the person's.
    put(&dir, "desk", &xml("2026-009", SHOP, ME), &settings());
    assert_eq!(numbers(&dir, &settings()), ["2026-007"]);
}

/// Filed before the settings named the business, its seller's identifier
/// tells once they do.
#[test]
fn the_settings_tell_whose_number_it_is() {
    let dir = dir("settings");
    let nobody = InvoiceSettings { siret: String::new(), name: String::new(), ..settings() };
    put(&dir, "desk", &xml("2026-001", ME, SHOP), &nobody);
    assert!(numbers(&dir, &nobody).is_empty());
    assert_eq!(numbers(&dir, &settings()), ["2026-001"]);
}

/// Numbers held elsewhere are not missing: nothing is said of them.
#[test]
fn numbers_held_elsewhere_are_not_missing() {
    let dir = dir("missing");
    for n in 1..=8 {
        put(&dir, "desk", &xml(&format!("2026-{n:03}"), ME, SHOP), &settings());
    }
    let there = external::Record { format: 1, extension: "ledger".into(), id: "9".into(), key: external::key("ledger", "9"), number: "2026-009".into(), kind: "invoice".into(), date: "2026-11-20".into(), ..external::Record::default() };
    std::fs::create_dir_all(external::folder(&dir, "ledger")).unwrap();
    std::fs::write(external::folder(&dir, "ledger").join(format!("{}.toml", there.key)), there.bytes().unwrap()).unwrap();
    assert_eq!(issue(&dir, &draft(&dir)).unwrap().number, "2026-010");
    let missing = || crate::invoice::missing_in(&dir, &settings(), &crate::invoice::records_in(&dir)).unwrap();
    assert!(missing().is_empty());
    assert_eq!(all::every(&dir, &settings(), None).missing, Ok(Vec::new()));
    // One more in the journal than there are: that one alone is said.
    let mut journal = Journal::own(&dir, "desk").unwrap();
    journal.series.insert("2026-{N:3}".into(), Last { last: 11, number: "2026-011".into(), day: "2026-12-01".into() });
    journal.save(&dir, "desk").unwrap();
    assert_eq!(missing().into_iter().map(|m| m.number).collect::<Vec<_>>(), [Some("2026-011".to_string())]);
}

/// While what was said of the filed ones does not read, no number is given;
/// the words name the file.
#[test]
fn no_number_while_the_filed_ones_do_not_read() {
    let dir = dir("damaged");
    put(&dir, "phone", &xml("2026-001", ME, SHOP), &settings());
    put(&dir, "desk", &xml("F-2", SHOP, ME), &settings());
    let id = draft(&dir);
    std::fs::write(dir.join("life/phone.toml"), "cut").unwrap();
    assert_eq!(held(&dir, &settings(), &[]), Err(Unknown::Damaged(vec!["life/phone.toml".into()])));
    let Err(NotIssued::Refused(words)) = issue(&dir, &id) else { panic!("issued") };
    assert!(words.contains("life/phone.toml"), "{words}");
    assert!(crate::invoice::records_in(&dir).is_empty() && crate::invoice::draft_in(&dir, &id).is_some());
    // Put aside: what it said is gone, and the filed one is to complete.
    std::fs::remove_file(dir.join("life/phone.toml")).unwrap();
    assert!(issue(&dir, &id).is_ok());
    // The folder closed.
    let dir = self::dir("closed");
    std::fs::write(dir.join(filed::FOLDER), b"not a folder").unwrap();
    assert!(matches!(held(&dir, &settings(), &[]), Err(Unknown::Closed(_))));
    assert!(issue(&dir, &draft(&dir)).is_err());
}

/// However it is written, a number of the series is that number.
#[test]
fn one_written_another_way_is_the_same_number() {
    let pattern = Pattern::parse("F-{YYYY}-{N:3}", Reset::Yearly).unwrap();
    let is = |number: &str| Held { address: String::new(), number: number.into(), file_name: String::new(), same: Vec::new() }.is(&pattern, day(), "F-2026-004", 4);
    assert!(is("f-2026-004") && is("F-2026-4") && !is("F-2026-005") && !is("F-2025-004"));
}
