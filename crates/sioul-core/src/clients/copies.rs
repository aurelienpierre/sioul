// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre
//! The other version of a part of a client's file, when two devices changed
//! it at once. The sharing gives the later one its place and keeps the other
//! beside it (`sioul_sync::share::conflict_name`, "n1 (conflict …).md"), a
//! name no client's code makes, so nothing else here reads it. **What was
//! written is never hidden**: the client's page shows each such copy, and the
//! person says which one stands, or keeps both notes.
//!
//! Only what a person wrote: the record, the description, a note, a row, an
//! attachment's name. The lists Sioul makes again by itself (the rows', the
//! texts read) have copies too, passed over; the export writes them all.

use super::address::valid_id;
use super::door::{Door, Expect};
use super::error::Error;
use super::view::Base;
use super::{file, record};
use serde::Serialize;
use std::collections::BTreeMap;

/// Where a copy's mark starts in its name: the same on every device, in no language.
const MARK: &str = " (conflict ";

/// What a copy is the other version of.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Record,
    Description,
    Note(String),
    Row(String, String),
    Attachment(String),
}

/// The part a copy stands beside: its path and the day and time in its
/// name; None for anything that is no copy.
pub fn original(copy: &str) -> Option<(String, String)> {
    let (folder, name) = copy.rsplit_once('/')?;
    let (stem, rest) = name.split_once(MARK)?;
    let (when, tail) = rest.split_once(')')?;
    // "n1 (conflict …) 2.md": the second of the same minute.
    let extension = tail.find('.').map_or("", |at| &tail[at..]);
    let numbered = &tail[..tail.len() - extension.len()];
    let fine = numbered.is_empty() || numbered.strip_prefix(' ').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let path = format!("{folder}/{stem}{extension}");
    (fine && super::door::checked(&path).is_ok()).then(|| (path, when.to_string()))
}

/// The client and the part a path is of; None for a list, or another client's.
fn part_of(path: &str) -> Option<(String, Part)> {
    let rest = path.strip_prefix(&format!("{}/", record::ROOT))?;
    let (id, part) = match rest.split('/').collect::<Vec<_>>().as_slice() {
        [client, "client.toml"] => (*client, Part::Record),
        [client, "description.md"] => (*client, Part::Description),
        [client, "notes", note] => (*client, Part::Note(note.strip_suffix(".md").filter(|n| valid_id(n))?.to_string())),
        [client, "db", kind, row] => (*client, Part::Row(Some(*kind).filter(|k| valid_id(k))?.to_string(), row.strip_suffix(".toml").filter(|r| valid_id(r))?.to_string())),
        [client, "files", meta] => (*client, Part::Attachment(meta.strip_suffix(".meta.toml").filter(|f| valid_id(f))?.to_string())),
        _ => return None,
    };
    valid_id(id).then(|| (id.to_string(), part))
}

/// Whether a copy kept in the clients' folder (`<id>/notes/n1 (conflict …).md`)
/// is the other version of something a person wrote: the client's page shows
/// it, where a list Sioul makes again by itself is nothing to say.
pub fn shown_on_a_page(in_the_folder: &str) -> bool {
    original(&format!("{}/{in_the_folder}", record::ROOT)).is_some_and(|(main, _)| part_of(&main).is_some())
}

/// Whether a part's text says it is health by its own mark; None when it
/// does not read, or the part has no such mark.
fn own_mark(part: &Part, text: &str) -> Option<bool> {
    match part {
        Part::Note(note) => Some(file::read_note(note, text, 0).health),
        Part::Row(kind, row) => file::parse_row("", kind, row, text, 0).ok().map(|r| r.health),
        Part::Attachment(_) => toml::from_str::<file::Attachment>(text).ok().map(|a| a.health),
        Part::Description | Part::Record => None,
    }
}

/// A part's text with its health mark set; None when it has it already, or does not read.
fn with_mark(part: &Part, text: &str) -> Option<String> {
    if own_mark(part, text)? {
        return None;
    }
    if let Part::Note(note) = part {
        return Some(file::note_text(&file::Note { health: true, ..file::read_note(note, text, 0) }));
    }
    let mut doc: toml_edit::DocumentMut = text.parse().ok()?;
    doc["health"] = toml_edit::value(true);
    Some(doc.to_string())
}

/// Whether another version kept in a client's file is health, by its own mark
/// or by what it is in: until the person settles it, the mark it alone may
/// hold counts. One that does not read counts as one.
pub(super) fn hold_health(door: &dyn Door, id: &str, settings: &super::template::Settings, own: &BTreeMap<String, super::template::FolderDef>) -> Result<bool, Error> {
    for path in door.copies(&record::folder(id))? {
        let Some((client, part)) = original(&path).and_then(|(main, _)| part_of(&main)) else { continue };
        if client != id || matches!(part, Part::Record | Part::Description) {
            continue;
        }
        let bytes = match door.read_copy(&path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => continue,
            Err(Error::Damaged(_)) => return Ok(true),
            Err(e) => return Err(e),
        };
        let Ok(text) = String::from_utf8(bytes) else { return Ok(true) };
        let by = match &part {
            Part::Note(note) => file::folder_health(settings, own, &file::read_note(note, &text, 0).folder),
            Part::Attachment(_) => toml::from_str::<file::Attachment>(&text).is_ok_and(|a| file::folder_health(settings, own, &a.folder)),
            Part::Row(kind, row) => file::parse_row("", kind, row, &text, 0).is_ok_and(|r| file::row_health_by(settings, &r).is_some()),
            Part::Record | Part::Description => false,
        };
        if by || own_mark(&part, &text).unwrap_or(true) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What the other versions kept in a client's file name of the template
/// (`file::in_use`): a note's and an attachment's folder, a record's kind and
/// the fields it fills. One that does not read is passed over.
pub(super) fn name_parts(door: &dyn Door, id: &str, mut folder: impl FnMut(String), mut row: impl FnMut(&str, file::Row)) -> Result<(), Error> {
    for path in door.copies(&record::folder(id))? {
        let Some((client, part)) = original(&path).and_then(|(main, _)| part_of(&main)) else { continue };
        if client != id || matches!(part, Part::Record | Part::Description) {
            continue;
        }
        let bytes = match door.read_copy(&path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) | Err(Error::Damaged(_)) => continue,
            Err(e) => return Err(e),
        };
        let Ok(text) = String::from_utf8(bytes) else { continue };
        match &part {
            Part::Note(note) => folder(file::read_note(note, &text, 0).folder),
            Part::Attachment(_) => {
                if let Ok(a) = toml::from_str::<file::Attachment>(&text) {
                    folder(a.folder);
                }
            }
            Part::Row(kind, id) => {
                if let Ok(r) = file::parse_row("", kind, id, &text, 0) {
                    row(kind, r);
                }
            }
            Part::Record | Part::Description => {}
        }
    }
    Ok(())
}

/// `bytes` kept beside the part at `main` as its other version, as the
/// sharing keeps one, made at `when` (as a copy's name says it; None: now);
/// once however often it is met. False, nothing written, for a file whose
/// copy no page would show (an attachment's bytes, a list).
pub(super) fn keep_beside(door: &dyn Door, main: &str, when: Option<&str>, bytes: &[u8]) -> Result<bool, Error> {
    if part_of(main).is_none() {
        return Ok(false);
    }
    let folder = super::door::folder_of(main);
    for copy in door.copies(folder)? {
        if original(&copy).is_some_and(|(of, _)| of == main) && door.read_copy(&copy)?.is_some_and(|b| b == bytes) {
            return Ok(true);
        }
    }
    let when = when.map_or_else(|| crate::zone::now().strftime("%Y-%m-%d %H.%M").to_string(), str::to_string);
    let (stem, extension) = main.rsplit_once('.').ok_or(Error::Refused("path"))?;
    for n in 1..100 {
        let number = if n == 1 { String::new() } else { format!(" {n}") };
        let copy = format!("{stem}{MARK}{when}){number}.{extension}");
        if door.read_copy(&copy)?.is_none() {
            door.write_copy(&copy, bytes)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// One other version, as the client's page shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Other {
    /// The copy's path: what `settle` takes.
    pub path: String,
    /// "note", "row", "description", "record" or "file".
    pub part: String,
    /// "Note · First visit".
    pub what: String,
    /// "Kept on 5 October at 16:05": when the version was made.
    pub when: String,
    /// What it says that the page's version does not, one line each; a note's and a description's whole text.
    pub text: String,
    /// The part itself was taken out on another device: this is all that is left of it.
    pub gone: bool,
}

/// The other versions kept in a client's file, by path. One that says the
/// same as the part it stands beside is nobody's work: passed over.
pub fn every(base: &Base, id: &str, profiles: &super::Clients) -> Result<Vec<Other>, Error> {
    let mut out = Vec::new();
    // Two devices may each have kept the same one: shown once.
    let mut met: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    for path in base.door.copies(&record::folder(id))? {
        let Some((main, when)) = original(&path) else { continue };
        let Some((client, part)) = part_of(&main) else { continue };
        if client != id {
            continue;
        }
        let Some(theirs) = base.door.read_copy(&path)?.and_then(|b| String::from_utf8(b).ok()) else { continue };
        let ours = match base.door.read_text(&main) {
            Ok(found) => found.map(|(text, _)| text),
            Err(Error::Damaged(_)) => Some(String::new()),
            Err(e) => return Err(e),
        };
        if ours.as_deref().is_some_and(|ours| ours == theirs || file::same_but_used_at(ours, &theirs)) || !met.insert((main.clone(), theirs.clone())) {
            continue;
        }
        let mut one = said(base, id, &part, ours.as_deref(), &theirs, profiles);
        one.when = when_words(base, &when);
        one.gone = ours.is_none();
        one.path = path;
        out.push(one);
    }
    Ok(out)
}

/// "2026-10-05 16.05" in words; as it is when it does not read.
fn when_words(base: &Base, when: &str) -> String {
    let read = when.split_once(' ').and_then(|(day, time)| Some((day.parse::<jiff::civil::Date>().ok()?, time.replace('.', ":"))));
    let Some((day, time)) = read else { return when.to_string() };
    let mut args = crate::i18n::args();
    args.set("day", base.day_words(day));
    args.set("time", time);
    base.tr.text("clients-other-when", Some(&args))
}

fn said(base: &Base, id: &str, of: &Part, ours: Option<&str>, theirs: &str, profiles: &super::Clients) -> Other {
    let word = |key: &str| base.tr.text(key, None);
    let titled = |kind: String, title: &str| if title.trim().is_empty() { kind } else { format!("{kind} · {}", title.trim()) };
    let (part, what, text) = match of {
        Part::Description => ("description", word("clients-place-description"), theirs.trim().to_string()),
        Part::Note(note) => {
            let read = file::read_note(note, theirs, 0);
            // The title of the page's version, so that the two are known as one; its own said when it differs.
            let now = ours.map_or_else(|| read.title.clone(), |o| file::read_note(note, o, 0).title);
            let title = (read.title.trim() != now.trim() && !read.title.trim().is_empty()).then(|| read.title.trim().to_string());
            ("note", titled(word("clients-place-note"), &now), title.into_iter().chain([read.text.trim().to_string()]).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n"))
        }
        Part::Row(kind, row) => {
            let def = base.settings.kind.get(kind);
            let names: BTreeMap<String, String> = file::attachments(base.door, id).map(|a| a.items.into_iter().map(|a| (a.id, a.name)).collect()).unwrap_or_default();
            let read = |text: &str| file::parse_row("", kind, row, text, 0).ok();
            let lines = |r: &file::Row| -> Vec<(String, String)> {
                let (day, time) = super::view::day_and_time(&r.when, base.zone);
                let when = [day.map(|d| base.day_words(d)).unwrap_or_default(), time].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
                std::iter::once((word("clients-other-day"), when)).chain(super::view::field_views(base, r, def, &names).into_iter().map(|f| (f.name, f.words))).collect()
            };
            let name = def.map_or(kind.as_str(), |d| d.name.as_str()).to_string();
            let theirs = read(theirs).map(|r| lines(&r)).unwrap_or_default();
            let now = ours.and_then(read).map(|r| lines(&r)).unwrap_or_default();
            let day = now.first().or(theirs.first()).map(|(_, d)| d.clone()).unwrap_or_default();
            ("row", titled(name, &day), differing(&now, theirs))
        }
        Part::Record => {
            let read = |text: &str| record::parse("", id, text, 0).ok();
            let lines = |c: &record::Client| {
                let cards = super::view::card_lines(base, c).into_iter().map(|l| l.name).collect::<Vec<_>>().join(", ");
                let day = |d: Option<jiff::civil::Date>| d.map(|d| base.day_words(d)).unwrap_or_default();
                let joined = base.clients.iter().find(|o| o.id == c.joined).map_or_else(|| c.joined.clone(), |o| o.shown_name(base.contacts));
                let folders = c.own_folders.values().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ");
                vec![
                    (word("clients-other-name"), c.name.clone()),
                    (word("clients-place-card"), cards),
                    (word("clients-other-billing"), super::view::billing_lines(c, profiles).join(", ")),
                    (word("clients-is-archived"), day(c.archived)),
                    (word("clients-not-a-client"), day(c.declined)),
                    (word("clients-other-kept"), if c.kept_from_agents { word("clients-yes") } else { String::new() }),
                    (word("clients-other-joined"), joined),
                    (word("clients-other-agreed"), day(c.agreed)),
                    (word("clients-folders"), folders),
                ]
            };
            let now = ours.and_then(read).map(|c| lines(&c)).unwrap_or_default();
            ("record", word("clients-other-record"), differing(&now, read(theirs).map(|c| lines(&c)).unwrap_or_default()))
        }
        Part::Attachment(_) => {
            let name = |text: &str| toml::from_str::<toml::Table>(text).ok().and_then(|t| t.get("name").and_then(toml::Value::as_str).map(str::to_string)).unwrap_or_default();
            let (now, other) = (ours.map(name).unwrap_or_default(), name(theirs));
            ("file", titled(word("clients-other-attachment"), if now.is_empty() { &other } else { &now }), if other == now { String::new() } else { other })
        }
    };
    // Its health mark, when this version alone holds it: settled either way, the mark stays.
    let marked = own_mark(of, theirs) == Some(true) && ours.and_then(|o| own_mark(of, o)) != Some(true);
    let text = [text, if marked { word("clients-health") } else { String::new() }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
    let text = if text.is_empty() { word("clients-other-small") } else { text };
    Other { part: part.to_string(), what, text, ..Other::default() }
}

/// The named lines of `theirs` that `ours` does not say alike, "Skin: Redness"; one left empty says so by a dash.
fn differing(ours: &[(String, String)], theirs: Vec<(String, String)>) -> String {
    let other = |(name, words): &(String, String)| ours.iter().find(|(n, _)| n == name).map_or(!words.is_empty(), |(_, w)| w != words);
    theirs.iter().filter(|l| other(l)).map(|(name, words)| format!("{name}: {}", if words.is_empty() { "—" } else { words })).collect::<Vec<_>>().join("\n")
}

/// What the person says of another version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// It takes the part's place.
    Use,
    /// Both notes stay: it becomes a note of its own.
    Both,
    /// The part stays as the page shows it, and the copy goes.
    Leave,
}

impl Choice {
    pub fn of(id: &str) -> Option<Choice> {
        Some(match id {
            "use" => Choice::Use,
            "both" => Choice::Both,
            "leave" => Choice::Leave,
            _ => return None,
        })
    }
}

/// What a `settle` changed, for its Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    copy: String,
    held: Vec<u8>,
    /// The file written, as it was and as it is; none when nothing was.
    wrote: Option<(String, Option<String>, String)>,
}

/// Another version settled: what is written is written before the copy goes,
/// so that a stop between the two loses neither. A health mark one of the two
/// holds stays, whichever is chosen: marked on one device and not on the
/// other, it is taken off by the person alone, never by a choice of words.
pub fn settle(door: &dyn Door, copy: &str, choice: Choice) -> Result<Settled, Error> {
    let (main, _) = original(copy).ok_or(Error::Refused("path"))?;
    let (id, part) = part_of(&main).ok_or(Error::Refused("path"))?;
    let settled_of = main.clone();
    let held = door.read_copy(copy)?.ok_or(Error::NotFound)?;
    let text = String::from_utf8(held.clone()).map_err(|_| Error::Damaged(copy.to_string()))?;
    let wrote = match choice {
        Choice::Leave => {
            // One that does not open is left as it is.
            let now = match door.read_text(&main) {
                Err(Error::Damaged(_)) => None,
                now => now?,
            };
            // The health mark the copy alone holds; what a row used, said anew where the copy says otherwise of it.
            let left = |now: &str| {
                let marked = if own_mark(&part, &text) == Some(true) { with_mark(&part, now) } else { None };
                let kept = marked.as_deref().unwrap_or(now);
                let said = if file::used_at(&text) > 0 { file::said_again(&main, kept, Some(&text)) } else { kept.to_string() };
                (said != now).then_some(said)
            };
            match now.and_then(|(now, generation)| Some((left(&now)?, now, generation))) {
                Some((marked, now, generation)) => {
                    door.write(&main, marked.as_bytes(), Expect::Generation(generation))?;
                    Some((main, Some(now), marked))
                }
                None => None,
            }
        }
        Choice::Use => {
            let reads = match &part {
                Part::Record => record::parse(copy, &id, &text, 0).map(|_| ()),
                Part::Row(kind, row) => file::parse_row(copy, kind, row, &text, 0).map(|_| ()),
                Part::Attachment(_) => toml::from_str::<file::Attachment>(&text).map(|_| ()).map_err(|_| Error::Damaged(copy.to_string())),
                Part::Description | Part::Note(_) => Ok(()),
            };
            reads?;
            let now = door.read_text(&main)?;
            let text = match (&part, &now) {
                (Part::Record, Some((now, _))) => super::merging::standing(now, &text),
                (_, Some((now, _))) if own_mark(&part, now) == Some(true) => with_mark(&part, &text).unwrap_or(text),
                _ => text,
            };
            let text = file::said_again(&main, &text, now.as_ref().map(|(now, _)| now.as_str()));
            door.write(&main, text.as_bytes(), now.as_ref().map_or(Expect::Absent, |(_, g)| Expect::Generation(*g)))?;
            Some((main, now.map(|(t, _)| t), text))
        }
        Choice::Both => {
            let Part::Note(_) = part else { return Err(Error::Refused("both versions are kept of a note alone")) };
            let path = file::note_path(&id, &crate::ids::new());
            // The note of the page is marked: the one made of its other version is too.
            let marked = door.read_text(&main).ok().flatten().is_some_and(|(now, _)| own_mark(&part, &now) == Some(true));
            let text = Some(text.as_str()).filter(|_| marked).and_then(|t| with_mark(&part, t)).unwrap_or(text);
            door.write(&path, text.as_bytes(), Expect::Absent)?;
            Some((path, None, text))
        }
    };
    door.remove_copy(copy)?;
    // The same version kept a second time (by another device) is settled with it.
    for twin in door.copies(super::door::folder_of(&settled_of))? {
        if original(&twin).is_some_and(|(of, _)| of == settled_of) && door.read_copy(&twin)?.is_some_and(|b| b == held) {
            door.remove_copy(&twin)?;
        }
    }
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(Settled { copy: copy.to_string(), held, wrote })
}

/// A `settle` undone: the copy first, then what was written as it was,
/// while nobody changed it since (else false, and nothing is).
pub fn unsettle(door: &dyn Door, settled: &Settled) -> Result<bool, Error> {
    let now = match &settled.wrote {
        Some((path, _, after)) => {
            let now = door.read_text(path)?;
            if now.as_ref().map(|(t, _)| t) != Some(after) {
                return Ok(false);
            }
            now
        }
        None => None,
    };
    door.write_copy(&settled.copy, &settled.held)?;
    if let (Some((path, before, after)), Some((_, generation))) = (&settled.wrote, now) {
        match before.as_ref().map(|text| file::said_again(path, text, Some(after))) {
            Some(text) => {
                door.write(path, text.as_bytes(), Expect::Generation(generation))?;
            }
            None => {
                door.remove(path)?;
            }
        }
    }
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::door::{Sealed, sealed_store};
    use crate::clients::template::{FieldDef, FieldType, KindDef, Settings};
    use crate::clients::ties::{Index, Sources};
    use crate::i18n::Translator;
    use crate::clients::Billing;

    #[test]
    fn a_copy_is_known_by_its_name() {
        assert!(shown_on_a_page("c/notes/n1 (conflict 2026-10-05 16.05).md") && shown_on_a_page("c/client (conflict 2026-10-05 16.05).toml"));
        assert!(!shown_on_a_page("c/rows (conflict 2026-10-05 16.05).toml") && !shown_on_a_page("moved (conflict 2026-10-05 16.05).toml"));
        let of = |p: &str| original(p).map(|(m, w)| format!("{m} | {w}"));
        assert_eq!(of("data/clients/c/notes/n1 (conflict 2026-10-05 16.05).md").unwrap(), "data/clients/c/notes/n1.md | 2026-10-05 16.05");
        assert_eq!(of("data/clients/c/notes/n1 (conflict 2026-10-05 16.05) 2.md").unwrap(), "data/clients/c/notes/n1.md | 2026-10-05 16.05");
        assert_eq!(of("data/clients/c/files/f1.meta (conflict 2026-10-05 16.05).toml").unwrap(), "data/clients/c/files/f1.meta.toml | 2026-10-05 16.05");
        for none in ["data/clients/c/notes/n1.md", "data/clients/c/notes/n1 (copy).md", "data/clients/../n1 (conflict 2026).md", "data/clients/c/notes/n1 (conflict 2026) x.md"] {
            assert_eq!(of(none), None, "{none}");
        }
    }

    /// Two devices changed a note, a record and the client: each other
    /// version is shown with what it says, chosen, kept as a note of its own
    /// or left out, and every choice is undone whole.
    #[test]
    fn the_other_version_is_shown_and_settled() {
        let (folder, store) = sealed_store("copies");
        let door = Sealed::new(store);
        let mut settings = Settings::default();
        let field = |name: &str| FieldDef { name: name.into(), kind: FieldType::Text, ..FieldDef::default() };
        settings.kind.insert("session".into(), KindDef { name: "Session".into(), field: [("skin".to_string(), field("Skin")), ("plan".to_string(), field("Plan"))].into(), ..KindDef::default() });
        let c = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
        let note = file::write_note(&door, &c.id, &file::Note { title: "First visit".into(), text: "Came late.\n".into(), ..Default::default() }, &settings).unwrap();
        let fields = |skin: &str| BTreeMap::from([("skin".to_string(), toml::Value::from(skin)), ("plan".to_string(), toml::Value::from("Rest"))]);
        let row = file::add_row(&door, &c.id, "session", "2026-11-03", fields("Calm"), &settings).unwrap();

        // The copies, as the sharing leaves them; one of a list Sioul makes again, one that says the same.
        let beside = |path: &str, text: &str| {
            let (stem, extension) = path.rsplit_once('.').unwrap();
            let copy = format!("{stem} (conflict 2026-11-05 16.05).{extension}");
            door.write_copy(&copy, text.as_bytes()).unwrap();
            copy
        };
        let note_path = file::note_path(&c.id, &note.id);
        let now = |path: &str| door.read_text(path).unwrap().map(|(t, _)| t);
        let note_copy = beside(&note_path, &now(&note_path).unwrap().replace("Came late.", "Came on time."));
        let row_path = file::row_path(&c.id, "session", &row.id);
        let row_copy = beside(&row_path, &now(&row_path).unwrap().replace("Calm", "Redness"));
        let record_copy = beside(&record::record_path(&c.id), &now(&record::record_path(&c.id)).unwrap().replace("Marie Exemple", "Marie Example"));
        beside(&file::rows_path(&c.id), "");
        let same = beside(&file::description_path(&c.id), "");
        door.write(&file::description_path(&c.id), b"", Expect::Any).unwrap();

        let tr = Translator::new("en");
        let zone = jiff::tz::TimeZone::UTC;
        let describe = |uri: &str| crate::links::Related { uri: uri.into(), kind: crate::links::kind_of(uri), title: String::new(), detail: String::new(), when: None, key: String::new(), how: String::new(), found: false, program: false, rid: String::new() };
        let clients = record::list(&door).unwrap().items;
        let index = Index::build(&door, &clients, &Sources::default());
        let base = Base { door: &door, settings: &settings, clients: &clients, unread: 0, contacts: &[], events: &[], index: &index, today: "2026-11-24".parse().unwrap(), zone: &zone, tr: &tr, describe: &describe };
        let shown = || every(&base, &c.id, &super::super::Clients::default()).unwrap();
        let seen: Vec<(String, String, String)> = shown().into_iter().map(|o| (o.part, o.what, o.text)).collect();
        let one = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(seen, [one("record", "Name, cards and billing", "Name: Marie Example"), one("row", &format!("Session · {}", tr.day_in("2026-11-03".parse().unwrap(), base.today)), "Skin: Redness"), one("note", "Note · First visit", "Came on time.")], "each part, and nothing said twice ({same} says the same)");
        assert!(shown()[0].when.contains("16:05"), "{}", shown()[0].when);

        // Its own note, then undone: the copy is back, the new note gone.
        let done = settle(&door, &note_copy, Choice::Both).unwrap();
        assert_eq!((file::notes(&door, &c.id).unwrap().items.len(), shown().len()), (2, 2));
        assert!(unsettle(&door, &done).unwrap());
        assert_eq!((file::notes(&door, &c.id).unwrap().items.len(), shown().len()), (1, 3));
        // Used: it takes the note's place; undone, both as they were.
        let done = settle(&door, &note_copy, Choice::Use).unwrap();
        assert_eq!((file::note(&door, &c.id, &note.id).unwrap().unwrap().text.trim(), shown().len()), ("Came on time.", 2));
        assert!(unsettle(&door, &done).unwrap());
        assert_eq!((file::note(&door, &c.id, &note.id).unwrap().unwrap().text.trim(), shown().len()), ("Came late.", 3));
        // Changed since: an Undo writes over nothing.
        let done = settle(&door, &note_copy, Choice::Use).unwrap();
        file::write_note(&door, &c.id, &file::Note { text: "Later.".into(), ..file::note(&door, &c.id, &note.id).unwrap().unwrap() }, &settings).unwrap();
        assert!(!unsettle(&door, &done).unwrap() && file::note(&door, &c.id, &note.id).unwrap().unwrap().text.trim() == "Later.");
        // The record's and the row's; both versions are a note's alone; a copy that does not read is never put in place.
        settle(&door, &row_copy, Choice::Use).unwrap();
        assert_eq!(file::row(&door, &c.id, "session", &row.id).unwrap().unwrap().fields["skin"].as_str(), Some("Redness"));
        assert!(matches!(settle(&door, &record_copy, Choice::Both), Err(Error::Refused(_))));
        settle(&door, &record_copy, Choice::Leave).unwrap();
        assert_eq!((record::read(&door, &c.id).unwrap().unwrap().name.as_str(), shown().len()), ("Marie Exemple", 0));
        let torn = beside(&row_path, "id = ");
        assert!(matches!(settle(&door, &torn, Choice::Use), Err(Error::Damaged(_))) && now(&row_path).unwrap().contains("Redness"));
        // A note taken out elsewhere while it was changed here: all that is left of it, put back by one press.
        let gone = beside(&note_path, &now(&note_path).unwrap());
        settle(&door, &torn, Choice::Leave).unwrap();
        file::remove_note(&door, &c.id, &note.id).unwrap();
        assert!(shown()[0].gone);
        settle(&door, &gone, Choice::Use).unwrap();
        assert_eq!((file::note(&door, &c.id, &note.id).unwrap().unwrap().text.trim(), shown().len()), ("Later.", 0));
        for outside in ["data/clients/questions.toml", "sioul.toml", &note_path] {
            assert!(settle(&door, outside, Choice::Leave).is_err(), "{outside}");
        }
        let _ = std::fs::remove_dir_all(folder);
    }
}
