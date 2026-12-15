// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! External invoices in the rules (docs/rules.md, "External invoices"): the
//! invoices an extension brought from a service (`invoice::external`), each
//! an object of its own. Every automatic tie of theirs is a rule's (the
//! standing rule of 14 December 2026: no hard-coded binding between data
//! objects), three presets on by default, run by the engine:
//!
//! - **its client** (`external-invoice-client`): the client its customer's
//!   proof names, the client holding the customer's card or the one the
//!   customer became (`ties::proven_client`); never by a name alone;
//! - **its project** (`external-invoice-project`): the one open project of
//!   its client, when there is exactly one (`ties::open_projects`);
//! - **its appointment** (`external-invoice-event`): its client's one
//!   appointment on the days it bills (`ties::appointments`);
//! - **its client's billing details** (`external-invoice-billing`, 15
//!   December 2026): those of the client its customer's card proves, filled
//!   from what the service says of that customer (kept beside the client at
//!   each refresh, `clients::extension::keep_service`), each part only where
//!   the client's is empty and was never filled before, so that what the
//!   person cleared or changed is never put back; Undo empties what it wrote
//!   while it is as written.
//!
//! Each writes one tie in Sioul's links, `how = "found"` (`ties::FOUND`), the
//! same on every device, made once, with Undo; none when the person tied
//! that end already, said "not this one" of it, or the proof finds nothing or
//! several (several stay offered on the card). Its event: it **arrives or
//! changes** at its service (`is-updated`), named by the service's own stamp
//! of its change, so that each change is one object, acted on once on every
//! device. A Sioul before this one does not know the type and never runs
//! these rules.

use crate::invoice::external::{self, Record};
use crate::invoice::external::ties::{self, FOUND};
use crate::links::Edge;
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Undoing, object_of, untie};
use crate::wiring::engine::Engine;
use crate::wiring::objects::{Happening, Item, Mark, Moment, moment_object};
use std::collections::BTreeMap;

/// The type's id.
pub const KIND: &str = "external-invoice";

/// An external invoice as a rule reads it: where it comes from, invoice or
/// credit note; its title, its source and number; its list, its extension;
/// its memo, the service's stamp of its last change.
pub fn of_external(r: &Record) -> Item {
    let source = crate::extensions::category(&r.extension);
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("source", vec![source.clone()]);
    fields.insert("document", vec![if r.credit_note() { "credit-note" } else { "invoice" }.to_string()]);
    let mut memo = BTreeMap::new();
    // The service's own stamp of its change; else what it holds, the same on every device.
    let stamp = if r.updated.is_empty() { r.bytes().map(|b| crate::invoice::kept::sha256(&b)[..16].to_string()).unwrap_or_default() } else { r.updated.clone() };
    memo.insert("updated", stamp);
    let title = if r.number.is_empty() { source } else { format!("{source} {}", r.number) };
    Item { kind: KIND, address: r.address(), title, list: r.extension.clone(), fields, memo, ..Item::default() }
}

/// Every external invoice kept on this device.
pub fn externals_here() -> Vec<Item> {
    external::all_in(&crate::invoice::folder()).iter().map(of_external).collect()
}

/// It arrives or changes at its service: once for each stamp of its change.
pub fn external_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let stamp = item.memo.get("updated").map_or("", String::as_str);
    let was = before.and_then(|b| b.memo.get("updated")).map(String::as_str);
    if was == Some(stamp) {
        return Vec::new();
    }
    vec![Happening { event: "is-updated", at: moment.now, object: moment_object(&item.address, "is-updated", stamp) }]
}

/// Which end a preset ties.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Client,
    Project,
    Event,
}

impl End {
    /// The name its acts are recorded under.
    fn record(self) -> &'static str {
        match self {
            End::Client => "external-client",
            End::Project => "external-project",
            End::Event => "external-event",
        }
    }
}

/// The external invoices' folder: the engine's given one (tests), else this device's.
fn folder_of(e: &Engine<'_>) -> std::path::PathBuf {
    e.external.as_ref().map_or_else(crate::invoice::folder, |(dir, _)| dir.clone())
}

/// The world the external invoices are tied in: the engine's given one
/// (tests), else read once a pass. The ties a rule wrote this pass are
/// the pass's own (`Work::new_ties`), read beside it.
fn world_of(e: &Engine<'_>, c: &mut Call<'_, '_>) -> ties::World {
    if c.work.external.is_none() {
        c.work.external = Some(match &e.external {
            Some((_, world)) => world.clone(),
            None => {
                let loaded = crate::links::Loaded::read(&e.config);
                let dir = crate::invoice::folder();
                let records = external::all_in(&dir);
                ties::world(&loaded, &dir, &records, None)
            }
        });
    }
    c.work.external.clone().unwrap_or_default()
}

/// One of a list, when it holds exactly one.
fn only(all: Vec<String>) -> Option<String> {
    if all.len() == 1 { all.into_iter().next() } else { None }
}

/// The tie one end's preset writes: what the proof finds, unless the person
/// tied that end already or said "not this one" of it; none otherwise.
fn tie(e: &Engine<'_>, c: &mut Call<'_, '_>, end: End) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == KIND).ok_or("rules-problem-pair")?;
    let address = item.address.clone();
    let record = external::find_address(&folder_of(e), &address).ok_or("rules-refused-external-gone")?;
    let world = world_of(e, c);
    let hand = |prefix: &str| world.hand.get(&address).is_some_and(|all| all.iter().any(|a| a.starts_with(prefix)));
    let target = match end {
        End::Client if world.hand_client.contains_key(&address) => None,
        End::Client => ties::proven_client(&record, &world).map(|id| ties::client_address(&id)),
        End::Project if hand("sioul:project/") => None,
        End::Project => ties::client_of(&record, &world).and_then(|client| only(ties::open_projects(&world, &client))),
        End::Event if hand("sioul:event/") => None,
        End::Event => ties::client_of(&record, &world).and_then(|client| only(ties::appointments(&world, &client, &record))),
    };
    let Some(to) = target.filter(|to| !world.refused.contains(&(address.clone(), to.clone()))) else { return Ok(Vec::new()) };
    let edge = Edge { from: address, to: to.clone(), how: FOUND.into() };
    let there = c.work.ties.links.contains(&edge) || c.work.new_ties.contains(&edge);
    Ok(vec![Doing { act: Act { act: end.record().into(), result: to, wrote: !there, ..c.base.clone() }, ties: if there { Vec::new() } else { vec![edge] }, ..Doing::default() }])
}

/// `external-invoice/tie-to-client`.
pub fn run_tie_client(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    tie(e, c, End::Client)
}

/// `external-invoice/tie-to-project`.
pub fn run_tie_project(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    tie(e, c, End::Project)
}

/// `external-invoice/tie-to-event`.
pub fn run_tie_event(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    tie(e, c, End::Event)
}

/// A rule's tie taken back: the found tie it wrote, while it is there.
pub fn back_tie(act: &Act, u: &Undoing) -> Result<bool, String> {
    let object = object_of(act);
    untie(u.place, |e| !(e.how == FOUND && e.from == object && e.to == act.result))?;
    Ok(true)
}

#[cfg(test)]
#[path = "external_tests.rs"]
mod tests;

/// `external-invoice/fill-client-billing`: the billing details of the
/// client its customer's card proves (`ties::proven_client`; not one the
/// person said "not this one" of) filled from what its service says of that
/// customer, each part only where the client's is empty and was never filled
/// before (`clients::extension::fill_from_service`). Nothing written in a
/// preview; nothing to do when no client is proven or nothing is left to
/// fill. The clients' files not open here: refused, tried again later.
pub fn run_fill_billing(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == KIND).ok_or("rules-problem-pair")?;
    let address = item.address.clone();
    let record = external::find_address(&folder_of(e), &address).ok_or("rules-refused-external-gone")?;
    let world = world_of(e, c);
    let Some(id) = ties::proven_client(&record, &world).filter(|id| !world.refused.contains(&(address.clone(), ties::client_address(id)))) else { return Ok(Vec::new()) };
    let door = match &e.clients {
        Some(door) => door.clone(),
        None => crate::clients::door::opened().map_err(|_| "rules-refused-no-clients")?,
    };
    let preview = c.mode == Mode::Preview;
    let Some((client, fill)) = crate::clients::extension::fill_from_service(door.as_ref(), &id, preview).map_err(|_| "rules-refused-write")? else { return Ok(Vec::new()) };
    let base = Act { act: "billing-filled".into(), result: ties::client_address(&id), ..c.base.clone() };
    if fill.is_empty() {
        return Ok(vec![Doing { act: base, ..Doing::default() }]);
    }
    let parts = fill.parts();
    let digest = if preview { String::new() } else { crate::clients::extension::billing_digest(&client, &parts) };
    Ok(vec![Doing { act: Act { wrote: true, was: parts, digest, ..base }, ..Doing::default() }])
}

/// A billing fill taken back, through the clients' files open in this
/// program (`back_billing_in`).
pub fn back_billing(act: &Act, _: &Undoing) -> Result<bool, String> {
    let door = crate::clients::door::opened().map_err(|e| e.to_string())?;
    back_billing_in(door.as_ref(), act)
}

/// A billing fill taken back in `door`: the parts it wrote (`Act::was`)
/// made empty again while they are as it wrote them (`Act::digest`); the
/// client changed since, left as it is.
pub fn back_billing_in(door: &dyn crate::clients::door::Door, act: &Act) -> Result<bool, String> {
    let id = act.result.trim_start_matches(crate::clients::address::PREFIX);
    crate::clients::extension::unfill(door, id, &act.was, &act.digest).map_err(|e| e.to_string())
}
