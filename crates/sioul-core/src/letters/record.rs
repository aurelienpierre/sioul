// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A letter's data record put right (docs/porch.md, "Paper letters"): its
//! fields by name (`Field`), what the person said of them (`Letter::said`,
//! each with a digest of the value said), what an agent wrote (`Letter::by_agent`), and the one way the window
//! writes a correction (`Letters::correct_at`), with its Undo. A reading
//! never replaces what the letter holds (`Letter::take_reading`), and an
//! agent never changes what the person said.

use super::{Kind, Letter, Letters, Reading};
use crate::money::Money;
use crate::storage::Places;
use crate::words::{LetterWords, Words};

/// The longest subject, sender, reference or addressee kept, in characters.
const LINE_LONGEST: usize = 200;
/// The most characters read of a line of a letter's text (a page printed has some 200).
pub(super) const READ_LONGEST: usize = 400;
/// The most lines of a postal address, and the longest of them.
const ADDRESS_LINES: usize = 12;
const ADDRESS_LINE_LONGEST: usize = 120;

/// A field of a letter's data record (`Reading`), by the name its key has in
/// `letters.toml` and in an agent's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Sender,
    SenderAddress,
    Subject,
    Kind,
    Dated,
    Amount,
    Deadline,
    Why,
    Appointment,
    Registered,
    Reference,
    Addressee,
}

impl Field {
    pub const ALL: [Field; 12] = [Field::Sender, Field::SenderAddress, Field::Subject, Field::Kind, Field::Dated, Field::Amount, Field::Deadline, Field::Why, Field::Appointment, Field::Registered, Field::Reference, Field::Addressee];

    /// Those the window's « Correct… » shows to be put right, in its order.
    /// Not the addressee: whom a letter is for is chosen among the persons
    /// (« For… »), since a name typed there could take the letter away from
    /// someone kept from agents (`persons::Persons::kept_letters`).
    pub const SHOWN: [Field; 9] = [Field::Sender, Field::SenderAddress, Field::Subject, Field::Kind, Field::Dated, Field::Amount, Field::Deadline, Field::Appointment, Field::Reference];

    pub fn id(self) -> &'static str {
        match self {
            Field::Sender => "sender",
            Field::SenderAddress => "sender_address",
            Field::Subject => "subject",
            Field::Kind => "kind",
            Field::Dated => "dated",
            Field::Amount => "amount",
            Field::Deadline => "deadline",
            Field::Why => "why",
            Field::Appointment => "appointment",
            Field::Registered => "registered",
            Field::Reference => "reference",
            Field::Addressee => "addressee",
        }
    }

    pub fn of(id: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.id() == id)
    }
}

/// A line of a letter as kept: its white space single, no control character, bounded.
fn line(text: &str, longest: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().filter(|c| !c.is_control()).take(longest).collect::<String>().trim_end().to_string()
}

impl Reading {
    /// A field's value as text, as `put` reads it back: a day "2026-11-05",
    /// an appointment "2026-11-05T14:30", an amount "86.40", a kind's id;
    /// "" for none.
    pub fn value(&self, field: Field) -> String {
        let day = |d: Option<jiff::civil::Date>| d.map(|d| d.to_string()).unwrap_or_default();
        match field {
            Field::Sender => self.sender.clone(),
            Field::SenderAddress => self.sender_address.clone(),
            Field::Subject => self.subject.clone(),
            Field::Kind => self.kind.id().to_string(),
            Field::Dated => day(self.dated),
            Field::Amount => self.amount.map(|a| format!("{}{}.{:02}", if a.cents() < 0 { "-" } else { "" }, a.cents().unsigned_abs() / 100, a.cents().unsigned_abs() % 100)).unwrap_or_default(),
            Field::Deadline => day(self.deadline),
            Field::Why => self.why.clone(),
            Field::Appointment => match self.appointment {
                None => String::new(),
                Some((d, None)) => d.to_string(),
                Some((d, Some((h, m)))) => format!("{d}T{h:02}:{m:02}"),
            },
            Field::Registered => if self.registered { "yes" } else { "" }.to_string(),
            Field::Reference => self.reference.clone(),
            Field::Addressee => self.addressee.clone(),
        }
    }

    /// A field set from its text (`value`), cleaned and bounded; false, and
    /// nothing set, when the text is no such value.
    #[must_use]
    pub fn put(&mut self, field: Field, text: &str) -> bool {
        let text = text.trim();
        let day = |text: &str| -> Option<Option<jiff::civil::Date>> { if text.is_empty() { Some(None) } else { text.parse().ok().map(Some) } };
        match field {
            Field::Sender => self.sender = line(text, LINE_LONGEST),
            Field::SenderAddress => self.sender_address = text.lines().map(|l| line(l, ADDRESS_LINE_LONGEST)).filter(|l| !l.is_empty()).take(ADDRESS_LINES).collect::<Vec<_>>().join("\n"),
            Field::Subject => self.subject = line(text, LINE_LONGEST),
            Field::Kind => {
                let kind = Kind::of(text);
                if !text.is_empty() && kind.id() != text {
                    return false;
                }
                self.kind = kind;
            }
            Field::Dated | Field::Deadline => {
                let Some(day) = day(text) else { return false };
                *(if field == Field::Dated { &mut self.dated } else { &mut self.deadline }) = day;
            }
            Field::Amount => {
                let amount = if text.is_empty() { None } else { text.parse::<f64>().ok().filter(|v| v.is_finite()).map(Money::from_units) };
                if amount.is_none() && !text.is_empty() {
                    return false;
                }
                self.amount = amount;
            }
            Field::Why => self.why = text.to_string(),
            Field::Appointment => {
                let (date, time) = text.split_once('T').map_or((text, ""), |(d, t)| (d, t));
                let Some(date) = day(date) else { return false };
                let hour = crate::zone::hour_typed(time).map(|t| (t.hour(), t.minute()));
                if !time.is_empty() && hour.is_none() {
                    return false;
                }
                self.appointment = date.map(|d| (d, hour));
            }
            Field::Registered => self.registered = text == "yes",
            Field::Reference => self.reference = line(text, LINE_LONGEST),
            Field::Addressee => self.addressee = line(text, LINE_LONGEST),
        }
        true
    }

    /// A field taken from another reading, as it is there.
    fn take(&mut self, from: &Reading, field: Field) {
        match field {
            Field::Sender => self.sender = from.sender.clone(),
            Field::SenderAddress => self.sender_address = from.sender_address.clone(),
            Field::Subject => self.subject = from.subject.clone(),
            Field::Kind => self.kind = from.kind,
            Field::Dated => self.dated = from.dated,
            Field::Amount => self.amount = from.amount,
            Field::Deadline => self.deadline = from.deadline,
            Field::Why => self.why = from.why.clone(),
            Field::Appointment => self.appointment = from.appointment,
            Field::Registered => self.registered = from.registered,
            Field::Reference => self.reference = from.reference.clone(),
            Field::Addressee => self.addressee = from.addressee.clone(),
        }
    }

    /// Whether a field holds nothing: a kind nobody chose ("other") holds nothing.
    pub fn holds_nothing(&self, field: Field) -> bool {
        match field {
            Field::Kind => self.kind == Kind::Other,
            _ => self.value(field).is_empty(),
        }
    }
}

fn mark(list: &mut Vec<String>, field: Field, on: bool) {
    let held = list.iter().any(|f| f == field.id());
    if on && !held {
        list.push(field.id().to_string());
    } else if !on && held {
        list.retain(|f| f != field.id());
    }
}

/// What the person said of a field, as `Letter::said` holds it: its name and
/// a digest of its value, FNV-1a on 64 bits of `Reading::value`'s text, each
/// of its lines with its white space single ("amount=…", 16 hexadecimal
/// digits). The same on every device and in every version: neither that text
/// nor this digest may change.
fn said_as(field: Field, value: &str) -> String {
    let plain = value.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    let digest = plain.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{}={digest:016x}", field.id())
}

/// The name of a field in a line of `Letter::said`.
fn said_name(said: &str) -> &str {
    said.split_once('=').map_or(said, |(name, _)| name)
}

impl Letter {
    /// What `said` holds of this field, whatever its value is now.
    fn said_of(&self, field: Field) -> Option<&String> {
        self.said.iter().find(|s| said_name(s) == field.id())
    }

    /// What `said` holds of this field set, in its place when it had one.
    fn set_said(&mut self, field: Field, said: Option<String>) {
        let at = self.said.iter().position(|s| said_name(s) == field.id());
        match (at, said) {
            (Some(at), Some(said)) => self.said[at] = said,
            (None, Some(said)) => self.said.push(said),
            (Some(at), None) => drop(self.said.remove(at)),
            (None, None) => {}
        }
    }

    /// Whether the person confirmed or corrected this field, an emptied one
    /// included, and its value is still the one they said: another one there
    /// (an older Sioul changed it, which knows no mark) is not theirs.
    pub fn is_said(&self, field: Field) -> bool {
        self.said_of(field).is_some_and(|said| *said == said_as(field, &self.reading.value(field)))
    }

    /// The names of the fields the person said, as they are now (`is_said`);
    /// one this version does not know is named too.
    pub fn said_now(&self) -> Vec<&str> {
        self.said.iter().map(|s| said_name(s)).filter(|name| Field::of(name).is_none_or(|f| self.is_said(f))).collect()
    }

    /// Whether an agent wrote this field, not confirmed since.
    pub fn is_by_agent(&self, field: Field) -> bool {
        self.by_agent.iter().any(|f| f == field.id())
    }

    /// An agent wrote this field.
    pub fn wrote_by_agent(&mut self, field: Field) {
        mark(&mut self.by_agent, field, true);
    }

    /// The person says this field, as it is now.
    pub fn confirm(&mut self, field: Field) {
        self.set_said(field, Some(said_as(field, &self.reading.value(field))));
        mark(&mut self.by_agent, field, false);
    }

    /// What its scan says, read now: only the fields that hold nothing and
    /// that neither the person nor an agent said are filled. The words that
    /// set its date come with that date alone.
    pub fn take_reading(&mut self, read: &Reading) {
        let free = |letter: &Letter, field: Field| letter.reading.holds_nothing(field) && !letter.is_said(field) && !letter.is_by_agent(field);
        let dated_so = free(self, Field::Deadline);
        for field in Field::ALL {
            if free(self, field) && (field != Field::Why || dated_so) {
                self.reading.take(read, field);
            }
        }
    }

    /// Its subject as its record holds it; None when none was ever read,
    /// written or said: its kept text may say it (`subject_of`), shown, never written.
    pub fn subject_held(&self) -> Option<&str> {
        let said = !self.reading.subject.is_empty() || self.is_said(Field::Subject) || self.is_by_agent(Field::Subject);
        said.then_some(self.reading.subject.as_str())
    }

    /// Whether a field's value is a guess the person may look at: one an
    /// agent wrote, one that is no longer what the person said, or a sender
    /// taken from the letterhead's first line rather than a body the word
    /// lists know. Never one the person said.
    pub fn to_check(&self, looked: &Words, field: Field) -> bool {
        !self.is_said(field) && (self.is_by_agent(field) || self.said_of(field).is_some() || (field == Field::Sender && guessed_sender(looked, &self.reading.sender)))
    }
}

/// Whether a sender read is no body the word lists know: the letterhead's first line.
pub fn guessed_sender(looked: &Words, sender: &str) -> bool {
    !sender.is_empty() && !looked.letters.senders.iter().any(|(name, _)| name == sender)
}

/// A field as the window's form gives it back: what the record held as the
/// form opened (`was`), what the form showed then (`shown`: the same, or a
/// proposal the record does not hold), and what it holds now, each as
/// `Reading::value` writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Put {
    pub field: Field,
    pub was: String,
    pub shown: String,
    pub now: String,
}

/// Why a correction was not written: nothing of it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// No such letter any more.
    Gone,
    /// These fields changed elsewhere since the form opened.
    Elsewhere(Vec<Field>),
    /// This field's text is no value of its kind.
    Unread(Field),
    /// The list could not be read or written.
    File(String),
}

impl Letters {
    /// The fields of a letter put right: under the list's lock, over the
    /// letter as it is then, each field changed in the form written and
    /// said by the person; with `all_right`, each field shown is said, as
    /// it is, but one shown empty: nothing there says that it has none.
    /// A field that changed elsewhere since the form opened refuses
    /// the whole, nothing written. The letter before, then after: the same
    /// when there was nothing to write, and the file is left as it is.
    ///
    /// A deadline changed takes the words that set it with it: those of a
    /// `Field::Why` among `puts`, read with that day, whatever it says it
    /// was; else the letter's own, unless they name another date. They are
    /// never said on their own. The addressee is left as it is: whom a
    /// letter is for is chosen among the persons (`Field::SHOWN`).
    pub fn correct_at(places: &Places, looked: &Words, id: &str, puts: &[Put], all_right: bool) -> Result<(Letter, Letter), Refused> {
        let asked: Vec<&Put> = puts.iter().filter(|p| !matches!(p.field, Field::Addressee | Field::Why) && (p.now != p.shown || (all_right && !p.now.trim().is_empty()))).collect();
        let why = puts.iter().find(|p| p.field == Field::Why).map(|p| p.now.trim());
        Letters::put_right(places, id, |letter| {
            let mut elsewhere = Vec::new();
            for put in &asked {
                let held = letter.reading.value(put.field);
                let mut given = letter.reading.clone();
                if put.now != put.was && !given.put(put.field, &put.now) {
                    return Err(Refused::Unread(put.field));
                }
                // The same value come from elsewhere meanwhile is no conflict.
                if held != put.was && (put.now == put.was || given.value(put.field) != held) {
                    elsewhere.push(put.field);
                }
                if put.field == Field::Deadline && given.deadline != letter.reading.deadline {
                    let words = why.unwrap_or(if names_another_day(looked, &given.why, given.deadline) { "" } else { given.why.as_str() }).to_string();
                    if words != given.why {
                        given.why = words;
                        mark(&mut letter.by_agent, Field::Why, false);
                    }
                }
                letter.reading = given;
                letter.confirm(put.field);
            }
            if elsewhere.is_empty() { Ok(()) } else { Err(Refused::Elsewhere(elsewhere)) }
        })
    }

    /// The Undo of `correct_at`: each field it changed, with what was said of
    /// it, as it was, while it is still as the correction left it; one
    /// changed since refuses the whole, nothing written.
    pub fn uncorrect_at(places: &Places, id: &str, was: &Letter, to: &Letter) -> Result<(), Refused> {
        let held = |letter: &Letter, field: Field| (letter.reading.value(field), letter.said_of(field).cloned(), letter.is_by_agent(field));
        let changed: Vec<Field> = Field::ALL.into_iter().filter(|f| held(was, *f) != held(to, *f)).collect();
        Letters::put_right(places, id, |letter| {
            let since: Vec<Field> = changed.iter().copied().filter(|f| held(letter, *f) != held(to, *f)).collect();
            if !since.is_empty() {
                return Err(Refused::Elsewhere(since));
            }
            for field in &changed {
                letter.reading.take(&was.reading, *field);
                letter.set_said(*field, was.said_of(*field).cloned());
                mark(&mut letter.by_agent, *field, was.is_by_agent(*field));
            }
            Ok(())
        })
        .map(drop)
    }

    /// One letter changed under the list's lock by `change`, written back only
    /// when it changed: as it was, then as it is.
    fn put_right(places: &Places, id: &str, change: impl FnOnce(&mut Letter) -> Result<(), Refused>) -> Result<(Letter, Letter), Refused> {
        // Why the list is not written: a refusal, or nothing to write.
        let mut kept: Option<Result<(Letter, Letter), Refused>> = None;
        let written = Letters::try_change_at(places, |letters| {
            let stop = |kept: &mut Option<_>, why| {
                *kept = Some(why);
                Err(String::new())
            };
            let Some(was) = letters.get(id).cloned() else { return stop(&mut kept, Err(Refused::Gone)) };
            let mut letter = was.clone();
            if let Err(refused) = change(&mut letter) {
                return stop(&mut kept, Err(refused));
            }
            if letter == was {
                return stop(&mut kept, Ok((was.clone(), was)));
            }
            letters.put(letter.clone());
            Ok((was, letter))
        });
        match kept {
            Some(why) => why,
            None => written.map_err(Refused::File),
        }
    }
}

/// The parts of a line set apart by three spaces or more (columns of a page,
/// a label set far from its words), each with the column it starts at.
fn cells(line: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut spaces = 3;
    for (at, c) in line.replace('\t', "    ").chars().enumerate() {
        if c.is_whitespace() {
            spaces += 1;
            continue;
        }
        match out.last_mut() {
            Some((_, cell)) if spaces < 3 => {
                cell.extend(std::iter::repeat_n(' ', spaces));
                cell.push(c);
            }
            _ => out.push((at, c.to_string())),
        }
        spaces = 0;
    }
    out
}

/// Whether the words that set a deadline name a date, and not `day`: a date
/// without its year is one of `day`'s.
fn names_another_day(looked: &Words, why: &str, day: Option<jiff::civil::Date>) -> bool {
    let plain = super::plain(why);
    let words: Vec<&str> = plain.split_whitespace().collect();
    let mut named: Vec<jiff::civil::Date> = super::dates(&looked.letters, &words).into_iter().map(|(_, d)| d).collect();
    if named.is_empty() {
        let year = day.map_or_else(|| "2000".to_string(), |d| d.year().to_string());
        let number = |w: &str| w.chars().all(|c| c.is_ascii_digit());
        named = words.windows(2).filter(|two| !(number(two[0]) && number(two[1]))).flat_map(|two| super::dates(&looked.letters, &[two[0], two[1], &year])).map(|(_, d)| d).collect();
    }
    !named.is_empty() && !day.is_some_and(|day| named.contains(&day))
}

/// Whether a line under a subject is no second line of it: a label and its
/// colon (an hour's is none), a salutation, or a place and a date.
fn begins_anew(lw: &LetterWords, line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let digit = |at: Option<usize>| at.and_then(|at| chars.get(at)).is_some_and(char::is_ascii_digit);
    if chars.iter().enumerate().any(|(at, c)| *c == ':' && !(digit(at.checked_sub(1)) && digit(Some(at + 1)))) {
        return true;
    }
    let plain = super::plain(line);
    let words: Vec<&str> = plain.split_whitespace().collect();
    let first = words.first().copied().unwrap_or_default();
    if ["madame", "monsieur", "mademoiselle", "mesdames", "messieurs", "mme", "mlle", "dear", "hello", "bonjour", "sir", "madam", "cher", "chere", "chers", "cheres"].contains(&first) {
        return true;
    }
    // « Valbourg, le 3 mars 2030 »: a name, a comma or « le », and a date to the line's end.
    let Some((at, _)) = super::dates(lw, &words).into_iter().next_back().filter(|(at, _)| at + 3 == words.len()) else { return false };
    let before = &words[..at];
    let joined = before.last().is_none_or(|w| ["le", "the", "on"].contains(w)) || line.contains(',');
    joined && before.len() <= 6 && line.chars().find(|c| c.is_alphanumeric()).is_some_and(|c| c.is_uppercase() || c.is_numeric())
}

/// What a letter is about, as its own line says it ("Objet : …",
/// "Subject: …", "Re: …": `LetterWords::subjects`), with the next line when
/// that one goes on at the words' own column; in a text that keeps no
/// indentation (a page read by Tesseract), when it starts in lower case.
/// "" when it says none. Only the letter's first two pages are looked at,
/// `READ_LONGEST` characters of each line, and the first such line counts.
pub fn subject_of(looked: &Words, text: &str) -> String {
    let lw: &LetterWords = &looked.letters;
    let labels = super::normal(&lw.subjects);
    // A cell that starts by one of the labels and a colon: what follows it.
    let after = |cell: &str| -> Option<String> {
        let (label, rest) = cell.split_once(':')?;
        labels.iter().any(|l| super::plain(label).trim() == l).then(|| rest.trim().to_string())
    };
    // Each line's cells made once, a hostile text's long lines cut.
    let lines: Vec<String> = text.lines().take(150).map(|l| l.chars().take(READ_LONGEST).collect()).collect();
    let rows: Vec<Vec<(usize, String)>> = lines.iter().map(|l| cells(l)).collect();
    let indented = lines.iter().any(|l| !l.trim().is_empty() && l.trim_start_matches('\u{c}').starts_with(char::is_whitespace));
    for (n, row) in rows.iter().enumerate() {
        let next = rows.get(n + 1).map(Vec::as_slice).unwrap_or_default();
        for (k, (column, cell)) in row.iter().enumerate() {
            let Some(mut subject) = after(cell) else { continue };
            // The words' own column: the label's cell, or the next one of its line.
            let mut words_at = None;
            if subject.is_empty() && let Some((at, next)) = row.get(k + 1) {
                subject = next.clone();
                words_at = Some(*at);
            } else if !subject.is_empty() {
                words_at = Some(column + cell.chars().count() - subject.chars().count());
            }
            // Nothing to read in its words (control characters alone): the next label.
            subject = line(&subject, LINE_LONGEST);
            if subject.is_empty() && words_at.is_some() {
                continue;
            }
            let more = match words_at {
                // Its words on the next line, further in than the label.
                None => next.iter().find(|(at, _)| at > column),
                Some(_) if !indented => next.first().filter(|(at, more)| *at == 0 && k == 0 && more.starts_with(char::is_lowercase)),
                Some(words_at) => next.iter().find(|(at, _)| at.abs_diff(words_at) <= 2),
            };
            if let Some((_, more)) = more.filter(|(_, more)| !begins_anew(lw, more)) {
                subject = format!("{subject} {more}");
            }
            let subject = line(&subject, LINE_LONGEST);
            if !subject.is_empty() {
                return subject;
            }
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letters::MANIFEST;
    use std::path::{Path, PathBuf};

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("sioul-letters-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn list(root: &Path) -> PathBuf {
        Letters::folder(root).join(MANIFEST)
    }

    fn day(text: &str) -> jiff::civil::Date {
        text.parse().unwrap()
    }

    /// A letter read from its scan, with a sender no list knows.
    fn sample() -> Letter {
        let reading = Reading { sender: "Exemple Energie".into(), kind: Kind::Bill, amount: Some(Money(8640)), deadline: Some(day("2026-11-30")), why: "avant le 30 novembre 2026".into(), appointment: Some((day("2026-12-02"), Some((9, 5)))), reference: "C-1000".into(), ..Reading::default() };
        Letter { id: "a1".into(), file: "letters/inbox/a.pdf".into(), source: "a.pdf|4|1".into(), status: "new".into(), reading, ..Letter::default() }
    }

    fn put(field: Field, was: &str, now: &str) -> Put {
        Put { field, was: was.into(), shown: was.into(), now: now.into() }
    }

    /// The subject on its label's line in French and in English, continued on
    /// a next line further in; its words far from the label, or in the left
    /// column of two; never another label's line, bounded, "" without one.
    #[test]
    fn a_letter_s_subject_is_its_own_line_s() {
        let words = Words::builtin();
        for (text, subject) in [
            ("Ville-Exemple, le 3 mars 2030\n\nObjet : Relevé de votre compteur\n\nMadame,", "Relevé de votre compteur"),
            ("OBJET: Relevé", "Relevé"),
            ("Subject: Your meter\nDear customer", "Your meter"),
            ("Re: Order 12: what comes next", "Order 12: what comes next"),
            ("  Objet :  Résiliation de votre contrat\n           d'entretien de la chaudière\n\nMadame", "Résiliation de votre contrat d'entretien de la chaudière"),
            ("Objet :\n    Votre demande", "Votre demande"),
            ("Objet :        Votre demande", "Votre demande"),
            ("N/Réf : 12345      Objet : Votre demande       Page 1", "Votre demande"),
            ("Objet : Votre demande\n                                             99100 VALBOURG", "Votre demande"),
            ("Objet : Votre demande\n        Référence : 12345", "Votre demande"),
            ("Objet : Votre demande\nMadame, Monsieur,", "Votre demande"),
            // Under the words' own column alone, never what begins anew there.
            ("Objet : Résiliation du contrat\n    Madame, Monsieur,", "Résiliation du contrat"),
            ("Objet : Votre demande\n        Madame, Monsieur,", "Votre demande"),
            ("Objet : Votre demande\n        Dossier suivi par : Mme Exemple", "Votre demande"),
            ("Objet : Votre demande\n        Valbourg, le 3 mars 2030", "Votre demande"),
            ("Objet : Votre demande\n        PJ : 2 documents", "Votre demande"),
            ("Objet : Votre demande\n  du 3 mars 2030", "Votre demande"),
            ("Objet : Votre demande\n        du 3 mars 2030 à 14:30", "Votre demande du 3 mars 2030 à 14:30"),
            ("Objet : Votre demande\n          Annexe", "Votre demande Annexe"),
            ("Objet : Votre demande\n           Annexe", "Votre demande"),
            // A text without indentation: a next line that goes on in lower case.
            ("Exemple Energie\nObjet : Relevé de votre\ncompteur d'eau\n\n\u{c}Page 2", "Relevé de votre compteur d'eau"),
            ("Exemple Energie\nObjet : Relevé\n\ncompteur d'eau", "Relevé"),
            ("Exemple Energie\nObjet : Relevé\nVotre compteur", "Relevé"),
            ("Exemple Energie\nObjet : Relevé\nréf : 12", "Relevé"),
            ("   Exemple Energie\nObjet : Relevé\ncompteur d'eau", "Relevé"),
            ("Cet objet est à vous.\nL'objet du contrat : une chaudière", ""),
            ("Objet :\n\nMadame,", ""),
            ("", ""),
        ] {
            assert_eq!(subject_of(&words, text), subject, "{text:?}");
        }
        assert_eq!(subject_of(&words, &format!("Objet : {}", "mot ".repeat(200))).chars().count(), LINE_LONGEST - 1, "bounded, no space at its end");
        let read = crate::letters::read(&words, "Exemple Energie\n12 rue des Tilleuls\n99100 VALBOURG\n\nObjet : Relevé\n", day("2030-03-04"));
        assert_eq!((read.subject.as_str(), read.sender_address.as_str()), ("Relevé", ""), "an address is never read into the record");
    }

    /// Each field's value as text, put back: the same field; a text that is no such value puts nothing.
    #[test]
    fn a_field_s_value_is_put_back_as_it_reads() {
        let full = Reading { dated: Some(day("2026-11-01")), registered: true, addressee: "Sam Exemple".into(), subject: "Relevé".into(), sender_address: "12 rue des Tilleuls\n99100 VALBOURG".into(), ..sample().reading };
        let mut back = Reading::default();
        for field in Field::ALL {
            assert_eq!(Field::of(field.id()), Some(field));
            assert!(back.put(field, &full.value(field)), "{field:?}");
        }
        assert_eq!(back, full);
        assert_eq!(full.value(Field::Amount), "86.40");
        assert_eq!(full.value(Field::Appointment), "2026-12-02T09:05");
        for (field, wrong) in [(Field::Kind, "novel"), (Field::Dated, "the 3rd"), (Field::Amount, "much"), (Field::Amount, "inf"), (Field::Appointment, "2026-12-02T25:00"), (Field::Appointment, "soonT09:00")] {
            assert!(!back.put(field, wrong), "{field:?} {wrong}");
        }
        assert_eq!(back, full, "nothing put");
        assert!(back.put(Field::SenderAddress, "  12 rue   des Tilleuls \r\n\r\n 99100 VALBOURG\n") && back.put(Field::Subject, "Relevé\nannuel"));
        assert_eq!((back.sender_address.as_str(), back.subject.as_str()), ("12 rue des Tilleuls\n99100 VALBOURG", "Relevé annuel"));
    }

    /// The new keys are written only when given, a name unknown in the lists
    /// is kept, and a Sioul that knows none of these keys carries them
    /// through its own write (`Letter::extra`, which 0.7.1 has): the keys are
    /// named here as no version knows them, then named back.
    #[test]
    fn the_record_s_keys_survive_a_sioul_that_does_not_know_them() {
        let root = folder("record-keys");
        let mut full = sample();
        full.reading.subject = "Relevé de \"votre\" compteur".into();
        full.reading.sender_address = "Service clients\n12 rue des Tilleuls\n99100 VALBOURG".into();
        full.said = vec![said_as(Field::Sender, "Exemple Energie"), "of_a_newer_sioul".into()];
        full.by_agent = vec!["reference".into()];
        let bare = Letter { id: "b1".into(), ..sample() };
        Letters::change(&root, |letters| letters.list = vec![full.clone(), bare.clone()]).unwrap();
        assert_eq!(Letters::load(&root).unwrap().list, [full.clone(), bare.clone()]);
        let text = std::fs::read_to_string(list(&root)).unwrap();
        for key in ["subject = ", "sender_address = ", "said = ", "by_agent = "] {
            assert_eq!(text.matches(key).count(), 1, "{key} for the one that has it: {text}");
        }
        let rename = |text: &str, from: &str, to: &str| ["subject", "sender_address", "said", "by_agent"].iter().fold(text.to_string(), |t, k| t.replace(&format!("\n{from}{k} = "), &format!("\n{to}{k} = ")));
        std::fs::write(list(&root), rename(&text, "", "zz_")).unwrap();
        Letters::change(&root, |letters| {
            assert_eq!(letters.list[0].extra.len(), 4, "not known: {:?}", letters.list[0].extra);
            letters.list[0].status = "done".into();
        })
        .unwrap();
        let carried = std::fs::read_to_string(list(&root)).unwrap();
        std::fs::write(list(&root), rename(&carried, "zz_", "")).unwrap();
        full.status = "done".into();
        assert_eq!(Letters::load(&root).unwrap().list, [full, bare]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A correction writes the fields changed alone, over the letter as its
    /// file says it then, and says them; what an agent wrote of them is no
    /// longer marked; an emptied field is said too. Nothing changed: the file
    /// stays as it was. « Everything is right » says every field shown.
    #[test]
    fn a_correction_writes_the_fields_changed_alone() {
        let root = folder("record-correct");
        let places = Places::under(&root);
        let mut letter = sample();
        letter.by_agent = vec!["sender".into(), "reference".into()];
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        // Another device files it and reads an addressee while the form is open.
        Letters::change(&root, |letters| {
            letters.list[0].status = "done".into();
            letters.list[0].reading.addressee = "Sam Exemple".into();
        })
        .unwrap();
        let puts = [put(Field::Sender, "Exemple Energie", " Exemple  Énergie "), put(Field::Amount, "86.40", ""), put(Field::Reference, "C-1000", "C-1000"), put(Field::Addressee, "Sam Exemple", "")];
        let (was, now) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &puts, false).unwrap();
        let kept = Letters::load(&root).unwrap().list[0].clone();
        assert_eq!(kept, now);
        assert_eq!((was.reading.sender.as_str(), kept.reading.sender.as_str(), kept.reading.amount), ("Exemple Energie", "Exemple Énergie", None));
        assert_eq!((kept.said_now(), kept.by_agent.clone()), (vec!["sender", "amount"], vec!["reference".to_string()]));
        assert_eq!((kept.status.as_str(), kept.reading.addressee.as_str(), kept.reading.why.as_str()), ("done", "Sam Exemple", "avant le 30 novembre 2026"), "the rest as it is now");
        // Nothing changed: nothing written.
        let before = (std::fs::read(list(&root)).unwrap(), std::fs::metadata(list(&root)).unwrap().modified().unwrap());
        assert_eq!(Letters::correct_at(&places, Words::builtin_ref(), "a1", &[put(Field::Reference, "C-1000", "C-1000")], false), Ok((kept.clone(), kept.clone())));
        assert_eq!((std::fs::read(list(&root)).unwrap(), std::fs::metadata(list(&root)).unwrap().modified().unwrap()), before);
        // Everything is right: each field shown, as it is; a proposal shown is written.
        let all: Vec<Put> = Field::SHOWN.into_iter().map(|f| put(f, &kept.reading.value(f), &kept.reading.value(f))).map(|p| if p.field == Field::Subject { Put { shown: "Relevé".into(), now: "Relevé".into(), ..p } } else { p }).collect();
        let (_, right) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &all, true).unwrap();
        // A field shown empty is not said to be nothing; the amount, emptied before, still is.
        assert!(Field::SHOWN.into_iter().all(|f| right.is_said(f) != (right.reading.holds_nothing(f) && f != Field::Amount)) && right.by_agent.is_empty() && !right.is_said(Field::Why) && !right.is_said(Field::Addressee), "{right:?}");
        assert_eq!(right.reading, Reading { subject: "Relevé".into(), ..kept.reading.clone() });
        assert!(right.reading.holds_nothing(Field::SenderAddress), "{right:?}");
        // A field emptied in the form is, whatever its record held.
        let (_, none) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[Put { field: Field::SenderAddress, was: String::new(), shown: "12 rue Haute\n69006 LYON".into(), now: String::new() }], true).unwrap();
        assert!(none.is_said(Field::SenderAddress) && none.reading.holds_nothing(Field::SenderAddress));
        // A proposal taken out is said to be nothing.
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        let (_, none) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[Put { field: Field::Subject, was: String::new(), shown: "Relevé".into(), now: String::new() }], false).unwrap();
        assert!(none.is_said(Field::Subject) && none.subject_held() == Some(""));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A field that changed elsewhere since the form opened refuses the whole
    /// correction, its name said, the file as it was; the same value come
    /// from elsewhere is none. A value that does not read, a letter gone and
    /// a list that does not read refuse too.
    #[test]
    fn a_correction_over_a_change_from_elsewhere_is_refused() {
        let root = folder("record-elsewhere");
        let places = Places::under(&root);
        Letters::change(&root, |letters| letters.put(sample())).unwrap();
        Letters::change(&root, |letters| letters.list[0].reading.reference = "C-2000".into()).unwrap();
        let before = std::fs::read(list(&root)).unwrap();
        let sender = put(Field::Sender, "Exemple Energie", "Another");
        assert_eq!(Letters::correct_at(&places, Words::builtin_ref(), "a1", &[sender.clone(), put(Field::Reference, "C-1000", "C-3000")], false), Err(Refused::Elsewhere(vec![Field::Reference])));
        assert_eq!(Letters::correct_at(&places, Words::builtin_ref(), "a1", &[put(Field::Reference, "C-1000", "C-1000")], true), Err(Refused::Elsewhere(vec![Field::Reference])), "a value not seen is not said right");
        assert_eq!(Letters::correct_at(&places, Words::builtin_ref(), "a1", &[sender.clone(), put(Field::Deadline, "2026-11-30", "the 3rd")], false), Err(Refused::Unread(Field::Deadline)));
        assert_eq!(Letters::correct_at(&places, Words::builtin_ref(), "gone", &[sender.clone()], false), Err(Refused::Gone));
        assert_eq!(std::fs::read(list(&root)).unwrap(), before, "nothing written");
        let (_, same) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[put(Field::Reference, "C-1000", "C-2000")], false).unwrap();
        assert_eq!((same.reading.reference.as_str(), same.is_said(Field::Reference)), ("C-2000", true));
        std::fs::write(list(&root), "not = [a list").unwrap();
        assert!(matches!(Letters::correct_at(&places, Words::builtin_ref(), "a1", &[sender], false), Err(Refused::File(why)) if !why.is_empty()));
        assert_eq!(std::fs::read(list(&root)).unwrap(), b"not = [a list");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Undo gives each field corrected its value and its marks back, what
    /// changed beside them kept; once one of them changed again, it is too late.
    #[test]
    fn a_correction_is_undone_with_its_marks() {
        let root = folder("record-undo");
        let places = Places::under(&root);
        let mut letter = sample();
        letter.by_agent = vec!["sender".into()];
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        let (was, to) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[put(Field::Sender, "Exemple Energie", "Another"), put(Field::Appointment, "2026-12-02T09:05", "2026-12-03")], false).unwrap();
        Letters::change(&root, |letters| letters.list[0].reading.reference = "C-2000".into()).unwrap();
        Letters::uncorrect_at(&places, "a1", &was, &to).unwrap();
        letter.reading.reference = "C-2000".into();
        assert_eq!(Letters::load(&root).unwrap().list, [letter]);
        let (was, to) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[put(Field::Sender, "Exemple Energie", "Another")], false).unwrap();
        Letters::change(&root, |letters| letters.list[0].reading.sender = "A third".into()).unwrap();
        let before = std::fs::read(list(&root)).unwrap();
        assert_eq!(Letters::uncorrect_at(&places, "a1", &was, &to), Err(Refused::Elsewhere(vec![Field::Sender])));
        assert_eq!(std::fs::read(list(&root)).unwrap(), before);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A new reading fills what holds nothing, and only that: a field said by
    /// the person or written by an agent stays, emptied too, and an entry of
    /// before these marks keeps every value it has. The words of a date come
    /// with that date alone.
    #[test]
    fn a_reading_fills_only_what_holds_nothing() {
        let read = Reading { sender: "Read".into(), kind: Kind::Reminder, amount: Some(Money(100)), dated: Some(day("2026-10-01")), deadline: Some(day("2026-12-31")), why: "avant le 31 décembre 2026".into(), registered: true, reference: "R-1".into(), addressee: "Sam Exemple".into(), subject: "Relevé".into(), ..Reading::default() };
        let mut before = sample();
        before.take_reading(&read);
        let filled = Reading { dated: read.dated, registered: true, addressee: "Sam Exemple".into(), subject: "Relevé".into(), ..sample().reading };
        assert_eq!(before.reading, filled, "an entry without marks");
        let mut empty = Letter { by_agent: vec!["reference".into()], ..Letter::default() };
        for field in [Field::Deadline, Field::Kind, Field::Subject] {
            empty.confirm(field);
        }
        empty.take_reading(&read);
        let expected = Reading { deadline: None, why: String::new(), kind: Kind::Other, subject: String::new(), reference: String::new(), ..read.clone() };
        assert_eq!(empty.reading, expected, "what was emptied stays empty");
        let mut fresh = Letter::default();
        fresh.take_reading(&read);
        assert_eq!(fresh.reading, read);
    }

    /// A text made to be slow, labels by the thousand over lines of a million
    /// characters: only the start of each line is read.
    #[test]
    fn a_hostile_text_is_read_in_bounded_work() {
        let words = Words::builtin();
        let far = |n: usize| format!("{}Objet : Votre demande", " ".repeat(n));
        assert_eq!(subject_of(&words, &far(READ_LONGEST - 30)), "Votre demande");
        assert_eq!(subject_of(&words, &far(READ_LONGEST)), "", "past what is read of a line");
        let rows = format!("{}\n{}\n", "Re:   \u{1}   ".repeat(2_000), "\u{1}   ".repeat(250_000)).repeat(2);
        let blocks = format!("{}\n{}\n", "12 rue Haute    ".repeat(60_000), "69006 LYON      ".repeat(60_000)).repeat(4);
        let begun = std::time::Instant::now();
        assert_eq!(subject_of(&words, &rows), "");
        assert_eq!(super::super::head_blocks(&blocks).len(), super::super::BLOCKS_MOST);
        crate::letters::addressee_of(&blocks);
        crate::letters::sender_block_of(&blocks, "Exemple", &|_| false);
        assert!(begun.elapsed() < std::time::Duration::from_secs(1), "{:?}", begun.elapsed());
    }

    /// What `said` holds: the field's name and a digest of its value, the
    /// same on every device and in every version. Another value there (an
    /// older Sioul's, which knows no mark) is not the person's: it is to
    /// check, and an appointment's hour counts.
    #[test]
    fn what_was_said_is_a_value_and_not_a_field_alone() {
        let words = Words::builtin();
        for (field, value, said) in [
            (Field::Amount, "86.40", "amount=2982f5e42cfb44eb"),
            (Field::Subject, "", "subject=cbf29ce484222325"),
            (Field::SenderAddress, "12 rue des Tilleuls\n99100 VALBOURG", "sender_address=51eabec5ffaf4a77"),
            (Field::Appointment, "2026-12-02T09:05", "appointment=20c2f6281c27d18e"),
        ] {
            assert_eq!(said_as(field, value), said);
        }
        let mut letter = sample();
        letter.by_agent = vec!["why".into()];
        for field in [Field::Amount, Field::Appointment, Field::Subject, Field::Reference] {
            letter.confirm(field);
        }
        assert_eq!(letter.said_now(), ["amount", "appointment", "subject", "reference"]);
        letter.reading.amount = Some(Money(9900));
        letter.reading.appointment = Some((day("2026-12-02"), Some((10, 5))));
        letter.reading.subject = "Relevé".into();
        assert_eq!(letter.said_now(), ["reference"]);
        for field in [Field::Amount, Field::Appointment, Field::Subject] {
            assert!(!letter.is_said(field) && letter.to_check(&words, field), "{field:?}");
        }
        letter.confirm(Field::Amount);
        assert_eq!((letter.said_now(), letter.said.len()), (vec!["amount", "reference"], 4), "said again, in its place");
        letter.reading.subject.clear();
        assert!(letter.is_said(Field::Subject), "emptied, as it was said");
    }

    /// The words that set a deadline go with it: a deadline read again brings
    /// its own; one typed by hand drops words that name another date, and
    /// keeps the others. Undo brings them back.
    #[test]
    fn a_deadline_s_words_go_with_it() {
        let root = folder("record-why");
        let places = Places::under(&root);
        let mut letter = sample();
        letter.by_agent = vec!["why".into()];
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        let deadline = |now: &str| put(Field::Deadline, "2026-11-30", now);
        let words = Put { field: Field::Why, was: String::new(), shown: String::new(), now: "au plus tard le 15 décembre 2026".into() };
        let (was, to) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[deadline("2026-12-15"), words.clone()], false).unwrap();
        assert_eq!((to.reading.why.as_str(), to.said_now(), to.by_agent.clone()), ("au plus tard le 15 décembre 2026", vec!["deadline"], vec![]), "said with its day alone");
        Letters::uncorrect_at(&places, "a1", &was, &to).unwrap();
        assert_eq!(Letters::load(&root).unwrap().list, [letter.clone()]);
        // Its day unchanged: its words too.
        let (_, same) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[deadline("2026-11-30"), words], true).unwrap();
        assert_eq!(same.reading.why, "avant le 30 novembre 2026");
        for (why, now, kept) in [
            ("avant le 30 novembre 2026", "2026-12-15", ""),
            ("avant le 30 novembre 2026", "", ""),
            ("avant le 15 décembre 2026", "2026-12-15", "avant le 15 décembre 2026"),
            ("Pay by 30 November", "2026-12-15", ""),
            ("Pay by 15 December", "2026-12-15", "Pay by 15 December"),
            ("dans un délai de deux mois", "2026-12-15", "dans un délai de deux mois"),
        ] {
            Letters::change(&root, |letters| {
                letters.put(letter.clone());
                letters.list[0].reading.why = why.into();
            })
            .unwrap();
            let (_, typed) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[deadline(now)], false).unwrap();
            assert_eq!(typed.reading.why, kept, "{why} {now}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Whom a letter is for is never changed by the form's way: it stays kept
    /// from agents with someone of the household who is.
    #[test]
    fn a_correction_never_takes_a_letter_from_its_addressee() {
        let root = folder("record-addressee");
        let places = Places::under(&root);
        let mut letter = sample();
        letter.reading.addressee = "Léa MARTIN".into();
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        let mut persons = crate::persons::Persons::default();
        persons.persons.push(crate::persons::Person { id: "lea".into(), name: "Léa".into(), full_name: "Léa Martin".into(), relation: "child".into(), ..Default::default() });
        let kept = |letter: &Letter| persons.kept_letters(&[(letter.id.clone(), letter.reading.addressee.clone())], &crate::links::LocalLinks::default(), &[]).len();
        assert_eq!(kept(&letter), 1);
        let (_, now) = Letters::correct_at(&places, Words::builtin_ref(), "a1", &[put(Field::Sender, "Exemple Energie", "Another"), put(Field::Addressee, "Léa MARTIN", "Léa")], true).unwrap();
        assert_eq!((now.reading.addressee.as_str(), kept(&now), now.is_said(Field::Addressee)), ("Léa MARTIN", 1, false));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What the form marks « to check »: a sender no list knows, a value an
    /// agent wrote; nothing once the person said it.
    #[test]
    fn a_guess_and_an_agent_s_value_are_to_check() {
        let words = Words::builtin();
        let mut letter = sample();
        letter.by_agent = vec!["reference".into()];
        let marked = |letter: &Letter| Field::ALL.into_iter().filter(|f| letter.to_check(&words, *f)).collect::<Vec<_>>();
        assert_eq!(marked(&letter), [Field::Sender, Field::Reference]);
        letter.confirm(Field::Sender);
        letter.confirm(Field::Reference);
        assert!(marked(&letter).is_empty());
        letter.said.clear();
        letter.by_agent = vec!["reference".into()];
        letter.reading.sender = "CAF".into();
        assert_eq!(marked(&letter), [Field::Reference], "a body the lists know");
    }
}
