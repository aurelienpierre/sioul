// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Boxes read to come in together (docs/supplies.md, "Several boxes"): each
//! code read, from a photo that holds several or one after another, is a box
//! that waits with what is typed of it, until the person writes it. A box whose
//! code a supply has, archived or not, becomes a lot of it; any other, a new
//! supply and its first lot.
//!
//! What waits is kept in a file of this device alone (`boxes-read.toml` in
//! the state folder), written at each code and each word, so that a page let
//! go or a phone that puts Sioul away loses none of it. Nothing of it is in
//! the supplies' list before `write`.
//!
//! Each box has its lot's id from the start: written, then cut off before it
//! left the file, it is known by it and never written twice.

use crate::barcodes::{self, Reading};
use crate::supplies::{self, Change, ItemChange, Kind, List, Move, Qty, Refused, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One box read, and what is typed of it, each word as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoxRead {
    /// The id its lot will have.
    pub id: String,
    /// Its code (`barcodes::gtin`).
    pub code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub batch: String,
    /// As typed, or as read: "10/2026" (`supplies::expiry_typed`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub expiry: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quantity: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub keeps_months: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub area: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
    /// How many times its code was read again with no answer yet: other units, or this box again.
    #[serde(skip_serializing_if = "is_zero")]
    pub again: u32,
    /// The fields read from print on a photo that the person has not checked yet (`propose`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unchecked: Vec<String>,
    /// Its fields' words as they were when it was last sent to the list: cut off before it left
    /// this file, only what changed since goes over what the list says of it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sent: BTreeMap<String, String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The fields typed of a box.
pub const FIELDS: &[&str] = &["name", "batch", "expiry", "quantity", "keeps_months", "area", "place", "category"];

/// Those that are often the same for every box at hand (`spread`).
pub const SAME: &[&str] = &["area", "place", "category"];

impl BoxRead {
    pub fn field(&self, field: &str) -> &str {
        match field {
            "name" => &self.name,
            "batch" => &self.batch,
            "expiry" => &self.expiry,
            "quantity" => &self.quantity,
            "keeps_months" => &self.keeps_months,
            "area" => &self.area,
            "place" => &self.place,
            "category" => &self.category,
            _ => "",
        }
    }

    fn slot(&mut self, field: &str) -> Option<&mut String> {
        Some(match field {
            "name" => &mut self.name,
            "batch" => &mut self.batch,
            "expiry" => &mut self.expiry,
            "quantity" => &mut self.quantity,
            "keeps_months" => &mut self.keeps_months,
            "area" => &mut self.area,
            "place" => &mut self.place,
            "category" => &mut self.category,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Pile {
    #[serde(default, rename = "box")]
    boxes: Vec<BoxRead>,
}

/// The file, in Sioul's state folder.
pub fn path() -> PathBuf {
    crate::config::state_dir().join("boxes-read.toml")
}

/// The boxes that wait, the first read first. Err when the file is there and does not read.
pub fn read(path: &Path) -> Result<Vec<BoxRead>, Refused> {
    let unreadable = |e: String| Refused::new("boxes-unreadable", format!("{}: {e}", path.display()));
    match crate::files::read_to_string(path) {
        Ok(text) => toml::from_str::<Pile>(&text).map(|pile| pile.boxes).map_err(|e| unreadable(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(unreadable(e.to_string())),
    }
}

/// The boxes changed under their file's lock, never written over a file that does not read.
fn edit<T>(path: &Path, change: impl FnOnce(&mut Vec<BoxRead>) -> T) -> Result<T, Refused> {
    crate::filelock::with_lock(path, || {
        let before = read(path)?;
        let mut boxes = before.clone();
        let answer = change(&mut boxes);
        if boxes != before {
            let written = toml::to_string(&Pile { boxes }).map_err(|e| Refused::new("boxes-unreadable", e.to_string()))?;
            let failed = |e: std::io::Error| Refused::new("boxes-unreadable", format!("{}: {e}", path.display()));
            if let Some(dir) = path.parent() {
                crate::files::create_dir_all(dir).map_err(failed)?;
            }
            crate::filelock::replace(path, written.as_bytes()).map_err(failed)?;
        }
        Ok(answer)
    })
}

/// What codes read together did (`add`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Added {
    /// For each code given, in its order, the box it is: a new one, or the one that has it already; "" for one left aside.
    pub boxes: Vec<String>,
    /// How many boxes are new.
    pub new: usize,
    /// How many codes a box had already.
    pub again: usize,
    /// Medicines' codes left aside: their boxes are read from Health.
    pub medicines: usize,
    /// Codes that name no product (an address, a text) left aside.
    pub others: usize,
}

/// A day as it is typed back, "31/10/2026".
fn day_shown(day: &str) -> String {
    day.parse::<jiff::civil::Date>().map(|d| format!("{:02}/{:02}/{}", d.day(), d.month(), d.year())).unwrap_or_default()
}

/// Codes read, in one photo or one after another: a box for each that names a product. A code
/// that waits already is asked about (`BoxRead::again`), unless what it says of its lot makes it
/// another lot. A code that says its expiry, its lot or its count fills them. `of_health`: the
/// codes of the health list's supplies, left aside as a medicine's is.
pub fn add(path: &Path, readings: &[Reading], of_health: &[String]) -> Result<Added, Refused> {
    add_read(path, readings, &[], of_health)
}

/// `add`, with the fields of each reading that are to be checked (`to_check_of_typed`), marked as
/// they are filled: a box that has its lot already, said right or not, is not asked about again.
pub fn add_read(path: &Path, readings: &[Reading], to_check: &[Vec<&str>], of_health: &[String]) -> Result<Added, Refused> {
    edit(path, |boxes| {
        let mut done = Added::default();
        for (at, reading) in readings.iter().enumerate() {
            let to_check = |fields: &[&str]| -> Vec<String> { to_check.get(at).into_iter().flatten().filter(|f| fields.contains(f)).map(|f| f.to_string()).collect() };
            if reading.gtin.is_empty() {
                done.others += 1;
                done.boxes.push(String::new());
                continue;
            }
            if barcodes::is_medicine(&reading.gtin) || of_health.iter().any(|code| barcodes::same_gtin(code, &reading.gtin)) {
                done.medicines += 1;
                done.boxes.push(String::new());
                continue;
            }
            let expiry = day_shown(&reading.expiry);
            let of_lot = !reading.batch.is_empty() || !expiry.is_empty();
            // Another lot than `one`, by what both say.
            let differs = |one: &BoxRead| {
                let apart = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a != b;
                apart(&one.batch, &reading.batch) || apart(&supplies::expiry_typed(&one.expiry).unwrap_or_default(), &reading.expiry)
            };
            match boxes.iter_mut().rev().find(|one| barcodes::same_gtin(&one.code, &reading.gtin) && !differs(one)) {
                // The same box, its other code saying more.
                Some(one) if of_lot && one.batch.is_empty() && one.expiry.is_empty() => {
                    (one.batch, one.expiry) = (reading.batch.clone(), expiry);
                    // Its count stays as it was.
                    one.unchecked.extend(to_check(&["batch"]));
                    done.boxes.push(one.id.clone());
                }
                Some(one) => {
                    one.again += 1;
                    done.again += 1;
                    done.boxes.push(one.id.clone());
                }
                None => {
                    let quantity = reading.count.filter(|n| *n > Qty::ZERO).unwrap_or(Qty::whole(1)).text();
                    let one = BoxRead { id: crate::ids::new(), code: reading.gtin.clone(), batch: reading.batch.clone(), expiry, quantity, unchecked: to_check(&["batch", "quantity"]), ..BoxRead::default() };
                    done.new += 1;
                    done.boxes.push(one.id.clone());
                    boxes.push(one);
                }
            }
        }
        done
    })
}

/// A box's field typed: kept as it is typed, checked then.
pub fn set(path: &Path, id: &str, field: &str, words: &str) -> Result<(), Refused> {
    edit(path, |boxes| {
        if let Some(one) = boxes.iter_mut().find(|b| b.id == id)
            && let Some(slot) = one.slot(field)
        {
            // The same words given back (a code scanned over them) say nothing of their being right.
            if slot != words {
                *slot = words.to_string();
                one.unchecked.retain(|f| f != field);
            }
        }
    })
}

/// The fields of a code typed by hand, or by a hand scanner, that are to be checked: its lot and
/// its count when either may have taken what follows it (`barcodes::may_run_on`), and a count that
/// took so much that it reads as none. Its product and its expiry have a check digit and a length
/// of their own.
pub fn to_check_of_typed(typed: &str, reading: &Reading) -> Vec<&'static str> {
    let count = reading.count.map(|count| count.text()).unwrap_or_default();
    [("batch", &reading.batch), ("quantity", &count)].into_iter().filter(|(field, value)| barcodes::may_run_on(typed, value) || (*field == "quantity" && reading.count_unread)).map(|(field, _)| field).collect()
}

/// What is marked to check for a box is right, as the person says it.
pub fn checked(path: &Path, id: &str) -> Result<(), Refused> {
    edit(path, |boxes| {
        if let Some(one) = boxes.iter_mut().find(|b| b.id == id) {
            one.unchecked.clear();
        }
    })
}

/// What a code read again was: `units`, as many more of this lot; `lots`, a box of its own for
/// each, whose lot is to be typed; anything else, the same box seen again.
pub fn answer(path: &Path, id: &str, what: &str) -> Result<(), Refused> {
    edit(path, |boxes| {
        let Some(at) = boxes.iter().position(|b| b.id == id) else { return };
        let again = std::mem::take(&mut boxes[at].again);
        match what {
            "units" => {
                let now = Qty::parse(&boxes[at].quantity).unwrap_or(Qty::whole(1));
                boxes[at].quantity = (now + Qty::whole(i64::from(again))).text();
            }
            "lots" => {
                let mut like = BoxRead { batch: String::new(), expiry: String::new(), quantity: Qty::whole(1).text(), ..boxes[at].clone() };
                // What was read from print and not said right yet goes to no other box.
                for field in std::mem::take(&mut like.unchecked) {
                    if let Some(slot) = like.slot(&field) {
                        slot.clear();
                    }
                }
                for _ in 0..again {
                    boxes.insert(at + 1, BoxRead { id: crate::ids::new(), ..like.clone() });
                }
            }
            _ => {}
        }
    })
}

/// A box that left those that wait, back among them; one still there stays as it is.
pub fn put_back(path: &Path, one: &BoxRead) -> Result<(), Refused> {
    edit(path, |boxes| {
        if !boxes.iter().any(|b| b.id == one.id) {
            boxes.push(one.clone());
        }
    })
}

/// A box taken out of those that wait.
pub fn leave(path: &Path, id: &str) -> Result<(), Refused> {
    edit(path, |boxes| boxes.retain(|b| b.id != id))
}

/// A box's domain, place and category given to every other that says none, typed or its
/// supply's own.
pub fn spread(path: &Path, root: &Path, id: &str) -> Result<(), Refused> {
    let list = &List::load(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
    edit(path, |boxes| {
        let Some(from) = boxes.iter().find(|b| b.id == id).cloned() else { return };
        for one in boxes.iter_mut().filter(|b| b.id != id) {
            let supply = supply_of(list, &one.code).cloned().unwrap_or_default();
            for field in SAME {
                let words = said_of(&from, supply_of(list, &from.code), field);
                if one.field(field).trim().is_empty() && own(&supply, field).is_empty()
                    && let Some(slot) = one.slot(field)
                {
                    *slot = words;
                }
            }
        }
    })
}

/// Every code of the health list (`root`): one that is there and does not read refuses, as its
/// codes would be taken for new supplies', in the list agents may read.
pub fn codes_of(root: &Path) -> Result<Vec<String>, Refused> {
    let list = List::load(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
    Ok(list.supplies.into_iter().flat_map(|s| std::iter::once(s.ean).chain(s.ean_also)).filter(|code| !code.is_empty()).collect())
}

/// What a supply says itself in one of `SAME`.
pub fn own<'a>(supply: &'a Supply, field: &str) -> &'a str {
    match field {
        "area" => &supply.area,
        "place" => &supply.place,
        "category" => &supply.category,
        _ => "",
    }
}

/// What a box says in one of `SAME`: what is typed, else what its supply says.
fn said_of(one: &BoxRead, supply: Option<&Supply>, field: &str) -> String {
    let typed = one.field(field).trim();
    if typed.is_empty() { supply.map(|s| own(s, field)).unwrap_or_default().to_string() } else { typed.to_string() }
}

/// The supply that has a code, by its own or another box's, looked for among all of them: one in
/// use before one archived.
pub fn supply_of<'a>(list: &'a List, code: &str) -> Option<&'a Supply> {
    let has = |s: &&Supply| barcodes::same_gtin(&s.ean, code) || s.ean_also.iter().any(|also| barcodes::same_gtin(also, code));
    list.supplies.iter().filter(has).min_by_key(|s| s.archived)
}

/// A box written (`write`), for its Undo (`take_back`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Written {
    /// The box as it waited.
    pub was: BoxRead,
    /// The supply it is a lot of, by id and name.
    pub supply: String,
    pub name: String,
    /// The supply was made for it.
    pub made: bool,
    /// What its supply said before, of the fields it changed.
    pub before: Change,
}

/// A box written: its supply found by its code, or made, and its lot come in, under the box's
/// own id (`supplies::add_item`); then it waits no more. Refused, with nothing written: a code
/// read again and not answered, something read from print and not checked, a word that does not read.
/// Written already and cut off before it left the file, what it says now goes on that same lot.
/// `elsewhere`: ids a new supply may not take (`supplies::change_among`); `of_health`: the codes
/// of the health list's supplies, whose boxes never go in the plain one.
///
/// The boxes' lock is held throughout, as `take_back` holds it: neither sees the other halfway.
pub fn write(path: &Path, root: &Path, device: &str, id: &str, now: i64, elsewhere: &[String], of_health: &[String]) -> Result<Written, Refused> {
    crate::filelock::with_lock(path, || write_held(path, root, device, id, now, elsewhere, of_health))
}

fn write_held(path: &Path, root: &Path, device: &str, id: &str, now: i64, elsewhere: &[String], of_health: &[String]) -> Result<Written, Refused> {
    let mut was = read(path)?.into_iter().find(|b| b.id == id).ok_or_else(|| Refused::new("boxes-gone", id))?;
    let named = if was.name.trim().is_empty() { was.code.clone() } else { was.name.trim().to_string() };
    if was.again > 0 {
        return Err(Refused::new("boxes-again-first", named));
    }
    if !was.unchecked.is_empty() {
        return Err(Refused::new("boxes-check-first", named));
    }
    let quantity = Qty::parse(was.quantity.trim()).filter(|q| *q > Qty::ZERO).ok_or_else(|| Refused::new("supplies-number-unreadable", was.quantity.trim()))?;
    let list = List::load(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
    let moves = supplies::read_moves(root, device);
    // Written before, and cut off before it left the file.
    let written = moves.lines.iter().find(|l| l.item == was.id && l.kind == Kind::Received);
    if let Some(line) = written
        && list.get(&line.supply).is_none()
    {
        leave(path, id)?;
        return Ok(Written { supply: line.supply.clone(), was, ..Written::default() });
    }
    if written.is_none() && of_health.iter().any(|code| barcodes::same_gtin(code, &was.code)) {
        return Err(Refused::new("boxes-of-health", named));
    }
    // What the box says, as typed: of one whose lot is in the list, only what changed in the box
    // since, as the list may have been corrected meanwhile.
    let now_says: BTreeMap<String, String> = FIELDS.iter().map(|f| (f.to_string(), was.field(f).trim().to_string())).filter(|(_, words)| !words.is_empty()).collect();
    let sent = std::mem::take(&mut was.sent);
    let changed = |field: &str| !sent.is_empty() && sent.get(field) != now_says.get(field);
    let said = |field: &str| match now_says.get(field) {
        words if written.is_none() => words.cloned(),
        words => changed(field).then(|| words.cloned().unwrap_or_default()),
    };
    let mut lot = supplies::lot_change_read(&ItemChange { expiry: said("expiry"), batch: said("batch"), keeps_months: said("keeps_months"), ..ItemChange::default() })?;
    // This device's movements do not read: known before a supply is made for nothing.
    if moves.own_unreadable {
        return Err(Refused::new("supplies-moves-unreadable", supplies::device_file(device)));
    }
    if written.is_none() && sent != now_says {
        edit(path, |boxes| {
            if let Some(one) = boxes.iter_mut().find(|b| b.id == id) {
                one.sent = now_says.clone();
            }
        })?;
    }
    let known = written.map_or_else(|| supply_of(&list, &was.code), |line| list.get(&line.supply));
    was.sent.clone_from(&now_says);
    let mut done = Written { was: was.clone(), made: known.is_none(), ..Written::default() };
    let mut change = Change::default();
    match known {
        None => {
            change = Change { name: Some(was.name.trim().to_string()), ean: Some(was.code.clone()), area: said("area"), place: said("place"), category: said("category"), keeps_months: lot.keeps_months.take(), ..change };
        }
        Some(supply) => {
            let other = |field: &str, now: &str| said(field).filter(|typed| !typed.is_empty() && typed != now);
            change.area = other("area", &supply.area);
            change.place = other("place", &supply.place);
            change.category = other("category", &supply.category);
            // The months its box says: the supply's usual when it says none, else this lot's own.
            match supply.keeps_months {
                // A medicine's box goes by its printed expiry alone.
                _ if !supply.medicine.is_empty() => lot.keeps_months = None,
                None => change.keeps_months = lot.keeps_months.take(),
                Some(usual) if lot.keeps_months == Some(usual.to_string()) => lot.keeps_months = None,
                Some(_) => {}
            }
            change.archived = (supply.archived && written.is_none()).then_some(false);
            let was = |changed: &Option<String>, before: &str| changed.as_ref().map(|_| before.to_string());
            done.before = Change {
                area: was(&change.area, &supply.area),
                place: was(&change.place, &supply.place),
                category: was(&change.category, &supply.category),
                keeps_months: was(&change.keeps_months, ""),
                archived: change.archived.map(|_| true),
                ..Change::default()
            };
        }
    }
    done.supply = known.map(|s| s.id.clone()).unwrap_or_default();
    if done.made || change != Change::default() {
        done.supply = supplies::change_among(root, &done.supply, &change, elsewhere)?;
    }
    done.name = known.map_or(was.name.trim(), Supply::name_shown).to_string();
    if let Some(line) = written {
        if lot != ItemChange::default() {
            supplies::change_item(root, &done.supply, &was.id, &lot)?;
        }
        if changed("quantity") && line.quantity != quantity {
            supplies::record(root, device, &[Move { quantity, ..line.clone() }], &[]).map_err(|e| Refused::new("supplies-moves-unreadable", e))?;
        }
        leave(path, id)?;
        return Ok(done);
    }
    if let Err(why) = supplies::add_item_as(root, device, &done.supply, &was.id, &lot, quantity, now) {
        let back = if done.made { supplies::take_supply(root, &done.supply).map(|_| ()) } else { supplies::change(root, &done.supply, &done.before).map(|_| ()) };
        if let Err(kept) = back {
            eprintln!("sioul: a box not written leaves its supply as it changed it: {}", kept.word);
        }
        return Err(why);
    }
    leave(path, id)?;
    Ok(done)
}

/// A box written taken back: it waits again, first; then its arrival and its lot go, and its
/// supply is as it was, or out of the list when it was made for it and nothing else is known of
/// it since. Whether all of it went back.
pub fn take_back(path: &Path, root: &Path, device: &str, done: &Written) -> Result<bool, Refused> {
    crate::filelock::with_lock(path, || take_back_held(path, root, device, done))
}

fn take_back_held(path: &Path, root: &Path, device: &str, done: &Written) -> Result<bool, Refused> {
    put_back(path, &done.was)?;
    let failed = |e: String| Refused::new("supplies-moves-unreadable", e);
    let moves = supplies::read_moves(root, device);
    if let Some(line) = moves.lines.iter().find(|l| l.item == done.was.id && l.kind == Kind::Received) {
        supplies::take_count_back(root, device, &done.supply, &line.id).map_err(failed)?;
    }
    supplies::drop_item(root, &done.supply, &done.was.id)?;
    if !done.made {
        supplies::change(root, &done.supply, &done.before)?;
        return Ok(true);
    }
    let moves = supplies::read_moves(root, device);
    let list = List::load(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
    let alone = moves.unreadable.is_empty() && !moves.lines.iter().any(|l| l.supply == done.supply) && list.get(&done.supply).is_some_and(|s| s.items.is_empty());
    if alone {
        supplies::take_supply(root, &done.supply)?;
    }
    Ok(alone)
}

// ---------------------------------------------------------------- what is printed beside the code

/// What is printed on a box beside its code, as a reader of print understood it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Printed {
    pub batch: String,
    /// As it is typed: "05/2028", "31/10/2026".
    pub expiry: String,
    /// "24", from « 24M ».
    pub keeps_months: String,
}

/// The months boxes say beside the opened jar.
const MONTHS_PRINTED: [u32; 10] = [3, 6, 9, 12, 18, 24, 30, 36, 48, 60];

/// What a text read around a code says of its lot: only what follows a word that says what it
/// is (« Lot », « Exp »), a date that can be one (at most ten years from `today`), and nothing
/// where two different answers stand: the text may be another box's.
pub fn printed(text: &str, today: jiff::civil::Date) -> Printed {
    const LOT: [&str; 4] = ["LOT", "BATCH", "CHARGE", "CH"];
    const EXPIRY: [&str; 15] = ["EXP", "EXPIRY", "EXPIRE", "EXPIRES", "PER", "PEREMPTION", "BB", "BBE", "BBD", "BEFORE", "AVANT", "DLC", "DDM", "DLUO", "EXD"];
    let (mut batches, mut days, mut months) = (Vec::new(), Vec::new(), Vec::new());
    let said = |list: &mut Vec<String>, word: String| {
        if !list.contains(&word) {
            list.push(word);
        }
    };
    for line in text.lines() {
        let line: String = line.to_uppercase().replace(['É', 'È'], "E");
        let words: Vec<&str> = line.split(|c: char| c.is_whitespace() || matches!(c, ':' | ';' | ',' | '|' | '(' | ')' | '#')).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
        for (at, word) in words.iter().enumerate() {
            // The label's word, and what it may be stuck to: "LOT5731", "EXP.05/28", "N°".
            let after = |labels: &[&str]| -> Option<String> {
                let next = || words[at + 1..].iter().find(|w| !matches!(**w, "N" | "NO" | "N°" | "NR" | "DATE" | "LE" | "END" | "FIN")).map(|w| w.to_string());
                if labels.contains(word) {
                    return next();
                }
                labels.iter().filter(|l| l.len() >= 3).find_map(|l| word.strip_prefix(l)).filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-'))).map(|rest| rest.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
            };
            if let Some(batch) = after(&LOT).filter(|b| is_batch(b)) {
                said(&mut batches, batch);
            }
            if let Some(day) = after(&EXPIRY).and_then(|d| date_printed(&d, today)) {
                said(&mut days, day);
            }
            if let Some(n) = word.strip_suffix('M').and_then(|n| n.parse::<u32>().ok()).filter(|n| MONTHS_PRINTED.contains(n)) {
                said(&mut months, n.to_string());
            }
        }
    }
    let one = |mut list: Vec<String>| if list.len() == 1 { list.remove(0) } else { String::new() };
    Printed { batch: one(batches), expiry: one(days), keeps_months: one(months) }
}

/// What several readings of the same box's print say together: a lot number or a date two of them
/// read the same and none otherwise, since one letter taken for another still looks like a lot
/// number, and like a date; months no two of them read differently.
pub fn agreed(readings: &[Printed]) -> Printed {
    let alone = |of: fn(&Printed) -> &String, least: usize| {
        let said: Vec<&String> = readings.iter().map(of).filter(|w| !w.is_empty()).collect();
        said.first().filter(|first| said.len() >= least && said.iter().all(|w| w == *first)).map(|first| first.to_string()).unwrap_or_default()
    };
    Printed { batch: alone(|p| &p.batch, 2), expiry: alone(|p| &p.expiry, 2), keeps_months: alone(|p| &p.keeps_months, 1) }
}

/// Whether a word can be a lot number: 3 to 20 letters, digits, dashes, one digit at least, and no date.
fn is_batch(word: &str) -> bool {
    (3..=20).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'/' | b'.')) && word.bytes().any(|b| b.is_ascii_digit()) && supplies::expiry_apart(word).is_none()
}

/// A date printed after its word, as it is typed back, when it can be one.
fn date_printed(word: &str, today: jiff::civil::Date) -> Option<String> {
    let day: jiff::civil::Date = supplies::expiry_apart(word)?.parse().ok()?;
    let years = i32::from(day.year()) - i32::from(today.year());
    if !(-10..=10).contains(&years) {
        return None;
    }
    let month_alone = word.split(['/', '.', '-']).filter(|p| !p.is_empty()).count() == 2;
    Some(if month_alone { format!("{:02}/{}", day.month(), day.year()) } else { day_shown(&day.to_string()) })
}

/// What was read from print for a box proposed in its fields that hold nothing, each to check:
/// never over what is typed or what its code says. A picture that says another lot or another
/// date than the box holds is another box's: nothing of its lot is proposed, nor beside a lot or a
/// date still to check, unless the picture says that same lot. The months are the product's.
pub fn propose(path: &Path, id: &str, printed: &Printed) -> Result<(), Refused> {
    edit(path, |boxes| {
        let Some(one) = boxes.iter_mut().find(|b| b.id == id) else { return };
        let (batch, expiry) = (one.batch.trim(), one.expiry.trim());
        let day = |typed: &str| supplies::expiry_typed(typed).unwrap_or_default();
        let another = !printed.batch.is_empty() && !batch.is_empty() && printed.batch != batch
            || !printed.expiry.is_empty() && !expiry.is_empty() && day(&printed.expiry) != day(expiry);
        let waits = one.unchecked.iter().any(|f| f == "batch" || f == "expiry");
        let same = !batch.is_empty() && printed.batch == batch;
        let of_this_box = !another && (!waits || same);
        for (field, words) in [("batch", &printed.batch), ("expiry", &printed.expiry), ("keeps_months", &printed.keeps_months)] {
            if !of_this_box && field != "keeps_months" {
                continue;
            }
            if words.is_empty() || !one.field(field).trim().is_empty() {
                continue;
            }
            if let Some(slot) = one.slot(field) {
                *slot = words.clone();
                one.unchecked.push(field.to_string());
            }
        }
    })
}

#[cfg(test)]
#[path = "boxes_tests.rs"]
mod tests;
