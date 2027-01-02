// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Keeping, giving and erasing a client's file (docs/clients.md, "Keeping,
//! giving, erasing"), and joining two clients that are one (Same as…).
//!
//! - **Archive** takes a client out of the lists; Sioul archives by itself
//!   only once the person set keeping times and "archive by itself"
//!   (`due_to_archive`), and **never erases by itself**: `reached_end` only
//!   counts those whose keeping time is over, for a yearly sentence.
//! - **Export for them…**: the notes in Markdown, the rows as JSON (GDPR
//!   art. 20), the attachments, in the folder tree (`export`); the readable
//!   PDF is the view's.
//! - **Erase…** goes through the store's purge: the file and its earlier
//!   versions on this device; what stays is said (issued invoices, the
//!   cards, past events). Refused within keeping times set by a health
//!   professional. A small mark, `data/clients/erased/<id>.toml` (an id and
//!   a day, no name), travels with the part: each other device purges that
//!   client's folder when it reads it (`apply_erased`), and again whatever
//!   an older copy brings later, so that an erased client never comes back.

use super::door::Door;
use super::record::{self, Client};
use super::template::{FieldDef, FieldType, FolderDef, KindDef, Settings};
use super::ties::{Index, KeptIn, Tie, TieHow};
use super::{Error, file};
use jiff::civil::Date;
use std::collections::{BTreeMap, BTreeSet};

/// Every file of a client in the store, its record last.
fn files_of(door: &dyn Door, id: &str) -> Result<Vec<String>, Error> {
    let folder = record::folder(id);
    let mut out = Vec::new();
    for f in door.folders(&folder)? {
        out.extend(door.list(&f)?);
    }
    out.extend(door.list(&folder)?.into_iter().filter(|p| !p.ends_with("/client.toml")));
    out.sort();
    out.dedup();
    out.push(record::record_path(id));
    Ok(out)
}

// ---------------------------------------------------------------- archive

/// Archived on `day`, or brought back.
pub fn archive(door: &dyn Door, id: &str, day: Option<Date>) -> Result<Client, Error> {
    record::archive(door, id, day)
}

fn years_after(day: Date, years: u32) -> Option<Date> {
    day.checked_add(jiff::Span::new().years(i64::from(years))).ok()
}

/// The clients Sioul archives by itself today: only while "archive by
/// itself" is on and an active time is set, those whose last contact is
/// that long ago, and whose last coming back from the archive is too. A
/// client with no dated tie is never archived by itself.
pub fn due_to_archive(clients: &[Client], index: &Index, settings: &Settings, today: Date) -> Vec<String> {
    let p = &settings.protect;
    if !p.archive_by_itself || p.active_years == 0 {
        return Vec::new();
    }
    clients
        .iter()
        .filter(|c| c.listed() && c.archived.is_none())
        .filter(|c| {
            let facts = index.facts(&c.id, today);
            facts.next.is_none() && facts.last.map(|l| c.brought_back.map_or(l, |b| b.max(l))).and_then(|l| years_after(l, p.active_years)).is_some_and(|end| end <= today)
        })
        .map(|c| c.id.clone())
        .collect()
}

/// The years offered for "Archive by itself" (Clients ▸ ⚙); a file may say another.
pub const YEARS: [u32; 5] = [1, 2, 3, 5, 10];

/// The keeping times Clients ▸ ⚙ offers, in years after the last contact (`reached_end`).
pub const KEPT_YEARS: [u32; 5] = [3, 5, 10, 20, 30];

/// Archives today the clients whose time is over (`due_to_archive`), and
/// gives their ids. In doubt, a client stays in the lists: one tied to an
/// appointment that repeats (its next times are not dated here) or to a
/// project still open, one whose notes or attachments are newer, or whose
/// file does not read.
pub fn archive_by_itself(door: &dyn Door, clients: &[Client], index: &Index, settings: &Settings, events: &[crate::agenda::EventRef], projects: &[crate::projects::Project], today: Date) -> Result<Vec<String>, Error> {
    let due = due_to_archive(clients, index, settings, today);
    if due.is_empty() {
        return Ok(due);
    }
    let mut lively: BTreeSet<String> = events.iter().filter(|e| e.recurring && !e.cancelled).map(|e| crate::links::event_uri(&e.uid)).collect();
    lively.extend(projects.iter().filter(|p| matches!(p.state(), crate::projects::State::Open | crate::projects::State::Waiting)).map(|p| crate::links::project_uri(&p.id)));
    let back: BTreeMap<&str, Date> = clients.iter().filter_map(|c| Some((c.id.as_str(), c.brought_back?))).collect();
    let mut archived = Vec::new();
    for id in due {
        if index.of_client(&id).iter().any(|t| lively.contains(&t.other)) {
            continue;
        }
        let (Ok(notes), Ok(files)) = (file::notes(door, &id), file::attachments(door, &id)) else { continue };
        if notes.damaged + files.damaged > 0 {
            continue;
        }
        let made = notes.items.iter().map(|n| n.made.as_str()).chain(files.items.iter().map(|a| a.made.as_str())).filter_map(|m| m.get(..10)?.parse::<Date>().ok()).chain(back.get(id.as_str()).copied()).max();
        if made.and_then(|m| years_after(m, settings.protect.active_years)).is_some_and(|end| end > today) {
            continue;
        }
        archive(door, &id, Some(today))?;
        archived.push(id);
    }
    Ok(archived)
}

/// The clients put away whose keeping time set is over: the page says how
/// many and which (`view::page`); never erased by Sioul.
pub fn reached_end(clients: &[Client], index: &Index, settings: &Settings, today: Date) -> Vec<String> {
    let years = settings.protect.kept_years;
    if years == 0 {
        return Vec::new();
    }
    clients
        .iter()
        .filter(|c| c.listed() && c.archived.is_some())
        .filter(|c| index.last_contact(&c.id, today).and_then(|l| years_after(l, years)).is_some_and(|end| end <= today))
        .map(|c| c.id.clone())
        .collect()
}

/// Where the day the person saw how many files are past their time is kept, on this device.
pub fn past_seen_path() -> std::path::PathBuf {
    crate::config::state_dir().join("clients-past-seen")
}

/// Whether the clients' page says it at its head today (`reached_end` finding some): once a
/// year, from the day it was last seen. A day that does not read, or still to come (a clock set
/// ahead then), is none: said, rather than silent.
pub fn past_word_due(path: &std::path::Path, today: Date) -> bool {
    let seen = crate::files::read_to_string(path).ok().and_then(|text| text.trim().parse::<Date>().ok());
    seen.filter(|day| *day <= today).and_then(|day| years_after(day, 1)).is_none_or(|end| end <= today)
}

/// The word seen `today`: not said again for a year on this device.
pub fn past_word_seen(path: &std::path::Path, today: Date) -> std::io::Result<()> {
    crate::filelock::replace(path, today.to_string().as_bytes())
}

/// The last day each client with a file came to an appointment, noted beside
/// its record while the calendar says it (`super::came`): an appointment
/// deleted or let go at the end of a care leaves the day the keeping time
/// counts from. It only goes forward. Every client is tried: one whose day
/// can't be noted costs the others nothing, and is said. How many were noted.
pub fn note_came(door: &dyn Door, clients: &[Client], index: &Index, today: Date) -> usize {
    let mut noted = 0;
    for c in clients {
        let Some((day, of)) = index.came_at(&c.id, today).filter(|(day, _)| index.noted(&c.id) < Some(*day)) else { continue };
        let note = |id: &str| -> Result<bool, Error> {
            // A description that does not open is a file all the same.
            let held = file::has_file(door, id).or_else(|e| if matches!(e, Error::Damaged(_)) { Ok(true) } else { Err(e) })?;
            // Erased or deleted meanwhile: nothing of it is written again.
            let stands = || match record::read(door, id) {
                Ok(there) => Ok(there.is_some()),
                Err(Error::Damaged(_)) => Ok(true),
                Err(e) => Err(e),
            };
            Ok(held && stands()? && super::came::note(door, id, day, of)?)
        };
        match note(&c.id) {
            Ok(done) => noted += usize::from(done),
            Err(e) => eprintln!("sioul: clients: the last day a client came is not noted: {e}"),
        }
    }
    noted
}

// ---------------------------------------------------------------- erase

/// What stays once a client is erased, said before and after.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stays {
    /// Issued invoices naming it, by number: kept ten years, never erased.
    pub invoices: Vec<String>,
    /// Drafts naming it, by address: they keep their frozen client and name no client after.
    pub drafts: Vec<String>,
    /// Projects naming it, by address: their `client` names nothing after.
    pub projects: Vec<String>,
    /// Its cards: kept, offered to be removed apart.
    pub cards: Vec<String>,
    /// Past events tied to it: kept, offered apart.
    pub events: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Erased {
    pub removed: usize,
    pub stays: Stays,
}

/// Whether a tie is an invoice billing the client or one of its rows: what the invoice says itself,
/// or an external one, whose client is a tie file. One only linked with it is someone else's.
pub fn bills(tie: &Tie) -> bool {
    matches!(tie.kept, KeptIn::Invoice | KeptIn::InvoiceLine) || (tie.how == TieHow::Invoice && tie.other.starts_with(crate::invoice::external::ADDRESS))
}

/// What stays if client `id` is erased.
pub fn stays(client: &Client, index: &Index) -> Stays {
    let mut out = Stays { cards: client.cards.clone(), ..Stays::default() };
    for tie in index.of_client(&client.id) {
        match tie.how {
            _ if bills(tie) && tie.other.starts_with("sioul:invoice/") => out.invoices.push(tie.title.clone()),
            _ if bills(tie) => out.drafts.push(tie.other.clone()),
            TieHow::Project if tie.kept == KeptIn::Project => out.projects.push(tie.other.clone()),
            TieHow::Appointment => out.events.push(tie.other.clone()),
            _ => {}
        }
    }
    for list in [&mut out.invoices, &mut out.drafts, &mut out.projects] {
        list.sort();
        list.dedup();
    }
    out.events.sort();
    out.events.dedup();
    out
}

/// The day the keeping time set for these records of one client ends, while it is to come.
fn kept_until(door: &dyn Door, all: &[&Client], settings: &Settings, index: &Index, today: Date) -> Result<Option<Date>, Error> {
    let years = settings.protect.kept_years;
    if years == 0 {
        return Ok(None);
    }
    Ok(last_said(door, all, index, today)?.and_then(|last| years_after(last, years)).filter(|end| *end > today))
}

/// The day to say before client `id` is erased: the end of the keeping time
/// set, while it is to come, for a file that holds health (or that cannot be
/// told free of it), as long as the question of the health profession has no
/// answer. A yes refuses the erase (`erase`), a no asks for nothing.
pub fn said_kept_until(door: &dyn Door, id: &str, settings: &Settings, index: &Index, today: Date) -> Result<Option<Date>, Error> {
    if !settings.protect.health_profession.is_empty() {
        return Ok(None);
    }
    let client = record::read(door, id)?.ok_or(Error::NotFound)?;
    let joined = record::joined_into(door, id)?;
    let all: Vec<&Client> = std::iter::once(&client).chain(joined.iter()).collect();
    let end = kept_until(door, &all, settings, index, today)?;
    Ok(end.filter(|_| file::holds_health(door, id, settings).unwrap_or(true)))
}

/// Client `id` erased through the store's purge: everything ever written
/// under its folder, parts removed earlier included, with their earlier
/// versions; the records of clients joined into it; its profile in
/// `profiles` (`sioul-clients.toml`), so that no device makes it again. What
/// stays is returned. Refused within the keeping time set, for a health
/// professional's file (`Error::KeptUntil`).
pub fn erase(door: &dyn Door, id: &str, settings: &Settings, index: &Index, today: Date, profiles: Option<&std::path::Path>) -> Result<Erased, Error> {
    let client = record::read(door, id)?.ok_or(Error::NotFound)?;
    // Those joined into it through another too: each has a record of its own.
    let joined = record::joined_into(door, id)?;
    let all: Vec<&Client> = std::iter::once(&client).chain(joined.iter()).collect();
    if settings.protect.health_profession()
        && let Some(end) = kept_until(door, &all, settings, index, today)?
    {
        return Err(Error::KeptUntil(end));
    }
    let stays = stays(&client, index);
    // The marks first: an erase cut half way is finished by `apply_erased`, here and on every device.
    for c in &all {
        door.write(&erased_path(&c.id), format!("day = \"{today}\"\n").as_bytes(), super::door::Expect::Any)?;
    }
    super::moving::note_moved(door, &all.iter().map(|c| format!("client:{}", c.id)).collect::<Vec<_>>())?;
    let mut removed = 0;
    for c in &all {
        removed += door.purge_under(&record::folder(&c.id))?;
    }
    // Their profiles out of the file: no move makes them again, here or on a device that reads it.
    if let Some(file) = profiles {
        for c in all.iter().filter(|c| !c.profile.is_empty()) {
            super::remove(file, &c.profile).map_err(Error::profiles)?;
        }
    }
    // An extension's person erased stays erased, the joined ones' too: no refresh makes them clients again.
    for c in all.iter().filter(|c| !c.mark.is_empty()) {
        super::extension::mark_declined(door, &c.mark, today)?;
    }
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(Erased { removed, stays })
}

/// The folder of the marks of clients erased (`erase`): not a client's.
pub const ERASED: &str = "erased";

/// Where the mark of client `id` erased is kept.
pub fn erased_path(id: &str) -> String {
    format!("{}/{ERASED}/{id}.toml", record::ROOT)
}

/// Every client erased here or on another device, by id.
pub fn erased(door: &dyn Door) -> Result<Vec<String>, Error> {
    let folder = format!("{}/{ERASED}", record::ROOT);
    Ok(door.list(&folder)?.iter().filter_map(|p| super::door::name_of(p).strip_suffix(".toml")).filter(|id| super::address::valid_id(id)).map(str::to_string).collect())
}

/// Which erased clients this device purged already, with the day: this
/// device's own note (in its sealed state, never shared), so that each is
/// purged here once, its earlier versions with it, and again only when a
/// file of it comes back.
pub const PURGED_HERE: &str = "state/clients/purged.toml";

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct PurgedHere {
    purged: std::collections::BTreeMap<String, String>,
}

/// What a mark of a client erased asks, on this device: everything of that
/// client's folder purged, its earlier versions with it (another device's
/// erase, whose removals arrived as removals; an erase cut half way), once,
/// and again whenever a file of it comes back (an older copy, a backup put
/// back). The ids purged now.
pub fn apply_erased(door: &dyn Door) -> Result<Vec<String>, Error> {
    let erased = erased(door)?;
    if erased.is_empty() {
        return Ok(Vec::new());
    }
    let here: PurgedHere = match door.read_text(PURGED_HERE)? {
        Some((text, _)) => toml::from_str(&text).unwrap_or_default(),
        None => PurgedHere::default(),
    };
    let mut purged = Vec::new();
    // Before the purges, which would take what they brought with them.
    let (waits, unread) = give_back(door, &erased.iter().cloned().collect())?;
    for id in erased {
        let folder = record::folder(&id);
        // A copy a sharing kept beside a part is one of its files too, though no list names it.
        let back = !door.list(&folder)?.is_empty() || !door.folders(&folder)?.is_empty() || !door.copies(&folder)?.is_empty();
        // What is left there may be what a client whose record does not open brought: it waits for it.
        if unread && holds_parts(door, &id)? {
            continue;
        }
        // A part another client brought that does not open is not taken with the rest: everything
        // else goes, and the folder is looked at again at each pass until that part opens.
        if waits.iter().any(|w| w.starts_with(&format!("{folder}/"))) {
            for path in files_of(door, &id)?.into_iter().filter(|p| !waits.contains(p)) {
                door.purge(&path)?;
            }
            for copy in door.copies(&folder)? {
                door.remove_copy(&copy)?;
            }
            continue;
        }
        if back || !here.purged.contains_key(&id) {
            door.purge_under(&folder)?;
            purged.push(id);
        }
    }
    if !purged.is_empty() {
        let day = jiff::Zoned::now().date().to_string();
        door.update(PURGED_HERE, &mut |now| {
            let mut file: PurgedHere = now.and_then(|b| std::str::from_utf8(b).ok()).and_then(|t| toml::from_str(t).ok()).unwrap_or_default();
            for id in &purged {
                file.purged.entry(id.clone()).or_insert_with(|| day.clone());
            }
            toml::to_string(&file).map(|t| Some(t.into_bytes())).map_err(|_| Error::Refused("record"))
        })?;
        crate::changes::said(crate::changes::Kind::Clients);
    }
    Ok(purged)
}

// ---------------------------------------------------------------- export

/// A name safe as a file's in any system, never empty.
fn safe(name: &str, fallback: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    let cleaned: String = cleaned.chars().take(100).collect();
    if cleaned.is_empty() { fallback.to_string() } else { cleaned }
}

/// A file's path made unique among those taken: "Notes (2).md"; two that
/// differ by case alone are one file on many systems.
fn unique(taken: &mut BTreeSet<String>, path: String) -> String {
    if taken.insert(path.to_lowercase()) {
        return path;
    }
    let (stem, ext) = match path.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.contains('/') => (s.to_string(), format!(".{e}")),
        _ => (path.clone(), String::new()),
    };
    let found = (2..).map(|n| format!("{stem} ({n}){ext}")).find(|p| !taken.contains(&p.to_lowercase())).expect("a free name");
    taken.insert(found.to_lowercase());
    found
}

/// What an export holds: each file's path in the folder tree, and its bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Export {
    pub files: Vec<(String, Vec<u8>)>,
}

/// A field's value as an export says it: a choice by its name, supplies and
/// attachments as lists, each by its name, words as the page says them (`words`, `Row::in_words`),
/// everything else as it is kept.
fn json(def: Option<&FieldDef>, words: Option<String>, value: &toml::Value, supply: &dyn Fn(&str) -> String, files: &BTreeMap<String, String>) -> serde_json::Value {
    let choice = |id: &str| def.map_or(id, |d| d.choice_name(id)).to_string();
    match (def.map(|d| &d.kind), value) {
        (Some(FieldType::Supply), raw) if file::uses(raw).is_some() => used(&file::uses(raw).unwrap_or_default(), supply),
        (Some(FieldType::Attachment), raw) if file::held_files(raw).is_some() => file::held_files(raw).unwrap_or_default().into_iter().map(|id| files.get(&id).cloned().unwrap_or(id)).collect(),
        _ if words.is_some() => words.into(),
        (_, toml::Value::Array(ids)) => ids.iter().map(|v| v.as_str().map_or_else(|| serde_json::to_value(v).unwrap_or_default(), |id| choice(id).into())).collect(),
        _ => serde_json::to_value(value).unwrap_or(serde_json::Value::Null),
    }
}

/// Supplies used, each by its name with its quantity.
fn used(all: &[file::SupplyUse], supply: &dyn Fn(&str) -> String) -> serde_json::Value {
    all.iter().map(|s| serde_json::json!({ "name": supply(&s.id), "quantity": s.quantity })).collect()
}

/// The name each field of `rows` is exported by, by its id: the template's,
/// those of the fields still in it first; a name two fields have is given a number.
fn field_names(def: Option<&KindDef>, rows: &[file::Row]) -> BTreeMap<String, String> {
    let of = |id: &str| def.and_then(|k| k.field.get(id));
    let mut ids: Vec<&String> = rows.iter().flat_map(|r| r.fields.keys()).collect::<BTreeSet<_>>().into_iter().collect();
    ids.sort_by_key(|id| of(id).map_or((2, 0), |d| (u32::from(d.removed > 0), d.place)));
    let mut taken = BTreeSet::new();
    let mut out = BTreeMap::new();
    for id in ids {
        let base = of(id).map(|d| d.name.trim()).filter(|n| !n.is_empty()).unwrap_or(id);
        let name = std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base} ({n})"))).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or_else(|| id.clone());
        taken.insert(name.to_lowercase());
        out.insert(id.clone(), name);
    }
    out
}

/// Export for them…: `client.json` (its name and billing identity), the
/// description, the notes in Markdown and the attachments in their folders
/// (named by the template's words), and each kind's rows as JSON, its
/// fields and their choices by their names, with everything each used
/// (`supplies`; `supply`: a supply's name by its id). A file that does not open is left out and
/// counted in `client.json`.
pub fn export(door: &dyn Door, id: &str, settings: &Settings, profiles: &super::Clients, contacts: &[crate::contacts::Contact], supply: &dyn Fn(&str) -> String) -> Result<Export, Error> {
    let client = record::find(door, id)?.ok_or(Error::NotFound)?;
    let id = client.id.clone();
    let mut out = Export::default();
    let mut taken = BTreeSet::new();
    let folder_name = |folder: &str| -> String {
        if folder.is_empty() {
            return String::new();
        }
        let def = settings.folder.get(folder).or_else(|| client.own_folders.get(folder));
        let name = safe(def.map_or(folder, |f| f.name.as_str()), folder);
        match def.map(|f| f.parent.as_str()).filter(|p| !p.is_empty()) {
            Some(parent) => format!("{}/{name}/", safe(settings.folder.get(parent).map_or(parent, |f| f.name.as_str()), parent)),
            None => format!("{name}/"),
        }
    };
    // A damaged part costs itself, said in `client.json`, never the whole export.
    let mut damaged = 0;
    match file::description(door, &id) {
        Ok(Some(d)) => out.files.push((unique(&mut taken, "description.md".into()), d.text.into_bytes())),
        Ok(None) => {}
        Err(Error::Damaged(_)) => damaged += 1,
        Err(e) => return Err(e),
    }
    let notes = file::notes(door, &id)?;
    damaged += notes.damaged;
    for head in notes.items {
        let note = match file::note(door, &id, &head.id) {
            Ok(Some(note)) => note,
            Ok(None) => continue,
            Err(Error::Damaged(_)) => {
                damaged += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        let name = safe(if note.title.trim().is_empty() { &note.id } else { &note.title }, &note.id);
        let path = unique(&mut taken, format!("{}{name}.md", folder_name(&note.folder)));
        let body = if note.title.trim().is_empty() { note.text.clone() } else { format!("# {}\n\n{}", note.title.trim(), note.text) };
        out.files.push((path, body.into_bytes()));
    }
    let attachments = file::attachments(door, &id)?;
    damaged += attachments.damaged;
    let files: BTreeMap<String, String> = attachments.items.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
    for a in attachments.items {
        match file::attachment_bytes(door, &id, &a.id) {
            Ok(bytes) => {
                let path = unique(&mut taken, format!("{}{}", folder_name(&a.folder), safe(&a.name, &a.id)));
                out.files.push((path, bytes));
            }
            Err(Error::Damaged(_)) | Err(Error::NotFound) => damaged += 1,
            Err(e) => return Err(e),
        }
    }
    let heads = file::rows(door, &id)?;
    damaged += heads.damaged;
    let kinds: BTreeSet<String> = heads.items.iter().map(|h| h.kind.clone()).collect();
    for kind in kinds {
        let rows = file::rows_of_kind(door, &id, &kind)?;
        damaged += rows.damaged;
        let def = settings.kind.get(&kind);
        let names = field_names(def, &rows.items);
        let list: Vec<serde_json::Value> = rows
            .items
            .iter()
            .map(|r| {
                let said = |f: &String, v: &toml::Value| {
                    let field = def.and_then(|k| k.field.get(f));
                    json(field, field.and_then(|d| r.in_words(d, f)), v, supply, &files)
                };
                let fields: serde_json::Map<String, serde_json::Value> = r.fields.iter().map(|(f, v)| (names.get(f).unwrap_or(f).clone(), said(f, v))).collect();
                let mut one = serde_json::json!({ "id": r.id, "when": r.when, "fields": fields });
                let all = r.used(def);
                if !all.is_empty() {
                    one["supplies"] = used(&all, supply);
                }
                one
            })
            .collect();
        let name = safe(def.map_or(kind.as_str(), |k| k.name.as_str()), &kind);
        let path = unique(&mut taken, format!("records/{name}.json"));
        out.files.push((path, serde_json::to_vec_pretty(&serde_json::json!({ "kind": def.map_or(kind.as_str(), |k| k.name.as_str()), "rows": list })).unwrap_or_default()));
    }
    // Its billing identity where it lives now: its profile's until the gate (`billing_of`).
    let billing = serde_json::to_value(client.billing_of(profiles)).unwrap_or(serde_json::Value::Null);
    let head = serde_json::json!({ "name": client.shown_name(contacts), "billing": billing, "since_archived": client.archived.map(|d| d.to_string()), "left_out": damaged });
    out.files.insert(0, (unique(&mut taken, "client.json".into()), serde_json::to_vec_pretty(&head).unwrap_or_default()));
    Ok(out)
}

// ---------------------------------------------------------------- Same as…

/// Same as…: two clients that are one human joined. **The smaller id is
/// always kept**, whichever way the person said it, so that two joins said
/// in opposite directions on two devices end as one client. The other's
/// cards, rows, notes, attachments and ties move to the one kept; its
/// description is added below; every key of its record is merged (the mark
/// kept from agents if either has it, the earlier agreement, its own
/// folders, its profile, mark and origin where the kept one has none, its
/// billing where the kept one has none); its record only redirects from then
/// on (`joined`). Clients joined into it stay so, and are found through it
/// (`record::find`): should the kept one be erased by a device that did not
/// know of this join, the other stands again with them (`give_back`).
pub fn same_as(door: &dyn Door, a: &str, b: &str) -> Result<Client, Error> {
    if a == b {
        return Err(Error::Refused("the same client"));
    }
    let (keep, other) = if a < b { (a, b) } else { (b, a) };
    let from = record::read(door, other)?.ok_or(Error::NotFound)?;
    let into = record::read(door, keep)?.ok_or(Error::NotFound)?;
    merge(door, &into, &from)?;
    // The one kept stays put away only when both were: an active client never leaves the lists by a join.
    if into.archived.is_some() && from.archived.is_none() {
        record::archive(door, keep, None)?;
    }
    // Redirected first: a join cut half way is finished by the next pass (`bring_late`).
    // One person now: kept from agents if either was, and the joined ones too, should one of them stand by itself again.
    let kept = (into.kept_from_agents || from.kept_from_agents).then_some(true);
    if kept.is_some() {
        for c in record::joined_into(door, other)?.iter().filter(|c| !c.kept_from_agents) {
            record::change(door, &c.id, &record::Change { kept_from_agents: kept, ..record::Change::default() })?;
        }
    }
    record::change(door, other, &record::Change { joined: Some(keep.to_string()), kept_from_agents: kept, ..record::Change::default() })?;
    bring(door, other, keep)?;
    record::read(door, keep)?.ok_or(Error::NotFound)
}

/// A folder of a client's own once another is joined into it: theirs where it
/// has none; its own marked health where theirs is, or may be by the folder it
/// is in. None where its own stays as it is.
fn own_folder(mine: Option<&FolderDef>, theirs: &FolderDef) -> Option<FolderDef> {
    let Some(mine) = mine else { return Some(theirs.clone()) };
    let health = theirs.health || !theirs.parent.is_empty() && theirs.parent != mine.parent;
    (health && !mine.health).then(|| FolderDef { health, ..mine.clone() })
}

/// What the record `from` says that `into` does not, written on `into`.
fn merge(door: &dyn Door, into: &Client, from: &Client) -> Result<(), Error> {
    let fill = |mine: &str, theirs: &str| (mine.trim().is_empty() && !theirs.trim().is_empty()).then(|| theirs.to_string());
    let agreed = match (into.agreed, from.agreed) {
        (Some(x), Some(y)) => Some(Some(x.min(y))),
        (None, Some(y)) => Some(Some(y)),
        _ => None,
    };
    let merged = record::Change {
        add_cards: from.cards.clone(),
        name: fill(&into.name, &from.name),
        profile: fill(&into.profile, &from.profile),
        mark: fill(&into.mark, &from.mark),
        kept_from_agents: (from.kept_from_agents && !into.kept_from_agents).then_some(true),
        agreed,
        own_folders: from.own_folders.iter().filter_map(|(id, theirs)| own_folder(into.own_folders.get(id), theirs).map(|f| (id.clone(), Some(f)))).collect(),
        billing_whole: (into.billing == record::Billing::default() && from.billing != record::Billing::default()).then(|| from.billing.clone()),
        ..record::Change::default()
    };
    record::change(door, &into.id, &merged)?;
    if into.from.is_empty() && !from.from.is_empty() {
        door.update(&record::record_path(&into.id), &mut |now| {
            let Some(now) = now else { return Ok(None) };
            let mut doc: toml_edit::DocumentMut = String::from_utf8_lossy(now).parse().map_err(|_| Error::Damaged(record::record_path(&into.id)))?;
            doc["from"] = toml_edit::value(from.from.as_str());
            Ok(Some(doc.to_string().into_bytes()))
        })?;
    }
    Ok(())
}

/// The parts of client `other`, joined into `keep`, moved there, each taken
/// out once it stands there. **Nothing written is passed over**: the
/// description goes below the one there, a part that stands there with other
/// words is kept beside it as another device's version is (`super::copies`),
/// copies kept beside `other`'s parts come too. A part that does not open
/// stays where it is, for a later pass. Removed, never purged: a device that
/// has not joined yet may have changed one of them, and its earlier versions
/// stay to go back to; an erase purges joined folders whole. How many moved.
fn bring(door: &dyn Door, other: &str, keep: &str) -> Result<usize, Error> {
    let (src, dst) = (record::folder(other), record::folder(keep));
    let mut moved = 0;
    let files = files_of(door, other)?;
    note_brought(door, other, &files)?;
    for path in files {
        let rest = &path[src.len()..];
        // The last day it came stays its own: the index reads it through the join, and it has it again if freed.
        if rest == "/client.toml" || rest == CAME || rest.starts_with("/ties/") || rest == "/rows.toml" {
            continue;
        }
        let bytes = match door.read(&path) {
            Ok(Some(opened)) => opened.bytes,
            Ok(None) | Err(Error::Damaged(_)) => continue,
            Err(e) => return Err(e),
        };
        let target = format!("{dst}{rest}");
        if rest == "/description.md" {
            match file::say_below(door, keep, &String::from_utf8_lossy(&bytes)) {
                Ok(_) => {}
                // The one there does not open: this one waits where it is, and costs the other parts nothing.
                Err(Error::Damaged(_)) => continue,
                Err(e) => return Err(e),
            }
        } else {
            match door.write(&target, &bytes, super::door::Expect::Absent) {
                Ok(_) => {}
                Err(Error::Changed) => {
                    let same = match door.read(&target) {
                        Ok(there) => there.is_some_and(|o| o.bytes == bytes),
                        Err(Error::Damaged(_)) => false,
                        Err(e) => return Err(e),
                    };
                    // A text read again from its attachment is a list's kind: made again, nobody's words.
                    if !same && !rest.ends_with(".text") && !super::copies::keep_beside(door, &target, None, &bytes)? {
                        continue;
                    }
                }
                Err(e) => return Err(e),
            }
        }
        door.remove(&path)?;
        moved += 1;
    }
    for copy in door.copies(&src)? {
        let Some((main, when)) = super::copies::original(&copy) else { continue };
        let Some(bytes) = door.read_copy(&copy)? else { continue };
        let rest = &main[src.len()..];
        // Another version of the joined client's record is no version of the one kept: merged into it, as the record was.
        if rest == "/client.toml" {
            let Ok(text) = String::from_utf8(bytes) else { continue };
            let Ok(theirs) = record::parse(&copy, other, &text, 0) else { continue };
            let into = record::read(door, keep)?.ok_or(Error::NotFound)?;
            merge(door, &into, &theirs)?;
            door.remove_copy(&copy)?;
            moved += 1;
            continue;
        }
        let target = format!("{dst}{rest}");
        if super::copies::keep_beside(door, &target, Some(&when), &bytes)? {
            door.remove_copy(&copy)?;
            moved += 1;
        }
    }
    moved += super::ties::move_ties(door, other, keep)?;
    if moved > 0 {
        file::rebuild_rows(door, keep)?;
    }
    door.remove(&file::rows_path(other))?;
    Ok(moved)
}

/// The keys of a joined client's record that say what it brought to the
/// client kept: its parts by their paths under its folder, its description
/// whole, its ties by their files' names, each as it was. What goes back to
/// it when that client is erased by a device that did not know of the join
/// (`give_back`). A join made by an older Sioul has no `brought` at all.
const BROUGHT: &str = "brought";
const BROUGHT_DESCRIPTION: &str = "brought_description";
const BROUGHT_TIES: &str = "brought_ties";
/// The erased client a client was joined into, once it stands by itself
/// again while parts it brought were not found there: they are given back
/// when they come. And whether the person was told and has read it.
const FREED: &str = "freed";
const FREED_READ: &str = "freed_read";

/// The note of the last day a client came, under its folder (`super::came`): no
/// part of its file, never brought by a join here.
const CAME: &str = "/came.toml";

/// Whether client `id`'s folder holds anything beside its record and that note.
fn holds_parts(door: &dyn Door, id: &str) -> Result<bool, Error> {
    Ok(files_of(door, id)?.iter().any(|p| !p.ends_with("/client.toml") && !p.ends_with(CAME)))
}

/// The record of client `id` changed key by key, while it is there and reads.
fn edit_record(door: &dyn Door, id: &str, how: &dyn Fn(&mut toml_edit::DocumentMut)) -> Result<bool, Error> {
    let path = record::record_path(id);
    door.update(&path, &mut |now| {
        let Some(now) = now else { return Ok(None) };
        let text = std::str::from_utf8(now).map_err(|_| Error::Damaged(path.clone()))?;
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|_| Error::Damaged(path.clone()))?;
        how(&mut doc);
        let out = doc.to_string();
        Ok((out != text).then(|| out.into_bytes()))
    })
}

fn list_of(parts: &BTreeSet<String>) -> toml_edit::Item {
    toml_edit::value(parts.iter().map(String::as_str).collect::<toml_edit::Array>())
}

/// The parts client `other` is about to bring, noted in its record.
fn note_brought(door: &dyn Door, other: &str, files: &[String]) -> Result<(), Error> {
    let src = record::folder(other);
    let kept: Vec<&str> = files.iter().map(|p| &p[src.len()..]).filter(|r| !matches!(*r, "/client.toml" | "/rows.toml" | "/description.md" | CAME) && !r.starts_with("/ties/")).collect();
    let text_of = |path: &str| match door.read_text(path) {
        Ok(found) => Ok(found.map(|(text, _)| text).filter(|t| !t.trim().is_empty())),
        Err(Error::Damaged(_)) => Ok(None),
        Err(e) => Err(e),
    };
    let said = text_of(&file::description_path(other))?;
    let mut ties = Vec::new();
    for path in files.iter().filter(|p| p[src.len()..].starts_with("/ties/")) {
        if let Some(text) = text_of(path)? {
            ties.push((super::door::name_of(path), text));
        }
    }
    edit_record(door, other, &|doc| {
        let mut all: BTreeSet<String> = brought(doc).unwrap_or_default().into_iter().collect();
        all.extend(kept.iter().map(|r| r.to_string()));
        doc[BROUGHT] = list_of(&all);
        if let Some(said) = &said {
            let before = doc.get(BROUGHT_DESCRIPTION).and_then(|v| v.as_str()).unwrap_or_default().to_string();
            doc[BROUGHT_DESCRIPTION] = toml_edit::value(record::both_texts(&before, said));
        }
        for (name, text) in &ties {
            if !doc.contains_key(BROUGHT_TIES) {
                doc[BROUGHT_TIES] = toml_edit::Item::Table(toml_edit::Table::new());
            }
            doc[BROUGHT_TIES][name] = toml_edit::value(text.as_str());
        }
    })?;
    Ok(())
}

/// The parts a record says its client brought; None when it says nothing of it.
fn brought(doc: &toml_edit::DocumentMut) -> Option<Vec<String>> {
    doc.get(BROUGHT).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).filter(|r| r.starts_with('/')).map(str::to_string).collect())
}

/// Parts of client `id` the person takes out, by their paths under its
/// folder: no client joined into it brought them any more.
pub(super) fn no_longer_brought(door: &dyn Door, id: &str, parts: &[String]) -> Result<(), Error> {
    for c in record::joined_into(door, id)? {
        edit_record(door, &c.id, &|doc| {
            if let Some(now) = brought(doc).filter(|now| now.iter().any(|r| parts.contains(r))) {
                doc[BROUGHT] = list_of(&now.into_iter().filter(|r| !parts.contains(r)).collect());
            }
        })?;
    }
    Ok(())
}

/// What the person read of a client that stands again without some of its
/// parts (`Client::freed`): not said again; a part that comes is given back all the same.
pub fn freed_read(door: &dyn Door, id: &str) -> Result<(), Error> {
    if !edit_record(door, id, &|doc| doc[FREED_READ] = toml_edit::value(true))? && record::read(door, id)?.is_none() {
        return Err(Error::NotFound);
    }
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(())
}

/// The clients joined into one `erased` that the erase did not know of (they
/// have no mark of their own: another device joined them meanwhile) stand
/// again by themselves, with what they had brought: nobody asked to erase
/// them, and the client they redirect to is no more. One joined into another
/// of them stays joined to it. A part not found yet stays named in the
/// record, and is given back by the pass that finds it. The parts that do
/// not open are returned: they wait, and no purge takes them. And whether a
/// client's record does not open: what it brought is not known then.
fn give_back(door: &dyn Door, erased: &BTreeSet<String>) -> Result<(BTreeSet<String>, bool), Error> {
    let mut waits = BTreeSet::new();
    let read = record::every(door)?;
    let unread = read.damaged > 0;
    let every: BTreeMap<String, Client> = read.items.into_iter().filter(|c| !erased.contains(&c.id)).map(|c| (c.id.clone(), c)).collect();
    let mut docs: BTreeMap<String, toml_edit::DocumentMut> = BTreeMap::new();
    for c in every.values().filter(|c| !c.joined.is_empty() || c.freed.is_some()) {
        if let Some((text, _)) = door.read_text(&record::record_path(&c.id))? {
            docs.insert(c.id.clone(), text.parse().map_err(|_| Error::Damaged(record::record_path(&c.id)))?);
        }
    }
    let listed = |id: &str| docs.get(id).and_then(brought);
    let mut joined: BTreeMap<String, String> = every.values().filter(|c| !c.joined.is_empty()).map(|c| (c.id.clone(), c.joined.clone())).collect();
    // A chain an older Sioul made points every client at the last one: one whose parts another
    // of them brought too was joined into that one first, and stays so.
    let direct: Vec<String> = joined.iter().filter(|(_, to)| erased.contains(*to)).map(|(id, _)| id.clone()).collect();
    let mut into: Vec<(String, String)> = Vec::new();
    for id in &direct {
        let mine: BTreeSet<String> = listed(id).unwrap_or_default().into_iter().collect();
        let holder = direct.iter().filter(|other| *other != id).find(|other| {
            let theirs: BTreeSet<String> = listed(other).unwrap_or_default().into_iter().collect();
            !mine.is_empty() && mine.is_subset(&theirs) && (mine.len() < theirs.len() || *other < id)
        });
        into.extend(holder.map(|h| (id.clone(), h.clone())));
    }
    for (id, to) in into {
        edit_record(door, &id, &|doc| doc["joined"] = toml_edit::value(to.as_str()))?;
        joined.insert(id, to);
    }
    let first_of = |id: &str| {
        let mut at = id.to_string();
        for _ in 0..record::JOINS {
            match joined.get(&at) {
                Some(next) if !erased.contains(next) => at = next.clone(),
                _ => break,
            }
        }
        at
    };
    let free: Vec<&Client> = every.values().filter(|c| joined.get(&c.id).is_some_and(|to| erased.contains(to)) || c.freed.is_some()).collect();
    for client in free {
        // Joined since into a client that stands: what comes goes there, and its record stays a join's.
        let stands = client.joined.is_empty() || erased.contains(&joined[&client.id]);
        let end = first_of(&client.id);
        let to = record::folder(&end);
        let unlisted = listed(&client.id).is_none();
        // Its own, then those of the clients still joined into it, which may have come straight to the erased one.
        let mut members: Vec<&String> = docs.keys().filter(|id| **id == client.id || stands && first_of(id) == client.id).collect();
        members.sort_by_key(|id| **id != client.id);
        let parts: BTreeSet<String> = members.iter().filter_map(|id| listed(id)).flatten().collect();
        let mut missing = BTreeSet::new();
        let mut given = false;
        for rest in parts {
            let target = format!("{to}{rest}");
            let mut found = false;
            for from in erased {
                let source = format!("{}{rest}", record::folder(from));
                let opened = match door.read(&source) {
                    Ok(Some(opened)) => opened,
                    Ok(None) => continue,
                    Err(Error::Damaged(_)) => {
                        waits.insert(source);
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                match door.write(&target, &opened.bytes, super::door::Expect::Absent) {
                    Ok(_) => given = true,
                    // Written on it since: both stay.
                    Err(Error::Changed) => {
                        if !door.read(&target).is_ok_and(|there| there.is_some_and(|o| o.bytes == opened.bytes)) {
                            super::copies::keep_beside(door, &target, None, &opened.bytes)?;
                        }
                    }
                    Err(e) => return Err(e),
                }
                found = true;
            }
            let there = || match door.read(&target) {
                Ok(there) => Ok(there.is_some()),
                Err(Error::Damaged(_)) => Ok(true),
                Err(e) => Err(e),
            };
            // A text read from an attachment is read again, a day come noted again: never missed.
            if !found && !rest.ends_with(".text") && rest != CAME && !there()? {
                missing.insert(rest);
            }
        }
        if given {
            file::rebuild_rows(door, &end)?;
        }
        if !stands {
            continue;
        }
        // Freed by this erase, whatever an earlier one left in its record; else only its own
        // description may wait still, for the one there to open.
        let now = !client.joined.is_empty();
        let mut unsaid = String::new();
        for doc in members.iter().filter(|id| now || ***id == client.id).filter_map(|id| docs.get(*id)) {
            if let Some(said) = doc.get(BROUGHT_DESCRIPTION).and_then(|v| v.as_str()) {
                match file::say_below(door, &client.id, said) {
                    Ok(_) => {}
                    Err(Error::Damaged(_)) => unsaid = record::both_texts(&unsaid, said),
                    Err(e) => return Err(e),
                }
            }
            if !now {
                continue;
            }
            for (_, tie) in doc.get(BROUGHT_TIES).and_then(|v| v.as_table_like()).into_iter().flat_map(|t| t.iter()) {
                if let Some(text) = tie.as_str() {
                    super::ties::put_back(door, &client.id, text)?;
                }
            }
        }
        // Last: cut half way, the next pass does it again.
        let from = if client.joined.is_empty() { client.freed.as_ref().map(|f| f.from.clone()).unwrap_or_default() } else { client.joined.clone() };
        let changed = edit_record(door, &client.id, &|doc| {
            for key in ["joined", BROUGHT_DESCRIPTION, BROUGHT_TIES] {
                doc.remove(key);
            }
            if now {
                doc.remove(FREED_READ);
            }
            if !unsaid.is_empty() {
                doc[BROUGHT_DESCRIPTION] = toml_edit::value(unsaid.as_str());
            }
            if missing.is_empty() && !unlisted && unsaid.is_empty() {
                for key in [BROUGHT, FREED, FREED_READ] {
                    doc.remove(key);
                }
            } else {
                doc[FREED] = toml_edit::value(from.as_str());
                if !unlisted {
                    doc[BROUGHT] = list_of(&missing);
                }
            }
        })?;
        if changed && client.freed.is_none() {
            eprintln!("sioul: clients: a client joined into one erased elsewhere stands by itself again");
        }
    }
    Ok((waits, unread))
}

/// What another device wrote on a client joined meanwhile (Same as…), moved
/// to the client it joined, through every join between (`bring`): a note
/// written there before the join was known would else lie where no page, no
/// search and no export looks. How many parts moved.
pub fn bring_late(door: &dyn Door) -> Result<usize, Error> {
    let (mut moved, mut stopped) = (0, None);
    for client in record::every(door)?.items.into_iter().filter(|c| !c.joined.is_empty()) {
        let end = match record::find(door, &client.id) {
            Ok(Some(end)) if end.id != client.id => end.id,
            Ok(_) | Err(Error::Damaged(_)) => continue,
            Err(e) => return Err(e),
        };
        if holds_parts(door, &client.id)? || !door.copies(&record::folder(&client.id))?.is_empty() {
            // One client whose parts can't be moved keeps no other waiting.
            match bring(door, &client.id, &end) {
                Ok(n) => moved += n,
                Err(e) => {
                    stopped.get_or_insert(e);
                }
            }
        }
    }
    if moved > 0 {
        crate::changes::said(crate::changes::Kind::Clients);
    }
    stopped.map_or(Ok(moved), Err)
}

/// Whether an erase another device asked is still to be carried out here
/// (`apply_erased`): a mark this device has not noted, or a client whose mark
/// is here and whose record or files are too. Two folders listed, no file of
/// a client read.
pub fn erase_waits(door: &dyn Door) -> Result<bool, Error> {
    let erased = erased(door)?;
    if erased.is_empty() {
        return Ok(false);
    }
    let here: PurgedHere = match door.read_text(PURGED_HERE)? {
        Some((text, _)) => toml::from_str(&text).unwrap_or_default(),
        None => PurgedHere::default(),
    };
    let there: BTreeSet<String> = record::ids(door)?.into_iter().collect();
    Ok(erased.iter().any(|id| !here.purged.contains_key(id) || there.contains(id)))
}

/// The last day a file says something of client `id`: its last contact, or a
/// note or an attachment made since. One with a file that no date tells: the
/// day it was put away, else today. None without a file.
fn last_said(door: &dyn Door, all: &[&Client], index: &Index, today: Date) -> Result<Option<Date>, Error> {
    let (mut held, mut unread) = (false, false);
    let mut last: Option<Date> = None;
    for c in all {
        held |= file::has_file(door, &c.id)?;
        let (notes, files) = (file::notes(door, &c.id)?, file::attachments(door, &c.id)?);
        let came = match super::came::read(door, &c.id, today) {
            Ok(day) => day,
            // Written again by the next pass where the calendar says a day (`note_came`).
            Err(e @ Error::Damaged(_)) => {
                eprintln!("sioul: clients: the last day a client came does not read, and counts as today: {e}");
                unread = true;
                None
            }
            Err(e) => return Err(e),
        };
        unread |= notes.damaged + files.damaged > 0;
        let made = notes.items.iter().map(|n| n.made.as_str()).chain(files.items.iter().map(|a| a.made.as_str())).filter_map(|m| m.get(..10)?.parse::<Date>().ok()).filter(|d| *d <= today);
        last = last.max(made.max()).max(came).max(index.last_contact(&c.id, today));
    }
    Ok(held.then(|| if unread { today } else { last.or_else(|| all.iter().find_map(|c| c.archived)).unwrap_or(today) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::address::Address;
    use crate::clients::came;
    use crate::clients::door::Memory;
    use crate::clients::record::Billing;
    use crate::clients::ties::{self, Said, Sources};
    use crate::clients::template::ChoiceDef;

    fn settings() -> Settings {
        let mut s = Settings { kinds_version: 1, folders_version: 1, ..Settings::default() };
        s.folder.insert("consents".into(), FolderDef { name: "Consents".into(), place: 1, ..FolderDef::default() });
        let mut kind = KindDef { name: "Treatment".into(), ..KindDef::default() };
        kind.field.insert("skin".into(), FieldDef { name: "Skin".into(), kind: FieldType::Text, health: true, ..FieldDef::default() });
        s.kind.insert("treatment".into(), kind);
        s
    }

    /// Export gives the notes in Markdown, the rows as JSON with their fields'
    /// names and the attachments, in the folder tree.
    #[test]
    fn an_export_holds_the_whole_file_readably() {
        let door = Memory::new();
        let s = settings();
        let c = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        file::write_description(&door, &c.id, "Allergic to latex.", None, &s).unwrap();
        file::write_note(&door, &c.id, &file::Note { title: "First visit".into(), folder: "consents".into(), text: "Signed.\n".into(), ..Default::default() }, &s).unwrap();
        file::attach(&door, &c.id, "Consent: 2026.pdf", "consents", "", "application/pdf", b"%PDF", &s).unwrap();
        file::add_row(&door, &c.id, "treatment", "2026-11-03", [("skin".to_string(), toml::Value::from("Redness"))].into(), &s).unwrap();
        let export = export(&door, &c.id, &s, &crate::clients::Clients::default(), &[], &str::to_string).unwrap();
        let paths: Vec<&str> = export.files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(paths, vec!["client.json", "description.md", "Consents/First visit.md", "Consents/Consent- 2026.pdf", "records/Treatment.json"]);
        let rows: serde_json::Value = serde_json::from_slice(&export.files[4].1).unwrap();
        assert_eq!(rows["rows"][0]["fields"]["Skin"], "Redness");
    }

    /// Nothing is lost of what an export holds: two fields of one name, two
    /// notes that differ by case alone, what a record used, a choice's name.
    #[test]
    fn an_export_loses_nothing_to_a_name() {
        let door = Memory::new();
        let mut s = settings();
        let kind = s.kind.get_mut("treatment").unwrap();
        kind.field.insert("note".into(), FieldDef { name: "Note".into(), removed: 1, ..FieldDef::default() });
        kind.field.insert("note-2".into(), FieldDef { name: "Note".into(), ..FieldDef::default() });
        let dry = ChoiceDef { name: "Very dry".into(), ..ChoiceDef::default() };
        kind.field.insert("touch".into(), FieldDef { name: "Touch".into(), kind: FieldType::Choice, choice: [("dry".to_string(), dry)].into(), ..FieldDef::default() });
        let c = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        for title in ["Skin", "skin"] {
            file::write_note(&door, &c.id, &file::Note { title: title.into(), text: "x".into(), ..Default::default() }, &s).unwrap();
        }
        let fields = [("note", "Before"), ("note-2", "After"), ("touch", "dry")].map(|(f, v)| (f.to_string(), toml::Value::from(v)));
        let row = file::add_row(&door, &c.id, "treatment", "2026-11-03", fields.into(), &s).unwrap();
        door.update(&file::row_path(&c.id, "treatment", &row.id), &mut |now| Ok(Some([b"supplies = [{ id = \"cream\", quantity = 2.0 }]\n", now.unwrap()].concat()))).unwrap();
        let out = export(&door, &c.id, &s, &crate::clients::Clients::default(), &[], &|id| format!("The {id}")).unwrap();
        let paths: BTreeSet<String> = out.files.iter().map(|(p, _)| p.to_lowercase()).collect();
        assert_eq!(paths.len(), out.files.len(), "{paths:?}");
        assert!(paths.contains("skin.md") && paths.contains("skin (2).md"), "{paths:?}");
        let rows: serde_json::Value = serde_json::from_slice(&out.files.last().unwrap().1).unwrap();
        let one = &rows["rows"][0];
        assert_eq!((&one["fields"]["Note"], &one["fields"]["Note (2)"], &one["fields"]["Touch"]), (&"After".into(), &"Before".into(), &"Very dry".into()));
        assert_eq!(one["supplies"], serde_json::json!([{ "name": "The cream", "quantity": 2.0 }]));
        // The field became words before the two were kept apart: what it held is still said by the choice's name.
        let touch = s.kind.get_mut("treatment").unwrap().field.get_mut("touch").unwrap();
        (touch.kind, touch.retyped) = (FieldType::Line, s.kinds_version + 1);
        let out = export(&door, &c.id, &s, &crate::clients::Clients::default(), &[], &|id| id.to_string()).unwrap();
        let rows: serde_json::Value = serde_json::from_slice(&out.files.last().unwrap().1).unwrap();
        assert_eq!(rows["rows"][0]["fields"]["Touch"], "Very dry (dry)");
    }

    /// An invoice or a project only linked with a client is someone else's: it neither bills them nor
    /// is said to stay. Their own, and an external one tied to them, are.
    #[test]
    fn what_is_only_linked_is_not_the_client_s() {
        let door = Memory::new();
        let (a, b) = (record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap(), record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap());
        for other in ["sioul:invoice/2026-7", "sioul:project/site"] {
            ties::tie(&door, &Address::Client { id: a.id.clone() }, other, &Said::default()).unwrap();
        }
        let invoices = vec![crate::invoice::Invoice { number: "2026-7".into(), client_ref: b.uri(), ..Default::default() }];
        let projects = vec![crate::projects::Project { id: "site".into(), client: Some(b.uri()), ..Default::default() }];
        let said = |c: &Client| {
            let index = ties::Index::build(&door, &record::list(&door).unwrap().items, &Sources { invoices: &invoices, projects: &projects, ..Sources::default() });
            (index.of_client(&c.id).iter().any(bills), stays(c, &index))
        };
        assert_eq!(said(&a), (false, Stays::default()));
        assert_eq!(said(&b), (true, Stays { invoices: vec!["2026-7".into()], projects: vec!["sioul:project/site".into()], ..Stays::default() }));
        ties::tie(&door, &Address::Client { id: a.id.clone() }, &crate::invoice::external::address("service", "1"), &Said::default()).unwrap();
        assert!(said(&a).0);
    }

    /// Erase goes through the purge and says what stays; refused within the
    /// keeping time of a health professional's file; Sioul archives by
    /// itself only when told, and never erases by itself.
    #[test]
    fn erasing_keeping_and_archiving() {
        let door = Memory::new();
        let mut s = settings();
        let c = record::make(&door, "", &["c-1".into()], Billing::default()).unwrap();
        file::write_description(&door, &c.id, "x", None, &s).unwrap();
        ties::tie(&door, &Address::Client { id: c.id.clone() }, "sioul:event/e-1", &Said { day: Some("2026-11-03".parse().unwrap()), title: "Facial".into(), ..Said::default() }).unwrap();
        let invoice = crate::invoice::Invoice { number: "2026-014".into(), date: "2026-11-03".into(), client_ref: c.uri(), ..Default::default() };
        let invoices = vec![invoice];
        let clients = record::list(&door).unwrap().items;
        let index = ties::Index::build(&door, &clients, &Sources { invoices: &invoices, ..Sources::default() });
        let today: Date = "2027-01-10".parse().unwrap();
        assert!(due_to_archive(&clients, &index, &s, "2040-01-01".parse().unwrap()).is_empty(), "off until set");
        s.protect.archive_by_itself = true;
        s.protect.active_years = 3;
        assert!(due_to_archive(&clients, &index, &s, today).is_empty());
        assert_eq!(due_to_archive(&clients, &index, &s, "2029-11-04".parse().unwrap()), vec![c.id.clone()]);
        // What the window runs: nothing while an appointment that repeats, an open project or a
        // newer note says the client still comes; then archived, and once brought back, left there.
        let far: Date = "2100-01-01".parse().unwrap();
        let comes = crate::agenda::EventRef { uid: "e-1".into(), recurring: true, ..Default::default() };
        let run = |s: &Settings, clients: &[Client], events: &[crate::agenda::EventRef]| archive_by_itself(&door, clients, &index, s, events, &[], far).unwrap();
        assert!(run(&s, &clients, std::slice::from_ref(&comes)).is_empty(), "it still comes");
        let note = file::write_note(&door, &c.id, &file::Note { title: "Called".into(), text: "x".into(), ..Default::default() }, &s).unwrap();
        s.protect.active_years = 200;
        assert!(run(&s, &clients, &[]).is_empty(), "too soon");
        s.protect.active_years = 3;
        let soon = file::note(&door, &c.id, &note.id).unwrap().unwrap().made.get(..10).unwrap().parse::<Date>().unwrap();
        let between = soon.max("2029-11-05".parse().unwrap()).min(years_after(soon, 3).unwrap().yesterday().unwrap());
        assert!(!due_to_archive(&clients, &index, &s, between).is_empty());
        assert!(archive_by_itself(&door, &clients, &index, &s, &[], &[], between).unwrap().is_empty(), "a newer note");
        assert_eq!(run(&s, &clients, &[]), vec![c.id.clone()]);
        assert_eq!(record::find(&door, &c.id).unwrap().unwrap().archived, Some(far));
        archive(&door, &c.id, None).unwrap();
        let clients_now = record::list(&door).unwrap().items;
        let back = clients_now[0].brought_back.expect("the day it came back");
        assert!(due_to_archive(&clients_now, &index, &s, years_after(back, 3).unwrap().yesterday().unwrap()).is_empty(), "its years count again from there");
        file::remove_note(&door, &c.id, &note.id).unwrap();
        s.protect.health_profession = "yes".into();
        s.protect.kept_years = 20;
        assert_eq!(erase(&door, &c.id, &s, &index, today, None), Err(Error::KeptUntil("2046-11-03".parse().unwrap())));
        s.protect.health_profession = "no".into();
        // A note removed earlier keeps its earlier versions until the erase; a client joined into it, its record.
        let gone = file::write_note(&door, &c.id, &file::Note { text: "removed before".into(), ..Default::default() }, &s).unwrap();
        file::remove_note(&door, &c.id, &gone.id).unwrap();
        let joined = record::make(&door, "Joined", &[], Billing::default()).unwrap();
        record::change(&door, &joined.id, &record::Change { joined: Some(c.id.clone()), ..Default::default() }).unwrap();
        // Its profile in the file goes too, so that no device's move makes it again.
        let records = std::env::temp_dir().join(format!("sioul-clients-erase-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&records);
        std::fs::create_dir_all(&records).unwrap();
        let profiles = crate::clients::file_in(&records);
        crate::clients::save(&profiles, &crate::clients::Profile { id: "p-1".into(), name: "Studio".into(), ..Default::default() }).unwrap();
        record::change(&door, &c.id, &record::Change { profile: Some("p-1".into()), ..Default::default() }).unwrap();
        let erased = erase(&door, &c.id, &s, &index, today, Some(&profiles)).unwrap();
        assert_eq!(erased.stays, Stays { invoices: vec!["2026-014".into()], cards: vec!["c-1".into()], events: vec!["sioul:event/e-1".into()], ..Stays::default() });
        assert_eq!(erased.removed, 4, "the description, the tie, the record, and the joined client's record");
        // Nothing of it left here but the marks that travel: erased (an id and a day each), and moved once.
        let mut marks = vec![erased_path(&c.id), erased_path(&joined.id), super::super::moving::MOVED.to_string()];
        marks.sort();
        assert_eq!(door.paths(), marks, "nothing of it left here");
        assert!(door.read_text(&erased_path(&c.id)).unwrap().unwrap().0.trim() == format!("day = \"{today}\""), "an id and a day, no name");
        let mut both = vec![c.id.clone(), joined.id.clone()];
        both.sort();
        assert_eq!(apply_erased(&door).unwrap(), both, "purged once more here, then noted");
        assert!(apply_erased(&door).unwrap().is_empty(), "once");
        assert!(record::make(&door, "Studio", &["c-1".into()], Billing::default()).is_ok_and(|again| again.id != c.id), "a card whose client was erased gives a client of its own id");
        assert!(door.removed_kept().is_empty(), "nor the earlier versions of what was removed before");
        assert!(crate::clients::Clients::read_file(&records).unwrap().list.is_empty(), "its profile gone");
        let _ = std::fs::remove_dir_all(&records);
    }

    /// The question of the health profession not answered: the day a file that holds health should
    /// be kept until is said before the erase, which then goes through; nothing to say of another
    /// file, once the day has come, without a keeping time, nor once it is answered.
    #[test]
    fn not_answered_the_day_is_said_before_an_erase() {
        let door = Memory::new();
        let mut s = settings();
        s.protect.kept_years = 20;
        let today: Date = "2027-01-10".parse().unwrap();
        s.kind.get_mut("treatment").unwrap().field.insert("what".into(), FieldDef { name: "What".into(), ..FieldDef::default() });
        let made = |fields: &[(&str, &str)]| {
            let c = record::make(&door, "Marie", &[], Billing::default()).unwrap();
            let fields = fields.iter().map(|(f, v)| (f.to_string(), toml::Value::from(*v))).collect();
            file::add_row(&door, &c.id, "treatment", "2026-11-03", fields, &s).unwrap();
            c.id
        };
        let said = |id: &str, s: &Settings, day: Date| said_kept_until(&door, id, s, &Index::build(&door, &record::list(&door).unwrap().items, &Sources::default()), day).unwrap();
        let (marie, robin) = (made(&[("skin", "Dry")]), made(&[("what", "Hedge")]));
        let end: Date = "2046-11-03".parse().unwrap();
        assert_eq!((said(&marie, &s, today), said(&robin, &s, today)), (Some(end), None));
        assert_eq!(said(&marie, &s, end), None, "over");
        for (answer, years) in [("yes", 20), ("no", 20), ("", 0)] {
            let mut other = s.clone();
            (other.protect.health_profession, other.protect.kept_years) = (answer.into(), years);
            assert_eq!(said(&marie, &other, today), None, "{answer} {years}");
        }
        // A part that does not open cannot be told free of health.
        let note = file::write_note(&door, &robin, &file::Note { text: "x".into(), ..Default::default() }, &s).unwrap();
        door.damage(&file::note_path(&robin, &note.id));
        assert!(said(&robin, &s, today).is_some());
        let index = Index::build(&door, &record::list(&door).unwrap().items, &Sources::default());
        assert!(erase(&door, &marie, &s, &index, today, None).is_ok(), "the person goes on");
    }

    /// Same as…: one client of two, every part moved and every key merged,
    /// the smaller id kept whichever way it was said, the other redirecting.
    #[test]
    fn same_as_joins_two_clients() {
        let s = settings();
        let make = |door: &Memory| {
            let a = record::make(door, "Marie", &["c-1".into()], Billing::default()).unwrap();
            let billing = Billing { name: "Marie Exemple EI".into(), ..Billing::default() };
            let b = record::make(door, "", &["c-2".into()], billing).unwrap();
            record::change(door, &b.id, &record::Change { kept_from_agents: Some(true), agreed: Some(Some("2026-10-01".parse().unwrap())), own_folders: vec![("x-rays".into(), Some(crate::clients::template::FolderDef { name: "X-rays".into(), ..Default::default() }))], ..Default::default() }).unwrap();
            file::write_description(door, &a.id, "From the computer.", None, &s).unwrap();
            file::write_description(door, &b.id, "From the phone.", None, &s).unwrap();
            let row = file::add_row(door, &b.id, "treatment", "2026-11-03", [("skin".to_string(), toml::Value::from("Dry"))].into(), &s).unwrap();
            ties::tie(door, &Address::Row { client: b.id.clone(), kind: "treatment".into(), row: row.id.clone() }, "sioul:event/e-1", &Said::default()).unwrap();
            (a, b, row)
        };
        let (here, there) = (Memory::new(), Memory::new());
        let (a, b, row) = make(&here);
        make(&there);
        let kept = same_as(&here, &a.id, &b.id).unwrap();
        let kept_there = same_as(&there, &b.id, &a.id).unwrap();
        assert_eq!(kept.id, kept_there.id, "the smaller id, whichever way it was said");
        assert_eq!(kept.id, a.id.clone().min(b.id.clone()));
        let other = if kept.id == a.id { &b.id } else { &a.id };
        let mut cards = kept.cards.clone();
        cards.sort();
        assert_eq!(cards, vec!["c-1".to_string(), "c-2".to_string()]);
        assert!(kept.kept_from_agents, "kept from agents if either was");
        assert_eq!(kept.agreed.map(|d| d.to_string()), Some("2026-10-01".into()));
        assert!(kept.own_folders.contains_key("x-rays"));
        assert_eq!(kept.billing.name, "Marie Exemple EI", "filled where empty");
        assert_eq!(kept.name, "Marie", "filled where empty");
        assert_eq!(record::find(&here, other).unwrap().unwrap().id, kept.id, "the other redirects");
        assert_eq!(record::list(&here).unwrap().items.len(), 1);
        assert_eq!(file::rows(&here, &kept.id).unwrap().items.len(), 1);
        let text = file::description(&here, &kept.id).unwrap().unwrap().text;
        assert!(text.contains("From the computer.") && text.contains("From the phone."), "{text}");
        let t = ties::ties_of(&here, &kept.id).unwrap().items;
        assert_eq!(t[0].at, crate::clients::address::row_uri(&kept.id, "treatment", &row.id));
        assert!(ties::ties_of(&here, other).unwrap().items.is_empty());
    }

    /// Both clients have a folder of one name, one of the two marked: what is in it stays health,
    /// whichever is kept. And a part of the other that did not open, left where it was, counts.
    #[test]
    fn a_join_keeps_the_mark_of_a_folder_both_have() {
        let s = settings();
        for marked in [0, 1] {
            let door = Memory::new();
            let two = ["Marie", "Robin"].map(|name| record::make(&door, name, &[], Billing::default()).unwrap().id);
            for (n, id) in two.iter().enumerate() {
                let folder = FolderDef { name: "X-rays".into(), health: n == marked, ..FolderDef::default() };
                record::change(&door, id, &record::Change { own_folders: vec![("x-rays".into(), Some(folder))], ..Default::default() }).unwrap();
            }
            file::write_note(&door, &two[marked], &file::Note { folder: "x-rays".into(), text: "x".into(), ..Default::default() }, &s).unwrap();
            let kept = same_as(&door, &two[0], &two[1]).unwrap();
            assert!(kept.own_folders["x-rays"].health && file::holds_health(&door, &kept.id, &s).unwrap(), "{marked}");
        }
        let door = Memory::new();
        let two = ["Marie", "Robin"].map(|name| record::make(&door, name, &[], Billing::default()).unwrap().id);
        let (keep, other) = (two.iter().min().unwrap(), two.iter().max().unwrap());
        let note = file::write_note(&door, other, &file::Note { text: "x".into(), ..Default::default() }, &s).unwrap();
        door.damage(&file::note_path(other, &note.id));
        assert_eq!(&same_as(&door, keep, other).unwrap().id, keep);
        assert!(file::notes(&door, keep).unwrap().items.is_empty() && file::holds_health(&door, keep, &s).unwrap(), "it stayed in the other's folder");
    }

    /// What another device wrote on a client joined meanwhile comes to the one kept, through
    /// every join between, and nothing written is passed over.
    #[test]
    fn what_was_written_on_a_joined_client_comes_to_the_one_kept() {
        let door = Memory::new();
        let s = settings();
        let mut ids: Vec<String> = (0..3).map(|n| record::make(&door, &format!("Client {n}"), &[], Billing::default()).unwrap().id).collect();
        ids.sort();
        let [w, x, y] = [&ids[0], &ids[1], &ids[2]];
        let write = |on: &str, text: &str| file::write_note(&door, on, &file::Note { text: text.into(), ..Default::default() }, &s).unwrap();
        let first = write(y, "As it was.");
        file::write_description(&door, y, "Of the phone.", None, &s).unwrap();
        same_as(&door, x, y).unwrap();
        assert_eq!(file::note(&door, x, &first.id).unwrap().unwrap().text, "As it was.");
        same_as(&door, w, x).unwrap();
        assert_eq!(bring_late(&door).unwrap(), 0, "nothing came late");
        // Another device, which knew of neither join, sends what it wrote on Y.
        let put = |path: String, text: &str| door.write(&path, text.as_bytes(), crate::clients::door::Expect::Any).unwrap();
        put(file::note_path(y, &first.id), &file::note_text(&file::Note { text: "Changed on the other device.".into(), ..first.clone() }));
        put(file::note_path(y, "n-new"), &file::note_text(&file::Note { text: "Written on the other device.".into(), ..Default::default() }));
        put(file::description_path(y), "Of the phone, longer.");
        door.write_copy(&format!("{}/notes/n-new (conflict 2026-10-05 16.05).md", record::folder(y)), b"a third version").unwrap();
        ties::tie(&door, &Address::Client { id: y.clone() }, "sioul:event/e-9", &Said::default()).unwrap();
        // Until its other parts are read, one that does not open stays where it is.
        put(file::note_path(y, "n-bad"), "x");
        door.damage(&file::note_path(y, "n-bad"));
        bring_late(&door).unwrap();
        assert_eq!(file::note(&door, w, &first.id).unwrap().unwrap().text, "As it was.");
        assert_eq!(file::note(&door, w, "n-new").unwrap().unwrap().text, "Written on the other device.");
        let copies = door.copies(&record::folder(w)).unwrap();
        let held: Vec<String> = copies.iter().map(|c| String::from_utf8(door.read_copy(c).unwrap().unwrap()).unwrap()).collect();
        assert_eq!(held.len(), 2, "{copies:?}");
        assert!(held.iter().any(|t| t.contains("Changed on the other device.")) && held.iter().any(|t| t == "a third version"));
        let text = file::description(&door, w).unwrap().unwrap().text;
        assert!(text.contains("Of the phone, longer."), "{text}");
        assert!(ties::ties_of(&door, w).unwrap().items.iter().any(|t| t.other == "sioul:event/e-9"));
        assert_eq!(file::notes(&door, y).unwrap().damaged, 1, "still there");
        assert!(door.copies(&record::folder(y)).unwrap().is_empty());
        // The same change met twice is kept once.
        put(file::note_path(y, &first.id), &file::note_text(&file::Note { text: "Changed on the other device.".into(), ..first.clone() }));
        bring_late(&door).unwrap();
        assert_eq!(door.copies(&record::folder(w)).unwrap(), copies);
        // A form still open on Y writes where Y is now; a note read before the join is never written over blindly.
        let late = write(y, "From a form left open.");
        assert_eq!(file::note(&door, w, &late.id).unwrap().unwrap().text, "From a form left open.");
        assert_eq!(file::write_note(&door, y, &first, &s), Err(Error::Changed));
        file::write_description(&door, y, "From the form.", None, &s).unwrap();
        file::write_description(&door, y, "", None, &s).unwrap();
        let text = file::description(&door, w).unwrap().unwrap().text;
        assert!(text.starts_with("Of the phone") && text.ends_with("From the form."), "{text}");
        // Erased: each of the three, whatever the join that led there; a copy that comes late too.
        let index = ties::Index::build(&door, &[], &Sources::default());
        let today = jiff::Zoned::now().date();
        erase(&door, w, &s, &index, today, None).unwrap();
        apply_erased(&door).unwrap();
        assert!(ids.iter().all(|id| !door.paths().iter().any(|p| p.starts_with(&record::folder(id)))), "{:?}", door.paths());
        door.write_copy(&format!("{}/notes/n-new (conflict 2026-10-06 09.00).md", record::folder(x)), b"late").unwrap();
        assert_eq!(apply_erased(&door).unwrap(), vec![x.clone()]);
        assert!(door.copies(&record::folder(x)).unwrap().is_empty());
    }

    /// A description that does not open costs itself alone: the notes move, and so do the other clients' parts.
    #[test]
    fn a_damaged_description_stops_no_join() {
        let door = Memory::new();
        let s = settings();
        let mut ids: Vec<String> = (0..4).map(|n| record::make(&door, &format!("Client {n}"), &[], Billing::default()).unwrap().id).collect();
        ids.sort();
        let [w, x, y, z] = [&ids[0], &ids[1], &ids[2], &ids[3]];
        let note = |on: &str| file::write_note(&door, on, &file::Note { text: "Kept.".into(), ..Default::default() }, &s).unwrap().id;
        file::write_description(&door, w, "Of the first.", None, &s).unwrap();
        file::write_description(&door, y, "Of the second.", None, &s).unwrap();
        let (of_y, of_z) = (note(y), note(z));
        door.damage(&file::description_path(w));
        same_as(&door, w, y).unwrap();
        same_as(&door, x, z).unwrap();
        assert!(file::note(&door, w, &of_y).unwrap().is_some() && file::note(&door, x, &of_z).unwrap().is_some());
        assert_eq!(file::part_text(&door, &file::description_path(y)).unwrap().as_deref(), Some("Of the second."), "it waits where it is");
        assert_eq!(bring_late(&door).unwrap(), 0);
    }

    /// Another version of a joined client's record is merged into the one kept: never offered as its own.
    #[test]
    fn a_joined_record_s_other_version_never_takes_the_kept_one_s_place() {
        let door = Memory::new();
        let mut ids: Vec<String> = (0..2).map(|n| record::make(&door, &format!("Client {n}"), &[format!("card-{n}")], Billing::default()).unwrap().id).collect();
        ids.sort();
        let (keep, other) = (&ids[0], &ids[1]);
        let theirs = door.read_text(&record::record_path(other)).unwrap().unwrap().0;
        let before = record::read(&door, keep).unwrap().unwrap();
        same_as(&door, keep, other).unwrap();
        let mut doc: toml_edit::DocumentMut = theirs.parse().unwrap();
        doc["joined"] = toml_edit::value("c-elsewhere");
        doc["kept_from_agents"] = toml_edit::value(true);
        door.write_copy(&format!("{}/client (conflict 2026-10-05 16.05).toml", record::folder(other)), doc.to_string().as_bytes()).unwrap();
        bring_late(&door).unwrap();
        let after = record::read(&door, keep).unwrap().unwrap();
        assert_eq!((after.name.as_str(), after.joined.as_str(), after.kept_from_agents, after.cards.len()), (before.name.as_str(), "", true, 2));
        assert!(door.copies(&record::folder(keep)).unwrap().is_empty() && door.copies(&record::folder(other)).unwrap().is_empty());
    }

    /// A client joined on one device into one erased on another stands again, with what it had brought.
    #[test]
    fn an_erase_never_takes_a_client_joined_meanwhile() {
        let door = Memory::new();
        let s = settings();
        let mut ids: Vec<String> = (0..2).map(|n| record::make(&door, &format!("Client {n}"), &[], Billing::default()).unwrap().id).collect();
        ids.sort();
        let (gone, stays) = (&ids[0], &ids[1]);
        file::write_description(&door, gone, "Of the one erased.", None, &s).unwrap();
        let of_gone = file::write_note(&door, gone, &file::Note { text: "Erased.".into(), ..Default::default() }, &s).unwrap().id;
        file::write_description(&door, stays, "Of the one that stays.", None, &s).unwrap();
        let note = file::write_note(&door, stays, &file::Note { text: "Kept.".into(), ..Default::default() }, &s).unwrap().id;
        let scan = file::attach(&door, stays, "contract.pdf", "", "", "application/pdf", b"%PDF", &s).unwrap().id;
        same_as(&door, gone, stays).unwrap();
        // The other device's erase, which knew of no join: its mark alone.
        door.write(&erased_path(gone), b"day = \"2026-10-05\"\n", crate::clients::door::Expect::Any).unwrap();
        assert_eq!(apply_erased(&door).unwrap(), vec![gone.clone()]);
        let back = record::read(&door, stays).unwrap().unwrap();
        assert!(back.listed(), "{back:?}");
        assert_eq!(file::note(&door, stays, &note).unwrap().unwrap().text.trim(), "Kept.");
        assert_eq!(file::attachment_bytes(&door, stays, &scan).unwrap(), b"%PDF");
        assert_eq!(file::description(&door, stays).unwrap().unwrap().text, "Of the one that stays.");
        assert!(file::note(&door, stays, &of_gone).unwrap().is_none());
        assert!(!door.paths().iter().any(|p| p.starts_with(&record::folder(gone))));
        assert!(!door.read_text(&record::record_path(stays)).unwrap().unwrap().0.contains("brought"));
    }

    fn made(door: &Memory, n: usize) -> Vec<String> {
        let mut ids: Vec<String> = (0..n).map(|n| record::make(door, &format!("Client {n}"), &[], Billing::default()).unwrap().id).collect();
        ids.sort();
        ids
    }

    fn noted(door: &Memory, on: &str, text: &str) -> String {
        file::write_note(door, on, &file::Note { text: text.into(), ..Default::default() }, &settings()).unwrap().id
    }

    /// Another device's erase of `id`, which knew of no join: its mark alone.
    fn erased_elsewhere(door: &Memory, id: &str) {
        door.write(&erased_path(id), b"day = \"2026-10-05\"\n", crate::clients::door::Expect::Any).unwrap();
    }

    /// A client that stands again after the erase of the one it joined has its ties again: its
    /// own, and its records'.
    #[test]
    fn a_client_freed_has_its_ties_again() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        let row = file::add_row(&door, stays, "treatment", "2026-11-03", [("skin".to_string(), toml::Value::from("Dry"))].into(), &settings()).unwrap();
        let at_row = Address::Row { client: stays.clone(), kind: "treatment".into(), row: row.id };
        ties::tie(&door, &Address::Client { id: stays.clone() }, "sioul:event/e-1", &Said::default()).unwrap();
        ties::tie(&door, &at_row, "sioul:event/e-2", &Said { day: Some("2026-11-03".parse().unwrap()), title: "Facial".into(), ..Said::default() }).unwrap();
        ties::tie(&door, &Address::Client { id: gone.clone() }, "sioul:event/e-3", &Said::default()).unwrap();
        let of = |id: &str| {
            let mut all = ties::ties_of(&door, id).unwrap().items;
            all.sort_by(|a, b| a.other.cmp(&b.other));
            all
        };
        let before = of(stays);
        same_as(&door, gone, stays).unwrap();
        assert!(of(stays).is_empty());
        erased_elsewhere(&door, gone);
        apply_erased(&door).unwrap();
        assert_eq!(of(stays), before, "each as it was, none of the one erased");
        assert!(!door.read_text(&record::record_path(stays)).unwrap().unwrap().0.contains("brought"));
    }

    /// Freed once, joined again, then freed again: its description and its ties come back all the
    /// same, and what an older Sioul left unsaid is told anew.
    #[test]
    fn a_client_freed_twice_has_its_words_and_ties_again() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        file::write_description(&door, stays, "Of the one that stays.", None, &settings()).unwrap();
        ties::tie(&door, &Address::Client { id: stays.clone() }, "sioul:event/e-1", &Said::default()).unwrap();
        edit_record(&door, stays, &|doc| {
            doc[FREED] = toml_edit::value("c-old");
            doc[FREED_READ] = toml_edit::value(true);
        })
        .unwrap();
        same_as(&door, gone, stays).unwrap();
        erased_elsewhere(&door, gone);
        apply_erased(&door).unwrap();
        assert_eq!(file::description(&door, stays).unwrap().unwrap().text, "Of the one that stays.");
        assert_eq!(ties::ties_of(&door, stays).unwrap().items.len(), 1);
        let text = door.read_text(&record::record_path(stays)).unwrap().unwrap().0;
        assert!(!text.contains("brought") && !text.contains("freed"), "{text}");
    }

    /// A description of its own that does not open is no reason to lose the one it brought: that
    /// one waits in the record, and is given back once the file opens.
    #[test]
    fn a_description_waits_for_the_one_there_to_open() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        file::write_description(&door, stays, "Brought.", None, &settings()).unwrap();
        ties::tie(&door, &Address::Client { id: stays.clone() }, "sioul:event/e-1", &Said::default()).unwrap();
        same_as(&door, gone, stays).unwrap();
        let path = file::description_path(stays);
        door.write(&path, b"Written elsewhere.", crate::clients::door::Expect::Any).unwrap();
        door.damage(&path);
        erased_elsewhere(&door, gone);
        apply_erased(&door).unwrap();
        let back = record::read(&door, stays).unwrap().unwrap();
        assert_eq!((back.listed(), back.freed.and_then(|f| f.missing)), (true, Some(0)), "no part of it is missing");
        assert!(door.read_text(&record::record_path(stays)).unwrap().unwrap().0.contains("Brought."));
        assert!(ties::untie(&door, &Address::Client { id: stays.clone() }, "sioul:event/e-1").unwrap());
        door.write(&path, b"Written elsewhere.", crate::clients::door::Expect::Any).unwrap();
        apply_erased(&door).unwrap();
        let text = file::description(&door, stays).unwrap().unwrap().text;
        assert!(text.contains("Written elsewhere.") && text.contains("Brought."), "{text}");
        assert!(ties::ties_of(&door, stays).unwrap().items.is_empty(), "a tie undone since stays undone");
        assert_eq!(record::read(&door, stays).unwrap().unwrap().freed, None);
    }

    /// Kept from AI agents by the client it was joined into: a client that stands again keeps the mark.
    #[test]
    fn a_client_freed_stays_kept_from_agents() {
        for after in [false, true] {
            let door = Memory::new();
            let ids = made(&door, 3);
            let [gone, middle, stays] = [&ids[0], &ids[1], &ids[2]];
            let mark = |id: &str| crate::settings::client_to_agents(&door, id, &crate::config::SettingValue::Text("closed".into())).unwrap();
            if !after {
                mark(gone);
            }
            same_as(&door, middle, stays).unwrap();
            same_as(&door, gone, middle).unwrap();
            if after {
                mark(gone);
            }
            for id in [gone, middle] {
                erased_elsewhere(&door, id);
            }
            apply_erased(&door).unwrap();
            let back = record::read(&door, stays).unwrap().unwrap();
            assert!(back.listed() && back.kept_from_agents, "{after}: {back:?}");
        }
    }

    /// Opened again, a client opens those joined into it: none stands again closed by a mark taken off.
    #[test]
    fn a_client_opened_again_opens_those_joined_into_it() {
        let door = Memory::new();
        let ids = made(&door, 3);
        let [gone, middle, stays] = [&ids[0], &ids[1], &ids[2]];
        let say = |word: &str| crate::settings::client_to_agents(&door, gone, &crate::config::SettingValue::Text(word.into())).unwrap();
        same_as(&door, middle, stays).unwrap();
        same_as(&door, gone, middle).unwrap();
        say("closed");
        say("open");
        assert!(ids.iter().all(|id| !record::read(&door, id).unwrap().unwrap().kept_from_agents));
        for id in [gone, middle] {
            erased_elsewhere(&door, id);
        }
        apply_erased(&door).unwrap();
        let back = record::read(&door, stays).unwrap().unwrap();
        assert!(back.listed() && !back.kept_from_agents, "{back:?}");
    }

    /// A part not there yet when the erase is carried out is given back when it comes, never
    /// purged as the erased one's; the client says meanwhile that it waits for it.
    #[test]
    fn a_part_that_comes_after_the_erase_is_given_back() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        let (here, late) = (noted(&door, stays, "Here."), noted(&door, stays, "Late."));
        same_as(&door, gone, stays).unwrap();
        let path = file::note_path(gone, &late);
        let text = door.read(&path).unwrap().unwrap().bytes;
        door.purge(&path).unwrap();
        erased_elsewhere(&door, gone);
        apply_erased(&door).unwrap();
        let freed = |id: &str| record::read(&door, id).unwrap().unwrap().freed;
        assert_eq!(freed(stays), Some(record::Freed { from: gone.clone(), missing: Some(1), read: false }));
        assert!(record::read(&door, stays).unwrap().unwrap().listed() && file::note(&door, stays, &here).unwrap().is_some());
        // Read by the person: nothing more is said, and it is given back all the same.
        freed_read(&door, stays).unwrap();
        assert!(freed(stays).unwrap().read);
        door.write(&path, &text, crate::clients::door::Expect::Any).unwrap();
        assert!(erase_waits(&door).unwrap());
        apply_erased(&door).unwrap();
        assert_eq!(file::note(&door, stays, &late).unwrap().unwrap().text, "Late.");
        assert!(freed(stays).is_none() && !erase_waits(&door).unwrap());
        assert!(!door.paths().iter().any(|p| p.starts_with(&record::folder(gone))));
    }

    /// A part that does not open is not purged with the client erased: it waits, and goes back once it opens.
    #[test]
    fn a_part_that_does_not_open_is_never_purged_for_another() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        let (note, own) = (noted(&door, stays, "Kept."), noted(&door, gone, "Erased."));
        same_as(&door, gone, stays).unwrap();
        let path = file::note_path(gone, &note);
        let text = door.read(&path).unwrap().unwrap().bytes;
        door.damage(&path);
        erased_elsewhere(&door, gone);
        apply_erased(&door).unwrap();
        assert!(door.paths().contains(&path) && !door.paths().contains(&file::note_path(gone, &own)), "it alone stays: {:?}", door.paths());
        assert!(record::read(&door, stays).unwrap().unwrap().freed.is_some());
        door.write(&path, &text, crate::clients::door::Expect::Any).unwrap();
        apply_erased(&door).unwrap();
        assert_eq!(file::note(&door, stays, &note).unwrap().unwrap().text, "Kept.");
        assert!(!door.paths().iter().any(|p| p.starts_with(&record::folder(gone))));
    }

    /// While a client's record does not open, what an erased client's folder still holds may be
    /// what that one brought: it waits.
    #[test]
    fn an_erase_waits_for_a_record_that_does_not_open() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        let note = noted(&door, stays, "Kept.");
        same_as(&door, gone, stays).unwrap();
        let path = record::record_path(stays);
        let record = door.read(&path).unwrap().unwrap().bytes;
        door.damage(&path);
        erased_elsewhere(&door, gone);
        assert!(apply_erased(&door).unwrap().is_empty());
        assert!(file::note(&door, gone, &note).unwrap().is_some());
        door.write(&path, &record, crate::clients::door::Expect::Any).unwrap();
        apply_erased(&door).unwrap();
        assert!(file::note(&door, stays, &note).unwrap().is_some());
    }

    /// Three clients joined in a chain, the last erased elsewhere: each part is found once, and
    /// the first join stands; so do the chains an older Sioul pointed at the last one.
    #[test]
    fn a_chain_of_joins_is_freed_as_it_was_made() {
        for older in [false, true] {
            let door = Memory::new();
            let ids = made(&door, 3);
            let [x, y, z] = [&ids[0], &ids[1], &ids[2]];
            let (of_z, of_y) = (noted(&door, z, "Of Z."), noted(&door, y, "Of Y."));
            file::write_description(&door, z, "About Z.", None, &settings()).unwrap();
            same_as(&door, y, z).unwrap();
            same_as(&door, x, y).unwrap();
            assert_eq!(record::find(&door, z).unwrap().unwrap().id, *x);
            // Written on Z by a device that knew of no join: it comes straight to X.
            let late = "n-late".to_string();
            door.write(&file::note_path(z, &late), file::note_text(&file::Note { text: "Late.".into(), ..Default::default() }).as_bytes(), crate::clients::door::Expect::Any).unwrap();
            bring_late(&door).unwrap();
            assert!(file::note(&door, x, &late).unwrap().is_some());
            if older {
                record::change(&door, z, &record::Change { joined: Some(x.clone()), ..Default::default() }).unwrap();
                no_longer_brought(&door, x, &["/notes/n-late.md".to_string()]).unwrap();
            }
            erased_elsewhere(&door, x);
            apply_erased(&door).unwrap();
            assert_eq!(record::find(&door, z).unwrap().unwrap().id, *y, "Z stays joined to Y");
            assert_eq!(record::list(&door).unwrap().items.iter().map(|c| &c.id).collect::<Vec<_>>(), [y]);
            for note in [&of_z, &of_y] {
                assert!(file::note(&door, y, note).unwrap().is_some() && file::note(&door, z, note).unwrap().is_none());
            }
            assert_eq!(file::note(&door, y, &late).unwrap().is_some(), !older);
            assert_eq!(file::description(&door, y).unwrap().unwrap().text, "About Z.");
            assert!(!door.paths().iter().any(|p| p.starts_with(&record::folder(x))));
        }
    }

    /// A part the person took out of the client kept is not missed by the one that brought it;
    /// a join an older Sioul made says that something may be missing.
    #[test]
    fn what_a_client_freed_misses_is_said_truly() {
        let door = Memory::new();
        let ids = made(&door, 2);
        let (gone, stays) = (&ids[0], &ids[1]);
        let note = noted(&door, stays, "Taken out.");
        same_as(&door, gone, stays).unwrap();
        file::remove_note(&door, gone, &note).unwrap();
        erased_elsewhere(&door, gone);
        apply_erased(&door).unwrap();
        assert_eq!(record::read(&door, stays).unwrap().unwrap().freed, None);
        let door = Memory::new();
        let ids = made(&door, 2);
        record::change(&door, &ids[1], &record::Change { joined: Some(ids[0].clone()), ..Default::default() }).unwrap();
        erased_elsewhere(&door, &ids[0]);
        apply_erased(&door).unwrap();
        let back = record::read(&door, &ids[1]).unwrap().unwrap();
        assert!(back.listed() && back.freed.is_some_and(|f| f.missing.is_none()));
    }

    /// A health professional's client who comes through a repeating appointment is inside the
    /// keeping time, however long ago the appointment began.
    #[test]
    fn a_client_who_still_comes_is_never_past_the_keeping_time() {
        let door = Memory::new();
        let mut s = settings();
        s.protect.health_profession = "yes".into();
        s.protect.kept_years = 10;
        let today: Date = jiff::Zoned::now().date();
        let c = record::make(&door, "A", &["c-1".into()], Billing::default()).unwrap();
        file::write_note(&door, &c.id, &file::Note { text: "x".into(), made: "2010-03-01T10:00:00Z".into(), ..Default::default() }, &s).unwrap();
        archive(&door, &c.id, Some(today)).unwrap();
        let clients = record::list(&door).unwrap().items;
        let weekly = crate::agenda::EventRef { uid: "e-1".into(), start: 1_267_437_600, recurring: true, contacts: vec!["sioul:contact/c-1".into()], ..Default::default() };
        let index = |e: &crate::agenda::EventRef| ties::Index::build(&door, &clients, &Sources { events: std::slice::from_ref(e), ..Sources::default() });
        assert!(reached_end(&clients, &index(&weekly), &s, today).is_empty());
        assert_eq!(erase(&door, &c.id, &s, &index(&weekly), today, None), Err(Error::KeptUntil(years_after(today, 10).unwrap())));
        // Over for longer than that: the time is past.
        let over = crate::agenda::EventRef { over: 1_290_000_000, ..weekly };
        assert_eq!(reached_end(&clients, &index(&over), &s, today), [c.id.clone()]);
        assert!(erase(&door, &c.id, &s, &index(&over), today, None).is_ok());
    }

    /// The care ends by its series deleted or cancelled: the last time come still holds the file.
    #[test]
    fn a_series_let_go_leaves_the_last_day_it_came() {
        let folder = std::env::temp_dir().join(format!("sioul-clients-came-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file_of = folder.join("weekly.ics");
        let ics = |status: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:e-1\r\nDTSTART:20150105T100000Z\r\nDTEND:20150105T110000Z\r\nRRULE:FREQ=WEEKLY\r\n{status}SUMMARY:Care\r\nCONTACT;ALTREP=\"sioul:contact/c-1\":A\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let event = |status: &str| {
            std::fs::write(&file_of, ics(status)).unwrap();
            crate::agenda::event_ref(&ics(status), &file_of.display().to_string(), &crate::zone::current()).unwrap()
        };
        let door = Memory::new();
        let mut s = settings();
        s.protect.health_profession = "yes".into();
        s.protect.kept_years = 10;
        let today: Date = jiff::Zoned::now().date();
        let c = record::make(&door, "A", &["c-1".into()], Billing::default()).unwrap();
        let bare = record::make(&door, "B", &["c-2".into()], Billing::default()).unwrap();
        file::write_note(&door, &c.id, &file::Note { text: "x".into(), made: "2015-01-05T10:00:00Z".into(), ..Default::default() }, &s).unwrap();
        let read = || record::list(&door).unwrap().items;
        let index = |events: &[crate::agenda::EventRef]| ties::Index::build(&door, &read(), &Sources { events, ..Sources::default() });
        let kept = |events: &[crate::agenda::EventRef]| match erase(&door, &c.id, &s, &index(events), today, None) {
            Err(Error::KeptUntil(day)) => day > years_after(today, 10).unwrap().checked_sub(jiff::Span::new().days(9)).unwrap(),
            other => panic!("{other:?}"),
        };
        // Cancelled whole, and nothing noted yet.
        assert!(kept(&[event("STATUS:CANCELLED\r\n")]));
        assert_eq!(index(&[event("STATUS:CANCELLED\r\n")]).came_on(&c.id, today), None);
        // Seen by the pass while it is there, then deleted.
        let live = event("");
        assert_eq!(note_came(&door, &read(), &index(std::slice::from_ref(&live)), today), 1);
        assert_eq!(note_came(&door, &read(), &index(std::slice::from_ref(&live)), today), 0, "written once a time");
        assert_eq!(note_came(&door, &read(), &index(&[]), today), 0);
        assert!(kept(&[]));
        let last = index(&[]).facts(&c.id, today).last.expect("said on the page");
        assert!(last > today.checked_sub(jiff::Span::new().days(9)).unwrap());
        archive(&door, &c.id, Some(today)).unwrap();
        assert!(reached_end(&read(), &index(&[]), &s, today).is_empty());
        // An appointment of one time, past, then deleted; one cancelled is no visit; a client without a file keeps no day.
        let one = |cancelled: bool| crate::agenda::EventRef { uid: "e-2".into(), start: 1_700_000_000, cancelled, contacts: vec!["sioul:contact/c-2".into()], ..Default::default() };
        assert_eq!(note_came(&door, &read(), &index(&[one(false)]), today), 0);
        file::write_description(&door, &bare.id, "x", None, &s).unwrap();
        assert_eq!(note_came(&door, &read(), &index(&[one(true)]), today), 0);
        assert_eq!(note_came(&door, &read(), &index(&[one(false)]), today), 1);
        assert_eq!(came::read(&door, &bare.id, today).unwrap(), index(&[one(false)]).came_on(&bare.id, today));
        // Joined, the client kept has the later day.
        let joined = same_as(&door, &c.id, &bare.id).unwrap();
        assert_eq!(index(&[]).facts(&joined.id, today).last, Some(last));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Each day noted leaves the client's record as the person left it, so that its earlier versions stay theirs.
    #[test]
    fn a_day_noted_never_writes_the_record() {
        let door = Memory::new();
        let today: Date = jiff::Zoned::now().date();
        let c = record::make(&door, "A", &["c-1".into()], Billing::default()).unwrap();
        file::write_description(&door, &c.id, "x", None, &settings()).unwrap();
        let before = door.read(&record::record_path(&c.id)).unwrap();
        for (n, back) in [(1, 21), (2, 14), (3, 7)] {
            let clients = record::list(&door).unwrap().items;
            let start = jiff::Timestamp::now().as_second() - back * 86_400;
            let event = crate::agenda::EventRef { uid: format!("e-{n}"), start, contacts: vec!["sioul:contact/c-1".into()], ..Default::default() };
            let index = ties::Index::build(&door, &clients, &Sources { events: std::slice::from_ref(&event), ..Sources::default() });
            assert_eq!(note_came(&door, &clients, &index, today), 1);
        }
        assert_eq!(door.read(&record::record_path(&c.id)).unwrap(), before);
    }

    /// A day written while the clock was ahead gives way to the real one; a description that does
    /// not open keeps no day from being noted; an appointment no longer there is no visit.
    #[test]
    fn the_real_day_is_noted_whatever_stands_in_its_way() {
        let door = Memory::new();
        let today: Date = jiff::Zoned::now().date();
        let c = record::make(&door, "A", &["c-1".into()], Billing::default()).unwrap();
        file::write_description(&door, &c.id, "x", None, &settings()).unwrap();
        door.damage(&file::description_path(&c.id));
        door.write(&came::path(&c.id), format!("day = \"{}\"\n", years_after(today, 10).unwrap()).as_bytes(), crate::clients::door::Expect::Any).unwrap();
        let clients = record::list(&door).unwrap().items;
        let start = jiff::Timestamp::now().as_second() - 7 * 86_400;
        let event = crate::agenda::EventRef { uid: "e-1".into(), start, ..Default::default() };
        // Tied by hand, and called off by its removal from the calendar.
        let at = Address::parse(&c.uri()).unwrap();
        ties::tie(&door, &at, "sioul:event/e-1", &ties::Said { day: Some(today.checked_sub(jiff::Span::new().days(7)).unwrap()), ..Default::default() }).unwrap();
        let index = |events: &[crate::agenda::EventRef]| ties::Index::build(&door, &clients, &Sources { events, ..Sources::default() });
        assert_eq!(index(&[]).facts(&c.id, today).last, Some(today.checked_sub(jiff::Span::new().days(7)).unwrap()), "its tie says its day still");
        assert_eq!(index(&[]).came_on(&c.id, today), None);
        assert_eq!(note_came(&door, &clients, &index(&[]), today), 0);
        assert_eq!(note_came(&door, &clients, &index(std::slice::from_ref(&event)), today), 1);
        assert_eq!(came::read(&door, &c.id, today).unwrap(), index(std::slice::from_ref(&event)).came_on(&c.id, today));
    }

    /// An appointment tied to the wrong client, its day noted, then untied, by hand or from its
    /// card: the day before it is the last one again, or none.
    #[test]
    fn a_day_of_an_appointment_untied_is_no_longer_noted() {
        let door = Memory::new();
        let today: Date = jiff::Zoned::now().date();
        let c = record::make(&door, "A", &["c-1".into()], Billing::default()).unwrap();
        file::write_description(&door, &c.id, "x", None, &settings()).unwrap();
        let clients = record::list(&door).unwrap().items;
        let event = |uid: &str, back: i64, card: &str| crate::agenda::EventRef { uid: uid.into(), start: jiff::Timestamp::now().as_second() - back * 86_400, contacts: Some(format!("sioul:contact/{card}")).filter(|_| !card.is_empty()).into_iter().collect(), ..Default::default() };
        let pass = |events: &[crate::agenda::EventRef]| {
            let index = ties::Index::build(&door, &clients, &Sources { events, ..Sources::default() });
            note_came(&door, &clients, &index, today);
            came::read(&door, &c.id, today).unwrap()
        };
        let at = Address::parse(&c.uri()).unwrap();
        let day = |back: i64| ties::Index::build(&door, &clients, &Sources { events: &[event("d", back, "c-1")], ..Sources::default() }).came_on(&c.id, today);
        for before in [None, Some(event("e-1", 21, "c-1"))] {
            let own: Vec<_> = before.iter().cloned().collect();
            let stands = pass(&own);
            assert_eq!(stands, before.as_ref().and_then(|_| day(21)));
            // By hand, and the appointment of before gone from the calendar meanwhile.
            ties::tie(&door, &at, "sioul:event/e-2", &ties::Said { day: day(7), ..Default::default() }).unwrap();
            assert_eq!(pass(&[event("e-2", 7, "")]), day(7));
            assert!(ties::untie(&door, &at, "sioul:event/e-2").unwrap());
            assert_eq!(pass(&[event("e-2", 7, "")]), stands);
            // From its card.
            assert_eq!(pass(&[event("e-3", 6, "c-1")]), day(6));
            assert!(!came::untied_from_card(&door, "sioul:event/e-3", "sioul:contact/another").unwrap());
            assert!(came::untied_from_card(&door, "sioul:event/e-3", "sioul:contact/c-1").unwrap());
            assert_eq!(pass(&[event("e-3", 6, "")]), stands);
            // Deleted, never untied: its day stays (below, the next round starts from none).
            assert_eq!(pass(&[event("e-4", 5, "c-1")]), day(5));
            assert_eq!(pass(&[]), day(5));
            assert!(came::untied_from_card(&door, "sioul:event/e-4", "sioul:contact/c-1").unwrap());
        }
    }

    /// A noted day that does not read counts as today, until the calendar's own day is written over it.
    #[test]
    fn a_noted_day_that_does_not_read_is_noted_again() {
        let door = Memory::new();
        let today: Date = jiff::Zoned::now().date();
        let mut s = settings();
        s.protect.health_profession = "yes".into();
        s.protect.kept_years = 10;
        let c = record::make(&door, "A", &["c-1".into()], Billing::default()).unwrap();
        file::write_note(&door, &c.id, &file::Note { text: "x".into(), made: "2010-03-01T10:00:00Z".into(), ..Default::default() }, &s).unwrap();
        door.write(&came::path(&c.id), b"day = ", crate::clients::door::Expect::Any).unwrap();
        let clients = record::list(&door).unwrap().items;
        let old = crate::agenda::EventRef { uid: "e-1".into(), start: 1_290_000_000, contacts: vec!["sioul:contact/c-1".into()], ..Default::default() };
        let index = |events: &[crate::agenda::EventRef]| ties::Index::build(&door, &clients, &Sources { events, ..Sources::default() });
        assert_eq!(note_came(&door, &clients, &index(&[]), today), 0);
        assert_eq!(erase(&door, &c.id, &s, &index(&[]), today, None), Err(Error::KeptUntil(years_after(today, 10).unwrap())));
        assert_eq!(note_came(&door, &clients, &index(std::slice::from_ref(&old)), today), 1);
        assert_eq!(came::read(&door, &c.id, today).unwrap(), index(std::slice::from_ref(&old)).came_on(&c.id, today));
        assert!(erase(&door, &c.id, &s, &index(std::slice::from_ref(&old)), today, None).is_ok());
    }

    /// An active client joined with one put away stays in the lists.
    #[test]
    fn a_join_never_puts_an_active_client_away() {
        let door = Memory::new();
        let mut ids: Vec<String> = (0..2).map(|_| record::make(&door, "A", &[], Billing::default()).unwrap().id).collect();
        ids.sort();
        archive(&door, &ids[0], Some("2026-01-05".parse().unwrap())).unwrap();
        let kept = same_as(&door, &ids[0], &ids[1]).unwrap();
        assert_eq!((kept.id.as_str(), kept.archived), (ids[0].as_str(), None));
    }

    /// A health professional's file that no appointment dates is kept from its notes' day, else from today.
    #[test]
    fn a_file_no_appointment_dates_is_kept_its_years() {
        let door = Memory::new();
        let mut s = settings();
        s.protect.health_profession = "yes".into();
        s.protect.kept_years = 20;
        let index = ties::Index::build(&door, &[], &Sources::default());
        let today: Date = jiff::Zoned::now().date();
        let c = record::make(&door, "A", &[], Billing::default()).unwrap();
        file::write_note(&door, &c.id, &file::Note { text: "x".into(), made: "2020-03-01T10:00:00Z".into(), ..Default::default() }, &s).unwrap();
        assert_eq!(erase(&door, &c.id, &s, &index, today, None), Err(Error::KeptUntil("2040-03-01".parse().unwrap())));
        let d = record::make(&door, "B", &[], Billing::default()).unwrap();
        file::write_description(&door, &d.id, "x", None, &s).unwrap();
        assert_eq!(erase(&door, &d.id, &s, &index, today, None), Err(Error::KeptUntil(years_after(today, 20).unwrap())));
        let none = record::make(&door, "C", &[], Billing::default()).unwrap();
        assert!(erase(&door, &none.id, &s, &index, today, None).is_ok(), "no file, nothing to keep");
    }

    /// How many files are past their time is said once a year: a day that does not read or is
    /// still to come silences nothing.
    #[test]
    fn the_word_on_files_past_their_time_comes_once_a_year() {
        let folder = std::env::temp_dir().join(format!("sioul-past-seen-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("clients-past-seen");
        let day = |text: &str| text.parse::<Date>().unwrap();
        assert!(past_word_due(&path, day("2027-03-01")), "never seen");
        past_word_seen(&path, day("2027-03-01")).unwrap();
        assert!(!past_word_due(&path, day("2027-03-01")) && !past_word_due(&path, day("2028-02-29")));
        assert!(past_word_due(&path, day("2028-03-01")), "a year later");
        assert!(past_word_due(&path, day("2027-02-01")), "seen on a day still to come");
        std::fs::write(&path, "soon").unwrap();
        assert!(past_word_due(&path, day("2027-03-01")));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
