// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own details and their household's (docs/persons.md,
//! "Defaults"; docs/mcp.md): `profile` gives the names, phones, e-mail
//! addresses, places and date of birth of the person (`sioul:person/me`,
//! always open) and of each person of the household opened to agents, with
//! the sender block a letter would start with, so that an agent fills a
//! form as the person would; those not opened are counted, never named.
//! `update_profile` changes them when the person asked, said in Sioul's
//! window with Undo. Addresses and numbers are no secrets: nothing here is
//! masked (the owner's rule of 12 December 2026).
//!
//! Every field of a person (the standing rule of 12 December 2026;
//! docs/mcp.md, "Every field"): `profile` gives each one's whole record in
//! `fields`, as its table says (`sioul_core::fields`, "person"): their
//! relation, date of birth, household, the cards that are them, a child's
//! other parent's children, the relation's period, and their switches for
//! agents, read only; `update_profile` takes a `fields` object merged over
//! it (RFC 7396), written through the household's own writer
//! (`persons::change`), as the person's page writes it. A card or a child
//! kept from agents is left out of what is read and kept in what is written.
//! Agents never change their own access: the switches are refused.

use super::access;
use super::fields::{default_of, read};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::consent::Consent;
use sioul_core::fields::{self as table, Access};
use sioul_core::links::{self, Loaded};
use sioul_core::persons::{self, ME, Person, Persons, Relation};
use std::collections::BTreeMap;

/// Who someone is to the person, in the word agents read ("in-household" unsaid).
fn relation_of(person: &Person) -> &'static str {
    match person.relation() {
        persons::Relation::Unsaid => "in-household",
        other => other.id(),
    }
}

/// One person's details, as agents read them.
fn details(person: &Person, language: &str, signs: bool) -> Value {
    let home = person.country().unwrap_or_default();
    let reaches = |list: Vec<&persons::Reach>| list.into_iter().map(|r| json!({ "label": r.label, "value": r.value })).collect::<Vec<_>>();
    // Those known by a network or a point alone with them; their signs while where the person is reaches agents.
    let places: Vec<Value> = person
        .places_by_id()
        .into_iter()
        .filter(|(_, p)| signs || !p.is_empty())
        .map(|(id, p)| {
            let mut place = json!({ "id": id, "label": p.label, "name": p.name, "lines": p.lines, "postcode": p.postcode, "city": p.city, "state": p.state, "country": p.country, "text": p.text(&home, language) });
            if signs {
                (place["latitude"], place["longitude"], place["radius"], place["networks"]) = (json!(p.latitude), json!(p.longitude), json!(p.radius), json!(p.networks));
            }
            place
        })
        .collect();
    json!({
        "uri": persons::uri(&person.id),
        "relation": if person.id == ME { "me" } else { relation_of(person) },
        "name": person.name,
        "full_name": person.full_name,
        "usual_name": person.usual_name,
        // The name letters and mail write, and the one papers and invoices write.
        "written_name": person.written_name(),
        "legal_name": person.legal_name(),
        "born": person.born.map(|d| d.to_string()).unwrap_or_default(),
        "phones": reaches(person.phones_in_order()),
        "emails": reaches(person.emails_in_order()),
        "places": places,
        // A letter's sender block from home (the letters editor's default, docs/persons.md).
        "sender_block": person.sender_block("home", &home, language, true),
        "signature": signature_of(person, false),
    })
}

/// A person's signature as agents read it (format 4): whether one is kept,
/// its size in pixels, and its PNG in base64 when asked (`with_signature`).
fn signature_of(person: &Person, picture: bool) -> Value {
    match person.signature() {
        Some(s) if picture => json!({ "kept": true, "width": s.width, "height": s.height, "png_base64": s.to_base64() }),
        Some(s) => json!({ "kept": true, "width": s.width, "height": s.height }),
        None => json!({ "kept": false }),
    }
}

/// One line of the answer's text: who, then each detail.
fn line_of(person: &Person, said: &str, language: &str) -> String {
    let home = person.country().unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    for name in [person.full_name.trim(), person.usual_name.trim()].into_iter().filter(|n| !n.is_empty()) {
        if !parts.iter().any(|p| p == name) {
            parts.push(name.to_string());
        }
    }
    if let Some(born) = person.born {
        parts.push(format!("born {born}"));
    }
    parts.extend(person.phones_in_order().into_iter().map(|r| format!("{} phone {}", r.label, r.value)));
    parts.extend(person.emails_in_order().into_iter().map(|r| format!("{} e-mail {}", r.label, r.value)));
    parts.extend(person.places_in_order().into_iter().map(|p| format!("{}: {}", p.label, p.text(&home, language).replace('\n', ", "))));
    if let Some(s) = person.signature() {
        parts.push(format!("a signature kept as a picture ({} × {} pixels)", s.width, s.height));
    }
    let tail = if parts.is_empty() { "nothing said yet".to_string() } else { parts.join(" · ") };
    format!("{said}  <{}>: {}", persons::uri(&person.id), one_line(&tail))
}

/// The store as the window reads it, with the persons opened to agents.
pub(super) fn store(s: &Session) -> Persons {
    let root = s.config.records_root();
    let papers = root.as_deref().and_then(|r| sioul_core::papers::Wallet::load(r).ok()).map(|w| w.papers).unwrap_or_default();
    let own = persons::own_names(&s.config, &Persons::load(&Persons::default_path()));
    Persons::as_read(&Persons::default_path(), &s.config.agenda.calendars, &papers, &own)
}

/// A value as agents read it: TOML's dates, which serde hands over in
/// `toml`'s own private form, as their text ("2014-05-12").
pub(super) fn plain_dates(value: Value) -> Value {
    match value {
        Value::Object(map) if map.len() == 1 && map.contains_key("$__toml_private_datetime") => map.into_iter().next().map_or(Value::Null, |(_, v)| v),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, plain_dates(v))).collect()),
        Value::Array(items) => Value::Array(items.into_iter().map(plain_dates).collect()),
        other => other,
    }
}

/// A person's record as the store holds it, as JSON: every field of the
/// table, its dates as their text, what a later version wrote under `other`.
fn raw_record(person: &Person) -> Map<String, Value> {
    let mut map = match plain_dates(serde_json::to_value(person).unwrap_or(Value::Null)) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    for key in person.other.keys() {
        map.remove(key);
    }
    map.insert("other".into(), plain_dates(serde_json::to_value(&person.other).unwrap_or_else(|_| json!({}))));
    map.insert("id".into(), json!(person.id));
    // A place's networks as a list, as every list an agent reads and gives whole.
    for (id, place) in map.get_mut("places").and_then(Value::as_object_mut).into_iter().flatten() {
        if let Some(named) = person.places.get(id).filter(|p| !p.networks.is_empty()) {
            place["networks"] = json!(named.networks);
        }
    }
    for field in table::table("person").unwrap_or_default().into_iter().filter(|f| f.access != Access::Internal) {
        if !map.contains_key(&field.name) {
            map.insert(field.name.clone(), default_of(&field.shape));
        }
    }
    map
}

/// What a person's record keeps from the agent, put back in what it writes:
/// the cards kept from agents, the children closed to them.
#[derive(Debug, Clone, Default)]
pub(super) struct Kept {
    cards: Vec<String>,
    of: Vec<String>,
}

/// What recognises a place, kept from agents with where the person is (`Consent::whereabouts`).
const SIGNS: [&str; 4] = ["latitude", "longitude", "radius", "networks"];

/// Refused when it gives a place's signs while they are kept from agents.
fn signs_refused(consent: &Consent, places: Option<&Value>) -> Result<(), String> {
    let gives = |place: &Value| SIGNS.iter().any(|sign| place.get(sign).is_some());
    let any = match places {
        Some(Value::Array(list)) => list.iter().any(gives),
        Some(Value::Object(map)) => map.values().any(gives),
        _ => false,
    };
    if any && !consent.whereabouts { Err(super::access::WHEREABOUTS_CLOSED.into()) } else { Ok(()) }
}

/// A place as an agent gives it: its point whole and real, its radius in metres, its networks each once.
fn signs_read(place: &mut persons::Place) -> Result<(), String> {
    let point = match (place.latitude, place.longitude) {
        (None, None) => true,
        (Some(lat), Some(lon)) => sioul_core::itinerary::Point::at(lat, lon, false).is_some(),
        _ => false,
    };
    if !point {
        return Err("A place's “latitude” and “longitude” come together, in degrees: -90 to 90, and -180 to 180.".into());
    }
    let (least, most) = sioul_core::whereabouts::RADII;
    if place.radius.is_some_and(|r| !(f64::from(least)..=f64::from(most)).contains(&r)) {
        return Err(format!("A place's “radius” is in metres, {least} to {most}."));
    }
    place.networks = persons::networks_tidy(std::mem::take(&mut place.networks));
    Ok(())
}

/// A person's whole record, as agents read it (`profile`'s `fields`): every
/// field as stored (`raw_record`), a card kept from agents and a child
/// closed to them left out (returned apart), masked as every answer goes out.
pub(super) fn person_record(consent: &Consent, store: &Persons, person: &Person, mask: super::mask::Mask) -> (Map<String, Value>, Kept) {
    let mut map = raw_record(person);
    let (cards, kept_cards): (Vec<String>, Vec<String>) = person.cards.iter().cloned().partition(|uid| consent.allows(&links::contact_uri(uid)));
    let (of, kept_of): (Vec<String>, Vec<String>) = person.of.iter().cloned().partition(|id| store.get(id).is_some_and(|p| p.agents));
    map.insert("cards".into(), json!(cards));
    map.insert("of".into(), json!(of));
    if !consent.whereabouts {
        for place in map.get_mut("places").and_then(Value::as_object_mut).into_iter().flat_map(Map::values_mut).filter_map(Value::as_object_mut) {
            SIGNS.iter().for_each(|sign| drop(place.remove(*sign)));
        }
    }
    // Masked as every answer goes out, by what the person opened (Settings ▸ AI agents).
    let mut map = match super::mask::json_as(Value::Object(map), mask) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    // A picture, not a text: given whole, as `with_signature` gives it, never through the
    // mask, which could take a run of its base64 for a number and break it.
    map.insert("signature".into(), json!(person.signature));
    (map, Kept { cards: kept_cards, of: kept_of })
}

/// A list of a person's kept under its ids (phones, e-mail addresses,
/// places): a key that is no id of theirs gets one of its own, as the
/// person's form gives a new entry.
fn rekeyed<T>(given: BTreeMap<String, T>, before: &BTreeMap<String, T>) -> BTreeMap<String, T> {
    given.into_iter().map(|(id, entry)| if before.contains_key(&id) { (id, entry) } else { (sioul_core::ids::new(), entry) }).collect()
}

/// A card's UID as given: its address (`sioul:contact/<UID>`) or the UID.
fn card_uid(given: &str) -> String {
    let given = given.trim();
    if given.starts_with("sioul:contact/") { links::id_of(given) } else { given.to_string() }
}

/// The fields asked of a person (`patch`, checked already against what the
/// agent read) over the person as the store holds them now (`store`, under
/// its lock), checked as the person's page checks them: a person of the
/// household keeps a name no other of their side has; the person's own
/// relation is never changed, another's is one Sioul knows; a child's other
/// parent's children are children of the household; a new card is one open
/// to agents, and leaves whoever had it (a card is one person's at a time),
/// never someone kept from agents. What the agent may not see is put back
/// (`kept`); what a later version wrote stays as it is.
fn patched(store: &mut Persons, consent: &Consent, id: &str, patch: &Map<String, Value>, kept: &Kept) -> Result<Person, String> {
    let fresh = store.profile(id).ok_or("This person is no longer there.")?;
    let merged = match table::merged(&Value::Object(raw_record(&fresh)), &Value::Object(patch.clone())) {
        Value::Object(mut map) => {
            map.remove("other");
            map.remove("id");
            Value::Object(map)
        }
        _ => return Err("“fields” is an object.".into()),
    };
    let mut next: Person = read("fields", &merged)?;
    next.id = fresh.id.clone();
    // The signature (format 4), as `update_profile`'s own `signature` takes it: a PNG
    // made transparent and cropped as the window makes it, "" or null taking it out;
    // what is no picture refused, never kept as given.
    if let Some(given) = patch.get("signature") {
        next.signature = signature_given(given)?;
    }
    next.other = fresh.other.clone();
    for (key, value) in [("name", &mut next.name), ("full_name", &mut next.full_name), ("usual_name", &mut next.usual_name)] {
        if patch.contains_key(key) {
            *value = one_line(value.trim()).trim().to_string();
        }
    }
    // Lists under their ids, each entry's later-version keys kept; empty ones gone.
    next.phones = rekeyed(std::mem::take(&mut next.phones), &fresh.phones);
    next.emails = rekeyed(std::mem::take(&mut next.emails), &fresh.emails);
    next.places = rekeyed(std::mem::take(&mut next.places), &fresh.places);
    for (list, before) in [(&mut next.phones, &fresh.phones), (&mut next.emails, &fresh.emails)] {
        for (key, reach) in list.iter_mut() {
            (reach.label, reach.value) = (one_line(reach.label.trim()).trim().to_string(), one_line(reach.value.trim()).trim().to_string());
            reach.other = before.get(key).map(|b| b.other.clone()).unwrap_or_default();
        }
        list.retain(|_, r| !r.value.is_empty());
    }
    for (key, place) in next.places.iter_mut() {
        for part in [&mut place.label, &mut place.name, &mut place.postcode, &mut place.city, &mut place.state] {
            *part = one_line(part.trim()).trim().to_string();
        }
        place.lines = place.lines.iter().map(|l| one_line(l.trim()).trim().to_string()).filter(|l| !l.is_empty()).collect();
        let country = place.country.trim().to_string();
        place.country = sioul_core::clients::country(&country).map_or_else(|| country.to_uppercase(), |c| c.code.to_string());
        place.other = fresh.places.get(key).map(|b| b.other.clone()).unwrap_or_default();
        signs_read(place)?;
        if let Some(was) = fresh.places.get(key) {
            *place = std::mem::take(place).moved_from(was);
        }
    }
    next.places.retain(|_, p| !p.says_nothing());
    if id != ME {
        if next.name.is_empty() {
            return Err("A person of the household keeps a name.".into());
        }
        let side = next.relation().holds_papers();
        if persons::key(&next.name) != persons::key(&fresh.name) && store.persons.iter().any(|p| p.id != id && p.relation().holds_papers() == side && p.named(&next.name)) {
            return Err(format!("{} is already among the person's people.", one_line(&next.name)));
        }
    }
    if patch.contains_key("relation") {
        let word = next.relation.trim().to_ascii_lowercase();
        if id == ME {
            return Err("The person's own relation is “me”: it is never changed.".into());
        }
        let relation = Relation::parse(&word);
        if !word.is_empty() && (relation == Relation::Unsaid || relation == Relation::Me) {
            return Err(format!("“relation” is child, parent, partner, kin, helped, other-parent, or \"\" (in the household, nothing more said); not “{}”.", one_line(&word)));
        }
        next.relation = relation.id().to_string();
    }
    if patch.contains_key("of") || patch.contains_key("relation") {
        for child in next.of.iter().filter(|c| !fresh.of.contains(c)) {
            if !store.get(child).is_some_and(|p| p.agents && p.relation() == Relation::Child) {
                return Err(format!("“of” gives the children, by id, of a child's other parent: “{}” is no child of the household open to agents.", one_line(child)));
            }
        }
        next.of.extend(kept.of.iter().filter(|c| !next.of.contains(c)).cloned().collect::<Vec<_>>());
        // Someone who is no child's other parent has no children here, as the person's page saves them.
        if next.relation() != Relation::OtherParent {
            if patch.get("of").and_then(Value::as_array).is_some_and(|children| !children.is_empty()) {
                return Err("“of” is for a child's other parent alone: give the relation other-parent too, or no children.".into());
            }
            next.of.clear();
        }
    }
    if patch.contains_key("cards") {
        let mut cards: Vec<String> = Vec::new();
        for uid in next.cards.iter().map(|c| card_uid(c)).filter(|c| !c.is_empty()) {
            if !cards.contains(&uid) {
                cards.push(uid);
            }
        }
        for uid in cards.iter().filter(|c| !fresh.cards.contains(c)) {
            if !consent.allows(&links::contact_uri(uid)) {
                return Err(access::kept("A card given"));
            }
            if store.persons.iter().any(|p| p.id != id && !p.agents && p.cards.contains(uid)) {
                return Err(access::kept("The card given"));
            }
        }
        cards.extend(kept.cards.iter().filter(|c| !cards.contains(c)).cloned().collect::<Vec<_>>());
        // A card is one person's at a time, as the person's page links it (`Persons::link_card`).
        for other in store.persons.iter_mut().filter(|p| p.id != id) {
            other.cards.retain(|c| !cards.contains(c) || fresh.cards.contains(c));
        }
        next.cards = cards;
    }
    Ok(next)
}

/// The papers' holder texts that named someone by their old name (`before`:
/// the store as it was), made their new one (`persons::rename_holders`), as
/// the window's rename does, under the wallet's lock: the wallet's file as it
/// was and is, for Undo; none when no paper names them.
fn renamed_papers(s: &Session, before: &Persons, id: &str, new: &str) -> Option<sioul_core::agentwrites::FileChange> {
    use sioul_core::papers::{MANIFEST, Wallet};
    let places = s.config.places()?;
    let own = persons::own_names(&s.config, before);
    let local = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    let mut papers = Wallet::load_at(&places).ok()?.papers;
    if persons::rename_holders(&mut papers, before, &local, &own, id, new) == 0 {
        return None;
    }
    let manifest = places.records.join(MANIFEST);
    let was = crate::files::read_to_string(&manifest).ok();
    Wallet::change_at(&places, |wallet| persons::rename_holders(&mut wallet.papers, before, &local, &own, id, new)).ok()?;
    let change = sioul_core::agentwrites::FileChange::of(&manifest, was);
    (change.before != change.after).then_some(change)
}

/// The fields of a person `update_profile` also takes as an argument of its own.
const NAMED: &[&str] = &["full_name", "usual_name", "name", "born", "phones", "emails", "places", "signature"];

/// A signature given by an agent, as the person's record keeps it: a PNG in
/// base64 or a data URL, read, made transparent where it is opaque (a scan)
/// and cropped as the window makes it; "" or null takes it out. The same
/// for `update_profile`'s own `signature` and for `fields`, so that no way
/// in keeps what is no picture.
fn signature_given(given: &Value) -> Result<String, String> {
    match given {
        Value::Null => Ok(String::new()),
        Value::String(text) if text.trim().is_empty() => Ok(String::new()),
        Value::String(text) => Ok(sioul_core::signature::Signature::from_data_url(text).map_err(|e| format!("“signature”: {e}"))?.to_base64()),
        _ => Err("“signature” is a PNG picture in base64, or \"\" to take it out.".into()),
    }
}

/// A person's address or id; `sioul:person/me` the person.
fn person_id(given: &str) -> String {
    let given = given.trim();
    given.strip_prefix("sioul:person/").unwrap_or(given).to_string()
}

/// One person as `profile` gives them: their details, and every field in `fields`.
fn shown(consent: &Consent, store: &Persons, person: &Person, language: &str, mask: super::mask::Mask) -> Value {
    let mut out = details(person, language, consent.whereabouts);
    out["fields"] = Value::Object(person_record(consent, store, person, mask).0);
    out
}

pub fn profile(s: &Session, args: &Args) -> Result<Answer, String> {
    let store = store(s);
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let language = s.tr.language().to_string();
    let asked = args.line("person")?.map(|p| person_id(&p));
    let picture = args.flag("with_signature")?;
    let opened: Vec<&Person> = store.persons.iter().filter(|p| p.agents).collect();
    let closed = store.persons.len() - opened.len();
    if let Some(id) = &asked {
        if id != ME && store.get(id).is_some_and(|p| !p.agents) {
            return Err("This person is kept from agents: the person has not opened them. Ask the person if it matters.".into());
        }
        let Some(person) = store.profile(id) else { return Err(format!("Sioul knows no person “{}”.", one_line(id))) };
        let said = if person.id == ME { "The person".to_string() } else { format!("{} ({})", person.name, relation_of(&person)) };
        let mut one = shown(&consent, &store, &person, &language, super::mask::of(s));
        one["signature"] = signature_of(&person, picture);
        return Ok(Answer { text: line_of(&person, &said, &language), data: json!({ "persons": [one], "kept_from_agents": 0 }) });
    }
    let me = store.me();
    let mut lines = vec![line_of(&me, "The person", &language)];
    let mut out = vec![shown(&consent, &store, &me, &language, super::mask::of(s))];
    out[0]["signature"] = signature_of(&me, picture);
    for person in opened {
        lines.push(line_of(person, &format!("{} ({})", person.name, relation_of(person)), &language));
        let mut one = shown(&consent, &store, person, &language, super::mask::of(s));
        one["signature"] = signature_of(person, picture);
        out.push(one);
    }
    if closed > 0 {
        lines.push(format!("({closed} {} of the household the person has not opened to agents: left out on purpose. Do not guess who; ask the person if it matters.)", if closed == 1 { "person" } else { "persons" }));
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "persons": out, "kept_from_agents": closed }) })
}

/// A list given whole (`phones`, `emails`): each `{label, value}`.
fn reaches_given(value: &Value, name: &str) -> Result<Vec<persons::Reach>, String> {
    let list = value.as_array().ok_or_else(|| format!("“{name}” is a list of {{label, value}}."))?;
    list.iter()
        .map(|item| {
            let value = item["value"].as_str().map(str::trim).filter(|v| !v.is_empty()).ok_or_else(|| format!("Each of “{name}” has a “value”."))?;
            Ok(persons::Reach { label: item["label"].as_str().unwrap_or("other").trim().to_string(), value: value.to_string(), ..persons::Reach::default() })
        })
        .collect()
}

/// A place given whole, its id when given, and which of its signs were given: one left out stays as it was.
type GivenPlace = (Option<String>, persons::Place, [bool; 3]);

/// The places given whole: each `{id, label, name, lines, postcode, city, state, country}`, and
/// its signs: `{latitude, longitude}`, both or none, `radius`, `networks` (left out: those the same
/// place had stay; null or [] takes them out).
fn places_given(value: &Value) -> Result<Vec<GivenPlace>, String> {
    let list = value.as_array().ok_or("“places” is a list of {id, label, name, lines, postcode, city, state, country, latitude, longitude, radius, networks}.")?;
    list.iter()
        .map(|item| {
            let text = |key: &str| item[key].as_str().unwrap_or("").trim().to_string();
            let lines: Vec<String> = match &item["lines"] {
                Value::Array(lines) => lines.iter().filter_map(Value::as_str).map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
                Value::String(text) => text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
                _ => Vec::new(),
            };
            let country = text("country");
            let country = sioul_core::clients::country(&country).map_or_else(|| country.to_uppercase(), |c| c.code.to_string());
            let networks: Option<Vec<String>> = match &item["networks"] {
                Value::Null => Some(Vec::new()),
                Value::Array(names) => names.iter().map(|n| n.as_str().map(str::to_string)).collect(),
                _ => None,
            };
            let networks = networks.ok_or("A place's “networks” are its wireless networks' names, a list of texts.")?;
            let mut place = persons::Place { label: if text("label").is_empty() { "other".into() } else { text("label") }, name: text("name"), lines, postcode: text("postcode"), city: text("city"), state: text("state"), country, latitude: item["latitude"].as_f64(), longitude: item["longitude"].as_f64(), radius: item["radius"].as_f64(), networks, ..persons::Place::default() };
            if let Some(odd) = ["latitude", "longitude", "radius"].into_iter().find(|key| !item[*key].is_null() && !item[*key].is_number()) {
                return Err(format!("A place's “{odd}” is a number."));
            }
            signs_read(&mut place)?;
            let given = [item.get("latitude").is_some(), item.get("radius").is_some(), item.get("networks").is_some()];
            let id = item["id"].as_str().map(|id| id.trim().trim_start_matches("me/").to_string()).filter(|id| !id.is_empty());
            // One given by its id alone keeps its signs: whether it says something is known once they are back.
            if place.says_nothing() && id.is_none() { Err("Each place has a name, a street, a postcode, a city, a network or a point.".to_string()) } else { Ok((id, place, given)) }
        })
        .collect()
}

/// A list given whole, each entry keeping the id of an entry equal to it before (its value, or its place's text), the order given.
fn keep_ids<T: Clone + PartialEq>(given: Vec<T>, before: &std::collections::BTreeMap<String, T>, same: impl Fn(&T, &T) -> bool, numbered: impl FnMut(&mut T, u32)) -> std::collections::BTreeMap<String, T> {
    let mut taken: Vec<String> = Vec::new();
    let named: Vec<(String, T)> = given
        .into_iter()
        .map(|entry| {
            let id = before.iter().find(|(id, old)| !taken.contains(id) && same(old, &entry)).map(|(id, _)| id.clone()).unwrap_or_default();
            if !id.is_empty() {
                taken.push(id.clone());
            }
            (id, entry)
        })
        .collect();
    persons::keyed(named, before, numbered)
}

/// A text given, on one line, trimmed; "" given takes the field out (`Args::text` reads it as unsaid).
fn said(args: &Args, name: &str) -> Result<Option<String>, String> {
    match args.raw(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(one_line(text.trim()).trim().to_string())),
        Some(_) => Err(format!("“{name}” is a text.")),
    }
}

pub fn update_profile(s: &Session, args: &Args) -> Result<Answer, String> {
    let id = person_id(&args.needed_line("person")?);
    let store = store(s);
    if id != ME {
        match store.get(&id) {
            None => return Err(format!("Sioul knows no person “{}”.", one_line(&id))),
            Some(p) if !p.agents => return Err("This person is kept from agents: the person has not opened them. Ask the person if it matters.".into()),
            Some(_) => {}
        }
    }
    let born = match said(args, "born")? {
        Some(text) if text.is_empty() => Some(None),
        Some(text) => Some(Some(text.parse::<jiff::civil::Date>().map_err(|_| format!("“born” is a date, 2014-05-12; not “{}”.", one_line(&text)))?)),
        None => None,
    };
    let phones = args.raw("phones").map(|v| reaches_given(v, "phones")).transpose()?;
    let emails = args.raw("emails").map(|v| reaches_given(v, "emails")).transpose()?;
    let places = args.raw("places").map(places_given).transpose()?;
    if let Some(unknown) = places.iter().flatten().filter_map(|(given, _, _)| given.as_deref()).find(|given| !store.profile(&id).is_some_and(|p| p.places.contains_key(*given))) {
        return Err(format!("No place has the id “{}”: profile gives them; a new place has none.", one_line(unknown)));
    }
    let names = (said(args, "full_name")?, said(args, "usual_name")?, said(args, "name")?);
    // A signature: a PNG in base64 (or a data URL), made transparent and cropped as the window makes it; "" takes it out.
    let signature: Option<String> = match args.raw("signature") {
        None => None,
        Some(given) => Some(signature_given(given)?),
    };
    if id != ME && names.2.as_deref().is_some_and(|n| n.trim().is_empty()) {
        return Err("A person of the household keeps a name.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    signs_refused(&consent, args.raw("places"))?;
    signs_refused(&consent, args.raw("fields").map(|f| &f["places"]))?;
    // Every field (`fields`), merged over the person as the agent reads them (`profile`'s `fields`):
    // a field given as it reads changes nothing; one given here and as an argument too, refused.
    let asked = match super::fields::given(args)? {
        Some(given) => {
            let person = store.profile(&id).ok_or_else(|| format!("Sioul knows no person “{}”.", one_line(&id)))?;
            let (record, kept) = person_record(&consent, &store, &person, super::mask::of(s));
            let patch = super::fields::changed("person", &record, &given)?;
            if let Some(twice) = patch.keys().find(|k| NAMED.contains(&k.as_str()) && args.has(k)) {
                return Err(format!("“{twice}” is given twice, in “fields” and as “{twice}”: give it once."));
            }
            for day in ["born", "since", "until"] {
                if let Some(text) = patch.get(day).filter(|v| !v.is_null()) {
                    if !text.as_str().is_some_and(|t| t.trim().parse::<jiff::civil::Date>().is_ok()) {
                        return Err(format!("“{day}” is a day, as 2014-05-12, or null; not {text}."));
                    }
                }
            }
            Some((patch, kept)).filter(|(patch, _)| !patch.is_empty())
        }
        None => None,
    };
    let path = Persons::default_path();
    // A new name for someone of the household, as their page renames them (the window's
    // `rename_texts`): the papers' holder texts and the agendas' words that named the old one
    // follow, so that older versions show it and no read of an old text makes them twice. An
    // agenda's words live in config.toml, written only through the sealed store's door: checked
    // before anything is written.
    let was_store = Persons::load(&path);
    let old_name = was_store.get(&id).map(|p| p.name.clone()).unwrap_or_default();
    let new_name = names.2.clone().or_else(|| asked.as_ref().and_then(|(patch, _)| patch.get("name")).and_then(Value::as_str).map(|n| one_line(n.trim()).trim().to_string()));
    let renamed = new_name.filter(|new| id != ME && !old_name.is_empty() && persons::key(new) != persons::key(&old_name));
    if let Some(new) = &renamed {
        let side = was_store.get(&id).is_some_and(|p| p.relation().holds_papers());
        if was_store.persons.iter().any(|p| p.id != id && p.relation().holds_papers() == side && p.named(new)) {
            return Err(format!("{} is already among the person's people.", one_line(new)));
        }
    }
    let agendas_renamed = renamed.as_ref().map(|new| persons::renamed_agendas(&s.config.agenda.calendars, &was_store, &id, new)).unwrap_or_default();
    let config_path = if agendas_renamed.is_empty() {
        None
    } else {
        Some(super::settings::writable_config(s).map_err(|refused| format!("{refused} Their agenda names them, and its name follows theirs only through that door: rename them on their page in Sioul's window."))?)
    };
    let before = crate::files::read_to_string(&path).ok();
    let changed = persons::change(&path, |store| -> Result<bool, String> {
        let Some(mut person) = store.profile(&id) else { return Ok(false) };
        let was = person.clone();
        if let Some((patch, kept)) = &asked {
            person = patched(store, &consent, &id, patch, kept)?;
        }
        if let Some(full) = &names.0 {
            person.full_name = full.trim().to_string();
        }
        if let Some(usual) = &names.1 {
            person.usual_name = usual.trim().to_string();
        }
        if let Some(name) = &names.2 {
            person.name = name.trim().to_string();
        }
        if let Some(born) = born {
            person.born = born;
        }
        // Each entry kept under its id keeps what a later version wrote in it, as the person's form keeps it.
        if let Some(phones) = phones {
            let before = person.phones.clone();
            person.phones = keep_ids(phones, &person.phones, |a, b| a.value == b.value, |r, at| r.order = at);
            person.phones.iter_mut().for_each(|(id, r)| r.other = before.get(id).map(|b| b.other.clone()).unwrap_or_default());
        }
        if let Some(emails) = emails {
            let before = person.emails.clone();
            person.emails = keep_ids(emails, &person.emails, |a, b| a.value.eq_ignore_ascii_case(&b.value), |r, at| r.order = at);
            person.emails.iter_mut().for_each(|(id, r)| r.other = before.get(id).map(|b| b.other.clone()).unwrap_or_default());
        }
        if let Some(places) = places {
            let before = person.places.clone();
            let same = |a: &persons::Place, b: &persons::Place| a.name == b.name && a.lines == b.lines && a.postcode == b.postcode && a.city == b.city && (!a.is_empty() || a.label == b.label);
            let mut free: Vec<String> = before.keys().filter(|id| !places.iter().any(|(given, _, _)| given.as_ref() == Some(*id))).cloned().collect();
            let named: Vec<(String, persons::Place)> = places
                .into_iter()
                .map(|(id, mut place, given)| {
                    // By the id given, else the place that reads the same.
                    let id = id.or_else(|| free.iter().position(|id| same(&before[id], &place)).map(|at| free.remove(at))).unwrap_or_default();
                    if let Some(was) = before.get(&id) {
                        place.other = was.other.clone();
                        if !given[0] {
                            (place.latitude, place.longitude) = (was.latitude, was.longitude);
                            place = place.moved_from(was);
                        }
                        if !given[1] {
                            place.radius = was.radius;
                        }
                        if !given[2] {
                            place.networks = was.networks.clone();
                        }
                    }
                    (id, place)
                })
                .filter(|(_, place)| !place.says_nothing())
                .collect();
            person.places = persons::keyed(named, &before, |p, at| p.order = at);
            // A place known by its signs alone is not read while they are kept: never taken out unseen.
            if !consent.whereabouts {
                person.places.extend(before.into_iter().filter(|(_, p)| p.is_empty() && p.has_sign()));
            }
        }
        if let Some(signature) = &signature {
            person.signature = signature.clone();
        }
        let changed = person != was;
        // Named by hand: a person, whatever was said of the name before (as the person's page saves them).
        if id != ME && person.names() != was.names() {
            store.a_person_again(&person.names());
        }
        store.put(person);
        Ok(changed)
    })??;
    let after = store_now(&id);
    let who = if id == ME { "your details".to_string() } else { format!("{}'s details", after.name) };
    let shown_now = |after: &Person| shown(&consent, &Persons::load(&path), after, s.tr.language(), super::mask::of(s));
    if !changed {
        return Ok(Answer { text: format!("Nothing to change in {who}."), data: json!({ "changed": false, "person": shown_now(&after) }) });
    }
    let line = s.say("agent-profile-changed", &[("who", if id == ME { s.tr.text("agent-profile-yours", None) } else { after.name.clone() })]);
    let mut files = vec![sioul_core::agentwrites::FileChange::of(&path, before)];
    if let Some(new) = &renamed {
        files.extend(renamed_papers(s, &was_store, &id, new));
        if let Some(config) = &config_path {
            let was = crate::files::read_to_string(config).ok();
            // As the window renames them: a field that cannot be written is left as it was.
            for (place, field, value) in &agendas_renamed {
                let _ = sioul_core::agendas::set_field(config, place, field, value);
            }
            let change = sioul_core::agentwrites::FileChange::of(config, was);
            if change.before != change.after {
                files.push(change);
            }
        }
    }
    super::items::say_in_window(line.clone(), files);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "changed": true, "person": shown_now(&after) }) })
}

/// A person's details as the store holds them now.
fn store_now(id: &str) -> Person {
    Persons::load(&Persons::default_path()).profile(id).unwrap_or_default()
}
