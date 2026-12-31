// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an external invoice is tied to (docs/projects.md, "External
//! invoices"). **Every automatic tie is a rule's** (the standing rule of 14
//! December 2026, no hard-coded binding: `wiring::external`, its three
//! presets, on by default, in the Rules table, with Undo): a tie a preset
//! wrote reads as **found** (`how = "found"` in Sioul's links), with "Not
//! this one". This module only reads: what the person tied (by hand), what a
//! rule found, and what is merely **offered**, never tied by itself. By proof
//! only: **a name alone never ties**, it offers.
//!
//! 1. **Its client**: a tie the person made wins; else the one a rule found
//!    (`external-invoice-client`: the client holding the customer's card, or
//!    the client the customer became); else that client by proof, offered
//!    while no rule tied it (the preset off, or not run yet); else, when the
//!    customer's name is exactly one client's, that client offered ("With …?").
//! 2. **Its contact**: the customer's card, else the client's first card.
//! 3. **Its project**: one tied by hand wins; else the one a rule found
//!    (`external-invoice-project`: exactly one open project for its client);
//!    else the client's open projects, offered.
//! 4. **Its appointment**: one tied by hand wins; else the one a rule found
//!    (`external-invoice-event`: the client's one appointment on the
//!    service's days); else those, offered.
//! 5. **Tasks**: by the person's hand, or an agent's `link`, alone.
//!
//! What a rule may tie is computed here too (`proven_client`,
//! `open_projects`, `appointments`), so that the rule and the card read one way.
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
    /// What the rules found, by the invoice's address (Sioul's links, `how = FOUND`):
    /// a client's, a project's, an appointment's address.
    pub found: BTreeMap<String, Vec<String>>,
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

/// How a rule's tie is written in Sioul's links: found, never the person's own.
pub const FOUND: &str = "found";

/// A client's address (`sioul:client/<id>`).
pub fn client_address(id: &str) -> String {
    crate::clients::address::client_uri(id)
}

/// The client the customer's proof names: the client the customer became
/// (its mark), else the client holding the customer's card.
pub fn proven_client(record: &Record, world: &World) -> Option<String> {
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

/// The open projects for `client`, by their addresses: what a rule may tie when there is exactly one.
pub fn open_projects(world: &World, client: &str) -> Vec<String> {
    world.projects.iter().filter(|p| p.open && p.client == client).map(|p| p.address.clone()).collect()
}

/// The appointments of `client` on the days `record` bills (its date when it says none).
pub fn appointments(world: &World, client: &str, record: &Record) -> Vec<String> {
    let Some((from, until)) = days(record) else { return Vec::new() };
    world.appointments.iter().filter(|a| a.client == client && from <= a.day && a.day <= until).map(|a| a.address.clone()).collect()
}

/// The client an invoice is for, as a rule reads it: the person's tie, else
/// the one a rule found, else the customer's proof; never one the person
/// said "not this one" of.
pub fn client_of(record: &Record, world: &World) -> Option<String> {
    let address = record.address();
    let refused = |id: &str| world.refused.contains(&(address.clone(), client_address(id)));
    world.hand_client.get(&address).cloned().or_else(|| found_of(world, &address, "sioul:client/").map(|c| c.trim_start_matches(crate::clients::address::PREFIX).to_string()).filter(|c| !refused(c))).or_else(|| proven_client(record, world).filter(|c| !refused(c)))
}

/// The address a rule found for `address`, of a kind (by its prefix).
fn found_of(world: &World, address: &str, prefix: &str) -> Option<String> {
    world.found.get(address).and_then(|all| all.iter().find(|a| a.starts_with(prefix)).cloned())
}

/// One end decided: the person's tie, else the one a rule found (unless
/// refused since), else the candidates, offered (refused ones taken out).
fn decided(hand: Option<String>, found: Option<String>, candidates: Vec<String>, refused: &dyn Fn(&str) -> bool) -> Tie {
    if let Some(hand) = hand {
        return Tie::Hand(hand);
    }
    if let Some(found) = found.filter(|f| !refused(f)) {
        return Tie::Found(found);
    }
    let left: Vec<String> = candidates.into_iter().filter(|c| !refused(c)).collect();
    if left.is_empty() { Tie::None } else { Tie::Offered(left) }
}

/// What `record` is tied to, as the world says now; `others` are the
/// extension's other records, for a card shared by two customers; `pdf`, its
/// kept file's bytes when the view read them (for Factur-X), else none.
pub fn ties(record: &Record, world: &World, others: &[Record], pdf: Option<&[u8]>) -> Ties {
    let address = record.address();
    let refused = |other: &str| world.refused.contains(&(address.clone(), other.to_string()));
    let hand: &[String] = world.hand.get(&address).map(Vec::as_slice).unwrap_or(&[]);
    let mut out = Ties::default();
    // The client: the person's word, else a rule's, else proof offered, else a name offers.
    let proven = proven_client(record, world);
    let found_client = found_of(world, &address, "sioul:client/").map(|c| c.trim_start_matches(crate::clients::address::PREFIX).to_string());
    out.client = match (world.hand_client.get(&address), &found_client, &proven) {
        (Some(tied), _, _) => Tie::Hand(tied.clone()),
        (None, Some(found), _) if !refused(&client_address(found)) => Tie::Found(found.clone()),
        (None, _, Some(proof)) if !refused(&client_address(proof)) => Tie::Offered(vec![proof.clone()]),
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
    // Candidates only through a client the person tied or a rule found: never through an offer.
    let projects: Vec<String> = client.as_ref().map(|id| open_projects(world, id)).unwrap_or_default();
    out.project = decided(hand_of("sioul:project/"), found_of(world, &address, "sioul:project/"), projects, &refused);
    let appointments: Vec<String> = client.as_ref().map(|id| appointments(world, id, record)).unwrap_or_default();
    out.event = decided(hand_of("sioul:event/"), found_of(world, &address, "sioul:event/"), appointments, &refused);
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
        && let Ok(read) = crate::clients::record::every(door.as_ref())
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
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for edge in &loaded.local.links {
        // A rule's tie reads as found; the person's (Link, or This one) as theirs.
        if edge.how == FOUND {
            if addresses.contains(&edge.from) {
                found.entry(edge.from.clone()).or_default().push(edge.to.clone());
            }
            continue;
        }
        for (this, other) in [(&edge.from, &edge.to), (&edge.to, &edge.from)] {
            if !addresses.contains(this) {
                continue;
            }
            // A client tied by Link, in Sioul's links: the person's client too.
            if let Some(id) = other.strip_prefix(crate::clients::address::PREFIX) {
                world.hand_client.entry(this.clone()).or_insert_with(|| id.to_string());
            } else {
                hand.entry(this.clone()).or_default().insert(other.clone());
            }
        }
    }
    world.found = found;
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

    /// The customer's card proves its client: offered while no rule tied it;
    /// once the preset's tie is written (found), its one open project and its
    /// appointment of the day are offered, and found once their rules tie them.
    #[test]
    fn a_card_proof_offers_and_a_rule_s_tie_is_found() {
        let r = record(|_| {});
        let mut w = world();
        let t = ties(&r, &w, &[], None);
        assert_eq!(t.client, Tie::Offered(vec!["c-marie".into()]), "proof alone, no rule's tie yet: offered");
        assert_eq!(t.contact, "card-marie");
        assert_eq!((t.project.clone(), t.event.clone()), (Tie::None, Tie::None), "nothing through an offer");
        assert_eq!(proven_client(&r, &w).as_deref(), Some("c-marie"));
        assert_eq!(client_of(&r, &w).as_deref(), Some("c-marie"), "what a rule reads");
        assert_eq!(open_projects(&w, "c-marie"), ["sioul:project/massages"], "the open one alone");
        assert_eq!(appointments(&w, "c-marie", &r), ["sioul:event/a1"], "the appointment of its day");
        w.found.insert(r.address(), vec!["sioul:client/c-marie".into()]);
        let t = ties(&r, &w, &[], None);
        assert_eq!(t.client, Tie::Found("c-marie".into()));
        assert_eq!(t.project, Tie::Offered(vec!["sioul:project/massages".into()]));
        w.found.get_mut(&r.address()).unwrap().extend(["sioul:project/massages".to_string(), "sioul:event/a1".to_string()]);
        let t = ties(&r, &w, &[], None);
        assert_eq!((t.project, t.event), (Tie::Found("sioul:project/massages".into()), Tie::Found("sioul:event/a1".into())));
        assert!(t.conflicts.is_empty(), "{:?}", t.conflicts);
        // The client the customer became, by its mark, is proof as well.
        let mut w = world();
        w.cards.clear();
        w.clients[1].mark = r.customer.clone();
        assert_eq!(proven_client(&r, &w).as_deref(), Some("c-jean"));
    }

    /// A name alone never ties: one client of that name is offered; two, nothing.
    #[test]
    fn a_name_only_offers() {
        let mut w = world();
        w.cards.clear();
        let r = record(|r| r.customer_name = "EXEMPLE marie".into());
        let t = ties(&r, &w, &[], None);
        assert_eq!(t.client, Tie::Offered(vec!["c-marie".into()]));
        assert_eq!(client_of(&r, &w), None, "no rule ties by a name");
        assert_eq!((t.project.clone(), t.event.clone()), (Tie::None, Tie::None), "nothing through an offer");
        w.clients.push(Client { id: "c-marie-2".into(), name: "Marie Exemple".into(), ..Client::default() });
        assert_eq!(ties(&r, &w, &[], None).client, Tie::None, "two of that name: none offered");
    }

    /// The person's tie wins over a rule's, and the proof at odds with it is said.
    #[test]
    fn a_hand_tie_wins() {
        let r = record(|_| {});
        let mut w = world();
        w.found.insert(r.address(), vec!["sioul:client/c-marie".into()]);
        w.hand_client.insert(r.address(), "c-jean".into());
        w.hand.insert(r.address(), vec!["sioul:project/other".into(), "sioul:task/t1".into()]);
        let t = ties(&r, &w, &[], None);
        assert_eq!(t.client, Tie::Hand("c-jean".into()));
        assert_eq!(client_of(&r, &w).as_deref(), Some("c-jean"));
        assert_eq!(t.project, Tie::Hand("sioul:project/other".into()));
        assert_eq!(t.others, vec!["sioul:task/t1".to_string()], "a task by hand alone");
        assert_eq!(t.conflicts, vec![Conflict::OtherClient { billed: "c-marie".into(), tied: "c-jean".into() }]);
    }

    /// "Not this one" sticks: a rule's tie refused reads as none; the others stay offered.
    #[test]
    fn not_this_one_sticks() {
        let r = record(|r| {
            r.service_from = "2026-11-20".into();
            r.service_to = "2026-11-30".into();
        });
        let mut w = world();
        w.found.insert(r.address(), vec!["sioul:client/c-marie".into()]);
        assert_eq!(ties(&r, &w, &[], None).event, Tie::Offered(vec!["sioul:event/a1".into(), "sioul:event/a2".into()]), "two in its days: offered");
        w.refused.insert((r.address(), "sioul:event/a1".into()));
        assert_eq!(ties(&r, &w, &[], None).event, Tie::Offered(vec!["sioul:event/a2".into()]));
        w.refused.insert((r.address(), "sioul:client/c-marie".into()));
        assert_eq!(ties(&r, &w, &[], None).client, Tie::None, "the client refused: neither found nor offered by its name");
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
