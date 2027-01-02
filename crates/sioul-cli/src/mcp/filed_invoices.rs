// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Filed invoices for agents (docs/mcp.md, "A filed invoice's fields"): the
//! invoices kept from a file (`invoice::filed`), read with every field; one
//! filed, its fields written as the person's word, one taken out, each said
//! in the window with Undo. A file's path is never given, its name alone.
//!
//! Kept from agents as external invoices are: its project closed, its
//! address kept, or a client it may be about holding a health mark (the one
//! tied to it, or any with the name of its seller or of its buyer); every one,
//! while who the clients are cannot be told. That last rule is the consent's
//! own (`kept`), so that no other tool names one either.

use super::access;
use super::tools::{Answer, Args};
use crate::Session;
use crate::invoices::{device, file_one, filed_row, not_filed};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::clients::for_invoices::{self, Opening, opening};
use sioul_core::consent::Consent;
use sioul_core::invoice::external::ties::Tie;
use sioul_core::invoice::filed::{self, Filed, Outcome, Removal, ties};
use sioul_core::invoice::{self, lives};
use sioul_core::links::{self, Loaded};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const WAIT: &str = "The filed invoices cannot be read now (the person's store is not open yet, or a file does not read): try again later. This is not « none ».";

/// The addresses of the filed invoices kept for a client's health: what
/// `access::of` adds to the consent.
pub(super) fn kept(loaded: &Loaded) -> BTreeSet<String> {
    let Ok(all) = filed::all(&invoice::folder()) else { return BTreeSet::new() };
    if all.is_empty() {
        return BTreeSet::new();
    }
    let opening = opening();
    kept_among(&all, &ties::world(loaded, &all), &|client| for_invoices::health_at_issue(&opening, client, "", None))
}

/// `kept`, the health of a client asked of `health`, by its address; asked
/// of no client ("") it says whether nothing can be told.
fn kept_among(all: &[Filed], world: &ties::World, health: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let blind = health("");
    all.iter().filter(|f| blind || ties::clients_of(f, world).iter().any(|id| health(&for_invoices::client_uri(id)))).map(Filed::address).collect()
}

/// Whether an agent may read and write it: its address open (a client's
/// health among what closes it), and every project it is in.
fn allowed(consent: &Consent, filed: &Filed, tied: &ties::Ties) -> bool {
    let address = filed.address();
    let mut projects: Vec<String> = consent.projects_of(&address).into_iter().collect();
    if !tied.project.is_empty() {
        projects.push(links::id_of(&tied.project));
    }
    consent.allows(&address) && consent.allows_projects(projects.iter().map(String::as_str))
}

/// Every filed invoice, and the world around them.
fn read_all(loaded: &Loaded) -> Result<(Vec<Filed>, ties::World), String> {
    let all = filed::all(&invoice::folder()).map_err(|e| {
        eprintln!("sioul mcp: {e}");
        WAIT.to_string()
    })?;
    let world = ties::world(loaded, &all);
    Ok((all, world))
}

/// One filed invoice an agent may read, by its address.
fn one(loaded: &Loaded, consent: &Consent, address: &str) -> Result<(Filed, ties::World), String> {
    let (all, world) = read_all(loaded)?;
    let found = all.into_iter().find(|f| f.address() == address).ok_or_else(|| format!("Sioul keeps no filed invoice at “{}”: filed_invoices lists them.", crate::one_line(address)))?;
    if allowed(consent, &found, &ties::ties(&found, &world)) { Ok((found, world)) } else { Err(access::kept("This invoice")) }
}

/// Every field agents read of one (`fields::readable("filed-invoice")`).
fn fields_of(filed: &Filed, tied: &ties::Ties) -> Map<String, Value> {
    let mut out: Map<String, Value> = filed::FIELDS.iter().map(|f| (f.to_string(), json!(filed.get(f)))).collect();
    let known: Map<String, Value> = filed::FIELDS.iter().filter_map(|f| Some((f.to_string(), json!(filed.way(f)?.word())))).collect();
    let client = match &tied.client {
        Tie::None => json!({ "tie": "none", "items": [] }),
        Tie::Hand(one) | Tie::Found(one) => json!({ "tie": tied.client.word(), "items": [one] }),
        Tie::Offered(all) => json!({ "tie": "offered", "items": all }),
    };
    for (key, value) in [
        ("address", json!(filed.address())),
        ("file_name", json!(filed.file_name())),
        ("file_type", json!(filed.record.kind)),
        ("file_size", json!(filed.record.size)),
        ("file_sha256", json!(filed.record.sha256)),
        ("state", json!(filed.state.word())),
        ("source", json!(filed.source())),
        ("filed_on", json!(filed.filed_on().map(|d| d.to_string()).unwrap_or_default())),
        ("known_by", Value::Object(known)),
        ("missing", json!(filed.missing())),
        ("client", client),
        ("project", json!(tied.project)),
        ("event", json!(tied.event)),
        ("others", json!(tied.others)),
    ] {
        out.insert(key.to_string(), value);
    }
    out
}

fn line_of(s: &Session, filed: &Filed) -> String {
    format!("{} · {}", filed_row(s, filed), filed.address())
}

/// `filed_invoices`: every one, the newest first; or one, by its `address`.
pub fn filed_invoices(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    if let Some(address) = args.text("address")? {
        let (found, world) = one(&loaded, &consent, &address)?;
        return Ok(Answer { text: line_of(s, &found), data: json!({ "fields": fields_of(&found, &ties::ties(&found, &world)) }) });
    }
    let (all, world) = read_all(&loaded)?;
    let shown: Vec<(&Filed, ties::Ties)> = all.iter().map(|f| (f, ties::ties(f, &world))).filter(|(f, t)| allowed(&consent, f, t)).collect();
    let kept = all.len() - shown.len();
    let mut lines: Vec<String> = shown.iter().map(|(f, _)| line_of(s, f)).collect();
    if all.is_empty() {
        lines.push("No filed invoice: file_invoice files one from its file.".into());
    }
    lines.extend(access::left_out(kept));
    let invoices: Vec<Value> = shown.iter().map(|(f, t)| Value::Object(fields_of(f, t))).collect();
    Ok(Answer { text: lines.join("\n"), data: json!({ "invoices": invoices, "kept_from_agents": kept }) })
}

/// This device's life file, and its text now: what Undo puts back.
fn life_now() -> (PathBuf, Option<String>) {
    let path = lives::own_path(&invoice::folder(), &device());
    let text = crate::files::read_to_string(&path).ok();
    (path, text)
}

/// What names it in the window's line.
fn title_of(filed: &Filed) -> String {
    let title = filed.title();
    if title.is_empty() { filed.address() } else { title }
}

/// The files the store holds of one: its original and its record.
fn files_of(address: &str) -> Vec<PathBuf> {
    let Some(key) = filed::parse_address(address) else { return Vec::new() };
    let Ok(entries) = crate::files::read_dir(invoice::folder().join(filed::FOLDER)) else { return Vec::new() };
    entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == key)).collect()
}

/// `file_invoice`: one file filed, from the folders an agent may file from.
pub fn file_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    super::write::may_write(&consent, &[])?;
    let source = super::filing::source_file(s, args, &consent, false)?.ok_or("“file” is needed: the whole path of the invoice's file.")?;
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let from = args.line("source")?.unwrap_or_default();
    let (life, before) = life_now();
    let there: BTreeSet<PathBuf> = files_in(&invoice::folder().join(filed::FOLDER));
    let address = match file_one(s, &source, &from)? {
        Outcome::NotOne(why) => return Err(not_filed(s, &name, why)),
        Outcome::Filed(address) => address,
        Outcome::Known { address, repaired } => {
            // Kept from agents, it is not said to be there.
            let (found, _) = one(&loaded, &access::of(s, &loaded), &address)?;
            let text = if repaired { "Filed already; its original was not whole here, and is again." } else { "Filed already: nothing changed." };
            return Ok(Answer { text: format!("{text} {}", line_of(s, &found)), data: json!({ "address": address, "filed": false, "repaired": repaired }) });
        }
    };
    // Undo takes out what this filing made, and puts the words back.
    let mut files = vec![FileChange::of(&life, before)];
    files.extend(files_of(&address).iter().filter(|p| !there.contains(*p)).map(|p| FileChange::made(p)));
    let filed = filed::find(&invoice::folder(), &address)?.ok_or("The invoice was filed, and taken out since.")?;
    super::items::say_in_window(s.say("agent-filed-invoice-made", &[("title", title_of(&filed))]), files);
    // Filed, it may be about a client kept from agents: said filed, nothing of it told.
    if kept(&loaded).contains(&address) {
        return Ok(Answer { text: "Filed, and kept from agents: it may be about a client whose file is. Said in Sioul's window with Undo.".into(), data: json!({ "filed": true }) });
    }
    Ok(Answer { text: format!("Filed: {}. Said in Sioul's window with Undo.", line_of(s, &filed)), data: json!({ "address": address, "filed": true }) })
}

fn files_in(folder: &Path) -> BTreeSet<PathBuf> {
    crate::files::read_dir(folder).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).collect()
}

/// `update_filed_invoice`: what it says, as the person's word, and its ties.
/// Every value is checked before anything is written.
pub fn update_filed_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    let address = args.needed("address")?;
    let given = match args.raw("fields") {
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err("“fields” is an object: a field of filed_invoices and its value.".into()),
        None => Map::new(),
    };
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let (found, world) = one(&loaded, &consent, &address)?;
    let tied = ties::ties(&found, &world);
    let (writable, readable) = (sioul_core::fields::writable("filed-invoice"), sioul_core::fields::readable("filed-invoice"));
    if let Some(key) = given.keys().find(|k| !writable.contains(*k)) {
        return Err(if readable.contains(key) { format!("“{key}” is read only: a fact of its file, or computed.") } else { format!("“{key}” is no field of a filed invoice: filed_invoices gives its fields.") });
    }
    let fields = super::fields::changed("filed-invoice", &fields_of(&found, &tied), &given)?;
    let mut texts: Vec<(String, String)> = Vec::new();
    for (key, value) in &fields {
        match value {
            Value::String(text) => texts.push((key.clone(), text.trim().to_string())),
            Value::Null => texts.push((key.clone(), String::new())),
            _ => return Err(format!("“{key}” is a text.")),
        }
    }
    let value = |key: &str| texts.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    // The ties checked first, then what it says: nothing is written of a change refused.
    let client = value("client").map(|c| c.trim_start_matches(for_invoices::PREFIX).to_string());
    let door = match &client {
        None => None,
        Some(id) => {
            let Opening::Open(door) = opening() else { return Err("The person's clients are not open on this computer yet: no client can be tied.".into()) };
            if !id.is_empty() && !world.clients.iter().any(|c| c.id == *id) {
                return Err(format!("No client “{}” here: a client's id, as list_projects and find give them.", crate::one_line(id)));
            }
            Some(door)
        }
    };
    let mut others = Vec::new();
    for (key, kind) in [("project", links::Kind::Project), ("event", links::Kind::Event)] {
        let Some(other) = value(key) else { continue };
        if other.is_empty() {
            return Err(format!("To untie its {key}, use unlink with its address."));
        }
        if links::kind_of(&other) != kind {
            return Err(format!("“{key}” is an address: sioul:{key}/…"));
        }
        others.push((key, super::write::known(&loaded.world(), &consent, &other)?));
    }
    let says: Vec<(&str, &str)> = texts.iter().filter(|(k, _)| filed::FIELDS.contains(&k.as_str())).map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let mut said: Vec<String> = Vec::new();
    let mut files: Vec<FileChange> = Vec::new();
    let (life, before) = life_now();
    let dir = invoice::folder();
    if !filed::set_fields(&dir, &device(), &address, &says, jiff::Timestamp::now().as_millisecond())?.is_empty() {
        said.push(s.tr.text("agent-filed-invoice-field", None));
        files.push(FileChange::of(&life, before));
    }
    if let (Some(door), Some(client)) = (door, client) {
        let was: Vec<String> = world.client.get(&address).cloned().into_iter().collect();
        let paths: Vec<PathBuf> = was.iter().chain(std::iter::once(&client)).filter(|id| !id.is_empty()).map(|id| ties::client_tie_file(id, &address)).collect();
        let kept: Vec<(PathBuf, Option<String>)> = paths.into_iter().map(|p| (p.clone(), crate::files::read_to_string(&p).ok())).collect();
        if client.is_empty() {
            for id in &was {
                ties::untie_client(door.as_ref(), &found, id)?;
            }
        } else {
            ties::tie_client(door.as_ref(), &found, &client, &was)?;
        }
        files.extend(kept.into_iter().map(|(path, before)| FileChange::of(&path, before)));
        said.push(s.tr.text("agent-external-client", None));
    }
    for (key, other) in others {
        let (_, change) = super::write::tie(s, &loaded, &address, &other)?;
        files.extend(change);
        said.push(s.tr.text(&format!("agent-external-{key}"), None));
    }
    files.retain(|f| f.before != f.after);
    if !files.is_empty() {
        super::items::say_in_window(s.say("agent-external-invoice", &[("title", title_of(&found)), ("what", said.join(", "))]), files);
    }
    let written: Vec<&String> = fields.keys().collect();
    let text = if said.is_empty() { "Nothing to change.".to_string() } else { format!("Written: {}. Said in Sioul's window with Undo.", written.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(", ")) };
    Ok(Answer { text, data: json!({ "address": address, "written": written }) })
}

/// `delete_filed_invoice`: one taken out of Sioul; its original stays for Undo.
pub fn delete_filed_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    let address = args.needed("address")?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let (found, _) = one(&loaded, &consent, &address)?;
    let (life, before) = life_now();
    match filed::remove(&invoice::folder(), &device(), &address, args.flag("confirmed")?, jiff::Timestamp::now().as_millisecond())? {
        Removal::Ask => Err("The person issued this invoice elsewhere, and it is numbered: ask them whether it really goes, then give confirmed: true.".into()),
        Removal::NotThere => Err("It was taken out already.".into()),
        Removal::Removed => {
            super::items::say_in_window(s.say("agent-filed-invoice-removed", &[("title", title_of(&found))]), vec![FileChange::of(&life, before)]);
            Ok(Answer { text: "Taken out of Sioul; its original stays 31 days. Said in Sioul's window with Undo.".into(), data: json!({ "address": address }) })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use for_invoices::AroundClient;

    /// Kept for a client's health: the one tied, and any with a party's name,
    /// whatever the direction says; every one while nothing can be told.
    #[test]
    fn one_that_may_be_about_a_client_with_a_health_mark_is_kept() {
        let dir = std::env::temp_dir().join(format!("sioul-filed-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let words = sioul_core::words::Words::builtin();
        let bytes = b"%PDF-1.7 no data";
        let offer = filed::Offer { bytes, name: "scan.pdf", ..filed::Offer::default() };
        let day = jiff::civil::date(2026, 12, 1);
        let Outcome::Filed(address) = filed::file(&dir, "desk", &offer, &Default::default(), &words, day, 1_000).unwrap() else { panic!("not filed") };
        filed::set_fields(&dir, "desk", &address, &[("buyer", "Exemple Marie")], 2_000).unwrap();
        let all = filed::all(&dir).unwrap();
        let client = |id: &str, name: &str| AroundClient { id: id.into(), name: name.into(), cards: Vec::new(), mark: String::new() };
        let mut world = ties::World { clients: vec![client("c-1", "Marie Exemple"), client("c-2", "Autre")], ..ties::World::default() };
        let marked = |id: &'static str| move |asked: &str| asked == for_invoices::client_uri(id);
        assert_eq!(kept_among(&all, &world, &marked("c-1")).len(), 1, "by its buyer's name");
        assert!(kept_among(&all, &world, &marked("c-2")).is_empty());
        world.client.insert(address, "c-2".into());
        assert_eq!(kept_among(&all, &world, &marked("c-2")).len(), 1, "by the client tied");
        assert!(kept_among(&all, &world, &|_| false).is_empty());
        assert_eq!(kept_among(&all, &world, &|_| true).len(), 1, "nothing can be told");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
