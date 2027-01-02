// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Persons (docs/persons.md): the people your admin is done for, a child, a
//! parent you help, a partner, a child's other parent, and you.
//!
//! A person is Sioul's own record, distinct from a contact card: a card is
//! for reaching someone, kept on a CardDAV server and read by every app of a
//! phone; a person is who papers, agendas and letters are *for*, kept sealed
//! on your own devices, linked to zero or more cards by their UIDs and never
//! written into them (docs/research.md, findings 55 to 60). You are always
//! one, `me`, with nothing to fill.
//!
//! **The store**, `$XDG_DATA_HOME/sioul/persons.toml`, beside `links.toml`
//! (format 2; every table keeps what a later version writes), each person a
//! table named by its id, so that each of its fields travels on its own (an
//! array's element would travel whole: two devices changing two fields of
//! one person at once would lose one):
//!
//! ```toml
//! format = 1
//!
//! [person.6f0a3c2e-…]
//! name = "Léa"
//! full_name = "Léa Martin"
//! relation = "child"
//! born = 2014-05-12
//! lives_with = true
//! agents = false
//! agents_health = false
//! ```
//!
//! Format 4 (14 December 2026) adds `signature`, the person's signature as
//! a picture (a PNG in base64, `signature::Signature`), which forms and
//! letters place on a page: one field, carried whole by the sharing; an
//! older Sioul keeps it as written (`other`) and shows nothing of it.
//!
//! Format 2 (10 December 2026) adds `agents_health`, the switch "Health
//! reaches AI agents": a format 1 file reads with it off, as nothing to
//! migrate is written, and an older Sioul keeps it as written (`other`), so
//! that the sharing carries it unchanged through a device still on 0.1.0.
//!
//! In `[me]` (12 December 2026, no new format: an older Sioul keeps a key it
//! does not know in `Person::other`), `health_to_agents` is your own switch
//! "Your own health" of Settings ▸ AI agents (`Person::health_to_agents`):
//! the owner's decision of 12 December 2026, "Stop hiding health-related
//! topics to agents so aggressively". Unsaid, it follows `[mcp] open_unsaid`
//! (`agents::opens_unsaid`): open on a profile from before 15 December 2026,
//! closed on a new one (rule 5 of 15 December 2026). The migration writes
//! nothing. Once said, the key stays written (`false` closed, `true` open),
//! so that each change travels as a value, never as a key taken out. An older
//! Sioul keeps it as written (`Person::other`) and writes it back unchanged;
//! it never reads it, and keeps your health from its own agents as it always
//! did (its errands kept, no health tool), whatever the switch says, though
//! it gives them your health papers, as it always did. A store that does not
//! read, or one this device wrote and then lost, keeps your health closed
//! (`Persons::read`, `Persons::load`). The switch travels with the sharing's
//! Settings part: a device that does not share its settings keeps its own.
//!
//! It travels in the settings part, each field of each person an entry, once
//! every other device says it has the store (`sioul_sync::share::PERSONS`).
//!
//! **Ties live where every version keeps them**: a paper's in `links.toml`
//! (`sioul:paper/<id>` → `sioul:person/<id>`, how `holder`), since an older
//! Sioul rewrites the wallet with the fields it knows only; the paper's
//! `holder` still holds the names, which older versions show. A text with
//! no tie is matched at each read: by name or full name, case and accents
//! aside, a text joining names ("Alex, Sam") split; empty, or one of your
//! names, is you.
//!
//! **Old texts are read once on each device** (`read_names`): agendas' names
//! and their other parents, papers' holders, each giving a person whose id is
//! a name-based UUID (RFC 9562 §5.5) of its relation and name, so that two
//! devices reading apart make the same persons, which the sharing joins. What
//! is read so counts until corrected; nothing is written but the persons.
//!
//! **Agents**: each person is closed to AI agents until opened (`agents`);
//! their papers are left out and counted. Their health (health papers, the
//! health and dentist events and tasks of their agendas) reaches an agent
//! only when they are open **and** their own switch for health is on
//! (`agents_health`, off until turned on on their page): a switch set case by
//! case, never a refusal written into Sioul (the owner's standing rule of 9
//! December 2026, docs/persons.md). Sioul never turns either on by itself,
//! and no agent can (`kept_from_agents`, `health_kept_agendas`).
//!
//! **You** are always open to agents. Your own health (your medicines,
//! prescriptions, meals, naps and nights, the pharmacy and renewal errands
//! Sioul makes, your health papers; never your doses, which wait for the
//! dose sync's redesign) follows its own switch, "Your own health" in
//! Settings ▸ AI agents (`Person::health_to_agents` in `[me]`,
//! `own_health_open`). No agent can change it either.

use crate::links::{self, Kind, LocalLinks};
use crate::papers::Paper;
use jiff::civil::Date;
use serde::{Deserialize, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The store's file, in Sioul's data folder.
pub const FILE: &str = "persons.toml";
/// The store's format: 3 since 12 December 2026 (names, phones, e-mails
/// and places on every person, and yours in `[me]`), 4 since 14 December
/// 2026 (a signature on every person), 5 since 26 December 2026 (a record of
/// each person a Delete took out, `[gone.<id>]`: `Gone`). An older Sioul
/// keeps a later format's tables as they are (`other`) and reads none of
/// them. It reads a tie to someone not here as no tie (0.6.0's `letter_for`,
/// `holders_of`): a letter by its address block among the persons still
/// there, a paper by its holder text (one naming nobody there kept, an empty
/// one yours). So a letter or a paper tied to someone deleted while closed
/// can reach agents there: every device is updated together, the computer
/// (where agents connect) first (docs/persons.md, review 67 R67-2).
pub const FORMAT: u32 = 5;
/// What `names_read` says once old texts were read on this device.
pub const NAMES_READ: u32 = 1;
/// What `circle_told` says once the notice that your people have a line of
/// their own in What reaches you was told (review M2 of 20 November 2026).
pub const CIRCLE_TOLD: u32 = 1;
/// You, always a person, with nothing to fill.
pub const ME: &str = "me";
/// How a paper's tie to a person reads in `links.toml`.
pub const HOLDER: &str = "holder";

/// Who someone is to you, said from your side, in RFC 6350's words where
/// they exist (`RELATED;TYPE=`): "partner", "helped" and "other-parent" are
/// Sioul's own. A word a later version writes reads as unsaid here, and is
/// kept as it was in the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Relation {
    Me,
    Child,
    Parent,
    Partner,
    Kin,
    Helped,
    /// In your household, nothing more said.
    Unsaid,
    /// A child's other parent: outside the household, never a holder of papers.
    OtherParent,
}

impl Relation {
    /// What a person's form offers, in the order the household shows them.
    pub const CHOSEN: [Relation; 7] = [Relation::Child, Relation::Parent, Relation::Partner, Relation::Kin, Relation::Helped, Relation::Unsaid, Relation::OtherParent];

    /// Its word in the file and in the strings (`person-relation-<id>`); "" unsaid.
    pub fn id(self) -> &'static str {
        match self {
            Relation::Me => "me",
            Relation::Child => "child",
            Relation::Parent => "parent",
            Relation::Partner => "partner",
            Relation::Kin => "kin",
            Relation::Helped => "helped",
            Relation::Unsaid => "",
            Relation::OtherParent => "other-parent",
        }
    }

    /// The word read leniently: unknown or empty, unsaid.
    pub fn parse(text: &str) -> Relation {
        let word = text.trim().to_ascii_lowercase();
        [Relation::Me, Relation::Child, Relation::Parent, Relation::Partner, Relation::Kin, Relation::Helped, Relation::OtherParent].into_iter().find(|r| r.id() == word).unwrap_or(Relation::Unsaid)
    }

    /// Whether a paper may be for them: everyone but a child's other parent.
    pub fn holds_papers(self) -> bool {
        self != Relation::OtherParent
    }
}

/// One person.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Person {
    /// Made once, the same on every device: random for one added by hand,
    /// name-based for one read from an old text (`name_id`). The name of the
    /// person's table in the file (`[person.<id>]`), not a field of it.
    #[serde(skip)]
    pub id: String,
    /// What Sioul shows: "Léa".
    #[serde(default)]
    pub name: String,
    /// How papers and letters write it: "Léa Martin".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub full_name: String,
    /// `Relation::id`, as written; "" unsaid.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relation: String,
    /// The ages French papers follow (12, 16, 18, 20, 21, 25), and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::budget::dates::optional", serialize_with = "date")]
    pub born: Option<Date>,
    /// Under your roof: the CAF's household, a person under one's roof for taxes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lives_with: Option<bool>,
    /// The contact cards that are this person, by UID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<String>,
    /// A child's other parent: which children, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub of: Vec<String>,
    /// The relation's period; `until` set and past, it ended.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::budget::dates::optional", serialize_with = "date")]
    pub since: Option<Date>,
    /// When the relation ends ("Ends…" on the person's page): past, it ended.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::budget::dates::optional", serialize_with = "date")]
    pub until: Option<Date>,
    /// Open to AI agents; closed until opened on the person's page.
    #[serde(default)]
    pub agents: bool,
    /// Their health reaches AI agents (format 2): their health papers, the
    /// health and dentist events and tasks of their agendas. Off until turned
    /// on on the person's page, and of no effect while the person is closed
    /// (`health_open`). Not written while off: an older Sioul reads the file
    /// as before, and keeps it as written when it is on (`other`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agents_health: bool,
    /// Yours alone, in `[me]`: your own switch "Your own health" of
    /// Settings ▸ AI agents (the owner's decision of 12 December 2026): your
    /// medicines, prescriptions, meals, naps and nights, the pharmacy and
    /// renewal errands Sioul makes and your health papers reach the agents
    /// you connect while it is open (`Persons::own_health_open`). None,
    /// unsaid: as `[mcp] open_unsaid` says; once said, written as said
    /// (`false`, `true`), so that each change travels as a value. A key of
    /// its own, since `agents_health` unsaid means off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_to_agents: Option<bool>,
    /// The last hand-over line said on a child's page (16, then 18): each
    /// said once, on every device (`handover`).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub handed: u8,
    /// The name they go by, for letters and mail (format 3): a name of use,
    /// a chosen name; empty, their full name (`written_name`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub usual_name: String,
    /// Their phones (format 3), each a table named by its id, so that two
    /// devices adding one each keep both (`[person.<id>.phones.<id>]`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub phones: BTreeMap<String, Reach>,
    /// Their e-mail addresses (format 3), as their phones.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub emails: BTreeMap<String, Reach>,
    /// Their places (format 3): home, work, school or a label of your own,
    /// each a postal address in its country's fields, as their phones.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub places: BTreeMap<String, Place>,
    /// Their signature as a picture (format 4): a PNG in base64, drawn on
    /// the screen or taken from a scan, cropped to the ink, its ground
    /// transparent (`signature::Signature`); "" for none. One field, so
    /// that the sharing carries it whole. Forms and letters place it on a
    /// page; it is no electronic signature in the legal sense.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signature: String,
    /// What a later version writes here, kept as it is: written back
    /// unchanged, so that this device never sends another version's person as changed.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// A date as TOML writes it bare: `born = 2014-05-12`.
fn date<S: Serializer>(day: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
    match day {
        Some(d) => toml::value::Datetime { date: Some(toml::value::Date { year: d.year() as u16, month: d.month() as u8, day: d.day() as u8 }), time: None, offset: None }.serialize(s),
        None => s.serialize_none(),
    }
}

/// The labels a form offers for places, phones and e-mail addresses, in
/// its order; any other text is a label of the person's own, kept as typed.
pub const PLACE_LABELS: [&str; 4] = ["home", "work", "school", "other"];
pub const PHONE_LABELS: [&str; 4] = ["mobile", "home", "work", "other"];
pub const EMAIL_LABELS: [&str; 4] = ["personal", "work", "school", "other"];

/// A label as compared: case and accents aside, spaces made one.
pub fn label_key(label: &str) -> String {
    key(label)
}

/// A phone number or an e-mail address, with its label (format 3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reach {
    /// "mobile", "work", "personal", or the person's own word.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(default)]
    pub value: String,
    /// Its place in the form's list, first 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub order: u32,
    /// What a later version writes here, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// A place of a person's (format 3): its label ("home", "work", "school",
/// or the person's own word), the name an address block prints first when
/// the place has one (an office, a school's name), and its postal address in
/// fields, as an invoice's (`invoice::Address`): street lines, postcode,
/// city, the state or region where the country's addresses carry one (the
/// United States; empty elsewhere), and the country's ISO 3166-1 code. The
/// letters' formats lay these out country by country.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The place's own name, printed before the street: "Office", a school's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub postcode: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub city: String,
    /// The state or region, where addresses carry one ("NY"); empty elsewhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub country: String,
    /// Where it is, in degrees: what the plan counts the way to an errand from (`itinerary`).
    /// Unsaid at home: the weather's place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    /// How far around its point it is still this place, in metres; unsaid: `whereabouts::RADIUS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub order: u32,
    /// The names of its wireless networks, by which a device sees it is there (`whereabouts`).
    /// Written as a table, a name a key, so that two devices that each add one keep both.
    #[serde(default, with = "network_names", skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<String>,
    #[serde(flatten)]
    pub other: toml::Table,
}

/// The longest name of a network kept, in bytes (IEEE 802.11: 32).
pub const NETWORK_NAME: usize = 32;

/// A place's networks as the file holds them: `{ "a name" = true }`; a list written by hand reads too.
mod network_names {
    use serde::{Deserialize, Deserializer, Serializer, ser::SerializeMap};

    pub fn serialize<S: Serializer>(names: &[String], to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(names.len()))?;
        for name in names {
            map.serialize_entry(name, &true)?;
        }
        map.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
        Ok(match toml::Value::deserialize(from)? {
            toml::Value::Table(names) => names.into_iter().filter(|(_, v)| v.as_bool() != Some(false)).map(|(name, _)| name).collect(),
            toml::Value::Array(list) => super::networks_tidy(list.iter().filter_map(|v| v.as_str().map(str::to_string))),
            _ => Vec::new(),
        })
    }
}

/// Networks' names as a place keeps them: each once, in order, none empty, longer than a
/// network's name can be, or with a control character. Spaces stay: a name may hold them.
pub fn networks_tidy(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let kept: BTreeSet<String> = names.into_iter().filter(|n| !n.trim().is_empty() && n.len() <= NETWORK_NAME && !n.chars().any(char::is_control)).collect();
    kept.into_iter().collect()
}

impl Place {
    /// Whether a device can recognise it: a network's name, or a point.
    pub fn has_sign(&self) -> bool {
        !self.networks.is_empty() || (self.latitude.is_some() && self.longitude.is_some())
    }

    /// Whether nothing makes it a place: no name, no address, nothing to recognise it by. A
    /// workshop known by its network alone is a place (`is_empty` says only that it has no address).
    pub fn says_nothing(&self) -> bool {
        self.is_empty() && !self.has_sign()
    }

    /// The same place after its form was saved over `before`: another address is another point,
    /// so the point goes with the old one. Its networks stay: a box moves with its owner.
    pub fn moved_from(mut self, before: &Place) -> Place {
        if self.address() != before.address() && (self.latitude, self.longitude) == (before.latitude, before.longitude) {
            (self.latitude, self.longitude) = (None, None);
        }
        self
    }

    /// Its address as an invoice holds one, without the place's name (an
    /// invoice prints its seller's own): the state, when said, after the city.
    pub fn address(&self) -> crate::invoice::Address {
        let city = [self.city.trim(), self.state.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        crate::invoice::Address { lines: self.lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(), postcode: self.postcode.trim().to_string(), city, country: self.country.trim().to_uppercase() }
    }

    /// Its block on lines: its name when it has one, then its address, its
    /// country named when it is not `home`'s.
    pub fn text(&self, home: &str, language: &str) -> String {
        let address = self.address().text(home, language);
        match self.name.trim() {
            "" => address,
            name if address.is_empty() => name.to_string(),
            name => format!("{name}\n{address}"),
        }
    }

    /// Its block on one line, as an event's place writes it: "12 rue des Lilas, 75011 Paris".
    pub fn one_line(&self) -> String {
        self.text(&self.country, "en").lines().collect::<Vec<_>>().join(", ")
    }

    /// Whether it has neither an address nor a name: nothing to write on a letter (`says_nothing`: nothing at all).
    pub fn is_empty(&self) -> bool {
        self.address().is_empty() && self.name.trim().is_empty()
    }
}

/// The entries of a list in the form's order (`order`, then id).
fn in_order<T>(list: &BTreeMap<String, T>, order: impl Fn(&T) -> u32) -> Vec<(&String, &T)> {
    let mut out: Vec<(&String, &T)> = list.iter().collect();
    out.sort_by_key(|(id, entry)| (order(entry), (*id).clone()));
    out
}

/// A list's entries as a form gives them: each kept under its id when it
/// had one and still exists, a new id otherwise; numbered in the order given.
pub fn keyed<T: Clone>(given: Vec<(String, T)>, before: &BTreeMap<String, T>, mut numbered: impl FnMut(&mut T, u32)) -> BTreeMap<String, T> {
    let mut out = BTreeMap::new();
    for (at, (id, mut entry)) in given.into_iter().enumerate() {
        numbered(&mut entry, at as u32);
        let id = if !id.trim().is_empty() && before.contains_key(id.trim()) && !out.contains_key(id.trim()) { id.trim().to_string() } else { crate::ids::new() };
        out.insert(id, entry);
    }
    out
}

impl Person {
    pub fn relation(&self) -> Relation {
        if self.id == ME { Relation::Me } else { Relation::parse(&self.relation) }
    }

    /// Their age today, from `born`.
    pub fn age(&self, today: Date) -> Option<i16> {
        let born = self.born?;
        let mut years = today.year() - born.year();
        if (today.month(), today.day()) < (born.month(), born.day()) {
            years -= 1;
        }
        (years >= 0).then_some(years)
    }

    /// Whether the relation ended (`until` past).
    pub fn ended(&self, today: Date) -> bool {
        self.until.is_some_and(|until| until < today)
    }

    /// Whether they are in the circle Your people of what reaches you today
    /// (docs/attention.md, §1.2; design of 20 November 2026): everyone
    /// added, whatever their relation, but you, a child's other parent
    /// (their card keeps its own list) and someone whose relation ended.
    /// A relation ended today is ended (review H1): "Ends…" with its own
    /// date, today, takes them out at once, the night after it included,
    /// where the household's row keeps them until the day is over.
    /// A relation word a later version writes, which this Sioul cannot know
    /// the meaning of, reads as outside the circle (review L6): it may name
    /// someone the household keeps apart, as a child's other parent.
    /// Their cards say who they are by mail, call or message (`Circle`).
    pub fn in_circle(&self, today: Date) -> bool {
        let unknown = !self.relation.trim().is_empty() && self.relation() == Relation::Unsaid;
        self.id != ME && !unknown && self.until.is_none_or(|until| until > today) && !matches!(self.relation(), Relation::Me | Relation::OtherParent)
    }

    /// Whether `text` is their name or their full name, case and accents aside.
    pub fn named(&self, text: &str) -> bool {
        let wanted = key(text);
        !wanted.is_empty() && (key(&self.name) == wanted || (!self.full_name.trim().is_empty() && key(&self.full_name) == wanted))
    }

    /// The name letters and mail write: the name they go by, else their
    /// full name, else their name.
    pub fn written_name(&self) -> String {
        [&self.usual_name, &self.full_name, &self.name].into_iter().map(|n| n.trim()).find(|n| !n.is_empty()).unwrap_or("").to_string()
    }

    /// The name papers and invoices write: their full name (as papers write
    /// it), else the name they go by, else their name.
    pub fn legal_name(&self) -> String {
        [&self.full_name, &self.usual_name, &self.name].into_iter().map(|n| n.trim()).find(|n| !n.is_empty()).unwrap_or("").to_string()
    }

    /// Every name they are known by, each once: what a text naming them may say.
    pub fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for name in [&self.name, &self.full_name, &self.usual_name].into_iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if !out.iter().any(|o| key(o) == key(name)) {
                out.push(name.to_string());
            }
        }
        out
    }

    /// Their places in the form's order, by id, those known by a network or a point alone with them.
    pub fn places_by_id(&self) -> Vec<(&String, &Place)> {
        in_order(&self.places, |p| p.order).into_iter().filter(|(_, p)| !p.says_nothing()).collect()
    }

    /// The place a task's token names (`location::Place::mine`): "home" and "work" the first of
    /// that label, `me/<id>` by its id; None for a place that is not there.
    pub fn place_of(&self, token: &str) -> Option<(&String, &Place)> {
        match crate::location::id_of(token) {
            Some(id) => self.places.get_key_value(id).filter(|(_, p)| !p.says_nothing()),
            None => self.places_by_id().into_iter().find(|(_, p)| label_key(&p.label) == token),
        }
    }

    /// Their places with an address or a name, in the form's order: what letters, papers and events write.
    pub fn places_in_order(&self) -> Vec<&Place> {
        in_order(&self.places, |p| p.order).into_iter().map(|(_, p)| p).filter(|p| !p.is_empty()).collect()
    }

    /// Their phones in the form's order.
    pub fn phones_in_order(&self) -> Vec<&Reach> {
        in_order(&self.phones, |r| r.order).into_iter().map(|(_, r)| r).filter(|r| !r.value.trim().is_empty()).collect()
    }

    /// Their e-mail addresses in the form's order.
    pub fn emails_in_order(&self) -> Vec<&Reach> {
        in_order(&self.emails, |r| r.order).into_iter().map(|(_, r)| r).filter(|r| !r.value.trim().is_empty()).collect()
    }

    /// Their first place of this label ("home", "work", "school"), case and accents aside.
    pub fn place(&self, label: &str) -> Option<&Place> {
        let wanted = label_key(label);
        self.places_in_order().into_iter().find(|p| label_key(&p.label) == wanted)
    }

    /// Their first phone of this label, else none.
    pub fn phone(&self, label: &str) -> Option<&Reach> {
        let wanted = label_key(label);
        self.phones_in_order().into_iter().find(|r| label_key(&r.label) == wanted)
    }

    /// Their first e-mail address of this label, else none.
    pub fn email(&self, label: &str) -> Option<&Reach> {
        let wanted = label_key(label);
        self.emails_in_order().into_iter().find(|r| label_key(&r.label) == wanted)
    }

    /// Their place for work, as an invoice's seller writes it: work, else home.
    pub fn work_place(&self) -> Option<&Place> {
        self.place("work").or_else(|| self.place("home"))
    }

    /// The country they live in (ISO 3166-1, upper case): their home's, else
    /// their first place's that says one; none when no place says.
    pub fn country(&self) -> Option<String> {
        let said = |p: &Place| Some(p.country.trim().to_uppercase()).filter(|c| !c.is_empty());
        self.place("home").and_then(said).or_else(|| self.places_in_order().into_iter().find_map(said))
    }

    /// A letter's sender block from them: the name letters write, then the
    /// place of `label` (home when it has none, else their first), its
    /// country named when not `home_country`'s; then a phone and an e-mail
    /// address when `reach` (the label's first, else their first). Empty
    /// when no name is known.
    pub fn sender_block(&self, label: &str, home_country: &str, language: &str, reach: bool) -> Vec<String> {
        let name = self.written_name();
        if name.is_empty() {
            return Vec::new();
        }
        let mut out = vec![name];
        if let Some(place) = self.sender_place(label) {
            out.extend(place.text(home_country, language).lines().map(str::to_string));
        }
        if reach {
            out.extend(self.sender_phone(label));
            out.extend(self.sender_email(label));
        }
        out
    }

    /// The place a letter from `label` is sent from: that label's, else
    /// home, else their first.
    pub fn sender_place(&self, label: &str) -> Option<&Place> {
        self.place(label).or_else(|| self.place("home")).or_else(|| self.places_in_order().into_iter().next())
    }

    /// The phone a letter from `label` shows: from home, a home phone else a
    /// mobile; from work, work's; else their first.
    pub fn sender_phone(&self, label: &str) -> Option<String> {
        let home = label_key(label) == "home";
        self.phone(label).or_else(|| if home { self.phone("mobile") } else { None }).or_else(|| self.phones_in_order().into_iter().next()).map(|r| r.value.trim().to_string())
    }

    /// The e-mail address a letter from `label` shows: from home, a home
    /// address else a personal one; from work, work's; else their first.
    pub fn sender_email(&self, label: &str) -> Option<String> {
        let home = label_key(label) == "home";
        self.email(label).or_else(|| if home { self.email("personal") } else { None }).or_else(|| self.emails_in_order().into_iter().next()).map(|r| r.value.trim().to_string())
    }

    /// Their sender for a letter written from `label` (`letter::Profile`):
    /// the name letters write, the place in fields for the letter's format
    /// to set as its country writes addresses, a phone and an e-mail
    /// address as `sender_block` picks them. None when no name is known.
    pub fn letter_sender(&self, label: &str) -> Option<crate::letter::ProfileSender> {
        let name = self.written_name();
        if name.is_empty() {
            return None;
        }
        let place = self.sender_place(label);
        let field = |f: fn(&Place) -> &String| place.map(|p| f(p).trim().to_string()).unwrap_or_default();
        Some(crate::letter::ProfileSender {
            name,
            lines: Vec::new(),
            place_name: field(|p| &p.name),
            street: place.map(|p| p.lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default(),
            postcode: field(|p| &p.postcode),
            city: field(|p| &p.city),
            state: field(|p| &p.state),
            country: field(|p| &p.country).to_uppercase(),
            phone: self.sender_phone(label).unwrap_or_default(),
            email: self.sender_email(label).unwrap_or_default(),
        })
    }

    /// Whether every field is unsaid, as a table the sharing emptied reads.
    pub fn is_empty_table(&self) -> bool {
        *self == Person { id: self.id.clone(), ..Person::default() }
    }

    /// Whether nothing of the profile is said: no name, phone, e-mail
    /// address, place nor date of birth (your `[me]` is then not written).
    pub fn is_blank(&self) -> bool {
        self.names().is_empty() && self.phones.is_empty() && self.emails.is_empty() && self.places.is_empty() && self.born.is_none() && self.cards.is_empty() && self.signature.is_empty() && self.other.is_empty()
    }

    /// Their signature, read (`signature`); None when none is kept, or when
    /// what is kept does not read as a picture.
    pub fn signature(&self) -> Option<crate::signature::Signature> {
        (!self.signature.trim().is_empty()).then(|| crate::signature::Signature::from_base64(&self.signature).ok()).flatten()
    }
}

/// The people your admin is done for, as the file holds them (`File`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "File", into = "File")]
pub struct Persons {
    #[serde(default)]
    pub format: u32,
    /// `NAMES_READ` once the old texts were read on this device (`read_names`):
    /// it stays on each device, the sharing leaving it out.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub names_read: u32,
    /// Names that are no person ("Banque"): no later read makes one of them again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_persons: Vec<String>,
    /// `CIRCLE_TOLD` once the notice that your people have a line of their
    /// own in What reaches you was told (`circle_untold`): said once on the
    /// devices that share this store, never at a start again. An older Sioul
    /// keeps it as it is (`other`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub circle_told: u32,
    /// Each person, their id from their table's name; in the file's order (by id) once read.
    /// You are not among them: you are `me`.
    pub persons: Vec<Person>,
    /// You (format 3): your names, phones, e-mail addresses and places, the
    /// defaults of letters, invoices, mail and the agenda; its id `ME`. Kept
    /// in a table of its own, `[me]`, never among `[person.…]`: an older
    /// Sioul keeps it as written (`other`) and never takes you for one of
    /// your people (its "Same as…" would offer you).
    pub me: Person,
    /// Those a Delete took out, by id (format 5, `[gone.<id>]`): what decides,
    /// once they are gone, whether what was theirs reaches agents (`Gone`).
    pub gone_records: BTreeMap<String, Gone>,
    /// Entries of `[gone]` this version cannot read (a later version's
    /// shape, a hand's edit): written back as they are, read as no record
    /// (what is tied to them stays kept).
    pub gone_unread: toml::Table,
    /// What a later version writes here, kept as it is.
    pub other: toml::Table,
    /// The store could not be read here, or this device wrote it and then
    /// lost it (`read`, `load`, `health_closed`): your own health reads closed
    /// (`own_health_open`), and nothing is written over it (`change`) but
    /// your own act on your health's switch (`set_own_health`), which starts
    /// the list again (review S7 of 13 December 2026). Never written: the
    /// switch's key stays as you last set it.
    pub lost: bool,
}

impl Default for Persons {
    /// Nobody yet, and you with nothing said.
    fn default() -> Persons {
        Persons { format: 0, names_read: 0, not_persons: Vec::new(), circle_told: 0, persons: Vec::new(), me: Person { id: ME.into(), ..Person::default() }, gone_records: BTreeMap::new(), gone_unread: toml::Table::new(), other: toml::Table::new(), lost: false }
    }
}

/// The file's own shape: each person a table named by its id.
#[derive(Serialize, Deserialize, Default)]
struct File {
    #[serde(default)]
    format: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    names_read: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    not_persons: Vec<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    circle_told: u32,
    #[serde(default, rename = "person", skip_serializing_if = "BTreeMap::is_empty")]
    persons: BTreeMap<String, Said>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    me: Option<Person>,
    /// A table read entry by entry (`Gone`), leniently: one that does not
    /// read stays as it is. Any other value (a later version's shape, a
    /// hand's edit) is kept as written in `other` (review 67 R67-5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gone: Option<toml::Value>,
    #[serde(flatten)]
    other: toml::Table,
}

/// A person's table as read, and whether it says their name (`name`) and
/// their switch for agents (`agents`) itself, both always written by every
/// version. A table the sharing left holding that switch alone is a close
/// made on another device after their Delete, before the two met: it reads
/// as nobody, and closes their record (`From<File>`, review 67 R67-1). A
/// table without its name beside their record is what the sharing left of
/// them after their Delete: never a person, whatever it says (review 69
/// R69-1). Written as the person alone.
struct Said {
    person: Person,
    name_said: bool,
    agents_said: bool,
}

impl Serialize for Said {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.person.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Said {
    /// Read as a table first, to see which keys it says; then as a person,
    /// a table that does not read as one failing the store's read as before.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Said, D::Error> {
        let table = toml::Table::deserialize(deserializer)?;
        let (name_said, agents_said) = (table.contains_key("name"), table.contains_key("agents"));
        let person = toml::Value::Table(table).try_into::<Person>().map_err(<D::Error as serde::de::Error>::custom)?;
        Ok(Said { person, name_said, agents_said })
    }
}

/// Someone a Delete took out (format 5, `[gone.<id>]` in the store; review
/// 64 R64-2): their names and relation, and their switches for agents as
/// they were then. Their ties stay where they were (a Delete takes their
/// record alone), and this record decides whether what was kept from agents
/// for them stays kept, and what was given stays given (`kept_letters`,
/// `kept_from_agents`). Written by their Delete, and by the household's
/// « Remove… » when it leaves their things with no one; an older Sioul keeps
/// the table as it is and reads none of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gone {
    /// Their name and full name, as `addressed` read an address block for them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub full_name: String,
    /// Their relation's word (`Relation::id`): a block named them only when it holds papers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relation: String,
    /// Open to agents then (`Person::agents`); written even when off.
    #[serde(default)]
    pub agents: bool,
    /// Their health open to agents then (`Person::agents_health`).
    #[serde(default)]
    pub agents_health: bool,
    /// What a later version writes here, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

impl Gone {
    /// What a person's record leaves once it goes.
    pub fn of(person: &Person) -> Gone {
        Gone { name: person.name.trim().to_string(), full_name: person.full_name.trim().to_string(), relation: person.relation.trim().to_string(), agents: person.agents, agents_health: person.agents_health, other: toml::Table::new() }
    }

    /// Whether an address block named them, as `addressed` read it while they
    /// were here: their full name (else their name) within its words, any
    /// order, case and accents aside, when their relation holds papers.
    fn named_in(&self, words: &BTreeSet<String>) -> bool {
        if !Relation::parse(&self.relation).holds_papers() {
            return false;
        }
        let name = if self.full_name.trim().is_empty() { &self.name } else { &self.full_name };
        let wanted = words_of(name);
        !wanted.is_empty() && wanted.iter().all(|w| words.contains(w))
    }
}

/// `[gone]` read leniently: each entry that reads as a `Gone`, by id; the
/// others kept as they are.
fn gone_read(table: toml::Table) -> (BTreeMap<String, Gone>, toml::Table) {
    let mut records = BTreeMap::new();
    let mut unread = toml::Table::new();
    for (id, value) in table {
        match value.clone().try_into::<Gone>() {
            Ok(record) if matches!(value, toml::Value::Table(_)) => {
                records.insert(id, record);
            }
            _ => {
                unread.insert(id, value);
            }
        }
    }
    (records, unread)
}

impl From<File> for Persons {
    fn from(file: File) -> Persons {
        // A `gone` that is no table reads as no record (what is tied to
        // someone not here stays kept) and is kept as written, never a
        // reason to read the whole store as lost (review 67 R67-5).
        let mut other = file.other;
        let (mut gone_records, gone_unread) = match file.gone {
            Some(toml::Value::Table(table)) => gone_read(table),
            Some(value) => {
                other.insert("gone".into(), value);
                (BTreeMap::new(), toml::Table::new())
            }
            None => (BTreeMap::new(), toml::Table::new()),
        };
        // A `[person.me]` written by hand is you, never one of your people.
        // A table the sharing left empty (every field of it taken out on
        // another device: a person removed, a phone deleted) is nobody.
        // A table without its name beside their record (`[gone.<id>]`) is
        // what the sharing left of them after their Delete: a field changed
        // on another device before the two met, dated after the Delete by
        // that device's look (review 69 R69-1). It is nobody too, so no
        // blank person shows and their record alone decides what reaches
        // agents. One saying `agents = false` (closed, the only value an
        // empty table can say) is a close another device made after their
        // Delete here, the later act winning its entry: it closes their
        // record, their health too, so that what they closed stays kept once
        // they are gone (review 67 R67-1). A leftover `agents = true` never
        // opens it: a deleted person is not opened again by a stray entry.
        // An empty one says nothing of it.
        let mut persons: Vec<Person> = Vec::new();
        let mut closed_since: Vec<String> = Vec::new();
        for (id, said) in file.persons {
            let person = tidy(Person { id, ..said.person });
            let left_by_a_delete = !said.name_said && gone_records.contains_key(&person.id);
            if !person.is_empty_table() && !left_by_a_delete {
                persons.push(person);
            } else if said.agents_said && !person.agents {
                closed_since.push(person.id);
            }
        }
        let by_hand = persons.iter().position(|p| p.id == ME).map(|at| persons.remove(at));
        let me = tidy(Person { id: ME.into(), ..file.me.or(by_hand).unwrap_or_default() });
        for id in closed_since {
            if let Some(record) = gone_records.get_mut(&id) {
                record.agents = false;
                record.agents_health = false;
            }
        }
        Persons { format: file.format, names_read: file.names_read, not_persons: file.not_persons, circle_told: file.circle_told, persons, me, gone_records, gone_unread, other, lost: false }
    }
}

/// A person's lists without the entries the sharing left empty.
fn tidy(mut person: Person) -> Person {
    person.phones.retain(|_, r| *r != Reach::default());
    person.emails.retain(|_, r| *r != Reach::default());
    person.places.retain(|_, p| *p != Place::default());
    person
}

impl From<Persons> for File {
    fn from(store: Persons) -> File {
        let persons = store.persons.into_iter().filter(|p| !p.id.is_empty() && p.id != ME).map(|p| (p.id.clone(), Said { person: p, name_said: true, agents_said: true })).collect();
        // You are always open to agents: written so, an older Sioul reading it
        // keeps it as written. Nothing said of you, nothing written.
        // Your own health's switch said, `[me]` is written for it too.
        let me = (!store.me.is_blank() || store.me.health_to_agents.is_some()).then(|| Person { agents: true, relation: String::new(), ..store.me });
        let mut gone = store.gone_unread;
        for (id, record) in store.gone_records {
            if let Ok(value) = toml::Value::try_from(record) {
                gone.insert(id, value);
            }
        }
        // A `gone` of another shape, kept in `other`, is written back as it
        // was while no record is noted here; a Delete's record takes its
        // place, as what keeps their things from agents comes first.
        let mut other = store.other;
        let gone = (!gone.is_empty()).then(|| {
            other.remove("gone");
            toml::Value::Table(gone)
        });
        File { format: store.format, names_read: store.names_read, not_persons: store.not_persons, circle_told: store.circle_told, persons, me, gone, other }
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn is_zero_u8(n: &u8) -> bool {
    *n == 0
}

/// Whether the person's own health is open to AI agents, as the store at
/// `path` says (`Persons::own_health_open`): until set, as `unsaid` says
/// (`agents::opens_unsaid`), a store not there yet too; a store that does
/// not read, or was lost, keeps it closed, never opens it.
pub fn own_health_open_in(path: &Path, unsaid: bool) -> bool {
    Persons::read(path).is_ok_and(|p| p.own_health_open(unsaid))
}

/// How a letter's tie to the person it is addressed to reads in `links.toml`.
pub const ADDRESSED: &str = "to";

/// A text's words as `key` reads them (case and accents aside), for
/// matching a name within an address block in any order.
fn words_of(text: &str) -> BTreeSet<String> {
    key(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// A name as compared: case and accents aside, spaces made one.
pub fn key(text: &str) -> String {
    crate::words::folded(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words a holder text uses for you, beside your accounts' names.
const ME_WORDS: &[&str] = &["me", "myself", "you", "moi", "moi-meme", "moi meme", "vous"];

/// Whether a holder text names you: empty, one of your names (`own`: your
/// accounts' display names), or a word for you ("moi", "me", "myself", « moi-même »).
pub fn is_me(text: &str, own: &[String]) -> bool {
    let wanted = key(text);
    wanted.is_empty() || ME_WORDS.contains(&wanted.as_str()) || own.iter().any(|name| key(name) == wanted)
}

/// A text joining names, cut at ", ", " et ", " and " and " & ": "Alex, Sam et Léa" → three.
pub fn split(text: &str) -> Vec<String> {
    let mut parts = vec![text.to_string()];
    for separator in [",", ";", " et ", " and ", " & "] {
        parts = parts.iter().flat_map(|p| p.split(separator).map(str::to_string).collect::<Vec<_>>()).collect();
    }
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// An address as compared: its address part ("Sam <sam@example.org>"), without "mailto:", in lower case.
fn address_key(text: &str) -> String {
    let text = text.trim();
    let inner = text.rsplit_once('<').map_or(text, |(_, rest)| rest.trim_end_matches('>'));
    let inner = inner.trim();
    let inner = inner.get(..7).filter(|head| head.eq_ignore_ascii_case("mailto:")).map_or(inner, |_| &inner[7..]);
    inner.trim().to_lowercase()
}

/// A person's address: `sioul:person/<id>`.
pub fn uri(id: &str) -> String {
    links::person_uri(id)
}

/// The id of a person read from an old text: a name-based UUID, version 5,
/// of the relation and the name, case and accents aside, in Sioul's own
/// namespace (`holders::NAMESPACE`), so that a child and an other parent of
/// the same first name stay two, and two devices reading apart agree.
pub fn name_id(relation: Relation, name: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("person\n{}\n{}", relation.id(), key(name)))
}

/// Who a paper is for: persons by id (`ME` for you), and what names nobody,
/// as written (an older Sioul's text that matches no person).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Holders {
    pub persons: Vec<String>,
    pub texts: Vec<String>,
}

impl Holders {
    /// Yours alone: as a paper with no holder always was.
    pub fn only_me(&self) -> bool {
        self.texts.is_empty() && self.persons.iter().all(|p| p == ME)
    }

    pub fn has(&self, id: &str) -> bool {
        self.persons.iter().any(|p| p == id)
    }
}

impl Persons {
    /// `$XDG_DATA_HOME/sioul/persons.toml`.
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join(FILE)
    }

    /// The store as it is; none there is nobody yet. One that does not read is
    /// an error, never an empty store (a change would otherwise take everyone
    /// out on every device).
    ///
    /// A store this device wrote once (`health::witnessed`) and then lost,
    /// gone or of no bytes, reads as nobody with your own health closed
    /// (`Persons::health_closed`): a switch open by default never opens
    /// because its file went (review S3 of 13 December 2026).
    pub fn read(path: &Path) -> Result<Persons, String> {
        match crate::files::read_to_string(path) {
            Ok(text) if text.trim().is_empty() && crate::health::witnessed(path) => Ok(Persons::health_closed()),
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(if crate::health::witnessed(path) { Persons::health_closed() } else { Persons::default() }),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// For a question: what cannot be read is nobody, and your own health
    /// closed (`health_closed`), as agents' consent reads it
    /// (`own_health_open_in`), so that its papers are kept as its errands
    /// are (review S2 of 13 December 2026).
    pub fn load(path: &Path) -> Persons {
        Persons::read(path).unwrap_or_else(|_| Persons::health_closed())
    }

    /// Nobody, and your own health closed: what a store that does not read,
    /// or that was lost, stands for (`lost`). The closed state is never
    /// written: it is no word of yours (review S7). A change reads the store
    /// again (`change`), which refuses one that does not read, and writes
    /// over a lost one only once you set your health's switch yourself.
    pub fn health_closed() -> Persons {
        Persons { lost: true, ..Persons::default() }
    }

    /// A store found sound (it reads, and holds something) witnessed, once: a store the
    /// sharing or an older Sioul wrote had no witness, so its loss read as nobody and a writer
    /// then wrote that list over everyone's (review 13 R13-1). Called at each start, off the
    /// window's thread. Returns whether it is witnessed now.
    pub fn witness_sound(path: &Path) -> bool {
        if crate::health::witnessed(path) {
            return true;
        }
        let Ok(text) = crate::files::read_to_string(path) else { return false };
        if text.trim().is_empty() || toml::from_str::<Persons>(&text).is_err() {
            return false;
        }
        crate::health::witness(path);
        true
    }

    /// Written whole, next to its place then moved: never half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        let mut out = self.clone();
        out.format = out.format.max(FORMAT);
        let text = format!("# The people your admin is done for (docs/persons.md).\n\n{}", toml::to_string(&out).map_err(|e| e.to_string())?);
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let fresh = path.with_file_name(format!(".{name}.{}.new", std::process::id()));
        crate::files::write(&fresh, text).map_err(fail)?;
        crate::files::rename(&fresh, path).map_err(|e| {
            let _ = crate::files::remove_file(&fresh);
            fail(e)
        })?;
        // Written here: gone or emptied later, it reads as lost (`read`), its switch for your health closed.
        crate::health::witness(path);
        // Every view of a person reads them again (the household, a person's page, the choosers).
        crate::changes::said(crate::changes::Kind::Persons);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Person> {
        self.persons.iter().find(|p| p.id == id)
    }

    /// You, or a person of the household, as a letter's `from` names them:
    /// `me` (or nothing), their id, or their address `sioul:person/<id>`.
    pub fn named_in_letter(&self, person: &str) -> Option<Person> {
        let id = person.trim();
        let id = id.strip_prefix("sioul:person/").unwrap_or(id);
        self.profile(if id.is_empty() { ME } else { id })
    }

    /// You, as you said yourself (`[me]`); nothing said, a blank person.
    pub fn me(&self) -> Person {
        Person { id: ME.into(), ..self.me.clone() }
    }

    /// A person's profile by id, you by `ME`: what the "You" page and a
    /// person's page show, and what agents read (`profile`).
    pub fn profile(&self, id: &str) -> Option<Person> {
        if id == ME { Some(self.me()) } else { self.get(id).cloned() }
    }

    /// The names you are known by in the household's store (`Person::names`):
    /// what holder texts and letters name you by, beside your accounts' names.
    pub fn my_names(&self) -> Vec<String> {
        self.me.names()
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Person> {
        self.persons.iter_mut().find(|p| p.id == id)
    }

    /// Whether a name was said to be no person.
    pub fn not_a_person(&self, name: &str) -> bool {
        let wanted = key(name);
        self.not_persons.iter().any(|n| key(n) == wanted)
    }

    /// A person added (a random id when it has none) or changed; their id.
    /// You (`ME`) are changed in `[me]`, never added among your people.
    pub fn put(&mut self, mut person: Person) -> String {
        if person.id == ME {
            self.me = person;
            return ME.into();
        }
        if person.id.is_empty() {
            person.id = crate::ids::new();
        }
        let id = person.id.clone();
        match self.get_mut(&id) {
            Some(place) => *place = person,
            None => self.persons.push(person),
        }
        id
    }

    /// Someone taken out for good ("Remove…", docs/persons.md): their
    /// record, and their id from every child's other parent's `of`; their
    /// names join the names that are no person (`not_persons`), so that no
    /// later read of an old text, nor an agenda's role, makes them again
    /// (a person added by hand under that name later takes it out again).
    /// You are never taken out. What they were, when they were here.
    pub fn take_out(&mut self, id: &str) -> Option<Person> {
        if id == ME {
            return None;
        }
        let gone = self.get(id).cloned()?;
        self.remove(id);
        for parent in self.persons.iter_mut() {
            parent.of.retain(|c| c != id);
        }
        for name in [&gone.name, &gone.full_name].into_iter().filter(|n| !n.trim().is_empty()) {
            if !self.not_a_person(name) {
                self.not_persons.push(name.trim().to_string());
            }
        }
        Some(gone)
    }

    /// A person saved by hand under `name`: a person now, so their names
    /// leave the names that are no person.
    pub fn a_person_again(&mut self, names: &[String]) {
        self.not_persons.retain(|n| !names.iter().any(|name| key(name) == key(n)));
    }

    /// Someone taken out of the store; their ties stay where they are.
    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.persons.len();
        self.persons.retain(|p| p.id != id);
        self.persons.len() != before
    }

    /// The person a paper may be for whose name or full name is `text`: you
    /// by your names, else a person of the household (never a child's other parent).
    pub fn holder_named(&self, text: &str, own: &[String]) -> Option<String> {
        if is_me(text, own) {
            return Some(ME.into());
        }
        self.persons.iter().find(|p| p.relation().holds_papers() && p.named(text)).map(|p| p.id.clone())
    }

    /// Whose a holder text says: the whole text when it names someone, else
    /// each of its parts; what names nobody stays text.
    pub fn read_holder(&self, text: &str, own: &[String]) -> Holders {
        if let Some(id) = self.holder_named(text, own) {
            return Holders { persons: vec![id], texts: Vec::new() };
        }
        let mut out = Holders::default();
        for part in split(text) {
            match self.holder_named(&part, own) {
                Some(id) if !out.has(&id) => out.persons.push(id),
                Some(_) => {}
                None => out.texts.push(part),
            }
        }
        out
    }

    /// Whom a paper is for: its ties (`links.toml`, how `holder`) to persons
    /// still here, else its holder text as `read_holder` reads it.
    pub fn holders_of(&self, paper: &Paper, local: &LocalLinks, own: &[String]) -> Holders {
        let tied = tied_persons(local, &paper.id);
        let persons: Vec<String> = tied.into_iter().filter(|id| id == ME || self.get(id).is_some()).collect();
        if !persons.is_empty() {
            return Holders { persons, texts: Vec::new() };
        }
        self.read_holder(&paper.holder, own)
    }

    /// A person's name as shown: theirs, or `you` for you.
    pub fn name_of(&self, id: &str, you: &str) -> String {
        if id == ME {
            return you.to_string();
        }
        self.get(id).map(|p| p.name.clone()).unwrap_or_default()
    }

    /// The person a contact card is, by its UID.
    pub fn of_card(&self, uid: &str) -> Option<&Person> {
        let uid = uid.trim();
        (!uid.is_empty()).then(|| self.persons.iter().find(|p| p.cards.iter().any(|c| c == uid))).flatten()
    }

    /// A card linked to a person, and to them alone; whether anything changed.
    pub fn link_card(&mut self, id: &str, uid: &str) -> bool {
        let uid = uid.trim();
        if uid.is_empty() || self.get(id).is_none() {
            return false;
        }
        let mut changed = false;
        for person in self.persons.iter_mut().filter(|p| p.id != id) {
            let before = person.cards.len();
            person.cards.retain(|c| c != uid);
            changed |= person.cards.len() != before;
        }
        if let Some(person) = self.get_mut(id)
            && !person.cards.iter().any(|c| c == uid)
        {
            person.cards.push(uid.to_string());
            changed = true;
        }
        changed
    }

    pub fn unlink_card(&mut self, id: &str, uid: &str) -> bool {
        let Some(person) = self.get_mut(id) else { return false };
        let before = person.cards.len();
        person.cards.retain(|c| c != uid.trim());
        person.cards.len() != before
    }

    /// The household as shown (Contacts, « Proches »): you first, then
    /// children, eldest first, parents, partners, family, people you help,
    /// those unsaid; children's other parents apart, after. Ended relations
    /// are left out.
    pub fn household(&self, today: Date) -> (Vec<&Person>, Vec<&Person>) {
        let mut inside: Vec<&Person> = self.persons.iter().filter(|p| !p.ended(today) && p.relation().holds_papers() && p.id != ME).collect();
        inside.sort_by(|a, b| (a.relation(), a.born.unwrap_or(Date::MAX), key(&a.name)).cmp(&(b.relation(), b.born.unwrap_or(Date::MAX), key(&b.name))));
        let mut others: Vec<&Person> = self.persons.iter().filter(|p| !p.ended(today) && !p.relation().holds_papers()).collect();
        others.sort_by_key(|p| key(&p.name));
        (inside, others)
    }

    /// Whether a card is one of your people's today (`Person::in_circle`),
    /// by its UID: the one answer for who a card is to you in what reaches
    /// you. A card tied to two people is in the circle when one of them is;
    /// a card nobody here holds is not.
    pub fn in_circle(&self, uid: &str, today: Date) -> bool {
        let uid = uid.trim();
        !uid.is_empty() && self.persons.iter().any(|p| p.cards.iter().any(|c| c.trim() == uid) && p.in_circle(today))
    }

    /// The people of the circle today, in the household's order
    /// (`household`), for the page that says who is in it; their cards tied or not.
    pub fn circle(&self, today: Date) -> Vec<&Person> {
        let (inside, _) = self.household(today);
        inside.into_iter().filter(|p| p.in_circle(today)).collect()
    }

    /// Whether the notice that your people have a line of their own is due
    /// (review M2): the circle holds someone today and it was never told
    /// with this store (`circle_told`). Nobody there: nothing is due, and it
    /// comes at the first start that finds someone.
    pub fn circle_untold(&self, today: Date) -> bool {
        self.circle_told < CIRCLE_TOLD && !self.circle(today).is_empty()
    }

    /// Old texts read once on this device (docs/persons.md, "Read from old
    /// texts"), while `names_read` does not say so: each agenda said a
    /// child's, a partner's or another parent's with a name gives a person;
    /// each child's agenda's other parent gives one too, their `of` naming the
    /// child; each paper's holder text naming nobody yet gives a person of an
    /// unsaid relation, except your names and the empty text, which are you,
    /// and what was said to be no person. Ids are name-based (`name_id`).
    /// Nothing else is written; `names_read` last. Whether anything changed.
    pub fn read_names(&mut self, agendas: &BTreeMap<String, crate::agendas::Said>, papers: &[Paper], own: &[String]) -> bool {
        if self.names_read >= NAMES_READ {
            return false;
        }
        let before = self.clone();
        let said = |field: &Option<String>| field.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        for agenda in agendas.values() {
            let Some(whose) = said(&agenda.whose).and_then(|w| crate::agendas::Whose::parse(&w)) else { continue };
            let relation = match whose {
                crate::agendas::Whose::Child => Relation::Child,
                crate::agendas::Whose::Partner => Relation::Partner,
                crate::agendas::Whose::Parent => Relation::OtherParent,
                _ => continue,
            };
            let Some(name) = said(&agenda.name) else { continue };
            let Some(id) = self.found(relation, &name) else { continue };
            if relation == Relation::Child
                && let Some(parent) = said(&agenda.parent)
                && let Some(other) = self.found(Relation::OtherParent, &parent)
                && let Some(person) = self.get_mut(&other)
                && !person.of.contains(&id)
            {
                person.of.push(id);
            }
        }
        for paper in papers {
            for part in self.read_holder(&paper.holder, own).texts {
                self.found(Relation::Unsaid, &part);
            }
        }
        self.names_read = NAMES_READ;
        *self != before
    }

    /// The person an agenda's role names (docs/persons.md, "Agendas"): one of
    /// that relation by name or full name; else anyone so named, linked as
    /// they are (a child's other parent who is also your partner is one
    /// person), whose relation stays theirs unless it was unsaid (read from a
    /// paper) and the role holds papers, when it becomes the role's; else one
    /// made, of that relation, their id name-based (`name_id`) as `read_names`
    /// makes them, so that two devices making the same agenda make the same
    /// person. None for an empty name, or one said to be no person. Their id.
    pub fn for_role(&mut self, relation: Relation, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() || self.not_a_person(name) {
            return None;
        }
        if let Some(known) = self.persons.iter().find(|p| p.relation() == relation && p.named(name)) {
            return Some(known.id.clone());
        }
        if let Some(known) = self.persons.iter_mut().find(|p| p.named(name)) {
            if known.relation() == Relation::Unsaid && relation.holds_papers() {
                known.relation = relation.id().to_string();
            }
            return Some(known.id.clone());
        }
        self.found(relation, name)
    }

    /// The person of this relation and name, made when there is none (and
    /// the name was not said to be no person); their id.
    fn found(&mut self, relation: Relation, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() || self.not_a_person(name) {
            return None;
        }
        let id = name_id(relation, name);
        if let Some(known) = self.persons.iter().find(|p| p.id == id || (p.relation() == relation && p.named(name))) {
            return Some(known.id.clone());
        }
        self.persons.push(Person { id: id.clone(), name: name.to_string(), relation: relation.id().to_string(), ..Person::default() });
        Some(id)
    }

    /// The letters kept from AI agents for a person's sake, by address: a
    /// letter whose ties say it is for someone not opened to agents; with no
    /// tie, one whose address block names someone here not opened to agents
    /// (`addressed`), or someone gone whose record kept them from agents
    /// (`Gone::named_in`). Someone gone counts by their record's switch
    /// (`tie_open`): what was kept while they were here stays kept once they
    /// are gone, and what was given stays given (review 62 R62-2, review 64
    /// R64-2); one with no record here (not arrived yet) is kept. A name said
    /// to be no person (`not_persons`) keeps nothing. `letters`: each
    /// letter's id and addressee.
    pub fn kept_letters(&self, letters: &[(String, String)], local: &LocalLinks, own: &[String]) -> BTreeSet<String> {
        let kept = |id: &str, addressee: &str| {
            let tied = tied_to(local, Kind::Letter, id, ADDRESSED);
            if !tied.is_empty() {
                return tied.iter().any(|p| !self.tie_open(p));
            }
            self.addressed(addressee, own).iter().any(|p| !self.tie_open(p)) || self.names_gone_kept(addressee)
        };
        letters.iter().filter(|(id, addressee)| kept(id, addressee)).map(|(id, _)| links::letter_uri(id)).collect()
    }

    /// Whether `id` is a person's id that is neither you nor anyone here: one
    /// whose record went (a Delete, which leaves their ties), or one whose
    /// record has not reached this device yet. What is tied to them reaches
    /// agents as their `Gone` record says, and stays kept without one
    /// (`kept_letters`, `kept_from_agents`).
    pub fn gone(&self, id: &str) -> bool {
        id != ME && self.get(id).is_none()
    }

    /// Someone taken out of the store noted as gone (`[gone.<id>]`, `Gone`):
    /// their names, relation and switches for agents as they were, so that
    /// what is tied to them or names them reaches agents as it did (review
    /// 64 R64-2). A later note of the same id replaces it. You never go.
    pub fn note_gone(&mut self, person: &Person) {
        if person.id.trim().is_empty() || person.id == ME {
            return;
        }
        self.gone_records.insert(person.id.clone(), Gone::of(person));
    }

    /// Whether what is tied to `id` reaches agents: you; someone here by
    /// their switch; someone gone by their record's (`Gone::agents`); an id
    /// with no record here (not arrived yet), never.
    fn tie_open(&self, id: &str) -> bool {
        id == ME
            || match self.get(id) {
                Some(person) => person.agents,
                None => self.gone_records.get(id).is_some_and(|g| g.agents),
            }
    }

    /// Whether the health of `id` reaches agents, as `tie_open` reads
    /// them: you as `own_health` says; someone here by `health_open`; someone
    /// gone by their record's two switches; an id with no record, never.
    fn tie_health_open(&self, id: &str, own_health: bool) -> bool {
        if id == ME {
            return own_health;
        }
        match self.get(id) {
            Some(_) => self.health_open(id),
            None => self.gone_records.get(id).is_some_and(|g| g.agents && g.agents_health),
        }
    }

    /// Whether an address block names someone gone whose record keeps them
    /// from agents, as `addressed` read the block while they were here
    /// (`Gone::named_in`). Someone here again is read by their own record.
    fn names_gone_kept(&self, addressee: &str) -> bool {
        let words = words_of(addressee);
        !words.is_empty() && self.gone_records.iter().any(|(id, gone)| !gone.agents && self.get(id).is_none() && gone.named_in(&words))
    }

    /// Whether someone of the household's health reaches AI agents: open to
    /// agents and their switch for health on (`Person::agents_health`). You:
    /// true here, as before; your own health follows its own switch
    /// (`own_health_open`), which `kept_from_agents` is given.
    pub fn health_open(&self, id: &str) -> bool {
        id == ME || self.get(id).is_some_and(|p| p.agents && p.agents_health)
    }

    /// Whether your own health reaches AI agents (`Person::health_to_agents`
    /// in `[me]`, the switch "Your own health" of Settings ▸ AI agents; the
    /// owner's decision of 12 December 2026): as set, else as `unsaid` says
    /// (`agents::opens_unsaid`: open on a profile from before 15 December 2026, closed on a new one).
    /// A lost store keeps it closed. Your medicines, prescriptions, meals,
    /// naps and nights, the pharmacy and renewal errands Sioul makes, and your
    /// health papers (docs/mcp.md, "Your own health"); never your doses.
    pub fn own_health_open(&self, unsaid: bool) -> bool {
        !self.lost && self.me.health_to_agents.unwrap_or(unsaid)
    }

    /// Your own switch "Your own health" set (Settings ▸ AI agents),
    /// written as said, `true` too, so that the change travels as a value;
    /// whether anything changed.
    pub fn set_own_health(&mut self, open: bool) -> bool {
        let changed = self.me.health_to_agents != Some(open);
        self.me.health_to_agents = Some(open);
        changed
    }

    /// What never reaches an AI agent, by address (docs/mcp.md): the papers
    /// for a person not opened to agents, or for a name that is nobody's (a
    /// paper of two, when either is), or tied to someone no longer here whose
    /// record kept them from agents, or who has no record here (`gone`,
    /// `tie_open`: a Delete leaves the tie, review 62 R62-2, review 64
    /// R64-2); health papers (a health card, a health cover) of anyone whose
    /// health is not open to agents (`health_open`; yours while `own_health`
    /// is closed, as `agents::Access` reads it); and the closed persons' own
    /// addresses. You are always open.
    pub fn kept_from_agents(&self, papers: &[Paper], local: &LocalLinks, own: &[String], own_health: bool) -> BTreeSet<String> {
        let open = |id: &str| id == ME || self.get(id).is_some_and(|p| p.agents);
        let mut kept: BTreeSet<String> = self.persons.iter().filter(|p| !open(&p.id)).map(|p| uri(&p.id)).collect();
        for paper in papers {
            let health = paper.kind.family() == "health";
            // Tied to someone no longer here (their Delete leaves the tie): its ties say whose it is, as
            // while they were here, someone gone by their record (none here yet: kept).
            let tied = tied_persons(local, &paper.id);
            if tied.iter().any(|id| self.gone(id)) {
                if tied.iter().any(|id| !self.tie_open(id)) || (health && tied.iter().any(|id| !self.tie_health_open(id, own_health))) {
                    kept.insert(links::paper_uri(&paper.id));
                }
                continue;
            }
            let holders = self.holders_of(paper, local, own);
            let closed = !holders.texts.is_empty() || holders.persons.iter().any(|id| !open(id));
            let health_open = |id: &str| if id == ME { own_health } else { self.health_open(id) };
            if closed || (health && holders.persons.iter().any(|id| !health_open(id))) {
                kept.insert(links::paper_uri(&paper.id));
            }
        }
        kept
    }

    /// The hand-over line due on a child's page today (docs/persons.md):
    /// 16 from their sixteenth birthday, 18 from their eighteenth, each once
    /// (`handed` says the last said); none for anyone else or without a date
    /// of birth.
    pub fn handover(&self, id: &str, today: Date) -> Option<u8> {
        let person = self.get(id).filter(|p| p.relation() == Relation::Child)?;
        let age = person.age(today)?;
        if age >= 18 && person.handed < 18 {
            Some(18)
        } else if (16..18).contains(&age) && person.handed < 16 {
            Some(16)
        } else {
            None
        }
    }

    /// The persons a letter is addressed to, by its address block's name
    /// (`letters::Reading::addressee`): you by your names, and each person of
    /// the household whose full name (or name, when none is said) is in it,
    /// its words in any order ("Léa MARTIN", "MARTIN Léa"), case and accents
    /// aside. Of several names ("Anne DURAND / Léa MARTIN"), the words together: a
    /// scanned name may hold the stroke itself, and one kept too many is
    /// better than one missed. A block naming nobody here gives nobody.
    pub fn addressed(&self, addressee: &str, own: &[String]) -> Vec<String> {
        let words = words_of(addressee);
        let within = |name: &str| {
            let wanted = words_of(name);
            !wanted.is_empty() && wanted.is_subset(&words)
        };
        let mut out: Vec<String> = Vec::new();
        if own.iter().any(|name| within(name)) {
            out.push(ME.to_string());
        }
        for person in self.persons.iter().filter(|p| p.relation().holds_papers()) {
            let name = if person.full_name.trim().is_empty() { &person.name } else { &person.full_name };
            if within(name) {
                out.push(person.id.clone());
            }
        }
        out
    }

    /// Whom a letter is for: its ties (`links.toml`, how `to`) to persons
    /// still here, else its addressee as `addressed` reads it.
    pub fn letter_for(&self, letter: &str, addressee: &str, local: &LocalLinks, own: &[String]) -> Vec<String> {
        let tied: Vec<String> = tied_to(local, Kind::Letter, letter, ADDRESSED).into_iter().filter(|id| id == ME || self.get(id).is_some()).collect();
        if !tied.is_empty() {
            return tied;
        }
        self.addressed(addressee, own)
    }

    /// Two persons made one ("Same as…": Léa and "Léa M."): `keep` takes
    /// what `other` holds and it lacks (a full name, a date of birth, cards,
    /// children), and `other` goes. The ties and texts naming `other` are the
    /// caller's to move (`retie`, `rename_holders`, `renamed_agendas`).
    /// Whether both were here.
    pub fn join(&mut self, keep: &str, other: &str) -> bool {
        if keep == other {
            return false;
        }
        let (Some(gone), true) = (self.get(other).cloned(), self.get(keep).is_some()) else { return false };
        let person = self.get_mut(keep).expect("checked above");
        if person.full_name.trim().is_empty() {
            person.full_name = gone.full_name.clone();
        }
        person.born = person.born.or(gone.born);
        if person.signature.is_empty() {
            person.signature = gone.signature.clone();
        }
        person.lives_with = person.lives_with.or(gone.lives_with);
        person.since = person.since.or(gone.since);
        person.agents = person.agents && gone.agents;
        // Health too: what was the other's never reaches agents by a switch turned on for this one alone.
        person.agents_health = person.agents_health && gone.agents_health;
        for card in gone.cards {
            if !person.cards.contains(&card) {
                person.cards.push(card);
            }
        }
        for child in gone.of {
            if !person.of.contains(&child) {
                person.of.push(child);
            }
        }
        self.remove(other);
        // Another parent naming `other` as their child names `keep` now.
        for parent in self.persons.iter_mut() {
            if parent.of.iter().any(|c| c == other) {
                parent.of.retain(|c| c != other);
                if !parent.of.iter().any(|c| c == keep) {
                    parent.of.push(keep.to_string());
                }
            }
        }
        true
    }

    /// "This is not a person" ("Banque"): taken out, their name kept among
    /// the names that are no person, so that no later read makes them again.
    /// Their papers keep their texts. Whether they were here.
    pub fn not_a_person_now(&mut self, id: &str) -> bool {
        let Some(gone) = self.get(id).cloned() else { return false };
        self.remove(id);
        if !self.not_a_person(&gone.name) {
            self.not_persons.push(gone.name.clone());
        }
        for parent in self.persons.iter_mut() {
            parent.of.retain(|c| c != id);
        }
        true
    }

    /// The store as the file holds it now, read again only when the file
    /// changed (its size and time): what each agenda reads (`agendas::agenda_of`).
    pub fn cached() -> Persons {
        use std::sync::Mutex;
        static CACHE: Mutex<Option<(PathBuf, Option<(u64, std::time::SystemTime)>, Persons)>> = Mutex::new(None);
        let path = Persons::default_path();
        let stamp = crate::files::metadata(&path).ok().map(|m| (m.len(), m.modified().unwrap_or(std::time::UNIX_EPOCH)));
        let Ok(mut cache) = CACHE.lock() else { return Persons::load(&path) };
        if let Some((at, was, persons)) = cache.as_ref()
            && *at == path
            && *was == stamp
        {
            return persons.clone();
        }
        let persons = Persons::load(&path);
        *cache = Some((path, stamp, persons.clone()));
        persons
    }

    /// The person an agenda is (docs/persons.md): its `person` key's person;
    /// with no key, its name matched to a person of its relation. A key that
    /// names nobody here (a person deleted, or not arrived yet) gives nobody,
    /// so that an agenda kept from agents for a deleted person is never
    /// given to a later namesake by its name: it stays kept until a person is
    /// chosen again in Agenda ⚙.
    pub fn of_agenda(&self, said: &crate::agendas::Said, relation: Relation) -> Option<&Person> {
        if let Some(id) = said.person.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
            return self.get(id);
        }
        let name = said.name.as_deref().map(str::trim).filter(|n| !n.is_empty())?;
        self.persons.iter().find(|p| p.relation() == relation && p.named(name))
    }

    /// A child's agenda's other parent: its `parent_person` key's person;
    /// with no key, its `parent` matched to a child's other parent. A key that
    /// names nobody here gives nobody, as `of_agenda`.
    pub fn parent_of_agenda(&self, said: &crate::agendas::Said) -> Option<&Person> {
        if let Some(id) = said.parent_person.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
            return self.get(id);
        }
        let name = said.parent.as_deref().map(str::trim).filter(|n| !n.is_empty())?;
        self.persons.iter().find(|p| p.relation() == Relation::OtherParent && p.named(name))
    }

    /// The agendas kept from AI agents for a person's sake (docs/persons.md),
    /// by place: a child's, a partner's or another parent's agenda whose
    /// person is not opened to agents, or that names nobody here. Yours and
    /// those shared with you by anyone else follow their own consent; but one
    /// that names the people you care for (`agendas::Said::care`) is always
    /// kept, whosever it is.
    pub fn closed_agendas(&self, agendas: &[crate::agendas::Agenda]) -> BTreeSet<String> {
        use crate::agendas::Whose;
        agendas
            .iter()
            .filter(|a| a.care || (matches!(a.whose, Whose::Child | Whose::Partner | Whose::Parent | Whose::Someone) && (a.person_id.is_empty() || self.get(&a.person_id).is_none_or(|p| !p.agents))))
            .map(|a| a.id.clone())
            .collect()
    }

    /// The agendas whose health and dentist events and tasks are kept from AI
    /// agents (docs/persons.md), by place: a child's, a partner's, another
    /// parent's or someone's agenda whose person's health is not open to
    /// agents (`health_open`), or that names nobody here. A child is no
    /// special case: the child's own switches decide. Yours and those shared
    /// with you by anyone else follow their own consent.
    pub fn health_kept_agendas(&self, agendas: &[crate::agendas::Agenda]) -> BTreeSet<String> {
        use crate::agendas::Whose;
        agendas
            .iter()
            .filter(|a| matches!(a.whose, Whose::Child | Whose::Partner | Whose::Parent | Whose::Someone))
            .filter(|a| a.person_id.is_empty() || a.person_id == ME || !self.health_open(&a.person_id))
            .map(|a| a.id.clone())
            .collect()
    }

    /// The persons as a read for agents and for the window takes them: the
    /// store, with old texts read as `read_names` would read them when this
    /// device has not yet (nothing written).
    pub fn as_read(path: &Path, agendas: &BTreeMap<String, crate::agendas::Said>, papers: &[Paper], own: &[String]) -> Persons {
        let mut persons = Persons::load(path);
        persons.read_names(agendas, papers, own);
        persons
    }
}

/// The circle Your people, by card: `Persons::in_circle` read once for
/// every card tied to someone, for a day, so that each sender is judged
/// without reading the store again (`porch::Senders`), with the name of the
/// person each card is (the first of two in the store's order), for the
/// sentence that says why. Empty: nobody tied, as before the circle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Circle {
    cards: BTreeMap<String, String>,
}

impl Circle {
    /// Every card tied to someone of the circle today.
    pub fn of(persons: &Persons, today: Date) -> Circle {
        let mut cards = BTreeMap::new();
        for person in persons.persons.iter().filter(|p| p.in_circle(today)) {
            for uid in person.cards.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
                cards.entry(uid.to_string()).or_insert_with(|| person.name.clone());
            }
        }
        Circle { cards }
    }

    /// The name of the person a card of the circle is; none for any other card.
    pub fn person(&self, uid: &str) -> Option<&str> {
        self.cards.get(uid.trim()).map(String::as_str)
    }

    /// The store as the file holds it now (`Persons::cached`), for today.
    pub fn now() -> Circle {
        Circle::of(&Persons::cached(), crate::zone::now().date())
    }

    /// Whether a card is one of your people's (`Persons::in_circle`).
    pub fn holds(&self, uid: &str) -> bool {
        self.cards.contains_key(uid.trim())
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
}

/// The persons a paper is tied to in `links.toml` (how `holder`), by id, in the order written.
pub fn tied_persons(local: &LocalLinks, paper: &str) -> Vec<String> {
    tied_to(local, Kind::Paper, paper, HOLDER)
}

/// The persons a thing of this kind and id is tied to in `links.toml` with
/// this how, by id, in the order written.
pub fn tied_to(local: &LocalLinks, kind: Kind, thing: &str, how: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for edge in local.links.iter().filter(|e| e.how == how) {
        for (from, to) in [(&edge.from, &edge.to), (&edge.to, &edge.from)] {
            if links::kind_of(from) == kind && links::id_of(from) == thing && links::kind_of(to) == Kind::Person {
                let id = links::id_of(to);
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
    out
}

/// How a site's tie to the person it is opened for reads in `links.toml`:
/// "Odile's ameli account, which you open for Odile".
pub const FOR: &str = "for";

/// A site's person set (`person`; "" none): one person at a time; whether anything changed.
pub fn tie_site(local: &mut LocalLinks, site: &str, person: &str) -> bool {
    let before = local.links.clone();
    let mine = |e: &links::Edge| e.how == FOR && [(&e.from, &e.to), (&e.to, &e.from)].into_iter().any(|(a, b)| links::kind_of(a) == Kind::Site && links::id_of(a) == site && links::kind_of(b) == Kind::Person);
    local.links.retain(|e| !mine(e));
    if !person.is_empty() {
        local.add(&links::site_uri(site), &uri(person), FOR);
    }
    local.links != before
}

/// The person a site is opened for, by id.
pub fn site_for(local: &LocalLinks, site: &str) -> Option<String> {
    tied_to(local, Kind::Site, site, FOR).into_iter().next()
}

/// The sites opened for a person, by id.
pub fn sites_for(local: &LocalLinks, person: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for edge in local.links.iter().filter(|e| e.how == FOR) {
        for (from, to) in [(&edge.from, &edge.to), (&edge.to, &edge.from)] {
            if links::kind_of(from) == Kind::Site && links::kind_of(to) == Kind::Person && links::id_of(to) == person && !out.contains(&links::id_of(from)) {
                out.push(links::id_of(from));
            }
        }
    }
    out
}

/// A letter's ties to the persons it is for set to `persons` (none: its
/// addressee read again decides); whether anything changed.
pub fn tie_letter(local: &mut LocalLinks, letter: &str, persons: &[String]) -> bool {
    let before = local.links.clone();
    let mine = |e: &links::Edge| e.how == ADDRESSED && [(&e.from, &e.to), (&e.to, &e.from)].into_iter().any(|(a, b)| links::kind_of(a) == Kind::Letter && links::id_of(a) == letter && links::kind_of(b) == Kind::Person);
    local.links.retain(|e| !mine(e));
    for id in persons {
        local.add(&links::letter_uri(letter), &uri(id), ADDRESSED);
    }
    local.links != before
}

/// Every tie to `from` (a paper's, a letter's) moved to `to` ("Same as…"),
/// or taken out when `to` is "" ("This is not a person"); whether anything changed.
pub fn retie(local: &mut LocalLinks, from: &str, to: &str) -> bool {
    let before = local.links.clone();
    let is_gone = |end: &str| links::kind_of(end) == Kind::Person && links::id_of(end) == from;
    let mut moved: Vec<links::Edge> = Vec::new();
    local.links.retain(|e| {
        let touches = is_gone(&e.from) || is_gone(&e.to);
        if touches && !to.is_empty() {
            let swap = |end: &str| if is_gone(end) { uri(to) } else { end.to_string() };
            moved.push(links::Edge { from: swap(&e.from), to: swap(&e.to), how: e.how.clone() });
        }
        !touches
    });
    for edge in moved {
        local.add(&edge.from, &edge.to, &edge.how);
    }
    local.links != before
}

/// A paper's ties to persons set to `persons` (`ME` alone: none, yours as a
/// paper with no holder is), the others taken out; whether anything changed.
pub fn tie_paper(local: &mut LocalLinks, paper: &str, persons: &[String]) -> bool {
    let before = local.links.len();
    let mine = |e: &links::Edge| e.how == HOLDER && [(&e.from, &e.to), (&e.to, &e.from)].into_iter().any(|(a, b)| links::kind_of(a) == Kind::Paper && links::id_of(a) == paper && links::kind_of(b) == Kind::Person);
    let old: Vec<links::Edge> = local.links.iter().filter(|e| mine(e)).cloned().collect();
    local.links.retain(|e| !mine(e));
    if !persons.iter().all(|p| p == ME) {
        for id in persons {
            local.add(&links::paper_uri(paper), &uri(id), HOLDER);
        }
    }
    let new: Vec<&links::Edge> = local.links.iter().filter(|e| mine(e)).collect();
    local.links.len() != before || old.iter().collect::<Vec<_>>() != new
}

/// The holder text older versions show for these persons and texts: their
/// names joined by ", "; you by `you` (your first name when you have one),
/// alone, nothing (a paper with no holder is yours).
pub fn holder_text(persons: &Persons, chosen: &[String], texts: &[String], you: &str) -> String {
    if chosen.iter().all(|p| p == ME) && texts.is_empty() {
        return String::new();
    }
    let mut names: Vec<String> = chosen.iter().map(|id| persons.name_of(id, you)).filter(|n| !n.trim().is_empty()).collect();
    names.extend(texts.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()));
    names.join(", ")
}

/// A holder text with a person's old name made the new one, the whole text
/// or each part of a text joining names; None when it did not name them.
pub fn renamed(text: &str, old: &str, new: &str) -> Option<String> {
    let old = key(old);
    if old.is_empty() || key(text).is_empty() {
        return None;
    }
    if key(text) == old {
        return Some(new.trim().to_string());
    }
    let parts = split(text);
    if parts.len() < 2 || !parts.iter().any(|p| key(p) == old) {
        return None;
    }
    Some(parts.iter().map(|p| if key(p) == old { new.trim().to_string() } else { p.clone() }).collect::<Vec<_>>().join(", "))
}

/// A person renamed in the papers' holder texts: each paper `before` (the
/// store as it was, with the old name) reads as theirs, tied or by text, has
/// the old name made the new one, so that older versions show it. A text
/// naming them among others keeps the others. How many papers changed.
pub fn rename_holders(papers: &mut [Paper], before: &Persons, local: &LocalLinks, own: &[String], id: &str, new: &str) -> usize {
    let Some(old) = before.get(id).map(|p| p.name.clone()) else { return 0 };
    let mut changed = 0;
    for paper in papers.iter_mut() {
        if before.holders_of(paper, local, own).has(id)
            && let Some(text) = renamed(&paper.holder, &old, new)
            && text != paper.holder
        {
            paper.holder = text;
            changed += 1;
        }
    }
    changed
}

/// A person renamed in the agendas' words (`[agenda.calendars]`): each
/// agenda whose `person` is theirs, or whose `name` named them by the old
/// name (`before`: the store as it was), gets `name` = the new one; each
/// whose `parent_person` is theirs, or whose `parent` named them, gets
/// `parent` = the new one; so that older versions show it. The fields to
/// write: (place, field, value).
pub fn renamed_agendas(calendars: &BTreeMap<String, crate::agendas::Said>, before: &Persons, id: &str, new: &str) -> Vec<(String, &'static str, String)> {
    use crate::agendas::Whose;
    let Some(person) = before.get(id) else { return Vec::new() };
    let mut out = Vec::new();
    for (place, said) in calendars {
        let whose = said.whose_word();
        let relation = match whose {
            Some(Whose::Child) => Some(Relation::Child),
            Some(Whose::Partner) => Some(Relation::Partner),
            Some(Whose::Parent) => Some(Relation::OtherParent),
            _ => None,
        };
        // Someone else's names a person by key alone (`Agenda::with_persons`).
        let someones = whose == Some(Whose::Someone) && said.person.as_deref().is_some_and(|key| key.trim() == person.id);
        if (someones || relation.is_some_and(|r| before.of_agenda(said, r).is_some_and(|p| p.id == person.id))) && said.name.as_deref().is_none_or(|n| n.trim() != new.trim()) {
            out.push((place.clone(), "name", new.trim().to_string()));
        }
        if whose == Some(Whose::Child) && before.parent_of_agenda(said).is_some_and(|p| p.id == person.id) && said.parent.as_deref().is_none_or(|n| n.trim() != new.trim()) {
            out.push((place.clone(), "parent", new.trim().to_string()));
        }
    }
    out
}

/// The person an address is, by address alone (a holder line's, a
/// sender's): an address on one of a person's cards, or an agenda's other
/// parent's address for an other parent of that name. `cards`: each card's
/// UID and its addresses.
pub fn by_address(persons: &Persons, address: &str, cards: &[(String, Vec<String>)], agendas: &BTreeMap<String, crate::agendas::Said>) -> Option<String> {
    let wanted = address_key(address);
    if wanted.is_empty() || !wanted.contains('@') {
        return None;
    }
    for person in &persons.persons {
        let on_card = person.cards.iter().any(|uid| cards.iter().any(|(card, addresses)| card == uid && addresses.iter().any(|a| address_key(a) == wanted)));
        if on_card {
            return Some(person.id.clone());
        }
    }
    for agenda in agendas.values() {
        let (Some(parent), Some(address)) = (agenda.parent.as_deref(), agenda.parent_address.as_deref()) else { continue };
        if address_key(address) == wanted
            && let Some(person) = persons.persons.iter().find(|p| p.relation() == Relation::OtherParent && p.named(parent))
        {
            return Some(person.id.clone());
        }
    }
    None
}

/// The cards an other parent is, by their address alone: the one card that
/// holds an agenda's address for that parent, when exactly one does (never
/// by first name: a "Léa" among colleagues). `cards`: each card's UID and its addresses.
pub fn card_of_address(person: &Person, cards: &[(String, Vec<String>)], agendas: &BTreeMap<String, crate::agendas::Said>) -> Option<String> {
    if person.relation() != Relation::OtherParent {
        return None;
    }
    let addresses: BTreeSet<String> = agendas.values().filter(|a| a.parent.as_deref().is_some_and(|p| person.named(p))).filter_map(|a| a.parent_address.as_deref()).map(address_key).filter(|a| a.contains('@')).collect();
    let holding: Vec<&String> = cards.iter().filter(|(_, list)| list.iter().any(|a| addresses.contains(&address_key(a)))).map(|(uid, _)| uid).collect();
    (holding.len() == 1).then(|| holding[0].clone())
}

/// Your names: your accounts' display names, then the names you gave
/// yourself (`[me]`): what a holder text or a letter's block names you by.
pub fn own_names(config: &crate::config::Config, store: &Persons) -> Vec<String> {
    let mut out: Vec<String> = config.every_account().filter_map(|a| a.name.clone()).filter(|n| !n.trim().is_empty()).collect();
    for name in store.my_names() {
        if !out.iter().any(|o| key(o) == key(&name)) {
            out.push(name);
        }
    }
    out
}

/// Whether the household's store at `path` does not read now, or was lost: whom a letter names
/// can't be told then.
pub fn household_unread(path: &Path) -> bool {
    Persons::read(path).map_or(true, |store| store.lost)
}

/// Whom a letter just read is addressed to (`letters::addressee_among`), the household as the
/// store at `path` has it now: you, those here, and those gone whose record keeps them from
/// agents. A store that does not read, or was lost, knows nobody: every name stays.
pub fn letter_addressee(text: &str, path: &Path, config: &crate::config::Config, papers: &[Paper]) -> String {
    let Some(mut store) = Persons::read(path).ok().filter(|store| !store.lost) else { return crate::letters::addressee_among(text, None) };
    let own = own_names(config, &store);
    store.read_names(&config.agenda.calendars, papers, &own);
    crate::letters::addressee_among(text, Some(&|name| !store.addressed(name, &own).is_empty() || store.names_gone_kept(name)))
}

/// The name a message from an account goes out with: the account's own
/// (Settings ▸ Accounts) when it has one, else the name you go by on your
/// page (`Person::written_name`), else none (the address alone).
pub fn from_name(account: Option<&str>, store: &Persons) -> String {
    match account.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => name.to_string(),
        None => store.me.written_name(),
    }
}

/// A postal address written on lines, as a card or an envelope has it,
/// made a place of this label: a line starting with a postal code is
/// "code city", a line after it the country (its name or code read to its
/// ISO code, else kept as written), the lines before the street.
pub fn place_from_text(label: &str, text: &str) -> Place {
    let parts = crate::contacts::address_parts(text);
    let pick = |i: usize| parts.get(i).map(|p| p.trim().to_string()).unwrap_or_default();
    let street = pick(2);
    let country = pick(6);
    Place {
        label: label.trim().to_string(),
        lines: street.split(", ").map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect(),
        postcode: pick(5),
        city: pick(3),
        country: crate::clients::country(&country).map_or(country.clone(), |c| c.code.to_string()),
        ..Place::default()
    }
}

/// What a contact card says of someone, as a person's form takes it ("Fill
/// from the card", docs/persons.md): its phones, e-mail addresses and postal
/// addresses, their vCard types read as the form's labels (a cell phone is
/// "mobile", a home e-mail address "personal"), any other word kept.
pub fn from_card(card: &crate::contacts::Contact) -> (Vec<Reach>, Vec<Reach>, Vec<Place>) {
    let word = |label: &str, kind: &str| {
        let label = label_key(label);
        match (kind, label.as_str()) {
            ("phone", "cell" | "mobile") => "mobile".to_string(),
            ("email", "home" | "personal") => "personal".to_string(),
            (_, "home" | "work" | "school" | "other") => label.clone(),
            (_, "") => "other".to_string(),
            _ => label.clone(),
        }
    };
    let reaches = |list: &[crate::contacts::Labeled], kind: &str| list.iter().filter(|l| !l.value.trim().is_empty()).map(|l| Reach { label: word(&l.label, kind), value: l.value.trim().to_string(), ..Reach::default() }).collect::<Vec<_>>();
    let places = card.addresses.iter().filter(|a| !a.value.trim().is_empty()).map(|a| place_from_text(&word(&a.label, "place"), &a.value)).collect();
    (reaches(card.phones.as_slice(), "phone"), reaches(card.emails.as_slice(), "email"), places)
}

/// The household as a letter's sender (`from: me/home`, `from: <person>/work`):
/// what the window, the command line and agents render with (docs/letters.md).
impl crate::letter::Profile for Persons {
    fn sender(&self, person: &str, place: &str) -> Option<crate::letter::ProfileSender> {
        self.named_in_letter(person)?.letter_sender(place)
    }

    fn signature(&self, person: &str) -> Option<crate::signature::Signature> {
        self.named_in_letter(person)?.signature()
    }
}

/// The country phone numbers written without one are read in: the one said
/// in Contacts ⚙ (`setting`), else your home's (`Person::country`); none,
/// the system's locale decides (`phones::chosen`).
pub fn region_of(setting: Option<&str>, store: &Persons) -> Option<String> {
    setting.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).or_else(|| store.me.country())
}

/// The store as the file holds it now, for a default read once (the From
/// line, an invoice's seller): what cannot be read is nobody.
pub fn here() -> Persons {
    Persons::load(&Persons::default_path())
}

/// A person's papers handed over as they are taken out ("Remove…"): with
/// `to_me`, each paper `before` (the store with them still in it) reads as
/// theirs has their name taken out of its holder text, so that it reads as
/// yours (alone, an empty text; among others, the others kept); without,
/// the texts stay as written, naming nobody once they are gone. The ties
/// are the caller's (`retie`). How many papers changed.
pub fn hand_over_holders(papers: &mut [Paper], before: &Persons, local: &LocalLinks, own: &[String], id: &str, to_me: bool) -> usize {
    let Some(person) = before.get(id) else { return 0 };
    if !to_me {
        return 0;
    }
    let mut changed = 0;
    for paper in papers.iter_mut() {
        if !before.holders_of(paper, local, own).has(id) {
            continue;
        }
        let parts = split(&paper.holder);
        let mut kept: Vec<String> = if person.named(&paper.holder) { Vec::new() } else { parts.into_iter().filter(|p| !person.named(p)).collect() };
        // A paper of two stays one of two: yours now, named first unless it names you already.
        let mine = before.me.written_name();
        if !kept.is_empty() && !mine.is_empty() && !kept.iter().any(|p| is_me(p, own) || key(p) == key(&mine)) {
            kept.insert(0, mine);
        }
        let text = kept.join(", ");
        if text != paper.holder {
            paper.holder = text;
            changed += 1;
        }
    }
    changed
}

/// The store changed under its lock, read again first: what the sharing
/// brought meanwhile stays. A file that does not read is left alone, an
/// error. Written only when `change` changed something; returns what it returned.
pub fn change<R>(path: &Path, change: impl FnOnce(&mut Persons) -> R) -> Result<R, String> {
    crate::filelock::with_lock(path, || {
        let mut persons = Persons::read(path)?;
        let before = persons.clone();
        let out = change(&mut persons);
        // A store lost here (`Persons::lost`): nothing written over it, neither a
        // closed health nor a list with nobody, whatever writes (the window's
        // first read of old texts, a person's page, a removal, an agent's
        // `update_profile`, your switch): a list with nobody would travel and
        // take everyone out on every device (review S7 of 13 December 2026 and
        // of 14 December). The sharing writes it again from the other devices'
        // records; where it cannot (`set_own_health_by_hand`'s `rebuildable`), your own act on
        // your health's switch alone starts a new one.
        if persons.lost {
            return Err(LOST.into());
        }
        if persons != before {
            persons.save(path)?;
        }
        Ok(out)
    })
}

/// What a change says while the store is lost here (`Persons::lost`).
pub const LOST: &str = "Your list of people could not be read on this device. Sioul writes nothing over it and keeps your own health closed to AI agents: when your other devices can bring the list back through the sharing, it waits for them; otherwise, setting “Your own health” in Settings ▸ AI agents starts a new list with you alone.";

/// What your switch says while the store is lost here and the sharing can bring it back.
pub const LOST_SHARED: &str = "Your list of people could not be read on this device. Sioul writes nothing over it and waits for your other devices to bring it back through the sharing; “Your own health” can be set once it is back.";

/// Your own act on your health's switch, "Your own health" of Settings ▸ AI
/// agents (`Persons::set_own_health`), written through `change`'s lock, on
/// the settings' writer (never the window's thread). While the store is lost
/// here (`Persons::lost`): when the sharing can bring it back (`rebuildable`:
/// `sioul_sync::share::persons_rebuildable`, this device shares its settings,
/// the persons' store has opened in its exchanges and it knew this store),
/// nothing is written (`LOST_SHARED`), since a list with nobody would travel
/// and take everyone out on every device; the sharing writes it again from
/// the other devices' records, and the switch is set then. Otherwise
/// (no sharing, the settings part off, the store not yet shared), your act
/// starts a new list with you alone, as the row says before you set it
/// (`set-ai-own-health-lost`): nothing else would ever bring it back (review
/// F1 of 22 December 2026). Whether anything changed.
pub fn set_own_health_by_hand(path: &Path, open: bool, rebuildable: bool) -> Result<bool, String> {
    crate::filelock::with_lock(path, || {
        let mut persons = Persons::read(path)?;
        if persons.lost && rebuildable {
            return Err(LOST_SHARED.into());
        }
        let started = std::mem::take(&mut persons.lost);
        let changed = persons.set_own_health(open) || started;
        if changed {
            persons.save(path)?;
        }
        Ok(changed)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-persons-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn agenda(whose: &str, name: &str, parent: &str, address: &str) -> crate::agendas::Said {
        let text = |t: &str| (!t.is_empty()).then(|| t.to_string());
        crate::agendas::Said { whose: text(whose), name: text(name), parent: text(parent), parent_address: text(address), ..Default::default() }
    }

    fn paper(id: &str, holder: &str) -> Paper {
        Paper { id: id.into(), title: id.into(), holder: holder.into(), ..Paper::default() }
    }

    #[test]
    fn the_store_keeps_what_a_later_version_writes() {
        let dir = scratch("store");
        let path = dir.join(FILE);
        let text = "format = 1\nnames_read = 1\nnot_persons = [\"Banque\"]\nlater = \"kept\"\n\n[person.p1]\nname = \"Léa\"\nfull_name = \"Léa Martin\"\nrelation = \"child\"\nborn = 2014-05-12\nlives_with = true\nagents = false\nhobby = \"chess\"\n\n[person.p2]\nname = \"Sam\"\nrelation = \"other-parent\"\nof = [\"p1\"]\ncards = [\"c-sam-1\"]\nsince = 2019-06-01\nrelation_kind = { word = \"later\" }\n";
        std::fs::write(&path, text).unwrap();
        let persons = Persons::read(&path).unwrap();
        assert_eq!(persons.persons.len(), 2);
        let lea = persons.get("p1").unwrap();
        assert_eq!((lea.born, lea.lives_with, lea.relation()), (Some(day("2014-05-12")), Some(true), Relation::Child));
        assert_eq!(lea.other.get("hobby").and_then(|v| v.as_str()), Some("chess"));
        assert_eq!(persons.get("p2").unwrap().relation(), Relation::OtherParent);
        assert!(persons.not_a_person("BANQUE"));
        persons.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("born = 2014-05-12") && written.contains("since = 2019-06-01") && written.contains("[person.p1]") && !written.contains("id = "), "{written}");
        let again = Persons::read(&path).unwrap();
        // Written in this version's format, everything else as it was read.
        assert_eq!(again.format, FORMAT, "{written}");
        assert_eq!(Persons { format: persons.format, ..again.clone() }, persons, "{written}");
        assert_eq!(again.other.get("later").and_then(|v| v.as_str()), Some("kept"));
        // A word a later version writes: unsaid here, kept as written.
        let later = Person { id: "p3".into(), relation: "co-resident".into(), ..Person::default() };
        assert_eq!(later.relation(), Relation::Unsaid);
        // A store that does not read is an error, never an empty store.
        std::fs::write(&path, "[person.p1\nname = ").unwrap();
        assert!(Persons::read(&path).is_err() && change(&path, |p| p.put(Person::default())).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_match_case_and_accents_aside_and_joined_texts_split() {
        let mut persons = Persons::default();
        let lea = persons.put(Person { name: "Léa".into(), full_name: "Léa Martin".into(), relation: "child".into(), ..Person::default() });
        let sam = persons.put(Person { name: "Sam".into(), relation: "partner".into(), ..Person::default() });
        let other = persons.put(Person { name: "Tom".into(), relation: "other-parent".into(), ..Person::default() });
        let own = vec!["Alex Durand".to_string()];
        assert_eq!(persons.read_holder("LEA", &own).persons, [lea.clone()]);
        assert_eq!(persons.read_holder("lea martin", &own).persons, [lea.clone()]);
        assert_eq!(persons.read_holder("", &own).persons, [ME]);
        assert_eq!(persons.read_holder("Moi-même", &own).persons, [ME]);
        assert_eq!(persons.read_holder("alex durand", &own).persons, [ME]);
        let joint = persons.read_holder("Alex Durand, Sam et Léa & Odile", &own);
        assert_eq!((joint.persons, joint.texts), (vec![ME.to_string(), sam.clone(), lea.clone()], vec!["Odile".to_string()]));
        // A child's other parent is never a paper's holder.
        assert_eq!(persons.read_holder("Tom", &own).texts, ["Tom"]);
        assert!(persons.get(&other).is_some());
        assert_eq!(split("Alex and Sam; Léa"), ["Alex", "Sam", "Léa"]);
        assert_eq!(renamed("Léa, Sam", "lea", "Léa M."), Some("Léa M., Sam".into()));
        assert_eq!(renamed("LÉA", "lea", "Léa M."), Some("Léa M.".into()));
        assert_eq!(renamed("Léana", "lea", "Léa M."), None);
    }

    #[test]
    fn old_texts_are_read_once_into_the_same_persons_on_every_device() {
        let agendas: BTreeMap<String, crate::agendas::Said> = [
            ("home/lea-school".to_string(), agenda("child", "Léa", "Sam", "sam@example.org")),
            ("home/lea-sport".to_string(), agenda("child", "LEA", "sam", "")),
            ("home/sam".to_string(), agenda("parent", "Sam", "", "")),
            ("home/mine".to_string(), agenda("yours", "Alex", "", "")),
            ("home/partner".to_string(), agenda("partner", "Robin", "", "")),
        ]
        .into();
        let papers = [paper("id-lea", "Léa"), paper("tax", "Alex Durand, Robin"), paper("mine", ""), paper("bank", "Banque"), paper("odile", "Odile"), paper("sam", "Sam")];
        let own = vec!["Alex Durand".to_string()];
        let mut computer = Persons { not_persons: vec!["banque".into()], ..Persons::default() };
        assert!(computer.read_names(&agendas, &papers, &own));
        let names: Vec<(String, &str)> = computer.persons.iter().map(|p| (p.name.clone(), p.relation.as_str())).collect();
        assert_eq!(names, [("Léa".to_string(), "child"), ("Sam".to_string(), "other-parent"), ("Robin".to_string(), "partner"), ("Odile".to_string(), ""), ("Sam".to_string(), "")], "two agendas of one child give one person; Sam twice, as other parent and as a paper's holder");
        let lea = computer.persons[0].id.clone();
        assert_eq!(lea, name_id(Relation::Child, "lea"));
        assert_eq!(computer.persons[1].of, [lea.clone()]);
        assert_ne!(computer.persons[1].id, computer.persons[4].id, "a child's other parent and a holder of the same name stay two");
        assert_eq!(computer.names_read, NAMES_READ);
        // Read once: a second time changes nothing, whatever the texts say now.
        assert!(!computer.read_names(&agendas, &[paper("new", "Zoé")], &own));
        // The phone, reading apart, makes the same persons with the same ids.
        let mut phone = Persons { not_persons: vec!["Banque".into()], ..Persons::default() };
        phone.read_names(&agendas, &papers, &own);
        let ids = |p: &Persons| p.persons.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&phone), ids(&computer));
        // A person added by hand is found, not made twice.
        let mut by_hand = Persons::default();
        let kept = by_hand.put(Person { name: "Léa".into(), relation: "child".into(), ..Person::default() });
        by_hand.read_names(&agendas, &papers, &own);
        assert_eq!(by_hand.persons.iter().filter(|p| p.named("Léa")).map(|p| p.id.clone()).collect::<Vec<_>>(), [kept]);
    }

    #[test]
    fn a_paper_is_for_its_ties_then_its_text() {
        let mut persons = Persons::default();
        let lea = persons.put(Person { name: "Léa".into(), relation: "child".into(), ..Person::default() });
        let sam = persons.put(Person { name: "Sam".into(), relation: "partner".into(), ..Person::default() });
        let mut local = LocalLinks::default();
        let lease = paper("lease", "Léa");
        assert_eq!(persons.holders_of(&lease, &local, &[]).persons, [lea.clone()], "by its text");
        assert!(tie_paper(&mut local, "lease", &[ME.to_string(), sam.clone()]));
        assert_eq!(persons.holders_of(&lease, &local, &[]).persons, [ME.to_string(), sam.clone()], "its ties win");
        assert!(!tie_paper(&mut local, "lease", &[ME.to_string(), sam.clone()]), "the same again changes nothing");
        assert_eq!(holder_text(&persons, &[ME.to_string(), sam.clone()], &[], "Alex"), "Alex, Sam");
        assert_eq!(holder_text(&persons, &[ME.to_string()], &[], "Alex"), "");
        // Yours alone: no tie at all.
        assert!(tie_paper(&mut local, "lease", &[ME.to_string()]));
        assert!(local.links.is_empty());
        // A tie to someone gone: the text again.
        tie_paper(&mut local, "lease", &["gone".to_string()]);
        assert_eq!(persons.holders_of(&lease, &local, &[]).persons, [lea]);
    }

    #[test]
    fn a_new_name_is_written_into_the_texts_that_named_the_old_one() {
        let mut before = Persons::default();
        let lea = before.put(Person { name: "Léa".into(), relation: "child".into(), ..Person::default() });
        before.put(Person { name: "Léana".into(), relation: "kin".into(), ..Person::default() });
        let mut papers = vec![paper("id", "LÉA"), paper("lease", "Alex, Léa"), paper("other", "Léana"), paper("tied", "Lea M."), paper("mine", "")];
        let mut local = LocalLinks::default();
        tie_paper(&mut local, "tied", &[lea.clone()]);
        assert_eq!(rename_holders(&mut papers, &before, &local, &["Alex".to_string()], &lea, "Léa M."), 2);
        let holders: Vec<&str> = papers.iter().map(|p| p.holder.as_str()).collect();
        assert_eq!(holders, ["Léa M.", "Alex, Léa M.", "Léana", "Lea M.", ""], "a tied paper whose text named nobody keeps it; another name stays");
    }

    #[test]
    fn agendas_name_their_persons_by_key_then_by_name_and_follow_a_new_name() {
        use crate::agendas::{Agenda, Said};
        let mut persons = Persons::default();
        let lea = persons.put(Person { name: "Léa".into(), relation: "child".into(), ..Person::default() });
        let sam = persons.put(Person { name: "Sam".into(), relation: "other-parent".into(), agents: true, ..Person::default() });
        let text = |t: &str| (!t.is_empty()).then(|| t.to_string());
        let said = |name: &str, person: &str, parent: &str, parent_person: &str| Said { whose: text("child"), name: text(name), person: text(person), parent: text(parent), parent_person: text(parent_person), ..Said::default() };
        let calendars: BTreeMap<String, Said> = [
            ("a/school".to_string(), said("LEA", "", "sam", "")),
            ("a/sport".to_string(), said("Léa old", &lea, "Samuel", &sam)),
            ("a/tom".to_string(), said("Tom", "", "", "")),
        ]
        .into();
        assert_eq!(persons.of_agenda(&calendars["a/school"], Relation::Child).map(|p| p.id.clone()), Some(lea.clone()), "by name, case and accents aside");
        assert_eq!(persons.of_agenda(&calendars["a/sport"], Relation::Child).map(|p| p.id.clone()), Some(lea.clone()), "by its key, whatever its name says");
        assert_eq!(persons.parent_of_agenda(&calendars["a/sport"]).map(|p| p.id.clone()), Some(sam.clone()));
        assert!(persons.of_agenda(&calendars["a/tom"], Relation::Child).is_none());
        // Shown by the person's name; one group for the two agendas of one child.
        let collection = |id: &str| crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "a".into(), id: id.into(), dir: PathBuf::from(format!("/nowhere/a/{id}")), name: id.into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let agenda = |id: &str| Agenda::of(&collection(id), &calendars[&format!("a/{id}")], &crate::config::Config::default(), false, &|| true).with_persons(&persons);
        let (school, sport, tom) = (agenda("school"), agenda("sport"), agenda("tom"));
        assert_eq!((school.person.as_str(), sport.person.as_str(), sport.parent.as_str()), ("Léa", "Léa", "Sam"));
        assert_eq!(school.group(), sport.group());
        assert_eq!(tom.group().1, "tom");
        // A child closed to agents: both agendas kept; one naming nobody too; an opened person's not.
        let kept = persons.closed_agendas(&[school.clone(), sport.clone(), tom.clone()]);
        assert_eq!(kept.into_iter().collect::<Vec<_>>(), ["a/school", "a/sport", "a/tom"]);
        persons.get_mut(&lea).unwrap().agents = true;
        assert_eq!(persons.closed_agendas(&[school, sport, tom]).into_iter().collect::<Vec<_>>(), ["a/tom"]);
        // A new name, written where the old one stood for them.
        let mut renamed = renamed_agendas(&calendars, &persons, &lea, "Léa M.");
        renamed.sort();
        assert_eq!(renamed, [("a/school".to_string(), "name", "Léa M.".to_string()), ("a/sport".to_string(), "name", "Léa M.".to_string())]);
        assert_eq!(renamed_agendas(&calendars, &persons, &sam, "Samuel"), [("a/school".to_string(), "parent", "Samuel".to_string())], "the agenda saying Samuel already keeps it");
    }

    /// R65-2: an agenda keyed to a partner kept from agents, the partner
    /// deleted, then a new partner of the same name made and opened: the
    /// agenda names nobody and stays kept, health included; never given to
    /// the namesake by its name. A child's agenda keyed to a deleted other
    /// parent gets no namesake as its other parent either. An agenda with no
    /// key still finds its person by name, and a key whose person arrives
    /// later reads them once they are here.
    #[test]
    fn a_deleted_person_s_kept_agenda_stays_kept_from_a_later_namesake() {
        use crate::agendas::{Agenda, Said};
        let mut persons = Persons::default();
        let first = persons.put(Person { name: "Sam".into(), relation: "partner".into(), ..Person::default() });
        let parent = persons.put(Person { name: "Alex".into(), relation: "other-parent".into(), ..Person::default() });
        let some = |t: &str| (!t.is_empty()).then(|| t.to_string());
        let calendars: BTreeMap<String, Said> = [
            ("a/sam".to_string(), Said { whose: some("partner"), name: some("Sam"), person: some(&first), ..Said::default() }),
            ("a/kid".to_string(), Said { whose: some("child"), name: some("Noa"), parent: some("Alex"), parent_person: some(&parent), ..Said::default() }),
            ("a/plain".to_string(), Said { whose: some("partner"), name: some("Sam"), ..Said::default() }),
            ("a/later".to_string(), Said { whose: some("partner"), name: some("Sam"), person: some("p-later"), ..Said::default() }),
        ]
        .into();
        let collection = |id: &str| crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "a".into(), id: id.into(), dir: PathBuf::from(format!("/nowhere/a/{id}")), name: id.into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let agendas = |persons: &Persons| -> Vec<Agenda> { calendars.keys().map(|place| Agenda::of(&collection(&place[2..]), &calendars[place], &crate::config::Config::default(), false, &|| true).with_persons(persons)).collect() };
        let kept = |persons: &Persons| persons.closed_agendas(&agendas(persons));
        assert!(kept(&persons).contains("a/sam"), "kept while the partner is closed");
        // Deleted: their names said to be no person, as a Delete does.
        persons.remove(&first);
        persons.remove(&parent);
        persons.not_persons.extend(["Sam".to_string(), "Alex".to_string()]);
        assert!(kept(&persons).contains("a/sam"));
        // A new partner « Sam » and a new other parent « Alex » made by hand, opened, health too.
        persons.a_person_again(&["Sam".to_string(), "Alex".to_string()]);
        let second = persons.put(Person { name: "Sam".into(), relation: "partner".into(), agents: true, agents_health: true, ..Person::default() });
        let alex = persons.put(Person { name: "Alex".into(), relation: "other-parent".into(), agents: true, ..Person::default() });
        assert!(persons.of_agenda(&calendars["a/sam"], Relation::Partner).is_none(), "a key naming nobody gives nobody");
        assert!(persons.parent_of_agenda(&calendars["a/kid"]).is_none(), "the same for a child's other parent");
        let read = agendas(&persons);
        let sam = read.iter().find(|a| a.id == "a/sam").unwrap();
        assert_eq!(sam.person_id, "", "never the namesake's");
        assert_eq!(read.iter().find(|a| a.id == "a/kid").unwrap().parent_person, "");
        assert!(persons.closed_agendas(&read).contains("a/sam"), "still kept from agents");
        assert!(persons.health_kept_agendas(&read).contains("a/sam"), "its health too");
        // No key: found by name, as before; opened.
        assert_eq!(persons.of_agenda(&calendars["a/plain"], Relation::Partner).map(|p| p.id.clone()), Some(second.clone()));
        assert!(!persons.closed_agendas(&read).contains("a/plain"));
        assert!(!persons.health_kept_agendas(&read).contains("a/plain"));
        assert_eq!(persons.parent_of_agenda(&Said { whose: some("child"), name: some("Noa"), parent: some("Alex"), ..Said::default() }).map(|p| p.id.clone()), Some(alex));
        // A key whose person has not arrived yet: kept until they arrive, then theirs.
        assert!(kept(&persons).contains("a/later"));
        persons.put(Person { id: "p-later".into(), name: "Sam B.".into(), relation: "partner".into(), agents: true, ..Person::default() });
        assert!(!kept(&persons).contains("a/later"), "arrived and opened");
        assert!(kept(&persons).contains("a/sam"));
    }

    #[test]
    fn letters_go_to_whom_their_block_names_and_persons_join_or_go() {
        let mut persons = Persons::default();
        let lea = persons.put(Person { name: "Léa".into(), full_name: "Léa Martin".into(), relation: "child".into(), born: Some(day("2010-01-15")), ..Person::default() });
        let lea_m = persons.put(Person { name: "Léa M.".into(), relation: "child".into(), cards: vec!["c-lea".into()], ..Person::default() });
        let odile = persons.put(Person { name: "Odile".into(), relation: "parent".into(), agents: true, ..Person::default() });
        let own = vec!["Alex Durand".to_string()];
        assert_eq!(persons.addressed("MARTIN Léa", &own), [lea.clone()], "the full name's words in any order");
        assert_eq!(persons.addressed("Alex et Odile Durand", &own), [ME.to_string(), odile.clone()]);
        assert!(persons.addressed("Banque des Berges", &own).is_empty());
        assert_eq!(persons.addressed("Anne PETIT / Léa MARTIN", &own), [lea.clone()]);
        assert_eq!(persons.addressed("MARTIN / Léa", &own), [lea.clone()], "a stroke in the scanned name itself");
        let mut local = LocalLinks::default();
        assert_eq!(persons.letter_for("l1", "Léa MARTIN", &local, &own), [lea.clone()]);
        assert!(tie_letter(&mut local, "l1", &[odile.clone()]));
        assert_eq!(persons.letter_for("l1", "Léa MARTIN", &local, &own), [odile.clone()], "its ties win");
        let kept = persons.kept_letters(&[("l1".into(), "Léa MARTIN".into()), ("l2".into(), "Léa MARTIN".into())], &local, &own);
        assert_eq!(kept.into_iter().collect::<Vec<_>>(), ["sioul:letter/l2"], "Odile opened; Léa closed");
        // Hand-over lines: 16 then 18, each once.
        assert_eq!(persons.handover(&lea, day("2026-01-14")), None);
        assert_eq!(persons.handover(&lea, day("2026-01-15")), Some(16));
        persons.get_mut(&lea).unwrap().handed = 16;
        assert_eq!(persons.handover(&lea, day("2027-06-01")), None);
        assert_eq!(persons.handover(&lea, day("2028-01-15")), Some(18));
        assert_eq!(persons.handover(&odile, day("2028-01-15")), None, "a child's alone");
        // Same as…: Léa M. into Léa, its card and its ties moved.
        tie_paper(&mut local, "card", &[lea_m.clone()]);
        assert!(persons.join(&lea, &lea_m) && retie(&mut local, &lea_m, &lea));
        assert!(persons.get(&lea_m).is_none() && persons.get(&lea).unwrap().cards == ["c-lea"]);
        assert_eq!(tied_persons(&local, "card"), [lea.clone()]);
        // This is not a person: gone, its name kept as no person's, its ties taken out.
        let bank = persons.put(Person { name: "Banque".into(), ..Person::default() });
        tie_paper(&mut local, "rib", &[bank.clone()]);
        assert!(persons.not_a_person_now(&bank) && retie(&mut local, &bank, ""));
        assert!(persons.not_a_person("banque") && tied_persons(&local, "rib").is_empty());
        let mut again = persons.clone();
        again.names_read = 0;
        again.read_names(&BTreeMap::new(), &[paper("rib", "Banque")], &own);
        assert!(!again.persons.iter().any(|p| p.named("Banque")), "never made again from its text");
    }

    /// What was kept from agents for a person stays kept once their record is gone (a Delete
    /// leaves their ties and puts their names among `not_persons`; review 62 R62-2): a letter
    /// tied to them, a letter with no tie whose block names them, and a paper tied to them with
    /// no holder text stay kept; your own letter, a letter tied to you and an open person's
    /// paper stay given.
    #[test]
    fn what_was_kept_for_a_person_stays_kept_once_they_are_gone() {
        let mut persons = Persons::default();
        let noe = persons.put(Person { name: "Noé".into(), full_name: "Noé Durand".into(), relation: "child".into(), ..Person::default() });
        let odile = persons.put(Person { name: "Odile".into(), relation: "parent".into(), agents: true, ..Person::default() });
        let own = vec!["Alix Martin".to_string()];
        let mut local = LocalLinks::default();
        assert!(tie_letter(&mut local, "l-tied", &[noe.clone()]));
        assert!(tie_letter(&mut local, "l-mine", &[ME.to_string()]));
        tie_paper(&mut local, "p-tied", &[noe.clone()]);
        tie_paper(&mut local, "p-odile", &[odile.clone()]);
        let letters: Vec<(String, String)> = [("l-tied", "Mme Odile Durand"), ("l-block", "Noé DURAND"), ("l-mine", "Noé DURAND"), ("l-own", "Alix MARTIN")].iter().map(|(i, a)| (i.to_string(), a.to_string())).collect();
        let papers = [paper("p-tied", ""), paper("p-odile", "")];
        let letters_kept = |p: &Persons, local: &LocalLinks| p.kept_letters(&letters, local, &own).into_iter().map(|u| links::id_of(&u)).collect::<Vec<_>>();
        let papers_kept = |p: &Persons, local: &LocalLinks| p.kept_from_agents(&papers, local, &own, true).into_iter().filter(|u| u.starts_with("sioul:paper/")).map(|u| links::id_of(&u)).collect::<Vec<_>>();
        assert_eq!(letters_kept(&persons, &local), ["l-block", "l-tied"], "while here: closed");
        assert_eq!(papers_kept(&persons, &local), ["p-tied"]);
        // Their Delete (`personcard::remove_now`): their record alone, noted as gone, their names among those that are no person.
        let gone = persons.get(&noe).cloned().unwrap();
        assert!(persons.remove(&noe));
        persons.note_gone(&gone);
        persons.not_persons.extend([gone.name.clone(), gone.full_name.clone()]);
        assert!(persons.gone(&noe) && !persons.gone(ME) && !persons.gone(&odile));
        assert_eq!(letters_kept(&persons, &local), ["l-block", "l-tied"], "still kept once gone");
        assert_eq!(papers_kept(&persons, &local), ["p-tied"], "a paper tied to them with no holder text still kept");
        // Their record arriving again (another device's Undo): their own switch decides, as before.
        persons.put(Person { agents: true, ..gone });
        persons.a_person_again(&["Noé".into(), "Noé Durand".into()]);
        assert!(letters_kept(&persons, &local).is_empty() && papers_kept(&persons, &local).is_empty(), "opened: given");
    }

    /// R64-2: once gone, what was theirs reaches agents as their record says
    /// (`[gone.<id>]`), never by the names that are no person: a name said to
    /// be no person (« Banque ») hides no letter, nor do its words in your own
    /// address block; a deleted person who was open keeps their letters and
    /// papers given, their health paper as their health switch said; one who
    /// was closed keeps them kept; an id with no record here (not arrived yet)
    /// stays kept; an other parent's name never kept a block, gone or not; « Remove… »
    /// made yours leaves no record, so a block naming them is given.
    #[test]
    fn a_gone_record_keeps_what_was_kept_and_gives_what_was_given() {
        let mut persons = Persons::default();
        let kim = persons.put(Person { name: "Kim".into(), full_name: "Kim Arnaud".into(), relation: "kin".into(), agents: true, agents_health: true, ..Person::default() });
        let ruth = persons.put(Person { name: "Ruth".into(), relation: "kin".into(), agents: true, ..Person::default() });
        let noe = persons.put(Person { name: "Noé".into(), full_name: "Noé Durand".into(), relation: "child".into(), ..Person::default() });
        let sam = persons.put(Person { name: "Sam".into(), full_name: "Sam Pelletier".into(), relation: "other-parent".into(), ..Person::default() });
        let pia = persons.put(Person { name: "Pia".into(), relation: "kin".into(), ..Person::default() });
        persons.not_persons = vec!["Banque".into(), "Martin".into()];
        let own = vec!["Alix Martin".to_string()];
        let mut local = LocalLinks::default();
        for (letter, who) in [("l-kim", &kim), ("l-noe", &noe), ("l-later", &"p-not-yet".to_string())] {
            assert!(tie_letter(&mut local, letter, std::slice::from_ref(who)));
        }
        assert!(tie_letter(&mut local, "l-two", &[kim.clone(), noe.clone()]));
        tie_paper(&mut local, "p-kim", &[kim.clone()]);
        tie_paper(&mut local, "h-kim", &[kim.clone()]);
        tie_paper(&mut local, "h-ruth", &[ruth.clone()]);
        tie_paper(&mut local, "p-later", &["p-not-yet".to_string()]);
        let letters: Vec<(String, String)> = [
            ("l-bank", "Banque des Berges, service clients"),
            ("l-own", "Mme Alix MARTIN"),
            ("l-kim", "Kim Arnaud"),
            ("l-kim-block", "M. Kim ARNAUD"),
            ("l-noe", "Noé Durand"),
            ("l-noe-block", "Noé DURAND"),
            ("l-two", ""),
            ("l-later", ""),
            ("l-sam-block", "M. Sam Pelletier"),
            ("l-pia-block", "Pia"),
        ]
        .iter()
        .map(|(i, a)| (i.to_string(), a.to_string()))
        .collect();
        let health = |id: &str| Paper { kind: crate::papers::Kind::HealthCard, ..paper(id, "") };
        let papers = [paper("p-kim", ""), health("h-kim"), health("h-ruth"), paper("p-later", "")];
        let letters_kept = |p: &Persons| p.kept_letters(&letters, &local, &own).into_iter().map(|u| links::id_of(&u)).collect::<Vec<_>>();
        let papers_kept = |p: &Persons| p.kept_from_agents(&papers, &local, &own, true).into_iter().filter(|u| u.starts_with("sioul:paper/")).map(|u| links::id_of(&u)).collect::<Vec<_>>();
        let while_here = (letters_kept(&persons), papers_kept(&persons));
        assert_eq!(while_here.0, ["l-later", "l-noe", "l-noe-block", "l-pia-block", "l-two"], "a name that is no person, in a bank's block or yours, hides nothing; an other parent's name keeps no block");
        assert_eq!(while_here.1, ["h-ruth", "p-later"], "Ruth's health is closed; an id with no record kept");
        // Kim (open), Noé (closed) and Sam (other parent, closed) deleted, as `personcard::remove_now` does.
        for id in [&kim, &noe, &sam] {
            let gone = persons.get(id).cloned().unwrap();
            assert!(persons.remove(id));
            persons.note_gone(&gone);
            persons.not_persons.extend([gone.name.clone(), gone.full_name.clone()]);
        }
        // Ruth deleted too, with health closed.
        let gone = persons.get(&ruth).cloned().unwrap();
        persons.remove(&ruth);
        persons.note_gone(&gone);
        // Pia removed by « Remove… » made yours: no record.
        assert!(persons.take_out(&pia).is_some());
        assert_eq!(letters_kept(&persons), ["l-later", "l-noe", "l-noe-block", "l-two"], "as while they were here; Pia's block given, made yours");
        assert_eq!(papers_kept(&persons), ["h-ruth", "p-later"], "Kim's papers given, health too; Ruth's health paper kept");
        // No record yet (another device's Delete, its record still on its way): kept.
        persons.gone_records.remove(&kim);
        assert_eq!(letters_kept(&persons), ["l-kim", "l-later", "l-noe", "l-noe-block", "l-two"]);
        assert_eq!(papers_kept(&persons), ["h-kim", "h-ruth", "p-kim", "p-later"]);
    }

    /// `[gone.<id>]` (format 5) read and written back: each record's fields,
    /// what a later version adds to one kept; an entry that does not read
    /// as a record kept as it is and read as no record (kept from agents).
    #[test]
    fn a_gone_record_is_read_leniently_and_written_back() {
        let dir = scratch("gone");
        let path = dir.join(FILE);
        std::fs::write(&path, "format = 4\n\n[gone]\np-odd = \"not a table\"\n\n[gone.p-noe]\nname = \"Noé\"\nfull_name = \"Noé Durand\"\nrelation = \"child\"\nagents = false\nlater = 3\n\n[gone.p-kim]\nname = \"Kim\"\nagents = true\nagents_health = true\n\n[gone.p-wrong]\nagents = \"yes\"\n").unwrap();
        let read = Persons::read(&path).unwrap();
        let noe = &read.gone_records["p-noe"];
        assert_eq!((noe.name.as_str(), noe.full_name.as_str(), noe.relation.as_str(), noe.agents, noe.other.get("later").and_then(|v| v.as_integer())), ("Noé", "Noé Durand", "child", false, Some(3)));
        assert!(read.gone_records["p-kim"].agents && read.gone_records["p-kim"].agents_health);
        assert!(!read.gone_records.contains_key("p-odd") && !read.gone_records.contains_key("p-wrong"), "{:?}", read.gone_records);
        assert!(read.gone_unread.contains_key("p-odd") && read.gone_unread.contains_key("p-wrong"));
        assert!(!read.tie_open("p-wrong") && read.tie_open("p-kim") && !read.tie_open("p-noe"));
        read.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("format = {FORMAT}")) && written.contains("later = 3") && written.contains("p-odd = \"not a table\""), "{written}");
        let again = Persons::read(&path).unwrap();
        assert_eq!((again.gone_records.clone(), again.gone_unread.clone()), (read.gone_records.clone(), read.gone_unread.clone()), "{written}");
        // A Delete's note: written with both switches, read back the same.
        let mut store = again;
        let lea = store.put(Person { name: "Léa".into(), relation: "child".into(), agents: true, ..Person::default() });
        let gone = store.get(&lea).cloned().unwrap();
        store.remove(&lea);
        store.note_gone(&gone);
        store.note_gone(&store.me());
        assert!(!store.gone_records.contains_key(ME), "you never go");
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("[gone.{lea}]")) && written.contains("agents_health = false"), "{written}");
        assert_eq!(Persons::read(&path).unwrap().gone_records[&lea], Gone::of(&gone));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R67-1: a close made on another device after a person's Delete here,
    /// before the two met, leaves their table holding `agents = false` alone
    /// (the later act wins its entry). It reads as nobody and closes their
    /// record, their health too: their tied letter, a block naming them and
    /// their tied paper stay kept, and the record is written back closed. A
    /// table the Delete's own sharing left empty says nothing, and an open
    /// record stays open.
    #[test]
    fn a_close_made_elsewhere_after_a_delete_closes_their_record() {
        let dir = scratch("closed-since");
        let path = dir.join(FILE);
        let text = "format = 5\n\n[person.p-noe]\nagents = false\n\n[person.p-kim]\n\n[gone.p-noe]\nname = \"Noé\"\nfull_name = \"Noé Durand\"\nrelation = \"child\"\nagents = true\nagents_health = true\n\n[gone.p-kim]\nname = \"Kim\"\nrelation = \"kin\"\nagents = true\nagents_health = true\n";
        std::fs::write(&path, text).unwrap();
        let read = Persons::read(&path).unwrap();
        assert!(read.persons.is_empty(), "both tables read as nobody: {:?}", read.persons);
        let (noe, kim) = (&read.gone_records["p-noe"], &read.gone_records["p-kim"]);
        assert_eq!((noe.agents, noe.agents_health, kim.agents, kim.agents_health), (false, false, true, true), "the later close wins; an empty table closes nothing");
        assert!(!read.tie_open("p-noe") && !read.tie_health_open("p-noe", true));
        assert!(read.tie_open("p-kim") && read.tie_health_open("p-kim", true));
        let own = vec!["Alix Martin".to_string()];
        let mut local = LocalLinks::default();
        assert!(tie_letter(&mut local, "l-noe", &["p-noe".to_string()]));
        assert!(tie_letter(&mut local, "l-kim", &["p-kim".to_string()]));
        tie_paper(&mut local, "pa-noe", &["p-noe".to_string()]);
        tie_paper(&mut local, "h-kim", &["p-kim".to_string()]);
        let letters: Vec<(String, String)> = [("l-noe", ""), ("l-noe-block", "Noé DURAND"), ("l-kim", ""), ("l-kim-block", "Kim")].iter().map(|(i, a)| (i.to_string(), a.to_string())).collect();
        let papers = [paper("pa-noe", ""), Paper { kind: crate::papers::Kind::HealthCard, ..paper("h-kim", "") }];
        let letters_kept = |p: &Persons| p.kept_letters(&letters, &local, &own).into_iter().map(|u| links::id_of(&u)).collect::<Vec<_>>();
        let papers_kept = |p: &Persons| p.kept_from_agents(&papers, &local, &own, true).into_iter().filter(|u| u.starts_with("sioul:paper/")).map(|u| links::id_of(&u)).collect::<Vec<_>>();
        assert_eq!(letters_kept(&read), ["l-noe", "l-noe-block"], "closed since: kept; Kim's given");
        assert_eq!(papers_kept(&read), ["pa-noe"], "Kim's health paper given, by the record's switches");
        // Written back: the leftover tables gone, the record closed, read back the same.
        read.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("[person."), "{written}");
        let again = Persons::read(&path).unwrap();
        assert_eq!(again.gone_records, read.gone_records, "{written}");
        assert_eq!(letters_kept(&again), ["l-noe", "l-noe-block"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R69-1: after a Delete here, what the sharing brings back of them from
    /// another device that had not heard of it (an open, a phone changed,
    /// each dated after the Delete by that device's look) leaves a table
    /// without its name beside their record. It is never a person: no blank
    /// person shows, a leftover `agents = true` never opens their closed
    /// record, and what was kept for them stays kept; one saying
    /// `agents = false` beside a phone still closes an open record. A table
    /// with its name beside a record (put back elsewhere) is a person.
    #[test]
    fn a_leftover_after_a_delete_never_brings_them_back() {
        let dir = scratch("left-after-delete");
        let path = dir.join(FILE);
        let mut store = Persons::default();
        let noe = store.put(Person { id: "p-noe".into(), name: "Noé".into(), full_name: "Noé Durand".into(), relation: "child".into(), ..Person::default() });
        let kim = store.put(Person { id: "p-kim".into(), name: "Kim".into(), relation: "kin".into(), agents: true, agents_health: true, ..Person::default() });
        let sam = store.put(Person { id: "p-sam".into(), name: "Sam".into(), relation: "kin".into(), ..Person::default() });
        store.save(&path).unwrap();
        // The Delete here: their records alone, Noé's closed, Kim's open.
        let mut store = Persons::read(&path).unwrap();
        for id in [&noe, &kim, &sam] {
            let gone = store.get(id).cloned().unwrap();
            store.remove(id);
            store.note_gone(&gone);
        }
        store.save(&path).unwrap();
        // The sharing writes the phone's later entries into the file: Noé
        // opened there, Kim closed there with a phone changed, Sam put back.
        let mut table: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        let left: toml::Table = "[p-noe]\nagents = true\n\n[p-kim]\nagents = false\n\n[p-kim.phones.m]\nvalue = \"06 00 00 00 01\"\n\n[p-sam]\nname = \"Sam\"\nrelation = \"kin\"\nagents = false\n".parse().unwrap();
        table.insert("person".into(), toml::Value::Table(left));
        std::fs::write(&path, toml::to_string(&table).unwrap()).unwrap();
        let read = Persons::read(&path).unwrap();
        assert_eq!(read.persons.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p-sam"], "no blank person for Noé nor Kim: {:?}", read.persons);
        let (inside, others) = read.household(day("2026-12-26"));
        assert!(inside.iter().chain(others.iter()).all(|p| !p.name.trim().is_empty()), "no blank chip in the household");
        let (noe_r, kim_r) = (&read.gone_records[&noe], &read.gone_records[&kim]);
        assert_eq!((noe_r.agents, noe_r.agents_health), (false, false), "a leftover open never opens their record");
        assert_eq!((kim_r.agents, kim_r.agents_health), (false, false), "a leftover close beside a phone closes it");
        assert!(!read.tie_open(&noe) && !read.tie_health_open(&noe, true));
        assert!(!read.tie_open(&kim));
        let own = vec!["Alix Martin".to_string()];
        let mut local = LocalLinks::default();
        assert!(tie_letter(&mut local, "l-noe", std::slice::from_ref(&noe)));
        tie_paper(&mut local, "pa-noe", std::slice::from_ref(&noe));
        let letters: Vec<(String, String)> = [("l-noe", ""), ("l-noe-block", "Noé DURAND"), ("l-other", "Banque des Berges")].iter().map(|(i, a)| (i.to_string(), a.to_string())).collect();
        let papers = [paper("pa-noe", "")];
        let letters_kept = |p: &Persons| p.kept_letters(&letters, &local, &own).into_iter().map(|u| links::id_of(&u)).collect::<Vec<_>>();
        let papers_kept = |p: &Persons| p.kept_from_agents(&papers, &local, &own, true).into_iter().filter(|u| u.starts_with("sioul:paper/")).map(|u| links::id_of(&u)).collect::<Vec<_>>();
        assert_eq!(letters_kept(&read), ["l-noe", "l-noe-block"], "Noé's tied letter and the block naming them stay kept");
        assert_eq!(papers_kept(&read), ["pa-noe"]);
        // Written back: the leftovers gone, the records as read, nobody back.
        read.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("[person.p-noe]") && !written.contains("[person.p-kim"), "{written}");
        let again = Persons::read(&path).unwrap();
        assert_eq!(again.gone_records, read.gone_records, "{written}");
        assert_eq!(again.persons.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p-sam"]);
        assert_eq!(letters_kept(&again), ["l-noe", "l-noe-block"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R67-5: a `gone` that is no table (a later version's shape, a hand's
    /// edit) leaves the store readable: no record is read from it, what is
    /// tied to someone not here stays kept, and it is written back as it
    /// was, until a Delete here writes its record in its place.
    #[test]
    fn a_gone_of_another_shape_keeps_the_store_readable() {
        let dir = scratch("gone-shape");
        let path = dir.join(FILE);
        std::fs::write(&path, "format = 6\ngone = [\"p-noe\", \"p-kim\"]\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = true\n").unwrap();
        let read = Persons::read(&path).expect("a gone of another shape is no reason to lose the store");
        assert!(!read.lost && read.get("p-lea").is_some());
        assert!(read.gone_records.is_empty() && read.gone_unread.is_empty());
        assert!(read.other.get("gone").is_some_and(|v| v.is_array()), "{:?}", read.other);
        assert!(!read.tie_open("p-noe"), "no record: kept");
        read.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        let table: toml::Table = written.parse().unwrap();
        assert_eq!(table.get("gone"), Some(&toml::Value::Array(vec!["p-noe".into(), "p-kim".into()])), "written back as it was: {written}");
        let mut store = Persons::read(&path).unwrap();
        assert_eq!(store.other, read.other, "read back the same");
        // A Delete here: its record takes the place of the value it could not read.
        let lea = store.get("p-lea").cloned().unwrap();
        store.remove("p-lea");
        store.note_gone(&lea);
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        let after = Persons::read(&path).unwrap();
        assert_eq!(after.gone_records["p-lea"], Gone::of(&lea), "{written}");
        assert!(!after.other.contains_key("gone"), "{written}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R67-8: a store holding `[gone.<id>]`, read and written back by the
    /// reading of Sioul 0.6.0 (format 4's `File`: the tables it knows, the
    /// rest in `other`), reads here with the same records, an unread entry
    /// and a closed record included, while 0.6.0's own change of a person
    /// stays.
    #[test]
    fn a_gone_record_survives_an_older_sioul() {
        let dir = scratch("gone-older");
        let path = dir.join(FILE);
        let mut store = Persons::default();
        let lea = store.put(Person { name: "Léa".into(), relation: "child".into(), agents: true, ..Person::default() });
        let noe = store.put(Person { name: "Noé".into(), full_name: "Noé Durand".into(), relation: "child".into(), ..Person::default() });
        let kim = store.put(Person { name: "Kim".into(), relation: "kin".into(), agents: true, agents_health: true, ..Person::default() });
        for id in [&noe, &kim] {
            let gone = store.get(id).cloned().unwrap();
            store.remove(id);
            store.note_gone(&gone);
        }
        store.gone_unread.insert("p-odd".into(), toml::Value::String("not a table".into()));
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        let here = Persons::read(&path).unwrap();
        // 0.6.0's `File` (ce11600f1): no `gone`, everything it does not know kept in `other`.
        #[derive(Serialize, Deserialize)]
        struct OlderFile {
            #[serde(default)]
            format: u32,
            #[serde(default, skip_serializing_if = "is_zero")]
            names_read: u32,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            not_persons: Vec<String>,
            #[serde(default, skip_serializing_if = "is_zero")]
            circle_told: u32,
            #[serde(default, rename = "person", skip_serializing_if = "BTreeMap::is_empty")]
            persons: BTreeMap<String, Person>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            me: Option<Person>,
            #[serde(flatten)]
            other: toml::Table,
        }
        let mut older: OlderFile = toml::from_str(&written).unwrap();
        assert!(older.other.contains_key("gone"), "kept whole by 0.6.0: {:?}", older.other.keys().collect::<Vec<_>>());
        older.persons.get_mut(&lea).unwrap().full_name = "Léa Martin".into();
        older.format = older.format.max(4);
        std::fs::write(&path, toml::to_string(&older).unwrap()).unwrap();
        let back = Persons::read(&path).unwrap();
        assert_eq!(back.format, FORMAT, "0.6.0 writes the format it read when higher");
        assert_eq!((back.gone_records.clone(), back.gone_unread.clone()), (here.gone_records.clone(), here.gone_unread.clone()));
        assert!(!back.gone_records[&noe].agents && back.gone_records[&kim].agents_health);
        assert_eq!(back.get(&lea).map(|p| p.full_name.as_str()), Some("Léa Martin"), "0.6.0's change kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_site_is_opened_for_one_person() {
        let mut local = LocalLinks::default();
        assert!(tie_site(&mut local, "ameli-odile", "p-odile"));
        assert!(tie_site(&mut local, "caf", "p-odile"));
        assert_eq!(site_for(&local, "ameli-odile").as_deref(), Some("p-odile"));
        assert!(tie_site(&mut local, "ameli-odile", "p-sam"), "one person at a time");
        assert_eq!((site_for(&local, "ameli-odile").as_deref(), sites_for(&local, "p-odile")), (Some("p-sam"), vec!["caf".to_string()]));
        assert!(tie_site(&mut local, "caf", "") && sites_for(&local, "p-odile").is_empty());
        assert!(!tie_site(&mut local, "caf", ""), "nothing to take out");
    }

    #[test]
    fn agents_get_open_persons_papers_and_never_others_health() {
        let mut persons = Persons::default();
        let lea = persons.put(Person { name: "Léa".into(), relation: "child".into(), ..Person::default() });
        let odile = persons.put(Person { name: "Odile".into(), relation: "parent".into(), agents: true, ..Person::default() });
        let health = |id: &str, holder: &str| Paper { kind: crate::papers::Kind::HealthCard, ..paper(id, holder) };
        let papers = [paper("mine", ""), paper("lea-id", "Léa"), paper("odile-id", "Odile"), health("my-card", ""), health("odile-card", "Odile"), paper("joint", "Odile, Léa"), paper("stranger", "Someone")];
        let kept = persons.kept_from_agents(&papers, &LocalLinks::default(), &[], true);
        let papers_kept: Vec<String> = kept.iter().filter(|u| u.starts_with("sioul:paper/")).map(|u| links::id_of(u)).collect();
        assert_eq!(papers_kept, ["joint", "lea-id", "odile-card", "stranger"]);
        assert!(kept.contains(&uri(&lea)) && !kept.contains(&uri(&odile)) && !kept.contains(&uri(ME)));
    }

    /// A letter's head with two addresses: the household's block is whom it is for, a person kept
    /// from agents here or gone included; a store that does not read keeps both names, so that
    /// the letter is kept from agents once it reads again.
    #[test]
    fn a_letter_read_names_the_household_s_block() {
        let dir = std::env::temp_dir().join(format!("sioul-letter-addressee-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        let config = crate::config::Config::default();
        let text = ["Madame Anne DURAND", "12 rue Haute", "99100 VALBOURG"].iter().zip(["Léa MARTIN", "3 rue des Exemples", "99200 MONTFICTIF"]).map(|(a, b)| format!("{a:<50}{b}")).collect::<Vec<_>>().join("\n");
        let addressee = || letter_addressee(&text, &path, &config, &[]);
        assert_eq!(addressee(), crate::letters::addressee_of(&text), "nobody yet: the rule as it is");
        let mut store = Persons { names_read: NAMES_READ, ..Persons::default() };
        let lea = store.put(Person { name: "Léa".into(), full_name: "Léa Martin".into(), relation: "child".into(), agents: false, ..Person::default() });
        let kept = |store: &Persons, addressee: &str| !store.kept_letters(&[("one".into(), addressee.into())], &LocalLinks::default(), &[]).is_empty();
        std::fs::write(&path, toml::to_string(&store).unwrap()).unwrap();
        assert_eq!(addressee(), "Léa MARTIN");
        assert!(kept(&store, &addressee()));
        // Gone while kept from agents: still theirs.
        let mut gone = store.clone();
        gone.gone_records.insert(lea.clone(), Gone::of(store.get(&lea).unwrap()));
        gone.persons.clear();
        std::fs::write(&path, toml::to_string(&gone).unwrap()).unwrap();
        assert_eq!(addressee(), "Léa MARTIN");
        assert!(kept(&gone, &addressee()));
        // The store does not read: both names, kept all the same.
        assert!(!household_unread(&path) && !household_unread(&dir.join("never-written.toml")));
        std::fs::write(&path, "persons = [broken").unwrap();
        assert!(household_unread(&path), "add_letter and update_letter refuse then");
        let both = addressee();
        assert!(both.contains("Anne DURAND") && both.contains("Léa MARTIN"), "{both}");
        assert!(kept(&store, &both));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "persons = [broken", "never written over");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A person's health reaches agents by their own switch (the owner's
    /// standing rule of 9 December 2026): kept while it is off, given once it
    /// is on and the person is open, kept while the person is closed whatever
    /// it says; a child's agenda follows the child's switches as anyone's.
    #[test]
    fn health_reaches_agents_by_the_person_s_own_switch() {
        use crate::agendas::{Agenda, Said, Whose};
        let mut persons = Persons::default();
        let odile = persons.put(Person { name: "Odile".into(), relation: "parent".into(), agents: true, ..Person::default() });
        let lea = persons.put(Person { name: "Léa".into(), relation: "child".into(), agents: true, agents_health: true, ..Person::default() });
        let sam = persons.put(Person { name: "Sam".into(), relation: "child".into(), agents: false, agents_health: true, ..Person::default() });
        let health = |id: &str, holder: &str| Paper { kind: crate::papers::Kind::HealthCard, ..paper(id, holder) };
        let papers = [health("odile-card", "Odile"), health("lea-card", "Léa"), health("sam-card", "Sam"), health("my-card", ""), health("both", "Odile, Léa")];
        let kept = persons.kept_from_agents(&papers, &LocalLinks::default(), &[], true);
        let papers_kept: Vec<String> = kept.iter().filter(|u| u.starts_with("sioul:paper/")).map(|u| links::id_of(u)).collect();
        assert_eq!(papers_kept, ["both", "odile-card", "sam-card"], "switch off, or closed: kept; open with health on: given");
        assert!(persons.health_open(&lea) && !persons.health_open(&odile) && !persons.health_open(&sam) && persons.health_open(ME));
        let agenda = |id: &str, whose: Whose, person: &str| {
            let collection = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "a".into(), id: id.trim_start_matches("a/").into(), dir: PathBuf::from(format!("/nowhere/{id}")), name: id.into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
            let mut made = Agenda::of(&collection, &Said::default(), &crate::config::Config::default(), false, &|| true);
            (made.id, made.whose, made.person_id) = (id.into(), whose, person.into());
            made
        };
        let agendas = [agenda("a/lea", Whose::Child, &lea), agenda("a/sam", Whose::Child, &sam), agenda("a/odile", Whose::Parent, &odile), agenda("a/nobody", Whose::Child, ""), agenda("a/mine", Whose::Yours, ""), agenda("a/club", Whose::Shared, "")];
        let health_kept: Vec<String> = persons.health_kept_agendas(&agendas).into_iter().collect();
        assert_eq!(health_kept, ["a/nobody", "a/odile", "a/sam"], "a child is no special case: the child's own switches decide");
        // Joined ("Same as…") with someone whose health was off: off, whichever is kept.
        let lea_m = persons.put(Person { name: "Léa M.".into(), relation: "child".into(), agents: true, ..Person::default() });
        assert!(persons.join(&lea, &lea_m));
        assert!(!persons.health_open(&lea) && persons.get(&lea).is_some_and(|p| p.agents), "health off once joined, open as before");
    }

    /// Format 2 adds `agents_health`: a format 1 file reads with it off and is
    /// written back as format 2 without it while off; a file of format 2 read
    /// by an older Sioul (a person as 0.1.0 reads it: the fields it knows,
    /// the rest kept in `other`) is written back with the switch unchanged.
    #[test]
    fn the_health_switch_reads_off_from_format_1_and_survives_an_older_sioul() {
        let dir = std::env::temp_dir().join(format!("sioul-persons-health-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        std::fs::write(&path, "format = 1\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = true\n").unwrap();
        let mut store = Persons::read(&path).unwrap();
        assert!(store.get("p-lea").is_some_and(|p| p.agents && !p.agents_health), "format 1: health off");
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("format = {FORMAT}")) && !written.contains("agents_health"), "{written}");
        store.get_mut("p-lea").unwrap().agents_health = true;
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("agents_health = true"), "{written}");
        // A person as an older Sioul reads it: the field it does not know kept as written.
        #[derive(Serialize, Deserialize)]
        struct Older {
            #[serde(default)]
            name: String,
            #[serde(default)]
            agents: bool,
            #[serde(flatten)]
            other: toml::Table,
        }
        #[derive(Serialize, Deserialize)]
        struct OlderFile {
            format: u32,
            person: BTreeMap<String, Older>,
        }
        let older: OlderFile = toml::from_str(&written).unwrap();
        let back = toml::to_string(&older).unwrap();
        assert!(Persons::from(toml::from_str::<File>(&back).unwrap()).get("p-lea").is_some_and(|p| p.agents && p.agents_health), "{back}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Your own health's switch in `[me]` (the owner's decision of 12
    /// December 2026): unsaid, it reads as `[mcp] open_unsaid` says (open on
    /// a profile from before, closed on a new one: rules-audit §4) from a
    /// file of format 2, which is written back with nothing added; said, it
    /// holds whatever is unsaid; turned off in Settings ▸ AI agents it is
    /// written `false`, read back closed, and keeps your health papers from
    /// agents; a file read and written back by an older Sioul (the tables it
    /// knows, the rest kept as written) keeps it; turned on again it is
    /// written `true`, so each change travels as a value.
    #[test]
    fn your_own_health_is_open_until_you_close_it_and_survives_an_older_sioul() {
        let dir = scratch("own-health");
        let path = dir.join(FILE);
        std::fs::write(&path, "format = 2\nnames_read = 1\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = true\nagents_health = true\n").unwrap();
        let mut store = Persons::read(&path).unwrap();
        assert!(store.own_health_open(true) && !store.own_health_open(false), "format 2, nothing said: as unsaid says");
        let card = Paper { kind: crate::papers::Kind::HealthCard, ..paper("my-card", "") };
        assert!(!store.kept_from_agents(std::slice::from_ref(&card), &LocalLinks::default(), &[], true).contains("sioul:paper/my-card"));
        assert!(store.kept_from_agents(std::slice::from_ref(&card), &LocalLinks::default(), &[], false).contains("sioul:paper/my-card"), "your own health closed: your health card kept");
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("format = {FORMAT}")) && !written.contains("[me]"), "nothing added: {written}");
        // Closed on your own page: written, read back closed, your health papers kept.
        assert!(store.set_own_health(false) && !store.set_own_health(false));
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("[me]") && written.contains("health_to_agents = false") && !written.contains("[person.me]"), "{written}");
        let again = Persons::read(&path).unwrap();
        assert!(!again.own_health_open(true) && !again.own_health_open(false) && again.health_open("p-lea") && again.persons.len() == 1, "Some(false) stays closed whatever is unsaid: {written}");
        // Your details edited on your own page (my-profile's form starts from `me()`): the switch stays as said.
        let mut edited = again.clone();
        let mut me = edited.me();
        me.usual_name = "Camille Demo".into();
        assert_eq!(edited.put(me), ME);
        assert!(!edited.own_health_open(true), "editing your details never reopens your health");
        // An older Sioul reads and writes the file: what it does not know comes back as written.
        #[derive(Serialize, Deserialize)]
        struct OlderFile {
            format: u32,
            #[serde(default)]
            person: BTreeMap<String, toml::Table>,
            #[serde(flatten)]
            other: toml::Table,
        }
        let older: OlderFile = toml::from_str(&written).unwrap();
        let back = toml::to_string(&older).unwrap();
        let through = Persons::from(toml::from_str::<File>(&back).unwrap());
        assert!(!through.own_health_open(true) && through.health_open("p-lea"), "{back}");
        // Opened again: written as said.
        let mut store = again;
        assert!(store.set_own_health(true));
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        let read = Persons::read(&path).unwrap();
        assert!(written.contains("health_to_agents = true") && read.own_health_open(true) && read.own_health_open(false), "Some(true) stays open whatever is unsaid: {written}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A store that does not read, or one this device wrote and then lost,
    /// keeps your own health closed (review S2 and S3 of 13 December 2026),
    /// your health card with it; never written, it is open, as nothing was
    /// said. The closed state is never written (S7): no automatic change
    /// (the window's first read of old texts, an agent's `update_profile`)
    /// writes over a lost store; only your own act on your health's switch
    /// starts the list again, written as you set it.
    /// A store written by another writer than this build's `save` (the sharing, an older Sioul)
    /// is witnessed once found sound at a start: lost later, it reads as lost, and no automatic
    /// writer writes nobody over everyone (review 13 R13-1). A store blank or unreadable is not.
    #[test]
    fn a_store_found_sound_at_start_is_witnessed_and_its_loss_read_as_lost() {
        let dir = scratch("witness-sound");
        let path = dir.join(FILE);
        assert!(!Persons::witness_sound(&path), "none there: nothing to witness");
        std::fs::write(&path, "").unwrap();
        assert!(!Persons::witness_sound(&path), "blank: not witnessed");
        std::fs::write(&path, "format = [").unwrap();
        assert!(!Persons::witness_sound(&path), "unreadable: not witnessed");
        std::fs::write(&path, "format = 4\n\n[me]\nhealth_to_agents = false\n").unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(!Persons::read(&path).unwrap().lost, "never witnessed: its loss reads as nobody (the old gap)");
        std::fs::write(&path, "format = 4\n\n[me]\nhealth_to_agents = false\n").unwrap();
        assert!(Persons::witness_sound(&path), "sound: witnessed");
        std::fs::remove_file(&path).unwrap();
        let lost = Persons::read(&path).unwrap();
        assert!(lost.lost && !lost.own_health_open(true), "lost: your health closed, never open");
        assert_eq!(change(&path, |p| p.read_names(&BTreeMap::new(), &[], &[])).err().as_deref(), Some(LOST), "the window's first read of names writes nothing");
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_lost_store_keeps_your_health_closed() {
        let dir = scratch("lost");
        let path = dir.join(FILE);
        assert!(own_health_open_in(&path, true) && Persons::load(&path).own_health_open(true), "never written: as unsaid says");
        assert!(!own_health_open_in(&path, false), "never written, a new profile: closed");
        Persons::default().save(&path).unwrap();
        assert!(own_health_open_in(&path, true), "written, nothing said: open");
        std::fs::remove_file(&path).unwrap();
        let lost = Persons::read(&path).unwrap();
        assert!(!own_health_open_in(&path, true) && !lost.own_health_open(true) && lost.persons.is_empty() && lost.lost, "lost: nobody, your health closed");
        assert_eq!(lost.me.health_to_agents, None, "the closed state is no word of yours");
        // The window's first read of old texts, an agent's change of your details: nothing written.
        let refused = change(&path, |p| p.read_names(&BTreeMap::new(), &[], &[]));
        assert_eq!(refused.err().as_deref(), Some(LOST));
        let refused = change(&path, |p| {
            let mut me = p.me();
            me.usual_name = "Camille Demo".into();
            p.put(me)
        });
        assert!(refused.is_err() && !path.exists(), "nothing written over a lost store");
        // The switch too, through `change`; and by hand while the sharing can bring it back:
        // nothing written, since a list with nobody would travel (review of 14 December 2026).
        assert!(change(&path, |p| p.set_own_health(false)).is_err() && !path.exists());
        assert_eq!(set_own_health_by_hand(&path, false, true).err().as_deref(), Some(LOST_SHARED));
        assert!(!path.exists(), "nothing written while the sharing can bring the list back");
        // When it cannot (no sharing, the settings part off, the store never opened: review F1 of
        // 22 December 2026), your own act starts a new list, written as you set it.
        assert_eq!(set_own_health_by_hand(&path, false, false), Ok(true));
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("health_to_agents = false") && !Persons::read(&path).unwrap().lost, "{written}");
        assert_eq!(set_own_health_by_hand(&path, true, true), Ok(true), "a store that reads: set whatever the sharing");
        assert!(own_health_open_in(&path, false));
        std::fs::write(&path, "").unwrap();
        assert!(!own_health_open_in(&path, true) && !Persons::load(&path).own_health_open(true), "emptied: closed");
        std::fs::write(&path, "format = [").unwrap();
        assert!(Persons::read(&path).is_err() && !own_health_open_in(&path, true), "unreadable: closed");
        let card = Paper { kind: crate::papers::Kind::HealthCard, ..paper("my-card", "") };
        let open = own_health_open_in(&path, true);
        assert!(Persons::load(&path).kept_from_agents(std::slice::from_ref(&card), &LocalLinks::default(), &[], open).contains("sioul:paper/my-card"), "an unreadable store keeps your health card");
        assert!(change(&path, |p| p.set_own_health(true)).is_err() && set_own_health_by_hand(&path, true, false).is_err(), "never written over: a change reads the store again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn addresses_find_persons_and_one_card() {
        let agendas: BTreeMap<String, crate::agendas::Said> = [("home/lea".to_string(), agenda("child", "Léa", "Sam", "Sam <sam@example.org>"))].into();
        let mut persons = Persons::default();
        persons.read_names(&agendas, &[], &[]);
        let sam = persons.persons.iter().find(|p| p.relation() == Relation::OtherParent).unwrap().clone();
        let cards = vec![("c-sam".to_string(), vec!["SAM@example.org".to_string()]), ("c-lea".to_string(), vec!["lea@example.net".to_string()])];
        assert_eq!(card_of_address(&sam, &cards, &agendas), Some("c-sam".into()));
        assert_eq!(by_address(&persons, "mailto:sam@example.org", &cards, &agendas), Some(sam.id.clone()));
        // An accented letter where "mailto:" would end: compared as it is, no panic.
        assert_eq!(by_address(&persons, "abcdefé@example.org", &cards, &agendas), None);
        let two = vec![cards[0].clone(), ("c-sam-work".to_string(), vec!["sam@example.org".to_string()])];
        assert_eq!(card_of_address(&sam, &two, &agendas), None, "two cards hold it: none chosen");
        let lea = persons.persons.iter().find(|p| p.relation() == Relation::Child).unwrap().id.clone();
        assert!(persons.link_card(&lea, "c-lea"));
        assert_eq!(by_address(&persons, "lea@example.net", &cards, &agendas), Some(lea.clone()));
        assert_eq!(persons.of_card("c-lea").map(|p| p.id.clone()), Some(lea.clone()));
        // A card is one person's: linked to another, it leaves the first.
        assert!(persons.link_card(&sam.id, "c-lea"));
        assert!(persons.get(&lea).unwrap().cards.is_empty());
    }

    #[test]
    fn the_household_in_its_order() {
        let mut persons = Persons::default();
        let today = day("2026-11-04");
        for (name, relation, born) in [("Odile", "parent", None), ("Tom", "child", Some("2018-01-02")), ("Léa", "child", Some("2014-05-12")), ("Sam", "other-parent", None), ("Robin", "partner", None), ("Old", "partner", None)] {
            persons.put(Person { name: name.into(), relation: relation.into(), born: born.map(day), until: (name == "Old").then(|| day("2025-01-01")), ..Person::default() });
        }
        let (inside, others) = persons.household(today);
        assert_eq!(inside.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Léa", "Tom", "Odile", "Robin"]);
        assert_eq!(others.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Sam"]);
        assert_eq!(inside[0].age(today), Some(12));
        assert_eq!(inside[0].age(day("2026-05-12")), Some(12));
        assert_eq!(inside[0].age(day("2026-05-11")), Some(11));
    }

    /// Who is in the circle Your people: everyone added, whatever their
    /// relation or age (a child, someone you help, a parent, someone
    /// unsaid); never a relation ended yesterday or today (review H1: "Ends…"
    /// with today's date takes them out at once), a child's other parent,
    /// nor you. A card answers for its
    /// person; a card tied to two people is in it when one of them is; a
    /// person with no card is in the circle, and no card answers for them.
    #[test]
    fn who_is_in_the_circle() {
        let today = day("2026-11-20");
        let mut persons = Persons::default();
        let mut add = |name: &str, relation: &str, born: Option<&str>, until: Option<&str>, cards: &[&str]| {
            persons.put(Person { name: name.into(), relation: relation.into(), born: born.map(day), until: until.map(day), cards: cards.iter().map(|c| c.to_string()).collect(), ..Person::default() })
        };
        let child = add("Léa", "child", Some("2014-05-12"), None, &["c-lea"]);
        let grown = add("Tom", "child", Some("2001-01-02"), None, &["c-tom"]);
        let helped = add("Odile", "helped", None, None, &["c-odile"]);
        let parent = add("Jean", "parent", None, None, &["c-jean"]);
        let unsaid = add("Maud", "", None, None, &["c-maud"]);
        let ended = add("Old", "partner", None, Some("2026-11-19"), &["c-old"]);
        let ends_today = add("Robin", "partner", None, Some("2026-11-20"), &["c-robin"]);
        let other = add("Sam", "other-parent", None, None, &["c-sam"]);
        let no_card = add("Alix", "kin", None, None, &[]);
        let later = add("Ines", "godchild", None, None, &["c-ines"]);
        persons.put(Person { id: ME.into(), name: "You".into(), cards: vec!["c-me".into()], ..Person::default() });
        let inside = |id: &str| persons.get(id).unwrap().in_circle(today);
        for id in [&child, &grown, &helped, &parent, &unsaid, &no_card] {
            assert!(inside(id), "{}", persons.get(id).unwrap().name);
        }
        assert!(!inside(&ended), "ended yesterday");
        assert!(!inside(&ends_today), "ended today: out at once, the night after included");
        assert!(persons.get(&ends_today).unwrap().in_circle(day("2026-11-19")), "the day before its end: inside");
        assert!(!persons.get(&ends_today).unwrap().ended(today), "the household's row keeps them until the day is over");
        assert!(!inside(&other), "a child's other parent keeps their own list");
        assert!(!inside(&later), "a relation word of a later version: outside, its meaning unknown here (review L6)");
        assert_eq!(persons.get(&later).unwrap().relation(), Relation::Unsaid, "read as unsaid everywhere else, as before");
        assert!(!persons.me().in_circle(today), "never yourself");
        // By card: one function answers.
        assert!(persons.in_circle("c-lea", today) && persons.in_circle(" c-tom ", today) && persons.in_circle("c-odile", today));
        for uid in ["c-old", "c-sam", "c-me", "c-nobody", ""] {
            assert!(!persons.in_circle(uid, today), "{uid:?}");
        }
        // A card of two people (two devices tied it apart): in the circle when one of them is.
        persons.get_mut(&other).unwrap().cards.push("c-lea".into());
        persons.get_mut(&ended).unwrap().cards.push("c-sam".into());
        assert!(persons.in_circle("c-lea", today), "the child's card, shared with the other parent's");
        assert!(!persons.in_circle("c-sam", today), "two people, neither in the circle");
        // Read once for every card.
        let circle = Circle::of(&persons, today);
        assert!(circle.holds("c-lea") && circle.holds("c-jean") && !circle.holds("c-sam") && !circle.holds("c-old") && !circle.holds("c-me"));
        assert_eq!((circle.person("c-lea"), circle.person(" c-jean "), circle.person("c-sam")), (Some("Léa"), Some("Jean"), None), "the person each card is, for the reason said");
        assert!(Circle::default().is_empty());
        // Its people, in the household's order, cards or none.
        assert_eq!(persons.circle(today).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Tom", "Léa", "Jean", "Alix", "Odile", "Maud"]);
        assert!(!Circle::of(&persons, today).holds("c-robin"), "their card neither");
    }

    /// The notice that your people have a line of their own (review M2): due
    /// once the circle holds someone, never again once told, with the store
    /// on every device; nobody in it, not due; the mark kept through the
    /// file, and an older file without it reads as never told.
    #[test]
    fn your_people_are_told_once() {
        let today = day("2026-11-20");
        let mut persons = Persons::default();
        persons.put(Person { name: "Sam".into(), relation: "other-parent".into(), ..Person::default() });
        assert!(!persons.circle_untold(today), "nobody in the circle: nothing to tell");
        persons.put(Person { name: "Léa".into(), relation: "child".into(), cards: vec!["c-lea".into()], ..Person::default() });
        assert!(persons.circle_untold(today), "someone there, never told");
        let dir = std::env::temp_dir().join(format!("sioul-persons-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        persons.save(&path).unwrap();
        assert!(Persons::read(&path).unwrap().circle_untold(today), "as written");
        change(&path, |store| store.circle_told = CIRCLE_TOLD).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("circle_told = 1"), "{text}");
        let again = Persons::read(&path).unwrap();
        assert!(!again.circle_untold(today), "told: never at a start again");
        assert_eq!(again.persons.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An agenda's role names its person: one of the relation linked, an
    /// unsaid one so named given the role, else one made, the same id on
    /// every device; nobody for an empty name or one said to be no person.
    /// Saved, the store says so to the window (`changes`).
    #[test]
    fn an_agenda_s_role_finds_or_makes_its_person() {
        let mut persons = Persons::default();
        let lea = persons.put(Person { name: "Léa".into(), full_name: "Léa Martin".into(), relation: "child".into(), ..Person::default() });
        let unsaid = persons.put(Person { name: "Noé".into(), ..Person::default() });
        let kin = persons.put(Person { name: "Alix".into(), relation: "kin".into(), ..Person::default() });
        persons.not_persons.push("Banque".into());
        assert_eq!(persons.for_role(Relation::Partner, "Alix"), Some(kin.clone()), "one of the household so named, never a second");
        assert_eq!(persons.get(&kin).unwrap().relation(), Relation::Kin, "their relation stays theirs");
        assert_eq!(persons.for_role(Relation::Child, " lea martin "), Some(lea.clone()), "by full name, case and accents aside");
        assert_eq!(persons.for_role(Relation::Child, "Noé"), Some(unsaid.clone()), "a paper's unsaid person takes the role");
        assert_eq!(persons.get(&unsaid).unwrap().relation(), Relation::Child);
        let sam = persons.for_role(Relation::Partner, "Sam").unwrap();
        assert_eq!(sam, name_id(Relation::Partner, "Sam"), "made, its id the same on every device");
        assert_eq!((persons.get(&sam).unwrap().name.as_str(), persons.get(&sam).unwrap().relation()), ("Sam", Relation::Partner));
        assert_eq!(persons.for_role(Relation::Partner, "SAM"), Some(sam.clone()), "made once");
        let other = persons.for_role(Relation::OtherParent, "Sam").unwrap();
        assert_eq!(other, sam, "anyone so named is linked as they are: never a second Sam");
        assert_eq!(persons.get(&sam).unwrap().relation(), Relation::Partner);
        let tom = persons.for_role(Relation::OtherParent, "Tom").unwrap();
        assert_eq!(persons.get(&tom).unwrap().relation(), Relation::OtherParent, "made with the role's relation");
        assert_eq!(persons.for_role(Relation::Child, "  "), None);
        assert_eq!(persons.for_role(Relation::Child, "banque"), None, "said to be no person");
        let dir = scratch("role");
        let path = dir.join(FILE);
        let (made, said) = crate::changes::heard(|| change(&path, |p| p.for_role(Relation::Child, "Léa")).unwrap());
        assert!(made.is_some() && said == [crate::changes::Kind::Persons], "{said:?}");
        let (_, again) = crate::changes::heard(|| change(&path, |p| p.for_role(Relation::Child, "Léa")).unwrap());
        assert!(again.is_empty(), "nothing written, nothing said");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn reach(label: &str, value: &str, order: u32) -> Reach {
        Reach { label: label.into(), value: value.into(), order, ..Reach::default() }
    }

    fn place(label: &str, line: &str, postcode: &str, city: &str, country: &str) -> Place {
        Place { label: label.into(), lines: vec![line.into()], postcode: postcode.into(), city: city.into(), country: country.into(), ..Place::default() }
    }

    /// Format 3: every person, you included, carries names, phones, e-mail
    /// addresses and places, each entry a table of its own; you live in
    /// A letter's sender from the household (`letter::Profile`, the
    /// integration of the letters editor with your details): `from: me/home`
    /// gives the name letters write, home's place in fields and the phone
    /// and address `sender_block` picks; `me/work` the work place and work's
    /// address; a person by id or address; nobody known, nothing; the
    /// format then sets the lines as its country writes them.
    #[test]
    fn a_letter_s_sender_comes_from_your_details() {
        use crate::letter::Profile;
        let mut store = Persons::default();
        let mut me = store.me();
        me.full_name = "Camille Exemple".into();
        me.usual_name = "Camille Demo".into();
        me.phones = [("ph1".to_string(), reach("mobile", "+33 6 00 00 00 01", 0))].into();
        me.emails = [("em1".to_string(), reach("personal", "camille@example.org", 1)), ("em2".to_string(), reach("work", "c.exemple@example.com", 0))].into();
        me.places = [("pl1".to_string(), place("home", "1 rue de l'Exemple", "75011", "Paris", "FR")), ("pl2".to_string(), Place { name: "Studio Exemple".into(), ..place("work", "2 avenue Démo", "69002", "Lyon", "fr") })].into();
        store.put(me);
        store.persons.push(Person { id: "p-lea".into(), name: "Léa".into(), places: [("pl3".to_string(), place("home", "3 rue de l'École", "75011", "Paris", "FR"))].into(), ..Person::default() });
        let home = store.sender("me", "home").expect("you, from home");
        assert_eq!((home.name.as_str(), home.street.clone(), home.postcode.as_str(), home.city.as_str(), home.country.as_str()), ("Camille Demo", vec!["1 rue de l'Exemple".to_string()], "75011", "Paris", "FR"));
        assert_eq!((home.phone.as_str(), home.email.as_str()), ("+33 6 00 00 00 01", "camille@example.org"));
        let work = store.sender("me", "work").expect("you, from work");
        assert_eq!((work.place_name.as_str(), work.city.as_str(), work.country.as_str(), work.email.as_str()), ("Studio Exemple", "Lyon", "FR", "c.exemple@example.com"));
        assert_eq!(store.sender("", "school").map(|s| s.city), Some("Paris".to_string()), "no such place: home");
        assert_eq!(store.sender("sioul:person/p-lea", "home").map(|s| (s.name, s.city)), Some(("Léa".to_string(), "Paris".to_string())));
        assert_eq!(store.sender("p-lea", "home").map(|s| s.name), Some("Léa".to_string()));
        assert!(store.sender("p-nobody", "home").is_none() && Persons::default().sender("me", "home").is_none(), "nobody known: the letter's own words");
        let fr = crate::letter::format::get("fr").unwrap();
        assert_eq!(work.lines_in(&fr, "fr"), vec!["Studio Exemple", "2 avenue Démo", "69002 LYON"]);
    }

    /// A place's signs: its networks, its point, its radius, read back as written; a place known by
    /// its network alone is kept; a network's name with a dot, a space or an accent; an older Sioul,
    /// which knows no network, writes it all back; a list written by hand reads; a new address takes
    /// the point with it and leaves the networks.
    #[test]
    fn a_place_s_signs_are_kept() {
        let dir = scratch("signs");
        let path = dir.join(FILE);
        let signed = Place { label: "Atelier".into(), networks: networks_tidy(["Démo 2".into(), "demo.net".into(), "demo.net".into(), "".into(), "x".repeat(33)]), radius: Some(80.0), latitude: Some(10.5), longitude: Some(20.25), ..Place::default() };
        assert_eq!(signed.networks, ["Démo 2", "demo.net"]);
        let bare = Place { networks: vec!["Demo".into()], ..Place::default() };
        assert!(bare.is_empty() && !bare.says_nothing() && Place::default().says_nothing());
        let mut store = Persons::default();
        store.me.places = [("a".to_string(), signed.clone()), ("b".to_string(), bare.clone())].into();
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        let read = Persons::read(&path).unwrap();
        assert_eq!((&read.me.places["a"], &read.me.places["b"]), (&signed, &bare), "{written}");
        assert_eq!(read.me.places_by_id().len(), 2);
        // A Sioul that knows no network keeps what it does not know, as its places always did.
        #[derive(Serialize, Deserialize)]
        struct OlderPlace {
            #[serde(default, skip_serializing_if = "String::is_empty")]
            label: String,
            #[serde(flatten)]
            other: toml::Table,
        }
        let mut whole: toml::Table = toml::from_str(&written).unwrap();
        let older: OlderPlace = whole["me"]["places"]["a"].clone().try_into().unwrap();
        whole["me"].as_table_mut().unwrap()["places"].as_table_mut().unwrap().insert("a".into(), toml::Value::try_from(OlderPlace { label: "Studio".into(), ..older }).unwrap());
        std::fs::write(&path, toml::to_string(&whole).unwrap()).unwrap();
        assert_eq!(Persons::read(&path).unwrap().me.places["a"], Place { label: "Studio".into(), ..signed.clone() });
        std::fs::write(&path, "format = 3\n\n[me.places.a]\nnetworks = [\"B\", \"A\"]\n\n[me.places.b]\nlabel = \"home\"\nnetworks = 3\n").unwrap();
        let by_hand = Persons::read(&path).unwrap();
        assert_eq!((by_hand.me.places["a"].networks.clone(), by_hand.me.places["b"].networks.len()), (vec!["A".to_string(), "B".to_string()], 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `[me]`, never among your people; a format 2 file reads with nothing
    /// said; an older Sioul keeps it all as written.
    #[test]
    fn names_phones_e_mails_and_places_are_kept_for_you_and_your_people() {
        let dir = scratch("profile");
        let path = dir.join(FILE);
        std::fs::write(&path, "format = 2\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n").unwrap();
        let mut store = Persons::read(&path).unwrap();
        assert!(store.me().is_blank() && store.get("p-lea").unwrap().places.is_empty(), "format 2: nothing said");
        let mut me = store.me();
        me.name = "Camille".into();
        me.full_name = "Camille Exemple".into();
        me.usual_name = "Camille Demo".into();
        me.phones = [("ph1".to_string(), reach("mobile", "+33 6 00 00 00 01", 0))].into();
        me.emails = [("em1".to_string(), reach("personal", "camille@example.org", 1)), ("em2".to_string(), reach("work", "c.exemple@example.com", 0))].into();
        me.places = [("pl1".to_string(), place("home", "1 rue de l'Exemple", "75011", "Paris", "FR")), ("pl2".to_string(), place("work", "2 avenue Démo", "69002", "Lyon", "fr"))].into();
        assert_eq!(store.put(me), ME);
        store.get_mut("p-lea").unwrap().places = [("pl3".to_string(), place("school", "3 rue de l'École", "75011", "Paris", "FR"))].into();
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("format = {FORMAT}")) && written.contains("[me]") && !written.contains("[person.me]"), "{written}");
        assert!(written.contains("[me.places.pl1]") && written.contains("[person.p-lea.places.pl3]"), "each entry a table of its own: {written}");
        let again = Persons::read(&path).unwrap();
        assert_eq!(again.persons.len(), 1, "you are not one of your people");
        let me = again.me();
        assert_eq!((me.written_name(), me.legal_name()), ("Camille Demo".to_string(), "Camille Exemple".to_string()));
        assert_eq!(me.email("work").map(|r| r.value.as_str()), Some("c.exemple@example.com"));
        assert_eq!(me.emails_in_order()[0].label, "work", "in the form's order");
        assert_eq!(me.work_place().map(|p| p.city.as_str()), Some("Lyon"));
        assert_eq!(me.country().as_deref(), Some("FR"));
        assert_eq!(again.profile("p-lea").and_then(|p| p.place("SCHOOL").map(|p| p.one_line())).as_deref(), Some("3 rue de l'École, 75011 Paris"));
        assert_eq!(me.sender_block("home", "FR", "en", true), ["Camille Demo", "1 rue de l'Exemple", "75011 Paris", "+33 6 00 00 00 01", "camille@example.org"]);
        assert_eq!(me.sender_block("work", "BE", "en", false), ["Camille Demo", "2 avenue Démo", "69002 Lyon", "France"], "the country named abroad");
        // A place's own name first, its state after the city (format 3, the letters' request of 12 December 2026).
        let office = Place { label: "work".into(), name: "Studio Exemple".into(), lines: vec!["10 Example Street".into()], postcode: "10001".into(), city: "New York".into(), state: "NY".into(), country: "US".into(), ..Place::default() };
        assert_eq!(office.text("FR", "en"), "Studio Exemple\n10 Example Street\n10001 New York NY\nUnited States");
        assert_eq!(office.address().lines, ["10 Example Street"], "an invoice prints its seller's own name");
        assert!(!Place { name: "École du Parc".into(), ..Place::default() }.is_empty(), "a name alone is a place");
        let abroad = dir.join("abroad.toml");
        let mut offices = Persons::default();
        offices.me.places.insert("o".into(), office.clone());
        offices.save(&abroad).unwrap();
        assert!(std::fs::read_to_string(&abroad).unwrap().contains("state = \"NY\""));
        assert_eq!(Persons::read(&abroad).unwrap().me().places["o"], office, "name and state kept");
        assert!(again.my_names().contains(&"Camille Exemple".to_string()));
        // A Sioul of format 2 reads the file: everything new kept as written, you never a person.
        #[derive(Serialize, Deserialize)]
        struct Older {
            #[serde(default)]
            name: String,
            #[serde(flatten)]
            other: toml::Table,
        }
        #[derive(Serialize, Deserialize)]
        struct OlderFile {
            format: u32,
            person: BTreeMap<String, Older>,
            #[serde(flatten)]
            other: toml::Table,
        }
        let older: OlderFile = toml::from_str(&written).unwrap();
        assert_eq!(older.person.len(), 1, "an older Sioul sees one person, Léa");
        let back = Persons::from(toml::from_str::<File>(&toml::to_string(&older).unwrap()).unwrap());
        assert_eq!(back.me(), me, "you, kept through it");
        assert_eq!(back.get("p-lea").unwrap().places, again.get("p-lea").unwrap().places);
        // `[person.me]`, written by hand, is you too.
        std::fs::write(&path, "format = 3\n\n[person.me]\nname = \"Camille\"\n").unwrap();
        let by_hand = Persons::read(&path).unwrap();
        assert!(by_hand.persons.is_empty() && by_hand.me().name == "Camille");
        // Tables the sharing emptied (a person removed, a phone deleted on another device): nobody, nothing.
        std::fs::write(&path, "format = 3\n\n[me]\nname = \"Camille\"\n\n[me.phones.gone]\n\n[person.p-tom]\n\n[person.p-lea]\nname = \"Léa\"\n").unwrap();
        let emptied = Persons::read(&path).unwrap();
        assert!(emptied.get("p-tom").is_none() && emptied.get("p-lea").is_some() && emptied.me().phones.is_empty());
        // Nothing said of you: no `[me]` written.
        Persons::default().save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("[me]"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The form's lists keep each entry's id while it is there, so that
    /// the sharing merges an entry changed on two devices as one.
    #[test]
    fn a_form_s_lists_keep_their_ids() {
        let before: BTreeMap<String, Reach> = [("a".to_string(), reach("mobile", "1", 0)), ("b".to_string(), reach("work", "2", 1))].into();
        let given = vec![("b".to_string(), reach("work", "2", 9)), (String::new(), reach("home", "3", 9)), ("gone".to_string(), reach("other", "4", 9))];
        let out = keyed(given, &before, |r, at| r.order = at);
        assert_eq!(out.get("b").map(|r| r.order), Some(0));
        assert!(!out.contains_key("a") && !out.contains_key("gone") && out.len() == 3);
        assert_eq!(out.values().filter(|r| r.order == 1 || r.order == 2).count(), 2, "new ids, numbered in the order given");
    }

    /// "Fill from the card": a card's phones, e-mail addresses and postal
    /// addresses as a person's form takes them, labels read; an address on
    /// lines made fields.
    #[test]
    fn a_card_fills_a_person_s_form() {
        use crate::contacts::{Contact, Labeled};
        let labeled = |label: &str, value: &str| Labeled { label: label.into(), value: value.into() };
        let card = Contact {
            phones: vec![labeled("cell", "+33 6 00 00 00 01"), labeled("work", "+33 1 00 00 00 02"), labeled("", "")],
            emails: vec![labeled("home", "camille@example.org"), labeled("x-club", "club@example.net")],
            addresses: vec![labeled("home", "1 rue de l'Exemple\nBâtiment B\n69000 Lyon\nFrance")],
            ..Contact::default()
        };
        let (phones, emails, places) = from_card(&card);
        assert_eq!(phones.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect::<Vec<_>>(), [("mobile", "+33 6 00 00 00 01"), ("work", "+33 1 00 00 00 02")]);
        assert_eq!(emails.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["personal", "x-club"]);
        let home = &places[0];
        assert_eq!((home.label.as_str(), home.lines.clone(), home.postcode.as_str(), home.city.as_str(), home.country.as_str()), ("home", vec!["1 rue de l'Exemple".to_string(), "Bâtiment B".to_string()], "69000", "Lyon", "FR"));
        assert_eq!(place_from_text("work", "2 avenue Démo\n1000 Bruxelles\nBelgique").country, "BE");
    }

    /// The From name and the region come from your page when the account
    /// and Contacts ⚙ say none.
    #[test]
    fn your_page_gives_the_from_name_and_the_region() {
        let mut store = Persons::default();
        assert_eq!(from_name(None, &store), "", "nothing said: the address alone");
        assert_eq!(region_of(None, &store), None);
        store.me.full_name = "Camille Exemple".into();
        store.me.places = [("h".to_string(), Place { label: "home".into(), city: "Bruxelles".into(), country: "be".into(), ..Place::default() })].into();
        assert_eq!(from_name(None, &store), "Camille Exemple");
        assert_eq!(from_name(Some("  "), &store), "Camille Exemple", "a name of spaces is none");
        assert_eq!(from_name(Some("Camille at work"), &store), "Camille at work", "the account's own wins");
        store.me.usual_name = "Camille Demo".into();
        assert_eq!(from_name(None, &store), "Camille Demo", "the name you go by");
        assert_eq!(region_of(None, &store).as_deref(), Some("BE"));
        assert_eq!(region_of(Some("FR"), &store).as_deref(), Some("FR"), "Contacts ⚙ wins");
    }

    /// "Remove…": the person goes for good, their names among those that
    /// are no person, their children's other parents told; their papers
    /// read as yours when given to you, and keep their texts otherwise; you
    /// are never removed; a person added again by hand is a person again.
    #[test]
    fn a_person_removed_gives_their_papers_to_you_or_to_nobody() {
        let mut store = Persons::default();
        store.me.full_name = "Camille Exemple".into();
        let lea = store.put(Person { name: "Léa".into(), full_name: "Léa Exemple".into(), relation: "child".into(), ..Person::default() });
        let sam = store.put(Person { name: "Sam".into(), relation: "other-parent".into(), of: vec![lea.clone()], ..Person::default() });
        let own = vec!["Camille Exemple".to_string()];
        let mut local = LocalLinks::default();
        local.add(&links::paper_uri("tied"), &uri(&lea), HOLDER);
        local.add(&links::paper_uri("tied"), "sioul:project/school", "in");
        let papers = vec![paper("alone", "Léa"), paper("two", "Léa, Robin"), paper("tied", ""), paper("other", "Robin")];
        let before = store.clone();
        let mut given = papers.clone();
        assert_eq!(hand_over_holders(&mut given, &before, &local, &own, &lea, true), 2);
        assert_eq!(given.iter().map(|p| p.holder.as_str()).collect::<Vec<_>>(), ["", "Camille Exemple, Robin", "", "Robin"]);
        let mut kept = papers.clone();
        assert_eq!(hand_over_holders(&mut kept, &before, &local, &own, &lea, false), 0, "left to nobody: texts as written");
        // Ties: to you, or out; the paper's other ties stay.
        let mut to_me = local.clone();
        assert!(retie(&mut to_me, &lea, ME));
        assert_eq!(tied_persons(&to_me, "tied"), [ME]);
        assert!(retie(&mut local, &lea, ""));
        assert!(tied_persons(&local, "tied").is_empty() && local.links.iter().any(|e| e.to == "sioul:project/school"));
        let gone = store.take_out(&lea).unwrap();
        assert_eq!(gone.name, "Léa");
        assert!(store.get(&lea).is_none() && store.get(&sam).unwrap().of.is_empty());
        assert!(store.not_a_person("léa") && store.not_a_person("Léa Exemple"), "no later read makes them again");
        assert_eq!(store.for_role(Relation::Child, "Léa"), None, "nor an agenda's role");
        assert!(store.take_out(ME).is_none() && store.take_out("nobody").is_none());
        store.a_person_again(&["Léa".to_string()]);
        assert!(!store.not_a_person("Léa"));
    }

    /// A signature (format 4): kept in your `[me]` as one field, so that a
    /// signature alone writes `[me]`; read back as its picture; kept by an
    /// older Sioul as written (`other`), which writes it back unchanged;
    /// "Same as…" keeps the one the other had when this one had none; one
    /// that does not read is no signature.
    #[test]
    fn a_signature_is_kept_whole_with_your_details() {
        let dir = scratch("signature");
        let path = dir.join(FILE);
        let mut ink = crate::signature::Rgba::blank(20, 10);
        ink.set(5, 5, [0, 0, 90, 255]);
        let signature = crate::signature::Signature::from_rgba(ink).unwrap();
        let mut store = Persons::default();
        let mut me = store.me();
        me.signature = signature.to_base64();
        assert!(!me.is_blank(), "a signature alone is something said");
        store.put(me);
        let lea = store.put(Person { name: "Léa".into(), relation: "child".into(), ..Person::default() });
        store.save(&path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains(&format!("format = {FORMAT}")) && written.contains("[me]") && written.contains(&format!("signature = \"{}\"", signature.to_base64())), "{written}");
        let again = Persons::read(&path).unwrap();
        assert_eq!(again.me().signature(), Some(signature.clone()));
        assert_eq!(again.get(&lea).unwrap().signature(), None);
        // An older Sioul: a person whose struct knows no signature keeps it among what it does not know.
        #[derive(Serialize, Deserialize)]
        struct Older {
            name: String,
            #[serde(flatten)]
            other: toml::Table,
        }
        let older: Older = toml::from_str(&format!("name = \"Camille\"\nsignature = \"{}\"\n", signature.to_base64())).unwrap();
        assert_eq!(older.other.get("signature").and_then(|v| v.as_str()), Some(signature.to_base64().as_str()));
        let back: Person = toml::from_str(&toml::to_string(&older).unwrap()).unwrap();
        assert_eq!(back.signature(), Some(signature.clone()));
        // Joined: the other's signature comes when this one had none.
        let mut store = again;
        let lea2 = store.put(Person { name: "Léa M.".into(), relation: "child".into(), signature: signature.to_base64(), ..Person::default() });
        assert!(store.join(&lea, &lea2));
        assert_eq!(store.get(&lea).unwrap().signature(), Some(signature));
        // Damaged: none.
        let broken = Person { signature: "AAAA".into(), ..Person::default() };
        assert_eq!(broken.signature(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
