// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! All that invoices may ask of clients (docs/clients.md, "The door with
//! invoices"): who is billed (`resolve`, from the profiles and the clients of
//! the store), whether that client's file holds a health mark
//! (`health_at_issue`), an external invoice tied in a client's tie files, and
//! what an external invoice is matched against (`Around`). The store's door
//! comes with it for invoices to hand back, never to read or write through.
//! A file of `invoice` names nothing else of `clients`
//! (`tools/check-modules.py`); the other way is `invoice::for_clients`.

use super::address::Address;
use super::ties::{self, Index, Sources, TieHow};
use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub use super::address::{PREFIX, client_uri};
pub use super::door::{Door, Opening, opening};
pub use super::protect::health_at_issue;
pub use super::{Clients, Profile, resolve};

/// The external invoice at `invoice` tied to `client` in its tie files
/// (`ties::tie`), with its day and what it is; each client of `untie` but
/// this one untied from it first: one client an invoice.
pub fn tie_invoice(door: &dyn Door, client: &str, invoice: &str, day: Option<Date>, title: String, untie: &[String]) -> Result<(), String> {
    for other in untie.iter().filter(|o| o.as_str() != client) {
        untie_invoice(door, other, invoice)?;
    }
    ties::tie(door, &Address::Client { id: client.to_string() }, invoice, &ties::Said { day, title, ..Default::default() }).map_err(|e| e.to_string())
}

/// That tie taken out: whether one was there.
pub fn untie_invoice(door: &dyn Door, client: &str, invoice: &str) -> Result<bool, String> {
    ties::untie(door, &Address::Client { id: client.to_string() }, invoice).map_err(|e| e.to_string())
}

/// Where that tie is kept, as a path Sioul's files reach it by (`ties::tie_name`, sealed with the store).
pub fn tie_file(client: &str, invoice: &str) -> PathBuf {
    crate::config::data_dir().join("clients").join(client).join("ties").join(format!("{}.toml", ties::tie_name(&client_uri(client), invoice)))
}

/// A client as matching reads it: its id, its name as shown, its cards'
/// UIDs, and the mark of the extension's person it came from ("" none).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AroundClient {
    pub id: String,
    pub name: String,
    pub cards: Vec<String>,
    pub mark: String,
}

/// A project for a client, as matching reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AroundProject {
    /// Its address (`sioul:project/<id>`).
    pub address: String,
    /// The client it is for (its id), "" none.
    pub client: String,
    pub open: bool,
}

/// An appointment of a client: its address and its day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AroundAppointment {
    pub address: String,
    pub client: String,
    pub day: Date,
}

/// What clients say around external invoices, read once for all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Around {
    pub clients: Vec<AroundClient>,
    pub projects: Vec<AroundProject>,
    pub appointments: Vec<AroundAppointment>,
    /// The client each invoice is tied to in the clients' tie files: the invoice's address → the client's id.
    pub tied: BTreeMap<String, String>,
}

impl Around {
    /// Read through the store's door; nothing while the store is not open in
    /// this program, or when the clients' list does not open.
    pub fn read(loaded: &crate::links::Loaded, invoices: &BTreeSet<String>) -> Around {
        super::door::opened().map(|door| Around::read_in(door.as_ref(), loaded, invoices)).unwrap_or_default()
    }

    /// `read` through `door`.
    pub fn read_in(door: &dyn Door, loaded: &crate::links::Loaded, invoices: &BTreeSet<String>) -> Around {
        let mut around = Around::default();
        let Ok(read) = super::record::every(door) else { return around };
        let clients: Vec<&super::record::Client> = read.items.iter().filter(|c| c.listed()).collect();
        around.clients = clients.iter().map(|c| AroundClient { id: c.id.clone(), name: c.shown_name(&loaded.contacts), cards: c.cards.clone(), mark: c.mark.clone() }).collect();
        let sources = Sources { contacts: &loaded.contacts, events: &loaded.events, projects: &loaded.projects, ..Sources::default() };
        let index = Index::build(door, &read.items, &sources);
        let open: BTreeSet<String> = loaded.projects.iter().filter(|p| p.is_current()).map(|p| crate::links::project_uri(&p.id)).collect();
        for client in &clients {
            for tie in index.of_client(&client.id) {
                match tie.how {
                    TieHow::Project => around.projects.push(AroundProject { address: tie.other.clone(), client: client.id.clone(), open: open.contains(&tie.other) }),
                    TieHow::Appointment => {
                        if let Some(day) = tie.day {
                            around.appointments.push(AroundAppointment { address: tie.other.clone(), client: client.id.clone(), day });
                        }
                    }
                    _ => {}
                }
            }
        }
        for address in invoices {
            if let Some((client, _)) = index.clients_of(address).into_iter().next() {
                around.tied.insert(address.clone(), client);
            }
        }
        around
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::door::Memory;
    use crate::clients::record::{self, Billing};

    /// What an external invoice is matched against: each client listed, its
    /// name from its card; its projects, open or not; its appointments with a
    /// day; the client an invoice is tied to, and none for one tied to nobody;
    /// nothing when the clients' list does not open.
    #[test]
    fn around_external_invoices() {
        let door = Memory::new();
        let marie = record::make(&door, "", &["card-marie".into()], Billing::default()).unwrap();
        let jean = record::make(&door, "Jean Exemple", &[], Billing::default()).unwrap();
        let project = |id: &str, status: &str| crate::projects::Project { id: id.into(), title: id.into(), client: Some(marie.uri()), status: Some(status.into()), ..Default::default() };
        let loaded = crate::links::Loaded {
            contacts: vec![crate::contacts::Contact { uid: "card-marie".into(), name: "Marie Exemple".into(), ..Default::default() }],
            projects: vec![project("site", "open"), project("old", "closed")],
            ..Default::default()
        };
        let (tied, free) = ("sioul:invoice/external/ledger/1".to_string(), "sioul:invoice/external/ledger/2".to_string());
        ties::tie(&door, &Address::Client { id: marie.id.clone() }, "sioul:event/e-1", &ties::Said { day: Some("2026-11-20".parse().unwrap()), ..Default::default() }).unwrap();
        ties::tie(&door, &Address::Client { id: marie.id.clone() }, "sioul:event/e-2", &ties::Said::default()).unwrap();
        tie_invoice(&door, &marie.id, &tied, None, "Ledger 1".into(), &[]).unwrap();
        tie_invoice(&door, &jean.id, &tied, None, "Ledger 1".into(), &[marie.id.clone(), jean.id.clone()]).unwrap();
        let around = Around::read_in(&door, &loaded, &[tied.clone(), free].into());
        let mut names: Vec<&str> = around.clients.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["Jean Exemple", "Marie Exemple"]);
        assert_eq!(around.clients.iter().find(|c| c.id == marie.id).unwrap().cards, ["card-marie"]);
        let mut projects = around.projects.clone();
        projects.sort_by(|a, b| a.address.cmp(&b.address));
        assert_eq!(projects, [AroundProject { address: "sioul:project/old".into(), client: marie.id.clone(), open: false }, AroundProject { address: "sioul:project/site".into(), client: marie.id.clone(), open: true }]);
        assert_eq!(around.appointments, [AroundAppointment { address: "sioul:event/e-1".into(), client: marie.id.clone(), day: "2026-11-20".parse().unwrap() }]);
        assert_eq!(around.tied, [(tied.clone(), jean.id.clone())].into(), "one client an invoice");
        assert!(untie_invoice(&door, &jean.id, &tied).unwrap());
        assert!(!untie_invoice(&door, &jean.id, &tied).unwrap());
    }
}
