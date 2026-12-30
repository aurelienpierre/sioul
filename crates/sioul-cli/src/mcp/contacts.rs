// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A contact card, every field (the standing rule of 12 December 2026;
//! docs/mcp.md, "Every field"): `get_contact` gives the whole card in
//! `fields`, as its table says (`sioul_core::fields`, "contact");
//! `add_contact` and `update_contact` take a `fields` object merged over it
//! (RFC 7396), each field written as the window writes a card: the form's
//! change (`contacts::apply`, every line it does not change kept byte for
//! byte, another program's among them), its hours through the card's writer
//! for hours (`contacts::with_hours`), the mark of an organisation's card
//! (`contacts::as_office`), another address book through the move journal,
//! as the card's chooser moves it. Said in the window with Undo; the next
//! sync sends the card to its server (CardDAV), as for a card changed in
//! the window.
//!
//! A card kept from agents (a closed project's client, or tied to one; any
//! card while things outside projects are closed) is refused by its address,
//! never named. A card in an address book that can only be read is never
//! written. The window never writes a card's picture: it is read, never
//! written here either.

use super::access;
use super::fields::{changed, default_of, read};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::consent::Consent;
use sioul_core::contacts::{self, Contact, ContactEdit, Labeled, NameParts};
use sioul_core::fields::{self as table, Access};
use sioul_core::links::{self, Loaded};
use sioul_core::opening::{self, CardHours, Hours};
use sioul_core::persons::Persons;
use sioul_core::vdir::{self, Collection, Kind};
use std::path::{Path, PathBuf};

/// A card found for an agent: what the window shows of it, its file, its address book, its text.
struct Card {
    contact: Contact,
    path: PathBuf,
    book: Collection,
    text: String,
}

/// The address book a card's file is in.
fn book_of(path: &Path) -> Option<Collection> {
    vdir::collections(Kind::Contacts).into_iter().find(|b| path.parent() == Some(b.dir.as_path()))
}

/// A card by its address (`sioul:contact/<UID>`, `urn:uuid:<UID>`) or its
/// UID; refused, never named, when it is kept from agents.
fn find(loaded: &Loaded, consent: &Consent, wanted: &str) -> Result<Card, String> {
    let wanted = wanted.trim();
    let uri = if wanted.starts_with("sioul:contact/") || wanted.to_ascii_lowercase().starts_with("urn:") { wanted.to_string() } else { links::contact_uri(wanted) };
    let gone = || format!("No contact “{}” here: search_contacts gives contacts' addresses (sioul:contact/…).", one_line(wanted));
    let contact = contacts::card_named(&loaded.contacts, &uri).cloned().ok_or_else(gone)?;
    if !consent.allows(&links::contact_uri(&contact.uid)) {
        return Err(access::kept("This contact"));
    }
    let path = PathBuf::from(&contact.key);
    let book = book_of(&path).ok_or_else(gone)?;
    let text = crate::files::read_to_string(&path).map_err(|_| gone())?;
    Ok(Card { contact, path, book, text })
}

/// Whether the card's file, read now (`text`, what the write's `based` holds), says otherwise
/// than the card `Loaded::read` parsed a moment before (`read`): another device's change synced
/// in between, which a write built from `read` would put back (review 83 R83-6). A text that
/// reads as no card says nothing here.
pub(super) fn changed_since_read(path: &Path, text: &str, book: &Collection, read: &Contact) -> bool {
    contacts::of_text(path, text, book).is_some_and(|now| now != *read)
}

/// A card's form as the window's form reads it: its name and every part of
/// it, its categories and its address book, said.
fn edit_of(contact: &Contact) -> ContactEdit {
    ContactEdit {
        name: contact.name.clone(),
        emails: contact.emails.clone(),
        phones: contact.phones.clone(),
        org: contact.org.clone(),
        title: contact.title.clone(),
        addresses: contact.addresses.clone(),
        birthday: contact.birthday.clone(),
        notes: contact.notes.clone(),
        urls: contact.urls.clone(),
        categories: Some(contact.categories.clone()),
        parts: Some(NameParts { prefix: contact.prefix.clone(), given: contact.given.clone(), family: contact.family.clone(), suffix: contact.suffix.clone(), additional: Some(contact.additional.clone()) }),
        book: Some(contact.place.clone()),
        geo: Some(contact.geo.clone()),
        busy_urls: Some(contact.busy_urls.clone()),
        calendar_urls: Some(contact.calendar_urls.clone()),
    }
}

/// A card's calendar addresses as an agent reads them: each by its domain
/// alone while sign-in links are masked (an address by link is a key to what
/// it shows), whole once the person opened them (Settings ▸ AI agents).
fn addresses_shown(list: &[String], mask: super::mask::Mask) -> Vec<String> {
    if mask.numbers { list.iter().map(|u| contacts::address_domain(u)).collect() } else { list.to_vec() }
}

/// The calendar addresses an agent asks for a card (`key`: busy_urls or
/// calendar_urls), checked before anything is written: each one it read by
/// its domain alone is the card's own address again (one for one, in order);
/// a new one is a calendar's address (https or webcal), and never the
/// address of one of your own agendas or mirrors: an agent never shares your
/// availability by writing it into someone's card.
fn addresses_asked(s: &Session, key: &str, given: &[String], was: &[String]) -> Result<Vec<String>, String> {
    let mut used: Vec<usize> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    let mut new: Vec<String> = Vec::new();
    for url in given.iter().map(|u| one_line(u.trim()).trim().to_string()).filter(|u| !u.is_empty()) {
        if let Some(i) = (0..was.len()).find(|i| !used.contains(i) && (was[*i] == url || contacts::address_domain(&was[*i]) == url)) {
            used.push(i);
            out.push(was[i].clone());
            continue;
        }
        if !contacts::calendar_address_reads(&url) {
            return Err(format!("“{key}” holds calendars' addresses (https://… or webcal://…), as get_contact gives them; not “{url}”."));
        }
        new.push(url.clone());
        out.push(url);
    }
    // Any change of a card's calendar lines gives or takes a calendar from whoever reads the card: the
    // special permission « Share your availabilities » first (review 29 R29-4 as corrected).
    if out != was && !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::ShareAvailability) {
        return Err(super::sections::AVAILABILITY_CARD_CLOSED.into());
    }
    if !new.is_empty() {
        let collections = vdir::collections(Kind::Calendars);
        let addresses = sioul_core::agendas::addresses(&collections, &s.config);
        let own: Vec<String> = sioul_core::agendas::all(&s.config).into_iter().filter(|a| a.mirror || (a.whose == sioul_core::agendas::Whose::Yours && !a.read_only())).filter_map(|a| addresses.get(&a.id).map(|u| contacts::address_key(u))).collect();
        if let Some(url) = new.iter().find(|u| own.contains(&contacts::address_key(u))) {
            return Err(format!("“{key}”: {} is one of your own agendas; an agent never writes your own agenda's address into a card, which would share your time. Nothing was changed.", contacts::address_domain(url)));
        }
    }
    Ok(out)
}

/// The lines a card's fields are read from, or that Sioul writes itself:
/// every other line is given as it is (`other_lines`).
const READ_LINES: &[&str] = &["BEGIN", "END", "VERSION", "PRODID", "REV", "UID", "FN", "N", "EMAIL", "TEL", "ORG", "TITLE", "ADR", "BDAY", "NOTE", "URL", "CATEGORIES", "PHOTO", "KIND", "X-ABSHOWAS", "GEO", "FBURL", "CALURI", opening::OPEN, opening::PHONE, opening::NOTE, opening::OTHER, opening::CLOSED];

/// The card's other lines as written (another program's, vCard 4.0's
/// GENDER or RELATED…), its picture's left out: kept byte for byte by every write.
fn other_lines(text: &str) -> Vec<String> {
    sioul_core::lines::unfold(text).into_iter().filter(|l| !l.trim().is_empty() && !READ_LINES.contains(&sioul_core::lines::raw_name(l).as_str())).collect()
}

/// A card's whole record, as agents read it (`get_contact`'s `fields`): its
/// form's fields (`ContactEdit`, its notes masked as any text), then the
/// facts beside them (`sioul_core::fields`, "contact"): the persons it is
/// among those open to agents; masked as every answer goes out, so that
/// what an agent gives back is compared with what it read.
fn record(s: &Session, store: &Persons, card: &Card) -> Map<String, Value> {
    records(s, store, card).0
}

/// A card's record as agents read it (`record`), and the same with nothing
/// masked: a field, or an entry of it, given back as it was read is the
/// card's own (`fields::unmasked`, review 82), never the mask's words.
fn records(s: &Session, store: &Persons, card: &Card) -> (Map<String, Value>, Map<String, Value>) {
    let real = unmasked_record(s, store, card);
    let mut shown = real.clone();
    if let Some(notes) = real.get("notes").and_then(Value::as_str) {
        shown.insert("notes".into(), json!(super::items::masked_notes(s, notes)));
    }
    let mask = super::mask::of(s);
    let mut shown = match super::mask::json_as(Value::Object(shown), mask) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    shown.insert("busy_urls".into(), json!(addresses_shown(&card.contact.busy_urls, mask)));
    shown.insert("calendar_urls".into(), json!(addresses_shown(&card.contact.calendar_urls, mask)));
    (shown, real)
}

/// A card's whole record, nothing masked (`records`).
fn unmasked_record(s: &Session, store: &Persons, card: &Card) -> Map<String, Value> {
    let edit = edit_of(&card.contact);
    let mut record = match serde_json::to_value(&edit) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    // Each e-mail, number and address with what it was read as (`was`, `at`, `of`, `was_label`, as
    // the card's side card reads them): given back with a value changed, that line's value alone is
    // rewritten (`update_contact`, review 68 R68-4).
    let read = contacts::card_fields(&card.text);
    for field in ["emails", "phones", "addresses"] {
        if let Some(entries) = read.get(field) {
            record.insert(field.into(), entries.clone());
        }
    }
    let contact = &card.contact;
    for field in table::table("contact").unwrap_or_default().into_iter().filter(|f| !f.in_form && f.access != Access::Internal) {
        let value = match field.name.as_str() {
            "uid" => json!(contact.uid),
            "book_name" => json!(card.book.label(&s.config, &s.tr)),
            "read_only" => json!(card.book.read_only),
            "photo" => json!(contact.photo),
            "photo_web" => json!(contact.photo_web),
            "hours" => json!(contact.hours),
            "kind" => json!(contact.card),
            "changed" => json!(contact.changed),
            "persons" => json!(store.persons.iter().filter(|p| p.agents && p.cards.iter().any(|c| c.trim() == contact.uid.trim())).map(|p| sioul_core::persons::uri(&p.id)).collect::<Vec<_>>()),
            "other_lines" => json!(other_lines(&card.text)),
            _ => default_of(&field.shape),
        };
        record.insert(field.name, value);
    }
    record.insert("busy_urls".into(), json!(contact.busy_urls));
    record.insert("calendar_urls".into(), json!(contact.calendar_urls));
    record
}

/// What a card's `fields` ask: its form as merged (`ContactEdit`), its
/// hours, the mark of an organisation's card, another address book.
#[derive(Default)]
struct Asked {
    edit: Option<ContactEdit>,
    hours: Option<CardHours>,
    office: bool,
    /// The mark of an organisation's card taken off (`contacts::not_office`), as the card's ✕ takes it.
    unmark: bool,
    book: Option<String>,
}

impl Asked {
    fn is_empty(&self) -> bool {
        self.edit.is_none() && self.hours.is_none() && !self.office && !self.unmark && self.book.is_none()
    }
}

/// A birthday as a card writes it: "1984-05-12", "--05-12" without the year, or "".
fn birthday_reads(text: &str) -> bool {
    let text = text.trim();
    text.is_empty() || text.parse::<jiff::civil::Date>().is_ok() || text.strip_prefix("--").is_some_and(|day| day.len() == 5 && format!("2000-{day}").parse::<jiff::civil::Date>().is_ok())
}

/// An entry given with what `get_contact` read it as (`was`, `at`, `of`, `was_label`), its label
/// and its value tidied as `tidied` tidies them, every other key kept: `contacts::with_field`
/// pairs it with its line. Anything but an object with a value in words as given.
fn entry_tidied(entry: &Value, lines: bool) -> Value {
    let Some(given) = entry.as_object() else { return entry.clone() };
    let Some(value) = given.get("value").and_then(Value::as_str) else { return entry.clone() };
    let value = if lines { super::tools::text_lines(value).trim().to_string() } else { one_line(value.trim()).trim().to_string() };
    let label = one_line(given.get("label").and_then(Value::as_str).unwrap_or_default().trim()).trim().to_string();
    let mut out = given.clone();
    out.insert("label".into(), json!(label));
    out.insert("value".into(), json!(value));
    Value::Object(out)
}

/// The card's text with the e-mails, numbers and addresses `given` with what `get_contact` read
/// them as (`was`…): each value changed rewrites its own line's value alone, its TYPE words,
/// PREF, group, parameters and an address's parts kept, as the card writes it
/// (`contacts::with_field`, review 68 R68-4); `edit` then says them as the card now reads them,
/// so that its own write (`contacts::apply`) leaves them. A list read before another device
/// changed those lines is refused, nothing written. A list given without them is `apply`'s, by
/// value, as before.
fn with_entries(s: &Session, text: String, edit: &mut ContactEdit, given: &Map<String, Value>) -> Result<String, String> {
    let mut text = text;
    for field in ["emails", "phones", "addresses"] {
        let Some(Value::Array(entries)) = given.get(field) else { continue };
        if !entries.iter().any(|e| e.get(contacts::WAS).is_some()) {
            continue;
        }
        let sent = Value::Array(entries.iter().map(|e| entry_tidied(e, field == "addresses")).collect());
        match contacts::with_field(&text, field, &sent) {
            Ok(Some(written)) => text = written,
            Ok(None) => {}
            Err(problem) if problem == contacts::CHANGED_SINCE => return Err(format!("{} Nothing was written: read it again with get_contact.", s.tr.text(contacts::CHANGED_SINCE, None))),
            Err(problem) => return Err(problem),
        }
        let now = contacts::edit_of(&text);
        match field {
            "emails" => edit.emails = now.emails,
            "phones" => edit.phones = now.phones,
            _ => edit.addresses = now.addresses,
        }
    }
    Ok(text)
}

/// Labelled values as a card keeps them: each on one line (an address on
/// its lines), its label on one line, an empty value gone.
fn tidied(list: &[Labeled], lines: bool) -> Vec<Labeled> {
    list.iter()
        .map(|l| Labeled { label: one_line(l.label.trim()).trim().to_string(), value: if lines { super::tools::text_lines(&l.value).trim().to_string() } else { one_line(l.value.trim()).trim().to_string() } })
        .filter(|l| !l.value.is_empty())
        .collect()
}

/// The hours asked (`hours`, merged over the card's as read), checked as
/// the card's lines can hold them, a second line's text joined to the free
/// line, as the window's hours form saves them (`CardHours::folded`).
fn hours_asked(was: Option<&Value>, value: &Value) -> Result<CardHours, String> {
    let merged = table::merged(was.unwrap_or(&Value::Null), value);
    let given: CardHours = if merged.is_null() { CardHours::default() } else { read("hours", &merged)? };
    let set = |hours: Option<Hours>, name: &str| -> Result<Option<Hours>, String> {
        let Some(hours) = hours else { return Ok(None) };
        let value = one_line(hours.value.trim()).trim().to_string();
        if value.chars().count() > opening::MOST_HOURS {
            return Err(format!("“hours.{name}.value” holds at most {} characters, in OpenStreetMap's syntax (Mo-Fr 09:00-12:00; PH off).", opening::MOST_HOURS));
        }
        let checked = hours.checked.trim().to_string();
        if !checked.is_empty() && checked.parse::<jiff::civil::Date>().is_err() {
            return Err(format!("“hours.{name}.checked” is the day they were checked, as 2026-11-20, or \"\"; not “{}”.", one_line(&checked)));
        }
        // The source's own day and its reference of the record (15 December 2026): a day, and letters, digits and hyphens.
        let updated = hours.updated.trim().to_string();
        if !updated.is_empty() && updated.parse::<jiff::civil::Date>().is_err() {
            return Err(format!("“hours.{name}.updated” is the day the source last changed them, as 2025-08-05, or \"\"; not “{}”.", one_line(&updated)));
        }
        let reference = hours.reference.trim().to_string();
        if !reference.is_empty() && sioul_core::hourslookup::reference_of(&reference).is_none() {
            return Err(format!("“hours.{name}.reference” is the source's reference of its record (letters, digits and hyphens, as the directory's id), or \"\"; not “{}”.", one_line(&reference)));
        }
        let page = hours.page.trim().to_string();
        if !page.is_empty() && !opening::web_page(&page) {
            return Err(format!("“hours.{name}.page” is the record's page on its source's site, an https address on one line, or \"\"; not “{}”.", one_line(&page)));
        }
        Ok(Some(Hours { value, source: one_line(hours.source.trim()).trim().to_string(), checked, holidays_open: hours.holidays_open, updated, reference, page }).filter(|h| !h.value.is_empty()))
    };
    let note = one_line(given.note.trim()).trim().to_string();
    if note.chars().count() > opening::MOST_NOTE {
        return Err(format!("“hours.note” holds at most {} characters.", opening::MOST_NOTE));
    }
    if given.closed.len() > opening::MOST_CLOSED {
        return Err(format!("“hours.closed” holds at most {} closures: leave out those that are over.", opening::MOST_CLOSED));
    }
    Ok(CardHours { open: set(given.open, "open")?, phone: set(given.phone, "phone")?, note, other: set(given.other, "other")?, closed: opening::closures(given.closed), extra: given.extra }.folded())
}

/// What a card's `fields` ask (`given`, over `record` as the agent read it,
/// or none for a new card): the form's fields merged over `base` and checked
/// as the window's form checks them; `hours`, `kind` and `book` apart.
fn asked(s: &Session, record: &Map<String, Value>, base: &ContactEdit, given: &Map<String, Value>, new: bool) -> Result<Asked, String> {
    let changed = changed("contact", record, given)?;
    let mut patch = Map::new();
    let mut out = Asked::default();
    for (key, value) in &changed {
        match key.as_str() {
            "hours" => out.hours = Some(hours_asked(record.get("hours"), value)?),
            "kind" => match value.as_str().map(str::trim) {
                Some("org") => out.office = true,
                // A new card says neither, or a person's: nothing to mark.
                Some("" | "person") | None if new => {}
                // The mark taken off, as the card's ✕ takes it (card-unity step 13e).
                Some("" | "person") | None => out.unmark = true,
                _ => return Err("“kind” is written “org”, as the window's “This is an office, a shop or a practice” marks a card, or \"\" to take that mark off.".into()),
            },
            "book" => {
                let place = value.as_str().map(str::trim).filter(|p| !p.is_empty()).ok_or("“book” is an address book, as account/id (get_contact gives a card's).")?;
                out.book = Some(place.to_string());
            }
            "busy_urls" | "calendar_urls" => {
                let list: Vec<String> = if value.is_null() { Vec::new() } else { serde_json::from_value(value.clone()).map_err(|_| format!("“{key}” is a list of calendars' addresses (https://…), or [] for none."))? };
                let was = if key == "busy_urls" { &base.busy_urls } else { &base.calendar_urls };
                patch.insert(key.clone(), json!(addresses_asked(s, key, &list, was.as_deref().unwrap_or_default())?));
            }
            _ => {
                patch.insert(key.clone(), value.clone());
            }
        }
    }
    if !patch.is_empty() {
        let mut next: ContactEdit = super::fields::over(&serde_json::to_value(base).map_err(|e| e.to_string())?, &patch)?;
        next.name = one_line(next.name.trim()).trim().to_string();
        next.org = one_line(next.org.trim()).trim().to_string();
        next.title = one_line(next.title.trim()).trim().to_string();
        next.birthday = one_line(next.birthday.trim()).trim().to_string();
        if !birthday_reads(&next.birthday) {
            return Err(format!("“birthday” is a day, as 1984-05-12, or --05-12 without the year, or \"\"; not “{}”.", one_line(&next.birthday)));
        }
        // Its point: two numbers that read as one on the globe, or "" to take it off (places design §2.1).
        if let Some(geo) = next.geo.as_mut() {
            *geo = one_line(geo.trim()).trim().to_string();
            match contacts::geo_of_value(geo) {
                Some((lat, lon)) => *geo = sioul_core::agenda::geo_value(lat, lon),
                None if geo.is_empty() => {}
                None => return Err(format!("“geo” is a point, latitude then longitude, as \"48.8566;2.3522\" (or geo:48.8566,2.3522), or \"\" for none; not “{}”.", one_line(geo))),
            }
        }
        next.notes = super::tools::text_lines(&next.notes).trim_end().to_string();
        (next.emails, next.phones, next.addresses) = (tidied(&next.emails, false), tidied(&next.phones, false), tidied(&next.addresses, true));
        next.urls = next.urls.iter().map(|u| one_line(u.trim()).trim().to_string()).filter(|u| !u.is_empty()).collect();
        next.categories = next.categories.map(|list| list.iter().map(|c| one_line(c.trim()).trim().to_string()).filter(|c| !c.is_empty()).collect());
        if let Some(parts) = next.parts.as_mut() {
            for part in [&mut parts.prefix, &mut parts.given, &mut parts.family, &mut parts.suffix] {
                *part = one_line(part.trim()).trim().to_string();
            }
            parts.additional = parts.additional.as_ref().map(|a| one_line(a.trim()).trim().to_string());
        }
        if next.name_or_parts().is_empty() && next.emails.is_empty() {
            return Err(s.tr.text("contact-no-name", None));
        }
        out.edit = Some(next);
    }
    Ok(out)
}

/// The address book with this place ("account/id") that takes a card: refused in words when it is gone or cannot.
fn book_named(s: &Session, place: &str) -> Result<Collection, String> {
    contacts::book_to_write(place).map_err(|refused| match refused {
        contacts::BookRefused::Gone => s.tr.text("contact-book-gone", None),
        contacts::BookRefused::Closed(book) => s.say("contact-book-closed", &[("book", book.label(&s.config, &s.tr))]),
    })
}

/// A card's text with its hours and its mark as asked, over `text`.
fn with_hours_and_mark(text: String, asked: &Asked) -> String {
    let text = match &asked.hours {
        Some(hours) => contacts::with_hours(&text, hours).unwrap_or(text),
        None => text,
    };
    if asked.office {
        contacts::as_office(&text).unwrap_or(text)
    } else if asked.unmark {
        contacts::not_office(&text).unwrap_or(text)
    } else {
        text
    }
}

/// A labelled value on one line of the answer's text: an address's lines joined.
fn labelled(value: &Labeled) -> String {
    value.value.replace('\n', ", ")
}

/// `add_contact` with `from_place`: the place's card (`hourslookup::place_card`:
/// an organisation's, its point, its hours from OpenStreetMap with their
/// reference), in the book `fields.book` names, else the one new contacts go
/// into; the card already holding it (« Déjà dans vos contacts », `known`, one
/// the agent may see) given back and nothing written. Only `book` may be
/// given beside it: the rest is changed after, with update_contact.
fn add_place(s: &Session, args: &Args, loaded: &Loaded, consent: &Consent, place: &sioul_core::hourslookup::PlaceFound) -> Result<Answer, String> {
    let given = super::fields::given(args)?.unwrap_or_default();
    if let Some(other) = given.keys().find(|k| k.as_str() != "book") {
        return Err(format!("With “from_place”, “fields” takes “book” alone, not “{other}”: change the card after, with update_contact."));
    }
    if !place.known.is_empty() && find(loaded, consent, &place.known).is_ok() {
        let uid = place.known.clone();
        return Ok(Answer { text: format!("Already in the contacts: {}; nothing written.", links::contact_uri(&uid)), data: json!({ "uri": links::contact_uri(&uid), "uid": uid, "changed": false, "sent": false }) });
    }
    let writable: Vec<String> = contacts::writable_books().iter().map(|b| format!("{}/{}", b.account, b.id)).collect();
    let place_of_book = match given.get("book").and_then(Value::as_str).map(str::trim).filter(|b| !b.is_empty()) {
        Some(book) => book.to_string(),
        None => contacts::book_for_new(&writable, &[], "", s.config.contacts.book.as_deref().unwrap_or_default()).ok_or_else(|| s.tr.text("dav-no-book", None))?,
    };
    let book = book_named(s, &place_of_book)?;
    // The card is made from the map's own answer of today, found by its reference (review 21,
    // R21-10): hours said to come from OpenStreetMap never come from what an agent typed.
    let Some(mut place) = sioul_sync::hours::kept_place(&place.found.reference) else {
        return Err("“from_place” takes a place find_places answered today, by its “reference”: search for it first.".into());
    };
    place.known = String::new();
    let place = &place;
    let uid = sioul_core::vdir::new_name();
    let text = sioul_core::hourslookup::place_card(place, &uid, sioul_core::zone::now().date());
    let path = book.dir.join(format!("{uid}.vcf"));
    let change = sioul_core::composed::Change { made: vec![(path, text)], ..sioul_core::composed::Change::default() };
    let files = change.write()?;
    let line = s.say("agent-contact-made", &[("name", one_line(&place.found.name))]);
    super::items::say_in_window(line.clone(), files);
    Ok(Answer { text: format!("{line} Its hours come from OpenStreetMap (© OpenStreetMap contributors). Sioul's window says so, with Undo; the next sync sends it."), data: json!({ "uri": links::contact_uri(&uid), "uid": uid, "book": place_of_book, "changed": true, "sent": false }) })
}

/// `find_places` (places §8): places found on the map at the agent's
/// request, one question to the map's search service, only “what” and
/// “where” sent (the person's home town when “where” is unsaid, never its
/// street); the cards already holding one named among those the agent may
/// see. Nothing written.
pub fn find_places(s: &Session, args: &Args) -> Result<Answer, String> {
    let what = args.needed_line("what")?;
    let at = match args.line("where")? {
        Some(town) if !town.trim().is_empty() => town,
        _ => sioul_core::persons::Persons::load(&Persons::default_path()).me.places_in_order().first().map(|p| p.city.trim().to_string()).unwrap_or_default(),
    };
    let search = sioul_core::hourslookup::PlaceSearch { what, r#where: at };
    if search.query().is_none() {
        return Err("“what” is a name or a kind of place, not empty.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let seen: Vec<sioul_core::contacts::Contact> = loaded.contacts.iter().filter(|c| find(&loaded, &consent, &c.uid).is_ok()).cloned().collect();
    let language = s.tr.text("qt-locale", None).replace('_', "-");
    let found = sioul_sync::hours::find_places_for_agent(&search, &language, &seen).map_err(|e| format!("The map's search service was not asked or did not answer: {}", e.detail()))?;
    let lines: Vec<String> = found.iter().map(|p| {
        let open = if p.found.hours.is_empty() { "no hours there".to_string() } else { format!("hours {}", p.found.hours) };
        let known = if p.known.is_empty() { String::new() } else { format!(" (already in the contacts: sioul:contact/{})", p.known) };
        format!("{} · {} · {open}{known}", p.found.name, p.found.address.replace('\n', ", "))
    }).collect();
    let text = if lines.is_empty() { "Nothing found.".to_string() } else { lines.join("\n") };
    Ok(Answer { text, data: json!({ "places": found, "credit": "© OpenStreetMap contributors (ODbL)" }) })
}

/// `look_up_hours` (decided 15 December 2026, point 16): an office's hours
/// looked up in the State's directory at the agent's request, as a press of
/// "Look up" would, whatever the automatic switch says: for a card (an
/// organisation's, never a person's; one kept from agents refused, never
/// named), or for a type of service and a town (or the person's own commune).
/// Only a type of service and a commune's code are sent, or the reference of
/// a record the card holds; OpenStreetMap only when `map` is asked, for a
/// card, under its turn. Today's answer in this device's book serves; a new
/// one is kept there, as the rules' own lookups are. Nothing is written on a
/// card: `update_contact` writes the hours an agent chooses, with their
/// source, their days and the reference.
pub fn look_up_hours(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::publicservices::{self, Book, Home, Lookup, Question};
    let today = sioul_core::zone::now().date();
    let all = sioul_core::communes::all();
    let home = Home::at(&Persons::default_path());
    let words = sioul_core::words::Words::of(&s.config).offices.clone();
    let mut card: Option<Card> = None;
    let question = match args.line("contact")? {
        Some(wanted) => {
            let loaded = Loaded::read(&s.config);
            let consent = access::of(s, &loaded);
            let found = find(&loaded, &consent, &wanted)?;
            let question = {
                let c = &found.contact;
                if c.card != "org" && c.hours.is_empty() {
                    return Err("look_up_hours looks up an organisation's card alone, never a person's: update_contact sets “kind” to “org” on an office's card.".into());
                }
                let reference = c.hours.open.as_ref().filter(|h| h.from_directory()).map(|h| h.reference.clone()).unwrap_or_default();
                let spotted = publicservices::spot_in(&words, &[c.org.as_str(), c.name.as_str()]);
                let places: Vec<&str> = c.addresses.iter().map(|a| a.value.as_str()).collect();
                publicservices::question_for(spotted.as_ref(), &reference, &places, home.as_ref(), &all)
            };
            card = Some(found);
            question
        }
        None => {
            let said = args.needed_line("kind")?;
            // The directory's own type ("caf"), or words that name one ("la CAF").
            let code = said.trim();
            let is_code = !code.is_empty() && code.chars().all(|c| c.is_ascii_lowercase() || c == '_');
            let kind = if is_code {
                code.to_string()
            } else {
                publicservices::spot(&words, &said).map(|spotted| spotted.kind).ok_or_else(|| format!("“kind” is the directory's type of service (mairie, caf, cpam, france_travail, prefecture, sip…), or words that name one in the country's words; not “{}”.", one_line(&said)))?
            };
            let town = args.line("town")?.unwrap_or_default();
            let postcode = args.line("postcode")?.unwrap_or_default();
            let communes: Vec<&sioul_core::communes::Commune> = match (town.trim().is_empty(), postcode.trim().is_empty()) {
                (true, true) => home.as_ref().and_then(|h| h.commune(&all)).into_iter().collect(),
                (_, false) => sioul_core::communes::of_postcode(&all, postcode.trim(), Some(town.trim()).filter(|t| !t.is_empty())),
                (false, true) => sioul_core::communes::named(&all, town.trim(), None, home.as_ref().and_then(|h| h.commune(&all)).map(|c| c.department())),
            };
            match communes.as_slice() {
                [one] => Question::serving(&kind, &one.code),
                [] => return Err("No commune of that name or postal code: give “town” as the commune is named, or its “postcode”; with neither, the person's own commune (the You page's home).".into()),
                _ => return Err(format!("Several communes bear that name ({}): give its “postcode” too.", communes.iter().map(|c| format!("{} {}", c.postcodes.first().cloned().unwrap_or_default(), c.name)).collect::<Vec<_>>().join("; "))),
            }
        }
    };
    let question = question.ok_or("No commune to ask for: the card names no town Sioul knows, has no postal code, and the person's home is not on the You page. Give “kind” and “town” instead.")?;
    let path = Book::path();
    let mut found = match publicservices::look(&path, &question, today, 0, false) {
        Lookup::Found(found) => found,
        Lookup::Waiting => {
            let found = sioul_sync::hours::ask(&question).map_err(|e| format!("The State's directory did not answer: {e}"))?;
            // Kept in this device's book, as the rules' own lookups are: a cache of the directory's answers.
            sioul_core::filelock::with_lock_or_unlocked(&path, || {
                let mut book = Book::load(&path);
                book.answered(&question, found.clone(), today);
                let _ = book.save(&path);
            });
            found
        }
    };
    let mut failed = Vec::new();
    if args.flag("map")? {
        match card.as_ref().and_then(|c| sioul_core::hourslookup::Asked::of(&c.contact, true)) {
            Some(asked) => match sioul_sync::hours::map_for_agent(&asked, &s.tr.text("qt-locale", None).replace('_', "-")) {
                Ok(more) => found.extend(more),
                Err(e) => failed.push(format!("OpenStreetMap did not answer: {e}")),
            },
            None => failed.push("OpenStreetMap is asked for a card alone (“contact”).".to_string()),
        }
    }
    let mut lines = vec![format!("Sent to the State's directory: {} (a type of service and a commune's code, or a record's reference; nothing else).", question.sent())];
    if found.is_empty() {
        lines.push("    Nothing found.".into());
    }
    for f in &found {
        let source = if f.source == opening::DIRECTORY { "State's directory (Service-Public.gouv.fr / DILA)" } else { "OpenStreetMap" };
        let hours = if f.hours.is_empty() { "no hours it gives Sioul can count".to_string() } else { f.hours.clone() };
        let mut line = format!("    {}: {hours}; {source}", f.name);
        if !f.updated.is_empty() {
            line.push_str(&format!(", changed there on {}", f.updated));
        }
        if !f.reference.is_empty() {
            line.push_str(&format!(", reference {}", f.reference));
        }
        if !f.note.is_empty() {
            line.push_str(&format!("; it says: {}", f.note));
        }
        lines.push(line);
    }
    lines.extend(failed.iter().cloned());
    lines.push("Nothing is written: update_contact writes the hours chosen in “hours” (open, or other beside hours the person typed), with source, checked, updated and reference.".into());
    Ok(Answer {
        text: lines.iter().map(|l| one_line(l)).collect::<Vec<_>>().join("\n"),
        data: json!({ "sent": question.sent(), "question": question, "found": found, "failed": failed, "contact": card.as_ref().map(|c| links::contact_uri(&c.contact.uid)) }),
    })
}

pub fn get_contact(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let card = find(&loaded, &consent, &args.needed("contact")?)?;
    let store = super::profile::store(s);
    let fields = record(s, &store, &card);
    let c = &card.contact;
    let uri = links::contact_uri(&c.uid);
    let about: Vec<&str> = [c.org.as_str(), c.title.as_str()].into_iter().filter(|t| !t.is_empty()).collect();
    let mut lines = vec![if about.is_empty() { c.name.clone() } else { format!("{} · {}", c.name, about.join(", ")) }];
    for value in c.emails.iter().chain(&c.phones).chain(&c.addresses) {
        let said = labelled(value);
        lines.push(format!("    {said}{}", if value.label.is_empty() { String::new() } else { format!(" ({})", value.label) }));
    }
    if !c.birthday.is_empty() {
        lines.push(format!("    birthday {}", c.birthday));
    }
    if !c.categories.is_empty() {
        lines.push(format!("    groups: {}", c.categories.join(", ")));
    }
    lines.push(format!("    in {}{}", card.book.label(&s.config, &s.tr), if card.book.read_only { " (read only)" } else { "" }));
    lines.push(format!("    <{uri}>  (groups gives its other fields)"));
    Ok(Answer { text: lines.iter().map(|l| one_line(l)).collect::<Vec<_>>().join("\n"), data: json!({ "uri": uri, "fields": fields }) })
}

pub fn update_contact(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let card = find(&loaded, &consent, &args.needed("contact")?)?;
    let given = super::fields::given(args)?.ok_or("“fields” is needed: the fields to change, as get_contact gives them in its own “fields”.")?;
    // The edit is built from the card `Loaded::read` parsed; the write goes over `card.text`, read
    // after it: refused when they differ, nothing written (review 83 R83-6).
    if changed_since_read(&card.path, &card.text, &card.book, &card.contact) {
        return Err(format!("{} Nothing was written: read it again with get_contact.", s.tr.text(contacts::CHANGED_SINCE, None)));
    }
    let store = super::profile::store(s);
    // Each field, or entry of it, given back as get_contact read it, masked: the card's own (review 82).
    let (shown, real) = records(s, &store, &card);
    let given = given.iter().map(|(key, value)| Ok((key.clone(), super::fields::unmasked(key, value, shown.get(key), real.get(key))?))).collect::<Result<Map<String, Value>, String>>()?;
    let asked = asked(s, &real, &edit_of(&card.contact), &given, false)?;
    let uri = links::contact_uri(&card.contact.uid);
    let unchanged = || Ok(Answer { text: "Nothing changed: the card already says so.".into(), data: json!({ "uri": uri, "changed": false }) });
    if asked.is_empty() {
        return unchanged();
    }
    if card.book.read_only || vdir::address_book_read_only(&card.path) == Some(true) {
        return Err(s.tr.text("contact-read-only", None));
    }
    // Web addresses and categories, written whole by value, given with the lists as get_contact
    // read them (`was`): refused when the text the write goes over no longer says them, nothing
    // written, as the window's card refuses them (`contacts::list_changed`, review 72 R72-N1).
    // Compared as get_contact gave them, masked alike, and only the lists `fields` writes (review
    // 80 R80-6). Without `was`: by value, as before.
    if let Some(was) = args.raw("was").filter(|w| !w.is_null()) {
        let was = was.as_object().ok_or("“was” is {urls, categories}: the lists as get_contact gave them.")?;
        let mask = super::mask::of(s);
        for (field, read) in was {
            if !matches!(field.as_str(), "urls" | "categories") {
                return Err(format!("“was” takes “urls” and “categories”, not “{}”.", one_line(field)));
            }
            if !given.contains_key(field.as_str()) {
                continue;
            }
            if contacts::list_changed_shown(&card.text, field, read, |line| super::mask::text_as(line, mask)) {
                return Err(format!("{} Nothing was written: read it again with get_contact.", s.tr.text(contacts::CHANGED_SINCE, None)));
            }
        }
    }
    let name = asked.edit.as_ref().map_or_else(|| card.contact.name.clone(), ContactEdit::name_or_parts);
    // The card's text, each part as the window writes it: its e-mails, numbers and addresses given
    // with what they were read as, line by line as the card writes them (`with_entries`).
    let text = match &asked.edit {
        Some(edit) => {
            let mut edit = edit.clone();
            let text = with_entries(s, card.text.clone(), &mut edit, &given)?;
            contacts::apply(&text, &edit)
        }
        None => card.text.clone(),
    };
    let text = with_hours_and_mark(text, &asked);
    let mut change = sioul_core::composed::Change::default();
    let mut line = s.say("agent-contact-changed", &[("name", one_line(&name))]);
    let target = match asked.book.as_deref().filter(|b| *b != card.contact.place) {
        Some(place) => Some(book_named(s, place)?),
        None => None,
    };
    if let Some(target) = &target {
        // What the book would not keep (Google's), and who would reach the person otherwise: said first, as the window asks.
        let provider = sioul_core::capabilities::provider_of(s.config.account(&target.account));
        let losses = sioul_core::capabilities::contact_losses(&text, provider);
        let reach = sioul_core::addressbooks::reach_of_move(&[&card.contact], target, &s.config, &sioul_core::porch::Senders::load(&s.config), &s.tr);
        if (!losses.is_empty() || reach.crosses) && !args.flag("confirm")? {
            let mut said: Vec<String> = losses.iter().map(|l| s.tr.text(&format!("loss-{l}"), None)).collect();
            if reach.crosses {
                said.extend(reach.said.iter().cloned());
            }
            return Err(format!("Moved to {}, the card would lose or change: {}. Give “confirm”: true to move it all the same.", target.label(&s.config, &s.tr), said.join("; ")));
        }
        change.moved.push((card.path.clone(), contacts::new_path(target), text.clone()));
        line = s.say("agent-contact-moved", &[("name", one_line(&name)), ("book", target.label(&s.config, &s.tr))]);
    } else if text != card.text {
        change.written.push((card.path.clone(), text.clone()));
    }
    // Its open calls and outings follow hours it gets through the rules' preset
    // `place-hours-followed` (places §7), run by Sioul's next pass, never by this tool.
    if change.is_empty() {
        return unchanged();
    }
    // Made from the card as read (`card.text`): refused, nothing written, once another device's
    // change came in since, as the window's card refuses (review 80 R80-6).
    change.based.push((card.path.clone(), card.text.clone()));
    let files = change.write().map_err(|problem| if problem == sioul_core::composed::CHANGED_SINCE { format!("{} Nothing was written: read it again with get_contact.", s.tr.text(contacts::CHANGED_SINCE, None)) } else { problem })?;
    // A calendar's address written into a card of a shared book: who reads it, in the same sentence.
    let lines_changed = given.keys().any(|k| k == "busy_urls" || k == "calendar_urls");
    // The book it ends in: the one it moves to, else its own.
    let kept_in = target.as_ref().map_or_else(|| card.path.clone(), |t| t.dir.join("card.vcf"));
    if lines_changed && let Some(audience) = sioul_core::together::audience_line(&s.tr, &name, &contacts::book_seen_by(&kept_in)) {
        line = format!("{line} {audience}");
    }
    super::items::say_in_window(line.clone(), files);
    let book = target.unwrap_or(card.book);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo; the next sync sends it."), data: json!({ "uri": uri, "changed": true, "book": format!("{}/{}", book.account, book.id), "ticked": 0, "sent": false }) })
}

pub fn add_contact(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    // A new card is in no project: as things outside projects are.
    if !consent.outside {
        return Err(access::OUTSIDE_CLOSED.into());
    }
    // A place of `find_places` (places §8): its card made as the window makes it, read again, never trusted.
    let from_place = args.raw("from_place").map(sioul_core::hourslookup::place_given).transpose().map_err(|e| format!("“from_place” is one place of find_places' answer: {e}"))?;
    if let Some(place) = &from_place {
        return add_place(s, args, &loaded, &consent, place);
    }
    let given = super::fields::given(args)?.ok_or("“fields” is needed: the new card's fields, as get_contact gives a card's in its own “fields” (name, emails, phones…), or “from_place”.")?;
    let asked = asked(s, &Map::new(), &ContactEdit::default(), &given, true)?;
    let edit = asked.edit.clone().unwrap_or_default();
    if edit.name_or_parts().is_empty() && edit.emails.is_empty() {
        return Err(s.tr.text("contact-no-name", None));
    }
    // The book asked, else the one Sioul chooses first (Contacts ⚙ "New contacts go into", else the first that takes cards).
    let writable: Vec<String> = contacts::writable_books().iter().map(|b| format!("{}/{}", b.account, b.id)).collect();
    let place = match asked.book.clone() {
        Some(place) => place,
        None => contacts::book_for_new(&writable, &[], "", s.config.contacts.book.as_deref().unwrap_or_default()).ok_or_else(|| s.tr.text("dav-no-book", None))?,
    };
    let book = book_named(s, &place)?;
    let text = with_hours_and_mark(contacts::new_card(&edit), &asked);
    let path = contacts::new_path(&book);
    let change = sioul_core::composed::Change { made: vec![(path.clone(), text.clone())], ..sioul_core::composed::Change::default() };
    let files = change.write()?;
    let uid = sioul_core::lines::unfold(&text).iter().find(|l| sioul_core::lines::name(l) == "UID").map(|l| sioul_core::lines::value(l).trim().to_string()).unwrap_or_default();
    let line = s.say("agent-contact-made", &[("name", one_line(&edit.name_or_parts()))]);
    super::items::say_in_window(line.clone(), files);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo; the next sync sends it."), data: json!({ "uri": links::contact_uri(&uid), "uid": uid, "book": place, "changed": true, "sent": false }) })
}
