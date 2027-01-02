// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Invoice numbers: a pattern ("{YYYY}-{N:3}") and its reset (each year,
//! each day, or never) make a sequence; each number given is one more than the largest
//! of the series journal's, the records' and every device's claim on
//! invoices (`sioul_sync::lease`), so that a number is never given twice,
//! even after a record was deleted by hand (docs/projects.md, "Invoices").
//!
//! The journal keeps each sequence's last number and its day, each device
//! in its own file, `invoices/series/<device>.toml` (no other device writes
//! it, so the sync never makes a conflicted copy, and an older Sioul, which
//! lists only the folder's top files, never takes it for an invoice); it is
//! written in the same step as the record, under the numbering's lock, and
//! read as the largest of every device's. A number of the journal's range
//! with no record is said, never given again.
//!
//! Since phase 3 the journal's entry of each number also keeps the SHA-256
//! of its record's bytes as they were written at issue (`records`): the
//! record is never written again (its life lives apart, `lives`), so a
//! record whose bytes differ from it was changed outside Sioul, which the
//! window says (`invoice::outside`). A record from before has no entry.

use super::record::Invoice;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The journal's folder, in the invoices' folder: a file per device.
pub const FOLDER: &str = "series";
/// The journal of phase 1's first builds, one file beside the records: read too.
pub const OLD_JOURNAL: &str = "series.toml";
/// The numbering's lock, in the invoices' folder: one number at a time on this device.
pub const LOCK: &str = "numbering";
/// The usual pattern: the year, a dash, three digits at least.
pub const PATTERN: &str = "{YYYY}-{N:3}";
/// The format of the journals this Sioul writes.
pub const FORMAT: u32 = 1;

/// How often numbers start again from 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reset {
    #[default]
    Yearly,
    Never,
    /// Each day: a sale's index within its day, as an accountant may number
    /// sales made by hand ("{YYYY}{MM}{DD}{N}": 202612281, 202612282…).
    Daily,
}

impl Reset {
    pub fn named(name: &str) -> Reset {
        match name {
            "never" => Reset::Never,
            "daily" => Reset::Daily,
            _ => Reset::Yearly,
        }
    }

    /// Its name in the settings: "yearly", "never", "daily".
    pub fn id(self) -> &'static str {
        match self {
            Reset::Yearly => "yearly",
            Reset::Never => "never",
            Reset::Daily => "daily",
        }
    }
}

/// One part of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Year4,
    Year2,
    Month,
    /// The day of the month, two digits.
    Day,
    /// The counter, at least this many digits.
    N(usize),
}

/// A numbering pattern, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    parts: Vec<Part>,
    reset: Reset,
}

/// What `Pattern::with_reset` says of numbers asked to start again each
/// year without the year in them (said in words by `life::checks`).
pub const NEEDS_YEAR: &str = "numbers that start again each year have the year in them, {YYYY}";
/// The same, of numbers asked to start again each day without the whole day in them.
pub const NEEDS_DAY: &str = "numbers that start again each day have the whole day in them, {YYYY}{MM}{DD}";

/// Whether `parts` may start again as `reset` says: each year with the year
/// in them, each day with the year, the month and the day.
fn fits(parts: &[Part], reset: Reset) -> Result<(), &'static str> {
    let year = parts.iter().any(|p| matches!(p, Part::Year4 | Part::Year2));
    match reset {
        Reset::Yearly if !year => Err(NEEDS_YEAR),
        Reset::Daily if !(year && parts.contains(&Part::Month) && parts.contains(&Part::Day)) => Err(NEEDS_DAY),
        _ => Ok(()),
    }
}

impl Pattern {
    /// `text` read: `{YYYY}`, `{YY}`, `{MM}`, `{DD}`, `{N}` or `{N:k}` (k
    /// digits at least), the rest as written. Refused, in words, without
    /// exactly one counter, restarting each year without the year in it, or
    /// each day without the whole day.
    pub fn parse(text: &str, reset: Reset) -> Result<Pattern, String> {
        let mut parts = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            match rest.find('{') {
                Some(0) => {
                    let end = rest.find('}').ok_or_else(|| format!("“{text}”: a brace is not closed"))?;
                    let token = &rest[1..end];
                    parts.push(match token {
                        "YYYY" => Part::Year4,
                        "YY" => Part::Year2,
                        "MM" => Part::Month,
                        "DD" => Part::Day,
                        "N" => Part::N(1),
                        _ => match token.strip_prefix("N:").and_then(|w| w.parse::<usize>().ok()) {
                            Some(width) if (1..=12).contains(&width) => Part::N(width),
                            _ => return Err(format!("“{text}”: {{{token}}} is not a part of a number")),
                        },
                    });
                    rest = &rest[end + 1..];
                }
                Some(at) => {
                    parts.push(Part::Text(rest[..at].to_string()));
                    rest = &rest[at..];
                }
                None => {
                    parts.push(Part::Text(rest.to_string()));
                    rest = "";
                }
            }
        }
        if parts.iter().filter(|p| matches!(p, Part::N(_))).count() != 1 {
            return Err(format!("“{text}”: a pattern has one counter, {{N}} or {{N:3}}"));
        }
        if let Err(why) = fits(&parts, reset) {
            return Err(format!("“{text}”: {why}"));
        }
        Ok(Pattern { parts, reset })
    }

    /// How often its numbers start again from 1.
    pub fn reset(&self) -> Reset {
        self.reset
    }

    /// The same pattern, starting again as `reset` says: refused in words
    /// when it would start again each year without the year in it.
    pub fn with_reset(&self, reset: Reset) -> Result<Pattern, String> {
        fits(&self.parts, reset).map_err(str::to_string)?;
        Ok(Pattern { parts: self.parts.clone(), reset })
    }

    /// The pattern of Sioul before November 2026: an empty prefix, the year
    /// and three digits, again from 1 each January; a prefix of your own and
    /// three digits, never again from 1 (F-041, F-042…).
    pub fn of_prefix(prefix: &str) -> Pattern {
        let prefix = prefix.trim();
        if prefix.is_empty() {
            Pattern::parse(PATTERN, Reset::Yearly).expect("the usual pattern reads")
        } else {
            Pattern { parts: vec![Part::Text(prefix.to_string()), Part::N(3)], reset: Reset::Never }
        }
    }

    /// The sequence numbers of `day` belong to, as the journal names it: the
    /// pattern with the year written in when it restarts each year
    /// ("2026-{N:3}"), the whole day when it restarts each day ("20261228{N}").
    pub fn sequence(&self, day: Date) -> String {
        self.parts
            .iter()
            .map(|p| match p {
                Part::Text(t) => t.replace('{', "{{").replace('}', "}}"),
                Part::Year4 if self.reset != Reset::Never => format!("{:04}", day.year()),
                Part::Year2 if self.reset != Reset::Never => format!("{:02}", day.year() % 100),
                Part::Month if self.reset == Reset::Daily => format!("{:02}", day.month()),
                Part::Day if self.reset == Reset::Daily => format!("{:02}", day.day()),
                Part::Year4 => "{YYYY}".into(),
                Part::Year2 => "{YY}".into(),
                Part::Month => "{MM}".into(),
                Part::Day => "{DD}".into(),
                Part::N(1) => "{N}".into(),
                Part::N(w) => format!("{{N:{w}}}"),
            })
            .collect()
    }

    /// The number `n` of `day`'s sequence.
    pub fn number(&self, day: Date, n: u64) -> String {
        self.parts
            .iter()
            .map(|p| match p {
                Part::Text(t) => t.clone(),
                Part::Year4 => format!("{:04}", day.year()),
                Part::Year2 => format!("{:02}", day.year() % 100),
                Part::Month => format!("{:02}", day.month()),
                Part::Day => format!("{:02}", day.day()),
                Part::N(w) => format!("{n:0w$}"),
            })
            .collect()
    }

    /// The counter of `number` when it belongs to `day`'s sequence.
    /// One past `MOST` is no number of a sequence.
    pub fn counter(&self, day: Date, number: &str) -> Option<u64> {
        let number = reading(number);
        let mut rest = number.as_str();
        let mut found = None;
        let year = |digits: usize, rest: &mut &str, wanted: Option<String>| -> Option<()> {
            let head = rest.get(..digits)?;
            if !head.bytes().all(|b| b.is_ascii_digit()) || wanted.is_some_and(|w| w != head) {
                return None;
            }
            *rest = &rest[digits..];
            Some(())
        };
        for (i, part) in self.parts.iter().enumerate() {
            match part {
                Part::Text(t) => {
                    let text = one_case(t);
                    let text = if i == 0 { text.trim_start() } else { text.as_str() };
                    rest = rest.strip_prefix(if i + 1 == self.parts.len() { text.trim_end() } else { text })?;
                }
                Part::Year4 => year(4, &mut rest, (self.reset != Reset::Never).then(|| format!("{:04}", day.year())))?,
                Part::Year2 => year(2, &mut rest, (self.reset != Reset::Never).then(|| format!("{:02}", day.year() % 100)))?,
                Part::Month => year(2, &mut rest, (self.reset == Reset::Daily).then(|| format!("{:02}", day.month())))?,
                Part::Day => year(2, &mut rest, (self.reset == Reset::Daily).then(|| format!("{:02}", day.day())))?,
                Part::N(_) => {
                    // The counter's digits run up to what the next part starts with.
                    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                    let take = match self.parts.get(i + 1) {
                        Some(Part::Text(_)) | None => digits,
                        // A year or month right after the counter: the last digits are theirs.
                        Some(Part::Year4) => digits.checked_sub(4)?,
                        Some(Part::Year2 | Part::Month | Part::Day) => digits.checked_sub(2)?,
                        Some(Part::N(_)) => return None,
                    };
                    if take == 0 {
                        return None;
                    }
                    found = rest[..take].parse::<u64>().ok().filter(|n| *n <= MOST);
                    rest = &rest[take..];
                }
            }
        }
        if rest.is_empty() { found } else { None }
    }
}

/// The largest counter of a sequence. A number that says more (a service's, a
/// file's) is none of Sioul's.
pub const MOST: u64 = 999_999_999_999;

/// Its letters in one case, its spaces one where they follow one another.
fn one_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !c.is_whitespace() {
            out.extend(c.to_uppercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out
}

/// A number as Sioul reads it everywhere, for its numbering as for telling
/// two invoices apart: neither its case nor how many spaces follow one
/// another tell anything; a space parts two numbers (« 1 23 », « 12 3 »).
pub fn reading(number: &str) -> String {
    one_case(number).trim().to_string()
}

/// One sequence's last number given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    pub last: u64,
    pub number: String,
    pub day: String,
}

/// The series journal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    #[serde(default = "first_format")]
    pub format: u32,
    #[serde(default)]
    pub series: BTreeMap<String, Last>,
    /// Each number this device issued since phase 3: the SHA-256 of its
    /// record's bytes as written at issue. An older journal has none; a
    /// Sioul that does not know the table reads past it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub records: BTreeMap<String, String>,
}

fn first_format() -> u32 {
    1
}

impl Journal {
    /// Every device's journal of the invoices' folder `dir`, each sequence
    /// at the largest last number any says; empty when there is none yet
    /// (the records and the claims still count). A file that does not read
    /// counts for nothing.
    pub fn load(dir: &Path) -> Journal {
        let mut paths: Vec<std::path::PathBuf> = crate::files::read_dir(dir.join(FOLDER)).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
        paths.sort();
        paths.push(dir.join(OLD_JOURNAL));
        let mut out = Journal::default();
        // A newer Sioul's journal read where it can be: its last numbers count all the same.
        for journal in paths.iter().filter_map(|p| crate::files::read_to_string(p).ok()).filter_map(|t| toml::from_str::<Journal>(&t).ok()) {
            for (sequence, last) in journal.series {
                if out.series.get(&sequence).is_none_or(|kept| kept.last < last.last) {
                    out.series.insert(sequence, last);
                }
            }
            // A number's hash as the device that issued it wrote it (one device issues a number).
            for (number, sha) in journal.records {
                out.records.entry(number).or_insert(sha);
            }
        }
        out
    }

    /// This device's own journal file.
    pub fn own_path(dir: &Path, device: &str) -> std::path::PathBuf {
        let name: String = device.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
        let name = if name.trim_matches('-').is_empty() { "here".to_string() } else { name };
        dir.join(FOLDER).join(format!("{name}.toml"))
    }

    /// This device's own journal: what it gave.
    pub fn own(dir: &Path, device: &str) -> Option<Journal> {
        crate::files::read_to_string(Journal::own_path(dir, device)).ok().and_then(|t| toml::from_str(&t).ok())
    }

    /// Written as this device's own journal, whole, through a file beside
    /// it; never over one a newer Sioul wrote.
    pub fn save(&self, dir: &Path, device: &str) -> Result<(), String> {
        let path = Journal::own_path(dir, device);
        if crate::files::read_to_string(&path).is_ok_and(|t| super::lives::format_of(&t) > FORMAT) {
            return Err(format!("{}: written by a newer Sioul; update Sioul on this device to issue invoices here.", path.display()));
        }
        // This device's journal there but unreadable: `load` passed it over, and
        // written over, its numbers would be lost (the audit of 24 December 2026).
        crate::filelock::writable_over::<Journal>(&path, crate::filelock::Form::Toml)?;
        let text = toml::to_string(&Journal { format: FORMAT, ..self.clone() }).map_err(|e| e.to_string())?;
        super::write_whole(&path, &text)?;
        crate::changes::said(crate::changes::Kind::Issued);
        Ok(())
    }

    /// The journals of `dir` a newer Sioul wrote: read where they can be, never written here.
    pub fn newer(dir: &Path) -> Vec<std::path::PathBuf> {
        let mut paths: Vec<std::path::PathBuf> = crate::files::read_dir(dir.join(FOLDER)).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
        paths.push(dir.join(OLD_JOURNAL));
        paths.retain(|p| crate::files::read_to_string(p).is_ok_and(|t| super::lives::format_of(&t) > FORMAT));
        paths.sort();
        paths
    }

    /// Each sequence's last number, as a device's claim carries them.
    pub fn lasts(&self) -> BTreeMap<String, u64> {
        self.series.iter().map(|(k, v)| (k.clone(), v.last)).collect()
    }
}

/// The next number of `pattern` on `day`, and its counter: one more than
/// the largest of the journal, of `records` (unreadable ones too) and of
/// `claimed` (every device's claim, `sioul_sync::lease::Claim::series`).
/// A counter that never starts again, in a number with its year, goes on
/// from the last number issued (the latest record's, and this year's own
/// largest, journal and claims with it, so that no number is given twice),
/// never from the largest of every year: "never from 1 again" chosen after
/// 2025-041 and 2026-016 gives 2026-017, not 2026-042 (the second review of
/// phase 3, R12).
pub fn next(pattern: &Pattern, day: Date, journal: &Journal, records: &[Invoice], claimed: &BTreeMap<String, u64>) -> (String, u64) {
    let known = |sequence: &str| journal.series.get(sequence).map_or(0, |l| l.last).max(claimed.get(sequence).copied().unwrap_or(0));
    let with_year = pattern.parts.iter().any(|p| matches!(p, Part::Year4 | Part::Year2));
    let in_records = match pattern.with_reset(Reset::Yearly) {
        Ok(yearly) if pattern.reset == Reset::Never && with_year => {
            let last = records.iter().filter_map(|r| pattern.counter(day, &r.number).map(|n| (r.date.as_str(), n))).max().map_or(0, |(_, n)| n);
            let this_year = records.iter().filter_map(|r| yearly.counter(day, &r.number)).max().unwrap_or(0);
            last.max(this_year).max(known(&yearly.sequence(day)))
        }
        _ => records.iter().filter_map(|r| pattern.counter(day, &r.number)).max().unwrap_or(0),
    };
    let n = in_records.max(known(&pattern.sequence(day))).saturating_add(1);
    (pattern.number(day, n), n)
}

/// Numbers of a sequence the journal gave that follow one another, with no record here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    pub sequence: String,
    /// The first one's counter, and the last one's: the same when it is alone.
    pub counter: u64,
    pub last: u64,
    /// The first number itself and the last one, when the sequence says them
    /// whole (its year written in, no month): else only the counters are known.
    pub number: Option<String>,
    pub last_number: Option<String>,
}

/// The numbers of each sequence of the journal, up to its last, with no
/// record in `records`, in runs: said, never given again. Its work is by the
/// records there are, whatever the journal's last number.
pub fn missing(journal: &Journal, records: &[Invoice]) -> Vec<Missing> {
    let mut out = Vec::new();
    for (sequence, last) in &journal.series {
        let Ok(day) = last.day.parse::<Date>() else { continue };
        // The sequence as a pattern of its own: its year written in when it restarts each year.
        let Ok(pattern) = Pattern::parse(sequence, Reset::Never) else { continue };
        let whole = !pattern.parts.iter().any(|p| matches!(p, Part::Year4 | Part::Year2 | Part::Month | Part::Day));
        let have: std::collections::BTreeSet<u64> = records.iter().filter_map(|r| pattern.counter(day, &r.number)).collect();
        let named = |n: u64| whole.then(|| pattern.number(day, n));
        let mut from = 1;
        for held in have.into_iter().filter(|n| (1..=last.last).contains(n)).chain([last.last.saturating_add(1)]) {
            if held > from {
                out.push(Missing { sequence: sequence.clone(), counter: from, last: held - 1, number: named(from), last_number: named(held - 1) });
            }
            from = held.saturating_add(1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn numbered(numbers: &[&str]) -> Vec<Invoice> {
        numbers.iter().map(|n| Invoice { number: n.to_string(), ..Invoice::default() }).collect()
    }

    /// "Never from 1 again" on a numbering with its year goes on from the
    /// last number issued, never from the largest of every year (the second
    /// review of phase 3, R12); no number of the year is given twice.
    #[test]
    fn never_from_1_again_goes_on_from_the_last_number() {
        let never = Pattern::parse(PATTERN, Reset::Never).unwrap();
        let dated = |pairs: &[(&str, &str)]| -> Vec<Invoice> { pairs.iter().map(|(n, d)| Invoice { number: n.to_string(), date: d.to_string(), ..Invoice::default() }).collect() };
        let (none, claims) = (Journal::default(), BTreeMap::new());
        let records = dated(&[("2025-041", "2025-12-18"), ("2026-015", "2026-11-02"), ("2026-016", "2026-11-10")]);
        assert_eq!(next(&never, day("2026-11-17"), &none, &records, &claims).0, "2026-017");
        // The year after: on from 2026's last, never from 1, never from 2025's 41.
        assert_eq!(next(&never, day("2027-01-05"), &none, &records, &claims).0, "2027-017");
        // A number of this year above the last by date is never given twice.
        let odd = dated(&[("2026-030", "2026-03-01"), ("2026-016", "2026-11-10")]);
        assert_eq!(next(&never, day("2026-11-17"), &none, &odd, &claims).0, "2026-031");
        // What this year's journal gave under the yearly sequence, its record not here, counts too.
        let mut journal = Journal::default();
        journal.series.insert("2026-{N:3}".into(), Last { last: 20, ..Last::default() });
        assert_eq!(next(&never, day("2026-11-17"), &journal, &records, &claims).0, "2026-021");
        // Without the year in the number, as before: one more than the largest.
        let plain = Pattern::parse("F-{N:3}", Reset::Never).unwrap();
        assert_eq!(next(&plain, day("2027-01-02"), &none, &numbered(&["F-041", "F-007"]), &claims).0, "F-042");
    }

    #[test]
    fn numbers_follow_their_pattern() {
        let usual = Pattern::parse(PATTERN, Reset::Yearly).unwrap();
        assert_eq!(usual, Pattern::of_prefix(""));
        assert_eq!(usual.sequence(day("2026-11-16")), "2026-{N:3}");
        assert_eq!(usual.number(day("2026-11-16"), 7), "2026-007");
        assert_eq!(usual.number(day("2026-11-16"), 1000), "2026-1000");
        assert_eq!(usual.counter(day("2026-11-16"), "2026-042"), Some(42));
        assert_eq!(usual.counter(day("2026-11-16"), "2025-042"), None, "last year's sequence");
        assert_eq!(usual.counter(day("2026-11-16"), "2026-042b"), None);
        let none = Journal::default();
        let claims = BTreeMap::new();
        assert_eq!(next(&usual, day("2026-11-16"), &none, &numbered(&["2026-001", "2025-007"]), &claims).0, "2026-002");
        assert_eq!(next(&usual, day("2027-01-02"), &none, &numbered(&["2026-001"]), &claims).0, "2027-001", "again from 1 in January");
        // A prefix of your own never starts again.
        let own = Pattern::of_prefix("F-");
        assert_eq!(next(&own, day("2027-01-02"), &none, &numbered(&["F-041"]), &claims).0, "F-042");
        // The year kept, counted on whatever the year.
        let on = Pattern::parse("F{YY}/{N:4}", Reset::Never).unwrap();
        assert_eq!(on.sequence(day("2026-01-01")), "F{YY}/{N:4}");
        assert_eq!(next(&on, day("2027-03-01"), &none, &numbered(&["F26/0041"]), &claims).0, "F27/0042");
        // The counter before the year.
        let before = Pattern::parse("{N:3}-{YYYY}", Reset::Yearly).unwrap();
        assert_eq!(before.counter(day("2026-05-05"), "012-2026"), Some(12));
        assert!(Pattern::parse("{YYYY}-001", Reset::Yearly).is_err(), "no counter");
        assert!(Pattern::parse("F-{N}", Reset::Yearly).is_err(), "restarting each year without the year");
        assert!(Pattern::parse("{YYYY}-{Q}-{N}", Reset::Yearly).is_err());
    }

    /// Numbers that start again each day, as an accountant may number the
    /// sales made by hand ({YYYY}{MM}{DD}{N}: the day, then its index): the
    /// whole day is written in the sequence, the counter starts again from 1
    /// the next day, yesterday's numbers count for nothing today, and a
    /// pattern without the whole day is refused in words.
    #[test]
    fn numbers_may_start_again_each_day() {
        let daily = Pattern::parse("{YYYY}{MM}{DD}{N}", Reset::Daily).unwrap();
        let (none, claims) = (Journal::default(), BTreeMap::new());
        assert_eq!(daily.sequence(day("2026-12-28")), "20261228{N}");
        assert_eq!(daily.number(day("2026-12-28"), 3), "202612283");
        assert_eq!(daily.counter(day("2026-12-28"), "2026122812"), Some(12));
        assert_eq!(daily.counter(day("2026-12-29"), "2026122812"), None, "another day's sequence");
        let records = numbered(&["202612281", "202612282", "202612271"]);
        assert_eq!(next(&daily, day("2026-12-28"), &none, &records, &claims).0, "202612283");
        assert_eq!(next(&daily, day("2026-12-29"), &none, &records, &claims).0, "202612291", "again from 1 the next day");
        let mut journal = Journal::default();
        journal.series.insert("20261228{N}".into(), Last { last: 9, number: "202612289".into(), day: "2026-12-28".into() });
        assert_eq!(next(&daily, day("2026-12-28"), &journal, &records, &claims).0, "2026122810", "the journal holds the day's numbers");
        assert_eq!(missing(&journal, &records).iter().filter_map(|m| m.number.clone()).next().as_deref(), Some("202612283"), "a number of the day with no record is said");
        // With dashes and a width, and the reset named as the settings write it.
        let dashed = Pattern::parse("V-{YY}{MM}{DD}-{N:2}", Reset::named("daily")).unwrap();
        assert_eq!((dashed.reset().id(), dashed.number(day("2027-01-05"), 4)), ("daily", "V-270105-04".to_string()));
        for wrong in ["{YYYY}-{N}", "{YYYY}{MM}{N}", "{MM}{DD}{N}"] {
            assert!(Pattern::parse(wrong, Reset::Daily).unwrap_err().contains(NEEDS_DAY), "{wrong}");
        }
        assert_eq!(Pattern::parse(PATTERN, Reset::Yearly).unwrap().with_reset(Reset::Daily).unwrap_err(), NEEDS_DAY);
        // A day in a pattern that starts again each year: written, never checked against the day asked.
        let yearly = Pattern::parse("{YYYY}{MM}{DD}-{N:3}", Reset::Yearly).unwrap();
        assert_eq!(yearly.counter(day("2026-12-28"), "20260301-007"), Some(7));
    }

    /// The work is by the numbers there are, never by their size.
    #[test]
    fn a_number_far_above_the_others_costs_nothing() {
        let usual = Pattern::of_prefix("");
        let mut journal = Journal::default();
        journal.series.insert("2026-{N:3}".into(), Last { last: 1_000_000_000_000, number: "2026-1000000000000".into(), day: "2026-11-10".into() });
        let gone = missing(&journal, &numbered(&["2026-001", "2026-003"]));
        assert_eq!(gone.iter().map(|m| (m.counter, m.last)).collect::<Vec<_>>(), [(2, 2), (4, 1_000_000_000_000)]);
        // One no sequence can hold is none of it: the next is as if it were not there.
        for huge in ["2026-18446744073709551615", "2026-18446744073709551616", "2026-1000000000000"] {
            assert_eq!(next(&usual, day("2026-11-16"), &Journal::default(), &numbered(&["2026-004", huge]), &BTreeMap::new()).0, "2026-005", "{huge}");
        }
    }

    /// Case and doubled spaces tell nothing; a space parts two numbers.
    #[test]
    fn a_number_is_read_one_way() {
        let pattern = Pattern::parse("F-{YYYY} {N:3}", Reset::Yearly).unwrap();
        for written in ["F-2026 004", "f-2026  004", " F-2026\u{a0}004 "] {
            assert_eq!(pattern.counter(day("2026-11-16"), written), Some(4), "{written}");
        }
        assert_eq!(pattern.counter(day("2026-11-16"), "F-2026004"), None);
        assert_ne!(reading("1 23"), reading("12 3"));
    }

    /// A number is never given twice: the journal remembers past a record
    /// deleted by hand, and another device's claim past a record not come yet.
    #[test]
    fn the_journal_and_the_claims_hold_the_numbers() {
        let usual = Pattern::of_prefix("");
        let today = day("2026-11-16");
        let mut journal = Journal::default();
        journal.series.insert("2026-{N:3}".into(), Last { last: 5, number: "2026-005".into(), day: "2026-11-10".into() });
        let records = numbered(&["2026-001", "2026-002", "2026-003", "2026-005"]);
        assert_eq!(next(&usual, today, &journal, &records, &BTreeMap::new()).0, "2026-006", "2026-005's record deleted: still given");
        let claimed = BTreeMap::from([("2026-{N:3}".to_string(), 8u64)]);
        assert_eq!(next(&usual, today, &journal, &records, &claimed).0, "2026-009");
        assert_eq!(missing(&journal, &records).into_iter().map(|m| m.number).collect::<Vec<_>>(), [Some("2026-004".to_string())]);
        // Two that follow one another are one run.
        let run = missing(&journal, &numbered(&["2026-001", "2026-004"])).into_iter().map(|m| (m.counter, m.last, m.last_number)).collect::<Vec<_>>();
        assert_eq!(run, [(2, 3, Some("2026-003".to_string())), (5, 5, Some("2026-005".to_string()))]);
        // A month in the pattern: the missing counter is said, its month not guessed.
        let mut monthly = Journal::default();
        monthly.series.insert("F2026{MM}-{N:3}".into(), Last { last: 2, number: "F202611-002".into(), day: "2026-11-10".into() });
        let gone = missing(&monthly, &numbered(&["F202603-001"]));
        assert_eq!((gone.len(), gone[0].counter, gone[0].number.clone()), (1, 2, None));
        // Each device its own file, read as the largest of all.
        let dir = std::env::temp_dir().join(format!("sioul-series-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        journal.save(&dir, "desk").unwrap();
        let mut laptop = Journal::default();
        laptop.series.insert("2026-{N:3}".into(), Last { last: 3, number: "2026-003".into(), day: "2026-11-01".into() });
        laptop.save(&dir, "laptop").unwrap();
        assert_eq!(Journal::load(&dir).lasts(), BTreeMap::from([("2026-{N:3}".to_string(), 5u64)]));
        assert_eq!(Journal::own(&dir, "laptop").map(|j| j.lasts()), Some(BTreeMap::from([("2026-{N:3}".to_string(), 3u64)])));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
