// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An account an extension brings (`brings = ["money"]`, docs/extensions.md,
//! "What it hands back: money"), taken in as lines of the person's bank
//! account card that the shared settings name for it (`[extensions.accounts]`):
//! the same path as an export taken in by hand (`movements::acts::take_in_from`),
//! each line matched with what the card holds by the bank's two-sources rule
//! (`bank::Bank::take`), so that a feed beside an export adds only what is
//! missing. Nothing here names a service: a bank's feed and a payment
//! service's API come in alike.
//!
//! - **It starts after the last export**: lines before the last day the
//!   card's exports taken in by hand cover are left out (the person's choice
//!   of 28 December 2026; older months are a choice of their own). That day's
//!   own lines are kept: an export made during the day lacks its later lines,
//!   and the two-sources rule pairs those it holds (review R-MONEY-5).
//! - **What is not final yet** (a card hold) becomes the card's hold, as an
//!   export's pending row does.
//! - **What the payer paid and the fee**, when the service says them, go into
//!   the store's `[[fee]]`, as an export's do.
//! - **A card payment's merchant category** stays beside its line (`mcc`).

use crate::bank::{FROM_EXPORT, FROM_FEED, Movement, RowFee, Statement};
use crate::budget::Ledger;
use crate::extensions::reply::MoneySet;
use crate::money::Money;
use jiff::civil::Date;
use std::path::Path;

/// What taking an account in did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoneyTaken {
    /// Its lines read (booked and pending), and those new on the card.
    pub read: usize,
    pub new: usize,
    /// Its booked lines left out: before the last day the card's exports cover.
    pub before: usize,
}

/// Why an account was not taken in, one word the window says in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotTaken {
    /// The card named for it is not among the bank accounts any more.
    Gone,
    /// Its currency is not the budgets' (euros): Sioul does not convert yet.
    Currency,
    /// The bank's file or the store refused.
    Written(String),
}

impl NotTaken {
    pub fn word(&self) -> &'static str {
        match self {
            NotTaken::Gone => "gone",
            NotTaken::Currency => "currency",
            NotTaken::Written(_) => "written",
        }
    }
}

/// The last day the card's exports taken in by hand cover: a feed's lines
/// start on that day, those the export holds paired with its own.
pub fn last_export(bank: &crate::bank::Bank, card: &crate::budget::BankAccount) -> Option<Date> {
    bank.movements.iter().filter(|m| card.owns(&m.account) && bank.mark_of(m).origin == FROM_EXPORT).map(|m| m.date).max()
}

/// A money set as a statement of the card `card`: its booked lines after
/// `after` (none: all of them), each labelled with who it is with and its
/// references, its pending lines as holds, its fees, its categories and its
/// balance. Amounts that do not read are left out (the reply's reader has
/// checked them already).
pub fn statement_of(set: &MoneySet, card: &str, after: Option<Date>) -> (Statement, usize) {
    let mut statement = Statement { account: card.to_string(), ..Statement::default() };
    let mut before = 0;
    for line in &set.lines {
        let Some(amount) = crate::bank::parse_amount(&line.amount) else { continue };
        // The last export's own day is kept: an export made at noon lacks that afternoon's lines.
        if !line.pending && after.is_some_and(|last| line.day < last) {
            before += 1;
            continue;
        }
        let mut label = match (line.who.is_empty(), line.label.is_empty()) {
            (false, false) if !line.label.contains(&line.who) => format!("{} · {}", line.who, line.label),
            (false, _) => line.who.clone(),
            _ => line.label.clone(),
        };
        // Each reference the label does not hold yet, once (a closure over `label` would borrow it).
        for reference in &line.refs {
            if !label.contains(reference.as_str()) {
                label.push(' ');
                label.push_str(reference);
            }
        }
        let movement = Movement { account: String::new(), date: line.day, amount, label, id: line.id.clone() };
        if line.pending {
            statement.pending.push(movement);
            continue;
        }
        statement.movements.push(movement);
        let gross = crate::bank::parse_amount(&line.gross);
        let fee = crate::bank::parse_amount(&line.fee);
        if gross.is_some() || fee.is_some() {
            statement.fees.push(RowFee::new(&line.id, gross, fee.unwrap_or(Money::ZERO)));
        }
        if !line.category.is_empty() {
            statement.categories.push((line.id.clone(), line.category.clone()));
        }
    }
    statement.balance = set.balance.as_ref().and_then(|(day, amount)| Some((*day, crate::bank::parse_amount(amount)?)));
    (statement, before)
}

/// The account `set` an extension brought, taken in as lines of the card
/// `card` (its id among the ledger's bank accounts), from the last day its
/// exports cover (`last_export`).
pub fn take(root: &Path, set: &MoneySet, card: &str, words: &crate::words::Words, today: Date, device: &str) -> Result<MoneyTaken, NotTaken> {
    let ledger = Ledger::load(root).map_err(NotTaken::Written)?;
    let Some(account) = ledger.bank_accounts.iter().find(|a| a.id == card) else { return Err(NotTaken::Gone) };
    if !set.currency.is_empty() && !set.currency.eq_ignore_ascii_case("EUR") {
        return Err(NotTaken::Currency);
    }
    let bank = crate::bank::Bank::load(root).map_err(NotTaken::Written)?;
    let (statement, before) = statement_of(set, &account.id, last_export(&bank, account));
    let taken = crate::movements::acts::take_in_from(root, &statement, FROM_FEED, words, today, device).map_err(NotTaken::Written)?;
    Ok(MoneyTaken { read: set.lines.len(), new: taken.new, before })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::Bank;
    use crate::extensions::reply::refresh_reply;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("sioul-extension-money-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn set(lines: serde_json::Value) -> MoneySet {
        let reply = serde_json::json!({ "money": [{ "id": "current", "name": "Current account", "currency": "EUR", "balance": { "day": "2026-12-28", "amount": "812.40" }, "until": "2027-06-26", "lines": lines }] });
        refresh_reply(&reply.to_string()).unwrap().money.remove(0)
    }

    /// An account brought by a feed beside the card's exports: it starts on
    /// the last export's day; a line the export already gave under its
    /// own id, a day apart, is the same line; a card hold is a hold; the fee
    /// and the category stay beside their line; the balance is the feed's.
    #[test]
    fn a_feed_starts_after_the_last_export_and_adds_only_what_is_missing() {
        let root = folder("feed");
        std::fs::write(root.join(crate::budget::LEDGER), "[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n[[bank_account]]\nid = 'main'\ntitle = 'Main'\nfills = ['home']\nexports = ['FR7600000000000000000000000']\n").unwrap();
        let words = crate::words::Words::builtin();
        let export = crate::bank::read(&words.bank, "Date;Libellé;Montant\n10/12/2026;CB BAKERY 10/12;-4,50\n11/12/2026;PRLV SEPA EDF;-52,00\n").unwrap();
        crate::movements::acts::take_in(&root, &Statement { account: "main".into(), ..export }, &words, day("2026-12-12"), "test").unwrap();
        let brought = set(serde_json::json!([
            { "id": "f-old", "day": "2026-12-09", "amount": "-20.00", "label": "OLD" },
            { "id": "f-edf", "day": "2026-12-12", "amount": "-52.00", "label": "EDF", "who": "EDF" },
            { "id": "f-shop", "day": "2026-12-14", "amount": "-23.98", "label": "CB SHOP", "who": "Shop Exemple", "category": "5411", "refs": ["CMD-2026-77"] },
            { "id": "f-client", "day": "2026-12-15", "amount": "96.80", "gross": "100.00", "fee": "-3.20", "label": "VIR CLIENT", "who": "Client Exemple" },
            { "id": "f-hold", "day": "2026-12-27", "amount": "-45.00", "label": "CB STATION", "state": "pending" }
        ]));
        assert_eq!(brought.until, Some(day("2027-06-26")));
        let taken = take(&root, &brought, "main", &words, day("2026-12-28"), "test").unwrap();
        assert_eq!(taken, MoneyTaken { read: 5, new: 2, before: 1 }, "the line of the 9th is before the last export, EDF's the export's own, the hold a hold");
        let bank = Bank::load(&root).unwrap();
        let line = |id: &str| bank.movements.iter().find(|m| m.id == id).cloned();
        assert!(line("f-old").is_none() && line("f-hold").is_none() && line("f-edf").is_none());
        let shop = line("f-shop").unwrap();
        assert_eq!((shop.account.as_str(), shop.amount, shop.label.as_str()), ("main", Money(-2398), "Shop Exemple · CB SHOP CMD-2026-77"));
        assert_eq!((bank.mark_of(&shop).origin.as_str(), bank.mark_of(&shop).category.as_str()), ("feed", "5411"));
        let edf = bank.movements.iter().find(|m| m.label == "PRLV SEPA EDF").unwrap();
        assert_eq!(bank.mark_of(edf).aliases, vec!["f-edf".to_string()]);
        assert_eq!(bank.accounts.iter().find(|a| a.id == "main").and_then(|a| a.balance), Some((day("2026-12-28"), Money(81240))));
        let store = crate::movements::Store::load(&root).unwrap();
        assert_eq!(store.holds.iter().map(|h| (h.account.as_str(), h.id.as_str())).collect::<Vec<_>>(), vec![("main", "f-hold")]);
        assert_eq!(store.fees.iter().map(|f| (f.source.as_str(), f.gross)).collect::<Vec<_>>(), vec![("bank:main/f-client", Some(Money(10000)))]);
        // The next fetch gives the same lines: nothing new.
        assert_eq!(take(&root, &brought, "main", &words, day("2026-12-28"), "test").unwrap().new, 0);
        // A card taken out, or an account in dollars: nothing taken in, said by one word.
        assert_eq!(take(&root, &brought, "gone", &words, day("2026-12-28"), "test").unwrap_err().word(), "gone");
        let dollars = MoneySet { currency: "USD".into(), ..brought };
        assert_eq!(take(&root, &dollars, "main", &words, day("2026-12-28"), "test").unwrap_err().word(), "currency");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The last export's own day (review R-MONEY-5): an export downloaded at
    /// noon lacks that afternoon's lines, so the feed's lines of that day are
    /// kept, the one the export holds paired with it and never a second line,
    /// the one it lacks new; the day before stays left out.
    #[test]
    fn a_feed_keeps_the_lines_of_the_last_export_s_own_day() {
        let root = folder("same-day");
        std::fs::write(root.join(crate::budget::LEDGER), "[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n[[bank_account]]\nid = 'main'\ntitle = 'Main'\nfills = ['home']\nexports = ['FR7600000000000000000000000']\n").unwrap();
        let words = crate::words::Words::builtin();
        let export = crate::bank::read(&words.bank, "Date;Libellé;Montant\n10/12/2026;CB BAKERY 10/12;-4,50\n11/12/2026;PRLV SEPA EDF;-52,00\n").unwrap();
        crate::movements::acts::take_in(&root, &Statement { account: "main".into(), ..export }, &words, day("2026-12-11"), "test").unwrap();
        let bank = Bank::load(&root).unwrap();
        let card = crate::budget::Ledger::load(&root).unwrap().bank_accounts.into_iter().find(|a| a.id == "main").unwrap();
        assert_eq!(last_export(&bank, &card), Some(day("2026-12-11")));
        let brought = set(serde_json::json!([
            { "id": "f-bakery", "day": "2026-12-10", "amount": "-4.50", "label": "CB BAKERY" },
            { "id": "f-edf", "day": "2026-12-11", "amount": "-52.00", "label": "EDF", "who": "EDF" },
            { "id": "f-cafe", "day": "2026-12-11", "amount": "-7.20", "label": "CB CAFE 11/12" }
        ]));
        let taken = take(&root, &brought, "main", &words, day("2026-12-12"), "test").unwrap();
        assert_eq!(taken, MoneyTaken { read: 3, new: 1, before: 1 }, "the 10th left out, EDF the export's own, the afternoon's café new");
        let bank = Bank::load(&root).unwrap();
        let cafe = bank.movements.iter().find(|m| m.id == "f-cafe").expect("the line the export lacked");
        assert_eq!((cafe.date, cafe.amount), (day("2026-12-11"), Money(-720)));
        assert!(bank.movements.iter().all(|m| m.id != "f-edf" && m.id != "f-bakery"));
        assert_eq!(bank.movements.iter().filter(|m| m.amount == Money(-5200)).count(), 1, "EDF once");
        let _ = std::fs::remove_dir_all(&root);
    }
}
