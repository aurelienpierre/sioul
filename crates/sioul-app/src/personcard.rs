// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A person of the household, and you, on the one side card (card-unity step 13d;
//! docs/persons.md, "A person's card"): their record as the card reads it, each field written
//! alone into the persons' store (`persons::change`), a new one made as their form made one
//! (`persons::save`), their Delete.
//!
//! **Nothing a person holds is rewritten differently.** A field is written only when what the
//! card sends differs from what it read; then that field alone changes, every other key of the
//! person (their switches for AI agents, the hand-over said, what a later version wrote) as the
//! store holds it. A phone, an e-mail address or a place keeps its id, its order and every key
//! the card does not show; one the card does not show (no number, no address) stays as it is.
//! What the card sends as it read writes nothing: the store's file stays byte for byte.
//!
//! **Delete** removes the person's own record alone, once Undo's seconds are past
//! (`remove_now`), and their names join those no old text makes a person of again: their
//! papers, letters, budgets, agendas, ties, health records and everything else written for
//! them stay as they are, on every device. You are never removed.
//!
//! Every function takes the store's file (`path`): the window gives the profile's, tests a
//! folder of their own. I/O: the forms' thread, never the window's.

use crate::backend::{say, tr};
use serde_json::{Value, json};
use sioul_core::persons::{self, ME, Persons, Place, Reach, Relation};
use std::collections::BTreeMap;
use std::path::Path;

fn gone() -> String {
    tr().text("person-gone", None)
}

/// A day as the card holds it ("2014-05-12"), "" for none.
fn day(date: Option<jiff::civil::Date>) -> String {
    date.map(|d| d.to_string()).unwrap_or_default()
}

/// A value's words, trimmed: a text as it is, a number or a flag as JSON writes it, "" for none.
fn text(value: &Value) -> String {
    match value {
        Value::String(words) => words.trim().to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Whether the card shows a phone or an e-mail address: one with a number or an address.
fn reach_shown(reach: &Reach) -> bool {
    !reach.value.trim().is_empty()
}

/// Whether the card shows a place: one whose name or address says something.
fn place_shown(place: &Place) -> bool {
    [&place.name, &place.postcode, &place.city, &place.state, &place.country].iter().any(|p| !p.trim().is_empty()) || place.lines.iter().any(|l| !l.trim().is_empty()) || place.has_sign()
}

/// A list's entries in the card's order (`order`, then id).
fn in_order<T>(list: &BTreeMap<String, T>, order: impl Fn(&T) -> u32) -> Vec<(&String, &T)> {
    let mut out: Vec<(&String, &T)> = list.iter().collect();
    out.sort_by_key(|(id, entry)| (order(entry), (*id).clone()));
    out
}

/// A street's lines as compared: each trimmed, those with no words left out.
fn lines_of(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// A street as the card sent it: a list of lines, or a text of several.
fn sent_lines(value: &Value) -> Vec<String> {
    match value {
        Value::Array(list) => list.iter().map(text).filter(|l| !l.is_empty()).collect(),
        Value::String(words) => words.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

/// The record a person's card reads: the fields of their sheet (`sheets::PERSON`), their
/// phones, e-mail addresses and places as lists in their order, each with its id; their first
/// contact card (the others stay, listed by their page); their signature as a picture to show.
/// Yours (`ME`) keeps no relation, nor what is said of someone else (`fixed`), and is never
/// removed (`stays`).
pub(crate) fn read(store: &Persons, id: &str) -> Result<Value, String> {
    let me = id == ME;
    let person = if me { store.me() } else { store.get(id).cloned().ok_or_else(gone)? };
    let mut fixed: Vec<&str> = Vec::new();
    if me {
        fixed.extend(["relation", "lives_with", "cards", "of", "since", "until"]);
    } else if person.relation() != Relation::OtherParent && person.of.is_empty() {
        // Whose children: a child's other parent's alone.
        fixed.push("of");
    }
    let reaches = |list: &BTreeMap<String, Reach>| -> Vec<Value> { in_order(list, |r| r.order).into_iter().filter(|(_, r)| reach_shown(r)).map(|(id, r)| json!({ "id": id, "label": r.label, "value": r.value })).collect() };
    let places: Vec<Value> = in_order(&person.places, |p| p.order)
        .into_iter()
        .filter(|(_, p)| place_shown(p))
        .map(|(id, p)| json!({ "id": id, "label": p.label, "name": p.name, "lines": p.lines, "postcode": p.postcode, "city": p.city, "state": p.state, "country": p.country }))
        .collect();
    Ok(json!({
        "me": me,
        "stays": me,
        "name": person.name,
        "relation": if me { String::new() } else { person.relation.clone() },
        "full_name": person.full_name,
        "usual_name": person.usual_name,
        "born": day(person.born),
        "lives_with": person.lives_with == Some(true),
        "phones": reaches(&person.phones),
        "emails": reaches(&person.emails),
        "places": places,
        "cards": person.cards.first().cloned().unwrap_or_default(),
        "of": person.of,
        "since": day(person.since),
        "until": day(person.until),
        "signature": person.signature().map(|s| s.data_url()).unwrap_or_default(),
        "fixed": fixed,
    }))
}

/// A day sent by the card: "" for none, else a whole date; what was held when it says the same.
fn day_written(held: Option<jiff::civil::Date>, value: &Value) -> Result<Option<jiff::civil::Date>, String> {
    match text(value).as_str() {
        "" => Ok(None),
        typed if typed == day(held) => Ok(held),
        typed => typed.parse::<jiff::civil::Date>().map(Some).map_err(|_| say("papers-bad-date", &[("date", typed.to_string())])),
    }
}

/// Phones or e-mail addresses as the card sent them, made the person's list: each entry kept
/// under its id with every key the card does not show, its label and its number written only
/// when they changed; a new one under an id of its own. While the card's entries come in the
/// order it read them, each keeps its `order`; otherwise they are numbered as they come
/// (`persons::keyed`). Those the card does not show stay as they are.
fn reaches_written(sent: &Value, before: &BTreeMap<String, Reach>) -> Result<BTreeMap<String, Reach>, String> {
    let list = match sent {
        Value::Array(list) => list.clone(),
        Value::Null => Vec::new(),
        _ => return Err(gone()),
    };
    let shown: Vec<String> = in_order(before, |r| r.order).into_iter().filter(|(_, r)| reach_shown(r)).map(|(id, _)| id.clone()).collect();
    let given: Vec<(String, Reach)> = list
        .iter()
        .filter_map(|entry| {
            let (id, label, value) = (text(&entry["id"]), text(&entry["label"]), text(&entry["value"]));
            if value.is_empty() {
                return None;
            }
            let written = match before.get(&id) {
                Some(kept) => Reach { label: if label == kept.label.trim() { kept.label.clone() } else { label }, value: if value == kept.value.trim() { kept.value.clone() } else { value }, ..kept.clone() },
                None => Reach { label, value, ..Reach::default() },
            };
            Some((id, written))
        })
        .collect();
    let same_order = given.len() == shown.len() && given.iter().zip(&shown).all(|((id, _), was)| id == was);
    let mut out: BTreeMap<String, Reach> = if same_order { given.into_iter().collect() } else { persons::keyed(given, before, |r, at| r.order = at) };
    for (id, kept) in before.iter().filter(|(_, r)| !reach_shown(r)) {
        out.entry(id.clone()).or_insert_with(|| kept.clone());
    }
    Ok(out)
}

/// A part of a place sent by the card: what was held when it says the same, trimmed, else the
/// words sent.
fn part_written(held: &str, value: &Value) -> String {
    let sent = text(value);
    if sent == held.trim() { held.to_string() } else { sent }
}

/// Places as the card sent them, made the person's list, as `reaches_written`: each part
/// written only when it changed, the street a list of lines, the country typed made its code
/// (`clients::country`, as their form did), every other key kept.
fn places_written(sent: &Value, before: &BTreeMap<String, Place>) -> Result<BTreeMap<String, Place>, String> {
    let list = match sent {
        Value::Array(list) => list.clone(),
        Value::Null => Vec::new(),
        _ => return Err(gone()),
    };
    let shown: Vec<String> = in_order(before, |p| p.order).into_iter().filter(|(_, p)| place_shown(p)).map(|(id, _)| id.clone()).collect();
    let given: Vec<(String, Place)> = list
        .iter()
        .filter_map(|entry| {
            let id = text(&entry["id"]);
            let kept = before.get(&id).cloned().unwrap_or_default();
            let lines = sent_lines(&entry["lines"]);
            let country = {
                let typed = text(&entry["country"]);
                if typed == kept.country.trim() { kept.country.clone() } else { sioul_core::clients::country(&typed).map_or_else(|| typed.to_uppercase(), |c| c.code.to_string()) }
            };
            let place = Place {
                label: part_written(&kept.label, &entry["label"]),
                name: part_written(&kept.name, &entry["name"]),
                lines: if lines == lines_of(&kept.lines) { kept.lines.clone() } else { lines },
                postcode: part_written(&kept.postcode, &entry["postcode"]),
                city: part_written(&kept.city, &entry["city"]),
                state: part_written(&kept.state, &entry["state"]),
                country,
                ..kept.clone()
            }
            .moved_from(&kept);
            place_shown(&place).then_some((id, place))
        })
        .collect();
    let same_order = given.len() == shown.len() && given.iter().zip(&shown).all(|((id, _), was)| id == was);
    let mut out: BTreeMap<String, Place> = if same_order { given.into_iter().collect() } else { persons::keyed(given, before, |p, at| p.order = at) };
    for (id, kept) in before.iter().filter(|(_, p)| !place_shown(p)) {
        out.entry(id.clone()).or_insert_with(|| kept.clone());
    }
    Ok(out)
}

/// The lists a person's card writes whole by value, each entry by its id.
const LISTS: &[&str] = &["phones", "emails", "places"];

/// A list of a person's as the card shows it (`read`'s), to compare with the list as the card
/// read it: each entry's id and every part the card shows, trimmed (a street's lines as
/// `sent_lines`), in their order; an entry that says nothing (a line just added, left empty) out:
/// a number or an address with no value, a place with no name nor address, as `read` leaves them.
fn listed(field: &str, list: &Value) -> Vec<Vec<String>> {
    let parts: &[&str] = if field == "places" { &["id", "label", "name", "lines", "postcode", "city", "state", "country"] } else { &["id", "label", "value"] };
    list.as_array()
        .into_iter()
        .flatten()
        .map(|entry| parts.iter().map(|part| if *part == "lines" { sent_lines(&entry[*part]).join("\n") } else { text(&entry[*part]) }).collect::<Vec<String>>())
        .filter(|entry| entry.iter().skip(2).any(|p| !p.is_empty()))
        .collect()
}

/// Whether a list as the card read it (`read`, by `listed`) says the store's (`now`): the same
/// entries in the same order. An entry the card holds with no id (a line its own write added,
/// read before that write's answer gave it its id: a second write sent meanwhile) is the store's
/// entry in its place when that one's id is none the card holds and its every other part is
/// the same (review 80 R80-3).
fn same_listed(now: &[Vec<String>], read: &[Vec<String>]) -> bool {
    now.len() == read.len() && now.iter().zip(read).all(|(n, r)| n == r || (r[0].is_empty() && !n[0].is_empty() && !read.iter().any(|o| o[0] == n[0]) && n[1..] == r[1..]))
}

/// The list sent (`value`) with the ids the store gave the lines the card read with none
/// (`as_read`'s entries of no id, which `same_listed` paired with the store's, `now`), each by
/// its place, when the list sent keeps the count of the list read: a second write sent before
/// the first's answer changes the line the first added, never makes it again under another id
/// (review 80 R80-3). When the list sent adds or removes a line too, by their parts instead:
/// a line sent with no id takes the id of the one store entry that says its parts, when that
/// id is held by no line the card read nor sent (the store's id for a line the card read with
/// none) and given to no other line sent (`same_listed`'s rule; review 82 R82-N3). Otherwise
/// the list as sent. Of the same count, by their parts first too, then by place only for a line
/// left with no id whose place's store id no line holds yet: two lines of no id swapped in one
/// write keep their own ids (review 89 R89-3), a line edited keeps the one of its place.
fn ids_given(field: &str, value: &Value, as_read: &Value, now: &Value) -> Value {
    let saying = |list: &Value| -> Vec<Value> { list.as_array().into_iter().flatten().filter(|e| !listed(field, &Value::Array(vec![(*e).clone()])).is_empty()).cloned().collect() };
    let (read, now) = (saying(as_read), saying(now));
    let parted = by_parts(field, value, &read, &now);
    let Some(sent) = parted.as_array().filter(|sent| sent.len() == read.len() && read.len() == now.len()) else {
        return parted;
    };
    let taken: std::collections::BTreeSet<String> = sent.iter().map(|e| text(&e["id"])).filter(|id| !id.is_empty()).collect();
    Value::Array(
        sent.iter()
            .zip(read.iter().zip(&now))
            .map(|(sent, (read, now))| {
                let mut sent = sent.clone();
                let id = text(&now["id"]);
                if text(&sent["id"]).is_empty() && text(&read["id"]).is_empty() && !id.is_empty() && !taken.contains(&id)
                    && let Some(entry) = sent.as_object_mut()
                {
                    entry.insert("id".to_string(), now["id"].clone());
                }
                sent
            })
            .collect(),
    )
}

/// `ids_given` for a list sent of another count than the list read: each line sent with no id
/// given the id of the one store entry (`now`) whose every part but its id it says, when no
/// line read nor sent holds that id and no earlier line sent was given it.
fn by_parts(field: &str, value: &Value, read: &[Value], now: &[Value]) -> Value {
    let Some(sent) = value.as_array() else { return value.clone() };
    let parts = |entry: &Value| listed(field, &Value::Array(vec![entry.clone()])).into_iter().next();
    let held: std::collections::BTreeSet<String> = sent.iter().chain(read).map(|e| text(&e["id"])).filter(|id| !id.is_empty()).collect();
    let mut given = std::collections::BTreeSet::new();
    Value::Array(
        sent.iter()
            .map(|entry| {
                let mut entry = entry.clone();
                let Some(says) = parts(&entry).filter(|_| text(&entry["id"]).is_empty()) else { return entry };
                let matching: Vec<String> = now
                    .iter()
                    .map(|store| text(&store["id"]))
                    .zip(now.iter().map(&parts))
                    .filter(|(id, store)| !id.is_empty() && !held.contains(id) && !given.contains(id) && store.as_ref().is_some_and(|p| p[1..] == says[1..]))
                    .map(|(id, _)| id)
                    .collect();
                if let [id] = matching.as_slice()
                    && let Some(fields) = entry.as_object_mut()
                {
                    fields.insert("id".to_string(), Value::String(id.clone()));
                    given.insert(id.clone());
                }
                entry
            })
            .collect(),
    )
}

/// The person holding contact card `uid`, other than `id`, by name.
fn holder_of(store: &Persons, uid: &str, id: &str) -> Option<String> {
    store.of_card(uid).filter(|p| p.id != id).map(|p| p.name.clone())
}

/// One field of person `id` (you by `ME`) written into the store at `path`, as their card sent
/// it (`things::value_for`): nothing when it says what the card read; that field alone
/// otherwise, every other key of the person and of the store as it holds them. A name taken by
/// another of the same side, a card another person holds, a field yours does not have: refused,
/// said why. Their phones, e-mail addresses or places, written whole, given with the list as the
/// card read it (`as_read`): refused (`card-changed-since`), nothing written, when the store no
/// longer says it (another device's change, come through the sharing while the card was open),
/// compared under the store's own change, no second read in between (reviews 70 R70-N7, 72
/// R72-N1). Their old and new names when the name changed (the texts that named them follow:
/// `persons::rename_texts`).
pub(crate) fn write_field(path: &Path, id: &str, field: &str, value: &Value, as_read: Option<&Value>) -> Result<Option<(String, String)>, String> {
    written_field(path, id, field, value, as_read).map(|(renamed, _)| renamed)
}

/// `write_field`, with a list it wrote (`LISTS`) as `read` gives it from the store just put,
/// inside the store's change: the change's answer and its Undo's base, never a read made after
/// the lock was let go, which another device's change could come into (review 80 R80-4). None
/// for every other field.
pub(crate) fn written_field(path: &Path, id: &str, field: &str, value: &Value, as_read: Option<&Value>) -> Result<(Option<(String, String)>, Option<Value>), String> {
    let me = id == ME;
    let list = LISTS.contains(&field);
    persons::change(path, |store| -> Result<(Option<(String, String)>, Option<Value>), String> {
        let mut person = if me { store.me() } else { store.get(id).cloned().ok_or_else(gone)? };
        let now = read(store, id)?;
        // As the card read it: nothing written.
        if now.get(field) == Some(value) {
            return Ok((None, list.then(|| now[field].clone())));
        }
        if let Some(as_read) = as_read.filter(|r| !r.is_null())
            && LISTS.contains(&field)
            && !same_listed(&listed(field, &now[field]), &listed(field, as_read))
        {
            return Err(tr().text("card-changed-since", None));
        }
        // The lines the card read before the store gave them their ids, given them (R80-3).
        let given = match as_read.filter(|r| !r.is_null()) {
            Some(as_read) if LISTS.contains(&field) => ids_given(field, value, as_read, &now[field]),
            _ => value.clone(),
        };
        let value = &given;
        let mut renamed = None;
        match field {
            "name" => {
                let name = text(value);
                if name == person.name.trim() {
                    return Ok((None, None));
                }
                if !me {
                    if name.is_empty() {
                        return Err(tr().text("person-no-name", None));
                    }
                    let side = person.relation().holds_papers();
                    if store.persons.iter().any(|p| p.id != id && p.relation().holds_papers() == side && p.named(&name)) {
                        return Err(say("person-name-taken", &[("name", name)]));
                    }
                    if persons::key(&person.name) != persons::key(&name) {
                        renamed = Some((person.name.clone(), name.clone()));
                    }
                }
                person.name = name;
            }
            "full_name" => person.full_name = part_written(&person.full_name, value),
            "usual_name" => person.usual_name = part_written(&person.usual_name, value),
            // A word this Sioul does not know stays as written while the same relation is said.
            "relation" if !me => {
                let said = Relation::parse(&text(value));
                if Relation::parse(&person.relation) != said {
                    // Their name stays unique on their new side (a child's other parent, or the
                    // others), as their form checked it (review 62 R62-12).
                    let side = said.holds_papers();
                    if side != person.relation().holds_papers() && store.persons.iter().any(|p| p.id != id && p.relation().holds_papers() == side && p.named(&person.name)) {
                        return Err(say("person-name-taken", &[("name", person.name.clone())]));
                    }
                    person.relation = said.id().to_string();
                }
            }
            "born" => person.born = day_written(person.born, value)?,
            "since" if !me => person.since = day_written(person.since, value)?,
            "until" if !me => person.until = day_written(person.until, value)?,
            // Unticked, "no" said only where something was said before.
            "lives_with" if !me => person.lives_with = if value.as_bool().unwrap_or(false) { Some(true) } else { person.lives_with.map(|_| false) },
            "phones" => person.phones = reaches_written(value, &person.phones)?,
            "emails" => person.emails = reaches_written(value, &person.emails)?,
            "places" => person.places = places_written(value, &person.places)?,
            // Their first card replaced, the others kept in their order; a card another person
            // holds is theirs (one person a card), never taken from them here.
            "cards" if !me => {
                let uid = text(value);
                if !uid.is_empty()
                    && let Some(name) = holder_of(store, &uid, id)
                {
                    return Err(say("thing-person-card-taken-by", &[("name", name)]));
                }
                let mut cards: Vec<String> = person.cards.iter().skip(1).filter(|c| **c != uid).cloned().collect();
                if !uid.is_empty() {
                    cards.insert(0, uid);
                }
                person.cards = cards;
            }
            // Children of the household alone, as their form chose them.
            "of" if !me => {
                let sent: Vec<String> = value.as_array().map(|l| l.iter().map(text).filter(|c| !c.is_empty()).collect()).unwrap_or_default();
                if sent != person.of.iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect::<Vec<_>>() {
                    person.of = sent.into_iter().filter(|c| store.get(c).is_some_and(|p| p.relation() == Relation::Child)).collect();
                }
            }
            // A picture as the window makes one (a data URL), or "" to take it out; one that
            // does not read is refused, the one kept left.
            "signature" => {
                let picture = text(value);
                person.signature = if picture.is_empty() { String::new() } else { sioul_core::signature::Signature::from_data_url(&picture).map_err(|e| say("signature-not-read", &[("detail", e)]))?.to_base64() };
            }
            _ => return Err(gone()),
        }
        if !me {
            // Named by hand: a person, whatever was said of the name before.
            store.a_person_again(&person.names());
        }
        store.put(person);
        let written = if list { Some(read(store, id)?[field].clone()) } else { None };
        Ok((renamed, written))
    })?
}

/// What a person's form gives `persons::save` from a new person's card (`record`, its fields
/// as `read` names them): their names, relation, days, children, first card, phones, e-mail
/// addresses and places (each new), and their signature when one was drawn.
fn edit_of(record: &Value) -> Value {
    let entries = |field: &str| -> Vec<Value> { record[field].as_array().map(|l| l.iter().map(|e| json!({ "label": text(&e["label"]), "value": text(&e["value"]) })).collect()).unwrap_or_default() };
    let places: Vec<Value> = record["places"]
        .as_array()
        .map(|l| l.iter().map(|p| json!({ "label": text(&p["label"]), "name": text(&p["name"]), "lines": sent_lines(&p["lines"]).join("\n"), "postcode": text(&p["postcode"]), "city": text(&p["city"]), "state": text(&p["state"]), "country": text(&p["country"]) })).collect())
        .unwrap_or_default();
    let mut edit = json!({
        "name": text(&record["name"]),
        "full_name": text(&record["full_name"]),
        "usual_name": text(&record["usual_name"]),
        "relation": text(&record["relation"]),
        "born": text(&record["born"]),
        "lives_with": record["lives_with"].as_bool().unwrap_or(false),
        "of": record["of"].as_array().map(|l| l.iter().map(text).collect::<Vec<_>>()).unwrap_or_default(),
        "card": text(&record["cards"]),
        "phones": entries("phones"),
        "emails": entries("emails"),
        "places": places,
    });
    let signature = text(&record["signature"]);
    if !signature.is_empty() {
        edit["signature"] = json!(signature);
    }
    edit
}

/// A new person made from their card (`record`, the card's fields), as their form made one
/// (`persons::save`: a name taken by another of the same side refused, their relation, their
/// children, their card, their names no longer « not a person »); their own days of the
/// relation written after. A card another person holds is refused, said why, nothing made.
/// Their id.
pub(crate) fn make(record: &Value) -> Result<String, String> {
    let uid = text(&record["cards"]);
    if !uid.is_empty()
        && let Some(name) = holder_of(&crate::persons::store(), &uid, "")
    {
        return Err(say("thing-person-card-taken-by", &[("name", name)]));
    }
    // What the store would refuse after the person is made is refused before (review 62
    // R62-11): a day that is no date, a signature that does not read; nothing is made then.
    ready(record)?;
    let answer: Value = serde_json::from_str(&crate::persons::save("", &edit_of(record).to_string())).unwrap_or_default();
    if let Some(error) = answer["error"].as_str().filter(|e| !e.is_empty()) {
        return Err(error.to_string());
    }
    let id = answer["id"].as_str().filter(|i| !i.is_empty()).map(str::to_string).ok_or_else(gone)?;
    for field in ["since", "until"] {
        if !text(&record[field]).is_empty() {
            write_field(&Persons::default_path(), &id, field, &record[field], None)?;
        }
    }
    Ok(id)
}

/// A new person's card checked before anything is made: their relation's days are dates, and
/// a signature drawn or scanned reads as a picture, refused in words as a field's write
/// refuses it (review 62 R62-11: a day refused after `persons::save` left the person made
/// while the card said it failed; a signature that did not read was dropped without a word).
fn ready(record: &Value) -> Result<(), String> {
    for field in ["since", "until"] {
        day_written(None, &record[field])?;
    }
    let picture = text(&record["signature"]);
    if !picture.is_empty() {
        sioul_core::signature::Signature::from_data_url(&picture).map_err(|e| say("signature-not-read", &[("detail", e)]))?;
    }
    Ok(())
}

/// Whether person `id` may be removed from their card: you never are (said why); someone no
/// longer here is said gone.
pub(crate) fn removable(store: &Persons, id: &str) -> Result<(), String> {
    if id == ME {
        return Err(tr().text("person-me-stays", None));
    }
    store.get(id).map(|_| ()).ok_or_else(gone)
}

/// Person `id` removed now (their Delete past Undo's seconds): their own record alone, noted as
/// gone with their names and switches for agents (`Persons::note_gone`, `[gone.<id>]`), so that
/// what was kept from agents for them stays kept and what was given stays given (review 64
/// R64-2); their names among those no old text makes a person of again
/// (`Persons::not_persons`), so that no agenda's name nor paper's holder brings them back. Their
/// papers, letters, budgets, agendas, ties and everything written for them stay as they are;
/// nothing of theirs is erased. You are never removed. I/O: the forms' thread.
pub(crate) fn remove_now(path: &Path, id: &str) -> Result<(), String> {
    if id == ME {
        return Err(tr().text("person-me-stays", None));
    }
    persons::change(path, |store| {
        let Some(gone) = store.get(id).cloned() else { return };
        store.remove(id);
        store.note_gone(&gone);
        names_gone(store, &gone);
    })
}

/// A person's name and full name among those that are no person, once their record went: each
/// one no one still here is named by (an other parent « Sam » gone, a partner « Sam » here: an
/// agenda typed « Sam » still finds the partner, review 62 R62-13), nor said already.
fn names_gone(store: &mut Persons, gone: &persons::Person) {
    for name in [&gone.name, &gone.full_name].into_iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        if !store.not_a_person(name) && !store.persons.iter().any(|p| p.named(name)) {
            store.not_persons.push(name.to_string());
        }
    }
}

/// What a person's make took out of the names that are no person (`Persons::a_person_again`):
/// the entries of `before` that `after` no longer says. Their Undo puts them back (review 62 R62-4).
pub(crate) fn taken_from_not_persons(before: &[String], after: &Persons) -> Vec<String> {
    before.iter().filter(|name| !after.not_a_person(name)).cloned().collect()
}

/// A person just made from their card taken back (its Undo): their own record alone; the names
/// their make took out of those that are no person (`taken`) put back as they were; and, when
/// an agenda names them by their key meanwhile (`named_by_agenda`: its « New person… » chose
/// them), their names among those as their Delete puts them, so that no old text makes them again
/// (review 62 R62-4; the agenda keeps their key, and a keyed agenda is never tied again by its
/// name). Nothing else is written.
pub(crate) fn unmake(path: &Path, id: &str, taken: &[String], named_by_agenda: bool) -> Result<(), String> {
    if id == ME {
        return Ok(());
    }
    persons::change(path, |store| {
        let gone = store.get(id).cloned();
        store.remove(id);
        for name in taken.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if !store.not_a_person(name) {
                store.not_persons.push(name.to_string());
            }
        }
        if named_by_agenda && let Some(gone) = gone {
            names_gone(store, &gone);
        }
    })
}

/// The household's relations as a person's « Relation » offers them, in their form's order and
/// words: [{value, word}].
pub(crate) fn relations() -> Vec<Value> {
    Relation::CHOSEN
        .iter()
        .map(|r| {
            let word = match r {
                Relation::Unsaid => "unsaid",
                Relation::OtherParent => "other-parent-alone",
                other => other.id(),
            };
            json!({ "value": r.id(), "word": tr().text(&format!("person-relation-{word}"), None) })
        })
        .collect()
}

/// The household's children, whose other parent someone may be: [{value: id, word: name}].
pub(crate) fn children(store: &Persons) -> Vec<Value> {
    store.persons.iter().filter(|p| p.relation() == Relation::Child).map(|p| json!({ "value": p.id, "word": p.name })).collect()
}

/// A person's card shows "You" for you while you gave yourself no name.
pub(crate) fn name_shown(record: &mut Value) {
    if record["me"] == json!(true) && text(&record["name"]).is_empty() {
        record["name"] = json!(crate::persons::you());
    }
}

/// A record as its card shows it, someone no longer here left out (review 62 R62-3): a person's
/// `of` keeps the children still here; a budget's `person` gone reads "" (nobody said). The ids
/// stay in the record the writers read (`things::changed` writes from `read`, never from this).
pub(crate) fn gone_unshown(store: &Persons, kind: &str, record: &mut Value) {
    match kind {
        "person" => {
            let Some(of) = record["of"].as_array() else { return };
            let here: Vec<Value> = of.iter().filter(|c| c.as_str().is_some_and(|c| !store.gone(c))).cloned().collect();
            // Whose children, as `read` says it: a child's other parent's alone, once none is here.
            let fixed = Relation::parse(record["relation"].as_str().unwrap_or_default()) != Relation::OtherParent && here.is_empty();
            record["of"] = json!(here);
            if fixed && let Some(list) = record["fixed"].as_array_mut()
                && !list.iter().any(|f| f.as_str() == Some("of"))
            {
                list.push(json!("of"));
            }
        }
        "budget" => {
            if record["person"].as_str().is_some_and(|p| !p.is_empty() && store.gone(p)) {
                record["person"] = json!("");
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store of its own, in the test's folder under the stand-in data folder: never the
    /// profile's persons.
    fn own_store(name: &str, text: &str) -> std::path::PathBuf {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("personcard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(persons::FILE);
        std::fs::write(&path, text).unwrap();
        path
    }

    /// A store written by hand, in an order and with keys Sioul does not write itself: what a
    /// later version wrote, an entry the card does not show, orders with gaps, a street with an
    /// empty line, a relation word unknown here, switches for agents, the hand-over said.
    const STORE: &str = "# Written by hand.\nformat = 4\nnames_read = 1\nnot_persons = [\"Banque\"]\nlater = \"kept\"\n\n[person.p-lea]\nname = \"Léa\"\nfull_name = \"Léa Martin \"\nrelation = \"child\"\nborn = 2014-05-12\nlives_with = true\nagents = true\nagents_health = true\nhanded = 16\ncards = [\"c-1\", \"c-2\"]\nusual_name = \"Lé\"\nwhat_later = 3\n\n[person.p-lea.phones.ph1]\nlabel = \"mobile\"\nvalue = \"+33 6 00 00 00 02\"\norder = 4\nlater = true\n\n[person.p-lea.phones.ph2]\nlabel = \"cousin's\"\nvalue = \"+33 6 00 00 00 03\"\norder = 9\n\n[person.p-lea.phones.ph3]\nlabel = \"work\"\norder = 1\n\n[person.p-lea.emails.em1]\nlabel = \"personal\"\nvalue = \"lea@example.org\"\n\n[person.p-lea.places.pl1]\nlabel = \"Atelier\"\nname = \"Collège de l'Exemple\"\nlines = [\"3 rue de l'École\", \"\", \"Bâtiment B \"]\npostcode = \"75011\"\ncity = \"Paris\"\ncountry = \"fr\"\norder = 2\nwing = \"B\"\n\n[person.p-lea.places.pl2]\nlabel = \"other\"\n\n[person.p-sam]\nname = \"Sam\"\nrelation = \"other-parent\"\nof = [\"p-lea\", \"p-gone\"]\nsince = 2010-01-01\n\n[person.p-kai]\nname = \"Kai\"\nrelation = \"grand-aunt\"\nlives_with = false\n\n[me]\nname = \"Alix\"\nagents = true\nhealth_to_agents = false\n";

    /// Every field of every person's card read, then sent back as read through what the card's
    /// writes go through (`things::value_for`, then `write_field`): the store's file stays byte
    /// for byte (the brief of card-unity 13d: nothing a person holds rewritten differently).
    #[test]
    fn a_person_read_and_written_back_as_read_changes_nothing() {
        let path = own_store("as-read", STORE);
        let sheet = sioul_core::sheets::sheet("person").unwrap();
        for id in ["p-lea", "p-sam", "p-kai", ME] {
            let store = Persons::read(&path).unwrap();
            let record = read(&store, id).unwrap();
            let fixed: Vec<String> = serde_json::from_value(record["fixed"].clone()).unwrap();
            for spot in sheet.spots.iter().filter(|s| !fixed.iter().any(|f| f == s.field)) {
                let sent = crate::things::value_for(spot, &record[spot.field]).unwrap();
                assert_eq!(write_field(&path, id, spot.field, &sent, None).unwrap(), None, "{id}: {}", spot.field);
                assert_eq!(std::fs::read_to_string(&path).unwrap(), STORE, "{id}: “{}” written back as read changed the file", spot.field);
            }
            assert_eq!(read(&Persons::read(&path).unwrap(), id).unwrap(), record, "{id} reads the same");
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A kept signature read and sent back as read writes nothing (review 62 R62-8): the card
    /// reads it as a data URL of the kept PNG, `value_for` keeps it as it is, and the store's
    /// file stays byte for byte; taken out, it is written "".
    #[test]
    fn a_kept_signature_written_back_as_read_changes_nothing() {
        use sioul_core::signature::{Rgba, Signature};
        let mut pixels = vec![0u8; 6 * 3 * 4];
        for at in [7, 8, 9, 10] {
            pixels[at * 4..at * 4 + 4].copy_from_slice(&[20, 20, 60, 255]);
        }
        let kept = Signature::from_rgba(Rgba { width: 6, height: 3, pixels }).unwrap();
        let text = format!("format = 4\nnames_read = 1\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nsignature = \"{}\"\n\n[me]\nname = \"Alix\"\n", kept.to_base64());
        let path = own_store("signature", &text);
        let record = read(&Persons::read(&path).unwrap(), "p-lea").unwrap();
        assert_eq!(record["signature"], json!(kept.data_url()));
        let spot = sioul_core::sheets::sheet("person").unwrap().spots.iter().find(|s| s.field == "signature").unwrap();
        let sent = crate::things::value_for(spot, &record["signature"]).unwrap();
        assert_eq!(sent, record["signature"]);
        assert_eq!(write_field(&path, "p-lea", "signature", &sent, None).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file byte for byte");
        write_field(&path, "p-lea", "signature", &json!(""), None).unwrap();
        assert_eq!(Persons::read(&path).unwrap().get("p-lea").unwrap().signature, "", "taken out");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A new person's card is checked before anything is made (review 62 R62-11): a day that is
    /// no date and a signature that does not read are refused in words, so the person is never
    /// made while the card says it failed; a relation changed keeps the name unique on its new
    /// side (R62-12): an other parent « Sam » made a partner while a partner is « Sam » is
    /// refused, the store unchanged.
    #[test]
    fn a_person_s_card_refuses_before_writing() {
        assert!(ready(&json!({ "name": "Noé", "since": "2026-13-40" })).is_err(), "no date");
        assert!(ready(&json!({ "name": "Noé", "signature": "data:image/png;base64,AAAA" })).is_err(), "no picture");
        assert_eq!(ready(&json!({ "name": "Noé", "since": "2020-01-01", "until": "", "signature": "" })), Ok(()));
        let code = include_str!("personcard.rs").split("#[cfg(test)]").next().unwrap();
        let make = code.split("pub(crate) fn make(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(make.find("ready(record)?").unwrap() < make.find("crate::persons::save(").unwrap(), "checked before the save");
        let text = "format = 4\nnames_read = 1\n\n[person.p-sam]\nname = \"Sam\"\nrelation = \"partner\"\n\n[person.p-sam-2]\nname = \"Sam\"\nrelation = \"other-parent\"\n\n[person.p-kai]\nname = \"Kai\"\n\n[me]\nname = \"Alix\"\n";
        let path = own_store("relation-side", text);
        assert!(write_field(&path, "p-sam-2", "relation", &json!("partner"), None).is_err(), "two « Sam » on one side");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "nothing written");
        assert!(write_field(&path, "p-sam", "relation", &json!("child"), None).is_ok(), "the same side: a name kept");
        assert!(write_field(&path, "p-kai", "relation", &json!("other-parent"), None).is_ok(), "no other parent named Kai");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A person's numbers, e-mail addresses or places, written whole by value, sent with the
    /// list as the card read it (reviews 70 R70-N7, 72 R72-N1): refused (`card-changed-since`),
    /// the store's file byte for byte, when another device changed that list since (a number
    /// added, one changed, an address changed, a place's city); written once read again, and when
    /// the store still says it (compared as the card shows it: a street's empty line and spaces
    /// aside); without the list as read (the person's make), as before.
    #[test]
    fn a_person_s_list_changed_elsewhere_is_never_written_over() {
        let path = own_store("lists-as-read", STORE);
        let record = read(&Persons::read(&path).unwrap(), "p-lea").unwrap();
        let sent = |record: &Value, field: &str| {
            let mut list = record[field].clone();
            list[0]["label"] = json!("work");
            list
        };
        let refused = Err(tr().text("card-changed-since", None));
        let elsewhere = [
            ("a number added", STORE.replace("[person.p-lea.emails.em1]", "[person.p-lea.phones.ph4]\nlabel = \"home\"\nvalue = \"+33 4 00 00 00 04\"\norder = 5\n\n[person.p-lea.emails.em1]"), "phones"),
            ("a number changed", STORE.replace("+33 6 00 00 00 03", "+33 6 00 00 00 13"), "phones"),
            ("an address changed", STORE.replace("lea@example.org", "lea@example.net"), "emails"),
            ("a city changed", STORE.replace("city = \"Paris\"", "city = \"Lyon\""), "places"),
        ];
        for (what, text, field) in &elsewhere {
            std::fs::write(&path, text).unwrap();
            assert_eq!(write_field(&path, "p-lea", field, &sent(&record, field), Some(&record[*field])), refused, "{what}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), *text, "{what}: nothing written");
            // Read again: written.
            let fresh = read(&Persons::read(&path).unwrap(), "p-lea").unwrap();
            write_field(&path, "p-lea", field, &sent(&fresh, field), Some(&fresh[*field])).unwrap();
            assert_eq!(read(&Persons::read(&path).unwrap(), "p-lea").unwrap()[*field][0]["label"], json!("work"), "{what}: read again");
        }
        // Unchanged: written, the list as read compared as the card shows it.
        for field in LISTS {
            std::fs::write(&path, STORE).unwrap();
            let mut as_read = record[*field].clone();
            if *field == "places" {
                as_read[0]["lines"] = json!("3 rue de l'École\nBâtiment B");
            }
            write_field(&path, "p-lea", field, &sent(&record, field), Some(&as_read)).unwrap();
            assert_eq!(read(&Persons::read(&path).unwrap(), "p-lea").unwrap()[*field][0]["label"], json!("work"), "{field}");
        }
        // Without the list as read: by value, as before.
        std::fs::write(&path, &elsewhere[0].1).unwrap();
        write_field(&path, "p-lea", "phones", &sent(&record, "phones"), None).unwrap();
        assert_eq!(read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["phones"].as_array().map(Vec::len), Some(2), "by value, as before");
        // Another field with a list as read: as before.
        std::fs::write(&path, STORE).unwrap();
        write_field(&path, "p-lea", "usual_name", &json!("Léo"), Some(&json!("autre"))).unwrap();
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A second write of a person's list sent before the first one's answer (review 80 R80-3):
    /// the first added a line, which the card holds with no id while the store gave it one; the
    /// second, sent over the first as sent, is written. A line of no id that says something else,
    /// or whose store entry's id the card holds elsewhere, is still another device's change.
    /// The list written comes back as the store said it under the write's own lock (R80-4).
    #[test]
    fn a_second_write_over_a_line_just_added_is_written() {
        let path = own_store("second-write", STORE);
        let record = read(&Persons::read(&path).unwrap(), "p-lea").unwrap();
        let mut first = record["phones"].as_array().unwrap().clone();
        first.push(json!({ "label": "home", "value": "+33 1 00 00 00 07" }));
        let (_, written) = written_field(&path, "p-lea", "phones", &json!(first), Some(&record["phones"])).unwrap();
        let stored = read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["phones"].clone();
        assert_eq!(written.as_ref(), Some(&stored), "the list as the store said it, from inside the write");
        let given = stored.as_array().unwrap().last().unwrap()["id"].as_str().unwrap_or_default().to_string();
        assert!(!given.is_empty(), "the store gave the new line an id: {stored}");
        // The second write, sent over the first as sent (no id on the new line): written.
        let mut second = first.clone();
        second[2]["label"] = json!("work");
        written_field(&path, "p-lea", "phones", &json!(second), Some(&json!(first))).unwrap();
        let now = read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["phones"].clone();
        assert_eq!((now[2]["id"].as_str(), now[2]["label"].as_str()), (Some(given.as_str()), Some("work")), "{now}");
        // A line of no id that says another number: changed elsewhere, refused.
        let mut other = first.clone();
        other[2]["value"] = json!("+33 1 00 00 00 08");
        let before = std::fs::read_to_string(&path).unwrap();
        assert_eq!(written_field(&path, "p-lea", "phones", &json!(second), Some(&json!(other))), Err(tr().text("card-changed-since", None)), "another number");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "nothing written");
        // The pairing itself: a line of no id by its parts, in its place; an id given never
        // stands for another; a line of no id whose parts differ is another device's change.
        let v = |rows: &[[&str; 3]]| rows.iter().map(|r| r.iter().map(|p| p.to_string()).collect::<Vec<_>>()).collect::<Vec<_>>();
        let store_now = v(&[["a", "mobile", "1"], ["b", "home", "2"]]);
        assert!(same_listed(&store_now, &v(&[["a", "mobile", "1"], ["", "home", "2"]])), "paired by its parts");
        assert!(!same_listed(&store_now, &v(&[["a", "mobile", "1"], ["", "home", "3"]])), "another number");
        assert!(!same_listed(&store_now, &v(&[["a", "mobile", "1"], ["c", "home", "2"]])), "another id");
        assert!(!same_listed(&store_now, &v(&[["", "mobile", "1"], ["a", "home", "2"]])), "its id held by another line");
        assert!(!same_listed(&store_now, &v(&[["a", "mobile", "1"]])), "the count");
        // Nothing to write: the list as read; another field: none.
        assert_eq!(written_field(&path, "p-lea", "phones", &now, None).unwrap(), (None, Some(now.clone())));
        assert_eq!(written_field(&path, "p-lea", "usual_name", &json!("Léo"), None).unwrap().1, None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Two writes of a person's list in flight, the first adding a line, the second adding or
    /// removing another (review 82 R82-N3): the line the first added keeps the id the store gave
    /// it, paired by its parts, never made again under a new one; the second's own new line gets
    /// its own id. Before: ids were given by place only when the counts agreed, so the store's
    /// first id went and a new one came.
    #[test]
    fn a_second_write_that_adds_a_line_keeps_the_first_s_line_and_its_id() {
        let path = own_store("second-adds", STORE);
        let record = read(&Persons::read(&path).unwrap(), "p-lea").unwrap();
        let mut first = record["phones"].as_array().unwrap().clone();
        first.push(json!({ "label": "home", "value": "+33 1 00 00 00 07" }));
        written_field(&path, "p-lea", "phones", &json!(first), Some(&record["phones"])).unwrap();
        let stored = read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["phones"].clone();
        let given = stored.as_array().unwrap().last().unwrap()["id"].as_str().unwrap_or_default().to_string();
        assert!(!given.is_empty(), "the store gave the new line an id: {stored}");
        // The second, sent over the first as sent (no id on its line), adds another line.
        let mut second = first.clone();
        second.push(json!({ "label": "work", "value": "+33 1 00 00 00 09" }));
        written_field(&path, "p-lea", "phones", &json!(second), Some(&json!(first))).unwrap();
        let now = read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["phones"].clone();
        let rows = now.as_array().unwrap();
        assert_eq!(rows.len(), 4, "{now}");
        let id_of = |value: &str| rows.iter().find(|r| r["value"] == value).and_then(|r| r["id"].as_str()).unwrap_or_default().to_string();
        assert_eq!(id_of("+33 1 00 00 00 07"), given, "the first's line kept its id: {now}");
        let new = id_of("+33 1 00 00 00 09");
        assert!(!new.is_empty() && new != given, "the second's own line, its own id: {now}");
        // A third, sent over the second as sent (two lines of no id), removes the first phone.
        let third: Vec<Value> = second.iter().skip(1).cloned().collect();
        written_field(&path, "p-lea", "phones", &json!(third), Some(&json!(second))).unwrap();
        let after = read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["phones"].clone();
        let rows = after.as_array().unwrap();
        assert_eq!(rows.len(), 3, "{after}");
        let id_after = |value: &str| rows.iter().find(|r| r["value"] == value).and_then(|r| r["id"].as_str()).unwrap_or_default().to_string();
        assert_eq!((id_after("+33 1 00 00 00 07"), id_after("+33 1 00 00 00 09")), (given.clone(), new.clone()), "both keep their ids: {after}");
        // The pairing itself: by every part but the id, once each, never an id a line holds.
        let line = |id: &str, label: &str, value: &str| json!({ "id": id, "label": label, "value": value });
        let read_list = vec![line("a", "mobile", "1"), line("", "home", "2")];
        let store_now = vec![line("a", "mobile", "1"), line("b", "home", "2")];
        let paired = by_parts("phones", &json!([line("a", "mobile", "1"), line("", "home", "2"), line("", "home", "2"), line("", "work", "3")]), &read_list, &store_now);
        assert_eq!(paired.as_array().unwrap().iter().map(|e| text(&e["id"])).collect::<Vec<_>>(), ["a", "b", "", ""], "its parts, once; another line new");
        let changed = by_parts("phones", &json!([line("", "home", "4"), line("", "work", "3")]), &read_list, &store_now);
        assert!(changed.as_array().unwrap().iter().all(|e| text(&e["id"]).is_empty()), "parts changed: new, as before: {changed}");
        let held = by_parts("phones", &json!([line("b", "mobile", "1"), line("", "home", "2"), line("", "x", "5")]), &read_list, &store_now);
        assert_eq!(text(&held[1]["id"]), "", "an id a line sent holds is never given again");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// The same count sent as read: two lines read with no id, swapped in one write, keep their
    /// own store ids, by their parts before their places (review 89 R89-3); a line edited in the
    /// second write still takes its place's id (R80-3); a line moved up over a read line keeps
    /// its id rather than being made again.
    #[test]
    fn lines_swapped_in_one_write_keep_their_ids() {
        let line = |id: &str, label: &str, value: &str| json!({ "id": id, "label": label, "value": value });
        let read_list = json!([line("ph1", "mobile", "1"), line("", "home", "2"), line("", "work", "3")]);
        let store_now = json!([line("ph1", "mobile", "1"), line("g1", "home", "2"), line("g2", "work", "3")]);
        let ids = |list: &Value| list.as_array().unwrap().iter().map(|e| text(&e["id"])).collect::<Vec<_>>();
        let swapped = ids_given("phones", &json!([line("ph1", "mobile", "1"), line("", "work", "3"), line("", "home", "2")]), &read_list, &store_now);
        assert_eq!(ids(&swapped), ["ph1", "g2", "g1"], "each line its own id: {swapped}");
        let edited = ids_given("phones", &json!([line("ph1", "mobile", "1"), line("", "home", "22"), line("", "work", "3")]), &read_list, &store_now);
        assert_eq!(ids(&edited), ["ph1", "g1", "g2"], "the edited line keeps its place's id: {edited}");
        let both_edited = ids_given("phones", &json!([line("ph1", "mobile", "1"), line("", "work", "33"), line("", "home", "2")]), &read_list, &store_now);
        assert_eq!(ids(&both_edited), ["ph1", "", "g1"], "a place whose id another line took gives none: {both_edited}");
        let read_one = json!([line("ph1", "mobile", "1"), line("ph2", "home", "2"), line("", "work", "3")]);
        let now_one = json!([line("ph1", "mobile", "1"), line("ph2", "home", "2"), line("g", "work", "3")]);
        let moved_up = ids_given("phones", &json!([line("ph1", "mobile", "1"), line("", "work", "3"), line("ph2", "home", "2")]), &read_one, &now_one);
        assert_eq!(ids(&moved_up), ["ph1", "g", "ph2"], "moved up, not made again: {moved_up}");
    }

    /// A field changed alone: the others, the switches for agents and what a later version
    /// wrote stay; a phone, a place keep their ids and the keys the card does not show; one
    /// not shown stays; a line added gets an id; the country typed becomes its code.
    #[test]
    fn a_field_written_alone_keeps_every_other_key() {
        let path = own_store("alone", STORE);
        let store = Persons::read(&path).unwrap();
        let record = read(&store, "p-lea").unwrap();
        // The number of the first phone changed, a phone added.
        let mut phones = record["phones"].as_array().unwrap().clone();
        assert_eq!(phones.len(), 2, "the phone with no number is not shown: {phones:?}");
        assert_eq!(phones[0]["id"], "ph1", "in their order");
        phones[0]["value"] = json!("+33 6 00 00 00 12");
        phones.push(json!({ "label": "home", "value": "+33 1 00 00 00 00" }));
        write_field(&path, "p-lea", "phones", &json!(phones), None).unwrap();
        let lea = Persons::read(&path).unwrap().get("p-lea").cloned().unwrap();
        assert_eq!(lea.phones["ph1"].value, "+33 6 00 00 00 12");
        assert_eq!(lea.phones["ph1"].other.get("later"), Some(&toml::Value::Boolean(true)), "a key the card does not show");
        assert_eq!(lea.phones["ph2"].label, "cousin's", "a label of their own");
        assert_eq!(lea.phones["ph3"].label, "work", "one with no number stays");
        assert_eq!(lea.phones.len(), 4);
        let added = lea.phones.iter().find(|(_, r)| r.value == "+33 1 00 00 00 00").unwrap();
        assert!(!["ph1", "ph2", "ph3"].contains(&added.0.as_str()));
        // The rest of Léa as it was.
        assert!(lea.agents && lea.agents_health && lea.handed == 16, "their switches and the hand-over said");
        assert_eq!(lea.other.get("what_later"), Some(&toml::Value::Integer(3)));
        assert_eq!(lea.full_name, "Léa Martin ", "untouched: as written");
        assert_eq!(lea.cards, vec!["c-1", "c-2"]);
        // A place's city changed: its street, its country, its own key kept; the empty place stays.
        let mut places = read(&Persons::read(&path).unwrap(), "p-lea").unwrap()["places"].as_array().unwrap().clone();
        assert_eq!(places.len(), 1);
        places[0]["city"] = json!("Lyon");
        write_field(&path, "p-lea", "places", &crate::things::value_for(sioul_core::sheets::sheet("person").unwrap().spots.iter().find(|s| s.field == "places").unwrap(), &json!(places)).unwrap(), None).unwrap();
        let lea = Persons::read(&path).unwrap().get("p-lea").cloned().unwrap();
        assert_eq!(lea.places["pl1"].city, "Lyon");
        assert_eq!(lea.places["pl1"].lines, vec!["3 rue de l'École", "", "Bâtiment B "], "the street as written");
        assert_eq!(lea.places["pl1"].country, "fr", "the country as written while unchanged");
        assert_eq!(lea.places["pl1"].other.get("wing"), Some(&toml::Value::String("B".into())));
        assert!(lea.places.contains_key("pl2"), "a place the card does not show stays");
        // Its country typed by its name: its code.
        places[0]["country"] = json!("Belgique");
        write_field(&path, "p-lea", "places", &json!(places), None).unwrap();
        assert_eq!(Persons::read(&path).unwrap().get("p-lea").unwrap().places["pl1"].country, "BE");
        // The store's own keys as they were.
        let store = Persons::read(&path).unwrap();
        assert_eq!(store.not_persons, vec!["Banque"]);
        assert_eq!(store.other.get("later"), Some(&toml::Value::String("kept".into())));
        assert!(store.me.other.get("health_to_agents").is_none() && store.me.health_to_agents == Some(false), "your own health's switch as said");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A relation's word unknown here stays while the same is said; « lives with you » unticked
    /// as read writes nothing, and once said, « no » is written; a name another child has is refused; a card
    /// Sam holds is refused as Léa's; your own card has no relation.
    #[test]
    fn what_a_person_s_card_refuses_or_keeps() {
        // Its own store, but the guard reads the test's words: held as every test writing persons.
        let _people = crate::test_locks::people();
        let path = own_store("refuses", STORE);
        let lives = sioul_core::sheets::sheet("person").unwrap().spots.iter().find(|s| s.field == "lives_with").unwrap();
        assert_eq!(write_field(&path, "p-kai", "lives_with", &crate::things::value_for(lives, &json!(false)).unwrap(), None).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), STORE);
        write_field(&path, "p-kai", "lives_with", &json!(true), None).unwrap();
        write_field(&path, "p-kai", "lives_with", &json!(false), None).unwrap();
        assert_eq!(Persons::read(&path).unwrap().get("p-kai").unwrap().lives_with, Some(false), "said no once said");
        write_field(&path, "p-kai", "relation", &json!(""), None).unwrap();
        assert_eq!(Persons::read(&path).unwrap().get("p-kai").unwrap().relation, "grand-aunt", "unsaid both ways: as written");
        write_field(&path, "p-kai", "relation", &json!("kin"), None).unwrap();
        assert_eq!(Persons::read(&path).unwrap().get("p-kai").unwrap().relation, "kin");
        assert!(write_field(&path, "p-kai", "name", &json!("léa"), None).is_err(), "a name of the same side taken");
        persons::change(&path, |s| s.get_mut("p-sam").unwrap().cards = vec!["c-9".into()]).unwrap();
        assert!(write_field(&path, "p-lea", "cards", &json!("c-9"), None).is_err(), "Sam's card stays Sam's");
        assert!(write_field(&path, ME, "relation", &json!("child"), None).is_err(), "you have no relation");
        assert_eq!(Persons::read(&path).unwrap().get("p-lea").unwrap().cards, vec!["c-1", "c-2"]);
        write_field(&path, "p-lea", "cards", &json!("c-3"), None).unwrap();
        assert_eq!(Persons::read(&path).unwrap().get("p-lea").unwrap().cards, vec!["c-3", "c-2"], "the first replaced, the other kept");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Delete: the person's own record alone, their names no longer made a person of by an old
    /// text; every other person, every key of the store as it was; you are never removed. A new
    /// person's Undo takes their record alone.
    #[test]
    fn a_person_s_delete_takes_their_record_alone() {
        let path = own_store("delete", STORE);
        assert!(remove_now(&path, ME).is_err());
        assert!(removable(&Persons::read(&path).unwrap(), ME).is_err());
        let before = Persons::read(&path).unwrap();
        remove_now(&path, "p-lea").unwrap();
        let after = Persons::read(&path).unwrap();
        assert!(after.get("p-lea").is_none());
        assert_eq!(after.get("p-sam").unwrap().of, vec!["p-lea", "p-gone"], "Sam's children as written: nothing of another person rewritten");
        assert_eq!(after.not_persons, vec!["Banque", "Léa", "Léa Martin"]);
        assert_eq!(after.persons.len(), before.persons.len() - 1);
        assert_eq!(after.me, before.me);
        assert_eq!(after.other, before.other);
        let lea = before.get("p-lea").unwrap();
        assert_eq!(after.gone_records.iter().map(|(id, g)| (id.as_str(), g.clone())).collect::<Vec<_>>(), [("p-lea", persons::Gone::of(lea))], "noted as gone with their names and switches (R64-2)");
        assert!(after.gone_records["p-lea"].agents && after.gone_records["p-lea"].agents_health && after.gone_records["p-lea"].full_name == "Léa Martin");
        unmake(&path, "p-kai", &[], false).unwrap();
        let undone = Persons::read(&path).unwrap();
        assert!(undone.get("p-kai").is_none());
        assert_eq!(undone.gone_records, after.gone_records, "a new person's Undo notes nobody as gone");
        assert_eq!(undone.not_persons, after.not_persons, "a new person's Undo says nothing of their name");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A new person's Undo takes back what their make changed in the store, and nothing more
    /// (review 62 R62-4): « Noé », said to be no person, then made a person by hand, is said no
    /// person again; « Zoé », chosen by an agenda meanwhile, has their names among those, so that
    /// the agenda's name makes nobody at the next start (`for_role`, what `tie_roles` runs); «
    /// Kim », neither, leaves the names as they were. A Delete leaves out a name someone still
    /// here goes by (R62-13).
    #[test]
    fn a_new_person_s_undo_puts_back_what_their_make_took() {
        let path = own_store("unmake", &STORE.replace("not_persons = [\"Banque\"]", "not_persons = [\"Banque\", \"Noé\"]"));
        let made = |id: &str, name: &str| {
            let mut store = Persons::read(&path).unwrap();
            let before = store.not_persons.clone();
            store.put(persons::Person { id: id.into(), name: name.into(), relation: "child".into(), ..persons::Person::default() });
            // As `persons::save` makes one by hand: a person now.
            store.a_person_again(&[name.to_string()]);
            store.save(&path).unwrap();
            taken_from_not_persons(&before, &Persons::read(&path).unwrap())
        };
        let taken = made("p-noe", "Noé");
        assert_eq!(taken, ["Noé"], "the make took « Noé » out of the names that are no person");
        unmake(&path, "p-noe", &taken, false).unwrap();
        let store = Persons::read(&path).unwrap();
        assert!(store.get("p-noe").is_none());
        assert_eq!(store.not_persons, ["Banque", "Noé"], "put back as it was");
        let taken = made("p-zoe", "Zoé");
        assert!(taken.is_empty());
        unmake(&path, "p-zoe", &taken, true).unwrap();
        let mut store = Persons::read(&path).unwrap();
        assert_eq!(store.not_persons, ["Banque", "Noé", "Zoé"]);
        assert_eq!(store.for_role(Relation::Child, "Zoé"), None, "the agenda's name makes nobody again");
        let taken = made("p-kim", "Kim");
        unmake(&path, "p-kim", &taken, false).unwrap();
        assert_eq!(Persons::read(&path).unwrap().not_persons, ["Banque", "Noé", "Zoé"], "a name typed by hand stays free");
        // R62-13: an other parent « Kai » deleted while a partner is « Kai » too: the name stays free.
        made("p-kai-2", "Kai");
        remove_now(&path, "p-kai").unwrap();
        assert!(!Persons::read(&path).unwrap().not_a_person("Kai"), "someone here still goes by « Kai »");
        // The window's paths: the make keeps what it took for its Undo; the Undo knows an agenda's key.
        let things = include_str!("things.rs");
        let make = things.split("fn made(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(make.contains("taken_from_not_persons(") && make.contains("unmake(&qt2, &shared2, &kind, &id, &taken)"), "{make}");
        let undo = things.split("fn unmake(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(undo.contains("said.person, &said.parent_person") && undo.contains("personcard::unmake(&sioul_core::persons::Persons::default_path(), id, taken, named_by_agenda)"), "{undo}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Someone removed is never shown by their id (review 62 R62-3): Léa deleted, the card of
    /// Sam (Léa's other parent) says no child, and a budget for Léa says « Pour » nobody; a budget
    /// for someone here and one for nobody read as they are; the record the writers read keeps
    /// the ids (`things::changed` writes from `read`); `things::as_shown` leaves them out for
    /// both types.
    #[test]
    fn a_removed_person_is_never_shown_by_their_id() {
        let path = own_store("gone-shown", STORE);
        let before = Persons::read(&path).unwrap();
        let mut sam = read(&before, "p-sam").unwrap();
        gone_unshown(&before, "person", &mut sam);
        assert_eq!(sam["of"], json!(["p-lea"]), "a child long gone left out, Léa shown");
        remove_now(&path, "p-lea").unwrap();
        let store = Persons::read(&path).unwrap();
        let mut sam = read(&store, "p-sam").unwrap();
        assert_eq!(sam["of"], json!(["p-lea", "p-gone"]), "the record as the store holds it");
        gone_unshown(&store, "person", &mut sam);
        assert_eq!(sam["of"], json!([]), "Sam's card names no child");
        let mut kai = read(&store, "p-kai").unwrap();
        let held = kai.clone();
        gone_unshown(&store, "person", &mut kai);
        assert_eq!(kai, held, "nothing gone: as read");
        for (person, shown) in [("p-lea", ""), ("p-kai", "p-kai"), ("", ""), (ME, ME)] {
            let mut budget = json!({ "title": "School", "person": person });
            gone_unshown(&store, "budget", &mut budget);
            assert_eq!(budget["person"], json!(shown), "a budget for {person:?}");
        }
        let things = include_str!("things.rs");
        let as_shown = things.split("fn as_shown(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(as_shown.contains("kind == \"person\" || kind == \"budget\"") && as_shown.contains("gone_unshown("), "{as_shown}");
        let changed = things.split("fn changed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(changed.contains("let record = read(kind, id)?;") && changed.contains("with_field(&record, field"), "the writers keep what the record holds");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A person kept from agents, then their Delete: their letters and papers stay kept from
    /// agents as they were (review 62 R62-2; the owner's standing rule: what is kept from agents
    /// stays kept). A letter tied to them, a letter whose block names them, a paper tied to them
    /// with no holder text: all three still kept once their record is gone. A person open to
    /// agents, then their Delete: theirs stay given (review 64 R64-2), by the record the Delete
    /// writes (`[gone.<id>]`); a name said to be no person (« Banque ») hides no letter.
    #[test]
    fn a_person_s_delete_keeps_what_was_kept_from_agents() {
        let path = own_store("kept", "format = 4\nnames_read = 1\nnot_persons = [\"Banque\"]\n\n[person.p-noe]\nname = \"Noé\"\nfull_name = \"Noé Durand\"\nrelation = \"child\"\nagents = false\n\n[person.p-kim]\nname = \"Kim\"\nfull_name = \"Kim Arnaud\"\nrelation = \"kin\"\nagents = true\n\n[me]\nname = \"Alix\"\n");
        let mut local = sioul_core::links::LocalLinks::default();
        persons::tie_letter(&mut local, "l-tied", &["p-noe".to_string()]);
        persons::tie_paper(&mut local, "p-tied", &["p-noe".to_string()]);
        persons::tie_letter(&mut local, "l-kim-tied", &["p-kim".to_string()]);
        persons::tie_paper(&mut local, "p-kim-tied", &["p-kim".to_string()]);
        let letters: Vec<(String, String)> = [("l-tied", "Odile"), ("l-block", "Noé DURAND"), ("l-own", "Alix"), ("l-kim-tied", "Odile"), ("l-kim-block", "M. Kim ARNAUD"), ("l-bank", "Banque des Berges")].iter().map(|(i, a)| (i.to_string(), a.to_string())).collect();
        let papers = [sioul_core::papers::Paper { id: "p-tied".into(), ..sioul_core::papers::Paper::default() }, sioul_core::papers::Paper { id: "p-kim-tied".into(), ..sioul_core::papers::Paper::default() }];
        let own = vec!["Alix".to_string()];
        let kept = |store: &Persons| {
            let mut all = store.kept_letters(&letters, &local, &own);
            all.extend(store.kept_from_agents(&papers, &local, &own, true).into_iter().filter(|u| u.starts_with("sioul:paper/")));
            all.into_iter().collect::<Vec<_>>()
        };
        let wanted = ["sioul:letter/l-block", "sioul:letter/l-tied", "sioul:paper/p-tied"];
        assert_eq!(kept(&Persons::read(&path).unwrap()), wanted, "while here");
        remove_now(&path, "p-noe").unwrap();
        remove_now(&path, "p-kim").unwrap();
        let after = Persons::read(&path).unwrap();
        assert!(after.get("p-noe").is_none() && after.get("p-kim").is_none());
        assert_eq!((after.gone_records["p-noe"].agents, after.gone_records["p-kim"].agents), (false, true), "each noted with their switch");
        assert_eq!(kept(&after), wanted, "Noé's still kept once their record is gone; Kim's still given; the bank's letter given");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// Every way that opened the person's form opens their side card (card-unity step 13d): no
    /// file names the form any more; « Ajouter ▸ Personne », the household's « + », a contact's
    /// « This is a person in your household… » and the agendas' « New person… » open a new
    /// person's card where you are, the agendas' knowing the person made by its token.
    #[test]
    fn every_opener_of_a_person_opens_their_card() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(!root.join("qml/PersonDialog.qml").exists(), "the person's form is gone");
        // The form's name as a word of its own: « RemovePersonDialog » is another dialog (review 62 R62-1).
        let names_the_form = |text: &str| text.match_indices("PersonDialog").any(|(at, _)| !text[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_'));
        assert!(names_the_form("PersonDialog {") && names_the_form("  PersonDialog.qml") && !names_the_form("RemovePersonDialog {"), "the check reads words");
        for entry in std::fs::read_dir(root.join("qml")).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            assert!(!names_the_form(&text), "{} names the person's form", entry.path().display());
        }
        assert!(!include_str!("../build.rs").contains("\"qml/PersonDialog.qml\""));
        let main = include_str!("../qml/main.qml");
        let added = main.split("} else if (kind === \"person\") {").nth(1).unwrap().split("} else if").next().unwrap();
        assert!(added.contains("cardHost.startNew(\"person\", personFill)") && !added.contains("window.page ="), "« Ajouter ▸ Personne »: {added}");
        let contacts = include_str!("../qml/ContactsPage.qml");
        let start = contacts.split("function startPerson(").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(start.contains("page.window.cardHost.startNew(\"person\", fill)"), "{start}");
        assert!(contacts.contains("onAddPerson: page.startPerson(\"\", \"\", \"\")"));
        // A contact's « new person » with its card, from the contact's card (card-unity step 13e).
        assert!(include_str!("../qml/ContactBlock.qml").contains("onTriggered: block.window.cardHost.startNew(\"person\", { name: block.name, cards: block.uid })"));
        // Agenda ⚙'s card (a modal dialog), New agenda and Subscribe (inline in the settings'
        // panel) open it over themselves (NewPersonCard.qml), never in the window's card host,
        // which lies under every dialog and panel (review 62 R62-6).
        for (name, form) in [("AgendasSetup.qml", include_str!("../qml/AgendasSetup.qml")), ("NewAgendaForm.qml", include_str!("../qml/NewAgendaForm.qml")), ("SubscribeForm.qml", include_str!("../qml/SubscribeForm.qml"))] {
            assert!(form.contains("NewPersonCard {") && form.contains("newPersonCard.now().start("), "{name} opens a new person's card over itself");
            assert!(!form.contains("cardHost.startNew("), "{name} opens no card under itself");
            assert!(form.contains("asker") && form.contains("function onThingMade(token, answer)") && form.contains("token.startsWith("), "{name} knows the person made");
        }
        let over = include_str!("../qml/NewPersonCard.qml");
        assert!(over.contains("SafePopup {") && over.contains("parent: Overlay.overlay") && over.contains("modal: true") && over.contains("ThingCard {") && over.contains("thing.startNew(\"person\""), "a new person's card in a popup over the window");
        assert!(include_str!("../build.rs").contains("\"qml/NewPersonCard.qml\""));
        // The page in Contacts is the one card, what it gathers asked off the window's thread.
        let page = include_str!("../qml/PersonPage.qml");
        assert!(page.contains("ThingCard {") && !page.contains("ThingActions {"));
        let block = include_str!("../qml/PersonBlock.qml");
        assert!(block.contains("kind: \"person-page\"") && !block.contains("sioul.personPage("), "PersonBlock asks its page");
        let backend = include_str!("backend.rs");
        assert!(!backend.contains("fn person_page(") && !backend.contains("fn save_person(") && !backend.contains("fn person_card_details("), "the form's invokables are gone");
        assert!(backend.contains("\"person-page\" =>"));
    }

    /// The Delete and the Undo of a person never go through what erases or reaches what the
    /// person wrote: no `keep::erase`, no `persons::remove` (which rewrites papers, budgets,
    /// agendas and ties), no other file than the persons' store.
    #[test]
    fn no_delete_nor_undo_of_a_person_reaches_anything_else() {
        let code = include_str!("personcard.rs").split("#[cfg(test)]").next().unwrap();
        for function in ["pub(crate) fn remove_now(", "pub(crate) fn unmake("] {
            let body = code.split(function).nth(1).unwrap().split("\n}\n").next().unwrap();
            for never in ["keep::erase", "crate::persons::remove", "LocalLinks", "Wallet", "budget", "agendas", "files::"] {
                assert!(!body.contains(never), "{function} names {never}");
            }
        }
        let things = include_str!("things.rs");
        for function in ["fn taken(", "fn later_of(", "fn unmake(", "fn put_whole("] {
            let body = things.split(function).nth(1).unwrap().split("\n}\n").next().unwrap();
            let person = body.split("\"person\"").nth(1).unwrap_or_default().split("\n        \"").next().unwrap_or_default();
            assert!(!person.is_empty(), "{function} knows a person");
            // The household's « Remove… » (`persons::remove`), named without its parenthesis so
            // that the guard over tests writing the persons does not take this test for one.
            assert!(!person.contains(concat!("persons::remove", "(")) && !person.contains("keep::erase"), "{function}: {person}");
        }
    }
}
