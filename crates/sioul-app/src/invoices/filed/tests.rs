// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use sioul_core::config::{IdSetting, InvoiceSettings};
use sioul_core::words::Words;
use std::path::PathBuf;

const NOW: i64 = 1_800_000_000_000;
const ME: (&str, &str) = ("Studio Exemple", "732829320");
const SHOP: (&str, &str) = ("Exemple Fournitures", "404833048");

/// A test's own invoices' folder.
struct Own(PathBuf);

impl Own {
    fn new(name: &str) -> Own {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("filed-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Own(dir)
    }

    /// A file filed, its text read in `way` when it has one; its address.
    fn file(&self, bytes: &[u8], name: &str, source: &str, text: Option<(Way, &str)>) -> String {
        let offer = Offer { bytes, name, source, text, ..Offer::default() };
        match filed::file(&self.0, "desk", &offer, &settings(), &Words::builtin(), "2026-12-01".parse().unwrap(), NOW).unwrap() {
            Outcome::Filed(address) => address,
            other => panic!("{other:?}"),
        }
    }

    fn one(&self, address: &str) -> Filed {
        filed::find(&self.0, address).unwrap().unwrap()
    }

    fn every(&self) -> Every {
        all::every(&self.0, &settings(), None)
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn settings() -> InvoiceSettings {
    InvoiceSettings { name: ME.0.into(), ids: vec![IdSetting { kind: "siren".into(), value: ME.1.into(), printed: true }], ..InvoiceSettings::default() }
}

/// An electronic invoice of 120.00 EUR.
fn xml(number: &str, seller: (&str, &str), buyer: (&str, &str)) -> Vec<u8> {
    let party = |tag: &str, (name, siren): (&str, &str)| format!("<{tag}><Party><PartyLegalEntity><RegistrationName>{name}</RegistrationName><CompanyID schemeID=\"0002\">{siren}</CompanyID></PartyLegalEntity></Party></{tag}>");
    format!(
        "<Invoice xmlns=\"urn:oasis:names:specification:ubl:schema:xsd:Invoice-2\"><ID>{number}</ID><IssueDate>2026-11-05</IssueDate><InvoiceTypeCode>380</InvoiceTypeCode><DocumentCurrencyCode>EUR</DocumentCurrencyCode>{}{}<LegalMonetaryTotal><TaxInclusiveAmount currencyID=\"EUR\">120.00</TaxInclusiveAmount><PayableAmount currencyID=\"EUR\">120.00</PayableAmount></LegalMonetaryTotal></Invoice>",
        party("AccountingSupplierParty", seller),
        party("AccountingCustomerParty", buyer)
    )
    .into_bytes()
}

/// Only what the core files is offered: never a program, nor a name that hides one.
#[test]
fn a_pdf_an_electronic_invoice_or_a_picture_is_offered() {
    for name in ["a.pdf", "A.PDF", "a.xml", "a.jpg", "a.jpeg", "a.png", "a.webp", "a.tiff", "a.heic"] {
        assert!(kind_fits(name), "{name}");
    }
    for name in ["a", "", "pdf", "a.zip", "a.exe", "a.pdf.exe", "a.docx", "a.html"] {
        assert!(!kind_fits(name), "{name}");
    }
}

/// A filed invoice's row: who, how much, where it stands and where it comes
/// from, its address what opens it; received and issued told apart.
#[test]
fn a_filed_invoice_has_its_row() {
    let own = Own::new("row");
    let received = own.file(&xml("F-120", SHOP, ME), "bill.xml", "shop.example", None);
    let issued = own.file(&xml("B-7", ME, SHOP), "mine.xml", "mid:one@example.org", None);
    let rows = rows(&own.every(), &|_| false);
    assert_eq!(rows.len(), 2);
    let of = |address: &str| rows.iter().find(|r| r["filed"] == address).unwrap();
    let r = of(&received);
    assert_eq!((&r["number"], &r["client"], &r["direction"], &r["standing"], &r["year"], &r["day"]), (&json!("F-120"), &json!(SHOP.0), &json!("received"), &json!("to-pay"), &json!("2026"), &json!("2026-11-05")));
    assert_eq!((&r["key"], &r["total"], &r["status_words"]), (&json!(received), &json!(money_in(12_000, "EUR")), &json!(text("invoice-standing-to-pay"))));
    assert_eq!(r["from"], say("invoices-external-from", &[("source", "shop.example".into())]));
    assert_eq!((&r["read_only"], &r["to_complete"], &r["also"]), (&json!(true), &json!(""), &json!([])));
    let r = of(&issued);
    assert_eq!((&r["direction"], &r["client"]), (&json!("issued"), &json!(SHOP.0)));
    assert_eq!(r["from"], say("invoices-external-from", &[("source", text("invoice-source-mail"))]), "a mail, never its address");
}

/// What nobody said stays empty, and is said missing; never a zero.
#[test]
fn what_is_missing_is_said_and_never_a_zero() {
    let own = Own::new("missing");
    let address = own.file(b"%PDF-1.7 nothing read", "scan.pdf", "", None);
    let every = own.every();
    let row = &rows(&every, &|_| false)[0];
    assert_eq!((&row["total"], &row["day"], &row["client"], &row["title"], &row["from"]), (&json!(""), &json!(""), &json!(""), &json!("scan.pdf"), &json!("")));
    let said = row["to_complete"].as_str().unwrap();
    assert!(said.contains(&text("invoice-filed-field-total")) && said.contains(&text("invoice-filed-field-number")), "{said}");
    let card = card_view(&own.one(&address), &every.lines[0], &every.lines, &Lives::load_whole(&own.0).unwrap(), json!({}));
    assert_eq!((&card["fields"]["total"]["value"], &card["fields"]["total"]["way"], &card["fields"]["total"]["words"]), (&json!(""), &json!(""), &json!("")));
    assert_eq!((&card["to_check"], &card["from"]), (&json!(false), &json!(text("invoice-file-from-file"))));
    assert!(!card["missing"].as_array().unwrap().is_empty());
}

/// The card says how each field is known; what its text gave is to check
/// until saved, and saved as shown it is said by the person.
#[test]
fn the_card_says_how_each_field_is_known() {
    let own = Own::new("card");
    let address = own.file(b"%PDF-1.7 a text", "bill.pdf", "shop.example", Some((Way::Text, "Exemple Fournitures\nFacture n° F-120\nDate : 05/11/2026\nTotal TTC : 120,00 €\n")));
    let view = || {
        let every = own.every();
        card_view(&own.one(&address), &every.lines[0], &every.lines, &Lives::load_whole(&own.0).unwrap(), json!({}))
    };
    let card = view();
    assert_eq!(card["to_check"], true);
    let read: Vec<&str> = SHOWN.iter().copied().filter(|f| card["fields"][*f]["way"] == "text").collect();
    assert!(!read.is_empty(), "{card}");
    assert!(read.iter().all(|f| card["fields"][*f]["words"] == text("invoice-file-way-text")));
    // One left as it was read, one changed.
    let field = read[0];
    let raw = card["fields"][field]["raw"].as_str().unwrap().to_string();
    let asked = json!({ "checked": { field: raw }, "fields": { "direction": "received", "due": "2026-12-05" } });
    let ids = save(&own.0, &own.one(&address), &asked, ME.0).unwrap();
    assert!(!ids.is_empty());
    let card = view();
    assert_eq!((&card["fields"][field]["way"], &card["fields"]["due"]["way"], &card["to_check"]), (&json!("said"), &json!("said"), &json!(false)));
    filed::take_back(&own.0, "desk", &ids).unwrap();
    assert_eq!((&view()["fields"][field]["way"], &view()["fields"]["due"]["value"]), (&json!("text"), &json!("")), "Undo: as it was read");
}

/// What a field's text says: an amount in the language's own writing, a
/// currency of three letters; what does not read is refused, never kept as
/// something else; a field the card does not show is not written.
#[test]
fn what_is_typed_is_read_or_refused() {
    let own = Own::new("typed");
    let address = own.file(b"%PDF-1.7", "scan.pdf", "", None);
    let one = own.one(&address);
    let said = |fields: Value| fields_said(&one, &json!({ "fields": fields }), ME.0);
    let typed = amount_text(123_456);
    assert_eq!(said(json!({ "total": typed })).unwrap(), [("total".to_string(), "1234.56".to_string())]);
    assert_eq!(said(json!({ "total": "" })).unwrap(), [("total".to_string(), String::new())], "emptied: not known, never zero");
    assert_eq!(said(json!({ "total": "a lot" })), Err(text("invoices-amount-unread")));
    assert_eq!(said(json!({ "currency": "euros" })), Err(text("invoice-file-currency-unread")));
    assert_eq!(said(json!({ "file_name": "x", "source": "y" })).unwrap(), []);
    // « I issued it »: by the person, unless who did is said.
    assert_eq!(said(json!({ "direction": "issued" })).unwrap(), [("direction".to_string(), "issued".to_string()), ("seller".to_string(), ME.0.to_string())]);
    assert!(said(json!({ "direction": "issued", "seller": "Autre" })).unwrap().contains(&("seller".to_string(), "Autre".to_string())));
    assert_eq!(said(json!({ "direction": "received" })).unwrap(), [("direction".to_string(), "received".to_string())]);
    // What changed since the card was shown is not said right for it.
    assert_eq!(fields_said(&one, &json!({ "checked": { "number": "F-1" } }), ME.0).unwrap(), []);
}

/// A number typed for an invoice issued elsewhere is the person's: Sioul
/// holds it. For one received, it is not.
#[test]
fn a_number_typed_for_one_you_issued_is_held() {
    let own = Own::new("number");
    let mine = own.file(b"%PDF-1.7 one", "one.pdf", "", None);
    let theirs = own.file(b"%PDF-1.7 two", "two.pdf", "", None);
    save(&own.0, &own.one(&mine), &json!({ "fields": { "direction": "issued", "number": "2026-014" } }), ME.0).unwrap();
    save(&own.0, &own.one(&theirs), &json!({ "fields": { "direction": "received", "number": "2026-015" } }), ME.0).unwrap();
    let held = elsewhere::held(&own.0, &settings(), &[]).ok().unwrap();
    let on = "2026-12-01".parse().unwrap();
    let pattern = sioul_core::invoice::series::Pattern::parse("{YYYY}-{N:3}", sioul_core::invoice::series::Reset::Yearly).unwrap();
    assert!(held.iter().any(|h| h.is(&pattern, on, "2026-014", 14)), "the next invoice never takes it");
    assert!(!held.iter().any(|h| h.is(&pattern, on, "2026-015", 15)), "a supplier's number is theirs");
}

/// Two that may be one are asked about once; « the same » joins them and
/// « not the same » keeps them apart, each taken back by Undo.
#[test]
fn the_same_invoice_is_asked_once() {
    let own = Own::new("same");
    let one = own.file(b"%PDF-1.7 one", "one.pdf", "shop.example", None);
    let two = own.file(b"%PDF-1.7 two", "two.pdf", "", None);
    for address in [&one, &two] {
        filed::set_fields(&own.0, "desk", address, &[("direction", "received"), ("number", "F-120"), ("seller", SHOP.0), ("day", "2026-11-05"), ("total", "120.00"), ("currency", "EUR")], NOW).unwrap();
    }
    let asked = || questions(&own.every().lines);
    assert_eq!(asked().len(), 1, "a pair, once");
    let q = &asked()[0];
    assert!([&q["one"], &q["other"]].contains(&&json!(one)) && [&q["one"], &q["other"]].contains(&&json!(two)));
    assert!(q["one_words"].as_str().unwrap().contains(SHOP.0), "{q}");
    let ids = same(&own.0, "same", &one, &two).unwrap();
    let every = own.every();
    assert_eq!((every.lines.len(), asked().len()), (1, 0));
    assert_eq!(rows(&every, &|_| false)[0]["also"].as_array().unwrap().len(), 1, "how else it came");
    // Taken out of its line again, the whole undone after.
    let apart = same(&own.0, "not-same", &one, &two).unwrap();
    assert_eq!((own.every().lines.len(), asked().len()), (2, 0));
    filed::take_back(&own.0, "desk", &apart).unwrap();
    filed::take_back(&own.0, "desk", &ids).unwrap();
    assert_eq!((own.every().lines.len(), asked().len()), (2, 1), "asked again");
    let not = same(&own.0, "not-same", &one, &two).unwrap();
    assert_eq!((own.every().lines.len(), asked().len()), (2, 0));
    filed::take_back(&own.0, "desk", &not).unwrap();
    assert_eq!(asked().len(), 1);
}

/// A store that does not read is said, never shown as an empty list.
#[test]
fn a_store_that_does_not_read_is_said() {
    let own = Own::new("unread");
    own.file(&xml("F-120", SHOP, ME), "bill.xml", "", None);
    assert!(unread(&own.every()).is_empty());
    let life = sioul_core::invoice::lives::own_path(&own.0, "desk");
    std::fs::write(life, b"not = [a life").unwrap();
    assert!(!unread(&own.every()).is_empty());
}
