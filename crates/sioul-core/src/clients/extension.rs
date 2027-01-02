// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An extension's people as the person's clients (docs/clients.md, "An
//! extension's clients").
//!
//! **The extension says it**: a set of contacts with `"clients": true`
//! (`reply::ContactSet::clients`). The core infers nothing from whose an
//! agenda is and names no extension. While Clients is on and the person has
//! not taken the set back (`[extensions.clients]`, "They are not my
//! clients"), each person of the set becomes a client, its id made from the
//! person's mark (the same on every device), `from` the set. "Not a client"
//! for one keeps a small mark so that no refresh makes them again.
//!
//! **What the service says of a client's billing identity** (the first
//! postal address it keeps as its billing address, its identifiers: a SIREN,
//! a VAT number) is kept beside the client at each refresh (`keep_service`,
//! `data/clients/<id>/service.toml`), shown nowhere. Filling the client's
//! own billing details from it is a rule's, never this module's (the
//! standing rule of 14 December 2026: no hard-coded binding between data
//! objects): the preset `external-invoice-billing`, on until the person turns
//! it off, with Undo (`fill_from_service`, `unfill`; `wiring::external`).
//! It fills a part only where the client's is empty and never filled before
//! (`Filled`), so that what the person cleared or changed is never put back
//! by a later refresh. Since 15 December 2026 (an accounting service's customers).
//!
//! **Whom an appointment is with** is the extension door's own: the event
//! names the person (`X-SIOUL-PERSON`) and the door writes the person's card
//! into it (`CONTACT;ALTREP="urn:uuid:<UID>"`, `extensions::door`), which the
//! clients' index reads as any card an event names (`ties::Index::build`).

use super::door::{Door, Expect};
use super::record::{self, Client};
use super::Error;
use crate::extensions::reply::{ContactSet, Person};
use crate::invoice::{Address, Identifier};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The id of the client an extension's person becomes: the same on every device.
pub fn mark_id(mark: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("client\nmark\n{mark}"))
}

/// Where "Not a client" is kept for a person's mark.
fn declined_path(mark: &str) -> String {
    format!("{}/{}/{}.toml", record::ROOT, record::DECLINED, super::ties::tie_name("declined", mark))
}

/// Whether a person's mark was said "Not a client".
pub fn is_declined(door: &dyn Door, mark: &str) -> Result<bool, Error> {
    Ok(door.read(&declined_path(mark))?.is_some())
}

/// The set's key, as `[extensions.clients]` writes it.
pub fn set_key(extension: &str, set: &str) -> String {
    crate::config::extension_calendar_key(extension, set)
}

/// Whether the people of a set are the person's clients now: the extension
/// says so, and the person did not take the set back.
pub fn set_says(config: &crate::config::Config, extension: &str, set: &ContactSet) -> bool {
    set.clients && config.extensions.clients.get(&set_key(extension, &set.id)) != Some(&false)
}

/// What taking a set in did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Taken {
    /// Clients made now (said once by the window: "312 clients from …").
    pub made: usize,
    /// People who were clients already (by their mark or their card).
    pub known: usize,
    /// People said "Not a client" before: left.
    pub declined: usize,
}

/// A card's UID, read from its file.
fn card_uid(path: &Path) -> Option<String> {
    let text = crate::files::read_to_string(path).ok()?;
    crate::lines::unfold(&text).iter().find(|l| crate::lines::name(l) == "UID").map(|l| crate::lines::value(l).trim().to_string()).filter(|u| !u.is_empty())
}

/// Where what the service last said of a client's billing identity is kept (`Service`).
pub fn service_path(id: &str) -> String {
    format!("{}/service.toml", record::folder(id))
}

/// Where the parts the preset filled once are remembered (`Filled`).
pub fn filled_path(id: &str) -> String {
    format!("{}/service-filled.toml", record::folder(id))
}

/// What an extension's service last said of a client's billing identity:
/// the first postal address it keeps as its billing address, and its
/// identifiers. Kept by each refresh (`keep_service`), shown nowhere; the
/// client's own details are filled from it by a rule alone (`fill_from_service`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    pub address: Address,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<ServiceId>,
}

/// An identifier as the service gives it: its kind (`reply::ID_KINDS`) and its value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceId {
    pub kind: String,
    pub value: String,
}

impl Service {
    /// What `person` says: its first postal address, its identifiers.
    pub fn of(person: &Person) -> Service {
        let address = person.addresses.first().map(|a| Address { lines: a.lines.clone(), postcode: a.postcode.clone(), city: a.city.clone(), country: a.country.clone() }).unwrap_or_default();
        Service { address, ids: person.ids.iter().map(|i| ServiceId { kind: i.kind.clone(), value: i.value.clone() }).collect() }
    }

    /// It says nothing to fill.
    pub fn is_empty(&self) -> bool {
        self.address.is_empty() && self.ids.is_empty()
    }
}

/// What `person`'s service says kept for the client `id`: written when it
/// changed, taken out when the service says nothing to fill any more. The
/// client's own billing details are never touched here. Whether it wrote.
pub fn keep_service(door: &dyn Door, id: &str, person: &Person) -> Result<bool, Error> {
    let now = Service::of(person);
    let path = service_path(id);
    if now.is_empty() {
        return door.remove(&path);
    }
    let text = toml::to_string(&now).map_err(|_| Error::Refused("service"))?;
    if door.read(&path)?.is_some_and(|o| o.bytes == text.as_bytes()) {
        return Ok(false);
    }
    door.write(&path, text.as_bytes(), Expect::Any)?;
    Ok(true)
}

/// What the service said kept for the client `id`; none while it said
/// nothing, or when its file does not read.
pub fn service_of(door: &dyn Door, id: &str) -> Result<Option<Service>, Error> {
    Ok(door.read(&service_path(id))?.and_then(|o| std::str::from_utf8(&o.bytes).ok().and_then(|text| toml::from_str(text).ok())))
}

/// The parts of a client's billing identity the preset filled once: never
/// filled again, so that what the person clears or changes afterwards stays
/// as they left it whatever later refreshes say. Undo leaves the mark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filled {
    pub address: bool,
    pub ids: bool,
}

/// The parts filled once for the client `id`; none when its file does not read.
pub fn filled_of(door: &dyn Door, id: &str) -> Result<Filled, Error> {
    Ok(door.read(&filled_path(id))?.and_then(|o| std::str::from_utf8(&o.bytes).ok().and_then(|text| toml::from_str(text).ok())).unwrap_or_default())
}

/// What one fill writes into a client's billing identity: its address, its
/// identifiers, or both.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fill {
    pub address: Option<Address>,
    pub ids: Option<Vec<Identifier>>,
}

impl Fill {
    /// Nothing to write.
    pub fn is_empty(&self) -> bool {
        self.address.is_none() && self.ids.is_none()
    }

    /// The parts it writes, as its act records them ("address", "ids", "address,ids").
    pub fn parts(&self) -> String {
        [self.address.is_some().then_some("address"), self.ids.is_some().then_some("ids")].into_iter().flatten().collect::<Vec<_>>().join(",")
    }
}

/// The digest of the parts named (`Fill::parts`) of a client's billing
/// identity as they stand: Undo takes them back only while they are as the
/// fill wrote them.
pub fn billing_digest(client: &Client, parts: &str) -> String {
    let mut text = String::new();
    for part in parts.split(',') {
        match part {
            "address" => text.push_str(&serde_json::to_string(&client.billing.address).unwrap_or_default()),
            "ids" => text.push_str(&serde_json::to_string(&client.billing.ids).unwrap_or_default()),
            _ => {}
        }
        text.push('\n');
    }
    crate::invoice::kept::sha256(text.as_bytes())
}

/// The client `id`'s billing identity filled from what its service said
/// (`service_of`): each part that is empty in the client, was never filled
/// before (`Filled`) and that the service gives; never over what the person
/// set, never removed. Nothing is written when `preview`. The parts filled
/// are remembered first, so that a part is filled once at most. The client
/// as it stands and what was (or would be) filled; none when there is no
/// such client.
pub fn fill_from_service(door: &dyn Door, id: &str, preview: bool) -> Result<Option<(Client, Fill)>, Error> {
    let Some(client) = record::read(door, id)? else { return Ok(None) };
    let Some(service) = service_of(door, id)? else { return Ok(Some((client, Fill::default()))) };
    let filled = filled_of(door, id)?;
    let mut fill = Fill::default();
    if !filled.address && client.billing.address.is_empty() && !service.address.is_empty() {
        fill.address = Some(service.address.clone());
    }
    if !filled.ids && client.billing.ids.is_empty() && !service.ids.is_empty() {
        fill.ids = Some(service.ids.iter().map(|i| Identifier { kind: i.kind.clone(), value: i.value.clone(), printed: true }).collect());
    }
    if fill.is_empty() || preview {
        return Ok(Some((client, fill)));
    }
    let marks = Filled { address: filled.address || fill.address.is_some(), ids: filled.ids || fill.ids.is_some() };
    let text = toml::to_string(&marks).map_err(|_| Error::Refused("filled"))?;
    door.write(&filled_path(id), text.as_bytes(), Expect::Any)?;
    let mut change = super::ProfileChange::default();
    if let Some(address) = &fill.address {
        change.lines = Some(address.lines.clone());
        change.postcode = Some(address.postcode.clone());
        change.city = Some(address.city.clone());
        change.country = Some(address.country.clone());
    }
    if let Some(ids) = &fill.ids {
        change.ids = Some(ids.clone());
    }
    let client = record::change(door, id, &record::Change { billing: Some(change), ..record::Change::default() })?;
    Ok(Some((client, fill)))
}

/// A fill taken back: the parts it wrote (`parts`, as `Fill::parts`) made
/// empty again, while they are as it wrote them (`digest`, `billing_digest`).
/// The mark of the fill stays: the part is never filled again by itself.
/// Whether it was put back; false when the client changed it since, or is gone.
pub fn unfill(door: &dyn Door, id: &str, parts: &str, digest: &str) -> Result<bool, Error> {
    let Some(client) = record::read(door, id)? else { return Ok(false) };
    if parts.is_empty() || billing_digest(&client, parts) != digest {
        return Ok(false);
    }
    let mut change = super::ProfileChange::default();
    for part in parts.split(',') {
        match part {
            "address" => {
                change.lines = Some(Vec::new());
                change.postcode = Some(String::new());
                change.city = Some(String::new());
                change.country = Some(String::new());
            }
            "ids" => change.ids = Some(Vec::new()),
            _ => {}
        }
    }
    record::change(door, id, &record::Change { billing: Some(change), ..record::Change::default() })?;
    Ok(true)
}

/// A set's people made clients, each with the card that is theirs now
/// (`cards::Done::cards`: mark → card file). Only while `set_says`; a person
/// declined is left; a client already holding the card keeps its record
/// (its mark noted, so that appointments find it).
pub fn take(door: &dyn Door, extension: &str, set: &ContactSet, cards: &[(String, PathBuf)], says: bool) -> Result<Taken, Error> {
    let mut taken = Taken::default();
    if !says {
        return Ok(taken);
    }
    let clients = record::every(door)?.items;
    let from = set_key(extension, &set.id);
    // Each person by their mark: what its service says of its billing identity, kept beside its client.
    let people: std::collections::BTreeMap<String, &Person> = set.people.iter().map(|p| (crate::extensions::person_mark(extension, &set.id, &p.id), p)).collect();
    let fill = |client: &Client, mark: &str| -> Result<(), Error> {
        if let Some(person) = people.get(mark) {
            keep_service(door, &client.id, person)?;
        }
        Ok(())
    };
    for (mark, path) in cards {
        if is_declined(door, mark)? {
            taken.declined += 1;
            continue;
        }
        // One in the lists first: a card's client may hold the mark of one the set took out (`undecline_set`).
        if let Some(found) = clients.iter().find(|c| c.mark == *mark && c.listed()).or_else(|| record::by_mark(&clients, mark)) {
            if found.declined.is_some() {
                taken.declined += 1;
            } else {
                fill(found, mark)?;
                taken.known += 1;
            }
            continue;
        }
        let Some(uid) = card_uid(path) else { continue };
        if let Some(found) = record::of_card(&clients, &uid) {
            if found.mark.is_empty() {
                record::change(door, &found.id, &record::Change { mark: Some(mark.clone()), ..record::Change::default() })?;
            }
            fill(found, mark)?;
            taken.known += 1;
            continue;
        }
        // No name of its own: its card names it, as the card says it now (`clients::name_shown`).
        let client = Client { id: mark_id(mark), cards: vec![uid], from: from.clone(), mark: mark.clone(), ..Client::default() };
        // A person whose client was erased (a joined one's mark, met before its
        // "Not a client" travelled): left erased and counted so, never an error
        // that would stop the set's other people being made clients.
        if record::was_erased(door, &client.id)? {
            mark_declined(door, mark, jiff::Zoned::now().date())?;
            taken.declined += 1;
            continue;
        }
        let was = record::read(door, &client.id)?.is_some();
        record::make_as(door, &client)?;
        if let Some(made) = record::read(door, &client.id)? {
            fill(&made, mark)?;
        }
        if was { taken.known += 1 } else { taken.made += 1 }
    }
    Ok(taken)
}

/// A person's mark kept as "Not a client", whatever later refreshes say.
pub fn mark_declined(door: &dyn Door, mark: &str, day: jiff::civil::Date) -> Result<(), Error> {
    door.write(&declined_path(mark), format!("day = \"{day}\"\n").as_bytes(), Expect::Any).map(|_| ())
}

/// "Not a client" for one: out of every list from `day`, and kept so, by
/// its mark, whatever later refreshes say. Its record stays (invoices may name it).
pub fn decline(door: &dyn Door, id: &str, day: jiff::civil::Date) -> Result<Client, Error> {
    let client = record::change(door, id, &record::Change { declined: Some(Some(day)), ..record::Change::default() })?;
    if !client.mark.is_empty() {
        mark_declined(door, &client.mark, day)?;
    }
    Ok(client)
}

/// "Not a client" taken back.
pub fn undecline(door: &dyn Door, id: &str) -> Result<Client, Error> {
    let client = record::change(door, id, &record::Change { declined: Some(None), ..record::Change::default() })?;
    if !client.mark.is_empty() {
        door.remove(&declined_path(&client.mark))?;
    }
    Ok(client)
}

/// What "They are not my clients" did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetAway {
    /// Clients out of the lists now: the set made them, and nothing of the person's own is kept about them.
    pub gone: usize,
    /// Clients left in the lists: the person keeps something about them.
    pub stay: usize,
}

/// Whether a client the set made (`take`) holds something of the person's
/// own: a file, a name, a billing identity other than what the service
/// filled, a mark, another card, a client joined into it, or a tie other
/// than an appointment that names its card. In doubt (a part that does not
/// open, a tie's file among them), it does.
fn holds_own(door: &dyn Door, c: &Client, index: &super::ties::Index) -> bool {
    use super::ties::KeptIn;
    let set = !c.name.is_empty() || c.cards.len() > 1 || c.agreed.is_some() || c.kept_from_agents || c.archived.is_some() || !c.profile.is_empty() || !c.own_folders.is_empty() || c.freed.is_some();
    let billing = || -> Result<bool, Error> {
        let (filled, service) = (filled_of(door, &c.id)?, service_of(door, &c.id)?.unwrap_or_default());
        let mut own = c.billing.clone();
        if filled.address && own.address == service.address {
            own.address = Address::default();
        }
        if filled.ids && own.ids.iter().map(|i| (&i.kind, &i.value)).eq(service.ids.iter().map(|i| (&i.kind, &i.value))) {
            own.ids.clear();
        }
        Ok(own != record::Billing::default())
    };
    set || index.of_client(&c.id).iter().any(|t| !matches!(t.kept, KeptIn::Record | KeptIn::EventCard))
        || super::ties::ties_of(door, &c.id).map_or(true, |ties| ties.damaged > 0)
        || billing().unwrap_or(true)
        || super::file::has_file(door, &c.id).unwrap_or(true)
        || record::joined_into(door, &c.id).map_or(true, |j| !j.is_empty())
}

/// "They are not my clients": the clients the set made go out of every list
/// from `day` (their cards stay), but for those that hold something of the
/// person's own (`holds_own`), which stay. The setting itself is the
/// caller's, written first (`config::set_extension_clients`): it alone keeps
/// a refresh from making them again, and no mark of their own is written, so
/// that `undecline_set` tells them from one said "Not a client" alone.
/// `index`: every client's ties.
pub fn decline_set(door: &dyn Door, extension: &str, set: &str, index: &super::ties::Index, day: jiff::civil::Date) -> Result<SetAway, Error> {
    let from = set_key(extension, set);
    let mut out = SetAway::default();
    for c in record::every(door)?.items.into_iter().filter(|c| c.from == from && c.listed()) {
        if holds_own(door, &c, index) {
            out.stay += 1;
            continue;
        }
        record::change(door, &c.id, &record::Change { declined: Some(Some(day)), ..record::Change::default() })?;
        out.gone += 1;
    }
    Ok(out)
}

/// What "They are my clients" did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetBack {
    /// Clients in the lists again.
    pub back: usize,
    /// Clients still out of them: their record does not change here.
    pub not: usize,
}

/// The set taken back again: the clients `decline_set` put out of the lists
/// return. One said "Not a client" alone does not, nor one whose card a
/// client of the lists holds by now: that one keeps the card and takes the
/// person's mark (one card, one client). One that does not change (written by
/// a later Sioul) stops no other, and is counted.
pub fn undecline_set(door: &dyn Door, extension: &str, set: &str) -> Result<SetBack, Error> {
    let from = set_key(extension, set);
    let mut all = record::every(door)?.items;
    let mut out = SetBack::default();
    for at in 0..all.len() {
        let c = all[at].clone();
        if c.from != from || c.declined.is_none() || is_declined(door, &c.mark)? {
            continue;
        }
        if let Some(holder) = c.cards.iter().find_map(|uid| record::of_card(&all, uid)).map(|holder| (holder.id.clone(), holder.mark.is_empty())) {
            if holder.1 && !c.mark.is_empty() {
                // Without the mark, the card still finds its client.
                match record::change(door, &holder.0, &record::Change { mark: Some(c.mark.clone()), ..record::Change::default() }) {
                    Ok(marked) => all.iter_mut().filter(|o| o.id == holder.0).for_each(|o| o.mark = marked.mark.clone()),
                    Err(e) => eprintln!("sioul: clients: a person's mark is not noted: {e}"),
                }
            }
            continue;
        }
        match undecline(door, &c.id) {
            Ok(_) => {
                all[at].declined = None;
                out.back += 1;
            }
            Err(e) => {
                eprintln!("sioul: clients: one of a set does not come back: {e}");
                out.not += 1;
            }
        }
    }
    Ok(out)
}

/// After a set's cards were written: its people made clients, through the
/// door installed in this program, while Clients is on and the set says so;
/// nothing when the store is not open. How many were made.
pub fn after_set(config: &crate::config::Config, extension: &str, set: &ContactSet, cards: &[(String, PathBuf)]) -> usize {
    after_set_in(&super::door::opening(), config, extension, set, cards)
}

/// `after_set` with the store as it stands (`door::opening`): while it is
/// not open (no store here, or one that waits), nothing is made, and the next
/// refresh makes them.
pub fn after_set_in(opening: &super::door::Opening, config: &crate::config::Config, extension: &str, set: &ContactSet, cards: &[(String, PathBuf)]) -> usize {
    if !super::on(config) || !set.clients {
        return 0;
    }
    let Ok(door) = opening.door() else { return 0 };
    match take(door.as_ref(), extension, set, cards, set_says(config, extension, set)) {
        Ok(t) => t.made,
        Err(e) => {
            eprintln!("sioul: extensions: {extension}: clients not made: {e}");
            0
        }
    }
}

/// How the clients an extension's set made stand on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetStands {
    /// In the lists.
    pub listed: usize,
    /// Out of them by the whole set's word (`decline_set`, here or on a device whose files came
    /// here), which `undecline_set` would bring back.
    pub away: usize,
}

/// How a set's clients stand here (`SetStands`).
pub fn of_set(door: &dyn Door, extension: &str, set: &str) -> Result<SetStands, Error> {
    let from = set_key(extension, set);
    let all = record::every(door)?.items;
    let mut out = SetStands::default();
    for c in all.iter().filter(|c| c.from == from) {
        if c.listed() {
            out.listed += 1;
        } else if c.declined.is_some() && c.joined.is_empty() && c.cards.iter().all(|uid| record::of_card(&all, uid).is_none()) && !is_declined(door, &c.mark)? {
            out.away += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::door::Memory;
    use crate::extensions::reply::refresh_reply;

    fn card(dir: &Path, name: &str, uid: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:Someone\r\nEND:VCARD\r\n")).unwrap();
        path
    }

    /// The extension's word makes clients, once, the same on two devices;
    /// a set without it makes none; "Not a client" holds through refreshes;
    /// "They are not my clients" declines the set's, and is taken back.
    #[test]
    fn an_extension_says_whose_clients() {
        let reply = refresh_reply(
            &serde_json::json!({ "contacts": [
                { "id": "clients", "name": "Clients", "clients": true, "people": [{ "id": "p-1", "name": "Marie Exemple" }, { "id": "p-2", "name": "Robin Exemple" }] },
                { "id": "staff", "name": "Staff", "people": [{ "id": "s-1", "name": "Sam Exemple" }] }
            ] })
            .to_string(),
        )
        .unwrap();
        assert!(reply.contacts[0].clients && !reply.contacts[1].clients, "absent reads false");
        let dir = std::env::temp_dir().join(format!("sioul-clients-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mark = |set: &str, person: &str| crate::extensions::person_mark("booking", set, person);
        let made = vec![(mark("clients", "p-1"), card(&dir, "a.vcf", &mark("clients", "p-1"))), (mark("clients", "p-2"), card(&dir, "b.vcf", "own-card"))];
        let (here, there) = (Memory::new(), Memory::new());
        let config = crate::config::Config::default();
        assert!(set_says(&config, "booking", &reply.contacts[0]) && !set_says(&config, "booking", &reply.contacts[1]));
        let t = take(&here, "booking", &reply.contacts[0], &made, true).unwrap();
        assert_eq!((t.made, t.known), (2, 0));
        take(&there, "booking", &reply.contacts[0], &made, true).unwrap();
        assert_eq!(record::ids(&here).unwrap(), record::ids(&there).unwrap(), "one client on every device");
        assert_eq!(take(&here, "booking", &reply.contacts[0], &made, true).unwrap(), Taken { made: 0, known: 2, declined: 0 }, "said once: a refresh makes none again");
        let staff = vec![(mark("staff", "s-1"), card(&dir, "c.vcf", "sam"))];
        assert_eq!(take(&here, "booking", &reply.contacts[1], &staff, set_says(&config, "booking", &reply.contacts[1])).unwrap().made, 0, "no word, no client");
        let clients = record::list(&here).unwrap().items;
        let robin = clients.iter().find(|c| c.cards == vec!["own-card".to_string()]).unwrap();
        assert_eq!(robin.from, "booking/clients");
        // "Not a client" for one: kept through refreshes, even once erased.
        decline(&here, &robin.id, "2026-11-24".parse().unwrap()).unwrap();
        assert_eq!(record::list(&here).unwrap().items.len(), 1);
        here.purge(&record::record_path(&robin.id)).unwrap();
        assert_eq!(take(&here, "booking", &reply.contacts[0], &made, true).unwrap().declined, 1);
        // "They are not my clients", and back.
        let mut taken_back = config.clone();
        taken_back.extensions.clients.insert(set_key("booking", "clients"), false);
        assert!(!set_says(&taken_back, "booking", &reply.contacts[0]));
        let index = crate::clients::ties::Index::build(&here, &record::every(&here).unwrap().items, &Default::default());
        assert_eq!(decline_set(&here, "booking", "clients", &index, "2026-11-24".parse().unwrap()).unwrap(), SetAway { gone: 1, stay: 0 });
        assert!(record::list(&here).unwrap().items.is_empty());
        assert_eq!(undecline_set(&here, "booking", "clients").unwrap().back, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A whole set said not the person's: those with nothing of the person's own go and no refresh
    /// makes them again; one with a note, an invoice, a name, a tie made by hand or an address of the
    /// person's stays, and is counted; one the service alone filled goes. Said theirs again, those come
    /// back, but not the one said "Not a client" alone.
    #[test]
    fn a_set_taken_back_leaves_what_is_the_person_s() {
        use crate::clients::ties::{self, Index, Sources};
        let dir = std::env::temp_dir().join(format!("sioul-clients-ext-away-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut people = serde_json::json!((1..=8).map(|n| serde_json::json!({ "id": format!("p-{n}"), "name": format!("Exemple {n}") })).collect::<Vec<_>>());
        people[7]["addresses"] = serde_json::json!([{ "lines": ["1 rue de l'Exemple"], "postcode": "75001", "city": "Paris", "country": "FR" }]);
        let reply = refresh_reply(&serde_json::json!({ "contacts": [{ "id": "clients", "name": "Clients", "clients": true, "people": people }] }).to_string()).unwrap();
        let mark = |n: usize| crate::extensions::person_mark("booking", "clients", &format!("p-{n}"));
        let cards: Vec<(String, PathBuf)> = (1..=8).map(|n| (mark(n), card(&dir, &format!("{n}.vcf"), &format!("card-{n}")))).collect();
        let door = Memory::new();
        take(&door, "booking", &reply.contacts[0], &cards, true).unwrap();
        let id = |n: usize| mark_id(&mark(n));
        let day = "2027-01-02".parse().unwrap();
        // 1: nothing. 2: a note. 3: an invoice. 4: a name. 5: a task tied by hand. 6: said alone. 7: an address typed. 8: filled by the service.
        crate::clients::file::write_note(&door, &id(2), &crate::clients::file::Note { text: "x".into(), ..Default::default() }, &Default::default()).unwrap();
        let invoice = crate::invoice::Invoice { number: "2026-014".into(), client_ref: crate::clients::client_uri(&id(3)), ..Default::default() };
        record::change(&door, &id(4), &record::Change { name: Some("Marie".into()), ..Default::default() }).unwrap();
        ties::tie(&door, &crate::clients::address::Address::Client { id: id(5) }, "sioul:task/t-1", &Default::default()).unwrap();
        decline(&door, &id(6), day).unwrap();
        record::change(&door, &id(7), &record::Change { billing: Some(crate::clients::ProfileChange { city: Some("Lyon".into()), ..Default::default() }), ..Default::default() }).unwrap();
        assert!(!fill_from_service(&door, &id(8), false).unwrap().unwrap().1.is_empty());
        let index = Index::build(&door, &record::every(&door).unwrap().items, &Sources { invoices: &[invoice], ..Sources::default() });
        assert_eq!(decline_set(&door, "booking", "clients", &index, day).unwrap(), SetAway { gone: 2, stay: 5 });
        let listed = || record::list(&door).unwrap().items.into_iter().map(|c| c.id).collect::<std::collections::BTreeSet<_>>();
        let those = |list: &[usize]| list.iter().map(|n| id(*n)).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(listed(), those(&[2, 3, 4, 5, 7]));
        // Neither a refresh that says nothing of clients nor one from a device that has not heard makes them again.
        take(&door, "booking", &reply.contacts[0], &cards, false).unwrap();
        take(&door, "booking", &reply.contacts[0], &cards, true).unwrap();
        assert_eq!(listed(), those(&[2, 3, 4, 5, 7]));
        assert_eq!(undecline_set(&door, "booking", "clients").unwrap(), SetBack { back: 2, not: 0 });
        assert_eq!(listed(), those(&[1, 2, 3, 4, 5, 7, 8]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A client of the set, or one holding the card of one, that a later Sioul wrote stops none of
    /// the others from coming back, and the first is counted.
    #[test]
    fn one_that_does_not_change_stops_no_other() {
        let dir = std::env::temp_dir().join(format!("sioul-clients-ext-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let people = serde_json::json!((1..=6).map(|n| serde_json::json!({ "id": format!("p-{n}"), "name": format!("Exemple {n}") })).collect::<Vec<_>>());
        let reply = refresh_reply(&serde_json::json!({ "contacts": [{ "id": "clients", "name": "Clients", "clients": true, "people": people }] }).to_string()).unwrap();
        let mark = |n: usize| crate::extensions::person_mark("booking", "clients", &format!("p-{n}"));
        let cards: Vec<(String, PathBuf)> = (1..=6).map(|n| (mark(n), card(&dir, &format!("{n}.vcf"), &format!("card-{n}")))).collect();
        let door = Memory::new();
        take(&door, "booking", &reply.contacts[0], &cards, true).unwrap();
        decline_set(&door, "booking", "clients", &Default::default(), "2027-01-02".parse().unwrap()).unwrap();
        let later = |id: &str| {
            door.update(&record::record_path(id), &mut |now| Ok(Some(format!("format = 99\n{}", String::from_utf8(now.unwrap().to_vec()).unwrap().lines().filter(|l| !l.starts_with("format")).collect::<Vec<_>>().join("\n")).into_bytes()))).unwrap();
        };
        // In the order they are gone through, the first of them and one in the middle.
        let order: Vec<String> = record::every(&door).unwrap().items.into_iter().map(|c| c.id).collect();
        let held = record::read(&door, &order[2]).unwrap().unwrap().cards;
        let holder = record::make_new(&door, "Marie", &held, record::Billing::default()).unwrap();
        later(&holder.id);
        later(&order[0]);
        assert_eq!(undecline_set(&door, "booking", "clients").unwrap(), SetBack { back: 4, not: 1 });
        let listed: std::collections::BTreeSet<String> = record::list(&door).unwrap().items.into_iter().map(|c| c.id).collect();
        assert_eq!(listed, order.iter().enumerate().filter(|(n, _)| ![0, 2].contains(n)).map(|(_, id)| id.clone()).chain([holder.id]).collect());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A client made by hand from a card whose own client the set took out: the set taken back
    /// leaves that one out and gives its mark to the one made, so that one client holds the card.
    /// What the set's clients are here is told: in the lists, or out by the set's word.
    #[test]
    fn a_set_taken_back_gives_no_card_a_second_client() {
        let dir = std::env::temp_dir().join(format!("sioul-clients-ext-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reply = refresh_reply(r#"{"contacts": [{"id": "clients", "name": "Clients", "clients": true, "people": [{"id": "p-1", "name": "Marie Exemple"}, {"id": "p-2", "name": "Robin Exemple"}]}]}"#).unwrap();
        let mark = |n: usize| crate::extensions::person_mark("booking", "clients", &format!("p-{n}"));
        let cards: Vec<(String, PathBuf)> = (1..=2).map(|n| (mark(n), card(&dir, &format!("{n}.vcf"), &format!("card-{n}")))).collect();
        let door = Memory::new();
        let refresh = || take(&door, "booking", &reply.contacts[0], &cards, true).unwrap();
        refresh();
        assert_eq!(of_set(&door, "booking", "clients").unwrap(), SetStands { listed: 2, away: 0 });
        decline_set(&door, "booking", "clients", &Default::default(), "2027-01-02".parse().unwrap()).unwrap();
        assert_eq!(of_set(&door, "booking", "clients").unwrap(), SetStands { listed: 0, away: 2 });
        let made = record::make_new(&door, "Marie", &["card-1".into()], record::Billing::default()).unwrap();
        assert_eq!(undecline_set(&door, "booking", "clients").unwrap().back, 1);
        let holding = |uid: &str| record::list(&door).unwrap().items.into_iter().filter(|c| c.cards.iter().any(|u| u == uid)).map(|c| (c.id, c.mark)).collect::<Vec<_>>();
        assert_eq!(holding("card-1"), [(made.id.clone(), mark(1))]);
        assert_eq!(holding("card-2").len(), 1);
        // Nothing is left to bring back, and a refresh finds the one made.
        assert_eq!((of_set(&door, "booking", "clients").unwrap(), undecline_set(&door, "booking", "clients").unwrap()), (SetStands { listed: 1, away: 0 }, SetBack::default()));
        assert_eq!(refresh(), Taken { known: 2, ..Taken::default() });
        assert_eq!(holding("card-1").len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A client whose tie does not open stays when its set is refused: what is tied to them can't be told.
    #[test]
    fn a_client_whose_tie_does_not_open_stays() {
        let door = Memory::new();
        for id in ["c-1", "c-2"] {
            record::make_as(&door, &Client { id: id.into(), from: set_key("booking", "clients"), mark: id.into(), ..Client::default() }).unwrap();
        }
        crate::clients::ties::tie(&door, &crate::clients::address::Address::Client { id: "c-1".into() }, "sioul:task/t-1", &Default::default()).unwrap();
        let tie = door.paths().into_iter().find(|p| p.contains("/ties/")).unwrap();
        door.damage(&tie);
        let index = crate::clients::ties::Index::build(&door, &record::every(&door).unwrap().items, &Default::default());
        assert_eq!(decline_set(&door, "booking", "clients", &index, "2027-01-02".parse().unwrap()).unwrap(), SetAway { gone: 1, stay: 1 });
        assert!(record::read(&door, "c-1").unwrap().unwrap().listed());
    }

    /// A client joined into another and erased with it: its person's mark is
    /// declined at the erase, and a person whose client's id was erased is
    /// counted declined, never an error that stops the set's other people.
    #[test]
    fn an_erased_person_never_stops_a_set_s_refresh() {
        let dir = std::env::temp_dir().join(format!("sioul-clients-ext-erased-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reply = refresh_reply(&serde_json::json!({ "contacts": [{ "id": "clients", "name": "Clients", "clients": true, "people": [{ "id": "p-1", "name": "A" }, { "id": "p-2", "name": "B" }, { "id": "p-3", "name": "C" }] }] }).to_string()).unwrap();
        let mark = |person: &str| crate::extensions::person_mark("booking", "clients", person);
        let cards = vec![(mark("p-1"), card(&dir, "a.vcf", "card-a")), (mark("p-2"), card(&dir, "b.vcf", "card-b")), (mark("p-3"), card(&dir, "c.vcf", "card-c"))];
        let door = Memory::new();
        take(&door, "booking", &reply.contacts[0], &cards[..2], true).unwrap();
        // B joined into A, then A erased: both erased, both marks declined.
        let (a, b) = (mark_id(&mark("p-1")), mark_id(&mark("p-2")));
        let (keep, other) = if a < b { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) };
        crate::clients::keep::same_as(&door, &keep, &other).unwrap();
        crate::clients::keep::erase(&door, &keep, &crate::clients::template::Settings::default(), &Default::default(), "2026-11-28".parse().unwrap(), None).unwrap();
        assert!(is_declined(&door, &mark("p-1")).unwrap() && is_declined(&door, &mark("p-2")).unwrap(), "the joined one's mark too");
        // A mark lost (as another device's file would lose it): the erased id is met again.
        door.purge(&declined_path(&mark("p-2"))).unwrap();
        let t = take(&door, "booking", &reply.contacts[0], &cards, true).unwrap();
        assert_eq!((t.made, t.declined), (1, 2), "C made, A and B left erased");
        assert!(record::read(&door, &other).unwrap().is_none() && record::read(&door, &keep).unwrap().is_none());
        assert!(is_declined(&door, &mark("p-2")).unwrap(), "declined again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A refresh keeps what the service says of each client's billing
    /// identity beside the client and never touches the client's own details
    /// (the review of 15 December 2026, S3: the fill is a rule's). The fill,
    /// asked: each empty part filled once, never over what the person set;
    /// once cleared by the person, never put back by a later refresh nor a
    /// later fill; Undo empties what it wrote while it is as written, and the
    /// part stays unfilled; a preview writes nothing.
    #[test]
    fn a_service_s_billing_identity_is_kept_and_filled_only_when_asked() {
        let dir = std::env::temp_dir().join(format!("sioul-clients-ext-billing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reply = refresh_reply(
            &serde_json::json!({ "contacts": [{ "id": "customers", "name": "Customers", "clients": true, "people": [
                { "id": "7", "name": "Exemple SARL", "addresses": [{ "lines": ["1 rue de l'Exemple"], "postcode": "75001", "city": "Paris", "country": "FR" }], "ids": [{ "kind": "siren", "value": "123456789" }] },
                { "id": "8", "name": "Jean Exemple", "addresses": [{ "lines": ["2 avenue Exemple"], "postcode": "69001", "city": "Lyon", "country": "FR" }] },
                { "id": "9", "name": "Sans Adresse" }
            ] }] })
            .to_string(),
        )
        .unwrap();
        let mark = |person: &str| crate::extensions::person_mark("ledger", "customers", person);
        let cards = vec![(mark("7"), card(&dir, "a.vcf", "card-7")), (mark("8"), card(&dir, "b.vcf", "card-8")), (mark("9"), card(&dir, "c.vcf", "card-9"))];
        let door = Memory::new();
        // Jean's own billing address, set by the person before.
        let jean = record::make_from_card(&door, "card-8", record::Billing { address: Address { lines: vec!["Own street".into()], postcode: "13001".into(), city: "Marseille".into(), country: "FR".into() }, ..record::Billing::default() }).unwrap();
        take(&door, "ledger", &reply.contacts[0], &cards, true).unwrap();
        let clients = record::list(&door).unwrap().items;
        let sarl = clients.iter().find(|c| c.cards == vec!["card-7".to_string()]).unwrap().clone();
        let none = clients.iter().find(|c| c.cards == vec!["card-9".to_string()]).unwrap().clone();
        // Kept, never filled by the refresh itself.
        assert!(sarl.billing.address.is_empty() && sarl.billing.ids.is_empty(), "a refresh fills nothing: {:?}", sarl.billing);
        let kept = service_of(&door, &sarl.id).unwrap().expect("kept");
        assert_eq!((kept.address.city.as_str(), kept.ids[0].value.as_str()), ("Paris", "123456789"));
        assert_eq!(service_of(&door, &none.id).unwrap(), None, "nothing said: nothing kept");
        assert!(!keep_service(&door, &sarl.id, &reply.contacts[0].people[0]).unwrap(), "the same word: not written again");
        // A preview writes nothing.
        let (_, would) = fill_from_service(&door, &sarl.id, true).unwrap().unwrap();
        assert_eq!(would.parts(), "address,ids");
        assert!(record::read(&door, &sarl.id).unwrap().unwrap().billing.address.is_empty());
        // Filled once, where empty; never over the person's own.
        let (filled, fill) = fill_from_service(&door, &sarl.id, false).unwrap().unwrap();
        assert_eq!((filled.billing.address.postcode.as_str(), filled.billing.address.city.as_str()), ("75001", "Paris"));
        assert_eq!(filled.billing.ids.iter().map(|i| (i.kind.as_str(), i.value.as_str(), i.printed)).collect::<Vec<_>>(), [("siren", "123456789", true)]);
        assert_eq!(fill.parts(), "address,ids");
        let (jean_now, jean_fill) = fill_from_service(&door, &jean.id, false).unwrap().unwrap();
        assert_eq!(jean_now.billing.address.city, "Marseille", "never over what the person set");
        assert!(jean_fill.is_empty());
        assert!(fill_from_service(&door, &sarl.id, false).unwrap().unwrap().1.is_empty(), "nothing left to fill");
        // Undo: what it wrote made empty again, while as written; the parts stay unfilled after.
        let digest = billing_digest(&filled, &fill.parts());
        assert!(unfill(&door, &sarl.id, &fill.parts(), &digest).unwrap());
        let undone = record::read(&door, &sarl.id).unwrap().unwrap();
        assert!(undone.billing.address.is_empty() && undone.billing.ids.is_empty(), "{:?}", undone.billing);
        assert!(fill_from_service(&door, &sarl.id, false).unwrap().unwrap().1.is_empty(), "undone: never filled again");
        take(&door, "ledger", &reply.contacts[0], &cards, true).unwrap();
        assert!(record::read(&door, &sarl.id).unwrap().unwrap().billing.address.is_empty(), "nor by a later refresh");
        // A part changed by the person since the fill: Undo leaves it.
        let (robin, robin_fill) = fill_from_service(&door, &none.id, false).unwrap().unwrap();
        assert!(robin_fill.is_empty() && robin.billing.address.is_empty(), "nothing said: nothing filled");
        let other = record::make_from_card(&door, "card-x", record::Billing::default()).unwrap();
        keep_service(&door, &other.id, &reply.contacts[0].people[0]).unwrap();
        let (_, other_fill) = fill_from_service(&door, &other.id, false).unwrap().unwrap();
        let digest = billing_digest(&record::read(&door, &other.id).unwrap().unwrap(), &other_fill.parts());
        record::change(&door, &other.id, &record::Change { billing: Some(crate::clients::ProfileChange { city: Some("Lille".into()), ..Default::default() }), ..record::Change::default() }).unwrap();
        assert!(!unfill(&door, &other.id, &other_fill.parts(), &digest).unwrap(), "changed since: left as it is");
        assert_eq!(record::read(&door, &other.id).unwrap().unwrap().billing.address.city, "Lille");
        // The person clears a part filled: a later refresh and a later fill leave it empty.
        record::change(&door, &other.id, &record::Change { billing: Some(crate::clients::ProfileChange { ids: Some(Vec::new()), ..Default::default() }), ..record::Change::default() }).unwrap();
        take(&door, "ledger", &reply.contacts[0], &cards, true).unwrap();
        assert!(fill_from_service(&door, &other.id, false).unwrap().unwrap().1.is_empty());
        assert!(record::read(&door, &other.id).unwrap().unwrap().billing.ids.is_empty(), "cleared stays cleared");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
