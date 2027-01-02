// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The names of France's medicines by their boxes' codes (docs/supplies.md,
//! "A box's name"), from the « Base de données publique des médicaments »
//! (Licence Ouverte; its source and the day it was read are said where a
//! name is shown). A box's code (its CIP13) is looked for here, on the device:
//! it is never sent, nor written in a log.
//!
//! Two of the source's files are read, tab-separated, without a header, by
//! the columns its format note gives (version 5, October 2026):
//! `CIS_bdpm.txt` (the medicines: 12 columns, their code, name and form the
//! first three) and `CIS_CIP_bdpm.txt` (the boxes: 13 columns, their
//! medicine's code the 1st, their label the 3rd, their CIP13 the 7th). The
//! words are kept as the source writes them, runs of spaces aside.
//!
//! They become one compact table, gzipped text: a first line (`FORMAT`, the
//! day the files were read, how many boxes), then each medicine,
//! `=name[<TAB>form]` (the form when the name does not say it), and under it its boxes,
//! `<the CIP13's last nine digits><TAB>label`. One table ships
//! with Sioul (`data/medicines-FR.tsv.gz`, made by `tools/medicines-list.py`,
//! which writes the same bytes of text as `build`); the device makes a newer
//! one once a month (`sioul_sync::medicine_list`), kept in the state folder.
//! Whichever is newer and reads whole is used. The table is read when a code
//! is looked for, never kept in the program.

use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

/// The table that ships with Sioul.
const SHIPPED: &[u8] = include_bytes!("../data/medicines-FR.tsv.gz");
/// The first words of a table: another format is not read.
const FORMAT: &str = "sioul-medicines-1";
/// The source's name, as it is credited.
pub const SOURCE: &str = "Base de données publique des médicaments";
/// Where its files are. No setting says another place: who could write it could name every box.
pub const ADDRESS: &str = "https://base-donnees-publique.medicaments.gouv.fr/download/file/";
/// The files read there: the medicines, then the boxes.
pub const FILES: [&str; 2] = ["CIS_bdpm.txt", "CIS_CIP_bdpm.txt"];
/// Their columns.
const COLUMNS: [usize; 2] = [12, 13];
/// A French medicine's code starts so.
const PREFIX: &str = "3400";
/// A table read is at most this long: nothing that grows without end is read.
const LARGEST: u64 = 64 << 20;
/// How many days a list is used before a newer one is asked for.
pub const DAYS: i64 = 30;
/// How many days go by after a try before the next.
pub const AGAIN: i64 = 3;

/// What the list says of a box.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    /// The medicine's name, its strength and usually its form in it: « EXEMPLINE 500 mg, comprimé ».
    pub name: String,
    /// Its form, when the name does not say it; "" else.
    pub form: String,
    /// The box's label: « plaquette(s) PVC-Aluminium de 30 comprimé(s) ».
    pub label: String,
}

/// A list: the day its files were read, and how many boxes it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edition {
    pub day: Date,
    pub boxes: usize,
}

/// Why files read make no list: the one on the device stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// A file's lines do not have its columns: (the file, how many such lines).
    Columns(&'static str, usize),
    /// Boxes whose code is not 13 digits starting with 3400.
    Codes(usize),
    /// Far fewer boxes than the shipped list, or far more: (how many, how many there).
    Number(usize, usize),
    /// Boxes of the shipped list that are gone, or have another name or count: (how many, how many there).
    Other(usize, usize),
    Write(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Columns(file, lines) => write!(f, "{file}: {lines} lines without its columns"),
            Refused::Codes(lines) => write!(f, "{lines} boxes without a code of 13 digits"),
            Refused::Number(now, shipped) => write!(f, "{now} boxes, {shipped} in the shipped list"),
            Refused::Other(boxes, shipped) => write!(f, "{boxes} of the {shipped} boxes of the shipped list are gone or say something else"),
            Refused::Write(e) => f.write_str(e),
        }
    }
}

impl Named {
    /// The name with its form.
    pub fn whole(&self) -> String {
        if self.form.is_empty() { self.name.clone() } else { format!("{}, {}", self.name, self.form) }
    }

    /// How many units the box holds, and the word they are counted in («
    /// comprimés »), when its label says one container and its count alone (`count_of`).
    pub fn units(&self) -> Option<(u32, String)> {
        count_of(&self.label).map(|(n, word)| (n, format!("{word}s")))
    }

    /// The same as it is said: « 30 comprimés », « 1 ovule »; "" when the label does not say it.
    pub fn units_words(&self) -> String {
        count_of(&self.label).map(|(n, word)| format!("{n} {word}{}", if n > 1 { "s" } else { "" })).unwrap_or_default()
    }
}

/// What can be counted one by one: a volume, a weight or a dose is none of them.
const COUNTED: [&str; 8] = ["comprimé", "gélule", "capsule", "suppositoire", "ovule", "pastille", "gomme", "lyophilisat"];

/// The count a label says clearly: « plaquette(s) PVC-Aluminium de 30
/// comprimé(s) » is 30, « comprimé ». The source writes "(s)" and no number
/// before a container when the count is the whole box's; « 1 tube(s) … de 20
/// comprimé(s) » says one. Anything else says none, and the person types it:
/// several containers (« 10 plaquette(s) de 10 »), several counts, a sum, a
/// detail between brackets after the count, a plural without "(s)".
pub fn count_of(label: &str) -> Option<(u32, &'static str)> {
    let label = label.strip_prefix("1 ").unwrap_or(label);
    let (container, rest) = label.split_once(' ')?;
    // One kind of container: « plaquette(s) », « sachet(s)-dose(s) ».
    if !container.contains("(s)") {
        return None;
    }
    // The first number of the label, which " de " comes before.
    let at = rest.find(|c: char| c.is_ascii_digit())?;
    let (before, counted) = rest.split_at(at);
    let material = before.strip_suffix("de ").filter(|m| m.is_empty() || m.ends_with(' '))?;
    if material.contains(['+', ';']) || material.contains(" - ") || material.contains(" et ") {
        return None;
    }
    let (number, thing) = counted.split_once(' ')?;
    let number = number.parse::<u32>().ok().filter(|n| *n > 0)?;
    let word = COUNTED.into_iter().find(|word| thing.starts_with(word))?;
    let after = &thing[word.len()..];
    let after = after.strip_prefix("(s)").or_else(|| after.strip_prefix('s')).unwrap_or(after).trim_end_matches('.');
    let plain = after.is_empty() || [" avec ", " sans ", " en ", " dans ", " sous ", " muni "].iter().any(|w| after.starts_with(w));
    (plain && !after.contains(|c: char| c.is_ascii_digit() || matches!(c, '+' | ';' | '(' | ':'))).then_some((number, word))
}

/// This device's own list, in the state folder.
pub fn path() -> PathBuf {
    path_in(&crate::config::state_dir())
}

pub fn path_in(state: &Path) -> PathBuf {
    state.join("medicines").join("medicines-FR.tsv.gz")
}

/// A table's lines given one by one to `each` (the medicine's line, the
/// box's nine digits, its label), and its edition; none when it does not
/// read whole: another format, cut, or not as many boxes as it says.
fn scan(table: &[u8], mut each: impl FnMut(&str, &str, &str)) -> Option<Edition> {
    let mut lines = BufReader::new(flate2::read::GzDecoder::new(table).take(LARGEST)).lines();
    let first = lines.next()?.ok()?;
    let mut said = first.split('\t');
    if said.next() != Some(FORMAT) {
        return None;
    }
    let edition = Edition { day: said.next()?.parse().ok()?, boxes: said.next()?.parse().ok()? };
    let (mut medicine, mut boxes) = (String::new(), 0);
    for line in lines {
        let line = line.ok()?;
        match line.strip_prefix('=') {
            Some(named) => medicine = named.to_string(),
            None => {
                let (digits, label) = line.split_once('\t')?;
                each(&medicine, digits, label);
                boxes += 1;
            }
        }
    }
    (boxes == edition.boxes && boxes > 0).then_some(edition)
}

/// The device's own list, when it is there and reads.
fn own(path: &Path) -> Option<Vec<u8>> {
    crate::files::read(path).ok()
}

/// Every list here with its edition, the newest first; the device's own before the shipped one of the same day.
fn lists(path: &Path) -> Vec<(Edition, std::borrow::Cow<'static, [u8]>)> {
    let all = own(path).map(std::borrow::Cow::Owned).into_iter().chain([std::borrow::Cow::Borrowed(SHIPPED)]);
    let mut read: Vec<_> = all.filter_map(|table| Some((scan(&table, |_, _, _| {})?, table))).collect();
    read.sort_by_key(|(edition, _)| std::cmp::Reverse(edition.day));
    read
}

/// The list in use: the newest that reads whole.
pub fn edition(path: &Path) -> Option<Edition> {
    lists(path).first().map(|(edition, _)| *edition)
}

/// The nine digits after 3400 of a medicine's code, as printed or as a GTIN-14; none for any other code.
fn digits_of(gtin: &str) -> Option<String> {
    let whole = crate::barcodes::gtin14(&crate::barcodes::gtin(gtin)?);
    whole.strip_prefix('0')?.strip_prefix(PREFIX).map(str::to_string)
}

/// What the list in use says of the box with this code, and that list's
/// edition; no name when the list does not have it. None for a code that is
/// no French medicine's.
pub fn find(path: &Path, gtin: &str) -> Option<(Option<Named>, Edition)> {
    let wanted = digits_of(gtin)?;
    let (edition, table) = lists(path).into_iter().next()?;
    let mut found = None;
    scan(&table, |medicine, digits, label| {
        if digits == wanted {
            let (name, form) = medicine.split_once('\t').unwrap_or((medicine, ""));
            found = Some(Named { name: name.to_string(), form: form.to_string(), label: label.to_string() });
        }
    })?;
    Some((found, edition))
}

/// A file's text, line by line: UTF-8 when the line is, else Windows-1252.
/// The source mixes them, and one wrong byte spoils its own line alone.
fn text_of(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    for line in bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes).split_inclusive(|b| *b == b'\n') {
        match std::str::from_utf8(line) {
            Ok(line) => text.push_str(line),
            Err(_) => text.extend(line.iter().map(|b| windows_1252(*b))),
        }
    }
    text
}

/// A byte of Windows-1252: Latin-1 but for 0x80 to 0x9F.
fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
        other => char::from(other),
    }
}

/// Words on one line: runs of spaces one space, no control character.
fn words(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Whether as many as `wrong` lines among `all` can be passed over: one in a hundred.
fn few(wrong: usize, all: usize) -> bool {
    wrong * 100 <= all
}

/// A file's rows, each its columns; refused when it is not that file.
fn rows<'a>(text: &'a str, which: usize) -> Result<Vec<Vec<&'a str>>, Refused> {
    let lines = || text.lines().filter(|l| !l.trim().is_empty());
    // Counted before a line's columns are kept: a file of short lines stays small in memory.
    let good: Vec<Vec<&str>> = lines().filter(|l| l.split('\t').count() == COLUMNS[which]).map(|l| l.split('\t').collect()).collect();
    let all = lines().count();
    if good.is_empty() || !few(all - good.len(), all) {
        return Err(Refused::Columns(FILES[which], all - good.len()));
    }
    Ok(good)
}

/// The table of the source's two files, read on `day`, as its text. Refused
/// when a file does not have its columns, or when codes are not CIP13.
fn table(medicines: &[u8], boxes: &[u8], day: Date) -> Result<String, Refused> {
    let (medicines, boxes) = (text_of(medicines), text_of(boxes));
    let (medicines, boxes) = (rows(&medicines, 0)?, rows(&boxes, 1)?);
    let named: BTreeMap<&str, (String, String)> = medicines.iter().map(|c| (c[0].trim(), (words(c[1]), words(c[2])))).filter(|(_, (name, _))| !name.is_empty()).collect();
    let is_code = |code: &str| code.len() == 13 && code.starts_with(PREFIX) && code.bytes().all(|b| b.is_ascii_digit());
    let good: Vec<&Vec<&str>> = boxes.iter().filter(|c| is_code(c[6].trim())).collect();
    if !few(boxes.len() - good.len(), boxes.len()) {
        return Err(Refused::Codes(boxes.len() - good.len()));
    }
    let mut of: BTreeMap<&str, BTreeMap<&str, String>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for row in good {
        let (medicine, code) = (row[0].trim(), &row[6].trim()[PREFIX.len()..]);
        // A box of a medicine the other file does not have names nothing; a code is one box's.
        if named.contains_key(medicine) && seen.insert(code) {
            of.entry(medicine).or_default().insert(code, words(row[2]));
        }
    }
    let mut order: Vec<(&(String, String), &str)> = of.keys().map(|m| (&named[m], *m)).collect();
    order.sort();
    let mut text = format!("{FORMAT}\t{day}\t{}\n", seen.len());
    for ((name, form), medicine) in order {
        text.push('=');
        text.push_str(name);
        if !form.is_empty() && !name.to_lowercase().contains(&form.to_lowercase()) {
            text.push('\t');
            text.push_str(form);
        }
        text.push('\n');
        for (code, label) in &of[medicine] {
            text.push_str(code);
            text.push('\t');
            text.push_str(label);
            text.push('\n');
        }
    }
    Ok(text)
}

/// A table held against the shipped one, whatever list is in use, so that no
/// list taken once can shut the true one out nor lead to another by small
/// steps: nine boxes in ten as many at least, one and a half times at most;
/// and of the shipped boxes, seven in ten still there with the same name and,
/// where both labels say a count, the same count.
fn like_shipped(table: &[u8], boxes: usize) -> Result<(), Refused> {
    let mut there: BTreeMap<String, (String, String)> = BTreeMap::new();
    let Some(shipped) = scan(SHIPPED, |medicine, digits, label| {
        there.insert(digits.to_string(), (medicine.to_string(), label.to_string()));
    }) else {
        return Ok(());
    };
    if boxes * 10 < shipped.boxes * 9 || boxes * 2 > shipped.boxes * 3 {
        return Err(Refused::Number(boxes, shipped.boxes));
    }
    let name = |medicine: &str| medicine.split('\t').next().unwrap_or_default().to_string();
    let mut same = 0;
    scan(table, |medicine, digits, label| {
        let Some((before, labelled)) = there.get(digits) else { return };
        let counts = (count_of(labelled), count_of(label));
        same += usize::from(name(before) == name(medicine) && (counts.0.is_none() || counts.1.is_none() || counts.0 == counts.1));
    });
    if same * 10 < shipped.boxes * 7 { Err(Refused::Other(shipped.boxes - same, shipped.boxes)) } else { Ok(()) }
}

/// A new list made of the source's two files, read on `day`, put in the
/// place of the device's own once it is checked (`table`, `like_shipped`)
/// and reads back; refused, nothing changes.
pub fn renew(path: &Path, medicines: &[u8], boxes: &[u8], day: Date) -> Result<Edition, Refused> {
    let text = table(medicines, boxes, day)?;
    let failed = |e: std::io::Error| Refused::Write(e.to_string());
    let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    packed.write_all(text.as_bytes()).map_err(failed)?;
    let packed = packed.finish().map_err(failed)?;
    let edition = scan(&packed, |_, _, _| {}).ok_or_else(|| Refused::Write("the list made does not read".into()))?;
    like_shipped(&packed, edition.boxes)?;
    if let Some(folder) = path.parent() {
        crate::files::create_dir_all(folder).map_err(failed)?;
    }
    crate::filelock::replace(path, &packed).map_err(failed)?;
    Ok(edition)
}

/// The note of the next day a list is asked for, beside the list.
fn next_path(path: &Path) -> PathBuf {
    path.with_file_name("next")
}

fn note_next(path: &Path, day: Date) {
    let _ = path.parent().map(crate::files::create_dir_all);
    if let Err(e) = crate::filelock::replace(&next_path(path), day.to_string().as_bytes()) {
        eprintln!("sioul: the medicines' list: {e}");
    }
}

fn later(day: Date, days: i64) -> Date {
    day.checked_add(jiff::Span::new().days(days)).unwrap_or(day)
}

/// Whether the note says to wait beyond `today`; a day too far is a wrong clock's.
pub fn waits(path: &Path, today: Date) -> bool {
    let next = crate::files::read_to_string(next_path(path)).ok().and_then(|t| t.trim().parse::<Date>().ok());
    next.is_some_and(|next| today < next && next <= later(today, DAYS))
}

/// Whether a newer list is to be asked for on `today`, and the turn taken:
/// until `AGAIN` days from now no other process, nor this one after a
/// failure, asks. The list in use is a month old (or from a day to come: a
/// clock that was wrong).
pub fn take_turn(path: &Path, today: Date) -> bool {
    // A memory of when a look was made: written all the same when its lock is refused.
    crate::filelock::with_lock_or_unlocked(path, || {
        if waits(path, today) {
            return false;
        }
        if let Some(edition) = edition(path)
            && edition.day <= today
            && today < later(edition.day, DAYS)
        {
            note_next(path, later(edition.day, DAYS));
            return false;
        }
        note_next(path, later(today, AGAIN));
        true
    })
}

/// A list was renewed on `today`, or the source's files were refused (the
/// same ones are there tomorrow): the next look in a month.
pub fn renewed(path: &Path, today: Date) {
    crate::filelock::with_lock_or_unlocked(path, || note_next(path, later(today, DAYS)));
}

/// The source's files as the tests of every crate make them.
#[cfg(any(test, feature = "test-hooks"))]
pub mod stand_in {
    use super::{BTreeMap, SHIPPED, scan};

    /// The source's two files with the shipped list's boxes, and `more` invented
    /// ones of « EXEMPLINE 500 mg », each file as the source writes it. `change`
    /// has each shipped box's rank, name and label in hand; none leaves it out.
    pub fn files(more: usize, mut change: impl FnMut(usize, &str, &str) -> Option<(String, String)>) -> (Vec<u8>, Vec<u8>) {
        let (mut named, mut boxes, mut rank) = (BTreeMap::new(), String::new(), 0);
        let mut add = |name: &str, label: &str, digits: &str| {
            let next = 90_000_001 + named.len();
            let medicine = *named.entry(name.to_string()).or_insert(next);
            boxes.push_str(&format!("{medicine}\t9000000\t{label}\tx\tx\tx\t3400{digits}\toui\t\t\t\t\t\n"));
        };
        scan(SHIPPED, |medicine, digits, label| {
            if let Some((name, label)) = change(rank, medicine.split('\t').next().unwrap(), label) {
                add(&name, &label, digits);
            }
            rank += 1;
        })
        .unwrap();
        for n in 0..more {
            add("EXEMPLINE 500 mg, comprimé", "plaquette(s) PVC de 30 comprimé(s)", &format!("9{n:08}"));
        }
        let medicines = named.iter().map(|(name, medicine)| format!("{medicine}\t{name}\t\torale\tx\tx\tx\tx\t\t\tx\tNon\r\n")).collect::<String>();
        (medicines.into_bytes(), boxes.into_bytes())
    }

    /// Every box as the shipped list says it.
    pub fn same(_: usize, name: &str, label: &str) -> Option<(String, String)> {
        Some((name.to_string(), label.to_string()))
    }
}

#[cfg(test)]
#[path = "medicine_list_tests.rs"]
mod tests;
