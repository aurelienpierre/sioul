// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The options that protect (docs/clients.md, "What protects"), stored in
//! `[clients.protect]`, and what the core enforces of them. **Lean and
//! permissive first**: every option is off but "rules may act on the
//! files"; nothing that reaches agents or rules today is closed by the mere
//! fact that someone is a client. "Clients' files stay on this device" is not
//! here: it is the part's own switch in Settings ▸ Sharing, its one place.

use serde::{Deserialize, Serialize};

/// `[clients.protect]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Protect {
    /// "AI agents may read and write clients' files" (off).
    pub agents_files: bool,
    /// "Rules may act on clients' files" (on).
    pub rules_files: bool,
    /// "Keep from AI agents what is tied to a client" (off).
    pub keep_tied: bool,
    /// "Is yours a health profession bound by secrecy where you work?":
    /// "yes", "no", or "" while not answered (asked where the other settings
    /// of the clients are, once a health mark exists or a keeping time is set).
    pub health_profession: String,
    /// A note, a record or an attachment was marked health by the person at
    /// least once: the question above has its place from then on.
    pub health_marked: bool,
    /// "Archive by itself" at the end of `active_years` (off).
    pub archive_by_itself: bool,
    /// Years after the last contact a client stays in the lists; 0 not set.
    pub active_years: u32,
    /// Years after the last contact a file is kept, then offered for erasing once a year; 0 not set.
    pub kept_years: u32,
}

impl Default for Protect {
    fn default() -> Protect {
        Protect { agents_files: false, rules_files: true, keep_tied: false, health_profession: String::new(), health_marked: false, archive_by_itself: false, active_years: 0, kept_years: 0 }
    }
}

impl Protect {
    /// Whether the person said theirs is a health profession bound by secrecy; an answer that does not read is a yes (`of`).
    pub fn health_profession(&self) -> bool {
        self.health_profession == "yes"
    }

    /// `[clients.protect]` as written, key by key, **failing closed**: a key
    /// that does not read takes its protective value (nothing to agents,
    /// nothing done by rules, what is tied kept, a health profession, the
    /// longest keeping time offered), never the default of all.
    pub fn of(value: &toml::Value) -> Protect {
        let closed = Protect { agents_files: false, rules_files: false, keep_tied: true, ..Protect::default() };
        let Some(t) = value.as_table() else { return closed };
        let flag = |key: &str, default: bool, protective: bool| match t.get(key) {
            None => default,
            Some(v) => v.as_bool().unwrap_or(protective),
        };
        let years = |key: &str, protective: u32| t.get(key).map_or(0, |v| v.as_integer().and_then(|n| u32::try_from(n).ok()).unwrap_or(protective));
        let profession = t.get("health_profession").map_or("", |v| v.as_str().filter(|answer| matches!(*answer, "" | "yes" | "no")).unwrap_or("yes"));
        let d = Protect::default();
        Protect {
            agents_files: flag("agents_files", d.agents_files, false),
            rules_files: flag("rules_files", d.rules_files, false),
            keep_tied: flag("keep_tied", d.keep_tied, true),
            health_profession: profession.to_string(),
            health_marked: flag("health_marked", d.health_marked, true),
            archive_by_itself: flag("archive_by_itself", d.archive_by_itself, false),
            active_years: years("active_years", 0),
            kept_years: years("kept_years", super::keep::KEPT_YEARS.into_iter().max().unwrap_or(0)),
        }
    }
}

/// Noted before the first note, record or attachment is marked health, and
/// when a file's page leads to the question of the health profession, once
/// (`Protect::health_marked`); a folder, a kind and a field marked note it
/// with their mark, set or taken off (`template`).
pub fn health_first_used(config_path: &std::path::Path, protect: &Protect) -> Result<(), String> {
    if protect.health_marked { Ok(()) } else { crate::config::set_toml_literal(config_path, "clients.protect.health_marked", "true") }
}

/// Whether the question of the health profession has something to change: a
/// keeping time set, a health mark made, or an answer to come back on.
pub fn asks_health_profession(settings: &super::template::Settings) -> bool {
    let p = &settings.protect;
    p.kept_years > 0 || p.health_marked || !p.health_profession.is_empty() || settings.folder.values().any(|f| f.health) || settings.kind.values().any(|k| k.health || k.field.values().any(|f| f.health))
}

use super::record::Client;
use super::ties::{Index, TieHow};
use std::collections::BTreeSet;

/// What agents must not get for clients' sake, counted and never named.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    /// Things, by address (`Consent::keep_persons`).
    pub things: BTreeSet<String>,
    /// Mail addresses, lowercase: the mail from or to them (`Consent::keep_addresses`).
    pub mail: BTreeSet<String>,
    /// A client's file, or its settings, does not open: who is kept can't be told, and every
    /// client is (`kept_as_read`).
    pub unknown: bool,
}

/// A mail address as `Kept::mail` holds it; "" for none.
fn mail_address(written: &str) -> String {
    let written = written.trim();
    let written = written.get(..7).filter(|s| s.eq_ignore_ascii_case("mailto:")).map_or(written, |_| &written[7..]);
    written.to_ascii_lowercase()
}

/// The mail addresses of these cards.
fn addresses_of<'a>(cards: impl Iterator<Item = &'a crate::contacts::Contact>) -> impl Iterator<Item = String> {
    cards.flat_map(|card| card.emails.iter().map(|e| mail_address(&e.value))).filter(|e| !e.is_empty())
}

/// What agents must not get for clients' sake: for every client when
/// "Keep from AI agents what is tied to a client" is on, else for each client
/// marked "Kept from AI agents", its address, its cards, what is tied to it
/// (appointments, tasks, time, invoices, messages), and the mail from or to
/// its addresses (its cards', and where its invoices are mailed: its record's,
/// its profile's, its invoices'); and, while agents may not read clients'
/// files, every invoice marked health (`health_invoices`). **Nothing else
/// closes because someone is a client.**
pub fn kept_from_agents(protect: &Protect, clients: &[Client], index: &Index, contacts: &[crate::contacts::Contact], profiles: &super::Clients, invoices: &[crate::invoice::Invoice], health_invoices: &[String]) -> Kept {
    let mut out = Kept::default();
    let kept = &mut out.things;
    if !protect.agents_files {
        kept.extend(health_invoices.iter().cloned());
    }
    let closed: Vec<&Client> = clients.iter().filter(|c| c.listed() && (protect.keep_tied || c.kept_from_agents)).collect();
    if closed.is_empty() {
        return out;
    }
    let addresses = &mut out.mail;
    // Their own invoices: one kept for the health mark alone closes nobody's mail.
    let mut billed: BTreeSet<&str> = BTreeSet::new();
    for c in &closed {
        kept.insert(c.uri());
        for uid in &c.cards {
            kept.insert(crate::links::contact_uri(uid));
            addresses.extend(addresses_of(contacts.iter().filter(|card| card.uid == *uid)));
        }
        addresses.insert(mail_address(&c.billing.email));
        addresses.extend(profiles.list.iter().filter(|p| !c.profile.is_empty() && p.id == c.profile).map(|p| mail_address(&p.email)));
        for tie in index.of_client(&c.id) {
            if !matches!(tie.how, TieHow::Project | TieHow::Supply | TieHow::Note) {
                kept.insert(tie.other.clone());
                // One UID may be held by a task and an event at once: both are theirs.
                if let Some(uid) = tie.other.strip_prefix("sioul:task/") {
                    kept.insert(format!("sioul:event/{uid}"));
                } else if let Some(uid) = tie.other.strip_prefix("sioul:event/") {
                    kept.insert(format!("sioul:task/{uid}"));
                }
            }
            if super::keep::bills(tie) {
                billed.insert(tie.other.as_str());
            }
        }
    }
    addresses.extend(invoices.iter().filter(|i| billed.contains(invoice_address(i).as_str())).map(|i| mail_address(&i.client.email)));
    addresses.remove("");
    out
}

/// An invoice's address: its draft's while it has no number.
fn invoice_address(invoice: &crate::invoice::Invoice) -> String {
    if invoice.number.is_empty() { crate::links::draft_uri(&invoice.draft) } else { crate::links::invoice_uri(&invoice.number) }
}

/// Whether agents may read and write a client's file (its description,
/// notes, rows, attachments): only while the person let them in, and never
/// for a client marked "Kept from AI agents". A program running as the
/// person gets the files through Sioul's own command line and agents' server
/// alone by this answer.
pub fn files_open_to_agents(protect: &Protect, client: &Client) -> bool {
    protect.agents_files && !client.kept_from_agents
}

/// Whether an invoice for this client is marked health: its file holds a
/// health mark (naming a patient and their care reveals care).
pub fn health_invoice(door: &dyn super::door::Door, client: &str, settings: &super::template::Settings) -> Result<bool, super::Error> {
    super::file::holds_health(door, client, settings)
}

/// Whether an invoice billing `reference` (its `client_ref`, `contact`
/// beside it) is for a client whose file holds a health mark, read now
/// through the store as it stands: what an invoice carries as `health` once
/// issued. The client is found as `resolve` finds a profile: by its address;
/// by a profile's id or name (`profiles`: what 0.1.0 writes, and every draft
/// until the drafts' gate), its client the one that adopted it or holds its
/// card; by the card a bare UID in `contact` names, or the reference's card.
/// **Cannot know is health**: the store waiting for its keyring, a record,
/// part of a file or the configuration that does not read all answer true,
/// so that the invoice is named by its number alone and kept from agents;
/// so does the address of a client this device does not hold (its file stays
/// on another, or no store is here). False only where none is named, or no
/// client is kept here (no store) and none is named by its address.
pub fn health_at_issue(opening: &super::door::Opening, reference: &str, contact: &str, profiles: Option<&super::Clients>) -> bool {
    let reference = reference.trim();
    let door = match opening {
        super::door::Opening::Open(door) => door.clone(),
        super::door::Opening::Wait => return true,
        super::door::Opening::NoStore => return super::address::Address::parse(reference).is_some(),
    };
    let Ok(read) = super::record::every(door.as_ref()) else { return true };
    if read.damaged > 0 && !reference.is_empty() {
        return true;
    }
    let clients = read.items;
    let by_card = |address: &str| -> Option<String> {
        let key = super::ties::card_key(address)?;
        clients.iter().filter(|c| c.listed() && c.cards.iter().any(|u| super::ties::card_key(u).as_deref() == Some(key.as_str()))).map(|c| c.id.clone()).min()
    };
    let named_profile = profiles.and_then(|p| p.list.iter().find(|p| !reference.is_empty() && !p.id.starts_with(super::address::PREFIX) && (p.id == reference || p.name.eq_ignore_ascii_case(reference))));
    let id = super::address::Address::parse(reference)
        .map(|a| a.client().to_string())
        .or_else(|| named_profile.and_then(|p| clients.iter().filter(|c| c.profile == p.id).map(|c| c.id.clone()).min().or_else(|| super::ties::card_of_address(&p.contact).and_then(|_| by_card(&p.contact)))))
        .or_else(|| (!contact.trim().is_empty()).then(|| by_card(contact.trim())).flatten())
        .or_else(|| super::ties::card_of_address(reference).and_then(|_| by_card(reference)));
    let Some(id) = id else { return false };
    let client = match super::record::find(door.as_ref(), &id) {
        Ok(Some(c)) => c,
        Ok(None) | Err(_) => return true,
    };
    // The templates' marks: none without a configuration; one that does not read cannot be told.
    let path = crate::config::default_path();
    let settings = match crate::config::Config::load(&path) {
        Ok(config) => config.clients,
        Err(_) if !crate::files::exists(&path) => super::template::Settings::default(),
        Err(_) => return true,
    };
    health_invoice(door.as_ref(), &client.id, &settings).unwrap_or(true)
}

/// The addresses of a client agents must not get because of what its cards
/// and projects are kept from: a client follows its cards (one kept, the
/// client kept) and the projects its cards are in or that name it (one
/// closed, the client kept; in none, as things outside projects are); and,
/// unless the person opened the files to agents, the parts of its file the
/// index names (rows, notes).
pub fn kept_by_consent(protect: &Protect, clients: &[Client], index: &Index, projects: &[crate::projects::Project], consent: &crate::consent::Consent) -> BTreeSet<String> {
    let mut kept = BTreeSet::new();
    for c in clients.iter().filter(|c| c.listed()) {
        let cards: Vec<String> = c.cards.iter().map(|u| crate::links::contact_uri(u)).collect();
        let mut in_projects: BTreeSet<String> = cards.iter().flat_map(|card| consent.projects_of(card)).collect();
        let me = c.uri();
        in_projects.extend(projects.iter().filter(|p| p.client.as_deref().map(str::trim).is_some_and(|named| named == me || cards.iter().any(|card| card == named))).map(|p| p.id.clone()));
        if cards.iter().any(|card| !consent.allows(card)) || !consent.allows_projects(in_projects.iter().map(String::as_str)) {
            kept.insert(me.clone());
        }
        if !files_open_to_agents(protect, c) {
            for tie in index.of_client(&c.id) {
                for end in [&tie.at, &tie.other] {
                    if super::address::Address::parse(end).is_some_and(|a| !matches!(a, super::address::Address::Client { .. })) {
                        kept.insert(end.clone());
                    }
                }
            }
        }
    }
    kept
}

/// What agents must not get for clients' sake, read as this program reads
/// everything: `kept_by_consent`, `kept_from_agents`, invoices marked health.
/// **Fails closed**: a clients' list that does not open, one record of it
/// that does not (whether it is kept cannot be told), or a store sealed
/// here that cannot be opened yet (the keyring locked or late), keeps every
/// card, and the mail from or to them.
pub fn kept_for_agents(config: &crate::config::Config, loaded: &crate::links::Loaded, consent: &crate::consent::Consent) -> Kept {
    kept_for_agents_in(&super::door::opening(), config, loaded, consent)
}

/// `kept_for_agents` with the store as it stands (`door::opening`).
pub fn kept_for_agents_in(opening: &super::door::Opening, config: &crate::config::Config, loaded: &crate::links::Loaded, consent: &crate::consent::Consent) -> Kept {
    let mut kept = kept_as_read(opening, config, loaded, consent);
    // The person's own addresses are on all of their mail: never one of them, on their own card or a client's.
    for own in crate::porch::own_addresses(&config.mail_sources()).iter().chain(config.accounts.iter().filter_map(|a| a.address.as_ref())) {
        kept.mail.remove(&mail_address(own));
    }
    kept
}

/// Whether anything of a client may be kept from agents, so that what tells
/// it (the cards) is worth reading for the mail alone: as `kept_for_agents`, in doubt yes.
pub fn keeps_someone(config: &crate::config::Config) -> bool {
    use super::door::Opening;
    config.clients.protect.keep_tied
        || match super::door::opening() {
            Opening::Open(door) => super::record::every(door.as_ref()).map_or(true, |read| read.damaged > 0 || read.items.iter().any(|c| c.kept_from_agents)),
            Opening::Wait => true,
            Opening::NoStore => false,
        }
}

fn kept_as_read(opening: &super::door::Opening, config: &crate::config::Config, loaded: &crate::links::Loaded, consent: &crate::consent::Consent) -> Kept {
    let protect = &config.clients.protect;
    let invoices = crate::invoice::all_in(&crate::invoice::folder());
    let health: Vec<String> = invoices.iter().filter(|i| i.health).map(invoice_address).collect();
    let every_card = |health: Vec<String>| -> Kept { Kept { unknown: true, things: loaded.contacts.iter().map(|c| crate::links::contact_uri(&c.uid)).chain(health).collect(), mail: addresses_of(loaded.contacts.iter()).collect() } };
    let profiles = config.records_root().and_then(|r| super::Clients::read_file(&r).ok());
    let door = match opening {
        super::door::Opening::Open(door) => door.clone(),
        // Sealed here, not open yet: who is a client cannot be told; wait, every card kept.
        super::door::Opening::Wait => return every_card(health),
        // No store on this device: no client record here. Under "Keep from AI agents what
        // is tied to a client", the cards of the client profiles are kept; a profiles' file
        // that does not read keeps every card.
        super::door::Opening::NoStore => {
            let health: Vec<String> = health.into_iter().filter(|_| !protect.agents_files).collect();
            if protect.keep_tied {
                match &profiles {
                    Some(p) => {
                        let cards: BTreeSet<String> = p.list.iter().filter_map(|p| super::ties::card_of_address(&p.contact)).collect();
                        let mut mail: BTreeSet<String> = addresses_of(loaded.contacts.iter().filter(|c| cards.contains(&c.uid))).chain(p.list.iter().map(|p| mail_address(&p.email))).collect();
                        mail.remove("");
                        return Kept { things: cards.iter().map(|uid| crate::links::contact_uri(uid)).chain(health).collect(), mail, unknown: false };
                    }
                    None if config.records_root().is_some() => return every_card(health),
                    None => {}
                }
            }
            return Kept { things: health.into_iter().collect(), mail: BTreeSet::new(), unknown: false };
        }
    };
    // The joined ones too: what still names one is tied to the client it joined.
    let every = match super::record::every(door.as_ref()) {
        Ok(read) if read.damaged == 0 => read.items,
        _ => return every_card(health),
    };
    let profiles = profiles.unwrap_or_default();
    let links = super::linked::links(loaded);
    let sources = super::ties::Sources { contacts: &loaded.contacts, events: &loaded.events, tasks: &loaded.tasks, invoices: &invoices, projects: &loaded.projects, profiles: Some(&profiles), links: &links, ..Default::default() };
    let index = Index::build(door.as_ref(), &every, &sources);
    let clients: Vec<Client> = every.into_iter().filter(Client::listed).collect();
    let mut kept = kept_from_agents(protect, &clients, &index, &loaded.contacts, &profiles, &invoices, &health);
    kept.things.extend(kept_by_consent(protect, &clients, &index, &loaded.projects, consent));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::address::Address;
    use crate::clients::door::Memory;
    use crate::clients::record::{self, Billing};
    use crate::clients::ties::{self, Said, Sources};
    use crate::contacts::{Contact, Labeled};

    /// Lean first: nothing is kept because someone is a client; the global
    /// option keeps every client's ties, the mark one client's; health
    /// invoices stay closed while agents may not read the files.
    #[test]
    fn nothing_closes_because_someone_is_a_client() {
        let door = Memory::new();
        let marie = Contact { uid: "c-1".into(), name: "Marie Exemple".into(), emails: vec![Labeled { label: String::new(), value: "Marie@example.org".into() }], ..Contact::default() };
        let a = record::make(&door, "", &["c-1".into()], Billing::default()).unwrap();
        let b = record::make(&door, "Robin", &["c-2".into()], Billing::default()).unwrap();
        ties::tie(&door, &Address::Client { id: a.id.clone() }, "sioul:task/t-1", &Said::default()).unwrap();
        let clients = record::list(&door).unwrap().items;
        let contacts = vec![marie];
        let index = ties::Index::build(&door, &clients, &Sources { contacts: &contacts, ..Sources::default() });
        let none = crate::clients::Clients::default();
        let kept_from_agents = |protect: &Protect, clients: &[Client], index: &ties::Index, health: &[String]| super::kept_from_agents(protect, clients, index, &contacts, &none, &[], health);
        let lean = Protect::default();
        assert!(kept_from_agents(&lean, &clients, &index, &[]) == Kept::default(), "lean: nothing closed");
        let all = Protect { keep_tied: true, ..Protect::default() };
        let kept = kept_from_agents(&all, &clients, &index, &[]);
        for k in ["sioul:contact/c-1", "sioul:contact/c-2", "sioul:task/t-1"] {
            assert!(kept.things.contains(k), "{k}: {kept:?}");
        }
        assert_eq!(kept.mail, BTreeSet::from(["marie@example.org".to_string()]), "the mail from and to their address, in any case");
        record::change(&door, &b.id, &record::Change { kept_from_agents: Some(true), ..Default::default() }).unwrap();
        let clients = record::list(&door).unwrap().items;
        let kept = kept_from_agents(&lean, &clients, &index, &["sioul:invoice/2026-014".into()]).things;
        assert!(kept.contains("sioul:contact/c-2") && !kept.contains("sioul:contact/c-1"), "the mark keeps its client alone");
        assert!(kept.contains("sioul:invoice/2026-014"), "a health invoice, files closed");
        let open = Protect { agents_files: true, ..Protect::default() };
        assert!(!kept_from_agents(&open, &clients, &index, &["sioul:invoice/2026-014".into()]).things.contains("sioul:invoice/2026-014"));
        assert!(files_open_to_agents(&open, &clients.iter().find(|c| c.id == a.id).unwrap().clone()));
        assert!(!files_open_to_agents(&open, &clients.iter().find(|c| c.id == b.id).unwrap().clone()), "kept from agents");
        assert!(!files_open_to_agents(&lean, &clients[0]), "closed until opened");
        // A key that does not read fails closed.
        let read: toml::Value = toml::from_str("keep_tied = \"yes\"\nagents_files = 1\n").unwrap();
        let p = Protect::of(&read);
        assert!(p.keep_tied && !p.agents_files);
        assert_eq!(Protect::of(&toml::Value::Table(Default::default())), Protect::default(), "lean when unsaid");
        // An answer that does not read is a yes, a keeping time the longest offered.
        for (written, health, years) in [("", false, 0), ("health_profession = \"no\"\nkept_years = 7", false, 7), ("health_profession = true", true, 0), ("health_profession = \"Yes\"", true, 0), ("kept_years = \"20\"", false, 30), ("kept_years = -1", false, 30)] {
            let p = Protect::of(&toml::from_str(written).unwrap());
            assert_eq!((p.health_profession(), p.kept_years), (health, years), "{written}");
        }
    }

    /// The keyring locked or late (the store sealed here and not open yet):
    /// every hook waits. Agents get no card, nothing is made of an
    /// extension's set, and the profiles' reading says so rather than bill a
    /// client by its address as if none existed. With no store on the device
    /// (a phone), nothing of a client is kept and the lean answer stands.
    #[test]
    fn a_store_that_waits_for_its_keyring_keeps_everything_and_makes_nothing() {
        use crate::clients::door::Opening;
        let config = crate::config::Config::default();
        let loaded = crate::links::Loaded { contacts: vec![Contact { uid: "c-1".into(), ..Contact::default() }, Contact { uid: "c-2".into(), ..Contact::default() }], ..Default::default() };
        let consent = crate::consent::Consent::new(&[], true);
        let kept = kept_for_agents_in(&Opening::Wait, &config, &loaded, &consent);
        let kept = kept.things;
        assert!(kept.contains("sioul:contact/c-1") && kept.contains("sioul:contact/c-2"), "every card kept while it waits: {kept:?}");
        assert!(kept_for_agents_in(&Opening::NoStore, &config, &loaded, &consent).things.iter().all(|k| !k.starts_with("sioul:contact/")), "no store, no client: lean");
        let set = crate::extensions::reply::ContactSet { id: "clients".into(), clients: true, ..Default::default() };
        let card = std::env::temp_dir().join(format!("sioul-clients-wait-{}.vcf", std::process::id()));
        assert_eq!(crate::clients::extension::after_set_in(&Opening::Wait, &config, "booking", &set, &[("m".into(), card)]), 0, "nothing made while it waits");
        let root = std::env::temp_dir().join(format!("sioul-clients-wait-{}", std::process::id()));
        // The lists' folder there: a missing one is said, never "no client" (`files::read_list`).
        std::fs::create_dir_all(&root).unwrap();
        assert!(crate::clients::Clients::load_in(&root, &Opening::Wait).is_err(), "wait, never no client");
        assert!(crate::clients::Clients::load_in(&root, &Opening::NoStore).is_ok_and(|c| c.list.is_empty()));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A client marked kept: the mail from them, to them and in copy, by the
    /// index or by its card alone, the draft going to them, the message their
    /// invoice left with and what a rule or the person made of their mail reach no
    /// agent, whatever the project says; another client's do. A record that
    /// does not open keeps everyone's.
    #[test]
    fn the_mail_of_a_kept_client_reaches_no_agent() {
        use crate::card::Card;
        use crate::clients::door::Opening;
        use crate::compose::Draft;
        use crate::links::{Edge, LocalLinks, Loaded, draft_uri, invoice_uri, mail_uri, task_uri};
        use crate::mailindex::{MailIndex, MailRef};
        let card = |uid: &str, mail: &str| Contact { uid: uid.into(), emails: vec![Labeled { label: String::new(), value: mail.into() }], ..Contact::default() };
        let door = std::sync::Arc::new(Memory::new());
        let kept = record::make(door.as_ref(), "", &["c-kept".into()], Billing { email: "Books@kept.example".into(), ..Billing::default() }).unwrap();
        record::change(door.as_ref(), &kept.id, &record::Change { kept_from_agents: Some(true), ..Default::default() }).unwrap();
        let other = record::make(door.as_ref(), "", &["c-other".into()], Billing::default()).unwrap();
        ties::tie(door.as_ref(), &Address::Client { id: kept.id.clone() }, &invoice_uri("2026-7"), &Said::default()).unwrap();
        let mut mail = MailIndex::default();
        let parties = |to: &[&str]| to.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        for (id, from, to) in [("from@x", "me@kept.example", vec!["jane@example.org"]), ("to@x", "jane@example.org", vec!["someone@example.org", "me@kept.example"]), ("books@x", "jane@example.org", vec!["books@kept.example"]), ("other@x", "me@other.example", vec!["jane@example.org"]), ("bill@x", "jane@example.org", vec!["new@else.example"]), ("tied@x", "third@else.example", vec![])] {
            mail.insert(id, MailRef { address: from.into(), parties: parties(&to), ..MailRef::default() });
        }
        ties::tie(door.as_ref(), &Address::Client { id: kept.id.clone() }, &mail_uri("tied@x"), &Said::default()).unwrap();
        let draft = |id: &str, to: &str| Draft { id: id.into(), to: vec![to.into()], ..Draft::default() };
        let made = |mail: &str, task: &str| Edge { from: task_uri(task), to: mail_uri(mail), how: crate::routetasks::MADE.into() };
        let local = LocalLinks { links: vec![Edge { from: mail_uri("bill@x"), to: invoice_uri("2026-7"), how: "link".into() }, made("from@x", "t-kept"), made("other@x", "t-other")], ..LocalLinks::default() };
        // What the person made from a message: its `via` link, or the note's own line.
        let via = |mail: &str| vec![crate::tasks::Link { uri: mail_uri(mail), label: String::new(), rel: "via".into() }];
        let task = |uid: &str, mail: &str, rel: &str| crate::tasks::Task { uid: uid.into(), links: via(mail).into_iter().map(|l| crate::tasks::Link { rel: rel.into(), ..l }).collect(), ..Default::default() };
        let tasks = vec![task("t-via", "from@x", "via"), task("t-via-other", "other@x", "via"), task("t-beside", "from@x", "related")];
        let events = vec![crate::agenda::EventRef { uid: "e-via".into(), links: via("to@x"), ..Default::default() }];
        let note = |path: &str, mail: &str| crate::notes::Note { path: path.into(), kind: crate::notes::NoteKind::Text, title: path.into(), tags: vec![], aliases: vec![], links: vec![], checkboxes: vec![], front: [("mail".to_string(), vec![mail_uri(mail)])].into(), modified: 0, created: None };
        let vault = Some(std::sync::Arc::new(crate::notes::Vault::of_notes(std::path::Path::new("/vault"), vec![note("kept.md", "from@x"), note("other.md", "other@x")], vec![])));
        let loaded = Loaded { tasks, events, vault, contacts: vec![card("c-kept", "Me@Kept.example"), card("c-other", "me@other.example")], mail: mail.into(), drafts: vec![draft("d-kept", "Someone <me@kept.example>"), draft("d-other", "me@other.example")], local, ..Loaded::default() };
        let config = crate::config::Config::default();
        let read = || {
            let mut consent = crate::consent::Consent::of(&loaded, true, None);
            let found = kept_for_agents_in(&Opening::Open(door.clone()), &config, &loaded, &consent);
            consent.keep_persons(found.things);
            consent.keep_addresses(found.mail, &loaded);
            consent
        };
        let consent = read();
        for uri in [mail_uri("from@x"), mail_uri("to@x"), mail_uri("books@x"), mail_uri("bill@x"), mail_uri("tied@x"), "mid:%3Cfrom%40x%3E".into(), draft_uri("d-kept"), task_uri("t-kept"), task_uri("t-via"), "sioul:event/e-via".into(), crate::notes::uri_of("kept.md")] {
            assert!(!consent.allows(&uri), "{uri}");
        }
        for uri in [mail_uri("other@x"), draft_uri("d-other"), task_uri("t-other"), task_uri("t-via-other"), task_uri("t-beside"), crate::notes::uri_of("other.md")] {
            assert!(consent.allows(&uri), "{uri}");
        }
        assert!(!consent.allows_mail(Some("<bill@x>"), None) && consent.closes_mail("mid:to@x") && !consent.closes_mail("mid:other@x"));
        // A message the index does not hold: by what its headers say.
        let read_card = |headers: &str| Card::from_bytes(format!("{headers}\r\nSubject: x\r\n\r\nx").as_bytes()).unwrap();
        for headers in ["From: A <ME@kept.example>", "From: jane@example.org\r\nTo: \"A\" <me@Kept.example>", "From: jane@example.org\r\nCc: b@example.org, me@kept.example", "From: jane@example.org\r\nBcc: me@kept.example", "From: list@example.org\r\nReply-To: me@kept.example"] {
            assert!(!consent.allows_mail(None, Some(&read_card(headers))), "{headers}");
        }
        assert!(consent.allows_mail(None, Some(&read_card("From: jane@example.org\r\nTo: me@other.example"))));
        // Whether the one that does not open is kept cannot be told.
        door.damage(&record::record_path(&other.id));
        let consent = read();
        assert!(!consent.allows(&mail_uri("other@x")) && !consent.allows("sioul:contact/c-other"));
        assert!(kept_for_agents_in(&Opening::Open(door.clone()), &config, &loaded, &consent).unknown, "and it is known that it can't be told");
    }

    /// At issue, an invoice for a client whose file holds a health mark is
    /// marked health however its draft names the client: its address, a
    /// profile's id or name (what 0.1.0 writes), a bare card UID beside it.
    /// What cannot be read counts as health, and a client named by its address
    /// that is not here; no store, no client.
    #[test]
    fn an_invoice_is_marked_health_at_issue_however_its_draft_names_the_client() {
        use crate::clients::door::Opening;
        let door = std::sync::Arc::new(Memory::new());
        let settings = crate::clients::template::Settings { folders_version: 1, kinds_version: 1, ..Default::default() };
        let care = record::make(door.as_ref(), "", &["c-care".into()], Billing::default()).unwrap();
        record::change(door.as_ref(), &care.id, &record::Change { profile: Some("p-care".into()), ..Default::default() }).unwrap();
        crate::clients::file::write_note(door.as_ref(), &care.id, &crate::clients::file::Note { text: "allergy".into(), health: true, ..Default::default() }, &settings).unwrap();
        let plain = record::make(door.as_ref(), "", &["c-plain".into()], Billing::default()).unwrap();
        let open = Opening::Open(door.clone());
        let profiles = crate::clients::Clients { list: vec![crate::clients::Profile { id: "p-care".into(), name: "Care Exemple".into(), contact: "sioul:contact/c-care".into(), ..Default::default() }] };
        assert!(health_at_issue(&open, &crate::clients::client_uri(&care.id), "", None), "by its address");
        assert!(health_at_issue(&open, "p-care", "", Some(&profiles)), "by a profile's id");
        assert!(health_at_issue(&open, "Care Exemple", "", Some(&profiles)), "by a profile's name");
        assert!(health_at_issue(&open, "Someone", "c-care", None), "by the bare card UID beside it");
        assert!(health_at_issue(&open, "sioul:contact/c-care", "", None), "by its card's address");
        assert!(!health_at_issue(&open, "sioul:contact/c-plain", "", None), "no mark, no health");
        assert!(!health_at_issue(&open, "Nobody", "", Some(&profiles)), "no client named");
        assert!(!health_at_issue(&Opening::NoStore, "p-care", "", Some(&profiles)), "no store, no client");
        // The address of a client whose file stays on another device: cannot be told.
        assert!(health_at_issue(&open, "sioul:client/absent", "", None), "not here");
        assert!(health_at_issue(&Opening::NoStore, "sioul:client/absent", "", None), "not here, and no store");
        assert!(health_at_issue(&Opening::Wait, "p-care", "", Some(&profiles)), "cannot know: health");
        // A note of the plain client that does not open: cannot be told free of a mark.
        let note = crate::clients::file::write_note(door.as_ref(), &plain.id, &crate::clients::file::Note { text: "x".into(), ..Default::default() }, &settings).unwrap();
        door.damage(&crate::clients::file::note_path(&plain.id, &note.id));
        assert!(health_at_issue(&open, "sioul:contact/c-plain", "", None), "a part that does not read counts");
    }

    /// A client follows its cards and projects: kept when a card is, or when a
    /// project naming it is closed; open otherwise, as things outside projects.
    #[test]
    fn a_client_follows_what_its_cards_and_projects_are_kept_from() {
        let door = Memory::new();
        let a = record::make(&door, "", &["c-1".into()], Billing::default()).unwrap();
        let b = record::make(&door, "", &["c-2".into()], Billing::default()).unwrap();
        let clients = record::list(&door).unwrap().items;
        let projects = vec![crate::projects::Project { id: "site".into(), title: "Site".into(), client: Some(a.uri()), ..Default::default() }];
        let index = ties::Index::build(&door, &clients, &Sources::default());
        let consent = crate::consent::Consent::new(&projects, true);
        let kept = kept_by_consent(&Protect::default(), &clients, &index, &projects, &consent);
        assert!(kept.contains(&a.uri()), "its project is closed (the default)");
        assert!(!kept.contains(&b.uri()), "in no project, open as things outside projects are");
        let mut closing = crate::consent::Consent::new(&[], true);
        closing.keep_persons(["sioul:contact/c-2".to_string()]);
        assert!(kept_by_consent(&Protect::default(), &clients, &index, &[], &closing).contains(&b.uri()), "its card kept, the client kept");
    }
}
