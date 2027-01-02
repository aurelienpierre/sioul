// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The life of invoices, on fictional businesses of example.org; their SIREN,
//! SIRET and VAT numbers are made up and pass their checks.

use super::*;
use crate::config::{IdSetting, LineSetting, TaxSetting};
use crate::invoice::record::Status;
use crate::invoice::{all_in, draft_in, drafts_in, find_in, html, remove_draft, save_draft};
use crate::clients::{Clients, Profile};
use crate::contacts::{Contact, Labeled};
use crate::timelog::{self, Session};
use std::path::PathBuf;

const SIREN: &str = "732 829 320";
const SIRET: &str = "732 829 320 00017";
const CLIENT_SIREN: &str = "904 123 452";
const CLIENT_SIRET: &str = "904 123 452 00008";
const DESK: &str = "desk-1";

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn en() -> Translator {
    Translator::new("en")
}

/// Folders of a test's own: invoices, time, notes.
struct Place {
    root: PathBuf,
}

impl Place {
    fn new(name: &str) -> Place {
        let root = std::env::temp_dir().join(format!("sioul-life-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("notes")).unwrap();
        Place { root }
    }
    fn invoices(&self) -> PathBuf {
        self.root.join("invoices")
    }
    fn time(&self) -> PathBuf {
        self.root.join("time")
    }
    fn ledger(&self) -> PathBuf {
        self.root.join("notes").join(crate::budget::LEDGER)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A French EI micro-entrepreneur, as Settings says it now.
fn french(scheme: &str) -> InvoiceSettings {
    InvoiceSettings {
        preset: "fr".into(),
        legal_form: "ei".into(),
        regime: "micro".into(),
        name: "Camille Exemple".into(),
        address: "2 place de l’Exemple".into(),
        postcode: "69001".into(),
        city: "Lyon".into(),
        ids: vec![IdSetting { kind: "siret".into(), value: SIRET.into(), printed: true }],
        tax: vec![TaxSetting { from: String::new(), scheme: scheme.into(), mention: String::new() }],
        rate: 60.0,
        ..InvoiceSettings::default()
    }
}

fn business() -> Client {
    Client {
        kind: "business".into(),
        name: "Studio Lumen".into(),
        address: Address { lines: vec!["1 rue de l’Exemple".into()], postcode: "75002".into(), city: "Paris".into(), country: "FR".into() },
        ids: vec![Identifier { kind: "siren".into(), value: CLIENT_SIREN.into(), printed: true }],
        ..Client::default()
    }
}

fn project() -> Project {
    Project { id: "lumen".into(), title: "Studio Lumen".into(), kind: Some("project".into()), rate: Some(60.0), budget: Some("work".into()), ..Project::default() }
}

/// Time noted for the project, as the Time page notes it.
fn noted(place: &Place, sessions: &[(i64, u32, &str)]) -> Vec<Entry> {
    for (start, minutes, note) in sessions {
        timelog::record_in(&place.time(), &Session { project: "lumen".into(), start: *start, minutes: *minutes, note: note.to_string(), ..Session::default() }).unwrap();
    }
    entries_of(place)
}

fn entries_of(place: &Place) -> Vec<Entry> {
    crate::timereport::entries(&timelog::sessions_in(&place.time()), &[], &[project()], &jiff::tz::TimeZone::UTC)
}

fn steps(place: &Place) -> (PathBuf, PathBuf) {
    std::fs::write(place.ledger(), "").unwrap();
    (place.time(), place.ledger())
}

fn fresh(language: &str) -> Invoice {
    Invoice { language: language.into(), currency: "EUR".into(), client: business(), terms: Terms { days: 30, end_of_month: false }, ..Invoice::default() }
}

fn here() -> Numbering {
    Numbering { device: DESK.into(), ..Numbering::default() }
}

/// A line of `nature` priced `price` cents, its tax placed by `refresh`.
fn sold(description: &str, price: i64, nature: Nature) -> Line {
    Line { quantity: 1000, unit: "C62".into(), price, base: 1, nature, ..Line::of_time(description, 0, 0, "S", 0) }
}

/// Issues a draft made of `draft`, in `place`, on `on`.
fn issued(place: &Place, draft: &Invoice, s: &InvoiceSettings, on: &str) -> Invoice {
    let saved = save_draft(&place.invoices(), draft).unwrap();
    let time = place.time();
    let ledger = place.ledger();
    if !ledger.exists() {
        std::fs::write(&ledger, "").unwrap();
    }
    issue(&place.invoices(), &saved.draft, s, day(on), &here(), &Steps { time: Some(&time), ledger: Some((&ledger, "work")), clients: None }, &en()).unwrap()
}

/// The time of a project billed once: a line per note, its time at the
/// project's rate; issued, numbered after the last, its time marked, its
/// budget line planned; the next invoice has nothing to bill.
#[test]
fn an_invoice_bills_each_hour_once() {
    let place = Place::new("hours");
    let s = french("franchise");
    let entries = noted(&place, &[(1_790_000_000, 90, "Build the site"), (1_790_010_000, 25, "Call with the client"), (1_790_020_000, 30, "Build the site")]);
    let draft = from_time(&entries, &project(), fresh("fr"), &[], &s, day("2026-10-05")).unwrap();
    assert_eq!(draft.lines.iter().map(|l| (l.description.as_str(), l.minutes(), l.amount)).collect::<Vec<_>>(), vec![("Build the site", Some(120), 12000), ("Call with the client", Some(25), 2500)]);
    assert_eq!((draft.totals.due, draft.issuer.name.as_str(), draft.lines[0].category.as_str()), (14500, "Camille Exemple EI", "E"));
    let saved = save_draft(&place.invoices(), &draft).unwrap();
    // 2026-001 was given before.
    let (time, ledger) = steps(&place);
    crate::invoice::write_new(&place.invoices(), &Invoice { number: "2026-001".into(), currency: "EUR".into(), ..Invoice::default() }).unwrap();
    let issued = issue(&place.invoices(), &saved.draft, &s, day("2026-10-05"), &here(), &Steps { time: Some(&time), ledger: Some((&ledger, "work")), clients: None }, &en()).unwrap();
    assert_eq!((issued.number.as_str(), issued.due.as_str(), issued.series.as_str()), ("2026-002", "2026-11-04", "2026-{N:3}"));
    assert!(timelog::sessions_in(&time).iter().all(|x| x.invoice == "2026-002"), "its time marked");
    assert!(drafts_in(&place.invoices()).is_empty(), "the draft is the invoice now");
    let budget = std::fs::read_to_string(&ledger).unwrap();
    assert!(budget.contains("sioul:invoice/2026-002") && budget.contains("planned = true") && budget.contains("145"), "{budget}");
    let records = all_in(&place.invoices());
    assert!(from_time(&entries_of(&place), &project(), fresh("fr"), &records, &s, day("2026-10-06")).is_none(), "nothing left to bill");
    // The journal is this device's own file, in its own folder.
    assert!(place.invoices().join(series::FOLDER).join(format!("{DESK}.toml")).is_file());
    assert!(!place.invoices().join(series::OLD_JOURNAL).exists());
    // Printed in its own language: « EI », the identifiers, the franchise's mention, the B2B lines.
    let page = html(&issued, &Translator::new(&issued.language));
    for said in ["Camille Exemple EI", "SIRET 732 829 320 00017", "SIREN 904 123 452", "Facture n° 2026-002", "TVA non applicable, article 293 B du CGI", "Escompte pour paiement anticipé : néant.", "12,4\u{202f}%", "40 €", "Prestations de services", "2 h", "60\u{a0}€ / h"] {
        assert!(page.contains(said), "{said}:\n{page}");
    }
}

/// Care exempt by its nature: no VAT, its own article cited, never the
/// franchise's; a line that follows VAT is refused before issue.
#[test]
fn care_is_exempt_with_its_own_article() {
    let s = french("care");
    assert_eq!(scheme_on(&s, day("2026-11-16")), ("care".to_string(), "Exonération de TVA, article 261, 4-1° du CGI".to_string()));
    let mut client = business();
    client.kind = "consumer".into();
    let mut draft = Invoice { currency: "EUR".into(), language: "fr".into(), client, lines: vec![Line { quantity: 1000, unit: "C62".into(), price: 5500, base: 1, ..Line::of_time("Séance", 0, 0, "", 0) }], ..Invoice::default() };
    refresh(&mut draft, &s, day("2026-11-16"));
    assert_eq!((draft.lines[0].category.as_str(), draft.lines[0].rate, draft.totals.tax), ("E", 0, 0));
    assert_eq!(draft.totals.breakdown[0].reason, "Exonération de TVA, article 261, 4-1° du CGI");
    let page = html(&draft, &Translator::new("fr"));
    assert!(page.contains("article 261, 4-1° du CGI") && !page.contains("293 B"), "{page}");
    draft.lines[0].own_tax = true;
    draft.lines[0].category = "S".into();
    draft.lines[0].rate = 2000;
    refresh(&mut draft, &s, day("2026-11-16"));
    assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("Soins exonérés")), "VAT on care said");
}

/// Legal form, income regime and VAT scheme apart: an EI micro-entrepreneur
/// liable to VAT gets « EI », VAT lines per rate and no franchise mention,
/// and its declaration counts what it received excluding VAT; a company
/// under the franchise gets the mention, its capital, and no « EI ».
#[test]
fn form_regime_and_scheme_are_three_settings() {
    let place = Place::new("three");
    let mut s = french("liable");
    s.ids.push(IdSetting { kind: "vat".into(), value: crate::invoice::ids::vat_fr_of(SIREN).unwrap(), printed: true });
    let mut draft = fresh("fr");
    let line = |description: &str, price: i64, rate: i64| Line { quantity: 2000, unit: "DAY".into(), price, base: 1, own_tax: true, ..Line::of_time(description, 0, 0, "S", rate) };
    draft.lines = vec![line("Workshop", 50000, 2000), line("Book", 1000, 550)];
    refresh(&mut draft, &s, day("2026-11-16"));
    assert_eq!(draft.issuer.name, "Camille Exemple EI");
    assert_eq!((draft.totals.without_tax, draft.totals.tax, draft.totals.with_tax), (102_000, 20_110, 122_110));
    assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().all(|c| !c.required), "{:?}", checks(&draft, &s, day("2026-11-16"), &[]));
    let page = html(&draft, &Translator::new("fr"));
    for said in ["Camille Exemple EI", "TVA 20\u{202f}%", "TVA 5,5\u{202f}%", "Total HT", "Total TTC", "1\u{202f}221,10"] {
        assert!(page.contains(said), "{said}:\n{page}");
    }
    assert!(!page.contains("293 B"), "no franchise under VAT:\n{page}");
    let issued = issued(&place, &draft, &s, "2026-11-16");
    // Half paid in December: its declaration counts what came in, without the VAT.
    add_payment(&place.invoices(), DESK, &issued.number, Payment { date: "2026-12-02".into(), amount: 61_055, means: "transfer".into(), ..Payment::default() }, &en()).unwrap();
    let all = all_in(&place.invoices());
    assert_eq!(received(&all, day("2026-12-01"), day("2026-12-31")).get("service"), Some(&51_000));
    assert_eq!(all[0].status(&all), Status::PartlyPaid);

    let company = InvoiceSettings { legal_form: "sasu".into(), name: "Lumen Conseil".into(), capital: "1 000 €".into(), ids: vec![IdSetting { kind: "siren".into(), value: SIREN.into(), printed: true }, IdSetting { kind: "rcs".into(), value: "Lyon".into(), printed: true }], ..french("franchise") };
    let mut draft = fresh("fr");
    draft.lines = vec![Line::of_time("Advice", 60, 9000, "E", 0)];
    refresh(&mut draft, &company, day("2026-11-16"));
    assert_eq!(draft.issuer.name, "Lumen Conseil", "a company is no EI");
    assert!(checks(&draft, &company, day("2026-11-16"), &[]).iter().all(|c| !c.required), "{:?}", checks(&draft, &company, day("2026-11-16"), &[]));
    let page = html(&draft, &Translator::new("fr"));
    for said in ["TVA non applicable, article 293 B du CGI", "SASU au capital de 1 000 €", "RCS Lyon"] {
        assert!(page.contains(said), "{said}:\n{page}");
    }
    assert!(!page.contains(" EI") && !page.contains("TVA 20"), "{page}");
    // Without its capital, a company's invoice waits.
    let bare = InvoiceSettings { capital: String::new(), ..company };
    assert!(checks(&draft, &bare, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("capital")));
}

/// An invoice made once what the preset knows is over: the late-payment rule
/// with no number, the new article of the franchise's mention, a mention of
/// one's own that cites the old one said, never changed.
#[test]
fn an_invoice_after_the_dates_known_prints_no_old_law() {
    let mut s = french("franchise");
    let mut draft = fresh("fr");
    draft.client = Client { kind: "business".into(), name: "Atelier Exemple".into(), address: Address::from_text("1 rue de l’Exemple\n69001 Lyon"), ..Client::default() };
    draft.lines = vec![Line { quantity: 1000, unit: "DAY".into(), price: 50000, base: 1, ..Line::of_time("Atelier", 0, 0, "E", 0) }];
    let said = |draft: &mut Invoice, s: &InvoiceSettings, on: &str| {
        refresh(draft, s, day(on));
        let advice: Vec<String> = checks(draft, s, day(on), &[]).into_iter().filter(|c| !c.required).map(|c| c.text).collect();
        (html(draft, &Translator::new("fr")), advice.join("\n"))
    };
    let (page, advice) = said(&mut draft, &s, "2027-06-30");
    assert!(page.contains("12,9\u{202f}% (taux BCE + 10 points)") && page.contains("293 B") && !advice.contains("majoré") && !advice.contains("L.233-3"), "{page}\n{advice}");
    let (page, advice) = said(&mut draft, &s, "2028-07-01");
    assert!(page.contains("au taux de refinancement de la BCE majoré de 10 points"), "{page}");
    assert!(!page.contains("12,9") && page.contains("art. L.233-3") && !page.contains("293 B") && advice.contains("majoré de 10 points") && !advice.contains("L.233-3"), "{page}\n{advice}");
    // A line of one's own: with the rule it reads well, with a number of its own nothing is said.
    s.lines = vec![crate::config::LineSetting { id: "penalties".into(), text: "Pénalités : { $rate }.".into(), ..Default::default() }];
    assert!(said(&mut draft, &s, "2028-07-01").0.contains("Pénalités : taux de refinancement de la BCE majoré de 10 points."));
    s.lines[0].text = "Pénalités : 15 %.".into();
    assert!(!said(&mut draft, &s, "2028-07-01").1.contains("majoré"));
    s.lines.clear();
    // One's own mention and rate stay.
    s.penalty_rate = Some(14.0);
    for tax in &mut s.tax {
        tax.mention = "TVA non applicable, art. 293 B du CGI".into();
    }
    let (page, advice) = said(&mut draft, &s, "2028-07-01");
    assert!(page.contains("14\u{202f}%") && page.contains("293 B") && advice.contains("L.233-3") && !advice.contains("majoré"), "{page}\n{advice}");
}

/// A table from before November 2026 keeps working: a VAT line citing 293 B
/// makes it France, the micro regime, the franchise with its very words; its
/// legal form is asked once (« EI » not printed meanwhile, a company under
/// the franchise must not read it: the review's F15); any other is
/// "elsewhere", its lines printed as they were.
#[test]
fn an_older_table_keeps_its_words() {
    let older = InvoiceSettings { name: "Studio Exemple SASU".into(), address: "2 place de l’Exemple\n69001 Lyon".into(), siret: SIRET.into(), vat: "TVA non applicable, art. 293 B du CGI".into(), payment: "IBAN FR76 0000 0000".into(), ..InvoiceSettings::default() };
    assert_eq!((preset_of(&older).id.as_str(), legal_form_of(&older).as_str(), regime_of(&older).as_str()), ("fr", "", "micro"));
    assert_eq!(scheme_on(&older, day("2026-11-16")), ("franchise".to_string(), "TVA non applicable, art. 293 B du CGI".to_string()));
    let issuer = issuer_on(&older, day("2026-11-16"));
    assert_eq!((issuer.name.as_str(), issuer.ids[0].kind.as_str()), ("Studio Exemple SASU", "siret"), "no « EI » until the form is said");
    let mut draft = fresh("en");
    draft.lines = vec![Line::of_time("Advice", 60, 9000, "E", 0)];
    refresh(&mut draft, &older, day("2026-11-16"));
    assert!(checks(&draft, &older, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("legal form")));
    let said = InvoiceSettings { legal_form: "ei".into(), name: "Camille Exemple EI".into(), ..older.clone() };
    assert_eq!(issuer_on(&said, day("2026-11-16")).name, "Camille Exemple EI", "not doubled");
    assert!(checks(&draft, &said, day("2026-11-16"), &[]).iter().all(|c| !c.text.contains("legal form")));
    assert_eq!(pattern_of(&older, Kind::Invoice).unwrap(), Pattern::of_prefix(""));
    let elsewhere = InvoiceSettings { name: "Robin Example".into(), vat: "VAT not charged".into(), siret: "12-3456789".into(), prefix: "R-".into(), ..InvoiceSettings::default() };
    assert_eq!((preset_of(&elsewhere).id.as_str(), scheme_on(&elsewhere, day("2026-11-16")).0.as_str()), ("elsewhere", "none"));
    let mut draft = fresh("en");
    draft.lines = vec![Line::of_time("Design", 60, 5000, "O", 0)];
    refresh(&mut draft, &elsewhere, day("2026-11-16"));
    let page = html(&draft, &en());
    for said in ["VAT not charged", "SIRET 12-3456789", "Late payment"] {
        assert!(page.contains(said), "{said}:\n{page}");
    }
    assert_eq!(pattern_of(&elsewhere, Kind::Invoice).unwrap().number(day("2027-01-01"), 42), "R-042");
    // Its late-payment sentence taken out by a line of Settings.
    let quiet = InvoiceSettings { lines: vec![LineSetting { id: "older-late".into(), off: true, ..LineSetting::default() }], ..elsewhere };
    refresh(&mut draft, &quiet, day("2026-11-16"));
    assert!(!html(&draft, &en()).contains("Late payment"));
    assert_eq!(marked_name("EI Camille Exemple", "EI"), "EI Camille Exemple");
    assert_eq!(marked_name("Camille Exemple (EI)", "EI"), "Camille Exemple (EI)");
    assert_eq!(marked_name("Camille Exemple, entrepreneur individuel", "EI"), "Camille Exemple, entrepreneur individuel");
    assert_eq!(marked_name("Leila Eid", "EI"), "Leila Eid EI");
}

/// What EN 16931 refuses is said before issue: a unit price below zero, a
/// unit Sioul does not know, a country that is none; a country in words is
/// read as its code (`clients::country`), its zone with it.
#[test]
fn checks_hold_what_the_standard_refuses() {
    let s = french("franchise");
    let mut draft = fresh("en");
    draft.lines = vec![Line::of_time("Advice", 60, 9000, "E", 0)];
    refresh(&mut draft, &s, day("2026-11-16"));
    assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().all(|c| !c.required));
    let mut odd = draft.clone();
    odd.lines[0].price = -9000;
    odd.lines[0].unit = "PCE".into();
    odd.client.address.country = "Atlantis".into();
    let said: Vec<String> = checks(&odd, &s, day("2026-11-16"), &[]).into_iter().filter(|c| c.required).map(|c| c.text).collect();
    assert!(said.iter().any(|t| t.contains("below zero")) && said.iter().any(|t| t.contains("“PCE”")) && said.iter().any(|t| t.contains("“Atlantis”")), "{said:?}");
    // In words, another member state: the reverse charge, as with its code.
    let mut belgian = draft.clone();
    belgian.client.address.country = "Belgique".into();
    belgian.client.ids = vec![Identifier { kind: "vat".into(), value: "BE0123456749".into(), printed: true }];
    refresh(&mut belgian, &s, day("2026-11-16"));
    assert_eq!(belgian.lines[0].category, "AE");
}

/// A deposit of this client not deducted yet is said on a final invoice's
/// draft until it is ticked; one of another client is never offered nor
/// said (the review of phase 3, F4, F10).
#[test]
fn a_deposit_not_deducted_is_said() {
    let place = Place::new("deposit-said");
    let s = french("franchise");
    let first = issued(&place, &deposit(&s, fresh("en"), "Deposit, 30 % of the site", 90_000, day("2026-09-01")), &s, "2026-09-01");
    let records = all_in(&place.invoices());
    let mut last = fresh("en");
    last.lines = vec![sold("The site", 300_000, Nature::Service)];
    refresh(&mut last, &s, day("2026-10-01"));
    let said = checks(&last, &s, day("2026-10-01"), &records);
    assert!(said.iter().any(|c| !c.required && c.text.contains(&first.number) && c.text.contains("not deducted")), "{said:?}");
    let open = deposits_open(&last, &records);
    assert_eq!(open.len(), 1);
    cite_deposits(&mut last, &open, &records, &s, day("2026-10-01"));
    assert_eq!(last.totals.deposits, 90_000);
    assert!(checks(&last, &s, day("2026-10-01"), &records).iter().all(|c| !c.text.contains("not deducted")));
    let mut other = fresh("en");
    other.client = Client { name: "Atelier Exemple".into(), ..business() };
    other.client_ref = String::new();
    other.lines = last.lines.clone();
    assert!(deposits_open(&other, &records).is_empty(), "another client's deposit is never offered");
    other.deposits = last.deposits.clone();
    assert!(checks(&other, &s, day("2026-10-01"), &records).iter().any(|c| c.required && c.text.contains("another client")), "nor deducted");
}

/// A draft a newer Sioul wrote is read, never written again here: refused
/// to change and listed among the newer files (the review of phase 3, F13).
#[test]
fn a_newer_draft_is_never_written_over() {
    let place = Place::new("newer-draft");
    let s = french("franchise");
    let mut d = fresh("en");
    d.lines = vec![sold("Advice", 10_000, Nature::Service)];
    let saved = save_draft(&place.invoices(), &d).unwrap();
    let path = place.invoices().join(crate::invoice::DRAFTS).join(format!("{}.toml", saved.draft));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("format = 2"), "{text}");
    std::fs::write(&path, text.replace("format = 2", "format = 3") + "\nshiny = \"kept\"\n").unwrap();
    let read = draft_in(&place.invoices(), &saved.draft).unwrap();
    assert!(read.newer);
    assert!(change_draft(&place.invoices(), &saved.draft, &s, day("2026-11-17"), |d| d.order = "PO-1".into()).is_err());
    assert!(save_draft(&place.invoices(), &read).is_err());
    assert!(std::fs::read_to_string(&path).unwrap().contains("shiny"), "never written again");
    assert_eq!(crate::invoice::newer_in(&place.invoices()), [path]);
}

/// The reset the numbering follows is the one Settings shows (the review
/// of phase 3, F20): written with no numbering, it applies to the usual
/// pattern; from 1 each year is refused, in words, without the year.
#[test]
fn the_reset_written_is_the_one_followed() {
    let never = InvoiceSettings { reset: "never".into(), ..french("franchise") };
    assert_eq!(pattern_of(&never, Kind::Invoice).unwrap().reset(), Reset::Never);
    assert_eq!(pattern_of(&french("franchise"), Kind::Invoice).unwrap().reset(), Reset::Yearly);
    let older = InvoiceSettings { prefix: "F-".into(), ..french("franchise") };
    assert_eq!(pattern_of(&older, Kind::Invoice).unwrap().reset(), Reset::Never, "a prefix without the year never starts again");
    let yearly = InvoiceSettings { prefix: "F-".into(), reset: "yearly".into(), ..french("franchise") };
    assert!(pattern_of(&yearly, Kind::Invoice).is_err());
    let mut draft = fresh("en");
    draft.lines = vec![sold("Advice", 10_000, Nature::Service)];
    refresh(&mut draft, &yearly, day("2026-11-17"));
    assert!(checks(&draft, &yearly, day("2026-11-17"), &[]).iter().any(|c| c.required && c.text.contains("start again from 1 each year")));
    // From 1 each day: with the whole day in the numbering, followed; without it, refused in words before issue.
    let daily = InvoiceSettings { pattern: "{YYYY}{MM}{DD}{N}".into(), reset: "daily".into(), ..french("franchise") };
    assert_eq!(pattern_of(&daily, Kind::Invoice).unwrap().reset(), Reset::Daily);
    let dayless = InvoiceSettings { reset: "daily".into(), ..french("franchise") };
    assert!(pattern_of(&dayless, Kind::Invoice).is_err(), "the usual pattern has no day");
    refresh(&mut draft, &dayless, day("2026-11-17"));
    assert!(checks(&draft, &dayless, day("2026-11-17"), &[]).iter().any(|c| c.required && c.text.contains("start again from 1 each day")));
}

/// Reading a draft never writes it (the second review of phase 3, R3): lines
/// without an id are named in memory, alike at every read and on every
/// device (the draft's id and the line's place), and kept with the first
/// real change.
#[test]
fn reading_a_draft_never_writes_it() {
    let place = Place::new("read-only");
    let s = french("franchise");
    let mut d = fresh("en");
    d.lines = vec![sold("Advice", 10_000, Nature::Service), sold("Travel", 2_000, Nature::Service)];
    let saved = save_draft(&place.invoices(), &d).unwrap();
    let path = place.invoices().join(crate::invoice::DRAFTS).join(format!("{}.toml", saved.draft));
    // As a draft from before line ids: no id in the file.
    let text: String = std::fs::read_to_string(&path).unwrap().lines().filter(|l| !l.starts_with("id = ")).collect::<Vec<_>>().join("\n");
    std::fs::write(&path, &text).unwrap();
    let first = draft_in(&place.invoices(), &saved.draft).unwrap();
    let again = draft_in(&place.invoices(), &saved.draft).unwrap();
    let ids = |d: &Invoice| d.lines.iter().map(|l| l.id.clone()).collect::<Vec<_>>();
    assert!(ids(&first).iter().all(|i| i.len() == 10) && ids(&first)[0] != ids(&first)[1], "{:?}", ids(&first));
    assert_eq!(ids(&first), ids(&again), "the same names at every read");
    assert_eq!(drafts_in(&place.invoices())[0].lines[1].id, first.lines[1].id);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "reading wrote nothing");
    let kept = change_draft(&place.invoices(), &saved.draft, &s, day("2026-11-17"), |d| d.order = "PO-1".into()).unwrap();
    assert_eq!(ids(&kept), ids(&first), "kept with the first change");
    assert!(std::fs::read_to_string(&path).unwrap().contains(&format!("id = \"{}\"", first.lines[0].id)));
}

/// Issue numbers what was read (the second review of phase 3, R6): asked
/// with the revision the editor read, it is refused when the draft's file
/// moved since, and nothing is numbered.
#[test]
fn issue_refuses_a_draft_that_moved_since_it_was_read() {
    let place = Place::new("moved");
    let s = french("franchise");
    let (time, ledger) = steps(&place);
    let mut d = fresh("en");
    d.lines = vec![sold("The site", 100_000, Nature::Service)];
    refresh(&mut d, &s, day("2026-11-17"));
    let saved = save_draft(&place.invoices(), &d).unwrap();
    let read = crate::invoice::draft_revision(&place.invoices(), &saved.draft);
    // Changed elsewhere meanwhile: a price lowered.
    change_draft(&place.invoices(), &saved.draft, &s, day("2026-11-17"), |d| d.lines[0].price = 80_000).unwrap();
    let steps = Steps { time: Some(&time), ledger: Some((&ledger, "work")), clients: None };
    let moved = issue_as_read(&place.invoices(), &saved.draft, &read, &s, day("2026-11-17"), &here(), &steps, &en());
    assert!(matches!(moved, Err(NotIssued::Moved(_))), "{moved:?}");
    assert!(all_in(&place.invoices()).is_empty(), "nothing numbered");
    let now = crate::invoice::draft_revision(&place.invoices(), &saved.draft);
    let issued = issue_as_read(&place.invoices(), &saved.draft, &now, &s, day("2026-11-17"), &here(), &steps, &en()).unwrap();
    assert_eq!(issued.totals.due, 80_000);
}

/// A deposit a live final invoice deducts is credited through that invoice
/// (the second review of phase 3, R7): a credit note on the deposit is
/// refused with the way out, and the final invoice's own credit note keeps
/// the amounts it deducted. A draft's deposits are cited again at each
/// change as they are now, as at issue (R8).
#[test]
fn a_deducted_deposit_is_credited_through_its_final_invoice() {
    let place = Place::new("deducted");
    let s = french("franchise");
    let first = issued(&place, &deposit(&s, fresh("en"), "Deposit, 30 % of the site", 90_000, day("2026-09-01")), &s, "2026-09-01");
    // A final draft ticks it at €900; a credit note of €300 on the deposit is issued meanwhile.
    let mut last = fresh("en");
    last.lines = vec![sold("The site", 300_000, Nature::Service)];
    cite_deposits(&mut last, &[&first], &[], &s, day("2026-09-10"));
    let draft = save_draft(&place.invoices(), &last).unwrap();
    assert_eq!(draft.totals.deposits, 90_000);
    let part = credit(&first, None, &[], &s, day("2026-09-15"));
    let mut part = Invoice { lines: vec![Line { price: 30_000, ..part.lines[0].clone() }], ..part };
    refresh(&mut part, &s, day("2026-09-15"));
    assert!(checks(&part, &s, day("2026-09-15"), &all_in(&place.invoices())).iter().all(|c| !c.required), "no final invoice deducts it yet");
    issued(&place, &part, &s, "2026-09-15");
    let again = change_draft(&place.invoices(), &draft.draft, &s, day("2026-09-20"), |d| d.order = "PO-9".into()).unwrap();
    assert_eq!((again.deposits[0].amount, again.totals.deposits, again.totals.due), (60_000, 60_000, 240_000), "cited again as it is now");
    let final_invoice = issued(&place, &again, &s, "2026-10-01");
    // Now deducted by a live final invoice: a credit note on the deposit says the way out.
    let records = all_in(&place.invoices());
    let more = credit(&first, None, &[], &s, day("2026-10-05"));
    let said = checks(&more, &s, day("2026-10-05"), &records);
    assert!(said.iter().any(|c| c.required && c.text.contains(&final_invoice.number) && c.text.contains("cancel it first")), "{said:?}");
    // The final invoice cancelled whole keeps the €600 it deducted, whatever recite would say.
    let mut cancel = credit(&final_invoice, None, &[], &s, day("2026-10-06"));
    recite(&mut cancel, &records);
    assert_eq!((cancel.deposits[0].amount, cancel.totals.due), (60_000, final_invoice.totals.due));
}

/// The time a draft may take, and where it goes (the review of phase 3, F9;
/// the second, R15): never time a draft holds nor time set aside in one of
/// the project's drafts; into the draft that holds the project's time; and
/// into its line of the same words and price, so that the project's "to
/// bill" and the draft agree to the cent.
#[test]
fn time_joins_the_draft_that_holds_it() {
    let entry = |key: &str, minutes: u32| Entry { key: key.into(), start: 1_791_000_000, day: day("2026-11-02"), minutes, project: "lumen".into(), task: String::new(), title: "Site".into(), note: String::new(), billable: true, invoice: String::new() };
    let timed = |key: &str, minutes: u32| Line { sessions: vec![key.into()], ..Line::of_time("Site", minutes, 5500, "E", 0) };
    let holding = Invoice { draft: "older".into(), project: "lumen".into(), kind: Kind::Invoice, lines: vec![timed("s1", 410)], set_aside: vec!["1791000000:lumen:45".into()], ..Invoice::default() };
    let empty = Invoice { draft: "newer".into(), project: "lumen".into(), kind: Kind::Invoice, ..Invoice::default() };
    let elsewhere = Invoice { draft: "other".into(), project: "other".into(), kind: Kind::Invoice, lines: vec![timed("s4", 30)], ..Invoice::default() };
    let drafts = vec![empty, holding.clone(), elsewhere];
    let left: Vec<String> = untaken(vec![entry("s1", 410), entry("1791000000:lumen:45", 45), entry("s3", 20), entry("s4", 30)], &drafts, "lumen").into_iter().map(|e| e.key).collect();
    assert_eq!(left, ["s3"], "held by a draft, or taken out of one: never added again");
    assert_eq!(draft_of_project(&drafts, "lumen", &|_| true).map(|d| d.draft.as_str()), Some("older"), "the draft that holds the time, not the newest");
    assert_eq!(set_aside_minutes(&holding), 45);
    // 410 min then 20 min at €55: one line of 430 min, €394.17, as the project's "to bill" says; two lines would say €394.16.
    let mut draft = holding;
    assert_eq!(add_time(&mut draft, vec![timed("s3", 20)]), (1, 20));
    assert_eq!((draft.lines.len(), draft.lines[0].minutes(), draft.lines[0].net(), draft.lines[0].sessions.len()), (1, Some(430), 39_417, 2));
    let project = Project { rate: Some(55.0), ..project() };
    assert_eq!(time_amount(&[entry("s1", 410), entry("s3", 20)], &project, 5500), 39_417);
}

/// A project's "to bill" is the total of the invoice made of it: each line
/// of time rounded to the cent as the invoice rounds it, never the whole
/// time at once (the review of phase 3, F18: €751.66, not €751.67).
#[test]
fn the_time_to_bill_is_the_invoice_s_total() {
    let s = french("franchise");
    let project = Project { rate: Some(55.0), ..project() };
    let entry = |key: &str, title: &str, minutes: u32| Entry { key: key.into(), start: 1_791_000_000, day: day("2026-11-02"), minutes, project: "lumen".into(), task: String::new(), title: title.into(), note: String::new(), billable: true, invoice: String::new() };
    let entries = vec![entry("a", "Design", 410), entry("b", "Build", 410)];
    assert_eq!(time_amount(&entries, &project, 5500), 75_166);
    let mut draft = from_time(&entries, &project, fresh("en"), &[], &s, day("2026-11-17")).unwrap();
    refresh(&mut draft, &s, day("2026-11-17"));
    assert_eq!(draft.totals.without_tax, 75_166);
}

/// A line's own tax fits the scheme in force on the day of issue (the
/// review of phase 3, F3, F19): VAT under the franchise refused, VAT at a
/// rate without its rate refused, a scheme's day that does not read said
/// and holding the issue back; the scheme's day as people type it read.
#[test]
fn a_line_s_tax_fits_the_scheme_of_the_day() {
    let s = french("franchise");
    let mut draft = fresh("en");
    draft.lines = vec![Line { own_tax: true, ..Line::of_time("Advice", 60, 9000, "S", 2000) }];
    refresh(&mut draft, &s, day("2026-11-16"));
    let said = checks(&draft, &s, day("2026-11-16"), &[]);
    assert!(said.iter().any(|c| c.required && c.text.contains("Line 1 charges VAT") && c.text.contains("16 November 2026")), "{said:?}");
    // Liable from 1 January 2027, typed as people do: the same line fits then, and one without its rate does not.
    let from = InvoiceSettings { tax: vec![TaxSetting { from: String::new(), scheme: "franchise".into(), mention: String::new() }, TaxSetting { from: "01/01/2027".into(), scheme: "liable".into(), mention: String::new() }], ..s.clone() };
    assert_eq!(scheme_on(&from, day("2027-01-02")).0, "liable");
    assert!(checks(&draft, &from, day("2027-01-02"), &[]).iter().all(|c| !c.text.contains("charges VAT")), "{:?}", checks(&draft, &from, day("2027-01-02"), &[]));
    let mut no_rate = draft.clone();
    no_rate.lines[0].rate = 0;
    assert!(checks(&no_rate, &from, day("2027-01-02"), &[]).iter().any(|c| c.required && c.text.contains("no rate")));
    // A day that does not read: said, never taken for another.
    let odd = InvoiceSettings { tax: vec![TaxSetting { from: "1er janvier 2027".into(), scheme: "liable".into(), mention: String::new() }], ..s.clone() };
    assert!(checks(&draft, &odd, day("2027-01-02"), &[]).iter().any(|c| c.required && c.text.contains("“1er janvier 2027”")));
}

/// What the preset asks, said before issue: the issuer's SIREN required, a
/// French business client's recommended now and required from September
/// 2027; a number that fails its key refused, a SIRET being given accepted;
/// a consumer and a public body get no B2B lines; two late-payment rates
/// never; a scheme the country does not offer refused.
#[test]
fn checks_say_what_is_missing() {
    let mut s = french("franchise");
    let mut draft = fresh("en");
    draft.client.ids.clear();
    draft.lines = vec![Line::of_time("Advice", 60, 9000, "E", 0)];
    refresh(&mut draft, &s, day("2026-11-16"));
    let now = checks(&draft, &s, day("2026-11-16"), &[]);
    assert_eq!(now.iter().map(|c| c.required).collect::<Vec<_>>(), [false], "{now:?}");
    assert!(now[0].text.contains("SIREN") && now[0].text.contains("September 2027"), "{now:?}");
    // Under the franchise without a VAT number, its PDF carries its Factur-X data (the SIREN as its tax registration): nothing to say.
    assert!(now.iter().all(|c| !c.text.contains("Factur-X")), "{now:?}");
    let later = checks(&draft, &s, day("2027-09-01"), &[]);
    assert!(later.iter().any(|c| c.required && c.text.contains("SIREN")), "{later:?}");
    s.ids = vec![IdSetting { kind: "siren".into(), value: "732 829 321".into(), printed: true }];
    assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("732 829 321")), "a wrong key");
    s.ids.clear();
    assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("SIREN or SIRET")));
    // A SIRET being given (F28): accepted, and printed so.
    for pending in [IdSetting { kind: "siret".into(), value: "en cours d’attribution".into(), printed: true }, IdSetting { kind: "other".into(), value: "SIRET en cours d’attribution".into(), printed: true }] {
        s.ids = vec![pending];
        refresh(&mut draft, &s, day("2026-11-16"));
        assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().all(|c| !c.required), "{:?}", checks(&draft, &s, day("2026-11-16"), &[]));
        assert!(html(&draft, &en()).contains("SIRET en cours d’attribution"));
        // No SIREN to write yet: its PDF carries no Factur-X data, said only.
        assert!(checks(&draft, &s, day("2026-11-16"), &[]).iter().any(|c| !c.required && c.text.contains("Factur-X") && c.text.contains("identifiers")), "{:?}", checks(&draft, &s, day("2026-11-16"), &[]));
    }
    let s = french("franchise");
    // A consumer: no penalties, no €40, no escompte.
    let mut person = fresh("fr");
    person.client = Client { kind: "consumer".into(), name: "Anna Exemple".into(), ..Client::default() };
    person.lines = vec![Line::of_time("Cours", 60, 4000, "E", 0)];
    refresh(&mut person, &s, day("2026-11-16"));
    assert_eq!(person.penalty_rate, 0);
    let page = html(&person, &Translator::new("fr"));
    assert!(!page.contains("40 €") && !page.contains("Escompte") && page.contains("293 B"), "{page}");
    assert!(checks(&person, &s, day("2026-11-16"), &[]).iter().all(|c| !c.required), "a consumer's address is theirs to give");
    // A public body (F29): the late-payment lines of L441-10 are not printed for it.
    let mut public = fresh("fr");
    public.client.kind = "public".into();
    public.lines = vec![Line::of_time("Atelier", 60, 4000, "E", 0)];
    refresh(&mut public, &s, day("2026-11-16"));
    assert!(public.notes.iter().all(|n| !matches!(n.legal.as_str(), "penalties" | "indemnity" | "escompte")), "{:?}", public.notes);
    // Two late-payment rates never (F27): payment words that speak of them, and Sioul's lines.
    let typed = InvoiceSettings { payment: "IBAN FR76 0000 — Pénalités de retard : trois fois le taux d’intérêt légal ; indemnité de 40 €".into(), ..s.clone() };
    refresh(&mut draft, &typed, day("2026-11-16"));
    assert!(checks(&draft, &typed, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("late fees")));
    let one = InvoiceSettings { lines: vec![LineSetting { id: "penalties".into(), off: true, ..LineSetting::default() }, LineSetting { id: "indemnity".into(), off: true, ..LineSetting::default() }], ..typed };
    refresh(&mut draft, &one, day("2026-11-16"));
    assert!(checks(&draft, &one, day("2026-11-16"), &[]).iter().all(|c| !c.text.contains("late fees")));
    // A scheme France does not offer (F29).
    let none = french("none");
    refresh(&mut draft, &none, day("2026-11-16"));
    assert!(checks(&draft, &none, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("“none”")));
}

/// Where a line's VAT is due (the review's F4, F5, F6, F14): a service to a
/// business in another member state is reverse-charged, whatever the scheme,
/// with both VAT numbers, the client's checked by its own country; liable,
/// goods to one are an intra-EU delivery; a service to a business outside
/// the EU is outside the scope; an export of goods asks for its words; a
/// business whose country is unknown is asked for it; a German small
/// business reverse-charging asks both VAT numbers.
#[test]
fn a_line_s_vat_follows_where_it_is_due() {
    let mut s = french("franchise");
    s.ids.push(IdSetting { kind: "vat".into(), value: crate::invoice::ids::vat_fr_of(SIREN).unwrap(), printed: true });
    let belgian = |vat: &str| Client {
        kind: "business".into(),
        name: "Atelier Bruxelles".into(),
        address: Address { lines: vec!["Rue de l’Exemple 1".into()], postcode: "1000".into(), city: "Bruxelles".into(), country: "BE".into() },
        ids: if vat.is_empty() { Vec::new() } else { vec![Identifier { kind: "vat".into(), value: vat.into(), printed: true }] },
        ..Client::default()
    };
    let mut abroad = fresh("en");
    abroad.client = belgian("BE0417497106");
    abroad.lines = vec![Line::of_time("Advice", 60, 9000, "E", 0)];
    refresh(&mut abroad, &s, day("2026-11-16"));
    assert_eq!((abroad.lines[0].category.as_str(), abroad.lines[0].reason_code.as_str()), ("AE", "VATEX-EU-AE"));
    assert!(checks(&abroad, &s, day("2026-11-16"), &[]).iter().all(|c| !c.required), "a Belgian number is checked as Belgian: {:?}", checks(&abroad, &s, day("2026-11-16"), &[]));
    let page = html(&abroad, &en());
    assert!(page.contains("Reverse charge") && page.contains("BE0417497106") && !page.contains("293 B"), "{page}");
    abroad.client = belgian("");
    s.ids.retain(|i| i.kind != "vat");
    refresh(&mut abroad, &s, day("2026-11-16"));
    let said = checks(&abroad, &s, day("2026-11-16"), &[]);
    assert_eq!(said.iter().filter(|c| c.required && c.text.contains("VAT number")).count(), 2, "{said:?}");
    // Liable: goods to an EU business, an intra-EU delivery with its words; a service to a US business, outside the scope.
    let mut liable = french("liable");
    liable.ids.push(IdSetting { kind: "vat".into(), value: crate::invoice::ids::vat_fr_of(SIREN).unwrap(), printed: true });
    let mut goods = fresh("fr");
    goods.client = belgian("BE0417497106");
    goods.lines = vec![sold("Tirage d’art", 30_000, Nature::Goods)];
    refresh(&mut goods, &liable, day("2026-11-16"));
    assert_eq!((goods.lines[0].category.as_str(), goods.totals.tax), ("K", 0));
    assert!(html(&goods, &Translator::new("fr")).contains("Exonération, art. 262 ter I du CGI"));
    let mut us = fresh("en");
    us.client = Client { kind: "business".into(), name: "Example Inc.".into(), address: Address { lines: vec!["1 Example Road".into()], city: "Springfield".into(), country: "US".into(), ..Address::default() }, ..Client::default() };
    us.lines = vec![Line::of_time("Development", 600, 9000, "S", 2000)];
    refresh(&mut us, &liable, day("2026-11-16"));
    assert_eq!((us.lines[0].category.as_str(), us.totals.tax), ("O", 0), "no French VAT on a service to a US business");
    assert!(html(&us, &en()).contains("259-1"));
    // An export of goods: no words in Sioul's sources, a required check says so until the line says its own.
    us.lines = vec![sold("Print", 30_000, Nature::Goods)];
    refresh(&mut us, &liable, day("2026-11-16"));
    assert_eq!(us.lines[0].category, "G");
    assert!(checks(&us, &liable, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("export")));
    us.lines[0].exemption = "Exonération des exportations".into();
    us.lines[0].own_tax = true;
    refresh(&mut us, &liable, day("2026-11-16"));
    assert!(checks(&us, &liable, day("2026-11-16"), &[]).iter().all(|c| !c.text.contains("export")), "the line's own words");
    // A consumer abroad keeps the domestic rate.
    us.client.kind = "consumer".into();
    us.lines = vec![Line::of_time("Course", 60, 4000, "S", 0)];
    refresh(&mut us, &liable, day("2026-11-16"));
    assert_eq!((us.lines[0].category.as_str(), us.lines[0].rate), ("S", 2000));
    // A business with no country and no address: asked for.
    let mut nowhere = fresh("en");
    nowhere.client = Client { kind: "business".into(), name: "Somewhere Ltd".into(), ..Client::default() };
    nowhere.lines = vec![Line::of_time("Advice", 60, 9000, "E", 0)];
    refresh(&mut nowhere, &s, day("2026-11-16"));
    assert!(checks(&nowhere, &s, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("country")));
    // Germany, small business: a service to a French business, both VAT numbers asked (F14).
    let klein = InvoiceSettings { preset: "de".into(), name: "Robin Beispiel".into(), address: "Beispielweg 1".into(), postcode: "10115".into(), city: "Berlin".into(), ids: vec![IdSetting { kind: "steuernummer".into(), value: "12/345/67890".into(), printed: true }], tax: vec![TaxSetting { from: String::new(), scheme: "franchise".into(), mention: String::new() }], ..InvoiceSettings::default() };
    let mut german = fresh("en");
    german.client.ids.clear();
    german.lines = vec![Line::of_time("Beratung", 60, 9000, "E", 0)];
    refresh(&mut german, &klein, day("2026-11-16"));
    assert_eq!(german.lines[0].category, "AE");
    assert_eq!(checks(&german, &klein, day("2026-11-16"), &[]).iter().filter(|c| c.required && c.text.contains("VAT number")).count(), 1, "the client's");
    assert!(checks(&german, &klein, day("2026-11-16"), &[]).iter().any(|c| c.required && c.text.contains("USt-IdNr.")), "and the issuer's");
}

/// Issuing is all or nothing: a budget file that cannot be written undoes
/// the record, the journal and the time marked; sharing on with the drafts
/// part off refuses; time billed meanwhile is never billed again; a draft
/// id is its file's name, never a path (F20).
#[test]
fn issuing_is_all_or_nothing() {
    let place = Place::new("atomic");
    let s = french("franchise");
    let entries = noted(&place, &[(1_790_000_000, 60, "Build the site")]);
    let draft = save_draft(&place.invoices(), &from_time(&entries, &project(), fresh("en"), &[], &s, day("2026-10-05")).unwrap()).unwrap();
    let time = place.time();
    let tr = en();
    // A folder of the path is a file: the budget cannot be written there (a missing folder is made since 2 December 2026).
    let not_a_folder = place.root.join("notes").join("not-a-folder");
    std::fs::create_dir_all(not_a_folder.parent().unwrap()).unwrap();
    std::fs::write(&not_a_folder, "a file").unwrap();
    let broken = not_a_folder.join("budget.toml");
    let failed = issue(&place.invoices(), &draft.draft, &s, day("2026-10-05"), &here(), &Steps { time: Some(&time), ledger: Some((&broken, "work")), clients: None }, &tr);
    assert!(failed.is_err());
    assert!(all_in(&place.invoices()).is_empty(), "no record");
    assert_eq!(series::Journal::load(&place.invoices()), Journal::default(), "the journal as before");
    assert!(timelog::sessions_in(&time).iter().all(|x| x.invoice.is_empty()), "its time not marked");
    assert!(draft_in(&place.invoices(), &draft.draft).is_some(), "the draft kept");
    // Sharing on, invoices not shared from here: refused, in words.
    let off = Numbering { device: DESK.into(), sharing: true, drafts_shared: false, claimed: BTreeMap::new() };
    let refused = issue(&place.invoices(), &draft.draft, &s, day("2026-10-05"), &off, &Steps { time: Some(&time), ledger: None, clients: None }, &tr).unwrap_err();
    assert!(refused.contains("Drafts and invoices"), "{refused}");
    // Another device numbered up to 2026-007: the claim counts.
    let claimed = Numbering { device: DESK.into(), sharing: true, drafts_shared: true, claimed: BTreeMap::from([("2026-{N:3}".to_string(), 7u64)]) };
    let issued = issue(&place.invoices(), &draft.draft, &s, day("2026-10-05"), &claimed, &Steps { time: Some(&time), ledger: None, clients: None }, &tr).unwrap();
    assert_eq!(issued.number, "2026-008");
    assert_eq!(series::Journal::load(&place.invoices()).series["2026-{N:3}"].last, 8);
    // A second draft of the same time, made before: refused, its time billed.
    let again = save_draft(&place.invoices(), &from_time(&entries, &project(), fresh("en"), &[], &s, day("2026-10-05")).unwrap()).unwrap();
    let twice = issue(&place.invoices(), &again.draft, &s, day("2026-10-06"), &here(), &Steps { time: Some(&time), ledger: None, clients: None }, &tr).unwrap_err();
    assert!(twice.contains("2026-008"), "{twice}");
    // A record deleted by hand: its number is not given again; the gap is said.
    crate::invoice::remove_issued(&place.invoices(), "2026-008").unwrap();
    assert_eq!(series::missing(&series::Journal::load(&place.invoices()), &all_in(&place.invoices())).last().and_then(|m| m.number.clone()).as_deref(), Some("2026-008"));
    // A draft's id is its file's name: a path written inside a file is never one (F20).
    let drafts = place.invoices().join(crate::invoice::DRAFTS);
    std::fs::write(drafts.join("odd name.toml"), std::fs::read_to_string(drafts.join(format!("{}.toml", again.draft))).unwrap().replace(&format!("draft = \"{}\"", again.draft), "draft = \"../2026-001\"")).unwrap();
    assert!(drafts_in(&place.invoices()).iter().all(|d| d.draft != "../2026-001" && d.draft != "odd name"));
    assert!(remove_draft(&place.invoices(), "../2026-001").is_err() && draft_in(&place.invoices(), "../x").is_none());
}

/// The time billed is what the issued records say (F17): a crash between a
/// record and its marks never lets the same time be billed again; the marks
/// are made again from the records before each issue.
#[test]
fn billed_time_comes_from_the_records() {
    let place = Place::new("billed");
    let s = french("franchise");
    let entries = noted(&place, &[(1_790_000_000, 60, "Build the site")]);
    let invoice = issued(&place, &from_time(&entries, &project(), fresh("en"), &[], &s, day("2026-10-05")).unwrap(), &s, "2026-10-05");
    // The marks lost (a crash right after the record): the records still bill that time.
    timelog::update_in(&place.time(), &invoice.sessions(), |x| x.invoice.clear()).unwrap();
    let records = all_in(&place.invoices());
    assert!(from_time(&entries_of(&place), &project(), fresh("en"), &records, &s, day("2026-10-06")).is_none(), "nothing left to bill");
    assert_eq!(reconcile_marks(&records, &place.time()).unwrap(), 1);
    assert!(timelog::sessions_in(&place.time()).iter().all(|x| x.invoice == invoice.number), "the marks made again");
}

/// A credit note cites the invoice; it is never paid nor unpaid (F10);
/// issued, it settles what it credits, frees the time it cancels, lowers
/// the invoice's planned budget line (F26); never more than is left to
/// credit (F11); its VAT is the credited lines' (F16).
#[test]
fn a_credit_note_cancels_and_frees_the_time() {
    let place = Place::new("credit");
    let s = french("franchise");
    let entries = noted(&place, &[(1_790_000_000, 60, "Build the site"), (1_790_010_000, 30, "Call")]);
    let invoice = issued(&place, &from_time(&entries, &project(), fresh("en"), &[], &s, day("2026-10-05")).unwrap(), &s, "2026-10-05");
    assert!(std::fs::read_to_string(place.ledger()).unwrap().contains("amount = 90.0"));
    // The call's line only: a correction; its time freed, the rest stays billed.
    let some = credit(&invoice, Some(&[1]), &[], &s, day("2026-10-07"));
    assert_eq!((some.kind, some.corrects.as_ref().map(|c| c.number.as_str())), (Kind::CreditNote, Some("2026-001")));
    let note = issued(&place, &some, &s, "2026-10-07");
    assert_eq!((note.number.as_str(), note.totals.due), ("2026-002", 3000), "in the invoices' series");
    let marks: Vec<String> = timelog::sessions_in(&place.time()).into_iter().map(|x| x.invoice).collect();
    assert_eq!(marks, ["2026-001", ""]);
    assert!(std::fs::read_to_string(place.ledger()).unwrap().contains("amount = 60.0"), "the invoice's money expected lowered by the credit");
    let all = all_in(&place.invoices());
    let kept = all.iter().find(|i| i.number == "2026-001").unwrap();
    assert_eq!((kept.status(&all), kept.left(&all)), (Status::Issued, 6000), "partly credited, not partly paid");
    let credit_note = all.iter().find(|i| i.number == "2026-002").unwrap();
    assert_eq!(credit_note.status(&all), Status::CreditNote);
    assert!(pay_rest(&place.invoices(), DESK, "2026-002", day("2026-10-08"), "", &en()).is_err(), "no Paid on a credit note");
    let page = html(&note, &en());
    // A business's credit note carries the payment lines too, as French rules ask of every invoice (BR-FR-05; phase 2, P2-6).
    assert!(page.contains("Credit note No. 2026-002") && page.contains("2026-001") && page.contains("Late payment"), "{page}");
    // More than is left to credit: refused, the credit notes named.
    let all_again = credit(kept, None, &[], &s, day("2026-10-08"));
    let said = checks(&all_again, &s, day("2026-10-08"), &all);
    assert!(said.iter().any(|c| c.required && c.text.contains("2026-002")), "{said:?}");
    // The rest credited: the invoice is credited, all its time free, its budget line gone.
    issued(&place, &credit(kept, Some(&[0]), &[], &s, day("2026-10-08")), &s, "2026-10-08");
    let all = all_in(&place.invoices());
    assert_eq!(all.iter().find(|i| i.number == "2026-001").unwrap().status(&all), Status::Credited);
    assert!(timelog::sessions_in(&place.time()).iter().all(|x| x.invoice.is_empty()));
    assert!(!std::fs::read_to_string(place.ledger()).unwrap().contains("sioul:invoice/2026-001"), "nothing expected any more");
    // Liable for VAT since: a credit note of a franchise invoice still carries no VAT, and its mention.
    let liable = InvoiceSettings { tax: vec![TaxSetting { from: "2026-10-06".into(), scheme: "liable".into(), mention: String::new() }, TaxSetting { from: String::new(), scheme: "franchise".into(), mention: String::new() }], ..s.clone() };
    let late = credit(&invoice, Some(&[0]), &[], &liable, day("2026-10-08"));
    assert_eq!((late.totals.tax, late.lines[0].category.as_str()), (0, "E"));
    assert!(html(&late, &en()).contains("293 B"), "{}", html(&late, &en()));
    // A draft changes freely: a line added, the totals made again; it stays a draft.
    let id = save_draft(&place.invoices(), &late).unwrap().draft;
    let changed = change_draft(&place.invoices(), &id, &liable, day("2026-10-08"), |d| d.lines.push(Line { own_tax: true, ..Line::of_time("Travel", 30, 6000, "E", 0) })).unwrap();
    assert_eq!((changed.lines.len(), changed.totals.due, changed.number.as_str()), (2, 9000, ""));
}

/// A deposit invoice, then the final invoice deducting it; payments in each
/// device's own life file, never in the record (decision 1 of the review);
/// never more than is left to pay.
#[test]
fn deposits_and_payments() {
    let place = Place::new("deposit");
    let s = french("franchise");
    let tr = en();
    let first = issued(&place, &deposit(&s, fresh("en"), "Deposit, 30 % of the site", 90_000, day("2026-09-01")), &s, "2026-09-01");
    assert_eq!((first.kind, first.totals.due), (Kind::Deposit, 90_000));
    assert!(html(&first, &tr).contains("Deposit invoice No. 2026-001"));
    let mut last = fresh("en");
    last.lines = vec![Line { quantity: 1000, unit: "LS".into(), price: 300_000, base: 1, ..Line::of_time("The site", 0, 0, "E", 0) }];
    cite_deposits(&mut last, &[&first], &[], &s, day("2026-10-01"));
    assert_eq!((last.totals.with_tax, last.totals.deposits, last.totals.due), (300_000, 90_000, 210_000));
    let final_invoice = issued(&place, &last, &s, "2026-10-01");
    assert!(html(&final_invoice, &tr).contains("Deposits invoiced (2026-001)"));
    let record = std::fs::read_to_string(place.invoices().join("2026-002.toml")).unwrap();
    // Paid in two steps, by hand: the record never changes.
    add_payment(&place.invoices(), DESK, "2026-002", Payment { date: "2026-10-10".into(), amount: 100_000, means: "transfer".into(), ..Payment::default() }, &tr).unwrap();
    assert!(add_payment(&place.invoices(), "phone-2", "2026-002", Payment { date: "2026-10-11".into(), amount: 200_000, means: "transfer".into(), ..Payment::default() }, &tr).is_err(), "more than is left");
    let rest = pay_rest(&place.invoices(), "phone-2", "2026-002", day("2026-10-20"), "", &tr).unwrap().unwrap();
    assert_eq!((rest.amount, rest.means.as_str()), (110_000, "transfer"));
    assert_eq!(std::fs::read_to_string(place.invoices().join("2026-002.toml")).unwrap(), record, "the record as issued");
    let all = all_in(&place.invoices());
    assert_eq!(find_in(&place.invoices(), "2026-002").unwrap().status(&all), Status::Paid);
    // The phone's payment taken back on the desk: a removal in the desk's own file.
    take_back(&place.invoices(), DESK, std::slice::from_ref(&rest.id)).unwrap();
    let all = all_in(&place.invoices());
    assert_eq!(find_in(&place.invoices(), "2026-002").unwrap().status(&all), Status::PartlyPaid);
    unpay(&place.invoices(), DESK, "2026-002", &tr).unwrap();
    assert_eq!(find_in(&place.invoices(), "2026-002").unwrap().payments.len(), 0);
}

/// A bank line the matching joined (`BankLine`), of `amount` cents on `on`.
fn line<'a>(key: &'a str, on: &str, amount: i64, currency: &'a str) -> BankLine<'a> {
    BankLine { key, day: day(on), amount, fee: 0, currency, usual_fee: None }
}

/// The bank's lines (F1, F2, F9; the second review's G1, G5, G6): "Paid"
/// said by hand then the bank's line count once, the line's payment first;
/// one transfer for two invoices pays each, the oldest first, the rest
/// said; the same line again writes nothing; a line in another currency
/// writes nothing; instalments said by hand are each taken in by the line
/// of their amount, their days kept; a processor's gross is the payment,
/// and a net short of what is owed by at most its usual fee settles it.
#[test]
fn a_bank_line_pays_what_is_left() {
    let place = Place::new("bank");
    let s = french("franchise");
    let tr = en();
    let mut first = fresh("en");
    first.lines = vec![sold("Logo", 50_000, Nature::Service)];
    let a = issued(&place, &first, &s, "2026-10-01");
    let mut second = fresh("en");
    second.lines = vec![sold("Site", 70_000, Nature::Service)];
    let b = issued(&place, &second, &s, "2026-10-02");
    // Paid by hand, then the bank's line comes: one payment, the line's.
    pay_rest(&place.invoices(), DESK, &a.number, day("2026-10-20"), "transfer", &tr).unwrap().unwrap();
    let taken = take_bank_line(&place.invoices(), DESK, std::slice::from_ref(&a.number), &line("acct/m1", "2026-10-21", 50_000, "EUR")).unwrap();
    assert_eq!((taken.entries.len(), taken.overpaid), (1, 0));
    let paid = find_in(&place.invoices(), &a.number).unwrap().payments;
    assert_eq!((paid.len(), paid[0].line.as_str(), paid[0].date.as_str(), paid[0].amount), (1, "acct/m1", "2026-10-21", 50_000));
    // The line's Undo: "Paid" said by hand stands again.
    take_back(&place.invoices(), DESK, &taken.ids()).unwrap();
    let paid = find_in(&place.invoices(), &a.number).unwrap().payments;
    assert_eq!((paid.len(), paid[0].line.as_str(), paid[0].amount), (1, "", 50_000));
    unpay(&place.invoices(), DESK, &a.number, &tr).unwrap();
    // One transfer of €1,250 for both: each paid, the oldest first, €50 beyond.
    let both = take_bank_line(&place.invoices(), DESK, &[b.number.clone(), a.number.clone()], &line("acct/m2", "2026-11-02", 125_000, "EUR")).unwrap();
    assert_eq!((both.entries.iter().map(|(n, _, amount)| (n.as_str(), *amount)).collect::<Vec<_>>(), both.overpaid), (vec![(a.number.as_str(), 50_000), (b.number.as_str(), 70_000)], 5_000));
    let all = all_in(&place.invoices());
    assert!(all.iter().all(|i| i.status(&all) == Status::Paid));
    // The same line again, on another device: nothing more.
    assert_eq!(take_bank_line(&place.invoices(), "phone-2", std::slice::from_ref(&a.number), &line("acct/m2", "2026-11-02", 50_000, "EUR")).unwrap().entries.len(), 0);
    // "Not the same payment" on that line: its payments taken back, on every invoice (G4).
    assert_eq!(take_back_line(&place.invoices(), DESK, "acct/m2").unwrap().len(), 2);
    let all = all_in(&place.invoices());
    assert!(all.iter().all(|i| i.payments.is_empty()));
    // A line in dollars on euro invoices: nothing written.
    let usd = take_bank_line(&place.invoices(), DESK, std::slice::from_ref(&a.number), &line("acct/m3", "2026-11-03", 50_000, "USD")).unwrap();
    assert!(usd.entries.is_empty() && usd.overpaid == 50_000);
    // Instalments said by hand (G5): €200 on 1 October, €300 on 3 November; the €300 transfer is the second's.
    add_payment(&place.invoices(), DESK, &a.number, Payment { date: "2026-10-01".into(), amount: 20_000, means: "transfer".into(), ..Payment::default() }, &tr).unwrap();
    add_payment(&place.invoices(), DESK, &a.number, Payment { date: "2026-11-03".into(), amount: 30_000, means: "transfer".into(), ..Payment::default() }, &tr).unwrap();
    let third = take_bank_line(&place.invoices(), DESK, std::slice::from_ref(&a.number), &line("acct/m4", "2026-11-04", 30_000, "EUR")).unwrap();
    assert_eq!(third.overpaid, 0, "nothing came beyond");
    let read = find_in(&place.invoices(), &a.number).unwrap();
    let days: Vec<(&str, i64, &str)> = read.payments.iter().map(|p| (p.date.as_str(), p.amount, p.line.as_str())).collect();
    assert_eq!(days, [("2026-10-01", 20_000, ""), ("2026-11-03", 30_000, "acct/m4")]);
    // Through a processor (G6): its gross is the payment, its fee a fee; only its net known, a net short by at most its usual fee settles it.
    let gross = take_bank_line(&place.invoices(), DESK, std::slice::from_ref(&b.number), &BankLine { fee: 2_405, ..line("paypal/m5", "2026-11-05", 70_000, "EUR") }).unwrap();
    assert_eq!((gross.entries[0].2, gross.fee, gross.overpaid), (70_000, 2_405, 0));
    take_back(&place.invoices(), DESK, &gross.ids()).unwrap();
    let usual = |cents: i64| cents * 34 / 1000 + 35;
    let net = take_bank_line(&place.invoices(), DESK, std::slice::from_ref(&b.number), &BankLine { usual_fee: Some(&usual), ..line("paypal/m6", "2026-11-06", 67_620, "EUR") }).unwrap();
    assert_eq!((net.entries[0].2, net.fee), (70_000, 2_380));
    let all = all_in(&place.invoices());
    assert_eq!(all.iter().find(|i| i.number == b.number).unwrap().status(&all), Status::Paid);
}

/// Money paid back (the second review, G15): an invoice paid, then
/// cancelled by a credit note: the credit note has it to pay back, takes a
/// "Paid back", and the receipts over both months net to nothing.
#[test]
fn a_credit_note_pays_back_what_was_paid() {
    let place = Place::new("refund");
    let s = french("franchise");
    let tr = en();
    let mut bill = fresh("en");
    bill.lines = vec![sold("Workshop", 100_000, Nature::Service)];
    let invoice = issued(&place, &bill, &s, "2026-10-01");
    pay_rest(&place.invoices(), DESK, &invoice.number, day("2026-10-10"), "transfer", &tr).unwrap();
    let note = issued(&place, &credit(&invoice, None, &[], &s, day("2026-11-02")), &s, "2026-11-02");
    let all = all_in(&place.invoices());
    let read = all.iter().find(|i| i.number == note.number).unwrap();
    assert_eq!((read.status(&all), read.to_pay_back(&all), read.left(&all)), (Status::ToPayBack, 100_000, 100_000));
    assert_eq!(all.iter().find(|i| i.number == invoice.number).unwrap().status(&all), Status::Credited);
    pay_rest(&place.invoices(), DESK, &note.number, day("2026-11-05"), "transfer", &tr).unwrap().unwrap();
    let all = all_in(&place.invoices());
    assert_eq!(all.iter().find(|i| i.number == note.number).unwrap().status(&all), Status::CreditNote);
    assert_eq!(received(&all, day("2026-11-01"), day("2026-11-30")).get("service"), Some(&-100_000), "a negative receipt on its day");
    assert!(received(&all, day("2026-10-01"), day("2026-11-30")).is_empty(), "nets to nothing");
    assert!(add_payment(&place.invoices(), DESK, &note.number, Payment { date: "2026-11-06".into(), amount: 100_001, means: "transfer".into(), ..Payment::default() }, &tr).is_err(), "never more than it pays back");
    // Paid back in an amount said since: "Paid back" covers the rest, once.
    add_payment(&place.invoices(), DESK, &note.number, Payment { date: "2026-11-06".into(), amount: 40_000, means: "transfer".into(), ..Payment::default() }, &tr).unwrap();
    let all = all_in(&place.invoices());
    assert_eq!(all.iter().find(|i| i.number == note.number).unwrap().paid(), 100_000);
}

/// A draft's service day (F24): the day of issue when nothing says it,
/// shown on the draft and printed on the invoice.
#[test]
fn the_service_day_is_the_issue_s_by_default() {
    let place = Place::new("service-day");
    let s = french("franchise");
    let mut draft = fresh("en");
    draft.lines = vec![sold("Workshop", 90_000, Nature::Service)];
    refresh(&mut draft, &s, day("2026-11-16"));
    assert_eq!((draft.period_from.as_str(), draft.period_default), ("2026-11-16", true));
    let invoice = issued(&place, &draft, &s, "2026-11-20");
    assert_eq!((invoice.period_from.as_str(), invoice.period_default), ("2026-11-20", false), "the issue's day");
    assert!(html(&invoice, &en()).contains("Service on 20 November 2026"));
}

/// Every supported preset, under each of its schemes, for a business
/// client: what it requires, filled, is printed (identifiers, the
/// franchise's mention, the legal lines), and nothing required is missing.
#[test]
fn each_preset_prints_what_it_requires() {
    for preset in presets::all().iter().filter(|p| p.supported) {
        for scheme in &preset.tax.schemes {
            for form in preset.legal_form.iter().map(|f| f.id.clone()).chain(std::iter::once(String::new())).take(2) {
                // A value for each identifier a rule asks, that passes its check.
                let value = |kind: &str| match preset.id_kind(kind).map(|k| k.check.as_str()) {
                    Some("siren") => SIREN.to_string(),
                    Some("siret") => SIRET.to_string(),
                    Some("vat") | Some("vat-fr") => crate::invoice::ids::vat_fr_of(SIREN).unwrap(),
                    _ => format!("{}-12345", kind.to_uppercase()),
                };
                let mut kinds: Vec<String> = preset.require.iter().filter(|r| r.who == Who::Issuer).flat_map(|r| r.any.iter().cloned()).collect();
                kinds.sort();
                kinds.dedup();
                let s = InvoiceSettings {
                    preset: preset.id.clone(),
                    legal_form: form.clone(),
                    name: "Robin Example".into(),
                    address: "1 Example Street".into(),
                    postcode: "1000".into(),
                    city: "Example".into(),
                    email: "robin@example.org".into(),
                    capital: "1 000".into(),
                    ids: kinds.iter().map(|k| IdSetting { kind: k.clone(), value: value(k), printed: true }).collect(),
                    tax: vec![TaxSetting { from: String::new(), scheme: scheme.clone(), mention: if preset.mention_on(scheme, day("2026-11-16")).is_empty() { "Franchise mention of the person's own".into() } else { String::new() } }],
                    currency: preset.currency.clone(),
                    ..InvoiceSettings::default()
                };
                let mut client = business();
                client.address.country = preset.country.clone();
                client.ids = preset
                    .require
                    .iter()
                    .filter(|r| r.who == Who::Client)
                    .flat_map(|r| r.any.iter())
                    .map(|k| Identifier {
                        kind: k.clone(),
                        value: match k.as_str() {
                            "siren" => CLIENT_SIREN.into(),
                            "siret" => CLIENT_SIRET.into(),
                            _ => value(k),
                        },
                        printed: true,
                    })
                    .collect();
                let mut draft = Invoice { language: "fr".into(), currency: currency_of(&s, ""), client, terms: terms_of(&s, None, None), ..Invoice::default() };
                draft.lines = vec![Line::of_time("Advice", 60, 9000, "S", 0)];
                // Elsewhere has no rates of its own: VAT at a rate is typed (F3).
                if scheme == "liable" && preset.id == presets::ELSEWHERE {
                    draft.lines = vec![Line { own_tax: true, ..Line::of_time("Advice", 60, 9000, "S", 2000) }];
                }
                refresh(&mut draft, &s, day("2026-11-16"));
                let said = checks(&draft, &s, day("2026-11-16"), &[]);
                assert!(said.iter().all(|c| !c.required), "{} {scheme} {form}: {said:?}", preset.id);
                let page = html(&draft, &Translator::new("fr"));
                for id in &s.ids {
                    assert!(page.contains(&id.value), "{} {scheme}: {} printed:\n{page}", preset.id, id.kind);
                }
                if scheme == "franchise" {
                    assert!(page.contains(&issuer_on(&s, day("2026-11-16")).mention), "{}: the franchise's mention:\n{page}", preset.id);
                }
                if scheme == "liable" {
                    assert!(draft.totals.tax > 0, "{}: VAT", preset.id);
                }
                for note in &draft.notes {
                    assert!(page.contains(&note.text.replace('\'', "&#39;").replace('"', "&quot;")) || page.contains(&note.text), "{}: {}", preset.id, note.text);
                }
            }
        }
    }
}

/// Where a client is (the second review, G2, G8, G11): without a profile, a
/// business whatever its card says; Monaco is France for VAT and prints as
/// Monaco; Morocco is outside the EU; a country Sioul does not know is
/// asked for; a VAT number's prefix tells the country an address does not;
/// an identifier counts only when it is printed.
#[test]
fn where_a_client_is() {
    let on = day("2026-11-16");
    let fr = Translator::new("fr");
    let mut liable = french("liable");
    liable.ids.push(IdSetting { kind: "vat".into(), value: crate::invoice::ids::vat_fr_of(SIREN).unwrap(), printed: true });
    let client_of = |address: &str| {
        let card = Contact { uid: "c-1".into(), name: "Léa Exemple".into(), addresses: vec![Labeled { label: String::new(), value: address.into() }], ..Contact::default() };
        crate::clients::resolve("sioul:contact/c-1", &Clients::default(), std::slice::from_ref(&card)).0
    };
    assert_eq!(crate::clients::resolve("Garage Exemple SARL", &Clients::default(), &[]).0.kind, "business", "a name alone");
    let monaco = client_of("1 avenue de l’Exemple\n98000 Monaco\nMonaco");
    assert_eq!((monaco.kind.as_str(), monaco.address.country.as_str()), ("business", "MC"), "a card without an organisation");
    let mut draft = fresh("fr");
    draft.client = monaco;
    draft.lines = vec![Line::of_time("Conseil", 60, 9000, "S", 0)];
    refresh(&mut draft, &liable, on);
    assert_eq!((draft.lines[0].category.as_str(), draft.lines[0].rate), ("S", 2000), "French VAT in Monaco");
    assert!(draft.notes.iter().any(|n| n.legal == "penalties"), "a business's lines");
    let page = html(&draft, &fr);
    assert!(page.contains("Monaco") && !page.contains("259-1"), "{page}");
    let franchise = french("franchise");
    refresh(&mut draft, &franchise, on);
    assert!(html(&draft, &fr).contains("293 B"));
    // Morocco: a service outside the EU, outside the scope; its name printed in the invoice's language.
    draft.client = client_of("12 rue de l’Exemple\nCasablanca\nMaroc");
    refresh(&mut draft, &liable, on);
    assert_eq!((draft.lines[0].category.as_str(), draft.totals.tax), ("O", 0));
    let page = html(&draft, &fr);
    assert!(page.contains("259-1") && page.contains("Maroc") && !page.contains(">MA<"), "{page}");
    // A country Sioul does not know: asked, never taken for France.
    draft.client = client_of("1 Example Way\nNarnia");
    refresh(&mut draft, &liable, on);
    assert!(checks(&draft, &liable, on, &[]).iter().any(|c| c.required && c.text.contains("pays du client")), "{:?}", checks(&draft, &liable, on, &[]));
    // An address without its country, a Belgian VAT number: Belgium.
    draft.client = Client { kind: "business".into(), name: "Atelier Bruxelles".into(), address: Address::from_text("Rue de l’Exemple 1\n1000 Bruxelles"), ids: vec![Identifier { kind: "vat".into(), value: "BE0417497106".into(), printed: true }], ..Client::default() };
    refresh(&mut draft, &liable, on);
    assert_eq!(draft.lines[0].category, "AE");
    // The issuer's VAT number kept off the page (G11): asked all the same on a reverse-charge invoice.
    let mut hidden = french("franchise");
    hidden.ids.push(IdSetting { kind: "vat".into(), value: crate::invoice::ids::vat_fr_of(SIREN).unwrap(), printed: false });
    refresh(&mut draft, &hidden, on);
    assert!(checks(&draft, &hidden, on, &[]).iter().any(|c| c.required && c.text.contains("TVA intracommunautaire")), "{:?}", checks(&draft, &hidden, on, &[]));
    // Belgium under its franchise, a service to a business outside the EU (G17): its words asked.
    let belgian = InvoiceSettings { preset: "be".into(), name: "Atelier Exemple".into(), address: "Rue de l’Exemple 1".into(), postcode: "1000".into(), city: "Bruxelles".into(), tax: vec![TaxSetting { from: String::new(), scheme: "franchise".into(), mention: String::new() }], ..InvoiceSettings::default() };
    draft.client = client_of("12 rue de l’Exemple\nCasablanca\nMaroc");
    refresh(&mut draft, &belgian, on);
    assert_eq!(draft.lines[0].category, "O");
    assert!(checks(&draft, &belgian, on, &[]).iter().any(|c| c.required && c.text.contains("hors de l’UE")), "{:?}", checks(&draft, &belgian, on, &[]));
}

/// Drafts (the second review, G12): a draft's client follows its profile
/// until it is issued; a draft issued already (a crash before it went) is
/// refused and taken out; a sync app's conflicted copy of a draft is
/// listed, said a copy, and discarded.
#[test]
fn drafts_follow_their_profile_and_are_never_issued_twice() {
    let place = Place::new("drafts");
    let s = french("franchise");
    let on = day("2026-11-16");
    let root = place.root.join("notes");
    let file = crate::clients::file_in(&root);
    let lumen = Profile { name: "Studio Lumen SARL".into(), address: business().address, ids: business().ids, ..Profile::default() };
    let id = crate::clients::save(&file, &lumen).unwrap();
    let mut draft = for_client(&s, &id, &Clients::load(&root).unwrap(), &[], "en", on);
    draft.lines = vec![sold("Advice", 9000, Nature::Service)];
    let saved = save_draft(&place.invoices(), &draft).unwrap();
    crate::clients::save(&file, &Profile { id: id.clone(), name: "Studio Lumen SAS".into(), ..lumen }).unwrap();
    let clients = Clients::load(&root).unwrap();
    let time = place.time();
    let steps = Steps { time: Some(&time), ledger: None, clients: Some((&clients, &[])) };
    let made = issue(&place.invoices(), &saved.draft, &s, on, &here(), &steps, &en()).unwrap();
    assert_eq!(made.client.name, "Studio Lumen SAS", "as its profile says it now");
    // Its draft left behind (a crash before it went): refused, taken out.
    save_draft(&place.invoices(), &saved).unwrap();
    let again = issue(&place.invoices(), &saved.draft, &s, on, &here(), &steps, &en()).unwrap_err();
    assert!(again.contains(&made.number), "{again}");
    assert!(draft_in(&place.invoices(), &saved.draft).is_none());
    // A conflicted copy of a draft: listed as a copy, never hidden; discarded.
    let other = save_draft(&place.invoices(), &draft).unwrap();
    let drafts = place.invoices().join(crate::invoice::DRAFTS);
    std::fs::copy(drafts.join(format!("{}.toml", other.draft)), drafts.join(format!("{} (conflicted copy 2026-11-20 103000).toml", other.draft))).unwrap();
    let listed = drafts_in(&place.invoices());
    let copy = listed.iter().find(|d| !d.copy_of.is_empty()).unwrap();
    assert_eq!((listed.len(), copy.copy_of.as_str()), (2, other.draft.as_str()));
    assert!(remove_draft(&place.invoices(), &copy.draft.clone()).unwrap());
    assert_eq!(drafts_in(&place.invoices()).len(), 1);
}

/// Deposits (the second review, G17): a deposit invoice prints no service
/// day; a final invoice deducting deposits is cancelled whole by a credit
/// note that deducts them too, which gives them back; a deposit is
/// deducted by one final invoice at a time.
#[test]
fn a_cancelled_final_invoice_gives_its_deposits_back() {
    let place = Place::new("deposits-back");
    let s = french("franchise");
    let first = issued(&place, &deposit(&s, fresh("en"), "Deposit, 30 % of the site", 90_000, day("2026-09-01")), &s, "2026-09-01");
    assert!(first.period_from.is_empty() && first.period_to.is_empty(), "no service day on a deposit");
    let mut last = fresh("en");
    last.lines = vec![sold("The site", 300_000, Nature::Service)];
    cite_deposits(&mut last, &[&first], &[], &s, day("2026-10-01"));
    let final_invoice = issued(&place, &last, &s, "2026-10-01");
    let records = all_in(&place.invoices());
    let mut second = fresh("en");
    second.lines = vec![sold("The site, again", 300_000, Nature::Service)];
    cite_deposits(&mut second, &[&first], &records, &s, day("2026-10-02"));
    assert!(checks(&second, &s, day("2026-10-02"), &records).iter().any(|c| c.required && c.text.contains(&final_invoice.number)), "deducted once");
    let cancel = credit(&final_invoice, None, &[], &s, day("2026-10-03"));
    assert_eq!(cancel.totals.due, final_invoice.totals.due, "its deposits deducted too");
    assert!(checks(&cancel, &s, day("2026-10-03"), &records).iter().all(|c| !c.required), "{:?}", checks(&cancel, &s, day("2026-10-03"), &records));
    issued(&place, &cancel, &s, "2026-10-03");
    let records = all_in(&place.invoices());
    assert!(checks(&second, &s, day("2026-10-04"), &records).iter().all(|c| !c.text.contains("Deposit invoice")), "given back");
}

/// A format-1 invoice credited line by line (G17): the line's time, found
/// by its name among the time noted, is freed to be billed again.
#[test]
fn a_format_1_line_credited_frees_its_time() {
    let place = Place::new("older-credit");
    let s = french("franchise");
    let entries = noted(&place, &[(1_790_000_000, 60, "Build the site"), (1_790_010_000, 30, "Call")]);
    let keys: Vec<String> = entries.iter().map(|e| format!("\"{}\"", e.key)).collect();
    let older = format!("number = \"2026-001\"\ndate = \"2026-10-05\"\ndue = \"2026-11-04\"\nproject = \"lumen\"\nproject_title = \"Studio Lumen\"\nclient = \"Studio Lumen\"\nclient_address = \"1 rue de l’Exemple\\n75002 Paris\"\nsessions = [{}]\ntotal_cents = 9000\ncurrency = \"EUR\"\n\n[[lines]]\nlabel = \"Build the site\"\nminutes = 60\nrate = 60.0\ncents = 6000\n\n[[lines]]\nlabel = \"Call\"\nminutes = 30\nrate = 60.0\ncents = 3000\n\n[issuer]\nname = \"Camille Exemple EI\"\naddress = \"2 place de l’Exemple\\n69001 Lyon\"\nsiret = \"{SIRET}\"\nvat = \"TVA non applicable, art. 293 B du CGI\"\npayment = \"IBAN FR76 0000\"\n", keys.join(", "));
    std::fs::create_dir_all(place.invoices()).unwrap();
    std::fs::write(place.invoices().join("2026-001.toml"), older).unwrap();
    timelog::update_in(&place.time(), &entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), |x| x.invoice = "2026-001".into()).unwrap();
    let invoice = find_in(&place.invoices(), "2026-001").unwrap();
    let call = credit(&invoice, Some(&[1]), &entries_of(&place), &s, day("2026-10-07"));
    assert_eq!(call.lines[0].sessions.len(), 1);
    issued(&place, &call, &s, "2026-10-07");
    let marks: Vec<(u32, String)> = timelog::sessions_in(&place.time()).into_iter().map(|x| (x.minutes, x.invoice)).collect();
    assert_eq!(marks, [(60, "2026-001".to_string()), (30, String::new())]);
    assert!(billed(&all_in(&place.invoices())).len() == 1, "the call's time free");
}

/// A failed issue's undo takes its own number out of this device's journal,
/// only while the journal says it (G14): a number given meanwhile stays.
#[test]
fn a_failed_issue_forgets_its_own_number_only() {
    let place = Place::new("forget");
    let dir = place.invoices();
    let last = |n: u64| series::Last { last: n, number: format!("2026-{n:03}"), day: "2026-11-16".into() };
    let sequence = "2026-{N:3}";
    let journal = |n: u64| Journal { format: 1, series: BTreeMap::from([(sequence.to_string(), last(n))]), records: BTreeMap::from([(format!("2026-{n:03}"), "ab".repeat(32))]) };
    journal(13).save(&dir, DESK).unwrap();
    forget_number(&dir, DESK, sequence, "2026-012", 12, Some(&last(11))).unwrap();
    assert_eq!(Journal::own(&dir, DESK).unwrap().series[sequence].last, 13, "another's number stays");
    assert!(Journal::own(&dir, DESK).unwrap().records.contains_key("2026-013"), "and its record's hash");
    journal(12).save(&dir, DESK).unwrap();
    forget_number(&dir, DESK, sequence, "2026-012", 12, Some(&last(11))).unwrap();
    assert_eq!(Journal::own(&dir, DESK).unwrap().series[sequence].last, 11);
    assert!(Journal::own(&dir, DESK).unwrap().records.is_empty(), "its record's hash goes with it");
}

/// The record's own SHA-256 kept at issue in this device's journal, with
/// its number (phase 3): the record is never written again, so the window
/// says when its bytes, or its kept file's, changed outside Sioul. A record
/// issued before phase 3 has no entry, and is not judged.
#[test]
fn a_record_changed_outside_sioul_is_said() {
    let place = Place::new("outside");
    let dir = place.invoices();
    let s = french("franchise");
    let mut draft = fresh("en");
    draft.lines.push(sold("Poster", 4000, Nature::Goods));
    let made = issued(&place, &draft, &s, "2026-11-17");
    let journal = Journal::load(&dir);
    let kept = journal.records.get(&made.number).cloned().unwrap_or_default();
    assert_eq!(kept, crate::invoice::kept::sha256(&std::fs::read(dir.join(crate::invoice::file_name(&made.number))).unwrap()), "the bytes written at issue");
    let found = find_in(&dir, &made.number).unwrap();
    assert_eq!(crate::invoice::outside(&dir, &found, &journal), crate::invoice::Outside::default(), "nothing changed");
    // A payment lives apart: the record stays as it was.
    add_payment(&dir, DESK, &made.number, Payment { date: "2026-11-18".into(), amount: 1000, means: "transfer".into(), ..Payment::default() }, &en()).unwrap();
    assert!(!crate::invoice::outside(&dir, &find_in(&dir, &made.number).unwrap(), &journal).any());
    // The record changed by hand: said; its file changed: said apart.
    let record = dir.join(crate::invoice::file_name(&made.number));
    let text = std::fs::read_to_string(&record).unwrap();
    std::fs::write(&record, text.replace("Poster", "Posters")).unwrap();
    let changed = crate::invoice::outside(&dir, &find_in(&dir, &made.number).unwrap(), &journal);
    assert!(changed.record && !changed.file, "{changed:?}");
    std::fs::write(&record, &text).unwrap();
    let pdf = crate::invoice::kept::path(&dir, &found);
    let mut bytes = std::fs::read(&pdf).unwrap();
    bytes.push(b'\n');
    std::fs::write(&pdf, bytes).unwrap();
    let changed = crate::invoice::outside(&dir, &find_in(&dir, &made.number).unwrap(), &journal);
    assert!(!changed.record && changed.file, "{changed:?}");
    // A record without a journal's entry (issued before phase 3): not judged.
    let older = Invoice { number: "2026-900".into(), date: "2026-10-01".into(), currency: "EUR".into(), ..made.clone() };
    crate::invoice::keep_issued(&dir, &older).unwrap();
    assert!(!crate::invoice::outside(&dir, &find_in(&dir, "2026-900").unwrap(), &Journal::load(&dir)).record);
}

/// What the invoices' settings leave unsaid comes from your own page
/// (docs/persons.md, "Defaults"): your full name, your work place (else
/// your home), your work e-mail address; what they say always wins.
#[test]
fn the_seller_s_blanks_come_from_your_page() {
    use crate::persons::{Person, Place, Reach};
    let mut me = Person { full_name: "Camille Exemple".into(), usual_name: "Camille Demo".into(), ..Person::default() };
    me.places.insert("h".into(), Place { label: "home".into(), lines: vec!["1 rue de l'Exemple".into()], postcode: "75011".into(), city: "Paris".into(), country: "FR".into(), ..Place::default() });
    me.emails.insert("p".into(), Reach { label: "personal".into(), value: "camille@example.org".into(), ..Reach::default() });
    let blank = InvoiceSettings { legal_form: "ei".into(), preset: "fr".into(), ..InvoiceSettings::default() };
    let filled = with_household(&blank, &me);
    let issuer = issuer_on(&filled, day("2026-11-16"));
    assert_eq!(issuer.name, "Camille Exemple EI", "the legal name, marked");
    assert_eq!((issuer.address.lines.clone(), issuer.address.postcode.as_str(), issuer.address.city.as_str(), issuer.address.country.as_str()), (vec!["1 rue de l'Exemple".to_string()], "75011", "Paris", "FR"), "home, with no work place");
    assert_eq!(issuer.email, "camille@example.org");
    me.places.insert("w".into(), Place { label: "work".into(), lines: vec!["2 avenue Démo".into()], postcode: "69002".into(), city: "Lyon".into(), country: "FR".into(), ..Place::default() });
    me.emails.insert("w".into(), Reach { label: "work".into(), value: "c.exemple@example.com".into(), ..Reach::default() });
    let issuer = issuer_on(&with_household(&blank, &me), day("2026-11-16"));
    assert_eq!((issuer.address.city.as_str(), issuer.email.as_str()), ("Lyon", "c.exemple@example.com"), "work first");
    let said = InvoiceSettings { name: "Studio Exemple".into(), city: "Nantes".into(), email: "studio@example.net".into(), ..blank.clone() };
    let kept = with_household(&said, &me);
    assert_eq!((kept.name.as_str(), kept.city.as_str(), kept.address.as_str(), kept.email.as_str()), ("Studio Exemple", "Nantes", "", "studio@example.net"), "the settings win, an address part said keeps the rest unsaid");
    assert_eq!(with_household(&blank, &Person::default()), blank, "nothing said anywhere: nothing filled");
}

/// The late-payment rate in words, one for the invoice and for Settings ▸ Invoices (review 39
/// R39-5): your own rate alone when you set one; the preset's with its default note otherwise.
#[test]
fn the_late_payment_rate_reads_as_the_invoice_prints_it() {
    let tr = Translator::new("fr");
    let day: Date = "2026-12-24".parse().unwrap();
    let preset = |s: &InvoiceSettings| preset_of(s);
    let usual = InvoiceSettings { preset: "fr".into(), ..InvoiceSettings::default() };
    let bp = penalty_on(&usual, day);
    assert!(bp > 0, "the French preset has a rate");
    let note = preset(&usual).penalty.as_ref().map(|p| p.default_note.get("fr")).unwrap_or("");
    let said = rate_words(&usual, preset(&usual), bp, &tr);
    assert!(said.starts_with(&tr.percent_bp(bp)) && (note.is_empty() || said.contains(note)), "{said}");
    // A half-year whose rate isn't known yet: the rule alone, never an old number.
    let later: Date = "2027-07-01".parse().unwrap();
    assert_eq!((penalty_on(&usual, later), rate_words(&usual, preset(&usual), 0, &tr).as_str()), (0, "taux de refinancement de la BCE majoré de 10 points"));
    let own = InvoiceSettings { preset: "fr".into(), penalty_rate: Some(12.0), ..InvoiceSettings::default() };
    assert_eq!((penalty_on(&own, day), penalty_on(&own, later)), (1200, 1200));
    assert_eq!(rate_words(&own, preset(&own), penalty_on(&own, day), &tr), tr.percent_bp(1200), "yours alone, no note");
}

/// A preset's legal line with its values, as an invoice prints it and as Settings ▸ Invoices
/// shows it: « { $form } au capital de { $capital } » reads « SARL au capital de 1 000 € », and
/// « … » where Settings has no value yet; no placeable is ever shown as written.
#[test]
fn a_legal_line_is_shown_with_its_values() {
    assert_eq!(filled_line("{ $form } au capital de { $capital }", "", "1 000 €", "SARL"), "SARL au capital de 1 000 €");
    assert_eq!(filled_line("Pénalités : { $rate }.", "…", "", ""), "Pénalités : ….");
    // Every line of every preset, filled as Settings fills it, keeps none of its placeables.
    for preset in crate::invoice::presets::all() {
        for line in &preset.line {
            for language in ["en", "fr"] {
                let shown = filled_line(line.text.get(language), "…", "…", "…");
                assert!(!shown.contains("{ $"), "{} {}: {shown}", preset.id, line.id);
            }
        }
    }
}
