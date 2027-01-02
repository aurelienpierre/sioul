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
    let there = Record { file_sha256: crate::ids::sha256(frozen), ..service("ledger", "1", "2026-001", "120.00") };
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
    // The service says it took it from Sioul's.
    let mut there = Record { external_reference: "2026-001".into(), ..service("ledger", "1", "2026-001", "150.00") };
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
    write(&dir, &Record { external_reference: "2026-002".into(), ..service("ledger", "2", "2026-002", "120.00") });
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
    let there = Record { external_reference: "2026-001".into(), ..service("ledger", "1", "2026-001", "120.00") };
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
    for state in ["open", "SENT", "UNPAID", "upcoming", "late"] {
        assert_eq!(stands(state), (Standing::Sent, vec![], Some(5_000)), "{state}");
    }
    assert_eq!(stands("void"), (Standing::Cancelled, vec![], Some(0)));
    assert_eq!(stands("uncollectible"), (Standing::Sent, vec![Remark::GivenUp], Some(5_000)));
    assert_eq!(stands("MARKED_AS_PAID"), (Standing::Paid, vec![Remark::MarkedPaid], Some(0)));
    for state in ["archived", ""] {
        assert_eq!(stands(state), (Standing::Unknown, vec![], Some(5_000)), "never taken for unpaid, nor for sent");
    }
    // What is left of it tells more than a word that waits; money that went back is not paid, whatever the flag.
    let with = |state: &str, left: &str, paid: bool| {
        let line = of_service(vec![Record { state: state.into(), left: left.into(), paid, ..service("ledger", "1", "A-1", "100.00") }]).remove(0);
        (line.standing, line.paid, line.left)
    };
    for state in ["open", "late", "", "uncollectible", "archived"] {
        assert_eq!(with(state, "60.00", false), (Standing::PartlyPaid, Some(4_000), Some(6_000)), "{state}");
    }
    assert_eq!(with("refunded", "0.00", true).0, Standing::Unknown);
    assert_eq!(with("", "0.00", true).0, Standing::Paid);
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

/// Two who make invoices, each with its own numbers, may give one number the
/// same day for the same amount: asked, never joined by themselves.
#[test]
fn one_number_of_two_services_is_asked() {
    let first = service("ledger", "1", "0007", "120.00");
    let mut second = Record { date: "2026-05-02".into(), customer_name: "Autre".into(), ..service("shop", "2", "0007", "120.00") };
    for on in ["2026-05-02", "2026-11-20"] {
        second.date = on.into();
        let all = of_service(vec![first.clone(), second.clone()]);
        assert_eq!(all.len(), 2, "{on}");
        assert_eq!((all[0].maybe.clone(), all[1].maybe.clone()), (vec![all[1].address.clone()], vec![all[0].address.clone()]), "{on}");
    }
    // One of a service and one of Sioul's, the same.
    let sources = Sources { own: vec![own("0007", 12_000)], external: vec![first.clone()], ..Sources::default() };
    assert_eq!(lines(&sources).iter().map(|l| l.maybe.len()).collect::<Vec<_>>(), [1, 1]);
    // The same file, or the one saying it took it from the other: one.
    let sha = crate::ids::sha256(b"one file");
    assert_eq!(of_service(vec![Record { file_sha256: sha.clone(), ..first.clone() }, Record { file_sha256: sha, ..second.clone() }]).len(), 1);
    let mine = crate::invoice::mine(&settings(), []);
    let taken = Sources { external: vec![Record { id: "inv-1".into(), ..first }, Record { external_reference: "inv-1".into(), ..second }], mine, ..Sources::default() };
    assert_eq!(lines(&taken).len(), 1);
}

/// An electronic invoice whose seller is known by these identifiers.
fn of_seller(number: &str, on: &str, total: &str, ids: &[(&str, &str)]) -> (Vec<u8>, String) {
    (xml(380, number, on, total, (SHOP.0, ""), ME), ids.iter().map(|(kind, value)| format!("{kind}:{value}")).collect::<Vec<_>>().join("\n"))
}

fn filed_of(dir: &Path, seller: (Vec<u8>, String)) -> String {
    let address = file(dir, &seller.0);
    filed::set_fields(dir, "desk", &address, &[("seller_ids", seller.1.as_str())], NOW).unwrap();
    address
}

/// Each establishment of a company may keep its own numbers: one number of
/// two SIRETs is asked. Two SIRENs are two, one VAT number of their group or not.
#[test]
fn two_establishments_are_asked_and_two_companies_are_two() {
    let two = |name: &str, one: &[(&str, &str)], other: &[(&str, &str)]| {
        let dir = dir(name);
        filed_of(&dir, of_seller("1042", "2026-11-20", "120.00", one));
        filed_of(&dir, of_seller("1042", "2026-11-20", "80.00", other));
        lines_of(&dir).iter().map(|l| l.maybe.len()).collect::<Vec<_>>()
    };
    assert_eq!(two("sirets", &[("siret", "40483304800012")], &[("siret", "40483304800020")]), [1, 1]);
    assert_eq!(two("one-siret", &[("siret", "404 833 048 00012")], &[("siret", "40483304800012")]), [0], "one line");
    assert_eq!(two("siren-alone", &[("siren", "404833048")], &[("siret", "40483304800020")]), [0], "one gives its SIREN alone");
    assert_eq!(two("group", &[("siren", "404833048"), ("vat", "BE0123456749")], &[("siren", "552100554"), ("vat", "BE0123456749")]), [0, 0]);
}

/// Two invoices as likely two as one stay two lines, whatever a third one
/// agrees with, and in whatever order they came.
#[test]
fn a_third_record_joins_no_two_to_ask_about() {
    let a = xml(380, "12", "2026-03-01", "100.00", SHOP, ME);
    let b = xml(380, "12", "2026-03-01", "120.00", SHOP, ME);
    let c = xml(380, "12", "2026-04-09", "120.00", SHOP, ME);
    for (n, order) in [[&a, &b, &c], [&a, &c, &b], [&b, &a, &c], [&b, &c, &a], [&c, &a, &b], [&c, &b, &a]].iter().enumerate() {
        let dir = dir(&format!("third-{n}"));
        let of: Vec<(String, &Vec<u8>)> = order.iter().map(|bytes| (file(&dir, bytes), *bytes)).collect();
        let address = |bytes: &Vec<u8>| of.iter().find(|(_, b)| *b == bytes).unwrap().0.clone();
        let all = lines_of(&dir);
        assert_eq!(all.len(), 2, "{n}");
        assert!(all.iter().all(|l| l.maybe.len() == 1 && !(l.addresses().contains(&address(&a)) && l.addresses().contains(&address(&c)))), "{n}: {all:#?}");
        // The person's word goes over it.
        say(&dir, "desk", &all[0].addresses(), &all[1].addresses(), Word::TheSame, NOW).unwrap();
        assert_eq!(lines_of(&dir).len(), 1, "{n}");
    }
}

/// A corrected invoice under the number of the one it replaces: two lines,
/// each saying the other. A kind nobody said is asked, and is to complete on one issued.
#[test]
fn a_corrected_one_replaces_and_an_unsaid_kind_is_asked() {
    let dir = dir("corrected");
    let old = file(&dir, &xml(380, "F-12", "2026-11-20", "120.00", SHOP, ME));
    let new = file(&dir, &xml(384, "F-12", "2026-11-20", "100.00", SHOP, ME));
    let all = lines_of(&dir);
    let of = |address: &str| all.iter().find(|l| l.address == address).unwrap();
    assert_eq!((all.len(), of(&new).kind.as_str(), of(&new).total), (2, "corrected", Some(10_000)));
    assert_eq!((of(&new).replaces.clone(), of(&old).replaced.clone()), (vec![old.clone()], vec![new.clone()]));
    assert!(all.iter().all(|l| l.maybe.is_empty()) && of(&old).replaces.is_empty() && of(&new).replaced.is_empty());
    // A scan of a credit note nobody said is one, under an invoice's number.
    let dir = self::dir("kind-unsaid");
    write(&dir, &service("ledger", "1", "12", "120.00"));
    let scan = file(&dir, b"%PDF-1.7 no data");
    filed::set_fields(&dir, "desk", &scan, &[("direction", "issued"), ("number", "12"), ("day", "2026-11-20"), ("total", "120.00"), ("currency", "EUR"), ("seller", ME.0)], NOW + 1).unwrap();
    let all = lines_of(&dir);
    let line = all.iter().find(|l| l.address == scan).unwrap();
    assert_eq!((all.len(), line.maybe.len(), line.missing.clone()), (2, 1, vec!["kind"]));
    filed::set_fields(&dir, "desk", &scan, &[("kind", "invoice")], NOW + 2).unwrap();
    assert_eq!(lines_of(&dir).len(), 1);
}

/// Sioul's own life leads; what the service says of the payment is said beside, and written nowhere.
#[test]
fn what_another_record_says_of_the_payment_is_said() {
    let dir = dir("says");
    keep_issued(&dir, &own("2026-001", 12_000)).unwrap();
    crate::invoice::life::mark_sent(&dir, "desk", "2026-001", day("2026-11-21")).unwrap();
    let there = |state: &str| Record { external_reference: "2026-001".into(), state: state.into(), ..service("ledger", "1", "2026-001", "120.00") };
    for (state, said) in [("paid", vec![Standing::Paid]), ("partially_paid", vec![Standing::PartlyPaid]), ("void", vec![Standing::Cancelled]), ("open", vec![]), ("archived", vec![])] {
        write(&dir, &there(state));
        let line = lines_of(&dir).remove(0);
        assert_eq!((line.standing, line.paid, line.says.iter().map(|o| o.standing).collect::<Vec<_>>()), (Standing::Sent, Some(0), said), "{state}");
    }
    // A payment said on a filed copy is said the same way.
    write(&dir, &there("open"));
    let copy = file(&dir, &xml(380, "2026-001", "2026-11-20", "120.00", ME, SHOP));
    set_paid(&dir, "desk", &lines(&Sources { filed: filed::all(&dir).unwrap(), ..Sources::default() })[0], Some(day("2026-12-02")), "transfer").unwrap();
    let line = lines_of(&dir).remove(0);
    assert_eq!((line.standing, line.says), (Standing::Sent, vec![Says { address: copy, source: String::new(), standing: Standing::Paid }]));
    assert!(crate::invoice::all_in(&dir)[0].payments.is_empty());
}

/// « Paid » and « disputed » stay when the copy they were said of goes.
#[test]
fn paid_and_disputed_stay_when_a_copy_goes() {
    for disputed in [false, true] {
        let dir = dir(&format!("copies-{disputed}"));
        for total in ["120.00", "120.0"] {
            file(&dir, &xml(380, "F-12", "2026-11-20", total, SHOP, ME));
        }
        let line = lines_of(&dir).remove(0);
        assert_eq!(line.carriers.len(), 2);
        let ids = if disputed { set_disputed(&dir, "desk", &line, true, NOW).unwrap() } else { set_paid(&dir, "desk", &line, Some(day("2026-12-02")), "transfer").unwrap() };
        assert_eq!(ids.len(), 2);
        assert_eq!(lines_of(&dir)[0].paid, Some(if disputed { 0 } else { 12_000 }), "counted once");
        filed::remove(&dir, "desk", &line.address, true, NOW + 1).unwrap();
        let left = lines_of(&dir).remove(0);
        assert_eq!((left.carriers.len(), left.standing), (1, if disputed { Standing::Disputed } else { Standing::Paid }));
    }
}

/// An invoice of before sending was noted says so; one received below zero is never paid.
#[test]
fn what_nobody_could_say_is_not_known() {
    let older = Invoice { older: Some(Default::default()), ..own("2026-001", 12_000) };
    assert_eq!(lines(&Sources { own: vec![older], ..Sources::default() })[0].standing, Standing::Unknown);
    let dir = dir("below-zero");
    file(&dir, &xml(380, "F-12", "2026-11-20", "-50.00", SHOP, ME));
    let line = lines_of(&dir).remove(0);
    assert_eq!((line.standing, line.total, line.left), (Standing::Unknown, Some(-5_000), None));
}

/// A space parts two numbers; the way a number is written does not.
#[test]
fn a_number_is_read_as_the_numbering_reads_it() {
    let two = |one: &str, other: &str| of_service(vec![service("ledger", "1", one, "120.00"), service("shop", "2", other, "120.00")])[0].maybe.len();
    assert_eq!((two("f-2026  004", "F-2026 004"), two("1 23", "12 3")), (1, 0));
}

#[test]
fn a_draft_is_given_apart_from_the_issued() {
    let dir = dir("drafts-apart");
    let draft = crate::invoice::save_draft(&dir, &Invoice { format: 2, currency: "EUR".into(), ..Invoice::default() }).unwrap();
    let every = every(&dir, &settings(), None);
    assert_eq!((every.issued.len(), every.drafts.len(), every.lines.len()), (0, 1, 1));
    assert_eq!((every.drafts[0].draft.as_str(), every.lines[0].address.clone(), every.lines[0].standing), (draft.draft.as_str(), crate::links::draft_uri(&draft.draft), Standing::Draft));
}
