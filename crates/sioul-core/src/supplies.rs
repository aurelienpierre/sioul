// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Supplies (docs/supplies.md): what is used up or sold (stamps, envelopes,
//! cards printed by hand, cat food), one of Sioul's own lists, and how much
//! of each is left, worked out from movements, never stored.
//!
//! - **The list**, `sioul-supplies.toml`, where `sioul-projects.toml` is (the
//!   notes folder, then `records/` of the data folder once this device moved
//!   its lists): one `[[supply]]` each, its id made once from its name. Read
//!   leniently (a supply that does not read is passed over, said); written
//!   key by key under the file's lock, every other key and comment kept, and
//!   never over a file that does not read.
//! - **The movements**, `sioul-supplies-moves/<device>.toml` beside it: each
//!   device writes its own file alone and reads every one, so that two
//!   devices never write one file. A line is a count ("there are 12 now"),
//!   something received, or something used, with when it was said (`at`),
//!   when it happened (`on`, the task's completion for a task's use) and the
//!   task it came from. Several lines of one id: the latest `at` wins.
//! - **The stock** is the latest count, plus what was received after it, less
//!   what was used after it, "after" by when each happened (`stock_of`).
//!   **Free** is the stock less what the open tasks plan to use; "low" and
//!   "none left" are said of what is free.
//! - **A task's supplies** are lines of the task itself (`tasks`):
//!   `X-SIOUL-SUPPLY;X-SIOUL-ID=<id>:<quantity>` for what it plans to use,
//!   `X-SIOUL-SUPPLY-USED` for what it used, written when Sioul finishes it.
//!   **Applying is idempotent** (`settle`): whatever finished a task (a tick
//!   here, another device, another program), every device makes its own file
//!   say what the finished tasks say, each use's id made from the task, the
//!   supply and the completion stamp, so that a task read finished by two
//!   devices counts once.
//! - **The task to resupply** (`to_resupply`): made once when what is free is
//!   at or under `low_at` and none is open for that supply, its UID the same
//!   on every device, its file named by it, so that two devices write one.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::areas::Area;
use crate::tasks::{Status, Task};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use toml_edit::{ArrayOfTables, DocumentMut, Item as Node};

/// The list's file, beside `sioul-projects.toml`.
pub const FILE: &str = "sioul-supplies.toml";
/// The movements' folder, beside the list: one file per device.
pub const MOVES: &str = "sioul-supplies-moves";
/// The table each supply is written in.
const TABLE: &str = "supply";
/// The table of the moments each supply moved to format 2 at (`migrate`),
/// by the supply's id: a table of its own at the top of the list, so that
/// the sharing carries each moment as an entry apart from the supply's
/// (`[[supply]]` travels whole: a move written into it would replace what
/// another device changed in it meanwhile).
const OPENING: &str = "opening";
/// The tag of a task to resupply.
pub const TAG: &str = "supplies";
/// The line that marks a task to resupply, with the supply's id.
pub const RESUPPLY: &str = "X-SIOUL-RESUPPLY";
/// A task's planned use of a supply: `X-SIOUL-SUPPLY;X-SIOUL-ID=<id>:<quantity>`.
pub const PLANNED: &str = "X-SIOUL-SUPPLY";
/// What a finished task really used: the same form.
pub const USED: &str = "X-SIOUL-SUPPLY-USED";
/// What a repeating task's turn used, written into it when the turn ended
/// (review-4 S1, shared supplies step B): `X-SIOUL-TURN-USED;X-SIOUL-TURN=
/// 20261222T080000Z;X-SIOUL-ID=farine:500`, one per line it planned, replaced
/// at each turn. Each person's Sioul settles its own stock's lines from them,
/// never from the lines the task plans now. An older Sioul keeps the lines.
pub const TURN_USED: &str = "X-SIOUL-TURN-USED";
/// The turn a `TURN_USED` line is for: its end, UTC.
pub const TURN_AT: &str = "X-SIOUL-TURN";
/// The parameter that names the supply on those lines.
pub const ID: &str = "X-SIOUL-ID";
/// The parameter that names whose stock a line of a task takes from (its
/// `PLANNED`, `USED` and `RESUPPLY` lines), as a mail address:
/// `X-SIOUL-BY="mailto:<address>"`. A line without it is the stock of the
/// list's owner (`Stocks`; docs/supplies.md, "Shared lists"; F6 of
/// shared-supplies, 22 December 2026).
pub const BY: &str = "X-SIOUL-BY";

// ---------------------------------------------------------------- quantities

/// A quantity, in millionths: kept as written (six decimals at most),
/// summed without a float's drift, shown without trailing zeros.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Qty(i64);

impl Qty {
    pub const ZERO: Qty = Qty(0);
    const SCALE: i64 = 1_000_000;

    /// A whole number.
    pub fn whole(n: i64) -> Qty {
        Qty(n.saturating_mul(Qty::SCALE))
    }

    /// A number as a float gives it, to the millionth; none when it is not one.
    pub fn of_f64(value: f64) -> Option<Qty> {
        (value.is_finite() && value.abs() < 9e12).then(|| Qty((value * Qty::SCALE as f64).round() as i64))
    }

    /// A number as typed: "12", "1.5", "1,5", "−2", spaces between its
    /// digits ("1 000"); none when it is no number.
    pub fn parse(text: &str) -> Option<Qty> {
        let typed: String = text.trim().chars().filter(|c| !c.is_whitespace() && *c != '\u{202f}' && *c != '\u{a0}').map(|c| if c == '−' { '-' } else if c == ',' { '.' } else { c }).collect();
        let (negative, digits) = match typed.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, typed.strip_prefix('+').unwrap_or(&typed)),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        if (whole.is_empty() && fraction.is_empty()) || !whole.chars().all(|c| c.is_ascii_digit()) || !fraction.chars().all(|c| c.is_ascii_digit()) || whole.len() > 12 {
            return None;
        }
        let mut millionths: i64 = if whole.is_empty() { 0 } else { whole.parse::<i64>().ok()?.checked_mul(Qty::SCALE)? };
        let mut kept = fraction.to_string();
        // Past the sixth decimal, rounded to it (half up).
        let round_up = kept.len() > 6 && kept.as_bytes()[6] >= b'5';
        kept.truncate(6);
        while kept.len() < 6 {
            kept.push('0');
        }
        millionths += kept.parse::<i64>().ok()? + i64::from(round_up);
        Some(Qty(if negative { -millionths } else { millionths }))
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Times a whole number (a unit's factor: kilograms in milligrams), saturating.
    pub fn times(self, n: i64) -> Qty {
        Qty(self.0.saturating_mul(n))
    }

    /// Divided by a whole number (a unit's factor), to the millionth; itself for 0.
    pub fn divided(self, n: i64) -> Qty {
        if n == 0 { self } else { Qty(self.0 / n) }
    }

    pub fn as_f64(self) -> f64 {
        self.0 as f64 / Qty::SCALE as f64
    }

    /// Without trailing zeros: "12", "1.5", "-3", "0.25".
    pub fn text(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let whole = (self.0 / Qty::SCALE).unsigned_abs();
        let fraction = (self.0 % Qty::SCALE).unsigned_abs();
        if fraction == 0 {
            return format!("{sign}{whole}");
        }
        let digits = format!("{fraction:06}");
        format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
    }

    /// Shown in the window's language: "1.5" or « 1,5 ».
    pub fn shown(self, tr: &crate::i18n::Translator) -> String {
        let text = self.text();
        if tr.text("qt-locale", None).starts_with("fr") { text.replace('.', ",").replace('-', "−") } else { text.replace('-', "−") }
    }

    /// As TOML writes it: an integer when whole, else a float.
    pub fn toml(self) -> toml_edit::Value {
        if self.0 % Qty::SCALE == 0 { toml_edit::Value::from(self.0 / Qty::SCALE) } else { toml_edit::Value::from(self.as_f64()) }
    }

    /// A TOML value read: an integer, a float, or a number as text.
    fn of_toml(value: &toml::Value) -> Option<Qty> {
        match value {
            toml::Value::Integer(n) => Some(Qty::whole(*n)),
            toml::Value::Float(f) => Qty::of_f64(*f),
            toml::Value::String(s) => Qty::parse(s),
            _ => None,
        }
    }
}

impl std::ops::Add for Qty {
    type Output = Qty;
    fn add(self, other: Qty) -> Qty {
        Qty(self.0.saturating_add(other.0))
    }
}

impl std::ops::Sub for Qty {
    type Output = Qty;
    fn sub(self, other: Qty) -> Qty {
        Qty(self.0.saturating_sub(other.0))
    }
}

impl std::iter::Sum for Qty {
    fn sum<I: Iterator<Item = Qty>>(iter: I) -> Qty {
        iter.fold(Qty::ZERO, |a, b| a + b)
    }
}

impl Serialize for Qty {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0 % Qty::SCALE == 0 { serializer.serialize_i64(self.0 / Qty::SCALE) } else { serializer.serialize_f64(self.as_f64()) }
    }
}

impl<'de> Deserialize<'de> for Qty {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Qty, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Said {
            Whole(i64),
            Float(f64),
            Text(String),
        }
        let said = Said::deserialize(deserializer)?;
        match said {
            Said::Whole(n) => Some(Qty::whole(n)),
            Said::Float(f) => Qty::of_f64(f),
            Said::Text(t) => Qty::parse(&t),
        }
        .ok_or_else(|| serde::de::Error::custom("not a quantity"))
    }
}

/// One supply and a quantity: a line of a task, planned or used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Use {
    /// The supply's id.
    pub id: String,
    pub quantity: Qty,
    /// Whose stock it is (`BY`): a mail address, lowercase, without
    /// "mailto:"; "" for the list's owner's (`Stocks`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

impl Use {
    /// A use of the list owner's stock (no `BY`).
    pub fn of(id: impl Into<String>, quantity: Qty) -> Use {
        Use { id: id.into(), quantity, by: String::new() }
    }
}

/// An address as `BY` names it: trimmed, without "mailto:", lowercase.
pub fn owner_of(said: &str) -> String {
    let said = said.trim();
    let said = if said.get(..7).is_some_and(|head| head.eq_ignore_ascii_case("mailto:")) { &said[7..] } else { said };
    said.trim().to_lowercase()
}

/// A task's line of a supply (`PLANNED`, `USED`): its id, quantity and
/// owner (`BY`); none when it names no supply or says no number.
pub fn use_of(line: &str) -> Option<Use> {
    let id = crate::lines::param(line, ID)?.trim().to_string();
    let quantity = Qty::parse(&crate::lines::unescape(crate::lines::value(line).trim()))?;
    let by = crate::lines::param(line, BY).map(|b| owner_of(&b)).unwrap_or_default();
    (is_id(&id) && quantity >= Qty::ZERO).then_some(Use { id, quantity, by })
}

/// A task's line for a supply's use: planned (`PLANNED`) or used (`USED`),
/// with its owner when it names one.
pub fn use_line(name: &str, used: &Use) -> String {
    format!("{name};{ID}={}{}:{}", used.id, by_param(&used.by), used.quantity.text())
}

/// `;X-SIOUL-BY="mailto:<address>"`, or "" for the list owner's (and for
/// anything that is no address: `LIST_OWNER` never reaches a file).
pub fn by_param(by: &str) -> String {
    let by = owner_of(by);
    if by.is_empty() || !by.contains('@') { String::new() } else { format!(";{BY}={}", crate::lines::param_value(&format!("mailto:{by}"))) }
}

/// The owner an edit gives a line to hand it back to the list's owner
/// (MCP's `by: ""`): an edit's empty `by` keeps the owner the file says
/// (`owned`), this one names nobody. Never written (`by_param`).
pub const LIST_OWNER: &str = "list-owner";

/// Whose stock each line of a task takes from (F6 of shared-supplies, step
/// A4, 22 December 2026): a list someone else shares with the person holds
/// their tasks, and two people who each keep a stock « Farine » have the same
/// id (`id_for`). So a line is read by its owner's Sioul alone: the address
/// it names (`BY`), else the list's owner (a list of the person's own: theirs;
/// a list shared with them: not theirs). Nothing is rewritten. Made once per
/// reading (`here`), passed to what reads the lines; `Stocks::default()`
/// knows no address and no shared list: every line without `BY` is taken.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stocks {
    /// The person's addresses, as `owner_of` writes them.
    pub own: Vec<String>,
    /// The lists someone else shares with the person, as "account/id" (`Task::list_id`).
    pub shared_with_you: BTreeSet<String>,
}

impl Stocks {
    /// As this device knows the person now: their addresses (`tasks::Me`)
    /// and the task lists their server says someone else owns.
    pub fn here() -> Stocks {
        Stocks::of(&crate::tasks::Me::here(), &crate::tasks::lists())
    }

    /// From who the person is (`tasks::Me`: their page's addresses first,
    /// then their accounts') and the task lists known: the one way both the
    /// window and the rules' engine read it (review-2 S7), so that the
    /// address a line added in a shared list names (`owner_for`) is always
    /// one the engine knows as the person's.
    pub fn of(me: &crate::tasks::Me, lists: &[crate::vdir::Collection]) -> Stocks {
        let mut own: Vec<String> = Vec::new();
        for address in me.addresses.iter().map(|a| owner_of(a)).filter(|a| !a.is_empty()) {
            if !own.contains(&address) {
                own.push(address);
            }
        }
        let shared_with_you = lists.iter().filter(|l| crate::tasks::shared_with_you(l)).map(|l| format!("{}/{}", l.account, l.id)).collect();
        Stocks { own, shared_with_you }
    }

    /// Whether a line owned by `by` ("" for none) in `task` is the person's stock.
    fn owns(&self, task: &Task, by: &str) -> bool {
        if by.is_empty() || by == LIST_OWNER { !self.shared_with_you.contains(&task.list_id) } else { self.own.iter().any(|a| *a == owner_of(by)) }
    }

    /// Whether `used`, a line of `task`, takes from the person's stock.
    pub fn takes(&self, task: &Task, used: &Use) -> bool {
        self.owns(task, &used.by)
    }

    /// The lines of `uses` (of `task`) that take from the person's stock,
    /// one per supply: two lines of one supply that are both theirs (one
    /// naming nobody in their own list, one naming them) are one stock,
    /// summed, so that the one id a use is written under (`used_id`) holds both.
    pub fn mine(&self, task: &Task, uses: &[Use]) -> Vec<Use> {
        let mut out: Vec<Use> = Vec::new();
        for used in uses.iter().filter(|u| self.takes(task, u)) {
            match out.iter_mut().find(|u| u.id == used.id) {
                Some(there) => there.quantity = there.quantity + used.quantity,
                None => out.push(used.clone()),
            }
        }
        out
    }

    /// Whether what a task to resupply brings comes into the person's stock.
    pub fn restocks(&self, task: &Task) -> bool {
        !task.resupply.is_empty() && self.owns(task, &task.resupply_by)
    }

    /// The owner a line added now names: the person's first address in a
    /// list someone else shares with them, so that it stays theirs; none
    /// in a list of their own (the list's owner is them).
    pub fn owner_for(&self, list_id: &str) -> String {
        if self.shared_with_you.contains(list_id) { self.own.first().cloned().unwrap_or_default() } else { String::new() }
    }
}

/// The supply lines of an edit (`uses`) with their owners: a line the edit
/// names no owner for keeps the owner of a line `before` held for that
/// supply, each line of `before` given to one line of the edit at most, in
/// their order (lines naming their owner take theirs first: review-2 S10,
/// so that two people's lines of one supply stay two); a line new to the
/// task takes `owner` (`Stocks::owner_for`); `LIST_OWNER` hands a line back
/// to the list's owner: kept as it is, for whatever writes the line names
/// nobody (`by_param`; `list_owners` before a comparison). What a window or
/// an agent sends back without owners never moves a line to another stock.
pub fn owned(uses: &[Use], before: &[Use], owner: &str) -> Vec<Use> {
    let mut taken = vec![false; before.len()];
    // Lines naming their owner first: each takes the line of `before` it is.
    for u in uses.iter().filter(|u| !u.by.is_empty()) {
        let by = if u.by == LIST_OWNER { String::new() } else { owner_of(&u.by) };
        if let Some(i) = (0..before.len()).find(|&i| !taken[i] && before[i].id == u.id && before[i].by == by) {
            taken[i] = true;
        }
    }
    uses.iter()
        .map(|u| {
            let mut u = u.clone();
            if u.by == LIST_OWNER {
                // Said by the edit: the list owner's.
            } else if u.by.is_empty() {
                u.by = match (0..before.len()).find(|&i| !taken[i] && before[i].id == u.id) {
                    Some(i) => {
                        taken[i] = true;
                        before[i].by.clone()
                    }
                    None => owner_of(owner),
                };
            } else {
                u.by = owner_of(&u.by);
            }
            u
        })
        .collect()
}

/// A task's text moved from its list (`task.list_id`) into `to_list`, each
/// of its supply lines that names nobody (its list owner's) named with the
/// person's address when the move takes it from a list of the person's own
/// into one someone else shares with them (review-2 S5): a move never puts a
/// line into another person's stock. The text as it is for every other move;
/// a line moved from a list shared with the person into one of their own
/// becomes theirs, as its old owner no longer sees the task (docs/supplies.md).
pub fn kept_on_move(text: &str, task: &Task, to_list: &str, stocks: &Stocks, now: &jiff::Zoned) -> Result<String, String> {
    let into_theirs = !stocks.shared_with_you.contains(&task.list_id) && stocks.shared_with_you.contains(to_list);
    let Some(me) = stocks.own.first().filter(|_| into_theirs) else { return Ok(text.to_string()) };
    let unnamed = |line: &str| matches!(crate::lines::name(line).as_str(), PLANNED | USED | RESUPPLY) && crate::lines::param(line, BY).is_none();
    let lines: Vec<String> = crate::lines::unfold(text).into_iter().filter(|l| unnamed(l.as_str())).collect();
    if lines.is_empty() {
        return Ok(text.to_string());
    }
    // The person's parameter put into each line as it is, never the line rebuilt from its parts:
    // any other parameter a later Sioul writes on it stays (review-4 N4).
    let named: Vec<String> = lines.iter().map(|line| crate::lines::with_param(line, &by_param(me))).collect();
    crate::tasks::replace_lines(text, |l| unnamed(l), named, now)
}

/// A model's supply lines (a route's, a rule's) for a task made in `list`:
/// named with the person's address when someone else shares that list with
/// them (review-2 S6), so that they take from the person's stock. `own`:
/// their addresses as the caller knows them, after their page's (`Me::of`).
/// Read only when a line names nobody and the list is shared.
pub fn for_list(uses: &[Use], list: &crate::vdir::Collection, own: &[String]) -> Vec<Use> {
    if uses.iter().all(|u| !u.by.is_empty()) || !crate::tasks::shared_with_you(list) {
        return uses.to_vec();
    }
    let me = crate::tasks::Me::of(&crate::persons::Persons::load(&crate::persons::Persons::default_path()).me, own);
    owned(uses, &[], &Stocks::of(&me, std::slice::from_ref(list)).owner_for(&format!("{}/{}", list.account, list.id)))
}

/// `owned`'s lines with `LIST_OWNER` named as a file says it: nobody ("").
pub fn list_owners(uses: Vec<Use>) -> Vec<Use> {
    uses.into_iter()
        .map(|mut u| {
            if u.by == LIST_OWNER {
                u.by.clear();
            }
            u
        })
        .collect()
}

/// `owned` for a task of the list `list_id`: a line new to the task (more
/// lines of a supply without an owner than the task had of it) takes the
/// owner `Stocks::owner_for` gives there, whose stocks are read (`here`)
/// only then. Every writer of a task's supplies goes through it (review-2
/// S6: the window's forms and its "What it used", routes, agents,
/// `sioul tasks`), so that a line added in a list someone shares with the
/// person names them.
pub fn owned_in(uses: &[Use], before: &[Use], list_id: &str, here: impl FnOnce() -> Stocks) -> Vec<Use> {
    let count = |of: &[Use], id: &str| of.iter().filter(|u| u.id == id).count();
    let new = uses.iter().any(|u| u.by.is_empty() && count(uses, &u.id) > count(before, &u.id));
    let owner = if new { here().owner_for(list_id) } else { String::new() };
    owned(uses, before, &owner)
}

/// A finished task's lines of what it used (`USED`) with their owners: a
/// line written without one (by an older Sioul, which copies what the task
/// planned and drops `BY`) takes the owner of the planned line of that
/// supply, when every planned line of it names the same one and no used
/// line of the task names anyone (review-2 S11, review-4 S4),
/// so that the stock it was planned from is the one it comes out of.
pub fn used_owned(used: Vec<Use>, planned: &[Use]) -> Vec<Use> {
    // Review-4 S4: an older Sioul drops `BY` from every used line; one line naming its owner says
    // a newer Sioul wrote them, whose unnamed lines are the list owner's, as written.
    if used.iter().any(|u| !u.by.is_empty()) {
        return used;
    }
    used.into_iter()
        .map(|mut u| {
            if u.by.is_empty() {
                let mut owners = planned.iter().filter(|p| p.id == u.id).map(|p| p.by.as_str());
                if let Some(first) = owners.next()
                    && owners.all(|o| o == first)
                {
                    u.by = first.to_string();
                }
            }
            u
        })
        .collect()
}

/// Whether a word can be a supply's id: what `id_for` makes, and what a
/// hand-written one may hold that stays one parameter of a task's line.
pub fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Lines of one supply said twice in a task for the same owner: the last
/// one counts. Two owners' lines of one supply stay two (review-2 S10).
pub fn merged(uses: Vec<Use>) -> Vec<Use> {
    let mut out: Vec<Use> = Vec::new();
    for used in uses {
        match out.iter_mut().find(|u| u.id == used.id && u.by == used.by) {
            Some(there) => there.quantity = used.quantity,
            None => out.push(used),
        }
    }
    out
}

// ---------------------------------------------------------------- the list

/// One supply, as the list holds it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Supply {
    /// Its id, made once from its name: its address is `sioul:supply/<id>`.
    pub id: String,
    /// Its name, as its card and the tasks' lines show it.
    pub name: String,
    /// A word of the person's: one kind of category.
    pub category: String,
    /// What it is for, as written ("work", "admin+leisure"); "" unsaid: every time.
    pub area: String,
    /// "" for a piece.
    pub unit: String,
    /// A unit's buying price, as typed, in the books' currency; may be unsaid.
    pub buy: String,
    /// A unit's reselling price, optional.
    pub sell: String,
    /// Low at or under this, of what is free; none: never low.
    pub low_at: Option<Qty>,
    /// The usual quantity of an order: what a task to resupply brings.
    pub bought_by: Option<Qty>,
    /// The project its tasks to resupply go to, by id.
    pub project: String,
    /// Kept with its history, out of the page's lists.
    pub archived: bool,
    /// Its EAN, UPC or GTIN: 8, 12, 13 or 14 digits, its check digit right (`barcodes::gtin`).
    pub ean: String,
    /// A code of the person's or the shop's own (SKU), as typed.
    pub sku: String,
    /// How it comes: "box of 10", "500 g".
    pub packaging: String,
    /// The supplier's reference, as typed.
    pub reference: String,
    /// A unit's buying price with VAT, as typed (`buy` is before VAT).
    pub buy_vat: String,
    /// A web address for it: the supplier's page, a link a QR code held.
    pub link: String,
    /// A note of the person's, or a QR code's text.
    pub note: String,
    /// A small picture, as a `data:` address (a lookup's, on the person's press).
    pub picture: String,
    /// Its custom fields' values, by field id (`[supplies.field.<id>]` of the
    /// configuration, the clients' records' field types), as written.
    pub fields: BTreeMap<String, toml::Value>,
    /// Its items: what is known of each lot or box that came in
    /// (`[[supply.item]]`); how many each holds is worked out (`lots`).
    pub items: Vec<Item>,
    /// When the list moved to format 2 with this supply in it (`migrate`),
    /// Unix seconds, from the list's `[opening]` table: what came in with no
    /// item said up to then is its opening item's (`opening_id`). None for a
    /// supply made since, or never moved.
    pub opening: Option<i64>,
    /// How many units a full box or pack holds (30 tablets): what « Reçu… »
    /// proposes for one box, and what a box's `full` is when it comes in.
    /// Any supply may say it; none: unsaid.
    pub per_pack: Option<Qty>,
    /// The codes of other boxes of the same thing, besides `ean` (a generic,
    /// another size): a box read under any of them is this supply's
    /// (`healthsupplies::supply_of_code`). Each checked as `ean` is. An older
    /// Sioul keeps the key and finds the supply by `ean` alone.
    pub ean_also: Vec<String>,
    /// The medicine it is the stock of, by its id in the health file
    /// (`health::Medicine::id`); "" none. Read in the health list of supplies
    /// alone (`healthsupplies`).
    pub medicine: String,
    /// When the tie to its medicine was made, Unix seconds: doses due before
    /// it never move the stock (`healthsupplies::wanted`).
    pub medicine_since: Option<i64>,
    /// How many units one take uses; unsaid: read from the take's amount
    /// (`healthsupplies::per_take_of`).
    pub per_take: Option<Qty>,
    /// Where it is kept, in the person's words: "bathroom shelf".
    pub place: String,
    /// How many months it keeps once opened, the usual for its lots (« 24M » on the box); none:
    /// not said. A lot may say its own (`Item::keeps_months`).
    pub keeps_months: Option<u32>,
}

/// What is known of one item of a product: a lot or a box that came in.
/// How many it holds is never stored: the movements say it (`lots`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Item {
    /// Its id: the id of the line that brought it in (`Move::item`, else the line's own id).
    pub id: String,
    /// The day it came in, "2026-12-05"; "" for the day of its line.
    #[serde(rename = "in")]
    pub came_in: String,
    /// Its expiry or best-before day, "2027-01-31"; "" none.
    pub expiry: String,
    /// Its batch or lot number, as printed.
    pub batch: String,
    /// Its order: a number, or a web address.
    pub order: String,
    /// The order's or the invoice's mail, as a `mid:` address.
    pub order_mail: String,
    /// A medicine's box: its own serial number, as its code says it
    /// (`barcodes::Reading::serial`); "" for a box that carries none. A box
    /// read twice is found by it (`healthsupplies::box_of_serial`). Said only
    /// where there is one: any other item reads as it always did.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub serial: String,
    /// How many units it held when full (the supply's `per_pack` when it
    /// came in); none: not known. A box holding less is a started one: taken
    /// first (`Lot::order_key`), and said « 12 of 30 ».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full: Option<Qty>,
    /// The day it was opened, "2026-11-03"; "" while it is not. A medicine's box has its own way
    /// of being started (`full`) and never says it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub opened: String,
    /// How many months it keeps once opened, when it is not its supply's usual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keeps_months: Option<u32>,
    /// The limits it had before its own of now (`Supply::limit_of`), the oldest first
    /// (`expiry_was`), so that what was shared out while one of them held stays shared out as it
    /// was (`Item::limit_was`). Sioul's own mark: written with what changes a limit alone
    /// (`change_item_at`, `change_as`), never given to agents.
    #[serde(skip)]
    pub expiry_was: Vec<ExpiryWas>,
}

/// A limit a lot had, up to a moment (`Item::expiry_was`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpiryWas {
    /// The last second it held, Unix seconds.
    pub upto: i64,
    /// "" for none.
    pub expiry: String,
}

impl Item {
    /// Its limit as it was known at `when`, Unix seconds; none: the one it has now.
    fn limit_was(&self, when: i64) -> Option<&str> {
        self.expiry_was.iter().find(|was| when <= was.upto).map(|was| was.expiry.as_str())
    }
}

impl Supply {
    /// The day `item` is to be used by: its printed expiry, or the day it was opened and the
    /// months it then keeps, whichever comes first; "" for neither. A medicine's box: its expiry.
    pub fn limit_of(&self, item: &Item) -> String {
        let printed = item.expiry.as_str();
        match self.open_until(item) {
            Some(day) if printed.is_empty() || day.as_str() < printed => day,
            _ => printed.to_string(),
        }
    }

    /// The day `item` keeps until for having been opened: its months, else the supply's usual.
    fn open_until(&self, item: &Item) -> Option<String> {
        if !self.medicine.is_empty() {
            return None;
        }
        let months = item.keeps_months.or(self.keeps_months)?;
        let opened: jiff::civil::Date = item.opened.parse().ok()?;
        opened.checked_add(jiff::Span::new().months(i64::from(months))).ok().map(|day| day.to_string())
    }

    /// What it is for: unsaid, every time, so that a supply never set is never hidden.
    pub fn area_of(&self) -> Area {
        Area::parse(&self.area).filter(|a| !a.is_empty()).unwrap_or(Area::ALL)
    }

    /// Its name, else its id.
    pub fn name_shown(&self) -> &str {
        if self.name.trim().is_empty() { &self.id } else { self.name.trim() }
    }
}

/// The supplies of a list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    pub supplies: Vec<Supply>,
    /// Supplies passed over: no id, or an id said twice.
    pub skipped: usize,
}

impl List {
    /// The list of `root` (the notes folder, or `records/` once moved); none
    /// when the file is not there. Err when it is there and cannot be read,
    /// or is no TOML: a supply that does not read is passed over (`skipped`).
    pub fn load(root: &Path) -> Result<List, String> {
        let path = file_in(root);
        let text = match crate::files::read_list(&path) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(List::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        List::of_text(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The list a file's text holds.
    pub fn of_text(text: &str) -> Result<List, String> {
        let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut list = List::default();
        let opening = table.get(OPENING).and_then(toml::Value::as_table);
        for item in table.get(TABLE).and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            match item.as_table().and_then(supply_of) {
                Some(mut supply) if !list.supplies.iter().any(|s| s.id == supply.id) => {
                    supply.opening = opening.and_then(|t| t.get(&supply.id)).and_then(toml::Value::as_integer);
                    list.supplies.push(supply);
                }
                _ => list.skipped += 1,
            }
        }
        Ok(list)
    }

    pub fn get(&self, id: &str) -> Option<&Supply> {
        self.supplies.iter().find(|s| s.id == id)
    }
}

/// A supply read from its table, each field leniently: a value of another
/// type reads as unsaid. None without an id that can be one.
fn supply_of(table: &toml::Table) -> Option<Supply> {
    let text = |key: &str| match table.get(key) {
        Some(toml::Value::String(s)) => s.trim().to_string(),
        Some(toml::Value::Integer(n)) => n.to_string(),
        Some(toml::Value::Float(f)) => f.to_string(),
        _ => String::new(),
    };
    let quantity = |key: &str| table.get(key).and_then(Qty::of_toml).filter(|q| *q >= Qty::ZERO);
    let id = text("id");
    if !is_id(&id) {
        return None;
    }
    Some(Supply {
        id,
        name: text("name"),
        category: text("category"),
        area: Area::parse(&text("area")).filter(|a| !a.is_empty()).map(|a| a.id()).unwrap_or_default(),
        unit: text("unit"),
        buy: text("buy"),
        sell: text("sell"),
        low_at: quantity("low_at"),
        bought_by: quantity("bought_by").filter(|q| !q.is_zero()),
        project: text("project"),
        archived: table.get("archived").and_then(toml::Value::as_bool).unwrap_or(false),
        ean: crate::barcodes::gtin(&text("ean")).unwrap_or_default(),
        sku: text("sku"),
        packaging: text("packaging"),
        reference: text("reference"),
        buy_vat: text("buy_vat"),
        link: text("link"),
        note: text("note"),
        picture: text("picture"),
        fields: table.get("fields").and_then(toml::Value::as_table).map(|t| t.iter().filter(|(k, _)| is_id(k)).map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default(),
        items: items_of(table),
        opening: None,
        per_pack: quantity("per_pack").filter(|q| !q.is_zero()),
        ean_also: table.get("ean_also").and_then(toml::Value::as_array).map(|codes| codes.iter().filter_map(|c| c.as_str().and_then(crate::barcodes::gtin)).collect()).unwrap_or_default(),
        medicine: text("medicine"),
        medicine_since: table.get("medicine_since").and_then(toml::Value::as_integer),
        per_take: quantity("per_take").filter(|q| !q.is_zero()),
        place: text("place"),
        keeps_months: table.get("keeps_months").and_then(months_of),
    })
}

/// The items of a supply's table (`[[supply.item]]`), each leniently; one
/// without an id, or with an id said twice, passed over.
fn items_of(table: &toml::Table) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for value in table.get("item").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default() {
        let Some(t) = value.as_table() else { continue };
        let text = |key: &str| t.get(key).and_then(toml::Value::as_str).map(str::trim).unwrap_or("").to_string();
        let day = |key: &str| day_of(&text(key)).unwrap_or_default();
        let id = text("id");
        if id.is_empty() || out.iter().any(|i| i.id == id) {
            continue;
        }
        let full = t.get("full").and_then(Qty::of_toml).filter(|q| *q > Qty::ZERO);
        out.push(Item { id, came_in: day("in"), expiry: day("expiry"), batch: text("batch"), order: text("order"), order_mail: text("order_mail"), serial: text("serial"), full, opened: day("opened"), keeps_months: t.get("keeps_months").and_then(months_of), expiry_was: expiries_were(t) });
    }
    out
}

/// The most months a thing is said to keep once opened: fifty years.
const MONTHS_MOST: u32 = 600;

/// A number of months as a list holds it, one that can be.
fn months_of(value: &toml::Value) -> Option<u32> {
    value.as_integer().and_then(|n| u32::try_from(n).ok()).filter(|n| (1..=MONTHS_MOST).contains(n))
}

/// How many months something keeps once opened, as a person reads it on a box: "24M", "24",
/// "24 mois", "24 months", or in years, "2 ans", "2 years". None when it is not one.
pub fn months_typed(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase();
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (number, word) = text.split_at(digits);
    let each = match word.trim().trim_end_matches('.') {
        "" | "m" | "mo" | "mois" | "month" | "months" => 1,
        "a" | "an" | "ans" | "y" | "yr" | "year" | "years" => 12,
        _ => return None,
    };
    number.parse::<u32>().ok().and_then(|n| n.checked_mul(each)).filter(|n| (1..=MONTHS_MOST).contains(n))
}

/// The limits a lot had before its own (`Item::expiry_was`), in the order they held; what does
/// not read passed over.
fn expiries_were(table: &toml::Table) -> Vec<ExpiryWas> {
    let mut out: Vec<ExpiryWas> = table
        .get("expiry_was")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
        .filter_map(|t| Some(ExpiryWas { upto: t.get("upto")?.as_integer()?, expiry: day_of(t.get("expiry")?.as_str()?).unwrap_or_default() }))
        .collect();
    out.sort_by_key(|was| was.upto);
    out
}

/// A day as written, "2026-12-05", checked; none when it is not one.
pub fn day_of(text: &str) -> Option<String> {
    let text = text.trim();
    text.parse::<jiff::civil::Date>().ok().map(|d| d.to_string()).filter(|d| d == text)
}

/// A day as a person writes it, as the list keeps it: "31/10/2026", "31.10.26", "2026-10-31",
/// "31102026"; the day first, as both languages of Sioul write it. None when it is not one.
pub fn day_typed(text: &str) -> Option<String> {
    day_together(text.trim()).or_else(|| day_apart(text))
}

/// A day typed in eight digits alone, as the number keys of a phone give it: "31102026", or the
/// year first, "20261031", which is never a day of the other kind too.
fn day_together(digits: &str) -> Option<String> {
    if digits.len() != 8 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    day_apart(&format!("{}/{}/{}", &digits[..2], &digits[2..4], &digits[4..])).or_else(|| day_apart(&format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..])))
}

/// A month typed in six digits alone: "102026", or the year first, "202610", unless they are a
/// day of a year on two digits as well ("201012"): in doubt, none.
fn month_together(digits: &str) -> Option<String> {
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year_first = || day_apart(&format!("{}/{}/{}", &digits[..2], &digits[2..4], &digits[4..])).is_none().then(|| expiry_apart(&format!("{}-{}", &digits[..4], &digits[4..]))).flatten();
    expiry_apart(&format!("{}/{}", &digits[..2], &digits[2..])).or_else(year_first)
}

/// `day_typed`, its numbers apart.
fn day_apart(text: &str) -> Option<String> {
    let parts = numbers_typed(text)?;
    let [a, b, c] = parts.as_slice() else { return None };
    let (day, year) = if a.len() == 4 { (c, a) } else { (a, c) };
    jiff::civil::Date::new(year_typed(year)?, two_digits(b)?, two_digits(day)?).ok().map(|d| d.to_string())
}

/// An expiry as a person reads it on a box, as the list keeps it: a day (`day_typed`), or a
/// month alone, "10/26", "10/2026", "2026-10", "102026", which is its last day. None when it is
/// neither.
pub fn expiry_typed(text: &str) -> Option<String> {
    day_together(text.trim()).or_else(|| month_together(text.trim())).or_else(|| expiry_apart(text))
}

/// `expiry_typed`, its numbers apart: what a box prints, where digits alone may be a lot number.
pub fn expiry_apart(text: &str) -> Option<String> {
    let parts = numbers_typed(text)?;
    let [a, b] = parts.as_slice() else { return day_apart(text) };
    let (month, year) = if a.len() == 4 { (b, a) } else { (a, b) };
    jiff::civil::Date::new(year_typed(year)?, two_digits(month)?, 1).ok().map(|d| d.last_of_month().to_string())
}

/// The numbers of a date typed, apart by "/", ".", "-" or a space; none when anything else is in it.
fn numbers_typed(text: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = text.trim().split(|c: char| matches!(c, '/' | '.' | '-') || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
    parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())).then_some(parts)
}

/// A year on four digits, or on two: one of this century's.
fn year_typed(digits: &str) -> Option<i16> {
    let year: i16 = digits.parse().ok()?;
    match digits.len() {
        4 if year >= 1900 => Some(year),
        2 => Some(2000 + year),
        _ => None,
    }
}

/// A day's or a month's number, on one digit or two.
fn two_digits(digits: &str) -> Option<i8> {
    (digits.len() <= 2).then(|| digits.parse().ok()).flatten()
}

/// The list's file in `root`.
pub fn file_in(root: &Path) -> PathBuf {
    root.join(FILE)
}

/// An id made once from a name, unique in `taken`: its letters without
/// accents, lowercase, words joined by dashes ("Gift cards" → "gift-cards").
pub fn id_for(name: &str, taken: &[&str]) -> String {
    let folded: String = crate::text::fold(name.trim()).into_iter().collect();
    let mut base = crate::config::slug(&folded);
    base.truncate(40);
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "supply".to_string() } else { base };
    std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).find(|id| !taken.contains(&id.as_str())).unwrap_or(base)
}

/// What a supply's form changed, each field when it changed; an empty text
/// takes its key out (unsaid again).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Change {
    pub name: Option<String>,
    pub category: Option<String>,
    pub area: Option<String>,
    pub unit: Option<String>,
    pub buy: Option<String>,
    pub sell: Option<String>,
    /// As typed: "10", "" for never low.
    pub low_at: Option<String>,
    pub bought_by: Option<String>,
    pub project: Option<String>,
    pub archived: Option<bool>,
    /// As typed: digits, spaces allowed; checked (`barcodes::gtin`).
    pub ean: Option<String>,
    pub sku: Option<String>,
    pub packaging: Option<String>,
    pub reference: Option<String>,
    pub buy_vat: Option<String>,
    pub link: Option<String>,
    pub note: Option<String>,
    pub picture: Option<String>,
    /// Custom fields changed, by id: a text, a number or a yes-no; an empty
    /// text takes the value out.
    pub fields: Option<BTreeMap<String, toml::Value>>,
    /// As typed: "30"; "" for unsaid.
    pub per_pack: Option<String>,
    /// As typed: "1", "0,5"; "" for unsaid (read from the take's amount).
    pub per_take: Option<String>,
    /// Every other code, as typed, each checked (`barcodes::gtin`); an empty list takes the key out.
    pub ean_also: Option<Vec<String>>,
    /// The medicine's id; "" unties, and takes `medicine_since` out with it.
    /// Through `healthsupplies::tie`, which refuses a second supply for one medicine.
    pub medicine: Option<String>,
    /// When the tie was made (Unix seconds), written with `medicine`.
    pub medicine_since: Option<i64>,
    pub place: Option<String>,
    /// As typed (`months_typed`): "24", "24M"; "" for not said.
    pub keeps_months: Option<String>,
}

/// Why a change was refused, as a word of the translations, with what was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub word: &'static str,
    pub what: String,
}

impl Refused {
    pub(crate) fn new(word: &'static str, what: impl Into<String>) -> Refused {
        Refused { word, what: what.into() }
    }

    /// In the window's words.
    pub fn sentence(&self, tr: &crate::i18n::Translator) -> String {
        let mut args = crate::i18n::args();
        args.set("what", self.what.clone());
        tr.text(self.word, Some(&args))
    }
}

impl From<crate::filelock::LockRefused> for Refused {
    fn from(refused: crate::filelock::LockRefused) -> Refused {
        Refused::new("supplies-locked", refused.path().display().to_string())
    }
}

/// The supply `id` of `root`'s list changed key by key (a new one made, its
/// id from its name, when `id` is empty), every other key, supply and
/// comment kept, under the file's lock; never written over a file that does
/// not read. Returns its id.
pub fn change(root: &Path, id: &str, change: &Change) -> Result<String, Refused> {
    change_among(root, id, change, &[])
}

/// `change`, a new supply's id made unique among `elsewhere` too: the ids of
/// another list beside this one (`healthsupplies::Shelves`: the plain list
/// and the health one), since a task's line and an address name a supply by
/// its id alone.
pub fn change_among(root: &Path, id: &str, change: &Change, elsewhere: &[String]) -> Result<String, Refused> {
    change_as(root, id, change, elsewhere, None, now_second())
}

/// A new supply made under the id `id` rather than one made from its name
/// (`healthsupplies::Shelves::add`: a medicine's supply, whose id says
/// nothing of its name); were it taken, here or in `elsewhere`, a number is
/// added to it as to any other. Returns its id.
pub fn add_as(root: &Path, id: &str, change: &Change, elsewhere: &[String]) -> Result<String, Refused> {
    change_as(root, "", change, elsewhere, Some(id), now_second())
}

/// Now, Unix seconds.
fn now_second() -> i64 {
    crate::zone::now().timestamp().as_second()
}

/// `change_among` and `add_as` at `now`, Unix seconds.
fn change_as(root: &Path, id: &str, change: &Change, elsewhere: &[String], given: Option<&str>, now: i64) -> Result<String, Refused> {
    let file = file_in(root);
    crate::filelock::with_lock(&file, || {
        let text = match crate::files::read_list(&file) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(Refused::new("supplies-unreadable", format!("{}: {e}", file.display()))),
        };
        // A list that does not read is never written over: what it holds would be lost.
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Refused::new("supplies-unreadable", format!("{}: {e}", file.display())))?;
        let read = List::of_text(&text).map_err(|e| Refused::new("supplies-unreadable", format!("{}: {e}", file.display())))?;
        let new = id.trim().is_empty();
        let id = if new {
            let name = change.name.as_deref().unwrap_or("").trim();
            if name.is_empty() {
                return Err(Refused::new("supplies-name-needed", ""));
            }
            let taken: Vec<&str> = read.supplies.iter().map(|s| s.id.as_str()).chain(elsewhere.iter().map(String::as_str)).collect();
            id_for(given.map(str::trim).filter(|given| !given.is_empty()).unwrap_or(name), &taken)
        } else {
            id.trim().to_string()
        };
        let list = doc.entry(TABLE).or_insert(Node::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| Refused::new("supplies-unreadable", format!("{}: `{TABLE}`", file.display())))?;
        if new {
            let mut table = toml_edit::Table::new();
            table.insert("id", toml_edit::value(id.as_str()));
            list.push(table);
        }
        let table = list.iter_mut().find(|t| t.get("id").and_then(Node::as_str) == Some(id.as_str())).ok_or_else(|| Refused::new("supplies-gone", id.clone()))?;
        let ean = match &change.ean {
            Some(typed) if !typed.trim().is_empty() => Some(crate::barcodes::gtin(typed).ok_or_else(|| Refused::new("supplies-ean-unreadable", typed.trim()))?),
            other => other.clone(),
        };
        // A word that is no domain is refused, never read as none said: what was said before would go with it.
        if let Some(typed) = change.area.as_deref().filter(|t| t.split(['+', ',', ' ', '/']).any(|word| !word.is_empty() && Area::parse(word).is_none())) {
            return Err(Refused::new("supplies-area-unreadable", typed.trim()));
        }
        // Other months once opened: another limit for its opened lots, and nothing any of them holds moves.
        let (months, were) = match change.keeps_months.as_deref().map(str::trim) {
            None => (None, Vec::new()),
            Some(typed) => {
                let months = if typed.is_empty() { None } else { Some(months_typed(typed).ok_or_else(|| Refused::new("supplies-months-unreadable", typed))?) };
                (Some(months), read.get(&id).filter(|_| is_plain(root)).map(|was| limits_kept(root, was, &Supply { keeps_months: months, ..was.clone() }, now)).unwrap_or_default())
            }
        };
        let texts: [(&str, &Option<String>); 16] = [
            ("name", &change.name),
            ("category", &change.category),
            ("unit", &change.unit),
            ("buy", &change.buy),
            ("sell", &change.sell),
            ("project", &change.project),
            ("area", &change.area),
            ("ean", &ean),
            ("sku", &change.sku),
            ("packaging", &change.packaging),
            ("reference", &change.reference),
            ("buy_vat", &change.buy_vat),
            ("link", &change.link),
            ("note", &change.note),
            ("picture", &change.picture),
            ("place", &change.place),
        ];
        for (key, value) in texts {
            let Some(value) = value else { continue };
            let value = if key == "area" { Area::parse(value).filter(|a| !a.is_empty()).map(|a| a.id()).unwrap_or_default() } else { value.trim().to_string() };
            if value.is_empty() {
                table.remove(key);
            } else {
                put(table, key, toml_edit::value(value));
            }
        }
        for (key, value) in [("low_at", &change.low_at), ("bought_by", &change.bought_by), ("per_pack", &change.per_pack), ("per_take", &change.per_take)] {
            let Some(value) = value else { continue };
            if value.trim().is_empty() {
                table.remove(key);
                continue;
            }
            let quantity = Qty::parse(value).filter(|q| *q >= Qty::ZERO).ok_or_else(|| Refused::new("supplies-number-unreadable", value.trim()))?;
            put(table, key, Node::Value(quantity.toml()));
        }
        match months {
            Some(Some(months)) => put(table, "keeps_months", toml_edit::value(i64::from(months))),
            Some(None) => {
                table.remove("keeps_months");
            }
            None => {}
        }
        for (item, were) in were {
            if let Some(t) = table.get_mut("item").and_then(Node::as_array_of_tables_mut).and_then(|items| items.iter_mut().find(|t| t.get("id").and_then(Node::as_str) == Some(item.as_str()))) {
                put_limits(t, were);
            }
        }
        if let Some(archived) = change.archived {
            if archived {
                put(table, "archived", toml_edit::value(true));
            } else {
                table.remove("archived");
            }
        }
        if let Some(fields) = &change.fields {
            set_fields(table, fields);
        }
        if let Some(codes) = &change.ean_also {
            let mut also = toml_edit::Array::new();
            for typed in codes.iter().filter(|c| !c.trim().is_empty()) {
                let code = crate::barcodes::gtin(typed).ok_or_else(|| Refused::new("supplies-ean-unreadable", typed.trim()))?;
                if !also.iter().any(|c| c.as_str() == Some(code.as_str())) {
                    also.push(code);
                }
            }
            if also.is_empty() {
                table.remove("ean_also");
            } else {
                put(table, "ean_also", toml_edit::value(also));
            }
        }
        if let Some(medicine) = &change.medicine {
            if medicine.trim().is_empty() {
                table.remove("medicine");
                table.remove("medicine_since");
            } else {
                put(table, "medicine", toml_edit::value(medicine.trim()));
                if let Some(since) = change.medicine_since {
                    put(table, "medicine_since", toml_edit::value(since));
                }
            }
        }
        // What it now says must read back as the list, else nothing is written.
        let written = doc.to_string();
        let back = List::of_text(&written).map_err(|e| Refused::new("supplies-unreadable", e))?;
        if back.get(&id).is_none() {
            return Err(Refused::new("supplies-unreadable", id));
        }
        write_whole(&file, &written).map_err(|e| Refused::new("supplies-unreadable", e))?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(id)
    })
}

/// Supply `id` taken out of `root`'s list, its table given back as the list held it (its
/// items, its own fields, every key a newer Sioul wrote), so that its Undo puts back the same
/// supply under the same id (`put_supply_back`). Its movements stay: its history is theirs.
pub fn take_supply(root: &Path, id: &str) -> Result<String, Refused> {
    let file = file_in(root);
    crate::filelock::with_lock(&file, || {
        let text = crate::files::read_list(&file).ok().flatten().ok_or_else(|| Refused::new("supplies-gone", id))?;
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Refused::new("supplies-unreadable", format!("{}: {e}", file.display())))?;
        let list = doc.get_mut(TABLE).and_then(Node::as_array_of_tables_mut).ok_or_else(|| Refused::new("supplies-gone", id))?;
        let at = list.iter().position(|t| t.get("id").and_then(Node::as_str) == Some(id)).ok_or_else(|| Refused::new("supplies-gone", id))?;
        let table = list.get(at).cloned().ok_or_else(|| Refused::new("supplies-gone", id))?;
        list.remove(at);
        write_whole(&file, &crate::files::list_text(doc.to_string())).map_err(|e| Refused::new("supplies-unreadable", e))?;
        crate::changes::said(crate::changes::Kind::Supplies);
        let mut kept = DocumentMut::new();
        let mut one = ArrayOfTables::new();
        one.push(table);
        kept.insert(TABLE, Node::ArrayOfTables(one));
        Ok(kept.to_string())
    })
}

/// A supply taken out (`take_supply`) put back whole at the end of the list, under its own
/// id; its id. Refused when a supply of that id is there again, and never written over a
/// list that does not read.
pub fn put_supply_back(root: &Path, kept: &str) -> Result<String, Refused> {
    let file = file_in(root);
    let read: DocumentMut = kept.parse().map_err(|e: toml_edit::TomlError| Refused::new("supplies-unreadable", e.to_string()))?;
    let mut table = read.get(TABLE).and_then(Node::as_array_of_tables).and_then(|list| list.get(0)).cloned().ok_or_else(|| Refused::new("supplies-gone", ""))?;
    // Its places (and its items' and fields') were the kept text's: with them it would print
    // among the list's own tables, and an earlier supply's items would come out under it
    // (review 34 R34-2). Without a place, it prints after the last table.
    crate::rotation::unplaced(&mut table);
    let id = table.get("id").and_then(Node::as_str).ok_or_else(|| Refused::new("supplies-gone", ""))?.to_string();
    crate::filelock::with_lock(&file, || {
        let text = match crate::files::read_list(&file) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(Refused::new("supplies-unreadable", format!("{}: {e}", file.display()))),
        };
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Refused::new("supplies-unreadable", format!("{}: {e}", file.display())))?;
        if List::of_text(&text).map_err(|e| Refused::new("supplies-unreadable", e))?.get(&id).is_some() {
            return Err(Refused::new("supplies-there-again", id.clone()));
        }
        doc.entry(TABLE).or_insert(Node::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| Refused::new("supplies-unreadable", format!("{}: `{TABLE}`", file.display())))?.push(table);
        let written = doc.to_string();
        List::of_text(&written).map_err(|e| Refused::new("supplies-unreadable", e))?;
        write_whole(&file, &written).map_err(|e| Refused::new("supplies-unreadable", e))?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(id)
    })
}

/// Custom fields' values written in a supply's table (`fields.<id>`), each
/// key by key; an empty text takes the value out, and the table with its last.
fn set_fields(table: &mut toml_edit::Table, fields: &BTreeMap<String, toml::Value>) {
    if !table.contains_key("fields") {
        let mut t = toml_edit::Table::new();
        t.set_implicit(true);
        table.insert("fields", Node::Table(t));
    }
    let Some(t) = table.get_mut("fields").and_then(Node::as_table_like_mut) else { return };
    for (id, value) in fields.iter().filter(|(id, _)| is_id(id)) {
        let value = match value {
            toml::Value::String(text) if text.trim().is_empty() => None,
            toml::Value::String(text) => Some(toml_edit::Value::from(text.trim())),
            toml::Value::Boolean(on) => Some(toml_edit::Value::from(*on)),
            toml::Value::Integer(n) => Some(toml_edit::Value::from(*n)),
            toml::Value::Float(f) => Some(toml_edit::Value::from(*f)),
            _ => None,
        };
        match value {
            Some(value) => {
                t.insert(id, Node::Value(value));
            }
            None => {
                t.remove(id);
            }
        }
    }
    if t.is_empty() {
        table.remove("fields");
    }
}

/// `item` written at `key` of `table`: a key there keeps its place and the spaces around its value.
fn put(table: &mut toml_edit::Table, key: &str, item: Node) {
    match table.get_mut(key) {
        Some(old) => {
            let mut item = item;
            if let (Some(was), Some(now)) = (old.as_value(), item.as_value_mut()) {
                *now.decor_mut() = was.decor().clone();
            }
            *old = item;
        }
        None => {
            table.insert(key, item);
        }
    }
}

/// A file written beside then renamed over its place, put on the disk
/// (`files::write_whole`): never half a file. Its folder must be there (the
/// movements' one is made by `record` while the lists' folder is).
fn write_whole(file: &Path, text: &str) -> Result<(), String> {
    let temporary = file.with_extension("toml.new");
    crate::files::write_whole(file, &temporary, text).map_err(|e| format!("{}: {e}", file.display()))
}

// ---------------------------------------------------------------- the movements

/// What a movement says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// There are `quantity` now.
    #[default]
    Count,
    /// So many more.
    Received,
    /// So many fewer.
    Used,
}

impl Kind {
    fn read(word: &str) -> Option<Kind> {
        match word.trim() {
            "count" => Some(Kind::Count),
            "received" => Some(Kind::Received),
            "used" => Some(Kind::Used),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Kind::Count => "count",
            Kind::Received => "received",
            Kind::Used => "used",
        }
    }
}

/// One movement of a supply.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Move {
    pub id: String,
    /// When it was said, Unix seconds: of several lines of one id, the latest wins.
    pub at: i64,
    /// When it happened, Unix seconds, when not when it was said: a task's
    /// completion for what it used, so that a correction said after a count
    /// counts where the use was (`when`).
    pub on: Option<i64>,
    pub supply: String,
    pub kind: Kind,
    pub quantity: Qty,
    /// The task's UID, for a use and for what a task to resupply brought.
    pub task: String,
    /// The record of a client's file it was used for (`for`,
    /// `sioul:client/<id>/db/<kind>/<row>`, docs/clients.md); "" none.
    #[serde(rename = "for", skip_serializing_if = "String::is_empty")]
    pub for_row: String,
    /// The item it is about (`Item::id`): what came in as that item, what
    /// was taken from it, or a count that put it right; "" for the product
    /// as a whole (an older Sioul's lines, a task's use).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
    /// A count of one lot alone (`item`): how many that lot holds, the others
    /// left as they are (`lots`). `quantity` is then the product's total as
    /// it stood, which is what an older Sioul reads. None for a count of the
    /// product, and for a count an older Sioul wrote. With its `task` said, a box
    /// taken back to a pharmacy (`returned`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds: Option<Qty>,
    /// A dose's line in the health list (`healthsupplies`): the dose it was
    /// written for, by its key (`<medicine>@<Unix seconds>`). Once written,
    /// the line changes only on an answer found under that key. "" for any
    /// other line. An older reader of the plain list passes the key over.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dose: String,
    /// A dose's line: the units its take used when the line was written,
    /// which the line goes back to when its dose is no longer said not taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per: Option<Qty>,
    /// A dose's line: the answer it was written from, "taken" or "skipped";
    /// "" while only the plan says it. A mark an older Sioul gave is
    /// dropped a week after it was said, before the line is final: the line
    /// that holds its answer then stays as written.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// The device whose file it was read from (not written).
    #[serde(skip)]
    pub device: String,
}

/// What a device last saw of a medicine's plan, in the health list
/// (`healthsupplies::settle`): kept in that device's own file of movements,
/// one for each supply tied to a medicine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub supply: String,
    /// The plan as this device last read it, as one word (`healthsupplies::plan_print`).
    pub print: String,
    /// When this device saw it become so (Unix seconds); 0: as far back as it knows.
    pub since: i64,
    /// The plan itself, as text (`healthsupplies::plan_kept`): the medicine's
    /// amount, schedule, last day and pause. What `settle` goes by, when the
    /// plan changes, for the doses that fell due before the change and have
    /// no line yet. Empty in a note written before plans were kept.
    pub medicine: String,
    /// How its doses left its stock then: "due", "taken", "off".
    pub counts: String,
    /// When a change last gave the day another number of takes (Unix
    /// seconds), at `since` or before it; 0: none known. A line of that day
    /// whose dose fell due before it stays its own dose's, never passed to
    /// the take that has its rank now.
    pub renumbered: i64,
    /// The device whose file it was read from (not written).
    pub device: String,
}

impl Move {
    /// A box taken back to a pharmacy (`medicine_returns`), which no hand counted.
    pub fn returned(&self) -> bool {
        self.kind == Kind::Count && self.holds.is_some() && !self.task.is_empty()
    }

    /// When it happened.
    pub fn when(&self) -> i64 {
        self.on.unwrap_or(self.at)
    }
}

/// The movements of every device, as read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moves {
    /// Every line, in reading order: the devices' files by name, each in its order.
    pub lines: Vec<Move>,
    /// The tasks to resupply made already, by UID, on any device: never made again.
    pub made: BTreeSet<String>,
    /// The files that did not read, by name: passed over, said.
    pub unreadable: Vec<String>,
    /// This device's own file does not read: nothing is written into it.
    pub own_unreadable: bool,
    /// What each device last saw of each medicine's plan (the health list alone).
    pub plans: Vec<Plan>,
    /// The expired boxes put on a task to take them back, by any device (the health list alone).
    pub listed: Vec<Listed>,
}

/// A medicine's expired box put on the task that takes it back to a
/// pharmacy (`medicine_returns`), kept in the file of movements of the
/// device that wrote it: a box listed once, by any device, is never listed again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    /// The task's UID as it was made.
    pub task: String,
    pub supply: String,
    /// The box (`Item::id`).
    pub item: String,
    /// Its line on the task's checklist, as written.
    pub line: String,
    /// When, Unix seconds.
    pub at: i64,
}

/// The movements' folder in `root`.
pub fn moves_dir(root: &Path) -> PathBuf {
    root.join(MOVES)
}

/// The name of a device's file: its id in the sharing, made safe as a file
/// name; a device that never shared its own word.
pub fn device_file(device: &str) -> String {
    let safe: String = device.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{}.toml", if safe.is_empty() { "this-device" } else { &safe })
}

/// Every device's movements in `root`; `device` this one's.
pub fn read_moves(root: &Path, device: &str) -> Moves {
    let mut moves = Moves::default();
    let own = device_file(device);
    let Ok(dir) = crate::files::read_dir(moves_dir(root)) else { return moves };
    let mut files: Vec<String> = dir.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".toml") && !n.starts_with('.')).collect();
    files.sort();
    for name in files {
        let path = moves_dir(root).join(&name);
        let parsed = crate::files::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| toml::from_str::<toml::Table>(&text).map_err(|e| e.to_string()));
        let Ok(table) = parsed else {
            moves.own_unreadable |= name == own;
            moves.unreadable.push(name);
            continue;
        };
        let from = name.trim_end_matches(".toml").to_string();
        for item in table.get("move").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            if let Some(line) = item.as_table().and_then(|t| move_of(t, &from)) {
                moves.lines.push(line);
            }
        }
        for item in table.get("plan").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            let Some(plan) = item.as_table() else { continue };
            let text = |key: &str| plan.get(key).and_then(toml::Value::as_str).map(str::trim).unwrap_or("").to_string();
            if !text("supply").is_empty() {
                moves.plans.push(Plan {
                    supply: text("supply"),
                    print: text("print"),
                    since: plan.get("since").and_then(toml::Value::as_integer).unwrap_or(0),
                    medicine: plan.get("medicine").and_then(toml::Value::as_str).unwrap_or("").to_string(),
                    counts: text("counts"),
                    // `true`, as first written: at `since`.
                    renumbered: match plan.get("renumbered") {
                        Some(toml::Value::Integer(at)) => *at,
                        Some(toml::Value::Boolean(true)) => plan.get("since").and_then(toml::Value::as_integer).unwrap_or(0),
                        _ => 0,
                    },
                    device: from.clone(),
                });
            }
        }
        for item in table.get("made").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            if let Some(task) = item.as_table().and_then(|t| t.get("task")).and_then(toml::Value::as_str).filter(|t| !t.is_empty()) {
                moves.made.insert(task.to_string());
            }
        }
        for one in table.get("listed").and_then(toml::Value::as_array).map(Vec::as_slice).unwrap_or_default().iter().filter_map(toml::Value::as_table) {
            let text = |key: &str| one.get(key).and_then(toml::Value::as_str).unwrap_or("").to_string();
            let listed = Listed { task: text("task"), supply: text("supply"), item: text("item"), line: text("line"), at: one.get("at").and_then(toml::Value::as_integer).unwrap_or(0) };
            if !listed.task.is_empty() && !listed.supply.is_empty() && !listed.item.is_empty() {
                moves.listed.push(listed);
            }
        }
    }
    moves
}

/// A movement read from its table; none when it lacks what it must say.
fn move_of(table: &toml::Table, device: &str) -> Option<Move> {
    let text = |key: &str| table.get(key).and_then(toml::Value::as_str).map(str::trim).unwrap_or("").to_string();
    let id = text("id");
    let supply = text("supply");
    let kind = Kind::read(&text("kind"))?;
    let at = table.get("at").and_then(toml::Value::as_integer)?;
    let quantity = table.get("quantity").and_then(Qty::of_toml).filter(|q| *q >= Qty::ZERO)?;
    if id.is_empty() || supply.is_empty() {
        return None;
    }
    let on = table.get("on").and_then(toml::Value::as_integer);
    let per = table.get("per").and_then(Qty::of_toml).filter(|q| *q >= Qty::ZERO);
    let holds = table.get("holds").and_then(Qty::of_toml).filter(|q| *q >= Qty::ZERO && kind == Kind::Count && !text("item").is_empty());
    Some(Move { id, at, on, supply, kind, quantity, task: text("task"), for_row: text("for"), item: text("item"), holds, dose: text("dose"), per, said: text("said"), device: device.to_string() })
}

/// A task to resupply made, kept so that it is never made again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub task: String,
    pub supply: String,
    pub at: i64,
}

/// `lines` and `made` written into this device's own file, under its lock:
/// a line of the same id said before it (an earlier word on that id) taken
/// out, so that the file holds each id once; every other line and table
/// kept. Never over a file that does not read.
pub fn record(root: &Path, device: &str, lines: &[Move], made: &[Made]) -> Result<(), String> {
    if lines.is_empty() && made.is_empty() {
        return Ok(());
    }
    let file = moves_dir(root).join(device_file(device));
    // The movements' folder made while the lists' folder is there; that folder missing is said, never made.
    crate::files::create_below(root, &moves_dir(root)).map_err(|e| format!("{}: {e}", file.display()))?;
    crate::filelock::with_lock(&file, || {
        let text = match crate::files::read_list_in(&file, root) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| format!("{}: {e}", file.display()))?;
        toml::from_str::<toml::Table>(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        {
            let list = doc.entry("move").or_insert(Node::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| format!("{}: `move`", file.display()))?;
            for line in lines {
                // An earlier word on this id, here, goes: the file holds each id once, its latest.
                let earlier: Vec<usize> = list.iter().enumerate().filter(|(_, t)| t.get("id").and_then(Node::as_str) == Some(line.id.as_str()) && t.get("at").and_then(Node::as_integer).is_none_or(|at| at <= line.at)).map(|(i, _)| i).collect();
                for i in earlier.into_iter().rev() {
                    list.remove(i);
                }
                let mut table = toml_edit::Table::new();
                table.insert("id", toml_edit::value(line.id.as_str()));
                table.insert("at", toml_edit::value(line.at));
                if let Some(on) = line.on.filter(|on| *on != line.at) {
                    table.insert("on", toml_edit::value(on));
                }
                table.insert("supply", toml_edit::value(line.supply.as_str()));
                table.insert("kind", toml_edit::value(line.kind.word()));
                table.insert("quantity", Node::Value(line.quantity.toml()));
                if !line.task.is_empty() {
                    table.insert("task", toml_edit::value(line.task.as_str()));
                }
                if !line.for_row.is_empty() {
                    table.insert("for", toml_edit::value(line.for_row.as_str()));
                }
                if !line.item.is_empty() {
                    table.insert("item", toml_edit::value(line.item.as_str()));
                }
                if let Some(holds) = line.holds {
                    table.insert("holds", Node::Value(holds.toml()));
                }
                if !line.dose.is_empty() {
                    table.insert("dose", toml_edit::value(line.dose.as_str()));
                }
                if let Some(per) = line.per {
                    table.insert("per", Node::Value(per.toml()));
                }
                if !line.said.is_empty() {
                    table.insert("said", toml_edit::value(line.said.as_str()));
                }
                list.push(table);
            }
        }
        if !made.is_empty() {
            let list = doc.entry("made").or_insert(Node::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| format!("{}: `made`", file.display()))?;
            for one in made {
                if list.iter().any(|t| t.get("task").and_then(Node::as_str) == Some(one.task.as_str())) {
                    continue;
                }
                let mut table = toml_edit::Table::new();
                table.insert("task", toml_edit::value(one.task.as_str()));
                table.insert("supply", toml_edit::value(one.supply.as_str()));
                table.insert("at", toml_edit::value(one.at));
                list.push(table);
            }
        }
        write_whole(&file, &doc.to_string())?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(())
    })
}

/// What this device sees of a medicine's plan (`Plan`), written into its own
/// file of movements under its lock, in place of what it said of that supply
/// before; every line and other table kept. Never over a file that does not read.
pub fn note_plan(root: &Path, device: &str, plan: &Plan) -> Result<(), String> {
    let file = moves_dir(root).join(device_file(device));
    crate::files::create_below(root, &moves_dir(root)).map_err(|e| format!("{}: {e}", file.display()))?;
    crate::filelock::with_lock(&file, || {
        let text = match crate::files::read_list_in(&file, root) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| format!("{}: {e}", file.display()))?;
        toml::from_str::<toml::Table>(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        // A `plan` that reads but is no array of tables (an inline array, a lone table): written again as one, each note kept.
        if doc.get("plan").is_some_and(|node| !node.is_array_of_tables()) {
            let mut list = ArrayOfTables::new();
            match doc.remove("plan") {
                Some(Node::Value(toml_edit::Value::Array(notes))) => {
                    for note in notes.iter().filter_map(toml_edit::Value::as_inline_table) {
                        list.push(note.clone().into_table());
                    }
                }
                Some(Node::Table(note)) if note.get("supply").is_some_and(Node::is_str) => list.push(note),
                _ => {}
            }
            doc.insert("plan", Node::ArrayOfTables(list));
        }
        let list = doc.entry("plan").or_insert(Node::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| format!("{}: `plan`", file.display()))?;
        list.retain(|t| t.get("supply").and_then(Node::as_str) != Some(plan.supply.as_str()));
        let mut table = toml_edit::Table::new();
        table.insert("supply", toml_edit::value(plan.supply.as_str()));
        table.insert("print", toml_edit::value(plan.print.as_str()));
        table.insert("since", toml_edit::value(plan.since));
        if !plan.medicine.is_empty() {
            table.insert("medicine", toml_edit::value(plan.medicine.as_str()));
        }
        if !plan.counts.is_empty() {
            table.insert("counts", toml_edit::value(plan.counts.as_str()));
        }
        if plan.renumbered > 0 {
            table.insert("renumbered", toml_edit::value(plan.renumbered));
        }
        list.push(table);
        write_whole(&file, &doc.to_string())?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(())
    })
}

/// The expired boxes put on a task (`Listed`), written into this device's
/// own file of movements under its lock; one it says already is left as it
/// is, every other line and table kept. Never over a file that does not read.
pub fn note_listed(root: &Path, device: &str, boxes: &[Listed]) -> Result<(), String> {
    if boxes.is_empty() {
        return Ok(());
    }
    let file = moves_dir(root).join(device_file(device));
    crate::files::create_below(root, &moves_dir(root)).map_err(|e| format!("{}: {e}", file.display()))?;
    crate::filelock::with_lock(&file, || {
        let text = match crate::files::read_list_in(&file, root) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| format!("{}: {e}", file.display()))?;
        toml::from_str::<toml::Table>(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let list = doc.entry("listed").or_insert(Node::ArrayOfTables(ArrayOfTables::new())).as_array_of_tables_mut().ok_or_else(|| format!("{}: `listed`", file.display()))?;
        for one in boxes {
            let says = |t: &toml_edit::Table, key: &str, value: &str| t.get(key).and_then(Node::as_str) == Some(value);
            if list.iter().any(|t| says(t, "task", &one.task) && says(t, "supply", &one.supply) && says(t, "item", &one.item)) {
                continue;
            }
            let mut table = toml_edit::Table::new();
            for (key, value) in [("task", &one.task), ("supply", &one.supply), ("item", &one.item), ("line", &one.line)] {
                table.insert(key, toml_edit::value(value.as_str()));
            }
            table.insert("at", toml_edit::value(one.at));
            list.push(table);
        }
        write_whole(&file, &doc.to_string())?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(())
    })
}

/// The line `id` taken out of this device's own file, under its lock (a count taken back by
/// its Undo: the inventory's row given back); every other line kept. None there: nothing done.
pub fn unrecord(root: &Path, device: &str, id: &str) -> Result<(), String> {
    let file = moves_dir(root).join(device_file(device));
    crate::filelock::with_lock(&file, || {
        let text = match crate::files::read_list_in(&file, root) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(()),
            Err(e) => return Err(format!("{}: {e}", file.display())),
        };
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| format!("{}: {e}", file.display()))?;
        let Some(list) = doc.get_mut("move").and_then(Node::as_array_of_tables_mut) else { return Ok(()) };
        let before = list.len();
        list.retain(|t| t.get("id").and_then(Node::as_str) != Some(id));
        if list.len() == before {
            return Ok(());
        }
        write_whole(&file, &doc.to_string())?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(())
    })
}

/// The latest line of each id: the latest `at` wins; at the same `at`, the
/// one read last (a device's later line, a later device's file).
pub fn latest(lines: &[Move]) -> BTreeMap<String, Move> {
    let mut out: BTreeMap<String, Move> = BTreeMap::new();
    for line in lines {
        match out.get(&line.id) {
            Some(there) if there.at > line.at => {}
            _ => {
                out.insert(line.id.clone(), line.clone());
            }
        }
    }
    out
}

/// The lines of `supply` among the latest, in the order they happened.
pub fn lines_of<'a>(latest: &'a BTreeMap<String, Move>, supply: &str) -> Vec<&'a Move> {
    let mut lines: Vec<&Move> = latest.values().filter(|m| m.supply == supply).collect();
    lines.sort_by(|a, b| (a.when(), a.at, &a.id).cmp(&(b.when(), b.at, &b.id)));
    lines
}

/// The stock of a supply from its lines in the order they happened
/// (`lines_of`): the latest count (none: 0), plus what was received after
/// it, less what was used after it, "after" by when each happened. What an
/// older Sioul reads; `stock_in` is a supply's stock here.
pub fn stock_of(lines: &[&Move]) -> Qty {
    let count = lines.iter().filter(|m| m.kind == Kind::Count).max_by_key(|m| (m.when(), m.at));
    let (base, from) = count.map_or((Qty::ZERO, None), |c| (c.quantity, Some(c.when())));
    let after = |m: &&&Move| from.is_none_or(|from| m.when() > from);
    let received: Qty = lines.iter().filter(after).filter(|m| m.kind == Kind::Received).map(|m| m.quantity).sum();
    let used: Qty = lines.iter().filter(after).filter(|m| m.kind == Kind::Used).map(|m| m.quantity).sum();
    base + received - used
}

/// The stock of `supply`, from its lines in the order they happened: what its
/// lots hold together (`lots`). Without a count of one lot alone
/// (`Move::holds`) that is `stock_of`; a medicine's, `stock_of_followed`.
pub fn stock_in(supply: &Supply, lines: &[&Move]) -> Qty {
    if lines.iter().any(|m| m.holds.is_some()) {
        lots(supply, lines, false).iter().map(|l| l.quantity).sum()
    } else if !supply.medicine.is_empty() {
        stock_of_followed(lines)
    } else {
        stock_of(lines)
    }
}

/// The stock of a medicine's supply (`Supply::medicine` said), from its
/// lines in the order they happened: as `stock_of`, but an arrival on a
/// stock reckoned below nothing forgives the doses the plan alone took out
/// past the last unit (never marked taken: they had nothing to take, and
/// are not owed by the next box); a dose marked taken past the last unit
/// or used by a task stays owed (`below_forgiven`). What its items' total is (`lots`), and
/// what `standing` says.
pub fn stock_of_followed(lines: &[&Move]) -> Qty {
    let count = lines.iter().rposition(|m| m.kind == Kind::Count);
    let (mut stock, from) = count.map_or((Qty::ZERO, None), |i| (lines[i].quantity, Some((i, lines[i].when()))));
    let mut forgiven = Qty::ZERO;
    for (at, line) in lines.iter().enumerate() {
        // After the latest count, by when each happened: what follows it in the same second is passed over, as in `stock_of`.
        if from.is_some_and(|(count, when)| at <= count || line.when() <= when) {
            continue;
        }
        match line.kind {
            Kind::Received => {
                stock = stock + below_forgiven(stock, forgiven) + line.quantity;
                forgiven = Qty::ZERO;
            }
            Kind::Used => {
                stock = stock - line.quantity;
                if by_plan_alone(line) {
                    forgiven = forgiven + below_nothing(stock, line.quantity);
                }
            }
            Kind::Count => {}
        }
    }
    stock
}

/// Whether a use was taken out by a medicine's plan alone: a dose that fell
/// due and was never marked taken. A dose marked taken is a fact, and so is
/// a use that is no dose's (a task's, a hand's).
fn by_plan_alone(line: &Move) -> bool {
    !line.dose.is_empty() && line.said != "taken"
}

/// How much of a use of `used` fell below nothing, the stock being `after` it.
fn below_nothing(after: Qty, used: Qty) -> Qty {
    let below = Qty::ZERO - after;
    if below <= Qty::ZERO {
        Qty::ZERO
    } else if below < used {
        below
    } else {
        used
    }
}

/// What an arrival forgives of a medicine's stock reckoned below nothing
/// (`stock`): the part the plan alone took out (`forgivable`: doses that
/// fell due with nothing left and were never marked taken, so nothing says
/// they were swallowed). A dose marked taken past the last unit came out of
/// a box not entered yet: it stays owed by the box that comes in.
fn below_forgiven(stock: Qty, forgivable: Qty) -> Qty {
    let owed = Qty::ZERO - stock;
    if owed <= Qty::ZERO {
        Qty::ZERO
    } else if forgivable < owed {
        forgivable
    } else {
        owed
    }
}

/// What the open tasks plan to use of each supply, of the person's stock
/// alone (`Stocks`).
pub fn planned(tasks: &[Task], stocks: &Stocks) -> BTreeMap<String, Qty> {
    let mut out: BTreeMap<String, Qty> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for task in tasks.iter().filter(|t| t.status.is_open() && seen.insert(t.uid.as_str())) {
        for used in task.supplies.iter().filter(|u| stocks.takes(task, u)) {
            let sum = out.entry(used.id.clone()).or_default();
            *sum = *sum + used.quantity;
        }
    }
    out
}

/// Where a supply stands: its stock, what open tasks plan, what is free.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Standing {
    pub stock: Qty,
    pub planned: Qty,
    pub free: Qty,
    /// What is free is at or under its `low_at`, and above nothing.
    pub low: bool,
    /// Nothing is free.
    pub none_left: bool,
}

/// Where `supply` stands, from the latest lines and the open tasks' plans.
pub fn standing(supply: &Supply, latest: &BTreeMap<String, Move>, planned: &BTreeMap<String, Qty>) -> Standing {
    let lines = lines_of(latest, &supply.id);
    let stock = stock_in(supply, &lines);
    let planned = planned.get(&supply.id).copied().unwrap_or_default();
    let free = stock - planned;
    let none_left = free <= Qty::ZERO;
    Standing { stock, planned, free, low: !none_left && supply.low_at.is_some_and(|low| free <= low), none_left }
}

// ---------------------------------------------------------------- items

/// One item of a product as it stands: what is known of it (`Item`, its
/// day in from its first line when unsaid) and how many it holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lot {
    pub item: Item,
    /// The day it is to be used by (`Supply::limit_of`); "" for none.
    pub limit: String,
    pub quantity: Qty,
    /// When it came in, Unix seconds: its first line's moment, or its day in.
    pub came: i64,
}

impl Lot {
    /// The order things are taken in: a box already started first (it holds
    /// less than its `full`: read only when `full` is said, so that a supply
    /// whose items say none is shared out as before), then the first to
    /// reach its limit, one with none last, then the oldest.
    pub fn order_key(&self) -> (bool, bool, String, i64, String) {
        self.order_on(&self.limit)
    }

    /// The same order, its limit being `limit`.
    fn order_on(&self, limit: &str) -> (bool, bool, String, i64, String) {
        (!self.started(), limit.is_empty(), limit.to_string(), self.came, self.item.id.clone())
    }

    /// A box that holds something, and less than it did when full.
    pub fn started(&self) -> bool {
        self.item.full.is_some_and(|full| self.quantity > Qty::ZERO && self.quantity < full)
    }
}

/// The items of `supply`, from its lines in the order they happened
/// (`lines_of`): each holds what came in as it, less what was taken from it.
/// A line about no item (an older Sioul's, a task's use) is shared out:
/// up to the moment the list moved to format 2 (`Supply::opening`), all of
/// it is the opening item's (`opening_id`), what the supply held before
/// items, but an arrival another line names as its lot (a device that moved
/// the list later than this line): that is its own; after it, something received is an item of its own, something
/// used is taken from the item that expires first, then the oldest (first
/// expired, first out), and a count puts the product's total right, what it
/// takes off taken the same way, what it adds given to the newest item. A
/// count about an item gives that item the difference; one that says what
/// that lot holds (`Move::holds`) sets that lot alone, the others as they
/// stand. An item left below zero (more used than came in) is made good from
/// the others, first expired first, so that none shows less than nothing
/// while another holds some. A lot expires at its limit (`Supply::limit_of`).
/// Each line is shared out by the limits known when it happened
/// (`Item::limit_was`): one changed since moves nothing. The
/// items' total is what an older Sioul works out (`stock_of`) as long as no
/// count of one lot was written without knowing another line (two devices
/// apart); what follows the latest count of the product in the same second is
/// passed over, as there. In the order they are taken, the empty ones left
/// out unless `empty`.
///
/// **A medicine's supply** (`Supply::medicine` said; the health list, which
/// no older Sioul receives) differs in two ways, since its doses are taken
/// out by the calendar: a use passes over a box past its date on the day of
/// the use while another box holds something; and an arrival on a stock
/// reckoned below nothing forgives what the plan alone took out past the
/// last unit, never a dose marked taken (`below_forgiven`). Its total is
/// then `stock_of_followed`'s, not `stock_of`'s, as long as no box was
/// counted alone (`Move::holds`: one taken back to a pharmacy).
pub fn lots(supply: &Supply, lines: &[&Move], empty: bool) -> Vec<Lot> {
    let mut lots: Vec<Lot> = Vec::new();
    let opening = opening_id(&supply.id);
    let known = |id: &str| supply.items.iter().find(|i| i.id == id).cloned();
    fn index(lots: &mut Vec<Lot>, id: &str, made: impl FnOnce() -> Lot) -> usize {
        match lots.iter().position(|l| l.item.id == id) {
            Some(i) => i,
            None => {
                lots.push(made());
                lots.len() - 1
            }
        }
    }
    let lot_of = |id: &str, when: i64| {
        let item = known(id).unwrap_or_else(|| Item { id: id.to_string(), ..Item::default() });
        Lot { limit: supply.limit_of(&item), item, quantity: Qty::ZERO, came: when }
    };
    // What is taken from no item said: first expired, first out; what is left over off the newest.
    // `after`: a day ("2027-01-31"), for a medicine's use: a box past its date that day is passed
    // over while another holds something (it is no longer taken from: thrown away, or left).
    // `when`: each lot by its limit as it was known then.
    fn take(lots: &mut [Lot], mut wanted: Qty, when: i64, after: Option<&str>) {
        let mut order: Vec<usize> = (0..lots.len()).collect();
        let past = |lot: &Lot| after.is_some_and(|day| !lot.item.expiry.is_empty() && lot.item.expiry.as_str() < day);
        order.sort_by_key(|i| (past(&lots[*i]), lots[*i].order_on(lots[*i].item.limit_was(when).unwrap_or(&lots[*i].limit))));
        for i in order {
            if wanted <= Qty::ZERO {
                return;
            }
            let there = lots[i].quantity;
            if there > Qty::ZERO {
                let taken = if there < wanted { there } else { wanted };
                lots[i].quantity = there - taken;
                wanted = wanted - taken;
            }
        }
        if wanted > Qty::ZERO
            && let Some(newest) = lots.iter_mut().max_by_key(|l| (l.came, l.item.id.clone()))
        {
            newest.quantity = newest.quantity - wanted;
        }
    }
    // An item below zero made good from those that hold something.
    fn made_good(lots: &mut [Lot], when: i64) {
        let owed: Qty = lots.iter().filter(|l| l.quantity < Qty::ZERO).map(|l| Qty::ZERO - l.quantity).sum();
        if owed == Qty::ZERO || !lots.iter().any(|l| l.quantity > Qty::ZERO) {
            return;
        }
        for lot in lots.iter_mut().filter(|l| l.quantity < Qty::ZERO) {
            lot.quantity = Qty::ZERO;
        }
        take(lots, owed, when, None);
    }
    // A medicine's supply (`Supply::medicine`): its doses are taken out by the calendar, not by a hand.
    let followed = !supply.medicine.is_empty();
    let day_zone = crate::zone::current();
    let day_of = |when: i64| jiff::Timestamp::from_second(when).ok().map(|t| t.to_zoned(day_zone.clone()).date().to_string());
    // The latest count of the product, as `stock_of` finds it: the last in this order. One of a lot alone sets that lot and passes nothing over.
    let latest = lines.iter().rposition(|m| m.kind == Kind::Count && m.holds.is_none()).map(|i| (i, lines[i].when()));
    // What the plan alone took out below nothing since the stock last held something (`below_forgiven`).
    let mut forgiven = Qty::ZERO;
    // The opening item's day in: its latest count's, else its first line's.
    let mut opening_came: Option<i64> = None;
    // Arrivals another line names as a lot: each was one when that line was written.
    let named: std::collections::BTreeSet<&str> = if followed { Default::default() } else { lines.iter().filter(|m| !m.item.is_empty()).map(|m| m.item.as_str()).collect() };
    for (at, line) in lines.iter().enumerate() {
        let when = line.when();
        if latest.is_some_and(|(count, same)| at > count && when == same) {
            continue;
        }
        let before_opening = supply.opening.is_some_and(|upto| when <= upto) && !(line.kind == Kind::Received && named.contains(line.id.as_str()));
        if before_opening && line.item.is_empty() && (opening_came.is_none() || line.kind == Kind::Count) {
            opening_came = Some(when);
        }
        match line.kind {
            Kind::Received => {
                // A medicine's stock reckoned below nothing (doses went on past the last unit): the doses
                // that had nothing to take and were never marked taken are not owed by the new box.
                if followed {
                    let mut forgive = below_forgiven(lots.iter().map(|l| l.quantity).sum::<Qty>(), forgiven);
                    for lot in lots.iter_mut().filter(|l| l.quantity < Qty::ZERO) {
                        let owed = Qty::ZERO - lot.quantity;
                        let given = if forgive < owed { forgive } else { owed };
                        lot.quantity = lot.quantity + given;
                        forgive = forgive - given;
                    }
                    forgiven = Qty::ZERO;
                }
                let id = if !line.item.is_empty() {
                    line.item.clone()
                } else if before_opening {
                    opening.clone()
                } else {
                    line.id.clone()
                };
                let i = index(&mut lots, &id, || lot_of(&id, when));
                lots[i].quantity = lots[i].quantity + line.quantity;
            }
            Kind::Used if followed => {
                // Taken as below, then: how much of it fell below nothing by the plan alone.
                match lots.iter().position(|l| !line.item.is_empty() && l.item.id == line.item) {
                    Some(i) => lots[i].quantity = lots[i].quantity - line.quantity,
                    None if lots.is_empty() => {
                        let id = if before_opening { opening.clone() } else { line.id.clone() };
                        let i = index(&mut lots, &id, || lot_of(&id, when));
                        lots[i].quantity = lots[i].quantity - line.quantity;
                    }
                    None => take(&mut lots, line.quantity, when, day_of(when).as_deref()),
                }
                if by_plan_alone(line) {
                    forgiven = forgiven + below_nothing(lots.iter().map(|l| l.quantity).sum::<Qty>(), line.quantity);
                }
            }
            Kind::Used => match lots.iter().position(|l| !line.item.is_empty() && l.item.id == line.item) {
                Some(i) => lots[i].quantity = lots[i].quantity - line.quantity,
                None if lots.is_empty() => {
                    let id = if before_opening { opening.clone() } else { line.id.clone() };
                    let i = index(&mut lots, &id, || lot_of(&id, when));
                    lots[i].quantity = lots[i].quantity - line.quantity;
                }
                None => take(&mut lots, line.quantity, when, None),
            },
            // One box of a medicine alone, taken back to a pharmacy (`medicine_returns`): it holds so
            // many, and what its doses owe stays as it was.
            Kind::Count if followed && line.returned() => {
                let i = index(&mut lots, &line.item, || lot_of(&line.item, when));
                lots[i].quantity = line.holds.unwrap_or_default();
            }
            Kind::Count => {
                forgiven = Qty::ZERO;
                let total: Qty = lots.iter().map(|l| l.quantity).sum();
                let difference = line.quantity - total;
                if let Some(holds) = line.holds {
                    // That lot holds so many, a fact: what is owed below nothing is not taken out of it.
                    for lot in lots.iter_mut().filter(|l| l.quantity < Qty::ZERO) {
                        lot.quantity = Qty::ZERO;
                    }
                    let i = index(&mut lots, &line.item, || lot_of(&line.item, when));
                    lots[i].quantity = holds;
                } else if !line.item.is_empty() {
                    let i = index(&mut lots, &line.item, || lot_of(&line.item, when));
                    lots[i].quantity = lots[i].quantity + difference;
                } else if difference < Qty::ZERO {
                    take(&mut lots, Qty::ZERO - difference, when, None);
                } else if difference > Qty::ZERO {
                    let id = if before_opening { opening.clone() } else { lots.iter().max_by_key(|l| (l.came, l.item.id.clone())).map(|l| l.item.id.clone()).unwrap_or_else(|| line.id.clone()) };
                    let i = index(&mut lots, &id, || lot_of(&id, when));
                    lots[i].quantity = lots[i].quantity + difference;
                }
            }
        }
        made_good(&mut lots, when);
    }
    if let (Some(came), Some(lot)) = (opening_came, lots.iter_mut().find(|l| l.item.id == opening)) {
        lot.came = came;
    }
    // Items known with nothing said of them yet (made by hand, a code read before its line came).
    for item in &supply.items {
        if !lots.iter().any(|l| l.item.id == item.id) {
            lots.push(lot_of(&item.id, i64::MAX));
        }
    }
    let zone = crate::zone::current();
    for lot in &mut lots {
        if let Ok(day) = lot.item.came_in.parse::<jiff::civil::Date>()
            && let Ok(at) = day.to_zoned(zone.clone())
        {
            lot.came = at.timestamp().as_second();
        }
        if lot.item.came_in.is_empty() && lot.came != i64::MAX {
            lot.item.came_in = jiff::Timestamp::from_second(lot.came).map(|t| t.to_zoned(zone.clone()).date().to_string()).unwrap_or_default();
        }
    }
    lots.retain(|l| empty || l.quantity != Qty::ZERO);
    lots.sort_by_key(Lot::order_key);
    lots
}

/// The nearest limit among the items that hold something (`Supply::limit_of`): "2027-01-31".
pub fn nearest_limit(lots: &[Lot]) -> Option<String> {
    lots.iter().filter(|l| l.quantity > Qty::ZERO && !l.limit.is_empty()).map(|l| l.limit.clone()).min()
}

/// What an item's form changed, each field when it changed; an empty text takes its key out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemChange {
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub came_in: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expiry: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_mail: Option<String>,
    /// A medicine's box: its serial, as its code says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    /// How many units it held when full, as typed: "30"; "" for not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full: Option<String>,
    /// The day it was opened; "" for not opened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    /// How many months it keeps once opened, as typed (`months_typed`); "" for its supply's usual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keeps_months: Option<String>,
}

impl ItemChange {
    fn is_empty(&self) -> bool {
        [&self.came_in, &self.expiry, &self.batch, &self.order, &self.order_mail, &self.serial, &self.full, &self.opened, &self.keeps_months].iter().all(|v| v.as_deref().is_none_or(|t| t.trim().is_empty()))
    }
}

/// What is known of the item `item` of the supply `supply` changed key by
/// key (its `[[supply.item]]` made when there is none yet), every other key
/// kept, under the list's lock. None of it changes how many any lot holds, `full` aside: what it
/// held when full is a medicine's box's alone, and the agents' tool refuses it for any other.
pub fn change_item(root: &Path, supply: &str, item: &str, change: &ItemChange) -> Result<(), Refused> {
    change_item_at(root, supply, item, change, now_second())
}

/// Whether the supplies of `root` are the plain list's: the health list (`healthsupplies`) keeps
/// its own ways, its boxes emptied by the doses.
fn is_plain(root: &Path) -> bool {
    !root.ends_with(crate::healthsupplies::FOLDER)
}

/// The limits each lot had, as they are to be kept once its supply `was` is as `will` from `now`
/// on, for each lot whose limit it changes, by its id: what was shared out so far stays shared
/// out by the limit it had (`lots`), also a use another device wrote before this one knew it. One
/// under which nothing was shared out between lots is left out, so that a date typed twice, or
/// taken back, leaves no mark.
fn limits_kept(root: &Path, was: &Supply, will: &Supply, now: i64) -> Vec<(String, Vec<ExpiryWas>)> {
    let mut changed = will.items.iter().filter_map(|item| {
        let known = was.items.iter().find(|i| i.id == item.id).cloned().unwrap_or_default();
        let (before, after) = (was.limit_of(&known), will.limit_of(item));
        (before != after).then_some((item.id.clone(), known.expiry_was, before, after))
    }).peekable();
    if changed.peek().is_none() {
        return Vec::new();
    }
    let moves = read_moves(root, "");
    let latest = latest(&moves.lines);
    let lines = lines_of(&latest, &was.id);
    let there: Vec<Lot> = lots(was, &lines, true).into_iter().filter(|l| l.came != i64::MAX).collect();
    let upto = lines.last().map_or(now, |last| last.when().max(now));
    changed
        // One no line is about yet: nothing was ever taken from it.
        .filter(|(id, were, _, _)| !were.is_empty() || there.iter().any(|l| l.item.id == *id))
        .map(|(id, mut were, before, after)| {
            let shared = match were.last().map(|one| one.upto) {
                Some(from) => upto > from && there.len() > 1 && lines.iter().any(|l| l.kind != Kind::Received && l.when() > from),
                None => true,
            };
            if shared {
                were.push(ExpiryWas { upto, expiry: before });
            }
            // The last one is this limit again: one span.
            while were.last().is_some_and(|one| one.expiry == after) {
                were.pop();
            }
            (id, were)
        })
        .collect()
}

/// A lot's limits kept (`limits_kept`) written in its table; none, the key taken out.
fn put_limits(table: &mut toml_edit::Table, were: Vec<ExpiryWas>) {
    if were.is_empty() {
        table.remove("expiry_was");
        return;
    }
    let mut kept = toml_edit::Array::new();
    for was in were {
        let mut one = toml_edit::InlineTable::new();
        one.insert("upto", was.upto.into());
        one.insert("expiry", was.expiry.into());
        kept.push(one);
    }
    put(table, "expiry_was", toml_edit::value(kept));
}

/// `change_item` at `now`, Unix seconds.
fn change_item_at(root: &Path, supply: &str, item: &str, change: &ItemChange, now: i64) -> Result<(), Refused> {
    let file = file_in(root);
    for day in [&change.came_in, &change.expiry, &change.opened].into_iter().flatten() {
        if !day.trim().is_empty() && day_of(day).is_none() {
            return Err(Refused::new("supplies-day-unreadable", day.trim()));
        }
    }
    if item.trim().is_empty() {
        return Err(Refused::new("supplies-gone", supply));
    }
    let full = match change.full.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(typed) => Some(Some(Qty::parse(typed).filter(|q| *q > Qty::ZERO).ok_or_else(|| Refused::new("supplies-number-unreadable", typed))?)),
    };
    let months = match change.keeps_months.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(typed) => Some(Some(months_typed(typed).ok_or_else(|| Refused::new("supplies-months-unreadable", typed))?)),
    };
    edit_list(&file, |doc| {
        let were = if is_plain(root) && (change.expiry.is_some() || change.opened.is_some() || months.is_some()) {
            let read = List::of_text(&doc.to_string()).map_err(|e| Refused::new("supplies-unreadable", e))?;
            read.get(supply).filter(|s| s.medicine.is_empty()).map(|was| {
                let mut will = was.clone();
                if !will.items.iter().any(|i| i.id == item) {
                    will.items.push(Item { id: item.to_string(), ..Item::default() });
                }
                if let Some(one) = will.items.iter_mut().find(|i| i.id == item) {
                    let said = |given: &Option<String>, was: &str| given.as_deref().map_or(was, str::trim).to_string();
                    (one.expiry, one.opened) = (said(&change.expiry, &one.expiry), said(&change.opened, &one.opened));
                    one.keeps_months = months.unwrap_or(one.keeps_months);
                }
                limits_kept(root, was, &will, now)
            })
        } else {
            None
        };
        let table = supply_table(doc, supply)?;
        if !table.contains_key("item") {
            table.insert("item", Node::ArrayOfTables(ArrayOfTables::new()));
        }
        let items = table.get_mut("item").and_then(Node::as_array_of_tables_mut).ok_or_else(|| Refused::new("supplies-unreadable", supply))?;
        if !items.iter().any(|t| t.get("id").and_then(Node::as_str) == Some(item)) {
            let mut t = toml_edit::Table::new();
            t.insert("id", toml_edit::value(item));
            items.push(t);
        }
        let t = items.iter_mut().find(|t| t.get("id").and_then(Node::as_str) == Some(item)).ok_or_else(|| Refused::new("supplies-gone", item))?;
        for (key, value) in [("in", &change.came_in), ("expiry", &change.expiry), ("batch", &change.batch), ("order", &change.order), ("order_mail", &change.order_mail), ("serial", &change.serial), ("opened", &change.opened)] {
            let Some(value) = value else { continue };
            if value.trim().is_empty() {
                t.remove(key);
            } else {
                put(t, key, toml_edit::value(value.trim()));
            }
        }
        for (_, were) in were.into_iter().flatten().filter(|(id, _)| id == item) {
            put_limits(t, were);
        }
        match months {
            Some(Some(months)) => put(t, "keeps_months", toml_edit::value(i64::from(months))),
            Some(None) => {
                t.remove("keeps_months");
            }
            None => {}
        }
        match full {
            Some(Some(full)) => put(t, "full", Node::Value(full.toml())),
            Some(None) => {
                t.remove("full");
            }
            None => {}
        }
        Ok(())
    })
}

/// A new item of `supply` come in: `quantity` received as it (its line's
/// item, a new id), and what is known of it written when anything is.
/// Returns its id. When its line cannot be written, what was known of it is
/// taken out again: an item with no line would count nothing, and its serial
/// would refuse the same box the next time.
pub fn add_item(root: &Path, device: &str, supply: &str, item: &ItemChange, quantity: Qty, now: i64) -> Result<String, Refused> {
    add_item_as(root, device, supply, &crate::ids::new(), item, quantity, now)
}

/// `add_item` under the id `id`, made before (`boxes`): nothing of it is written yet.
pub(crate) fn add_item_as(root: &Path, device: &str, supply: &str, id: &str, item: &ItemChange, quantity: Qty, now: i64) -> Result<String, Refused> {
    let id = id.to_string();
    if !item.is_empty() {
        change_item_at(root, supply, &id, item, now)?;
    }
    let line = Move { item: id.clone(), ..by_hand(supply, Kind::Received, quantity, arrival_moment(root, device, supply, now)) };
    if let Err(why) = record(root, device, &[line], &[]) {
        if !item.is_empty()
            && let Err(kept) = drop_item(root, supply, &id)
        {
            eprintln!("sioul: a box whose movement was not written stays in the list: {}", kept.word);
        }
        return Err(Refused::new("supplies-unreadable", why));
    }
    Ok(id)
}

/// The item `id` of `supply` taken out of the list, the rest as it was; not there: nothing done.
pub(crate) fn drop_item(root: &Path, supply: &str, id: &str) -> Result<(), Refused> {
    edit_list(&file_in(root), |doc| {
        let table = supply_table(doc, supply)?;
        let Some(items) = table.get_mut("item").and_then(Node::as_array_of_tables_mut) else { return Ok(()) };
        items.retain(|t| t.get("id").and_then(Node::as_str) != Some(id));
        if items.is_empty() {
            table.remove("item");
        }
        Ok(())
    })
}

/// A lot counted again: there are `quantity` in it now, the others as they are (`lot_count`).
pub fn count_item(root: &Path, device: &str, supply: &Supply, item: &str, quantity: Qty, now: i64) -> Result<(), String> {
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    record(root, device, &[lot_count(root, supply, &lines_of(&latest, &supply.id), item, quantity, now)], &[])
}

/// The product counted, all its lots together: there are `quantity` now (`whole_count`).
pub fn count_whole(root: &Path, device: &str, supply: &str, quantity: Qty, now: i64) -> Result<(), String> {
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    if !is_plain(root) {
        let at = box_moment(&lines_of(&latest, supply), now);
        return record(root, device, &[by_hand(supply, Kind::Count, quantity, at)], &[]);
    }
    let list = List::load(root)?;
    let line = match list.get(supply) {
        Some(supply) => whole_count(root, supply, &lines_of(&latest, &supply.id), quantity, now),
        None => by_hand(supply, Kind::Count, quantity, now),
    };
    record(root, device, &[line], &[])
}

/// So many more came in, nothing said of their lot: an item of its own (`lots`).
pub fn receive(root: &Path, device: &str, supply: &str, quantity: Qty, now: i64) -> Result<(), String> {
    record(root, device, &[by_hand(supply, Kind::Received, quantity, arrival_moment(root, device, supply, now))], &[])
}

/// The line of a count of lot `item` alone: `holds` is that lot's own number, and `quantity` the
/// product's, the others as they stand: an older Sioul reads the product's new total. The same for
/// a box of the health list: another device may have emptied another box meanwhile.
fn lot_count(root: &Path, supply: &Supply, lines: &[&Move], item: &str, quantity: Qty, now: i64) -> Move {
    let others: Qty = lots(supply, lines, true).into_iter().filter(|l| l.item.id != item && l.quantity > Qty::ZERO).map(|l| l.quantity).sum();
    let at = if !is_plain(root) || !supply.medicine.is_empty() { box_moment(lines, now) } else { count_moment(lines, now) };
    Move { item: item.to_string(), holds: Some(quantity), ..by_hand(&supply.id, Kind::Count, others + quantity, at) }
}

/// The line of a count of the whole product. What it changes is given to a lot that is there: the
/// one lot that holds something, or with several the newest of them when there are more than
/// known; with none left, a new one nothing is said of, so that no used up lot comes back with
/// its number and its date. Fewer than known, with several lots: shared out (`lots`). The health
/// list: a plain count.
fn whole_count(root: &Path, supply: &Supply, lines: &[&Move], quantity: Qty, now: i64) -> Move {
    if !is_plain(root) || !supply.medicine.is_empty() {
        return by_hand(&supply.id, Kind::Count, quantity, box_moment(lines, now));
    }
    let held = lots_held(supply, lines);
    let item = match held.as_slice() {
        [] if lines.is_empty() || quantity.is_zero() => String::new(),
        [] => crate::ids::new(),
        [one] => one.item.id.clone(),
        several if quantity > several.iter().map(|l| l.quantity).sum() => several.iter().max_by_key(|l| (l.came, l.item.id.clone())).map(|l| l.item.id.clone()).unwrap_or_default(),
        _ => String::new(),
    };
    Move { item, ..by_hand(&supply.id, Kind::Count, quantity, count_moment(lines, now)) }
}

// ---------------------------------------------------------------- a row of the inventory about a lot

/// What a row of the inventory says of a lot (`[[supply.item]]`), on its product's own line or on
/// the lot's line under it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LotRow {
    /// The lot's id, as `lots` gives it; "" where the supply showed none.
    pub item: String,
    /// The lot's own line: the count typed there is that lot's (`count_item`). On the product's
    /// line it is the whole product's, laid on its lots as any count of it (`lots`).
    pub own_line: bool,
    /// The supply held nothing as its words were typed: they begin a lot, and are refused when one
    /// came in since, whose number and date they would replace.
    pub begins: bool,
    /// What was typed of it, each date as typed (`expiry_typed`, `day_typed`).
    pub change: ItemChange,
    /// The count typed, when one was.
    pub count: Option<Qty>,
}

/// What a lot's row wrote (`write_lot_row`), for its Undo (`take_lot_row_back`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LotDone {
    /// The lot it wrote of; "" when it only counted the product.
    pub item: String,
    /// The list knew nothing of that lot before.
    pub made: bool,
    /// The fields it wrote, as they were and as it left them.
    pub before: ItemChange,
    pub after: ItemChange,
    /// Its count's line, by its id; "" when none was typed.
    pub count_line: String,
}

/// The lots of a supply that hold something, in the order they are taken: the inventory's lines.
pub fn lots_held(supply: &Supply, lines: &[&Move]) -> Vec<Lot> {
    lots(supply, lines, false).into_iter().filter(|l| l.quantity > Qty::ZERO).collect()
}

/// The dates and the months of a lot's row as the list keeps them; refused, before anything is written, when one
/// does not read.
pub fn lot_change_read(change: &ItemChange) -> Result<ItemChange, Refused> {
    let read = |typed: &Option<String>, as_day: fn(&str) -> Option<String>, word: &'static str| match typed.as_deref().map(str::trim) {
        None => Ok(None),
        Some("") => Ok(Some(String::new())),
        Some(typed) => as_day(typed).map(Some).ok_or_else(|| Refused::new(word, typed)),
    };
    let months = |typed: &str| months_typed(typed).map(|n| n.to_string());
    Ok(ItemChange {
        expiry: read(&change.expiry, expiry_typed, "supplies-expiry-unreadable")?,
        came_in: read(&change.came_in, day_typed, "supplies-came-in-unreadable")?,
        opened: read(&change.opened, day_typed, "supplies-came-in-unreadable")?,
        keeps_months: read(&change.keeps_months, months, "supplies-months-unreadable")?,
        ..change.clone()
    })
}

/// Which lot a row of the inventory writes of: its id, and whether it begins one. None: nothing was
/// typed of a lot, the row only counts the product. On a product's line with no lot shown:
/// its one lot that holds something (a stock whose lot nothing was said of is one, `lots`), the
/// count left as it is, unless the words were to begin one (`LotRow::begins`); with nothing in stock, a lot begun by the count typed beside it, the used
/// up ones left as they were; with neither, refused: what is typed would belong to nothing.
pub fn lot_of_row(supply: &Supply, lines: &[&Move], row: &LotRow) -> Result<Option<(String, bool)>, Refused> {
    let item = row.item.trim();
    if !item.is_empty() {
        let there = lots(supply, lines, true).iter().any(|l| l.item.id == item);
        return if there { Ok(Some((item.to_string(), false))) } else { Err(Refused::new("supplies-lot-gone", supply.name_shown())) };
    }
    if row.change.is_empty() {
        return Ok(None);
    }
    match lots_held(supply, lines).as_slice() {
        [_, ..] if row.begins => Err(Refused::new("supplies-lot-came", supply.name_shown())),
        [one] => Ok(Some((one.item.id.clone(), false))),
        [] if row.count.is_some_and(|q| q > Qty::ZERO) => Ok(Some((crate::ids::new(), true))),
        [] => Err(Refused::new("supplies-lot-needs-count", supply.name_shown())),
        _ => Err(Refused::new("supplies-lot-which", supply.name_shown())),
    }
}

/// A moment for a count of a supply said at `now`: after its latest line when that one was said in
/// the same second, or a little before it by another clock. Two counts of one second would have no
/// order, and the first could win.
fn count_moment(lines: &[&Move], now: i64) -> i64 {
    lines.iter().map(|l| l.when()).max().filter(|last| (now..now + 60).contains(last)).map_or(now, |last| last + 1)
}

/// The same for a medicine: after what came in or was counted. A dose said a little ahead of this
/// clock stays after the count.
fn box_moment(lines: &[&Move], now: i64) -> i64 {
    let said: Vec<&Move> = lines.iter().copied().filter(|l| l.kind != Kind::Used).collect();
    count_moment(&said, now)
}

/// A moment for what comes in at `now`: after a count said in the same second, or a little before
/// it by another clock (`count_moment`), which would otherwise hold it already.
fn arrival_moment(root: &Path, device: &str, supply: &str, now: i64) -> i64 {
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    let counts: Vec<&Move> = lines_of(&latest, supply).into_iter().filter(|l| l.kind == Kind::Count).collect();
    count_moment(&counts, now)
}

/// A row of the inventory written for `supply`: what was typed of a lot, key by key
/// (`change_item`), then the count, one line: the lot's alone on its own line (`lot_count`), the
/// product's on the product's (`whole_count`). Everything is read and the lot found before
/// anything is written. A lot the row begins is counted as it: its number of the supply is the
/// count typed, on every Sioul. A count that cannot be written: what was written of
/// the lot goes back. What it did, for its Undo.
pub fn write_lot_row(root: &Path, device: &str, supply: &str, row: &LotRow, now: i64) -> Result<LotDone, Refused> {
    let list = List::load(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
    let supply = list.get(supply).ok_or_else(|| Refused::new("supplies-gone", supply))?;
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    let lines = lines_of(&latest, &supply.id);
    let row = LotRow { change: lot_change_read(&row.change)?, ..row.clone() };
    let lot = lot_of_row(supply, &lines, &row)?;
    let mut done = LotDone::default();
    if let Some((item, _)) = &lot
        && row.change != ItemChange::default()
    {
        let known = supply.items.iter().find(|i| i.id == *item);
        let was = known.cloned().unwrap_or_default();
        let before = |asked: &Option<String>, was: &str| asked.as_ref().map(|_| was.to_string());
        done = LotDone {
            item: item.clone(),
            made: known.is_none(),
            before: ItemChange {
                came_in: before(&row.change.came_in, &was.came_in),
                expiry: before(&row.change.expiry, &was.expiry),
                batch: before(&row.change.batch, &was.batch),
                order: before(&row.change.order, &was.order),
                opened: before(&row.change.opened, &was.opened),
                keeps_months: before(&row.change.keeps_months, &months_text(was.keeps_months)),
                ..ItemChange::default()
            },
            after: trimmed(&row.change),
            count_line: String::new(),
        };
        change_item_at(root, &supply.id, item, &row.change, now)?;
    }
    if let Some(quantity) = row.count {
        let line = match &lot {
            Some((item, false)) if row.own_line => lot_count(root, supply, &lines, item, quantity, now),
            // The lot this row begins: nothing else holds anything.
            Some((item, true)) => Move { item: item.clone(), ..whole_count(root, supply, &lines, quantity, now) },
            _ => whole_count(root, supply, &lines, quantity, now),
        };
        if let Err(why) = record(root, device, std::slice::from_ref(&line), &[]) {
            if let Err(kept) = take_lot_row_back_at(root, device, &supply.id, &done, now) {
                eprintln!("sioul: a lot whose count was not written keeps what was typed: {}", kept.word);
            }
            return Err(Refused::new("supplies-moves-unreadable", why));
        }
        done.count_line = line.id;
    }
    Ok(done)
}

/// What a row typed of a lot, as the list holds it once written.
fn trimmed(change: &ItemChange) -> ItemChange {
    let t = |v: &Option<String>| v.as_deref().map(|v| v.trim().to_string());
    ItemChange { came_in: t(&change.came_in), expiry: t(&change.expiry), batch: t(&change.batch), order: t(&change.order), opened: t(&change.opened), keeps_months: t(&change.keeps_months), ..ItemChange::default() }
}

/// A number of months as `ItemChange` says it; "" for none.
fn months_text(months: Option<u32>) -> String {
    months.map(|n| n.to_string()).unwrap_or_default()
}

/// A count's line taken out of this device's own file (`unrecord`), and the counts of one lot this
/// device wrote after it said again with the product's total as it is without it: each lot keeps
/// the number counted in it (`Move::holds`), and an older Sioul, which reads the totals alone,
/// reads the same stock. Each of them is written again under its own id and moment.
pub fn take_count_back(root: &Path, device: &str, supply: &str, id: &str) -> Result<(), String> {
    unrecord(root, device, id)?;
    let list = List::load(root)?;
    let Some(supply) = list.get(supply) else { return Ok(()) };
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    let lines = lines_of(&latest, &supply.id);
    let own = device_file(device);
    let again: Vec<Move> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.holds.is_some() && device_file(&line.device) == own)
        .filter_map(|(i, line)| {
            let total = stock_in(supply, &lines[..=i]);
            (total != line.quantity).then(|| Move { quantity: total, ..(*line).clone() })
        })
        .collect();
    record(root, device, &again, &[])
}

/// What a lot's row did, taken back: its count's line out of this device's file, then each field
/// that still holds what it wrote as it was before, one changed again since left as it is; a lot
/// it began, out of the list once nothing is known of it. Whether all of it went back.
pub fn take_lot_row_back(root: &Path, device: &str, supply: &str, done: &LotDone) -> Result<bool, Refused> {
    take_lot_row_back_at(root, device, supply, done, now_second())
}

/// `take_lot_row_back` at `now`, Unix seconds.
fn take_lot_row_back_at(root: &Path, device: &str, supply: &str, done: &LotDone, now: i64) -> Result<bool, Refused> {
    if !done.count_line.is_empty() {
        take_count_back(root, device, supply, &done.count_line).map_err(|e| Refused::new("supplies-moves-unreadable", e))?;
    }
    if done.item.is_empty() {
        return Ok(true);
    }
    let list = List::load(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
    let now_is = list.get(supply).ok_or_else(|| Refused::new("supplies-gone", supply))?.items.iter().find(|i| i.id == done.item).cloned().unwrap_or_default();
    let mut whole = true;
    let mut back = |before: &Option<String>, after: &Option<String>, now_is: &str| {
        let same = after.as_deref().is_none_or(|after| after == now_is);
        whole &= same;
        before.clone().filter(|_| same)
    };
    let change = ItemChange {
        came_in: back(&done.before.came_in, &done.after.came_in, &now_is.came_in),
        expiry: back(&done.before.expiry, &done.after.expiry, &now_is.expiry),
        batch: back(&done.before.batch, &done.after.batch, &now_is.batch),
        order: back(&done.before.order, &done.after.order, &now_is.order),
        opened: back(&done.before.opened, &done.after.opened, &now_is.opened),
        keeps_months: back(&done.before.keeps_months, &done.after.keeps_months, &months_text(now_is.keeps_months)),
        ..ItemChange::default()
    };
    if now_is.id.is_empty() {
        return Ok(whole);
    }
    change_item_at(root, supply, &done.item, &change, now)?;
    if done.made {
        drop_known_nothing(root, supply, &done.item)?;
    }
    Ok(whole)
}

/// The item `id` of `supply` taken out of the list when nothing but its id is written of it; any
/// other key, one of a newer Sioul's too, keeps it.
fn drop_known_nothing(root: &Path, supply: &str, id: &str) -> Result<(), Refused> {
    edit_list(&file_in(root), |doc| {
        let table = supply_table(doc, supply)?;
        let Some(items) = table.get_mut("item").and_then(Node::as_array_of_tables_mut) else { return Ok(()) };
        items.retain(|t| t.get("id").and_then(Node::as_str) != Some(id) || t.len() > 1);
        if items.is_empty() {
            table.remove("item");
        }
        Ok(())
    })
}

/// The list's format: 2 since items (`Item`, 5 December 2026). A list
/// without `version` is 1: each supply one record with its count.
pub const VERSION: i64 = 2;

/// The list moved to format 2, once (`VERSION`): each supply that has any
/// line gets the moment of the move in the list's `[opening]` table, by its
/// id; what came in before it with no item said is its opening item's
/// (`lots`, `opening_id`), its day in the day of its latest count then, else
/// of its first line. Nothing is written into a supply's own table: the
/// sharing carries each `[[supply]]` whole, and a device moving its list
/// before it has read another's changes would otherwise replace them; the
/// moments are entries of their own, and two devices moving the same list
/// end with the later's on both. Keys are added at the top, none changed or
/// taken out: an older Sioul reads the list as before. Returns whether it wrote.
pub fn migrate(root: &Path, device: &str, now: i64) -> Result<bool, Refused> {
    let file = file_in(root);
    let Ok(Some(text)) = crate::files::read_list(&file) else { return Ok(false) };
    let version = toml::from_str::<toml::Table>(&text).ok().and_then(|t| t.get("version").and_then(toml::Value::as_integer)).unwrap_or(1);
    if version >= VERSION {
        return Ok(false);
    }
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    edit_list(&file, |doc| {
        let read = List::of_text(&doc.to_string()).map_err(|e| Refused::new("supplies-unreadable", e))?;
        let moved: Vec<&str> = read.supplies.iter().filter(|s| s.opening.is_none() && !lines_of(&latest, &s.id).is_empty()).map(|s| s.id.as_str()).collect();
        doc.insert("version", toml_edit::value(VERSION));
        if !moved.is_empty() {
            if !doc.contains_key(OPENING) {
                doc.insert(OPENING, Node::Table(toml_edit::Table::new()));
            }
            let table = doc.get_mut(OPENING).and_then(Node::as_table_mut).ok_or_else(|| Refused::new("supplies-unreadable", format!("{}: `{OPENING}`", file.display())))?;
            for id in moved {
                table.insert(id, toml_edit::value(now));
            }
        }
        Ok(())
    })?;
    Ok(true)
}

/// The opening item's id of a supply (`migrate`): the same on every device.
pub fn opening_id(supply: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("opening\n{supply}"))
}

/// The list's file changed by `edit` under its lock, never over a file that
/// does not read, and only when what it then says reads back as a list.
fn edit_list(file: &Path, edit: impl FnOnce(&mut DocumentMut) -> Result<(), Refused>) -> Result<(), Refused> {
    crate::filelock::with_lock(file, || {
        let text = match crate::files::read_list(file) {
            Ok(Some(text)) => text,
            Ok(None) => String::new(),
            Err(e) => return Err(Refused::new("supplies-unreadable", format!("{}: {e}", file.display()))),
        };
        let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| Refused::new("supplies-unreadable", format!("{}: {e}", file.display())))?;
        List::of_text(&text).map_err(|e| Refused::new("supplies-unreadable", format!("{}: {e}", file.display())))?;
        edit(&mut doc)?;
        let written = doc.to_string();
        if written == text {
            return Ok(());
        }
        List::of_text(&written).map_err(|e| Refused::new("supplies-unreadable", e))?;
        write_whole(file, &written).map_err(|e| Refused::new("supplies-unreadable", e))?;
        crate::changes::said(crate::changes::Kind::Supplies);
        Ok(())
    })
}

/// The table of the supply `id` in the list's document.
fn supply_table<'a>(doc: &'a mut DocumentMut, id: &str) -> Result<&'a mut toml_edit::Table, Refused> {
    doc.get_mut(TABLE).and_then(Node::as_array_of_tables_mut).and_then(|list| list.iter_mut().find(|t| t.get("id").and_then(Node::as_str) == Some(id))).ok_or_else(|| Refused::new("supplies-gone", id))
}

// ---------------------------------------------------------------- ids

/// A use's id: the task, the supply and the task's completion stamp, the
/// same on every device that reads the task finished.
pub fn used_id(task: &str, supply: &str, stamp: i64) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("used\n{task}\n{supply}\n{stamp}"))
}

/// What a task to resupply brought: the same, "received".
pub fn received_id(task: &str, supply: &str, stamp: i64) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("received\n{task}\n{supply}\n{stamp}"))
}

/// The UID of the task to resupply `supply` after the line `line` (its
/// latest count or received): the same on every device.
pub fn resupply_uid(supply: &str, line: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("resupply\n{supply}\n{line}"))
}

/// A movement said now by hand: a count, or something received; its id by chance.
pub fn by_hand(supply: &str, kind: Kind, quantity: Qty, now: i64) -> Move {
    Move { id: crate::ids::new(), at: now, on: None, supply: supply.to_string(), kind, quantity, task: String::new(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() }
}

// ---------------------------------------------------------------- tasks

/// What a finished task used: its `USED` lines when Sioul wrote them, else
/// what it planned (finished in another program).
pub fn used_by(task: &Task) -> &[Use] {
    if task.used_said { &task.supplies_used } else { &task.supplies }
}

/// A task's text with its `USED` lines said anew: `uses`, every supply it
/// planned or used before and not among them at 0 (used nothing of it), so
/// that a finished task that used nothing never reads as what it planned.
/// A line new to the task takes `owner` (`Stocks::owner_for` of its list:
/// the person's address in a list someone shares with them, review-2 S6).
pub fn with_used(text: &str, uses: &[Use], owner: &str, now: &jiff::Zoned) -> Result<String, String> {
    let task = crate::tasks::task_of_text(text, &crate::zone::current()).ok_or("no task")?;
    // Each line keeps the owner its task says for it (`owned`): what it used is of the same stock.
    // What it used when said (its owners read from what it planned when an older Sioul left them out), else what it planned.
    let said: &[Use] = if task.used_said { &task.supplies_used } else { &task.supplies };
    // Owners first, then merged: two lines of one supply without owners stay two until each has its own (S10).
    let given: Vec<Use> = uses.iter().filter(|u| is_id(&u.id)).cloned().collect();
    let mut lines: Vec<Use> = merged(list_owners(owned(&given, said, owner)));
    for before in task.supplies.iter().chain(task.supplies_used.iter()) {
        if !lines.iter().any(|u| u.id == before.id && u.by == before.by) {
            lines.push(Use { id: before.id.clone(), quantity: Qty::ZERO, by: before.by.clone() });
        }
    }
    let added: Vec<String> = lines.iter().map(|u| use_line(USED, u)).collect();
    let drop = |line: &str| crate::lines::name(line) == USED;
    let wanted: Vec<String> = crate::lines::unfold(text).into_iter().filter(|l| drop(l.as_str())).collect();
    if wanted == added {
        return Ok(text.to_string());
    }
    crate::tasks::replace_lines(text, drop, added, now)
}

/// Every device's file made to say what the finished tasks say, this
/// device writing only in its own (docs/supplies.md, "Applying"): for each
/// task done (not one that comes back: its turns are written when done,
/// `turn_done`), a use line per supply it used, its id from the task, the
/// supply and the completion stamp; for a task to resupply done, what it
/// brought (`bought_by`) when no device said it yet; a line of a task no
/// longer done, or of a supply taken off it, at 0. Only what is missing or
/// different is written, never over a word said after the task last changed
/// (another device's correction, read before the task it was made on).
/// Returns the lines written.
pub fn settle(root: &Path, device: &str, tasks: &[Task], now: i64) -> Result<Vec<Move>, String> {
    // Whose stocks the lines name (F6): read only when a task names a supply.
    let concerned = tasks.iter().any(|t| !t.supplies.is_empty() || t.used_said || !t.resupply.is_empty());
    let stocks = if concerned { Stocks::here() } else { Stocks::default() };
    settle_for(root, device, tasks, now, &stocks)
}

/// `settle`, whose stocks known already (`Stocks`): read once by the caller.
pub fn settle_for(root: &Path, device: &str, tasks: &[Task], now: i64, stocks: &Stocks) -> Result<Vec<Move>, String> {
    settle_with(root, device, tasks, now, stocks, engine_takes_here())
}

/// Whether the rules' engine takes out what a task finished at a moment
/// used: from when its preset moved there (B.1); all of it once every device
/// runs phase 5 (`compat_retired`), its switch off included. Each read once, when first asked.
fn engine_takes_here() -> impl Fn(i64) -> bool {
    let config = std::cell::OnceCell::new();
    let retired = std::cell::OnceCell::new();
    move |stamp: i64| *retired.get_or_init(compat_retired) || crate::wiring::engine::by_rules(config.get_or_init(|| crate::config::Config::load(&crate::config::default_path()).unwrap_or_default()), "supplies-used", stamp)
}

/// How near a use already written for a repeating task's supply must be to
/// its last turn's end to be that turn's (`settle_with`): a turn written
/// before its stamp was the turn's own (`turn_stamp`), a few seconds apart.
const TURN_NEAR: i64 = 600;

/// Whether another device settles a repeating task's last turn, ended at
/// `turn_at`, at `now` (`settle_with`, review-4 B1 and S2): the turn is at
/// least `TURN_NEAR` old, so that the ticking device's own lines have
/// arrived, and the task's file has not changed since the tick (its
/// `LAST-MODIFIED` within `TURN_NEAR` of the turn's end), so that a line
/// added later is never read into a turn that ended before it existed. A
/// task with no `LAST-MODIFIED` is left: nothing tells when its lines came.
pub fn turn_settles(task: &Task, turn_at: i64, now: i64) -> bool {
    now - turn_at >= TURN_NEAR && task.modified != 0 && task.modified <= turn_at + TURN_NEAR
}

/// The stamp a repeating task's turn is written under (`turn_done`,
/// `used_id`): when its file says the turn ended (`TURN_ENDED`), so that
/// every device that reads it writes the same ids (review-2 S4); `now` when
/// it says none.
pub fn turn_stamp(after: &Task, now: i64) -> i64 {
    after.turn.filter(|t| t.how == crate::tasks::TurnEnd::Done).map_or(now, |t| t.at)
}

/// The rules' phase every device runs once the supplies' compatibility path
/// retires (row 18 of the bindings audit of 14 December 2026): the phase in
/// which B.1 and B.2 moved into the engine.
pub const ENGINE_ONLY_PHASE: u32 = 5;

/// Whether the module's compatibility path is retired on this device: every
/// other device that counts says in its sealed entry that it runs the rules'
/// phase 5 or later (`ENGINE_ONLY_PHASE`, as the sharing's job last found it,
/// `say_engine_only`), and this device's rules' list is not a newer Sioul's
/// (whose engine runs nothing here, so that this device is the older one).
/// Then the engine alone takes out what a finished task used and makes the
/// tasks to resupply: whatever moment the task was done at, and nothing while
/// their preset is off. Until then the module does what the engine does not
/// claim (`engine::by_rules`): what began before this device ran phase 5, and
/// all of it while their preset is off, as before.
pub fn compat_retired() -> bool {
    engine_only_in(&engine_only_flag()) && !crate::wiring::store::Rules::load(&crate::wiring::store::path()).is_ok_and(|r| r.read_only())
}

/// The answer the sharing's job keeps (`compat_retired`): "yes" in `path`.
pub fn engine_only_in(path: &Path) -> bool {
    crate::files::read_to_string(path).is_ok_and(|t| t.trim() == "yes")
}

/// `compat_retired`'s gate said by the sharing's job, after each exchange,
/// written only when it changes.
pub fn say_engine_only(every_device: bool) {
    say_engine_only_in(&engine_only_flag(), every_device);
}

/// `say_engine_only` into `path`.
pub fn say_engine_only_in(path: &Path, every_device: bool) {
    let word = if every_device { "yes" } else { "no" };
    if crate::files::read_to_string(path).is_ok_and(|t| t.trim() == word) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = crate::files::create_dir_all(dir);
    }
    let _ = crate::files::write(path, format!("{word}\n"));
}

fn engine_only_flag() -> std::path::PathBuf {
    crate::config::state_dir().join("supplies-engine-only")
}

/// `settle`, `stocks` saying whose stock each line is (only the person's own
/// lines are taken out or brought in: F6), `engine_takes` whether the engine
/// takes out what a task finished at that moment used.
pub fn settle_with(root: &Path, device: &str, tasks: &[Task], now: i64, stocks: &Stocks, engine_takes: impl Fn(i64) -> bool) -> Result<Vec<Move>, String> {
    // Nothing of supplies anywhere: nothing read, nothing written.
    let concerned = tasks.iter().any(|t| !t.supplies.is_empty() || t.used_said || !t.resupply.is_empty());
    if !concerned && !moves_dir(root).present_dir() {
        return Ok(Vec::new());
    }
    let moves = read_moves(root, device);
    if moves.own_unreadable {
        return Err(format!("{}: {}", moves_dir(root).join(device_file(device)).display(), "does not read"));
    }
    let list = List::load(root).unwrap_or_default();
    let latest = latest(&moves.lines);
    let mut of_task: BTreeMap<&str, Vec<&Move>> = BTreeMap::new();
    for line in latest.values().filter(|m| !m.task.is_empty() && m.kind != Kind::Count) {
        of_task.entry(line.task.as_str()).or_default().push(line);
    }
    let mut out: Vec<Move> = Vec::new();
    let mut seen = BTreeSet::new();
    // What a task finished used, the rules' engine takes out from when its preset moved there (B.1,
    // `wiring::money::run_take_out`, the same ids): its first line left to it, never written twice here; a
    // quantity you correct on the finished task afterwards still followed here, under the same id (review of
    // rules-3-4, B2).
    for task in tasks.iter().filter(|t| seen.insert(t.uid.as_str())) {
        if task.comes_back() {
            // A repeating task's last turn done (review-2 S4): the device that ticked it wrote its
            // person's lines at once (`turn_done`); another person's lines, in a list they share,
            // are written here by their own Sioul, under the same ids, once, never corrected.
            //
            // Review-4: only a turn at least `TURN_NEAR` old (B2/S2: the ticking device's own lines
            // have had time to arrive), and only while the task's file is as the tick left it
            // (B1: a line added since was never this turn's; a task changed since is left, an
            // under-count rather than a line taken twice). Written at the turn's own moment (S1),
            // so the ticking device's line and any correction, written later, always win.
            // Since step B (shared supplies): the turn's own lines, written into the task as it ended,
            // settle it whatever the task plans since; a turn an older Sioul ended (no lines of it)
            // falls back on the guard above.
            let lines_of_turn = task.turn.filter(|t| t.how == crate::tasks::TurnEnd::Done && task.turn_used_at == Some(t.at)).map(|_| &task.turn_used);
            if let Some(turn) = task.turn.filter(|t| t.how == crate::tasks::TurnEnd::Done)
                && (if lines_of_turn.is_some() { now - turn.at >= TURN_NEAR } else { turn_settles(task, turn.at, now) })
            {
                for used in stocks.mine(task, lines_of_turn.unwrap_or(&task.supplies)).into_iter().filter(|u| !u.quantity.is_zero()) {
                    let id = used_id(&task.uid, &used.id, turn.at);
                    // Written already: under this id, or just after the turn's end by a Sioul that
                    // stamped it a moment later (never before it: S3, an earlier turn is not this one).
                    let written = latest.contains_key(&id) || latest.values().any(|m| m.task == task.uid && m.supply == used.id && m.kind == Kind::Used && (0..=TURN_NEAR).contains(&(m.when() - turn.at)));
                    if !written {
                        out.push(Move { id, at: turn.at, on: Some(turn.at), supply: used.id.clone(), kind: Kind::Used, quantity: used.quantity, task: task.uid.clone(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() });
                    }
                }
            }
            continue;
        }
        let theirs = of_task.get(task.uid.as_str()).cloned().unwrap_or_default();
        if theirs.is_empty() && task.supplies.is_empty() && !task.used_said && task.resupply.is_empty() {
            continue;
        }
        // A line said after the task last changed is a word made on a newer state of it: left.
        let older = |line: &Move| task.modified == 0 || line.at <= task.modified;
        let mut kept: BTreeSet<String> = BTreeSet::new();
        if task.status == Status::Completed
            && let Some(stamp) = task.completed
        {
            // Only the lines of the person's own stock (F6): another's line is theirs to take out.
            let mine = stocks.mine(task, used_by(task));
            let left = !mine.is_empty() && engine_takes(stamp);
            for used in &mine {
                let id = used_id(&task.uid, &used.id, stamp);
                kept.insert(id.clone());
                let differs = match latest.get(&id) {
                    None => !left && !used.quantity.is_zero(),
                    Some(line) => line.quantity != used.quantity && older(line),
                };
                if differs {
                    out.push(Move { id, at: now, on: Some(stamp), supply: used.id.clone(), kind: Kind::Used, quantity: used.quantity, task: task.uid.clone(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() });
                }
            }
            if stocks.restocks(task) {
                let id = received_id(&task.uid, &task.resupply, stamp);
                kept.insert(id.clone());
                // Said once, by whichever device first reads it done: the person's answer changes it.
                if !latest.contains_key(&id)
                    && let Some(brought) = list.get(&task.resupply).and_then(|s| s.bought_by)
                {
                    out.push(Move { id, at: now, on: Some(stamp), supply: task.resupply.clone(), kind: Kind::Received, quantity: brought, task: task.uid.clone(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() });
                }
            }
        }
        for line in theirs {
            if !kept.contains(&line.id) && !line.quantity.is_zero() && older(line) {
                out.push(Move { at: now, quantity: Qty::ZERO, device: String::new(), ..line.clone() });
            }
        }
    }
    record(root, device, &out, &[])?;
    Ok(out)
}

/// A task's state just written on this device (the window's tick, `sioul
/// tasks done`, an agent's tool), `before` as it was and `after` as its file
/// says now: a repeating task's turn done (`finished`, the task back open)
/// written at once (`turn_done`), any other applied (`settle`). Returns what
/// it used, for the words that say it (`said_used`); nothing when it is not done.
///
/// `stocks` says whose stock each line is (read once by the caller: review-2 N3).
pub fn after_status(root: &Path, device: &str, before: &Task, after: &Task, finished: bool, now: i64, stocks: &Stocks) -> Result<Vec<Use>, String> {
    if finished && before.comes_back() && after.status != Status::Completed {
        if before.supplies.is_empty() {
            return Ok(Vec::new());
        }
        turn_done(root, device, before, turn_stamp(after, now), now, stocks)?;
        return Ok(stocks.mine(before, &before.supplies));
    }
    if after.supplies.is_empty() && !after.used_said && after.resupply.is_empty() && !before.used_said {
        return Ok(Vec::new());
    }
    settle_for(root, device, std::slice::from_ref(after), now, stocks)?;
    Ok(if after.status == Status::Completed { stocks.mine(after, used_by(after)) } else { Vec::new() })
}

/// A quantity in words, its unit after it: "12", "200 g".
pub fn amount(quantity: Qty, unit: &str, tr: &crate::i18n::Translator) -> String {
    let number = quantity.shown(tr);
    if unit.trim().is_empty() { number } else { format!("{number} {}", unit.trim()) }
}

/// What a line of a task uses, in words: "1 Stamps", "200 g Flour" (the
/// name is the person's own, never made plural or singular).
pub fn named(used: &Use, list: &List, tr: &crate::i18n::Translator) -> String {
    let supply = list.get(&used.id);
    let mut args = crate::i18n::args();
    args.set("quantity", amount(used.quantity, supply.map_or("", |s| s.unit.as_str()), tr));
    args.set("name", supply.map_or(used.id.as_str(), |s| s.name_shown()).to_string());
    tr.text("supplies-amount", Some(&args))
}

/// "Used 1 Stamps, 1 Envelopes.": what a finished task used, its lines at 0
/// left out; "" when nothing.
pub fn said_used(uses: &[Use], list: &List, tr: &crate::i18n::Translator) -> String {
    let what: Vec<String> = uses.iter().filter(|u| !u.quantity.is_zero()).map(|u| named(u, list, tr)).collect();
    if what.is_empty() {
        return String::new();
    }
    let mut args = crate::i18n::args();
    args.set("what", what.join(", "));
    tr.text("supplies-done-used", Some(&args))
}

/// A repeating task's turn done at `stamp`: what it plans of the person's
/// own stock (`stocks`, F6) written as used, at once (the task comes back
/// open, and no other device can read the turn). Returns the lines written.
pub fn turn_done(root: &Path, device: &str, task: &Task, stamp: i64, now: i64, stocks: &Stocks) -> Result<Vec<Move>, String> {
    let lines: Vec<Move> = stocks.mine(task, &task.supplies).iter().filter(|u| !u.quantity.is_zero()).map(|u| Move { id: used_id(&task.uid, &u.id, stamp), at: now, on: Some(stamp), supply: u.id.clone(), kind: Kind::Used, quantity: u.quantity, task: task.uid.clone(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() }).collect();
    record(root, device, &lines, &[])?;
    Ok(lines)
}

/// A repeating task's turn done at `stamp`, what it used said again:
/// `uses`, and every supply it used before at 0, each line still filed under
/// `stamp` (a line written at its own stamp is read back without `on`, which
/// the file leaves out when it equals `at`).
pub fn turn_used(root: &Path, device: &str, task: &str, stamp: i64, uses: &[Use], now: i64) -> Result<(), String> {
    let moves = read_moves(root, device);
    let latest = latest(&moves.lines);
    let mut lines: Vec<Move> = merged(uses.to_vec()).into_iter().map(|u| Move { id: used_id(task, &u.id, stamp), at: now, on: Some(stamp), supply: u.id, kind: Kind::Used, quantity: u.quantity, task: task.to_string(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() }).collect();
    for line in latest.values().filter(|m| m.task == task && m.kind == Kind::Used && m.when() == stamp) {
        if !lines.iter().any(|l| l.id == line.id) {
            lines.push(Move { at: now, on: Some(stamp), quantity: Qty::ZERO, device: String::new(), ..line.clone() });
        }
    }
    record(root, device, &lines, &[])
}

/// What a task to resupply brought, said by the person ("How many came
/// in?"): its received line, the id `settle` gives it, so that the answer
/// replaces what `bought_by` said. Only into the person's own stock
/// (`Stocks::restocks`, F6): a task to resupply of another person's stock, in a
/// list they share, is theirs to answer, and nothing is written here.
pub fn arrived(root: &Path, device: &str, task: &Task, quantity: Qty, now: i64, stocks: &Stocks) -> Result<(), String> {
    let stamp = task.completed.ok_or("not done")?;
    if task.resupply.is_empty() {
        return Err("not a task to resupply".into());
    }
    if !stocks.restocks(task) {
        return Err("another person's stock".into());
    }
    let line = Move { id: received_id(&task.uid, &task.resupply, stamp), at: now, on: Some(stamp), supply: task.resupply.clone(), kind: Kind::Received, quantity, task: task.uid.clone(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() };
    record(root, device, &[line], &[])
}

/// One task to resupply to make (`to_resupply`).
#[derive(Debug, Clone, PartialEq)]
pub struct Resupply {
    pub uid: String,
    pub supply: Supply,
}

/// The tasks to resupply to make now: for each supply kept (not archived)
/// with a `low_at`, whose free stock is at or under it, none open for it,
/// and none made yet after its latest count or received (by its UID: made
/// here or on any device, done, or deleted since).
pub fn to_resupply(list: &List, moves: &Moves, tasks: &[Task], stocks: &Stocks) -> Vec<Resupply> {
    let latest = latest(&moves.lines);
    let plans = planned(tasks, stocks);
    let mut out = Vec::new();
    for supply in list.supplies.iter().filter(|s| !s.archived && s.low_at.is_some()) {
        let standing = standing(supply, &latest, &plans);
        if !(standing.low || standing.none_left) {
            continue;
        }
        // One open for it of the person's own stock (another's task to resupply « Farine » is theirs).
        if tasks.iter().any(|t| t.status.is_open() && t.resupply == supply.id && stocks.restocks(t)) {
            continue;
        }
        let base = lines_of(&latest, &supply.id).into_iter().rfind(|m| matches!(m.kind, Kind::Count | Kind::Received)).map(|m| m.id.clone()).unwrap_or_default();
        let uid = resupply_uid(&supply.id, &base);
        if moves.made.contains(&uid) || tasks.iter().any(|t| t.uid == uid) {
            continue;
        }
        out.push(Resupply { uid, supply: supply.clone() });
    }
    out
}

/// A task to resupply's file: `title`, tagged `supplies`, for what the
/// supply is for, in its project, marked with the supply's id.
///
/// `owner` names whose stock it brings (`BY`, `Stocks::owner_for`): "" for
/// the list's owner.
pub fn resupply_text(resupply: &Resupply, title: &str, owner: &str, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<String, String> {
    let supply = &resupply.supply;
    let edit = crate::tasks::TaskEdit {
        title: title.to_string(),
        categories: vec![TAG.to_string()],
        area: Area::parse(&supply.area).filter(|a| !a.is_empty()).map(|a| a.id()).unwrap_or_default(),
        projects: if supply.project.trim().is_empty() { Vec::new() } else { vec![supply.project.trim().to_string()] },
        ..crate::tasks::TaskEdit::default()
    };
    let text = crate::tasks::new_task(&edit, &resupply.uid, zone, now)?;
    crate::tasks::add_lines(&text, &[format!("{RESUPPLY}{}:{}", by_param(owner), supply.id)], now)
}

/// The tasks to resupply made now in `list`, each in a file named by its
/// UID (two devices write one file), and kept as made in this device's
/// file. `title` words a supply's task. Returns the UIDs made.
pub fn make_resupplies(root: &Path, device: &str, tasks: &[Task], list: &crate::vdir::Collection, title: &dyn Fn(&Supply) -> String, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<Vec<String>, String> {
    let Ok(supplies) = List::load(root) else { return Ok(Vec::new()) };
    if supplies.supplies.is_empty() {
        return Ok(Vec::new());
    }
    let moves = read_moves(root, device);
    if moves.own_unreadable {
        return Ok(Vec::new());
    }
    let mut made = Vec::new();
    let mut uids = Vec::new();
    // The rules' engine makes it from when its preset moved there (B.2, `wiring::money::run_resupply`,
    // the same UID), for a supply that ran low after its count or arrival of then: left to it.
    let config = crate::config::Config::load(&crate::config::default_path()).unwrap_or_default();
    let latest = latest(&moves.lines);
    let since = |supply: &str| lines_of(&latest, supply).into_iter().rfind(|m| matches!(m.kind, Kind::Count | Kind::Received)).map_or(0, Move::when);
    // Every device on phase 5 or later: all of it the engine's (`compat_retired`).
    let retired = compat_retired();
    // Whose stock (F6): the person's own lines alone count, and a task made in a list someone shares says so.
    let stocks = Stocks::here();
    let owner = stocks.owner_for(&format!("{}/{}", list.account, list.id));
    for resupply in to_resupply(&supplies, &moves, tasks, &stocks).into_iter().filter(|r| !retired && !crate::wiring::engine::by_rules(&config, "resupply-task", since(&r.supply.id))) {
        let path = list.dir.join(format!("{}.ics", resupply.uid));
        if !path.present() {
            let text = resupply_text(&resupply, &title(&resupply.supply), &owner, zone, now)?;
            crate::vdir::write_item(&path, &text)?;
            uids.push(resupply.uid.clone());
        }
        made.push(Made { task: resupply.uid, supply: resupply.supply.id, at: now.timestamp().as_second() });
    }
    record(root, device, &[], &made)?;
    Ok(uids)
}

/// The list the tasks to resupply go to: the page's choice (`[supplies]
/// list`), else as Health's errands choose theirs: the errands' list, your
/// usual list, the first list on a server (so a phone has them), else one
/// on this device. Only a list that takes tasks and can be written; none
/// when there is none: Sioul makes no list for them (decided 27 November
/// 2026: lists are added by hand only).
pub fn resupply_list(config: &crate::config::Config) -> Option<crate::vdir::Collection> {
    let lists: Vec<crate::vdir::Collection> = crate::tasks::lists().into_iter().filter(|c| !c.read_only).collect();
    let id = |c: &crate::vdir::Collection| format!("{}/{}", c.account, c.id);
    let errands = crate::health::Health::load(&crate::health::Health::default_path()).errands_list;
    [config.supplies.list.clone().unwrap_or_default(), errands, config.tasks.list.clone().unwrap_or_default()]
        .into_iter()
        .find_map(|wanted| lists.iter().find(|c| !wanted.is_empty() && id(c) == wanted).cloned())
        .or_else(|| lists.iter().find(|c| c.account != crate::vdir::LOCAL).cloned())
        .or_else(|| lists.first().cloned())
}

#[cfg(test)]
#[path = "supplies_tests.rs"]
mod tests;
