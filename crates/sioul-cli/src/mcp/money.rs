// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Money movements for agents (design §3.3, docs/mcp.md): the full ledger
//! with the window's filters (`movements`), one movement in full
//! (`get_movement`), and the window's own acts (`movements::acts`): one made
//! (`add_movement`), changed (`update_movement`), removed by its kind
//! (`delete_movement`), two said the same payment or not (`same_movement`).
//! These write records, never payments: nothing moves money.
//!
//! Their gate is the `budgets` tool's (`read::open_ledger`): money is seen
//! and written only in budgets opened to agents, a movement in no budget
//! only while things outside projects are; account numbers and card numbers
//! masked. Each write is said in the window, with Undo, for as long as its
//! files stay as the agent left them (`agentwrites`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::{access, mask, read};
use crate::Session;
use serde_json::{Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::links::{self, Loaded};
use sioul_core::money::Money;
use sioul_core::moneylist::{self, Query, ToldBy};
use sioul_core::movements::{self, Books, Fee, FeeFrom, FeeKind, Movement, Way, acts};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The money an agent may see: the books, the budgets opened to agents,
/// the labels of lines kept from them, whether things outside projects are open.
struct Opened {
    root: PathBuf,
    books: Arc<Books>,
    ledger: sioul_core::budget::Ledger,
    open: BTreeSet<String>,
    kept_labels: BTreeSet<String>,
    outside: bool,
    consent: sioul_core::consent::Consent,
}

fn opened(s: &Session) -> Result<Opened, String> {
    let root = s.config.records_root().filter(|r| r.join(sioul_core::budget::LEDGER).present_file()).ok_or_else(|| s.tr.text("error-no-ledger", None))?;
    sioul_core::budget::Ledger::load(&root)?;
    let books = movements::books(&root, &sioul_core::words::Words::of(&s.config), sioul_core::zone::now().date());
    let consent = access::of(s, &Loaded::read(&s.config));
    let (ledger, _, kept_labels) = read::open_ledger(books.counted.clone(), &consent);
    let open = ledger.budgets.iter().map(|b| b.id.clone()).collect();
    Ok(Opened { root, books, ledger, open, kept_labels, outside: consent.outside, consent })
}

impl Opened {
    /// Whether an agent may see it: each of its budgets open, none of its lines kept; in no budget, while things outside projects are open.
    fn shows(&self, m: &Movement) -> bool {
        let budgets = m.place.budgets();
        !self.kept_labels.contains(&m.label) && if budgets.is_empty() { self.outside } else { budgets.iter().all(|b| self.open.contains(*b)) }
    }

    /// The movement an address names, when an agent may see it.
    fn find(&self, address: &str) -> Result<&Movement, String> {
        match moneylist::get(&self.books, address) {
            Some((m, _)) if self.shows(m) => Ok(m),
            Some(_) => Err(access::kept("This movement")),
            None => Err(format!("No movement “{}” here: movements gives their addresses (sioul:movement/…).", crate::one_line(address))),
        }
    }
}

/// The movements an agent may see, by address, as `movements` gives them
/// (`Opened::shows`): what a previewed rule may meet. None without books.
pub(super) fn shown_addresses(s: &Session) -> BTreeSet<String> {
    opened(s).map(|o| o.books.movements.iter().filter(|m| o.shows(m)).map(Movement::address).collect()).unwrap_or_default()
}

/// A movement's words and data, masked (account and card numbers).
fn shown(lines: Vec<String>, m: mask::Mask) -> Vec<String> {
    lines.iter().map(|l| mask::text_as(l, m)).collect()
}

/// A movement's data as an agent gets it: masked as text is, its account's
/// id too when a card named after its number gave it one (`bank::masked_name`).
fn movement_data(ledger: &sioul_core::budget::Ledger, m: &Movement, masked: mask::Mask) -> Value {
    let mut data = mask::json_as(moneylist::data(ledger, m), masked);
    if let Some(account) = data["account"].as_str().filter(|_| masked.numbers).map(sioul_core::bank::masked_name) {
        data["account"] = Value::String(account);
    }
    data
}

fn way_of(args: &Args) -> Result<Option<Way>, String> {
    Ok(match args.text("way")?.as_deref() {
        None => None,
        Some("in") => Some(Way::In),
        Some("out") => Some(Way::Out),
        Some("between") => Some(Way::Between),
        Some(other) => return Err(format!("“way” is in, out or between, not “{}”.", crate::one_line(other))),
    })
}

fn amount_of(args: &Args, name: &str) -> Result<Option<Money>, String> {
    Ok(args.decimal(name, -1e9, 1e9)?.map(Money::from_units))
}

/// The fees an agent gives: [{kind, amount}], each a cost.
fn fees_of(args: &Args) -> Result<Option<Vec<Fee>>, String> {
    let Some(raw) = args.raw("fees") else { return Ok(None) };
    let wrong = || "“fees” is a list of {kind, amount}: kind processor, commission, conversion, contributions or bank; amount a cost, without sign.".to_string();
    let items = raw.as_array().ok_or_else(wrong)?;
    items
        .iter()
        .map(|item| {
            let kind = item["kind"].as_str().unwrap_or("processor");
            let amount = item["amount"].as_f64().filter(|a| a.is_finite()).ok_or_else(wrong)?;
            Ok(Fee { kind: FeeKind::parse(kind), amount: Money::from_units(amount).abs(), from: FeeFrom::Hand, about: false })
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

/// The files an act may write, as they are before it.
fn before(root: &Path) -> Vec<(PathBuf, Option<String>)> {
    [root.join(sioul_core::budget::LEDGER), movements::Store::path(root)].into_iter().map(|p| {
        let text = crate::files::read_to_string(&p).ok();
        (p, text)
    }).collect()
}

/// Those it changed, for the window's Undo.
fn changed(before: Vec<(PathBuf, Option<String>)>) -> Vec<FileChange> {
    before.into_iter().map(|(path, was)| FileChange::of(&path, was)).filter(|f| f.before != f.after).collect()
}

/// The window's line: what the agent did, then its effect.
fn window_line(s: &Session, id: &str, pairs: &[(&str, String)], effect: &str) -> String {
    let line = s.say(id, pairs);
    if effect.is_empty() { line } else { format!("{line} {effect}") }
}

pub fn movements(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let today = sioul_core::zone::now().date();
    let told_by: Vec<ToldBy> = args.list("told_by")?.iter().map(|w| ToldBy::parse(w).ok_or_else(|| format!("“told_by” holds bank, mail, plan or hand, not “{}”.", crate::one_line(w)))).collect::<Result<_, _>>()?;
    let query = Query {
        from: args.date("from")?,
        to: args.date("to")?,
        account: args.text("account")?,
        accounts: Vec::new(),
        budget: args.text("budget")?,
        way: way_of(args)?,
        areas: args.text("area")?.as_deref().and_then(sioul_core::areas::Area::parse),
        at_least: amount_of(args, "at_least")?,
        at_most: amount_of(args, "at_most")?,
        text: args.text("search")?.unwrap_or_default(),
        told_by,
        page: args.number("page", 1, 1, 10_000)? as usize - 1,
    };
    let page = moneylist::query_in(&o.ledger, o.books.movements.iter().filter(|m| o.shows(m)), &query);
    // What the filters keep that is kept from agents: counted, never named.
    let kept = o.books.movements.iter().filter(|m| !o.shows(m) && moneylist::matches(&o.books.ledger, &query, m)).count();
    let mut lines: Vec<String> = Vec::new();
    if let Some(total) = &page.total {
        lines.push(moneylist::total_words(&s.tr, total));
    }
    for m in &page.movements {
        let mut row = shown(moneylist::row_words(&s.tr, &o.books.ledger, m, today), mask::of(s));
        row[0] = format!("{} ({})", row[0], m.address());
        lines.extend(row.into_iter().enumerate().map(|(i, l)| if i == 0 { l } else { format!("  {l}") }));
    }
    if page.movements.is_empty() {
        lines.push(s.tr.text("movements-none", None));
    }
    if page.more {
        lines.push(s.say("movements-more", &[("page", (page.page + 2).to_string())]));
    }
    lines.extend(access::left_out(kept));
    let rows: Vec<Value> = page.movements.iter().map(|m| movement_data(&o.books.ledger, m, mask::of(s))).collect();
    let total = page.total.map(|t| json!({ "gross": t.gross.cents() as f64 / 100.0, "net": t.net.cents() as f64 / 100.0 }));
    Ok(Answer { text: lines.join("\n"), data: json!({ "movements": rows, "page": page.page + 1, "more": page.more, "total": total, "kept_from_agents": kept }) })
}

pub fn get_movement(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let m = o.find(&args.needed("movement")?)?;
    let today = sioul_core::zone::now().date();
    let lines = shown(moneylist::detail_words(&s.tr, &o.books.ledger, m, today), mask::of(s));
    Ok(Answer { text: lines.join("\n"), data: movement_data(&o.books.ledger, m, mask::of(s)) })
}

pub fn add_movement(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let budget = args.needed("budget")?;
    if !o.open.contains(&budget) {
        return Err(if o.books.ledger.budgets.iter().any(|b| b.id == budget) { access::kept("This budget") } else { s.tr.text("movement-no-budget", None) });
    }
    let ties = args.list("ties")?;
    // Never tied to what is kept from agents, health kept from them included (`items::may_change`).
    if ties.iter().any(|t| !o.consent.allows(t) || o.consent.is_health(t)) {
        return Err(access::kept("What it would be tied to"));
    }
    let today = sioul_core::zone::now().date();
    let new = acts::New {
        label: args.needed_line("who")?,
        gross: amount_of(args, "gross")?,
        net: amount_of(args, "net")?,
        fees: fees_of(args)?.unwrap_or_default(),
        account: args.text("account")?,
        budget,
        day: args.date("on")?.ok_or("“on” is needed: its day, as 2026-11-05.")?,
        paid_on: args.date("paid_on")?,
        planned: args.flag("planned")?,
        note: args.body("note")?,
        ties,
    };
    let files = before(&o.root);
    let origin = s.say("movement-origin-agent", &[("date", today.to_string())]);
    let act = acts::make_for_agent(&o.root, &s.tr, &new, &origin, today)?;
    let amount = moneylist::signed(&s.tr, new.net.or(new.gross).unwrap_or_default());
    say_in_window(window_line(s, "agent-movement-made", &[("who", new.label.clone()), ("amount", amount)], &act.said), changed(files));
    Ok(Answer { text: [act.said.as_str(), act.address.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"), data: json!({ "movement": act.address, "said": act.said }) })
}

pub fn update_movement(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let address = args.needed("movement")?;
    let m = o.find(&address)?.clone();
    if let Some(budget) = args.text("budget")?
        && !o.open.contains(&budget)
    {
        return Err(if o.books.ledger.budgets.iter().any(|b| b.id == budget) { access::kept("This budget") } else { s.tr.text("movement-no-budget", None) });
    }
    let gross = match args.raw("gross") {
        Some(Value::String(t)) if t.trim() == "none" => Some(None),
        Some(_) => Some(amount_of(args, "gross")?),
        None => None,
    };
    let paid_on = match args.raw("paid_on") {
        Some(Value::String(t)) if t.trim() == "none" => Some(None),
        Some(_) => Some(args.date("paid_on")?),
        None => None,
    };
    let change = acts::Change {
        label: args.line("who")?,
        gross,
        fees: fees_of(args)?,
        net: amount_of(args, "net")?,
        day: args.date("on")?,
        paid_on,
        note: if args.has("note") { Some(args.body("note")?) } else { None },
        budget: args.text("budget")?,
        planned: if args.has("planned") { Some(args.flag("planned")?) } else { None },
        account: args.text("account")?,
    };
    // Its parts between budgets, as the money page's split writes them (`acts::move_to`): each budget open to agents.
    let parts = parts_of(args)?;
    if let Some(parts) = &parts {
        if let Some((budget, _)) = parts.iter().find(|(b, _)| !o.open.contains(b)) {
            return Err(if o.books.ledger.budgets.iter().any(|b| &b.id == budget) { access::kept("This budget") } else { s.tr.text("movement-no-budget", None) });
        }
        if change.budget.is_some() {
            return Err("Give “budget” (one budget) or “parts” (several), not both.".into());
        }
    }
    let today = sioul_core::zone::now().date();
    let files = before(&o.root);
    let origin = s.say("movement-origin-agent", &[("date", today.to_string())]);
    let words = sioul_core::words::Words::of(&s.config);
    if let Some(parts) = parts {
        acts::move_to(&o.root, &words, &m, &movements::Place::Parts(parts))?;
    }
    let act = if change == acts::Change::default() { acts::Act { address: address.clone(), said: String::new() } } else { acts::change(&o.root, &words, &s.tr, &address, &change, &origin, today)? };
    say_in_window(window_line(s, "agent-movement-changed", &[("who", mask::text(&m.label))], &act.said), changed(files));
    Ok(Answer { text: act.said.clone(), data: json!({ "movement": act.address, "said": act.said }) })
}

/// The parts an agent gives a movement: [{budget, amount}], two at least, each signed as the movement.
fn parts_of(args: &Args) -> Result<Option<Vec<(String, Money)>>, String> {
    let Some(raw) = args.raw("parts") else { return Ok(None) };
    let wrong = || "“parts” is a list of {budget, amount}, two at least, each amount signed as the movement.".to_string();
    let items = raw.as_array().filter(|a| a.len() >= 2).ok_or_else(wrong)?;
    items
        .iter()
        .map(|item| {
            let budget = item["budget"].as_str().map(str::trim).filter(|b| !b.is_empty()).ok_or_else(wrong)?;
            let amount = item["amount"].as_f64().filter(|a| a.is_finite()).ok_or_else(wrong)?;
            Ok((budget.to_string(), Money::from_units(amount)))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

pub fn delete_movement(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let address = args.needed("movement")?;
    let m = o.find(&address)?.clone();
    let today = sioul_core::zone::now().date();
    let files = before(&o.root);
    let act = acts::remove(&o.root, &sioul_core::words::Words::of(&s.config), &s.tr, &address, today)?;
    say_in_window(window_line(s, "agent-movement-removed", &[("who", mask::text(&m.label))], &act.said), changed(files));
    Ok(Answer { text: act.said.clone(), data: json!({ "movement": act.address, "said": act.said }) })
}

pub fn same_movement(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let (a, b) = (o.find(&args.needed("movement")?)?.clone(), o.find(&args.needed("other")?)?.clone());
    if a.steady_key() == b.steady_key() {
        return Err("A movement is the same as itself.".into());
    }
    let same = if args.has("same") { args.flag("same")? } else { true };
    let files = before(&o.root);
    let words = sioul_core::words::Words::of(&s.config);
    if same {
        acts::same(&o.root, &words, &a, &b)?;
    } else {
        acts::not_same(&o.root, a.steady_key(), b.steady_key())?;
    }
    movements::said();
    let pairs = [("who", mask::text(&a.label)), ("other", mask::text(&b.label))];
    let line = s.say(if same { "agent-movement-same" } else { "agent-movement-apart" }, &pairs);
    say_in_window(line.clone(), changed(files));
    Ok(Answer { text: line, data: json!({ "movement": a.address(), "other": b.address(), "same": same }) })
}

/// Messages read for money in one call at most: a first index goes on at the next.
const MAIL_FILL: usize = 2000;

pub fn money_mail(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let store = movements::Store::load(&o.root).unwrap_or_default();
    let ignored = sioul_core::state::MoneyState::load(&sioul_core::state::MoneyState::default_path()).ignored;
    let kind = args.text("kind")?.as_deref().map(crate::money::kind_of).transpose()?;
    let query = sioul_core::moneyindex::MailQuery {
        from: args.date("from")?,
        to: args.date("to")?,
        address: args.text("address")?,
        account: args.text("account")?,
        budget: args.text("budget")?,
        tied: if args.has("tied") { Some(args.flag("tied")?) } else { None },
        way: way_of(args)?,
        at_least: amount_of(args, "at_least")?,
        at_most: amount_of(args, "at_most")?,
        areas: args.text("area")?.as_deref().and_then(sioul_core::areas::Area::parse),
        kind,
        text: args.text("search")?.unwrap_or_default(),
        page: args.number("page", 1, 1, 10_000)? as usize - 1,
    };
    let page = sioul_core::moneyindex::history(&s.config, &o.books, &crate::mail_rules(&o.books.ledger), &store, &ignored, &query, MAIL_FILL);
    // A message reaches the agent as mail does (its account, its projects), and its movement's budgets as money does.
    // Each with the start of its words, its file read once.
    let allowed = |row: &sioul_core::moneyindex::MailRow| {
        let id = links::id_of(&row.key);
        let read = sioul_core::maildir::read_with_words(&row.path);
        let open = o.consent.allows_mail(Some(&id), read.as_ref().map(|(card, _)| card)) && row.budgets.iter().all(|b| o.open.contains(b));
        (open, read.map(|(_, words)| words).unwrap_or_default())
    };
    let (rows, kept): (Vec<_>, Vec<_>) = page.rows.into_iter().map(|row| (allowed(&row), row)).partition(|((open, _), _)| *open);
    // Each subject as mail gives it to agents (`mask::message`, with what its text says): a code in it hidden,
    // and a row found only by the digits of what is hidden left out, as `search_mail` finds nothing by them.
    let looked = sioul_core::words::Words::of(&s.config);
    let fold = |text: &str| sioul_core::text::fold(text).into_iter().collect::<String>();
    let asked: Vec<String> = query.text.split_whitespace().map(fold).collect();
    let rows: Vec<sioul_core::moneyindex::MailRow> = rows
        .into_iter()
        .map(|((_, excerpt), r)| {
            let subject = mask::message_as(&looked, &r.subject, &excerpt, mask::of(s)).0;
            sioul_core::moneyindex::MailRow { subject, ..r }
        })
        // Words with digits must be found in what is shown: an amount, a reference, never a hidden code.
        .filter(|r| {
            let amount = r.amount.map(|a| a.cents().abs()).map(|c| format!("{}.{:02} {},{:02}", c / 100, c % 100, c / 100, c % 100)).unwrap_or_default();
            let shown = fold(&format!("{} {} {} {amount}", r.who, r.sender, r.subject));
            asked.iter().filter(|w| w.chars().any(|c| c.is_ascii_digit())).all(|w| shown.contains(w.as_str()))
        })
        .collect();
    let mut lines: Vec<String> = Vec::new();
    for row in &rows {
        let words = shown(sioul_core::moneyindex::row_words(&s.tr, &o.books.ledger, row), mask::of(s));
        lines.push(format!("{} ({})", words[0], row.key));
        lines.extend(words[1..].iter().map(|l| format!("  {l}")));
    }
    if rows.is_empty() {
        lines.push(s.tr.text("money-mail-none", None));
    }
    if page.more {
        lines.push(s.say("movements-more", &[("page", (page.page + 2).to_string())]));
    }
    if page.waiting > 0 {
        lines.push(s.tr.text("money-mail-waiting", None));
    }
    lines.extend(access::left_out(kept.len()));
    let masked = mask::of(s);
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            mask::json_as(
                json!({
                "message": r.key,
                "address": r.address,
                "date": r.date.to_string(),
                "kind": r.kind,
                "who": r.who,
                "sender": r.sender,
                "subject": r.subject,
                "amount": r.amount.map(|a| a.cents() as f64 / 100.0),
                "currency": r.currency,
                "fee": r.fee.map(|a| a.cents() as f64 / 100.0),
                "became": r.became,
                "words": sioul_core::moneyindex::became_words(&s.tr, &o.books.ledger, r, &r.sender),
                }),
                masked,
            )
        })
        .collect();
    Ok(Answer { text: lines.join("\n"), data: json!({ "mail": data, "page": page.page + 1, "more": page.more, "still_reading": page.waiting > 0, "kept_from_agents": kept.len() }) })
}
