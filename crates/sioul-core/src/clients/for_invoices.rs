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
pub use super::protect::{HealthRead, health_at_issue};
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
    use crate::clients::Error;
    use crate::clients::door::{Expect, Memory, Opened};
    use crate::clients::record::{self, Client};

    /// A store whose files do not open.
    struct Shut;

    impl Door for Shut {
        fn read(&self, _: &str) -> Result<Option<Opened>, Error> {
            Err(Error::NotOpen)
        }
        fn write(&self, _: &str, _: &[u8], _: Expect) -> Result<u64, Error> {
            Err(Error::NotOpen)
        }
        fn remove(&self, _: &str) -> Result<bool, Error> {
            Err(Error::NotOpen)
        }
        fn list(&self, _: &str) -> Result<Vec<String>, Error> {
            Err(Error::NotOpen)
        }
        fn folders(&self, _: &str) -> Result<Vec<String>, Error> {
            Err(Error::NotOpen)
        }
        fn purge(&self, _: &str) -> Result<bool, Error> {
            Err(Error::NotOpen)
        }
        fn purge_under(&self, _: &str) -> Result<usize, Error> {
            Err(Error::NotOpen)
        }
    }

    /// What an external invoice is matched against: each client listed, in
    /// the order of their ids, its name from its card, one joined into
    /// another and one said « Not a client » left out; its projects, open or
    /// not, one naming the joined client among them; its appointments with a
    /// day; the client an invoice is tied to, the first by id when two are
    /// (two devices that had not met), none for one tied to nobody; nothing
    /// when the clients' list does not open.
    #[test]
    fn around_external_invoices() {
        let door = Memory::new();
        for client in [
            Client { id: "c-3".into(), cards: vec!["card-marie".into()], mark: "mark-1".into(), ..Client::default() },
            Client { id: "c-2".into(), name: "Jean Exemple".into(), ..Client::default() },
            Client { id: "c-1".into(), name: "Marie before".into(), joined: "c-3".into(), ..Client::default() },
            Client { id: "c-4".into(), name: "Not one".into(), declined: Some("2026-11-01".parse().unwrap()), ..Client::default() },
        ] {
            record::make_as(&door, &client).unwrap();
        }
        let project = |id: &str, status: &str, client: &str| crate::projects::Project { id: id.into(), title: id.into(), client: Some(client_uri(client)), status: Some(status.into()), ..Default::default() };
        let loaded = crate::links::Loaded {
            contacts: vec![crate::contacts::Contact { uid: "card-marie".into(), name: "Marie Exemple".into(), ..Default::default() }],
            projects: vec![project("site", "open", "c-3"), project("old", "closed", "c-1")],
            ..Default::default()
        };
        let [one, two, free] = ["1", "2", "3"].map(|n| format!("sioul:invoice/external/ledger/{n}"));
        let day = Some("2026-11-20".parse().unwrap());
        let marie = Address::Client { id: "c-3".into() };
        ties::tie(&door, &marie, "sioul:event/e-1", &ties::Said { day, ..Default::default() }).unwrap();
        ties::tie(&door, &marie, "sioul:event/e-2", &ties::Said::default()).unwrap();
        tie_invoice(&door, "c-2", &one, day, "Ledger 1".into(), &[]).unwrap();
        tie_invoice(&door, "c-3", &one, day, "Ledger 1".into(), &["c-2".into(), "c-3".into()]).unwrap();
        tie_invoice(&door, "c-3", &two, day, "Ledger 2".into(), &[]).unwrap();
        tie_invoice(&door, "c-2", &two, day, "Ledger 2".into(), &[]).unwrap();
        let asked: BTreeSet<String> = [one.clone(), two.clone(), free].into();
        let around = Around::read_in(&door, &loaded, &asked);
        let client = |id: &str, name: &str, card: &str, mark: &str| AroundClient { id: id.into(), name: name.into(), cards: Some(card.to_string()).filter(|c| !c.is_empty()).into_iter().collect(), mark: mark.into() };
        assert_eq!(around.clients, [client("c-2", "Jean Exemple", "", ""), client("c-3", "Marie Exemple", "card-marie", "mark-1")]);
        assert_eq!(around.projects, [AroundProject { address: "sioul:project/site".into(), client: "c-3".into(), open: true }, AroundProject { address: "sioul:project/old".into(), client: "c-3".into(), open: false }]);
        assert_eq!(around.appointments, [AroundAppointment { address: "sioul:event/e-1".into(), client: "c-3".into(), day: day.unwrap() }]);
        assert_eq!(around.tied, [(one.clone(), "c-3".to_string()), (two, "c-2".to_string())].into(), "one client an invoice; of two, the first by id");
        assert!(untie_invoice(&door, "c-3", &one).unwrap());
        assert!(!untie_invoice(&door, "c-3", &one).unwrap());
        assert_eq!(Around::read_in(&Shut, &loaded, &asked), Around::default(), "a list that does not open");
    }
}
