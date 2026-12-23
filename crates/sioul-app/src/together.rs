// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Temps libre commun » in the Day and the Week (shared availability,
//! design §4 and its amendment of 23 December 2026): the other people with
//! an agenda here (`together::owners`), each in their colour, and, for those
//! ticked on this device, their busy time drawn over the hours, built up
//! where several are busy at once. Made on the agenda's job, from the events
//! it read before the agendas' filter took any out: a person's agenda may be
//! unticked in « Agendas » and still count here.

use crate::backend::{load_config, tr};
use serde::Serialize;
use sioul_core::agenda::Occurrence;
use sioul_core::together::{self, Basis, Known, Layer, Who};
use std::collections::BTreeMap;

/// One person as the drop-down lists them.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct PersonShown {
    /// `Who::id`: "person:<id>", "card:<UID>".
    pub id: String,
    pub name: String,
    /// "#rrggbb": theirs as chosen, else the palette's.
    pub colour: String,
    /// Ticked on this device.
    pub on: bool,
    /// What their time rests on, in one or two words: "" read today, « lu hier », « non lu ».
    pub said: String,
}

/// The people and the layers over `window`, for the people ticked
/// (`ticked`, their colours `colours`), from `all` (every agenda's events
/// read for the days shown) and the cards and persons loaded (`loaded`).
/// Nobody: nothing, and the drop-down stays hidden.
pub(crate) fn made(all: &[Occurrence], window: (i64, i64), ticked: &[String], colours: &BTreeMap<String, String>, loaded: &sioul_core::links::Loaded, now: i64) -> (Vec<PersonShown>, Vec<Layer>) {
    let config = load_config();
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let agendas: Vec<sioul_core::agendas::Agenda> = sioul_core::agendas::all(&config).into_iter().map(|a| a.with_persons(&persons)).collect();
    let collections = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars);
    let addresses = sioul_core::agendas::addresses(&collections, &config);
    let owners = together::owners(&agendas, &addresses, &loaded.contacts, &persons);
    if owners.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let read = sioul_core::agendas::last_read(&collections, &config);
    let name_of = |who: &Who| match who {
        Who::Person(id) => persons.get(id).map(|p| p.name.clone()).unwrap_or_default(),
        Who::Card(uid) => loaded.contacts.iter().find(|c| c.uid == *uid).map(|c| c.name.clone()).unwrap_or_default(),
        Who::Me => String::new(),
    };
    let mut people = Vec::new();
    let mut known: Vec<Known> = Vec::new();
    let mut chosen: Vec<String> = Vec::new();
    for (n, (who, places)) in owners.iter().enumerate() {
        let id = who.id();
        let colour = colours.get(&id).filter(|c| together::rgb(c).is_some()).cloned().unwrap_or_else(|| together::colour_of(n).to_string());
        let on = ticked.contains(&id);
        let mut said = String::new();
        if on {
            let sources: Vec<(String, Option<i64>)> = places.iter().map(|p| (p.clone(), read.get(p).copied().flatten())).collect();
            let theirs = together::theirs(who.clone(), &sources, all, window);
            said = said_of(&theirs.basis, now);
            known.push(theirs);
            chosen.push(colour.clone());
        }
        people.push(PersonShown { id, name: name_of(who), colour, on, said });
    }
    (people, together::layers(&known, &chosen, window))
}

/// What a person's time rests on, in one or two words: nothing when read
/// within a day; « lu hier », « lu il y a 3 jours »; « non lu » when not read.
pub(crate) fn said_of(basis: &Basis, now: i64) -> String {
    match basis {
        Basis::Unread { .. } => tr().text("together-unread", None),
        Basis::Read { as_of, .. } if now - as_of > 86_400 && *as_of != i64::MAX => {
            let days = ((now - as_of) / 86_400).max(1);
            tr().text("together-read-days", Some(&tr().counted(usize::try_from(days).unwrap_or(1))))
        }
        Basis::Read { .. } => String::new(),
    }
}

/// The card `words` name, as typed in the agenda's « Un contact… » (an
/// address field's « Name <address> », an address, or a name): by its
/// address first, else the one card of that name, case aside. None when no
/// card, or several, answer.
pub(crate) fn card_named<'a>(contacts: &'a [sioul_core::contacts::Contact], words: &str) -> Option<&'a sioul_core::contacts::Contact> {
    let words = words.trim().trim_end_matches([',', ';']).trim();
    let address = words.rsplit_once('<').map(|(_, a)| a.trim_end_matches('>').trim()).unwrap_or(words);
    if address.contains('@') {
        return sioul_core::contacts::by_address(contacts, address);
    }
    let name = words.split('<').next().unwrap_or(words).trim();
    let mut found = contacts.iter().filter(|c| !name.is_empty() && c.name.trim().eq_ignore_ascii_case(name));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The agenda at `place` tied to the card `words` name (« Un contact… » on
/// its row in Agenda ⚙ ▸ Vos agendas; "" for nobody): the line written in
/// that card and taken out of any other (`together::owner_writes`), in one
/// change; its files for Undo, and the line said, or what went wrong. On a
/// thread of its own: it reads and writes the cards.
pub(crate) fn attach(place: &str, words: &str, contacts: &[sioul_core::contacts::Contact]) -> Result<(Vec<sioul_core::agentwrites::FileChange>, String), String> {
    let config = load_config();
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let agenda = sioul_core::agendas::all(&config).into_iter().find(|a| a.id == place).map(|a| a.with_persons(&persons)).ok_or_else(|| tr().text("together-no-agenda", None))?;
    let card = if words.trim().is_empty() { None } else { Some(card_named(contacts, words).ok_or_else(|| tr().text("together-no-card", None))?) };
    let addresses = sioul_core::agendas::addresses(&sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars), &config);
    let writes = together::owner_writes(&agenda, addresses.get(place).map(String::as_str), contacts, card.map(|c| c.uid.as_str())).map_err(|refused| match refused {
        together::OwnerRefused::Yours => tr().text("together-yours", None),
        together::OwnerRefused::NoAddress => tr().text("together-no-address", None),
        together::OwnerRefused::NoCard => tr().text("together-no-card", None),
        together::OwnerRefused::ReadOnly(_) => tr().text("contact-read-only", None),
    })?;
    let files = sioul_core::composed::Change { written: writes, ..sioul_core::composed::Change::default() }.write()?;
    let mut args = sioul_core::i18n::args();
    args.set("agenda", agenda.name.clone());
    args.set("name", card.map(|c| c.name.clone()).unwrap_or_default());
    let line = tr().text(if card.is_some() { "together-attached" } else { "together-detached" }, Some(&args));
    Ok((files, line))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// « Un contact… »'s words: a card by its address, else by its one name.
    #[test]
    fn a_card_is_named_by_its_address_or_its_one_name() {
        let card = |uid: &str, name: &str, email: &str| sioul_core::contacts::Contact { uid: uid.into(), name: name.into(), emails: vec![sioul_core::contacts::Labeled { label: String::new(), value: email.into() }], ..sioul_core::contacts::Contact::default() };
        let cards = vec![card("a", "Sam Exemple", "sam@example.org"), card("b", "Lou", "lou@example.org"), card("c", "Lou", "lou2@example.org")];
        assert_eq!(card_named(&cards, "Sam Exemple <sam@example.org>, ").map(|c| c.uid.as_str()), Some("a"));
        assert_eq!(card_named(&cards, "sam exemple").map(|c| c.uid.as_str()), Some("a"));
        assert_eq!(card_named(&cards, "Lou"), None, "two of that name: none guessed");
        assert_eq!(card_named(&cards, "lou2@example.org").map(|c| c.uid.as_str()), Some("c"));
        assert_eq!(card_named(&cards, "Nobody"), None);
    }

    /// The words of what a time rests on: nothing today, days after, « non lu ».
    #[test]
    fn what_a_time_rests_on_is_said_in_a_word_or_two() {
        let now = 10 * 86_400;
        assert_eq!(said_of(&Basis::Read { as_of: now - 3600, until: None }, now), "");
        assert_eq!(said_of(&Basis::Read { as_of: i64::MAX, until: None }, now), "");
        assert!(!said_of(&Basis::Read { as_of: now - 2 * 86_400, until: None }, now).is_empty());
        assert_eq!(said_of(&Basis::Unread { why: sioul_core::together::Why::NeverRead }, now), tr().text("together-unread", None));
    }
}
