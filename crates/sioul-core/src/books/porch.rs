// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The books' dated items of the Porch's Money (docs/projects.md, "The
//! books"): each declaration of turnover whose period is over, from the day
//! it opens, and each DES, each its day to declare by. They stay until
//! dismissed on any device (the notices' words; a Done settles them too),
//! or until two months past their day. Nothing says "late". The window
//! shows them; the reminders' model lists them (`remindkept`), from this
//! one computation.

use super::{Loaded, declarations, des};
use crate::i18n::Translator;
use jiff::civil::Date;

/// How long after its day a declaration's or a DES's item stays on the
/// Porch, unless said done or dismissed.
pub const AFTER_DAYS: i64 = 60;

/// One dated item of the Porch's Money.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Its notice's id, the same on every device: "money:books/declaration/2026-Q4".
    pub id: String,
    /// The day it opens, and its day to declare by.
    pub opens: Date,
    pub due: Date,
    pub who: String,
    pub what: String,
    pub amount: String,
    /// What it holds, under the row: the contributions estimated, the invoices a DES covers.
    pub note: String,
    /// A day of its period: the declaration view opens there (the Porch's row's Open).
    pub anchor: Date,
}

/// The declarations and the DES to make now (`declarations::open_now`,
/// `des::open_now`), as the Porch's items, in `tr`'s words; those said
/// "Declared" on any device left out.
pub fn items(loaded: &Loaded, today: Date, tr: &Translator) -> Vec<Item> {
    let input = loaded.input();
    let currency = loaded.settings.currency.clone();
    let money = |m: i64| tr.money_in(crate::money::Money(m), &currency);
    let at_least = |amount: String| {
        let mut a = crate::i18n::args();
        a.set("amount", amount);
        tr.text("books-at-least-amount", Some(&a))
    };
    let mut out = Vec::new();
    for d in declarations::open_now(&input, today, AFTER_DAYS, tr) {
        // Said "Declared", here or on another device: done.
        if loaded.declared.contains_key(&super::declaration_key(&d)) {
            continue;
        }
        let mut args = crate::i18n::args();
        args.set("period", declarations::period_name(tr, &d));
        args.set("due", tr.day_short(d.due));
        out.push(Item {
            id: crate::notices::money_id(&format!("books/declaration/{}", d.key())),
            opens: d.opens,
            due: d.due,
            who: tr.text("books-porch-declaration", None),
            what: tr.text("books-porch-declare-what", Some(&args)),
            // What to declare, "at least" while a receipt is not known or a payment in another currency not said in euros.
            amount: if d.least() { at_least(money(d.declared)) } else { money(d.declared) },
            // A payment in another currency to say in euros; a zero period said as such ("Nothing received…: declare €0 by…"); else the estimate.
            note: declarations::porch_note(tr, &d, &currency),
            anchor: d.from,
        });
    }
    for d in des::open_now(&input, today, AFTER_DAYS) {
        if loaded.declared.contains_key(&super::des_key(&d)) {
            continue;
        }
        let mut args = crate::i18n::args();
        args.set("month", tr.month_year(d.month));
        args.set("due", tr.day_short(d.due));
        // An invoice in another currency is listed, not added: the total is "at least", and said why.
        let mut note: Vec<String> = Vec::new();
        if d.foreign > 0 {
            let mut a = crate::i18n::args();
            a.set("foreign", d.foreign as i64);
            note.push(tr.text("books-des-foreign-note", Some(&a)));
        }
        note.extend(d.invoices.iter().map(|c| des::covered_words(tr, c)));
        out.push(Item {
            id: crate::notices::money_id(&format!("books/des/{}", d.key())),
            opens: d.opens,
            due: d.due,
            who: tr.text("books-porch-des", None),
            what: tr.text("books-porch-des-what", Some(&args)),
            amount: if d.foreign > 0 { at_least(money(d.total)) } else { money(d.total) },
            note: note.join("\n"),
            anchor: d.month,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::{Input, Settings};
    use crate::config::{InvoiceSettings, TaxSetting};
    use crate::invoice::{Address, Client, Invoice, Kind, Line, Nature, Payment};

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn micro() -> InvoiceSettings {
        InvoiceSettings { preset: "fr".into(), legal_form: "ei".into(), regime: "micro".into(), activity: vec!["bnc".into()], tax: vec![TaxSetting { from: String::new(), scheme: "franchise".into(), mention: String::new() }], ..InvoiceSettings::default() }
    }

    fn client() -> Client {
        Client { kind: "business".into(), name: "Beispiel GmbH".into(), address: Address { country: "DE".into(), city: "Berlin".into(), ..Address::default() }, ..Client::default() }
    }

    /// The Porch's items: the third quarter's declaration from 1 October,
    /// its day 2 November (31 October is a Saturday), the contributions
    /// under it; the DES of October from 1 November, its invoices under it.
    #[test]
    fn the_porch_says_each_declaration_and_des() {
        let mut lines = vec![Line { quantity: 1000, unit: "C62".into(), price: 120_000, base: 1, nature: Nature::Service, ..Line::of_time("Consulting", 0, 0, "AE", 0) }];
        let totals = crate::invoice::totals::compute(&mut lines, 0, &|_, _| (String::new(), String::new()));
        let invoice = Invoice { format: 2, kind: Kind::Invoice, number: "2026-031".into(), date: "2026-09-30".into(), period_to: "2026-10-02".into(), currency: "EUR".into(), issuer: crate::invoice::Issuer { preset: "fr".into(), ..Default::default() }, client: client(), lines, totals, payments: vec![Payment { id: "p".into(), date: "2026-09-30".into(), amount: 120_000, means: "transfer".into(), ..Payment::default() }], ..Invoice::default() };
        let loaded = Loaded { settings: Settings::of(&micro(), None), invoices: vec![invoice], booked: Default::default(), told: Default::default(), declared: Default::default(), money: None };
        let _: Input = loaded.input();
        let tr = Translator::new("en");
        let found = items(&loaded, day("2026-11-05"), &tr);
        assert_eq!(found.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["money:books/declaration/2026-Q3", "money:books/des/2026-10"]);
        assert_eq!((found[0].opens, found[0].due), (day("2026-10-01"), day("2026-11-02")));
        assert_eq!(found[1].due, day("2026-11-13"));
        assert!(found[1].note.starts_with("2026-031 · Beispiel GmbH"), "{}", found[1].note);
        assert!(items(&loaded, day("2027-01-05"), &tr).iter().all(|i| i.id != "money:books/declaration/2026-Q3"), "two months past its day, it goes");
    }

    /// An invoice in another currency is listed in the DES, never added: the
    /// Porch's amount reads "at least", and its note says why before the
    /// invoices (the review of phase 4, P4-17).
    #[test]
    fn the_porch_s_des_says_what_it_does_not_count() {
        let reverse = |number: &str, currency: &str, price: i64| {
            let mut lines = vec![Line { quantity: 1000, unit: "C62".into(), price, base: 1, nature: Nature::Service, ..Line::of_time("Consulting", 0, 0, "AE", 0) }];
            let totals = crate::invoice::totals::compute(&mut lines, 0, &|_, _| (String::new(), String::new()));
            Invoice { format: 2, kind: Kind::Invoice, number: number.into(), date: "2026-10-30".into(), period_to: "2026-10-30".into(), currency: currency.into(), issuer: crate::invoice::Issuer { preset: "fr".into(), ..Default::default() }, client: client(), lines, totals, ..Invoice::default() }
        };
        let loaded = Loaded { settings: Settings::of(&micro(), None), invoices: vec![reverse("2026-031", "EUR", 120_000), reverse("2026-032", "USD", 50_000)], booked: Default::default(), told: Default::default(), declared: Default::default(), money: None };
        let tr = Translator::new("en");
        let found = items(&loaded, day("2026-11-05"), &tr);
        let des = found.iter().find(|i| i.id == "money:books/des/2026-10").expect("October's DES");
        let mut a = crate::i18n::args();
        a.set("amount", tr.money_in(crate::money::Money(120_000), "EUR"));
        assert_eq!(des.amount, tr.text("books-at-least-amount", Some(&a)), "the dollars are not in the total");
        let note: Vec<&str> = des.note.lines().collect();
        let mut f = crate::i18n::args();
        f.set("foreign", 1i64);
        assert_eq!(note.len(), 3, "{}", des.note);
        assert_eq!(note[0], tr.text("books-des-foreign-note", Some(&f)));
        assert!(note[2].starts_with("2026-032 · Beispiel GmbH"), "{}", des.note);
        assert_eq!(des.anchor, day("2026-10-01"), "Open: the declaration view at its month");
        // Said "Declared" (on any device): no longer on the Porch.
        let declared = Loaded { declared: std::collections::BTreeMap::from([("des:2026-10".to_string(), day("2026-11-04"))]), ..loaded };
        assert!(items(&declared, day("2026-11-05"), &tr).iter().all(|i| i.id != "money:books/des/2026-10"));
    }
}
