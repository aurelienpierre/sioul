// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A task's or an event's place by pointer (docs/tasks.md, "Where"):
//! one of the person's own places, an address of a contact card, or words
//! alone. The words stay whole in `LOCATION`, so that every other program,
//! a guest and an older Sioul read a real address; the pointer is beside
//! them, read only by Sioul.
//!
//! - **A card's address**: `LOCATION;ALTREP="urn:uuid:<the card's UID>";X-SIOUL-ADR=<its label>:<name and address>`
//!   (RFC 5545 §3.8.1.7: `ALTREP` names another representation of the
//!   place, its example a room's vCard). The label finds the address again
//!   after the card changed; Sioul reads the card's present name, address
//!   and hours when the card is on the device, the words otherwise.
//! - **One of the person's places on an event**: `LOCATION;ALTREP="sioul:person/me/place/<id>"`,
//!   the address as the words. Another person's Sioul finds no such place
//!   and reads the words.
//! - **The person's places on a task**: a concept line each, `…/sioul/needs/place/home`,
//!   `…/needs/place/work` (the home or work of whoever does it, so that a
//!   shared task, two assignees and a shipped template all work), or
//!   `…/needs/place/me/<id>` for a place of the person's own label. Several
//!   are alternatives: the task can be done at any of them.
//! - **With a computer** on a task: the concept line `…/sioul/needs/device/computer`, one more
//!   alternative among the person's places (`COMPUTER`): wherever one of the person's computers is.
//! - **A meeting with others**: its `LOCATION` is its guests'; the pointer
//!   goes into the person's own store (`meeting_lines`) as an
//!   `X-SIOUL-PLACE` line, never to the guests (`organizer::for_guests`).
//!
//! A task has either the person's places or one address, never both: two
//! places in one errand are two steps (`Place::tidy` keeps the address).

use crate::lines;
use serde::{Deserialize, Serialize};

/// The concept a task's own place is written under (RFC 9253, as
/// `tasks::concept_line` writes it): `home`, `work`, or `me/<id>` after it.
pub const PLACE_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/needs/place/";

/// The concept of a task that can be done wherever the person has a computer (`COMPUTER`).
pub const COMPUTER_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/needs/device/computer";

/// The token of « with a computer » among a task's places (`Place::mine`).
pub const COMPUTER: &str = "computer";

/// The parameter of `LOCATION` that names the card's address by its label.
pub const ADR: &str = "X-SIOUL-ADR";

/// A meeting's pointer, in the person's own store (`meeting_lines`): its
/// value the pointer, its `X-SIOUL-ADR` the address's label.
pub const PLACE_LINE: &str = "X-SIOUL-PLACE";

/// The parameter beside a pointer that names the words it was written for:
/// eight hex digits of their hash (`words_mark`). Words changed since (an
/// organizer moved a meeting, another program edited the place) leave the
/// pointer unread: the words are shown (review 19, R19-6).
pub const WORDS: &str = "X-SIOUL-WORDS";

/// The mark of a place's words (`WORDS`): FNV-1a over their text as it reads
/// back from the file (escaped then unescaped: line ends one, control
/// characters gone), NFC-normalized, its runs of spaces one, trimmed (review
/// 20, R20-9.2: a program that normalizes text no longer looks like a change
/// of place); in eight hex digits, the same on every device and every version.
pub fn words_mark(words: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let read_back: String = lines::unescape(&lines::escape(words)).nfc().collect();
    let tidy = read_back.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut hash: u32 = 0x811c_9dc5;
    for byte in tidy.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

/// Whether a line's pointer still holds for `words`: no mark (written before
/// the mark, or by hand), or the mark of these words.
fn holds_for(line: &str, words: &str) -> bool {
    lines::param(line, WORDS).is_none_or(|mark| mark.trim().eq_ignore_ascii_case(&words_mark(words)))
}

/// The words of a `LOCATION` line, unescaped and trimmed.
pub fn words_of(line: &str) -> String {
    lines::unescape(lines::value(line)).trim().to_string()
}

/// The pointer to one of the person's own places, before its id.
pub const MINE: &str = "sioul:person/me/place/";

/// The token of the person's own place by id, before the id (`me/<id>`).
const BY_ID: &str = "me/";

/// Where a task or an event is, beside its words (`LOCATION`'s text).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// The person's own places, each "home", "work" (the home or the work
    /// of whoever does it) or `me/<id>` (one place of the person's, by its
    /// id in « Vos coordonnées »), or "computer" (`COMPUTER`, a task's alone).
    /// Several on a task are alternatives; an event has one, written as its pointer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mine: Vec<String>,
    /// The card whose address it is: `sioul:contact/<UID>` or
    /// `urn:uuid:<UID>` (written so); "" for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub contact: String,
    /// Which of the card's addresses, by its label ("home", "work", the
    /// card's own word); "" when the card has one, or it is unsaid.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
}

/// The labels a task's place is written by (places §2.2): the home and the
/// work of whoever does it; every other place of the person's is by id.
pub const LABELS: [&str; 2] = ["home", "work"];

/// Whether a token names one of the person's own places, as Sioul reads
/// them: "home", "work", or `me/<id>` (review 19, R19-7: another label
/// named nothing anyone resolves); or "computer", beside them on a task.
pub fn is_mine(token: &str) -> bool {
    match token.strip_prefix(BY_ID) {
        Some(id) => !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        None => token == COMPUTER || LABELS.contains(&token),
    }
}

/// The token of the person's own place `id` (`me/<id>`).
pub fn mine_by_id(id: &str) -> String {
    format!("{BY_ID}{}", id.trim())
}

/// The id a `me/<id>` token names; None for a label.
pub fn id_of(token: &str) -> Option<&str> {
    token.strip_prefix(BY_ID).filter(|id| !id.is_empty())
}

impl Place {
    pub fn is_empty(&self) -> bool {
        self.mine.is_empty() && self.contact.trim().is_empty()
    }

    /// Whether it says where it is: one of the person's places or a card's address. « With a
    /// computer » alone says no place.
    pub fn says_where(&self) -> bool {
        self.at_mine() || !self.contact.trim().is_empty()
    }

    /// Whether it names one of the person's own places (`COMPUTER` is none).
    pub fn at_mine(&self) -> bool {
        self.mine.iter().any(|token| token != COMPUTER)
    }

    /// Trimmed, each place of the person's once and only those that read,
    /// an address's label only beside a card; an address and the person's
    /// places together keep the address (never both: two steps).
    pub fn tidy(&self) -> Place {
        let contact = self.contact.trim().to_string();
        if !contact.is_empty() {
            return Place { mine: Vec::new(), address: one_line(self.address.trim()), contact };
        }
        let mut mine: Vec<String> = Vec::new();
        for token in self.mine.iter().map(|t| t.trim().to_string()) {
            if is_mine(&token) && !mine.contains(&token) {
                mine.push(token);
            }
        }
        Place { mine, contact: String::new(), address: String::new() }
    }

    /// What `LOCATION`'s `ALTREP` holds for it (`for_event`: the person's
    /// place by id is written there too; a task writes its own places as
    /// concepts): the card as `urn:uuid:<UID>`; "" for none.
    pub fn pointer(&self, for_event: bool) -> String {
        if !self.contact.trim().is_empty() {
            return crate::contacts::altrep_of(&self.contact);
        }
        if for_event && let Some(id) = self.mine.iter().find_map(|t| id_of(t)) {
            return format!("{MINE}{id}");
        }
        String::new()
    }

    /// The card's UID it points to, when it points to one.
    pub fn card_key(&self) -> Option<String> {
        crate::contacts::card_key(&self.contact)
    }
}

fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// A URI as a quoted parameter value: its quotes encoded (RFC 3986), so
/// that it never ends the parameter.
fn quoted_uri(uri: &str) -> String {
    format!("\"{}\"", one_line(uri.trim()).replace('"', "%22"))
}

/// The `LOCATION` line of `text` with the place's pointer (`for_event`:
/// the person's place by id too): `LOCATION;ALTREP="…";X-SIOUL-ADR=…:text`;
/// the plain line without one; None when both are empty.
pub fn location_line(text: &str, place: &Place, for_event: bool) -> Option<String> {
    let text = text.trim();
    let place = place.tidy();
    let pointer = place.pointer(for_event);
    if text.is_empty() && pointer.is_empty() {
        return None;
    }
    let mut head = "LOCATION".to_string();
    if !pointer.is_empty() {
        head.push_str(&format!(";ALTREP={}", quoted_uri(&pointer)));
        if !place.contact.is_empty() && !place.address.is_empty() {
            head.push_str(&format!(";{ADR}={}", lines::param_value(&place.address)));
        }
        head.push_str(&format!(";{WORDS}={}", words_mark(text)));
    }
    Some(format!("{head}:{}", lines::escape(text)))
}

/// Another place where a task may be done as well (docs/tasks.md, "Trips"): a line each, as
/// `LOCATION` holds the first (`;ALTREP`, `;X-SIOUL-ADR`, its words).
pub const OTHER_PLACE: &str = "X-SIOUL-PLACE-ALT";

/// The most other places of one task.
pub const OTHER_PLACES: usize = 3;

/// A card's address where a task may be done as well as at its `LOCATION`: a shop or another.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherPlace {
    /// The card (`Place::contact`).
    pub contact: String,
    /// Which of its addresses (`Place::address`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// Its words: the card's name and its address.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
}

impl OtherPlace {
    pub fn place(&self) -> Place {
        Place { mine: Vec::new(), contact: self.contact.clone(), address: self.address.clone() }.tidy()
    }

    /// Its line; None without a card.
    pub fn line(&self) -> Option<String> {
        let place = self.place();
        if place.contact.is_empty() {
            return None;
        }
        location_line(&self.words, &place, false).map(|line| line.replacen("LOCATION", OTHER_PLACE, 1))
    }

    /// What its line says; None for one that points to no card.
    pub fn read(line: &str) -> Option<OtherPlace> {
        let place = of_line(line);
        (!place.contact.is_empty()).then(|| OtherPlace { contact: place.contact, address: place.address, words: words_of(line) })
    }
}

/// A task's other places as kept: each card's address once, never its own place, three at most.
pub fn others_tidy(others: &[OtherPlace], own: &Place) -> Vec<OtherPlace> {
    let mut out: Vec<OtherPlace> = Vec::new();
    let same = |a: &Place, b: &Place| a.card_key() == b.card_key() && a.address == b.address;
    for other in others {
        let place = other.place();
        if !place.contact.is_empty() && !same(&place, &own.tidy()) && !out.iter().any(|o| same(&o.place(), &place)) && out.len() < OTHER_PLACES {
            out.push(OtherPlace { contact: place.contact, address: place.address, words: one_line(other.words.trim()) });
        }
    }
    out
}

/// A task's concept lines for its own places (`PLACE_CONCEPT`), in order.
pub fn concept_lines(place: &Place) -> Vec<String> {
    let concept = |token: &String| if token == COMPUTER { COMPUTER_CONCEPT.to_string() } else { format!("{PLACE_CONCEPT}{token}") };
    place.tidy().mine.iter().map(|token| crate::tasks::concept_line(&concept(token))).collect()
}

/// The place of the person's a concept names ("home", `me/<id>`), or "computer"; None
/// for another concept.
pub fn mine_of_concept(value: &str) -> Option<String> {
    if value.trim() == COMPUTER_CONCEPT {
        return Some(COMPUTER.to_string());
    }
    value.trim().strip_prefix(PLACE_CONCEPT).filter(|t| is_mine(t) && *t != COMPUTER).map(str::to_string)
}

/// The pointer a `LOCATION` line (or a meeting's `X-SIOUL-PLACE` line,
/// its pointer then its value) holds: a card's, its address's label with
/// it; the person's place by id; nothing for words alone.
/// A `LOCATION` whose words changed since its pointer was written (its
/// `X-SIOUL-WORDS`) holds none: the words name another place now. A
/// meeting's line is checked against its `LOCATION` by `of_event_lines`.
pub fn of_line(line: &str) -> Place {
    let aside = lines::name(line) == PLACE_LINE;
    if !aside && !holds_for(line, &words_of(line)) {
        return Place::default();
    }
    let pointer = if aside { lines::value(line).trim().to_string() } else { lines::param(line, "ALTREP").unwrap_or_default().trim().to_string() };
    of_pointer(&pointer, &lines::param(line, ADR).unwrap_or_default())
}

fn of_pointer(pointer: &str, address: &str) -> Place {
    let pointer = pointer.replace("%22", "\"");
    if let Some(id) = pointer.strip_prefix(MINE) {
        let token = mine_by_id(id);
        return if is_mine(&token) { Place { mine: vec![token], ..Place::default() } } else { Place::default() };
    }
    // Only a card's address is a pointer Sioul follows: another program's
    // ALTREP (a web page, a room's own link) is no card, and stays its own.
    if crate::contacts::card_key(&pointer).is_none() {
        return Place::default();
    }
    Place { contact: pointer, address: address.trim().to_string(), mine: Vec::new() }
}

/// Whether a `LOCATION` line holds one of Sioul's pointers.
pub fn has_pointer(line: &str) -> bool {
    !of_line(line).is_empty()
}

/// A `LOCATION` line as a meeting's guests read it: its words, every other
/// program's parameters kept, Sioul's pointer and label taken out (a card's
/// UID is the person's filing, never the guests').
pub fn plain(line: &str) -> String {
    if !has_pointer(line) {
        return line.to_string();
    }
    let value = lines::value(line);
    // The head before the colon that starts the value; a line without one is left as it is.
    let Some(at) = line.len().checked_sub(value.len() + 1).filter(|&at| line.as_bytes().get(at) == Some(&b':')) else { return line.to_string() };
    let head = &line[..at];
    let mut parts: Vec<&str> = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, c) in head.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => {
                parts.push(&head[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);
    let mut out = parts.first().copied().unwrap_or("LOCATION").to_string();
    for part in parts.iter().skip(1) {
        let name = part.split('=').next().unwrap_or_default().trim().to_ascii_uppercase();
        if name != "ALTREP" && name != ADR && name != WORDS {
            out.push(';');
            out.push_str(part);
        }
    }
    format!("{out}:{value}")
}

/// A meeting's pointer as the person's own store keeps it
/// (`X-SIOUL-PLACE;X-SIOUL-ADR=…:<pointer>`), from its `LOCATION` line;
/// None when that line holds none.
pub fn aside_line(location: &str) -> Option<String> {
    let place = of_line(location);
    if place.is_empty() {
        return None;
    }
    place_line(&place, &words_of(location))
}

/// The `X-SIOUL-PLACE` line for a place (an event's pointer), marked with
/// the meeting's words it was written for (`WORDS`); None for none.
pub fn place_line(place: &Place, words: &str) -> Option<String> {
    let place = place.tidy();
    let pointer = place.pointer(true);
    if pointer.is_empty() {
        return None;
    }
    let label = if place.contact.is_empty() || place.address.is_empty() { String::new() } else { format!(";{ADR}={}", lines::param_value(&place.address)) };
    Some(format!("{PLACE_LINE}{label};{WORDS}={}:{}", words_mark(words), one_line(&pointer)))
}

/// An event's place, from its main event (`master`, its own lines): the
/// pointer on `LOCATION`, else a meeting's `X-SIOUL-PLACE` put back from
/// the person's own store while the meeting's words are those it was
/// written for (an organizer who moved the meeting moved its place).
pub fn of_event_lines(master: &[String]) -> Place {
    let location = master.iter().find(|l| lines::name(l) == "LOCATION");
    let from_location = location.map(|l| of_line(l)).unwrap_or_default();
    if !from_location.is_empty() {
        return from_location;
    }
    let words = location.map(|l| words_of(l)).unwrap_or_default();
    master.iter().find(|l| lines::name(l) == PLACE_LINE).filter(|l| holds_for(l, &words)).map(|l| of_line(l)).unwrap_or_default()
}

/// What Sioul shows of a place, read through its pointer when what it
/// names is on this device: the card's present name and the address of the
/// label (the card's only one when unlabelled), or the person's place; the
/// words written otherwise (a card deleted, another person's Sioul, a label
/// gone).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Shown {
    /// The card's name, or the person's place's label ("home", their own word); "" for words alone.
    pub name: String,
    /// The address, on one line: the card's or the person's place's, else the words written.
    pub address: String,
    /// The card's UID when the pointer found it.
    pub card: String,
    /// The person's place found (its token), when the pointer named one.
    pub mine: String,
    /// The pointer found what it names on this device.
    pub found: bool,
}

/// An address block on one line.
/// The words Sioul writes for a place pointing to `card` (« @ », a pick on
/// the map, a rule): for each of its addresses, its name and the address on
/// one line, and the address alone; each as its mark (`words_mark`). What
/// tells words Sioul wrote from the card apart from the person's own (review
/// 21, R21-4).
pub fn card_words_marks(card: &crate::contacts::Contact) -> Vec<String> {
    let name = card.name.trim();
    card.addresses
        .iter()
        .flat_map(|a| {
            let line = joined(&a.value);
            let named = (!name.is_empty()).then(|| words_mark(&format!("{name}, {line}")));
            named.into_iter().chain(std::iter::once(words_mark(&line)))
        })
        .collect()
}

fn joined(address: &str) -> String {
    address.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ")
}

/// The place shown (`Shown`): through the pointer when what it names is on
/// this device (`contacts`, the person's own profile `me`), else the words
/// (`text`).
pub fn shown(text: &str, place: &Place, contacts: &[crate::contacts::Contact], me: Option<&crate::persons::Person>) -> Shown {
    let words = Shown { address: joined(text), ..Shown::default() };
    let place = place.tidy();
    if !place.contact.is_empty() {
        let Some(card) = crate::contacts::card_named(contacts, &place.contact) else { return words };
        let wanted = crate::persons::label_key(&place.address);
        let address = if wanted.is_empty() {
            (card.addresses.len() == 1).then(|| card.addresses[0].value.clone())
        } else {
            card.addresses.iter().find(|a| crate::persons::label_key(&a.label) == wanted).map(|a| a.value.clone())
        };
        return match address {
            Some(address) => Shown { name: card.name.clone(), address: joined(&address), card: card.uid.clone(), mine: String::new(), found: true },
            // The card is here, the address of that label no longer: its name, the words written.
            None => Shown { name: card.name.clone(), card: card.uid.clone(), ..words },
        };
    }
    let Some(me) = me else { return words };
    for token in &place.mine {
        let found = match id_of(token) {
            Some(id) => me.places.get(id).filter(|p| !p.says_nothing()),
            None => me.place(token).or_else(|| me.place_of(token).map(|(_, p)| p)),
        };
        if let Some(found) = found {
            let label = if found.label.trim().is_empty() { token.clone() } else { found.label.trim().to_string() };
            return Shown { name: label, address: found.one_line(), card: String::new(), mine: token.clone(), found: true };
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contacts::{Contact, Labeled};

    fn card(uid: &str, name: &str, addresses: &[(&str, &str)]) -> Contact {
        Contact { uid: uid.into(), name: name.into(), addresses: addresses.iter().map(|(label, value)| Labeled { label: label.to_string(), value: value.to_string() }).collect(), ..Contact::default() }
    }

    /// A card's address round trip: the words whole, the pointer and the
    /// label beside them, read back the same; Sioul's own address of a card
    /// written as the standard URN.
    #[test]
    fn a_card_s_address_is_written_with_its_pointer_and_read_back() {
        let place = Place { contact: "sioul:contact/c-1".into(), address: "work".into(), mine: Vec::new() };
        let line = location_line("Boulangerie des Tilleuls, 3 rue Haute, Lyon", &place, false).unwrap();
        assert!(line.starts_with("LOCATION;ALTREP=\"urn:uuid:c-1\";X-SIOUL-ADR=work;X-SIOUL-WORDS=1c01a7ea:"), "{line}");
        assert!(line.ends_with(":Boulangerie des Tilleuls\\, 3 rue Haute\\, Lyon"), "{line}");
        let read = of_line(&line);
        assert_eq!(read.contact, "urn:uuid:c-1");
        assert_eq!(read.address, "work");
        assert_eq!(read.card_key(), place.card_key());
        assert_eq!(lines::unescape(lines::value(&line)), "Boulangerie des Tilleuls, 3 rue Haute, Lyon");
        // A label with a colon or a semicolon is quoted, never cut.
        let odd = location_line("x", &Place { address: "atelier; 2e".into(), ..place.clone() }, false).unwrap();
        assert_eq!(of_line(&odd).address, "atelier; 2e");
    }

    /// Words alone stay as today: the plain line, nothing read as a pointer;
    /// another program's ALTREP (a web page) is no card and no pointer.
    #[test]
    fn words_alone_and_another_program_s_altrep_are_no_pointer() {
        assert_eq!(location_line("Salle 2", &Place::default(), false).as_deref(), Some("LOCATION:Salle 2"));
        assert_eq!(location_line("  ", &Place::default(), true), None);
        let theirs = "LOCATION;ALTREP=\"https://example.org/room-2\":Salle 2";
        assert!(of_line(theirs).is_empty());
        assert_eq!(plain(theirs), theirs, "another program's line is left as it is");
    }

    /// The person's places: concepts on a task (a label, or a place by id),
    /// the pointer by id on an event; a label is never written as ALTREP.
    #[test]
    fn the_person_s_places_are_concepts_on_a_task_and_a_pointer_on_an_event() {
        let place = Place { mine: vec!["home".into(), "me/Ab3_x".into(), "home".into(), "no way/".into()], ..Place::default() };
        let concepts = concept_lines(&place);
        assert_eq!(concepts.len(), 2, "{concepts:?}");
        assert!(concepts[0].ends_with("sioul/needs/place/home"), "{concepts:?}");
        assert_eq!(concepts.iter().map(|c| mine_of_concept(lines::value(c))).collect::<Vec<_>>(), [Some("home".to_string()), Some("me/Ab3_x".to_string())]);
        assert_eq!(location_line("Chez moi", &place, false).as_deref(), Some("LOCATION:Chez moi"), "a task's own places are concepts, not ALTREP");
        let event = location_line("12 rue des Lilas", &place, true).unwrap();
        assert_eq!(event, "LOCATION;ALTREP=\"sioul:person/me/place/Ab3_x\";X-SIOUL-WORDS=1f5daf43:12 rue des Lilas");
        assert_eq!(of_line(&event).mine, ["me/Ab3_x"]);
        assert_eq!(location_line("x", &Place { mine: vec!["home".into()], ..Place::default() }, true).as_deref(), Some("LOCATION:x"), "a label on an event is resolved by its writer first");
    }

    /// Never both: an address and the person's places keep the address.
    #[test]
    fn an_address_and_the_person_s_places_keep_the_address() {
        let both = Place { mine: vec!["home".into()], contact: "urn:uuid:c-1".into(), address: String::new() };
        assert_eq!(both.tidy(), Place { contact: "urn:uuid:c-1".into(), ..Place::default() });
        assert!(concept_lines(&both).is_empty());
    }

    /// A meeting's guests read the words alone; the pointer goes to the
    /// person's own store as an X-SIOUL-PLACE line, read back as the same place.
    #[test]
    fn a_meeting_s_pointer_goes_aside_and_its_guests_read_the_words() {
        let line = "LOCATION;LANGUAGE=fr;ALTREP=\"urn:uuid:c-1\";X-SIOUL-ADR=home:12 rue des Lilas";
        assert_eq!(plain(line), "LOCATION;LANGUAGE=fr:12 rue des Lilas");
        let aside = aside_line(line).unwrap();
        assert_eq!(aside, "X-SIOUL-PLACE;X-SIOUL-ADR=home;X-SIOUL-WORDS=1f5daf43:urn:uuid:c-1");
        assert_eq!(of_line(&aside), of_line(line));
        let master = vec!["UID:m-1".to_string(), "LOCATION:12 rue des Lilas".to_string(), aside.clone()];
        assert_eq!(of_event_lines(&master).contact, "urn:uuid:c-1");
        assert_eq!(aside_line("LOCATION:12 rue des Lilas"), None);
        // Review 19, R19-6: the organizer moved the meeting, a new LOCATION came in: the pointer
        // aside was written for other words, and is left unread; the new words are shown.
        let moved = vec!["UID:m-1".to_string(), "LOCATION:Salle 4\\, mairie".to_string(), aside];
        assert!(of_event_lines(&moved).is_empty());
    }

    /// Review 19, R19-6: a pointer holds for the words it was written for. Another program
    /// that edits the words and keeps the parameters leaves no pointer (the words are shown,
    /// the old shop's hours never followed); a line marked by hand or before the mark holds.
    #[test]
    fn a_pointer_holds_only_for_its_words() {
        let place = Place { contact: "sioul:contact/c-1".into(), ..Place::default() };
        let line = location_line("3 rue Haute", &place, false).unwrap();
        assert_eq!(of_line(&line).contact, "urn:uuid:c-1");
        // Review 20, R20-9.2: words that read the same once normalized (line ends, a composed
        // accent, runs of spaces) have one mark; other words another.
        assert_eq!(words_mark("Café  du\r\nPort"), words_mark("Cafe\u{301} du\nPort"));
        assert_eq!(words_mark("Café du Port"), words_mark(" Cafe\u{301} du Port "));
        assert_ne!(words_mark("Café du Port"), words_mark("Cafe du Port"));
        assert_eq!(words_mark("Boulangerie, 3 rue Haute"), "e7bbd210", "plain words keep the mark written before");
        let edited = line.replace(":3 rue Haute", ":5 avenue Basse");
        assert!(of_line(&edited).is_empty(), "{edited}");
        assert_eq!(plain(&line), "LOCATION:3 rue Haute", "the mark is the person's filing too: guests never read it");
        assert_eq!(of_line("LOCATION;ALTREP=\"urn:uuid:c-1\":3 rue Haute").contact, "urn:uuid:c-1", "no mark: holds");
        assert_eq!(words_mark("  3 rue Haute "), words_mark("3 rue Haute"));
        assert_eq!(words_mark("3 rue Haute"), "afbe066f", "the same on every device and version");
    }

    /// Through the pointer: the card's present name and address; the
    /// address found by its label after the card changed; a pointer that
    /// finds no card, or no address of its label, gives the words.
    #[test]
    fn the_pointer_reads_the_card_and_falls_back_on_the_words() {
        let place = Place { contact: "urn:uuid:c-1".into(), address: "work".into(), mine: Vec::new() };
        let before = [card("c-1", "Camille", &[("home", "12 rue des Lilas\n69000 Lyon"), ("work", "3 rue Haute\n69001 Lyon")])];
        let shown_now = shown("Camille, 3 rue Haute", &place, &before, None);
        assert_eq!((shown_now.name.as_str(), shown_now.address.as_str(), shown_now.found), ("Camille", "3 rue Haute, 69001 Lyon", true));
        // The card renamed, its work address moved and put first: found by its label.
        let after = [card("c-1", "Camille Renard", &[("work", "8 quai Neuf\n69002 Lyon"), ("home", "12 rue des Lilas\n69000 Lyon")])];
        let moved = shown("Camille, 3 rue Haute", &place, &after, None);
        assert_eq!((moved.name.as_str(), moved.address.as_str()), ("Camille Renard", "8 quai Neuf, 69002 Lyon"));
        // No card: the words written, nothing said.
        let gone = shown("Camille, 3 rue Haute", &place, &[], None);
        assert_eq!((gone.name.as_str(), gone.address.as_str(), gone.found), ("", "Camille, 3 rue Haute", false));
        // The label gone from the card: its name, the words.
        let relabelled = [card("c-1", "Camille", &[("home", "12 rue des Lilas")])];
        let lost = shown("Camille, 3 rue Haute", &place, &relabelled, None);
        assert_eq!((lost.address.as_str(), lost.found), ("Camille, 3 rue Haute", false));
        // Unlabelled: the card's one address.
        let one = [card("c-1", "Boulangerie", &[("", "3 rue Haute")])];
        assert_eq!(shown("x", &Place { address: String::new(), ..place.clone() }, &one, None).address, "3 rue Haute");
    }

    /// The person's place by id finds nothing in another profile: the words.
    #[test]
    fn the_person_s_place_by_id_finds_nothing_in_another_profile() {
        let mut me = crate::persons::Person::default();
        let home = crate::persons::Place { label: "home".into(), lines: vec!["12 rue des Lilas".into()], postcode: "69000".into(), city: "Lyon".into(), ..crate::persons::Place::default() };
        me.places.insert("p1".into(), home);
        let mine = Place { mine: vec![mine_by_id("p1")], ..Place::default() };
        let here = shown("12 rue des Lilas", &mine, &[], Some(&me));
        assert!(here.found && here.address.contains("12 rue des Lilas"), "{here:?}");
        let by_label = shown("", &Place { mine: vec!["home".into()], ..Place::default() }, &[], Some(&me));
        assert_eq!(by_label.name, "home");
        let elsewhere = crate::persons::Person::default();
        let there = shown("12 rue des Lilas, Lyon", &mine, &[], Some(&elsewhere));
        assert_eq!((there.address.as_str(), there.found), ("12 rue des Lilas, Lyon", false));
    }
}
