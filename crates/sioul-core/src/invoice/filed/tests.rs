// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::config::IdSetting;
use crate::invoice::lives::{Book, own_path};

const NOW: i64 = 1_800_000_000_000;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-filed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn today() -> Date {
    "2026-12-01".parse().unwrap()
}

fn party(tag: &str, name: &str, siren: &str) -> String {
    format!("<{tag}><Party><PartyLegalEntity><RegistrationName>{name}</RegistrationName><CompanyID schemeID=\"0002\">{siren}</CompanyID></PartyLegalEntity></Party></{tag}>")
}

fn xml(number: &str, seller: (&str, &str), buyer: (&str, &str)) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"><ID>{number}</ID><IssueDate>2026-11-05</IssueDate><DueDate>2026-12-05</DueDate><InvoiceTypeCode>380</InvoiceTypeCode><DocumentCurrencyCode>EUR</DocumentCurrencyCode>{}{}<LegalMonetaryTotal><TaxExclusiveAmount currencyID=\"EUR\">100.00</TaxExclusiveAmount><TaxInclusiveAmount currencyID=\"EUR\">120.00</TaxInclusiveAmount><PayableAmount currencyID=\"EUR\">120.00</PayableAmount></LegalMonetaryTotal></Invoice>",
        party("AccountingSupplierParty", seller.0, seller.1),
        party("AccountingCustomerParty", buyer.0, buyer.1)
    )
    .into_bytes()
}

const SHOP: (&str, &str) = ("Exemple Fournitures", "404833048");
const ME: (&str, &str) = ("Studio Exemple", "732829320");

fn settings() -> InvoiceSettings {
    InvoiceSettings { name: ME.0.into(), ids: vec![IdSetting { kind: "siret".into(), value: format!("{} 00074", ME.1), printed: true }], ..InvoiceSettings::default() }
}

fn put(dir: &Path, device: &str, offer: &Offer<'_>, now: i64) -> Outcome {
    file(dir, device, offer, &settings(), &Words::builtin(), today(), now).unwrap()
}

fn offer(bytes: &[u8]) -> Offer<'_> {
    Offer { bytes, name: "facture.xml", source: "shop.example", ..Offer::default() }
}

fn filed(outcome: Outcome) -> String {
    match outcome {
        Outcome::Filed(address) => address,
        other => panic!("{other:?}"),
    }
}

fn only(dir: &Path) -> Filed {
    let mut all = all(dir).unwrap();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

/// What one device wrote, given to another: every file but the other's own life.
fn exchange(from: &Path, to: &Path) {
    for folder in [FOLDER, lives::FOLDER] {
        let Ok(entries) = std::fs::read_dir(from.join(folder)) else { continue };
        for path in entries.map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
            std::fs::create_dir_all(to.join(folder)).unwrap();
            let there = to.join(folder).join(path.file_name().unwrap());
            if folder == FOLDER || !there.exists() || path.file_name().unwrap() != "desk.toml" && to.ends_with("desk") || path.file_name().unwrap() == "desk.toml" && !to.ends_with("desk") {
                std::fs::copy(&path, there).unwrap();
            }
        }
    }
}

#[test]
fn an_electronic_invoice_is_filed_with_what_its_data_says() {
    let dir = dir("data");
    let bytes = xml("F-2026-0042", SHOP, ME);
    let address = filed(put(&dir, "desk", &Offer { name: "/home/someone/facture.xml", ..offer(&bytes) }, NOW));
    let one = only(&dir);
    assert_eq!(one.address(), address);
    assert_eq!(parse_address(&address), Some(&sha256(&bytes)[..32]));
    assert_eq!((one.get("number"), one.get("day"), one.get("due"), one.get("total"), one.get("before_tax"), one.get("currency")), ("F-2026-0042", "2026-11-05", "2026-12-05", "120.00", "100.00", "EUR"));
    assert_eq!((one.get("seller"), one.get("seller_ids"), one.get("direction"), one.other_party()), (SHOP.0, "siren:404833048", "received", SHOP.0));
    assert_eq!((one.file_name(), one.source(), one.filed_on()), ("facture.xml", "shop.example", Some(today())), "never the path");
    assert_eq!((one.way("number"), one.missing(), one.state), (Some(Way::Data), vec![], State::Kept));
    assert_eq!((one.record.kind.as_str(), one.record.size, one.title().as_str()), ("application/xml", bytes.len() as u64, "Exemple Fournitures F-2026-0042"));
    assert_eq!(one.original().unwrap(), bytes, "the original, as it came");
    assert_eq!(data(&one).unwrap().unwrap().number, "F-2026-0042");
    // The same file again is known, and nothing is written.
    let life = std::fs::read(own_path(&dir, "desk")).unwrap();
    assert_eq!(put(&dir, "desk", &offer(&bytes), NOW + 5), Outcome::Known { address, repaired: false });
    assert_eq!(std::fs::read(own_path(&dir, "desk")).unwrap(), life);
}

#[test]
fn only_a_pdf_an_electronic_invoice_or_a_picture_is_filed() {
    let dir = dir("sort");
    let not = |offer: &Offer<'_>| match put(&dir, "desk", offer, NOW) {
        Outcome::NotOne(why) => why,
        other => panic!("{other:?}"),
    };
    assert_eq!(not(&offer(b"")), Why::Empty);
    assert_eq!(not(&offer(b"<html><body>facture</body></html>")), Why::NotAnInvoice);
    assert_eq!(not(&Offer { name: "facture.pdf", ..offer(b"plain words") }), Why::Unknown, "by its content, not its name");
    assert_eq!(not(&Offer { name: "facture.pdf.exe", ..offer(b"%PDF-1.7") }), Why::Program);
    assert_eq!(not(&Offer { mime: "application/x-msdownload", ..offer(b"%PDF-1.7") }), Why::Program);
    let mut large = b"%PDF-1.7".to_vec();
    large.resize(LARGEST + 1, 0);
    assert_eq!(not(&offer(&large)), Why::TooLarge);
    large.pop();
    filed(put(&dir, "desk", &offer(&large), NOW));
    assert_eq!(all(&dir).unwrap().len(), 1, "a refused file leaves nothing");
    // A PDF without data, and a picture whose name says otherwise: kept, to complete.
    filed(put(&dir, "desk", &Offer { name: "scan.pdf", ..offer(b"\xFF\xD8\xFF\xE0 a picture") }, NOW));
    let picture = all(&dir).unwrap().into_iter().find(|f| f.record.kind == "image/jpeg").unwrap();
    assert_eq!((picture.missing(), picture.title().as_str()), (vec!["number", "seller", "day", "total"], "scan.pdf"));
}

#[test]
fn the_direction_comes_from_the_identifiers_then_from_one_name_alone() {
    let of = |seller, buyer, settings: &InvoiceSettings| direction(&einvoice::from_bytes(&xml("F-1", seller, buyer)).unwrap(), settings, today());
    assert_eq!(of(SHOP, ME, &settings()), "received");
    assert_eq!(of(ME, SHOP, &settings()), "issued");
    assert_eq!(of(ME, ME, &settings()), "", "both");
    assert_eq!(of(SHOP, ("Autre Exemple", "552100554"), &settings()), "", "neither");
    // One's name on a party with another's identifier is another's.
    assert_eq!(of(SHOP, (ME.0, "552100554"), &settings()), "");
    let named = InvoiceSettings { name: ME.0.into(), ..InvoiceSettings::default() };
    assert_eq!(of(SHOP, ME, &named), "received");
    assert_eq!(of((ME.0, "404833048"), ME, &named), "", "two names match");
    assert_eq!(of(SHOP, ME, &InvoiceSettings::default()), "");
    assert_eq!(identity("vat", "FR 44 732 829 320"), identity("siret", "73282932000074"));
}

#[test]
fn a_field_said_wins_over_a_field_read_whatever_the_clocks() {
    let dir = dir("said");
    let bytes = xml("F-2026-0042", SHOP, ME);
    let address = filed(put(&dir, "desk", &offer(&bytes), NOW));
    // Said by a device whose clock is a year behind.
    let ids = set_fields(&dir, "phone", &address, &[("number", "F-42"), ("due", "")], NOW - 365 * DAY_MS).unwrap();
    assert_eq!((only(&dir).get("number"), only(&dir).way("number")), ("F-42", Some(Way::Said)));
    assert_eq!((only(&dir).get("due"), only(&dir).way("due")), ("", Some(Way::Said)), "an emptied field is a word");
    // The same said again is no word; read again, it stays.
    assert!(set_fields(&dir, "desk", &address, &[("number", " F-42 ")], NOW).unwrap().is_empty());
    put(&dir, "desk", &offer(&bytes), NOW + DAY_MS);
    assert_eq!(only(&dir).get("number"), "F-42");
    // Its Undo gives back what was read.
    take_back(&dir, "phone", &ids).unwrap();
    assert_eq!((only(&dir).get("number"), only(&dir).get("due")), ("F-2026-0042", "2026-12-05"));
    for (field, value) in [("day", "5 novembre"), ("total", "cent"), ("currency", "euros"), ("direction", "sent"), ("kind", "letter"), ("colour", "blue")] {
        assert!(set_fields(&dir, "desk", &address, &[("number", "never"), (field, value)], NOW).is_err(), "{field}");
    }
    assert_eq!(only(&dir).get("number"), "F-2026-0042", "one refused, none said");
}

/// Two devices say a field at once; then one whose clock runs a year ahead
/// says it, and the other says it again after reading that: the last said wins.
#[test]
fn two_devices_say_a_field_and_a_clock_set_ahead_wins_nothing() {
    let (desk, phone) = (dir("two").join("desk"), dir("two").join("phone"));
    let bytes = xml("F-2026-0042", SHOP, ME);
    std::fs::create_dir_all(&desk).unwrap();
    std::fs::create_dir_all(&phone).unwrap();
    let address = filed(put(&desk, "desk", &offer(&bytes), NOW));
    assert_eq!(filed(put(&phone, "phone", &offer(&bytes), NOW)), address, "the same file on two devices is one");
    let files = |dir: &Path| {
        let mut all: Vec<_> = std::fs::read_dir(dir.join(FOLDER)).unwrap().map(|e| e.unwrap()).filter(|e| !e.file_name().to_string_lossy().starts_with('.')).map(|e| (e.file_name(), std::fs::read(e.path()).unwrap())).collect();
        all.sort();
        all
    };
    assert_eq!(files(&desk), files(&phone), "the same bytes on both: no conflicted copy");
    set_fields(&desk, "desk", &address, &[("number", "desk")], NOW + 1).unwrap();
    set_fields(&phone, "phone", &address, &[("number", "phone")], NOW + 1).unwrap();
    exchange(&desk, &phone);
    exchange(&phone, &desk);
    assert_eq!(only(&desk).get("number"), only(&phone).get("number"), "both read one");
    set_fields(&phone, "phone", &address, &[("number", "ahead")], NOW + 365 * DAY_MS).unwrap();
    exchange(&phone, &desk);
    assert_eq!(only(&desk).get("number"), "ahead");
    set_fields(&desk, "desk", &address, &[("number", "last")], NOW + 3).unwrap();
    exchange(&desk, &phone);
    assert_eq!((only(&desk).get("number"), only(&phone).get("number")), ("last", "last"));
}

#[test]
fn of_two_readings_the_surest_way_then_the_newest_reader_wins() {
    let word = |way, reader, value: &str, at| FiledField { id: format!("{way:?}{reader}{at}"), invoice: "a".into(), field: "number".into(), value: value.into(), way, reader, at };
    let read = |words: Vec<FiledField>| Lives::of(&[Book { filed_fields: words, ..Book::default() }]).filed["a"].field("number").map(|w| w.value.clone()).unwrap_or_default();
    assert_eq!(read(vec![word(Way::Text, 1, "text", 9), word(Way::Data, 1, "data", 1), word(Way::Picture, 7, "picture", 10)]), "data");
    assert_eq!(read(vec![word(Way::Data, 2, "newer", 1), word(Way::Data, 1, "older", 9)]), "newer");
    assert_eq!(read(vec![word(Way::Data, 1, "first", 1), word(Way::Data, 2, "", 2), word(Way::Text, 1, "text", 1)]), "text", "no longer read there");
    assert_eq!(read(vec![word(Way::Data, 9, "data", 99), word(Way::Said, 0, "", 1)]), "", "emptied by the person");
    // A newer reader's words are never written over by this one's.
    let life = Lives::of(&[Book { filed_fields: vec![word(Way::Data, DATA_READER + 1, "newer", 1)], ..Book::default() }]).filed["a"].clone();
    assert!(new_readings(&life, &[(Way::Data, DATA_READER, vec![("number", "older".into())])]).is_empty());
    // A way a newer Sioul writes reads as the least sure.
    let way: Book = toml::from_str("[[filed-field]]\nid = \"x\"\ninvoice = \"a\"\nfield = \"number\"\nvalue = \"v\"\nway = \"stars\"\n").unwrap();
    assert_eq!(way.filed_fields[0].way, Way::Picture);
}

#[test]
fn a_text_gives_only_what_is_sure() {
    let read = |text: &str| from_text(&Words::builtin(), text).into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ");
    assert_eq!(read("Exemple Fournitures\nFacture n° F-2026-0042 du 5 novembre 2026\nTotal HT 100,00 €\nTotal TTC 120,00 €\nÉchéance : 05/12/2026"), "number=F-2026-0042 day=2026-11-05 due=2026-12-05 currency=EUR total=120.00");
    assert_eq!(read("INVOICE #INV-77\nInvoice date: November 5, 2026\nDue date: December 5, 2026\nTotal: $120.00"), "number=INV-77 day=2026-11-05 due=2026-12-05 currency=USD total=120.00");
    // Two numbers, two totals, a day alone: not sure.
    assert_eq!(read("Facture n° F-1\nen remplacement de la facture n° F-2\nTotal 10,00 €\nTotal 12,00 €\nLyon, le 5 novembre 2026"), "");
    assert_eq!(read("Facture du 5 novembre 2026"), "day=2026-11-05");
    assert_eq!(read("Facture : 120,00 €\nFacture : 12/11/2026"), "day=2026-11-12");
    assert_eq!(read("Total TVA 20,00 €\nTotal partiel 30,00 €\nTotal 10,00 € 12,00 €"), "");
}

#[test]
fn a_text_read_is_said_as_read_from_the_text() {
    let dir = dir("text");
    let text = "Facture n° F-2026-0042 du 5 novembre 2026\nTotal TTC 120,00 €";
    filed(put(&dir, "desk", &Offer { text: Some((Way::Text, text)), ..offer(b"%PDF-1.7 no data") }, NOW));
    let one = only(&dir);
    assert_eq!((one.get("number"), one.way("number"), one.total_cents()), ("F-2026-0042", Some(Way::Text), Some(12_000)));
    assert_eq!((one.missing(), one.get("direction")), (vec!["seller"], ""));
}

/// Stopped after the original, or after the record: listed, to complete,
/// never lost; the same file filed again finishes it.
#[test]
fn a_filing_stopped_halfway_is_finished() {
    let dir = dir("halfway");
    let bytes = xml("F-2026-0042", SHOP, ME);
    let key = sha256(&bytes)[..32].to_string();
    std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
    std::fs::write(dir.join(FOLDER).join(format!("{key}.xml")), &bytes).unwrap();
    // A file half written is no invoice.
    std::fs::write(dir.join(FOLDER).join(format!("{key}.xml.new")), b"half").unwrap();
    std::fs::write(dir.join(FOLDER).join("notes.txt"), b"not one").unwrap();
    let one = only(&dir);
    assert_eq!((one.state, one.record.size, one.record.kind.as_str(), one.missing().len()), (State::Kept, bytes.len() as u64, "application/xml", 4));
    assert!(!record_path(&dir, &key).exists(), "reading writes nothing");
    assert_eq!(tidy(&dir, "desk", NOW).unwrap(), Tidied { recorded: 1, purged: 0 });
    assert_eq!(tidy(&dir, "desk", NOW).unwrap(), Tidied::default());
    let recorded = std::fs::read(record_path(&dir, &key)).unwrap();
    assert_eq!(put(&dir, "desk", &offer(&bytes), NOW), Outcome::Filed(address(&key)), "no word said it yet");
    assert_eq!((only(&dir).get("number"), std::fs::read(record_path(&dir, &key)).unwrap()), ("F-2026-0042", recorded));
}

#[test]
fn a_damaged_original_is_said_and_never_used_and_the_same_file_repairs_it() {
    let dir = dir("damaged");
    let bytes = xml("F-2026-0042", SHOP, ME);
    let address = filed(put(&dir, "desk", &offer(&bytes), NOW));
    let path = only(&dir).path.unwrap();
    std::fs::write(&path, b"other bytes").unwrap();
    let one = only(&dir);
    assert_eq!(one.state, State::Damaged);
    assert!(one.original().is_err() && data(&one).is_err());
    assert_eq!(one.get("number"), "F-2026-0042", "what was read stays");
    tidy(&dir, "desk", NOW).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"other bytes", "never written over by itself");
    assert_eq!(put(&dir, "desk", &offer(&bytes), NOW), Outcome::Known { address: address.clone(), repaired: true });
    assert_eq!((only(&dir).state, std::fs::read(&path).unwrap()), (State::Kept, bytes.clone()));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(only(&dir).state, State::Missing);
    assert_eq!(put(&dir, "desk", &offer(&bytes), NOW), Outcome::Known { address, repaired: true });
}

#[test]
fn a_removal_keeps_the_original_for_its_undo_then_takes_it_out() {
    let dir = dir("removal");
    let bytes = xml("F-2026-0042", SHOP, ME);
    let address = filed(put(&dir, "desk", &offer(&bytes), NOW));
    set_fields(&dir, "desk", &address, &[("number", "F-42")], NOW).unwrap();
    assert_eq!(remove(&dir, "desk", &address, false, NOW).unwrap(), Removal::Removed, "one received asks nothing");
    assert_eq!(remove(&dir, "desk", &address, false, NOW).unwrap(), Removal::NotThere);
    assert!(all(&dir).unwrap().is_empty() && find(&dir, &address).unwrap().is_none());
    assert!(restore(&dir, "desk", &address, NOW + 10).unwrap());
    assert!(!restore(&dir, "desk", &address, NOW + 10).unwrap());
    assert_eq!((only(&dir).get("number"), only(&dir).file_name()), ("F-42", "facture.xml"));
    // Removed again, then filed again: back, with what was said of it.
    remove(&dir, "desk", &address, false, NOW + 20).unwrap();
    assert_eq!(put(&dir, "desk", &offer(&bytes), NOW + 30), Outcome::Filed(address.clone()));
    assert_eq!(only(&dir).get("number"), "F-42");
    // Removed for good: another device takes it out once the delay is past, and not before.
    remove(&dir, "desk", &address, false, NOW + 40).unwrap();
    assert_eq!(tidy(&dir, "phone", NOW + KEPT_MS).unwrap().purged, 0);
    assert_eq!(tidy(&dir, "phone", NOW + KEPT_MS + 40).unwrap().purged, 1);
    assert_eq!(listed(&dir).unwrap().len(), 0);
    assert_eq!(tidy(&dir, "phone", NOW + KEPT_MS + 40).unwrap(), Tidied::default());
    // A copy that comes back from a device long away goes again.
    std::fs::write(dir.join(FOLDER).join(format!("{}.xml", parse_address(&address).unwrap())), &bytes).unwrap();
    assert!(all(&dir).unwrap().is_empty());
    assert_eq!(tidy(&dir, "phone", NOW + KEPT_MS + 50).unwrap().purged, 1);
    assert_eq!(put(&dir, "desk", &offer(&bytes), NOW + KEPT_MS + 60), Outcome::Filed(address));
    assert_eq!((only(&dir).state, only(&dir).get("number")), (State::Kept, "F-42"));
}

#[test]
fn the_undo_of_an_agent_ends_before_the_original_goes() {
    assert!(KEPT_MS > crate::agentwrites::KEPT_MS);
}

/// A removal and a field said on two devices at once: removed on both, and
/// the field is there when it comes back.
#[test]
fn a_field_said_elsewhere_does_not_undo_a_removal() {
    let (desk, phone) = (dir("cross").join("desk"), dir("cross").join("phone"));
    std::fs::create_dir_all(&desk).unwrap();
    std::fs::create_dir_all(&phone).unwrap();
    let bytes = xml("F-2026-0042", SHOP, ME);
    let address = filed(put(&desk, "desk", &offer(&bytes), NOW));
    exchange(&desk, &phone);
    remove(&desk, "desk", &address, false, NOW + 1).unwrap();
    set_fields(&phone, "phone", &address, &[("number", "F-42")], NOW + 2).unwrap();
    exchange(&desk, &phone);
    exchange(&phone, &desk);
    assert!(all(&desk).unwrap().is_empty() && all(&phone).unwrap().is_empty());
    restore(&phone, "phone", &address, NOW + 3).unwrap();
    exchange(&phone, &desk);
    assert_eq!((only(&desk).get("number"), only(&phone).get("number")), ("F-42", "F-42"));
}

#[test]
fn a_removal_said_by_a_clock_set_ahead_ends_all_the_same() {
    let dir = dir("ahead");
    let address = filed(put(&dir, "desk", &offer(&xml("F-1", SHOP, ME)), NOW));
    remove(&dir, "phone", &address, false, NOW + 3_650 * DAY_MS).unwrap();
    assert_eq!(tidy(&dir, "desk", NOW).unwrap().purged, 0);
    assert!(all(&dir).unwrap().is_empty(), "still removed");
    assert_eq!(tidy(&dir, "desk", NOW + KEPT_MS).unwrap().purged, 1, "counted from this device's word");
}

#[test]
fn nothing_goes_while_a_life_file_does_not_read_or_is_newer() {
    let dir = dir("unread");
    let address = filed(put(&dir, "desk", &offer(&xml("F-1", SHOP, ME)), NOW));
    remove(&dir, "desk", &address, false, NOW).unwrap();
    let phone = own_path(&dir, "phone");
    for text in ["not toml = = ", "format = 99\n"] {
        std::fs::write(&phone, text).unwrap();
        assert_eq!(tidy(&dir, "desk", NOW + 2 * KEPT_MS).unwrap().purged, 0);
        assert_eq!(std::fs::read_to_string(&phone).unwrap(), text);
    }
    std::fs::remove_file(&phone).unwrap();
    assert_eq!(tidy(&dir, "desk", NOW + 2 * KEPT_MS).unwrap().purged, 1);
}

#[test]
fn a_numbered_invoice_issued_elsewhere_asks_once_more() {
    let dir = dir("issued");
    let address = filed(put(&dir, "desk", &offer(&xml("A-7", ME, SHOP)), NOW));
    assert_eq!(only(&dir).other_party(), SHOP.0);
    assert_eq!(remove(&dir, "desk", &address, false, NOW).unwrap(), Removal::Ask);
    assert_eq!(all(&dir).unwrap().len(), 1);
    assert_eq!(remove(&dir, "desk", &address, true, NOW).unwrap(), Removal::Removed);
    assert_eq!(remove(&dir, "desk", "sioul:filed-invoice/../x", true, NOW).unwrap(), Removal::NotThere);
}

/// A folder that cannot be listed is said, never read as « none ».
#[test]
fn a_store_that_is_not_open_is_waited_for() {
    let dir = dir("closed");
    filed(put(&dir, "desk", &offer(&xml("F-1", SHOP, ME)), NOW));
    let folder = dir.join(FOLDER);
    std::fs::rename(&folder, dir.join("aside")).unwrap();
    std::fs::write(&folder, b"not a folder").unwrap();
    assert!(all(&dir).is_err() && tidy(&dir, "desk", NOW).is_err());
    std::fs::remove_file(&folder).unwrap();
    std::fs::rename(dir.join("aside"), &folder).unwrap();
    let life = dir.join(lives::FOLDER);
    std::fs::rename(&life, dir.join("aside")).unwrap();
    std::fs::write(&life, b"not a folder").unwrap();
    assert!(all(&dir).is_err(), "nor what was said of them");
}

/// An older Sioul put back on this device drops the lists it does not know
/// from this device's own file; the originals stay, and what the others said.
#[test]
fn what_an_older_sioul_drops_is_this_devices_words_alone() {
    let dir = dir("older");
    let bytes = xml("F-2026-0042", SHOP, ME);
    let address = filed(put(&dir, "desk", &offer(&bytes), NOW));
    set_fields(&dir, "phone", &address, &[("number", "F-42")], NOW).unwrap();
    let path = own_path(&dir, "desk");
    let mut older: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
    older.remove("filed");
    older.remove("filed-field");
    std::fs::write(&path, toml::to_string(&older).unwrap()).unwrap();
    let one = only(&dir);
    assert_eq!((one.state, one.get("number"), one.get("total")), (State::Kept, "F-42", ""));
    put(&dir, "desk", &offer(&bytes), NOW + 1);
    assert_eq!((only(&dir).get("number"), only(&dir).get("total")), ("F-42", "120.00"));
}

// Filed invoices count nowhere: each part of Sioul that counts invoices,
// over a folder that holds one issued elsewhere, due and unpaid, whose number
// is the next of Sioul's own shape.

fn with_one_issued_elsewhere(name: &str) -> PathBuf {
    let dir = dir(name);
    filed(put(&dir, "desk", &offer(&xml("2026-001", ME, SHOP)), NOW));
    assert_eq!((only(&dir).get("direction"), only(&dir).get("due")), ("issued", "2026-12-05"));
    dir
}

fn books_of(dir: &Path) -> crate::books::Loaded {
    let config = crate::config::Config { invoice: settings(), ..crate::config::Config::default() };
    crate::books::Loaded { money: None, ..crate::books::load(&config, dir, today()) }
}

#[test]
fn a_filed_invoice_is_not_in_the_books() {
    let loaded = books_of(&with_one_issued_elsewhere("books"));
    let tr = crate::i18n::Translator::new("en");
    assert!(crate::books::rows(&loaded.input(), "2026-01-01".parse().unwrap(), "2026-12-31".parse().unwrap(), &tr).is_empty());
    assert_eq!(crate::books::begin(&loaded.input()), None);
}

#[test]
fn a_filed_invoice_is_not_declared() {
    let tr = crate::i18n::Translator::new("en");
    let declared = |dir: &Path| format!("{:?}", crate::books::declarations::of_days(&books_of(dir).input(), "2026-10-01".parse().unwrap(), "2026-12-31".parse().unwrap(), false, &tr));
    assert_eq!(declared(&with_one_issued_elsewhere("declared")), declared(&dir("declared-none")));
}

fn next_number(dir: &Path) -> String {
    use crate::invoice::series;
    let pattern = series::Pattern::parse("{YYYY}-{N:3}", series::Reset::Yearly).unwrap();
    series::next(&pattern, today(), &series::Journal::load(dir), &crate::invoice::numbers_taken(dir).unwrap(), &BTreeMap::new()).0
}

/// A number the person gave elsewhere is never given again: from the moment
/// its invoice is filed, or its number or its direction said.
#[test]
fn a_number_given_elsewhere_is_kept_from_siouls_numbering() {
    let dir = with_one_issued_elsewhere("numbers");
    assert_eq!(next_number(&dir), "2026-002");
    // A supplier's number is not the person's, nor one whose seller nobody said.
    filed(put(&dir, "desk", &offer(&xml("2026-007", SHOP, ME)), NOW));
    let scan = filed(put(&dir, "desk", &Offer { name: "scan.pdf", ..offer(b"%PDF-1.7 no data") }, NOW));
    set_fields(&dir, "desk", &scan, &[("number", "2026-009")], NOW + 1).unwrap();
    assert_eq!(next_number(&dir), "2026-002");
    set_fields(&dir, "desk", &scan, &[("direction", "issued")], NOW + 2).unwrap();
    assert_eq!(next_number(&dir), "2026-010");
    // Another shape than Sioul's takes nothing.
    set_fields(&dir, "desk", &scan, &[("number", "B/9")], NOW + 3).unwrap();
    assert_eq!(next_number(&dir), "2026-002");
}

/// While what was filed cannot be listed, no number is given: one could be given twice.
#[test]
fn no_number_while_the_filed_ones_do_not_read() {
    let dir = dir("numbers-closed");
    std::fs::write(dir.join(FOLDER), b"not a folder").unwrap();
    assert!(crate::invoice::numbers_taken(&dir).is_err());
}

/// A list opens no original: one changed without its size shows as here,
/// one of another size as damaged, and `all` tells both.
#[test]
fn a_list_reads_no_original() {
    let dir = dir("list");
    let bytes = xml("F-1", SHOP, ME);
    let address = filed(put(&dir, "desk", &offer(&bytes), NOW));
    let path = folder(&dir).join(format!("{}.xml", parse_address(&address).unwrap()));
    let states = || (list(&dir, &Lives::load(&dir)).unwrap()[0].state, all(&dir).unwrap()[0].state);
    assert_eq!(states(), (State::Present, State::Kept));
    std::fs::write(&path, b"cut").unwrap();
    assert_eq!(states(), (State::Damaged, State::Damaged));
    std::fs::write(&path, vec![b'x'; bytes.len()]).unwrap();
    assert_eq!(states().0, State::Present);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(states(), (State::Missing, State::Missing));
}

#[test]
fn a_filed_invoice_is_not_owed_by_a_client() {
    let dir = with_one_issued_elsewhere("owed");
    assert!(crate::invoice::all_in(&dir).is_empty() && crate::invoice::drafts_in(&dir).is_empty());
    assert!(crate::invoice::for_clients::issued_in(&dir).is_empty() && crate::invoice::for_clients::drafts_in(&dir).is_empty());
}

#[test]
fn a_filed_invoice_reminds_of_nothing() {
    let dir = with_one_issued_elsewhere("reminded");
    assert!(crate::dated::of_invoices(&crate::invoice::all_in(&dir), today(), &crate::i18n::Translator::new("en")).is_empty());
}

/// Every field of what it says has its row in the fields' table, written as
/// the person's word; the names agents and the life files use are one.
#[test]
fn every_field_it_says_is_in_the_table() {
    let writable = crate::fields::writable("filed-invoice");
    let expected: BTreeSet<String> = FIELDS.iter().chain(&["client", "project", "event"]).map(|f| f.to_string()).collect();
    assert_eq!(writable.iter().cloned().collect::<BTreeSet<_>>(), expected);
    assert_eq!(from_data(&EInvoice::default(), &InvoiceSettings::default(), today()).iter().map(|(f, _)| *f).collect::<Vec<_>>(), FIELDS);
}

fn around(list: &[(&str, &str)]) -> Vec<crate::clients::for_invoices::AroundClient> {
    list.iter().map(|(id, name)| crate::clients::for_invoices::AroundClient { id: id.to_string(), name: name.to_string(), cards: Vec::new(), mark: String::new() }).collect()
}

#[test]
fn a_client_is_tied_by_hand_and_offered_by_one_name_alone() {
    use super::ties::{World, clients_of, ties};
    use crate::invoice::external::ties::Tie;
    let dir = dir("ties");
    let address = filed(put(&dir, "desk", &offer(&xml("A-7", ME, SHOP)), NOW));
    let one = only(&dir);
    let mut world = World { clients: around(&[("c-1", "fournitures EXEMPLE"), ("c-2", "Autre")]), ..World::default() };
    assert_eq!(ties(&one, &world).client, Tie::Offered(vec!["c-1".into()]), "offered, never tied");
    world.clients = around(&[("c-1", SHOP.0), ("c-3", SHOP.0)]);
    assert_eq!(ties(&one, &world).client, Tie::None, "two of one name");
    assert_eq!(clients_of(&one, &world), BTreeSet::from(["c-1".to_string(), "c-3".to_string()]), "each asked whether it is kept");
    world.client.insert(address.clone(), "c-2".into());
    world.hand.insert(address, vec!["sioul:project/p".into(), "sioul:task/t".into(), "sioul:event/e".into()]);
    let tied = ties(&one, &world);
    assert_eq!((tied.client, tied.project.as_str(), tied.event.as_str(), tied.others), (Tie::Hand("c-2".into()), "sioul:project/p", "sioul:event/e", vec!["sioul:task/t".to_string()]));
    assert!(clients_of(&one, &world).contains("c-2"));
}
