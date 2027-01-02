// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Quick capture: one line typed, a task made. What the line says besides
//! the title is shown as chips before the task is made, so nothing is misread
//! silently (docs/tasks.md).
//!
//! At the end of the line, in the languages in use (`words::CaptureWords`;
//! English and French built in), in any order:
//! - **the day to start**: "today", "tomorrow", "friday", "next week",
//!   "in 3 days", "30/10", "30 oct", "2026-10-30" ("aujourd'hui", "demain",
//!   "vendredi", "semaine prochaine", "dans 3 jours", "30 octobre");
//! - **how long**: "~15m", "~1h", "~1h30";
//! - **the date asked**, in braces: "{30/10}", "{vendredi}";
//! - **a project or a tag**: "#housing";
//! - **how it comes back** (TODO 15y): "every 14 days", "every 2 weeks",
//!   "every month" ("tous les 14 jours", "toutes les 2 semaines", "tous les
//!   mois"), a delay since the last time done; "every tuesday", "the 5th of
//!   the month" ("chaque mardi", "le 5 du mois"), fixed dates, its first turn
//!   on the next such day.
//!
//! Anywhere in the line, "@tomorrow" or "@30/10" gives the day to start, and
//! "@call", "@write", "@online", "@out", "@read", "@think", "@make" (or in
//! French: "@appel", "@écrire", "@enligne", "@dehors", "@lire",
//! "@réfléchir", "@faire") the task's kind, as does "@" and the name of a
//! kind you added ("@errand"). Without one, a first word that says it
//! plainly gives it: "Call the bank" is a call, "Remplir le formulaire" a
//! form online. A kind you took away is never given. Words are compared
//! folded: capitals and accents aside ("fevrier", "Écrire").
//!
//! A word after "@" that is neither a day nor a kind names a place (places
//! design §2.3), read in this order: a label of the person's own places
//! ("@Atelier"), a place word of the packs (`@maison`, `@domicile`,
//! `@travail`: `capture.place_words`), then one person or card with an
//! address whose name it starts ("@Boul"). One card with one address is
//! chosen; several (two cards, or a card with two addresses) are listed and
//! none is chosen: the word stays in the title (`Captured::choices`).

use crate::tasks::{Rhythm, TaskEdit};
use crate::words::{CaptureWords, TaskKinds, folded};
use jiff::Span;
use jiff::civil::{Date, Weekday};
use serde::Serialize;

/// Something the line said besides the title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chip {
    /// "start", "due", "estimate", "project", "tag", "kind".
    pub kind: String,
    /// As typed.
    pub text: String,
    /// As understood: "2026-10-30", "15", "housing".
    pub value: String,
}

/// A captured line: the task it makes, and the chips to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Captured {
    pub edit: TaskEdit,
    pub chips: Vec<Chip>,
    /// The places an "@" word could name when it named several: listed,
    /// none chosen (places design §2.3); empty otherwise.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<PlaceChoice>,
}

/// What "@" may name among places: the person's own and the cards'.
#[derive(Debug, Clone, Default)]
pub struct PlaceBook {
    /// The person's places: their token ("home", "work", `me/<id>`), their
    /// label as written ("home", "Atelier"), their address on one line.
    pub mine: Vec<(String, String, String)>,
    /// People and cards with an address: the card (`sioul:contact/<UID>`),
    /// its name, and each address with its label, on one line.
    pub cards: Vec<(String, String, Vec<(String, String)>)>,
}

impl PlaceBook {
    /// The book of places from the person's own (`me`, « Vos coordonnées »:
    /// the first labelled home and work by their label, every other by its
    /// id) and the cards with an address (each address on one line, with its
    /// label). Read from what is loaded already, never from the disk.
    pub fn of(mine: &[(String, String, String)], contacts: &[crate::contacts::Contact]) -> PlaceBook {
        let one_line = |text: &str| text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
        let cards = contacts
            .iter()
            .filter(|c| !c.uid.trim().is_empty() && !c.addresses.is_empty())
            .map(|c| (crate::links::contact_uri(c.uid.trim()), c.name.clone(), c.addresses.iter().map(|a| (a.label.clone(), one_line(&a.value))).filter(|(_, v)| !v.is_empty()).collect::<Vec<_>>()))
            .filter(|(_, _, addresses)| !addresses.is_empty())
            .collect();
        PlaceBook { mine: mine.to_vec(), cards }
    }
}

/// The person's places as the book holds them (`PlaceBook::mine`): the
/// first place labelled home and the first labelled work by their label (the
/// home or work of whoever does a task), every other by its id (`me/<id>`);
/// each with its label as written and its address on one line.
pub fn places_of(me: &crate::persons::Person) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = Vec::new();
    for (id, place) in me.places_by_id() {
        let key = crate::persons::label_key(&place.label);
        let token = if crate::location::LABELS.contains(&key.as_str()) && !out.iter().any(|(t, _, _)| *t == key) { key } else { crate::location::mine_by_id(id) };
        let label = if place.label.trim().is_empty() { token.clone() } else { place.label.trim().to_string() };
        out.push((token, label, place.one_line()));
    }
    out
}

/// Each of the person's places that `places_of` names by a label ("home",
/// "work") with the token of its id (`me/<id>`): what an event writes, its
/// place being one address, the writer's (places §2.2).
pub fn label_ids(me: &crate::persons::Person) -> Vec<(String, String)> {
    places_of(me)
        .into_iter()
        .zip(me.places_by_id())
        .filter(|((token, _, _), _)| crate::location::LABELS.contains(&token.as_str()))
        .map(|((token, _, _), (id, _))| (token, crate::location::mine_by_id(id)))
        .collect()
}

/// A choice made for an event (review 20, R20-5): its labels written by
/// their place's id (`label_ids`), which an event's pointer holds; a label
/// with no place of its own stays, and the event keeps its words alone.
pub fn for_event(mut choice: PlaceChoice, ids: &[(String, String)]) -> PlaceChoice {
    for token in &mut choice.place.mine {
        if let Some((_, id)) = ids.iter().find(|(label, _)| label == token) {
            *token = id.clone();
        }
    }
    choice
}

/// One place an "@" word may name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaceChoice {
    /// The word as typed ("@Camille").
    pub typed: String,
    /// What is shown: "Camille Renard · domicile", "Atelier".
    pub name: String,
    /// Its address on one line: what `LOCATION`'s words then say.
    pub address: String,
    pub place: crate::location::Place,
}

/// Whether a folded word or phrase is one of a list's, folded, its spaces made one.
fn said(list: &[String], phrase: &str) -> bool {
    list.iter().any(|p| {
        let p = folded(p);
        !p.is_empty() && p.split_whitespace().collect::<Vec<_>>().join(" ") == phrase
    })
}

fn weekday(w: &CaptureWords, word: &str) -> Option<Weekday> {
    let d = &w.weekdays;
    [
        (&d.monday, Weekday::Monday),
        (&d.tuesday, Weekday::Tuesday),
        (&d.wednesday, Weekday::Wednesday),
        (&d.thursday, Weekday::Thursday),
        (&d.friday, Weekday::Friday),
        (&d.saturday, Weekday::Saturday),
        (&d.sunday, Weekday::Sunday),
    ]
    .into_iter()
    .find(|(list, _)| said(list, word))
    .map(|(_, day)| day)
}

/// A month by one of its names (`CaptureWords::months`, by number), a dot after it or not.
fn month(w: &CaptureWords, word: &str) -> Option<i8> {
    let word = word.trim_end_matches('.');
    w.months.iter().find(|(_, names)| said(names, word)).and_then(|(number, _)| number.trim().parse().ok()).filter(|m| (1..=12).contains(m))
}

/// None past what a calendar holds ("in 99999999 days"), where `Span::days` would panic.
fn add_days(date: Date, days: i64) -> Option<Date> {
    date.checked_add(Span::new().try_days(days).ok()?).ok()
}

/// A day and month without a year: the next one from today.
fn next_date(today: Date, month: i8, day: i8, year: Option<i16>) -> Option<Date> {
    let year = year.map(|y| if y < 100 { 2000 + y } else { y });
    let date = Date::new(year.unwrap_or(today.year()), month, day).ok()?;
    if year.is_none() && date < today { Date::new(today.year() + 1, month, day).ok() } else { Some(date) }
}

/// A day, as typed: one to three words, in the languages in use (`words::current`).
pub fn parse_day(text: &str, today: Date) -> Option<Date> {
    parse_day_with(&crate::words::current().capture, text, today)
}

/// A day, as typed, read with these words.
pub fn parse_day_with(w: &CaptureWords, text: &str, today: Date) -> Option<Date> {
    let lower = folded(text);
    let words: Vec<&str> = lower.split_whitespace().collect();
    let phrase = words.join(" ");
    if said(&w.today, &phrase) {
        return Some(today);
    }
    if said(&w.tomorrow, &phrase) {
        return add_days(today, 1);
    }
    if said(&w.next_week, &phrase) {
        let to_monday = 7 - i64::from(today.weekday().to_monday_zero_offset());
        return add_days(today, to_monday);
    }
    if let [first, n, unit] = words.as_slice()
        && said(&w.in_, first)
    {
        let n: i64 = n.parse().ok()?;
        let days = if said(&w.unit_days, unit) {
            n
        } else if said(&w.unit_weeks, unit) {
            n.checked_mul(7)?
        } else {
            return None;
        };
        return add_days(today, days);
    }
    match words.as_slice() {
        [word] => {
            if let Some(day) = weekday(w, word) {
                // The next one: a Friday said on a Friday is a week away.
                let ahead = (i64::from(day.to_monday_zero_offset()) - i64::from(today.weekday().to_monday_zero_offset()) + 7) % 7;
                return add_days(today, if ahead == 0 { 7 } else { ahead });
            }
            if let Ok(date) = word.parse::<Date>() {
                return Some(date);
            }
            let parts: Vec<&str> = word.split(['/', '.']).collect();
            // A day and a month with dots needs a third part, its year or a closing dot
            // ("12.01.", "12.01.2027"): "2.3" is a chapter or a version, never a date (review 2).
            let dotted = word.contains('.') && !word.contains('/');
            if let [d, m, rest @ ..] = parts.as_slice()
                && rest.len() <= 1
                && (!dotted || rest.len() == 1)
            {
                let year = rest.first().and_then(|y| y.parse::<i16>().ok());
                return next_date(today, m.parse().ok()?, d.parse().ok()?, year);
            }
        }
        [a, b] | [a, b, _] => {
            let year = words.get(2).and_then(|y| y.parse::<i16>().ok());
            if words.len() == 3 && year.is_none() {
                return None;
            }
            // "1er", "2nd": the day's ordinal suffixes off (`CaptureWords::ordinals`).
            let number = |word: &str| {
                let mut word = word;
                for suffix in w.ordinals.iter().map(|o| folded(o)).filter(|o| !o.is_empty()) {
                    word = word.trim_end_matches(suffix.as_str());
                }
                word.parse::<i8>().ok()
            };
            if let (Some(day), Some(m)) = (number(a), month(w, b)) {
                return next_date(today, m, day, year);
            }
            if let (Some(m), Some(day)) = (month(w, a), number(b)) {
                return next_date(today, m, day, year);
            }
        }
        _ => {}
    }
    None
}

/// How a line says a task comes back (TODO 15y): its unit ("daily",
/// "weekly", "monthly", "yearly"), every how many, its rhythm, and the day
/// of its first turn for fixed dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comes {
    pub repeat: &'static str,
    pub every: u32,
    pub rhythm: Rhythm,
    pub first: Option<Date>,
}

impl Comes {
    /// As its chip's value: "weekly 2 since-done", "monthly 1 fixed 2026-11-05".
    fn value(&self) -> String {
        let first = self.first.map(|d| format!(" {d}")).unwrap_or_default();
        format!("{} {} {}{first}", self.repeat, self.every, self.rhythm.word())
    }
}

/// How it comes back, as typed (`Comes`): "every" and a number and a unit
/// ("every" alone, one), "every" and a day's name, or a day of the month;
/// none for anything else.
pub fn parse_repeat_with(w: &CaptureWords, text: &str, today: Date) -> Option<Comes> {
    let phrase = folded(text).split_whitespace().collect::<Vec<_>>().join(" ");
    // "le 5 du mois", "the 5th of each month": monthly, on fixed dates.
    for before in w.day_of.iter().map(|b| folded(b)).filter(|b| !b.is_empty()) {
        for after in w.of_the_month.iter().map(|a| folded(a)).filter(|a| !a.is_empty()) {
            let Some(middle) = phrase.strip_prefix(&format!("{before} ")).and_then(|m| m.strip_suffix(&format!(" {after}"))) else { continue };
            let mut number = middle.trim();
            for suffix in w.ordinals.iter().map(|o| folded(o)).filter(|o| !o.is_empty()) {
                number = number.trim_end_matches(suffix.as_str());
            }
            let day: i8 = number.parse().ok().filter(|d| (1..=31).contains(d))?;
            // The next such day: this month's when it is still to come, else the next month that has it.
            let first = (0..13).filter_map(|k| today.first_of_month().checked_add(Span::new().months(k)).ok()).filter_map(|m| Date::new(m.year(), m.month(), day).ok()).find(|d| *d >= today)?;
            return Some(Comes { repeat: "monthly", every: 1, rhythm: Rhythm::Fixed, first: Some(first) });
        }
    }
    for every in w.every.iter().map(|e| folded(e)).filter(|e| !e.is_empty()) {
        let Some(rest) = phrase.strip_prefix(&format!("{every} ")) else { continue };
        let words: Vec<&str> = rest.split_whitespace().collect();
        let unit = |word: &str| -> Option<&'static str> {
            if said(&w.unit_days, word) {
                Some("daily")
            } else if said(&w.unit_weeks, word) {
                Some("weekly")
            } else if said(&w.unit_months, word) {
                Some("monthly")
            } else if said(&w.unit_years, word) {
                Some("yearly")
            } else {
                None
            }
        };
        match words.as_slice() {
            // "chaque mardi", "tous les mardis", "every tuesday": fixed dates, from the next one.
            [word] if weekday(w, word).or_else(|| weekday(w, word.trim_end_matches('s'))).is_some() => {
                let day = weekday(w, word).or_else(|| weekday(w, word.trim_end_matches('s')))?;
                let ahead = (i64::from(day.to_monday_zero_offset()) - i64::from(today.weekday().to_monday_zero_offset()) + 7) % 7;
                return Some(Comes { repeat: "weekly", every: 1, rhythm: Rhythm::Fixed, first: add_days(today, ahead) });
            }
            // "tous les jours", "every week": one, since the last time.
            [word] => return unit(word).map(|repeat| Comes { repeat, every: 1, rhythm: Rhythm::SinceDone, first: None }),
            // "tous les 14 jours", "every 2 weeks": a delay since the last time.
            [n, word] => {
                let every: u32 = n.parse().ok().filter(|n| (1..=999).contains(n))?;
                return unit(word).map(|repeat| Comes { repeat, every, rhythm: Rhythm::SinceDone, first: None });
            }
            _ => {}
        }
    }
    None
}

/// "~15m", "~1h", "~1h30", "~90" → minutes.
pub fn parse_minutes(text: &str) -> Option<u32> {
    let text = text.trim().trim_start_matches('~').to_lowercase();
    let text = text.trim_end_matches("min").trim_end_matches('m');
    if let Some((hours, minutes)) = text.split_once('h') {
        let hours: u32 = hours.parse().ok()?;
        let minutes: u32 = if minutes.is_empty() { 0 } else { minutes.parse().ok()? };
        return hours.checked_mul(60)?.checked_add(minutes).filter(|&m| m > 0);
    }
    text.parse().ok().filter(|&m: &u32| m > 0)
}

/// Reads one typed line. `projects` are the project ids a "#word" may name; any
/// other "#word" is a tag (CATEGORIES). `kinds` are your kinds, id and name;
/// empty, Sioul's. The words are those in use (`words::current`).
pub fn capture(line: &str, today: Date, projects: &[String], kinds: &[(String, String)]) -> Captured {
    capture_with(&crate::words::current().capture, line, today, projects, kinds)
}

/// `capture`, read with these words.
pub fn capture_with(w: &CaptureWords, line: &str, today: Date, projects: &[String], kinds: &[(String, String)]) -> Captured {
    capture_places(w, line, today, projects, kinds, &PlaceBook::default())
}

/// The places an "@" word names (`PlaceBook`), in the reading order: a
/// label of the person's own, a place word of the packs, then each person
/// or card whose name it starts, one choice per address. Empty for none.
pub fn places_named(w: &CaptureWords, word: &str, book: &PlaceBook) -> Vec<PlaceChoice> {
    let typed = format!("@{word}");
    // Folded, spaces and hyphens aside: « @chez-moi » is « chezmoi » (review 19, R19-8.7).
    let fold = |s: &str| crate::text::fold(s).into_iter().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>();
    let wanted = fold(word);
    if wanted.is_empty() {
        return Vec::new();
    }
    let mine = |token: &str, label: &str, address: &str| PlaceChoice { typed: typed.clone(), name: label.to_string(), address: address.to_string(), place: crate::location::Place { mine: vec![token.to_string()], ..crate::location::Place::default() } };
    // A label of the person's own places ("Atelier"): its id; "home" and "work" by their label.
    if let Some((token, label, address)) = book.mine.iter().find(|(_, label, _)| fold(label) == wanted) {
        return vec![mine(token, label, address)];
    }
    for (token, list) in [("home", &w.place_words.home), ("work", &w.place_words.work), (crate::location::COMPUTER, &w.place_words.computer)] {
        if list.iter().any(|p| fold(p) == wanted) {
            let found = book.mine.iter().find(|(t, _, _)| t == token);
            return vec![mine(token, found.map_or(token, |(_, label, _)| label.as_str()), found.map_or("", |(_, _, address)| address.as_str()))];
        }
    }
    let mut out = Vec::new();
    // A card named exactly so wins over those whose names it only starts (review 19, R19-8.7).
    let exact = book.cards.iter().any(|(_, name, _)| fold(name) == wanted);
    for (card, name, addresses) in &book.cards {
        if !fold(name).starts_with(&wanted) || (exact && fold(name) != wanted) {
            continue;
        }
        for (label, address) in addresses {
            let shown = if label.trim().is_empty() || addresses.len() == 1 { name.clone() } else { format!("{name} · {}", label.trim()) };
            out.push(PlaceChoice { typed: typed.clone(), name: shown, address: address.clone(), place: crate::location::Place { contact: card.clone(), address: label.trim().to_string(), mine: Vec::new() } });
        }
    }
    out
}

/// `capture_with`, with the places "@" may name (`places_named`): one place
/// found sets the task's place and its words, said as a chip; several are
/// listed (`Captured::choices`), none chosen, the word left in the title.
pub fn capture_places(w: &CaptureWords, line: &str, today: Date, projects: &[String], kinds: &[(String, String)], book: &PlaceBook) -> Captured {
    let mut edit = TaskEdit::default();
    let mut choices: Vec<PlaceChoice> = Vec::new();
    let mut chips: Vec<Chip> = Vec::new();
    let mut words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    let chip = |kind: &str, text: &str, value: String| Chip { kind: kind.into(), text: text.into(), value };

    // "@day" anywhere.
    words.retain(|word| {
        let Some(day) = word.strip_prefix('@').and_then(|d| parse_day_with(w, d, today)) else { return true };
        if edit.start.is_empty() {
            edit.start = day.to_string();
            chips.push(chip("start", word, day.to_string()));
            return false;
        }
        true
    });

    // "@kind" anywhere.
    words.retain(|word| {
        let Some(kind) = word.strip_prefix('@').and_then(|k| named_kind(&w.kind_words, k, kinds)) else { return true };
        if edit.kind.is_empty() {
            edit.kind = kind.clone();
            chips.push(chip("kind", word, kind));
            return false;
        }
        true
    });

    // "@place" anywhere, after a day and a kind (`@courses` stays a kind): one place at most. A
    // word that names several places waits: a later word that names one wins (review 19,
    // R19-8.7); none does, the first such word's places are listed.
    words.retain(|word| {
        let Some(name) = word.strip_prefix('@') else { return true };
        if edit.place.is_some() {
            return true;
        }
        let mut found = places_named(w, name, book);
        if found.len() == 1 {
            let one = found.remove(0);
            edit.location = one.address.clone();
            edit.place = Some(one.place.clone());
            chips.push(chip("place", word, one.name));
            return false;
        }
        if choices.is_empty() {
            choices = found;
        }
        true
    });
    if edit.place.is_some() {
        choices.clear();
    }

    // Then from the end, as long as words say something.
    loop {
        let Some(last) = words.last().cloned() else { break };
        if last.starts_with('~')
            && let Some(minutes) = parse_minutes(&last)
            && edit.estimate == 0
        {
            edit.estimate = minutes;
            chips.push(chip("estimate", &last, minutes.to_string()));
            words.pop();
            continue;
        }
        // "#12345" (digits alone) is a number in the title, an order's or a ticket's, never a category.
        if let Some(tag) = last.strip_prefix('#').filter(|t| !t.is_empty() && !t.chars().all(|c| c.is_ascii_digit())) {
            let is_project = projects.iter().any(|c| c.eq_ignore_ascii_case(tag));
            if is_project {
                edit.projects.push(tag.to_string());
            } else {
                edit.categories.push(tag.to_string());
            }
            chips.push(chip(if is_project { "project" } else { "tag" }, &last, tag.to_string()));
            words.pop();
            continue;
        }
        if last.ends_with('}') && edit.due.is_empty() {
            let open = words.iter().rposition(|w| w.starts_with('{'));
            if let Some(open) = open {
                let typed = words[open..].join(" ");
                if let Some(day) = parse_day_with(w, typed.trim_start_matches('{').trim_end_matches('}'), today) {
                    edit.due = day.to_string();
                    chips.push(chip("due", &typed, day.to_string()));
                    words.truncate(open);
                    continue;
                }
            }
        }
        // How it comes back, its words at the end: "tous les 14 jours", "le 5 du mois" (TODO 15y).
        if edit.repeat.is_empty() {
            let found = (2..=6usize).rev().filter(|&n| n <= words.len()).find_map(|n| {
                let typed = words[words.len() - n..].join(" ");
                parse_repeat_with(w, &typed, today).map(|comes| (n, typed, comes))
            });
            if let Some((n, typed, comes)) = found {
                edit.repeat = comes.repeat.to_string();
                edit.every = comes.every;
                edit.rhythm = comes.rhythm;
                if let Some(first) = comes.first.filter(|_| edit.start.is_empty()) {
                    edit.start = first.to_string();
                }
                chips.push(chip("repeat", &typed, comes.value()));
                words.truncate(words.len() - n);
                continue;
            }
        }
        if edit.start.is_empty() {
            let found = (1..=3usize).rev().filter(|&n| n <= words.len()).find_map(|n| {
                let typed = words[words.len() - n..].join(" ");
                parse_day_with(w, &typed, today).map(|day| (n, typed, day))
            });
            // A lone number is part of the title ("Room 12"), not a day.
            if let Some((n, typed, day)) = found.filter(|(n, typed, _)| *n > 1 || typed.contains(['/', '-', '.']) || !typed.chars().all(|c| c.is_ascii_digit())) {
                edit.start = day.to_string();
                chips.push(chip("start", &typed, day.to_string()));
                words.truncate(words.len() - n);
                continue;
            }
        }
        break;
    }
    chips.reverse();
    edit.title = words.join(" ");
    if edit.kind.is_empty()
        && let Some(kind) = words.first().and_then(|first| guess_kind(&w.kind_verbs, first)).filter(|k| kinds.is_empty() || kinds.iter().any(|(id, _)| id == k))
    {
        edit.kind = kind.to_string();
        chips.push(chip("kind", "", kind.to_string()));
    }
    Captured { edit, chips, choices }
}

/// The kind a word after "@" names: one of Sioul's (`kind_words`, in the
/// languages in use) while you keep it; else one of yours, by its id or its name.
fn named_kind(kind_words: &TaskKinds, word: &str, kinds: &[(String, String)]) -> Option<String> {
    if let Some(kind) = kind_in(kind_words, word).filter(|k| kinds.is_empty() || kinds.iter().any(|(id, _)| id == k)) {
        return Some(kind.to_string());
    }
    let fold = |s: &str| crate::text::fold(s).into_iter().filter(|c| !c.is_whitespace()).collect::<String>();
    let wanted = fold(word);
    kinds.iter().find(|(id, label)| *id == wanted || fold(label) == wanted).map(|(id, _)| id.clone())
}

/// The kind of Sioul's (`tasks::KINDS`) whose words hold `word`, folded.
fn kind_in(kinds: &TaskKinds, word: &str) -> Option<&'static str> {
    let word = folded(word);
    [
        ("call", &kinds.call),
        ("write", &kinds.write),
        ("online", &kinds.online),
        ("out", &kinds.out),
        ("read", &kinds.read),
        ("think", &kinds.think),
        ("make", &kinds.make),
    ]
    .into_iter()
    .find(|(_, list)| said(list, &word))
    .map(|(kind, _)| kind)
}

/// The kind a first word says plainly (`kind_verbs`); none for a word that
/// could be several ("ask", "demander": a call or a message?).
fn guess_kind(kind_verbs: &TaskKinds, word: &str) -> Option<&'static str> {
    kind_in(kind_verbs, word.trim_end_matches([',', '.', ':', ';']))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saturday 3 October 2026.
    fn today() -> Date {
        "2026-10-03".parse().unwrap()
    }

    fn day(text: &str) -> Option<String> {
        parse_day(text, today()).map(|d| d.to_string())
    }

    /// Places design §2.3 and §10 row 2: `@Maison`, `@maison`, `@domicile`
    /// and `@travail` name the person's places by label; a label of the
    /// person's own by its id; `@courses` stays a kind and `@demain` a day;
    /// one card matched is chosen with its address; several are listed and
    /// none chosen, the word left in the title; the German, Spanish and
    /// Italian words.
    #[test]
    fn a_word_after_at_names_a_place_in_its_order() {
        let w = crate::words::Words::builtin().capture.clone();
        let book = PlaceBook {
            mine: vec![("home".into(), "home".into(), "12 rue des Lilas, Lyon".into()), ("me/a1".into(), "Atelier".into(), "4 impasse Verte, Lyon".into())],
            cards: vec![
                ("sioul:contact/b1".into(), "Boulangerie des Tilleuls".into(), vec![(String::new(), "3 rue Haute, Lyon".into())]),
                ("sioul:contact/c1".into(), "Camille Renard".into(), vec![("home".into(), "8 quai Neuf, Lyon".into()), ("work".into(), "1 place Bellecour, Lyon".into())]),
            ],
        };
        let read = |line: &str| capture_places(&w, line, today(), &[], &[], &book);
        for line in ["Laver les vitres @Maison", "Laver les vitres @maison", "Laver les vitres @domicile"] {
            let got = read(line);
            assert_eq!(got.edit.place.as_ref().map(|p| p.mine.clone()), Some(vec!["home".to_string()]), "{line}");
            assert_eq!((got.edit.title.as_str(), got.edit.location.as_str()), ("Laver les vitres", "12 rue des Lilas, Lyon"), "{line}");
        }
        assert_eq!(read("Rapport @travail").edit.place.map(|p| p.mine), Some(vec!["work".to_string()]));
        assert_eq!(read("Poncer @atelier").edit.place.map(|p| p.mine), Some(vec!["me/a1".to_string()]), "a label of the person's own, by its id");
        for (line, token) in [("Sauvegarder @ordinateur", "computer"), ("Back up @computer", "computer")] {
            let got = read(line);
            assert_eq!(got.edit.place.as_ref().map(|p| p.mine.clone()), Some(vec![token.to_string()]), "{line}");
            assert!(got.edit.location.is_empty() && !got.edit.title.contains('@'), "{line}: {:?}", got.edit);
        }
        let errand = read("Pain @courses @demain @boul");
        assert_eq!((errand.edit.kind.as_str(), errand.edit.start.is_empty()), ("out", false), "@courses stays a kind, @demain a day");
        let place = errand.edit.place.expect("one card, one address");
        assert_eq!((place.contact.as_str(), errand.edit.location.as_str(), errand.edit.title.as_str()), ("sioul:contact/b1", "3 rue Haute, Lyon", "Pain"));
        let several = read("Rendre le livre @Camille");
        assert!(several.edit.place.is_none() && several.edit.title == "Rendre le livre @Camille", "{several:?}");
        assert_eq!(several.choices.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Camille Renard · home", "Camille Renard · work"]);
        assert_eq!(several.choices[1].place.address, "work");
        assert!(read("Rien @personne").choices.is_empty() && read("Rien @personne").edit.title == "Rien @personne");
        // The book from what is loaded: the first home by its label, another place by its id.
        let me = crate::persons::Person {
            places: [
                ("h1".to_string(), crate::persons::Place { label: "home".into(), lines: vec!["12 rue des Lilas".into()], city: "Lyon".into(), order: 1, ..Default::default() }),
                ("a1".to_string(), crate::persons::Place { label: "Atelier".into(), lines: vec!["4 impasse Verte".into()], city: "Lyon".into(), order: 2, ..Default::default() }),
            ]
            .into(),
            ..Default::default()
        };
        let mine = places_of(&me);
        assert_eq!(mine.iter().map(|(t, l, _)| (t.as_str(), l.as_str())).collect::<Vec<_>>(), [("home", "home"), ("me/a1", "Atelier")]);
        // A place known by its network alone is named too, with no address.
        let mut workshop = me.clone();
        workshop.places.insert("n1".into(), crate::persons::Place { label: "Labo".into(), networks: vec!["Demo".into()], order: 3, ..Default::default() });
        let named = places_of(&workshop);
        assert_eq!(named.iter().find(|(t, _, _)| t == "me/n1").map(|(_, l, a)| (l.as_str(), a.as_str())), Some(("Labo", "")));
        let card = crate::contacts::Contact { uid: "b1".into(), name: "Boulangerie des Tilleuls".into(), addresses: vec![crate::contacts::Labeled { label: String::new(), value: "3 rue Haute\nLyon".into() }], ..Default::default() };
        let built = PlaceBook::of(&mine, &[card, crate::contacts::Contact { uid: "n1".into(), name: "No address".into(), ..Default::default() }]);
        assert_eq!(built.cards, vec![("sioul:contact/b1".to_string(), "Boulangerie des Tilleuls".to_string(), vec![(String::new(), "3 rue Haute, Lyon".to_string())])]);
        assert_eq!(capture_places(&w, "Pain @boul", today(), &[], &[], &built).edit.location, "3 rue Haute, Lyon");
        // Review 20, R20-5: on an event, « @maison » is the person's home by its id; a label of
        // their own was by its id already; a card's address stays as it is.
        assert_eq!(label_ids(&me), vec![("home".to_string(), "me/h1".to_string())]);
        let home = places_named(&w, "maison", &built).into_iter().next().expect("home");
        assert_eq!(for_event(home.clone(), &label_ids(&me)).place.mine, vec!["me/h1".to_string()]);
        assert_eq!(home.place.mine, vec!["home".to_string()], "a task keeps the label");
        let atelier = places_named(&w, "atelier", &built).into_iter().next().expect("atelier");
        assert_eq!(for_event(atelier, &label_ids(&me)).place.mine, vec!["me/a1".to_string()]);
        assert_eq!(for_event(home, &[]).place.mine, vec!["home".to_string()], "no place of its own: the label stays");
        // Review 19, R19-8.7: a later word that names one place wins over an earlier one that names
        // several; handles compare without hyphens; a card named exactly so wins over a prefix.
        let later = read("x @Ca @maison");
        assert_eq!((later.edit.place.map(|p| p.mine), later.edit.title.as_str(), later.choices.len()), (Some(vec!["home".to_string()]), "x @Ca", 0));
        assert_eq!(read("Ranger @chez-moi").edit.place.map(|p| p.mine), Some(vec!["home".to_string()]));
        let mut two = book.clone();
        two.cards.push(("sioul:contact/c2".into(), "Camille".into(), vec![(String::new(), "5 rue Basse, Lyon".into())]));
        let exact = capture_places(&w, "Rendre le livre @Camille", today(), &[], &[], &two);
        assert_eq!(exact.edit.place.map(|p| p.contact), Some("sioul:contact/c2".to_string()), "{:?}", exact.choices);
        for (language, home, work) in [("de", "@zuhause", "@büro"), ("es", "@casa", "@oficina"), ("it", "@casa", "@ufficio")] {
            let config: crate::config::Config = toml::from_str(&format!("[words]\nlanguages = [\"{language}\"]\n")).unwrap();
            let w = crate::words::Words::of(&config).capture.clone();
            let home_read = capture_places(&w, &format!("x {home}"), today(), &[], &[], &PlaceBook::default());
            let work_read = capture_places(&w, &format!("x {work}"), today(), &[], &[], &PlaceBook::default());
            assert_eq!(home_read.edit.place.map(|p| p.mine), Some(vec!["home".to_string()]), "{language}");
            assert_eq!(work_read.edit.place.map(|p| p.mine), Some(vec!["work".to_string()]), "{language}");
        }
    }

    #[test]
    fn kinds_typed_or_plain() {
        let projects: Vec<String> = Vec::new();
        let typed = capture("Banque @appel demain ~15m", today(), &projects, &[]);
        assert_eq!((typed.edit.title.as_str(), typed.edit.kind.as_str(), typed.edit.start.as_str()), ("Banque", "call", "2026-10-04"));
        assert_eq!(capture("Remplir le formulaire de la CAF", today(), &projects, &[]).edit.kind, "online");
        assert_eq!(capture("Call the bank", today(), &projects, &[]).edit.kind, "call");
        assert_eq!(capture("Ask the lawyer", today(), &projects, &[]).edit.kind, "", "a word that could be several says nothing");
        assert_eq!(capture("Écrire au propriétaire", today(), &projects, &[]).edit.kind, "write");
        let both = capture("Call the bank @write", today(), &projects, &[]);
        assert_eq!(both.edit.kind, "write", "what is typed wins over the first word");
        assert_eq!(both.chips.iter().filter(|c| c.kind == "kind").count(), 1);
        // Your kinds: one added, "think" taken away.
        let yours = vec![("call".to_string(), "Call".to_string()), ("rendez-vous".to_string(), "Rendez-vous".to_string())];
        assert_eq!(capture("Dentist @rendez-vous", today(), &projects, &yours).edit.kind, "rendez-vous");
        assert_eq!(capture("Call the bank", today(), &projects, &yours).edit.kind, "call");
        assert_eq!(capture("Decide @think", today(), &projects, &yours).edit.kind, "", "a kind taken away is never given");
        assert_eq!(capture("Decide on the flat", today(), &projects, &yours).edit.kind, "");
    }

    #[test]
    fn days_in_both_languages() {
        assert_eq!(day("tomorrow").as_deref(), Some("2026-10-04"));
        assert_eq!(day("demain").as_deref(), Some("2026-10-04"));
        assert_eq!(day("vendredi").as_deref(), Some("2026-10-09"));
        assert_eq!(day("saturday").as_deref(), Some("2026-10-10"), "a Saturday said on a Saturday is a week away");
        assert_eq!(day("next week").as_deref(), Some("2026-10-05"));
        assert_eq!(day("semaine prochaine").as_deref(), Some("2026-10-05"));
        assert_eq!(day("dans 3 jours").as_deref(), Some("2026-10-06"));
        assert_eq!(day("30/10").as_deref(), Some("2026-10-30"));
        assert_eq!(day("2/1").as_deref(), Some("2027-01-02"), "past this year: next year");
        assert_eq!(day("30 octobre").as_deref(), Some("2026-10-30"));
        assert_eq!(day("1er novembre").as_deref(), Some("2026-11-01"));
        assert_eq!(day("Oct 30").as_deref(), Some("2026-10-30"));
        assert_eq!(day("2026-12-24").as_deref(), Some("2026-12-24"));
        assert_eq!(day("maybe"), None);
        assert_eq!((parse_minutes("~15m"), parse_minutes("~1h30"), parse_minutes("~2h"), parse_minutes("~x")), (Some(15), Some(90), Some(120), None));
        // Typed by mistake: nothing, and no crash.
        assert_eq!((day("in 99999999 days"), day("dans 9999999999999999999 semaines"), day("in 2000000000000000000 weeks")), (None, None, None));
        assert_eq!(parse_minutes("~99999999h"), None);
    }

    #[test]
    fn one_line_one_task() {
        let projects = vec!["housing".to_string()];
        let got = capture("Call the CAF tomorrow ~15m #housing {30 oct}", today(), &projects, &[]);
        assert_eq!(got.edit.title, "Call the CAF");
        assert_eq!((got.edit.start.as_str(), got.edit.due.as_str(), got.edit.estimate), ("2026-10-04", "2026-10-30", 15));
        assert_eq!((got.edit.projects.clone(), got.edit.categories.clone()), (vec!["housing".to_string()], vec![]));
        // "Call" says the kind plainly: its chip comes last, as nothing typed it.
        assert_eq!(got.chips.iter().map(|c| c.kind.as_str()).collect::<Vec<_>>(), vec!["start", "estimate", "project", "due", "kind"]);
        assert_eq!(got.edit.kind, "call");
        let tagged = capture("Prepare @lundi the tomorrow meeting notes #health", today(), &projects, &[]);
        assert_eq!((tagged.edit.title.as_str(), tagged.edit.start.as_str()), ("Prepare the tomorrow meeting notes", "2026-10-05"));
        assert_eq!(tagged.edit.categories, vec!["health"]);
        assert_eq!(capture("Book room 12", today(), &projects, &[]).edit.title, "Book room 12");
    }

    /// Regression (review of light-cards, 2): "Read chapter 2.3" read 2 March as its start
    /// and lost "2.3"; "Your order #12345" became the category "12345". A dotted day needs
    /// its year or a closing dot; digits alone after "#" stay in the title.
    #[test]
    fn a_number_stays_in_the_title() {
        let projects: Vec<String> = Vec::new();
        let chapter = capture("Read chapter 2.3", today(), &projects, &[]);
        assert_eq!((chapter.edit.title.as_str(), chapter.edit.start.as_str()), ("Read chapter 2.3", ""));
        let order = capture("Your order #12345", today(), &projects, &[]);
        assert_eq!((order.edit.title.as_str(), order.edit.categories.len()), ("Your order #12345", 0));
        assert_eq!((day("2.3"), day("12.01.").as_deref(), day("12.01.2027").as_deref()), (None, Some("2027-01-12"), Some("2027-01-12")));
        assert_eq!(day("30/10").as_deref(), Some("2026-10-30"), "slashes as before");
    }

    /// How it comes back, at the end of the line (TODO 15y): "every" and a
    /// number and a unit is a delay since the last time; "every" and a
    /// day's name, or a day of the month, fixed dates from the next such day;
    /// in French and English; the title keeps the rest.
    #[test]
    fn a_line_says_how_it_comes_back() {
        let read = |line: &str| {
            let c = capture(line, today(), &[], &[]);
            let value = c.chips.iter().find(|c| c.kind == "repeat").map(|c| c.value.clone()).unwrap_or_default();
            (c.edit.title.clone(), c.edit.repeat.clone(), c.edit.every, c.edit.rhythm, c.edit.start.clone(), value)
        };
        let since = Rhythm::SinceDone;
        assert_eq!(read("Arroser les plantes tous les 3 jours"), ("Arroser les plantes".into(), "daily".into(), 3, since, String::new(), "daily 3 since-done".into()));
        assert_eq!(read("Changer les draps toutes les 2 semaines"), ("Changer les draps".into(), "weekly".into(), 2, since, String::new(), "weekly 2 since-done".into()));
        assert_eq!(read("Water the plants every 2 weeks").1, "weekly");
        assert_eq!(read("Nourrir le levain tous les jours").2, 1);
        assert_eq!(read("Vider la boîte tous les mois").1, "monthly");
        assert_eq!(read("Renew the card every 2 years").1, "yearly");
        // Fixed dates: Saturday 3 October 2026, so Tuesday the 6th; the 5th of this month.
        assert_eq!(read("Sortir les poubelles chaque mardi"), ("Sortir les poubelles".into(), "weekly".into(), 1, Rhythm::Fixed, "2026-10-06".into(), "weekly 1 fixed 2026-10-06".into()));
        assert_eq!(read("Put the bins out every tuesday").4, "2026-10-06");
        assert_eq!(read("Payer le loyer le 5 du mois"), ("Payer le loyer".into(), "monthly".into(), 1, Rhythm::Fixed, "2026-10-05".into(), "monthly 1 fixed 2026-10-05".into()));
        assert_eq!(read("Pay the rent on the 1st of each month").4, "2026-11-01", "the 1st is past: next month's");
        assert_eq!(parse_repeat_with(&crate::words::current().capture, "le 31 du mois", "2026-11-03".parse().unwrap()).and_then(|c| c.first).map(|d| d.to_string()).as_deref(), Some("2026-12-31"), "November has no 31st");
        // Nothing said: as before.
        assert_eq!(read("Call Room 12").1, "");
        assert_eq!(read("Lire le chapitre 3").1, "");
    }

    /// Words added in your configuration: German days, a German "in", a German verb.
    #[test]
    fn your_words_are_read() {
        let config: crate::config::Config = toml::from_str(
            "[words]\nlanguages = [\"fr\", \"en\"]\ncountries = [\"FR\"]\n[words.capture.tomorrow]\nadd = [\"morgen\"]\n[words.capture.weekdays.friday]\nadd = [\"Freitag\"]\n[words.capture.in]\nadd = [\"in\"]\n[words.capture.unit_days]\nadd = [\"Tagen\"]\n[words.capture.months]\nadd = { 3 = [\"März\"] }\n[words.capture.kind_verbs.call]\nadd = [\"anrufen\"]\n",
        )
        .unwrap();
        let yours = crate::words::Words::of(&config);
        let day = |text: &str| parse_day_with(&yours.capture, text, today()).map(|d| d.to_string());
        assert_eq!(day("morgen").as_deref(), Some("2026-10-04"));
        assert_eq!(day("FREITAG").as_deref(), Some("2026-10-09"));
        assert_eq!(day("in 3 Tagen").as_deref(), Some("2026-10-06"));
        assert_eq!(day("3 märz").as_deref(), Some("2027-03-03"));
        assert_eq!(day("3 marz").as_deref(), Some("2027-03-03"), "accents aside");
        assert_eq!(capture_with(&yours.capture, "Anrufen Bank morgen", today(), &[], &[]).edit.kind, "call");
        assert_eq!(parse_day("morgen", today()), None, "not in the packs");
        assert_eq!(capture("Anrufen Bank", today(), &[], &[]).edit.kind, "");
        // Accents typed or not, as before.
        assert_eq!((day("fevrier 2").as_deref(), day("2 févr.").as_deref(), day("Aout 15").as_deref()), (Some("2027-02-02"), Some("2027-02-02"), Some("2027-08-15")));
    }
}
