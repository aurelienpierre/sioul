// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::config::IdSetting;
use crate::invoice::filed::{Offer, Outcome};
use crate::invoice::record::{Cited, Client, Totals};
use crate::invoice::{Identifier, keep_issued, lives::own_path};
use crate::words::Words;
use std::path::PathBuf;

const NOW: i64 = 1_800_000_000_000;
const ME: (&str, &str) = ("Studio Exemple", "732829320");
const SHOP: (&str, &str) = ("Exemple Fournitures", "404833048");
const OTHER: (&str, &str) = ("Autre Fournisseur", "552100554");

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-all-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn settings() -> InvoiceSettings {
    InvoiceSettings { name: ME.0.into(), ids: vec![IdSetting { kind: "siren".into(), value: ME.1.into(), printed: true }], ..InvoiceSettings::default() }
}

/// An electronic invoice: its type (380, 381), number, day, total, seller and buyer.
fn xml(code: u16, number: &str, on: &str, total: &str, seller: (&str, &str), buyer: (&str, &str)) -> Vec<u8> {
    let party = |tag: &str, (name, siren): (&str, &str)| {
        let id = if siren.is_empty() { String::new() } else { format!("<CompanyID schemeID=\"0002\">{siren}</CompanyID>") };
        format!("<{tag}><Party><PartyLegalEntity><RegistrationName>{name}</RegistrationName>{id}</PartyLegalEntity></Party></{tag}>")
    };
    format!(
        "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"><ID>{number}</ID><IssueDate>{on}</IssueDate><InvoiceTypeCode>{code}</InvoiceTypeCode><DocumentCurrencyCode>EUR</DocumentCurrencyCode>{}{}<LegalMonetaryTotal><TaxInclusiveAmount currencyID=\"EUR\">{total}</TaxInclusiveAmount><PayableAmount currencyID=\"EUR\">{total}</PayableAmount></LegalMonetaryTotal></Invoice>",
        party("AccountingSupplierParty", seller),
        party("AccountingCustomerParty", buyer)
    )
    .into_bytes()
}

fn file(dir: &Path, bytes: &[u8]) -> String {
    match filed::file(dir, "desk", &Offer { bytes, name: "facture", ..Offer::default() }, &settings(), &Words::builtin(), day("2026-12-01"), NOW).unwrap() {
        Outcome::Filed(address) => address,
        other => panic!("{other:?}"),
    }
}

fn own(number: &str, total: i64) -> Invoice {
    Invoice {
        format: 2,
        number: number.into(),
        date: "2026-11-20".into(),
        currency: "EUR".into(),
        client: Client { name: SHOP.0.into(), ..Client::default() },
        client_ref: "sioul:client/c-1".into(),
        issuer: crate::invoice::Issuer { ids: vec![Identifier { kind: "siret".into(), value: format!("{}00074", ME.1), printed: true }], ..Default::default() },
        totals: Totals { with_tax: total, due: total, ..Totals::default() },
        ..Invoice::default()
    }
}

fn service(extension: &str, id: &str, number: &str, total: &str) -> Record {
    Record { format: 1, extension: extension.into(), id: id.into(), key: external::key(extension, id), number: number.into(), kind: "invoice".into(), date: "2026-11-20".into(), currency: "EUR".into(), total: total.into(), left: total.into(), customer_name: SHOP.0.into(), ..Record::default() }
}

fn write(dir: &Path, record: &Record) {
    let folder = external::folder(dir, &record.extension);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{}.toml", record.key)), record.bytes().unwrap()).unwrap();
}

fn lines_of(dir: &Path) -> Vec<Any> {
    let read = every(dir, &settings(), None);
    assert!(read.unread.is_empty(), "{:?}", read.unread);
    read.lines
}

/// The lines of external records alone.
fn of_service(records: Vec<Record>) -> Vec<Any> {
    lines(&Sources { external: records, ..Sources::default() })
}

#[test]
fn one_invoice_by_three_ways_is_one() {
    let dir = dir("three");
    let frozen = b"%PDF-1.7 issued by Sioul";
    keep_issued(&dir, &Invoice { file: "2026-001.pdf".into(), file_sha256: crate::ids::sha256(frozen), ..own("2026-001", 12_000) }).unwrap();
    let there = service("ledger", "1", "2026-001", "120.00");
    write(&dir, &there);
    // Its own PDF downloaded again, and its electronic copy from a portal.
    let pdf = file(&dir, frozen);
    let data = file(&dir, &xml(380, "2026-001", "2026-11-20", "120.00", ME, SHOP));
    let all = lines_of(&dir);
    assert_eq!(all.len(), 1, "{all:#?}");
    let line = &all[0];
    assert_eq!((line.address.as_str(), line.origin, line.original.as_str()), ("sioul:invoice/2026-001", Origin::Own, "sioul:invoice/2026-001"), "its record leads, its frozen file is the original");
    assert_eq!(line.addresses().into_iter().collect::<BTreeSet<_>>(), [line.address.clone(), there.address(), pdf, data].into());
    assert_eq!((line.also().len(), line.also()[0].source.as_str()), (3, "Ledger"));
    assert_eq!((line.standing, line.total, line.left, line.client.as_str()), (Standing::NotSent, Some(12_000), Some(12_000), "sioul:client/c-1"));
    assert!(line.differs.is_empty() && line.maybe.is_empty());
    // Read only: the three records are as they were.
    assert_eq!(crate::invoice::records_in(&dir).len() + external::all_in(&dir).len() + filed::all(&dir).unwrap().len(), 4);
}

#[test]
fn two_sellers_with_one_number_are_two() {
    let dir = dir("sellers");
    for seller in [SHOP, OTHER] {
        file(&dir, &xml(380, "F-12", "2026-11-20", "120.00", seller, ME));
    }
    keep_issued(&dir, &own("F-12", 12_000)).unwrap();
    let all = lines_of(&dir);
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|l| l.maybe.is_empty()), "nor asked about: the identifiers say it");
}

#[test]
fn a_year_counts_only_when_the_number_does_not_hold_it() {
    let two = |number: &str, first: &str, second: &str| {
        let dir = dir(&format!("year-{}", number.replace('/', "-")));
        for (on, total) in [(first, "120.00"), (second, "120.0")] {
            file(&dir, &xml(380, number, on, total, SHOP, ME));
        }
        lines_of(&dir).len()
    };
    assert_eq!(two("12", "2026-02-01", "2026-02-02"), 1, "one seller, one number, one year");
    assert_eq!(two("012", "2026-02-01", "2027-02-01"), 2, "it starts again each year");
    assert_eq!(two("F/2026/12", "2026-12-31", "2027-01-02"), 1, "the number holds its year");
    assert_eq!(two("12026", "2026-02-01", "2027-02-01"), 2, "a counter that happens to hold it");
}

#[test]
fn totals_that_differ_are_said() {
    let dir = dir("differ");
    keep_issued(&dir, &own("2026-001", 12_000)).unwrap();
    let mut there = service("ledger", "1", "2026-001", "150.00");
    write(&dir, &there);
    let all = lines_of(&dir);
    assert_eq!((all.len(), all[0].total), (1, Some(12_000)));
    assert_eq!(all[0].differs, [Differs { address: there.address(), source: "Ledger".into(), total: 15_000, currency: "EUR".into() }]);
    // Another day too: as likely two invoices under one number, so asked.
    there.date = "2026-06-01".into();
    write(&dir, &there);
    let all = lines_of(&dir);
    assert_eq!((all.len(), all[0].maybe.clone(), all[1].maybe.clone()), (2, vec![all[1].address.clone()], vec![all[0].address.clone()]));
    // A deposit taken off is no difference: one says the total, the other what is due.
    let dir = self::dir("deposit");
    let mut last = own("2026-002", 7_000);
    last.totals.with_tax = 12_000;
    keep_issued(&dir, &last).unwrap();
    write(&dir, &service("ledger", "2", "2026-002", "120.00"));
    assert!(lines_of(&dir)[0].differs.is_empty());
}

/// Probable: the number, the day and the total, and no identifier. Said the
/// same, it joins; taken back, it is asked again.
#[test]
fn a_probable_one_is_asked_and_joined_by_the_person() {
    let dir = dir("probable");
    let sure = file(&dir, &xml(380, "F-12", "2026-11-20", "120.00", SHOP, ME));
    let bare = file(&dir, &xml(380, "f-12", "2026-11-20", "120.00", ("Fournitures", ""), ("", "")));
    file(&dir, &xml(380, "F-12", "2026-11-21", "99.00", ("Fournitures", ""), ("", "")));
    let asked = lines_of(&dir);
    assert_eq!(asked.len(), 3);
    let line = asked.iter().find(|l| l.address == sure).unwrap();
    assert_eq!(line.maybe, [bare.clone()]);
    let words = say(&dir, "desk", &line.addresses(), &[bare.clone()], Word::TheSame, NOW).unwrap();
    let all = lines_of(&dir);
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|l| l.maybe.is_empty()));
    filed::take_back(&dir, "desk", &words).unwrap();
    assert_eq!(lines_of(&dir), asked);
}

/// « Not the same », said on one device, holds on the other, whatever the
/// clock of either, until it is taken back.
#[test]
fn not_the_same_holds_on_two_devices() {
    let (desk, phone) = (dir("parted-desk"), dir("parted-phone"));
    keep_issued(&desk, &own("2026-001", 12_000)).unwrap();
    let there = service("ledger", "1", "2026-001", "120.00");
    write(&desk, &there);
    let copy = file(&desk, &xml(380, "2026-001", "2026-11-20", "120.00", ME, SHOP));
    let exchange = |from: &Path, to: &Path, device: &str| {
        for folder in ["", "external/ledger", "filed", "life"] {
            let Ok(entries) = std::fs::read_dir(from.join(folder)) else { continue };
            std::fs::create_dir_all(to.join(folder)).unwrap();
            for path in entries.map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
                if folder != "life" || path == own_path(from, device) {
                    std::fs::copy(&path, to.join(folder).join(path.file_name().unwrap())).unwrap();
                }
            }
        }
    };
    let line = lines_of(&desk).remove(0);
    let rest: Vec<String> = line.addresses().into_iter().filter(|a| *a != copy).collect();
    assert_eq!(rest.len(), 2);
    say(&desk, "desk", &[copy.clone()], &rest, Word::NotTheSame, NOW + 9_000_000).unwrap();
    exchange(&desk, &phone, "desk");
    for device in [&desk, &phone] {
        let all = lines_of(device);
        assert_eq!(all.len(), 2, "out of its whole line, the service's record still in it");
        let out = all.iter().find(|l| l.address == copy).unwrap();
        assert_eq!((out.maybe.len(), out.parted.clone()), (0, vec![line.address.clone()]));
    }
    // Nothing new to say.
    assert!(say(&phone, "phone", &rest, &[copy.clone()], Word::NotTheSame, NOW).unwrap().is_empty());
    // Taken back on the phone, whose clock is behind.
    say(&phone, "phone", &rest, &[copy], Word::Unsaid, NOW).unwrap();
    exchange(&phone, &desk, "phone");
    for device in [&desk, &phone] {
        assert_eq!(lines_of(device), [line.clone()]);
    }
}

#[test]
fn a_credit_note_never_joins_its_invoice() {
    let dir = dir("credit");
    let bill = file(&dir, &xml(380, "F-12", "2026-11-20", "120.00", SHOP, ME));
    let note = file(&dir, &xml(381, "F-12", "2026-11-20", "120.00", SHOP, ME));
    assert_eq!(lines_of(&dir).len(), 2, "even under one number");
    say(&dir, "desk", &[bill], &[note], Word::TheSame, NOW).unwrap();
    assert_eq!(lines_of(&dir).len(), 2, "nor by a word");
    // Nor Sioul's own, nor when a service hands one file for both.
    let mut sources = Sources { own: vec![own("2026-001", 12_000), Invoice { kind: Kind::CreditNote, corrects: Some(Cited { number: "2026-001".into(), ..Cited::default() }), ..own("2026-002", 12_000) }], ..Sources::default() };
    let sha = crate::ids::sha256(b"one file");
    sources.external = vec![Record { file_sha256: sha.clone(), ..service("ledger", "1", "A-1", "120.00") }, Record { kind: "credit-note".into(), file_sha256: sha, ..service("other", "2", "A-2", "-120.00") }];
    let all = lines(&sources);
    assert_eq!(all.len(), 4);
    let of = |address: &str| all.iter().find(|l| l.address == address).unwrap();
    assert_eq!((of("sioul:invoice/2026-001").standing, of("sioul:invoice/2026-002").standing), (Standing::Credited, Standing::CreditNote));
    assert_eq!(of("sioul:invoice/2026-002").credits, "2026-001");
}

/// A third record never joins two that are not one: the surest tie holds.
#[test]
fn a_third_record_joins_no_two_of_one_service() {
    let sha = crate::ids::sha256(b"two invoices in one file");
    let all = of_service(vec![
        Record { file_sha256: sha.clone(), ..service("ledger", "1", "A-1", "10.00") },
        Record { file_sha256: sha.clone(), ..service("ledger", "2", "A-2", "20.00") },
        Record { file_sha256: sha, ..service("shop", "3", "A-1", "10.00") },
    ]);
    assert_eq!(all.iter().map(|l| l.carriers.len()).sum::<usize>(), 3);
    assert_eq!(all.len(), 2);
}

#[test]
fn an_amount_nobody_said_stays_unknown() {
    let dir = dir("unknown");
    let scan = file(&dir, b"%PDF-1.7 no data");
    let line = lines_of(&dir).remove(0);
    assert_eq!((line.total, line.paid, line.left, line.standing), (None, None, None, Standing::Unknown));
    assert_eq!((line.missing.clone(), line.original.as_str(), line.file_name.as_str()), (vec!["number", "seller", "day", "total"], scan.as_str(), "facture"));
    filed::set_fields(&dir, "desk", &scan, &[("direction", "received")], NOW + 1).unwrap();
    let line = lines_of(&dir).remove(0);
    assert_eq!((line.standing, line.total, line.left), (Standing::ToPay, None, None));
    // A service that says no amount, or one that does not read.
    let all = of_service(vec![Record { total: String::new(), left: String::new(), ..service("ledger", "1", "A-1", "") }, Record { state: "partially_paid".into(), left: String::new(), ..service("ledger", "2", "A-2", "50.00") }]);
    let of = |number: &str| all.iter().find(|l| l.number == number).map(|l| (l.total, l.paid, l.left)).unwrap();
    assert_eq!((of("A-1"), of("A-2")), ((None, None, None), (Some(5_000), None, None)));
}

#[test]
fn a_service_s_words_are_the_person_s() {
    let stands = |state: &str| {
        let all = of_service(vec![Record { state: state.into(), ..service("ledger", "1", "A-1", "50.00") }]);
        (all[0].standing, all[0].remarks.clone(), all[0].left)
    };
    for state in ["open", "SENT", "UNPAID", "upcoming", "late", ""] {
        assert_eq!(stands(state), (Standing::Sent, vec![], Some(5_000)), "{state}");
    }
    assert_eq!(stands("void"), (Standing::Cancelled, vec![], Some(0)));
    assert_eq!(stands("uncollectible"), (Standing::Sent, vec![Remark::GivenUp], Some(5_000)));
    assert_eq!(stands("MARKED_AS_PAID"), (Standing::Paid, vec![Remark::MarkedPaid], Some(0)));
    assert_eq!(stands("archived"), (Standing::Unknown, vec![], Some(5_000)), "never taken for unpaid");
}

#[test]
fn paid_wins_over_not_sent_and_says_it_was_never_sent() {
    let dir = dir("never-sent");
    keep_issued(&dir, &own("2026-001", 12_000)).unwrap();
    let tr = crate::i18n::Translator::new("en");
    assert_eq!(lines_of(&dir)[0].standing, Standing::NotSent);
    crate::invoice::life::pay_rest(&dir, "desk", "2026-001", day("2026-11-25"), "transfer", &tr).unwrap();
    let line = lines_of(&dir).remove(0);
    assert_eq!((line.standing, line.remarks, line.paid, line.left), (Standing::Paid, vec![Remark::NeverSent], Some(12_000), Some(0)));
    crate::invoice::life::mark_sent(&dir, "desk", "2026-001", day("2026-11-26")).unwrap();
    assert!(lines_of(&dir)[0].remarks.is_empty());
}

#[test]
fn one_received_is_disputed_then_paid_and_back() {
    let dir = dir("received");
    file(&dir, &xml(380, "F-12", "2026-11-20", "120.00", SHOP, ME));
    let stands = || lines_of(&dir).remove(0);
    assert_eq!((stands().standing, stands().direction, stands().who, stands().left), (Standing::ToPay, Direction::Received, SHOP.0.to_string(), Some(12_000)));
    set_disputed(&dir, "desk", &stands(), true, NOW).unwrap();
    assert_eq!(stands().standing, Standing::Disputed);
    let paid = set_paid(&dir, "desk", &stands(), Some(day("2026-12-02")), "transfer").unwrap();
    assert_eq!((stands().standing, stands().paid, stands().left), (Standing::Paid, Some(12_000), Some(0)));
    assert!(set_paid(&dir, "desk", &stands(), Some(day("2026-12-03")), "card").unwrap().is_empty(), "said already");
    assert_eq!(set_paid(&dir, "desk", &stands(), None, "").unwrap(), paid);
    assert_eq!(stands().standing, Standing::Disputed);
    set_disputed(&dir, "desk", &stands(), false, NOW).unwrap();
    assert_eq!(stands().standing, Standing::ToPay);
}

/// A file with data is the original over a printed page, whichever came first.
#[test]
fn a_file_with_data_is_the_original() {
    let dir = dir("original");
    write(&dir, &Record { file_sha256: crate::ids::sha256(b"printed"), ..service("ledger", "1", "A-2026-1", "120.00") });
    let data = file(&dir, &xml(380, "A-2026-1", "2026-11-20", "120.00", ME, SHOP));
    let line = lines_of(&dir).remove(0);
    assert_eq!((line.origin, line.original, line.carriers.len()), (Origin::External, data, 2));
}

#[test]
fn what_does_not_read_is_said_never_an_empty_list() {
    let unread = |dir: &Path| every(dir, &settings(), None).unread.into_iter().map(|u| (u.store, u.what)).collect::<Vec<_>>();
    let dir = dir("damaged");
    keep_issued(&dir, &own("2026-001", 12_000)).unwrap();
    let there = service("ledger", "1", "A-1", "120.00");
    write(&dir, &there);
    file(&dir, &xml(380, "F-12", "2026-11-20", "120.00", SHOP, ME));
    assert!(unread(&dir).is_empty());
    std::fs::write(dir.join("2026-002.toml"), "number = \"2026-002\"\ncut").unwrap();
    std::fs::create_dir_all(dir.join("drafts")).unwrap();
    std::fs::write(dir.join("drafts/d-1.toml"), "cut").unwrap();
    let record = external::folder(&dir, "ledger").join(format!("{}.toml", there.key));
    std::fs::write(&record, "cut").unwrap();
    std::fs::write(dir.join("life/phone.toml"), "cut").unwrap();
    let said = unread(&dir);
    assert_eq!(said.iter().map(|(store, _)| *store).collect::<Vec<_>>(), ["lives", "own", "own", "external"], "{said:?}");
    assert!(said[0].1.ends_with("phone.toml") && said[3].1.ends_with(&format!("{}.toml", there.key)));
    assert_eq!(every(&dir, &settings(), None).lines.len(), 2, "what reads is listed");
    // A folder that does not open: said, and nothing is told of what was paid.
    for (folder, stores) in [("external", vec!["external"]), ("filed", vec!["filed"]), ("life", vec!["lives", "filed"])] {
        let dir = self::dir(&format!("closed-{folder}"));
        keep_issued(&dir, &own("2026-001", 12_000)).unwrap();
        std::fs::write(dir.join(folder), "no folder").unwrap();
        let read = every(&dir, &settings(), None);
        assert_eq!(read.unread.iter().map(|u| u.store).collect::<Vec<_>>(), stores);
        let known = folder != "life";
        assert_eq!((read.lines[0].left.is_some(), read.lines[0].standing == Standing::NotSent), (known, known));
    }
}

#[test]
fn every_word_has_its_text() {
    for language in ["en", "fr"] {
        let tr = crate::i18n::Translator::new(language);
        let ids = Standing::ALL.iter().map(|s| format!("invoice-standing-{}", s.id())).chain([Remark::NeverSent, Remark::MarkedPaid, Remark::GivenUp, Remark::Gone].iter().map(|r| format!("invoice-remark-{}", r.id())));
        for id in ids {
            assert_ne!(tr.text(&id, None), id, "{language}");
        }
        assert!(Standing::ALL.iter().all(|s| Standing::named(s.id()) == Some(*s)));
    }
}
