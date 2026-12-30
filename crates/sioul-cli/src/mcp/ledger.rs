// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The budgets' file, record by record, for agents (the standing rule of 12
//! December 2026; docs/mcp.md, "Every field"): budgets, recurring payments,
//! reserves, bank accounts and the rules for their movements, each read whole (`money_records`, every
//! field of its table, `sioul_core::fields`), changed (`update_money_record`)
//! or made (`add_money_record`) through the writers the window's cards use:
//! `budget::save_budget`, `budget::change_preset` and `record_preset`,
//! `accounts::save_reserve`, `accounts::save_bank_account`, `accounts::save_split`. Each write is
//! said in the window with Undo. These are records, never payments: nothing
//! moves money.
//!
//! The gate is the money tools': a budget open to agents (`read::open_ledger`),
//! a recurring payment of an open budget tied to no closed project; a
//! reserve and a bank account by their own ties: open while every project
//! they name is, else as things in no project are.

#[allow(unused_imports)]
use crate::files::Probe as _;
use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::{access, fields, mask, read};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::budget::{self, Ledger};
use sioul_core::consent::Consent;
use sioul_core::fields::{self as table, Access};
use sioul_core::links::{self, Kind, Loaded};
use std::path::PathBuf;

/// The records of the budgets' file: each kind's table, its list in the file, and its words.
pub(super) const KINDS: &[(&str, &str, &str)] = &[("budget", "budget", "budget"), ("recurring", "preset", "recurring payment"), ("reserve", "reserve", "reserve"), ("money-account", "bank_account", "bank account"), ("bank-rule", "split", "bank rule")];

/// The budgets' file as an agent may reach it.
struct Opened {
    path: PathBuf,
    /// The file as it reads.
    file: Ledger,
    /// The file's own tables, as written.
    raw: toml::Table,
    /// The budgets open to agents.
    open: std::collections::BTreeSet<String>,
    consent: Consent,
}

fn opened(s: &Session) -> Result<Opened, String> {
    let root = s.config.records_root().filter(|r| r.join(budget::LEDGER).present_file()).ok_or_else(|| s.tr.text("error-no-ledger", None))?;
    let path = root.join(budget::LEDGER);
    let file = Ledger::load(&root)?;
    let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw: toml::Table = text.parse().map_err(|e| format!("The budgets' file does not read: {e}"))?;
    let consent = access::of(s, &Loaded::read(&s.config));
    let (shown, _, _) = read::open_ledger(file.clone(), &consent);
    let open = shown.budgets.iter().map(|b| b.id.clone()).collect();
    Ok(Opened { path, file, raw, open, consent })
}

/// The projects a list of ties names.
fn projects_in(ties: &[String]) -> Vec<String> {
    ties.iter().filter(|l| links::kind_of(l) == Kind::Project).map(|l| links::id_of(l)).collect()
}

impl Opened {
    /// The file's tables of a kind (`KINDS`' list name).
    fn tables(&self, list: &str) -> Vec<toml::Table> {
        self.raw.get(list).and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_table().cloned()).collect()).unwrap_or_default()
    }

    /// Whether an agent may see the record `at` of `kind`.
    fn shows(&self, kind: &str, at: usize) -> bool {
        match kind {
            "budget" => self.file.budgets.get(at).is_some_and(|b| self.open.contains(&b.id)),
            "recurring" => self.file.presets.get(at).is_some_and(|p| self.open.contains(&p.budget) && self.consent.allows_projects(projects_in(&p.links).iter().map(String::as_str))),
            "reserve" => self.file.reserves.get(at).is_some_and(|r| self.consent.allows_projects(projects_in(&r.links).iter().map(String::as_str))),
            "money-account" => self.file.bank_accounts.get(at).is_some_and(|a| self.consent.allows_projects(projects_in(&a.links).iter().map(String::as_str))),
            // By its ends: the budget it fills, the reserve, the bank accounts it names, each open.
            "bank-rule" => self.file.splits.get(at).is_some_and(|r| {
                let account = |id: &str| self.file.bank_accounts.iter().position(|a| a.id == id).is_none_or(|at| self.shows("money-account", at));
                (r.account.is_empty() || account(&r.account)) && r.transfer.as_deref().is_none_or(account) && self.opens(&rule_to(r))
            }),
            _ => false,
        }
    }

    /// Whether where a bank rule sends a movement (`budget:<id>`…) is open to
    /// agents; an end the file no longer holds hides nothing.
    fn opens(&self, to: &str) -> bool {
        let (kind, id) = to.split_once(':').unwrap_or_default();
        let place = match kind {
            "budget" => ("budget", self.file.budgets.iter().position(|b| b.id == id)),
            "preset" => ("recurring", self.file.presets.iter().position(|p| p.id.as_deref() == Some(id))),
            "reserve" => ("reserve", self.file.reserves.iter().position(|r| r.id == id)),
            "transfer" => ("money-account", self.file.bank_accounts.iter().position(|a| a.id == id)),
            _ => return true,
        };
        place.1.is_none_or(|at| self.shows(place.0, at))
    }

    /// A record's key: its id, else (a recurring payment an older Sioul wrote) `#<place>`.
    fn key(&self, kind: &str, at: usize) -> String {
        match kind {
            "recurring" => sioul_core::movements::preset_key(&self.file, at),
            "budget" => self.file.budgets.get(at).map(|b| b.id.clone()).unwrap_or_default(),
            "reserve" => self.file.reserves.get(at).map(|r| r.id.clone()).unwrap_or_default(),
            "bank-rule" => self.file.splits.get(at).map(|r| if r.id.is_empty() { format!("#{at}") } else { r.id.clone() }).unwrap_or_default(),
            _ => self.file.bank_accounts.get(at).map(|a| a.id.clone()).unwrap_or_default(),
        }
    }

    /// The record of `kind` named `key`, by its place: refused, saying why, when it is kept or not there.
    fn find(&self, kind: &str, key: &str) -> Result<usize, String> {
        let count = match kind {
            "budget" => self.file.budgets.len(),
            "recurring" => self.file.presets.len(),
            "reserve" => self.file.reserves.len(),
            "bank-rule" => self.file.splits.len(),
            _ => self.file.bank_accounts.len(),
        };
        let words = words_of(kind);
        match (0..count).find(|at| self.key(kind, *at) == key) {
            Some(at) if self.shows(kind, at) => Ok(at),
            Some(_) => Err(access::kept(&format!("This {words}"))),
            None => Err(format!("No {words} “{}” here: money_records gives them, each by its id.", one_line(key))),
        }
    }
}

/// Where a bank rule sends a movement, as its card writes it (`accounts::SplitEdit::to`).
fn rule_to(rule: &budget::Split) -> String {
    [("budget", &rule.budget), ("preset", &rule.preset), ("reserve", &rule.reserve), ("transfer", &rule.transfer)].into_iter().find_map(|(kind, id)| id.as_ref().map(|id| format!("{kind}:{id}"))).unwrap_or_default()
}

/// What a record is called in a line: its label, its title, a bank rule's words or where it goes.
fn name_of(kind: &str, record: &Map<String, Value>) -> String {
    match kind {
        "recurring" => text_at(record, "label"),
        "bank-rule" => {
            let words = texts_at(record, "words").unwrap_or_default().join(", ");
            if words.is_empty() { text_at(record, "to") } else { words }
        }
        _ => text_at(record, "title"),
    }
}

/// A kind's words ("bank account").
fn words_of(kind: &str) -> &'static str {
    KINDS.iter().find(|(k, _, _)| *k == kind).map_or("record", |(_, _, words)| *words)
}

/// A value of the TOML file as JSON: a date as "2026-10-01", a moment as written.
pub(super) fn json_of(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(s) => json!(s),
        toml::Value::Integer(n) => json!(n),
        toml::Value::Float(f) => json!(f),
        toml::Value::Boolean(b) => json!(b),
        toml::Value::Datetime(d) => json!(d.to_string()),
        toml::Value::Array(items) => Value::Array(items.iter().map(json_of).collect()),
        toml::Value::Table(table) => Value::Object(table.iter().map(|(k, v)| (k.clone(), json_of(v))).collect()),
    }
}

/// A field's value when the file says nothing of it, by its Rust type.
fn default_of(shape: &str) -> Value {
    match shape.replace(' ', "").as_str() {
        "f64" | "Money" => json!(0.0),
        "i8" | "u32" | "i64" => json!(0),
        "bool" => json!(false),
        "String" => json!(""),
        shape if shape.starts_with("Vec<") || shape.starts_with("Option<Vec<") => json!([]),
        _ => Value::Null,
    }
}

/// Units of money as JSON says them: 504.57.
fn units(m: sioul_core::money::Money) -> f64 {
    m.cents() as f64 / 100.0
}

/// A record of `kind` as an agent reads it: every field its table gives
/// agents, from the file's table as written (unsaid: its default), then the
/// facts beside them; masked as every answer goes out, so that a record
/// given back changes nothing.
fn record(o: &Opened, kind: &str, at: usize, bank: &sioul_core::bank::Bank, masked: mask::Mask) -> Map<String, Value> {
    let list = KINDS.iter().find(|(k, _, _)| *k == kind).map_or("", |(_, list, _)| *list);
    let tables = o.tables(list);
    let written = tables.get(at).cloned().unwrap_or_default();
    let mut out = Map::new();
    for field in table::table(kind).unwrap_or_default().iter().filter(|f| f.access != Access::Internal) {
        out.insert(field.name.clone(), written.get(&field.name).map_or_else(|| default_of(&field.shape), json_of));
    }
    let today = sioul_core::zone::now().date();
    match kind {
        "budget" => {
            let ties: Vec<String> = o.file.budgets[at].links.clone();
            out.insert("person".into(), budget::person_of(&o.file.budgets[at]).map_or(Value::Null, |p| json!(p)));
            out.insert("links".into(), json!(ties.iter().filter(|l| links::kind_of(l) != Kind::Person).collect::<Vec<_>>()));
            out.insert("personal".into(), json!(o.file.budgets[at].area.as_deref() == Some("personal")));
            let status = o.file.status(&o.file.budgets[at], today);
            out.insert(
                "status".into(),
                json!({ "start": status.start.to_string(), "end": status.end.to_string(), "opening": units(status.opening), "so_far": units(status.so_far), "to_come": units(status.to_come), "projected": units(status.projected), "earmarked": units(status.earmarked), "target": units(status.target), "gap": units(status.gap), "verdict": format!("{:?}", status.verdict).to_lowercase() }),
            );
        }
        "recurring" => {
            out.insert("key".into(), json!(o.key(kind, at)));
            for day in ["from", "until"] {
                if out[day].is_null() {
                    out.insert(day.into(), json!(""));
                }
            }
        }
        "reserve" => {
            let status = o.file.reserve_status(&o.file.reserves[at], today);
            out.insert("status".into(), json!({ "balance_now": units(status.balance_now), "year_end": units(status.year_end), "months_left": status.months_left }));
            let covers: Vec<Value> = o.file.covers.iter().filter(|c| c.reserve == o.file.reserves[at].id && o.open.contains(&c.budget)).map(|c| json!({ "budget": c.budget, "sweep": c.sweep })).collect();
            out.insert("covers".into(), json!(covers));
        }
        "bank-rule" => {
            out.insert("to".into(), json!(rule_to(&o.file.splits[at])));
            out.insert("place".into(), json!(at + 1));
        }
        _ => {
            let account = &o.file.bank_accounts[at];
            let balance = sioul_core::accounts::balance_of(bank, account).map(|(day, amount)| json!({ "day": day.to_string(), "amount": units(amount) }));
            out.insert("balance".into(), balance.unwrap_or(Value::Null));
            if out["kind"].is_null() {
                out.insert("kind".into(), json!(""));
            }
        }
    }
    match mask::json_as(Value::Object(out), masked) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// The bank's exports beside the file, for the accounts' balances.
fn bank_of(s: &Session) -> sioul_core::bank::Bank {
    s.config.records_root().and_then(|root| sioul_core::bank::Bank::load(&root).ok()).unwrap_or_default()
}

/// The records an agent may see, of one kind or all: each `{kind, id, fields}`.
pub fn money_records(s: &Session, args: &Args) -> Result<Answer, String> {
    let o = opened(s)?;
    let asked = args.text("kind")?;
    if let Some(kind) = &asked
        && !KINDS.iter().any(|(k, _, _)| k == kind)
    {
        return Err(format!("“kind” is budget, recurring, reserve, money-account or bank-rule, not “{}”.", one_line(kind)));
    }
    let only = args.text("id")?;
    let bank = bank_of(s);
    let mut lines = Vec::new();
    let mut out = Vec::new();
    let mut kept = 0;
    for (kind, list, words) in KINDS.iter().filter(|(k, _, _)| asked.as_deref().is_none_or(|a| a == *k)) {
        let count = o.tables(list).len();
        for at in 0..count {
            let key = o.key(kind, at);
            if only.as_deref().is_some_and(|id| id != key) {
                continue;
            }
            if !o.shows(kind, at) {
                kept += 1;
                continue;
            }
            let fields = record(&o, kind, at, &bank, mask::of(s));
            let name = name_of(kind, &fields);
            lines.push(format!("{words} {} <{key}>", one_line(&name)));
            out.push(json!({ "kind": kind, "id": key, "fields": fields }));
        }
    }
    if out.is_empty() && kept == 0 {
        lines.push("No such record in the budgets' file.".into());
    }
    lines.extend(access::left_out(kept));
    Ok(Answer { text: lines.join("\n"), data: json!({ "records": out, "kept_from_agents": kept }) })
}

/// A text of the merged record.
fn text_at(record: &Map<String, Value>, key: &str) -> String {
    record.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_string()
}

/// A number of the merged record, said wrong in a sentence.
fn number_at(record: &Map<String, Value>, key: &str) -> Result<f64, String> {
    match record.get(key) {
        None | Some(Value::Null) => Ok(0.0),
        Some(value) => value.as_f64().filter(|n| n.is_finite() && n.abs() < 1e12).ok_or_else(|| format!("“{key}” is a number.")),
    }
}

/// A list of texts of the merged record.
fn texts_at(record: &Map<String, Value>, key: &str) -> Result<Vec<String>, String> {
    match record.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items.iter().map(|v| v.as_str().map(|t| t.trim().to_string()).ok_or_else(|| format!("“{key}” is a list of texts."))).filter(|t| t.as_ref().map_or(true, |t| !t.is_empty())).collect(),
        Some(_) => Err(format!("“{key}” is a list of texts.")),
    }
}

/// A day of the merged record ("" none), checked.
fn day_at(record: &Map<String, Value>, key: &str) -> Result<String, String> {
    let text = match record.get(key) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.trim().to_string(),
        Some(_) => return Err(format!("“{key}” is a day, as 2026-10-01, or \"\".")),
    };
    if !text.is_empty() && text.parse::<jiff::civil::Date>().is_err() {
        return Err(format!("“{key}” is a day, as 2026-10-01, or \"\"; not “{}”.", one_line(&text)));
    }
    Ok(text)
}

/// Each tie given: a project open to agents, or anything else Sioul names.
fn ties_checked(o: &Opened, ties: &[String]) -> Result<(), String> {
    if projects_in(ties).iter().any(|p| !o.consent.is_open(p)) {
        return Err(access::kept("A project it would be tied to"));
    }
    Ok(())
}

/// A budget the record names: open to agents.
fn budget_open(o: &Opened, id: &str) -> Result<(), String> {
    if o.open.contains(id) {
        return Ok(());
    }
    Err(if o.file.budgets.iter().any(|b| b.id == id) { access::kept("This budget") } else { format!("No budget “{}”: money_records gives them.", one_line(id)) })
}

/// A record written: the kind's writer, from the record merged with the
/// fields changed (`changed`: only those given that differ); `key` empty
/// makes one. Returns its key.
fn write(s: &Session, o: &Opened, kind: &str, key: &str, merged: &Map<String, Value>, changed: &Map<String, Value>) -> Result<String, String> {
    match kind {
        "budget" => {
            let period = text_at(merged, "period");
            if !matches!(period.as_str(), "month" | "year") {
                return Err("“period” is month or year.".into());
            }
            // Whom it is for, by id (an address given, its id): a person open to agents, or the person.
            let person = changed.get("person").map(|v| {
                let text = v.as_str().unwrap_or_default().trim();
                text.strip_prefix("sioul:person/").unwrap_or(text).to_string()
            });
            if let Some(id) = person.as_deref().filter(|p| !p.is_empty() && *p != sioul_core::persons::ME) {
                let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
                match persons.get(id) {
                    Some(p) if p.agents => {}
                    Some(_) => return Err(access::kept("This person")),
                    None => return Err(format!("No person “{}”: persons gives those open to agents.", one_line(id))),
                }
            }
            let links = texts_at(merged, "links")?;
            ties_checked(o, &links)?;
            let starts_with = changed.get("starts_with").map(|v| v.as_str().unwrap_or_default().to_string());
            if let Some(income) = starts_with.as_deref().filter(|i| !i.is_empty())
                && !o.file.presets.iter().any(|p| p.id.as_deref() == Some(income) && p.amount.cents() > 0)
            {
                return Err(format!("“starts_with” is a recurring payment of money in, by its id, or \"\"; “{}” is none.", one_line(income)));
            }
            let set_aside = number_at(merged, "set_aside")?;
            if !(0.0..=100.0).contains(&set_aside) {
                return Err("“set_aside” is a share from 0 to 100.".into());
            }
            let declare = text_at(merged, "declare");
            if !matches!(declare.as_str(), "" | "month" | "quarter") {
                return Err("“declare” is month or quarter.".into());
            }
            let since = day_at(merged, "since")?;
            let edit = budget::BudgetEdit {
                title: text_at(merged, "title"),
                period,
                target: number_at(merged, "target")?,
                personal: false,
                area: Some(text_at(merged, "area")),
                starts_with,
                set_aside: (changed.contains_key("set_aside") || changed.contains_key("declare")).then_some(set_aside),
                declare: (!declare.is_empty()).then_some(declare),
                person,
                since: (key.is_empty() || changed.contains_key("since")).then_some(since),
                links: (key.is_empty() || changed.contains_key("links")).then_some(links),
            };
            budget::save_budget(&o.path, key, &edit)
        }
        "recurring" => {
            let budget_id = text_at(merged, "budget");
            budget_open(o, &budget_id)?;
            let every = text_at(merged, "every");
            if !matches!(every.as_str(), "month" | "year") {
                return Err("“every” is month or year.".into());
            }
            let day = merged.get("day").and_then(Value::as_i64).filter(|d| (1..=31).contains(d)).ok_or("“day” is the day of the month, 1 to 31 (31: the last day).")?;
            let month = match merged.get("month") {
                None | Some(Value::Null) => None,
                Some(value) => Some(value.as_i64().filter(|m| (1..=12).contains(m)).ok_or("“month” is 1 to 12.")?),
            };
            let bound = |name: &str| -> Result<Option<f64>, String> {
                match merged.get(name) {
                    None | Some(Value::Null) => Ok(None),
                    Some(value) => value.as_f64().filter(|n| n.is_finite()).map(Some).ok_or_else(|| format!("“{name}” is a number, or null.")),
                }
            };
            let ties = texts_at(merged, "links")?;
            ties_checked(o, &ties)?;
            let amount = number_at(merged, "amount")?;
            if amount == 0.0 {
                return Err("“amount” is needed: positive for money in, negative for money out.".into());
            }
            let flag = |name: &str| merged.get(name).and_then(Value::as_bool).unwrap_or(false);
            let edit = budget::PresetEdit {
                budget: budget_id,
                label: text_at(merged, "label"),
                amount,
                every,
                day: day as i8,
                month: month.map(|m| m as i8),
                from: day_at(merged, "from")?,
                until: day_at(merged, "until")?,
                estimate: flag("estimate"),
                by_hand: flag("by_hand"),
                about: flag("about"),
                low: bound("low")?,
                high: bound("high")?,
                links: ties,
            };
            if edit.label.is_empty() {
                return Err("“label” is needed: who it is paid to or by.".into());
            }
            if key.is_empty() {
                let origin = s.say("movement-origin-agent", &[("date", sioul_core::zone::now().date().to_string())]);
                budget::record_preset(&o.path, &edit, &origin)?;
                // Its id, as the file now says it: the last one.
                let after = Ledger::load_file(&o.path)?;
                Ok(after.presets.len().checked_sub(1).map(|at| sioul_core::movements::preset_key(&after, at)).unwrap_or_default())
            } else {
                budget::change_preset(&o.path, key, &edit)?;
                Ok(key.to_string())
            }
        }
        "reserve" => {
            let ties = texts_at(merged, "links")?;
            ties_checked(o, &ties)?;
            let delay = merged.get("delay_days").and_then(Value::as_u64).filter(|d| *d <= 3650).ok_or("“delay_days” is a whole number of days, 0 to 3650.")?;
            let edit = sioul_core::accounts::ReserveEdit {
                title: text_at(merged, "title"),
                balance: number_at(merged, "balance")?,
                as_of: day_at(merged, "as_of")?,
                floor: number_at(merged, "floor")?,
                delay_days: delay as u32,
                links: (key.is_empty() || changed.contains_key("links")).then_some(ties),
            };
            sioul_core::accounts::save_reserve(&o.path, key, &edit, sioul_core::zone::now().date())
        }
        "bank-rule" => write_rule(o, key, merged),
        _ => {
            let ties = texts_at(merged, "links")?;
            ties_checked(o, &ties)?;
            let fills = texts_at(merged, "fills")?;
            for budget in &fills {
                budget_open(o, budget)?;
            }
            let topped_up_by = texts_at(merged, "topped_up_by")?;
            if let Some(unknown) = topped_up_by.iter().find(|r| !o.file.reserves.iter().any(|reserve| &reserve.id == *r)) {
                return Err(format!("“topped_up_by” names reserves by their ids; “{}” is none.", one_line(unknown)));
            }
            let edit = sioul_core::accounts::BankAccountEdit {
                title: text_at(merged, "title"),
                kind: text_at(merged, "kind"),
                fills,
                floor: number_at(merged, "floor")?,
                topped_up_by,
                exports: (key.is_empty() || changed.contains_key("exports")).then(|| texts_at(merged, "exports")).transpose()?,
                links: (key.is_empty() || changed.contains_key("links")).then_some(ties),
            };
            sioul_core::accounts::save_bank_account(&o.path, key, &edit)
        }
    }
}

/// A bank rule written, as its account's card writes one: each end there and
/// open to agents. Returns its id, given now to a rule an older Sioul made.
fn write_rule(o: &Opened, key: &str, merged: &Map<String, Value>) -> Result<String, String> {
    use sioul_core::accounts::{SplitEdit, SplitShown, save_split};
    let (account, direction, to) = (text_at(merged, "account"), text_at(merged, "direction"), text_at(merged, "to"));
    let words = texts_at(merged, "words")?;
    if !matches!(direction.as_str(), "" | "credit" | "debit") {
        return Err(format!("“direction” is credit, debit or \"\", not “{}”.", one_line(&direction)));
    }
    if words.is_empty() && direction.is_empty() {
        return Err("A bank rule needs words, or a direction: without either it would take every movement.".into());
    }
    let ends = if account.is_empty() { vec![to.clone()] } else { vec![to.clone(), format!("transfer:{account}")] };
    for end in &ends {
        let (kind, id) = end.split_once(':').unwrap_or_default();
        let there = match kind {
            "budget" => o.file.budgets.iter().any(|b| b.id == id),
            "preset" => !id.is_empty() && o.file.presets.iter().any(|p| p.id.as_deref() == Some(id)),
            "reserve" => o.file.reserves.iter().any(|r| r.id == id),
            "transfer" => o.file.bank_accounts.iter().any(|a| a.id == id),
            _ => return Err("“to” is budget:<id>, preset:<id>, reserve:<id> or transfer:<id>, the ids as money_records gives them.".into()),
        };
        if !there {
            return Err(format!("No such record “{}”: money_records gives them, each by its id.", one_line(id)));
        }
        if !o.opens(end) {
            return Err(access::kept("What this rule names"));
        }
    }
    let at = if key.is_empty() { None } else { Some(o.find("bank-rule", key)?) };
    let shown = at.and_then(|at| o.file.splits.get(at).map(|r| (at, r))).map(|(at, r)| SplitShown {
        id: r.id.clone(),
        place: at,
        words: r.words.clone(),
        direction: r.direction.map_or("", |d| if d == budget::Direction::Credit { "credit" } else { "debit" }).into(),
        to: rule_to(r),
    });
    save_split(&o.path, shown.as_ref(), &SplitEdit { account, words, direction, to })?;
    if let Some(shown) = shown.filter(|s| !s.id.is_empty()) {
        return Ok(shown.id);
    }
    // Its new id: the only one the file did not hold.
    let root = o.path.parent().ok_or("The budgets' file has no folder.")?;
    let now = Ledger::load(root)?;
    now.splits.iter().map(|r| r.id.clone()).find(|id| !id.is_empty() && !o.file.splits.iter().any(|r| r.id == *id)).ok_or_else(|| "The rule was written, and changed meanwhile: read the rules again.".into())
}

/// The kind asked, one of `KINDS`.
fn kind_of(args: &Args) -> Result<String, String> {
    let kind = args.needed("kind")?;
    if KINDS.iter().any(|(k, _, _)| *k == kind) { Ok(kind) } else { Err(format!("“kind” is budget, recurring, reserve, money-account or bank-rule, not “{}”.", one_line(&kind))) }
}

/// The window's line for a record made or changed.
fn window_line(s: &Session, kind: &str, made: bool, name: &str) -> String {
    let id = match (kind, made) {
        ("budget", true) => "agent-budget-made",
        ("budget", false) => "agent-budget-changed",
        ("recurring", true) => "agent-recurring-made",
        ("recurring", false) => "agent-recurring-changed",
        ("reserve", true) => "agent-reserve-made",
        ("reserve", false) => "agent-reserve-changed",
        ("bank-rule", true) => "agent-bank-rule-made",
        ("bank-rule", false) => "agent-bank-rule-changed",
        (_, true) => "agent-bank-account-made",
        (_, false) => "agent-bank-account-changed",
    };
    s.say(id, &[("name", one_line(name))])
}

/// One record changed: every field given that differs from the record, the
/// read-only ones refused saying why; written by the kind's writer, said in
/// the window with Undo.
pub fn update_money_record(s: &Session, args: &Args) -> Result<Answer, String> {
    let kind = kind_of(args)?;
    let key = args.needed("id")?;
    let given = fields::given(args)?.ok_or("“fields” is needed: the fields to change, as money_records gives them.")?;
    let o = opened(s)?;
    let at = o.find(&kind, &key)?;
    let bank = bank_of(s);
    let was = record(&o, &kind, at, &bank, mask::of(s));
    let changed = fields::changed(&kind, &was, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: "Nothing changed: every field given reads so already.".into(), data: json!({ "kind": kind, "id": key, "changed": false, "fields": was }) });
    }
    let merged = match table::merged(&Value::Object(was.clone()), &Value::Object(changed.clone())) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    let before = crate::files::read_to_string(&o.path).ok();
    let written = write(s, &o, &kind, &key, &merged, &changed)?;
    let change = FileChange::of(&o.path, before);
    let name = name_of(&kind, &merged);
    let line = window_line(s, &kind, false, &name);
    if change.before != change.after {
        say_in_window(line.clone(), vec![change]);
    }
    let now = opened(s)?;
    let fields = now.find(&kind, &written).map(|at| record(&now, &kind, at, &bank, mask::of(s))).unwrap_or_default();
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "kind": kind, "id": written, "changed": true, "fields": fields }) })
}

/// One record made from `fields` (each unsaid field its default), by the
/// kind's writer, as its card makes one; said in the window with Undo.
pub fn add_money_record(s: &Session, args: &Args) -> Result<Answer, String> {
    let kind = kind_of(args)?;
    let given = fields::given(args)?.ok_or("“fields” is needed: the new record's fields, as money_records gives them.")?;
    let o = opened(s)?;
    let mut blank = Map::new();
    for field in table::table(&kind).unwrap_or_default().iter().filter(|f| f.access != Access::Internal) {
        blank.insert(field.name.clone(), default_of(&field.shape));
    }
    let changed = fields::changed(&kind, &blank, &given)?;
    let merged = match table::merged(&Value::Object(blank), &Value::Object(changed.clone())) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    let name = name_of(&kind, &merged);
    if name.is_empty() {
        return Err(format!("A {} needs {}.", words_of(&kind), match kind.as_str() {
            "recurring" => "a label",
            "bank-rule" => "words, or a direction, and “to”: where such a movement counts",
            _ => "a title",
        }));
    }
    let before = crate::files::read_to_string(&o.path).ok();
    let written = write(s, &o, &kind, "", &merged, &changed)?;
    let line = window_line(s, &kind, true, &name);
    say_in_window(line.clone(), vec![FileChange::of(&o.path, before)]);
    let now = opened(s)?;
    let bank = bank_of(s);
    let fields = now.find(&kind, &written).map(|at| record(&now, &kind, at, &bank, mask::of(s))).unwrap_or_default();
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "kind": kind, "id": written, "fields": fields }) })
}

/// The `fields` argument of the money records' writing tools: every field
/// any kind writes, described with the kinds it belongs to.
pub(super) fn schema() -> Value {
    let mut properties = Map::new();
    for (kind, _, words) in KINDS {
        for field in table::table(kind).unwrap_or_default().into_iter().filter(|f| f.access == Access::ReadWrite) {
            let about: String = table::described(&field).chars().take(200).collect();
            let entry = properties.entry(field.name.clone()).or_insert_with(|| json!({ "description": "" }));
            let said = entry["description"].as_str().unwrap_or_default().to_string();
            let words = if said.is_empty() { format!("({words}) {about}") } else { format!("{said} ({words}) {about}") };
            entry["description"] = json!(words);
        }
    }
    let full = json!({
        "type": "object",
        "description": "Any field of the record, as money_records gives them in its `fields`, merged over it (null: the field's default); the others stay as they are. A field given as it reads changes nothing; a read-only one changed is refused, saying why.",
        "properties": properties,
    });
    if full.to_string().chars().count() <= fields::IN_FULL {
        return full;
    }
    // Too long for a tool's list: each kind's fields by name, `field_groups` describing them.
    let named: Vec<String> = KINDS.iter().map(|(kind, _, words)| format!("a {words} ({kind}): {}", table::writable(kind).join(", "))).collect();
    json!({
        "type": "object",
        "description": format!("Any field of the record by its name, merged over it (null: the field's default); the others stay. A field given as it reads changes nothing; a read-only one changed is refused, saying why. What each kind writes (field_groups gives their shapes and words; money_records reads them): {}.", named.join("; ")),
    })
}
