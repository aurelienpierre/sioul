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
//! **Delete** (the owner's decision of 25 December 2026, 22:10): a client with invoices
//! (issued, drafts, or external invoices tied by the person or by a rule) is never removed,
//! said why; one without is removed once Undo's seconds are past (`remove_now`: erased from
//! the store, its profile out of the file; a profile alone, out of the file).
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
    let named = door.and_then(|door| record::list(door).ok()).and_then(|read| read.items.into_iter().filter(|c| c.profile == profile).map(|c| c.id).min());
    named.unwrap_or_else(|| format!("{PROFILE}{profile}"))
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
pub(crate) fn write_field(at: &Where, id: &str, field: &str, value: &Value) -> Result<(), String> {
    let profiles = profiles_of(at.file)?;
    let lives = find(at, id, &profiles)?;
    let store = |c: &Client, change: Change| -> Result<(), String> {
        let door = at.door.ok_or_else(gone)?;
        record::change(door, &c.id, &change).map(|_| ()).map_err(|e| words(&e))
    };
    match (field, &lives) {
        ("name", Lives::Store(c)) if text(value) == c.name.trim() => Ok(()),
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
            if !card.is_empty() && record::of_card(&record::list(door).map_err(|e| words(&e))?.items, &card).is_some_and(|other| other.id != c.id) {
                return Err(tr().text("thing-client-card-taken", None));
            }
            let add: Vec<String> = std::iter::once(card.clone()).filter(|u| !u.is_empty()).chain(c.cards.iter().skip(1).filter(|u| **u != card).cloned()).collect();
            store(c, Change { remove_cards: c.cards.clone(), add_cards: add, ..Change::default() })
        }
        ("agreed", Lives::Store(c)) => {
            let day = text(value);
            let agreed = if day.is_empty() { None } else { Some(day.parse().map_err(|_| say("papers-bad-date", &[("date", day.clone())]))?) };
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

/// A new client made from its card: past the gate (`gate_open`, every device knows clients)
/// a client of the store (`record::make`; a card a client holds already gives that client, as
/// it is); before it, or with no store here, a profile of the file, as a 0.1.0 device reads
/// it. Its card's id.
pub(crate) fn make(at: &Where, gate_open: bool, record: &Value, contacts: &[Contact]) -> Result<String, String> {
    let name = text(&record["name"]);
    if name.is_empty() {
        return Err(say("thing-not-made-empty", &[("field", tr().text("thing-client-name", None))]));
    }
    let card = text(&record["cards"]);
    let mut change = billing_whole(record)?;
    if let (Some(door), true) = (at.door, gate_open) {
        let all = record::list(door).map_err(|e| words(&e))?.items;
        if let Some(found) = record::of_card(&all, &card).filter(|_| !card.is_empty()) {
            return Ok(found.id.clone());
        }
        // A name that is its card's own follows the card renamed, as the move's clients do.
        let shown = contacts.iter().find(|c| c.uid == card).map(|c| if c.name.trim().is_empty() { c.org.trim().to_string() } else { c.name.trim().to_string() });
        let own = if shown.as_deref() == Some(name.as_str()) { "" } else { name.as_str() };
        let cards: Vec<String> = std::iter::once(card).filter(|c| !c.is_empty()).collect();
        let made = record::make(door, own, &cards, Billing::default()).map_err(|e| words(&e))?;
        record::change(door, &made.id, &Change { billing: Some(change), ..Change::default() }).map_err(|e| words(&e))?;
        return Ok(made.id);
    }
    // A profile's one name is its legal name: the one said for invoices, else the client's.
    if change.name.is_none() {
        change.name = Some(name);
    }
    change.contact = Some(card).filter(|c| !c.is_empty()).map(|uid| sioul_core::links::contact_uri(&uid));
    let made = clients::change(at.file, "", &change)?;
    Ok(format!("{PROFILE}{made}"))
}

/// Whether client `id` has invoices: issued or drafts naming it (by its address, a card of it,
/// its profile, its billing name: the clients' tie index, as every reader finds them), external
/// invoices tied to it (`external`: the clients they are tied to, by the person or by a rule).
pub(crate) fn has_invoices(at: &Where, id: &str, invoices: &[Invoice], contacts: &[Contact], external: &[String]) -> Result<bool, String> {
    let profiles = profiles_of(at.file)?;
    Ok(match find(at, id, &profiles)? {
        Lives::Store(c) => {
            if external.iter().any(|e| *e == c.id) {
                return Ok(true);
            }
            let door = at.door.ok_or_else(gone)?;
            let all = record::every(door).map_err(|e| words(&e))?.items;
            let sources = clients::ties::Sources { contacts, invoices, profiles: Some(&profiles), ..clients::ties::Sources::default() };
            let index = clients::ties::Index::build(door, &all, &sources);
            index.of_client(&c.id).iter().any(|t| t.how == clients::ties::TieHow::Invoice)
        }
        // A profile alone: the invoices that bill it, as they find their profile (`clients::resolve`).
        Lives::File(p) => {
            let only = Clients { list: vec![p.clone()] };
            invoices.iter().any(|i| clients::resolve(&i.client_ref, &only, contacts).1.is_some())
        }
    })
}

/// What a client's Delete leaves out of the lists while Undo's seconds run: its address.
pub(crate) fn hidden_while_removed(id: &str) -> String {
    if id.starts_with(PROFILE) { String::new() } else { sioul_core::clients::client_uri(id) }
}

/// Client `id` removed once Undo's seconds are past: asked again whether it has invoices
/// (one made meanwhile keeps it), then erased from the store with its profile
/// (`keep::erase`: on every device, never made again), or a profile alone taken out of the file.
pub(crate) fn remove_now(at: &Where, id: &str, settings: &sioul_core::clients::template::Settings, invoices: &[Invoice], contacts: &[Contact], external: &[String]) -> Result<(), String> {
    if has_invoices(at, id, invoices, contacts, external)? {
        return Err(tr().text("thing-client-keeps-invoices", None));
    }
    let profiles = profiles_of(at.file)?;
    match find(at, id, &profiles)? {
        Lives::Store(c) => {
            let door = at.door.ok_or_else(gone)?;
            let all = record::every(door).map_err(|e| words(&e))?.items;
            let sources = clients::ties::Sources { contacts, invoices, profiles: Some(&profiles), ..clients::ties::Sources::default() };
            let index = clients::ties::Index::build(door, &all, &sources);
            match sioul_core::clients::keep::erase(door, &c.id, settings, &index, sioul_core::zone::now().date(), Some(at.file)) {
                Ok(_) => Ok(()),
                Err(clients::Error::KeptUntil(day)) => Err(say("clients-erase-kept-until", &[("day", tr().day(day))])),
                Err(e) => Err(words(&e)),
            }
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

    /// Every field of a client read, then each written back as read (the card's no-op): the
    /// profiles' file is the same byte for byte, the record the same, and an invoice prints the
    /// same client and the same page, before the gate (its billing in the file) and with no
    /// store (a profile alone).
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
            for field in ["billing.kind", "billing.address", "billing.delivery", "billing.ids", "billing.language", "billing.currency", "billing.terms_days", "billing.end_of_month", "billing.email", "billing.order"] {
                let value = field.split('.').try_fold(&record, |at, part| at.get(part)).cloned().unwrap_or(Value::Null);
                write_field(&at, &id, field, &value).unwrap();
            }
            if with_store {
                write_field(&at, &id, "billing.name", &record["billing"]["name"]).unwrap();
                write_field(&at, &id, "cards", &record["cards"]).unwrap();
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
        let address = json!({ "lines": ["12\u{a0}rue de l'Exemple", "Bâtiment B"], "postcode": "75012", "city": "Paris", "country": "France" });
        write_field(&at, &client.id, "billing.address", &address).unwrap();
        let text = std::fs::read_to_string(folder.file()).unwrap();
        assert!(text.contains("postcode = \"75012\"") && text.contains("country = \"FR\"") && text.contains("# Since the first job.") && text.contains("mood = ") && text.contains("printed = false"), "{text}");
        assert!(record::read(&door, &client.id).unwrap().unwrap().billing.address.postcode.is_empty(), "nothing in the record before the gate");

        // Through the gate: adopted, the file no longer holds it; the card writes the record.
        sioul_core::clients::moving::adopt(&door, &folder.file()).unwrap();
        write_field(&at, &client.id, "billing.order", &json!("PO-8")).unwrap();
        assert_eq!(record::read(&door, &client.id).unwrap().unwrap().billing.order, "PO-8");
        assert!(!std::fs::read_to_string(folder.file()).unwrap().contains("PO-8"));
        assert_eq!(read(&at, &format!("{PROFILE}lumen"), &[lumen()]).unwrap()["billing"]["order"], "PO-8", "its profile's id finds the client that adopted it");
    }

    /// A new client: before the gate a profile of the file (as a 0.1.0 device reads it), past it
    /// a client of the store; a card a client holds gives that client; with no store, a profile.
    #[test]
    fn a_new_client_is_made_where_clients_live() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("make");
        let door = Memory::new();
        let record = json!({ "name": "Lou Exemple", "cards": "c-41", "billing": { "kind": "public", "address": { "lines": ["1 Place"], "postcode": "", "city": "Lyon", "country": "France" }, "delivery": null, "ids": [{ "kind": "siret", "value": "1", "printed": true }] } });
        let file = folder.file();
        let before = Where { file: &file, door: Some(&door) };
        let id = make(&before, false, &record, &[lumen()]).unwrap();
        let profile = id.strip_prefix(PROFILE).expect("a profile before the gate");
        let read_back = Clients::read_file(&folder.0).unwrap();
        let made = read_back.get(profile).unwrap();
        assert_eq!((made.name.as_str(), made.kind.as_str(), made.contact.as_str(), made.address.country.as_str()), ("Lou Exemple", "public", "sioul:contact/c-41", "FR"));
        assert_eq!(made.ids, vec![Identifier { kind: "siret".into(), value: "1".into(), printed: true }]);
        assert!(door.paths().is_empty(), "nothing in the store before the gate");

        let past = make(&before, true, &record, &[lumen()]).unwrap();
        let client = record::read(&door, &past).unwrap().unwrap();
        assert_eq!((client.name.as_str(), client.billing.kind.as_str(), client.billing.address.city.as_str()), ("", "public", "Lyon"), "its card's name followed");
        assert_eq!(make(&before, true, &record, &[lumen()]).unwrap(), past, "one card, one client");

        let alone = Where { file: &file, door: None };
        assert!(make(&alone, true, &json!({ "name": "Atelier", "cards": "" }), &[]).unwrap().starts_with(PROFILE), "no store: a profile");
    }

    /// Delete: a client billed by an invoice (issued or a draft, by its address or its profile)
    /// or tied to an external invoice is never removed, said why; one without is erased with its
    /// profile; a profile alone is taken out of the file.
    #[test]
    fn a_client_with_invoices_is_never_removed() {
        sioul_core::config::stand_ins_only();
        let folder = Folder::new("delete");
        std::fs::write(folder.file(), WRITTEN).unwrap();
        let door = Memory::new();
        let file = folder.file();
        let at = Where { file: &file, door: Some(&door) };
        let client = Client { id: record::card_id("c-41"), cards: vec!["c-41".into()], profile: "lumen".into(), ..Client::default() };
        sioul_core::clients::moving::apply(&door, &sioul_core::clients::moving::Plan { clients: [(client.id.clone(), client.clone())].into_iter().collect(), ..Default::default() }, None).unwrap();
        let settings = sioul_core::clients::template::Settings::default();
        for reference in [clients::client_uri(&client.id), "lumen".to_string(), "sioul:contact/c-41".to_string()] {
            let issued = [Invoice { number: "2026-001".into(), client_ref: reference.clone(), ..Invoice::default() }];
            assert!(has_invoices(&at, &client.id, &issued, &[lumen()], &[]).unwrap(), "{reference}");
            assert!(remove_now(&at, &client.id, &settings, &issued, &[lumen()], &[]).is_err());
        }
        let draft = [Invoice { draft: "d1".into(), client_ref: "lumen".into(), ..Invoice::default() }];
        assert!(has_invoices(&at, &client.id, &draft, &[lumen()], &[]).unwrap(), "a draft");
        assert!(has_invoices(&at, &client.id, &[], &[lumen()], std::slice::from_ref(&client.id)).unwrap(), "an external invoice tied");
        assert!(record::read(&door, &client.id).unwrap().is_some() && Clients::read_file(&folder.0).unwrap().get("lumen").is_some(), "kept");

        assert!(!has_invoices(&at, &client.id, &[], &[lumen()], &[]).unwrap());
        assert_eq!(hidden_while_removed(&client.id), clients::client_uri(&client.id));
        remove_now(&at, &client.id, &settings, &[], &[lumen()], &[]).unwrap();
        assert!(record::read(&door, &client.id).unwrap().is_none(), "erased");
        assert!(Clients::read_file(&folder.0).unwrap().get("lumen").is_none(), "its profile out of the file");

        std::fs::write(folder.file(), WRITTEN).unwrap();
        let alone = Where { file: &file, door: None };
        let id = format!("{PROFILE}lumen");
        assert!(has_invoices(&alone, &id, &[Invoice { number: "2026-002".into(), client_ref: "sioul:contact/c-41".into(), ..Invoice::default() }], &[lumen()], &[]).unwrap());
        assert_eq!(hidden_while_removed(&id), "");
        remove_now(&alone, &id, &settings, &[], &[lumen()], &[]).unwrap();
        assert!(Clients::read_file(&folder.0).unwrap().list.is_empty());
    }
}
