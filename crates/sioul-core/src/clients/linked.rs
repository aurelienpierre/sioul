// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Link to… » a client (docs/clients.md, "Ties"): the link is a tie of the
//! client's file (`ties::tie`), for every kind of thing, so that the client's
//! page and the thing's own card say the same. An older Sioul writes it in
//! its own links (`links.toml`), and so does this one while the clients'
//! files are not open: those stay where they are and are read from both ends
//! (`ties::Sources::links`), never brought over, so that a device on the
//! older version keeps the link it shows. « Unlink » takes both out.
//!
//! Two clients linked with each other stay in Sioul's own links.

use super::address::Address;
use super::door::Door;
use super::ties::{self, Said};
use super::{Error, record};
use crate::links::{Edge, Kind, Loaded, LocalLinks, World, kind_of};
use jiff::civil::Date;

/// The client among two things to link, and the other one; None when neither
/// is a client, or when both are of clients' files.
pub fn ends<'a>(a: &'a str, b: &'a str) -> Option<(Address, &'a str)> {
    match (Address::parse(a), Address::parse(b)) {
        (Some(client @ Address::Client { .. }), None) => Some((client, b)),
        (None, Some(client @ Address::Client { .. })) => Some((client, a)),
        _ => None,
    }
}

/// Each link of a client, or of a row of one, with a thing of another kind: the address of the
/// client or of its row, then the thing's.
pub(super) fn ends_of(links: &[Edge]) -> impl Iterator<Item = (&str, &str)> {
    links.iter().filter_map(|e| match (Address::parse(&e.from), Address::parse(&e.to)) {
        (Some(Address::Client { .. } | Address::Row { .. }), None) => Some((e.from.as_str(), e.to.as_str())),
        (None, Some(Address::Client { .. } | Address::Row { .. })) => Some((e.to.as_str(), e.from.as_str())),
        _ => None,
    })
}

/// Sioul's own links that name a client, each end as the ties write it.
pub fn links(loaded: &Loaded) -> Vec<Edge> {
    let named: Vec<&Edge> = loaded.local.links.iter().filter(|e| [&e.from, &e.to].into_iter().any(|end| kind_of(end) == Kind::Client)).collect();
    if named.is_empty() {
        return Vec::new();
    }
    let world = loaded.world();
    named.into_iter().map(|e| Edge { from: world.canonical(&e.from), to: world.canonical(&e.to), how: e.how.clone() }).collect()
}

/// The client at `at` as it is kept now: the one it was joined into.
fn kept(door: &dyn Door, at: &Address) -> Result<String, Error> {
    record::find(door, at.client())?.map(|c| c.id).ok_or(Error::NotFound)
}

/// Whether `end`, one end of a link, is client `id` or one joined into it.
fn is_client(door: &dyn Door, end: &str, id: &str) -> bool {
    matches!(Address::parse(end), Some(at @ Address::Client { .. }) if at.client() == id || kept(door, &at).is_ok_and(|now| now == id))
}

/// Whether Sioul's own link `edge` ties client `id` to `other`.
fn links_them(door: &dyn Door, world: &World, edge: &Edge, id: &str, other: &str) -> bool {
    [(&edge.from, &edge.to), (&edge.to, &edge.from)].into_iter().any(|(end, thing)| is_client(door, end, id) && world.canonical(thing) == other)
}

/// What the tie keeps of the thing, said when it is not here: its title, and an appointment's or a message's day.
fn said(loaded: &Loaded, world: &World, other: &str) -> Said {
    let found = world.describe(other);
    let seconds = match kind_of(other) {
        Kind::Event => loaded.events.iter().find(|e| crate::links::event_uri(&e.uid) == other).map(|e| e.start),
        Kind::Mail => found.when,
        _ => None,
    };
    let day: Option<Date> = seconds.filter(|s| *s > 0).and_then(|s| jiff::Timestamp::from_second(s).ok()).map(|t| t.to_zoned(crate::zone::current()).date());
    Said { day, title: if found.found { found.title } else { String::new() }, rid: String::new() }
}

/// The client at `at` tied to `other` (an address as `World::canonical`
/// writes it), in its file; false when it was already, there or in Sioul's own
/// links. `world` names the thing: with the tie index, a paper or an invoice too.
pub fn tie(door: &dyn Door, loaded: &Loaded, world: &World, at: &Address, other: &str) -> Result<bool, Error> {
    let id = kept(door, at)?;
    let at = Address::Client { id: id.clone() };
    let in_file = ties::ties_of(door, &id)?.items.iter().any(|t| t.at == at.uri() && world.canonical(&t.other) == other);
    if in_file || loaded.local.links.iter().any(|e| links_them(door, world, e, &id, other)) {
        return Ok(false);
    }
    ties::tie(door, &at, other, &said(loaded, world, other))?;
    Ok(true)
}

/// What `untie` took out, for Undo.
#[derive(Debug, Clone, Default)]
pub struct Untied {
    client: String,
    /// The tie files, as they were.
    files: Vec<String>,
    /// Sioul's own links.
    links: Vec<Edge>,
    /// A record of the client still ties them: that is undone on the record.
    pub by_record: bool,
}

impl Untied {
    /// Nothing was taken out.
    pub fn none(&self) -> bool {
        self.files.is_empty() && self.links.is_empty()
    }
}

/// Where a client's tie file is.
fn path(id: &str, tie: &ties::Tie) -> String {
    format!("{}/ties/{}.toml", record::folder(id), ties::tie_name(&tie.at, &tie.other))
}

/// The client at `at` and `other` untied, in its file and in Sioul's own
/// links (`local`, the file): a record written on an appointment keeps its own tie.
pub fn untie(door: &dyn Door, loaded: &Loaded, local: &std::path::Path, at: &Address, other: &str) -> Result<Untied, Error> {
    let id = kept(door, at)?;
    let world = loaded.world();
    let at = Address::Client { id: id.clone() };
    let mut out = Untied { client: id.clone(), ..Untied::default() };
    let mut taken = Vec::new();
    LocalLinks::change(local, |links| {
        let (gone, stay) = std::mem::take(&mut links.links).into_iter().partition(|e| links_them(door, &world, e, &id, other));
        (taken, links.links) = (gone, stay);
        !taken.is_empty()
    })
    .map_err(Error::Io)?;
    out.links = taken;
    let mut files = || -> Result<(), Error> {
        for tie in ties::ties_of(door, &id)?.items.iter().filter(|t| world.canonical(&t.other) == other) {
            if tie.at != at.uri() {
                out.by_record = true;
                continue;
            }
            let text = door.read_text(&path(&id, tie))?.map(|(text, _)| text);
            if ties::untie(door, &at, &tie.other)? {
                out.files.extend(text);
            }
        }
        Ok(())
    };
    if let Err(e) = files() {
        // Refused half way: what went is put back, the two stay tied.
        let _ = put_back(door, local, &out);
        return Err(e);
    }
    Ok(out)
}

/// `untie` undone: each tie where it was.
pub fn put_back(door: &dyn Door, local: &std::path::Path, was: &Untied) -> Result<(), Error> {
    for text in &was.files {
        ties::put_back(door, &was.client, text)?;
    }
    LocalLinks::add_all(local, &was.links).map_err(Error::Io)?;
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(())
}

/// Whether something else than what « Link to… » wrote still ties the client at `at` and `other`
/// (an address as `World::canonical` writes it): a card the appointment names, an invoice, a
/// project, a record. Asked after `untie`, whatever `loaded` held of their own link.
pub fn still_tied(door: &dyn Door, loaded: &Loaded, invoices: &[crate::invoice::Invoice], at: &Address, other: &str) -> Result<bool, Error> {
    let id = kept(door, at)?;
    // The client and those joined into it: nothing of the others is read.
    let clients: Vec<record::Client> = record::every(door)?.items.into_iter().filter(|c| c.id == id || !c.joined.is_empty()).collect();
    let profiles = loaded.places.as_ref().and_then(|p| super::Clients::read_file(&p.records).ok()).unwrap_or_default();
    let sources = ties::Sources { contacts: &loaded.contacts, events: &loaded.events, tasks: &loaded.tasks, invoices, projects: &loaded.projects, profiles: Some(&profiles), ..ties::Sources::default() };
    let world = loaded.world();
    Ok(ties::Index::build(door, &clients, &sources).of_client(&id).iter().any(|t| world.canonical(&t.other) == other))
}

/// What a thing open to others never holds of its ties (`apart`, addresses), written apart from it:
/// a client's in the client's file when it is open (`door`), every other in Sioul's own links
/// (`local`). One refused takes none of the others with it; the first refusal is returned.
pub fn tie_apart(door: Option<&dyn Door>, loaded: &Loaded, local: &std::path::Path, thing: &str, apart: &[String]) -> Result<(), Error> {
    let world = loaded.world();
    let (mut edges, mut refused) = (Vec::new(), None);
    for to in apart {
        let (a, b) = (world.canonical(thing), world.canonical(to));
        match (ends(&a, &b), door) {
            (Some((client, other)), Some(door)) => {
                if let Err(e) = tie(door, loaded, &world, &client, other) {
                    refused.get_or_insert(e);
                }
            }
            _ => edges.push(Edge { from: thing.to_string(), to: to.clone(), how: "link".into() }),
        }
    }
    LocalLinks::add_all(local, &edges).map_err(Error::Io)?;
    refused.map_or(Ok(()), Err)
}

/// The ties of every client's file to things whose address changed (notes renamed or moved, an
/// item sent again under a new UID), following them: each pair, the address before and the one
/// now. Each tie file is read once, however many changed.
pub fn follow(door: &dyn Door, moved: &[(String, String)]) -> Result<usize, Error> {
    let to: std::collections::HashMap<&str, &str> = moved.iter().filter(|(from, to)| from != to).map(|(from, to)| (from.as_str(), to.as_str())).collect();
    let mut followed = 0;
    if to.is_empty() {
        return Ok(0);
    }
    for id in record::ids(door)? {
        for tie in &ties::ties_of(door, &id)?.items {
            let Some(to) = to.get(tie.other.as_str()) else { continue };
            let old = path(&id, tie);
            let Some((text, _)) = door.read_text(&old)? else { continue };
            let Ok(mut doc) = text.parse::<toml_edit::DocumentMut>() else { continue };
            doc["other"] = toml_edit::value(*to);
            // The new one first: stopped between the two, the thing is tied twice, never untied.
            ties::put_back(door, &id, &doc.to_string())?;
            door.remove(&old)?;
            followed += 1;
        }
    }
    if followed > 0 {
        crate::changes::said(crate::changes::Kind::Clients);
    }
    Ok(followed)
}

/// `follow` in this program's clients' files. None followed where no client is kept; refused
/// (`Error::NotOpen`) while the files wait for the keyring.
pub fn follow_here(moved: &[(String, String)]) -> Result<usize, Error> {
    match super::door::opening() {
        super::door::Opening::NoStore => Ok(0),
        opening => follow(opening.door()?.as_ref(), moved),
    }
}

/// What an Undo of an agent's change names the clients' ties by that followed a note to its new
/// address (`agentwrites::FileChange`): the address before, the address after, never a client.
const UNDO_FOLLOWED: &str = "sioul-store:client-ties";

/// The ties that followed from `from` to `to`, as an agent's change says them for Undo.
pub fn followed_change(from: &str, to: &str) -> crate::agentwrites::FileChange {
    crate::agentwrites::FileChange { path: UNDO_FOLLOWED.into(), before: Some(from.to_string()), after: Some(to.to_string()) }
}

/// The pair an Undo follows back (`followed_change`); None for any other file.
pub(crate) fn followed_back(change: &crate::agentwrites::FileChange) -> Option<(String, String)> {
    (change.path.as_os_str() == UNDO_FOLLOWED).then(|| (change.after.clone().unwrap_or_default(), change.before.clone().unwrap_or_default()))
}

#[cfg(test)]
#[path = "linked_tests.rs"]
mod tests;
