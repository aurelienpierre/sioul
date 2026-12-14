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
//! masked (the owner's rule of 12 December 2026); cards, the switches for
//! agents and whether someone lives with the person are never given.

use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::persons::{self, ME, Person, Persons};

/// Who someone is to the person, in the word agents read ("in-household" unsaid).
fn relation_of(person: &Person) -> &'static str {
    match person.relation() {
        persons::Relation::Unsaid => "in-household",
        other => other.id(),
    }
}

/// One person's details, as agents read them.
fn details(person: &Person, language: &str) -> Value {
    let home = person.country().unwrap_or_default();
    let reaches = |list: Vec<&persons::Reach>| list.into_iter().map(|r| json!({ "label": r.label, "value": r.value })).collect::<Vec<_>>();
    let places: Vec<Value> = person
        .places_in_order()
        .into_iter()
        .map(|p| json!({ "label": p.label, "name": p.name, "lines": p.lines, "postcode": p.postcode, "city": p.city, "state": p.state, "country": p.country, "text": p.text(&home, language) }))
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

/// A person's address or id; `sioul:person/me` the person.
fn person_id(given: &str) -> String {
    let given = given.trim();
    given.strip_prefix("sioul:person/").unwrap_or(given).to_string()
}

pub fn profile(s: &Session, args: &Args) -> Result<Answer, String> {
    let store = store(s);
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
        let mut one = details(&person, &language);
        one["signature"] = signature_of(&person, picture);
        return Ok(Answer { text: line_of(&person, &said, &language), data: json!({ "persons": [one], "kept_from_agents": 0 }) });
    }
    let me = store.me();
    let mut lines = vec![line_of(&me, "The person", &language)];
    let mut out = vec![details(&me, &language)];
    out[0]["signature"] = signature_of(&me, picture);
    for person in opened {
        lines.push(line_of(person, &format!("{} ({})", person.name, relation_of(person)), &language));
        let mut one = details(person, &language);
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

/// The places given whole: each `{label, name, lines, postcode, city, state, country}`.
fn places_given(value: &Value) -> Result<Vec<persons::Place>, String> {
    let list = value.as_array().ok_or("“places” is a list of {label, name, lines, postcode, city, state, country}.")?;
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
            let place = persons::Place { label: if text("label").is_empty() { "other".into() } else { text("label") }, name: text("name"), lines, postcode: text("postcode"), city: text("city"), state: text("state"), country, ..persons::Place::default() };
            if place.is_empty() { Err("Each place has a name, a street, a postcode or a city.".to_string()) } else { Ok(place) }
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
    let names = (said(args, "full_name")?, said(args, "usual_name")?, said(args, "name")?);
    // A signature: a PNG in base64 (or a data URL), made transparent and cropped as the window makes it; "" takes it out.
    let signature: Option<String> = match args.raw("signature") {
        None => None,
        Some(Value::String(text)) if text.trim().is_empty() => Some(String::new()),
        Some(Value::String(text)) => Some(sioul_core::signature::Signature::from_data_url(text).map_err(|e| format!("“signature”: {e}"))?.to_base64()),
        Some(_) => return Err("“signature” is a PNG picture in base64, or \"\" to take it out.".into()),
    };
    if id != ME && names.2.as_deref().is_some_and(|n| n.trim().is_empty()) {
        return Err("A person of the household keeps a name.".into());
    }
    let path = Persons::default_path();
    let before = crate::files::read_to_string(&path).ok();
    let changed = persons::change(&path, |store| {
        let Some(mut person) = store.profile(&id) else { return false };
        let was = person.clone();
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
        if let Some(phones) = phones {
            person.phones = keep_ids(phones, &person.phones, |a, b| a.value == b.value, |r, at| r.order = at);
        }
        if let Some(emails) = emails {
            person.emails = keep_ids(emails, &person.emails, |a, b| a.value.eq_ignore_ascii_case(&b.value), |r, at| r.order = at);
        }
        if let Some(places) = places {
            person.places = keep_ids(places, &person.places, |a, b| a.name == b.name && a.lines == b.lines && a.postcode == b.postcode && a.city == b.city, |p, at| p.order = at);
        }
        if let Some(signature) = &signature {
            person.signature = signature.clone();
        }
        let changed = person != was;
        store.put(person);
        changed
    })?;
    let after = store_now(&id);
    let who = if id == ME { "your details".to_string() } else { format!("{}'s details", after.name) };
    if !changed {
        return Ok(Answer { text: format!("Nothing to change in {who}."), data: json!({ "changed": false, "person": details(&after, s.tr.language()) }) });
    }
    let line = s.say("agent-profile-changed", &[("who", if id == ME { s.tr.text("agent-profile-yours", None) } else { after.name.clone() })]);
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "changed": true, "person": details(&after, s.tr.language()) }) })
}

/// A person's details as the store holds them now.
fn store_now(id: &str) -> Person {
    Persons::load(&Persons::default_path()).profile(id).unwrap_or_default()
}
