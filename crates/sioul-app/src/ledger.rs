// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Budgets page's Movements and From mail tabs, and the declaration (the
//! money ledger's design §4 to §6; docs/accounting.md, "Movements tab",
//! "From mail", "The declaration"):
//!
//! - **Movements**: the ledger found by its filters and its words, newest
//!   first, in pages of 60 (`moneylist`), the filters in use said as words;
//!   the hour's areas as the page's filter says them, a typed search reaching
//!   every area. A movement opened in full, with what it allows by what it is
//!   made from (`acts::allowed`); made, changed and removed so, each act said
//!   in one line with Undo, which puts the files back while they are still as
//!   the act left them.
//! - **From mail**: every money mail kept on this device, with what became
//!   of it (`moneyindex::history`), read off the window's thread; "Not a
//!   payment" learns the sender's shape, "Count it again" forgets it, "The
//!   same as…" joins a mail to a movement and "Not the same" parts them,
//!   each with Undo.
//! - **The declaration**: a declaring work budget's turnover by the day each
//!   payment was paid, and its receipts register, saved as CSV here and as
//!   a PDF by the window, which prints its HTML as invoices are printed.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, load_config, say, show, tr};
use serde::Deserialize;
use serde_json::{Map, Value, json as j};
use sioul_core::agentwrites::{FileChange, Said};
use sioul_core::money::Money;
use sioul_core::movements::{self, Fee, FeeFrom, FeeKind, Store, Way, acts};
use sioul_core::{moneyindex, moneylist, moneyview, receipts};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The notes folder that holds the budget file, and the words.
fn folder() -> Result<(sioul_core::config::Config, PathBuf), String> {
    let config = load_config();
    let root = config.records_root().ok_or_else(|| tr().text("papers-no-store", None))?;
    Ok((config, root))
}

fn problem(text: String) -> String {
    j!({ "problem": text }).to_string()
}

/// What the tabs ask, as their filters say it; all optional.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Asked {
    text: String,
    from: String,
    to: String,
    /// The bank accounts ticked, any of which shows (one, as the page asked before, too).
    account: sioul_core::anyof::AnyOf,
    budget: String,
    /// "in", "out", "".
    way: String,
    at_least: Option<f64>,
    at_most: Option<f64>,
    /// "bank", "mail", "plan", "hand".
    told_by: Vec<String>,
    page: usize,
    /// From mail: the address it came to, tied or not, its kind.
    address: String,
    tied: Option<bool>,
    kind: String,
}

fn day_of(text: &str) -> Option<jiff::civil::Date> {
    text.trim().parse().ok()
}

fn some(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

fn way_of(text: &str) -> Option<Way> {
    match text {
        "in" => Some(Way::In),
        "out" => Some(Way::Out),
        _ => None,
    }
}

/// The areas the page's filter shows now (`payments::budget_filter`), and the filter's button.
fn page_areas(hours: &crate::hours::Hours) -> (sioul_core::areas::Area, sioul_core::areafilter::Shown) {
    let now = sioul_core::zone::now();
    crate::payments::budget_filter(&crate::hours::mode_at(hours, &now), now.timestamp().as_second())
}

/// Each filter in use, in words, for its × (design §4: "Work · money in · October").
fn chips(ledger: &sioul_core::budget::Ledger, asked: &Asked, today: jiff::civil::Date) -> Vec<Value> {
    let mut out = Vec::new();
    let mut chip = |id: &str, words: String| out.push(j!({ "id": id, "words": words }));
    if !asked.account.is_open() {
        let titles: Vec<String> = asked.account.0.iter().map(|account| ledger.bank_accounts.iter().find(|a| &a.id == account).map_or(account.clone(), |a| a.title.clone())).collect();
        chip("account", titles.join(" · "));
    }
    if let Some(budget) = some(&asked.budget) {
        chip("budget", ledger.budget_title(&budget).to_string());
    }
    if let Some(way) = way_of(&asked.way) {
        chip("way", tr().text(if way == Way::In { "movements-filter-in" } else { "movements-filter-out" }, None));
    }
    match (day_of(&asked.from), day_of(&asked.to)) {
        (Some(from), Some(to)) => chip("days", say("movements-filter-days", &[("from", tr().day_in(from, today)), ("to", tr().day_in(to, today))])),
        (Some(from), None) => chip("days", say("movements-filter-from", &[("from", tr().day_in(from, today))])),
        (None, Some(to)) => chip("days", say("movements-filter-to", &[("to", tr().day_in(to, today))])),
        (None, None) => {}
    }
    match (asked.at_least.filter(|a| *a > 0.0), asked.at_most.filter(|a| *a > 0.0)) {
        (Some(least), Some(most)) => chip("amount", say("movements-filter-between", &[("least", tr().money(Money::from(least))), ("most", tr().money(Money::from(most)))])),
        (Some(least), None) => chip("amount", say("movements-filter-least", &[("least", tr().money(Money::from(least)))])),
        (None, Some(most)) => chip("amount", say("movements-filter-most", &[("most", tr().money(Money::from(most)))])),
        (None, None) => {}
    }
    if !asked.told_by.is_empty() {
        let words: Vec<String> = asked.told_by.iter().map(|t| tr().text(&format!("movements-told-{t}"), None)).collect();
        chip("told", words.join(", "));
    }
    if let Some(address) = some(&asked.address) {
        chip("address", load_config().account(&address).and_then(|a| a.address.clone()).unwrap_or(address));
    }
    if let Some(tied) = asked.tied {
        chip("tied", tr().text(if tied { "money-mail-filter-tied" } else { "money-mail-filter-untied" }, None));
    }
    if let Some(kind) = some(&asked.kind) {
        chip("kind", tr().text(&format!("kind-{kind}"), None));
    }
    out
}

/// The choices the filters and the forms offer: accounts, budgets, the budgets that declare.
fn choices(ledger: &sioul_core::budget::Ledger) -> Value {
    j!({
        "accounts": ledger.bank_accounts.iter().map(|a| j!({ "id": a.id, "title": a.title })).collect::<Vec<_>>(),
        "budgets": ledger.budgets.iter().map(|b| j!({ "id": b.id, "title": b.title })).collect::<Vec<_>>(),
        // The books: one, for every budget that declares and every invoice issued.
        "declares": if ledger.budgets.iter().any(receipts::declares) || !sioul_core::invoice::all_in(&sioul_core::invoice::folder()).is_empty() { vec![j!({ "id": ledger.budgets.iter().find(|b| receipts::declares(b)).map(|b| b.id.clone()).unwrap_or_default(), "title": tr().text("books-for-the-books", None) })] } else { Vec::new() },
    })
}

/// One row of the ledger, flat, as the tab's list model holds it: its day
/// as the section, who, what moved with its sign, its budget, its state in
/// words; a second line only for fees or a payout; your note.
fn row(ledger: &sioul_core::budget::Ledger, m: &movements::Movement, today: jiff::civil::Date) -> Value {
    let r = moneyview::coming_row(ledger, m, &Default::default(), tr(), today);
    j!({
        "address": m.address(),
        "key": m.steady_key(),
        "section": tr().day_in(m.day, today),
        "who": r.who,
        "amount": moneylist::signed(tr(), m.sum.amount()),
        "cents": m.sum.amount().cents(),
        "way": r.way,
        "budget": if r.budget.is_empty() { r.way_words } else { r.budget },
        "standing": r.state,
        "second": moneylist::second_line(tr(), m).unwrap_or_default(),
        "note": m.note.trim(),
    })
}

/// The ledger's page `asked` (design §4), as JSON: {rows, page, more, total,
/// chips, filter, accounts, budgets, declares}. It opens on the latest
/// movements: up to today, unless the filters ask for a later day.
pub(crate) fn movements(hours: &crate::hours::Hours, asked: &str) -> String {
    let (config, root) = match folder() {
        Ok(found) => found,
        Err(e) => return problem(e),
    };
    let asked: Asked = serde_json::from_str(asked).unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let books = movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let (areas, filter) = page_areas(hours);
    let query = moneylist::Query {
        from: day_of(&asked.from),
        // The latest movements first: up to today, unless a later day is asked;
        // what is still to come is Overview's What is coming.
        to: day_of(&asked.to).or(Some(today)),
        account: None,
        accounts: asked.account.0.clone(),
        budget: some(&asked.budget),
        way: way_of(&asked.way),
        areas: Some(areas),
        at_least: asked.at_least.filter(|a| *a > 0.0).map(Money::from),
        at_most: asked.at_most.filter(|a| *a > 0.0).map(Money::from),
        text: asked.text.clone(),
        told_by: asked.told_by.iter().filter_map(|t| moneylist::ToldBy::parse(t)).collect(),
        page: asked.page,
    };
    let page = moneylist::query(&books, &query);
    let mut out = choices(&books.ledger);
    out["rows"] = page.movements.iter().map(|m| row(&books.ledger, m, today)).collect();
    out["page"] = j!(page.page);
    out["more"] = j!(page.more);
    // A sum only when you asked for days: today's bound alone asks no question.
    let days = day_of(&asked.from).is_some() || day_of(&asked.to).is_some();
    out["total"] = j!(page.total.filter(|_| days).map(|t| moneylist::total_words(tr(), &t)).unwrap_or_default());
    out["chips"] = j!(chips(&books.ledger, &asked, today));
    out["filter"] = serde_json::to_value(&filter).unwrap_or(Value::Null);
    out.to_string()
}

/// One movement in full (design §4, "Opening a row"), as JSON: its words,
/// its sources (each opens), the payments a payout carried and the payout
/// that carried it, what it allows (`acts::allowed`), and its data for
/// the form. One you removed says so (`gone`), with Put back.
pub(crate) fn movement(address: &str) -> String {
    let (config, root) = match folder() {
        Ok(found) => found,
        Err(e) => return problem(e),
    };
    let today = sioul_core::zone::now().date();
    let books = movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let Some((m, gone)) = moneylist::get(&books, address) else { return problem(tr().text("movement-gone", None)) };
    let store = Store::load(&root).unwrap_or_default();
    let allowed = acts::allowed(&books.ledger, &store, m);
    let r = moneyview::coming_row(&books.ledger, m, &Default::default(), tr(), today);
    let says = says_of(allowed.made);
    // The payments a payout carried, each opened from its own row: said there, not twice.
    let carried: Vec<(String, String)> = m
        .carried
        .iter()
        .map(|c| {
            let mut parts = vec![moneyview::short_day(tr(), c.day), c.label.clone(), moneylist::signed(tr(), c.gross)];
            if let Some(fee) = &c.fee {
                parts.push(moneylist::fee_words(tr(), fee));
            }
            (sioul_core::links::movement_uri(&c.key), parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "))
        })
        .collect();
    let mut lines = moneylist::detail_words(tr(), &books.ledger, m, today);
    lines.retain(|l| !carried.iter().any(|(_, words)| l.trim_start() == words));
    // What told of it: said by the buttons that open each, not twice (the real profile's review
    // of 24 December 2026); the line stays while one of them has nothing to open.
    if !r.sources.is_empty() && r.sources.iter().all(|s| !s.address.is_empty())
        && let Some(said) = moneylist::sources_words(tr(), &books.ledger, m, today)
    {
        lines.retain(|l| *l != said);
    }
    j!({
        "address": m.address(),
        "key": m.steady_key(),
        "gone": gone,
        "who": r.who,
        "amount": moneylist::signed(tr(), m.sum.amount()),
        "cents": m.sum.amount().cents(),
        "budget_id": m.place.budgets().first().map(|b| b.to_string()).unwrap_or_default(),
        "lines": lines,
        "sources": r.sources,
        "probable": r.probable,
        "carried": carried.iter().map(|(address, words)| j!({ "address": address, "words": words })).collect::<Vec<_>>(),
        "carried_by": m.carried_by.as_deref().map(sioul_core::links::movement_uri).unwrap_or_default(),
        "allowed": allowed,
        "says": says,
        "data": moneylist::data(&books.ledger, m),
    })
    .to_string()
}

/// What a movement keeps as it is, by what it is made from (`acts::Allowed::made`), in words;
/// "" for a line of yours, which changes whole.
fn says_of(made: &str) -> String {
    match made {
        "bank" | "joined" => tr().text("movement-form-bank", None),
        "occurrence" => tr().text("movement-form-occurrence", None),
        "told" => tr().text("movement-form-told", None),
        "invoice" => tr().text("movement-refused-invoice", None),
        "set-aside" => tr().text("movement-refused-set-aside", None),
        _ => String::new(),
    }
}

/// The files a money act may write: the budget file and the store.
fn money_files(root: &Path) -> Vec<PathBuf> {
    vec![root.join(sioul_core::budget::LEDGER), Store::path(root)]
}

/// An act done with Undo: `files` read before it, the act, then its line said
/// with Undo in the status line, which puts back each file that changed
/// while it is still as the act left it; the views made again either way.
/// Returns {said} or {problem}.
fn with_undo(qt: &QtThread, shared: &Arc<Shared>, files: Vec<PathBuf>, act: impl FnOnce() -> Result<String, String>) -> String {
    let before: Vec<(PathBuf, Option<String>)> = files.into_iter().map(|path| {
        let text = crate::files::read_to_string(&path).ok();
        (path, text)
    }).collect();
    let said = match act() {
        Ok(said) => said,
        Err(e) => return problem(e),
    };
    let changed: Vec<FileChange> = before.into_iter().map(|(path, text)| FileChange::of(&path, text)).filter(|f| f.before != f.after).collect();
    show(qt, shared);
    if !changed.is_empty() {
        let line = if said.is_empty() { tr().text("movement-done", None) } else { said.clone() };
        crate::mail::offer_back(qt, shared, line, move |qt, shared| {
            if !(Said { at: 0, line: String::new(), files: changed.clone() }).put_back() {
                return tr().text("undo-too-late", None);
            }
            sioul_core::changes::said(sioul_core::changes::Kind::Money);
            show(qt, shared);
            String::new()
        });
    }
    j!({ "said": said }).to_string()
}

fn money_of(value: &Value) -> Option<Money> {
    value.as_f64().filter(|v| v.is_finite() && *v != 0.0).map(Money::from)
}

/// A movement removed by what it is made from (Delete, Not this time,
/// Leave out, Not a payout), with Undo. Returns {said} or {problem}.
pub(crate) fn remove(qt: &QtThread, shared: &Arc<Shared>, address: &str) -> String {
    let (config, root) = match folder() {
        Ok(found) => found,
        Err(e) => return problem(e),
    };
    let today = sioul_core::zone::now().date();
    let words = sioul_core::words::Words::of(&config);
    with_undo(qt, shared, money_files(&root), || acts::remove(&root, &words, tr(), address, today).map(|act| act.said))
}

/// What you removed put back (Not this time, Leave out). Returns {said} or {problem}.
pub(crate) fn put_back(qt: &QtThread, shared: &Arc<Shared>, address: &str) -> String {
    let (_, root) = match folder() {
        Ok(found) => found,
        Err(e) => return problem(e),
    };
    with_undo(qt, shared, money_files(&root), || acts::put_back(&root, address).map(|_| tr().text("movement-put-back", None)))
}

// ---------------------------------------------------------------- the side card

// A movement on the one side card (card-unity step 11, the side cards' step 6): read whole,
// changed one field at a time by what it is made from (`acts::allowed`: a bank's line keeps
// its amount and its day), made from its line (« Boulangerie −12,40 hier »), or as a
// recurring payment of its budget (« Se répète »), removed by what it is made from. Each
// act puts the budget file and the store back whole with its « Annuler » (`with_undo`): a
// change may record a line that no field written back could take away. Called by the forms'
// thread (`things`), never the window's.

/// The movement card's fields (`sheets::MOVEMENT`), each with the form's name that
/// `acts::Allowed::fields` and `acts::Change` give it.
const CARD_FIELDS: &[(&str, &str)] = &[("who", "label"), ("amount", "net"), ("day", "day"), ("account", "account"), ("budgets", "budget"), ("state", "planned"), ("gross", "gross"), ("fees", "fees"), ("paid_on", "paid_on"), ("note", "note")];

/// A fee as a line of its card: its kind's words, then its amount in `currency`, the
/// movement's, with its two decimals (« Les frais bancaires 1,20 € », « … 1,00 € »).
pub(crate) fn fee_line(kind: &str, amount: f64, currency: &str) -> String {
    format!("{} {}", tr().text(&format!("movement-fee-kind-{}", FeeKind::parse(kind).id()), None), tr().money_cents_in(Money::from(amount.abs()), currency))
}

/// An amount as typed: « −12,40 », « 1 200,50 € », « +1200 », « 12.40 »; the last of a
/// comma and a point is the decimal one. None for what is no amount, or nothing.
pub(crate) fn amount_typed(text: &str) -> Option<f64> {
    let plain: String = text.trim().trim_end_matches("EUR").chars().filter(|c| !c.is_whitespace() && *c != '€').collect::<String>().replace('−', "-");
    if !plain.chars().any(|c| c.is_ascii_digit()) || !plain.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '+')) {
        return None;
    }
    let normal = match (plain.rfind(','), plain.rfind('.')) {
        (Some(comma), Some(point)) if comma > point => plain.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => plain.replace(',', ""),
        (Some(_), None) => plain.replace(',', "."),
        _ => plain,
    };
    normal.parse::<f64>().ok().filter(|n| n.is_finite() && *n != 0.0)
}

/// A fee read from a line of its card: its amount, the line's last words that read as one,
/// and its kind, named by its words in the window's language or by its id; the processor's
/// when the line names none. None for a line with no amount.
pub(crate) fn fee_of_line(line: &str) -> Option<Fee> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (at, amount) = (0..words.len()).find_map(|i| amount_typed(&words[i..].join(" ")).map(|a| (i, a)))?;
    let named = sioul_core::words::folded(&words[..at].join(" "));
    let kind = [FeeKind::Processor, FeeKind::Commission, FeeKind::Conversion, FeeKind::Contributions, FeeKind::Bank]
        .into_iter()
        .find(|k| {
            let word = sioul_core::words::folded(&tr().text(&format!("movement-fee-kind-{}", k.id()), None));
            !named.is_empty() && (word == named || named == k.id() || (named.chars().count() >= 4 && word.contains(&named)))
        })
        .unwrap_or_default();
    Some(Fee { kind, amount: Money::from(amount.abs()), from: FeeFrom::Hand, about: false })
}

/// The fees of a card's lines (`fee_of_line`), a line with no amount left out.
fn fees_of_lines(value: &Value) -> Vec<Fee> {
    value.as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(fee_of_line).collect()
}

/// A day said in a movement's line: yesterday's words, else a day as a task's line reads it
/// (`capture::parse_day_with`). A day ahead that the words do not say is ahead (a weekday, a
/// day and month without the year) is the last one that came: a movement is mostly noted
/// after it moved. None for what says no day.
fn day_said(w: &sioul_core::words::CaptureWords, yesterday: &[String], phrase: &str, today: jiff::civil::Date) -> Option<jiff::civil::Date> {
    let folded = sioul_core::words::folded(phrase);
    if yesterday.iter().any(|y| sioul_core::words::folded(y) == folded) {
        return today.yesterday().ok();
    }
    let found = sioul_core::capture::parse_day_with(w, phrase, today)?;
    if found <= today {
        return Some(found);
    }
    let ahead_said = w.tomorrow.iter().chain(&w.next_week).any(|t| sioul_core::words::folded(t) == folded) || w.in_.iter().any(|i| folded.starts_with(&format!("{} ", sioul_core::words::folded(i))));
    if ahead_said || phrase.contains(&found.year().to_string()) {
        return Some(found);
    }
    let weekday = !phrase.chars().any(|c| c.is_ascii_digit());
    let back = if weekday { jiff::Span::new().days(7) } else { jiff::Span::new().years(1) };
    found.checked_sub(back).ok()
}

/// A new movement's line as typed (side cards §2.3: « Boulangerie −12,40 hier »): who, its
/// amount signed as typed (money out with its minus), and its day, read from the line's end
/// (a day of one to three words, an amount of one or two, « € » apart), once each; what is
/// left is who. `yesterday`: the words for yesterday.
pub(crate) fn line_of(w: &sioul_core::words::CaptureWords, yesterday: &[String], text: &str, today: jiff::civil::Date) -> (String, Option<f64>, Option<jiff::civil::Date>) {
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let (mut amount, mut day) = (None, None);
    loop {
        let mut took = false;
        if day.is_none() {
            for n in (1..=words.len().min(3)).rev() {
                if let Some(found) = day_said(w, yesterday, &words[words.len() - n..].join(" "), today) {
                    day = Some(found);
                    words.truncate(words.len() - n);
                    took = true;
                    break;
                }
            }
        }
        if !took && amount.is_none() {
            for n in (1..=words.len().min(2)).rev() {
                if let Some(found) = amount_typed(&words[words.len() - n..].join(" ")) {
                    amount = Some(found);
                    words.truncate(words.len() - n);
                    took = true;
                    break;
                }
            }
        }
        // Who is never read away whole: a line of an amount alone keeps it as its words.
        if !took || words.is_empty() {
            break;
        }
    }
    if words.is_empty() {
        return (text.trim().to_string(), amount, day);
    }
    (words.join(" "), amount, day)
}

/// A movement as its card reads it, from its data (`moneylist::data`), what it allows
/// (`acts::Allowed::fields`) and why the rest stays (`says_of`): its sheet's fields, then the
/// fields it keeps as they are (`fixed`: a bank's line's amount and day) and why (`says`).
///
/// Each amount in its own currency (review 55–56 R56-1): its amount and its fees in the
/// movement's (`currency`), what was paid in the one it was paid in (`gross_currency`, the
/// movement's when the payer paid in it). What was paid in another currency is kept as it was
/// read (its currency is the processor's, `fields`: read only), with why (`says_of`): a figure
/// typed would count in the movement's currency.
pub(crate) fn card_of(data: &Value, allowed: &[&str], says: &str) -> Value {
    let currency = data["currency"].as_str().filter(|c| !c.trim().is_empty()).unwrap_or("EUR").to_string();
    let gross_currency = data["gross_currency"].as_str().filter(|c| !c.trim().is_empty()).unwrap_or(&currency).to_uppercase();
    let foreign = !gross_currency.eq_ignore_ascii_case(&currency);
    let mut fixed: Vec<&str> = CARD_FIELDS.iter().filter(|(_, form)| !allowed.contains(form)).map(|(card, _)| *card).collect();
    let mut says_of = Map::new();
    for field in &fixed {
        says_of.insert(field.to_string(), j!(says));
    }
    if foreign {
        if !fixed.contains(&"gross") {
            fixed.push("gross");
        }
        says_of.insert("gross".into(), j!(say("movement-gross-other-currency", &[("currency", gross_currency.clone())])));
    }
    // Yours: an estimate (a rule's, a payout's share) is Sioul's, never a line to change.
    let fees: Vec<String> = data["fees"].as_array().into_iter().flatten().filter(|f| f["about"] != true).map(|f| fee_line(f["kind"].as_str().unwrap_or("processor"), f["amount"].as_f64().unwrap_or(0.0), &currency)).collect();
    let state = data["state"].as_str().unwrap_or_default();
    let says = if fixed.is_empty() { String::new() } else if says.is_empty() { says_of.get("gross").and_then(Value::as_str).unwrap_or_default().to_string() } else { says.to_string() };
    j!({
        "who": data["who"].as_str().unwrap_or_default(),
        "amount": data["amount"],
        "day": data["day"].as_str().unwrap_or_default(),
        "account": data["account"].as_str().unwrap_or_default(),
        "budgets": data["budgets"][0]["id"].as_str().unwrap_or_default(),
        "state": if matches!(state, "planned" | "announced") { "planned" } else { "" },
        "gross": data["gross"],
        "fees": fees,
        "paid_on": data["paid_on"].as_str().unwrap_or_default(),
        "note": data["note"].as_str().unwrap_or_default(),
        "currency": currency,
        "gross_currency": gross_currency,
        "fixed": fixed,
        "says": says,
        "says_of": says_of,
    })
}

/// Why a movement's card keeps `field` as it is (`card_of`'s `fixed`), or None when it may change.
fn kept_why(card: &Value, field: &str) -> Option<String> {
    let fixed = card["fixed"].as_array()?.iter().any(|f| f.as_str() == Some(field));
    fixed.then(|| card["says_of"][field].as_str().or_else(|| card["says"].as_str()).unwrap_or_default().to_string()).map(|why| if why.is_empty() { tr().text("movement-refused-told", None) } else { why })
}

/// Movement `key` as its card reads it (`card_of`). I/O: off the window's thread.
pub(crate) fn card_record(key: &str) -> Result<Value, String> {
    let (config, root) = folder()?;
    let today = sioul_core::zone::now().date();
    let books = movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let (m, gone) = moneylist::get(&books, key).ok_or_else(|| tr().text("movement-gone", None))?;
    if gone {
        return Err(tr().text("movement-gone", None));
    }
    let store = Store::load(&root).unwrap_or_default();
    let allowed = acts::allowed(&books.ledger, &store, m);
    Ok(card_of(&moneylist::data(&books.ledger, m), &allowed.fields, &says_of(allowed.made)))
}

/// One field of a movement's card as `acts::change` takes it: that field alone; an amount
/// never emptied, a day that reads. What went wrong in words.
pub(crate) fn change_of(field: &str, value: &Value) -> Result<acts::Change, String> {
    let text = value.as_str().unwrap_or_default().trim().to_string();
    let mut change = acts::Change::default();
    match field {
        "who" => change.label = Some(text),
        "amount" => change.net = Some(money_of(value).ok_or_else(|| tr().text("budget-add-bad-amount", None))?),
        "day" => change.day = Some(day_of(&text).ok_or_else(|| say("papers-bad-date", &[("date", text.clone())]))?),
        // None said: the account its budget fills, as the form's first choice said.
        "account" => change.account = some(&text),
        "budgets" => change.budget = some(&text),
        "state" => change.planned = Some(text == "planned"),
        "gross" => change.gross = Some(money_of(value)),
        "fees" => change.fees = Some(fees_of_lines(value)),
        "paid_on" => change.paid_on = Some(day_of(&text)),
        "note" => change.note = Some(text),
        _ => return Err(tr().text("thing-gone", None)),
    }
    Ok(change)
}

/// What was paid as the card sent it, with its amount's sign: « 52 » typed on −50 € is −52, as
/// the old form took it « without its sign » (review 51–53 R5153-6); what was paid never goes
/// the other way than its amount. As sent when the amount is none or nothing was typed.
pub(crate) fn gross_signed(gross: &Value, amount: Option<f64>) -> Value {
    match (gross.as_f64(), amount) {
        (Some(g), Some(a)) if (a < 0.0 && g > 0.0) || (a > 0.0 && g < 0.0) => j!(-g),
        _ => gross.clone(),
    }
}

/// What a new movement's card holds, as `acts::make` takes it: its day today unless said;
/// to come when said (or when its day is ahead, which `make` decides).
pub(crate) fn new_of(record: &Value, today: jiff::civil::Date) -> acts::New {
    let text = |field: &str| record[field].as_str().unwrap_or_default().trim().to_string();
    acts::New {
        label: text("who"),
        gross: money_of(&gross_signed(&record["gross"], record["amount"].as_f64())),
        net: money_of(&record["amount"]),
        fees: fees_of_lines(&record["fees"]),
        account: some(&text("account")),
        budget: text("budgets"),
        day: day_of(&text("day")).unwrap_or(today),
        paid_on: day_of(&text("paid_on")),
        planned: text("state") == "planned",
        note: text("note"),
        ties: record["ties"].as_array().map(|t| t.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
    }
}

/// A new movement said to repeat (« Se répète »: each month or each year), as the budget
/// file's recurring payment: on its day's day of the month (and month, each year), from its
/// day; paid by hand, or an estimate, as its card says (`paying`). None for one that happens once.
pub(crate) fn preset_of(record: &Value, today: jiff::civil::Date) -> Option<sioul_core::budget::PresetEdit> {
    let every = record["every"].as_str().filter(|e| matches!(*e, "month" | "year"))?;
    let day = day_of(record["day"].as_str().unwrap_or_default()).unwrap_or(today);
    let text = |field: &str| record[field].as_str().unwrap_or_default().trim().to_string();
    Some(sioul_core::budget::PresetEdit {
        budget: text("budgets"),
        label: text("who"),
        amount: record["amount"].as_f64().unwrap_or(0.0),
        every: every.to_string(),
        day: day.day(),
        month: (every == "year").then(|| day.month()),
        from: day.to_string(),
        by_hand: text("paying") == "by_hand",
        estimate: text("paying") == "estimate",
        ..sioul_core::budget::PresetEdit::default()
    })
}

/// Whether a new movement says how it is paid (`paying`) and not that it repeats: an ordinary
/// movement keeps no such word, so its card asks instead of dropping it.
fn paying_alone(record: &Value) -> bool {
    let said = |field: &str| record[field].as_str().is_some_and(|text| !text.trim().is_empty());
    said("paying") && !said("every")
}

/// What an act with Undo answered ({said} or {problem}): its problem.
fn refused(answer: &str) -> Result<(), String> {
    let read: Value = serde_json::from_str(answer).unwrap_or_default();
    match read["problem"].as_str().filter(|p| !p.is_empty()) {
        Some(problem) => Err(problem.to_string()),
        None => Ok(()),
    }
}

/// A movement's key, from its address.
fn key_of(address: &str) -> Option<String> {
    address.strip_prefix("sioul:movement/").map(sioul_core::notes::decode).filter(|k| !k.is_empty())
}

/// One field of movement `key` changed from its card (`change_of`), with the files' Undo;
/// its key as written (a mail's movement recorded as a line goes by the line's).
pub(crate) fn card_change(qt: &QtThread, shared: &Arc<Shared>, key: &str, field: &str, value: &Value) -> Result<String, String> {
    let card = card_record(key).ok();
    // What the card keeps as it is (a bank's amount, what was paid in another currency) is
    // never written, whoever sends it (review 55–56 R56-1).
    if let Some(why) = card.as_ref().and_then(|c| kept_why(c, field)) {
        return Err(why);
    }
    // What was paid takes the movement's own sign (`gross_signed`).
    let value = if field == "gross" { gross_signed(value, card.as_ref().and_then(|r| r["amount"].as_f64())) } else { value.clone() };
    let change = change_of(field, &value)?;
    let (config, root) = folder()?;
    let today = sioul_core::zone::now().date();
    let words = sioul_core::words::Words::of(&config);
    let origin = say("budget-origin-hand", &[("date", today.to_string())]);
    let mut address = String::new();
    let answer = with_undo(qt, shared, money_files(&root), || {
        acts::change(&root, &words, tr(), key, &change, &origin, today).map(|act| {
            address = act.address;
            act.said
        })
    });
    refused(&answer)?;
    Ok(key_of(&address).unwrap_or_else(|| key.to_string()))
}

/// A new movement made from its card, with the files' Undo: a line of its budget (`new_of`),
/// its key; or a recurring payment (`preset_of`), which has no card of its own: "". Refused,
/// said, while it says how it is paid and not that it repeats (`paying_alone`).
pub(crate) fn card_make(qt: &QtThread, shared: &Arc<Shared>, record: &Value) -> Result<String, String> {
    if paying_alone(record) {
        return Err(tr().text("thing-movement-paying-alone", None));
    }
    let (_, root) = folder()?;
    let today = sioul_core::zone::now().date();
    let origin = origin_of(record, today, |uri| crate::work::loaded(shared).world().describe(uri).title);
    if let Some(preset) = preset_of(record, today) {
        if preset.amount == 0.0 || !preset.amount.is_finite() {
            return Err(tr().text("budget-add-bad-amount", None));
        }
        let ledger = sioul_core::budget::Ledger::load(&root)?;
        if !ledger.budgets.iter().any(|b| b.id == preset.budget) {
            return Err(tr().text("movement-no-budget", None));
        }
        let said = say("budget-added", &[("budget", ledger.budget_title(&preset.budget).to_string())]);
        let path = root.join(sioul_core::budget::LEDGER);
        refused(&with_undo(qt, shared, money_files(&root), || sioul_core::budget::record_preset(&path, &preset, &origin).map(|()| said)))?;
        return Ok(String::new());
    }
    let new = new_of(record, today);
    let mut address = String::new();
    let answer = with_undo(qt, shared, money_files(&root), || {
        acts::make(&root, tr(), &new, &origin, today).map(|act| {
            address = act.address;
            act.said
        })
    });
    refused(&answer)?;
    key_of(&address).ok_or_else(|| tr().text("movement-gone", None))
}

/// The words a source tie gives a new movement's comment: a message, a letter, a text.
fn source_word(uri: &str) -> Option<&'static str> {
    if uri.starts_with("mid:") || uri.starts_with("sioul:mail/") {
        Some("payment-origin-mail")
    } else if uri.starts_with("sioul:letter/") {
        Some("payment-origin-letter")
    } else if uri.starts_with("sioul:text/") {
        Some("payment-origin-text")
    } else {
        None
    }
}

/// The comment a new movement's line carries in the budget file: where it came from, by its
/// first tie that is a message, a letter or a text, named by `describe` (a message's subject, a
/// letter's sender, a text's person), as « A payment… » wrote it before the side card (review
/// 51–53 R5153-3, docs/accounting.md); else made by hand.
pub(crate) fn origin_of(record: &Value, today: jiff::civil::Date, describe: impl Fn(&str) -> String) -> String {
    let date = today.to_string();
    let source = record["ties"].as_array().into_iter().flatten().filter_map(Value::as_str).find_map(|uri| source_word(uri).map(|word| (word, uri)));
    match source {
        Some((word, uri)) => say(word, &[("title", describe(uri)), ("date", date)]),
        None => say("budget-origin-hand", &[("date", date)]),
    }
}

/// Movement `key` removed from its card by what it is made from (Delete, Not this time, Leave
/// out, Not a payout), with the files' Undo.
pub(crate) fn card_remove(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> Result<(), String> {
    let (config, root) = folder()?;
    let today = sioul_core::zone::now().date();
    let words = sioul_core::words::Words::of(&config);
    refused(&with_undo(qt, shared, money_files(&root), || acts::remove(&root, &words, tr(), key, today).map(|act| act.said)))
}

// ---------------------------------------------------------------- from mail

/// The newest money mail question asked: an older answer is not shown.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// Messages a first look opens at once; the rest are read after it.
const FIRST_FILL: usize = 300;

/// One money mail's row, flat, as the tab's list model holds it.
fn mail_row(ledger: &sioul_core::budget::Ledger, r: &moneyindex::MailRow, today: jiff::civil::Date) -> Value {
    let (became, movement, shape) = match &r.became {
        moneyindex::Became::Joined { address, .. } => ("joined", address.clone(), false),
        moneyindex::Became::Carried { address, .. } => ("carried", address.clone(), false),
        moneyindex::Became::Fees { address, .. } => ("fees", address.clone(), false),
        moneyindex::Became::Recorded { address, .. } => ("recorded", address.clone(), false),
        moneyindex::Became::Ignored { shape } => ("ignored", String::new(), *shape),
        moneyindex::Became::Untied => ("untied", String::new(), false),
    };
    j!({
        "key": r.key,
        "file": r.path.display().to_string(),
        "section": tr().day_in(r.date, today),
        "day": r.date.to_string(),
        "kind": tr().text(&format!("kind-{}", r.kind), None),
        "who": r.who,
        "amount": r.amount.map(|a| moneylist::signed(tr(), a)).unwrap_or_default(),
        "cents": r.amount.map_or(0, |a| a.cents()),
        "fee": r.fee.map(|f| say("money-mail-fee", &[("fees", tr().money(f))])).unwrap_or_default(),
        "subject": r.subject,
        "became": moneyindex::became_words(tr(), ledger, r, &r.sender),
        "outcome": became,
        "movement": movement,
        "shape": shape,
        "doubtful": r.doubtful,
        "domain": r.domain.clone().unwrap_or_default(),
        "sender": r.sender,
    })
}

/// The page of money mail `asked` (design §5), computed off the window's
/// thread and given as the `money_mail` property: {asked, rows, page, more,
/// waiting, chips, filter, accounts, budgets, addresses}. A first look
/// opens a few hundred messages at once and says how many wait; the rest
/// are read after it, and the page given again.
pub(crate) fn ask_mail(hours: &crate::hours::Hours, qt: &QtThread, asked: String) {
    let generation = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
    let qt = qt.clone();
    let hours_kept = hours.clone();
    crate::spawn_named("ledger", move || {
        let give = |page: String| {
            let _ = qt.queue(move |mut sioul| {
                if ASKED.load(Ordering::Relaxed) == generation {
                    sioul.as_mut().set_money_mail(cxx_qt_lib::QString::from(&page));
                }
            });
        };
        let (page, waiting) = mail_page(&hours_kept, &asked, FIRST_FILL);
        give(page);
        if waiting > 0 && ASKED.load(Ordering::Relaxed) == generation {
            give(mail_page(&hours_kept, &asked, usize::MAX).0);
        }
    });
}

/// The page and how many messages still wait to be looked at.
fn mail_page(hours: &crate::hours::Hours, asked_text: &str, fill: usize) -> (String, usize) {
    let (config, root) = match folder() {
        Ok(found) => found,
        Err(e) => return (j!({ "asked": asked_text, "problem": e }).to_string(), 0),
    };
    let asked: Asked = serde_json::from_str(asked_text).unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let books = movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let store = Store::load(&root).unwrap_or_default();
    let ignored = sioul_core::state::MoneyState::load(&sioul_core::state::MoneyState::default_path()).ignored;
    let (areas, filter) = page_areas(hours);
    let query = moneyindex::MailQuery {
        from: day_of(&asked.from),
        to: day_of(&asked.to),
        address: some(&asked.address),
        // The money mail's page asks one account at most.
        account: asked.account.0.first().cloned(),
        budget: some(&asked.budget),
        tied: asked.tied,
        way: way_of(&asked.way),
        at_least: asked.at_least.filter(|a| *a > 0.0).map(Money::from),
        at_most: asked.at_most.filter(|a| *a > 0.0).map(Money::from),
        areas: Some(areas),
        kind: kind_of(&asked.kind),
        text: asked.text.clone(),
        page: asked.page,
    };
    let page = moneyindex::history(&config, &books, &mail_rules(&books.ledger), &store, &ignored, &query, fill);
    let mut out = choices(&books.ledger);
    out["asked"] = j!(asked_text);
    out["rows"] = page.rows.iter().map(|r| mail_row(&books.ledger, r, today)).collect();
    out["page"] = j!(page.page);
    out["more"] = j!(page.more);
    out["waiting"] = j!(if page.waiting > 0 { say("money-mail-waiting", &[("count", page.waiting.to_string())]) } else { String::new() });
    out["chips"] = j!(chips(&books.ledger, &asked, today));
    out["filter"] = serde_json::to_value(&filter).unwrap_or(Value::Null);
    out["addresses"] = moneyindex::addresses(&config).iter().map(|(id, _)| j!({ "id": id, "title": config.account(id).and_then(|a| a.address.clone()).unwrap_or_else(|| id.clone()) })).collect();
    (out.to_string(), page.waiting)
}

fn kind_of(kind: &str) -> Option<sioul_core::payments::PaymentKind> {
    use sioul_core::payments::PaymentKind;
    [PaymentKind::Received, PaymentKind::Paid, PaymentKind::Order, PaymentKind::Bill, PaymentKind::Refund].into_iter().find(|k| k.message_id().trim_start_matches("kind-") == kind)
}

/// The row a money mail act names: {key, domain, sender, subject, movement}.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MailNamed {
    key: String,
    domain: String,
    sender: String,
    subject: String,
    movement: String,
}

/// "Not a payment" on a money mail (design §5): this message, and mail of
/// its shape from its sender, no longer counted; said once on its row, with
/// Undo. Returns {said} or {problem}.
pub(crate) fn not_a_payment(qt: &QtThread, shared: &Arc<Shared>, named: &str) -> String {
    let named: MailNamed = serde_json::from_str(named).unwrap_or_default();
    let path = sioul_core::state::MoneyState::default_path();
    with_undo(qt, shared, vec![path.clone()], || {
        let mut state = sioul_core::state::MoneyState::load(&path);
        moneyindex::not_a_payment(&mut state.ignored, &named.key, some(&named.domain).as_deref(), &named.sender, &named.subject);
        state.save(&path)?;
        Ok(say("money-mail-not-counted", &[("sender", named.sender.clone())]))
    })
}

/// "Count it again": this message, and mail of its shape, counted again, with Undo.
pub(crate) fn count_again(qt: &QtThread, shared: &Arc<Shared>, named: &str) -> String {
    let named: MailNamed = serde_json::from_str(named).unwrap_or_default();
    let path = sioul_core::state::MoneyState::default_path();
    with_undo(qt, shared, vec![path.clone()], || {
        let mut state = sioul_core::state::MoneyState::load(&path);
        moneyindex::count_again(&mut state.ignored, some(&named.domain).as_deref(), &named.sender, &named.subject);
        state.ignored.remove(&named.key);
        state.save(&path)?;
        Ok(tr().text("money-mail-counted-again", None))
    })
}

/// The movements a money mail may be the same payment as: the same way,
/// within a month of its day, nearest first by day then amount; ten at most.
pub(crate) fn mail_candidates(day: &str, cents: i64) -> String {
    let Ok((config, root)) = folder() else { return "[]".into() };
    let today = sioul_core::zone::now().date();
    let books = movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let Some(day) = day_of(day) else { return "[]".into() };
    let way = if cents < 0 { Way::Out } else { Way::In };
    let near = |d: jiff::civil::Date| (d - day).get_days().abs();
    let mut list: Vec<&movements::Movement> = books.movements.iter().filter(|m| m.way == way && near(m.day) <= 31).collect();
    list.sort_by_key(|m| (near(m.day), (m.gross_or_net().cents() - cents).abs().min((m.sum.amount().cents() - cents).abs())));
    let rows: Vec<Value> = list.iter().take(10).map(|m| j!({ "key": m.steady_key(), "label": moneyview::who(tr(), m), "date": moneyview::short_day(tr(), m.day), "amount": moneylist::signed(tr(), m.sum.amount()) })).collect();
    Value::Array(rows).to_string()
}

/// "The same as…" from a money mail: the mail joined to that movement, by
/// your hand, in the store; with Undo.
pub(crate) fn mail_same(qt: &QtThread, shared: &Arc<Shared>, key: &str, movement: &str) -> String {
    let (_, root) = match folder() {
        Ok(found) => found,
        Err(e) => return problem(e),
    };
    let (key, movement) = (key.to_string(), movement.to_string());
    with_undo(qt, shared, money_files(&root), || {
        Store::edit(&root, |edit| edit.link(&movement, &key, "hand", None))?;
        movements::said();
        Ok(tr().text("money-mail-joined-now", None))
    })
}

/// "Not the same" from a money mail: the mail kept apart from the movement
/// it was joined to, or the payout that carried it; with Undo.
pub(crate) fn mail_not_same(qt: &QtThread, shared: &Arc<Shared>, named: &str) -> String {
    let (config, root) = match folder() {
        Ok(found) => found,
        Err(e) => return problem(e),
    };
    let named: MailNamed = serde_json::from_str(named).unwrap_or_default();
    let today = sioul_core::zone::now().date();
    let books = movements::books(&root, &sioul_core::words::Words::of(&config), today);
    let Some((m, _)) = moneylist::get(&books, &named.movement) else { return problem(tr().text("movement-gone", None)) };
    let other = m.steady_key().to_string();
    with_undo(qt, shared, money_files(&root), || {
        acts::not_same(&root, &named.key, &other)?;
        Ok(tr().text("money-mail-apart", None))
    })
}

// ---------------------------------------------------------------- the declaration

/// Whether there are books to show: an invoice issued, or a budget that declares.
fn books_exist(loaded: &sioul_core::books::Loaded) -> bool {
    !loaded.invoices.is_empty() || loaded.money.as_ref().is_some_and(|m| m.ledger.budgets.iter().any(receipts::declares))
}

/// The days the books show for `anchor`: the declaration's that holds it
/// (the first one may gather several periods), else its period.
fn books_days(loaded: &sioul_core::books::Loaded, anchor: jiff::civil::Date) -> (jiff::civil::Date, jiff::civil::Date, Option<sioul_core::books::declarations::Declaration>) {
    let declared = sioul_core::books::declarations::holding(&loaded.input(), anchor, tr());
    let (from, to) = declared.as_ref().map_or_else(|| sioul_core::books::period_of(loaded.settings.every, anchor), |d| (d.from, d.to));
    (from, to, declared)
}

/// The books over the declaration period that holds `anchor` (its quarter
/// or month; today's when not a day), as `sioul_core::books` makes them:
/// the declaration first (what to declare, by when, the contributions
/// estimated), the VAT summary of its days, the DES, the receipts book's
/// totals, the thresholds this year; then the book's rows (design §6). As
/// JSON: {budget, title, anchor, previous, next, sentences, marks, rows,
/// declares}: `marks`, the declaration and each DES of these days whose
/// period is over, with the day it was said "Declared" (`invoices::declared`).
/// The book holds every budget that declares and every invoice: `budget`
/// is said back as it was asked.
/// The sentence that says external invoices are not counted in the books,
/// naming where they come from ("Invoices from Pennylane are not counted
/// here."); none while there are none.
fn external_not_counted() -> Option<String> {
    let mut sources: Vec<String> = sioul_core::invoice::external::all_in(&sioul_core::invoice::folder()).into_iter().map(|r| sioul_core::extensions::category(&r.extension)).collect();
    sources.sort();
    sources.dedup();
    (!sources.is_empty()).then(|| say("books-external-not-counted", &[("sources", sources.join(", "))]))
}

pub(crate) fn declaration(budget: &str, anchor: &str) -> String {
    use sioul_core::books::{self, declarations, des, thresholds, vat};
    let today = sioul_core::zone::now().date();
    let loaded = crate::books::loaded(today);
    if !books_exist(&loaded) {
        return problem(tr().text("books-none", None));
    }
    let anchor = day_of(anchor).unwrap_or(today);
    let (from, to, declared) = books_days(&loaded, anchor);
    let input = loaded.input();
    let currency = loaded.settings.currency.clone();
    let book = books::book(&input, from, to, tr());
    // A setting that does not read is said first: what it would change is left aside meanwhile.
    let mut sentences = books::unread_sentences(tr(), &loaded.settings);
    if let Some(d) = &declared {
        sentences.extend(declarations::sentences(tr(), d, &currency));
    }
    let summaries = vat::between(&input, from, to);
    for s in &summaries {
        sentences.extend(vat::sentences(tr(), s, &currency));
    }
    if !summaries.is_empty() {
        sentences.push(tr().text("books-vat-files-nothing", None));
    }
    // External invoices (an extension's, issued at a service) are kept beside yours and never
    // counted here: said once, with where they come from.
    sentences.extend(external_not_counted());
    // "Declared": the declaration and each DES whose period is over, each with the day it was said.
    let mut marks: Vec<Value> = Vec::new();
    let said_on = |key: &str| loaded.declared.get(key).map(|d| books::long_day(tr(), *d)).unwrap_or_default();
    if let Some(d) = declared.as_ref().filter(|d| d.opens <= today) {
        let key = books::declaration_key(d);
        marks.push(j!({ "key": key, "what": say("books-mark-declaration", &[("period", declarations::period_name(tr(), d))]), "on": said_on(&key), "due": books::long_day(tr(), d.due) }));
    }
    for d in des::between(&input, from, to) {
        sentences.extend(des::sentences(tr(), &d, &currency));
        if d.opens <= today {
            let key = books::des_key(&d);
            marks.push(j!({ "key": key, "what": say("books-mark-des", &[("month", tr().month_year(d.month))]), "on": said_on(&key), "due": books::long_day(tr(), d.due) }));
        }
    }
    sentences.extend(books::sentences(tr(), &book));
    if anchor.year() == today.year() {
        sentences.extend(thresholds::watch(&input, today, tr()).iter().map(|w| thresholds::sentence(tr(), w, &currency)));
    }
    let shift = |d: jiff::civil::Date, days: i64| d.checked_add(jiff::Span::new().days(days)).unwrap_or(d);
    let unknown = tr().text("receipts-gross-unknown", None);
    let rows: Vec<Value> = book
        .rows
        .iter()
        .map(|x| {
            let gross = match (x.amount, &x.foreign) {
                (Some(a), _) => tr().money_in(Money(a), &currency),
                (None, Some((m, code))) => tr().money_in(Money(*m), code),
                (None, None) => unknown.clone(),
            };
            j!({
                "day": moneyview::short_day(tr(), x.day),
                "client": x.client,
                "invoice": x.invoice,
                "nature": books::nature_words(tr(), &x.nature),
                "means": if x.cash { format!("{} ({})", x.means, tr().text("books-cash", None)) } else { x.means.clone() },
                "gross": gross,
                "without": x.without_tax.filter(|w| Some(*w) != x.amount).map(|w| say("books-row-without", &[("amount", tr().money_in(Money(w), &currency))])).unwrap_or_default(),
                "known": x.amount.is_some(),
                "address": x.address,
            })
        })
        .collect();
    let title = match &declared {
        Some(d) => declarations::period_name(tr(), d),
        None => book.totals.first().map(|t| books::total_name(tr(), t)).unwrap_or_default(),
    };
    j!({
        "budget": budget,
        "title": title,
        "anchor": anchor.to_string(),
        "previous": shift(from, -1).to_string(),
        "next": if to < today { shift(to, 1).to_string() } else { String::new() },
        "sentences": sentences,
        "marks": marks,
        "rows": rows,
        "declares": [j!({ "id": budget, "title": tr().text("books-for-the-books", None) })],
    })
    .to_string()
}

/// "Save the receipts register…": the receipts book of the days the
/// declaration view shows for `anchor`, written as CSV into `folder`, a
/// folder you chose; its page to print, and where its PDF goes beside it
/// (the window prints it as it prints invoices). Returns {csv, pdf, html,
/// folder} or {error}.
pub(crate) fn save_receipts(_budget: &str, anchor: &str, folder_chosen: &str) -> String {
    let refused = |e: String| j!({ "error": e }).to_string();
    let today = sioul_core::zone::now().date();
    let loaded = crate::books::loaded(today);
    if !books_exist(&loaded) {
        return refused(tr().text("books-none", None));
    }
    let (from, to, _) = books_days(&loaded, day_of(anchor).unwrap_or(today));
    let book = sioul_core::books::book(&loaded.input(), from, to, tr());
    let dir = PathBuf::from(folder_chosen);
    if !dir.present_dir() {
        return refused(say("invoice-not-written", &[("path", folder_chosen.to_string())]));
    }
    let name = say("books-file-name", &[("from", from.to_string()), ("to", to.to_string())]);
    let csv_path = dir.join(format!("{name}.csv"));
    if let Err(e) = save_csv(&csv_path, &sioul_core::books::csv(tr(), &book)) {
        return refused(say("invoice-not-written", &[("path", format!("{} ({e})", csv_path.display()))]));
    }
    let who = loaded.settings.invoice.name.trim().to_string();
    let who = if who.is_empty() { tr().text("books-name", None) } else { who };
    j!({
        "csv": csv_path.display().to_string(),
        "pdf": dir.join(format!("{name}.pdf")).display().to_string(),
        "html": sioul_core::books::html(tr(), &book, &who),
        "folder": dir.display().to_string(),
    })
    .to_string()
}

/// The register's spreadsheet, where you chose: no item of any calendar.
fn save_csv(path: &Path, csv: &str) -> std::io::Result<()> {
    crate::files::write(path, csv)
}

// ---------------------------------------------------------------- the phone's background step

/// The phone's background step (design phase 3): a few hundred messages
/// more read for money each step, after its mail, so that From mail opens
/// on what is already found; the rest at the next steps.
pub(crate) fn background_step(config: &sioul_core::config::Config) {
    // Budgets switched off (Settings ▸ Features, docs/features.md): no mail read for money.
    if !sioul_core::features::on(config, sioul_core::features::Feature::Budgets) {
        return;
    }
    let Some(root) = config.records_root() else { return };
    let ledger = sioul_core::budget::Ledger::load(&root).unwrap_or_default();
    let reader = moneyindex::Reader::new(&mail_rules(&ledger), &sioul_core::words::Words::of(config));
    let _ = sioul_core::mailpass::every(&reader, &moneyindex::addresses(config), FIRST_FILL);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The filters in use, in words, each with its id for its ×; an amount
    /// as the core says amounts; none when nothing is asked.
    #[test]
    fn the_filters_in_use_are_said_in_words() {
        let ledger: sioul_core::budget::Ledger = toml::from_str("[[budget]]\nid = 'work'\ntitle = 'Work'\nperiod = 'month'\n[[bank_account]]\nid = 'main'\ntitle = 'My bank'\n").unwrap();
        let today: jiff::civil::Date = "2026-11-05".parse().unwrap();
        assert!(chips(&ledger, &Asked::default(), today).is_empty());
        let asked = Asked { account: "main".into(), budget: "work".into(), way: "in".into(), from: "2026-10-01".into(), to: "2026-10-31".into(), at_least: Some(50.0), told_by: vec!["bank".into()], ..Asked::default() };
        let said: Vec<(String, String)> = chips(&ledger, &asked, today).iter().map(|c| (c["id"].as_str().unwrap().to_string(), c["words"].as_str().unwrap().to_string())).collect();
        let ids: Vec<&str> = said.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["account", "budget", "way", "days", "amount", "told"]);
        assert_eq!(said[0].1, "My bank");
        assert_eq!(said[1].1, "Work");
        assert!(said[4].1.contains("50"), "{said:?}");
        assert!(said.iter().all(|(_, words)| !words.is_empty() && !words.contains("movements-")), "{said:?}");
        // Several accounts ticked: one chip naming them all, read from a list as the page now asks.
        let several: Asked = serde_json::from_str(r#"{"account": ["main", "other"]}"#).unwrap();
        let said = chips(&ledger, &several, today);
        assert_eq!((said.len(), said[0]["words"].as_str()), (1, Some("My bank · other")));
    }

    /// An amount the card sends: none for nothing, signed as typed.
    #[test]
    fn the_cards_amounts_are_signed() {
        assert_eq!(money_of(&j!(0)), None);
        assert_eq!(money_of(&j!(-52.3)), Some(Money(-5230)));
    }
}

/// The budgets' mail rules the money mail reads: the budgets' file's and the
/// rules' list's that propose (`budget::mail_rules_at`). A list that cannot
/// be read leaves the file's alone; the status line says it after a fetch
/// (`rules_unread_once`).
pub(crate) fn mail_rules(ledger: &sioul_core::budget::Ledger) -> Vec<sioul_core::budget::MailRule> {
    let (rules, unread) = sioul_core::budget::mail_rules_at(ledger, &sioul_core::wiring::store::path());
    if let Some(e) = unread {
        eprintln!("sioul: the money mail without the rules' list: {e}");
    }
    rules
}

/// Said once in a run, after a fetch, for someone with budgets: the rules'
/// list cannot be read, so the rules that propose a budget's line from mail
/// propose nothing until it reads again. Said again if it fails again
/// after reading.
fn rules_unread_once(ledger: &sioul_core::budget::Ledger) -> Option<String> {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ledger.budgets.is_empty() || sioul_core::wiring::store::Rules::load(&sioul_core::wiring::store::path()).is_ok() {
        SAID.store(false, std::sync::atomic::Ordering::Relaxed);
        return None;
    }
    (!SAID.swap(true, std::sync::atomic::Ordering::Relaxed)).then(|| tr().text("budget-mail-rules-unread", None))
}

/// What the fold of the budgets' mail rules after a fetch says, once, and
/// what it did, for its Undo in the status line (`unfold_mail_rules`).
#[derive(Debug, Default)]
pub(crate) struct BudgetFold {
    pub(crate) said: Option<String>,
    pub(crate) folded: Option<sioul_core::wiring::migrate::FoldedMail>,
}

/// The budgets' mail rules folded into the rules' list, once every device
/// that shares your rules runs the rules' phase 10 (`share::mail_rules_as_rules`;
/// no sharing, at once): each then proposes its line as before, from the
/// rules, and is changed on its budget or the Rules page. Said once, the time
/// it is done, with what it did for its Undo; none else. A mail rule kept
/// in the file by your choice (`stays`) is not folded (`migrate::mail_rules_placed`).
pub(crate) fn fold_mail_rules_when_ready(config: &sioul_core::config::Config) -> BudgetFold {
    let Some(root) = config.records_root() else { return BudgetFold::default() };
    let Ok(ledger) = sioul_core::budget::Ledger::load(&root) else { return BudgetFold::default() };
    if let Some(unread) = rules_unread_once(&ledger) {
        return BudgetFold { said: Some(unread), folded: None };
    }
    // Only what the fold would take asks the sharing: a mail rule without a
    // condition stays in the file for good, and must not make every fetch
    // read every device's entry; nor one kept there by your choice.
    if sioul_core::wiring::migrate::mail_rules_placed(&ledger).is_empty() || !crate::share::mail_rules_as_rules() {
        return BudgetFold::default();
    }
    match sioul_core::wiring::migrate::fold_mail_rules(&root, &sioul_core::wiring::store::path(), true, jiff::Timestamp::now().as_second()) {
        Ok(Some(folded)) => {
            sioul_core::changes::said(sioul_core::changes::Kind::Rules);
            BudgetFold { said: Some(tr().text("budget-mail-rules-folded", None)), folded: Some(folded) }
        }
        Ok(None) => BudgetFold::default(),
        Err(e) => {
            eprintln!("sioul: budgets' mail rules into rules: {e}");
            BudgetFold::default()
        }
    }
}

/// A fold of the budgets' mail rules taken back (the Undo of its line):
/// each mail rule back in the budgets' file as it was, kept there until its
/// budget's card lets it fold again, while the rules standing for them are
/// as the fold left them (`migrate::unfold_mail_rules`). What went wrong, in
/// words; "" when it was done.
pub(crate) fn unfold_mail_rules(folded: &sioul_core::wiring::migrate::FoldedMail) -> String {
    let Some(root) = load_config().records_root() else { return tr().text("undo-too-late", None) };
    match sioul_core::wiring::migrate::unfold_mail_rules(&root, &sioul_core::wiring::store::path(), folded) {
        Ok(_) => String::new(),
        Err(e) if e.starts_with("undo-") || e.starts_with("rules-") => tr().text(&e, None),
        Err(e) => {
            eprintln!("sioul: budgets' mail rules back into their file: {e}");
            e
        }
    }
}

/// A budget's mail rules kept in its file by your choice (the fold's Undo)
/// made rules again, from its card: the mark taken off them
/// (`budget::let_mail_rules_fold`), then this budget's alone folded at once
/// when every device that shares your rules runs phase 10
/// (`migrate::fold_mail_rules_of`), else at a fetch once they do. What it
/// did, said, and its Undo (the rules made taken back and the mark put back,
/// this budget's alone). Words to say; "" when the budget keeps none.
pub(crate) fn fold_budget_mail(qt: &QtThread, shared: &Arc<Shared>, budget: &str) -> String {
    let Some(root) = load_config().records_root() else { return String::new() };
    let ledger_path = root.join(sioul_core::budget::LEDGER);
    let let_go = match sioul_core::budget::let_mail_rules_fold(&ledger_path, budget) {
        Ok(origins) if origins.is_empty() => return String::new(),
        Ok(origins) => origins,
        Err(e) => return e,
    };
    let open = crate::share::mail_rules_as_rules();
    let folded = match sioul_core::wiring::migrate::fold_mail_rules_of(&root, &sioul_core::wiring::store::path(), open, jiff::Timestamp::now().as_second(), Some(budget)) {
        Ok(folded) => folded,
        Err(e) => {
            eprintln!("sioul: budgets' mail rules into rules: {e}");
            None
        }
    };
    let line = tr().text(if folded.is_some() { "budget-mail-made-rules" } else { "budget-mail-rules-wait" }, None);
    crate::mail::offer_back(qt, shared, line, move |_, _| {
        if let Some(folded) = folded.as_ref() {
            return unfold_mail_rules(folded);
        }
        let Some(root) = load_config().records_root() else { return String::new() };
        match sioul_core::budget::keep_mail_rules(&root.join(sioul_core::budget::LEDGER), &let_go) {
            Ok(_) => String::new(),
            Err(e) => e,
        }
    });
    String::new()
}

#[cfg(test)]
mod card_tests {
    use super::*;

    fn day(year: i16, month: i8, day: i8) -> jiff::civil::Date {
        jiff::civil::date(year, month, day)
    }

    /// What was paid, typed without its sign on money out, takes the amount's sign: on −50 €,
    /// « 52 » is −52, made or changed, never « figures that do not add up » (review 51–53
    /// R5153-6); typed with a sign the other way, the same.
    #[test]
    fn what_was_paid_takes_the_amount_s_sign() {
        assert_eq!(gross_signed(&j!(52.0), Some(-50.0)), j!(-52.0));
        assert_eq!(gross_signed(&j!(-52.0), Some(-50.0)), j!(-52.0));
        assert_eq!(gross_signed(&j!(-103.0), Some(100.0)), j!(103.0));
        assert_eq!(gross_signed(&j!(103.0), Some(100.0)), j!(103.0));
        assert_eq!(gross_signed(&Value::Null, Some(-50.0)), Value::Null, "nothing typed");
        assert_eq!(gross_signed(&j!(52.0), None), j!(52.0), "no amount to follow");
        let new = new_of(&j!({ "who": "Shop", "amount": -50.0, "gross": 52.0, "budgets": "home" }), day(2026, 12, 25));
        assert_eq!((new.gross, new.net), (Some(Money::from(-52.0)), Some(Money::from(-50.0))));
        let code = include_str!("ledger.rs").split("#[cfg(test)]").next().unwrap();
        let change = code.split("pub(crate) fn card_change(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(change.find("gross_signed(").unwrap() < change.find("change_of(").unwrap(), "{change}");
    }

    /// A payment made from a message, a letter or a text says so in its comment, named by its
    /// source (the message's subject, the letter's sender, the text's person), as « A payment… »
    /// wrote it; one made by hand, or tied only to a task, says « by hand » (review 51–53 R5153-3).
    #[test]
    fn a_payment_s_comment_names_its_source() {
        sioul_core::config::stand_ins_only();
        let today = day(2026, 12, 25);
        let date = || today.to_string();
        let named = |uri: &str| match uri {
            "mid:bill@example.org" => "Your December bill".to_string(),
            "sioul:letter/l1" => "Family allowance office".to_string(),
            "sioul:text/t1" => "+33100000000".to_string(),
            _ => "?".to_string(),
        };
        let of = |ties: Value| origin_of(&j!({ "who": "X", "amount": -12.5, "ties": ties }), today, named);
        assert_eq!(of(j!(["mid:bill@example.org"])), say("payment-origin-mail", &[("title", "Your December bill".into()), ("date", date())]));
        assert_eq!(of(j!(["sioul:task/t9", "sioul:letter/l1"])), say("payment-origin-letter", &[("title", "Family allowance office".into()), ("date", date())]), "the first source, past a task");
        assert_eq!(of(j!(["sioul:text/t1"])), say("payment-origin-text", &[("title", "+33100000000".into()), ("date", date())]));
        assert_eq!(of(j!(["sioul:task/t9"])), say("budget-origin-hand", &[("date", date())]));
        assert_eq!(origin_of(&j!({ "who": "X" }), today, named), say("budget-origin-hand", &[("date", date())]));
        let code = include_str!("ledger.rs").split("#[cfg(test)]").next().unwrap();
        let make = code.split("pub(crate) fn card_make(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(make.contains("origin_of(record"), "{make}");
    }

    /// A new movement's line in French and in English (card-unity step 11, side cards §2.3):
    /// who, the amount signed as typed, its day from the line's end; a day and month without
    /// the year is the last one that came; « tomorrow » stays ahead; no amount, none.
    #[test]
    fn a_movement_s_line_is_read_in_both_languages() {
        let words = sioul_core::words::Words::builtin();
        let w = &words.capture;
        let today = day(2026, 12, 25);
        let yesterday = ["hier".to_string(), "yesterday".to_string()];
        assert_eq!(line_of(w, &yesterday, "Boulangerie −12,40 hier", today), ("Boulangerie".to_string(), Some(-12.4), Some(day(2026, 12, 24))));
        assert_eq!(line_of(w, &yesterday, "Bakery -12.40 yesterday", today), ("Bakery".to_string(), Some(-12.4), Some(day(2026, 12, 24))));
        assert_eq!(line_of(w, &yesterday, "Loyer −650 € 1/12", today), ("Loyer".to_string(), Some(-650.0), Some(day(2026, 12, 1))), "the last 1 December, not the next");
        assert_eq!(line_of(w, &yesterday, "Salary 1 200,50 tomorrow", today), ("Salary".to_string(), Some(1200.5), Some(day(2026, 12, 26))));
        assert_eq!(line_of(w, &yesterday, "Coffee", today), ("Coffee".to_string(), None, None));
        assert_eq!(line_of(w, &yesterday, "12,40", today), ("12,40".to_string(), Some(12.4), None), "who is never read away whole");
    }

    /// An amount as typed, in French and in English; a fee as a line of its card and back.
    #[test]
    fn a_fee_is_a_line_of_its_card_and_back() {
        sioul_core::config::stand_ins_only();
        assert_eq!((amount_typed("1 200,50 €"), amount_typed("1,234.50"), amount_typed("−12,40"), amount_typed("+1200")), (Some(1200.5), Some(1234.5), Some(-12.4), Some(1200.0)));
        assert_eq!((amount_typed("24/12"), amount_typed("hier"), amount_typed("0")), (None, None, None));
        let fee = fee_of_line(&fee_line("bank", 1.2, "EUR")).unwrap();
        assert_eq!((fee.kind, fee.amount, fee.from), (FeeKind::Bank, Money::from(1.2), FeeFrom::Hand));
        // Two decimals, a whole fee too, read back the same (review 55–56 R56-1).
        assert!(fee_line("bank", 1.0, "EUR").ends_with(&tr().money_cents(Money::from(1.0))), "{}", fee_line("bank", 1.0, "EUR"));
        assert_eq!(fee_of_line(&fee_line("commission", 1.0, "EUR")).map(|f| (f.kind, f.amount)), Some((FeeKind::Commission, Money::from(1.0))));
        assert_eq!(fee_of_line("commission 2,50").map(|f| (f.kind, f.amount)), Some((FeeKind::Commission, Money::from(2.5))));
        assert_eq!(fee_of_line("3").map(|f| f.kind), Some(FeeKind::Processor), "no kind named: the processor's");
        assert!(fee_of_line("no amount here").is_none());
    }

    /// A bank's movement on its card: its amount, its day, its account and whether it is to come
    /// are the bank's (`fixed`), with why (`says`); a line of yours keeps nothing; an estimated
    /// fee is Sioul's, never a line of the card. Every field of its sheet is read.
    #[test]
    fn a_bank_s_movement_keeps_its_amount_and_its_day() {
        sioul_core::config::stand_ins_only();
        let data = j!({ "who": "Bakery", "amount": -12.4, "day": "2026-12-24", "account": "main", "budgets": [{ "id": "home", "title": "Home", "amount": -12.4 }], "state": "done", "gross": null, "fees": [{ "kind": "bank", "amount": 0.5, "from": "hand", "about": false }, { "kind": "processor", "amount": 0.1, "from": "rule", "about": true }], "paid_on": null, "note": "" });
        let bank = card_of(&data, &["label", "gross", "fees", "paid_on", "note", "budget"], "The bank's");
        assert_eq!((bank["fixed"].clone(), bank["says"].clone()), (j!(["amount", "day", "account", "state"]), j!("The bank's")));
        assert_eq!((bank["budgets"].as_str(), bank["amount"].as_f64(), bank["state"].as_str(), bank["paid_on"].as_str()), (Some("home"), Some(-12.4), Some(""), Some("")));
        assert_eq!(bank["fees"].as_array().map(Vec::len), Some(1), "an estimate is Sioul's");
        let sheet = sioul_core::sheets::sheet("movement").unwrap();
        for spot in sheet.spots.iter().filter(|s| !s.only_new) {
            assert!(bank.get(spot.field).is_some(), "“{}” is read", spot.field);
            assert!(CARD_FIELDS.iter().any(|(card, _)| *card == spot.field), "“{}” is changed by its form's name", spot.field);
        }
        let planned = j!({ "who": "Rent", "amount": -650.0, "day": "2027-01-05", "budgets": [{ "id": "home" }], "state": "planned", "fees": [] });
        let line = card_of(&planned, &["label", "gross", "fees", "net", "day", "paid_on", "note", "budget", "planned", "account"], "");
        assert_eq!((line["fixed"].clone(), line["says"].clone(), line["state"].clone()), (j!([]), j!(""), j!("planned")));
    }

    /// What was paid in another currency is said in that currency on the card, never in euros,
    /// and kept as it was read, with why; the amount and the fees stay in the movement's own;
    /// what was paid in the movement's currency may change. On the real formatter, in both
    /// languages (review 55–56 R56-1).
    #[test]
    fn what_was_paid_in_another_currency_is_said_in_it() {
        sioul_core::config::stand_ins_only();
        let data = j!({ "who": "Client A", "amount": 44.12, "currency": "EUR", "day": "2026-12-20", "budgets": [{ "id": "work" }], "state": "done", "gross": 50.0, "gross_currency": "USD", "fees": [{ "kind": "processor", "amount": 1.0, "from": "export", "about": false }] });
        let all = ["label", "gross", "fees", "net", "day", "paid_on", "note", "budget", "planned", "account"];
        let card = card_of(&data, &all, "");
        assert_eq!((card["currency"].as_str(), card["gross_currency"].as_str()), (Some("EUR"), Some("USD")));
        assert_eq!(card["fixed"], j!(["gross"]), "kept as it was read");
        let why = say("movement-gross-other-currency", &[("currency", "USD".to_string())]);
        assert_eq!((card["says_of"]["gross"].as_str(), card["says"].as_str()), (Some(why.as_str()), Some(why.as_str())));
        assert!(why.contains("USD"), "{why}");
        assert_eq!(kept_why(&card, "gross").as_deref(), Some(why.as_str()));
        assert_eq!(kept_why(&card, "note"), None);
        let sheet = sioul_core::sheets::sheet("movement").unwrap();
        let spot = |field: &str| sheet.spots.iter().find(|s| s.field == field).unwrap();
        for lang in ["fr", "C"] {
            let tr = sioul_core::i18n::Translator::new(lang);
            let gross = crate::things::field_words(&tr, spot("gross"), &card, &j!({}));
            assert_eq!(gross, tr.money_cents_in(Money::from(50.0), "USD"), "{lang}");
            assert!(!gross.contains('€') && gross.contains("50"), "{lang}: {gross}");
            assert_eq!(crate::things::field_words(&tr, spot("amount"), &card, &j!({})), tr.money_cents(Money::from(44.12)), "{lang}");
        }
        assert!(card["fees"][0].as_str().unwrap().ends_with(&tr().money_cents(Money::from(1.0))), "{}", card["fees"][0]);
        // Paid in the movement's own currency: said in it, and it may change.
        let own = card_of(&j!({ "who": "Client B", "amount": 48.5, "currency": "EUR", "gross": 50.0, "gross_currency": null, "fees": [] }), &all, "");
        assert_eq!((own["gross_currency"].as_str(), own["fixed"].clone(), own["says"].as_str()), (Some("EUR"), j!([]), Some("")));
        assert_eq!(kept_why(&own, "gross"), None);
        let fr = sioul_core::i18n::Translator::new("fr");
        assert_eq!(crate::things::field_words(&fr, spot("gross"), &own, &j!({})), "50,00\u{a0}€");
        // A bank's line paid in another currency: its amount keeps the bank's words, what was paid its own.
        let bank = card_of(&data, &["label", "gross", "fees", "paid_on", "note", "budget"], "The bank's");
        assert_eq!(bank["fixed"], j!(["amount", "day", "account", "state", "gross"]));
        assert_eq!((kept_why(&bank, "amount").as_deref(), kept_why(&bank, "gross").as_deref()), (Some("The bank's"), Some(why.as_str())));
        // The card's writer asks first what the card keeps.
        let code = include_str!("ledger.rs").split("#[cfg(test)]").next().unwrap();
        let change = code.split("pub(crate) fn card_change(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(change.find("kept_why(").unwrap() < change.find("acts::change(").unwrap(), "{change}");
    }

    /// One field of the card is one change of that field alone, as the form's: an amount never
    /// emptied, a day that reads, « what was paid » and « paid another day » taken back to
    /// none; « Se répète » makes, it never changes.
    #[test]
    fn one_field_of_the_card_is_one_change() {
        sioul_core::config::stand_ins_only();
        assert_eq!(change_of("amount", &j!(-12.4)).unwrap(), acts::Change { net: Some(Money::from(-12.4)), ..Default::default() });
        assert!(change_of("amount", &Value::Null).is_err(), "an amount is never emptied");
        assert_eq!(change_of("day", &j!("2026-12-24")).unwrap(), acts::Change { day: Some(day(2026, 12, 24)), ..Default::default() });
        assert!(change_of("day", &j!("hier")).is_err());
        assert_eq!(change_of("budgets", &j!("home")).unwrap().budget.as_deref(), Some("home"));
        assert_eq!((change_of("state", &j!("planned")).unwrap().planned, change_of("state", &j!("")).unwrap().planned), (Some(true), Some(false)));
        assert_eq!(change_of("gross", &Value::Null).unwrap().gross, Some(None), "what was paid: not known");
        assert_eq!(change_of("paid_on", &j!("")).unwrap().paid_on, Some(None), "paid on its own day");
        assert_eq!(change_of("who", &j!(" Bakery ")).unwrap().label.as_deref(), Some("Bakery"));
        assert_eq!(change_of("fees", &j!(["commission 2,50"])).unwrap().fees.map(|f| f.len()), Some(1));
        assert!(change_of("every", &j!("month")).is_err(), "« Se répète » makes, never changes");
    }

    /// A new movement is a line of its budget, tied as it is written (a message it comes from
    /// counts it once); said to repeat, a recurring payment on its day's day of the month.
    #[test]
    fn a_new_movement_is_a_line_or_a_recurring_payment() {
        sioul_core::config::stand_ins_only();
        let today = day(2026, 12, 25);
        let record = j!({ "who": "Bakery", "amount": -12.4, "day": "2026-12-24", "budgets": "home", "state": "", "fees": ["commission 0,40"], "ties": ["mid:a@example.org"] });
        let new = new_of(&record, today);
        assert_eq!((new.label.as_str(), new.net, new.budget.as_str(), new.day, new.planned), ("Bakery", Some(Money::from(-12.4)), "home", day(2026, 12, 24), false));
        assert_eq!((new.fees.len(), new.ties.clone()), (1, vec!["mid:a@example.org".to_string()]));
        assert_eq!(new_of(&j!({ "who": "Tea", "amount": -3.0, "budgets": "home" }), today).day, today, "today unless said");
        assert!(preset_of(&record, today).is_none(), "once");
        let mut monthly = record.clone();
        monthly["every"] = j!("month");
        let preset = preset_of(&monthly, today).unwrap();
        assert_eq!((preset.every.as_str(), preset.day, preset.month, preset.from.as_str(), preset.amount, preset.budget.as_str()), ("month", 24, None, "2026-12-24", -12.4, "home"));
        monthly["every"] = j!("year");
        assert_eq!(preset_of(&monthly, today).unwrap().month, Some(12));
        // How it is paid: by itself unless its card says by hand, or an estimate.
        let paid = |how: &str| {
            let mut record = monthly.clone();
            record["paying"] = j!(how);
            let preset = preset_of(&record, today).unwrap();
            (preset.by_hand, preset.estimate)
        };
        assert_eq!((paid(""), paid("by_hand"), paid("estimate")), ((false, false), (true, false), (false, true)));
        // Said on a movement that does not repeat: asked about, never dropped without a word.
        let alone = |every: &str, how: &str| paying_alone(&j!({ "who": "Rent", "amount": -500.0, "budgets": "home", "every": every, "paying": how }));
        assert_eq!((alone("", "estimate"), alone("", "by_hand"), alone("", ""), alone("month", "estimate"), paying_alone(&record)), (true, true, false, false, false));
        let make = include_str!("ledger.rs").split("fn card_make(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(make.find("if paying_alone(record)").unwrap() < make.find("preset_of(record").unwrap(), "before anything is written");
    }
}
