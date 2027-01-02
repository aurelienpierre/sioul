// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Paper letters (docs/porch.md, "Paper letters"): a scan, a phone photo or a
//! PDF dropped in a folder (by you, or a helper who opens the post), read by
//! OCR, then understood by rules (the `letters` word lists, docs/words.md):
//! who sent it, what it is, the amount, and the
//! date by which something is asked, as a date, legal delays included ("dans
//! un délai de deux mois à compter de la notification"). It waits outside like
//! mail, and comes as a card in the Porch's window, with a task for its date
//! and its scan filed. The envelope stays outside; the date is computed once.
//!
//! The not-knowing costs more than the work; a date written "within 30 days"
//! is remembered by no one (time-based remembering fails, Landsiedel et al.
//! 2017); clearer material and the amount shown raise what people claim
//! (Bhargava & Manoli 2015).
//!
//! `letters/letters.toml` among Sioul's lists (the notes folder's root until
//! this device's lists moved, then the data folder's `records/`), each
//! letter's text beside it (`letters/<id>.txt`), the scans filed by year in
//! the letters' folder (the notes folder's `letters/` until then, its
//! `file` named from that folder: `storage::Docs`); a scan linked
//! from elsewhere (the Letters page's "Link scans…", `Letter::linked`) stays
//! where it is, never copied, never moved.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::money::Money;
use crate::words::{LetterWords, Words};
use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;
use std::path::{Path, PathBuf};

mod record;
pub use record::{Field, Put, Refused, guessed_sender, subject_of};

pub const FOLDER: &str = "letters";
pub const MANIFEST: &str = "letters.toml";

/// What a letter is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// "Mise en demeure": a last formal step before others.
    FormalNotice,
    /// A decision, with its ways of appeal.
    Decision,
    TaxNotice,
    Reminder,
    Bill,
    Appointment,
    Acknowledgment,
    Attestation,
    Contract,
    #[default]
    Other,
}

impl Kind {
    pub const ALL: [Kind; 10] = [Kind::FormalNotice, Kind::Decision, Kind::TaxNotice, Kind::Reminder, Kind::Bill, Kind::Appointment, Kind::Acknowledgment, Kind::Attestation, Kind::Contract, Kind::Other];

    pub fn id(self) -> &'static str {
        match self {
            Kind::FormalNotice => "formal-notice",
            Kind::Decision => "decision",
            Kind::TaxNotice => "tax-notice",
            Kind::Reminder => "reminder",
            Kind::Bill => "bill",
            Kind::Appointment => "appointment",
            Kind::Acknowledgment => "acknowledgment",
            Kind::Attestation => "attestation",
            Kind::Contract => "contract",
            Kind::Other => "other",
        }
    }

    pub fn of(id: &str) -> Kind {
        Kind::ALL.into_iter().find(|k| k.id() == id).unwrap_or_default()
    }
}

/// Where a letter stands (`state` in `letters.toml`, format 2): received
/// from someone, sent by the person, or a draft still to send. Every letter
/// written before the field is received. Its scan is filed under the state's
/// folder (`State::id`): `received/`, `sent/`, `draft/` in the letters'
/// folder, stable names whatever the language, so that every device of the
/// sharing, in any language, finds one layout; the window shows them in
/// the person's words (`letters-state-<id>`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    #[default]
    Received,
    Sent,
    Draft,
}

impl State {
    pub const ALL: [State; 3] = [State::Received, State::Sent, State::Draft];

    pub fn id(self) -> &'static str {
        match self {
            State::Received => "received",
            State::Sent => "sent",
            State::Draft => "draft",
        }
    }

    /// The state of that id; None for another word.
    pub fn of(id: &str) -> Option<State> {
        State::ALL.into_iter().find(|s| s.id() == id.trim())
    }
}

/// The format `letters.toml` is written in: 2 since each letter has a state
/// and the scans are filed under `<state>/[<folders>/]<year>/`. Written as
/// `version = 2`; an older Sioul reads the file without it and writes it
/// back without it (and without the states): the next change on a newer
/// device files the scans it finds in the older `<year>/` layout again, and
/// reads each letter's state back from its scan's folder (`state_in_file`).
pub const VERSION: i64 = 2;

/// The keys a letter's table holds that this version reads; any other is
/// kept as written (`Letter::extra`), never dropped.
const KNOWN_KEYS: &[&str] = &["id", "file", "source", "sender", "why", "reference", "addressee", "case", "project", "status", "task", "task_elsewhere", "problem", "kind", "amount", "received", "dated", "deadline", "appointment", "time", "registered", "linked", "tags", "state", "markdown", "subject", "sender_address", "said", "by_agent"];

/// Folded words, punctuation as spaces, padded: " avis d impot 2026 ".
fn plain(text: &str) -> String {
    let words: String = crate::text::fold(text).into_iter().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Whether a plain text holds one of the phrases, each as `plain` writes it, whole words.
fn has(text: &str, phrases: &[String]) -> bool {
    phrases.iter().any(|p| {
        let p = plain(p);
        let p = p.trim();
        !p.is_empty() && text.contains(&format!(" {p} "))
    })
}

/// What a letter says, read by rules (`read`) and put right by the person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// Who sent it; for a letter the person sent, to whom.
    pub sender: String,
    /// What it is: a formal notice, a decision, a tax notice, a reminder, a bill, an appointment… (`Kind`).
    pub kind: Kind,
    /// An amount it asks or gives, in the books' currency.
    pub amount: Option<Money>,
    /// The letter's own date ("Paris, le 3 octobre 2026").
    pub dated: Option<Date>,
    /// The date by which something is asked, and the words that set it.
    pub deadline: Option<Date>,
    /// What it asks, or a line about it: the words that set its date, or the person's own.
    pub why: String,
    /// An appointment: its day, and its time when written.
    pub appointment: Option<(Date, Option<(i8, i8)>)>,
    /// Sent registered, with acknowledgment of receipt.
    pub registered: bool,
    /// Your number with them: "Numéro allocataire : 1234567".
    pub reference: String,
    /// Whom it is addressed to, as its address block writes them, without
    /// "Madame", "M." and the like: "Léa MARTIN" (`addressee_of`); "" when
    /// no block was found. Matched to persons by their full name
    /// (`persons::Persons::addressed`).
    pub addressee: String,
    /// What it is about, on one line: what follows "Objet :" or "Subject:"; "" when it says none (`subject_of`).
    pub subject: String,
    /// The sender's postal address, line by line, as the person or an agent gives it: never filled
    /// by a reading. `Letters::sender_address` says which address is the sender's.
    pub sender_address: String,
}

/// A list's words as `plain` writes them, without empty ones.
fn normal(list: &[String]) -> Vec<String> {
    list.iter().map(|w| plain(w).trim().to_string()).filter(|w| !w.is_empty()).collect()
}

/// Named lists by their number ("10" → the names of October), as `plain` writes them.
fn numbered(list: &crate::words::Named) -> Vec<(i64, Vec<String>)> {
    list.iter().filter_map(|(n, names)| Some((n.trim().parse().ok()?, normal(names)))).collect()
}

/// The dates written in a plain text, with where each starts (in words):
/// "15 novembre 2026", "1er octobre 2026", "15/11/2026", "15.11.26", "November 15, 2026".
fn dates(lw: &LetterWords, words: &[&str]) -> Vec<(usize, Date)> {
    let mut out = Vec::new();
    let months = numbered(&lw.months);
    let ordinals = normal(&lw.ordinals);
    let month = |w: &str| months.iter().find(|(_, names)| names.iter().any(|n| n == w)).and_then(|(m, _)| i8::try_from(*m).ok());
    let year = |w: &str| w.parse::<i16>().ok().filter(|y| (1990..=2100).contains(y));
    let day = |w: &str| ordinals.iter().fold(w, |w, suffix| w.trim_end_matches(suffix.as_str())).parse::<i8>().ok().filter(|d| (1..=31).contains(d));
    let mut i = 0;
    while i < words.len() {
        // 15 novembre 2026
        if let (Some(d), Some(m), Some(y)) = (day(words[i]), words.get(i + 1).and_then(|w| month(w)), words.get(i + 2).and_then(|w| year(w)))
            && let Ok(date) = Date::new(y, m, d)
        {
            out.push((i, date));
            i += 3;
            continue;
        }
        // November 15 2026
        if let (Some(m), Some(d), Some(y)) = (month(words[i]), words.get(i + 1).and_then(|w| day(w)), words.get(i + 2).and_then(|w| year(w)))
            && let Ok(date) = Date::new(y, m, d)
        {
            out.push((i, date));
            i += 3;
            continue;
        }
        // 15 11 2026 (from 15/11/2026, once punctuation is a space)
        if let (Some(d), Some(m), Some(y)) = (day(words[i]), words.get(i + 1).and_then(|w| w.parse::<i8>().ok()).filter(|m| (1..=12).contains(m)), words.get(i + 2))
            && words[i].len() <= 2
            && let Some(y) = year(y).or_else(|| y.parse::<i16>().ok().filter(|y| *y < 100 && y.to_string().len() <= 2).map(|y| 2000 + y))
            && let Ok(date) = Date::new(y, m, d)
        {
            out.push((i, date));
            i += 3;
            continue;
        }
        i += 1;
    }
    out
}

/// A number written as a word (`LetterWords::numbers`) or in digits, up to a year's days.
fn number_word(numbers: &[(i64, Vec<String>)], w: &str) -> Option<i64> {
    numbers.iter().find(|(_, names)| names.iter().any(|n| n == w)).map(|(n, _)| *n).or_else(|| w.parse().ok().filter(|n: &i64| *n > 0 && *n <= 366))
}

/// Reads a letter's text. `received` is the day it came (its scan's day):
/// a delay counted from the notification counts from there. The words
/// looked for are the `letters` lists of the word packs in use, with your
/// changes (`words::LetterWords`): bodies, kinds, months, delays…
pub fn read(looked: &Words, text: &str, received: Date) -> Reading {
    let lw = &looked.letters;
    let mut reading = Reading::default();
    let all = plain(text);
    let words: Vec<&str> = all.split_whitespace().collect();
    // Who: a known body in the first lines, else the first line of the letterhead.
    let head: String = text.lines().map(str::trim).filter(|l| !l.is_empty()).take(25).collect::<Vec<_>>().join("\n");
    let head_plain = plain(&head);
    reading.sender = lw.senders.iter().find(|(_, phrases)| has(&head_plain, phrases)).or_else(|| lw.senders.iter().find(|(_, phrases)| has(&all, phrases))).map(|(name, _)| name.clone()).unwrap_or_else(|| first_column(text.lines().map(str::trim).find(|l| l.chars().filter(|c| c.is_alphabetic()).count() >= 3).unwrap_or("")).chars().take(60).collect());
    // What it is, the gravest first.
    let k = &lw.kinds;
    reading.kind = if has(&all, &k.formal_notice) {
        Kind::FormalNotice
    } else if has(&all, &k.tax_notice) {
        Kind::TaxNotice
    } else if has(&all, &k.decision) && has(&all, &k.decision_appeal) {
        Kind::Decision
    } else if has(&all, &k.reminder) {
        Kind::Reminder
    } else if has(&all, &k.appointment) {
        Kind::Appointment
    } else if has(&all, &k.bill) {
        Kind::Bill
    } else if has(&all, &k.acknowledgment) {
        Kind::Acknowledgment
    } else if has(&all, &k.attestation) {
        Kind::Attestation
    } else if has(&all, &k.contract) {
        Kind::Contract
    } else {
        Kind::Other
    };
    reading.registered = has(&all, &lw.registered) && has(&all, &lw.registered_receipt);
    // The amount: on a line that asks for it, else the first one after a word that names one.
    reading.amount = text
        .lines()
        .find(|line| has(&plain(line), &lw.asks))
        .and_then(|line| crate::money::find_amount(&looked.money, line))
        .or_else(|| crate::money::find_amount(&looked.money, text))
        .map(|a| Money(a.money.cents().abs()));
    let found = dates(lw, &words);
    // Its own date: the first date in the head, at its start ("Paris, le 3 octobre 2026").
    let head_words = head_plain.split_whitespace().count();
    reading.dated = found.iter().find(|(at, _)| *at < head_words.min(80)).map(|(_, d)| *d);
    // The deadline: a date after words that ask by when, in the lists' order.
    let before: Vec<Vec<String>> = lw.deadline.iter().map(|p| plain(p).split_whitespace().map(str::to_string).collect::<Vec<_>>()).filter(|run| !run.is_empty()).collect();
    'dates: for (at, date) in &found {
        for words_before in &before {
            let n = words_before.len();
            // The asking words within the six words before the date.
            let start = at.saturating_sub(6 + n);
            for k in start..*at {
                if k + n <= words.len() && words[k..k + n].iter().zip(words_before).all(|(a, b)| *a == b) && date >= &received.checked_sub(30.days()).unwrap_or(received) {
                    reading.deadline = Some(*date);
                    reading.why = words[k..(*at + 3).min(words.len())].join(" ");
                    break 'dates;
                }
            }
        }
    }
    // A delay: "dans un délai de deux mois à compter de la notification", "sous huitaine".
    if reading.deadline.is_none() {
        let numbers = numbered(&lw.numbers);
        let (delay_words, delay_of) = (normal(&lw.delay_words), normal(&lw.delay_of));
        let (months, days, weeks) = (normal(&lw.unit_months), normal(&lw.unit_days), normal(&lw.unit_weeks));
        let fixed: Vec<(i64, Vec<String>)> = lw.fixed_delays.iter().filter_map(|(n, phrases)| Some((n.trim().parse().ok()?, phrases))).flat_map(|(n, phrases)| phrases.iter().map(move |p| (n, plain(p).split_whitespace().map(str::to_string).collect::<Vec<_>>()))).filter(|(_, run)| !run.is_empty()).collect();
        let from_letter = normal(&lw.from_letter);
        let is = |list: &[String], w: &str| list.iter().any(|x| x == w);
        for (i, w) in words.iter().enumerate() {
            let span = if is(&delay_words, w) && i + 3 < words.len() {
                let (n, unit) = if is(&delay_of, words[i + 1]) { (number_word(&numbers, words[i + 2]), words.get(i + 3)) } else { (number_word(&numbers, words[i + 1]), words.get(i + 2)) };
                match (n, unit.copied()) {
                    (Some(n), Some(unit)) if is(&months, unit) => Some(n.months()),
                    (Some(n), Some(unit)) if is(&days, unit) => Some(n.days()),
                    (Some(n), Some(unit)) if is(&weeks, unit) => Some((n * 7).days()),
                    _ => None,
                }
            } else {
                fixed.iter().find(|(_, run)| words[i..].iter().zip(run).filter(|(a, b)| **a == b.as_str()).count() == run.len()).map(|(n, _)| n.days())
            };
            let Some(span) = span else { continue };
            // From the notification or the reception: the day it came; from the letter: its date.
            let rest = words[i..(i + 14).min(words.len())].join(" ");
            let from_the_letter = from_letter.iter().any(|p| rest.contains(p.as_str()));
            let base = if from_the_letter { reading.dated.unwrap_or(received) } else { received };
            if let Ok(date) = base.checked_add(span) {
                reading.deadline = Some(date);
                reading.why = words[i.saturating_sub(2)..(i + 10).min(words.len())].join(" ");
                break;
            }
        }
    }
    // An appointment: its day, and "à 10 h 30" / "at 10:30" after it.
    if reading.kind == Kind::Appointment
        && let Some((at, date)) = found.iter().find(|(_, d)| *d >= received)
    {
        let at_words = normal(&lw.at);
        let after: Vec<&str> = words[(*at + 3).min(words.len())..(*at + 9).min(words.len())].to_vec();
        let time = after.iter().position(|w| at_words.iter().any(|a| a == w)).and_then(|k| {
            let hour = after.get(k + 1)?.trim_end_matches('h').parse::<i8>().ok().filter(|h| (0..24).contains(h))?;
            let minute = after.get(k + 2).filter(|w| **w == "h").and_then(|_| after.get(k + 3)).or_else(|| after.get(k + 2)).and_then(|m| m.parse::<i8>().ok()).filter(|m| (0..60).contains(m)).unwrap_or(0);
            Some((hour, minute))
        });
        reading.appointment = Some((*date, time));
    }
    // The words that set the date, as the letter writes them (accents and all).
    if !reading.why.is_empty() {
        reading.why = as_written(text, &reading.why);
    }
    reading.addressee = addressee_of(text);
    reading.subject = subject_of(looked, text);
    // Your number with them, as written on its line: "Référence : 2026-ASAP-01234".
    let labels = normal(&lw.references);
    'lines: for line in text.lines() {
        let folded = plain(line);
        if !labels.iter().any(|l| folded.contains(&format!(" {l} "))) {
            continue;
        }
        let after = line.split_once(':').map_or(line, |(_, rest)| rest);
        for token in after.split_whitespace() {
            let token = token.trim_matches(|c: char| !c.is_alphanumeric());
            if token.chars().filter(char::is_ascii_digit).count() >= 4 {
                reading.reference = token.to_string();
                break 'lines;
            }
        }
    }
    reading
}

/// Whom a letter is addressed to, from its address block in its head (its
/// first 30 lines): the name line of a block ending with a postcode and a
/// town ("69006 LYON"), a civility taken off ("Madame", "M. et Mme", "Mr");
/// of several blocks (the sender's letterhead has one too), the one whose
/// name begins with a civility, else the last. "" when none is found. Where
/// two could each be the addressee's, both names ("Anne DURAND / Léa MARTIN"):
/// two blocks with a civility, or two side by side that a civility does not
/// tell apart (`names_at`), so that no one kept from agents is missed.
pub fn addressee_of(text: &str) -> String {
    names_joined(addressees(text))
}

/// The names `addressee_of` joins.
fn addressees(text: &str) -> Vec<String> {
    let (blocks, heads) = (name_blocks(text), head_blocks(text));
    let said: Vec<&NameBlock> = blocks.iter().filter(|b| b.said).collect();
    let chosen = if said.is_empty() { blocks.last().into_iter().collect() } else { said };
    chosen.into_iter().flat_map(|block| names_at(text, block, &heads)).collect()
}

/// Whom a letter just read is addressed to, the household known (`household`: whether a name is
/// someone's of it): every name over a postcode's line in the head that is someone's of the
/// household, whatever civility or street another block has (a nurse's letterhead, your own), so
/// that no one kept from agents is missed. None theirs: as `addressee_of` tells it. The household
/// not known now (`None`, its store does not read): every block's lines, rather than one chosen.
pub fn addressee_among(text: &str, household: Option<&dyn Fn(&str) -> bool>) -> String {
    let heads = head_blocks(text);
    let whole_lines = name_blocks(text).iter().flat_map(|block| names_at(text, block, &heads)).collect::<Vec<_>>();
    let stacks = lines_over_towns(text);
    let Some(theirs) = household else {
        // A name on two lines of its block stays one.
        let named = heads.iter().map(|block| bare(&block.address.name.lines().collect::<Vec<_>>()).join(" "));
        return names_joined(stacks.iter().map(|lines| bare(lines).join(" ")).chain(named).chain(whole_lines).collect());
    };
    let mut names: Vec<String> = Vec::new();
    let heads_names = heads.iter().map(|block| block.address.name.lines().map(str::to_string).collect::<Vec<_>>());
    for lines in heads_names.chain(stacks) {
        // « Résidence Rose » is a place, not someone known as Rose; « Appartement 4 Léa MARTIN » is hers.
        let place = |l: &String| !addressee_said(l) && is_place(l) && l.split_whitespace().any(|word| theirs(word));
        let (found, rest): (Vec<String>, Vec<String>) = lines.into_iter().filter(|l| !place(l)).partition(|l| theirs(without_civility(l).unwrap_or(l)));
        names.extend(bare(&found));
        // A name on two lines, or more: of lines that each begin a name of their own, no third is made.
        let one = |lines: &[String]| Some(bare(lines).join(" ")).filter(|name| lines.iter().filter(|l| addressee_said(l) || titled(l)).count() < 2 && theirs(name));
        let pairs: Vec<String> = rest.windows(2).filter_map(one).collect();
        names.extend(if pairs.is_empty() { one(&rest).into_iter().collect() } else { pairs });
    }
    // A whole line read across two columns: the piece that is theirs, else the line.
    for line in whole_lines.into_iter().filter(|name| theirs(name)) {
        let pieces: Vec<String> = bare(&columns(&line).into_iter().map(|(_, _, piece)| piece).collect::<Vec<_>>()).into_iter().filter(|piece| theirs(piece)).collect();
        names.extend(if pieces.is_empty() { vec![line] } else { pieces });
    }
    names_joined(if names.is_empty() { addressees(text) } else { names })
}

/// Whether a line begins with a professional's title ("Dr Paul MARTIN").
fn titled(line: &str) -> bool {
    plain(line).split_whitespace().next().is_some_and(|first| ["dr", "docteur", "docteure", "doctor", "pr", "prof", "professeur", "professeure", "me", "maitre"].contains(&first))
}

/// Whether a line is a place's name and nothing else ("Résidence Rose", "Le Clos Rose"): a
/// number, a dash or a civility in it, and it may hold someone's too.
fn is_place(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let only_words = words.iter().all(|w| w.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '’'));
    only_words && !(0..words.len()).any(|i| addressee_said(&words[i..].join(" "))) && plain(line).split_whitespace().any(|word| ["residence", "cours", "square", "lotissement", "hameau", "quartier", "domaine", "villa", "clos", "parc", "cite"].contains(&word))
}

/// What may be a name on a line over a town's: all of it but its street ("Léa MARTIN 3 rue
/// Neuve"); None for a street's line or a box's.
fn name_on(line: &str) -> Option<String> {
    if addressee_said(line) {
        return Some(line.to_string());
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.first().is_some_and(|w| ["bp", "cs", "tsa"].iter().any(|b| w.eq_ignore_ascii_case(b))) {
        return None;
    }
    // « Léa PLACE »: a street's word that ends the line is a surname.
    let street = (0..words.len()).find(|i| STREETS.contains(&plain(words[*i]).trim()) && (*i == 0 || *i + 1 < words.len()));
    // Its number is just before it (« 3 bis rue »).
    let end = street.map_or(words.len(), |at| (at.saturating_sub(2)..at).find(|i| words[*i].starts_with(|c: char| c.is_ascii_digit())).unwrap_or(at));
    Some(words[..end].join(" ")).filter(|name| !name.is_empty())
}

/// The lines over each postcode's line of a letter's head that may hold a name, each column
/// apart: up to six, to a blank there or another town, without the streets' (`name_on`) and the
/// telephones'.
fn lines_over_towns(text: &str) -> Vec<Vec<String>> {
    let town = |piece: &str| {
        let mut words = piece.split_whitespace();
        words.next().is_some_and(|code| code.len() == 5 && code.chars().all(|c| c.is_ascii_digit())) && words.next().is_some_and(|town| town.chars().any(char::is_alphabetic))
    };
    let lines = head_lines(text);
    let mut out: Vec<Vec<String>> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        for (from, to, _) in line.iter().filter(|(_, _, piece)| town(piece)) {
            if out.len() >= BLOCKS_MOST {
                return out;
            }
            let mut above: Vec<String> = Vec::new();
            for row in lines[..at].iter().rev().take(6) {
                match row.iter().find(|(start, end, _)| start.abs_diff(*from) <= 3 || (start < to && from < end)) {
                    Some((_, _, words)) if !town(words) => above.insert(0, words.clone()),
                    _ => break,
                }
            }
            above.retain(|l| addressee_said(l) || !reached(l));
            let above: Vec<String> = above.iter().filter_map(|l| name_on(l)).collect();
            if !above.is_empty() {
                out.push(above);
            }
        }
    }
    out
}

/// Whether a line of a head is a telephone's, a mail address's or a register's: no part of an address.
fn reached(line: &str) -> bool {
    line.contains('@') || has(&plain(line), &["tel", "telephone", "fax", "appel", "siret", "siren", "www"].map(str::to_string))
}

/// Names on one line, one whose words are all in another name before it left out (never one
/// whose words come from several: what is said of it would be lost).
fn names_joined(names: Vec<String>) -> String {
    let words = |name: &str| plain(name).split_whitespace().map(str::to_string).collect::<std::collections::BTreeSet<String>>();
    let mut out: Vec<String> = Vec::new();
    for name in names {
        let own = words(&name);
        if !own.is_empty() && !out.iter().any(|kept| own.is_subset(&words(kept))) {
            out.push(name);
        }
    }
    out.join(" / ")
}

/// Lines, each without its civility.
fn bare<S: AsRef<str>>(lines: &[S]) -> Vec<String> {
    lines.iter().map(|line| without_civility(line.as_ref()).unwrap_or(line.as_ref()).to_string()).collect()
}

/// A block of whole lines ending with a postcode and a town, as `addressee_of` reads them.
struct NameBlock {
    /// A civility begins its name.
    said: bool,
    name: String,
    /// Nothing stands beside it on its lines (beside its name alone, for one with a civility).
    alone: bool,
    rows: (usize, usize),
}

/// The blocks of a letter's head, by whole lines: up to three lines over each postcode's line.
fn name_blocks(text: &str) -> Vec<NameBlock> {
    let lines: Vec<&str> = text.lines().map(str::trim).take(30).collect();
    let postcode = |line: &str| {
        let mut words = line.split_whitespace();
        words.next().is_some_and(|code| code.len() == 5 && code.chars().all(|c| c.is_ascii_digit())) && words.next().is_some_and(|town| town.chars().any(char::is_alphabetic))
    };
    let civility = |line: &str| -> Option<String> {
        let lower = line.to_lowercase();
        CIVILITIES.iter().find(|c| lower.starts_with(*c) && lower[c.len()..].starts_with([' ', '\u{a0}'])).map(|c| line[c.len()..].trim().to_string())
    };
    let alone = |line: &str| columns(&line.chars().take(record::READ_LONGEST).collect::<String>()).len() < 2;
    let mut blocks: Vec<NameBlock> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if !postcode(line) {
            continue;
        }
        // The block's first line: up to three lines above, to a blank line.
        let mut top = at;
        while top > 0 && at - top < 3 && !lines[top - 1].is_empty() {
            top -= 1;
        }
        if top == at {
            continue;
        }
        let name = lines[top];
        let civil = civility(name).filter(|rest| !rest.is_empty());
        let alone = if civil.is_some() { alone(name) } else { lines[top..=at].iter().all(|l| alone(l)) };
        blocks.push(NameBlock { said: civil.is_some(), name: civil.unwrap_or_else(|| name.to_string()), alone, rows: (top, at) });
    }
    blocks
}

/// The names a block found by whole lines may be: its own when nothing stands beside it; else
/// those of the address blocks (`heads`) on its rows, each in its column. Of these, the one with
/// a civility when it is alone to have one and none stands at its right, where an addressee's
/// does; else each. With an address there that is none of `heads` (no street), its whole line too.
fn names_at(text: &str, block: &NameBlock, heads: &[HeadBlock]) -> Vec<String> {
    let (top, last) = block.rows;
    if block.alone {
        return vec![block.name.clone()];
    }
    let level: Vec<&HeadBlock> = heads.iter().filter(|h| h.rows.0 <= last && top <= h.rows.1).collect();
    let towns = head_lines(text).iter().take(last + 1).skip(top).flatten().filter(|(_, _, piece)| town_of(piece).is_some()).count();
    let said: Vec<&&HeadBlock> = level.iter().filter(|h| h.said).collect();
    let mut names = match said[..] {
        [one] if level.iter().all(|h| h.from <= one.from) => one.address.name.lines().find_map(without_civility).map(str::to_string).into_iter().collect(),
        _ => level.iter().flat_map(|h| bare(&h.address.name.lines().collect::<Vec<_>>())).collect::<Vec<_>>(),
    };
    if names.is_empty() || towns > level.len() {
        names.push(block.name.clone());
    }
    names
}

/// The sender's postal address, as a letter's head gives it (`Letters::sender_address`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SenderBlock {
    /// The lines over the street, as written ("Example Water", "Customer service"); "" for none,
    /// and for an address the record holds.
    pub name: String,
    /// The street and what follows it, without the town's line.
    pub lines: Vec<String>,
    /// "" with `city` for an address whose town's line was not told: `lines` holds it all.
    pub postcode: String,
    /// The town; of an address the person wrote, with the lines under it (a country's).
    pub city: String,
}

impl SenderBlock {
    /// The address on its lines, the town last, without the name.
    pub fn address(&self) -> String {
        let town = format!("{} {}", self.postcode, self.city);
        self.lines.iter().cloned().chain(Some(town).filter(|t| !t.trim().is_empty())).collect::<Vec<_>>().join("\n")
    }

    /// An address kept on its lines (`Reading::sender_address`): the town's line told by its
    /// postcode, the lines over the street as its name.
    fn of_lines(text: &str) -> SenderBlock {
        let all: Vec<String> = text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        let found = all.iter().rposition(|l| town_of(l).is_some());
        let (over, under) = all.split_at(found.unwrap_or(all.len()));
        // « 99100 VALBOURG » and what is under it, as written.
        let (postcode, city) = under.join("\n").split_once(char::is_whitespace).map(|(code, town)| (code.to_string(), town.trim_start().to_string())).unwrap_or_default();
        let first = over.iter().position(|l| is_street(l)).unwrap_or(0);
        SenderBlock { name: over[..first].join("\n"), lines: over[first..].to_vec(), postcode, city }
    }

    /// An address the record holds, each of its lines a line of the address, none a name: the
    /// sender has a field of their own, and « Flat 2 » over the street is where they live.
    fn whole(self) -> SenderBlock {
        let lines = self.name.lines().map(str::to_string).chain(self.lines).collect();
        SenderBlock { name: String::new(), lines, ..self }
    }
}

/// A line's postcode and its town ("69006 LYON"); None for any other line.
fn town_of(line: &str) -> Option<(String, String)> {
    let (code, town) = line.split_once(char::is_whitespace)?;
    if code.len() != 5 || !code.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // The town's own words: to a telephone, a site or an address printed after it, and to a
    // number but CEDEX's; another postcode there is another column's, and no town is told.
    let words: Vec<&str> = town.split_whitespace().collect();
    if words.iter().any(|w| w.len() == 5 && w.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let ends = |at: usize| {
        let word = words[at].to_lowercase();
        ["tel", "tél", "telephone", "téléphone", "fax", "www", "mail", "email", "e-mail", "siret", "siren"].iter().any(|w| word.trim_end_matches(['.', ':']) == *w || word.starts_with(&format!("{w}."))) || word.contains('@') || (word.starts_with(|c: char| c.is_ascii_digit() || c == '+') && (at == 0 || !words[at - 1].eq_ignore_ascii_case("cedex")))
    };
    let town = words[..(0..words.len()).find(|at| ends(*at)).unwrap_or(words.len())].join(" ").trim_end_matches([' ', '-', '–', '—', '|', '·', '•', ',', '/']).to_string();
    town.chars().any(char::is_alphabetic).then(|| (code.to_string(), town))
}

/// Where a street or a box begins: a house number, a box's letters, a street's word (never a
/// line of figures alone, a telephone's).
fn is_street(line: &str) -> bool {
    (line.starts_with(|c: char| c.is_ascii_digit()) && line.chars().any(char::is_alphabetic)) || line.split_whitespace().next().is_some_and(|first| ["bp", "cs", "tsa"].iter().any(|w| first.eq_ignore_ascii_case(w))) || has(&plain(line), &STREETS.map(str::to_string))
}

/// A line's pieces, each with where it starts and ends, in characters: two columns printed side
/// by side (the sender's address and the addressee's, as `pdftotext -layout` lays them) are set
/// apart by a wide gap, a tab or three spaces.
fn columns(line: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    let (mut start, mut end, mut wide) = (None, 0, false);
    for (i, c) in chars.iter().enumerate() {
        if c.is_whitespace() {
            wide = wide || *c == '\t' || i + 1 - end >= 3;
            continue;
        }
        if let Some(from) = start.filter(|_| wide) {
            out.push((from, end, chars[from..end].iter().collect()));
            start = None;
        }
        start = start.or(Some(i));
        (end, wide) = (i + 1, false);
    }
    if let Some(from) = start {
        out.push((from, end, chars[from..end].iter().collect()));
    }
    out
}

/// An address block of a letter's head (`head_blocks`).
struct HeadBlock {
    address: SenderBlock,
    /// A civility begins one of its names, which makes it an addressee's.
    said: bool,
    /// The rows it takes, first and last.
    rows: (usize, usize),
    /// The column its town's line starts at.
    from: usize,
}

/// The most address blocks looked at: a head with more is a table.
const BLOCKS_MOST: usize = 40;

/// A letter's head: its first 30 lines, each column apart, the start of each line alone.
fn head_lines(text: &str) -> Vec<Vec<(usize, usize, String)>> {
    text.lines().take(30).map(|l| columns(&l.chars().take(record::READ_LONGEST).collect::<String>())).collect()
}

/// Every address block of a letter's head (`head_lines`): the lines over its street, then those
/// down to its postcode and its town.
fn head_blocks(text: &str) -> Vec<HeadBlock> {
    let (town, street) = (town_of, is_street);
    let lines = head_lines(text);
    let mut blocks: Vec<HeadBlock> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        for (from, to, piece) in line {
            if blocks.len() >= BLOCKS_MOST {
                return blocks;
            }
            // All on one line, its parts set apart by commas, dashes or bars.
            let parts: Vec<&str> = piece.split([',', '|', '•', '·', '–', '—']).flat_map(|p| p.split(" - ")).map(str::trim).filter(|p| !p.is_empty()).collect();
            let last = parts.iter().position(|p| town(p).is_some()).unwrap_or(0);
            if let Some(first) = parts[..last].iter().position(|p| street(p)) {
                let (postcode, city) = town(parts[last]).unwrap_or_default();
                let name = parts[..first].join(" ");
                let said = addressee_said(&name);
                blocks.push(HeadBlock { address: SenderBlock { name, lines: parts[first..last].iter().map(|p| p.to_string()).collect(), postcode, city }, said, rows: (at, at), from: *from });
                continue;
            }
            let Some((postcode, city)) = town(piece) else { continue };
            // Up to six lines above in the same column, to a blank there or another block's end.
            let mut above: Vec<&str> = Vec::new();
            for row in lines[..at].iter().rev().take(6) {
                match row.iter().find(|(start, end, _)| start.abs_diff(*from) <= 3 || (start < to && from < end)) {
                    Some((_, _, words)) if town(words).is_none() => above.insert(0, words),
                    _ => break,
                }
            }
            let top = at - above.len();
            above.retain(|l| !reached(l));
            let Some(first) = above.iter().position(|l| street(l)) else { continue };
            let said = above[..first].iter().any(|l| addressee_said(l));
            blocks.push(HeadBlock { address: SenderBlock { name: above[..first].join("\n"), lines: above[first..].iter().map(|l| l.to_string()).collect(), postcode, city }, said, rows: (top, at), from: *from });
        }
    }
    blocks
}

/// The sender's postal address in a letter's head (`head_blocks`), never the addressee's. Left
/// out: a block a civility begins, one `own` knows (someone of the household, their home), and
/// any other at the address of one of these (a bill's « Lieu de consommation »). Of the rest, the
/// one under the sender's name (`sender`, as `read` names them) is theirs, else the only one,
/// once an addressee's was told from it: over it or beside it, where a letterhead stands, or under
/// it with a name when the addressee stands first; never one with a label (`labelled`), another
/// place the letter is about (a flat let, a second home). None when two are left, or the one left may be the
/// addressee's: no address is better than a wrong one.
///
/// A name that is only the head's first line (`read` knew no body there) proves little: the
/// addressee stands first in some letters. It tells one of several blocks only when another was
/// told to be the addressee's. A sender with a civility of their own ("Madame Anne DURAND,
/// infirmière") has their block only once `own` knows the other.
pub fn sender_block_of(text: &str, sender: &str, own: &dyn Fn(&SenderBlock) -> bool) -> Option<SenderBlock> {
    let (blocks, rows): (Vec<(SenderBlock, bool)>, Vec<(usize, usize)>) = head_blocks(text).into_iter().map(|b| ((b.address, b.said), b.rows)).unzip();
    let all: Vec<(SenderBlock, bool, bool)> = blocks
        .into_iter()
        .map(|(block, said)| {
            let ours = own(&block);
            (block, said, ours)
        })
        .collect();
    let named = |block: &SenderBlock| !sender.trim().is_empty() && has(&plain(&block.name), &[plain(sender).trim().to_string()]);
    let first_line = text.lines().map(str::trim).find(|l| l.chars().filter(|c| c.is_alphabetic()).count() >= 3).map(first_column).unwrap_or_default();
    let guessed = plain(&first_line).trim() == plain(sender).trim();
    let polite = all.iter().any(|(block, said, ours)| *said && !ours && named(block));
    if polite && !all.iter().any(|(_, _, ours)| *ours) {
        return None;
    }
    let aside = |said: bool, ours: bool, block: &SenderBlock| ours || (said && !named(block));
    let gone: Vec<&SenderBlock> = all.iter().filter(|(block, said, ours)| aside(*said, *ours, block)).map(|(block, _, _)| block).collect();
    let mut left: Vec<&SenderBlock> = all.iter().filter(|(block, said, ours)| !aside(*said, *ours, block) && !gone.iter().any(|g| same_place(block, &g.lines, &g.postcode))).map(|(block, _, _)| block).collect();
    left.dedup_by(|a, b| same_place(a, &b.lines, &b.postcode));
    let theirs = left.iter().find(|block| named(block)).filter(|_| !guessed || left.len() == 1 || !gone.is_empty());
    let row = |block: &SenderBlock| all.iter().position(|(b, _, _)| std::ptr::eq(b, block)).map_or((0, 0), |at| rows[at]);
    let placed = |block: &SenderBlock| {
        gone.first().is_some_and(|addressee| {
            let heads = addressee.name.lines().next().is_some_and(|name| plain(name).trim() == plain(&first_line).trim());
            row(block).0 <= row(addressee).1 || (heads && !block.name.is_empty())
        })
    };
    theirs.or_else(|| left.first().filter(|block| left.len() == 1 && placed(block) && !labelled(block))).map(|block| (*block).clone())
}

/// Whether a block says what its address is, as no letterhead does: « Votre lieu de
/// consommation », « Bien loué : 8 rue Neuve ».
fn labelled(block: &SenderBlock) -> bool {
    let head = format!("{}\n{}", block.name, block.lines.first().map_or("", String::as_str));
    head.contains(':') || has(&plain(&head), &["votre", "lieu de", "lieu d", "consommation", "bien loue", "livraison", "adresse du", "adresse de", "your", "property"].map(str::to_string))
}

/// The words a street's line holds, as `plain` writes them, when it begins with no number.
const STREETS: [&str; 12] = ["rue", "avenue", "boulevard", "bd", "place", "chemin", "route", "allee", "quai", "impasse", "street", "road"];

/// The civilities an address block's name begins with.
const CIVILITIES: &[&str] = &["m. ou mme", "m ou mme", "mme ou m.", "mme ou m", "mr ou mme", "monsieur ou madame", "madame ou monsieur", "monsieur et madame", "m. et mme", "m et mme", "mr and mrs", "madame", "monsieur", "mademoiselle", "mme", "mlle", "m.", "mr", "mrs", "ms", "miss"];

/// The name after a line's civility ("Madame Léa MARTIN" → "Léa MARTIN"); None for none. « M »
/// without its full stop is one only before a name all in capitals, as the post office has it.
pub fn without_civility(line: &str) -> Option<&str> {
    let line = line.trim();
    let lower = line.to_lowercase();
    let after = |c: &str| line[c.len()..].starts_with([' ', '\u{a0}']).then(|| line[c.len()..].trim()).filter(|name| !name.is_empty());
    CIVILITIES.iter().filter(|c| lower.starts_with(**c)).find_map(|c| after(c)).or_else(|| if line.starts_with('M') { after("M").filter(|name| !name.chars().any(char::is_lowercase)) } else { None })
}

/// Whether a line begins with a civility and a name after it: an addressee's.
fn addressee_said(line: &str) -> bool {
    without_civility(line).is_some()
}

/// A line's first column ("Example Water" of "Example Water        Mme Camille MARTIN"), as a
/// letterhead read across two columns names its sender.
pub fn first_column(line: &str) -> String {
    columns(line).into_iter().next().map(|(_, _, words)| words).unwrap_or_default()
}

/// A street as compared: without its punctuation, its usual abbreviations written whole.
fn street_key(street: &str) -> String {
    let whole = |w: &str| match w {
        "pl" => "place",
        "av" | "ave" => "avenue",
        "bd" | "bld" | "blvd" => "boulevard",
        "r" => "rue",
        "ch" | "che" => "chemin",
        "rte" => "route",
        "all" => "allee",
        "imp" => "impasse",
        "st" => "street",
        "rd" => "road",
        other => other,
    }
    .to_string();
    plain(street).split_whitespace().map(whole).collect::<Vec<_>>().join(" ")
}

/// Whether a block's street is one of `lines` at `postcode`, however each is written, within a
/// longer line too ("Lieu de consommation : 3 place Basse").
pub fn same_place(block: &SenderBlock, lines: &[String], postcode: &str) -> bool {
    let within = |a: &str, b: &str| !a.is_empty() && format!(" {b} ").contains(&format!(" {a} "));
    // A building's or a floor's line is no street: two places may each have a « Bâtiment B ».
    let inside = |line: &str| ["batiment", "bat", "etage", "escalier", "esc", "appartement", "appt", "apt", "porte", "floor", "flat"].iter().any(|w| line.split(' ').next() == Some(*w));
    let streets = |lines: &[String]| -> Vec<String> { lines.iter().map(|l| street_key(l)).filter(|l| l.split(' ').count() >= 2 && !inside(l)).collect() };
    let (ours, theirs) = (streets(&block.lines), streets(lines));
    plain(&block.postcode) == plain(postcode) && ours.iter().any(|a| theirs.iter().any(|b| within(a, b) || within(b, a)))
}

/// The words of a folded phrase as `text` writes them: "delai de deux mois" → "délai de deux mois".
fn as_written(text: &str, phrase: &str) -> String {
    let flat: Vec<char> = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    // Folded one character for one, so positions hold.
    let folded: Vec<char> = flat.iter().map(|&c| crate::text::fold_char(c)).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start = None;
    for (i, c) in folded.iter().enumerate() {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                spans.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        spans.push((s, folded.len()));
    }
    let words: Vec<String> = spans.iter().map(|(a, b)| folded[*a..*b].iter().collect()).collect();
    let wanted: Vec<&str> = phrase.split_whitespace().collect();
    let n = wanted.len();
    (0..words.len().saturating_sub(n.saturating_sub(1)))
        .find(|&k| words[k..k + n].iter().map(String::as_str).eq(wanted.iter().copied()))
        .map(|k| flat[spans[k].0..spans[k + n - 1].1].iter().collect())
        .unwrap_or_else(|| phrase.to_string())
}

/// A scan as it is now: its name, size and time (`Letter::source`), to read it once.
pub fn scan_source(path: &Path) -> String {
    let meta = crate::files::metadata(path).ok();
    let size = meta.as_ref().map_or(0, |m| m.len());
    let time = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    format!("{}|{size}|{time}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
}

/// The id a scan's letter gets when it is read, and the day it came: the
/// day of its file's time, then a digest of its name, size and time
/// (`scan_source`). Known before the reading, so that a file a site offered,
/// filed as a letter, opens its letter once read; the Letters page's inbox
/// and an agent's `add_letter` name a scan the same way.
pub fn scan_id(path: &Path) -> (String, Date) {
    let source = scan_source(path);
    let received = crate::files::metadata(path).and_then(|m| m.modified()).ok().map(|t| jiff::Timestamp::try_from(t).map(|t| t.to_zoned(crate::zone::current()).date()).unwrap_or_else(|_| crate::zone::now().date())).unwrap_or_else(|| crate::zone::now().date());
    let id = format!("{received}-{:08x}", source.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)));
    (id, received)
}

/// One letter kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Letter {
    /// Its id, made once from its scan: its address is `sioul:letter/<id>`.
    pub id: String,
    /// Its scan: from the notes folder, or anywhere.
    pub file: String,
    /// The scan as it was when read: its name, size and time, to read it once.
    pub source: String,
    /// The day it came.
    pub received: Option<Date>,
    /// What it says, as read from its scan and put right by the person.
    pub reading: Reading,
    /// The project it belongs with: `case` in the file, the key every
    /// version of Sioul reads (`project` reads too).
    pub project: String,
    /// "new" until you are done with it; "done" then.
    pub status: String,
    /// The task made for its date.
    pub task: String,
    /// The id a list that keeps no UID (Google Tasks) gave that task, as the
    /// device that made it learnt it at its sync (`note_elsewhere`): the task
    /// by that id on your other devices, which know it by it alone; "" for
    /// none. Written only when given. An older Sioul (982d6e5) reads the file
    /// without it and writes it back without it; the next sync of the device
    /// that made the task writes it again.
    pub task_elsewhere: String,
    /// Why it could not be read ("no OCR program"), if it could not.
    pub problem: String,
    /// A scan linked where it is, elsewhere on this computer (the Letters
    /// page's "Link scans…"): read like the others, never copied, never moved
    /// when filed. Written only when true (`linked = true`); an older Sioul
    /// reads the file without it, and files such a scan as it files any.
    pub linked: bool,
    /// Its tags, the person's own words, each with its look (docs/looks.md):
    /// letters keep their own set. Written only when given; an older Sioul
    /// reads the file without them, and drops them when it writes it again.
    pub tags: Vec<String>,
    /// Received, sent or a draft (`State`); received for a letter written
    /// before the field.
    pub state: State,
    /// The keys of its table this version does not know, each with its TOML
    /// value as written: kept, and written back as they were.
    pub extra: Vec<(String, String)>,
    /// The editable source of a letter written in Sioul (`x.md` beside its
    /// `x.pdf`), named as `file` is; "" for a scan. Written only when given;
    /// it moves with the letter (`Letters::file_into`).
    pub markdown: String,
    /// The fields of its reading the person confirmed or corrected, an emptied
    /// one included, each as its key (`Field`) and a digest of the value said
    /// ("amount=9f…", `Letter::is_said`): no reading and no agent changes
    /// them. Written only when given; a name this version does not know is
    /// kept. An older Sioul carries the key without heeding it: a value it
    /// changed is no longer said.
    pub said: Vec<String>,
    /// The fields an agent wrote, not confirmed by the person since: written
    /// only when given, and carried, as `said`.
    pub by_agent: Vec<String>,
}

impl Letter {
    /// Its task among `tasks`: by its UID, or by the id a list that keeps no
    /// UID gave it (`task_elsewhere`); open or done alike.
    pub fn task_of<'a>(&self, tasks: &'a [crate::tasks::Task]) -> Option<&'a crate::tasks::Task> {
        if self.task.is_empty() {
            return None;
        }
        tasks.iter().find(|t| t.uid == self.task || (!self.task_elsewhere.is_empty() && t.uid == self.task_elsewhere))
    }

    /// Whether its task is among `tasks` (`task_of`); open or done alike.
    pub fn task_in(&self, tasks: &[crate::tasks::Task]) -> bool {
        self.task_of(tasks).is_some()
    }

    /// Whether its task is `uid`: by its UID, or by the id a list that keeps
    /// no UID gave it (`task_elsewhere`). A task "made for" this letter.
    pub fn made_for(&self, uid: &str) -> bool {
        !uid.is_empty() && (self.task == uid || self.task_elsewhere == uid)
    }

    /// Whether it waits on the Porch (docs/porch.md, "Paper letters"): a
    /// letter that came to the person (received: a draft or a letter sent is
    /// their own, never a row), not done with. Its own state alone: a letter
    /// dealt with is one a rule or the person marked done (preset G.4,
    /// `letter-task-done`, once the task made for it is done; "Done, filed").
    /// Dismiss, a word of its row, is the Porch's own (`notices`).
    pub fn waits_on_porch(&self) -> bool {
        self.state == State::Received && self.status != "done"
    }
}

/// The letters' list, their texts, and where their scans are.
#[derive(Debug, Clone)]
pub struct Letters {
    /// Sioul's lists' folder: the list and the texts in its `letters/`.
    pub root: PathBuf,
    /// Where the scans are, and are filed.
    pub docs: crate::storage::Docs,
    pub list: Vec<Letter>,
    /// What was done to the letters' files since the list was last written.
    pub done: Done,
}

/// What was done to the letters' files since the list was last written: taken back, the last first,
/// when the list can't be written (`Letters::try_change_at`), so that it still names them.
#[derive(Debug, Clone, Default)]
pub struct Done(std::sync::Arc<std::sync::Mutex<Vec<Step>>>);

#[derive(Debug)]
enum Step {
    /// A file or a folder moved, from where to where.
    Moved(PathBuf, PathBuf),
    /// A file about to be written over or removed, and its bytes.
    Bytes(PathBuf, Vec<u8>),
}

impl Done {
    fn add(&self, step: Step) {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(step);
    }

    fn take(&self) -> Vec<Step> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    /// A letter's file about to be written over or removed, its bytes kept to be put back; one that
    /// is there and can't be read is refused.
    pub fn keep(&self, path: &Path) -> Result<(), String> {
        match crate::files::read(path) {
            Ok(bytes) => self.add(Step::Bytes(path.to_path_buf(), bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
        Ok(())
    }

    /// Everything done put back as it was, the last first; a file that took a place since stays.
    fn take_back(&self) {
        for step in self.take().into_iter().rev() {
            let back = match &step {
                Step::Moved(from, to) if from.present() || !to.present() => Ok(()),
                Step::Moved(from, to) => from.parent().map_or(Ok(()), crate::files::create_dir_all).and_then(|()| if crate::files::is_dir(to) { crate::files::rename(to, from) } else { crate::filelock::move_whole(to, from) }),
                Step::Bytes(path, bytes) => crate::filelock::replace(path, bytes),
            };
            if let Err(e) = back {
                eprintln!("sioul: a letter's file could not be put back: {e}");
            }
        }
    }
}

impl Default for Letters {
    fn default() -> Letters {
        Letters { root: PathBuf::new(), docs: crate::storage::Places::under(Path::new("")).letters, list: Vec::new(), done: Done::default() }
    }
}

impl Letters {
    /// The letters' list's and texts' folder among Sioul's lists at `root`.
    pub fn folder(root: &Path) -> PathBuf {
        root.join(FOLDER)
    }

    /// `change`, where this device keeps them (`Config::places`).
    pub fn change_at<R>(places: &crate::storage::Places, change: impl FnOnce(&mut Letters) -> R) -> Result<R, String> {
        Letters::try_change_at(places, |letters| Ok(change(letters)))
    }

    /// `try_change`, where this device keeps them (`Config::places`).
    pub fn try_change_at<R>(places: &crate::storage::Places, change: impl FnOnce(&mut Letters) -> Result<R, String>) -> Result<R, String> {
        // The letters' folder made while the lists' folder is there, so that the lock is taken from the first change.
        crate::files::create_below(&places.records, &Letters::folder(&places.records)).map_err(|e| e.to_string())?;
        crate::filelock::with_lock(&Letters::folder(&places.records).join(MANIFEST), || {
            let mut letters = Letters::load_at(places)?;
            // Scans in the layout before the states (`<year>/`): filed under their state first.
            letters.migrate();
            let out = change(&mut letters).and_then(|out| letters.save().map(|()| out));
            if out.is_err() {
                letters.done.take_back();
            }
            out
        })
    }

    /// Read, changed by `change` and written back, all under the file's lock
    /// (the window's own; the sharing carries the file as a note): a change
    /// is set over the file as it is then. Returns what `change` returns.
    pub fn change<R>(root: &Path, change: impl FnOnce(&mut Letters) -> R) -> Result<R, String> {
        Letters::try_change(root, |letters| Ok(change(letters)))
    }

    /// The same, written back only when `change` succeeds.
    pub fn try_change<R>(root: &Path, change: impl FnOnce(&mut Letters) -> Result<R, String>) -> Result<R, String> {
        Letters::try_change_at(&crate::storage::Places::under(root), change)
    }

    /// The letters' tasks as a list that keeps no UID knows them (Google
    /// Tasks: its own id, `ids` by Sioul's UID), noted beside each letter
    /// (`Letter::task_elsewhere`), as the errands' are in the doses' record
    /// (`HealthState::note_elsewhere`), so that a device knowing the task by
    /// that id alone finds it (`dated::of_letters`). Written only when one is
    /// new; whether one was.
    pub fn note_elsewhere(root: &Path, ids: &std::collections::BTreeMap<String, String>) -> Result<bool, String> {
        let new = |letters: &Letters| letters.list.iter().any(|l| !l.task.is_empty() && ids.get(&l.task).is_some_and(|id| *id != l.task_elsewhere && *id != l.task));
        if !new(&Letters::load(root)?) {
            return Ok(false);
        }
        Letters::try_change(root, |letters| {
            for letter in letters.list.iter_mut() {
                if let Some(id) = ids.get(&letter.task).filter(|id| **id != letter.task) {
                    letter.task_elsewhere = id.clone();
                }
            }
            Ok(true)
        })
    }

    /// The letters where the caller says they are (`places`, as it read
    /// them from its configuration), else under a notes folder `root` in the
    /// old layout; never read from the device's own configuration here
    /// (review S36): a test with folders of its own reads only those.
    pub fn of(places: Option<&crate::storage::Places>, root: Option<&Path>) -> Option<Letters> {
        match (places, root) {
            (Some(places), _) => Letters::load_at(places).ok(),
            (None, Some(root)) => Letters::load(root).ok(),
            (None, None) => None,
        }
    }

    /// The letters under one notes folder, as before the move.
    pub fn load(root: &Path) -> Result<Letters, String> {
        Letters::load_at(&crate::storage::Places::under(root))
    }

    /// The letters where this device keeps them (`Config::places`); none yet: none.
    pub fn load_at(places: &crate::storage::Places) -> Result<Letters, String> {
        let root = places.records.as_path();
        let docs = places.letters.clone();
        let path = Letters::folder(root).join(MANIFEST);
        let text = match crate::files::read_list_in(&path, root) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(Letters { root: root.to_path_buf(), docs, list: Vec::new(), done: Done::default() }),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{}: {e}", path.display()))?;
        let text_of = |t: &toml::Table, k: &str| t.get(k).and_then(toml::Value::as_str).unwrap_or("").to_string();
        let names_of = |t: &toml::Table, k: &str| t.get(k).and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_string).collect::<Vec<_>>();
        let date_of = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_datetime().map(|d| d.to_string()).or_else(|| v.as_str().map(str::to_string))).and_then(|s| s.get(..10).and_then(|s| s.parse().ok()));
        let list = table
            .get("letter")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let t = v.as_table()?;
                let time = t.get("time").and_then(toml::Value::as_str).and_then(|s| s.split_once(':')).and_then(|(h, m)| Some((h.parse().ok()?, m.parse().ok()?)));
                Some(Letter {
                    id: text_of(t, "id"),
                    file: text_of(t, "file"),
                    source: text_of(t, "source"),
                    received: date_of(t, "received"),
                    reading: Reading {
                        sender: text_of(t, "sender"),
                        kind: Kind::of(&text_of(t, "kind")),
                        amount: t.get("amount").and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).map(Money::from_units),
                        dated: date_of(t, "dated"),
                        deadline: date_of(t, "deadline"),
                        why: text_of(t, "why"),
                        appointment: date_of(t, "appointment").map(|d| (d, time)),
                        registered: t.get("registered").and_then(toml::Value::as_bool).unwrap_or(false),
                        reference: text_of(t, "reference"),
                        addressee: text_of(t, "addressee"),
                        subject: text_of(t, "subject"),
                        sender_address: text_of(t, "sender_address"),
                    },
                    project: Some(text_of(t, "project")).filter(|p| !p.is_empty()).unwrap_or_else(|| text_of(t, "case")),
                    status: text_of(t, "status"),
                    task: text_of(t, "task"),
                    task_elsewhere: text_of(t, "task_elsewhere"),
                    problem: text_of(t, "problem"),
                    linked: t.get("linked").and_then(toml::Value::as_bool).unwrap_or(false),
                    tags: crate::looks::tags_of(t.get("tags")),
                    state: State::of(&text_of(t, "state")).or_else(|| state_in_file(&text_of(t, "file"))).unwrap_or_default(),
                    markdown: text_of(t, "markdown"),
                    said: names_of(t, "said"),
                    by_agent: names_of(t, "by_agent"),
                    extra: t.iter().filter(|(k, _)| !KNOWN_KEYS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.to_string())).collect(),
                })
            })
            .collect();
        Ok(Letters { root: root.to_path_buf(), docs, list, done: Done::default() })
    }

    pub fn get(&self, id: &str) -> Option<&Letter> {
        self.list.iter().find(|l| l.id == id)
    }

    pub fn put(&mut self, letter: Letter) {
        match self.list.iter_mut().find(|l| l.id == letter.id) {
            Some(place) => *place = letter,
            None => self.list.push(letter),
        }
    }

    /// A scan's file, where it is on this computer.
    pub fn file_path(&self, letter: &Letter) -> PathBuf {
        let path = self.docs.path_of(&letter.file);
        // Named in the layout before the states while another device filed it under its state already.
        if !letter.linked && !path.present()
            && let Ok(rest) = path.strip_prefix(&self.docs.folder)
            && rest.components().next().is_some_and(|c| is_year(&c.as_os_str().to_string_lossy()))
        {
            let moved = self.docs.folder.join(letter.state.id()).join(rest);
            if moved.present() {
                return moved;
            }
        }
        path
    }

    /// Its text, as read.
    pub fn text(&self, letter: &Letter) -> String {
        crate::files::read_to_string(Letters::folder(&self.root).join(format!("{}.txt", letter.id))).unwrap_or_default()
    }

    /// A received letter's sender's postal address: the one the person said, first, and none when
    /// they said there is none; else the one its kept text gives, read each time it is asked
    /// (`sender_block_of`; `own`: whether a block is the household's); else the one its record
    /// holds unsaid, an agent's, unless it is the household's: whoever asks shows it before
    /// anything is made with it. None for a letter sent or a draft, whose `Reading::sender` is
    /// its recipient, and when it could not be told.
    pub fn sender_address(&self, letter: &Letter, own: &dyn Fn(&SenderBlock) -> bool) -> Option<SenderBlock> {
        if letter.state != State::Received {
            return None;
        }
        let held = Some(SenderBlock::of_lines(&letter.reading.sender_address)).filter(|_| !letter.reading.sender_address.trim().is_empty());
        if letter.is_said(Field::SenderAddress) {
            return held.map(SenderBlock::whole);
        }
        // The lines over its street may name someone of the household: `own` is asked of them apart.
        sender_block_of(&self.text(letter), &letter.reading.sender, own).or_else(|| held.filter(|block| !own(block)).map(SenderBlock::whole))
    }

    pub fn save_text(&self, id: &str, text: &str) -> Result<(), String> {
        let folder = Letters::folder(&self.root);
        crate::files::create_below(&self.root, &folder).and_then(|()| crate::files::write(folder.join(format!("{id}.txt")), text)).map_err(|e| e.to_string())
    }

    /// Its scan moved out of the inbox into the letters' folder, under its
    /// state, the folders it is in, then its year (`file_into`); a linked
    /// scan stays where it is.
    pub fn file_away(&self, letter: &mut Letter) -> Result<(), String> {
        let folder = self.folder_of(letter);
        self.file_into(letter, letter.state, &folder)
    }

    /// Its state set, and its scan moved to `<state>/<folder>/<year>/` in the
    /// letters' folder (`folder` "" for none, "Bank" or "Health/Insurer": the
    /// person's own folders): moved, never copied, so that no copy stays
    /// behind (a copy across disks is removed once whole). A scan filed
    /// already keeps its name; one from the inbox is named by its day,
    /// sender and kind. A linked scan (`Letter::linked`) stays where it is:
    /// its state alone changes. Failed, no file has moved.
    pub fn file_into(&self, letter: &mut Letter, state: State, folder: &str) -> Result<(), String> {
        self.file_moving(letter, state, folder).map(drop)
    }

    /// `file_into`, with the files it moved, each from where to where: what an
    /// Undo moves back.
    pub fn file_moving(&self, letter: &mut Letter, state: State, folder: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
        let folder = folder_path(folder)?;
        if letter.linked {
            letter.state = state;
            return Ok(Vec::new());
        }
        let from = self.file_path(letter);
        let day = letter.reading.dated.or(letter.received).unwrap_or(Date::constant(2000, 1, 1));
        let mut target_dir = self.docs.folder.join(state.id());
        for part in folder.split('/').filter(|p| !p.is_empty()) {
            target_dir.push(part);
        }
        target_dir.push(day.year().to_string());
        if from.parent() == Some(target_dir.as_path()) {
            letter.state = state;
            return Ok(Vec::new());
        }
        crate::files::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
        let base = if self.filed(letter) {
            from.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            let sender: String = crate::projects::new_id(&letter.reading.sender, &[]);
            format!("{day} {sender} {}", letter.reading.kind.id())
        };
        let moves = self.moved_as(letter, from, &target_dir, base)?;
        letter.state = state;
        Ok(moves)
    }

    /// A written draft's files named `base` (" 2" when taken) where they are, and the list written
    /// at once: when it can't be, the names it holds are put back. Whether they changed name.
    pub fn name_draft(&mut self, id: &str, base: &str) -> Result<bool, String> {
        let Some(was) = self.get(id).cloned() else { return Ok(false) };
        let mut letter = was.clone();
        let from = self.file_path(&letter);
        let now = from.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let numbered = now.strip_prefix(base).is_some_and(|rest| rest.is_empty() || rest.strip_prefix(' ').is_some_and(|n| n.parse::<u32>().is_ok()));
        if letter.linked || letter.markdown.is_empty() || letter.state != State::Draft || numbered || !self.filed(&letter) {
            return Ok(false);
        }
        let Some(dir) = from.parent().map(Path::to_path_buf) else { return Ok(false) };
        let moves = self.moved_as(&mut letter, from, &dir, base.to_string())?;
        self.put(letter);
        if let Err(e) = self.save() {
            self.put(was);
            for (from, to) in moves.iter().rev() {
                let _ = crate::filelock::move_whole(to, from);
            }
            return Err(e);
        }
        Ok(true)
    }

    /// A letter's file and those beside it moved into `target_dir` as `base`, " 2" added when taken.
    fn moved_as(&self, letter: &mut Letter, from: PathBuf, target_dir: &Path, base: String) -> Result<Vec<(PathBuf, PathBuf)>, String> {
        let extension = from.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        // Its siblings (a written letter's `x.md`, its signature `x.pdf.sig`) go with it, renamed alike.
        // Taken only from a scan filed already: a source elsewhere (Downloads) keeps its neighbours.
        let siblings = if self.filed(letter) { siblings_of(&from) } else { Vec::new() };
        let named = |name: &str| target_dir.join(name);
        let free = |base: &str| named(&format!("{base}{extension}")).present() || siblings.iter().any(|(_, rest)| named(&format!("{base}{rest}")).present());
        let base = std::iter::once(base.clone()).chain((2..1000).map(|n| format!("{base} {n}"))).find(|b| !free(b)).ok_or("no free name")?;
        let target = named(&format!("{base}{extension}"));
        let mut moves = vec![(from, target.clone())];
        moves.extend(siblings.into_iter().map(|(sibling, rest)| (sibling, named(&format!("{base}{rest}")))));
        move_all(&moves)?;
        moves.iter().for_each(|(from, to)| self.done.add(Step::Moved(from.clone(), to.clone())));
        if !letter.markdown.is_empty() {
            let markdown = self.docs.path_of(&letter.markdown);
            if let Some((_, to)) = moves.iter().skip(1).find(|(sibling, _)| *sibling == markdown) {
                letter.markdown = self.docs.named(to);
            }
        }
        letter.file = self.docs.named(&target);
        Ok(moves)
    }

    /// Its scan's place inside the letters' folder, by parts; None for one
    /// elsewhere (linked, or written by hand).
    fn parts(&self, letter: &Letter) -> Option<Vec<String>> {
        let path = self.file_path(letter);
        let rest = path.strip_prefix(&self.docs.folder).ok()?;
        Some(rest.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect())
    }

    /// Whether its scan lies under a state's folder already.
    fn filed(&self, letter: &Letter) -> bool {
        self.parts(letter).is_some_and(|parts| parts.len() > 1 && State::of(&parts[0]).is_some())
    }

    /// The letter written in answer to `id`, by the ties between letters
    /// (`links.toml`: "Reply by letter", an agent's `reply_to`): one sent
    /// before one still a draft, then the latest. None for a letter that was
    /// not received.
    pub fn answer_to<'a>(&'a self, id: &str, local: &crate::links::LocalLinks) -> Option<&'a Letter> {
        self.get(id).filter(|l| l.state == State::Received)?;
        let uri = crate::links::letter_uri(id);
        local
            .links
            .iter()
            .filter_map(|e| if e.from == uri { Some(&e.to) } else if e.to == uri { Some(&e.from) } else { None })
            .filter(|other| crate::links::kind_of(other) == crate::links::Kind::Letter)
            .filter_map(|other| self.get(&crate::links::id_of(other)))
            .filter(|l| l.state != State::Received && !l.markdown.is_empty())
            .max_by_key(|l| (l.state == State::Sent, l.reading.dated))
    }

    /// The person's own folders its scan is in, as `a/b`: the parts between
    /// its state's folder and its year (or its name); "" for none.
    pub fn folder_of(&self, letter: &Letter) -> String {
        let Some(parts) = self.parts(letter).filter(|p| p.len() > 1 && State::of(&p[0]).is_some()) else { return String::new() };
        let mut inside: Vec<&str> = parts[1..parts.len() - 1].iter().map(String::as_str).collect();
        if inside.last().is_some_and(|p| is_year(p)) {
            inside.pop();
        }
        inside.join("/")
    }

    /// The person's own folders, each as `a/b`, sorted: those on disk under
    /// any state's folder (made in the window or by hand), and those the
    /// letters are in; years are not folders of theirs.
    pub fn folders(&self) -> Vec<String> {
        let mut out = std::collections::BTreeSet::new();
        for state in State::ALL {
            out.extend(self.folders_in(state));
        }
        out.into_iter().collect()
    }

    /// The person's own folders inside one state's folder, each as `a/b`,
    /// sorted: those on disk under `<state>/` (made in the window, or in a
    /// file manager), four levels deep at most, and those its letters are
    /// in; years and hidden folders are not folders of theirs. The Letters
    /// page's tree shows them under the state (FolderTree.qml).
    pub fn folders_in(&self, state: State) -> Vec<String> {
        fn walk(dir: &Path, prefix: &str, depth: usize, out: &mut std::collections::BTreeSet<String>) {
            if depth == 0 {
                return;
            }
            let Ok(entries) = crate::files::read_dir(dir) else { return };
            for entry in entries.filter_map(Result::ok) {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || is_year(&name) || !crate::files::is_dir(entry.path()) {
                    continue;
                }
                let path = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
                walk(&entry.path(), &path, depth - 1, out);
                out.insert(path);
            }
        }
        let mut out = std::collections::BTreeSet::new();
        walk(&self.docs.folder.join(state.id()), "", 4, &mut out);
        out.extend(self.list.iter().filter(|l| l.state == state).map(|l| self.folder_of(l)).filter(|f| !f.is_empty()));
        out.into_iter().collect()
    }

    /// A folder of the person's own made under a state's folder; its path as `a/b`.
    pub fn make_folder(&self, state: State, folder: &str) -> Result<String, String> {
        let folder = folder_path(folder)?;
        if folder.is_empty() {
            return Err("A folder needs a name.".into());
        }
        let mut dir = self.docs.folder.join(state.id());
        for part in folder.split('/') {
            dir.push(part);
        }
        crate::files::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(folder)
    }

    /// A folder of the person's own, `a/b`, as a path on this computer under
    /// its state's folder.
    fn folder_dir(&self, state: State, folder: &str) -> PathBuf {
        let mut dir = self.docs.folder.join(state.id());
        for part in folder.split('/').filter(|p| !p.is_empty()) {
            dir.push(part);
        }
        dir
    }

    /// A folder of the person's own renamed or moved inside its state's
    /// folder (`from` and `to` as `a/b`; "Bank" to "Money/Bank" moves it,
    /// "Bank" to "Banque" renames it), with everything it holds: the whole
    /// folder moves on the disk at once, so a letter's scan, its source,
    /// its signatures and its attachments stay together; each letter filed
    /// in it is named anew in the list (`file`, `markdown`). A scan linked
    /// from elsewhere is not in it. Refused for a name that cannot be a
    /// folder, a folder that is not there, a place taken, or into itself.
    /// Returns the ids of the letters that moved. Run under the list's lock
    /// (`try_change_at`), the list saved by it.
    pub fn move_folder(&mut self, state: State, from: &str, to: &str) -> Result<Vec<String>, String> {
        let (from, to) = (folder_path(from)?, folder_path(to)?);
        if from.is_empty() || to.is_empty() {
            return Err("A folder needs a name.".into());
        }
        if from == to {
            return Ok(Vec::new());
        }
        if to.starts_with(&format!("{from}/")) {
            return Err(format!("“{from}” cannot go inside itself."));
        }
        let (old, new) = (self.folder_dir(state, &from), self.folder_dir(state, &to));
        if !crate::files::is_dir(&old) {
            return Err(format!("No folder “{from}” among the letters {}.", state.id()));
        }
        if new.present() {
            return Err(format!("“{to}” is taken."));
        }
        if let Some(parent) = new.parent() {
            crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        crate::files::rename(&old, &new).map_err(|e| format!("{from}: {e}"))?;
        self.done.add(Step::Moved(old.clone(), new.clone()));
        let mut moved = Vec::new();
        let docs = &self.docs;
        let follow = |name: &str| -> Option<String> {
            let rest = docs.path_of(name).strip_prefix(&old).ok()?.to_path_buf();
            Some(docs.named(&new.join(rest)))
        };
        for letter in self.list.iter_mut().filter(|l| !l.linked && !l.file.is_empty()) {
            if let Some(file) = follow(&letter.file) {
                letter.file = file;
                if let Some(markdown) = (!letter.markdown.is_empty()).then(|| follow(&letter.markdown)).flatten() {
                    letter.markdown = markdown;
                }
                moved.push(letter.id.clone());
            }
        }
        Ok(moved)
    }

    /// A folder of the person's own taken out. Its letters are never lost:
    /// each goes up to its state's own level (« Sans dossier »), under its
    /// year, as `file_into` files it; then the folder goes, with the empty
    /// folders inside it. A file in it that is no letter of the list (put
    /// there by hand) keeps the folder: it stays, and the answer says how
    /// many such files kept it. Returns the ids of the letters taken out of
    /// it and the files left. Run under the list's lock (`try_change_at`).
    pub fn delete_folder(&mut self, state: State, folder: &str) -> Result<(Vec<String>, usize), String> {
        let folder = folder_path(folder)?;
        if folder.is_empty() {
            return Err("A folder needs a name.".into());
        }
        let dir = self.folder_dir(state, &folder);
        if !crate::files::is_dir(&dir) {
            return Err(format!("No folder “{folder}” among the letters {}.", state.id()));
        }
        let mut out = Vec::new();
        let mut list = std::mem::take(&mut self.list);
        let mut failed = None;
        for letter in list.iter_mut().filter(|l| !l.linked && l.state == state) {
            let inside = self.folder_of(letter);
            if inside == folder || inside.starts_with(&format!("{folder}/")) {
                match self.file_into(letter, state, "") {
                    Ok(()) => out.push(letter.id.clone()),
                    Err(e) => failed = Some(e),
                }
            }
        }
        self.list = list;
        if let Some(e) = failed {
            return Err(e);
        }
        fn prune(dir: &Path) -> usize {
            let Ok(entries) = crate::files::read_dir(dir) else { return 0 };
            let mut left = 0;
            for entry in entries.filter_map(Result::ok) {
                if crate::files::is_dir(entry.path()) {
                    left += prune(&entry.path());
                } else {
                    left += 1;
                }
            }
            if left == 0 {
                let _ = crate::files::remove_dir(dir);
            }
            left
        }
        let left = prune(&dir);
        Ok((out, left))
    }

    /// The scans still in the layout before the states (`<year>/…` right in
    /// the letters' folder) filed under their state's folder, their names
    /// and places below kept; one another device moved already (gone from
    /// there, present at its new place) is only named again. Whether any
    /// changed. Run under the list's lock, before a change (`try_change_at`).
    pub fn migrate(&mut self) -> bool {
        let mut changed = false;
        let folder = self.docs.folder.clone();
        for letter in self.list.iter_mut().filter(|l| !l.linked && !l.file.is_empty()) {
            let path = self.docs.path_of(&letter.file);
            let Ok(rest) = path.strip_prefix(&folder) else { continue };
            let first = rest.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
            if !is_year(&first) {
                continue;
            }
            let target = folder.join(letter.state.id()).join(rest);
            if path.present() && !target.present() {
                let siblings = siblings_of(&path);
                if target.parent().is_some_and(|p| crate::files::create_dir_all(p).is_err()) || crate::filelock::move_whole(&path, &target).is_err() {
                    continue;
                }
                // Its siblings beside it, under the same names.
                for (sibling, _) in siblings {
                    if let (Some(name), Some(dir)) = (sibling.file_name(), target.parent()) {
                        let _ = crate::filelock::move_whole(&sibling, &dir.join(name));
                    }
                }
            } else if !target.present() {
                continue;
            }
            if !letter.markdown.is_empty()
                && let Ok(md) = self.docs.path_of(&letter.markdown).strip_prefix(&folder).map(Path::to_path_buf)
                && md.components().next().is_some_and(|c| is_year(&c.as_os_str().to_string_lossy()))
            {
                letter.markdown = self.docs.named(&folder.join(letter.state.id()).join(md));
            }
            letter.file = self.docs.named(&target);
            changed = true;
        }
        changed
    }

    /// Written whole, under the file's lock.
    pub fn save(&self) -> Result<(), String> {
        crate::filelock::with_lock(&Letters::folder(&self.root).join(MANIFEST), || self.write())?;
        // The list names the files as they are now.
        self.done.take();
        crate::changes::said(crate::changes::Kind::Letters);
        crate::wiring::signals::raise("letter");
        Ok(())
    }

    fn write(&self) -> Result<(), String> {
        let folder = Letters::folder(&self.root);
        crate::files::create_below(&self.root, &folder).map_err(|e| e.to_string())?;
        let mut doc = toml_edit::DocumentMut::new();
        doc.decor_mut().set_prefix("# Paper letters, read from their scans (docs/porch.md). Their texts are beside: <id>.txt.\n\n");
        let date = |d: Date| toml_edit::value(toml_edit::Datetime { date: Some(toml_edit::Date { year: d.year() as u16, month: d.month() as u8, day: d.day() as u8 }), time: None, offset: None });
        let mut list = toml_edit::ArrayOfTables::new();
        for l in &self.list {
            let mut t = toml_edit::Table::new();
            t["id"] = toml_edit::value(&l.id);
            t["file"] = toml_edit::value(&l.file);
            // The project under `case`, its key from the first version: an older
            // Sioul writing the file again would drop a key it does not know.
            for (k, v) in [("source", &l.source), ("sender", &l.reading.sender), ("why", &l.reading.why), ("reference", &l.reading.reference), ("addressee", &l.reading.addressee), ("subject", &l.reading.subject), ("sender_address", &l.reading.sender_address), ("case", &l.project), ("status", &l.status), ("task", &l.task), ("task_elsewhere", &l.task_elsewhere), ("problem", &l.problem)] {
                if !v.is_empty() {
                    t[k] = toml_edit::value(v);
                }
            }
            t["kind"] = toml_edit::value(l.reading.kind.id());
            if let Some(amount) = l.reading.amount {
                t["amount"] = toml_edit::value(amount.cents() as f64 / 100.0);
            }
            for (k, d) in [("received", l.received), ("dated", l.reading.dated), ("deadline", l.reading.deadline), ("appointment", l.reading.appointment.map(|(d, _)| d))] {
                if let Some(d) = d {
                    t[k] = date(d);
                }
            }
            if let Some((_, Some((h, m)))) = l.reading.appointment {
                t["time"] = toml_edit::value(format!("{h:02}:{m:02}"));
            }
            if l.reading.registered {
                t["registered"] = toml_edit::value(true);
            }
            if l.linked {
                t["linked"] = toml_edit::value(true);
            }
            if let Some(tags) = crate::looks::tags_array(&l.tags) {
                t["tags"] = toml_edit::value(tags);
            }
            t["state"] = toml_edit::value(l.state.id());
            if !l.markdown.is_empty() {
                t["markdown"] = toml_edit::value(&l.markdown);
            }
            for (k, names) in [("said", &l.said), ("by_agent", &l.by_agent)] {
                if !names.is_empty() {
                    t[k] = toml_edit::value(names.iter().collect::<toml_edit::Array>());
                }
            }
            // What a newer Sioul wrote that this one does not know: as it was.
            for (k, v) in &l.extra {
                if let Ok(item) = format!("v = {v}").parse::<toml_edit::DocumentMut>()
                    && let Some(value) = item.get("v")
                {
                    t[k.as_str()] = value.clone();
                }
            }
            list.push(t);
        }
        doc.insert("version", toml_edit::value(VERSION));
        doc.insert("letter", toml_edit::Item::ArrayOfTables(list));
        let path = folder.join(MANIFEST);
        let temporary = folder.join(format!("{MANIFEST}.new"));
        crate::files::write_whole(&path, &temporary, doc.to_string()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Whether a folder's name is a year ("2026"): the layout's own level, never a folder of the person's.
fn is_year(name: &str) -> bool {
    name.len() == 4 && name.bytes().all(|b| b.is_ascii_digit())
}

/// The state a scan's file names by its first folder (`received/2026/…`),
/// for a letter whose table lost its `state` (an older Sioul wrote it back).
fn state_in_file(file: &str) -> Option<State> {
    let file = file.replace('\\', "/");
    file.split('/').filter(|p| !p.is_empty()).take(2).find_map(State::of)
}

/// A folder of the person's own, as given ("Bank", "Health / Insurer"):
/// its parts trimmed, joined by `/`; refused when a part climbs out (".."),
/// is hidden, is a year, or holds what a file name cannot.
pub fn folder_path(text: &str) -> Result<String, String> {
    let mut parts = Vec::new();
    for part in text.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty()) {
        if part.starts_with('.') || is_year(part) || part.chars().any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
            return Err(format!("“{part}” cannot name a folder of letters: no dot first, no year alone, none of : * ? \" < > |."));
        }
        parts.push(part.to_string());
    }
    Ok(parts.join("/"))
}

/// The files beside a letter's file that belong to it: its editable source,
/// its signatures and its attachments (`x.md`, `x.pdf.sig`,
/// `x.attached.form.pdf` beside `x.pdf`), each with what follows the stem
/// (`.md`, `.pdf.sig`, `.attached.form.pdf`), so that they move and are
/// renamed with it. Another letter's file (`x 2.pdf`, or `x.jpg` in the inbox) is not one.
fn siblings_of(file: &Path) -> Vec<(PathBuf, String)> {
    let (Some(dir), Some(name), Some(stem)) = (file.parent(), file.file_name().map(|n| n.to_string_lossy().to_string()), file.file_stem().map(|n| n.to_string_lossy().to_string())) else { return Vec::new() };
    let Ok(entries) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(PathBuf, String)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let other = e.file_name().to_string_lossy().to_string();
            let rest = other.strip_prefix(&stem)?.to_string();
            // Its source, its signatures and its attachments only: a scan of the same name in another format is another letter.
            let attached = rest.strip_prefix(crate::letter::attach::INFIX).is_some_and(crate::letter::attach::plain_name);
            (other != name && (rest == ".md" || (rest.starts_with('.') && rest.ends_with(".sig")) || attached) && crate::files::is_file(e.path())).then(|| (e.path(), rest))
        })
        .collect();
    out.sort();
    out
}

/// Files moved one after the other, each from where to where: all of them, or
/// none. One that cannot move sends those before it back where they were, so
/// that the letters' list, not saved then, still names them.
fn move_all(moves: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    for (at, (from, to)) in moves.iter().enumerate() {
        if let Err(e) = crate::filelock::move_whole(from, to) {
            for (from, to) in moves[..at].iter().rev() {
                let _ = crate::filelock::move_whole(to, from);
            }
            return Err(format!("{}: {e}", from.display()));
        }
    }
    Ok(())
}

/// The project a letter belongs with: the one whose name's words it carries most.
pub fn project_of(text: &str, sender: &str, projects: &[crate::projects::Project]) -> Option<String> {
    let all = plain(&format!("{sender} {text}"));
    projects
        .iter()
        .filter(|c| c.is_current())
        .map(|c| {
            let words: Vec<String> = plain(&c.title).split_whitespace().filter(|w| w.len() >= 4).map(str::to_string).collect();
            (words.iter().filter(|w| all.contains(&format!(" {w} "))).count(), words.len(), c.id.clone())
        })
        .filter(|(hits, words, _)| *hits > 0 && *hits * 2 >= *words)
        .max_by_key(|(hits, _, _)| *hits)
        .map(|(_, _, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A letter's files move all together: one that cannot go sends back
    /// those before it, and no part of a copy stays.
    #[test]
    fn files_move_all_or_none() {
        let dir = std::env::temp_dir().join(format!("sioul-letters-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sent")).unwrap();
        std::fs::write(dir.join("a.pdf"), b"%PDF a").unwrap();
        let moves = [(dir.join("a.pdf"), dir.join("sent/a.pdf")), (dir.join("a.md"), dir.join("sent/a.md"))];
        assert!(move_all(&moves).is_err(), "its source is gone");
        assert!(dir.join("a.pdf").is_file(), "the letter's file is back where its list names it");
        assert_eq!(std::fs::read_dir(dir.join("sent")).unwrap().count(), 0);
        std::fs::write(dir.join("a.md"), "source").unwrap();
        move_all(&moves).unwrap();
        assert!(dir.join("sent/a.pdf").is_file() && dir.join("sent/a.md").is_file() && !dir.join("a.pdf").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A letter received says the one written in answer to it, either way the
    /// tie is written: one sent before a draft; never a scan, nor for a
    /// letter that was sent.
    #[test]
    fn a_letter_received_knows_its_answer() {
        let letter = |id: &str, state: State, markdown: &str| Letter { id: id.into(), state, markdown: markdown.into(), ..Letter::default() };
        let root = std::env::temp_dir().join(format!("sioul-letters-answer-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut letters = Letters::load(&root).unwrap();
        letters.list = vec![letter("in", State::Received, ""), letter("draft", State::Draft, "d.md"), letter("gone", State::Sent, "s.md"), letter("scan", State::Sent, "")];
        let mut local = crate::links::LocalLinks::default();
        let uri = crate::links::letter_uri;
        let answer = |local: &crate::links::LocalLinks, id: &str| letters.answer_to(id, local).map(|l| l.id.clone());
        assert_eq!(answer(&local, "in"), None);
        local.add(&uri("scan"), &uri("in"), "link");
        local.add(&uri("in"), "sioul:task/x", "link");
        assert_eq!(answer(&local, "in"), None, "a scan and a task are no answer");
        local.add(&uri("in"), &uri("draft"), "link");
        assert_eq!(answer(&local, "in").as_deref(), Some("draft"));
        local.add(&uri("gone"), &uri("in"), "link");
        assert_eq!(answer(&local, "in").as_deref(), Some("gone"), "the one sent first");
        assert_eq!(answer(&local, "gone"), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_addressee_is_the_address_block_s_name() {
        let letter = "Caisse d'allocations familiales\n12 rue de l'Exemple\n69003 LYON\n\n\nMadame Léa MARTIN\n4 allée des Tilleuls\n69006 LYON\n\nLyon, le 3 octobre 2026\nObjet : votre dossier";
        assert_eq!(addressee_of(letter), "Léa MARTIN", "the block whose name has a civility, not the letterhead's");
        assert_eq!(addressee_of("Water board\n1 Main Street\n\nAlex Durand\n3 Rue Fictive\n75011 PARIS\nDear customer"), "Alex Durand", "the last block, no civility");
        assert_eq!(addressee_of("M. et Mme Alex et Sam Martin\n4 allée des Tilleuls\n69006 Lyon"), "Alex et Sam Martin");
        assert_eq!(addressee_of("Dear Alex,\nYour bill is attached."), "");
        // The two addresses side by side: the one on the right, whether its lines are level with the sender's or not.
        let beside = |rows: &[(&str, &str)]| rows.iter().map(|(a, b)| format!("{a:<50}{b}").trim_end().to_string()).collect::<Vec<_>>().join("\n");
        let (sender, lea) = (["Caisse des eaux du Val", "12 rue des Tilleuls", "99100 VALBOURG"], ["Madame Léa MARTIN", "3 rue des Exemples", "99200 MONTFICTIF"]);
        assert_eq!(addressee_of(&beside(&[(sender[0], lea[0]), (sender[1], lea[1]), (sender[2], lea[2])])), "Léa MARTIN");
        assert_eq!(addressee_of(&beside(&[(sender[0], ""), (sender[1], ""), (sender[2], lea[0]), ("Tél. 01 99 00 00 00", lea[1]), ("", lea[2])])), "Léa MARTIN");
        assert_eq!(addressee_of(&beside(&[("Madame Anne DURAND", lea[0]), (sender[1], lea[1]), (sender[2], lea[2])])), "Anne DURAND / Léa MARTIN", "both with a civility: both");
        assert_eq!(addressee_of(&beside(&[(lea[0], "Madame Anne DURAND"), (lea[1], sender[1]), (lea[2], sender[2])])), "Léa MARTIN / Anne DURAND");
        // A civility on the left alone, where a sender stands: both too.
        assert_eq!(addressee_of(&beside(&[("Madame Anne DURAND", "Léa MARTIN"), (sender[1], lea[1]), (sender[2], lea[2])])), "Anne DURAND / Léa MARTIN");
        // One under the other, each with a civility: both.
        assert_eq!(addressee_of("Madame Anne DURAND\n12 rue Haute\n69006 LYON\n\nMadame Léa MARTIN\n3 rue des Exemples\n99200 MONTFICTIF"), "Anne DURAND / Léa MARTIN");
        // No civility on the right: both names stay, as nothing tells which is meant.
        let both = addressee_of(&beside(&[(sender[0], "Léa MARTIN"), (sender[1], lea[1]), (sender[2], lea[2])]));
        assert!(both.contains(sender[0]) && both.contains("Léa MARTIN"), "{both}");
        // The addressee alone on their lines, before or after a head of two columns: theirs as before.
        let nurse = beside(&[("Cabinet infirmier", "Madame Anne DURAND"), ("Soins à domicile", "12 rue Haute"), ("", "69006 LYON")]);
        assert_eq!(addressee_of(&format!("{nurse}\n\nAlex Durand\n3 rue Fictive\n75011 PARIS")), "Alex Durand");
        assert_eq!(addressee_of(&format!("Madame Léa MARTIN\n3 rue des Exemples\n99200 MONTFICTIF\n\n{nurse}")), "Léa MARTIN");
        // Under that head, a date or a file number on one of their lines: still theirs.
        for rows in [[("Léa MARTIN", ""), (lea[1], ""), (lea[2], "Dossier 1234")], [("Léa MARTIN", "Lyon, le 3 mars 2030"), (lea[1], ""), (lea[2], "")], [(lea[0], "Lyon, le 3 mars 2030"), (lea[1], ""), (lea[2], "")]] {
            assert_eq!(addressee_of(&format!("{nurse}\n\n{}", beside(&rows))), "Léa MARTIN", "{rows:?}");
        }
        // An address without a street beside the nurse's: its line stays.
        let flat = addressee_of(&beside(&[("Léa MARTIN", "Madame Anne DURAND"), ("Résidence Les Lilas", "12 rue Haute"), ("99200 MONTFICTIF", "69006 LYON")]));
        assert!(flat.contains("Léa MARTIN") && flat.contains("Anne DURAND"), "{flat}");
    }

    /// The household's own block is the addressee's, on either side and whatever civility the
    /// sender has; no one of it there, the rule as it is; the household not known, every name.
    #[test]
    fn the_household_s_block_is_the_addressee_s() {
        let beside = |a: [&str; 3], b: [&str; 3]| (0..3).map(|i| format!("{:<50}{}", a[i], b[i])).collect::<Vec<_>>().join("\n");
        let nurse = ["Madame Anne DURAND", "12 rue Haute", "99100 VALBOURG"];
        let (lea, plain_lea) = (["Madame Léa MARTIN", "3 rue des Exemples", "99200 MONTFICTIF"], ["Léa MARTIN", "3 rue des Exemples", "99200 MONTFICTIF"]);
        let household = |name: &str| has(&plain(name), &["lea martin".to_string()]);
        let known: Option<&dyn Fn(&str) -> bool> = Some(&household);
        for text in [beside(nurse, lea), beside(lea, nurse), beside(nurse, plain_lea), beside(plain_lea, nurse), format!("{}\n\n{}", nurse.join("\n"), plain_lea.join("\n")), format!("{}\n\n{}", plain_lea.join("\n"), nurse.join("\n"))] {
            assert_eq!(addressee_among(&text, known), "Léa MARTIN", "{text}");
            // Not known now: both names, none chosen.
            let both = addressee_among(&text, None);
            assert!(both.contains("Anne DURAND") && both.contains("Léa MARTIN"), "{both}\n{text}");
            // Nobody of the household there: as the rule tells it.
            assert_eq!(addressee_among(&text, Some(&|_| false)), addressee_of(&text), "{text}");
        }
        // Two of the household, sender and addressee: both, each once.
        let two = |name: &str| household(name) || has(&plain(name), &["anne durand".to_string()]);
        assert_eq!(addressee_among(&beside(nurse, lea), Some(&two)), "Anne DURAND / Léa MARTIN");
        // A block without a street under the nurse's.
        assert_eq!(addressee_among(&format!("{}\n\nLéa MARTIN\nRésidence Les Lilas\n99200 MONTFICTIF", nurse.join("\n")), known), "Léa MARTIN");
        assert_eq!(addressee_among(&beside(lea, lea), known), "Léa MARTIN");
        // You named with a street, in your own address or a letterhead: a block without one under it or beside it is theirs all the same.
        let you_too = |name: &str| household(name) || has(&plain(name), &["alex durand".to_string()]);
        for yours in ["Alex DURAND", "Cabinet Alex DURAND"] {
            let you = [yours, "12 rue Haute", "69006 LYON"];
            for place in ["Résidence Les Lilas", "Le Bourg"] {
                let flat = ["Madame Léa MARTIN", place, "99200 MONTFICTIF"];
                for text in [format!("{}\n\n{}", you.join("\n"), flat.join("\n")), beside(flat, you), beside(you, flat)] {
                    let both = addressee_among(&text, Some(&you_too));
                    assert!(both.contains(yours) && both.contains("Léa MARTIN"), "{both}\n{text}");
                }
            }
        }
        // Her name on another line of its block than the one a block begins with: found, and kept while the household is not known.
        let water = "Caisse des eaux\n12 rue Haute\n69006 LYON";
        for block in ["Madame Léa MARTIN\nRésidence Les Lilas\nBâtiment B\nAppartement 4\n99200 MONTFICTIF", "EHPAD Les Lilas\nMadame Léa MARTIN\nLe Bourg\n99200 MONTFICTIF", "2030A123 LT\nMadame Léa MARTIN\n3 rue Neuve\n99200 MONTFICTIF", "Madame Léa\nMARTIN\n3 rue Neuve\n99200 MONTFICTIF", "EHPAD Les Lilas\n4501234 Léa MARTIN\n3 rue Neuve\n99200 MONTFICTIF", "EHPAD Les Lilas\nLéa MARTIN 3 rue Neuve\n99200 MONTFICTIF", "EHPAD Les Lilas\nChambre 12 Madame Léa MARTIN\n99200 MONTFICTIF", "EHPAD Les Lilas\nAppartement 4 Léa MARTIN\n3 rue Neuve\n99200 MONTFICTIF", "EHPAD Les Lilas\nBâtiment 3 Léa MARTIN 12 bis rue Neuve\n99200 MONTFICTIF"] {
            let text = format!("{water}\n\n{block}");
            let found = addressee_among(&text, known);
            assert!(household(&found) && !found.contains("Caisse") && !found.contains("EHPAD"), "{found}\n{text}");
            assert!(addressee_among(&text, None).split(" / ").any(household), "{text}");
        }
        let right = [("Caisse des eaux", "Madame Léa MARTIN"), ("12 rue Haute", "Le Bourg"), ("Tél. 01 99 00 00 00", "99200 MONTFICTIF"), ("69006 LYON", "")].map(|(a, b)| format!("{a:<50}{b}").trim_end().to_string()).join("\n");
        assert_eq!(addressee_among(&right, known), "Léa MARTIN");
        assert!(addressee_among(&right, None).contains("Léa MARTIN"));
        // The words of two names make no third person; a street's name is nobody's.
        let words = |name: &str| ["lea", "martin"].iter().all(|w| plain(name).split_whitespace().any(|x| x == *w));
        let two = "Clinique du Val\nDr Léa DUBOIS\nDr Paul MARTIN\n12 rue Haute\n69006 LYON\n\nMadame Odile PETIT\n3 rue Neuve\n99200 MONTFICTIF";
        assert_eq!(addressee_among(two, Some(&words)), "Odile PETIT");
        assert_eq!(addressee_among("Madame Odile PETIT\n3 rue Léa Martin\n99200 MONTFICTIF", known), "Odile PETIT");
        // On lines apart, or the civility on the second; under your own name; on one line with its address, the household not known.
        for head in ["MARTIN\nMadame Léa\n3 rue Neuve\n99200 MONTFICTIF", "Madame MARTIN\nnée DUBOIS\nLéa\n3 rue Neuve\n99200 MONTFICTIF", "M. Alex DURAND\nMadame Léa\nMARTIN\n3 rue Neuve\n99200 MONTFICTIF"] {
            let found = addressee_among(head, Some(&|name: &str| words(name) || you_too(name)));
            assert!(words(&found), "{found}\n{head}");
        }
        assert!(addressee_among("Madame Léa MARTIN, 3 rue Neuve, 99200 MONTFICTIF", None).contains("Léa MARTIN"));
        // Someone known by one name alone is no residence's.
        let rose = |name: &str| plain(name).split_whitespace().any(|w| w == "rose");
        for place in ["Résidence Rose", "Cours Rose Petit", "Le Clos Rose", "Quartier Rose"] {
            assert_eq!(addressee_among(&format!("Madame Odile PETIT\n{place}\n99200 MONTFICTIF"), Some(&rose)), "Odile PETIT");
        }
        for line in ["Appartement 4 Rose DUPONT", "Résidence Lilas - Mme Rose DUPONT", "Résidence Lilas Mme Rose DUPONT"] {
            let found = addressee_among(&format!("EHPAD Les Lilas\n{line}\n3 rue Neuve\n99200 MONTFICTIF"), Some(&rose));
            assert!(rose(&found), "{found}\n{line}");
        }
        assert_eq!(addressee_among("EHPAD Les Lilas\nRose DUPONT\nLe Bourg\n99200 MONTFICTIF", Some(&rose)), "Rose DUPONT");
        assert_eq!(addressee_among("EHPAD Les Lilas\nLéa PLACE\n3 rue Neuve\n99200 MONTFICTIF", Some(&|name: &str| has(&plain(name), &["lea place".to_string()]))), "Léa PLACE");
        // No address block: nobody, known or not.
        assert_eq!((addressee_among("Dear Alex,\nYour bill is attached.", known), addressee_among("Dear Alex,", None)), (String::new(), String::new()));
    }

    /// A letter read with the packs built in (French and English, France).
    fn read(text: &str, received: Date) -> Reading {
        super::read(&Words::builtin(), text, received)
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    /// A letter waits on the Porch by its own state alone (14 December
    /// 2026): received and not done. Done (by "Done, filed", or by preset
    /// G.4 once the task made for it is done), it leaves; a draft or a
    /// letter sent never waits there; received again, it waits. Its task is
    /// "made for" it by its UID or by the id a list without UIDs gave it.
    #[test]
    fn a_letter_waits_on_the_porch_by_its_own_state() {
        let request = Letter { id: "request".into(), status: "new".into(), task: "sioul-1".into(), reading: Reading { deadline: Some(day("2026-12-16")), ..Reading::default() }, ..Letter::default() };
        assert!(request.waits_on_porch(), "received, not done");
        assert!(!Letter { status: "done".into(), ..request.clone() }.waits_on_porch(), "done with");
        assert!(!Letter { state: State::Draft, ..request.clone() }.waits_on_porch(), "a draft is the person's own");
        assert!(!Letter { state: State::Sent, ..request.clone() }.waits_on_porch(), "a letter sent too");
        assert!(Letter { state: State::Received, ..request.clone() }.waits_on_porch(), "received again: it waits");
        assert!(request.made_for("sioul-1") && !request.made_for("sioul-2") && !request.made_for(""));
        let elsewhere = Letter { task: String::new(), task_elsewhere: "g-17".into(), ..request.clone() };
        assert!(elsewhere.made_for("g-17") && !elsewhere.made_for(""), "by the id a list without UIDs gave it");
    }

    #[test]
    fn a_decision_with_its_appeal_delay() {
        let text = "CAISSE D'ALLOCATIONS FAMILIALES\nd'Exempleville\n\nExempleville, le 28 septembre 2026\n\nNuméro allocataire : 1234567 X\n\nObjet : notification de décision\n\nMadame, Monsieur,\nNous avons examiné votre demande d'aide au logement. Notre décision : votre droit est refusé.\n\nVoies et délais de recours : vous pouvez contester cette décision dans un délai de deux mois à compter de sa notification, auprès de la commission de recours amiable.\n";
        let r = read(text, day("2026-10-02"));
        assert_eq!(r.sender, "CAF");
        assert_eq!(r.kind, Kind::Decision);
        assert_eq!(r.dated, Some(day("2026-09-28")));
        assert_eq!(r.deadline, Some(day("2026-12-02")), "two months from the day it came");
        assert!(r.why.contains("délai de deux mois à compter"), "as written: {}", r.why);
        assert_eq!(r.reference, "1234567");
    }

    #[test]
    fn a_bill_with_its_date_and_amount() {
        let text = "CENTRE HOSPITALIER D'EXEMPLEVILLE\nService des recettes\n\nAVIS DES SOMMES A PAYER\n\nDate d'émission : 15/09/2026\nRéférence : 2026-ASAP-01234\n\nMontant à payer : 1 234,56 €\nÀ régler avant le 15 novembre 2026, par virement ou en ligne sur payfip.gouv.fr.\n\nLettre recommandée avec accusé de réception\n";
        let r = read(text, day("2026-10-02"));
        assert_eq!(r.sender, "Hôpital");
        assert_eq!(r.kind, Kind::Bill);
        assert_eq!(r.amount, Some(Money(123456)));
        assert_eq!(r.deadline, Some(day("2026-11-15")));
        assert!(r.registered);
        assert_eq!(r.reference, "2026-ASAP-01234");
    }

    #[test]
    fn a_formal_notice_comes_first_and_eight_days() {
        let text = "Cabinet Exemple\nCommissaire de justice\n\nMISE EN DEMEURE\n\nNous vous mettons en demeure de régler la somme de 2 345,00 € sous huitaine.\n";
        let r = read(text, day("2026-10-02"));
        assert_eq!(r.kind, Kind::FormalNotice);
        assert_eq!(r.sender, "Commissaire de justice");
        assert_eq!(r.amount, Some(Money(234500)));
        assert_eq!(r.deadline, Some(day("2026-10-10")));
    }

    #[test]
    fn an_appointment_with_its_hour() {
        let text = "Assurance Maladie\nCPAM d'Exempleville\n\nConvocation\n\nVous êtes convoqué à un examen le jeudi 22 octobre 2026 à 9 h 15, au centre d'examens de santé.\n";
        let r = read(text, day("2026-10-02"));
        assert_eq!(r.kind, Kind::Appointment);
        assert_eq!(r.sender, "Assurance Maladie");
        assert_eq!(r.appointment, Some((day("2026-10-22"), Some((9, 15)))));
    }

    /// The sender's postal address, never the addressee's own: two blocks; a civility wherever it
    /// stands; the two side by side; a letterhead on one line; a block alone, or two nothing
    /// tells apart, only under the sender's name.
    #[test]
    fn the_sender_s_address_and_never_the_addressee_s() {
        let with = |text: &str, own: &dyn Fn(&SenderBlock) -> bool| sender_block_of(text, &read(text, day("2026-10-02")).sender, own).map(|b| b.address()).unwrap_or_default();
        let of = |text: &str| with(text, &|_| false);
        assert_eq!(of("Cabinet Exemple\nService des dossiers\n12 rue Haute\nBP 40\n69006 LYON\n\nMadame Camille MARTIN\n3 place Basse\n69001 LYON\n\nLyon, le 2 octobre 2026\n"), "12 rue Haute\nBP 40\n69006 LYON");
        // The addressee first, with a civility, known to be yours or not.
        let polite = "Madame Camille MARTIN\n3 place Basse\n69001 LYON\n\nCentre des dossiers\n12 rue Haute\n69006 LYON\n";
        assert_eq!(with(polite, &|b| b.name == "Madame Camille MARTIN"), "12 rue Haute\n69006 LYON");
        assert_eq!(of(polite), "", "a nurse's letterhead looks the same");
        // Side by side, as a PDF's text is laid out.
        let beside = "Example Water                         Madame Camille MARTIN\nCustomer service                      3 place Basse\n12 rue Haute                          69001 LYON\n69006 LYON\n\nInvoice\n";
        assert_eq!(of(beside), "12 rue Haute\n69006 LYON");
        assert_eq!(read(beside, day("2026-10-02")).sender, "Example Water", "one column's words");
        // No civility and no one known: two blocks, and the first may be either's.
        let plain_two = "Example Water\n12 rue Haute\n69006 LYON\n\nCamille MARTIN\n3 place Basse\n69001 LYON\n";
        let camille = |b: &SenderBlock| b.name == "Camille MARTIN";
        assert_eq!(of(plain_two), "");
        assert_eq!(with(plain_two, &camille), "12 rue Haute\n69006 LYON");
        let first = "Camille MARTIN\n3 place Basse\n69001 LYON\n\nCentre des dossiers\n12 rue Haute\n69006 LYON\n";
        assert_eq!(of(first), "", "the addressee may stand first");
        assert_eq!(with(first, &camille), "12 rue Haute\n69006 LYON");
        // The address supplied, printed again: the addressee's still, its label on its line or not.
        for again in ["Votre lieu de consommation\n3, pl. Basse\n69001 LYON", "Lieu de consommation : 3 place Basse - 69001 LYON"] {
            assert_eq!(of(&format!("Example Water\n\nMadame Camille MARTIN\n3 place Basse\n69001 LYON\n\n{again}\n")), "", "{again}");
        }
        // Another place than the addressee's home, which the letter is about: not the sender's.
        for about in ["Votre lieu de consommation\n8 rue Neuve\n69003 LYON", "Bien loué : 8 rue Neuve - 69003 LYON", "Maison\n8 rue Neuve\n69003 LYON"] {
            let text = format!("Example Water\n75948 PARIS CEDEX 19\n\nMadame Camille MARTIN\n3 place Basse\n69001 LYON\n\n{about}\n");
            assert_eq!(of(&text), "", "{about}");
            assert_eq!(with(&text, &|b| b.name.contains("MARTIN")), "", "{about}, the household known");
        }
        assert_eq!(with("Camille MARTIN\n3 place Basse\n69001 LYON\n\nBien loué : 8 rue Neuve - 69003 LYON\n", &camille), "");
        // Two places with a building of the same letter are two places.
        assert_eq!(of("Centre des dossiers\n5 rue Neuve\nBâtiment B\n69001 LYON\n\nMme Camille MARTIN\n3 place Basse\nBâtiment B\n69001 LYON\n"), "5 rue Neuve\nBâtiment B\n69001 LYON");
        // A sender with a civility: theirs only once the other is known to be yours.
        let nurse = "Madame Anne DURAND\nInfirmière\n12 rue Haute\n69006 LYON\n\nCamille MARTIN\n3 place Basse\n69001 LYON\n";
        assert_eq!(of(nurse), "");
        assert_eq!(with(nurse, &camille), "12 rue Haute\n69006 LYON");
        // The post office's own form, without a full stop.
        assert_eq!(of("Centre des dossiers\n12 rue Haute\n69006 LYON\n\nM CAMILLE MARTIN\n3 PLACE BASSE\n69001 LYON\n"), "12 rue Haute\n69006 LYON");
        // A telephone beside the address is no part of it; two columns run together give none.
        let phone = "Example Water\n04 99 00 00 00\n12 rue Haute\n69006 LYON CEDEX 06 Tél. 04 99 00 00 00\n\nMme Camille MARTIN\n3 place Basse\n69001 LYON\n";
        assert_eq!(of(phone), "12 rue Haute\n69006 LYON CEDEX 06");
        assert_eq!(of("Example Water\n12 rue Haute  3 place Basse\n69006 LYON  69001 LYON\n"), "");
        for after in [" - Tél. 04 99 00 00 00", " Téléphone : 04 99 00 00 00", " SIRET 123 456", " | contact@example.org"] {
            assert_eq!(of(&format!("Example Water\n3900 (appel gratuit)\n12 rue Haute\nTél. 04 99 00 00 00\n69006 LYON{after}\n\nMme Camille MARTIN\n3 place Basse\n69001 LYON\n")), "12 rue Haute\n69006 LYON", "{after}");
        }
        // A letterhead on one line.
        assert_eq!(of("Example Water\nExample Water - 12 rue Haute - 69006 LYON\n\nM. Camille MARTIN\n3 place Basse\n69001 LYON\n"), "12 rue Haute\n69006 LYON");
        // A block alone: the addressee's, unless it is under the sender's name.
        assert_eq!(of("Example Water\n\nMme Camille MARTIN\n3 place Basse\n69001 LYON\n"), "");
        assert_eq!(of("Example Water\n\nCamille MARTIN\n3 place Basse\n69001 LYON\n"), "");
        // Two that nothing tells apart: none; the household's known, the other is the sender's.
        let two = "Example Water\n\nCentre des dossiers\n12 rue Haute\n69006 LYON\n\nCamille MARTIN\n3 place Basse\n69001 LYON\n";
        assert_eq!(of(two), "");
        assert_eq!(with(two, &|b| b.name == "Camille MARTIN"), "12 rue Haute\n69006 LYON");
        assert_eq!(with("Camille MARTIN\n3 place Basse\n69001 LYON\n", &|_| true), "", "one's own letterhead, never");
        assert_eq!(of(""), "");
        // A letter sent or a draft names its recipient: nothing is said.
        let letters = Letters::default();
        assert_eq!(letters.sender_address(&Letter { state: State::Sent, ..Letter::default() }, &|_| false), None);
    }

    /// The address the person said is the sender's, over what the text says, and no address when
    /// they said there is none; an agent's stands only where the text gives none and never when it
    /// is the household's; changed since it was said, it is no longer the person's.
    #[test]
    fn the_sender_s_address_said_comes_first() {
        let root = std::env::temp_dir().join(format!("sioul-letters-sender-said-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let letters = Letters { root: root.clone(), ..Letters::default() };
        letters.save_text("a1", "Example Water\n12 rue Haute\n69006 LYON\n\nMadame Camille MARTIN\n3 place Basse\n69001 LYON\n").unwrap();
        let mut letter = Letter { id: "a1".into(), reading: Reading { sender: "Example Water".into(), ..Reading::default() }, ..Letter::default() };
        let address = |letter: &Letter| letters.sender_address(letter, &|b| b.postcode == "69001").map(|b| b.address());
        assert_eq!(address(&letter).as_deref(), Some("12 rue Haute\n69006 LYON"));
        letter.reading.sender_address = "Service clients\n9 rue Neuve\n99100 VALBOURG\nFRANCE".into();
        letter.wrote_by_agent(Field::SenderAddress);
        assert_eq!(address(&letter).as_deref(), Some("12 rue Haute\n69006 LYON"), "an agent's, unconfirmed");
        let bare = |letter: &Letter| Letter { id: "no-text".into(), ..letter.clone() };
        assert_eq!(address(&bare(&letter)).as_deref(), Some("Service clients\n9 rue Neuve\n99100 VALBOURG\nFRANCE"));
        letter.confirm(Field::SenderAddress);
        let said = letters.sender_address(&letter, &|_| true).unwrap();
        assert_eq!(said, SenderBlock { name: String::new(), lines: vec!["Service clients".into(), "9 rue Neuve".into()], postcode: "99100".into(), city: "VALBOURG\nFRANCE".into() });
        letter.reading.sender_address = "3 place Basse\n69001 LYON".into();
        assert_eq!(address(&letter).as_deref(), Some("12 rue Haute\n69006 LYON"), "changed since");
        assert_eq!(address(&bare(&letter)), None, "the household's own");
        letter.reading.sender_address.clear();
        letter.confirm(Field::SenderAddress);
        assert_eq!(address(&letter), None, "said to have none");
        for (kept, lines) in [("Le Bourg\n99100 VALBOURG", 1), ("1 High Street\nExampleton\nEX1 1EX", 3), ("Poste restante", 1), ("Appartement 4\n12 rue Haute\n69006 LYON", 2), ("Résidence Les Lilas\nBâtiment B\n12 rue Haute\n69006 LYON", 3), ("Flat 2\n1 High Street\nExampleton\nEX1 1EX", 4)] {
            letter.reading.sender_address = kept.into();
            letter.confirm(Field::SenderAddress);
            let block = letters.sender_address(&letter, &|_| false).unwrap();
            assert_eq!((block.address().as_str(), block.lines.len(), block.name.as_str()), (kept, lines, ""), "every line kept");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn english_and_unknown_senders() {
        let text = "Example Water Ltd\n12 High Street\n\nInvoice\nAmount due: £84.20\nPlease pay no later than 30 October 2026.\n";
        let r = read(text, day("2026-10-02"));
        assert_eq!(r.sender, "Example Water Ltd");
        assert_eq!(r.kind, Kind::Bill);
        assert_eq!(r.deadline, Some(day("2026-10-30")));
        assert_eq!(r.amount, Some(Money(8420)));
    }

    #[test]
    fn kept_and_filed() {
        let root = std::env::temp_dir().join(format!("sioul-letters-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letters/inbox")).unwrap();
        std::fs::write(root.join("letters/inbox/scan.pdf"), b"%PDF").unwrap();
        let mut letters = Letters::load(&root).unwrap();
        let mut letter = Letter { id: "a1".into(), file: "letters/inbox/scan.pdf".into(), received: Some(day("2026-10-02")), status: "new".into(), ..Letter::default() };
        letter.reading = read("CAF\nExempleville, le 28 septembre 2026\nDécision. Voies et délais de recours : recours dans un délai de deux mois.", day("2026-10-02"));
        letters.file_away(&mut letter).unwrap();
        assert_eq!(letter.file, "letters/received/2026/2026-09-28 caf decision.pdf");
        assert!(root.join(&letter.file).is_file() && !root.join("letters/inbox/scan.pdf").exists());
        letters.put(letter.clone());
        letters.save_text("a1", "the text").unwrap();
        letters.save().unwrap();
        let again = Letters::load(&root).unwrap();
        assert_eq!(again.list, vec![letter]);
        assert_eq!(again.text(&again.list[0]), "the text");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A scan linked where it is (the Letters page's "Link scans…"): kept as
    /// linked, read back so, never moved when filed; a file without the mark
    /// reads as before, unlinked.
    #[test]
    fn a_linked_scan_stays_where_it_is() {
        let root = std::env::temp_dir().join(format!("sioul-letters-linked-{}", std::process::id()));
        let elsewhere = std::env::temp_dir().join(format!("sioul-letters-linked-from-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&elsewhere);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let scan = elsewhere.join("courrier.pdf");
        std::fs::write(&scan, b"%PDF").unwrap();
        let mut letters = Letters::load(&root).unwrap();
        let mut letter = Letter { id: "l1".into(), file: scan.display().to_string(), received: Some(day("2026-11-02")), status: "new".into(), linked: true, ..Letter::default() };
        letters.file_away(&mut letter).unwrap();
        assert_eq!(letter.file, scan.display().to_string(), "never moved");
        assert!(scan.is_file() && !Letters::folder(&root).join("2026").exists());
        assert_eq!(letters.file_path(&letter), scan);
        letters.put(letter.clone());
        letters.save().unwrap();
        let text = std::fs::read_to_string(Letters::folder(&root).join(MANIFEST)).unwrap();
        assert!(text.contains("linked = true"), "{text}");
        assert_eq!(Letters::load(&root).unwrap().list, vec![letter]);
        // Written before the mark: unlinked, as it was.
        std::fs::write(Letters::folder(&root).join(MANIFEST), "[[letter]]\nid = \"old\"\nfile = \"letters/inbox/a.pdf\"\nstatus = \"new\"\nkind = \"other\"\n").unwrap();
        assert!(!Letters::load(&root).unwrap().list[0].linked);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&elsewhere);
    }

    /// A letter's tags (docs/looks.md): written as a list only when given,
    /// each once, read back; a file without them reads as before, untagged.
    #[test]
    fn a_letter_s_tags_are_kept() {
        let root = std::env::temp_dir().join(format!("sioul-letters-tags-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut letters = Letters::load(&root).unwrap();
        letters.put(Letter { id: "tax".into(), file: "letters/tax.pdf".into(), status: "new".into(), tags: vec!["Taxes".into(), " taxes ".into(), "home".into()], ..Letter::default() });
        letters.put(Letter { id: "bare".into(), file: "letters/bare.pdf".into(), status: "new".into(), ..Letter::default() });
        letters.save().unwrap();
        let text = std::fs::read_to_string(Letters::folder(&root).join(MANIFEST)).unwrap();
        assert!(text.contains("tags = [\"Taxes\", \"home\"]"), "{text}");
        assert_eq!(text.matches("tags").count(), 1, "{text}");
        let again = Letters::load(&root).unwrap();
        assert_eq!(again.get("tax").unwrap().tags, ["Taxes", "home"]);
        assert!(again.get("bare").unwrap().tags.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
    /// A letter's task as a Google list knows it: noted beside the letter at
    /// the sync (`note_elsewhere`), read back, written only when new, and
    /// found by it (`Letter::task_in`); a file without it reads as before
    /// (review of 21436bf, later 3).
    #[test]
    fn a_letter_s_task_noted_as_its_list_knows_it() {
        let root = std::env::temp_dir().join(format!("sioul-letters-elsewhere-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Letters::change(&root, |letters| {
            letters.put(Letter { id: "caf".into(), status: "new".into(), task: "sioul-1".into(), ..Default::default() });
            letters.put(Letter { id: "bank".into(), status: "new".into(), ..Default::default() });
        })
        .unwrap();
        let ids: std::collections::BTreeMap<String, String> = [("sioul-1".to_string(), "g-17".to_string()), ("other".to_string(), "g-18".to_string())].into_iter().collect();
        assert_eq!(Letters::note_elsewhere(&root, &ids), Ok(true));
        let read = Letters::load(&root).unwrap();
        assert_eq!((read.get("caf").unwrap().task_elsewhere.as_str(), read.get("bank").unwrap().task_elsewhere.as_str()), ("g-17", ""));
        let file = Letters::folder(&root).join(MANIFEST);
        let before = std::fs::read(&file).unwrap();
        assert_eq!(Letters::note_elsewhere(&root, &ids), Ok(false), "known already");
        assert_eq!(std::fs::read(&file).unwrap(), before, "nothing written");
        let there = crate::tasks::Task { uid: "g-17".into(), ..Default::default() };
        assert!(read.get("caf").unwrap().task_in(std::slice::from_ref(&there)), "found by its list's id");
        // As an older Sioul writes it back, without the id: read as before.
        std::fs::write(&file, String::from_utf8(before).unwrap().replace("task_elsewhere = \"g-17\"\n", "")).unwrap();
        assert_eq!(Letters::load(&root).unwrap().get("caf").unwrap().task_elsewhere, "");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// States and folders (format 2): a letter moved between states and
    /// into a folder of the person's own moves its scan, no copy left
    /// behind, its name kept; its folder read back from its place; a linked
    /// scan never moves; folders made on disk are listed, years not.
    #[test]
    fn states_and_folders_move_the_scan() {
        let root = std::env::temp_dir().join(format!("sioul-letters-states-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letters/inbox")).unwrap();
        std::fs::write(root.join("letters/inbox/scan.pdf"), b"%PDF-1").unwrap();
        let letters = Letters::load(&root).unwrap();
        let mut letter = Letter { id: "c1".into(), file: "letters/inbox/scan.pdf".into(), received: Some(day("2027-03-04")), status: "new".into(), ..Letter::default() };
        letter.reading.sender = "Town Hall".into();
        letters.file_away(&mut letter).unwrap();
        assert_eq!((letter.file.as_str(), letter.state), ("letters/received/2027/2027-03-04 town-hall other.pdf", State::Received));
        letters.file_into(&mut letter, State::Sent, "Civic / Town Hall").unwrap();
        assert_eq!(letter.file, "letters/sent/Civic/Town Hall/2027/2027-03-04 town-hall other.pdf");
        assert_eq!(std::fs::read(root.join(&letter.file)).unwrap(), b"%PDF-1");
        assert!(!root.join("letters/received/2027/2027-03-04 town-hall other.pdf").exists(), "no copy behind");
        assert_eq!(letters.folder_of(&letter), "Civic/Town Hall");
        letters.file_into(&mut letter, State::Draft, "").unwrap();
        assert_eq!((letter.file.as_str(), letters.folder_of(&letter).as_str()), ("letters/draft/2027/2027-03-04 town-hall other.pdf", ""));
        assert!(letters.file_into(&mut letter, State::Sent, "../out").is_err() && letters.file_into(&mut letter, State::Sent, "2025").is_err());
        assert_eq!(letters.make_folder(State::Received, "Bank").unwrap(), "Bank");
        let mut with = letters.clone();
        with.list.push(letter.clone());
        assert_eq!(with.folders(), ["Bank", "Civic", "Civic/Town Hall"]);
        // Linked: its state alone changes.
        let mut linked = Letter { id: "l".into(), file: "/elsewhere/x.pdf".into(), linked: true, ..Letter::default() };
        letters.file_into(&mut linked, State::Sent, "Bank").unwrap();
        assert_eq!((linked.file.as_str(), linked.state), ("/elsewhere/x.pdf", State::Sent));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The folders of each state, as the Letters page's tree shows them under
    /// it: those made on disk under that state's folder alone (in the window
    /// or in a file manager, nested too), and those its letters are in; a
    /// folder of another state, a year, a hidden folder or a file are not
    /// among them; `folders` is every state's, together.
    #[test]
    fn each_state_has_its_own_folders() {
        let root = std::env::temp_dir().join(format!("sioul-letters-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letters/inbox")).unwrap();
        std::fs::write(root.join("letters/inbox/scan.pdf"), b"%PDF-1").unwrap();
        let letters = Letters::load(&root).unwrap();
        assert_eq!(letters.make_folder(State::Received, "Bank").unwrap(), "Bank");
        // Made in a file manager: nested, with a year, a hidden folder and a file beside.
        std::fs::create_dir_all(root.join("letters/received/Health/Insurer/2026")).unwrap();
        std::fs::create_dir_all(root.join("letters/received/.sync")).unwrap();
        std::fs::write(root.join("letters/received/notes.txt"), "not a folder").unwrap();
        std::fs::create_dir_all(root.join("letters/sent/2025")).unwrap();
        let mut letter = Letter { id: "s1".into(), file: "letters/inbox/scan.pdf".into(), received: Some(day("2026-05-06")), status: "done".into(), ..Letter::default() };
        letter.reading.sender = "Town Hall".into();
        letters.file_into(&mut letter, State::Sent, "Civic/Town Hall").unwrap();
        let mut with = letters.clone();
        with.list.push(letter);
        assert_eq!(with.folders_in(State::Received), ["Bank", "Health", "Health/Insurer"]);
        assert_eq!(with.folders_in(State::Sent), ["Civic", "Civic/Town Hall"]);
        assert!(with.folders_in(State::Draft).is_empty());
        assert_eq!(with.folders(), ["Bank", "Civic", "Civic/Town Hall", "Health", "Health/Insurer"]);
        // Removed in a file manager: gone from its state's folders.
        std::fs::remove_dir_all(root.join("letters/received/Health")).unwrap();
        assert_eq!(with.folders_in(State::Received), ["Bank"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder renamed, then moved into another, with its letters: the
    /// whole folder moves (the scan, its source, a file put there by hand),
    /// each letter's `file` and `markdown` named anew, a linked scan and a
    /// letter of another folder untouched; refused into itself, onto a
    /// folder that exists, or from a folder that is not there.
    #[test]
    fn a_folder_of_letters_is_renamed_and_moved_with_its_letters() {
        let root = std::env::temp_dir().join(format!("sioul-letters-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letters/sent/Bank/2027")).unwrap();
        std::fs::create_dir_all(root.join("letters/sent/Water/2027")).unwrap();
        std::fs::write(root.join("letters/sent/Bank/2027/a.pdf"), b"%PDF-a").unwrap();
        std::fs::write(root.join("letters/sent/Bank/2027/a.md"), "a").unwrap();
        std::fs::write(root.join("letters/sent/Bank/by hand.txt"), "kept").unwrap();
        std::fs::write(root.join("letters/sent/Water/2027/w.pdf"), b"%PDF-w").unwrap();
        let mut letters = Letters::load(&root).unwrap();
        letters.list.push(Letter { id: "a".into(), file: "letters/sent/Bank/2027/a.pdf".into(), markdown: "letters/sent/Bank/2027/a.md".into(), state: State::Sent, ..Letter::default() });
        letters.list.push(Letter { id: "w".into(), file: "letters/sent/Water/2027/w.pdf".into(), state: State::Sent, ..Letter::default() });
        letters.list.push(Letter { id: "l".into(), file: "/elsewhere/l.pdf".into(), linked: true, state: State::Sent, ..Letter::default() });
        assert_eq!(letters.move_folder(State::Sent, "Bank", "Banque").unwrap(), ["a"]);
        let a = letters.get("a").unwrap().clone();
        assert_eq!((a.file.as_str(), a.markdown.as_str()), ("letters/sent/Banque/2027/a.pdf", "letters/sent/Banque/2027/a.md"));
        assert_eq!(std::fs::read(root.join(&a.file)).unwrap(), b"%PDF-a");
        assert!(root.join("letters/sent/Banque/by hand.txt").exists() && !root.join("letters/sent/Bank").exists(), "the whole folder moved");
        assert_eq!(letters.folder_of(&a), "Banque");
        // Moved inside another folder.
        assert_eq!(letters.move_folder(State::Sent, "Banque", "Money/Banque").unwrap(), ["a"]);
        assert_eq!(letters.folder_of(letters.get("a").unwrap()), "Money/Banque");
        assert_eq!(letters.get("w").unwrap().file, "letters/sent/Water/2027/w.pdf", "another folder's letter stays");
        assert_eq!(letters.get("l").unwrap().file, "/elsewhere/l.pdf", "a linked scan stays");
        assert!(letters.move_folder(State::Sent, "Money", "Money/Inside").is_err(), "into itself");
        assert!(letters.move_folder(State::Sent, "Money", "Water").is_err(), "taken");
        assert!(letters.move_folder(State::Received, "Money", "Other").is_err(), "no such folder in that state");
        assert!(letters.move_folder(State::Sent, "Money", "../out").is_err() && letters.move_folder(State::Sent, "Money", "2025").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder deleted: its letters, inside it and in the folders below,
    /// go up to their state's own level, never lost; the emptied folders go;
    /// a file put there by hand keeps the folder, counted; an empty folder
    /// simply goes.
    #[test]
    fn a_folder_of_letters_deleted_keeps_its_letters() {
        let root = std::env::temp_dir().join(format!("sioul-letters-delete-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letters/received/Bank/Loans/2026")).unwrap();
        std::fs::write(root.join("letters/received/Bank/Loans/2026/x.pdf"), b"%PDF-x").unwrap();
        std::fs::create_dir_all(root.join("letters/received/Empty/Inside")).unwrap();
        std::fs::create_dir_all(root.join("letters/received/Kept")).unwrap();
        std::fs::write(root.join("letters/received/Kept/by hand.txt"), "mine").unwrap();
        let mut letters = Letters::load(&root).unwrap();
        letters.list.push(Letter { id: "x".into(), file: "letters/received/Bank/Loans/2026/x.pdf".into(), received: Some(day("2026-02-03")), state: State::Received, ..Letter::default() });
        assert_eq!(letters.delete_folder(State::Received, "Bank").unwrap(), (vec!["x".to_string()], 0));
        let x = letters.get("x").unwrap().clone();
        assert_eq!((x.file.as_str(), letters.folder_of(&x).as_str()), ("letters/received/2026/x.pdf", ""));
        assert_eq!(std::fs::read(root.join(&x.file)).unwrap(), b"%PDF-x");
        assert!(!root.join("letters/received/Bank").exists(), "the emptied folders went");
        assert_eq!(letters.delete_folder(State::Received, "Empty").unwrap(), (Vec::new(), 0));
        assert!(!root.join("letters/received/Empty").exists());
        assert_eq!(letters.delete_folder(State::Received, "Kept").unwrap(), (Vec::new(), 1));
        assert!(root.join("letters/received/Kept/by hand.txt").exists(), "a file of no letter is never removed");
        assert!(letters.delete_folder(State::Received, "None").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The layout before the states: a list without `version` and `state`,
    /// scans under `<year>/`, read as received, filed under `received/` at
    /// the next change, names kept; a scan another device moved already is
    /// only named again; `version = 2` and the states are written; a key
    /// this version does not know is kept; a list an older Sioul wrote back
    /// without the states reads each state from its scan's folder.
    #[test]
    fn the_older_layout_is_migrated() {
        let root = std::env::temp_dir().join(format!("sioul-letters-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("letters/2025")).unwrap();
        std::fs::create_dir_all(root.join("letters/received/2024")).unwrap();
        std::fs::write(root.join("letters/2025/a.pdf"), b"A").unwrap();
        std::fs::write(root.join("letters/received/2024/b.pdf"), b"B").unwrap();
        std::fs::create_dir_all(Letters::folder(&root)).unwrap();
        let older = "[[letter]]\nid = \"a\"\nfile = \"letters/2025/a.pdf\"\nstatus = \"done\"\nkind = \"other\"\nfuture = { x = 1 }\n\n[[letter]]\nid = \"b\"\nfile = \"letters/2024/b.pdf\"\nstatus = \"done\"\nkind = \"other\"\n";
        std::fs::write(Letters::folder(&root).join(MANIFEST), older).unwrap();
        let before = Letters::load(&root).unwrap();
        assert!(before.list.iter().all(|l| l.state == State::Received));
        assert_eq!(before.file_path(before.get("b").unwrap()), root.join("letters/received/2024/b.pdf"), "found where another device filed it");
        Letters::change(&root, |_| ()).unwrap();
        let after = Letters::load(&root).unwrap();
        assert_eq!(after.get("a").unwrap().file, "letters/received/2025/a.pdf");
        assert_eq!(after.get("b").unwrap().file, "letters/received/2024/b.pdf");
        assert!(root.join("letters/received/2025/a.pdf").is_file() && !root.join("letters/2025/a.pdf").exists());
        let text = std::fs::read_to_string(Letters::folder(&root).join(MANIFEST)).unwrap();
        assert!(text.contains("version = 2") && text.contains("state = \"received\"") && text.contains("future = { x = 1 }"), "{text}");
        // An older Sioul wrote it back without the states: read from the folders.
        std::fs::write(Letters::folder(&root).join(MANIFEST), "[[letter]]\nid = \"s\"\nfile = \"letters/sent/2026/s.pdf\"\nkind = \"other\"\n").unwrap();
        assert_eq!(Letters::load(&root).unwrap().get("s").unwrap().state, State::Sent);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A written letter's files move together (the letters editor's
    /// design): its `x.md` and `x.pdf.sig` follow `x.pdf` between states and
    /// folders, renamed alike, its `markdown` named again; another letter's
    /// file beside it stays. The `markdown` key is read and written back.
    #[test]
    fn a_written_letter_s_files_move_together() {
        let root = std::env::temp_dir().join(format!("sioul-letters-siblings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let draft = root.join("letters/draft/2026");
        std::fs::create_dir_all(&draft).unwrap();
        for (name, bytes) in [("answer.pdf", "pdf"), ("answer.md", "md"), ("answer.pdf.sig", "sig"), ("answer 2.pdf", "other")] {
            std::fs::write(draft.join(name), bytes).unwrap();
        }
        let mut letters = Letters::load(&root).unwrap();
        let mut letter = Letter { id: "w".into(), file: "letters/draft/2026/answer.pdf".into(), markdown: "letters/draft/2026/answer.md".into(), received: Some(day("2027-03-20")), state: State::Draft, ..Letter::default() };
        letters.file_into(&mut letter, State::Sent, "Town Hall").unwrap();
        let sent = root.join("letters/sent/Town Hall/2027");
        assert_eq!((letter.file.as_str(), letter.markdown.as_str()), ("letters/sent/Town Hall/2027/answer.pdf", "letters/sent/Town Hall/2027/answer.md"));
        assert_eq!(std::fs::read_to_string(sent.join("answer.md")).unwrap(), "md");
        assert_eq!(std::fs::read_to_string(sent.join("answer.pdf.sig")).unwrap(), "sig");
        assert!(!draft.join("answer.md").exists() && !draft.join("answer.pdf.sig").exists() && draft.join("answer 2.pdf").is_file(), "another letter's file stays");
        letters.put(letter.clone());
        letters.save().unwrap();
        let text = std::fs::read_to_string(Letters::folder(&root).join(MANIFEST)).unwrap();
        assert!(text.contains("markdown = \"letters/sent/Town Hall/2027/answer.md\""), "{text}");
        assert_eq!(Letters::load(&root).unwrap().get("w").unwrap().markdown, letter.markdown);
        let _ = std::fs::remove_dir_all(&root);
    }
}
