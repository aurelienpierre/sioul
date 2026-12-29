// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Bank accounts and budgets (docs/accounting.md, "Bank accounts"). Where
//! money is (a current account, PayPal, Stripe) and what it is for (the
//! budgets) are two things: each movement an account's exports bring goes to
//! a budget, in parts between budgets, with a reserve, or to none (money moved
//! between your own accounts). By your hand for that movement; else the same
//! payment as a line the budgets hold already (from mail), counted there once;
//! else money moved to or from PayPal or Stripe, when their own exports cover
//! the day; else the first rule that names it (or, without words, every
//! movement its way); else the recurring payment it stands for; else the
//! account's first budget. A card payment of daily life
//! is spent from its budget's estimate (food, clothes), never added on top of
//! it. Reserves top the accounts up, in your order, each with its own delay.

use crate::bank::{self, Bank, Movement};
use crate::budget::{BankAccount, Direction, Ledger, Line, Period};
use crate::money::Money;
use jiff::ToSpan;
use jiff::civil::Date;
use std::collections::BTreeMap;

/// A movement's share in one budget, and the preset it stands for or is spent from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub budget: String,
    pub amount: Money,
    pub preset: Option<String>,
}

/// Where a movement goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Into budgets, each its share.
    Budgets(Vec<Share>),
    /// Money moved with a savings account, through a budget.
    Reserve { reserve: String, budget: String },
    /// Moved between your own accounts: in no budget.
    Transfer(String),
    /// The same payment as this line of the budget file (from mail, by hand): counted there.
    Known(usize),
    /// In none: the account fills no budget, or you said so.
    Nowhere,
}

/// Why it went there, for the window to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Why {
    Hand,
    Mail,
    Rule,
    Between,
    Preset,
    First,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct Placed {
    /// The bank account's id.
    pub account: String,
    pub movement: Movement,
    pub place: Place,
    pub why: Why,
    /// The day of the recurring payment's occurrence it stands for, when it
    /// was found by its words or amount around that day (step 5).
    pub occurrence: Option<Date>,
}

/// The bank account a movement kept under `name` belongs to.
pub fn account_of<'a>(ledger: &'a Ledger, name: &str) -> Option<&'a BankAccount> {
    ledger.bank_accounts.iter().find(|a| a.owns(name))
}

/// A preset's name for lines: its id, else its place in the file (`#3`).
fn key(ledger: &Ledger, index: usize) -> String {
    ledger.presets[index].id.clone().unwrap_or_else(|| format!("#{index}"))
}

fn folded(text: &str) -> String {
    crate::text::fold(text).into_iter().collect()
}


/// Whether money in `m`, naming the processor of `other` outside the days
/// its exports cover, is that processor's payout: the lines its messages made
/// (`told`, by account, not used yet), within the ten days up to `m`, oldest
/// first, whose grosses carry `m`'s net with fees inside the processor's
/// bounds (`matching::carried_prefix`, as a payout carries proposed
/// messages). Those lines are then used: a second payout never takes them.
fn paid_out(told: &mut BTreeMap<&str, Vec<(Date, Money, bool)>>, other: &BankAccount, m: &Movement, processors: &crate::processors::Processors) -> bool {
    let Some(processor) = processors.by_id(other.kind()) else { return false };
    let Some(lines) = told.get_mut(other.id.as_str()) else { return false };
    let since = m.date.checked_sub(10.days()).unwrap_or(m.date);
    let open: Vec<usize> = (0..lines.len()).filter(|&i| !lines[i].2 && lines[i].0 <= m.date && lines[i].0 >= since).collect();
    // From the oldest open line, else from a later one: a payment kept on the service's balance
    // does not stop the next payout from being found.
    for start in 0..open.len() {
        let grosses: Vec<Money> = open[start..].iter().map(|&i| lines[i].1).collect();
        if let Some(k) = crate::matching::carried_prefix(m.amount, &grosses, &|gross, n| processor.bounds.of(gross, n)) {
            for &i in &open[start..start + k] {
                lines[i].2 = true;
            }
            return true;
        }
    }
    false
}

/// What a bank movement could be the same payment as, for `place_with`'s
/// test of "not the same": a line of the budget file (its place), or a
/// preset's occurrence (the preset's place and its day).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    Line(usize),
    Preset(usize, Date),
}

/// Every movement of the declared bank accounts, placed (see the module's
/// notes), oldest first. Movements of no declared account are left out: they
/// only feed the money watch.
/// `looked`: the words of labels that name nothing, and what PayPal and
/// Stripe write for money moved to or from a bank (`words::AccountWords`).
pub fn place(ledger: &Ledger, bank: &Bank, looked: &crate::words::Words) -> Vec<Placed> {
    place_with(ledger, bank, looked, &|_, _, _| false, &|_, _| false)
}

/// The same, never taking a movement for the same payment as what `apart`
/// says it is not (an account's id, the movement's id, the line or the
/// occurrence): the person's "Not the same" (`movements::Apart`). A line the
/// person left out (`left_out`, by the account's id and the movement's id:
/// `movements::Store::gone`) carries no payout: what a processor's messages
/// told counts only by the lines kept (review R103e-7).
pub fn place_with(ledger: &Ledger, bank: &Bank, looked: &crate::words::Words, apart: &dyn Fn(&str, &str, Other) -> bool, left_out: &dyn Fn(&str, &str) -> bool) -> Vec<Placed> {
    let mut movements: Vec<(&BankAccount, &Movement)> = bank.movements.iter().filter_map(|m| account_of(ledger, &m.account).map(|a| (a, m))).collect();
    movements.sort_by(|a, b| (a.1.date, &a.1.id).cmp(&(b.1.date, &b.1.id)));
    // A movement read under two names of one account (an export first read
    // without its number, later with it) is one: counted once.
    let mut seen: std::collections::BTreeSet<(&str, &str)> = std::collections::BTreeSet::new();
    movements.retain(|(account, m)| m.id.is_empty() || seen.insert((account.id.as_str(), m.id.as_str())));
    // What each account's exports cover: a movement elsewhere names it only
    // inside. A processor's message tells of its one payment, never of the
    // days around it (`Bank::covers`).
    let mut covered: BTreeMap<&str, (Date, Date)> = BTreeMap::new();
    for (account, m) in movements.iter().filter(|(_, m)| bank.covers(m)) {
        let span = covered.entry(account.id.as_str()).or_insert((m.date, m.date));
        span.0 = span.0.min(m.date);
        span.1 = span.1.max(m.date);
    }
    // What a processor's messages told of, by its account (rule F.11's lines: money in, its one
    // payment each, oldest first): a bank's credit naming the processor outside its exports' days
    // is its payout when they carry it (step 3; review of the money R-MONEY-1). Each used once.
    let mut told: BTreeMap<&str, Vec<(Date, Money, bool)>> = BTreeMap::new();
    for (account, m) in movements.iter().filter(|(account, m)| !bank.covers(m) && !m.amount.is_negative() && !left_out(&account.id, &m.id)) {
        told.entry(account.id.as_str()).or_default().push((m.date, m.amount, false));
    }
    let mut known_taken = vec![false; ledger.lines.len()];
    let mut preset_taken: std::collections::HashSet<(usize, Date)> = std::collections::HashSet::new();
    // Each preset's words, made once: a year of exports compares every line with every preset.
    let preset_words: Vec<Vec<String>> = ledger.presets.iter().map(|p| bank::words(&looked.bank.filler, &p.label)).collect();
    let mut out = Vec::new();
    for (account, m) in movements {
        let first = account.fills.first().cloned();
        let whole = |budget: String, preset: Option<String>| Place::Budgets(vec![Share { budget, amount: m.amount, preset }]);
        let label = folded(&m.label);
        // 1. Your hand.
        if let Some(a) = ledger.assignments.iter().find(|a| account.owns(&a.account) && a.movement == m.id) {
            let place = if a.none {
                Place::Nowhere
            } else if a.parts.is_empty() {
                a.budget.clone().or(first.clone()).map_or(Place::Nowhere, |b| whole(b, None))
            } else {
                let mut shares: Vec<Share> = a.parts.iter().map(|p| Share { budget: p.budget.clone(), amount: p.amount, preset: None }).collect();
                let rest = m.amount - shares.iter().map(|s| s.amount).sum::<Money>();
                if rest != Money::ZERO
                    && let Some(budget) = a.budget.clone().or(first.clone())
                {
                    shares.push(Share { budget, amount: rest, preset: None });
                }
                Place::Budgets(shares)
            };
            out.push(Placed { account: account.id.clone(), movement: m.clone(), place, why: Why::Hand, occurrence: None });
            continue;
        }
        // 2. A line the budgets hold already: read from mail on the day, the bank a few days after.
        let from = m.date.checked_sub(7.days()).unwrap_or(m.date);
        let to = m.date.checked_add(3.days()).unwrap_or(m.date);
        let known = ledger.lines.iter().enumerate().position(|(i, l)| {
            !known_taken[i] && !l.planned && l.reserve.is_none() && l.amount == m.amount && l.date >= from && l.date <= to && (account.fills.is_empty() || account.fills.contains(&l.budget)) && !apart(&account.id, &m.id, Other::Line(i))
        });
        if let Some(i) = known {
            known_taken[i] = true;
            out.push(Placed { account: account.id.clone(), movement: m.clone(), place: Place::Known(i), why: Why::Mail, occurrence: None });
            continue;
        }
        // 3. Money moved with PayPal, Stripe or another processor's account
        // (presets/processors.json), when their own exports cover the day:
        // both sides read, it counts in no budget, whatever a rule says of it.
        let processors = crate::processors::known();
        let names = |other: &BankAccount| match other.kind() {
            "paypal" => label.contains("paypal"),
            "stripe" => label.contains("stripe"),
            kind if processors.by_id(kind).is_some_and(|p| p.named_in(&m.label)) => true,
            _ => (matches!(account.kind(), "paypal" | "stripe") || (account.kind() != "bank" && processors.by_id(account.kind()).is_some())) && looked.accounts.between.iter().map(|w| crate::words::folded(w)).any(|w| !w.is_empty() && label.contains(&w)),
        };
        let partner = ledger.bank_accounts.iter().filter(|other| other.id != account.id).find(|other| {
            names(*other) && covered.get(other.id.as_str()).is_some_and(|(a, b)| m.date >= a.checked_sub(10.days()).unwrap_or(*a) && m.date <= b.checked_add(10.days()).unwrap_or(*b))
        });
        if let Some(other) = partner {
            out.push(Placed { account: account.id.clone(), movement: m.clone(), place: Place::Transfer(other.id.clone()), why: Why::Between, occurrence: None });
            continue;
        }
        // Outside them, money in naming the processor is its payout when the lines its messages
        // made carry it (`paid_out`): the same money is never counted twice, once from the
        // message and once at the bank. Never a transfer on the name alone (R-MONEY-1).
        let payout = if m.amount.is_negative() { None } else { ledger.bank_accounts.iter().filter(|other| other.id != account.id && names(*other)).find(|other| paid_out(&mut told, *other, m, processors)) };
        if let Some(other) = payout {
            out.push(Placed { account: account.id.clone(), movement: m.clone(), place: Place::Transfer(other.id.clone()), why: Why::Between, occurrence: None });
            continue;
        }
        // 4. The first rule that names it; a rule without words takes every movement its way.
        let rule = ledger.splits.iter().find(|s| {
            (s.account.is_empty() || account.owns(&s.account))
                && s.direction.is_none_or(|d| (d == Direction::Credit) == !m.amount.is_negative())
                && ((s.words.iter().all(|w| w.trim().is_empty()) && s.direction.is_some()) || s.words.iter().any(|w| !w.trim().is_empty() && label.contains(&folded(w.trim()))))
        });
        if let Some(rule) = rule {
            let preset = rule.preset.as_deref().and_then(|id| ledger.presets.iter().position(|p| p.id.as_deref() == Some(id)));
            let place = if let Some(other) = &rule.transfer {
                Place::Transfer(other.clone())
            } else if let Some(reserve) = &rule.reserve {
                rule.budget.clone().or(first.clone()).map_or(Place::Nowhere, |budget| Place::Reserve { reserve: reserve.clone(), budget })
            } else {
                let budget = rule.budget.clone().or_else(|| preset.map(|i| ledger.presets[i].budget.clone())).or(first.clone());
                budget.map_or(Place::Nowhere, |b| whole(b, preset.map(|i| key(ledger, i))))
            };
            out.push(Placed { account: account.id.clone(), movement: m.clone(), place, why: Why::Rule, occurrence: None });
            continue;
        }
        // 5. The recurring payment it stands for, in a budget it fills.
        let theirs = bank::words(&looked.bank.filler, &m.label);
        let preset = ledger.presets.iter().enumerate().filter(|(_, p)| !p.estimate && (account.fills.is_empty() || account.fills.contains(&p.budget))).find_map(|(i, p)| {
            let around = (m.date.checked_sub(10.days()).ok()?, m.date.checked_add(5.days()).ok()?);
            p.occurrences(around.0, around.1).into_iter().find(|d| !apart(&account.id, &m.id, Other::Preset(i, *d)) && !preset_taken.contains(&(i, *d)) && bank::matches_words(&theirs, m, &preset_words[i], p.amount, *d)).map(|d| (i, d))
        });
        if let Some((i, date)) = preset {
            preset_taken.insert((i, date));
            out.push(Placed { account: account.id.clone(), movement: m.clone(), place: whole(ledger.presets[i].budget.clone(), Some(key(ledger, i))), why: Why::Preset, occurrence: Some(date) });
            continue;
        }
        // 6. The account's first budget.
        let (place, why) = match first {
            Some(budget) => (whole(budget, None), Why::First),
            None => (Place::Nowhere, Why::Unknown),
        };
        out.push(Placed { account: account.id.clone(), movement: m.clone(), place, why, occurrence: None });
    }
    spend_from_estimates(ledger, &mut out);
    out
}

/// Payments out that stand for nothing are spent from their budget's
/// estimates (food, clothes), the one with the most left in its period first;
/// past them, they count on top.
fn spend_from_estimates(ledger: &Ledger, placed: &mut [Placed]) {
    // What each estimate's envelope holds per period, less what lines of the file spend from it.
    let mut left: BTreeMap<(usize, Date), i64> = BTreeMap::new();
    let room = |left: &mut BTreeMap<(usize, Date), i64>, i: usize, date: Date| -> Option<(Date, i64)> {
        let p = &ledger.presets[i];
        let (start, end) = p.every.bounds(date);
        if p.occurrences(start, end).is_empty() {
            return None;
        }
        let entry = left.entry((i, start)).or_insert_with(|| {
            let spent: i64 = ledger.lines.iter().filter(|l| l.preset.is_some() && l.preset == p.id && l.date >= start && l.date <= end).map(|l| l.amount.cents()).sum();
            (-p.amount.cents() + spent).max(0)
        });
        Some((start, *entry))
    };
    for item in placed.iter_mut() {
        let Place::Budgets(shares) = &mut item.place else { continue };
        for share in shares.iter_mut().filter(|s| s.preset.is_none() && s.amount.is_negative()) {
            let date = item.movement.date;
            let best = (0..ledger.presets.len())
                .filter(|&i| ledger.presets[i].estimate && ledger.presets[i].budget == share.budget && ledger.presets[i].amount.is_negative())
                .filter_map(|i| room(&mut left, i, date).map(|(start, cents)| (i, start, cents)))
                .filter(|(_, _, cents)| *cents > 0)
                .max_by_key(|(_, _, cents)| *cents);
            if let Some((i, start, _)) = best {
                share.preset = Some(key(ledger, i));
                if let Some(cents) = left.get_mut(&(i, start)) {
                    *cents -= share.amount.cents().abs();
                }
            }
        }
    }
}

impl Ledger {
    /// The ledger with its bank accounts' movements as lines, done on their
    /// day, for the budgets to count (`budget::Ledger::status`): the presets
    /// each stands for are named (`#3` for one without an id). Kept in memory
    /// only; the budget file is not written.
    pub fn with_bank(&self, bank: &Bank, looked: &crate::words::Words) -> Ledger {
        let mut out = self.clone();
        if self.bank_accounts.is_empty() {
            return out;
        }
        for (i, preset) in out.presets.iter_mut().enumerate() {
            if preset.id.is_none() {
                preset.id = Some(format!("#{i}"));
            }
        }
        for item in place(self, bank, looked) {
            let link = format!("bank:{}/{}", item.account, item.movement.id);
            let line = |budget: String, amount: Money, preset: Option<String>, reserve: Option<String>| Line {
                id: String::new(),
                budget,
                date: item.movement.date,
                amount,
                label: item.movement.label.clone(),
                planned: false,
                reserve,
                links: vec![link.clone()],
                preset,
                ..Line::default()
            };
            match item.place {
                Place::Budgets(shares) => out.lines.extend(shares.into_iter().map(|s| line(s.budget, s.amount, s.preset, None))),
                Place::Reserve { reserve, budget } => out.lines.push(line(budget, item.movement.amount, None, Some(reserve))),
                Place::Transfer(_) | Place::Known(_) | Place::Nowhere => {}
            }
        }
        out
    }
}

/// A bank account's balance known, and its day: the newest of its exports',
/// whatever name each gave it (`BankAccount::exports`: its number, its IBAN,
/// none). Each name is the same account, so their balances are one balance
/// at different days, never added: an export first read without a number,
/// later with one, counted the same money twice (review of 5 October 2026).
/// Two real accounts are two cards.
pub fn balance_of(bank: &Bank, account: &BankAccount) -> Option<(Date, Money)> {
    bank.accounts.iter().filter(|a| account.owns(&a.id)).filter_map(|a| a.balance).max_by_key(|(day, _)| *day)
}

/// What an export's account is called wherever it is said outside its card
/// in the window (to an agent, in a notice): the card that owns it, by the
/// name you gave it; else the bank its export named and the last four
/// characters of its number ("Example Bank …0042"), or "Account …0042"; the
/// bank's name alone, or "Your account", when the export gave no number.
/// Never the export file's name, which Sioul 0.1.0 kept as the account's
/// title ("Download", or the whole number when a bank names its files so),
/// and never a whole number (`bank::masked_name`), whatever a card is called.
pub fn export_name(ledger: &Ledger, account: &bank::Account, tr: &crate::i18n::Translator) -> String {
    if let Some(card) = account_of(ledger, &account.id).filter(|c| !c.title.trim().is_empty()) {
        return bank::masked_name(card.title.trim());
    }
    let kept: Vec<char> = account.id.chars().filter(|c| c.is_alphanumeric()).collect();
    let numbered = kept.len() >= 4 && kept.iter().any(char::is_ascii_digit);
    let named = account.bank.trim();
    match (numbered, named.is_empty()) {
        (true, false) => format!("{} …{}", bank::masked_name(named), kept[kept.len() - 4..].iter().collect::<String>()),
        (true, true) => {
            let mut args = crate::i18n::args();
            args.set("last", kept[kept.len() - 4..].iter().collect::<String>());
            tr.text("bank-account-ending", Some(&args))
        }
        (false, false) => bank::masked_name(named),
        // "account", the name Sioul gives an export that names none; or a word of the export's own.
        (false, true) if account.id.is_empty() || account.id == "account" => tr.text("ahead-your-account", None),
        (false, true) => bank::masked_name(&account.id),
    }
}

/// Whether a card's names cannot all be one account: two of them with
/// balances on the same day that differ. One card then covers two real
/// accounts: the newest balance alone is shown (`balance_of`), and movements
/// the banks gave equal ids are read as one (review of 10 October 2026, R11).
/// Said calmly on the card, for you to give each account a card of its own.
pub fn two_accounts_in_one(bank: &Bank, account: &BankAccount) -> bool {
    let balances: Vec<(Date, Money)> = bank.accounts.iter().filter(|a| account.owns(&a.id)).filter_map(|a| a.balance).collect();
    balances.iter().enumerate().any(|(at, (day, money))| balances[at + 1..].iter().any(|(other_day, other)| other_day == day && other != money))
}

/// A bank account's movements under every name its exports gave it, each
/// once: the same movement read under two names (the bank's own id) is one.
pub fn movements_of<'a>(bank: &'a Bank, account: &BankAccount) -> Vec<&'a Movement> {
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    bank.movements.iter().filter(|m| account.owns(&m.account)).filter(|m| m.id.is_empty() || seen.insert(m.id.as_str())).collect()
}

/// The budgets whose payments a bank account carries forward: those it is the
/// first account to fill (a budget filled by two counts on the first).
pub fn carried_by<'a>(ledger: &'a Ledger, account: &BankAccount) -> Vec<String> {
    account.fills.iter().filter(|b| ledger.bank_accounts.iter().find(|a| a.fills.contains(b)).is_some_and(|a| a.id == account.id)).cloned().collect()
}

/// The period a movement's month is in, for the window: "October 2026" groups.
pub fn month_of(date: Date) -> Date {
    Period::Month.bounds(date).0
}

impl Ledger {
    /// The budget file at the root of a notes folder, each money movement
    /// counted once (`movements::counted`): its bank accounts' lines, the
    /// matching's pairs, your placements. What every budget page, reminder
    /// and date counts.
    pub fn load_with_bank(root: &std::path::Path, looked: &crate::words::Words) -> Result<Ledger, String> {
        // A file that cannot be read says so; else the books, read again only when a file changed (`movements::books`).
        Ledger::load(root)?;
        Ok(crate::movements::books(root, looked, crate::zone::now().date()).counted.clone())
    }
}

// ---- Written into the budget file, its comments and other fields kept.

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

/// The budget file, empty when there is none yet; one that cannot be read
/// is an error, never an empty file written over it.
fn open(path: &std::path::Path) -> Result<DocumentMut, String> {
    let text = match crate::files::read_list(path) {
        Ok(Some(text)) => text,
        Ok(None) => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    text.parse().map_err(|e: toml_edit::TomlError| format!("{}: {e}", path.display()))
}

fn write(path: &std::path::Path, doc: &DocumentMut) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    let temporary = path.with_extension("toml.new");
    crate::files::write_whole(path, &temporary, doc.to_string()).map_err(fail)
}

fn tables<'a>(doc: &'a mut DocumentMut, name: &str) -> Result<&'a mut ArrayOfTables, String> {
    doc.entry(name).or_insert(Item::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| format!("`{name}` is not a list of tables"))
}

fn words_array(list: &[String]) -> Array {
    list.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect()
}

fn money_value(m: f64) -> Item {
    value((m * 100.0).round() / 100.0)
}

fn date_value(d: Date) -> Item {
    value(toml_edit::Datetime { date: Some(toml_edit::Date { year: d.year() as u16, month: d.month() as u8, day: d.day() as u8 }), time: None, offset: None })
}

/// A bank account as the window gives it.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct BankAccountEdit {
    pub title: String,
    #[serde(default)]
    pub kind: String,
    /// The budgets it fills, the one taking what nothing else places first.
    #[serde(default)]
    pub fills: Vec<String>,
    #[serde(default)]
    pub floor: f64,
    /// The reserves that top it up, the first first.
    #[serde(default)]
    pub topped_up_by: Vec<String>,
    /// What its exports call it besides its id (an account number, an
    /// IBAN), whole; None leaves the file's as it is (the window's card
    /// sends none: an import adds them, `add_export_name`).
    #[serde(default)]
    pub exports: Option<Vec<String>>,
    /// Projects, notes, tasks it belongs with, whole; None leaves the file's as it is.
    #[serde(default)]
    pub links: Option<Vec<String>>,
}

/// A list of words written under `key`, or taken out when it holds none.
fn set_words(table: &mut Table, key: &str, list: &[String]) {
    let words = words_array(list);
    if words.is_empty() {
        table.remove(key);
    } else {
        table[key] = value(words);
    }
}

/// Makes a bank account (`id` empty) or changes one; returns its id.
pub fn save_bank_account(path: &std::path::Path, id: &str, edit: &BankAccountEdit) -> Result<String, String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let title = edit.title.trim();
        if title.is_empty() {
            return Err(format!("{}: a bank account needs a name", path.display()));
        }
        let mut doc = open(path)?;
        let accounts = tables(&mut doc, "bank_account")?;
        let taken: Vec<String> = accounts.iter().filter_map(|t| t.get("id").and_then(Item::as_str).map(str::to_string)).collect();
        let id = if id.is_empty() { crate::projects::new_id(title, &taken) } else { id.to_string() };
        if !taken.contains(&id) {
            let mut table = Table::new();
            table["id"] = value(id.as_str());
            accounts.push(table);
        }
        let table = accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id.as_str())).ok_or_else(|| format!("no bank account {id}"))?;
        table["title"] = value(title);
        match edit.kind.as_str() {
            "paypal" | "stripe" | "other" => table["kind"] = value(edit.kind.as_str()),
            // A processor or a platform Sioul knows (presets/processors.json): Wise, Revolut, SumUp…
            kind if crate::processors::known().by_id(kind).is_some() => table["kind"] = value(kind),
            _ => {
                table.remove("kind");
            }
        }
        table["fills"] = value(words_array(&edit.fills));
        if edit.floor > 0.0 {
            table["floor"] = money_value(edit.floor);
        } else {
            table.remove("floor");
        }
        table["topped_up_by"] = value(words_array(&edit.topped_up_by));
        if let Some(exports) = &edit.exports {
            set_words(table, "exports", exports);
        }
        if let Some(links) = &edit.links {
            set_words(table, "links", links);
        }
        write(path, &doc)?;
        Ok(id)
    })
}

/// Takes a bank account out; its movements stay in `sioul-bank.toml`, its rules and choices here.
pub fn remove_bank_account(path: &std::path::Path, id: &str) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = open(path)?;
        let accounts = tables(&mut doc, "bank_account")?;
        let before = accounts.len();
        accounts.retain(|t| t.get("id").and_then(Item::as_str) != Some(id));
        if accounts.len() == before {
            return Err(format!("no bank account {id}"));
        }
        write(path, &doc)
    })
}

/// Another name the exports give a bank account (an account number), kept so
/// that its movements read under it are its own.
pub fn add_export_name(path: &std::path::Path, id: &str, name: &str) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = open(path)?;
        let accounts = tables(&mut doc, "bank_account")?;
        let table = accounts.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id)).ok_or_else(|| format!("no bank account {id}"))?;
        let mut names: Vec<String> = table.get("exports").and_then(Item::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        if names.iter().any(|n| n == name) || name == id {
            return Ok(());
        }
        names.push(name.to_string());
        table["exports"] = value(words_array(&names));
        write(path, &doc)
    })
}

/// Where one movement goes, by your hand: `budget:<id>`, `none` (in no budget),
/// or `""` (as the rules say again).
pub fn set_assignment(path: &std::path::Path, account: &str, movement: &str, choice: &str) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = open(path)?;
        let all = tables(&mut doc, "assign")?;
        all.retain(|t| !(t.get("account").and_then(Item::as_str) == Some(account) && t.get("movement").and_then(Item::as_str) == Some(movement)));
        if !choice.is_empty() {
            let mut table = Table::new();
            table["account"] = value(account);
            table["movement"] = value(movement);
            match choice.strip_prefix("budget:") {
                Some(budget) => table["budget"] = value(budget),
                None if choice == "none" => table["none"] = value(true),
                None => return Err(format!("{choice}: a budget or none")),
            }
            all.push(table);
        }
        write(path, &doc)
    })
}

/// One movement split by your hand between budgets: each its share, signed as
/// the movement (`[[assign]]`'s `parts`, which every version reads), in place
/// of any choice made for it before.
pub fn set_parts(path: &std::path::Path, account: &str, movement: &str, parts: &[(String, Money)]) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        if parts.iter().any(|(budget, _)| budget.trim().is_empty()) || parts.len() < 2 {
            return Err(format!("{}: parts need two budgets at least", path.display()));
        }
        let mut doc = open(path)?;
        let all = tables(&mut doc, "assign")?;
        all.retain(|t| !(t.get("account").and_then(Item::as_str) == Some(account) && t.get("movement").and_then(Item::as_str) == Some(movement)));
        let mut table = Table::new();
        table["account"] = value(account);
        table["movement"] = value(movement);
        let mut list = Array::new();
        for (budget, amount) in parts {
            let mut part = toml_edit::InlineTable::new();
            part.insert("budget", budget.trim().into());
            part.insert("amount", (amount.cents() as f64 / 100.0).into());
            list.push(part);
        }
        table["parts"] = value(list);
        all.push(table);
        write(path, &doc)
    })
}

/// A rule as the window gives it: words, which way, and where to: `budget:<id>`,
/// `reserve:<id>`, `transfer:<bank account>`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct SplitEdit {
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub words: Vec<String>,
    /// "credit", "debit", or either.
    #[serde(default)]
    pub direction: String,
    pub to: String,
}

/// A rule as the window showed it: its id (empty for one an older Sioul
/// made), its place then, and what it held then.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct SplitShown {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub place: usize,
    #[serde(default)]
    pub words: Vec<String>,
    /// "credit", "debit", "".
    #[serde(default)]
    pub direction: String,
    /// `budget:<id>`, `reserve:<id>`, `transfer:<id>`, `preset:<id>`.
    #[serde(default)]
    pub to: String,
}

/// Where the rule the window showed is among the rules now: by its id; one
/// without (an older Sioul's) at its place, only while it still holds what
/// was shown (another device's change may have moved the rules since).
fn split_at(all: &toml_edit::ArrayOfTables, shown: &SplitShown) -> Option<usize> {
    let text = |t: &Table, key: &str| t.get(key).and_then(toml_edit::Item::as_str).unwrap_or_default().to_string();
    if !shown.id.is_empty() {
        return all.iter().position(|t| text(t, "id") == shown.id);
    }
    let table = all.get(shown.place)?;
    let words: Vec<String> = table.get("words").and_then(toml_edit::Item::as_array).map(|a| a.iter().filter_map(|w| w.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let to = ["budget", "reserve", "transfer", "preset"].iter().find_map(|key| table.get(key).and_then(toml_edit::Item::as_str).map(|v| format!("{key}:{v}"))).unwrap_or_default();
    let holds = text(table, "id").is_empty() && words == shown.words && text(table, "direction") == shown.direction && to == shown.to;
    holds.then_some(shown.place)
}

/// Makes a rule (`shown` None, at the end) or changes the one the window
/// showed (`split_at`): read, changed and written under the file's lock.
pub fn save_split(path: &std::path::Path, shown: Option<&SplitShown>, edit: &SplitEdit) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let words: Vec<String> = edit.words.iter().map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect();
        // Without words, a rule takes every movement one way: it needs that way.
        if words.is_empty() && !matches!(edit.direction.as_str(), "credit" | "debit") {
            return Err(format!("{}: a rule needs a word, or a way (in or out)", path.display()));
        }
        let mut table = Table::new();
        if !edit.account.is_empty() {
            table["account"] = value(edit.account.as_str());
        }
        table["words"] = value(words_array(&words));
        if matches!(edit.direction.as_str(), "credit" | "debit") {
            table["direction"] = value(edit.direction.as_str());
        }
        let (key, target) = edit.to.split_once(':').ok_or_else(|| format!("{}: where to?", edit.to))?;
        match key {
            "budget" | "reserve" | "transfer" | "preset" => table[key] = value(target),
            _ => return Err(format!("{}: where to?", edit.to)),
        }
        let mut doc = open(path)?;
        let all = tables(&mut doc, "split")?;
        let place = match shown {
            Some(shown) => Some(split_at(all, shown).ok_or("no such rule")?),
            None => None,
        };
        // Its id (`ids`), by which your devices merge it: kept when the rule is
        // changed, given when it is made (or changed, made by an older Sioul).
        let id = place.and_then(|at| all.get(at)).and_then(|old| old.get("id").and_then(toml_edit::Item::as_str).map(str::to_string)).unwrap_or_else(crate::ids::new);
        let mut table = table;
        table.insert("id", value(id));
        match place {
            Some(at) if at < all.len() => *all.get_mut(at).ok_or("no such rule")? = table,
            Some(_) => return Err("no such rule".into()),
            None => all.push(table),
        }
        write(path, &doc)
    })
}

/// Takes out the rule the window showed (`split_at`), under the file's lock.
pub fn remove_split(path: &std::path::Path, shown: &SplitShown) -> Result<(), String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let mut doc = open(path)?;
        let all = tables(&mut doc, "split")?;
        let place = split_at(all, shown).ok_or("no such rule")?;
        all.remove(place);
        write(path, &doc)
    })
}

/// A reserve as the window gives it.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ReserveEdit {
    pub title: String,
    pub balance: f64,
    /// "2026-10-01"; today when empty.
    #[serde(default)]
    pub as_of: String,
    #[serde(default)]
    pub floor: f64,
    #[serde(default)]
    pub delay_days: u32,
    /// Projects, notes, tasks it belongs with, whole; None leaves the file's
    /// as it is (the window's card sends none).
    #[serde(default)]
    pub links: Option<Vec<String>>,
}

/// Makes a reserve (`id` empty) or changes one; returns its id.
pub fn save_reserve(path: &std::path::Path, id: &str, edit: &ReserveEdit, today: Date) -> Result<String, String> {
    // Read, changed and written under the file's lock, which the sharing takes too.
    crate::filelock::with_lock(path, || {
        let title = edit.title.trim();
        if title.is_empty() {
            return Err(format!("{}: a reserve needs a name", path.display()));
        }
        let as_of = if edit.as_of.trim().is_empty() { today } else { edit.as_of.trim().parse::<Date>().map_err(|e| format!("{}: {e}", edit.as_of))? };
        let mut doc = open(path)?;
        let reserves = tables(&mut doc, "reserve")?;
        let taken: Vec<String> = reserves.iter().filter_map(|t| t.get("id").and_then(Item::as_str).map(str::to_string)).collect();
        let id = if id.is_empty() { crate::projects::new_id(title, &taken) } else { id.to_string() };
        if !taken.contains(&id) {
            let mut table = Table::new();
            table["id"] = value(id.as_str());
            reserves.push(table);
        }
        let table = reserves.iter_mut().find(|t| t.get("id").and_then(Item::as_str) == Some(id.as_str())).ok_or_else(|| format!("no reserve {id}"))?;
        table["title"] = value(title);
        table["balance"] = money_value(edit.balance);
        table["as_of"] = date_value(as_of);
        if edit.floor > 0.0 {
            table["floor"] = money_value(edit.floor);
        } else {
            table.remove("floor");
        }
        if edit.delay_days > 0 {
            table["delay_days"] = value(i64::from(edit.delay_days));
        } else {
            table.remove("delay_days");
        }
        if let Some(links) = &edit.links {
            set_words(table, "links", links);
        }
        write(path, &doc)?;
        Ok(id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bank::Account;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn ledger() -> Ledger {
        toml::from_str(
            "[[budget]]\nid = 'duties'\ntitle = 'Duties'\nperiod = 'month'\nsince = 2026-09-01\n\
             [[budget]]\nid = 'leisure'\ntitle = 'Leisure'\nperiod = 'month'\nsince = 2026-09-01\n\
             [[budget]]\nid = 'work'\ntitle = 'Work'\nperiod = 'month'\nsince = 2026-09-01\n\
             [[preset]]\nbudget = 'duties'\nlabel = 'Loyer SCI Exemple'\namount = -250\nevery = 'month'\nday = 1\n\
             [[preset]]\nbudget = 'duties'\nlabel = 'Food'\namount = -300\nevery = 'month'\nday = 15\nestimate = true\n\
             [[line]]\nbudget = 'leisure'\ndate = 2026-10-01\namount = -23.98\nlabel = 'SHOP'\nlinks = ['mid:x']\n\
             [[reserve]]\nid = 'livret-a'\ntitle = 'Livret A'\nbalance = 300\nas_of = 2026-10-01\n\
             [[reserve]]\nid = 'av'\ntitle = 'Assurance vie'\nbalance = 50000\nas_of = 2026-10-01\ndelay_days = 10\n\
             [[bank_account]]\nid = 'mybank'\ntitle = 'My bank'\nfills = ['duties', 'leisure']\nexports = ['0123456A']\nfloor = 100\ntopped_up_by = ['livret-a', 'av']\n\
             [[bank_account]]\nid = 'paypal'\ntitle = 'PayPal'\nkind = 'paypal'\nfills = ['work', 'leisure']\n\
             [[split]]\naccount = 'mybank'\nwords = ['cinema']\nbudget = 'leisure'\n\
             [[split]]\nwords = ['livret a']\nreserve = 'livret-a'\n\
             [[split]]\naccount = 'paypal'\ndirection = 'debit'\nbudget = 'leisure'\n\
             [[split]]\naccount = 'mybank'\nwords = ['paypal']\nbudget = 'work'\n\
             [[assign]]\naccount = 'mybank'\nmovement = 'm5'\nparts = [{ budget = 'leisure', amount = -20 }]\n",
        )
        .unwrap()
    }

    fn bank() -> Bank {
        let m = |account: &str, id: &str, date: &str, cents: i64, label: &str| Movement { account: account.into(), date: day(date), amount: Money(cents), label: label.into(), id: id.into() };
        Bank {
            root: std::path::PathBuf::new(),
            accounts: vec![Account { id: "0123456A".into(), title: String::new(), bank: String::new(), balance: Some((day("2026-10-02"), Money(40000))) }],
            movements: vec![
                m("0123456A", "m1", "2026-10-01", -25000, "PRLV SCI EXEMPLE"),
                m("0123456A", "m2", "2026-10-02", -1200, "CB CINEMA LE PALACE"),
                m("0123456A", "m3", "2026-10-03", -2398, "CB SHOP"),
                m("0123456A", "m4", "2026-10-03", -4500, "CB CARREFOUR"),
                m("0123456A", "m5", "2026-10-04", -6000, "CB FNAC"),
                m("0123456A", "m6", "2026-10-05", 50000, "VIR LIVRET A"),
                m("0123456A", "m7", "2026-10-06", -3000, "PAYPAL EUROPE"),
                m("paypal", "p1", "2026-10-06", 3000, "Approvisionnement · Virement bancaire"),
                m("paypal", "p2", "2026-10-06", -3000, "Jean Exemple · Paiement envoyé"),
                m("elsewhere", "x1", "2026-10-06", -999, "NOT DECLARED"),
            ],
            marks: Default::default(),
            unread: crate::bank::Unread::default(),
        }
    }

    /// A payment service's own message tells of its one payment, never of the
    /// days around it: its line on the service's account leaves the bank's
    /// debits to that service where they were, never "moved between your
    /// accounts" for want of the service's other lines (bank::FROM_MAIL).
    #[test]
    fn a_message_s_line_covers_no_days_of_its_account() {
        let ledger: Ledger = toml::from_str(
            "[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n\
             [[bank_account]]\nid = 'mybank'\ntitle = 'My bank'\nfills = ['home']\n\
             [[bank_account]]\nid = 'paypal'\ntitle = 'PayPal'\nkind = 'paypal'\nfills = ['home']\n",
        )
        .unwrap();
        let m = |account: &str, id: &str, date: &str, cents: i64, label: &str| Movement { account: account.into(), date: day(date), amount: Money(cents), label: label.into(), id: id.into() };
        let mut bank = Bank { movements: vec![m("paypal", "7AB12345CD6789012", "2026-10-01", 5200, "Client Exemple"), m("mybank", "b1", "2026-10-04", -3000, "PRLV PAYPAL EUROPE")], ..Bank::default() };
        let why = |bank: &Bank| place(&ledger, bank, crate::words::Words::builtin_ref()).into_iter().find(|p| p.movement.id == "b1").map(|p| p.why);
        assert_eq!(why(&bank), Some(Why::Between), "an export's line covers its days");
        bank.marks.insert(("paypal".into(), "7AB12345CD6789012".into()), crate::bank::LineMark { origin: crate::bank::FROM_MAIL.into(), ..crate::bank::LineMark::default() });
        assert_eq!(why(&bank), Some(Why::First), "a message's covers none");
    }

    #[test]
    fn each_movement_finds_its_budget() {
        let placed = place(&ledger(), &bank(), crate::words::Words::builtin_ref());
        let of = |id: &str| placed.iter().find(|p| p.movement.id == id).map(|p| (p.place.clone(), p.why)).unwrap();
        // The rent stands for its preset (#0); the cinema by a rule; the SHOP line from mail counts once.
        assert_eq!(of("m1"), (Place::Budgets(vec![Share { budget: "duties".into(), amount: Money(-25000), preset: Some("#0".into()) }]), Why::Preset));
        assert_eq!(of("m2").1, Why::Rule);
        assert_eq!(of("m3"), (Place::Known(0), Why::Mail));
        // A card payment with nothing to say: spent from the food envelope, never on top of it.
        assert_eq!(of("m4"), (Place::Budgets(vec![Share { budget: "duties".into(), amount: Money(-4500), preset: Some("#1".into()) }]), Why::First));
        // In parts by your hand: 20 for leisure, the rest to the first budget (and its envelope).
        let Place::Budgets(parts) = of("m5").0 else { panic!() };
        assert_eq!(parts.iter().map(|s| (s.budget.as_str(), s.amount)).collect::<Vec<_>>(), vec![("leisure", Money(-2000)), ("duties", Money(-4000))]);
        // Money from the Livret A; money moved to PayPal, both ends.
        assert_eq!(of("m6").0, Place::Reserve { reserve: "livret-a".into(), budget: "duties".into() });
        assert_eq!(of("m7"), (Place::Transfer("paypal".into()), Why::Between));
        assert_eq!(of("p1"), (Place::Transfer("mybank".into()), Why::Between));
        // Every payment out of PayPal: leisure, by a rule without words; the bank's "PAYPAL"
        // went to PayPal anyway, both sides read, whatever the rule on that word says.
        assert_eq!(of("p2"), (Place::Budgets(vec![Share { budget: "leisure".into(), amount: Money(-3000), preset: None }]), Why::Rule));
        assert!(!placed.iter().any(|p| p.movement.id == "x1"), "an account not declared feeds only the watch");
    }

    #[test]
    fn budgets_count_the_movements_once() {
        let ledger = ledger();
        let with = ledger.with_bank(&bank(), crate::words::Words::builtin_ref());
        let duties = with.budgets.iter().find(|b| b.id == "duties").unwrap();
        let status = with.status(duties, day("2026-10-10"));
        // Rent 250 (the real one, standing for the preset), food 300 (an envelope: 45 + 40
        // spent from it, the rest to come), the FNAC's 40 and the Livret A's 500 in.
        assert_eq!(status.so_far, Money(-25000) + Money(-4500) + Money(-4000) + Money(50000), "{status:?}");
        assert_eq!(status.to_come, Money(-30000 + 4500 + 4000));
        let leisure = with.budgets.iter().find(|b| b.id == "leisure").unwrap();
        // The cinema, the FNAC's 20, the SHOP line once (from mail), and the payment out of PayPal.
        assert_eq!(with.status(leisure, day("2026-10-10")).so_far, Money(-1200 - 2000 - 2398 - 3000));
        // Nothing declared: the budgets are as the file says.
        let mut bare = ledger.clone();
        bare.bank_accounts.clear();
        assert_eq!(bare.with_bank(&bank(), crate::words::Words::builtin_ref()).lines.len(), bare.lines.len());
    }

    #[test]
    fn written_in_the_file() {
        let path = std::env::temp_dir().join(format!("sioul-accounts-{}.toml", std::process::id()));
        std::fs::write(&path, "# My budgets.\n[[budget]]\nid = 'duties'\ntitle = 'Duties'\nperiod = 'month'\n").unwrap();
        let edit = BankAccountEdit { title: "My bank".into(), kind: "bank".into(), fills: vec!["duties".into()], floor: 100.0, topped_up_by: vec!["livret-a".into()], ..BankAccountEdit::default() };
        let id = save_bank_account(&path, "", &edit).unwrap();
        assert_eq!(id, "my-bank");
        add_export_name(&path, &id, "0123456A").unwrap();
        save_split(&path, None, &SplitEdit { account: id.clone(), words: vec!["cinema".into(), " ".into()], direction: "debit".into(), to: "budget:duties".into() }).unwrap();
        set_assignment(&path, &id, "m1", "none").unwrap();
        set_assignment(&path, &id, "m2", "budget:duties").unwrap();
        set_assignment(&path, &id, "m1", "").unwrap();
        save_reserve(&path, "", &ReserveEdit { title: "Livret A".into(), balance: 1200.5, as_of: String::new(), floor: 0.0, delay_days: 0, links: None }, day("2026-10-04")).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# My budgets."), "{text}");
        let ledger: Ledger = toml::from_str(&text).unwrap();
        let account = &ledger.bank_accounts[0];
        assert_eq!((account.fills.clone(), account.exports.clone(), account.floor), (vec!["duties".to_string()], vec!["0123456A".to_string()], Money(10000)));
        assert_eq!((ledger.splits[0].words.clone(), ledger.splits[0].direction, ledger.splits[0].budget.as_deref()), (vec!["cinema".to_string()], Some(Direction::Debit), Some("duties")));
        assert_eq!(ledger.assignments.iter().map(|a| a.movement.as_str()).collect::<Vec<_>>(), vec!["m2"]);
        assert_eq!((ledger.reserves[0].id.as_str(), ledger.reserves[0].balance, ledger.reserves[0].as_of), ("livret-a", Money(120050), day("2026-10-04")));
        // Named by its id: another rule put before it (another device's) moves nothing.
        let first = ledger.splits[0].id.clone();
        assert!(!first.is_empty());
        let text = std::fs::read_to_string(&path).unwrap().replace("[[split]]", "[[split]]\nid = \"other\"\naccount = \"\"\nwords = [\"rent\"]\nbudget = \"duties\"\n\n[[split]]");
        std::fs::write(&path, text).unwrap();
        save_split(&path, Some(&SplitShown { id: first.clone(), place: 0, ..SplitShown::default() }), &SplitEdit { account: id.clone(), words: vec!["cinéma".into()], direction: "debit".into(), to: "budget:duties".into() }).unwrap();
        let ledger: Ledger = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(ledger.splits.iter().map(|s| (s.id.as_str(), s.words.join(","))).collect::<Vec<_>>(), vec![("other", "rent".to_string()), (first.as_str(), "cinéma".to_string())]);
        // A rule without an id (an older Sioul's), at its place only while it holds what was shown.
        let gone = SplitShown { place: 0, words: vec!["rent".into()], to: "budget:duties".into(), ..SplitShown::default() };
        assert!(remove_split(&path, &gone).is_err(), "the rule there has an id: not the one shown");
        remove_split(&path, &SplitShown { id: "other".into(), ..SplitShown::default() }).unwrap();
        remove_split(&path, &SplitShown { id: first, ..SplitShown::default() }).unwrap();
        remove_bank_account(&path, &id).unwrap();
        let ledger: Ledger = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(ledger.splits.is_empty() && ledger.bank_accounts.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// The review of 5 October 2026 (money): one account read under two names
    /// (an export first read without its number, kept under its card's id;
    /// later ones with it) has one balance, the newest, never the sum, and a
    /// movement read under both is counted once, in the budgets and what tops the account up.
    #[test]
    fn one_account_under_two_names_counts_its_money_once() {
        let ledger = ledger();
        let mut bank = bank();
        bank.accounts.push(Account { id: "mybank".into(), title: String::new(), bank: String::new(), balance: Some((day("2026-09-30"), Money(39000))) });
        let first = bank.movements[0].clone();
        bank.movements.push(Movement { account: "mybank".into(), ..first });
        let card = &ledger.bank_accounts[0];
        assert_eq!(balance_of(&bank, card), Some((day("2026-10-02"), Money(40000))), "the newest, never the sum");
        assert_eq!(bank.balance_in(&ledger), Some((day("2026-10-02"), Money(40000))), "the money watch's total too");
        assert_eq!(movements_of(&bank, card).iter().filter(|m| m.id == "m1").count(), 1);
        assert_eq!(place(&ledger, &bank, crate::words::Words::builtin_ref()).iter().filter(|p| p.movement.id == "m1").count(), 1, "placed once");
        assert!(!two_accounts_in_one(&bank, card), "one account under two names, balances on other days");
    }

    /// R11 of the review of 10 October 2026: two names of one card whose
    /// balances on the same day differ cannot be one account: said, so that
    /// each real account gets its own card. The same balance under both
    /// names that day is one account read twice.
    #[test]
    fn one_card_for_two_real_accounts_is_noticed() {
        let ledger = ledger();
        let card = &ledger.bank_accounts[0];
        let (day_of, money) = bank().accounts.iter().find(|a| card.owns(&a.id)).and_then(|a| a.balance).unwrap();
        let mut bank = bank();
        bank.accounts.push(Account { id: "mybank".into(), title: String::new(), bank: String::new(), balance: Some((day_of, money)) });
        assert!(!two_accounts_in_one(&bank, card), "the same balance the same day: one account");
        bank.accounts.last_mut().unwrap().balance = Some((day_of, Money(money.cents() + 12_345)));
        assert!(two_accounts_in_one(&bank, card), "two balances the same day: two accounts");
    }

    /// An export's account outside the window: its card's name, never the
    /// export file's name an older Sioul kept as its title, never a whole
    /// number, even in a card's name.
    #[test]
    fn an_export_account_is_said_by_a_safe_name() {
        let tr = crate::i18n::Translator::new("en");
        let mut ledger = ledger();
        let export = |id: &str, title: &str, bank: &str| Account { id: id.into(), title: title.into(), bank: bank.into(), balance: None };
        // Owned by a card: the name the person gave it.
        assert_eq!(export_name(&ledger, &export("0123456A", "12345678K0389876540042", ""), &tr), "My bank");
        assert_eq!(export_name(&ledger, &export("paypal", "Download", ""), &tr), "PayPal");
        // No card: the bank and the last four, or "Account …"; the file's name never.
        assert_eq!(export_name(&ledger, &export("12345678K0389876540042", "12345678K0389876540042", ""), &tr), "Account …0042");
        assert_eq!(export_name(&ledger, &export("FR7630006000011234567890189", "", "Example Bank"), &tr), "Example Bank …0189");
        assert_eq!(export_name(&ledger, &export("account", "Download", ""), &tr), "Your account");
        assert_eq!(export_name(&ledger, &export("account", "Download", "Example Bank"), &tr), "Example Bank");
        // A card named after its number: said by its last four.
        ledger.bank_accounts[0].title = "Compte 1234567K038".into();
        assert_eq!(export_name(&ledger, &export("0123456A", "", ""), &tr), "Compte …K038");
    }
}
