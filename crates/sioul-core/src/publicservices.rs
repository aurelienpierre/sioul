// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Public services' hours, looked up by themselves (docs/tasks.md, "Public
//! services' hours"; decided 15 December 2026): a public service named by a
//! task, an appointment or an organisation's card is spotted here, on the
//! device, from the words of the country's pack (`[offices]` of
//! `data/words/countries/FR.toml`, changed in Settings ▸ Words); its town
//! becomes a commune's code from the communes shipped with Sioul
//! (`communes`); the State's directory is then asked who serves that
//! commune for that type of service. **Only a type of service and a
//! commune's code leave the device**: never a word you wrote, a title or a
//! name. "La CAF" with no town is the one that serves your own commune (your
//! home's, on the You page).
//!
//! What spots, asks and writes are presets of the rules (`wiring::offices`,
//! docs/rules.md "Phase 15"): on until you turn them off, all four with one
//! switch (`[contacts] public_hours`). The requests themselves go out off the
//! window's thread, on the networks the device allows (`sioul_sync::hours`):
//! a rule that needs an answer leaves its question in this device's book
//! (`Book`, never shared) and waits; the answer is kept a week, a failure
//! asked again the next day at the earliest.
//!
//! What is written: one match alone writes its hours, with the source, the
//! source's own day and Sioul's check day, and the directory's reference of
//! the record; several write nothing (the card offers the choice quietly);
//! hours you typed are never replaced, a source that differs shows beside
//! them (`CardHours::other`).

use crate::communes::{self, Commune};
use crate::hourslookup::{self, Found};
use crate::opening::{self, CardHours, Hours};
use crate::words::OfficeWords;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The State's directory's dataset of which services serve each commune
/// ("compétence géographique des services locaux"): a commune's code and a
/// type of service give the records' references.
pub const SERVING_ENDPOINT: &str = "https://api-lannuaire.service-public.gouv.fr/api/explore/v2.1/catalog/datasets/api-lannuaire-administration-locale-competence-geographique/records";

/// The fields of a record Sioul asks for: never the officials' names
/// (`affectation_personne`), which it has no use for.
pub const RECORD_FIELDS: &str = "id,nom,adresse,telephone,site_internet,url_service_public,plage_ouverture,commentaire_plage_ouverture,date_modification_datetime";

/// How long an answer serves a first lookup, in days: a second task for the
/// same town hall within a week asks nothing.
pub const KEPT_DAYS: i64 = 7;

/// How far ahead something planned makes its office's hours worth a refresh, in days.
pub const SOON_DAYS: i64 = 7;

/// Hours found unchanged renew their check day at most this often, in days,
/// so that a card is not sent to its server again and again for nothing.
pub const CHECK_RENEWED_DAYS: i64 = 30;

// ---------------------------------------------------------------- spotting

/// A public service named in a text: its type (the directory's code,
/// "mairie"), and the words of its town when they follow it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spotted {
    pub kind: String,
    /// The word before the town ("de", "du", "à"), folded; "" when the town follows the office directly.
    pub before: String,
    /// The town's words, folded, at most `TOWN_WORDS`; none when no town follows.
    pub town: Vec<String>,
}

/// A town's name is read on this many words at most ("Saint-Martin-de-Ré").
pub const TOWN_WORDS: usize = 5;

/// One word of a text: folded, and whether it began with a capital.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    folded: String,
    capital: bool,
}

/// A text's words, folded (capitals and accents aside), every run of what is
/// no letter nor digit a break: "d'allocations" is two words, "Saint-Malo" two.
fn words_of(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut folded = String::new();
    let mut capital = false;
    for c in text.chars() {
        if c.is_alphanumeric() {
            if folded.is_empty() {
                capital = c.is_uppercase();
            }
            folded.push(crate::text::fold_char(c));
        } else if !folded.is_empty() {
            out.push(Word { folded: std::mem::take(&mut folded), capital });
        }
    }
    if !folded.is_empty() {
        out.push(Word { folded, capital });
    }
    out
}

/// A list's phrases as words, each folded as a text's are.
fn phrases(list: &[String]) -> Vec<Vec<String>> {
    list.iter().map(|p| words_of(p).into_iter().map(|w| w.folded).collect::<Vec<_>>()).filter(|p| !p.is_empty()).collect()
}

/// Whether `words` hold `phrase` at `at`.
fn at(words: &[Word], at: usize, phrase: &[String]) -> bool {
    at + phrase.len() <= words.len() && words[at..at + phrase.len()].iter().zip(phrase).all(|(w, p)| w.folded == *p)
}

/// The small words a look back passes over to the noun before an office
/// ("rue **de la** Mairie"): the words before a town, and the articles.
const ARTICLES: &[&str] = &["la", "le", "les", "l", "un", "une"];

/// The public service a text names first, the guards of the pack applied: a
/// street or a square ("rue de la Mairie"), a shop or a café ("Pharmacie de
/// la Mairie") named after one is none. Its town: the words after it,
/// after a word of `town_before` ("la mairie d’Exempleville"), or right after
/// it when they begin with a capital ("Pôle emploi Lyon"); "demain" after
/// "RDV CAF" is no town.
pub fn spot(words: &OfficeWords, text: &str) -> Option<Spotted> {
    let said = words_of(text);
    let kinds: Vec<(String, Vec<Vec<String>>)> = words.kinds.iter().map(|(kind, list)| (kind.clone(), phrases(list))).collect();
    let streets = phrases(&words.streets);
    let shops = phrases(&words.not_the_office);
    let before: Vec<String> = words.town_before.iter().map(|w| crate::words::folded(w)).collect();
    let small = |w: &str| ARTICLES.contains(&w) || before.iter().any(|b| b == w);
    for i in 0..said.len() {
        // The longest phrase at this word, of any type: "sous préfecture" before "préfecture".
        let mut best: Option<(&String, usize)> = None;
        for (kind, list) in &kinds {
            for phrase in list {
                if at(&said, i, phrase) && best.is_none_or(|(_, length)| phrase.len() > length) {
                    best = Some((kind, phrase.len()));
                }
            }
        }
        let Some((kind, length)) = best else { continue };
        // The noun before it, past the small words: a street, a shop, is no office.
        let mut j = i;
        while j > 0 && small(&said[j - 1].folded) && i - j < 3 {
            j -= 1;
        }
        let named_after = j > 0 && [&streets, &shops].iter().any(|list| list.iter().any(|p| j >= p.len() && at(&said, j - p.len(), p)));
        if named_after {
            continue;
        }
        let after = i + length;
        let mut spotted = Spotted { kind: kind.clone(), ..Spotted::default() };
        let mut k = after;
        if let Some(word) = said.get(k).filter(|w| before.iter().any(|b| *b == w.folded)) {
            spotted.before = word.folded.clone();
            k += 1;
        }
        if !spotted.before.is_empty() || said.get(k).is_some_and(|w| w.capital) {
            spotted.town = said.iter().skip(k).take(TOWN_WORDS).map(|w| w.folded.clone()).collect();
        }
        if spotted.town.is_empty() {
            spotted.before.clear();
        }
        return Some(spotted);
    }
    None
}

/// The first of `texts` that names a public service (a title, then a place;
/// a place, then a title).
pub fn spot_in(words: &OfficeWords, texts: &[&str]) -> Option<Spotted> {
    texts.iter().find_map(|t| spot(words, t))
}

impl Spotted {
    /// As a rule reads and remembers it, one line: "mairie|de|exempleville" (`of_memo` reads it back).
    pub fn memo(&self) -> String {
        format!("{}|{}|{}", self.kind, self.before, self.town.join(" "))
    }

    /// A memo read back; none for an empty one.
    pub fn of_memo(memo: &str) -> Option<Spotted> {
        let mut parts = memo.splitn(3, '|');
        let kind = parts.next()?.trim();
        if kind.is_empty() {
            return None;
        }
        let before = parts.next().unwrap_or("").trim().to_string();
        let town = parts.next().unwrap_or("").split_whitespace().map(String::from).collect();
        Some(Spotted { kind: kind.to_string(), before, town })
    }
}

/// Whether a task is read for a public service (decided 15 December 2026,
/// point 13): a call, an outing, or a task of no kind with a place; never
/// one done in writing or online, which never goes to a counter.
pub fn task_read(kind: &str, place: &str) -> bool {
    matches!(kind.trim(), "call" | "out") || (kind.trim().is_empty() && !place.trim().is_empty())
}

// ---------------------------------------------------------------- the commune

/// Where you live, as the You page says it: your home's postal code and town.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Home {
    pub postcode: String,
    pub town: String,
}

impl Home {
    /// Your home on the You page (`persons`), at `path`; none without one.
    pub fn at(path: &Path) -> Option<Home> {
        let me = crate::persons::Persons::load(path).me();
        let place = me.place("home").or_else(|| me.places_in_order().into_iter().next())?;
        let home = Home { postcode: place.postcode.trim().to_string(), town: place.city.trim().to_string() };
        (!home.postcode.is_empty() || !home.town.is_empty()).then_some(home)
    }

    /// Your commune, when the table knows exactly one for it.
    pub fn commune<'a>(&self, all: &'a [Commune]) -> Option<&'a Commune> {
        let found = if self.postcode.is_empty() { communes::named(all, &self.town, None, None) } else { communes::of_postcode(all, &self.postcode, Some(self.town.as_str())) };
        match found.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }
}

/// Which commune a spotted service is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    /// The town it named, or the place's postal code.
    Named(Commune),
    /// None named: the one that serves your own commune.
    Yours(Commune),
    /// A town named that several communes bear: nothing is asked.
    Several,
    /// Nothing to go by (no town, no place, no home): nothing is asked.
    Unknown,
}

/// The commune a service is asked for: the town it names (the longest of
/// its words that is a commune's name; "du Havre" is "Le Havre"), the place's
/// postal code choosing between communes of one name; else the place's
/// postal code and town; else yours.
pub fn located(spotted: &Spotted, places: &[&str], home: Option<&Home>, all: &[Commune]) -> Located {
    let postcode = places.iter().find_map(|p| communes::postcode_in(p));
    let department = home.and_then(|h| h.commune(all)).map(|c| c.department().to_string());
    let articles: &[&str] = match spotted.before.as_str() {
        "du" | "au" => &["le"],
        "des" | "aux" => &["les"],
        _ => &[],
    };
    for n in (1..=spotted.town.len()).rev() {
        let name = spotted.town[..n].join(" ");
        let names = std::iter::once(name.clone()).chain(articles.iter().map(|a| format!("{a} {name}")));
        for name in names {
            let found = communes::named(all, &name, postcode.as_ref().map(|(p, _)| p.as_str()), department.as_deref());
            match found.as_slice() {
                [] => continue,
                [one] => return Located::Named((*one).clone()),
                _ => return Located::Several,
            }
        }
    }
    if let Some((code, town)) = &postcode {
        let found = communes::of_postcode(all, code, Some(town).filter(|t| !t.trim().is_empty()).map(String::as_str));
        match found.as_slice() {
            [one] => return Located::Named((*one).clone()),
            [_, _, ..] => return Located::Several,
            [] => {}
        }
    }
    match home.and_then(|h| h.commune(all)) {
        Some(yours) => Located::Yours(yours.clone()),
        None => Located::Unknown,
    }
}

// ---------------------------------------------------------------- what is asked

/// One question to the State's directory: never anything but a type of
/// service and a commune's code, or the references of records it gave.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "kebab-case")]
pub enum Question {
    /// The services of this type that serve this commune, then their records.
    Serving { kind: String, commune: String },
    /// Records by their references: a refresh.
    Records { references: Vec<String> },
}

/// A directory's type of service as it may be sent: lower-case letters and underscores.
fn kind_reads(kind: &str) -> bool {
    !kind.is_empty() && kind.len() <= 40 && kind.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

/// A commune's code as it may be sent: five digits, or Corsica's "2A"/"2B" and three digits.
fn commune_reads(code: &str) -> bool {
    code.len() == 5 && code.chars().enumerate().all(|(i, c)| c.is_ascii_digit() || (i == 1 && matches!(c, 'A' | 'B')))
}

impl Question {
    /// A question for a type and a commune, none when either is not one.
    pub fn serving(kind: &str, commune: &str) -> Option<Question> {
        (kind_reads(kind) && commune_reads(commune)).then(|| Question::Serving { kind: kind.to_string(), commune: commune.to_string() })
    }

    /// A question for records by their references, none when none reads as one.
    pub fn records(references: &[String]) -> Option<Question> {
        let references: Vec<String> = references.iter().filter_map(|r| hourslookup::reference_of(r)).take(hourslookup::MOST).collect();
        (!references.is_empty()).then_some(Question::Records { references })
    }

    /// Its key in the book.
    pub fn key(&self) -> String {
        match self {
            Question::Serving { kind, commune } => format!("serving:{kind}:{commune}"),
            Question::Records { references } => format!("records:{}", references.join(",")),
        }
    }

    /// What it sends, as the status line says it: "mairie, 99999".
    pub fn sent(&self) -> String {
        match self {
            Question::Serving { kind, commune } => format!("{kind}, {commune}"),
            Question::Records { references } => references.join(", "),
        }
    }

    /// The first request of a `Serving` question: who serves the commune
    /// (`SERVING_ENDPOINT`). None for a `Records` question.
    pub fn serving_query(&self) -> Option<Vec<(&'static str, String)>> {
        match self {
            Question::Serving { kind, commune } if kind_reads(kind) && commune_reads(commune) => Some(vec![
                ("where", format!("code_insee_commune=\"{commune}\" AND code_type_service_local=\"{kind}\"")),
                ("select", "id_service_local".into()),
                ("limit", hourslookup::MOST.to_string()),
            ]),
            _ => None,
        }
    }
}

/// The request for records by their references (`hourslookup::DIRECTORY_ENDPOINT`).
pub fn records_query(references: &[String]) -> Option<Vec<(&'static str, String)>> {
    let references: Vec<String> = references.iter().filter_map(|r| hourslookup::reference_of(r)).take(hourslookup::MOST).collect();
    if references.is_empty() {
        return None;
    }
    let clause = references.iter().map(|r| format!("id=\"{r}\"")).collect::<Vec<_>>().join(" OR ");
    Some(vec![("where", clause), ("select", RECORD_FIELDS.into()), ("limit", hourslookup::MOST.to_string())])
}

/// The answer of the dataset of who serves a commune: the records' references
/// (`id_service_local`, a JSON array written as text), each once.
pub fn serving_answer(json: &str) -> Result<Vec<String>, String> {
    let answer: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let results = answer.get("results").and_then(serde_json::Value::as_array).ok_or("no results")?;
    let mut out: Vec<String> = Vec::new();
    for row in results {
        let ids = match row.get("id_service_local") {
            Some(serde_json::Value::String(text)) => serde_json::from_str::<Vec<String>>(text).unwrap_or_else(|_| vec![text.clone()]),
            Some(serde_json::Value::Array(items)) => items.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
            _ => Vec::new(),
        };
        for id in ids.iter().filter_map(|i| hourslookup::reference_of(i)) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- the book

/// The questions waiting on this device and the answers it was given (its
/// own file, `$XDG_STATE_HOME/sioul/hours/public.json`, never shared: a
/// cache, which each device builds again).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub format: u32,
    /// Asked by a rule, not answered yet.
    pub wanted: Vec<Question>,
    /// The answers by question's key.
    pub answers: BTreeMap<String, Answer>,
    /// The day each question last failed (no network, a refusal, a page that
    /// is no answer): asked again the next day at the earliest.
    pub failed: BTreeMap<String, String>,
    /// The first lookup was said, with where to turn it off (once on each device).
    pub told: bool,
}

/// One answer: the records found, and the day they came.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub day: String,
    pub found: Vec<Found>,
}

/// What a rule finds in the book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// An answer recent enough.
    Found(Vec<Found>),
    /// Asked, or to be asked: the rule waits.
    Waiting,
}

/// The book's format.
pub const FORMAT: u32 = 1;

impl Book {
    /// Its file on this device.
    pub fn path() -> PathBuf {
        crate::config::state_dir().join("hours").join("public.json")
    }

    /// As kept at `path`; empty when there is none or it does not read.
    pub fn load(path: &Path) -> Book {
        crate::files::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// Written whole beside and renamed.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&Book { format: FORMAT, ..self.clone() }).map_err(|e| e.to_string())?;
        let parent = path.parent().unwrap_or(path);
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        let temporary = path.with_file_name(format!(".public.{}.tmp", std::process::id()));
        crate::files::write_whole(path, &temporary, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The answer to `question` when it came within `days` before `today`
    /// (0: today); else waiting, the question added to those wanted unless it
    /// is there already.
    pub fn look(&mut self, question: &Question, today: jiff::civil::Date, days: i64) -> Lookup {
        let key = question.key();
        if let Some(answer) = self.answers.get(&key)
            && let Ok(day) = answer.day.parse::<jiff::civil::Date>()
            && i64::from((today - day).get_days()) <= days
            && day <= today
        {
            return Lookup::Found(answer.found.clone());
        }
        if !self.wanted.contains(question) {
            self.wanted.push(question.clone());
        }
        Lookup::Waiting
    }

    /// The questions to ask now: those wanted that did not fail today.
    pub fn due(&self, today: jiff::civil::Date) -> Vec<Question> {
        let today = today.to_string();
        self.wanted.iter().filter(|q| self.failed.get(&q.key()) != Some(&today)).cloned().collect()
    }

    /// An answer kept: no longer wanted, its failure forgotten; answers older
    /// than a month dropped.
    pub fn answered(&mut self, question: &Question, found: Vec<Found>, today: jiff::civil::Date) {
        let key = question.key();
        self.wanted.retain(|q| q != question);
        self.failed.remove(&key);
        self.answers.insert(key, Answer { day: today.to_string(), found });
        self.answers.retain(|_, a| a.day.parse::<jiff::civil::Date>().is_ok_and(|d| i64::from((today - d).get_days()) <= CHECK_RENEWED_DAYS));
    }

    /// A question that failed today: asked again tomorrow at the earliest.
    pub fn failed_today(&mut self, question: &Question, today: jiff::civil::Date) {
        self.failed.insert(question.key(), today.to_string());
    }
}

/// `Book::look` on the book at `path`, written when it changed; a preview
/// (`write` false) reads alone. The book is a cache that holds nothing of
/// yours but a type and a commune's code: when its lock cannot be taken, it
/// is read and written all the same (`filelock::with_lock_or_unlocked`).
pub fn look(path: &Path, question: &Question, today: jiff::civil::Date, days: i64, write: bool) -> Lookup {
    crate::filelock::with_lock_or_unlocked(path, || {
        let mut book = Book::load(path);
        let before = book.wanted.len();
        let found = book.look(question, today, days);
        if write && book.wanted.len() != before {
            let _ = book.save(path);
        }
        found
    })
}

// ---------------------------------------------------------------- what is written

/// What a single record found does to a card's hours on `today`: the
/// directory's hours with their source, their day there, Sioul's check day
/// and the record's reference. Hours you typed (or that another source
/// gave) are never replaced: the directory's, when they differ, go beside
/// them (`other`), and leave when they agree. Hours from the directory are
/// written again only when they or their day there changed; unchanged, their
/// check day is renewed at most every `CHECK_RENEWED_DAYS`. None when nothing
/// changes, or the record gives no hours Sioul counts.
pub fn written(card: &CardHours, found: &Found, today: jiff::civil::Date) -> Option<CardHours> {
    if found.hours.trim().is_empty() {
        return None;
    }
    let theirs = Hours {
        value: found.hours.trim().to_string(),
        source: opening::DIRECTORY.into(),
        checked: today.to_string(),
        holidays_open: found.holidays_open,
        updated: found.updated.clone(),
        reference: found.reference.clone(),
        page: found.page.clone(),
    };
    let same_hours = |h: &Hours| h.read().windows == theirs.read().windows && h.holidays_off() == theirs.holidays_off();
    let mut out = card.clone();
    match card.open.as_ref() {
        Some(open) if !open.from_directory() => {
            // Yours: never replaced; the directory's beside them while they differ.
            out.other = if same_hours(open) { None } else { Some(theirs) };
        }
        Some(open) if same_hours(open) && open.updated == theirs.updated => {
            let recent = open.checked_on().is_some_and(|d| i64::from((today - d).get_days()) < CHECK_RENEWED_DAYS);
            if recent && open.reference == theirs.reference && open.page == theirs.page {
                return None;
            }
            out.open = Some(Hours { checked: today.to_string(), reference: theirs.reference.clone(), page: theirs.page.clone(), ..open.clone() });
        }
        _ => {
            out.open = Some(theirs);
            let note = found.note.trim();
            if !note.is_empty() && !out.note.contains(note) {
                out.note = if out.note.trim().is_empty() { note.to_string() } else { format!("{}; {note}", out.note.trim()) };
            }
        }
    }
    (out != *card).then_some(out)
}

/// A new card for an office found in the directory: its name (as its
/// organisation, the mark of an organisation's card in vCard 3.0), its
/// address, its number, its site, and its hours with their source and days.
pub fn office_card(found: &Found, uid: &str, today: jiff::civil::Date) -> String {
    let edit = crate::contacts::ContactEdit {
        name: found.name.clone(),
        org: found.name.clone(),
        phones: if found.phone.trim().is_empty() { Vec::new() } else { vec![crate::contacts::Labeled { label: "work".into(), value: found.phone.trim().to_string() }] },
        addresses: if found.address.trim().is_empty() { Vec::new() } else { vec![crate::contacts::Labeled { label: "work".into(), value: found.address.trim().to_string() }] },
        urls: if found.site.trim().is_empty() { Vec::new() } else { vec![found.site.trim().to_string()] },
        ..crate::contacts::ContactEdit::default()
    };
    let card = crate::contacts::new_card_with_uid(&edit, uid);
    let card = crate::contacts::as_office(&card).unwrap_or(card);
    match written(&CardHours::default(), found, today) {
        Some(hours) => crate::contacts::with_hours(&card, &hours).unwrap_or(card),
        None => card,
    }
}

/// The card among `contacts` that is this office's already: the one whose
/// hours name its record, else an organisation's card of its name.
pub fn card_of<'a>(contacts: &'a [crate::contacts::Contact], found: &Found) -> Option<&'a crate::contacts::Contact> {
    let named = |h: &Option<Hours>| h.as_ref().is_some_and(|h| !found.reference.is_empty() && h.reference == found.reference);
    contacts.iter().find(|c| named(&c.hours.open) || named(&c.hours.other)).or_else(|| {
        let name = communes::key(&found.name);
        contacts.iter().find(|c| c.card == "org" && !name.is_empty() && (communes::key(&c.org) == name || communes::key(&c.name) == name))
    })
}

/// The question a card asks, by its office's spotting or its hours' reference.
pub fn question_for(spotted: Option<&Spotted>, reference: &str, places: &[&str], home: Option<&Home>, all: &[Commune]) -> Option<Question> {
    if let Some(question) = Question::records(&[reference.to_string()]) {
        return Some(question);
    }
    let spotted = spotted?;
    match located(spotted, places, home, all) {
        Located::Named(c) | Located::Yours(c) => Question::serving(&spotted.kind, &c.code),
        Located::Several | Located::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> OfficeWords {
        crate::words::Words::builtin().offices.clone()
    }

    fn spotted(text: &str) -> Option<(String, String)> {
        spot(&words(), text).map(|s| (s.kind, s.town.join(" ")))
    }

    /// The pack's words, read from France's pack: a public service named,
    /// its town after it; a street, a shop, a café named after one, none.
    #[test]
    fn a_public_service_is_spotted_by_its_words() {
        assert_eq!(spotted("Aller chercher un formulaire à la mairie d’Exempleville"), Some(("mairie".into(), "exempleville".into())));
        assert_eq!(spotted("RDV CAF"), Some(("caf".into(), String::new())), "no town: yours");
        assert_eq!(spotted("RDV CAF demain"), Some(("caf".into(), String::new())), "“demain” is no town");
        assert_eq!(spotted("Pôle emploi Lyon"), Some(("france_travail".into(), "lyon".into())));
        assert_eq!(spotted("Appeler la Caisse d’allocations familiales d’Exempleville"), Some(("caf".into(), "exempleville".into())));
        assert_eq!(spotted("Sous-préfecture de Exempleville"), Some(("sous_pref".into(), "exempleville".into())), "the longest phrase");
        assert_eq!(spotted("Hôtel de Ville du Havre"), Some(("mairie".into(), "havre".into())));
        assert_eq!(spotted("12 rue de la Mairie, 99999 Exempleville"), None, "a street");
        assert_eq!(spotted("Place de la Mairie"), None, "a square");
        assert_eq!(spotted("Café de la Mairie"), None, "a café");
        assert_eq!(spotted("Pharmacie de la Mairie"), None, "a shop");
        assert_eq!(spotted("Hôtel de la Préfecture"), None);
        assert_eq!(spotted("Un café avec Camille"), None, "“caf” is no word of “café”");
        assert_eq!(spot(&words(), "mairie de exempleville").unwrap().before, "de");
    }

    /// Your own words, under `[words]`, take the pack's place (decided 15 December 2026, point 12).
    #[test]
    fn your_words_change_what_is_spotted() {
        let dir = std::env::temp_dir().join(format!("sioul-offices-words-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[words]\ncountries = [\"FR\"]\n\n[words.offices.kinds]\nadd = { mairie = [\"maison commune\"] }\nremove = [\"caf\"]\n").unwrap();
        let config = crate::config::Config::load(&path).unwrap();
        let words = crate::words::Words::of(&config).offices.clone();
        assert_eq!(spot(&words, "Maison commune d’Exempleville").map(|s| s.kind), Some("mairie".into()));
        assert_eq!(spot(&words, "RDV CAF"), None, "taken away");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_task_done_online_is_never_read() {
        assert!(task_read("call", "") && task_read("out", "") && task_read("", "12 rue de l'Exemple"));
        assert!(!task_read("online", "") && !task_read("write", "Mairie d’Exempleville") && !task_read("", ""));
    }

    fn table() -> Vec<Commune> {
        communes::read("01001\tExempleville\t99999\n02001\tExempleville\t99990\n03001\tAutreville\t99980\n76351\tLe Havre\t76600\n")
    }

    #[test]
    fn the_commune_is_found_on_the_device() {
        let all = table();
        let home = Home { postcode: "99980".into(), town: "Autreville".into() };
        let of = |text: &str, place: &str| located(&spot(&words(), text).unwrap(), &[place], Some(&home), &all);
        assert_eq!(of("Mairie d'Autreville", ""), Located::Named(all[2].clone()));
        assert_eq!(of("Mairie d'Exempleville", ""), Located::Several, "two of one name, no postal code");
        assert_eq!(of("Mairie d'Exempleville", "Place de l'Exemple\n99990 Exempleville"), Located::Named(all[1].clone()));
        assert_eq!(of("RDV CAF", ""), Located::Yours(all[2].clone()), "no town: yours");
        assert_eq!(of("Hôtel de Ville du Havre", ""), Located::Named(all[3].clone()), "“du Havre” is Le Havre");
        assert_eq!(located(&spot(&words(), "RDV CAF").unwrap(), &[], None, &all), Located::Unknown, "no home: nothing asked");
        assert_eq!(of("Mairie", "1 place de l'Exemple, 99990 Exempleville"), Located::Named(all[1].clone()), "the place's postal code");
    }

    /// What leaves the device: a type and a commune's code, nothing of the
    /// text; never the officials' names.
    #[test]
    fn only_a_type_and_a_commune_code_are_sent() {
        let all = table();
        let title = "Aller chercher un formulaire à la mairie d'Autreville";
        let question = question_for(spot(&words(), title).as_ref(), "", &[], None, &all).unwrap();
        assert_eq!(question, Question::Serving { kind: "mairie".into(), commune: "03001".into() });
        let sent = format!("{:?}{:?}", question.serving_query().unwrap(), records_query(&["f4a6cd55-a127-4501-8f71-48f90b2aaf8f".into()]).unwrap());
        for word in ["formulaire", "Aller", "autreville", "Autreville", "chercher"] {
            assert!(!sent.contains(word), "{word} in {sent}");
        }
        assert!(sent.contains("03001") && sent.contains("mairie"), "{sent}");
        assert!(!sent.contains("affectation_personne"), "never the officials' names");
        // Nothing else can ride along: a type or a code that is not one is never asked.
        assert_eq!(Question::serving("mairie\" OR 1", "03001"), None);
        assert_eq!(Question::serving("mairie", "Exempleville"), None);
        assert_eq!(Question::records(&["x\" OR id=\"y".into()]), None);
        assert!(Question::serving("mairie", "2A004").is_some());
    }

    #[test]
    fn the_serving_answer_read() {
        let json = r#"{"total_count": 1, "results": [{"code_insee_commune": "99999", "id_service_local": "[\"aaaa-1\", \"bbbb-2\"]", "code_type_service_local": "caf"}]}"#;
        assert_eq!(serving_answer(json).unwrap(), vec!["aaaa-1".to_string(), "bbbb-2".to_string()]);
        assert!(serving_answer("<html>").is_err());
    }

    #[test]
    fn the_book_waits_then_answers() {
        let today: jiff::civil::Date = "2026-12-15".parse().unwrap();
        let question = Question::serving("mairie", "99999").unwrap();
        let mut book = Book::default();
        assert_eq!(book.look(&question, today, KEPT_DAYS), Lookup::Waiting);
        assert_eq!(book.look(&question, today, KEPT_DAYS), Lookup::Waiting);
        assert_eq!(book.wanted.len(), 1, "wanted once");
        book.failed_today(&question, today);
        assert!(book.due(today).is_empty(), "a failure waits for the next day");
        assert_eq!(book.due("2026-12-16".parse().unwrap()), vec![question.clone()]);
        book.answered(&question, vec![Found { name: "Mairie - Exempleville".into(), ..Found::default() }], today);
        assert!(book.wanted.is_empty() && book.failed.is_empty());
        assert!(matches!(book.look(&question, "2026-12-20".parse().unwrap(), KEPT_DAYS), Lookup::Found(f) if f.len() == 1));
        assert_eq!(book.look(&question, "2026-12-20".parse().unwrap(), 0), Lookup::Waiting, "a refresh wants today's");
    }

    fn found(hours: &str, updated: &str) -> Found {
        Found { source: opening::DIRECTORY.into(), name: "Mairie - Exempleville".into(), hours: hours.into(), updated: updated.into(), reference: "rec-1".into(), page: "https://lannuaire.service-public.gouv.fr/x/rec-1".into(), ..Found::default() }
    }

    /// Hours you typed are never replaced; the directory's go beside them
    /// while they differ. The directory's own are written again only on a
    /// change, the check day renewed at most monthly.
    #[test]
    fn what_a_single_match_writes() {
        let today: jiff::civil::Date = "2026-12-15".parse().unwrap();
        let record = found("Mo 09:00-12:00,13:30-17:30; Tu 13:30-17:30; PH off", "2025-08-05");
        let empty = written(&CardHours::default(), &record, today).unwrap();
        let open = empty.open.clone().unwrap();
        assert_eq!((open.source.as_str(), open.checked.as_str(), open.updated.as_str(), open.reference.as_str()), (opening::DIRECTORY, "2026-12-15", "2025-08-05", "rec-1"));
        let typed = CardHours { open: Some(Hours { value: "Mo-Fr 09:00-12:00; PH off".into(), source: opening::TYPED.into(), ..Hours::default() }), ..CardHours::default() };
        let beside = written(&typed, &record, today).unwrap();
        assert_eq!(beside.open, typed.open, "yours stay");
        assert_eq!(beside.other.as_ref().unwrap().value, record.hours);
        let agreeing = CardHours { open: Some(Hours { value: record.hours.clone(), source: opening::TYPED.into(), ..Hours::default() }), ..CardHours::default() };
        assert_eq!(written(&agreeing, &record, today), None, "agreeing: nothing beside");
        assert_eq!(written(&empty, &record, "2026-12-20".parse().unwrap()), None, "unchanged within the month: nothing written");
        assert_eq!(written(&empty, &record, "2027-01-20".parse().unwrap()).unwrap().open.unwrap().checked, "2027-01-20", "a month on: the check renewed");
        let changed = written(&empty, &found("Mo 09:00-12:00; PH off", "2026-12-10"), "2026-12-16".parse().unwrap()).unwrap();
        assert_eq!(changed.open.unwrap().updated, "2026-12-10");
        assert_eq!(written(&CardHours::default(), &found("", "2025-08-05"), today), None, "no hours, nothing");
    }

    #[test]
    fn an_office_card_is_made_with_its_hours() {
        let today: jiff::civil::Date = "2026-12-15".parse().unwrap();
        let record = Found { phone: "01 23 45 67 89".into(), address: "Place de l'Exemple\n99999 Exempleville".into(), site: "https://exempleville.example".into(), ..found("Mo-Fr 09:00-17:00; PH off", "2025-08-05") };
        let card = office_card(&record, "office-1", today);
        let lines = crate::lines::unfold(&card);
        assert!(lines.iter().any(|l| l == "UID:office-1"), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("ORG:Mairie - Exempleville")), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("X-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=service-public.gouv.fr;X-SIOUL-CHECKED=2026-12-15;X-SIOUL-UPDATED=2025-08-05;X-SIOUL-REF=rec-1;X-SIOUL-PAGE=\"https://lannuaire.service-public.gouv.fr/x/rec-1\":")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("https://exempleville.example")), "{lines:?}");
        let contact = crate::contacts::Contact { uid: "x".into(), card: "org", org: "Mairie - Exempleville".into(), ..crate::contacts::Contact::default() };
        assert!(card_of(std::slice::from_ref(&contact), &record).is_some(), "an organisation's card of its name");
    }
}
