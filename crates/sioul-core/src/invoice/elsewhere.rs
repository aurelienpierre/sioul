// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The numbers the person gave elsewhere, as filed invoices say them
//! (docs/projects.md, "Filed invoices"). They never move Sioul's own series:
//! each only keeps its very number from being given, and the person says then
//! which it is (`life::NotIssued::Held`).
//!
//! - **What counts**: a number the file's own data says, on an invoice issued
//!   by the person's business; or one the person confirmed (`say`), however
//!   it was read or written. One an agent wrote, or read from a text, does
//!   not count until then.
//! - **The person's word** is kept in the device's life file among the
//!   refusals (`lives::Book::refused`): the address after `number-mine:` or
//!   `number-not-mine:`, and the number as `series::reading` gives it, so
//!   that it says nothing of another number written since.

use super::filed::{self, Filed, identities};
use super::lives::{self, Lives, Way};
use super::record::Invoice;
use super::series::{Pattern, reading};
use crate::config::InvoiceSettings;
use crate::i18n::Translator;
use jiff::civil::Date;
use std::collections::BTreeSet;
use std::path::Path;

const MINE: &str = "number-mine:";
const NOT_MINE: &str = "number-not-mine:";

/// A number an invoice issued elsewhere holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The filed invoice's address.
    pub address: String,
    pub number: String,
    /// Its file's name.
    pub file_name: String,
    /// The records the person said are this same invoice, a draft among them.
    pub same: Vec<String>,
}

impl Held {
    /// Whether it is `number`, the `n`th of `day`'s sequence, however it is written.
    pub fn is(&self, pattern: &Pattern, day: Date, number: &str, n: u64) -> bool {
        reading(&self.number) == reading(number) || pattern.counter(day, &self.number) == Some(n)
    }

    /// Why `number`, the next one, is not given, and the two ways out.
    pub fn text(&self, number: &str, tr: &Translator) -> String {
        let mut args = crate::i18n::args();
        args.set("number", number.to_string());
        args.set("file", if self.file_name.is_empty() { self.address.clone() } else { self.file_name.clone() });
        tr.text("invoice-number-elsewhere", Some(&args))
    }
}

/// Why the numbers given elsewhere are not known now: no number is given then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unknown {
    /// A folder or a file does not open.
    Closed(String),
    /// Devices' life files that do not read, by their paths in the invoices'
    /// folder, while a filed invoice here has nothing said of its number.
    Damaged(Vec<String>),
}

impl Unknown {
    pub fn text(&self, tr: &Translator) -> String {
        let mut args = crate::i18n::args();
        match self {
            Unknown::Closed(why) => {
                args.set("why", why.clone());
                tr.text("invoice-filed-wait", Some(&args))
            }
            Unknown::Damaged(files) => {
                args.set("file", files.join(", "));
                tr.text("invoice-numbers-unread", Some(&args))
            }
        }
    }
}

/// The numbers the person gave elsewhere. `issued`, Sioul's own records,
/// tell the business with the settings.
pub fn held(dir: &Path, settings: &InvoiceSettings, issued: &[Invoice]) -> Result<Vec<Held>, Unknown> {
    let lives = Lives::load_whole(dir).map_err(Unknown::Closed)?;
    let all = filed::list(dir, &lives).map_err(Unknown::Closed)?;
    held_of(dir, &lives, &all, &super::mine(settings, issued))
}

/// `held`, of what was read already.
pub(super) fn held_of(dir: &Path, lives: &Lives, all: &[Filed], mine: &BTreeSet<(String, String)>) -> Result<Vec<Held>, Unknown> {
    // A device's words that do not read may say the number of one that shows none.
    let untold = |f: &Filed| lives.filed.get(&f.address()).is_none_or(|l| l.word.is_none()) || (f.get("number").trim().is_empty() && f.get("direction") != "received");
    if !lives.unread.is_empty() && all.iter().any(untold) {
        return Err(Unknown::Damaged(lives.unread.iter().map(|p| p.strip_prefix(dir).unwrap_or(p).display().to_string()).collect()));
    }
    Ok(all.iter().flat_map(|f| counted(f, lives, mine).into_iter().map(|number| Held { address: f.address(), number, file_name: f.file_name().to_string(), same: super::all::said_same(lives, &f.address()) })).collect())
}

/// What its data alone says of a field, whatever was written beside.
fn data<'a>(lives: &'a Lives, address: &str, field: &str) -> &'a str {
    lives.filed.get(address).and_then(|life| life.fields.get(field)).and_then(|ways| ways.get(&Way::Data)).map_or("", |w| w.value.trim())
}

fn said(lives: &Lives, mark: &str, address: &str, number: &str) -> bool {
    lives.refused.contains(&(format!("{mark}{address}"), reading(number)))
}

/// The numbers of one filed invoice that count: what its data says, and the one shown once confirmed.
fn counted(f: &Filed, lives: &Lives, mine: &BTreeSet<(String, String)>) -> BTreeSet<String> {
    let address = f.address();
    let from_data = data(lives, &address, "number");
    // Its data tells who issued it; the word written beside counts where it does not.
    let issued = match data(lives, &address, "direction") {
        "issued" => true,
        "received" => false,
        _ => !mine.is_disjoint(&identities(data(lives, &address, "seller_ids"))) || f.get("direction") == "issued",
    };
    let counts = |number: &str| !reading(number).is_empty() && !said(lives, NOT_MINE, &address, number) && (said(lives, MINE, &address, number) || (issued && reading(number) == reading(from_data)));
    [f.get("number"), from_data].into_iter().filter(|n| counts(n)).map(str::to_string).collect()
}

/// Whether a filed invoice said to be the person's shows a number that does
/// not count for the numbering until they confirm it (`say`).
pub(super) fn to_confirm(f: &Filed, lives: &Lives, mine: &BTreeSet<(String, String)>) -> bool {
    let number = f.get("number");
    let issued = f.get("direction") == "issued" || (f.get("direction").is_empty() && !mine.is_disjoint(&identities(f.get("seller_ids"))));
    issued && !reading(number).is_empty() && !said(lives, NOT_MINE, &f.address(), number) && !counted(f, lives, mine).iter().any(|n| reading(n) == reading(number))
}

/// What the person says of the number a filed invoice shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// They gave it: Sioul never gives it by itself.
    Mine,
    /// They did not, or it was misread: it keeps no number from being given.
    NotMine,
    /// Neither: Sioul tells again.
    Unsaid,
}

/// Says `word` of the number the filed invoice at `address` shows now, in
/// this device's life file; the latest said wins on every device. The ids
/// of what was written, for Undo (`filed::take_back`).
pub fn say(dir: &Path, device: &str, address: &str, word: Word, now_ms: i64) -> Result<Vec<String>, String> {
    let filed = filed::find(dir, address)?.ok_or_else(|| format!("{address}: no such filed invoice"))?;
    let number = reading(filed.get("number"));
    if number.is_empty() {
        return Err(format!("{address}: no number"));
    }
    let refused = Lives::load_whole(dir)?.refused;
    let mut words = Vec::new();
    for (mark, on) in [(NOT_MINE, word == Word::NotMine), (MINE, word == Word::Mine)] {
        let pair = (format!("{mark}{address}"), number.clone());
        if refused.contains(&pair) != on {
            words.push((pair, on));
        }
    }
    lives::say_refused(dir, device, "number", words, now_ms)
}

#[cfg(test)]
mod tests;
