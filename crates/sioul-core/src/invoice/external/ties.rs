// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an external invoice is tied to, computed when it is read, never
//! stored (docs/projects.md, "External invoices"): only the person's own
//! decisions are kept (a tie made by hand, "not this one"), and what Sioul
//! finds counts until the person corrects it. By proof only: **a name alone
//! never ties**, it offers.
//!
//! 1. **Its client**: a tie the person made wins; else the customer's card
//!    (the contacts' door binds each customer to a card by a whole number or
//!    an e-mail address, or makes one), and that card's client, or the
//!    client the customer became (its mark); else, when the customer's name
//!    is exactly one client's, that client is offered ("With …?").
//! 2. **Its contact**: the customer's card, else the client's first card.
//! 3. **Its project**: one tied by hand wins; else exactly one open project
//!    for that client is found ("Not this project"); several are offered.
//! 4. **Its appointment**: one tied by hand wins; else the client's
//!    appointment on the service's days (its date when it says none): one is
//!    found ("Not this one"), several offered, none nothing.
//! 5. **Tasks**: by the person's hand, or an agent's `link`, alone.
//!
//! **Conflicts** (`Conflict`), each a quiet line on the invoice's card.

use super::Record;
use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};

/// How an end of an external invoice is known.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Tie {
    /// Nothing known.
    #[default]
    None,
    /// The person tied it: their word.
    Hand(String),
    /// Found by proof: counts until the person says "not this one".
    Found(String),
    /// Offered, by a name or because several fit: never a tie until the person says it.
    Offered(Vec<String>),
}

impl Tie {
    /// The one thing it names, tied by hand or found.
    pub fn one(&self) -> Option<&str> {
        match self {
            Tie::Hand(one) | Tie::Found(one) => Some(one),
            _ => None,
        }
    }

    /// Its word for the window and the agents: `none`, `hand`, `found`, `offered`.
    pub fn word(&self) -> &'static str {
        match self {
            Tie::None => "none",
            Tie::Hand(_) => "hand",
            Tie::Found(_) => "found",
            Tie::Offered(_) => "offered",
        }
    }
}

/// A conflict, said on the invoice's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conflict {
    /// The service bills a customer whose card belongs to one client, but the
    /// person tied the invoice to another (both client ids).
    OtherClient { billed: String, tied: String },
    /// One card holds two of the service's customers (another invoice's customer is on it too).
    SharedCard { card: String },
    /// A number of the service's equals one of Sioul's own invoices'.
    SameNumber { number: String },
    /// Sioul's numbering pattern gives numbers of the service's shape.
    SameShape,
    /// A numbered invoice that has left the service.
    Gone,
    /// Its file could not be fetched (none kept).
    NoFile,
    /// The service says it carries Factur-X, and the PDF kept holds none.
    NotFacturX,
}

impl Conflict {
    /// Its word, which names its sentence (`invoices-external-conflict-<word>`).
    pub fn word(&self) -> &'static str {
        match self {
            Conflict::OtherClient { .. } => "other-client",
            Conflict::SharedCard { .. } => "shared-card",
            Conflict::SameNumber { .. } => "same-number",
            Conflict::SameShape => "same-shape",
            Conflict::Gone => "gone",
            Conflict::NoFile => "no-file",
            Conflict::NotFacturX => "not-factur-x",
        }
    }
}

/// A client as matching reads it: its id, its name as shown, its cards'
/// UIDs, and the mark of the extension's person it came from ("" none).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub cards: Vec<String>,
    pub mark: String,
}

/// A project for a client, as matching reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Project {
    /// Its address (`sioul:project/<id>`).
    pub address: String,
    /// The client it is for (its id), "" none.
    pub client: String,
    pub open: bool,
}

/// An appointment of a client: its address and its day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appointment {
    pub address: String,
    pub client: String,
    pub day: Date,
}

/// What the rest of Sioul says, read once for every external invoice of a view.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub clients: Vec<Client>,
    /// The cards the contacts' door bound to each customer's mark (`cards::uids_by_mark`): mark → card UID.
    pub cards: BTreeMap<String, String>,
    pub projects: Vec<Project>,
    pub appointments: Vec<Appointment>,
    /// The person's ties, by the invoice's address: the client tied by hand
    /// (its id), and the other addresses tied by hand (Sioul's links).
    pub hand_client: BTreeMap<String, String>,
    pub hand: BTreeMap<String, Vec<String>>,
    /// "Not this one": (the invoice's address, the address refused).
    pub refused: BTreeSet<(String, String)>,
    /// Sioul's own invoices' numbers.
    pub own_numbers: BTreeSet<String>,
    /// Sioul's pattern gives numbers of the service's shape (`external::overlaps`).
    pub same_shape: bool,
}

/// What an external invoice is tied to, and what is at odds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ties {
    /// A client, by its id.
    pub client: Tie,
    /// The card it bills, by its UID; "" none.
    pub contact: String,
    /// A project, by its address.
    pub project: Tie,
    /// An appointment, by its address.
    pub event: Tie,
    /// Tasks and anything else tied by hand, by their addresses.
    pub others: Vec<String>,
    pub conflicts: Vec<Conflict>,
}

/// A name's words, folded, in order: "EXEMPLE Marie" and "Marie Exemple" are one.
fn words(name: &str) -> Vec<String> {
    let folded: String = crate::text::fold(name).into_iter().collect::<String>().to_lowercase();
    let mut words: Vec<String> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect();
    words.sort();
    words
}

/// A client's address (`sioul:client/<id>`).
fn client_address(id: &str) -> String {
    crate::clients::address::client_uri(id)
}

/// The client the customer's proof names: the client the customer became
/// (its mark), else the client holding the customer's card.
fn proven_client(record: &Record, world: &World) -> Option<String> {
    if record.customer.is_empty() {
        return None;
    }
    if let Some(client) = world.clients.iter().find(|c| c.mark == record.customer) {
        return Some(client.id.clone());
    }
    let card = world.cards.get(&record.customer)?;
    world.clients.iter().filter(|c| c.cards.iter().any(|u| u == card)).map(|c| c.id.clone()).min()
}

/// The days its service covers: from and until, or its date alone.
fn days(record: &Record) -> Option<(Date, Date)> {
    let from = record.service_from.parse::<Date>().ok().or_else(|| record.day())?;
    let until = record.service_to.parse::<Date>().ok().unwrap_or(from);
    Some((from.min(until), from.max(until)))
}

/// One end decided: the person's tie, else the one found by proof unless
/// refused, else those offered (refused ones taken out).
fn decided(hand: Option<String>, candidates: Vec<String>, refused: &dyn Fn(&str) -> bool) -> Tie {
    if let Some(hand) = hand {
        return Tie::Hand(hand);
    }
    let left: Vec<String> = candidates.into_iter().filter(|c| !refused(c)).collect();
    match left.len() {
        0 => Tie::None,
        1 => Tie::Found(left.into_iter().next().unwrap_or_default()),
        _ => Tie::Offered(left),
    }
}

/// What `record` is tied to, as the world says now; `others` are the
/// extension's other records, for a card shared by two customers; `pdf`, its
/// kept file's bytes when the view read them (for Factur-X), else none.
pub fn ties(record: &Record, world: &World, others: &[Record], pdf: Option<&[u8]>) -> Ties {
    let address = record.address();
    let refused = |other: &str| world.refused.contains(&(address.clone(), other.to_string()));
    let hand: &[String] = world.hand.get(&address).map(Vec::as_slice).unwrap_or(&[]);
    let mut out = Ties::default();
    // The client: the person's word, else proof, else a name offers.
    let proven = proven_client(record, world);
    out.client = match (world.hand_client.get(&address), &proven) {
        (Some(tied), _) => Tie::Hand(tied.clone()),
        (None, Some(found)) if !refused(&client_address(found)) => Tie::Found(found.clone()),
        _ => {
            let named = words(&record.customer_name);
            let same: Vec<String> = if named.is_empty() { Vec::new() } else { world.clients.iter().filter(|c| words(&c.name) == named).map(|c| c.id.clone()).filter(|id| !refused(&client_address(id))).collect() };
            if same.len() == 1 { Tie::Offered(same) } else { Tie::None }
        }
    };
    if let (Some(tied), Some(billed)) = (world.hand_client.get(&address), &proven)
        && tied != billed
    {
        out.conflicts.push(Conflict::OtherClient { billed: billed.clone(), tied: tied.clone() });
    }
    // The contact: the customer's card, else the client's first.
    let client = out.client.one().map(str::to_string);
    out.contact = world.cards.get(&record.customer).cloned().or_else(|| client.as_ref().and_then(|id| world.clients.iter().find(|c| c.id == *id)).and_then(|c| c.cards.first().cloned())).unwrap_or_default();
    // The project and the appointment, through the client.
    let hand_of = |prefix: &str| hand.iter().find(|a| a.starts_with(prefix)).cloned();
    let projects: Vec<String> = client.as_ref().map(|id| world.projects.iter().filter(|p| p.open && p.client == *id).map(|p| p.address.clone()).collect()).unwrap_or_default();
    out.project = decided(hand_of("sioul:project/"), projects, &refused);
    let appointments: Vec<String> = match (client.as_ref(), days(record)) {
        (Some(id), Some((from, until))) => world.appointments.iter().filter(|a| a.client == *id && from <= a.day && a.day <= until).map(|a| a.address.clone()).collect(),
        _ => Vec::new(),
    };
    out.event = decided(hand_of("sioul:event/"), appointments, &refused);
    out.others = hand.iter().filter(|a| !a.starts_with("sioul:project/") && !a.starts_with("sioul:event/")).cloned().collect();
    // What is at odds.
    if !record.customer.is_empty()
        && let Some(card) = world.cards.get(&record.customer)
        && others.iter().any(|o| !o.customer.is_empty() && o.customer != record.customer && world.cards.get(&o.customer) == Some(card))
    {
        out.conflicts.push(Conflict::SharedCard { card: card.clone() });
    }
    if !record.number.is_empty() && world.own_numbers.contains(&record.number) {
        out.conflicts.push(Conflict::SameNumber { number: record.number.clone() });
    } else if !record.number.is_empty() && world.same_shape {
        out.conflicts.push(Conflict::SameShape);
    }
    if record.gone {
        out.conflicts.push(Conflict::Gone);
    }
    if !record.draft && record.file_sha256.is_empty() {
        out.conflicts.push(Conflict::NoFile);
    }
    if record.factur_x && pdf.is_some_and(|bytes| !holds_factur_x(bytes)) {
        out.conflicts.push(Conflict::NotFacturX);
    }
    out
}

/// The world as Sioul's stores say it now, for the external invoices
/// `records` of the invoices' folder `dir`: the clients (through their door;
/// none while the store is not open here), the cards each customer is bound
/// to, each client's open projects and appointments (the clients' tie
/// index), the person's ties to each invoice (the clients' tie files, the
/// local links, a task's or an event's own link) and refusals (the life
/// files), Sioul's own numbers and whether `pattern` gives numbers of the
/// service's shape.
pub fn world(loaded: &crate::links::Loaded, dir: &std::path::Path, records: &[Record], pattern: Option<&crate::invoice::series::Pattern>) -> World {
    use crate::clients::ties::{Index, Sources, TieHow};
    let mut world = World::default();
    let addresses: BTreeSet<String> = records.iter().map(Record::address).collect();
    if let Ok(door) = crate::clients::door::opened()
        && let Ok(read) = crate::clients::record::list(door.as_ref())
    {
        let clients: Vec<&crate::clients::record::Client> = read.items.iter().filter(|c| c.listed()).collect();
        world.clients = clients.iter().map(|c| Client { id: c.id.clone(), name: c.shown_name(&loaded.contacts), cards: c.cards.clone(), mark: c.mark.clone() }).collect();
        let sources = Sources { contacts: &loaded.contacts, events: &loaded.events, projects: &loaded.projects, ..Sources::default() };
        let index = Index::build(door.as_ref(), &read.items, &sources);
        let open: BTreeSet<String> = loaded.projects.iter().filter(|p| p.is_current()).map(|p| crate::links::project_uri(&p.id)).collect();
        for client in &clients {
            for tie in index.of_client(&client.id) {
                match tie.how {
                    TieHow::Project => world.projects.push(Project { address: tie.other.clone(), client: client.id.clone(), open: open.contains(&tie.other) }),
                    TieHow::Appointment => {
                        if let Some(day) = tie.day {
                            world.appointments.push(Appointment { address: tie.other.clone(), client: client.id.clone(), day });
                        }
                    }
                    _ => {}
                }
            }
        }
        for address in &addresses {
            if let Some((client, _)) = index.clients_of(address).into_iter().next() {
                world.hand_client.insert(address.clone(), client);
            }
        }
    }
    for extension in records.iter().map(|r| r.extension.as_str()).collect::<BTreeSet<&str>>() {
        world.cards.extend(crate::extensions::cards::uids_by_mark(extension, true));
    }
    // The person's own ties: the local links, both ways; a task's or an event's link to the invoice.
    let mut hand: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for edge in &loaded.local.links {
        if addresses.contains(&edge.from) {
            hand.entry(edge.from.clone()).or_default().insert(edge.to.clone());
        }
        if addresses.contains(&edge.to) {
            hand.entry(edge.to.clone()).or_default().insert(edge.from.clone());
        }
    }
    for task in &loaded.tasks {
        for link in task.links.iter().filter(|l| addresses.contains(&l.uri)) {
            hand.entry(link.uri.clone()).or_default().insert(crate::links::task_uri(&task.uid));
        }
    }
    for event in &loaded.events {
        for link in event.links.iter().filter(|l| addresses.contains(&l.uri)) {
            hand.entry(link.uri.clone()).or_default().insert(crate::links::event_uri(&event.uid));
        }
    }
    world.hand = hand.into_iter().map(|(k, v)| (k, v.into_iter().collect())).collect();
    world.refused = crate::invoice::lives::Lives::load(dir).refused;
    world.own_numbers = crate::invoice::records_in(dir).into_iter().map(|i| i.number).filter(|n| !n.is_empty()).collect();
    world.same_shape = pattern.is_some_and(|p| super::overlaps(p, records).is_some());
    world
}

/// Whether a PDF carries an e-invoice's XML: Factur-X's, ZUGFeRD's or XRechnung's file name in it.
pub fn holds_factur_x(pdf: &[u8]) -> bool {
    ["factur-x.xml", "zugferd-invoice.xml", "xrechnung.xml"].iter().any(|name| pdf.windows(name.len()).any(|w| w.eq_ignore_ascii_case(name.as_bytes())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(changes: impl FnOnce(&mut Record)) -> Record {
        let mut r = Record {
            format: 1,
            extension: "ledger".into(),
            id: "1001".into(),
            number: "F-2026-0042".into(),
            kind: "invoice".into(),
            date: "2026-11-20".into(),
            customer: "ledger.0123456789abcdef.0123456789abcdef0123456789abcdef@extensions.sioul".into(),
            customer_name: "Marie Exemple".into(),
            file_sha256: "ab".into(),
            key: "0123456789abcdef0123456789abcdef".into(),
            ..Record::default()
        };
        changes(&mut r);
        r
    }

    fn world() -> World {
        World {
            clients: vec![
                Client { id: "c-marie".into(), name: "Marie Exemple".into(), cards: vec!["card-marie".into()], mark: String::new() },
                Client { id: "c-jean".into(), name: "Jean Exemple".into(), cards: vec!["card-jean".into()], mark: String::new() },
            ],
            cards: [("ledger.0123456789abcdef.0123456789abcdef0123456789abcdef@extensions.sioul".to_string(), "card-marie".to_string())].into(),
            projects: vec![Project { address: "sioul:project/massages".into(), client: "c-marie".into(), open: true }, Project { address: "sioul:project/old".into(), client: "c-marie".into(), open: false }],
            appointments: vec![Appointment { address: "sioul:event/a1".into(), client: "c-marie".into(), day: "2026-11-20".parse().unwrap() }, Appointment { address: "sioul:event/a2".into(), client: "c-marie".into(), day: "2026-11-27".parse().unwrap() }],
            ..World::default()
        }
    }

    /// The customer's card ties the invoice to its client, its one open
    /// project and its appointment of the day.
    #[test]
    fn a_card_proof_ties() {
        let r = record(|_| {});
        let t = ties(&r, &world(), &[], None);
        assert_eq!(t.client, Tie::Found("c-marie".into()));
        assert_eq!(t.contact, "card-marie");
        assert_eq!(t.project, Tie::Found("sioul:project/massages".into()), "the open one alone");
        assert_eq!(t.event, Tie::Found("sioul:event/a1".into()), "the appointment of its day");
        assert!(t.conflicts.is_empty(), "{:?}", t.conflicts);
        // The client the customer became, by its mark, ties as well.
        let mut w = world();
        w.cards.clear();
        w.clients[1].mark = r.customer.clone();
        assert_eq!(ties(&r, &w, &[], None).client, Tie::Found("c-jean".into()));
    }

    /// A name alone never ties: one client of that name is offered; two, nothing.
    #[test]
    fn a_name_only_offers() {
        let mut w = world();
        w.cards.clear();
        let r = record(|r| r.customer_name = "EXEMPLE marie".into());
        let t = ties(&r, &w, &[], None);
        assert_eq!(t.client, Tie::Offered(vec!["c-marie".into()]));
        assert_eq!((t.project.clone(), t.event.clone()), (Tie::None, Tie::None), "nothing through an offer");
        w.clients.push(Client { id: "c-marie-2".into(), name: "Marie Exemple".into(), ..Client::default() });
        assert_eq!(ties(&r, &w, &[], None).client, Tie::None, "two of that name: none offered");
    }

    /// The person's tie wins, and a found tie at odds with it is said.
    #[test]
    fn a_hand_tie_wins() {
        let r = record(|_| {});
        let mut w = world();
        w.hand_client.insert(r.address(), "c-jean".into());
        w.hand.insert(r.address(), vec!["sioul:project/other".into(), "sioul:task/t1".into()]);
        let t = ties(&r, &w, &[], None);
        assert_eq!(t.client, Tie::Hand("c-jean".into()));
        assert_eq!(t.project, Tie::Hand("sioul:project/other".into()));
        assert_eq!(t.others, vec!["sioul:task/t1".to_string()], "a task by hand alone");
        assert_eq!(t.conflicts, vec![Conflict::OtherClient { billed: "c-marie".into(), tied: "c-jean".into() }]);
    }

    /// "Not this one" sticks: what was found is no longer, the others stay offered.
    #[test]
    fn not_this_one_sticks() {
        let r = record(|r| {
            r.service_from = "2026-11-20".into();
            r.service_to = "2026-11-30".into();
        });
        let mut w = world();
        assert_eq!(ties(&r, &w, &[], None).event, Tie::Offered(vec!["sioul:event/a1".into(), "sioul:event/a2".into()]), "two in its days: offered");
        w.refused.insert((r.address(), "sioul:event/a1".into()));
        assert_eq!(ties(&r, &w, &[], None).event, Tie::Found("sioul:event/a2".into()));
        w.refused.insert((r.address(), "sioul:project/massages".into()));
        assert_eq!(ties(&r, &w, &[], None).project, Tie::None);
        w.refused.insert((r.address(), "sioul:client/c-marie".into()));
        assert_eq!(ties(&r, &w, &[], None).client, Tie::None, "the client refused: not offered by its name either");
    }

    /// Every conflict this phase knows, listed.
    #[test]
    fn conflicts_are_listed() {
        let mut w = world();
        w.own_numbers.insert("F-2026-0042".into());
        let gone = record(|r| {
            r.gone = true;
            r.file_sha256.clear();
            r.factur_x = true;
        });
        let other = record(|r| {
            r.customer = "ledger.fedcba9876543210.0123456789abcdef0123456789abcdef@extensions.sioul".into();
            r.key = "fedcba9876543210fedcba9876543210".into();
        });
        w.cards.insert(other.customer.clone(), "card-marie".into());
        let t = ties(&gone, &w, &[other], Some(b"%PDF-1.7 no xml"));
        let said: Vec<&str> = t.conflicts.iter().map(Conflict::word).collect();
        assert_eq!(said, ["shared-card", "same-number", "gone", "no-file", "not-factur-x"]);
        w.own_numbers.clear();
        w.same_shape = true;
        assert!(ties(&gone, &w, &[], Some(b"%PDF /EF factur-x.xml")).conflicts.iter().map(Conflict::word).eq(["same-shape", "gone", "no-file"]));
        assert!(ties(&record(|r| r.draft = true), &world(), &[], None).conflicts.is_empty(), "a draft has no file to miss");
    }
}
