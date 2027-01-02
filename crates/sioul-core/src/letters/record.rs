// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A letter's data record put right (docs/porch.md, "Paper letters"): its
//! fields by name (`Field`), what the person said of them (`Letter::said`),
//! what an agent wrote (`Letter::by_agent`), and the one way the window
//! writes a correction (`Letters::correct_at`), with its Undo. A reading
//! never replaces what the letter holds (`Letter::take_reading`), and an
//! agent never changes what the person said.

use super::{Kind, Letter, Letters, Reading};
use crate::money::Money;
use crate::storage::Places;
use crate::words::{LetterWords, Words};

/// The longest subject, sender, reference or addressee kept, in characters.
const LINE_LONGEST: usize = 200;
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

    /// Those the window's « Correct… » shows, in its order.
    pub const SHOWN: [Field; 10] = [Field::Sender, Field::SenderAddress, Field::Subject, Field::Kind, Field::Dated, Field::Amount, Field::Deadline, Field::Appointment, Field::Reference, Field::Addressee];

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

impl Letter {
    /// Whether the person confirmed or corrected this field, an emptied one included.
    pub fn is_said(&self, field: Field) -> bool {
        self.said.iter().any(|f| f == field.id())
    }

    /// Whether an agent wrote this field, not confirmed since.
    pub fn is_by_agent(&self, field: Field) -> bool {
        self.by_agent.iter().any(|f| f == field.id())
    }

    /// An agent wrote this field.
    pub fn wrote_by_agent(&mut self, field: Field) {
        mark(&mut self.by_agent, field, true);
    }

    fn confirm(&mut self, field: Field) {
        mark(&mut self.said, field, true);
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
    /// agent wrote, or a sender taken from the letterhead's first line
    /// rather than a body the word lists know. Never one the person said.
    pub fn to_check(&self, looked: &Words, field: Field) -> bool {
        !self.is_said(field) && (self.is_by_agent(field) || (field == Field::Sender && guessed_sender(looked, &self.reading.sender)))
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
    /// it is. A field that changed elsewhere since the form opened refuses
    /// the whole, nothing written. The letter before, then after: the same
    /// when there was nothing to write, and the file is left as it is.
    pub fn correct_at(places: &Places, id: &str, puts: &[Put], all_right: bool) -> Result<(Letter, Letter), Refused> {
        let asked: Vec<&Put> = puts.iter().filter(|p| all_right || p.now != p.shown).collect();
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
        let held = |letter: &Letter, field: Field| (letter.reading.value(field), letter.is_said(field), letter.is_by_agent(field));
        let changed: Vec<Field> = Field::ALL.into_iter().filter(|f| held(was, *f) != held(to, *f)).collect();
        Letters::put_right(places, id, |letter| {
            let since: Vec<Field> = changed.iter().copied().filter(|f| held(letter, *f) != held(to, *f)).collect();
            if !since.is_empty() {
                return Err(Refused::Elsewhere(since));
            }
            for field in &changed {
                letter.reading.take(&was.reading, *field);
                mark(&mut letter.said, *field, was.is_said(*field));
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

/// What a letter is about, as its own line says it ("Objet : …",
/// "Subject: …", "Re: …": `LetterWords::subjects`), with the next line when
/// that one goes on further in than the label; "" when it says none. Only
/// the letter's first two pages are looked at, and the first such line counts.
pub fn subject_of(looked: &Words, text: &str) -> String {
    let lw: &LetterWords = &looked.letters;
    let (labels, others) = (super::normal(&lw.subjects), super::normal(&lw.references));
    // A cell that starts by one of the labels and a colon: what follows it.
    let after = |cell: &str, labels: &[String]| -> Option<String> {
        let (label, rest) = cell.split_once(':')?;
        labels.iter().any(|l| super::plain(label).trim() == l).then(|| rest.trim().to_string())
    };
    let lines: Vec<&str> = text.lines().take(150).collect();
    for (n, row) in lines.iter().enumerate() {
        let row = cells(row);
        for (k, (column, cell)) in row.iter().enumerate() {
            let Some(mut subject) = after(cell, &labels) else { continue };
            // The words' own column: the label's cell, or the next one of its line.
            let mut words_at = None;
            if subject.is_empty() && let Some((at, next)) = row.get(k + 1) {
                subject = next.clone();
                words_at = Some(*at);
            } else if !subject.is_empty() {
                words_at = Some(column + cell.chars().count() - subject.chars().count());
            }
            if let Some((at, more)) = lines.get(n + 1).and_then(|l| cells(l).into_iter().find(|(at, _)| at > column))
                && words_at.is_none_or(|w| at <= w + 2)
                && after(&more, &labels).is_none()
                && !more.split_once(':').is_some_and(|(label, _)| super::has(&super::plain(label), &others))
            {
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
        full.said = vec!["sender".into(), "of_a_newer_sioul".into()];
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
        let puts = [put(Field::Sender, "Exemple Energie", " Exemple  Énergie "), put(Field::Amount, "86.40", ""), put(Field::Reference, "C-1000", "C-1000"), put(Field::Addressee, "", "")];
        let (was, now) = Letters::correct_at(&places, "a1", &puts, false).unwrap();
        let kept = Letters::load(&root).unwrap().list[0].clone();
        assert_eq!(kept, now);
        assert_eq!((was.reading.sender.as_str(), kept.reading.sender.as_str(), kept.reading.amount), ("Exemple Energie", "Exemple Énergie", None));
        assert_eq!((kept.said.clone(), kept.by_agent.clone()), (vec!["sender".to_string(), "amount".into()], vec!["reference".to_string()]));
        assert_eq!((kept.status.as_str(), kept.reading.addressee.as_str(), kept.reading.why.as_str()), ("done", "Sam Exemple", "avant le 30 novembre 2026"), "the rest as it is now");
        // Nothing changed: nothing written.
        let before = (std::fs::read(list(&root)).unwrap(), std::fs::metadata(list(&root)).unwrap().modified().unwrap());
        assert_eq!(Letters::correct_at(&places, "a1", &[put(Field::Reference, "C-1000", "C-1000")], false), Ok((kept.clone(), kept.clone())));
        assert_eq!((std::fs::read(list(&root)).unwrap(), std::fs::metadata(list(&root)).unwrap().modified().unwrap()), before);
        // Everything is right: each field shown, as it is; a proposal shown is written.
        let all: Vec<Put> = Field::SHOWN.into_iter().map(|f| put(f, &kept.reading.value(f), &kept.reading.value(f))).map(|p| if p.field == Field::Subject { Put { shown: "Relevé".into(), now: "Relevé".into(), ..p } } else { p }).collect();
        let (_, right) = Letters::correct_at(&places, "a1", &all, true).unwrap();
        assert!(Field::SHOWN.into_iter().all(|f| right.is_said(f)) && right.by_agent.is_empty() && !right.is_said(Field::Why), "{right:?}");
        assert_eq!(right.reading, Reading { subject: "Relevé".into(), ..kept.reading.clone() });
        // A proposal taken out is said to be nothing.
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        let (_, none) = Letters::correct_at(&places, "a1", &[Put { field: Field::Subject, was: String::new(), shown: "Relevé".into(), now: String::new() }], false).unwrap();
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
        assert_eq!(Letters::correct_at(&places, "a1", &[sender.clone(), put(Field::Reference, "C-1000", "C-3000")], false), Err(Refused::Elsewhere(vec![Field::Reference])));
        assert_eq!(Letters::correct_at(&places, "a1", &[put(Field::Reference, "C-1000", "C-1000")], true), Err(Refused::Elsewhere(vec![Field::Reference])), "a value not seen is not said right");
        assert_eq!(Letters::correct_at(&places, "a1", &[sender.clone(), put(Field::Deadline, "2026-11-30", "the 3rd")], false), Err(Refused::Unread(Field::Deadline)));
        assert_eq!(Letters::correct_at(&places, "gone", &[sender.clone()], false), Err(Refused::Gone));
        assert_eq!(std::fs::read(list(&root)).unwrap(), before, "nothing written");
        let (_, same) = Letters::correct_at(&places, "a1", &[put(Field::Reference, "C-1000", "C-2000")], false).unwrap();
        assert_eq!((same.reading.reference.as_str(), same.is_said(Field::Reference)), ("C-2000", true));
        std::fs::write(list(&root), "not = [a list").unwrap();
        assert!(matches!(Letters::correct_at(&places, "a1", &[sender], false), Err(Refused::File(why)) if !why.is_empty()));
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
        let (was, to) = Letters::correct_at(&places, "a1", &[put(Field::Sender, "Exemple Energie", "Another"), put(Field::Appointment, "2026-12-02T09:05", "2026-12-03")], false).unwrap();
        Letters::change(&root, |letters| letters.list[0].reading.reference = "C-2000".into()).unwrap();
        Letters::uncorrect_at(&places, "a1", &was, &to).unwrap();
        letter.reading.reference = "C-2000".into();
        assert_eq!(Letters::load(&root).unwrap().list, [letter]);
        let (was, to) = Letters::correct_at(&places, "a1", &[put(Field::Sender, "Exemple Energie", "Another")], false).unwrap();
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
        let mut empty = Letter { said: vec!["deadline".into(), "kind".into(), "subject".into()], by_agent: vec!["reference".into()], ..Letter::default() };
        empty.take_reading(&read);
        let expected = Reading { deadline: None, why: String::new(), kind: Kind::Other, subject: String::new(), reference: String::new(), ..read.clone() };
        assert_eq!(empty.reading, expected, "what was emptied stays empty");
        let mut fresh = Letter::default();
        fresh.take_reading(&read);
        assert_eq!(fresh.reading, read);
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
        letter.said = vec!["sender".into(), "reference".into()];
        assert!(marked(&letter).is_empty());
        letter.said.clear();
        letter.reading.sender = "CAF".into();
        assert_eq!(marked(&letter), [Field::Reference], "a body the lists know");
    }
}
