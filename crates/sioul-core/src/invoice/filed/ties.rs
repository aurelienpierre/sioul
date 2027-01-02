// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a filed invoice is tied to (docs/projects.md, "Filed invoices"): by
//! the person's hand, or an agent's act, alone. No rule reads filed invoices.
//! Its client is kept in the client's tie files (`for_invoices::tie_invoice`),
//! every other tie in Sioul's links. A name offers a client, and ties none.

use super::Filed;
use crate::clients::for_invoices;
use crate::invoice::external::ties::{Tie, hands, words};
use std::collections::{BTreeMap, BTreeSet};

/// What the rest of Sioul says around filed invoices, read once for all of them.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub clients: Vec<for_invoices::AroundClient>,
    /// The client each is tied to, by the invoice's address.
    pub client: BTreeMap<String, String>,
    /// The other things the person tied, by the invoice's address.
    pub hand: BTreeMap<String, Vec<String>>,
}

/// What a filed invoice is tied to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ties {
    /// A client, by its id: tied by hand, or offered by the other party's name.
    pub client: Tie,
    /// A project's and an appointment's address; "" none.
    pub project: String,
    pub event: String,
    /// Anything else, by its address.
    pub others: Vec<String>,
}

/// The world as Sioul's stores say it now, for these invoices: no client
/// while the clients' store is not open here.
pub fn world(loaded: &crate::links::Loaded, filed: &[Filed]) -> World {
    if filed.is_empty() {
        return World::default();
    }
    let addresses: BTreeSet<String> = filed.iter().map(Filed::address).collect();
    let around = for_invoices::Around::read(loaded, &addresses);
    let hands = hands(loaded, &addresses);
    let mut client = hands.client;
    client.extend(around.tied);
    World { clients: around.clients, client, hand: hands.hand }
}

/// The clients whose name is one of its parties', by their ids.
fn named(filed: &Filed, world: &World, fields: &[&str]) -> BTreeSet<String> {
    let names: Vec<Vec<String>> = fields.iter().map(|f| words(filed.get(f).lines().next().unwrap_or(""))).filter(|n| !n.is_empty()).collect();
    world.clients.iter().filter(|c| names.contains(&words(&c.name))).map(|c| c.id.clone()).collect()
}

/// What `filed` is tied to.
pub fn ties(filed: &Filed, world: &World) -> Ties {
    let address = filed.address();
    let hand: &[String] = world.hand.get(&address).map_or(&[], Vec::as_slice);
    let first = |prefix: &str| hand.iter().find(|a| a.starts_with(prefix)).cloned().unwrap_or_default();
    let (project, event) = (first("sioul:project/"), first("sioul:event/"));
    let others = hand.iter().filter(|a| **a != project && **a != event).cloned().collect();
    let client = match world.client.get(&address) {
        Some(id) => Tie::Hand(id.clone()),
        None => {
            let other = match filed.get("direction") {
                "issued" => named(filed, world, &["buyer"]),
                "received" => named(filed, world, &["seller"]),
                _ => BTreeSet::new(),
            };
            if other.len() == 1 { Tie::Offered(other.into_iter().collect()) } else { Tie::None }
        }
    };
    Ties { client, project, event, others }
}

/// Every client it may be about: the one tied, and those with a party's
/// name. Whether agents read it asks each one's health mark.
pub fn clients_of(filed: &Filed, world: &World) -> BTreeSet<String> {
    let mut out = named(filed, world, &["seller", "buyer"]);
    out.extend(world.client.get(&filed.address()).cloned());
    out
}

/// A client tied to a filed invoice, in the client's tie files; the client tied before untied.
pub fn tie_client(door: &dyn for_invoices::Door, filed: &Filed, client: &str, before: &[String]) -> Result<(), String> {
    for_invoices::tie_invoice(door, client, &filed.address(), filed.day(), filed.title(), before)
}

/// The client untied from it: whether a tie was there.
pub fn untie_client(door: &dyn for_invoices::Door, filed: &Filed, client: &str) -> Result<bool, String> {
    for_invoices::untie_invoice(door, client, &filed.address())
}

/// Where a client's tie to a filed invoice is kept: what an agent's change is said with, for Undo.
pub fn client_tie_file(client: &str, address: &str) -> std::path::PathBuf {
    for_invoices::tie_file(client, address)
}
