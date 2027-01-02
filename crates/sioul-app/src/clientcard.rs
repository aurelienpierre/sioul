// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A client on the one side card (card-unity step 13c; docs/clients.md, "The client's card"):
//! its record as the card reads it, each field written where the client lives now, a new one
//! made, its Delete. The card's id is the store's client (`<id>`, its address
//! `sioul:client/<id>`), or, where no client of the store names it yet (no store on this
//! profile, or the move not run since it was made), its profile of `sioul-clients.toml`
//! (`profile:<id>`, no address yet).
//!
//! **Where it lives decides** (the owner's decision of 25 December 2026, 22:05): a client's
//! billing identity is its profile's while `sioul-clients.toml` holds it (until every device
//! knows clients and `clients::moving::adopt` adopts it at the gate), its record's after;
//! the card writes it there, field by field, as the profile's form did
//! (`record::change_billing`, `clients::change_where_it_lives_with`), and never adopts it
//! early. A new client is a profile of the file before the gate, as a 0.1.0 device reads it,
//! and a client of the store after (`record::make`).
//!
//! **Delete** (the owner's decision of 25 December 2026, 22:10, and review 59): a client with
//! invoices (issued, drafts, or external invoices tied by the person or by a rule, as the tie
//! index and `clients::resolve` find them) is never removed, said why, nor one this device cannot
//! answer for (an invoice that does not read, the invoices not held here), nor one with a file of
//! its own (what the person wrote stays reachable). One without is removed once Undo's seconds
//! are past (`remove_now`): its own record alone (`record::remove`), its profile out of the
//! file; never `keep::erase`, never a file of it, nothing that travels as an erasure. An
//! extension's client is said « Not a client » instead (`extension::decline`), so that its set's
//! next refresh does not make it again (review 61 R61-1).
//!
//! Every function takes where it reads (`Where`): the window gives the notes folder's file
//! and the store's door as they are now, tests a folder and a door in memory. I/O: the forms'
//! thread, never the window's.

use crate::backend::{say, tr};
use serde_json::{Value, json};
use sioul_core::clients::door::Door;
use sioul_core::clients::record::{self, Billing, Change, Client};
use sioul_core::clients::{self, Clients, Profile, ProfileChange};
use sioul_core::contacts::Contact;
use sioul_core::invoice::{Address, Identifier, Invoice};
use std::path::Path;

/// A client's card id while only its profile holds it: `profile:<id>`.
pub(crate) const PROFILE: &str = "profile:";

/// Where a client's card reads and writes: the profiles' file of the notes folder
/// (`clients::file_in`), and the store's door (none: this profile holds no store).
pub(crate) struct Where<'a> {
    pub file: &'a Path,
    pub door: Option<&'a dyn Door>,
}

/// What holds a client now.
enum Lives {
    /// A client of the store (its billing identity its profile's while the file holds it).
    Store(Client),
    /// A profile of the file that no client of the store names yet.
    File(Profile),
}

fn gone() -> String {
    tr().text("thing-gone", None)
}

fn words(e: &clients::Error) -> String {
    e.to_string()
}

/// The profiles of the file alone.
fn profiles_of(file: &Path) -> Result<Clients, String> {
    Clients::read_file(file.parent().unwrap_or(Path::new(".")))
}

/// The client a card id names: a client of the store (a join followed), or a profile of the
/// file, by the client of the store that names it once there is one (made by the move, or
/// adopted at the gate).
fn find(at: &Where, id: &str, profiles: &Clients) -> Result<Lives, String> {
    if let Some(profile) = id.strip_prefix(PROFILE) {
        if let Some(door) = at.door {
            let all = record::list(door).map_err(|e| words(&e))?.items;
            if let Some(client) = all.into_iter().filter(|c| c.profile == profile).min_by(|a, b| a.id.cmp(&b.id)) {
                return Ok(Lives::Store(client));
            }
        }
        return profiles.get(profile).cloned().map(Lives::File).ok_or_else(gone);
    }
    let door = at.door.ok_or_else(gone)?;
    record::find(door, id).map_err(|e| words(&e))?.filter(Client::listed).map(Lives::Store).ok_or_else(gone)
}

/// The card's id of a client of the store, or of a profile no client names yet.
pub(crate) fn card_id_of_profile(door: Option<&dyn Door>, profile: &str) -> String {
    let listed = door.and_then(|door| record::list(door).ok()).map(|read| read.items).unwrap_or_default();
    card_id_among(&listed, profile)
}

/// `card_id_of_profile` among the clients of the store as listed already (`listed`).
pub(crate) fn card_id_among(listed: &[Client], profile: &str) -> String {
    listed.iter().filter(|c| c.profile == profile).map(|c| c.id.clone()).min().unwrap_or_else(|| format!("{PROFILE}{profile}"))
}

/// A postal address as the card's address editor holds it.
fn address_record(a: &Address) -> Value {
    json!({ "lines": a.lines, "postcode": a.postcode, "city": a.city, "country": a.country })
}

/// A billing identity as the card holds it (`billing.*`): every field the profile's form had.
fn billing_record(b: &Billing) -> Value {
    json!({
        "kind": b.kind,
        "name": b.name,
        "address": address_record(&b.address),
        "delivery": b.delivery.as_ref().map(address_record),
        "ids": b.ids.iter().map(|i| json!({ "kind": i.kind, "value": i.value, "printed": i.printed })).collect::<Vec<_>>(),
        "language": b.language,
        "currency": b.currency,
        "terms_days": b.terms_days,
        "end_of_month": b.end_of_month.unwrap_or(false),
        "email": b.email,
        "order": b.order,
    })
}

/// A client's record on its card: its name as shown, its first card, its billing identity where
/// it lives now, the day it agreed. A profile alone holds no card to change and no day: those
/// are kept as they are (`fixed`), and its one name is its legal name.
pub(crate) fn read(at: &Where, id: &str, contacts: &[Contact]) -> Result<Value, String> {
    let profiles = profiles_of(at.file)?;
    Ok(match find(at, id, &profiles)? {
        Lives::Store(c) => json!({
            "name": c.shown_name(contacts),
            "cards": c.cards.first().cloned().unwrap_or_default(),
            "billing": billing_record(&c.billing_of(&profiles)),
            "agreed": c.agreed.map(|d| d.to_string()).unwrap_or_default(),
        }),
        Lives::File(p) => {
            let mut billing = billing_record(&Billing::from(&p));
            billing["name"] = json!("");
            json!({
                "name": p.name,
                "cards": clients::ties::card_of_address(&p.contact).unwrap_or_default(),
                "billing": billing,
                "agreed": "",
                "fixed": ["cards", "agreed", "billing.name"],
                "says": gone(),
            })
        }
    })
}

/// A client's record without a name of its own named by its card's, as `Client::shown_name`
/// says it: the person, else the organisation.
pub(crate) fn name_shown(record: &mut Value, contacts: &[Contact]) {
    if !text(&record["name"]).is_empty() {
        return;
    }
    let card = text(&record["cards"]);
    if let Some(c) = contacts.iter().find(|c| !card.is_empty() && c.uid == card) {
        record["name"] = json!(if c.name.trim().is_empty() { c.org.trim() } else { c.name.trim() });
    }
}

/// The card's id of a client whose id may have moved (a profile the move made a client of):
/// the one to show and write from now on.
pub(crate) fn now_id(at: &Where, id: &str) -> String {
    let Some(profile) = id.strip_prefix(PROFILE) else { return id.to_string() };
    card_id_of_profile(at.door, profile)
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A street's lines as sent: a list, or a text one a line; blank lines out.
fn lines_of(v: &Value) -> Vec<String> {
    match v {
        Value::Array(list) => list.iter().map(text).filter(|l| !l.is_empty()).collect(),
        Value::String(s) => s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

/// An address's parts that differ from `now` (`sent` null: every part none), so that what was
/// not changed is not written again.
#[allow(clippy::type_complexity)]
fn address_parts(sent: &Value, now: Option<&Address>) -> (Option<Vec<String>>, Option<String>, Option<String>, Option<String>) {
    let none = Address::default();
    let now = now.unwrap_or(&none);
    let lines = lines_of(&sent["lines"]);
    let held: Vec<String> = now.lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    let part = |key: &str, was: &str| {
        let typed = text(&sent[key]);
        (typed != was.trim()).then_some(typed)
    };
    // A country typed as its name or its code is the one held when they name the same country.
    let country = text(&sent["country"]);
    let same_country = country.eq_ignore_ascii_case(now.country.trim()) || (!country.is_empty() && clients::country(&country).is_some_and(|c| c.code.eq_ignore_ascii_case(now.country.trim())));
    ((lines != held).then_some(lines), part("postcode", &now.postcode), part("city", &now.city), (!same_country).then_some(country))
}

/// Identifiers as sent: {kind, value, printed}, printed unless said; those without a value out.
fn ids_of(sent: &Value) -> Result<Vec<Identifier>, String> {
    let Value::Array(list) = sent else {
        return if sent.is_null() { Ok(Vec::new()) } else { Err(gone()) };
    };
    Ok(list.iter().filter(|i| !text(&i["value"]).is_empty()).map(|i| Identifier { kind: text(&i["kind"]), value: text(&i["value"]), printed: i["printed"].as_bool().unwrap_or(true) }).collect())
}

/// One part of a billing identity changed (`billing.<part>`), as the profile's form said it
/// (`clients::ProfileChange`): only what differs from `now`, checked as the form's was (a
/// country by its code, a kind Sioul offers, an identifier's kind).
fn billing_change(part: &str, sent: &Value, now: &Billing) -> Result<ProfileChange, String> {
    let mut change = ProfileChange::default();
    // A text said as it is held changes nothing.
    let changed = |was: &str| Some(text(sent)).filter(|t| t != was.trim());
    match part {
        "kind" => change.kind = changed(&now.kind),
        "name" => change.name = changed(&now.name),
        "language" => change.language = changed(&now.language),
        "currency" => change.currency = changed(&now.currency),
        "email" => change.email = changed(&now.email),
        "order" => change.order = changed(&now.order),
        "terms_days" => {
            let days = sent.as_f64().map(|d| (d.round() as i64).to_string()).unwrap_or_else(|| text(sent));
            change.terms_days = Some(days).filter(|d| *d != now.terms_days.map(|t| t.to_string()).unwrap_or_default());
        }
        "end_of_month" => change.end_of_month = Some(sent.as_bool().unwrap_or(false)).filter(|e| *e != now.end_of_month.unwrap_or(false)),
        "address" => (change.lines, change.postcode, change.city, change.country) = address_parts(sent, Some(&now.address)),
        "delivery" => (change.delivery_lines, change.delivery_postcode, change.delivery_city, change.delivery_country) = address_parts(sent, now.delivery.as_ref()),
        "ids" => change.ids = Some(ids_of(sent)?).filter(|ids| *ids != now.ids),
        _ => return Err(gone()),
    }
    crate::invoices::checked(change)
}

/// A billing identity's change written where it lives now: its profile while the file holds
/// it, else its record (`record::change_billing`); a profile alone, in the file, or in the client
/// that adopted it meanwhile (`clients::change_where_it_lives_with`).
fn write_billing(at: &Where, lives: &Lives, change: &ProfileChange) -> Result<(), String> {
    match lives {
        Lives::Store(c) => {
            let door = at.door.ok_or_else(gone)?;
            record::change_billing(door, &c.id, change, Some(at.file)).map(|_| ()).map_err(|e| words(&e))
        }
        Lives::File(p) => clients::change_where_it_lives_with(at.file, &p.id, change, at.door).map(|_| ()).map_err(|e| if e == clients::GONE { tr().text("invoices-client-changed-elsewhere", None) } else { e }),
    }
}

/// One field of client `id` written from its card (`value` as `things::value_for` made it):
/// its name, its first card, the day it agreed, or a part of its billing identity, written
/// where it lives now. A field the card holds as it is (a profile alone's card) is refused.
/// Its first card changed while its profile is still its billing identity (before the gate)
/// is that profile's `contact` too, so that its invoices find it by the card it names now.
pub(crate) fn write_field(at: &Where, id: &str, field: &str, value: &Value, contacts: &[Contact]) -> Result<(), String> {
    let profiles = profiles_of(at.file)?;
    let lives = find(at, id, &profiles)?;
    let store = |c: &Client, change: Change| -> Result<(), String> {
        let door = at.door.ok_or_else(gone)?;
        record::change(door, &c.id, &change).map(|_| ()).map_err(|e| words(&e))
    };
    match (field, &lives) {
        ("name", Lives::Store(c)) if text(value) == c.name.trim() => Ok(()),
        // Its card's name typed as it is shown: it stays its card's, following its renames (R59-8).
        ("name", Lives::Store(c)) if c.name.trim().is_empty() && text(value) == c.shown_name(contacts) => Ok(()),
        ("name", Lives::Store(c)) => store(c, Change { name: Some(text(value)), ..Change::default() }),
        ("name", Lives::File(p)) if text(value) == p.name.trim() => Ok(()),
        ("name", Lives::File(_)) => write_billing(at, &lives, &ProfileChange { name: Some(text(value)), ..ProfileChange::default() }),
        // Its first card replaced, the others kept after it in their order; one card, one client.
        ("cards", Lives::Store(c)) => {
            let card = text(value);
            if c.cards.first() == Some(&card) || (card.is_empty() && c.cards.is_empty()) {
                return Ok(());
            }
            let door = at.door.ok_or_else(gone)?;
            if !card.is_empty() {
                let listed = record::list(door).map_err(|e| words(&e))?.items;
                if let Some(other) = record::of_card(&listed, &card).filter(|other| other.id != c.id) {
                    let billed = other.billing_of(&profiles).name.trim().to_string();
                    return Err(say("thing-client-card-taken-by", &[("name", if billed.is_empty() { other.shown_name(contacts) } else { billed })]));
                }
            }
            // Before the gate its profile bills it: its card there first (review 59 R59-5).
            if let Some(profile) = c.profile_in(&profiles) {
                let contact = if card.is_empty() { String::new() } else { sioul_core::links::contact_uri(&card) };
                if profile.contact.trim() != contact {
                    clients::change(at.file, &profile.id, &ProfileChange { contact: Some(contact), ..ProfileChange::default() })?;
                }
            }
            let add: Vec<String> = std::iter::once(card.clone()).filter(|u| !u.is_empty()).chain(c.cards.iter().skip(1).filter(|u| **u != card).cloned()).collect();
            store(c, Change { remove_cards: c.cards.clone(), add_cards: add, ..Change::default() })
        }
        ("agreed", Lives::Store(c)) => {
            let day = text(value);
            let agreed = if day.is_empty() { None } else { Some(day.parse().map_err(|_| say("papers-bad-date", &[("date", day.clone())]))?) };
            // Said as it is held: nothing written.
            if agreed == c.agreed {
                return Ok(());
            }
            store(c, Change { agreed: Some(agreed), ..Change::default() })
        }
        (part, _) if part.starts_with("billing.") => {
            let now = match &lives {
                Lives::Store(c) => c.billing_of(&profiles),
                Lives::File(p) => Billing::from(p),
            };
            let change = billing_change(&part["billing.".len()..], value, &now)?;
            // Said as it is held: nothing written, not even the same bytes again.
            if change == ProfileChange::default() {
                return Ok(());
            }
            write_billing(at, &lives, &change)
        }
        _ => Err(gone()),
    }
}

/// A new client's whole billing identity from its card's record, as a new profile's form said it.
fn billing_whole(record: &Value) -> Result<ProfileChange, String> {
    let b = &record["billing"];
    let (lines, postcode, city, country) = address_parts(&b["address"], None);
    let (delivery_lines, delivery_postcode, delivery_city, delivery_country) = address_parts(&b["delivery"], None);
    let said = |key: &str| Some(text(&b[key])).filter(|t| !t.is_empty());
    let change = ProfileChange {
        kind: said("kind"),
        name: said("name"),
        lines,
        postcode,
        city,
        country,
        delivery_lines,
        delivery_postcode,
        delivery_city,
        delivery_country,
        ids: Some(ids_of(&b["ids"])?).filter(|ids| !ids.is_empty()),
        language: said("language"),
        currency: said("currency"),
        terms_days: b["terms_days"].as_f64().map(|d| (d.round() as i64).to_string()),
        end_of_month: b["end_of_month"].as_bool().filter(|e| *e),
        email: said("email"),
        order: said("order"),
        ..ProfileChange::default()
    };
    crate::invoices::checked(change)
}

/// The client that holds card `card` already, by its name: a client of the store's lists
/// (`record::of_card`), or a profile of the file naming that card. None for no card.
fn holder_of(at: &Where, card: &str, profiles: &Clients, contacts: &[Contact]) -> Result<Option<String>, String> {
    if card.is_empty() {
        return Ok(None);
    }
    if let Some(door) = at.door {
        let listed = record::list(door).map_err(|e| words(&e))?.items;
        if let Some(c) = record::of_card(&listed, card) {
            let billed = c.billing_of(profiles).name.trim().to_string();
            return Ok(Some(if billed.is_empty() { c.shown_name(contacts) } else { billed }));
        }
    }
    Ok(profiles.list.iter().find(|p| clients::ties::card_of_address(&p.contact).as_deref() == Some(card)).map(|p| clients::name_shown(p, contacts)))
}

/// A new client made from its card, never one there already: a card another client holds is
/// refused, said whose (one card, one client). Past the gate (`gate_open`, every device knows
/// clients) a client of the store (`record::make_new`); before it, or with no store here, a
/// profile of the file, as a 0.1.0 device reads it, and, with a store, its client made at once
/// as the move makes it (`moving::make_of_profile`, this profile alone). Its card's id.
pub(crate) fn make(at: &Where, gate_open: bool, record: &Value, contacts: &[Contact]) -> Result<String, String> {
    let name = text(&record["name"]);
    if name.is_empty() {
        return Err(say("thing-not-made-empty", &[("field", tr().text("thing-client-name", None))]));
    }
    let card = text(&record["cards"]);
    let mut change = billing_whole(record)?;
    if let Some(holder) = holder_of(at, &card, &profiles_of(at.file)?, contacts)? {
        return Err(say("thing-client-card-taken-by", &[("name", holder)]));
    }
    if let (Some(door), true) = (at.door, gate_open) {
        // A name that is its card's own follows the card renamed, as the move's clients do.
        let shown = contacts.iter().find(|c| c.uid == card).map(|c| if c.name.trim().is_empty() { c.org.trim().to_string() } else { c.name.trim().to_string() });
        let own = if shown.as_deref() == Some(name.as_str()) { "" } else { name.as_str() };
        let cards: Vec<String> = std::iter::once(card).filter(|c| !c.is_empty()).collect();
        let made = record::make_new(door, own, &cards, Billing::default()).map_err(|e| words(&e))?;
        record::change(door, &made.id, &Change { billing: Some(change), ..Change::default() }).map_err(|e| words(&e))?;
        return Ok(made.id);
    }
    // A profile's one name is its legal name: the one said for invoices, else the client's.
    if change.name.is_none() {
        change.name = Some(name);
    }
    change.contact = Some(card).filter(|c| !c.is_empty()).map(|uid| sioul_core::links::contact_uri(&uid));
    let made = clients::change(at.file, "", &change)?;
    client_of_new(at, &made)
}

/// The card's id of profile `made`, just written in the file: with a store, its client, made at
/// once as the move makes it (`moving::make_of_profile`), so that its page opens now and not at
/// the next move; its profile's else.
pub(crate) fn client_of_new(at: &Where, made: &str) -> Result<String, String> {
    if let Some(door) = at.door {
        let profile = profiles_of(at.file)?.get(made).cloned().ok_or_else(gone)?;
        if let Some(client) = clients::moving::make_of_profile(door, &profile).map_err(|e| words(&e))? {
            return Ok(client.id);
        }
    }
    Ok(format!("{PROFILE}{made}"))
}

/// What a client's Delete reads of the invoices on this device (`things::client_invoices`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Invoices {
    /// Every issued invoice (credit notes and deposits too) and every draft.
    pub all: Vec<Invoice>,
    /// The clients external invoices are tied to, by the person or by a rule.
    pub external: Vec<String>,
    /// Issued records and drafts that do not read here, each by what names it (`invoice::unread_in`):
    /// whom they bill is unknown.
    pub unread: Vec<String>,
    /// Whether this device holds the invoices the sharing holds (no sharing; or the part
    /// « drafts » on here and its folder received): false, those here are not all of them.
    pub held: bool,
}

impl Invoices {
    /// The invoices of folder `folder` (`invoice::folder()`), with the external ties and
    /// whether this device holds them all, as the caller found them.
    pub(crate) fn read_in(folder: &Path, external: Vec<String>, held: bool) -> Invoices {
        let mut all = sioul_core::invoice::all_in(folder);
        all.extend(sioul_core::invoice::drafts_in(folder));
        Invoices { all, external, unread: sioul_core::invoice::unread_in(folder), held }
    }
}

/// What names one client, for what bills it: its id and those of the clients joined into it,
/// the profiles they came from (or the profile alone's id), and every profile as invoices read
/// them (the file's, then the store's clients: `Clients::with_clients`).
struct Named {
    ids: Vec<String>,
    profiles: Vec<String>,
    all: Clients,
}

fn named(at: &Where, lives: &Lives, profiles: &Clients) -> Result<Named, String> {
    let listed = match at.door {
        Some(door) => record::list(door).map_err(|e| words(&e))?.items,
        None => Vec::new(),
    };
    let all = profiles.clone().with_clients(&listed);
    Ok(match lives {
        Lives::Store(c) => {
            let door = at.door.ok_or_else(gone)?;
            let joined = record::joined_into(door, &c.id).map_err(|e| words(&e))?;
            let every: Vec<&Client> = std::iter::once(c).chain(joined.iter()).collect();
            Named { ids: every.iter().map(|c| c.id.clone()).collect(), profiles: every.iter().map(|c| c.profile.clone()).filter(|p| !p.is_empty()).collect(), all }
        }
        Lives::File(p) => Named { ids: Vec::new(), profiles: vec![p.id.clone()], all },
    })
}

impl Named {
    /// Whether `reference` (an invoice's or a project's client) is billed as this client: its
    /// address (or a joined one's), or as `clients::resolve` finds its profile: its profile, a
    /// card of it, its card's name or organisation.
    fn bills(&self, reference: &str, contacts: &[Contact]) -> bool {
        let address = |id: &String| clients::client_uri(id);
        self.ids.iter().any(|id| address(id) == reference.trim()) || clients::resolve(reference, &self.all, contacts).1.is_some_and(|p| self.profiles.contains(&p.id) || self.ids.iter().any(|id| address(id) == p.id))
    }
}

/// Whether an invoice of `here` bills the client `lives`: by the clients' tie index (joins
/// followed), as `clients::resolve` bills it (`Named::bills`), or an external invoice tied to it
/// or to a client joined into it.
fn billed(at: &Where, lives: &Lives, named: &Named, here: &Invoices, contacts: &[Contact], profiles: &Clients) -> Result<bool, String> {
    if here.external.iter().any(|e| named.ids.contains(e)) || here.all.iter().any(|i| named.bills(&i.client_ref, contacts)) {
        return Ok(true);
    }
    let Lives::Store(c) = lives else { return Ok(false) };
    let door = at.door.ok_or_else(gone)?;
    let every = record::every(door).map_err(|e| words(&e))?.items;
    let invoices = sioul_core::invoice::for_clients::named(&here.all);
    let sources = clients::ties::Sources { contacts, invoices: &invoices, profiles: Some(profiles), ..clients::ties::Sources::default() };
    let index = clients::ties::Index::build(door, &every, &sources);
    Ok(index.of_client(&c.id).iter().any(|t| t.how == clients::ties::TieHow::Invoice))
}

/// Why client `id` stays when its Delete asks (the owner's decision of 25 December 2026, 22:10,
/// and review 59): an invoice bills it (`billed`); this device cannot say (an invoice or a draft
/// that does not read, the invoices not all held here); it, or a client joined into it, has a
/// file of its own (a description, notes, rows, documents: what the person wrote is never taken
/// with it). None: nothing keeps it.
pub(crate) fn stays(at: &Where, id: &str, here: &Invoices, contacts: &[Contact]) -> Result<Option<String>, String> {
    let profiles = profiles_of(at.file)?;
    let lives = find(at, id, &profiles)?;
    if !here.held {
        return Ok(Some(tr().text("thing-client-invoices-not-here", None)));
    }
    if let Some(name) = here.unread.first() {
        return Ok(Some(say("thing-client-invoices-unread", &[("name", name.clone())])));
    }
    let named = named(at, &lives, &profiles)?;
    if billed(at, &lives, &named, here, contacts, &profiles)? {
        return Ok(Some(tr().text("thing-client-keeps-invoices", None)));
    }
    if let (Lives::Store(c), Some(door)) = (&lives, at.door)
        && record::holds_a_file(door, &c.id).map_err(|e| words(&e))?
    {
        return Ok(Some(tr().text("thing-client-keeps-file", None)));
    }
    Ok(None)
}

/// The titles of the projects whose client is client `id` (`Named::bills`): their client names
/// nothing once it is removed, said in its Delete's line (review 59 R59-12).
pub(crate) fn projects_naming(at: &Where, id: &str, projects: &[sioul_core::projects::Project], contacts: &[Contact]) -> Result<Vec<String>, String> {
    let profiles = profiles_of(at.file)?;
    let lives = find(at, id, &profiles)?;
    let named = named(at, &lives, &profiles)?;
    Ok(projects.iter().filter(|p| p.client.as_deref().is_some_and(|c| !c.trim().is_empty() && named.bills(c, contacts))).map(|p| p.title.clone()).collect())
}

/// What a client's Delete leaves out of the lists while Undo's seconds run: its address, a
/// profile alone's by its card's id (`sioul:client/profile:<id>`, review 61 R61-10: it stayed in
/// the invoices' picker meanwhile).
pub(crate) fn hidden_while_removed(id: &str) -> String {
    sioul_core::clients::client_uri(id)
}

/// Whether profile `p`, as `Clients::load` lists them (a profile of the file by its id, a client
/// of the store by its address), is a client's whose Delete waits for Undo's seconds (`hidden`:
/// the addresses `hidden_while_removed` gave, `mail::hidden_later`): the store's client itself,
/// a profile alone, or the profile of the file a listed client of the store names (`listed`).
pub(crate) fn removing(p: &Profile, hidden: &std::collections::BTreeSet<String>, listed: &[Client]) -> bool {
    hidden.contains(&p.id) || hidden.contains(&hidden_while_removed(&format!("{PROFILE}{}", p.id))) || listed.iter().any(|c| c.profile == p.id && hidden.contains(&c.uri()))
}

/// Client `id` taken out: its Delete once Undo's seconds are past, or « Annuler » right after
/// it was made (`make` never gives a client there already). Asked again first (`stays`: an
/// invoice or a file made meanwhile keeps it). **Only its own record goes**: the store's record
/// and those joined into it (`record::remove`: never purged, never marked erased, never a file of
/// it), and the profiles they came from out of `sioul-clients.toml` (one another client still
/// names stays); a profile alone, out of the file.
///
/// **An extension's client** (a person of a set the extension says are clients: `from` set) is
/// said « Not a client » instead (`extension::decline`: its record kept, out of the lists, and
/// its person's mark kept so), as its set's next refresh would make it again from the same card
/// (`extension::take`, review 61 R61-1). A person of a set among the records removed (its mark
/// noted on a client made by hand, or on one joined into it) is kept « not a client » by that mark
/// (`extension::mark_declined`) for the same reason. Both are records of the client alone.
pub(crate) fn remove_now(at: &Where, id: &str, here: &Invoices, contacts: &[Contact], today: jiff::civil::Date) -> Result<(), String> {
    if let Some(why) = stays(at, id, here, contacts)? {
        return Err(why);
    }
    let profiles = profiles_of(at.file)?;
    take_out(at, find(at, id, &profiles)?, today)
}

/// « Annuler » right after « Créer » (review 61 R61-5, R61-6): what that make wrote taken back,
/// without Delete's refusals of what was there before it (the invoices this device cannot answer
/// for; a draft naming its card, its person or its organisation, which bills that card again once
/// the new client is gone). Only what names it by its own address or profile since it was made
/// (an invoice, a draft, an external invoice's tie), or a file written for it, keeps it, said
/// why. Then as Delete, its own record alone (`take_out`). A profile alone (`profile:<id>`) is
/// that profile alone out of the file, never a client found through it (one that arrived holding
/// the same card meanwhile and that the move gave it to).
pub(crate) fn unmake_now(at: &Where, id: &str, here: &Invoices, today: jiff::civil::Date) -> Result<(), String> {
    let profiles = profiles_of(at.file)?;
    if let Some(profile) = id.strip_prefix(PROFILE) {
        if here.all.iter().any(|i| i.client_ref.trim() == profile) {
            return Err(tr().text("thing-client-keeps-invoices", None));
        }
        return clients::remove(at.file, profile).map(|_| ());
    }
    let lives = find(at, id, &profiles)?;
    let named = named(at, &lives, &profiles)?;
    let names_it = |reference: &str| named.ids.iter().any(|i| clients::client_uri(i) == reference.trim()) || named.profiles.iter().any(|p| p == reference.trim());
    if here.external.iter().any(|e| named.ids.contains(e)) || here.all.iter().any(|i| names_it(&i.client_ref)) {
        return Err(tr().text("thing-client-keeps-invoices", None));
    }
    if let (Lives::Store(c), Some(door)) = (&lives, at.door)
        && record::holds_a_file(door, &c.id).map_err(|e| words(&e))?
    {
        return Err(tr().text("thing-client-keeps-file", None));
    }
    take_out(at, lives, today)
}

/// What a client's Delete or its make's « Annuler » takes, once nothing keeps it: its own
/// record and those joined into it, or « Not a client » for an extension's client, and the
/// profiles they came from out of the file (`remove_now`). Their cards are noted as moved
/// (`moving::note_cards_gone`), so that no move makes a client of them again.
fn take_out(at: &Where, lives: Lives, today: jiff::civil::Date) -> Result<(), String> {
    match lives {
        Lives::Store(c) => {
            let door = at.door.ok_or_else(gone)?;
            // Their cards noted as moved first, before any record goes: a project or an invoice
            // naming one makes no client of it again (review 63 R63-2), nor does a move pass read
            // between the removal and the note (review 65 R65-3); a list that does not read stops
            // the Delete before anything is taken out.
            let joined = record::joined_into(door, &c.id).map_err(|e| words(&e))?;
            let going: Vec<Client> = std::iter::once(c.clone()).chain(joined.iter().cloned()).collect();
            clients::moving::note_cards_gone(door, &going).map_err(|e| words(&e))?;
            let went = if c.from.is_empty() {
                // Before the gate its billing identity lives in its profile alone: written whole
                // into its record first, so that the record's earlier version the store keeps once
                // removed holds it, as the docs say (review 61 R61-4).
                if let Some(profile) = profiles_of(at.file)?.list.iter().find(|p| !c.profile.is_empty() && p.id == c.profile) {
                    record::change(door, &c.id, &Change { billing_whole: Some(Billing::from(profile)), ..Change::default() }).map_err(|e| words(&e))?;
                }
                let removed = record::remove(door, &c.id).map_err(|e| words(&e))?;
                for mark in removed.iter().map(|r| r.mark.as_str()).filter(|m| !m.is_empty()) {
                    clients::extension::mark_declined(door, mark, today).map_err(|e| words(&e))?;
                }
                removed
            } else {
                std::iter::once(clients::extension::decline(door, &c.id, today).map_err(|e| words(&e))?).chain(joined).collect()
            };
            let still: Vec<Client> = record::every(door).map_err(|e| words(&e))?.items.into_iter().filter(|s| !went.iter().any(|w| w.id == s.id)).collect();
            for profile in went.iter().map(|r| r.profile.as_str()).filter(|p| !p.is_empty()) {
                if !still.iter().any(|c| c.profile == profile) {
                    clients::remove(at.file, profile)?;
                }
            }
            Ok(())
        }
        Lives::File(p) => clients::remove(at.file, &p.id).map(|_| ()),
    }
}

/// The lists a client's card chooses from: its types (a business, a person, a public body),
/// and the contact cards, by their names.
pub(crate) fn kinds() -> Vec<Value> {
    ["business", "consumer", "public"].iter().map(|k| json!({ "value": k, "word": tr().text(&format!("invoices-client-kind-{k}"), None) })).collect()
}

/// The contact cards as a client's « Its contact card » offers them: unsaid first, then by name.
pub(crate) fn cards(contacts: &[Contact]) -> Vec<Value> {
    let mut named: Vec<(String, String)> = contacts
        .iter()
        .filter(|c| !c.uid.trim().is_empty())
        .map(|c| {
            let name = match (c.name.trim(), c.org.trim()) {
                ("", org) => org.to_string(),
                (name, "") => name.to_string(),
                (name, org) => format!("{name} ({org})"),
            };
            (name, c.uid.clone())
        })
        .filter(|(name, _)| !name.is_empty())
        .collect();
    named.sort();
    std::iter::once(json!({ "value": "", "word": "—" })).chain(named.into_iter().map(|(word, value)| json!({ "value": value, "word": word }))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::clients::door::Memory;

    /// A folder of its own for one test's profiles' file, gone at its end.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("sioul-clientcard-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
        fn file(&self) -> std::path::PathBuf {
            clients::file_in(&self.0)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A profile as a person and an older Sioul wrote it: a comment, a key Sioul does not
    /// know, an identifier left unprinted, a delivery address, its terms.
    const WRITTEN: &str = "# Clients\n[[client]]\nid = \"lumen\"\ncontact = \"sioul:contact/c-41\"\nkind = \"business\"\n# Since the first job.\nname = \"Studio Lumen SARL\"\naddress = { lines = [\"12\\u00a0rue de l'Exemple\", \"Bâtiment B\"], postcode = \"75011\", city = \"Paris\", country = \"FR\" }\ndelivery = { lines = [\"Entrepôt\"], postcode = \"69001\", city = \"Lyon\", country = \"FR\" }\nids = [{ kind = \"siren\", value = \"904 123 452\", printed = false }, { kind = \"vat\", value = \"FR12904123452\", printed = true }]\nlanguage = \"fr\"\ncurrency = \"EUR\"\nterms_days = 45\nend_of_month = true\nemail = \"compta@example.org\"\norder = \"PO-7\"\nmood = \"kept by a newer Sioul\"\n";

    fn lumen() -> Contact {
        Contact { uid: "c-41".into(), name: "Lou Exemple".into(), org: "Studio Lumen".into(), ..Contact::default() }
    }

    /// What every invoice of it prints: its client as a draft naming its card resolves it, as
    /// its client of the store bills it (when there is one), and the whole page of each.
    fn printed(at: &Where, id: &str) -> Vec<(sioul_core::invoice::Client, String)> {
        let profiles = Clients::read_file(at.file.parent().unwrap()).unwrap();
        let mut billed = vec![clients::resolve("sioul:contact/c-41", &profiles, &[lumen()]).0];
        if let Some(door) = at.door {
            billed.push(record::find(door, id).unwrap().unwrap().invoice_client(&profiles, &[lumen()]));
        }
        let page = |client: &sioul_core::invoice::Client| {
            let invoice = Invoice { number: "2026-001".into(), date: "2026-12-25".into(), client_ref: "sioul:contact/c-41".into(), client: client.clone(), ..Invoice::default() };
            sioul_core::invoice::html::html(&invoice, &sioul_core::i18n::Translator::new("fr"))
        };
        billed.into_iter().map(|c| (c.clone(), page(&c))).collect()
    }

    /// Every field of a client read, then each written back as read through `things::value_for`
    /// (the card's no-op), its name its card gives and its agreed day too: the profiles' file is
    /// the same byte for byte, the record the same, and an invoice prints the same client and the
    /// same page, before the gate (its billing in the file) and with no store (a profile alone).
    #[test]
    fn a_client_read_and_written_back_as_read_changes_nothing() {
        sioul_core::config::stand_ins_only();
        for with_store in [true, false] {
            let folder = Folder::new(if with_store { "store" } else { "alone" });
            std::fs::write(folder.file(), WRITTEN).unwrap();
            let door = Memory::new();
            let file = folder.file();
            let at = Where { file: &file, door: with_store.then_some(&door as &dyn Door) };
            // The move's client, its billing still the profile's (before the gate).
            let id = if with_store {
                let client = Client { id: record::card_id("c-41"), cards: vec!["c-41".into()], profile: "lumen".into(), ..Client::default() };
                sioul_core::clients::moving::apply(&door, &sioul_core::clients::moving::Plan { clients: [(client.id.clone(), client.clone())].into_iter().collect(), ..Default::default() }, None).unwrap();
                client.id
            } else {
                format!("{PROFILE}lumen")
            };
            assert_eq!(card_id_of_profile(at.door, "lumen"), id);
            let before = printed(&at, &id);
            assert!(before.iter().all(|(c, page)| c.name == "Studio Lumen SARL" && page.contains("Studio Lumen SARL")), "{before:?}");
            assert_eq!(before.len(), if with_store { 2 } else { 1 });
            let record = read(&at, &id, &[lumen()]).unwrap();
            assert_eq!(record["billing"]["ids"][0], json!({ "kind": "siren", "value": "904 123 452", "printed": false }));
            assert_eq!(record["billing"]["delivery"]["city"], "Lyon");
            assert_eq!(record["billing"]["terms_days"], 45);
            let held = door.paths().into_iter().map(|p| door.read_text(&p).unwrap()).collect::<Vec<_>>();
            // Each value as the card sends it back, through what the card's writes go through
            // (`things::value_for`: an address's entry kept, a flag's value, review 59 R59-10).
            let sheet = sioul_core::sheets::sheet("client").unwrap();
            let fixed: Vec<&str> = record["fixed"].as_array().map(|f| f.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            for spot in sheet.spots.iter().filter(|s| !fixed.contains(&s.field)) {
                let value = spot.field.split('.').try_fold(&record, |at, part| at.get(part)).cloned().unwrap_or(Value::Null);
                let sent = crate::things::value_for(spot, &value).unwrap();
                write_field(&at, &id, spot.field, &sent, &[lumen()]).unwrap_or_else(|e| panic!("{}: {e}", spot.field));
            }
            assert_eq!(std::fs::read_to_string(folder.file()).unwrap(), WRITTEN, "the profiles' file byte for byte");
            assert_eq!(door.paths().into_iter().map(|p| door.read_text(&p).unwrap()).collect::<Vec<_>>(), held, "the store as it was");
            assert_eq!(read(&at, &id, &[lumen()]).unwrap(), record, "read again the same");
            assert_eq!(printed(&at, &id), before, "an invoice prints the same");
        }
    }

    /// A field changed lands where the client lives now: before the gate in its profile, every
    /// other key, comment and identifier as written; once adopted (the gate passed), in its
    /// record; a profile alone in the file. An address's country typed as its name is its code.
    #[test]
    fn a_change_lands_where_the_client_lives() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("lands");
        std::fs::write(folder.file(), WRITTEN).unwrap();
        let door = Memory::new();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let client = Client { id: record::card_id("c-41"), cards: vec!["c-41".into()], profile: "lumen".into(), ..Client::default() };
        sioul_core::clients::moving::apply(&door, &sioul_core::clients::moving::Plan { clients: [(client.id.clone(), client.clone())].into_iter().collect(), ..Default::default() }, None).unwrap();
        // Another country typed by its name (review 59 R59-10: the same one is no change at all).
        let address = json!({ "lines": ["12\u{a0}rue de l'Exemple", "Bâtiment B"], "postcode": "75012", "city": "Paris", "country": "Belgique" });
        write_field(&at, &client.id, "billing.address", &address, &[lumen()]).unwrap();
        let text = std::fs::read_to_string(folder.file()).unwrap();
        assert!(text.contains("postcode = \"75012\"") && text.contains("country = \"BE\"") && text.contains("# Since the first job.") && text.contains("mood = ") && text.contains("printed = false"), "{text}");
        assert!(record::read(&door, &client.id).unwrap().unwrap().billing.address.postcode.is_empty(), "nothing in the record before the gate");

        // Through the gate: adopted, the file no longer holds it; the card writes the record.
        sioul_core::clients::moving::adopt(&door, &folder.file()).unwrap();
        write_field(&at, &client.id, "billing.order", &json!("PO-8"), &[lumen()]).unwrap();
        assert_eq!(record::read(&door, &client.id).unwrap().unwrap().billing.order, "PO-8");
        assert!(!std::fs::read_to_string(folder.file()).unwrap().contains("PO-8"));
        assert_eq!(read(&at, &format!("{PROFILE}lumen"), &[lumen()]).unwrap()["billing"]["order"], "PO-8", "its profile's id finds the client that adopted it");
    }


    /// The move's client of profile « lumen » (card c-41), its billing still the profile's.
    fn lumen_in(door: &dyn Door) -> Client {
        let client = Client { id: record::card_id("c-41"), cards: vec!["c-41".into()], profile: "lumen".into(), ..Client::default() };
        put(door, &client);
        client
    }

    /// A client written as the move writes one (`moving::apply`).
    fn put(door: &dyn Door, client: &Client) {
        sioul_core::clients::moving::apply(door, &sioul_core::clients::moving::Plan { clients: [(client.id.clone(), client.clone())].into_iter().collect(), ..Default::default() }, None).unwrap();
    }

    /// A sealed store of the test's own on the disk, under its folder: the clients' real door.
    fn sealed(folder: &Folder, name: &str) -> sioul_core::clients::door::Sealed {
        let folders = sioul_core::sealed::Folders::under(&folder.0.join(name));
        let store = sioul_core::sealed::Store::create(&folders, &sioul_core::sealed::RootKey::from_bytes([7u8; 32]), sioul_core::sealed::Options::default()).unwrap();
        sioul_core::clients::door::Sealed::here_only(std::sync::Arc::new(store))
    }

    /// Invoices held here, none of them.
    fn none_here() -> Invoices {
        Invoices { held: true, ..Invoices::default() }
    }

    /// The day a test's Delete runs.
    fn day() -> jiff::civil::Date {
        jiff::civil::date(2026, 12, 25)
    }

    /// Review 59 R59-1: a client's Delete and its « Annuler » never take what the person wrote.
    /// On the real sealed store and in memory: a client with a note and a scanned contract (or
    /// one joined into it with a note) stays, said why, past Undo's seconds too, the store's own
    /// removal refuses it, and its note, its scan, its record and its profile are there after,
    /// byte for byte; nothing is purged, no erased mark is written.
    #[test]
    fn a_client_s_delete_never_takes_what_the_person_wrote() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete-file");
        let real = sealed(&folder, "store");
        let memory = Memory::new();
        let settings = sioul_core::clients::template::Settings::default();
        let keeps_file = tr().text("thing-client-keeps-file", None);
        for (name, door) in [("sealed", &real as &dyn Door), ("memory", &memory as &dyn Door)] {
            std::fs::write(folder.file(), WRITTEN).unwrap();
            let file = folder.file();
            let at = Where { file: &file, door: Some(door) };
            let client = lumen_in(door);
            let note = clients::file::write_note(door, &client.id, &clients::file::Note { title: "First call".into(), text: "What I noted after the call.".into(), ..Default::default() }, &settings).unwrap();
            let scan = clients::file::attach(door, &client.id, "contract.pdf", "", "", "application/pdf", b"%PDF-1.7 a scanned contract", &settings).unwrap();
            assert_eq!(stays(&at, &client.id, &none_here(), &[lumen()]).unwrap(), Some(keeps_file.clone()), "{name}: Delete refused");
            assert_eq!(remove_now(&at, &client.id, &none_here(), &[lumen()], day()), Err(keeps_file.clone()), "{name}: past Undo's seconds, or its « Annuler » right after making");
            assert!(record::remove(door, &client.id).is_err(), "{name}: the store's own removal refuses a client with a file");
            assert_eq!(clients::file::note(door, &client.id, &note.id).unwrap().unwrap().text.trim(), "What I noted after the call.", "{name}: the note");
            assert_eq!(clients::file::attachment_bytes(door, &client.id, &scan.id).unwrap(), b"%PDF-1.7 a scanned contract", "{name}: the scan");
            assert!(record::read(door, &client.id).unwrap().is_some(), "{name}: the record");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), WRITTEN, "{name}: the profile");
            assert!(sioul_core::clients::keep::erased(door).unwrap().is_empty(), "{name}: no erased mark");

            // A client whose file is one joined into it (Same as…): the same.
            let host = Client { id: record::card_id("c-50"), cards: vec!["c-50".into()], ..Client::default() };
            let joined = Client { id: record::card_id("c-51"), joined: host.id.clone(), ..Client::default() };
            put(door, &host);
            // Its note written before it was joined, as another device's may be still lying there.
            put(door, &Client { joined: String::new(), ..joined.clone() });
            let theirs = clients::file::write_note(door, &joined.id, &clients::file::Note { title: "Old".into(), text: "Kept.".into(), ..Default::default() }, &settings).unwrap();
            record::change(door, &joined.id, &record::Change { joined: Some(host.id.clone()), ..Default::default() }).unwrap();
            assert_eq!(remove_now(&at, &host.id, &none_here(), &[], day()), Err(keeps_file.clone()), "{name}: a joined client's file");
            assert_eq!(clients::file::note(door, &joined.id, &theirs.id).unwrap().unwrap().text.trim(), "Kept.");
            assert!(record::read(door, &host.id).unwrap().is_some() && record::read(door, &joined.id).unwrap().is_some());
        }
        assert!(memory.purged.lock().unwrap().is_empty(), "nothing purged");
    }

    /// Review 59 R59-1: a client without a file and without invoices goes alone: its record (the
    /// store keeps its earlier versions) and the clients joined into it, its profile out of the
    /// file, every other profile kept; no erased mark, nothing purged, its card's id made again
    /// as it was; no move makes it again.
    #[test]
    fn a_client_without_a_file_goes_alone() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete-alone");
        let real = sealed(&folder, "store");
        let memory = Memory::new();
        let other = "[[client]]\nid = \"other\"\nname = \"Atelier Autre\"\n";
        for (name, door) in [("sealed", &real as &dyn Door), ("memory", &memory as &dyn Door)] {
            std::fs::write(folder.file(), format!("{WRITTEN}{other}")).unwrap();
            let file = folder.file();
            let at = Where { file: &file, door: Some(door) };
            let client = lumen_in(door);
            let joined = Client { id: record::card_id("c-42"), joined: client.id.clone(), ..Client::default() };
            put(door, &joined);
            assert_eq!(stays(&at, &client.id, &none_here(), &[lumen()]).unwrap(), None, "{name}");
            remove_now(&at, &client.id, &none_here(), &[lumen()], day()).unwrap();
            assert!(record::read(door, &client.id).unwrap().is_none() && record::read(door, &joined.id).unwrap().is_none(), "{name}: its record and the joined one's");
            let left = Clients::read_file(&folder.0).unwrap();
            assert!(left.get("lumen").is_none() && left.get("other").is_some(), "{name}: its profile out, the other kept");
            assert!(sioul_core::clients::keep::erased(door).unwrap().is_empty() && !record::was_erased(door, &client.id).unwrap(), "{name}: never erased");
            // No move makes it again; made again by the person, the same id.
            put(door, &client);
            assert!(record::read(door, &client.id).unwrap().is_none(), "{name}: the move leaves it out");
            assert_eq!(record::make_new(door, "", &["c-41".into()], Billing::default()).unwrap().id, client.id, "{name}: its card's id again");
        }
        assert!(memory.purged.lock().unwrap().is_empty(), "nothing purged");
        assert!(memory.removed_kept().contains(&record::record_path(&record::card_id("c-41"))), "its earlier versions kept by the store");
    }

    /// A door in memory that keeps the last bytes of each file it removes: what the store's
    /// earlier version of it holds.
    #[derive(Default)]
    struct Keeping {
        inner: Memory,
        last: std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
    }

    impl Door for Keeping {
        fn read(&self, path: &str) -> Result<Option<sioul_core::clients::door::Opened>, clients::Error> {
            self.inner.read(path)
        }
        fn write(&self, path: &str, bytes: &[u8], expect: sioul_core::clients::door::Expect) -> Result<u64, clients::Error> {
            self.inner.write(path, bytes, expect)
        }
        fn remove(&self, path: &str) -> Result<bool, clients::Error> {
            if let Some(opened) = self.inner.read(path)? {
                self.last.lock().unwrap().insert(path.to_string(), opened.bytes);
            }
            self.inner.remove(path)
        }
        fn list(&self, folder: &str) -> Result<Vec<String>, clients::Error> {
            self.inner.list(folder)
        }
        fn folders(&self, under: &str) -> Result<Vec<String>, clients::Error> {
            self.inner.folders(under)
        }
        fn purge(&self, path: &str) -> Result<bool, clients::Error> {
            self.inner.purge(path)
        }
        fn purge_under(&self, folder: &str) -> Result<usize, clients::Error> {
            self.inner.purge_under(folder)
        }
    }

    /// Review 61 R61-4: a client of the store deleted before the gate, its billing identity in
    /// its profile alone: the record's last version, which the store keeps once it is removed,
    /// holds that identity (its legal name, its SIREN), never an empty one.
    #[test]
    fn a_client_deleted_before_the_gate_keeps_its_billing_in_its_last_version() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete-billing");
        std::fs::write(folder.file(), WRITTEN).unwrap();
        let door = Keeping::default();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door as &dyn Door) };
        let client = lumen_in(&door);
        assert_eq!(record::read(&door, &client.id).unwrap().unwrap().billing, Billing::default(), "precondition: its billing in its profile alone");
        remove_now(&at, &client.id, &none_here(), &[lumen()], day()).unwrap();
        let last = door.last.lock().unwrap().get(&record::record_path(&client.id)).cloned().expect("its record removed");
        let last = String::from_utf8_lossy(&last);
        assert!(last.contains("Studio Lumen SARL") && last.contains("904 123 452"), "{last}");
        assert!(record::read(&door, &client.id).unwrap().is_none(), "removed");
    }

    /// Review 65 R65-3: the cards are noted as moved before any record goes. An extension's
    /// client, the list of moved cards damaged: its Delete is refused and it is not said « Not a
    /// client » (the decline was written first, the note failing after, so its profile stayed a
    /// profile alone in every list).
    #[test]
    fn a_delete_notes_the_cards_before_any_record_goes() {
        use sioul_core::extensions::reply::{ContactSet, Person};
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete-order");
        let door = Memory::new();
        let set = ContactSet { id: "clients".into(), name: "Clients".into(), clients: true, people: vec![Person { id: "p-1".into(), name: "Marie Exemple".into(), ..Person::default() }], ..ContactSet::default() };
        let mark = sioul_core::extensions::person_mark("booking", "clients", "p-1");
        let card = folder.0.join("a.vcf");
        std::fs::write(&card, "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:card-a\r\nFN:Someone\r\nEND:VCARD\r\n").unwrap();
        clients::extension::take(&door, "booking", &set, &[(mark.clone(), card)], true).unwrap();
        let marie = record::read(&door, &clients::extension::mark_id(&mark)).unwrap().unwrap();
        assert_eq!(marie.from, "booking/clients", "precondition: the set's client");
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door as &dyn Door) };
        door.damage(sioul_core::clients::moving::MOVED);
        assert!(remove_now(&at, &marie.id, &none_here(), &[], day()).is_err(), "refused: its cards could not be noted");
        assert_eq!(record::read(&door, &marie.id).unwrap().unwrap().declined, None, "never said « Not a client »");
        assert!(!clients::extension::is_declined(&door, &mark).unwrap_or(false), "its mark not declined");
    }

    /// A billing profile made by an invoice's draft has its client of the store at once, so that
    /// its page opens without a restart; one there is never made twice; with no store, its profile.
    #[test]
    fn a_profile_made_by_an_invoice_has_its_client_at_once() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("of-new");
        let (door, file) = (Memory::new(), folder.file());
        let made = clients::change_where_it_lives_with(&file, "", &ProfileChange { name: Some("Marie Exemple".into()), kind: Some("consumer".into()), ..ProfileChange::default() }, Some(&door as &dyn Door)).unwrap();
        assert!(record::list(&door).unwrap().items.is_empty(), "the profile alone: its page would not open");
        assert_eq!(client_of_new(&Where { file: &file, door: None }, &made).unwrap(), format!("{PROFILE}{made}"));
        let at = Where { file: &file, door: Some(&door as &dyn Door) };
        let id = client_of_new(&at, &made).unwrap();
        let listed = record::list(&door).unwrap().items;
        assert_eq!(listed.iter().map(|c| (c.id.as_str(), c.profile.as_str())).collect::<Vec<_>>(), [(id.as_str(), made.as_str())]);
        assert_eq!(client_of_new(&at, &made).unwrap(), id, "once");
        // The draft's editor takes that way.
        let traits = include_str!("invoices.rs").split("pub(crate) fn set_client_traits(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(traits.contains("Ok(made) if profile.is_none() =>") && traits.contains("clientcard::client_of_new("), "{traits}");
    }

    /// Review 61 R61-1: an extension's client deleted is never made again by its set's next
    /// refresh. A set's own client is said « Not a client » (its record kept out of the lists, its
    /// person's mark kept so); a person of the set noted on a client made by hand goes with that
    /// client's record, kept « not a client » by its mark. `extension::take` with the same cards
    /// then makes nobody, on the real sealed store and in memory; nothing purged, never erased.
    #[test]
    fn an_extension_s_client_deleted_is_not_made_again() {
        use sioul_core::extensions::reply::{ContactSet, Person};
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete-set");
        let real = sealed(&folder, "store");
        let memory = Memory::new();
        let person = |id: &str, name: &str| Person { id: id.into(), name: name.into(), ..Person::default() };
        let set = ContactSet { id: "clients".into(), name: "Clients".into(), clients: true, people: vec![person("p-1", "Marie Exemple"), person("p-2", "Robin Exemple")], ..ContactSet::default() };
        let mark = |id: &str| sioul_core::extensions::person_mark("booking", "clients", id);
        let card = |name: &str, uid: &str| {
            let path = folder.0.join(name);
            std::fs::write(&path, format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:Someone\r\nEND:VCARD\r\n")).unwrap();
            path
        };
        let cards = vec![(mark("p-1"), card("a.vcf", "card-a")), (mark("p-2"), card("b.vcf", "card-b"))];
        for (name, door) in [("sealed", &real as &dyn Door), ("memory", &memory as &dyn Door)] {
            let file = folder.file();
            let at = Where { file: &file, door: Some(door) };
            // Robin's card held first by a client made by hand: the set notes its mark on it.
            let robin = record::make_new(door, "Robin", &["card-b".into()], Billing::default()).unwrap();
            let taken = clients::extension::take(door, "booking", &set, &cards, true).unwrap();
            assert_eq!((taken.made, taken.known), (1, 1), "{name}");
            let marie = record::read(door, &clients::extension::mark_id(&mark("p-1"))).unwrap().unwrap();
            assert_eq!(marie.from, "booking/clients", "{name}");
            assert_eq!(record::read(door, &robin.id).unwrap().unwrap().mark, mark("p-2"), "{name}");
            for id in [&marie.id, &robin.id] {
                assert_eq!(stays(&at, id, &none_here(), &[]).unwrap(), None, "{name}: nothing keeps it");
                remove_now(&at, id, &none_here(), &[], day()).unwrap();
            }
            assert!(record::list(door).unwrap().items.is_empty(), "{name}: both out of the lists");
            assert_eq!(record::read(door, &marie.id).unwrap().unwrap().declined, Some(day()), "{name}: the set's client said « Not a client », its record kept");
            assert!(record::read(door, &robin.id).unwrap().is_none(), "{name}: the hand-made client's record gone");
            assert!(clients::extension::is_declined(door, &mark("p-1")).unwrap() && clients::extension::is_declined(door, &mark("p-2")).unwrap(), "{name}: both marks kept");
            // The set's next refresh, with the same cards: nobody made again.
            let again = clients::extension::take(door, "booking", &set, &cards, true).unwrap();
            assert_eq!((again.made, again.declined), (0, 2), "{name}");
            assert!(record::list(door).unwrap().items.is_empty(), "{name}: still out of the lists");
            assert!(clients::keep::erased(door).unwrap().is_empty(), "{name}: never erased");
        }
        assert!(memory.purged.lock().unwrap().is_empty(), "nothing purged");
    }

    /// Review 63 R63-2: a client deleted whose card a project names is not made again by the
    /// move. An extension's client said « Not a client » (its record kept, declined), and a client
    /// made by hand that held the card as its second one: the move's plan, read with the records
    /// as they are here and as another device reads it before they arrive, makes no client of
    /// either card. Only the moved keys are written: nothing purged, nothing erased.
    #[test]
    fn a_client_deleted_is_not_made_again_from_a_project_s_card() {
        use sioul_core::clients::moving;
        use sioul_core::extensions::reply::{ContactSet, Person};
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete-project-card");
        let door = Memory::new();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let set = ContactSet { id: "clients".into(), name: "Clients".into(), clients: true, people: vec![Person { id: "p-1".into(), name: "Marie Exemple".into(), ..Person::default() }], ..ContactSet::default() };
        let mark = sioul_core::extensions::person_mark("booking", "clients", "p-1");
        let vcf = folder.0.join("a.vcf");
        std::fs::write(&vcf, "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:card-a\r\nFN:Someone\r\nEND:VCARD\r\n").unwrap();
        assert_eq!(clients::extension::take(&door, "booking", &set, &[(mark.clone(), vcf)], true).unwrap().made, 1);
        let marie = clients::extension::mark_id(&mark);
        // Made by hand: its id its first card's, « card-b » its second card.
        let robin = record::make_new(&door, "Robin", &["card-r".into(), "card-b".into()], Billing::default()).unwrap();
        let projects: Vec<sioul_core::projects::Project> = ["card-a", "card-b"]
            .iter()
            .map(|uid| sioul_core::projects::Project { id: format!("p-{uid}"), title: "P".into(), client: Some(format!("sioul:contact/{uid}")), ..Default::default() })
            .collect();
        let pass = |existing: &[Client]| moving::apply(&door, &moving::plan(&Clients::default(), &[], &[], &projects, &[], existing), None).unwrap();
        assert_eq!(pass(record::every(&door).unwrap().items.as_slice()).clients, 0, "both cards held: nothing to make");
        for id in [&marie, &robin.id] {
            remove_now(&at, id, &none_here(), &[], day()).unwrap();
        }
        assert_eq!(record::read(&door, &marie).unwrap().unwrap().declined, Some(day()), "« Not a client », its record kept");
        assert!(record::read(&door, &robin.id).unwrap().is_none());
        assert_eq!(pass(record::every(&door).unwrap().items.as_slice()).clients, 0, "the records as they are here");
        assert_eq!(pass(&[]).clients, 0, "another device, before the records arrive");
        assert!(record::list(&door).unwrap().items.is_empty(), "no client of either card");
        for uid in ["card-a", "card-b"] {
            assert!(record::read(&door, &record::card_id(uid)).unwrap().is_none(), "{uid}");
        }
        assert!(clients::keep::erased(&door).unwrap().is_empty(), "never erased");
        assert!(door.purged.lock().unwrap().is_empty(), "nothing purged");
    }

    /// Review 59 R59-2 and R59-4: a new client never takes a card another client holds (said
    /// whose, gate shut and open, a profile alone's too), and nothing is written; « Annuler »
    /// right after making takes what that make wrote alone (its record, its profile), the other
    /// client, its note and its profile as they were; made again, the same card's client is
    /// made again with its card's id, before the gate and past it (never an erased id).
    #[test]
    fn a_new_client_and_its_undo_never_touch_another() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("make");
        let door = Memory::new();
        std::fs::write(folder.file(), WRITTEN).unwrap();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let x = lumen_in(&door);
        let settings = sioul_core::clients::template::Settings::default();
        let note = clients::file::write_note(&door, &x.id, &clients::file::Note { title: "X".into(), text: "Mine.".into(), ..Default::default() }, &settings).unwrap();
        let store_before: Vec<_> = door.paths().into_iter().map(|p| (p.clone(), door.read_text(&p).unwrap())).collect();
        let taken = say("thing-client-card-taken-by", &[("name", "Studio Lumen SARL".to_string())]);
        let record = json!({ "name": "Lou Exemple", "cards": "c-41", "billing": { "kind": "public", "name": "Mairie Exemple", "address": { "lines": ["1 Place"], "city": "Lyon", "country": "France" } } });
        for gate in [false, true] {
            assert_eq!(make(&at, gate, &record, &[lumen()]), Err(taken.clone()), "gate open: {gate}");
        }
        let alone = Where { file: &file, door: None };
        assert_eq!(make(&alone, false, &record, &[lumen()]), Err(taken.clone()), "a profile alone holds it");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), WRITTEN, "nothing written in the file");
        assert_eq!(door.paths().into_iter().map(|p| (p.clone(), door.read_text(&p).unwrap())).collect::<Vec<_>>(), store_before, "nothing written in the store");

        let fresh = json!({ "name": "Robin Exemple", "cards": "c-77", "billing": { "kind": "consumer", "address": { "lines": ["2 Rue"], "city": "Nantes", "country": "France" } } });
        for round in 0..2 {
            // Before the gate: a profile, and its client made at once (this profile alone, no pass).
            let made = make(&at, false, &fresh, &[]).unwrap();
            assert_eq!(made, record::card_id("c-77"), "round {round}: its card's id, never an erased one");
            let client = record::read(&door, &made).unwrap().unwrap();
            let profile = Clients::read_file(&folder.0).unwrap().get(&client.profile).cloned().unwrap();
            assert_eq!((profile.name.as_str(), profile.contact.as_str(), client.billing.clone()), ("Robin Exemple", "sioul:contact/c-77", Billing::default()), "its billing in its profile");
            remove_now(&at, &made, &none_here(), &[], day()).unwrap();
            assert!(record::read(&door, &made).unwrap().is_none() && Clients::read_file(&folder.0).unwrap().get(&client.profile).is_none(), "round {round}: taken back whole");
            assert_eq!(std::fs::read_to_string(&file).unwrap().trim_end(), WRITTEN.trim_end(), "round {round}: X's profile as it was");
            assert_eq!(clients::file::note(&door, &x.id, &note.id).unwrap().unwrap().text.trim(), "Mine.");
            assert_eq!(door.read_text(&record::record_path(&x.id)).unwrap(), store_before.iter().find(|(p, _)| *p == record::record_path(&x.id)).unwrap().1, "X's record as it was");
            // Past the gate: a client of the store, its card's id again each time.
            let past = make(&at, true, &fresh, &[]).unwrap();
            assert_eq!(past, record::card_id("c-77"), "round {round}");
            assert_eq!(record::read(&door, &past).unwrap().unwrap().billing.address.city, "Nantes");
            remove_now(&at, &past, &none_here(), &[], day()).unwrap();
            assert!(sioul_core::clients::keep::erased(&door).unwrap().is_empty(), "round {round}: never erased");
        }

        // A declined client of that card: a new client of an id of its own; « Annuler » takes that one alone.
        let declined = Client { id: record::card_id("c-88"), cards: vec!["c-88".into()], declined: Some("2026-12-01".parse().unwrap()), ..Client::default() };
        put(&door, &declined);
        let made = make(&at, true, &json!({ "name": "Sam", "cards": "c-88" }), &[]).unwrap();
        assert_ne!(made, declined.id);
        remove_now(&at, &made, &none_here(), &[], day()).unwrap();
        assert_eq!(record::read(&door, &declined.id).unwrap().unwrap().declined, declined.declined, "the declined one untouched");

        let no_store = make(&alone, true, &json!({ "name": "Atelier", "cards": "" }), &[]).unwrap();
        assert!(no_store.starts_with(PROFILE), "no store: a profile");
    }

    /// Review 61 R61-5 and R61-6: « Annuler » right after « Créer » takes what that make wrote
    /// where Delete refuses (the invoices not all held here, a draft that does not read, a draft
    /// naming the card, which bills the card again once the client is gone), before the gate and
    /// past it; an invoice naming the new client by its own address since, or a note written for
    /// it, keeps it, said why. A profile alone's « Annuler » takes that profile alone out of the
    /// file, never a client that arrived holding the same card and that the move gave it to.
    #[test]
    fn a_new_client_s_undo_takes_what_it_made_alone() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("unmake");
        let door = Memory::new();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let robin = Contact { uid: "c-77".into(), name: "Robin Exemple".into(), ..Contact::default() };
        let fresh = json!({ "name": "Robin Exemple", "cards": "c-77" });
        let before = Invoices { all: vec![Invoice { client_ref: "sioul:contact/c-77".into(), ..Invoice::default() }], unread: vec!["drafts/d-cut.toml".into()], held: false, ..Invoices::default() };
        for gate in [false, true] {
            let made = make(&at, gate, &fresh, std::slice::from_ref(&robin)).unwrap();
            assert!(stays(&at, &made, &before, std::slice::from_ref(&robin)).unwrap().is_some(), "gate {gate}: Delete would refuse");
            unmake_now(&at, &made, &before, day()).unwrap();
            assert!(record::read(&door, &made).unwrap().is_none(), "gate {gate}: its record taken back");
            assert!(Clients::read_file(&folder.0).unwrap().list.is_empty(), "gate {gate}: its profile too");
        }
        // Named by its own address since, or given a note: it stays, said why.
        let made = make(&at, true, &fresh, std::slice::from_ref(&robin)).unwrap();
        let billed = Invoices { all: vec![Invoice { client_ref: clients::client_uri(&made), ..Invoice::default() }], held: true, ..Invoices::default() };
        assert_eq!(unmake_now(&at, &made, &billed, day()), Err(tr().text("thing-client-keeps-invoices", None)));
        clients::file::write_note(&door, &made, &clients::file::Note { title: "Call".into(), text: "Noted.".into(), ..Default::default() }, &sioul_core::clients::template::Settings::default()).unwrap();
        assert_eq!(unmake_now(&at, &made, &none_here(), day()), Err(tr().text("thing-client-keeps-file", None)));
        assert!(record::read(&door, &made).unwrap().is_some(), "kept");

        // R61-6: a profile alone made, then a client holding its card arrives and is given it.
        let other = Memory::new();
        let alone = Where { file: &file, door: None };
        let made = make(&alone, false, &json!({ "name": "Atelier Exemple", "cards": "c-66" }), &[]).unwrap();
        let profile = made.strip_prefix(PROFILE).unwrap().to_string();
        let arrived = Client { id: record::card_id("c-66"), cards: vec!["c-66".into()], profile: profile.clone(), ..Client::default() };
        put(&other, &arrived);
        let there = Where { file: &file, door: Some(&other) };
        unmake_now(&there, &made, &none_here(), day()).unwrap();
        assert!(Clients::read_file(&folder.0).unwrap().get(&profile).is_none(), "that profile out of the file");
        assert!(record::read(&other, &arrived.id).unwrap().is_some(), "the client that arrived untouched");
        assert!(other.purged.lock().unwrap().is_empty() && door.purged.lock().unwrap().is_empty(), "nothing purged");
    }

    /// Review 59 R59-3: every invoice that bills a client keeps it, as `clients::resolve` bills
    /// it as well as by the tie index, and Delete refuses while this device cannot say. Each case
    /// failed before: (1) a card changed before the gate, an invoice naming the old one (and the
    /// card's change now reaches the profile, R59-5); (2) an invoice naming the card's
    /// organisation; (3) two clients on one card, the profile of the larger id billing it; (4) an
    /// external invoice tied to a client joined into it; (5) a draft or an issued record that does
    /// not read; (6) the invoices not held here.
    #[test]
    fn every_invoice_that_bills_a_client_keeps_it() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("billed");
        std::fs::write(folder.file(), WRITTEN).unwrap();
        let door = Memory::new();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let client = lumen_in(&door);
        let keeps = Some(tr().text("thing-client-keeps-invoices", None));
        let draft = |reference: &str| Invoice { draft: "d-1".into(), client_ref: reference.into(), ..Invoice::default() };
        let with = |invoices: Vec<Invoice>| Invoices { all: invoices, held: true, ..Invoices::default() };
        assert_eq!(stays(&at, &client.id, &with(vec![draft("Someone else")]), &[lumen()]).unwrap(), None);
        for reference in [clients::client_uri(&client.id), "lumen".to_string(), "sioul:contact/c-41".to_string()] {
            let issued = Invoice { number: "2026-001".into(), client_ref: reference.clone(), ..Invoice::default() };
            assert_eq!(stays(&at, &client.id, &with(vec![issued.clone()]), &[lumen()]).unwrap(), keeps, "{reference}");
            assert!(remove_now(&at, &client.id, &with(vec![issued]), &[lumen()], day()).is_err());
        }

        // (2) By the card's organisation, as a project typed it.
        assert_eq!(stays(&at, &client.id, &with(vec![draft("Studio Lumen")]), &[lumen()]).unwrap(), keeps, "the card's organisation");

        // (1) Its record's card changed without its profile (before R59-5): the old card bills it.
        record::change(&door, &client.id, &Change { remove_cards: vec!["c-41".into()], add_cards: vec!["c-99".into()], ..Change::default() }).unwrap();
        assert_eq!(stays(&at, &client.id, &with(vec![draft("sioul:contact/c-41")]), &[lumen()]).unwrap(), keeps, "the profile's card");
        // R59-5: changed on the card, the profile follows.
        write_field(&at, &client.id, "cards", &json!("c-41"), &[lumen()]).unwrap();
        write_field(&at, &client.id, "cards", &json!("c-98"), &[lumen()]).unwrap();
        assert_eq!(Clients::read_file(&folder.0).unwrap().get("lumen").unwrap().contact, "sioul:contact/c-98");
        assert_eq!(stays(&at, &client.id, &with(vec![draft("sioul:contact/c-98")]), &[]).unwrap(), keeps, "the card it names now");
        write_field(&at, &client.id, "cards", &json!("c-41"), &[lumen()]).unwrap();

        // (3) Two clients on one card: the index ties to the smaller id, its profile bills the other.
        let first = Client { id: "00000000-0000-4000-8000-000000000000".into(), cards: vec!["c-41".into()], ..Client::default() };
        put(&door, &first);
        assert!(first.id < client.id);
        assert_eq!(stays(&at, &client.id, &with(vec![draft("sioul:contact/c-41")]), &[lumen()]).unwrap(), keeps, "two clients, one card");

        // (4) An external invoice tied to a client joined into it.
        let joined = Client { id: record::card_id("c-43"), joined: client.id.clone(), ..Client::default() };
        put(&door, &joined);
        assert_eq!(stays(&at, &client.id, &Invoices { external: vec![joined.id.clone()], held: true, ..Invoices::default() }, &[lumen()]).unwrap(), keeps, "an external invoice of a joined client");

        // (5) What does not read: a draft cut by a sync app, an issued record of a newer Sioul.
        let invoices = folder.0.join("invoices");
        std::fs::create_dir_all(invoices.join(sioul_core::invoice::DRAFTS)).unwrap();
        assert!(Invoices::read_in(&invoices, Vec::new(), true).unread.is_empty(), "a folder with nothing unread");
        std::fs::write(invoices.join(sioul_core::invoice::DRAFTS).join("d-cut.toml"), "client_ref = \"sioul:contact/c-4").unwrap();
        let here = Invoices::read_in(&invoices, Vec::new(), true);
        assert_eq!((here.unread.clone(), here.all.len()), (vec!["drafts/d-cut.toml".to_string()], 0), "a draft that does not read is named, never listed");
        // Said by its file, in one sentence (review 61 R61-8).
        assert_eq!(stays(&at, &first.id, &here, &[]).unwrap(), Some(say("thing-client-invoices-unread", &[("name", "drafts/d-cut.toml".to_string())])));
        std::fs::remove_file(invoices.join(sioul_core::invoice::DRAFTS).join("d-cut.toml")).unwrap();
        std::fs::write(invoices.join("2026-009.toml"), "number = \"2026-009\"\ndate = oops\n").unwrap();
        assert_eq!(Invoices::read_in(&invoices, Vec::new(), true).unread, ["2026-009"], "an issued record that does not read, by its number");
        assert!(remove_now(&at, &first.id, &Invoices::read_in(&invoices, Vec::new(), true), &[], day()).is_err());

        // (6) Not held here: never « none ».
        assert_eq!(stays(&at, &first.id, &Invoices::default(), &[]).unwrap(), Some(tr().text("thing-client-invoices-not-here", None)));
        assert!(record::read(&door, &first.id).unwrap().is_some() && record::read(&door, &client.id).unwrap().is_some(), "both kept");

        // A profile alone: what bills it as invoices find it, among every profile of the file.
        let alone = Where { file: &file, door: None };
        let id = format!("{PROFILE}lumen");
        assert_eq!(stays(&alone, &id, &with(vec![draft("Studio Lumen SARL")]), &[lumen()]).unwrap(), keeps);
        assert_eq!(stays(&alone, &id, &with(Vec::new()), &[lumen()]).unwrap(), None);
        assert_eq!(hidden_while_removed(&id), "sioul:client/profile:lumen", "a profile alone left out too (review 61 R61-10)");
        assert_eq!(hidden_while_removed(&client.id), clients::client_uri(&client.id));
    }

    /// A client whose Delete waits for Undo's seconds is in no picker (review 61 R61-10): a
    /// profile alone by its card's id, a client of the store by its address, the profile of the
    /// file a client of the store names; another stays, and nothing waiting hides nothing.
    #[test]
    fn a_client_whose_delete_waits_is_in_no_picker() {
        let hidden = |ids: &[&str]| ids.iter().map(|id| hidden_while_removed(id)).collect::<std::collections::BTreeSet<String>>();
        let file = |id: &str| Profile { id: id.into(), ..Profile::default() };
        let store = Client { id: "c-1".into(), profile: "atelier".into(), ..Client::default() };
        let listed = [store.clone()];
        assert!(removing(&file("lumen"), &hidden(&["profile:lumen"]), &listed), "a profile alone");
        assert!(!removing(&file("other"), &hidden(&["profile:lumen"]), &listed), "another profile stays");
        assert!(removing(&file("atelier"), &hidden(&["c-1"]), &listed), "the profile a client of the store names");
        assert!(removing(&store.as_profile(), &hidden(&["c-1"]), &listed), "a client of the store, by its address");
        assert!(!removing(&file("atelier"), &hidden(&[]), &listed), "nothing waiting");
    }

    /// Review 59 R59-12: the projects whose client is this one, as their invoices would bill it,
    /// are said in its Delete's line; another client's are not.
    #[test]
    fn the_projects_that_name_a_client_are_said() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("projects");
        std::fs::write(folder.file(), WRITTEN).unwrap();
        let door = Memory::new();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let client = lumen_in(&door);
        let project = |title: &str, client: Option<&str>| sioul_core::projects::Project { id: title.to_lowercase(), title: title.into(), client: client.map(str::to_string), ..Default::default() };
        let projects = [project("Site", Some("sioul:contact/c-41")), project("Logo", Some("Studio Lumen")), project("Garden", Some("Someone else")), project("Own", None), project("Address", Some(clients::client_uri(&client.id).as_str()))];
        assert_eq!(projects_naming(&at, &client.id, &projects, &[lumen()]).unwrap(), vec!["Site", "Logo", "Address"]);
        let line = say("thing-client-named-by", &[("titles", "Site, Logo, Address".to_string())]);
        assert!(line.contains("Site, Logo, Address"), "{line}");
    }

    /// Review 59: neither a client's Delete nor its « Annuler » ever reaches the erasing of its
    /// file (`keep::erase`, the person's own « Erase »): not in this file's code, nor in
    /// `things.rs`'s, nor through the client's files' pass on the forms' thread.
    #[test]
    fn no_delete_nor_undo_of_a_client_erases() {
        let erase = ["keep", "::", "erase("].concat();
        for (name, source) in [("clientcard.rs", include_str!("clientcard.rs")), ("things.rs", include_str!("things.rs")), ("clientfiles.rs", include_str!("clientfiles.rs"))] {
            let code: Vec<&str> = source.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            assert!(!code.iter().any(|l| l.contains(&erase)), "{name} calls {erase}");
        }
        let things = include_str!("things.rs");
        let unmake = things.split("fn unmake(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(unmake.contains("\"client\" => client_unmade(shared, id)"), "« Annuler » after making goes through unmake_now");
        let unmade = things.split("fn client_unmade(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(unmade.contains("crate::clientcard::unmake_now("), "{unmade}");
        assert!(!include_str!("clientfiles.rs").contains(&["pass", "_now"].concat()), "no whole pass for one new client");
    }
}
