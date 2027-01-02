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
//! - **A box past its date** goes back to a pharmacy: `medicine_returns`.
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
    /// folder made when missing), its id unique across both; its id.
    ///
    /// In the plain list the id is made from its name. In the health list
    /// it is drawn (`box-` and sixteen letters and digits) and says nothing
    /// of the name: a supply's id is in its address and stays taken in both
    /// lists, so an id made from a medicine's name would tell an agent kept
    /// out of the person's own health which medicines are kept, by the
    /// number a plain supply of that name would get (review 05, 12).
    pub fn add(&self, health: bool, change: &Change) -> Result<String, Refused> {
        let root = if health { self.health_root.as_deref() } else { self.plain_root.as_deref() }.ok_or_else(|| Refused::new("supplies-unreadable", FOLDER))?;
        if !health {
            return supplies::change_among(root, "", change, &self.ids());
        }
        ensure(root).map_err(|e| Refused::new("supplies-unreadable", e))?;
        if change.name.as_deref().is_none_or(|name| name.trim().is_empty()) {
            return Err(Refused::new("supplies-name-needed", ""));
        }
        supplies::add_as(root, &format!("box-{:016x}", crate::ids::random_u64()), change, &self.ids())
    }

    /// A supply made in the health list for `medicine`, named as it, tied to
    /// it from `now`, `code` its first box's (may be ""); its id. Its unit:
    /// `unit` when one is given; else the word the medicine's own amount
    /// counts ("2 tablets": "tablets", `unit_of`), so that each take uses
    /// what its amount says and never 1 for want of a unit; none when the
    /// amount counts nothing (a strength, "75 µg", or no number). Refused
    /// when the medicine has a supply already.
    pub fn add_for(&self, medicine: &Medicine, code: &str, unit: &str, now: i64) -> Result<String, Refused> {
        self.add_for_box(medicine, code, unit, None, now)
    }

    /// `add_for`, with what the official list says of the box
    /// (`medicine_list::find`): its label as the packaging, and how many a
    /// full box holds, when that count is in the supply's unit. A medicine
    /// whose amount counts something else keeps its own unit, and the count is asked.
    pub fn add_for_box(&self, medicine: &Medicine, code: &str, unit: &str, listed: Option<&crate::medicine_list::Named>, now: i64) -> Result<String, Refused> {
        if let Some(there) = self.of_medicine(&medicine.id) {
            return Err(Refused::new("supplies-medicine-tied", there.name_shown()));
        }
        let unit = if unit.trim().is_empty() { unit_of(medicine).unwrap_or_default() } else { unit.trim().to_string() };
        let mut of_box = listed.map(|l| box_listed(l, &unit)).unwrap_or_default();
        // "1000 mg" a take, of any take, and boxes of 500 mg: a take is not one of what the box counts.
        let amounts = || medicine.takes().into_iter().map(|t| t.amount).chain([amount_of(medicine)]);
        if listed.is_some_and(|l| amounts().any(|amount| !holds_strength(&l.name, &amount))) {
            (of_box.per_pack, of_box.unit) = (None, None);
        }
        let change = Change { name: Some(medicine.short_name()), unit: Some(unit).filter(|u| !u.is_empty()).or(of_box.unit), ean: Some(code.to_string()).filter(|c| !c.trim().is_empty()), medicine: Some(medicine.id.clone()), medicine_since: Some(now), per_pack: of_box.per_pack, packaging: of_box.packaging, ..Change::default() };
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
    supplies::count_whole(root, device, &supply.id, units, now)
}

// ---------------------------------------------------------------- what a take uses

/// The number an amount starts with: "2 tablets" is 2, "½ tablet" a half,
/// "1/2" too, "1,5" one and a half; with the word after it.
fn leading_number(amount: &str) -> Option<(Qty, String)> {
    let amount = amount.trim();
    let halves = [('½', "0.5"), ('¼', "0.25"), ('¾', "0.75"), ('⅓', "0.333333"), ('⅔', "0.666667")];
    let end = amount.char_indices().find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '/') || halves.iter().any(|(h, _)| h == c))).map_or(amount.len(), |(i, _)| i);
    let (number, rest) = amount.split_at(end);
    // No figure: a number in letters, up to ten, in English or in French (« deux comprimés », "two tablets").
    if number.is_empty() {
        let mut words = amount.split_whitespace();
        let number = number_in_letters(words.next().unwrap_or_default())?;
        return Some((Qty::whole(number), counted_word(words.next().unwrap_or_default())));
    }
    let word = counted_word(rest.split_whitespace().next().unwrap_or_default());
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

/// A word folded for comparing: no accent, no case, no punctuation around it.
fn plain_word(word: &str) -> String {
    let folded: String = crate::text::fold(word).into_iter().collect();
    folded.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()).to_string()
}

/// A number in letters, up to ten, in English or in French. « à » is no "a".
fn number_in_letters(word: &str) -> Option<i64> {
    let plain = plain_word(word);
    let said = [
        (1, ["one", "un", "une", "a", "an"].as_slice()),
        (2, ["two", "deux"].as_slice()),
        (3, ["three", "trois"].as_slice()),
        (4, ["four", "quatre"].as_slice()),
        (5, ["five", "cinq"].as_slice()),
        (6, ["six"].as_slice()),
        (7, ["seven", "sept"].as_slice()),
        (8, ["eight", "huit"].as_slice()),
        (9, ["nine", "neuf"].as_slice()),
        (10, ["ten", "dix"].as_slice()),
    ];
    let accented = plain == "a" && word.trim_matches(|c: char| c.is_ascii_punctuation()).to_lowercase() != "a";
    said.iter().find(|(_, words)| !accented && words.contains(&plain.as_str())).map(|(number, _)| *number)
}

/// Whether an amount that starts with 1 says more than one of the thing
/// after its number: « ou » or "or" right after it, or another number
/// (« un à deux comprimés », "1 to 2 tablets") that is no strength, no time and no rhythm
/// (« 3x/jour », "every 8 hrs"), nor what it is taken with (« dans 200 ml d'eau ») or holds
/// (« 1 ampoule de 10 ml »), nor a strength said without its unit, right after the thing
/// (« 1 comprimé 1000 ») or after a name with a capital (« 1 Doliprane effervescent 1000 »; the thing's
/// own, « 1 Comprimé », is none), but for drops, millilitres, units and injections, taken by tens. What stands in brackets says what one is ("one spoon (5 ml)").
fn says_another(amount: &str) -> bool {
    let mut depth = 0;
    let bare: String = amount
        .chars()
        .filter(|c| {
            depth += i32::from(*c == '(');
            let kept = depth <= 0;
            depth -= i32::from(*c == ')');
            kept
        })
        .collect();
    let words: Vec<&str> = bare.split_whitespace().collect();
    if words.get(1).is_some_and(|word| matches!(plain_word(word).as_str(), "ou" | "or")) {
        return true;
    }
    // What a number may count beside the thing taken: a strength, a time of day, how often, how
    // long. What follows a slash says how often ("x/jour", "times/day").
    let beside = |word: &str| {
        let word = word.split_once('/').map_or(word, |(before, _)| before);
        is_strength(word)
            || matches!(
                plain_word(word).as_str(),
                "h" | "hr" | "hrs" | "am" | "pm" | "min" | "mn" | "mins" | "fois" | "times" | "x" | "heure" | "heures" | "hour" | "hours" | "minute" | "minutes" | "jour" | "jours" | "day" | "days" | "semaine" | "semaines" | "week" | "weeks" | "mois" | "month" | "months"
            )
    };
    // What it is taken with, or what one holds: said as such, and never what is counted
    // (« 1 ml à 2 ml », « 1 verre, 2 verres le soir »).
    let liquid = |word: &str| matches!(plain_word(word).as_str(), "ml" | "cl" | "dl" | "l" | "verre" | "verres" | "glass" | "glasses" | "tasse" | "tasses" | "cup" | "cups");
    let thing = words.get(1).copied().unwrap_or_default();
    let taken_with = |i: usize, word: &str| {
        let said = plain_word(words[i - 1]);
        let with = matches!(said.as_str(), "dans" | "avec" | "in" | "with") || (i == 3 && !liquid(thing) && matches!(said.as_str(), "de" | "of"));
        with && liquid(word) && unit_word(&plain_word(word)) != unit_word(&plain_word(thing))
    };
    // Words of a name alone between the first number and this one.
    let named = |i: usize| {
        let name = |word: &&str| word.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '\'' | '’')) && word.starts_with(char::is_alphabetic) && !counts_nothing(word) && !matches!(plain_word(word).as_str(), "puis" | "ensuite" | "then" | "jusqu'a" | "jusqu’a" | "jusque" | "up" | "until" | "plus" | "max" | "maxi" | "maximum" | "augmenter" | "augmentez" | "monter" | "diminuer" | "reduire" | "increase" | "raise" | "reduce" | "decrease");
        let by_tens = |word: &&str| {
            let word = plain_word(word);
            liquid(&word) || matches!(unit_word(&word).as_str(), "goutte" | "gtt" | "gte" | "gtte" | "drop" | "unite" | "unit" | "cc" | "injection" | "piqure" | "stylo" | "pen" | "shot" | "seringue" | "syringe")
        };
        // The thing itself written with a capital is no name.
        let form = matches!(unit_word(&plain_word(thing)).as_str(), "comprime" | "cp" | "cpr" | "gelule" | "capsule" | "cachet" | "pilule" | "tablet" | "pill" | "sachet" | "ampoule" | "dose" | "bouffee" | "puff" | "suppositoire" | "patch" | "cuillere" | "spoon");
        let capital = |from: usize| words[from..i].iter().any(|word| word.starts_with(char::is_uppercase));
        i > 1 && !words[1..i].iter().any(by_tens) && words[1..i].iter().all(name) && (i == 2 || capital(if form { 2 } else { 1 }))
    };
    words.iter().enumerate().skip(1).any(|(i, word)| {
        // The minutes of a time of day (« 8 h 30 »).
        let previous = plain_word(words[i - 1]);
        if previous == "h" {
            return false;
        }
        let next = words.get(i + 1).copied().unwrap_or_default();
        let digits: String = word.trim_start_matches(|c: char| !c.is_alphanumeric()).chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '/')).collect();
        if digits.starts_with(|c: char| c.is_ascii_digit()) {
            let after = word.trim_start_matches(|c: char| !c.is_alphanumeric()).strip_prefix(digits.as_str()).unwrap_or_default();
            let after = after.trim_end_matches([')', ';', '.']);
            let number = digits.trim_end_matches([',', '.', '/']);
            if taken_with(i, if after.is_empty() { next } else { after }) {
                return false;
            }
            return if after.is_empty() {
                // A strength without its unit: no amount of a take right after a name is so large.
                let strength = next.is_empty() && named(i) && number.parse::<u32>().is_ok_and(|n| n >= 20);
                number != "1" && !beside(next) && !strength
            } else {
                !beside(after) && !after.starts_with([':', 'h'])
            };
        }
        number_in_letters(word).is_some_and(|number| number != 1) && !beside(next) && !taken_with(i, next)
    })
}

/// Whether an amount says a half beside its number (« un comprimé et demi »): never half an hour,
/// nor half a glass of water.
fn says_a_half(amount: &str) -> bool {
    let words: Vec<String> = amount.split_whitespace().map(plain_word).collect();
    words.iter().enumerate().skip(1).any(|(i, word)| {
        let of = words[i + 1..].iter().find(|word| !matches!(word.as_str(), "a" | "an" | "de" | "of"));
        matches!(word.as_str(), "demi" | "demie" | "demis" | "half" | "halves") && !of.is_some_and(|of| matches!(of.as_str(), "heure" | "heures" | "hour" | "hours" | "verre" | "glass" | "tasse" | "cup"))
    })
}

/// Whether a word after a number counts nothing: when, how, or a small word
/// of the sentence (« une le matin », "one at noon").
fn counts_nothing(word: &str) -> bool {
    let plain = plain_word(word);
    let known = [
        "a", "to", "ou", "or", "et", "and", "le", "la", "les", "l", "au", "aux", "de", "du", "en", "par", "avec", "avant", "apres", "chaque", "the", "in", "at", "by", "per", "on", "with", "before", "after", "every", "each", "demi", "demie", "half", "fois", "times", "time", "matin", "midi", "soir", "jeun", "morning", "noon", "evening", "night", "seul", "seule", "only",
    ];
    known.contains(&plain.as_str()) || plain.starts_with("l'") || plain.starts_with("l’") || number_in_letters(word).is_some()
}

/// The word after an amount's number, as it counts: "comprimés/jour" and
/// "cp/j" count "comprimés" and "cp" (what follows the slash says how
/// often); "mg/ml" stays whole, a strength (`is_strength`).
fn counted_word(word: &str) -> String {
    match word.split_once('/') {
        Some((counted, _)) if !counted.is_empty() && !is_strength(counted) && counted.chars().next().is_some_and(char::is_alphabetic) => counted.to_string(),
        _ => word.to_string(),
    }
}

/// A unit's word, its plural and its case aside: "Comprimés" is "comprime".
fn unit_word(word: &str) -> String {
    let folded: String = crate::text::fold(word.trim().trim_end_matches(['.', ',', ';'])).into_iter().collect();
    let folded = folded.to_lowercase();
    folded.strip_suffix('s').or_else(|| folded.strip_suffix('x')).unwrap_or(&folded).to_string()
}

/// Whether a word after a number says a strength, not a count: "75 µg",
/// "500 mg", "1000 UI", "2 %", "5 mg/ml".
fn is_strength(word: &str) -> bool {
    let word = word.trim().trim_end_matches(['.', ',', ';']).to_lowercase();
    if word.chars().next().is_none_or(|c| c.is_ascii_digit()) {
        return false;
    }
    // "mg/ml", "UI/ml", "µg/h": a strength by what stands before the slash.
    let word = word.split_once('/').map_or(word.as_str(), |(before, _)| before);
    word.contains('%') || matches!(word, "mg" | "µg" | "μg" | "mcg" | "ug" | "g" | "kg" | "ng" | "ui" | "iu" | "u" | "mui" | "miu" | "mmol" | "µmol" | "meq" | "ppm")
}

/// What the official list says of a box, as a new supply's fields: its label
/// as the packaging; its count as what a full box holds, with its unit, when
/// the supply counts nothing yet (`unit` "") or counts the same.
pub fn box_listed(listed: &crate::medicine_list::Named, unit: &str) -> Change {
    let counted = listed.units().filter(|(_, word)| unit.trim().is_empty() || unit_word(unit) == unit_word(word));
    Change { packaging: Some(listed.label.clone()).filter(|l| !l.is_empty()), per_pack: counted.as_ref().map(|(n, _)| n.to_string()), unit: counted.map(|(_, word)| word), ..Change::default() }
}

/// A medicine's usual amount, in its own words.
fn amount_of(medicine: &Medicine) -> String {
    if matches!(medicine.schedule, Schedule::Day { .. }) { medicine.usual() } else { medicine.dose.clone() }
}

/// Every strength a text says, each its number in its smallest unit and that
/// unit: « 1 000 mg », "1 g" and « 1,0 g » are the same.
fn strengths(text: &str) -> Vec<(i64, String)> {
    let chars: Vec<char> = text.chars().collect();
    let space = |c: char| matches!(c, ' ' | '\u{a0}' | '\u{202f}');
    let (mut out, mut at) = (Vec::new(), 0);
    while at < chars.len() {
        if !chars[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let mut number = String::new();
        while at < chars.len() {
            let thousands = space(chars[at]) && chars.len() > at + 3 && chars[at + 1..at + 4].iter().all(char::is_ascii_digit) && chars.get(at + 4).is_none_or(|c| !c.is_ascii_digit());
            match chars[at] {
                c if c.is_ascii_digit() => number.push(c),
                '.' | ',' if chars.get(at + 1).is_some_and(char::is_ascii_digit) => number.push('.'),
                _ if thousands => {}
                _ => break,
            }
            at += 1;
        }
        while at < chars.len() && space(chars[at]) {
            at += 1;
        }
        let unit: String = chars[at..].iter().take_while(|c| c.is_alphabetic() || **c == '%').collect::<String>().to_lowercase();
        at += unit.chars().count();
        let (times, unit) = match unit.as_str() {
            "kg" => (1e12, "ng"),
            "g" | "gramme" | "grammes" => (1e9, "ng"),
            "mg" | "milligramme" | "milligrammes" => (1e6, "ng"),
            "µg" | "μg" | "mcg" | "ug" | "microgramme" | "microgrammes" => (1e3, "ng"),
            "ng" => (1.0, "ng"),
            "mui" | "miu" => (1e9, "ui"),
            "ui" | "iu" | "u" => (1e3, "ui"),
            other if is_strength(other) => (1e3, other),
            _ => continue,
        };
        if let Ok(value) = number.parse::<f64>() {
            out.push(((value * times).round() as i64, unit.to_string()));
        }
    }
    out
}

/// Whether a medicine named `name` has the strength `amount` says; true when
/// the amount says none (« 2 comprimés », nothing at all).
fn holds_strength(name: &str, amount: &str) -> bool {
    // « 1 000 mg »: the word after the first figures is the rest of the number.
    let figures = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
    let asked = if leading_number(amount).is_some_and(|(_, word)| is_strength(&word) || figures(&word)) { strengths(amount) } else { Vec::new() };
    asked.first().is_none_or(|one| strengths(name).contains(one))
}

/// The word a medicine's own amount counts: "2 tablets" gives "tablets",
/// "½ comprimé" gives "comprimé", "10 ml" gives "ml". None when its usual
/// amount starts with no number, has no word after it, says a strength, or
/// when that word counts nothing (« une le matin »).
pub fn unit_of(medicine: &Medicine) -> Option<String> {
    let (_, word) = leading_number(&amount_of(medicine))?;
    let word = word.trim_end_matches(['.', ',', ';', ':', ')']).trim_start_matches('(').to_string();
    Some(word).filter(|word| !word.is_empty() && !is_strength(word) && !counts_nothing(word) && word.chars().any(char::is_alphabetic))
}

/// What one take of `medicine` uses of `supply`, and whether Sioul
/// understood it or guessed (`PerTake::guessed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerTake {
    pub units: Qty,
    /// The take's amount starts with a number, other than 1, whose word is
    /// neither the supply's unit nor a strength ("2 cp" for a supply in
    /// "comprimés", "2 gélules" for one in "comprimés", "1 1/2 tablet", any
    /// counted word while the supply says no unit): `units` is that number,
    /// a guess, and « Per take » must be asked rather than trusted.
    pub guessed: bool,
}

/// How many units of `supply` one take of `medicine` uses, and whether that
/// is understood:
///
/// - `per_take` when the supply says it;
/// - else the number its amount starts with, when the word after it is the
///   supply's unit, plural aside (« 2 comprimés » is 2, « ½ comprimé » a
///   half), or when no word follows it;
/// - a number in letters up to ten reads as its figure, in English and in
///   French (« deux comprimés », "two tablets", « une cuillère »), and what
///   follows a slash after the counted word says how often, not what
///   (« 2 comprimés/jour », "2 cp/j");
/// - 1 for a strength (« 75 µg », « 5 mg/ml »), for no amount at all, and
///   for the number 1 followed by any word (« 1 gélule », "one spoon");
/// - an amount that says more after its number (« un ou deux comprimés »,
///   « 1 comprimé et demi ») is that number, **guessed**;
/// - else the number itself, or 1 where no number reads (« matin et soir »),
///   **guessed**: never 1 in silence. Taking more
///   out than was swallowed ends the stock early, which is said and put
///   right by a count; taking less out ends it late.
///
/// `time`: the take's, for a medicine whose takes differ; none: its usual amount.
pub fn per_take(supply: &Supply, medicine: &Medicine, time: Option<Time>) -> PerTake {
    if let Some(said) = supply.per_take {
        return PerTake { units: said, guessed: false };
    }
    let amount = match (time, &medicine.schedule) {
        (Some(time), Schedule::Day { .. }) => medicine.amount_at(time),
        (None, Schedule::Day { .. }) => medicine.usual(),
        _ => medicine.dose.clone(),
    };
    let known = |units: Qty| PerTake { units, guessed: false };
    match leading_number(&amount) {
        // More than its first number says: that number at least, and asked.
        Some((number, word)) if !is_strength(&word) && (says_a_half(&amount) || (number == Qty::whole(1) && says_another(&amount))) => PerTake { units: if number > Qty::whole(1) { number } else { Qty::whole(1) }, guessed: true },
        Some((number, word)) if word.is_empty() || (!supply.unit.trim().is_empty() && unit_word(&word) == unit_word(&supply.unit)) => known(number),
        Some((_, word)) if is_strength(&word) => known(Qty::whole(1)),
        Some((number, word)) if number == Qty::whole(1) && word.chars().next().is_some_and(char::is_alphabetic) => known(number),
        Some((number, _)) => PerTake { units: if number > Qty::whole(1) { number } else { Qty::whole(1) }, guessed: true },
        // Words with no number Sioul reads (« matin et soir », "twelve drops"): one, and asked.
        None if amount.chars().any(char::is_alphanumeric) => PerTake { units: Qty::whole(1), guessed: true },
        None => known(Qty::whole(1)),
    }
}

/// `per_take`'s units alone.
pub fn per_take_of(supply: &Supply, medicine: &Medicine, time: Option<Time>) -> Qty {
    per_take(supply, medicine, time).units
}

/// Whether « Per take » must be asked for `supply`: some take of its
/// medicine has an amount Sioul only guessed (`PerTake::guessed`). The
/// card then asks it instead of saying the doses left (`doses_words`), and
/// the errands do not go by this stock (`stocks`).
pub fn per_take_asked(supply: &Supply, medicine: &Medicine) -> bool {
    let each = medicine.takes().iter().filter_map(|take| clock_time(&take.time)).any(|time| per_take(supply, medicine, Some(time)).guessed);
    each || per_take(supply, medicine, None).guessed
}

/// "08:00" as a time.
fn clock_time(text: &str) -> Option<Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    Time::new(hour.trim().parse().ok()?, minute.trim().parse().ok()?, 0, 0).ok()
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

    /// As a plan's note keeps it (`supplies::Plan::counts`): "due", "taken"; none: "off".
    fn word(counts: Option<Counts>) -> &'static str {
        match counts {
            Some(Counts::Due) => "due",
            Some(Counts::Taken) => "taken",
            None => "off",
        }
    }

    /// From a plan's note: none for "off" and for a note that says nothing.
    fn kept(word: &str) -> Option<Counts> {
        match word.trim() {
            "due" => Some(Counts::Due),
            "taken" => Some(Counts::Taken),
            _ => None,
        }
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

/// The id of the line of a dose at a set time whose day and rank hold
/// another dose's line since the day's takes were renumbered
/// (`supplies::Plan::renumbered`): from its key, the same on every device.
fn own_line_id(key: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("dose-own\n{key}"))
}

/// A medicine's plan as one word: its times and each take's amount, or its
/// days or hours between two doses, whether it is paused, its last day; and
/// how its doses leave its stock (`counts`; none: they do not). What
/// `settle` compares with what this device saw last (`supplies::Plan`): when
/// it differs, the doses due before that moment never make a new line. The
/// start of a medicine every few hours is left out, since each take moves it.
pub fn plan_print(medicine: &Medicine, counts: Option<Counts>) -> String {
    let schedule = match &medicine.schedule {
        Schedule::Day { .. } => format!("day\n{}", medicine.takes().iter().map(|t| format!("{}={}", t.time, t.amount.trim())).collect::<Vec<_>>().join("\n")),
        Schedule::Days { days, time, from } => format!("days\n{days}\n{}\n{from}\n{}", time.trim(), medicine.dose.trim()),
        Schedule::Hours { hours, .. } => format!("hours\n{hours}\n{}", medicine.dose.trim()),
    };
    let counts = Counts::word(counts);
    let until = medicine.until.map(|day| day.to_string()).unwrap_or_default();
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("plan\n{}\n{schedule}\npaused={}\nuntil={until}\ncounts={counts}", medicine.id, medicine.paused))
}

/// What a plan's note keeps of the medicine itself (`supplies::Plan::medicine`).
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    dose: String,
    schedule: Schedule,
    #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
    until: Option<Date>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    paused: bool,
}

/// A medicine's plan as a note keeps it: its amount, its schedule (the
/// times and each take's amount), its last day and its pause, as the
/// health file writes them; neither its name nor anything else of it.
pub fn plan_kept(medicine: &Medicine) -> String {
    toml::to_string(&Kept { dose: medicine.dose.clone(), schedule: medicine.schedule.clone(), until: medicine.until, paused: medicine.paused }).unwrap_or_default()
}

/// `medicine` as the plan kept in a note (`plan_kept`) had it; none when the note keeps none or it does not read.
fn kept_medicine(medicine: &Medicine, kept: &str) -> Option<Medicine> {
    let kept: Kept = toml::from_str(kept).ok().filter(|_| !kept.trim().is_empty())?;
    Some(Medicine { dose: kept.dose, schedule: kept.schedule, until: kept.until, paused: kept.paused, ..medicine.clone() })
}

/// Whether a change of plan gave the day another number of takes (a take
/// added or removed, or another kind of schedule): the ranks no longer
/// name the same takes, where a take only moved keeps its rank.
fn renumbered(was: &Medicine, is: &Medicine) -> bool {
    std::mem::discriminant(&was.schedule) != std::mem::discriminant(&is.schedule) || was.takes().len() != is.takes().len()
}

/// Whether two moments (Unix seconds) are of the same day in `zone`.
fn same_day(a: i64, b: i64, zone: &jiff::tz::TimeZone) -> bool {
    let day = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    day(a).is_some() && day(a) == day(b)
}

/// The moment a medicine's plan last changed, as `asked` goes by it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Since {
    /// Unix seconds; 0 when no device noted a change.
    pub at: i64,
    /// The latest moment a change gave the day another number of takes
    /// (`supplies::Plan::renumbered`), that change or one before it; 0 none.
    pub renumbered: i64,
}

/// From when the doses of `supply`'s medicine may make a new line with no
/// answer: the latest moment any device read here saw its plan change
/// (`supplies::Plan::since`), and the latest one any of them saw its takes
/// renumbered; 0 when none did.
pub fn plan_since(plans: &[supplies::Plan], supply: &str) -> Since {
    let latest = |of: fn(&supplies::Plan) -> i64| plans.iter().filter(|p| p.supply == supply).map(of).max().unwrap_or(0).max(0);
    Since { at: latest(|p| p.since), renumbered: latest(|p| p.renumbered) }
}

/// When the health file was last written (Unix seconds), where it can be told.
fn health_file_time() -> Option<i64> {
    let written = crate::files::metadata(Health::default_path()).and_then(|m| m.modified()).ok()?;
    written.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// The moment the plan of `supply`'s medicine became the one read now
/// (`print`), for a device whose note (`mine`) holds another: the moment
/// another device noted for this same plan after this device last looked
/// (that device saw the change itself); else, when the medicine itself
/// changed, the moment the health file was last written if that is after
/// this device's note (`written`); else now. Never after now. And whether
/// it is another device's.
fn plan_moment(plans: &[supplies::Plan], own: &str, mine: &supplies::Plan, print: &str, medicine: &Medicine, written: Option<i64>, now: i64) -> (i64, bool) {
    let elsewhere = plans.iter().filter(|p| p.device != own && p.supply == mine.supply && p.print == print).map(|p| p.since).max();
    match elsewhere {
        Some(seen) if seen > mine.since => (seen.min(now), true),
        _ if !mine.medicine.is_empty() && mine.medicine != plan_kept(medicine) => (written.filter(|written| *written > mine.since).map_or(now, |written| written.min(now)), false),
        _ => (now, false),
    }
}

/// The takes of `id` that a change of plan at `since` moved to earlier in
/// their day, past their new time already (09:00 made 08:00, said at
/// 08:30), by the keys the new plan gives them: still to come that day
/// under the plan as it was (`before`), due already under the new one
/// (`after`), at the same rank. Such a dose is due before the change, yet
/// no plan took it out: it makes its line. None when the change gave the
/// day another number of takes: a take added to the hours past is not taken out.
fn moved_earlier(before: &Health, after: &Health, id: &str, since: i64, zone: &jiff::tz::TimeZone) -> BTreeSet<String> {
    let none = BTreeSet::new();
    let of = |health: &'_ Health| health.medicines.iter().find(|m| m.id == id).cloned();
    let (Some(was), Some(is)) = (of(before), of(after)) else { return none };
    if renumbered(&was, &is) {
        return none;
    }
    let Ok(then) = jiff::Timestamp::from_second(since).map(|t| t.to_zoned(zone.clone())) else { return none };
    let Ok(start) = then.start_of_day() else { return none };
    let Ok(end) = start.checked_add(Span::new().days(1)) else { return none };
    // Each dose of the day of the change, with its rank among the day's takes.
    let ranked = |health: &Health, medicine: &Medicine| -> Vec<(usize, String, i64)> {
        let takes = medicine.takes();
        let mut doses = Vec::new();
        for dose in health.doses(&start, &end).into_iter().filter(|d| d.medicine == id) {
            let Ok(set) = jiff::Timestamp::from_second(dose.clock()).map(|t| t.to_zoned(zone.clone())) else { continue };
            if set.date() != then.date() {
                continue;
            }
            let clock = format!("{:02}:{:02}", set.hour(), set.minute());
            let rank = takes.iter().position(|t| t.time == clock).unwrap_or_else(|| takes.iter().filter(|t| t.time < clock).count());
            doses.push((rank, dose.key, dose.at.timestamp().as_second()));
        }
        doses
    };
    let to_come: BTreeSet<usize> = ranked(before, &was).into_iter().filter(|(_, _, due)| *due > since).map(|(rank, ..)| rank).collect();
    ranked(after, &is).into_iter().filter(|(rank, _, due)| *due <= since && to_come.contains(rank)).map(|(_, key, _)| key).collect()
}

/// The lines `asked` that differ from what every device has (`latest`),
/// added to `lines` and to `latest` as this device's, written at `stamp`.
/// A line that only the plan asks for is never written over another
/// device's; a line at 0 for a dose that never had one, only on an answer.
fn put(asked: Vec<Asked>, latest: &mut BTreeMap<String, Move>, lines: &mut Vec<Move>, own: &str, stamp: i64) {
    for Asked { mut line, firm } in asked {
        let write = match latest.get(&line.id) {
            // Said not taken before any line: written at 0, so that its day and rank are held under its key.
            None => firm || !line.quantity.is_zero(),
            // The same word already; a line that would only pass to another key, or learn its answer, is its writer's to write.
            Some(there) if there.quantity == line.quantity && (line.quantity.is_zero() || there.when() == line.when()) && there.supply == line.supply && ((there.dose == line.dose && there.said == line.said) || there.device != own) => false,
            Some(there) => firm || there.device == own,
        };
        if write {
            line.at = stamp;
            line.device = own.to_string();
            lines.retain(|l| l.id != line.id);
            latest.insert(line.id.clone(), line.clone());
            lines.push(line);
        }
    }
}

/// The schedule, the amounts, the pause or the last day of medicines are
/// about to change on this device at `now` (`before` and `after`: the
/// health file around the change; `state` and `records`: the answers as
/// `settle` takes them). Called by the form's save, around the write of the
/// health file. Two things, in this order:
///
/// 1. the doses due until `now` under the plan as it was make their lines
///    (`settle` with `before`), so that none is lost to the change;
/// 2. the new plan is noted with `now` as its moment, in this device's own
///    file of movements, for each supply tied to a medicine that changed:
///    the doses of the new plan due before `now` never make a line by the
///    plan alone (the days of a pause, the takes added to past days).
///
/// `settle` sees such a change by itself at its next run, and then goes by
/// the plan its note kept and by the time the health file was written; this
/// says the exact moment, and catches a pause begun and ended between two
/// runs. Nothing to do where there is no health list. Writes this device's
/// own file of movements alone. Returns the lines written.
pub fn plan_changed(root: &Path, device: &str, before: &Health, after: &Health, state: &HealthState, records: &DoseRecords, counts: Option<Counts>, now: &Zoned) -> Result<Vec<Move>, String> {
    if !root.present_dir() {
        return Ok(Vec::new());
    }
    let mut lines = settle(root, device, before, state, records, counts, now)?;
    let list = List::load(root)?;
    let own = supplies::device_file(device);
    let own = own.trim_end_matches(".toml");
    let stamp = now.timestamp().as_second();
    let noted = supplies::read_moves(root, device).plans;
    let mut seen = BTreeSet::new();
    for supply in list.supplies.iter().filter(|s| !s.medicine.is_empty() && !s.archived) {
        if !seen.insert(supply.medicine.as_str()) {
            continue;
        }
        let of = |health: &'_ Health| health.medicines.iter().find(|m| m.id == supply.medicine).cloned();
        let (was, Some(is)) = (of(before), of(after)) else { continue };
        let print = plan_print(&is, counts);
        if was.as_ref().is_some_and(|was| plan_print(was, counts) == print) {
            continue;
        }
        let plan = supplies::Plan {
            supply: supply.id.clone(),
            print,
            since: stamp,
            medicine: plan_kept(&is),
            counts: Counts::word(counts).to_string(),
            renumbered: if was.as_ref().is_some_and(|was| renumbered(was, &is)) { stamp } else { noted.iter().filter(|p| p.device == own && p.supply == supply.id).map(|p| p.renumbered).max().unwrap_or(0) },
            device: String::new(),
        };
        supplies::note_plan(root, device, &plan)?;
        // A take moved to earlier in the day, past its new time already: its line now, since no later run sees this change.
        let early = if was.is_some() { moved_earlier(before, after, &is.id, stamp, now.time_zone()) } else { BTreeSet::new() };
        if let Some(counts) = counts.filter(|_| !early.is_empty()) {
            let moves = supplies::read_moves(root, device);
            let mut latest = supplies::latest(&moves.lines);
            let mut more = Vec::new();
            put(asked(after, state, records, supply, counts, &latest, plan_since(&moves.plans, &supply.id), &early, now), &mut latest, &mut more, own, stamp);
            supplies::record(root, device, &more, &[])?;
            lines.extend(more);
        }
    }
    Ok(lines)
}

/// A line the doses ask for, and whether an answer read here says it (a
/// fact, written over any device's line) or only the plan does (written
/// where there is no line, or over this device's own).
struct Asked {
    line: Move,
    firm: bool,
}

/// The time a dose's key names (`<medicine>@<Unix seconds>`), when it is a dose of `medicine`.
fn key_time(key: &str, medicine: &str) -> Option<i64> {
    key.rsplit_once('@').filter(|(id, _)| *id == medicine).and_then(|(_, at)| at.parse::<i64>().ok())
}

/// What the doses of `supply`'s medicine ask of its lines at `now`, given
/// the lines as every device has them (`latest`) and the moment its plan
/// last changed (`since`, `plan_since`). Three rules:
///
/// 1. **A line once written follows its own key.** Each dose's line holds
///    the key it was written for (`Move::dose`) and what its take used then
///    (`Move::per`). It is read again under that key alone, whatever the
///    medicine's schedule, amounts, pause or the clock's zone became since:
///    taken, what its take used, on when it was taken; said not taken, 0;
///    open, what it used (counted when due) or 0 (counted when taken). So a
///    dose lowered from two tablets to one, a take moved, a pause ended or a
///    journey never rewrite the past days.
///    A line written while only the plan said it (`Move::said` empty), for
///    a dose due before the plan last changed, moves on an answer alone:
///    the way doses are counted switched from « when due » to « when taken »
///    gives nothing back. A line written from an answer and read open a
///    week later is left as written: the mark of an older Sioul is dropped
///    then (the save of the health state), not taken back.
/// 2. **Today's line may follow its take.** A take moved during its day
///    keeps its day and its rank, so its line: the line passes to the new
///    key when its own is no longer in the schedule, and either nothing
///    answers the old key or an answer is found under the new one (a mark
///    carried to the new time). A past day's line passes the same way, on
///    an answer only, to the key its day and rank have now. Not when the
///    change gave the day another number of takes (`Since::renumbered`): a
///    line written before it is its own dose's, and a dose due after it
///    whose rank holds such a line gets a line of its own (`own_line_id`).
///    A dose of another past day whose rank holds another take's line gets
///    one on an answer only: a journey makes the keys fall so.
/// 3. **A new line** is written only for a dose due after the tie
///    (`Supply::medicine_since`), whose day and rank have no line and whose
///    key no line holds: by the plan alone when it fell due after the plan
///    last changed (`since`); on an answer, whenever it fell due; and a
///    take moved to earlier in its day, past its new time already
///    (`early`, `moved_earlier`), at the run that sees the change.
///
/// A dose whose clock time is nine days old less an hour is final: its
/// answers are about to be dropped (`doses::KEPT_DAYS`), and reading it then
/// would take a dose said not taken for one that is open.
fn asked(health: &Health, state: &HealthState, records: &DoseRecords, supply: &Supply, counts: Counts, latest: &BTreeMap<String, Move>, since: Since, early: &BTreeSet<String>, now: &Zoned) -> Vec<Asked> {
    let stamp = now.timestamp().as_second();
    // Final from an hour before its answers may go.
    let oldest = stamp - crate::doses::KEPT_DAYS * 86_400 + 3600;
    let Some(tied) = supply.medicine_since else { return Vec::new() };
    let medicine = health.medicines.iter().find(|m| m.id == supply.medicine);
    let hourly = medicine.is_some_and(|m| matches!(m.schedule, Schedule::Hours { .. }));
    let used = |id: &str, quantity: Qty, on: i64, key: &str, per: Qty, said: &str| Move { id: id.to_string(), at: stamp, on: Some(on), supply: supply.id.clone(), kind: Kind::Used, quantity, dose: key.to_string(), per: Some(per), said: said.to_string(), ..Move::default() };
    // What a dose's line says, by how its key reads: its quantity, its moment, and whether an answer says so.
    let read = |key: &str, per: Qty, due: i64, by_marks: bool| -> (Qty, i64, bool, &'static str) {
        match (crate::doses::answered(key, state, records), counts) {
            (Answered::Taken(given), _) => (per, given.at, true, "taken"),
            (Answered::Skipped(_), _) => (Qty::ZERO, due, true, "skipped"),
            (Answered::Open | Answered::Differ(_), Counts::Due) if !by_marks => (per, due, false, ""),
            (Answered::Open | Answered::Differ(_), _) => (Qty::ZERO, due, false, ""),
        }
    };
    let answered_here = |key: &str| matches!(crate::doses::answered(key, state, records), Answered::Taken(_) | Answered::Skipped(_));
    let lines: Vec<&Move> = latest.values().filter(|m| m.supply == supply.id && m.kind == Kind::Used && key_time(&m.dose, &supply.medicine).is_some()).collect();
    let held: BTreeSet<&str> = lines.iter().map(|m| m.dose.as_str()).collect();
    let mut out: Vec<Asked> = Vec::new();
    let mut passed: BTreeSet<String> = BTreeSet::new();

    // The doses of the schedule as it is now: new lines, and today's line following its take.
    let mut due_now: BTreeMap<String, i64> = BTreeMap::new();
    if let Some(medicine) = medicine.filter(|m| !hourly && !m.paused) {
        let zone = now.time_zone();
        let today = now.date();
        let takes = medicine.takes();
        let (Ok(start), Ok(end), Ok(ahead)) = (now.checked_sub(Span::new().days(crate::doses::KEPT_DAYS + 1)), now.checked_add(Span::new().seconds(1)), now.checked_add(Span::new().days(2))) else { return out };
        // Every key the schedule holds around today, due or not yet: a line whose key is among them keeps it.
        let scheduled: BTreeSet<String> = health.doses(&start, &ahead).into_iter().filter(|d| d.medicine == medicine.id).map(|d| d.key).collect();
        for dose in health.doses(&start, &end).into_iter().filter(|d| d.medicine == medicine.id) {
            let due = dose.at.timestamp().as_second();
            due_now.insert(dose.key.clone(), due);
            if dose.clock() < oldest || held.contains(dose.key.as_str()) {
                continue;
            }
            // Its take, by the clock time its key holds: its day and rank name its line, its amount says what it uses.
            let Ok(set) = jiff::Timestamp::from_second(dose.clock()).map(|t| t.to_zoned(zone.clone())) else { continue };
            let clock = format!("{:02}:{:02}", set.hour(), set.minute());
            let rank = takes.iter().position(|t| t.time == clock).unwrap_or_else(|| takes.iter().filter(|t| t.time < clock).count());
            let time = matches!(medicine.schedule, Schedule::Day { .. }).then(|| set.time());
            let id = dose_line_id(&medicine.id, set.date(), rank);
            let per = per_take_of(supply, medicine, time);
            let (quantity, on, firm, said) = read(&dose.key, per, due, false);
            let line = used(&id, quantity, on, &dose.key, per, said);
            // A new line: for a dose due after the tie; by the plan alone, only after the plan last changed.
            let new = due > tied && (firm || due > since.at || early.contains(&dose.key));
            match latest.get(&id) {
                None if new => out.push(Asked { line, firm }),
                None => {}
                // A line written before lines held their key: an answer puts it right, and today's follows its dose.
                Some(there) if there.dose.is_empty() => {
                    if firm || set.date() == today {
                        out.push(Asked { line, firm });
                    }
                }
                // The day's takes were renumbered between the two doses: each is a dose of its own.
                Some(there) if since.renumbered > 0 && due > since.renumbered && key_time(&there.dose, &medicine.id).is_some_and(|was| was <= since.renumbered) => {
                    if new {
                        out.push(Asked { line: Move { id: own_line_id(&dose.key), ..line }, firm });
                    }
                }
                // Its day and rank hold the line of another take that the schedule still has (a take was
                // removed before both, or added before this one): each is a dose of its own. By the plan alone,
                // only today's or one of the day the takes were renumbered: after a journey the keys of the
                // days past fall on other takes in the same way, and those days are counted already.
                Some(there) if scheduled.contains(&there.dose) => {
                    if new && (firm || set.date() == today || same_day(due, since.renumbered, zone)) {
                        out.push(Asked { line: Move { id: own_line_id(&dose.key), ..line }, firm });
                    }
                }
                // Today's take moved in its day: its line follows it. A past day's, on an answer under its new key.
                Some(there) if !scheduled.contains(&there.dose) && (if firm { set.date() == today || !answered_here(&there.dose) } else { set.date() == today && !answered_here(&there.dose) }) => {
                    passed.insert(id);
                    out.push(Asked { line, firm });
                }
                Some(_) => {}
            }
        }
    }

    // Each line written, under its own key.
    for line in lines.into_iter().filter(|line| !passed.contains(&line.id)) {
        if key_time(&line.dose, &supply.medicine).is_none_or(|clock| clock < oldest) {
            continue;
        }
        let by_marks = line.id == marked_line_id(&line.dose);
        let mut per = line.per.or(Some(line.quantity).filter(|q| !q.is_zero())).unwrap_or_else(|| medicine.map_or(Qty::whole(1), |m| per_take_of(supply, m, None)));
        // Where it fell due: as the schedule has it now when it still does, else as the line says: only an answer moves it.
        let due = due_now.get(&line.dose).copied().unwrap_or_else(|| line.when());
        // Its first answer, for a dose the plan of now already held when it fell due: what its take uses now
        // (the line may be a device's that had not read the new amount yet).
        if line.said.is_empty()
            && !by_marks
            && due > since.at
            && due_now.contains_key(&line.dose)
            && answered_here(&line.dose)
            && let Some(medicine) = medicine
            && let Some(clock) = key_time(&line.dose, &medicine.id)
            && let Ok(set) = jiff::Timestamp::from_second(clock)
        {
            per = per_take_of(supply, medicine, matches!(medicine.schedule, Schedule::Day { .. }).then(|| set.to_zoned(now.time_zone().clone()).time()));
        }
        let (quantity, on, firm, said) = read(&line.dose, per, due, by_marks);
        if !firm {
            // Written by the plan alone, for a dose due before the plan or the way doses are counted changed: only an answer moves it.
            if line.said.is_empty() && due <= since.at {
                continue;
            }
            // Written from an answer no longer read, a week on: dropped with its week (an older Sioul's mark), not taken back.
            if !line.said.is_empty() && stamp - line.at > 6 * 86_400 {
                continue;
            }
        }
        out.push(Asked { line: used(&line.id, quantity, on, &line.dose, per, said), firm });
    }

    // A medicine every few hours: each take moves the next, so only a dose marked taken is a fact.
    if let Some(medicine) = medicine.filter(|_| hourly) {
        let keys: BTreeSet<&String> = records.dose.keys().chain(state.taken.keys()).chain(state.not_taken.keys()).collect();
        for key in keys {
            let Some(due) = key_time(key, &medicine.id).filter(|due| *due > tied && *due >= oldest && *due <= stamp) else { continue };
            if held.contains(key.as_str()) {
                continue;
            }
            let per = per_take_of(supply, medicine, None);
            let (quantity, on, firm, said) = read(key, per, due, true);
            out.push(Asked { firm: firm && !quantity.is_zero(), line: used(&marked_line_id(key), quantity, on, key, per, said) });
        }
    }
    out
}

/// The `used` lines the doses of `supply`'s medicine ask for at `now`
/// (`asked`'s three rules), given the lines every device wrote (`latest`:
/// `supplies::latest`) and the moment the medicine's plan last changed
/// (`since`: `plan_since`), by how each dose reads (`doses::answered`):
///
/// - counted when due (`Counts::Due`): open and past its time, what its take
///   uses, on its due moment; taken, the same on when it was taken; said not
///   taken, 0 (its units come back); answers that differ, as open;
/// - counted when taken (`Counts::Taken`): taken, what its take uses; else 0;
/// - a medicine every few hours, by its marks only, either way;
/// - a medicine paused, past its last day, or tied with no moment: no new line.
///
/// Pure: nothing read but what is given, nothing written. A line at 0 for a
/// dose that never had one is written only when an answer says so (`settle`).
pub fn wanted(health: &Health, state: &HealthState, records: &DoseRecords, supply: &Supply, counts: Counts, latest: &BTreeMap<String, Move>, since: Since, now: &Zoned) -> Vec<Move> {
    asked(health, state, records, supply, counts, latest, since, &BTreeSet::new(), now).into_iter().map(|a| a.line).collect()
}

/// The health list at `root` made to say what the doses say (`wanted`), this
/// device writing only in its own file of movements: what is missing or
/// differs, each id once on every device (the latest word wins,
/// `supplies::latest`). A line that only the plan asks for (its dose not
/// answered as far as read here) is never written over another device's
/// word: that device may hold an answer this one has not read yet, and
/// writes its own again when it differs; a line an answer asks for is. Run
/// after each health minute on a computer, at each dose's alarm and
/// background step on a phone.
///
/// **A past day is never rewritten** (`asked`): a line follows the key it
/// was written for, and a medicine's plan that changed (its times, its
/// amounts, a pause begun or ended, its last day, or whether and how the
/// doses are counted) is noted here with its moment (`supplies::Plan`, in
/// this device's own file), before which the new plan's doses make no line.
/// The note keeps the plan itself: when this run finds another plan, the
/// doses that fell due until the change (`plan_moment`) and have no line
/// yet make theirs first, under the plan kept, so that a change seen late
/// (Sioul closed for days, a phone asleep) loses no dose.
///
/// `counts` none (the preset off): no line is written, the stock moves by
/// « Reçu… » and « Recompter… » alone; that the doses are not counted is
/// noted once, so that the days it was off are never taken out when it is
/// switched on again. Returns the lines written.
pub fn settle(root: &Path, device: &str, health: &Health, state: &HealthState, records: &DoseRecords, counts: Option<Counts>, now: &Zoned) -> Result<Vec<Move>, String> {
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
    let mut moves = supplies::read_moves(root, device);
    if moves.own_unreadable {
        return Err(format!("{}: unreadable", supplies::moves_dir(root).join(supplies::device_file(device)).display()));
    }
    let mut latest = supplies::latest(&moves.lines);
    let own = supplies::device_file(device);
    let own = own.trim_end_matches(".toml");
    let stamp = now.timestamp().as_second();
    let mut lines = Vec::new();
    // The lines of a catch-up, recorded as they are made.
    let mut written: Vec<Move> = Vec::new();
    let mut seen = BTreeSet::new();
    for supply in tied {
        // One supply per medicine: a second one a hand tied is not lowered too.
        if !seen.insert(supply.medicine.as_str()) {
            continue;
        }
        let mut early = BTreeSet::new();
        // The plan as it is now, noted when it is not the one this device saw last.
        if let Some(medicine) = health.medicines.iter().find(|m| m.id == supply.medicine) {
            let print = plan_print(medicine, counts);
            let mine = moves.plans.iter().find(|p| p.device == own && p.supply == supply.id).cloned();
            let mut note = None;
            match &mine {
                // A device that looks for the first time notes the plan with no moment (0): nothing says it changed.
                None => note = Some((0, 0)),
                Some(mine) if mine.print != print => {
                    let (since, elsewhere) = plan_moment(&moves.plans, own, mine, &print, medicine, health_file_time(), stamp);
                    let was = kept_medicine(medicine, &mine.medicine);
                    // First the doses due until that moment under the plan as it was: the new plan makes no line for them.
                    if let Some(was) = &was
                        && let Some(counted) = Counts::kept(&mine.counts)
                        && since > mine.since
                        && let Ok(then) = jiff::Timestamp::from_second(since)
                    {
                        let before = Health { medicines: health.medicines.iter().map(|m| if m.id == was.id { was.clone() } else { m.clone() }).collect(), ..health.clone() };
                        // Another device noted this plan: it wrote the lines of the doses due until then first, in
                        // the same file, and knows what this one can't (a pause begun and ended in between).
                        // Only an answer makes a line here then. Else, since this device's own note.
                        let known = if elsewhere { plan_since(&moves.plans, &supply.id) } else { Since { at: mine.since, renumbered: mine.renumbered } };
                        let mut due = asked(&before, state, records, supply, counted, &latest, known, &early, &then.to_zoned(now.time_zone().clone()));
                        // Only the doses that have no line yet: a line written is read again by the run of
                        // now alone, whose clock says which answers are still kept.
                        due.retain(|asked| !latest.contains_key(&asked.line.id));
                        let mut caught = Vec::new();
                        put(due, &mut latest, &mut caught, own, stamp);
                        // On the disk before the new plan is noted: a run stopped between the two loses no dose.
                        supplies::record(root, device, &caught, &[])?;
                        written.extend(caught);
                        if !elsewhere {
                            early = moved_earlier(&before, health, &medicine.id, since, now.time_zone());
                        }
                    }
                    // The moment the takes were renumbered stays noted, whatever else changes after it.
                    note = Some((since, if was.as_ref().is_some_and(|was| renumbered(was, medicine)) { since } else { mine.renumbered }));
                }
                // A note that keeps no plan (written before plans were kept): completed, its moment as it was.
                Some(mine) if mine.medicine.is_empty() || mine.counts.is_empty() => note = Some((mine.since, mine.renumbered)),
                Some(_) => {}
            }
            if let Some((since, renumbered)) = note {
                let plan = supplies::Plan { supply: supply.id.clone(), print, since, medicine: plan_kept(medicine), counts: Counts::word(counts).to_string(), renumbered, device: own.to_string() };
                supplies::note_plan(root, device, &plan)?;
                moves.plans.retain(|p| !(p.device == own && p.supply == supply.id));
                moves.plans.push(plan);
            }
        }
        let Some(counts) = counts else { continue };
        let due = asked(health, state, records, supply, counts, &latest, plan_since(&moves.plans, &supply.id), &early, now);
        put(due, &mut latest, &mut lines, own, stamp);
    }
    supplies::record(root, device, &lines, &[])?;
    written.extend(lines);
    Ok(written)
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
    /// « Per take » must be asked: what a take uses was only guessed
    /// (`per_take_asked`). The doses left are not said, and no errand goes by this stock.
    pub per_take_asked: bool,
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
    out.per_take_asked = per_take_asked(supply, medicine);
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
    if left.per_take_asked {
        return format!("{} · {}", supplies::amount(left.units, unit, tr), tr.text("supplies-per-take-ask", None));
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
    // What a take uses is a guess: no count of doses nor day is said from it.
    if left.per_take_asked {
        return tr.text("supplies-per-take-ask", None);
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

/// One box's row: « 12 sur 30 · périme le 31 mars 2028 · lot AB12 », « périmée
/// depuis le… » once that day is past (`today`); a box
/// that does not say its size, its units alone. The serial is not in it: it
/// shows only in the row's details.
pub fn box_words(lot: &Lot, unit: &str, today: Date, tr: &crate::i18n::Translator) -> String {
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
        parts.push(tr.text(if day < today { "supplies-box-expired" } else { "supplies-box-expires" }, Some(&args)));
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
    let boxes = lots.iter().map(|lot| BoxShown { id: lot.item.id.clone(), words: box_words(lot, &supply.unit, now.date(), tr), quantity: lot.quantity, full: lot.item.full, serial: lot.item.serial.clone(), expired: !lot.item.expiry.is_empty() && lot.item.expiry < today }).collect();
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
/// K.5: a box past its date that still holds something goes on the task
/// « Take expired medicines back to a pharmacy » (`medicine_returns`).
pub const EXPIRED_RETURNED: &str = "expired-medicines-returned";
/// K.6: that task done, the boxes it took back are counted at zero.
pub const RETURNED_COUNTED: &str = "returned-medicines-counted";
/// K.7: a dose takes its units out of its medicine's stock (`counts`:
/// "due", when it falls due, or "taken", once it is marked).
pub const STOCK_FOLLOWS_DOSES: &str = "medicine-stock-follows-doses";
/// K.8: the stock of a medicine bought without prescription ending within
/// `days` (7) plus its own days ahead makes « Pharmacy: … ».
pub const REFILL_FREE: &str = "pharmacy-without-prescription";

/// The health presets, in their order on the Rules page: each run by this
/// module, its switch and its numbers its own (`[presets.<id>]`).
pub const PRESETS: [&str; 8] = [RENEWAL, REFILL_BY_RHYTHM, REFILL_BY_STOCK, RENEWAL_BY_STOCK, EXPIRED_RETURNED, RETURNED_COUNTED, STOCK_FOLLOWS_DOSES, REFILL_FREE];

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
    /// Expired boxes make the task to take them back…
    pub expired_returned: bool,
    /// …and that task done counts them at zero.
    pub returned_counted: bool,
}

impl Presets {
    /// As Sioul ships them: all on, 14, 2, 7, 7 and 7 days, a dose counted when it falls due.
    pub fn shipped() -> Presets {
        Presets { renewal: Some(14), refill_by_rhythm: Some(2), refill_by_stock: Some(7), renewal_by_stock: Some(7), refill_free: Some(7), counts: Some(Counts::Due), expired_returned: true, returned_counted: true }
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
            expired_returned: preset_on(config, EXPIRED_RETURNED),
            returned_counted: preset_on(config, RETURNED_COUNTED),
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
    /// covers a dose, and for one said to hold nothing (counted at nothing,
    /// or all of it in boxes past their date). None: not known (never
    /// counted, reckoned at nothing by doses that went on: to count again,
    /// what a take uses only guessed, paused, nothing planned, or covered
    /// for more than two years).
    pub ends: Option<Date>,
    /// Its usual order, in words (« 3 boxes »): the errand's note. "" none said.
    pub order: String,
    /// `ends` is today because it is said to hold nothing (counted at
    /// nothing, or all of it past its date), not by its doses: it speaks
    /// for its medicine only until its one errand is made (`errands`).
    pub said_empty: bool,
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
            // An expired box taken back (`Move::returned`) is no count of the stock: it makes no second errand.
            let counted = lines.iter().filter(|m| matches!(m.kind, Kind::Count | Kind::Received) && !m.returned()).map(|m| m.when()).max();
            let left = left(health, supply, &supplies::lots(supply, &lines, false), now);
            let medicine = health.medicines.iter().find(|m| m.id == supply.medicine);
            let going = medicine.is_some_and(|m| !m.paused && m.until.is_none_or(|until| until >= today));
            // Said to hold nothing: counted at nothing, with no arrival since; or what is left is all in
            // boxes past their date. Not the same as reckoned at nothing by doses that went on past a
            // count that held some, which is to count again.
            let latest_said = lines.iter().filter(|m| matches!(m.kind, Kind::Count | Kind::Received)).max_by_key(|m| (m.when(), m.at));
            let said_empty = left.recount && (left.expired > 0 || latest_said.is_some_and(|m| m.kind == Kind::Count && m.quantity.is_zero()));
            let ends = match (counted, going) {
                // Said empty, whatever a take uses.
                (Some(_), true) if said_empty => Some(today),
                // What a take uses is a guess: nothing says when it ends.
                (Some(_), true) if left.per_take_asked => None,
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
            StockOf { supply: supply.id.clone(), medicine: supply.medicine.clone(), counted, ends, order, said_empty: said_empty && ends == Some(today) }
        })
        .collect()
}

/// The day an older Sioul's pharmacy errand says to go: two days before the
/// prescription's medicines run out by its rhythm (`Health::errands`).
const OLDER_BEFORE: i64 = 2;
/// It makes that errand's task a week before that day.
const OLDER_AHEAD: i64 = OLDER_BEFORE + 7;

/// The errand an older Sioul makes for `p` by its rhythm alone, while it makes it: its key, and the day it says to go.
fn older_errand(p: &crate::health::Prescription, today: Date) -> Option<(String, Date)> {
    let days = |n: i64| Span::new().days(n);
    let out_of = p.last_refill?.checked_add(days(i64::from(p.refill_days?))).ok()?;
    let near = out_of >= today && out_of <= today.checked_add(days(OLDER_AHEAD)).unwrap_or(today) && p.until.is_none_or(|until| out_of <= until);
    near.then(|| (format!("refill:{}:{}", p.id, out_of), out_of.checked_sub(days(OLDER_BEFORE)).unwrap_or(out_of)))
}

/// The keys of an older Sioul's errands (`older_errand`) to record now beside an errand by stock
/// made before that day came near: its task, still open (`open`), is the same visit. Each key with
/// that task. Only where this device makes no errand by rhythm for that prescription.
pub fn older_keys_owed(health: &Health, extras: &Extras, stocks: &[StockOf], presets: &Presets, record: &BTreeMap<String, String>, today: Date, open: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let by_rhythm: BTreeSet<String> = errands(health, extras, stocks, presets, record, today).into_iter().map(|e| e.key).collect();
    let mut owed = Vec::new();
    for p in &health.prescriptions {
        let Some((key, _)) = older_errand(p, today).filter(|(key, _)| !record.contains_key(key) && !by_rhythm.contains(key)) else { continue };
        let task = health
            .medicines
            .iter()
            .filter(|m| m.prescription.as_deref() == Some(p.id.as_str()) && extras.needs_prescription(m))
            .filter_map(|m| stocks.iter().find(|s| s.medicine == m.id))
            .filter_map(|s| record.get(&format!("stock:{}:{}", s.supply, s.counted?)))
            .find(|task| open(task));
        owed.extend(task.map(|task| (key, task.clone())));
    }
    owed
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
/// errand would begin, while that errand still stands (to be made, or its
/// day not past: a « last fetched » left as it was for months silences no stock). Several medicines of one prescription running low
/// make one errand, titled by the prescription, its note listing them.
///
/// Keys, so that nothing is made twice: by date as ever (`refill:<p>:<day>`,
/// `renew:<p>:<until>`); by stock `stock:<supply>:<when of its latest count
/// or arrival>`, once per count or arrival. `record` holds the keys that
/// have their task already, each with its task's UID
/// (`HealthState::errands`): an errand by stock made already is left out,
/// and what joins it later is an errand of its own; `Errand::also` holds the
/// other keys one task stands for, to be recorded with it. A device on an
/// older Sioul knows no stock and makes `refill:<p>:<day>` by the rhythm
/// alone, once that day is `OLDER_AHEAD` days away or nearer. Where this
/// device makes none by rhythm (every medicine counted), and within those
/// days alone, an errand by stock records that key with its own, so that it
/// is not made there too; and once the older device made it, a stock that
/// lasts until that errand's day is left out. That key recorded beside an
/// errand by stock (the same task) says nothing of the other stocks: each
/// still makes its own. A key `record` has is never in `also`: the task it
/// has there is the older device's. An errand by stock made before those
/// days records the key later (`older_keys_owed`). Pure. `extras` says which medicine needs a
/// prescription and how many days ahead one bought freely is kept.
pub fn errands(health: &Health, extras: &Extras, stocks: &[StockOf], presets: &Presets, record: &BTreeMap<String, String>, today: Date) -> Vec<Errand> {
    let made = |key: &str| record.contains_key(key);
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
        // A stock said empty is counted only while its one errand is still to be made: made, it says
        // nothing more until a count or an arrival, and the errands by date speak again.
        let is_counted = |m: &&Medicine| stock_of(&m.id).is_some_and(|s| s.ends.is_some() && !(s.said_empty && s.counted.is_some_and(|counted| made(&format!("stock:{}:{counted}", s.supply)))));
        let by_rhythm = tied.is_empty() || (!live.is_empty() && !live.iter().all(is_counted));
        // The day its errand begins, while that errand still stands: to be made, or its day not past.
        let mut rhythm_from: Option<Date> = None;
        if let (Some(before), Some(every), Some(last), true) = (presets.refill_by_rhythm, p.refill_days, p.last_refill, by_rhythm)
            && let Ok(out_of) = last.checked_add(days(i64::from(every)))
            && p.until.is_none_or(|until| out_of <= until)
        {
            let day = out_of.checked_sub(days(before)).unwrap_or(out_of);
            let key = format!("refill:{}:{}", p.id, out_of);
            // A date never brought up to date (a box received does not move it) whose errand was made
            // long ago says nothing of the stocks any more: it silences none of them.
            rhythm_from = Some(day).filter(|_| out_of >= today || !made(&key));
            out.push(Errand { key, prescription: p.id.clone(), kind: ErrandKind::Refill, day, title: p.title.clone(), ..Errand::default() });
        }
        // The errand an older Sioul makes for this prescription by its rhythm alone (0.7.1 knows no
        // stock), while this device makes none by rhythm: its key, and the day it says to go. Only from
        // when that device makes it until its day: further off, it is another visit than the one by stock.
        let older: Option<(String, Date)> = if by_rhythm { None } else { older_errand(p, today) };
        // Made by that device: its task is no errand by stock's own, which records the key beside it.
        let older_made: Option<Date> = older.as_ref().filter(|(key, _)| record.get(key).is_some_and(|task| !record.iter().any(|(k, uid)| k.starts_with("stock:") && uid == task))).map(|(_, day)| *day);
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
                if !made(&key) && older_made.is_none_or(|day| ends < day) {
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
            out.push(Errand { key: key.clone(), prescription: p.id.clone(), kind: ErrandKind::Refill, day: *day, title: p.title.clone(), note, supply: stock.supply.clone(), also: low.iter().skip(1).map(|l| l.3.clone()).chain(older.iter().map(|(key, _)| key.clone()).filter(|key| !made(key))).collect() });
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
