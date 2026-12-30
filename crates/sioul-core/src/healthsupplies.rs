// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A medicine's stock (docs/health.md, "Medicines"; docs/supplies.md): one
//! supply of the **health list of supplies**, tied to its medicine by a field
//! on the supply, each box one item with its serial, its lot, its expiry and
//! what it held when full.
//!
//! - **The health list** is a second list of supplies in today's formats,
//!   `health-supplies/sioul-supplies.toml` and its movements beside it, in
//!   the data folder and in the health part of the sharing: an older Sioul
//!   never receives it. `Shelves` reads both lists as one: every supply, the
//!   folder of an id, ids unique across both.
//! - **The stock follows the doses** (`wanted`, `settle`): one `used` line
//!   per dose in this device's own file of movements, its id made from the
//!   medicine, the dose's day and its rank among that day's takes, so that
//!   two devices write one line and a take moved in its day counts once.
//!   Said not taken, the line goes to 0: its units come back.
//! - **Doses left** and the day the stock ends are worked out when shown
//!   (`left`), never stored.
//! - **The errands** follow the stock (`errands`): at any time and in bulk
//!   for a medicine bought without prescription, within the prescription's
//!   validity for the others.
//!
//! Nothing here writes the health file, the doses' marks, their records nor
//! their reminders: it reads them, and writes the health list alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[allow(unused_imports)]
use crate::files::Probe as _;

use jiff::civil::{Date, Time};
use jiff::{Span, Zoned};
use serde::Serialize;

use crate::doses::{Answered, DoseRecords};
use crate::health::{Errand, ErrandKind, Health, HealthState, Medicine, Schedule};
use crate::medicine_extras::Extras;
use crate::supplies::{self, Change, Item, ItemChange, Kind, List, Lot, Move, Qty, Refused, Supply};

/// The health list's folder, in the data folder.
pub const FOLDER: &str = "health-supplies";

/// The health list's folder on this device: `$XDG_DATA_HOME/sioul/health-supplies`.
pub fn default_root() -> PathBuf {
    crate::config::data_dir().join(FOLDER)
}

/// The health list's folder and file made when they are not there, the file
/// in the list's current format from its first line (`supplies::VERSION`: it
/// never held a supply of the first format, so nothing is to move).
pub fn ensure(root: &Path) -> Result<(), String> {
    let file = supplies::file_in(root);
    let fail = |e: std::io::Error| format!("{}: {e}", file.display());
    crate::files::create_dir_all(root).map_err(fail)?;
    crate::filelock::with_lock(&file, || match crate::files::read_list(&file) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => crate::filelock::replace(&file, format!("# The medicines' boxes (docs/health.md).\nversion = {}\n", supplies::VERSION).as_bytes()).map_err(fail),
        Err(e) => Err(fail(e)),
    })
}

// ---------------------------------------------------------------- the two lists

/// The plain list of supplies and the health one, read as one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shelves {
    /// The plain list's folder (`Config::records_root`); none where there is no store.
    pub plain_root: Option<PathBuf>,
    /// The health list's folder (`default_root`); none while Health is switched off on this device.
    pub health_root: Option<PathBuf>,
    pub plain: List,
    pub health: List,
}

impl Shelves {
    /// Both lists as they read. A list that does not read is an error, as `List::load` says it.
    pub fn load(plain_root: Option<&Path>, health_root: Option<&Path>) -> Result<Shelves, String> {
        let read = |root: Option<&Path>| root.map_or(Ok(List::default()), List::load);
        // The health list's folder is made with its first supply (`ensure`): not there yet, it holds none.
        let health = match health_root {
            Some(root) if root.present_dir() => List::load(root)?,
            _ => List::default(),
        };
        Ok(Shelves { plain_root: plain_root.map(Path::to_path_buf), health_root: health_root.map(Path::to_path_buf), plain: read(plain_root)?, health })
    }

    /// Every supply, the plain list's first. An id held by both lists (two
    /// files written apart, by hand or by an older device) is the plain
    /// list's: the health one's is passed over, as an id said twice in one list is.
    pub fn all(&self) -> impl Iterator<Item = &Supply> {
        self.plain.supplies.iter().chain(self.health.supplies.iter().filter(|s| self.plain.get(&s.id).is_none()))
    }

    /// The supply `id`, wherever it is.
    pub fn get(&self, id: &str) -> Option<&Supply> {
        self.plain.get(id).or_else(|| self.health.get(id))
    }

    /// Whether the supply `id` is the health list's.
    pub fn is_health(&self, id: &str) -> bool {
        self.plain.get(id).is_none() && self.health.get(id).is_some()
    }

    /// The folder of the list that holds the supply `id`: what every function of `supplies` takes.
    pub fn root_of(&self, id: &str) -> Option<&Path> {
        if self.plain.get(id).is_some() {
            self.plain_root.as_deref()
        } else if self.health.get(id).is_some() {
            self.health_root.as_deref()
        } else {
            None
        }
    }

    /// Every id taken, in either list.
    pub fn ids(&self) -> Vec<String> {
        self.plain.supplies.iter().chain(&self.health.supplies).map(|s| s.id.clone()).collect()
    }

    /// The supply tied to the medicine `medicine`, in the health list.
    pub fn of_medicine(&self, medicine: &str) -> Option<&Supply> {
        of_medicine(&self.health, medicine)
    }

    /// The supply a code read is a box of: in the health list by `ean` or
    /// `ean_also` first (a medicine's code is looked for nowhere else), then,
    /// for any other code, in the plain list.
    pub fn of_code(&self, gtin: &str) -> Option<&Supply> {
        supply_of_code(&self.health, gtin).or_else(|| if crate::barcodes::is_medicine(gtin) { None } else { supply_of_code(&self.plain, gtin) })
    }

    /// A new supply made in one of the lists (`health`: the health one, its
    /// folder made when missing), its id from its name, unique across both;
    /// its id.
    pub fn add(&self, health: bool, change: &Change) -> Result<String, Refused> {
        let root = if health { self.health_root.as_deref() } else { self.plain_root.as_deref() }.ok_or_else(|| Refused::new("supplies-unreadable", FOLDER))?;
        if health {
            ensure(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
        }
        supplies::change_among(root, "", change, &self.ids())
    }

    /// A supply made in the health list for `medicine`, named as it, tied to
    /// it from `now`, `code` its first box's (may be ""); its id. Refused
    /// when the medicine has a supply already.
    pub fn add_for(&self, medicine: &Medicine, code: &str, unit: &str, now: i64) -> Result<String, Refused> {
        if let Some(there) = self.of_medicine(&medicine.id) {
            return Err(Refused::new("supplies-medicine-tied", there.name_shown()));
        }
        let change = Change { name: Some(medicine.short_name()), unit: Some(unit.to_string()).filter(|u| !u.trim().is_empty()), ean: Some(code.to_string()).filter(|c| !c.trim().is_empty()), medicine: Some(medicine.id.clone()), medicine_since: Some(now), ..Change::default() };
        self.add(true, &change)
    }

    /// The supply `supply` of the health list tied to the medicine `medicine`
    /// from `now` on ("" unties). One supply per medicine: a second one for
    /// the same medicine is refused, in words (its stock would be split in
    /// two; another box's code joins the first supply, `join_code`). Tied to
    /// that medicine already, nothing changes: the tie keeps its moment.
    pub fn tie(&self, supply: &str, medicine: &str, now: i64) -> Result<(), Refused> {
        let (Some(root), Some(one)) = (self.health_root.as_deref(), self.health.get(supply).filter(|_| self.is_health(supply))) else {
            return Err(Refused::new("supplies-medicine-not-health", supply));
        };
        let medicine = medicine.trim();
        if one.medicine == medicine && (medicine.is_empty() || one.medicine_since.is_some()) {
            return Ok(());
        }
        if let Some(other) = self.health.supplies.iter().find(|s| !medicine.is_empty() && s.id != supply && s.medicine == medicine) {
            return Err(Refused::new("supplies-medicine-tied", other.name_shown()));
        }
        supplies::change(root, supply, &Change { medicine: Some(medicine.to_string()), medicine_since: Some(now), ..Change::default() }).map(|_| ())
    }

    /// Another box's code (a generic, another size) joined to the supply
    /// `supply`: read again, it lands on the same card. A code another supply
    /// holds is refused.
    pub fn join_code(&self, supply: &str, gtin: &str) -> Result<(), Refused> {
        let code = crate::barcodes::gtin(gtin).ok_or_else(|| Refused::new("supplies-ean-unreadable", gtin.trim()))?;
        let (Some(root), Some(one)) = (self.root_of(supply), self.get(supply)) else { return Err(Refused::new("supplies-gone", supply)) };
        if holds_code(one, &code) {
            return Ok(());
        }
        if let Some(other) = self.all().find(|s| holds_code(s, &code)) {
            return Err(Refused::new("supplies-code-taken", other.name_shown()));
        }
        if one.ean.is_empty() {
            return supplies::change(root, supply, &Change { ean: Some(code), ..Change::default() }).map(|_| ());
        }
        let also: Vec<String> = one.ean_also.iter().cloned().chain([code]).collect();
        supplies::change(root, supply, &Change { ean_also: Some(also), ..Change::default() }).map(|_| ())
    }
}

fn holds_code(supply: &Supply, gtin: &str) -> bool {
    crate::barcodes::same_gtin(&supply.ean, gtin) || supply.ean_also.iter().any(|also| crate::barcodes::same_gtin(also, gtin))
}

/// The supply of `list` a code read is a box of: by its first code (`ean`)
/// or any other (`ean_also`), an EAN-13 and its GTIN-14 alike; archived ones last.
pub fn supply_of_code<'a>(list: &'a List, gtin: &str) -> Option<&'a Supply> {
    let found = |archived: bool| list.supplies.iter().find(|s| s.archived == archived && holds_code(s, gtin));
    found(false).or_else(|| found(true))
}

/// The supply of `list` tied to the medicine `medicine`: the first, should a hand have written two.
pub fn of_medicine<'a>(list: &'a List, medicine: &str) -> Option<&'a Supply> {
    list.supplies.iter().find(|s| !medicine.is_empty() && s.medicine == medicine)
}

/// The box of `supply` that carries the serial `serial`: a box read a second
/// time opens on itself, and nothing is offered to add. A box without serial
/// is never found: two of one lot are two presses the person sees.
pub fn box_of_serial<'a>(supply: &'a Supply, serial: &str) -> Option<&'a Item> {
    let serial = serial.trim();
    supply.items.iter().find(|i| !serial.is_empty() && i.serial == serial)
}

/// A box that comes in, as « Reçu… » says it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxIn {
    /// "2028-03-31"; "" none.
    pub expiry: String,
    pub batch: String,
    /// "" for a box that carries none.
    pub serial: String,
    /// A box already started: the units left in it, when that is the number at hand…
    pub left: Option<Qty>,
    /// …or the units missing from a full one (`Supply::per_pack` must be said).
    pub missing: Option<Qty>,
}

/// One box of `supply` received in the list at `root`: an item of its own
/// with its expiry, lot and serial, `full` the supply's `per_pack`, holding a
/// full box, or what is left in a started one (`left`, or `per_pack` less
/// `missing`). Its item's id. Refused: a serial already at home, a box
/// neither full nor counted while `per_pack` is unsaid, more missing than a
/// box holds.
pub fn receive(root: &Path, device: &str, supply: &Supply, came: &BoxIn, now: i64) -> Result<String, Refused> {
    if let Some(there) = box_of_serial(supply, &came.serial) {
        return Err(Refused::new("supplies-box-there", there.came_in.clone()));
    }
    let quantity = match (came.left, came.missing, supply.per_pack) {
        (Some(left), _, _) if left >= Qty::ZERO => left,
        (None, Some(missing), Some(full)) if missing >= Qty::ZERO && missing <= full => full - missing,
        (None, None, Some(full)) => full,
        (None, Some(missing), _) => return Err(Refused::new("supplies-number-unreadable", missing.text())),
        _ => return Err(Refused::new("supplies-box-size-needed", supply.name_shown())),
    };
    let text = |t: &str| Some(t.trim().to_string()).filter(|t| !t.is_empty());
    let item = ItemChange { expiry: text(&came.expiry), batch: text(&came.batch), serial: text(&came.serial), full: supply.per_pack.map(Qty::text), ..ItemChange::default() };
    supplies::add_item(root, device, &supply.id, &item, quantity, now)
}

/// The supply recounted in full boxes and loose units, « Recompter… » of a
/// medicine's card: both written as units, a count of the whole.
pub fn recount(root: &Path, device: &str, supply: &Supply, boxes: i64, loose: Qty, now: i64) -> Result<(), String> {
    let units = supply.per_pack.map_or(Qty::ZERO, |full| full.times(boxes.max(0))) + loose;
    supplies::record(root, device, &[supplies::by_hand(&supply.id, Kind::Count, units, now)], &[])
}

// ---------------------------------------------------------------- what a take uses

/// The number an amount starts with: "2 tablets" is 2, "½ tablet" a half,
/// "1/2" too, "1,5" one and a half; with the word after it.
fn leading_number(amount: &str) -> Option<(Qty, String)> {
    let amount = amount.trim();
    let halves = [('½', "0.5"), ('¼', "0.25"), ('¾', "0.75"), ('⅓', "0.333333"), ('⅔', "0.666667")];
    let end = amount.char_indices().find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '/') || halves.iter().any(|(h, _)| h == c))).map_or(amount.len(), |(i, _)| i);
    let (number, rest) = amount.split_at(end);
    let word: String = rest.split_whitespace().next().unwrap_or_default().to_string();
    let value = |text: &str| -> Option<Qty> {
        if let Some((whole, half)) = halves.iter().find_map(|(h, v)| text.strip_suffix(*h).map(|whole| (whole, *v))) {
            let whole = if whole.is_empty() { Qty::ZERO } else { Qty::parse(whole)? };
            return Some(whole + Qty::parse(half)?);
        }
        match text.split_once('/') {
            Some((over, under)) => {
                let (over, under) = (Qty::parse(over)?.as_f64(), Qty::parse(under)?.as_f64());
                if under > 0.0 { Qty::of_f64(over / under) } else { None }
            }
            None => Qty::parse(text),
        }
    };
    value(number).filter(|q| *q > Qty::ZERO).map(|q| (q, word))
}

/// A unit's word, its plural and its case aside: "Comprimés" is "comprime".
fn unit_word(word: &str) -> String {
    let folded: String = crate::text::fold(word.trim().trim_end_matches(['.', ',', ';'])).into_iter().collect();
    let folded = folded.to_lowercase();
    folded.strip_suffix('s').or_else(|| folded.strip_suffix('x')).unwrap_or(&folded).to_string()
}

/// How many units of `supply` one take of `medicine` uses: `per_take` when
/// said; else the number its amount starts with, when the word after it is
/// the supply's unit, plural aside (« 2 comprimés » is 2, « ½ comprimé » a
/// half), or when no word follows it; else 1 (« 75 µg » is a strength).
/// `time`: the take's, for a medicine whose takes differ; none: its usual amount.
pub fn per_take_of(supply: &Supply, medicine: &Medicine, time: Option<Time>) -> Qty {
    if let Some(said) = supply.per_take {
        return said;
    }
    let amount = match (time, &medicine.schedule) {
        (Some(time), Schedule::Day { .. }) => medicine.amount_at(time),
        (None, Schedule::Day { .. }) => medicine.usual(),
        _ => medicine.dose.clone(),
    };
    match leading_number(&amount) {
        Some((number, word)) if word.is_empty() || (!supply.unit.trim().is_empty() && unit_word(&word) == unit_word(&supply.unit)) => number,
        _ => Qty::whole(1),
    }
}

// ---------------------------------------------------------------- the stock follows the doses

/// When a dose leaves its stock (the preset K.7's parameter `counts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counts {
    /// When it falls due; said not taken, its units come back.
    Due,
    /// Only once it is marked taken.
    Taken,
}

impl Counts {
    /// "due", "taken"; any other word: due, the shipped one.
    pub fn of(word: &str) -> Counts {
        if word.trim() == "taken" { Counts::Taken } else { Counts::Due }
    }
}

/// The id of a dose's line: of a medicine at set times, from its id, the
/// dose's day and its rank among that day's takes, never its time (a take
/// moved from 08:00 to 09:00 during the day counts once); of a medicine
/// every few hours, from the dose's key, since only a mark makes its dose a fact.
pub fn dose_line_id(medicine: &str, day: Date, rank: usize) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("dose\n{medicine}\n{day}\n{rank}"))
}

fn marked_line_id(key: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("dose\n{key}"))
}

/// A line the doses ask for, and whether an answer read here says it (a
/// fact, written over any device's line) or only the plan does (written
/// where there is no line, or over this device's own).
struct Asked {
    line: Move,
    firm: bool,
}

fn asked(health: &Health, state: &HealthState, records: &DoseRecords, supply: &Supply, counts: Counts, now: &Zoned) -> Vec<Asked> {
    let stamp = now.timestamp().as_second();
    let oldest = stamp - crate::doses::KEPT_DAYS * 86_400;
    let (Some(medicine), Some(since)) = (health.medicines.iter().find(|m| m.id == supply.medicine), supply.medicine_since) else { return Vec::new() };
    let used = |id: String, quantity: Qty, on: i64| Move { id, at: stamp, on: Some(on), supply: supply.id.clone(), kind: Kind::Used, quantity, ..Move::default() };
    let mut out = Vec::new();
    if matches!(medicine.schedule, Schedule::Hours { .. }) {
        // Each take moves the next: only a dose marked taken is a fact.
        let mine = |key: &str| key.rsplit_once('@').filter(|(id, _)| *id == medicine.id).and_then(|(_, due)| due.parse::<i64>().ok());
        let keys: BTreeSet<&String> = records.dose.keys().chain(state.taken.keys()).chain(state.not_taken.keys()).collect();
        for key in keys {
            let Some(due) = mine(key).filter(|due| *due > since && *due >= oldest && *due <= stamp) else { continue };
            let line = match crate::doses::answered(key, state, records) {
                Answered::Taken(given) => used(marked_line_id(key), per_take_of(supply, medicine, None), given.at),
                _ => used(marked_line_id(key), Qty::ZERO, due),
            };
            out.push(Asked { firm: !line.quantity.is_zero(), line });
        }
        return out;
    }
    if medicine.paused {
        return out;
    }
    let zone = now.time_zone();
    let Ok(start) = now.checked_sub(Span::new().days(crate::doses::KEPT_DAYS + 1)) else { return out };
    let Ok(end) = now.checked_add(Span::new().seconds(1)) else { return out };
    let takes = medicine.takes();
    for dose in health.doses(&start, &end).into_iter().filter(|d| d.medicine == medicine.id) {
        let due = dose.at.timestamp().as_second();
        if due <= since || due < oldest {
            continue;
        }
        // Its take, by the clock time its key holds: its day and rank name its line, its amount says what it uses.
        let set = dose.key.rsplit_once('@').and_then(|(_, at)| at.parse::<i64>().ok()).and_then(|at| jiff::Timestamp::from_second(at).ok()).map_or_else(|| dose.at.clone(), |t| t.to_zoned(zone.clone()));
        let clock = format!("{:02}:{:02}", set.hour(), set.minute());
        let rank = takes.iter().position(|t| t.time == clock).unwrap_or_else(|| takes.iter().filter(|t| t.time < clock).count());
        let time = matches!(medicine.schedule, Schedule::Day { .. }).then(|| set.time());
        let id = dose_line_id(&medicine.id, set.date(), rank);
        let quantity = per_take_of(supply, medicine, time);
        let (line, firm) = match (crate::doses::answered(&dose.key, state, records), counts) {
            (Answered::Taken(given), _) => (used(id, quantity, given.at), true),
            (Answered::Skipped(_), _) => (used(id, Qty::ZERO, due), true),
            (Answered::Open | Answered::Differ(_), Counts::Due) => (used(id, quantity, due), false),
            (Answered::Open | Answered::Differ(_), Counts::Taken) => (used(id, Qty::ZERO, due), false),
        };
        out.push(Asked { line, firm });
    }
    out
}

/// The `used` lines the doses of `supply`'s medicine ask for at `now`, one
/// per dose of the last nine days (`doses::KEPT_DAYS`) due after the tie was
/// made (`Supply::medicine_since`), by how each dose reads (`doses::answered`):
///
/// - counted when due (`Counts::Due`): open and past its time, what its take
///   uses, on its due moment; taken, the same on when it was taken; said not
///   taken, 0 (its units come back); answers that differ, as open;
/// - counted when taken (`Counts::Taken`): taken, what its take uses; else 0;
/// - a medicine every few hours, by its marks only, either way;
/// - a medicine paused, past its last day, or tied with no moment: none.
///
/// Pure: nothing read but what is given, nothing written. A line at 0 for a
/// dose that never had one is not written (`settle`).
pub fn wanted(health: &Health, state: &HealthState, records: &DoseRecords, supply: &Supply, counts: Counts, now: &Zoned) -> Vec<Move> {
    asked(health, state, records, supply, counts, now).into_iter().map(|a| a.line).collect()
}

/// The health list at `root` made to say what the doses say (`wanted`), this
/// device writing only in its own file of movements: what is missing or
/// differs, each id once on every device (the latest word wins,
/// `supplies::latest`). A line that only the plan asks for (its dose not
/// answered as far as read here) is never written over another device's
/// word: that device may hold an answer this one has not read yet, and
/// writes its own again when it differs; a line an answer asks for is. Run
/// after each health minute on a computer, at each dose's alarm and
/// background step on a phone. `counts` none (the preset off): nothing is
/// written, the stock moves by « Reçu… » and « Recompter… » alone. Returns
/// the lines written.
pub fn settle(root: &Path, device: &str, health: &Health, state: &HealthState, records: &DoseRecords, counts: Option<Counts>, now: &Zoned) -> Result<Vec<Move>, String> {
    let Some(counts) = counts else { return Ok(Vec::new()) };
    if !health.medicines.iter().any(|m| !m.id.is_empty()) {
        return Ok(Vec::new());
    }
    // No health list on this device (none made yet, or Health switched off): nothing to follow.
    if !root.present_dir() {
        return Ok(Vec::new());
    }
    let list = List::load(root)?;
    let tied: Vec<&Supply> = list.supplies.iter().filter(|s| !s.medicine.is_empty() && !s.archived).collect();
    if tied.is_empty() {
        return Ok(Vec::new());
    }
    let moves = supplies::read_moves(root, device);
    if moves.own_unreadable {
        return Err(format!("{}: unreadable", supplies::moves_dir(root).join(supplies::device_file(device)).display()));
    }
    let latest = supplies::latest(&moves.lines);
    let own = supplies::device_file(device);
    let own = own.trim_end_matches(".toml");
    let mut lines = Vec::new();
    let mut seen = BTreeSet::new();
    for supply in tied {
        // One supply per medicine: a second one a hand tied is not lowered too.
        if !seen.insert(supply.medicine.as_str()) {
            continue;
        }
        for Asked { line, firm } in asked(health, state, records, supply, counts, now) {
            match latest.get(&line.id) {
                None if line.quantity.is_zero() => {}
                None => lines.push(line),
                Some(there) if there.quantity == line.quantity && (line.quantity.is_zero() || there.when() == line.when()) && there.supply == line.supply => {}
                Some(there) if firm || there.device == own => lines.push(line),
                Some(_) => {}
            }
        }
    }
    supplies::record(root, device, &lines, &[])?;
    Ok(lines)
}

// ---------------------------------------------------------------- doses left

/// How far the planned doses are walked to find the day the stock ends: two years.
const WALK_DAYS: i64 = 730;

/// What is left of a medicine's stock, worked out when shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Left {
    /// What the boxes hold, expired boxes left out.
    pub units: Qty,
    /// Full boxes among them…
    pub full: i64,
    /// …and the units of started ones (every unit, where no box says its size).
    pub loose: Qty,
    /// The planned doses the stock covers, from now on.
    pub doses: i64,
    /// The day of the last dose covered, "2027-02-14"; "" when none is known
    /// (paused, nothing planned, or covered for more than two years).
    pub until: String,
    /// A medicine every few hours: its doses follow each take, so the count
    /// and the day are « about ».
    pub about: bool,
    /// The stock is reckoned at nothing while its doses go on: to count again.
    pub recount: bool,
    /// Its medicine is paused: `doses` is the units by the usual take, no day.
    pub paused: bool,
    /// Boxes past their expiry that still hold something: said apart.
    pub expired: i64,
    /// What one take uses, as reckoned (`per_take_of`, the usual amount): the card says it, to be put right there.
    pub per_take: Qty,
    /// It goes down at each take marked, not when a dose falls due (a medicine every few hours).
    pub by_marks: bool,
}

/// What is left of `supply` at `now`, from its boxes as they stand (`lots`:
/// `supplies::lots`, the empty ones left out or not) and its medicine's
/// planned doses walked forward, each using its own take's units, a box
/// counting only until its expiry day. Pure.
pub fn left(health: &Health, supply: &Supply, lots: &[Lot], now: &Zoned) -> Left {
    let today = now.date().to_string();
    let live = |lot: &&Lot| lot.quantity > Qty::ZERO && (lot.item.expiry.is_empty() || lot.item.expiry >= today);
    let mut out = Left { expired: lots.iter().filter(|l| l.quantity > Qty::ZERO && !l.item.expiry.is_empty() && l.item.expiry < today).count() as i64, ..Left::default() };
    for lot in lots.iter().filter(live) {
        out.units = out.units + lot.quantity;
        match lot.item.full.or(supply.per_pack).filter(|full| *full > Qty::ZERO) {
            Some(full) => {
                let boxes = (lot.quantity.as_f64() / full.as_f64() + 1e-9).floor() as i64;
                out.full += boxes;
                out.loose = out.loose + (lot.quantity - full.times(boxes));
            }
            None => out.loose = out.loose + lot.quantity,
        }
    }
    let Some(medicine) = health.medicines.iter().find(|m| m.id == supply.medicine) else { return out };
    let usual = per_take_of(supply, medicine, None);
    out.per_take = usual;
    out.by_marks = matches!(medicine.schedule, Schedule::Hours { .. });
    out.about = out.by_marks;
    let by_usual = |units: Qty| if usual > Qty::ZERO { (units.as_f64() / usual.as_f64() + 1e-9).floor() as i64 } else { 0 };
    if medicine.paused {
        out.paused = true;
        out.doses = by_usual(out.units);
        return out;
    }
    // The medicine alone, at its clock times: the day a dose falls on is what is asked, and a
    // meal moves a dose within its day.
    let alone = Health { medicines: vec![medicine.clone()], ..Health::default() };
    let mut boxes: Vec<Lot> = lots.iter().filter(live).cloned().collect();
    boxes.sort_by_key(Lot::order_key);
    let mut from = now.clone();
    let mut planned = false;
    let mut walked = 0;
    'walk: while walked < WALK_DAYS {
        let Ok(to) = from.checked_add(Span::new().days(30)) else { break };
        for dose in alone.doses(&from, &to) {
            planned = true;
            let day = dose.at.date().to_string();
            let time = matches!(medicine.schedule, Schedule::Day { .. }).then(|| dose.at.time());
            let mut needed = per_take_of(supply, medicine, time);
            let there: Qty = boxes.iter().filter(|l| l.item.expiry.is_empty() || l.item.expiry >= day).map(|l| l.quantity).sum();
            if needed <= Qty::ZERO || there < needed {
                break 'walk;
            }
            for lot in boxes.iter_mut().filter(|l| l.item.expiry.is_empty() || l.item.expiry >= day) {
                let taken = if lot.quantity < needed { lot.quantity } else { needed };
                lot.quantity = lot.quantity - taken;
                needed = needed - taken;
                if needed <= Qty::ZERO {
                    break;
                }
            }
            out.doses += 1;
            out.until = day;
        }
        from = to;
        walked += 30;
        if walked >= WALK_DAYS {
            // Covered for more than two years: no day is said, the count is the units by the usual take.
            out.until.clear();
            out.doses = by_usual(out.units);
        }
    }
    out.recount = planned && out.units <= Qty::ZERO;
    out
}

/// A stock in boxes and units: « 2 boîtes et 12 comprimés » (full boxes,
/// then the units of started ones), « 3 boîtes », « 12 comprimés ».
pub fn stock_words(left: &Left, unit: &str, tr: &crate::i18n::Translator) -> String {
    let units = supplies::amount(left.loose, unit, tr);
    let mut args = crate::i18n::args();
    args.set("boxes", left.full);
    args.set("units", units.clone());
    match (left.full > 0, left.loose > Qty::ZERO) {
        (true, true) => tr.text("supplies-boxes-and-units", Some(&args)),
        (true, false) => tr.text("supplies-boxes", Some(&args)),
        _ => units,
    }
}

/// What is left, in a line: « 42 comprimés · 42 prises · jusqu’au 14
/// février »; « environ » for a medicine every few hours, « en pause » for
/// one paused, « à recompter » for a stock reckoned at nothing while its
/// doses go on. No colour, no count of days.
pub fn left_words(left: &Left, unit: &str, tr: &crate::i18n::Translator) -> String {
    if left.recount {
        return tr.text("supplies-to-recount", None);
    }
    format!("{} · {}", supplies::amount(left.units, unit, tr), doses_words(left, tr))
}

/// The doses left alone: « 42 prises · jusqu’au 14 février », « environ 42
/// prises », « 42 prises · en pause »; « à recompter » for a stock reckoned
/// at nothing while its doses go on.
pub fn doses_words(left: &Left, tr: &crate::i18n::Translator) -> String {
    if left.recount {
        return tr.text("supplies-to-recount", None);
    }
    let mut args = crate::i18n::args();
    args.set("doses", left.doses);
    let day = left.until.parse::<Date>().ok();
    if let Some(day) = day {
        args.set("day", tr.day_month(day));
    }
    let doses = match (left.paused, left.about, day.is_some()) {
        (true, _, _) => tr.text("supplies-doses-paused", Some(&args)),
        (false, true, true) => tr.text("supplies-doses-about", Some(&args)),
        (false, true, false) => tr.text("supplies-doses-about-only", Some(&args)),
        (false, false, true) => tr.text("supplies-doses-left", Some(&args)),
        (false, false, false) => tr.text("supplies-doses-only", Some(&args)),
    };
    doses
}

/// What a medicine's card says of its stock, each a line of its own, ""
/// for a line that is not shown: the stock in boxes and units, the doses
/// left and the day it ends, the boxes past their date, and that it goes
/// down only at each take marked (a medicine every few hours).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CardLeft {
    pub words: String,
    pub doses: String,
    pub expired: String,
    pub note: String,
}

/// `CardLeft` of what is left.
pub fn card_left(left: &Left, unit: &str, tr: &crate::i18n::Translator) -> CardLeft {
    let mut args = crate::i18n::args();
    args.set("boxes", left.expired);
    CardLeft {
        words: stock_words(left, unit, tr),
        doses: doses_words(left, tr),
        expired: if left.expired > 0 { tr.text("supplies-boxes-expired", Some(&args)) } else { String::new() },
        note: if left.by_marks { tr.text("supplies-lowers-at-marks", None) } else { String::new() },
    }
}

/// One box's row: « 12 sur 30 · périme le 31 mars 2028 · lot AB12 »; a box
/// that does not say its size, its units alone. The serial is not in it: it
/// shows only in the row's details.
pub fn box_words(lot: &Lot, unit: &str, tr: &crate::i18n::Translator) -> String {
    let mut parts = Vec::new();
    match lot.item.full {
        Some(full) => {
            let mut args = crate::i18n::args();
            args.set("left", lot.quantity.shown(tr));
            args.set("full", full.shown(tr));
            parts.push(tr.text("supplies-box-of", Some(&args)));
        }
        None => parts.push(supplies::amount(lot.quantity, unit, tr)),
    }
    if let Ok(day) = lot.item.expiry.parse::<Date>() {
        let mut args = crate::i18n::args();
        args.set("day", tr.day(day));
        parts.push(tr.text("supplies-box-expires", Some(&args)));
    }
    if !lot.item.batch.is_empty() {
        let mut args = crate::i18n::args();
        args.set("batch", lot.item.batch.clone());
        parts.push(tr.text("supplies-item-batch", Some(&args)));
    }
    parts.join(" · ")
}

/// What a medicine's supply says on its card and in its medicine's line, in
/// one reading of the list at `root`: the boxes as they stand, what is left,
/// and the words. None when the list or the movements do not read.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Shown {
    pub supply: String,
    pub left: Left,
    /// « 2 boîtes et 12 comprimés ».
    pub stock: String,
    /// « 42 comprimés · 42 prises · jusqu’au 14 février ».
    pub words: String,
    /// Each box that holds something, the first taken first: its item's id, its row's words, its serial.
    pub boxes: Vec<BoxShown>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BoxShown {
    pub id: String,
    pub words: String,
    pub quantity: Qty,
    pub full: Option<Qty>,
    pub serial: String,
    pub expired: bool,
}

/// `Shown` for `supply`, from every device's movements already read (`latest`: `supplies::latest`).
pub fn shown(health: &Health, supply: &Supply, latest: &BTreeMap<String, Move>, now: &Zoned, tr: &crate::i18n::Translator) -> Shown {
    let lots = supplies::lots(supply, &supplies::lines_of(latest, &supply.id), false);
    let left = left(health, supply, &lots, now);
    let today = now.date().to_string();
    let boxes = lots.iter().map(|lot| BoxShown { id: lot.item.id.clone(), words: box_words(lot, &supply.unit, tr), quantity: lot.quantity, full: lot.item.full, serial: lot.item.serial.clone(), expired: !lot.item.expiry.is_empty() && lot.item.expiry < today }).collect();
    Shown { supply: supply.id.clone(), stock: stock_words(&left, &supply.unit, tr), words: left_words(&left, &supply.unit, tr), left, boxes }
}

/// The preset K.1: a prescription ending soon makes « Doctor: renew the
/// prescription for … » (`[presets.prescription-renewal]`, its `days`: 14).
pub const RENEWAL: &str = "prescription-renewal";
/// K.2: a prescription's medicines running out by its rhythm make
/// « Pharmacy: … » (`days`: 2), while none of them is counted.
pub const REFILL_BY_RHYTHM: &str = "pharmacy-by-rhythm";
/// K.3: the stock of a medicine with prescription ending soon makes
/// « Pharmacy: … » while the prescription is valid (`days`: 7).
pub const REFILL_BY_STOCK: &str = "pharmacy-by-stock";
/// K.4: the same stock, the prescription ended or ending first, makes the
/// renewal of K.1, one task for both (`days`: 7).
pub const RENEWAL_BY_STOCK: &str = "prescription-renewal-by-stock";
/// K.7: a dose takes its units out of its medicine's stock (`counts`:
/// "due", when it falls due, or "taken", once it is marked).
pub const STOCK_FOLLOWS_DOSES: &str = "medicine-stock-follows-doses";
/// K.8: the stock of a medicine bought without prescription ending within
/// `days` (7) plus its own days ahead makes « Pharmacy: … ».
pub const REFILL_FREE: &str = "pharmacy-without-prescription";

/// The health presets, in their order on the Rules page: each run by this
/// module, its switch and its numbers its own (`[presets.<id>]`).
pub const PRESETS: [&str; 6] = [RENEWAL, REFILL_BY_RHYTHM, REFILL_BY_STOCK, RENEWAL_BY_STOCK, STOCK_FOLLOWS_DOSES, REFILL_FREE];

/// The health presets as the settings say them: each number of days, none
/// for a preset turned off; `counts`, none when the stock does not follow the doses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presets {
    pub renewal: Option<i64>,
    pub refill_by_rhythm: Option<i64>,
    pub refill_by_stock: Option<i64>,
    pub renewal_by_stock: Option<i64>,
    pub refill_free: Option<i64>,
    pub counts: Option<Counts>,
}

impl Presets {
    /// As Sioul ships them: all on, 14, 2, 7, 7 and 7 days, a dose counted when it falls due.
    pub fn shipped() -> Presets {
        Presets { renewal: Some(14), refill_by_rhythm: Some(2), refill_by_stock: Some(7), renewal_by_stock: Some(7), refill_free: Some(7), counts: Some(Counts::Due) }
    }

    /// As `config` says them (`[presets.<id>] on`, on unless said;
    /// `[presets.<id>.params] days`, or `counts`): off means off.
    pub fn of(config: &crate::config::Config) -> Presets {
        use crate::wiring::call::{preset_on, preset_settings};
        let shipped = Presets::shipped();
        let days = |id: &str, shipped: Option<i64>| -> Option<i64> {
            if !preset_on(config, id) {
                return None;
            }
            preset_settings(config, id).params.get("days").and_then(|v| v.trim().parse::<i64>().ok()).filter(|days| (0..=366).contains(days)).or(shipped)
        };
        Presets {
            renewal: days(RENEWAL, shipped.renewal),
            refill_by_rhythm: days(REFILL_BY_RHYTHM, shipped.refill_by_rhythm),
            refill_by_stock: days(REFILL_BY_STOCK, shipped.refill_by_stock),
            renewal_by_stock: days(RENEWAL_BY_STOCK, shipped.renewal_by_stock),
            refill_free: days(REFILL_FREE, shipped.refill_free),
            counts: preset_on(config, STOCK_FOLLOWS_DOSES).then(|| Counts::of(preset_settings(config, STOCK_FOLLOWS_DOSES).params.get("counts").map_or("", String::as_str))),
        }
    }
}

/// A medicine's stock as the errands read it (`stocks`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StockOf {
    pub supply: String,
    pub medicine: String,
    /// When its latest count or arrival happened (Unix seconds); none: never
    /// counted, nothing says when it ends.
    pub counted: Option<i64>,
    /// The day of the last dose it covers; today for one that no longer
    /// covers a dose. None: not known (never counted, to count again,
    /// paused, nothing planned, or covered for more than two years).
    pub ends: Option<Date>,
    /// Its usual order, in words (« 3 boxes »): the errand's note. "" none said.
    pub order: String,
}

/// Each medicine's stock in the health list (`list`, with every device's
/// movements read, `latest`: `supplies::latest`), for `errands`.
pub fn stocks(health: &Health, list: &List, latest: &BTreeMap<String, Move>, now: &Zoned, tr: &crate::i18n::Translator) -> Vec<StockOf> {
    let today = now.date();
    list.supplies
        .iter()
        .filter(|s| !s.medicine.is_empty() && !s.archived)
        .map(|supply| {
            let lines = supplies::lines_of(latest, &supply.id);
            let counted = lines.iter().filter(|m| matches!(m.kind, Kind::Count | Kind::Received)).map(|m| m.when()).max();
            let left = left(health, supply, &supplies::lots(supply, &lines, false), now);
            let medicine = health.medicines.iter().find(|m| m.id == supply.medicine);
            let going = medicine.is_some_and(|m| !m.paused && m.until.is_none_or(|until| until >= today));
            let ends = match (counted, going) {
                (Some(_), true) if !left.recount => match left.until.parse::<Date>() {
                    Ok(day) => Some(day),
                    // Not one dose covered, or covered for more than two years.
                    Err(_) => (left.doses == 0).then_some(today),
                },
                _ => None,
            };
            let order = match (supply.bought_by.filter(|q| *q > Qty::ZERO), supply.per_pack.filter(|q| *q > Qty::ZERO)) {
                (Some(order), Some(pack)) => {
                    let boxes = (order.as_f64() / pack.as_f64() + 1e-9).floor() as i64;
                    stock_words(&Left { full: boxes, loose: order - pack.times(boxes), ..Left::default() }, &supply.unit, tr)
                }
                (Some(order), None) => supplies::amount(order, &supply.unit, tr),
                _ => String::new(),
            };
            StockOf { supply: supply.id.clone(), medicine: supply.medicine.clone(), counted, ends, order }
        })
        .collect()
}

/// The pharmacy and the doctor, as errands, from the prescriptions' dates
/// and the medicines' stocks: what the health minute makes tasks from, in
/// place of `Health::errands`, which reads the dates alone.
///
/// | The medicine | Its stock | Pharmacy | Renewal |
/// |---|---|---|---|
/// | without prescription | counted | when it ends within `refill_free` days plus its days ahead | none |
/// | without prescription | not counted | none: nothing says when | none |
/// | with prescription | counted | when it ends within `refill_by_stock` days, the prescription valid until then | by its date; and when the stock ends within `renewal_by_stock` days, the prescription ended or ending first: one task, the date's own key |
/// | with prescription | not counted, or to count again | by the prescription's rhythm, as `Health::errands` | by its date |
/// | paused, or past its last day | any | none | by its date |
///
/// A prescription whose medicines all have a counted stock makes no pharmacy
/// errand by its rhythm; one with some counted and some not makes it, and a
/// counted stock's own errand only when that stock ends before the rhythm's
/// errand would begin. Several medicines of one prescription running low
/// make one errand, titled by the prescription, its note listing them.
///
/// Keys, so that nothing is made twice: by date as ever (`refill:<p>:<day>`,
/// `renew:<p>:<until>`); by stock `stock:<supply>:<when of its latest count
/// or arrival>`, once per count or arrival. `made` says which keys have
/// their task already (`HealthState::errands`): an errand by stock made
/// already is left out, and what joins it later is an errand of its own;
/// `Errand::also` holds the other keys one task stands for, to be recorded
/// with it. Pure. `extras` says which medicine needs a prescription and how
/// many days ahead one bought freely is kept.
pub fn errands(health: &Health, extras: &Extras, stocks: &[StockOf], presets: &Presets, made: &dyn Fn(&str) -> bool, today: Date) -> Vec<Errand> {
    let days = |n: i64| Span::new().days(n);
    let stock_of = |medicine: &str| stocks.iter().find(|s| s.medicine == medicine);
    let going = |m: &&Medicine| !m.paused && m.until.is_none_or(|until| until >= today);
    let name_of = |m: &Medicine| if m.name.trim().is_empty() { m.id.clone() } else { m.name.clone() };
    let note_of = |m: &Medicine, stock: &StockOf| if stock.order.is_empty() { name_of(m) } else { format!("{} · {}", name_of(m), stock.order) };
    let mut out: Vec<Errand> = Vec::new();
    for p in &health.prescriptions {
        let tied: Vec<&Medicine> = health.medicines.iter().filter(|m| m.prescription.as_deref() == Some(p.id.as_str())).collect();
        let needing: Vec<&Medicine> = tied.iter().copied().filter(|m| extras.needs_prescription(m)).collect();
        let live: Vec<&Medicine> = needing.iter().copied().filter(going).collect();
        // By its date: for a prescription some medicine needs, or one no medicine is tied to (as before the ties).
        let wanted = tied.is_empty() || !needing.is_empty();
        if let (Some(before), Some(until), true) = (presets.renewal, p.until, wanted) {
            let day = until.checked_sub(days(before)).unwrap_or(until);
            out.push(Errand { key: format!("renew:{}:{until}", p.id), prescription: p.id.clone(), kind: ErrandKind::Renew, day, title: p.title.clone(), ..Errand::default() });
        }
        // By its rhythm: unless every medicine that needs it is counted, or none is taken now.
        let is_counted = |m: &&Medicine| stock_of(&m.id).is_some_and(|s| s.ends.is_some());
        let by_rhythm = tied.is_empty() || (!live.is_empty() && !live.iter().all(is_counted));
        let mut rhythm_from: Option<Date> = None;
        if let (Some(before), Some(every), Some(last), true) = (presets.refill_by_rhythm, p.refill_days, p.last_refill, by_rhythm)
            && let Ok(out_of) = last.checked_add(days(i64::from(every)))
            && p.until.is_none_or(|until| out_of <= until)
        {
            let day = out_of.checked_sub(days(before)).unwrap_or(out_of);
            rhythm_from = Some(day);
            out.push(Errand { key: format!("refill:{}:{}", p.id, out_of), prescription: p.id.clone(), kind: ErrandKind::Refill, day, title: p.title.clone(), ..Errand::default() });
        }
        // By stock: each counted medicine, its stock ending soon.
        let mut low: Vec<(Date, &Medicine, &StockOf, String)> = Vec::new();
        for m in &live {
            let Some((stock, ends, counted)) = stock_of(&m.id).and_then(|s| Some((s, s.ends?, s.counted?))) else { continue };
            if rhythm_from.is_some_and(|from| ends >= from) {
                continue;
            }
            let valid = p.until.is_none_or(|until| until >= ends);
            if let (true, Some(within)) = (valid, presets.refill_by_stock)
                && ends <= today.checked_add(days(within)).unwrap_or(today)
            {
                let key = format!("stock:{}:{counted}", stock.supply);
                if !made(&key) {
                    low.push((ends.checked_sub(days(within)).unwrap_or(ends), m, stock, key));
                }
            } else if let (false, Some(within), Some(until)) = (valid, presets.renewal_by_stock, p.until)
                && ends <= today.checked_add(days(within)).unwrap_or(today)
            {
                // The pharmacy could not serve it: the renewal, its own key, from the earlier of the two days.
                let day = ends.checked_sub(days(within)).unwrap_or(ends);
                let key = format!("renew:{}:{until}", p.id);
                match out.iter_mut().find(|e| e.key == key) {
                    Some(there) => there.day = there.day.min(day),
                    None => out.push(Errand { key, prescription: p.id.clone(), kind: ErrandKind::Renew, day, title: p.title.clone(), ..Errand::default() }),
                }
            }
        }
        low.sort_by(|a, b| (a.0, &a.3).cmp(&(b.0, &b.3)));
        if let Some((day, _, stock, key)) = low.first() {
            let note = if low.len() == 1 && tied.len() == 1 { stock.order.clone() } else { low.iter().map(|(_, m, stock, _)| note_of(m, stock)).collect::<Vec<_>>().join("\n") };
            out.push(Errand { key: key.clone(), prescription: p.id.clone(), kind: ErrandKind::Refill, day: *day, title: p.title.clone(), note, supply: stock.supply.clone(), also: low.iter().skip(1).map(|l| l.3.clone()).collect() });
        }
    }
    // Bought freely, or on a prescription not kept here: by stock alone.
    let held = |m: &&Medicine| m.prescription.as_deref().is_some_and(|id| health.prescriptions.iter().any(|p| p.id == id)) && extras.needs_prescription(m);
    for m in health.medicines.iter().filter(going).filter(|m| !held(m)) {
        let needs = extras.needs_prescription(m);
        let Some(within) = (if needs { presets.refill_by_stock } else { presets.refill_free.map(|days| days + i64::from(extras.ahead_days(&m.id))) }) else { continue };
        let Some((stock, ends, counted)) = stock_of(&m.id).and_then(|s| Some((s, s.ends?, s.counted?))) else { continue };
        let key = format!("stock:{}:{counted}", stock.supply);
        if ends <= today.checked_add(days(within)).unwrap_or(today) && !made(&key) {
            out.push(Errand { key, prescription: String::new(), kind: ErrandKind::Refill, day: ends.checked_sub(days(within)).unwrap_or(ends), title: name_of(m), note: stock.order.clone(), supply: stock.supply.clone(), also: Vec::new() });
        }
    }
    out.sort_by(|a, b| (a.day, &a.key).cmp(&(b.day, &b.key)));
    out
}

#[cfg(test)]
#[path = "healthsupplies_tests.rs"]
pub(crate) mod tests;
