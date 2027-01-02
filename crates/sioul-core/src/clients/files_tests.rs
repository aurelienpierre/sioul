// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The clients' files on invented data: the file's parts, every evolution
//! of the templates, ties from both ends.

use super::Error;
use super::door::{Door, Expect, Memory, Opened};
use super::file::{self, RowChange, Value};
use super::record::{self, Billing};
use super::template::{self, FolderState, Settings};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// A configuration file of a test's own.
fn config_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-clients-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(&path, "# Mine.\nlanguage = \"en\"\n").unwrap();
    path
}

fn settings(path: &std::path::Path) -> Settings {
    let text = std::fs::read_to_string(path).unwrap();
    let config: crate::config::Config = toml::from_str(&text).unwrap();
    config.clients
}

fn fields(pairs: &[(&str, toml::Value)]) -> BTreeMap<String, toml::Value> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// A file's parts: nothing until used; each part a file of its own; a
/// damaged part costs that one.
#[test]
fn a_file_appears_when_used_and_each_part_stands_alone() {
    let door = Memory::new();
    let path = config_file("parts");
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
    assert!(!file::has_file(&door, &client.id).unwrap(), "lean: no file until used");
    let none = settings(&path);
    // A description, a note, an attachment: no template needed.
    file::write_description(&door, &client.id, "Allergic to latex.\n", None, &none).unwrap();
    assert!(file::has_file(&door, &client.id).unwrap());
    let note = file::write_note(&door, &client.id, &file::Note { title: "First: a visit".into(), text: "Came on time.\n".into(), ties: vec!["sioul:event/e-1".into()], ..Default::default() }, &none).unwrap();
    let read = file::note(&door, &client.id, &note.id).unwrap().unwrap();
    assert_eq!((read.title.as_str(), read.text.as_str(), read.ties.clone()), ("First: a visit", "Came on time.\n", vec!["sioul:event/e-1".to_string()]));
    let second = file::write_note(&door, &client.id, &file::Note { title: "Second".into(), text: "x".into(), ..Default::default() }, &none).unwrap();
    let pdf = file::attach(&door, &client.id, "Consent 2026.pdf", "", "", "application/pdf", b"%PDF-1.7", &none).unwrap();
    assert_eq!(file::attachment_bytes(&door, &client.id, &pdf.id).unwrap(), b"%PDF-1.7");
    // A copy of a message's attachment names its source; one without is refused.
    let copy = file::attach_copy(&door, &client.id, "Prescription.pdf", "", "", "application/pdf", b"%PDF", "mid:rx@example.org", &none).unwrap();
    assert_eq!(file::attachments(&door, &client.id).unwrap().items.iter().find(|a| a.id == copy.id).map(|a| a.source.as_str()), Some("mid:rx@example.org"));
    assert_eq!(file::attach_copy(&door, &client.id, "x", "", "", "", b"x", " ", &none), Err(super::Error::Refused("a copy names its source")));
    // No name on the disk: every path is made of ids.
    for p in door.paths() {
        assert!(!p.contains("Consent") && !p.contains("Marie") && !p.contains("visit"), "{p}");
    }
    // A damaged note costs that note.
    door.damage(&file::note_path(&client.id, &second.id));
    let notes = file::notes(&door, &client.id).unwrap();
    assert_eq!((notes.items.len(), notes.damaged), (1, 1));
    // Written over a change made meanwhile: refused, never written over.
    let stale = file::Note { text: "older".into(), ..read.clone() };
    file::write_note(&door, &client.id, &file::Note { text: "newer".into(), ..read }, &none).unwrap();
    assert_eq!(file::write_note(&door, &client.id, &stale, &none), Err(super::Error::Changed));
}

/// A part put back by Undo: while it is as the change left it, never over a
/// later one; never a record, a list, nor a path of its own making.
#[test]
fn a_part_is_put_back_while_nothing_changed_it_since() {
    let door = Memory::new();
    let none = Settings::default();
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
    let path = file::description_path(&client.id);
    file::write_description(&door, &client.id, "One", None, &none).unwrap();
    file::write_description(&door, &client.id, "Two", None, &none).unwrap();
    assert_eq!(file::put_part_back(&door, &path, Some("One"), Some("Two")), Ok(true));
    assert_eq!(file::part_text(&door, &path).unwrap().as_deref(), Some("One"));
    file::write_description(&door, &client.id, "Three", None, &none).unwrap();
    assert_eq!(file::put_part_back(&door, &path, None, Some("One")), Ok(false), "changed since: left as it is");
    let note = file::write_note(&door, &client.id, &file::Note { text: "x".into(), ..Default::default() }, &none).unwrap();
    let at = file::note_path(&client.id, &note.id);
    let kept = file::part_text(&door, &at).unwrap();
    assert_eq!(file::put_part_back(&door, &at, None, kept.as_deref()), Ok(true), "a new note's Undo takes it out");
    assert!(file::notes(&door, &client.id).unwrap().items.is_empty());
    for other in [record::record_path(&client.id), file::rows_path(&client.id), format!("{}/notes/../client.md", record::folder(&client.id))] {
        assert_eq!(file::put_part_back(&door, &other, None, None), Err(super::Error::Refused("path")), "{other}");
    }
}

/// A description first written here never replaces one that came meanwhile,
/// and an emptied one never takes out one changed since it was read.
#[test]
fn a_description_is_written_over_what_was_read_alone() {
    let door = Memory::new();
    let none = Settings::default();
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
    let write = |text: &str, read: Option<u64>| file::write_description(&door, &client.id, text, read, &none);
    let first = write("From the phone.", Some(0)).unwrap();
    assert_eq!(write("From here.", Some(0)), Err(super::Error::Changed), "read none, one is there now");
    assert_eq!(write("", Some(0)), Err(super::Error::Changed));
    write("From the phone, longer.", Some(first)).unwrap();
    assert_eq!(write("", Some(first)), Err(super::Error::Changed));
    let now = file::description(&door, &client.id).unwrap().unwrap();
    assert_eq!(now.text, "From the phone, longer.");
    write("", Some(now.generation)).unwrap();
    assert!(file::description(&door, &client.id).unwrap().is_none());
}

/// One client's folder emptied into another: how many things went.
fn emptied(door: &Memory, id: &str, from: &str, to: &str, s: &Settings) -> usize {
    let mut out = super::folders::Moving::default();
    file::move_folder_contents(door, id, from, to, s, &mut out).unwrap();
    assert_eq!(out.stayed, 0);
    out.moved.len()
}

/// Every evolution of the folder tree: added (everywhere, empty), renamed
/// (id stays), removed while a file holds something (stays there only),
/// unknown to an older device.
#[test]
fn the_folder_tree_evolves_without_rewriting_files() {
    let path = config_file("folders");
    let consents = template::add_folder(&path, "Consents", "").unwrap();
    let pictures = template::add_folder(&path, "Pictures", "").unwrap();
    assert_eq!((consents.id.as_str(), settings(&path).folders_version), ("consents", 2));
    assert!(template::add_folder(&path, "Inside pictures", "nope").is_err(), "one level, under a top folder");
    template::rename_folder(&path, &consents.id, "Signed consents").unwrap();
    let s = settings(&path);
    assert_eq!((s.folder["consents"].name.as_str(), s.folders_version), ("Signed consents", 3));
    template::remove_folder(&path, &pictures.id).unwrap();
    let s = settings(&path);
    let used: BTreeSet<String> = ["pictures".to_string(), "from-a-newer-device".to_string()].into();
    let shown = template::folders_of(&BTreeMap::new(), &s, &used);
    let state = |id: &str| shown.iter().find(|f| f.id == id).map(|f| f.state);
    assert_eq!(state("consents"), Some(FolderState::Template));
    assert_eq!(state("pictures"), Some(FolderState::NoLongerInTemplate), "kept where it holds something");
    assert_eq!(state("from-a-newer-device"), Some(FolderState::NotInTemplateYet));
    assert_eq!(template::folders_of(&BTreeMap::new(), &s, &BTreeSet::new()).iter().filter(|f| f.id == "pictures").count(), 0, "gone where it holds nothing");
    // Move its contents…: a note and an attachment out of the removed folder.
    let door = Memory::new();
    let client = record::make(&door, "", &[], Billing::default()).unwrap();
    file::write_note(&door, &client.id, &file::Note { folder: "pictures".into(), text: "x".into(), ..Default::default() }, &s).unwrap();
    file::attach(&door, &client.id, "a.jpg", "pictures", "", "image/jpeg", b"jpg", &s).unwrap();
    assert_eq!(emptied(&door, &client.id, "pictures", "consents", &s), 2);
    assert!(file::notes(&door, &client.id).unwrap().items.iter().all(|n| n.folder == "consents"));
    assert!(file::attachments(&door, &client.id).unwrap().items.iter().all(|a| a.folder == "consents"));
    // One attachment alone, out of its folder and into another: health by the folder while it is there,
    // and by its own mark once it leaves; the folder entered writes none.
    let one = file::attachments(&door, &client.id).unwrap().items[0].id.clone();
    let mut marked = s.clone();
    marked.folder.get_mut("consents").unwrap().health = true;
    let moved = file::move_attachment(&door, &client.id, &one, "", &s).unwrap();
    assert_eq!((moved.folder.as_str(), moved.health), ("", false));
    assert!(!file::move_attachment(&door, &client.id, &one, "consents", &marked).unwrap().health);
    assert!(file::move_attachment(&door, &client.id, &one, "", &marked).unwrap().health, "the mark leaves with it");
    assert!(file::move_attachment(&door, &client.id, &one, "pictures", &marked).unwrap().health, "never unmarked by a move");
    // Undo puts the part back, the version raised again.
    let removed = template::remove_folder(&path, "consents").unwrap();
    template::undo(&path, &removed).unwrap();
    let s = settings(&path);
    assert_eq!((s.folder["consents"].removed, s.folders_version), (0, 6));
    assert!(std::fs::read_to_string(&path).unwrap().contains("# Mine."), "comments kept");
}

/// Every evolution of a kind: a field added (no default written), renamed,
/// its type changed (a value kept as written), removed and brought back; a
/// choice added, renamed, archived; the kind archived; each row keeping
/// the version it was written with; an older device reading only.
#[test]
fn the_kinds_evolve_and_rows_keep_their_version() {
    let door = Memory::new();
    let path = config_file("kinds");
    let client = record::make(&door, "", &["c-1".into()], Billing::default()).unwrap();
    let kind = template::add_kind(&path, "Acte de soin").unwrap().id;
    assert_eq!(kind, "acte-de-soin");
    let notes = template::add_field(&path, &kind, "Notes", "text").unwrap().id;
    let minutes = template::add_field(&path, &kind, "Minutes", "line").unwrap().id;
    assert!(template::add_field(&path, &kind, "Odd", "hologram").is_err(), "a type this Sioul does not know is never made");
    let s = settings(&path);
    let old = file::add_row(&door, &client.id, &kind, "2026-11-03T16:00:00+01:00", fields(&[(&notes, "Fine".into()), (&minutes, "forty".into())]), &s).unwrap();
    assert_eq!(old.schema, s.kinds_version);
    assert_eq!(file::add_row(&door, &client.id, &kind, "2026-11-04", fields(&[(&notes, " ".into())]), &s), Err(super::Error::Empty), "a row saved untouched is not kept");

    // A field added: the older row shows it empty, nothing written into it.
    let price = template::add_field(&path, &kind, "Price", "amount").unwrap().id;
    let s = settings(&path);
    let before = door.read(&file::row_path(&client.id, &kind, &old.id)).unwrap().unwrap();
    let row = file::row(&door, &client.id, &kind, &old.id).unwrap().unwrap();
    assert_eq!(row.value(s.kind.get(&kind), &price), Value::Empty);
    assert_eq!(door.read(&file::row_path(&client.id, &kind, &old.id)).unwrap().unwrap(), before, "no default written");
    // Renamed: its id, and the value, stay.
    template::rename_field(&path, &kind, &notes, "Session notes").unwrap();
    let s = settings(&path);
    assert_eq!(row.value(s.kind.get(&kind), &notes), Value::Text("Fine".into()));
    // Its type changed: a value that no longer fits is kept as written.
    template::retype_field(&path, &kind, &minutes, "number").unwrap();
    let s = settings(&path);
    assert_eq!(row.value(s.kind.get(&kind), &minutes), Value::AsWrittenBefore("forty".into()));
    assert_eq!(file::row(&door, &client.id, &kind, &old.id).unwrap().unwrap().fields[&minutes], toml::Value::String("forty".into()), "kept as written");
    // Removed, then brought back: the value was kept all along.
    template::remove_field(&path, &kind, &notes).unwrap();
    assert!(settings(&path).kind[&kind].field[&notes].removed > 0);
    template::bring_back_field(&path, &kind, &notes).unwrap();
    let s = settings(&path);
    assert_eq!((s.kind[&kind].field[&notes].removed, row.value(s.kind.get(&kind), &notes)), (0, Value::Text("Fine".into())));
    // Choices: added, renamed, archived.
    let skin = template::add_field(&path, &kind, "Skin", "choice").unwrap().id;
    let dry = template::add_choice(&path, &kind, &skin, "Dry").unwrap().id;
    template::rename_choice(&path, &kind, &skin, &dry, "Very dry").unwrap();
    template::archive_choice(&path, &kind, &skin, &dry).unwrap();
    let s = settings(&path);
    let choice = &s.kind[&kind].field[&skin].choice[&dry];
    assert_eq!((choice.name.as_str(), choice.archived > 0), ("Very dry", true));
    // Each row keeps the version it was written with; a later one has its own.
    let later = file::add_row(&door, &client.id, &kind, "2026-11-10", fields(&[(&skin, "dry".into()), (&minutes, 30.into())]), &s).unwrap();
    assert!(later.schema > old.schema);
    assert_eq!(file::row(&door, &client.id, &kind, &old.id).unwrap().unwrap().schema, old.schema);
    assert_eq!(later.value(s.kind.get(&kind), &skin), Value::Choices(vec!["dry".into()]), "an archived choice still reads");
    // A kind removed is archived: its rows stay; no new one is made.
    template::archive_kind(&path, &kind).unwrap();
    let s = settings(&path);
    assert_eq!(file::rows(&door, &client.id).unwrap().items.len(), 2);
    assert_eq!(file::add_row(&door, &client.id, &kind, "2026-11-11", fields(&[(&notes, "x".into())]), &s), Err(super::Error::NotFound));
    template::bring_back_kind(&path, &kind).unwrap();
    let s = settings(&path);

    // An older device: its template lacks a field the row holds; it reads, never writes.
    let mut older = s.clone();
    older.kind.get_mut(&kind).unwrap().field.remove(&skin);
    let newer_row = file::row(&door, &client.id, &kind, &later.id).unwrap().unwrap();
    assert!(newer_row.read_only(&older));
    // A version number alone never makes a row read only: it travels as a setting and may go back.
    assert!(!newer_row.read_only(&Settings { kinds_version: 1, ..s.clone() }));
    // A choice its list lacks does.
    let mut no_choice = s.clone();
    no_choice.kind.get_mut(&kind).unwrap().field.get_mut(&skin).unwrap().choice.clear();
    assert!(newer_row.read_only(&no_choice));
    assert_eq!(file::change_row(&door, &client.id, &kind, &later.id, &RowChange { fields: vec![(notes.clone(), Some("x".into()))], ..Default::default() }, &older), Err(super::Error::NewerTemplate));
    // A field this device does not know at all: "fields of a newer template".
    let mut unknown_kind = s.kind[&kind].clone();
    unknown_kind.field.remove(&skin);
    assert!(matches!(newer_row.value(Some(&unknown_kind), &skin), Value::Unknown(_)));
    // Written field by field: what a newer device wrote stays.
    door.update(&file::row_path(&client.id, &kind, &old.id), &mut |now| Ok(Some(format!("future = \"kept\"\n{}", String::from_utf8_lossy(now.unwrap())).into_bytes()))).unwrap();
    file::change_row(&door, &client.id, &kind, &old.id, &RowChange { fields: vec![(minutes.clone(), Some(45.into()))], ..Default::default() }, &s).unwrap();
    let text = door.read_text(&file::row_path(&client.id, &kind, &old.id)).unwrap().unwrap().0;
    assert!(text.contains("future = \"kept\"") && text.contains("Fine"), "{text}");
    assert_eq!(file::row(&door, &client.id, &kind, &old.id).unwrap().unwrap().value(s.kind.get(&kind), &minutes), Value::Number { value: 45.0, unit: String::new() });
}

/// Starts by trade are data: each writes its kinds and folders where their
/// ids are free, in the window's language, and proposes, never sets, what protects.
#[test]
fn a_start_by_trade_is_data() {
    let starts = template::starts("fr");
    assert_eq!(starts.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["beauty", "care", "consulting", "craft"]);
    assert_eq!(starts[1].name, "Cabinet de soins");
    let path = config_file("starts");
    template::add_kind(&path, "Session").unwrap();
    let (info, written) = template::start_from(&path, "care", "fr").unwrap();
    assert_eq!(info.proposes, vec!["keep-tied", "stay-here", "keeping"]);
    assert!(!written.contains(&"kind.session".to_string()), "the person's own kind kept, never written over");
    assert!(written.contains(&"folder.consents".to_string()));
    let s = settings(&path);
    assert_eq!((s.kind["session"].name.as_str(), s.folder["received"].name.as_str(), s.folder["received"].health), ("Session", "Documents reçus", true));
    assert_eq!(s.protect, super::protect::Protect::default(), "nothing set: proposed only");
    let (_, written) = template::start_from(&path, "beauty", "en").unwrap();
    let s = settings(&path);
    assert!(written.contains(&"kind.treatment".to_string()));
    assert_eq!(s.kind["treatment"].field["price"].kind, template::FieldType::Amount);
    assert!(s.kind["treatment"].default, "the default of appointments, none being one");
    template::start_from(&path, "consulting", "en").unwrap();
    let s = settings(&path);
    assert!(!s.kind["meeting"].default && s.kind["treatment"].default, "one default kind: the first stays");
}

/// A row removed: its ties move to the client, its notes become the file's.
#[test]
fn a_row_removed_leaves_its_ties_to_the_client() {
    use super::address::Address;
    use super::ties::{self, Said};
    let door = Memory::new();
    let path = config_file("rowties");
    let client = record::make(&door, "", &[], Billing::default()).unwrap();
    let kind = template::add_kind(&path, "Session").unwrap().id;
    let field = template::add_field(&path, &kind, "Notes", "text").unwrap().id;
    let s = settings(&path);
    let row = file::add_row(&door, &client.id, &kind, "2026-11-03T16:00:00+01:00", fields(&[(&field, "x".into())]), &s).unwrap();
    let at = Address::Row { client: client.id.clone(), kind: kind.clone(), row: row.id.clone() };
    let said = Said { day: Some("2026-11-03".parse().unwrap()), title: "Facial".into(), ..Said::default() };
    ties::tie(&door, &at, "sioul:event/e-1", &said).unwrap();
    ties::tie(&door, &at, "sioul:event/e-1", &said).unwrap();
    assert_eq!(ties::ties_of(&door, &client.id).unwrap().items.len(), 1, "made twice, one file");
    let note = file::write_note(&door, &client.id, &file::Note { row: format!("{kind}/{}", row.id), text: "about the row".into(), ..Default::default() }, &s).unwrap();
    file::remove_row(&door, &client.id, &kind, &row.id).unwrap();
    let ties = ties::ties_of(&door, &client.id).unwrap().items;
    assert_eq!((ties.len(), ties[0].at.clone(), ties[0].title.as_str()), (1, client.uri(), "Facial"));
    assert_eq!(file::note(&door, &client.id, &note.id).unwrap().unwrap().row, "", "the note stays, the file's");
    assert!(file::rows(&door, &client.id).unwrap().items.is_empty());
}

/// The rows' list is rebuilt from the rows when it does not open, and a row
/// it lacks (arrived from another device first) is read.
#[test]
fn the_rows_list_is_rebuilt_from_the_rows() {
    let door = Memory::new();
    let path = config_file("rowslist");
    let client = record::make(&door, "", &[], Billing::default()).unwrap();
    let kind = template::add_kind(&path, "Order").unwrap().id;
    let field = template::add_field(&path, &kind, "Item", "line").unwrap().id;
    let s = settings(&path);
    let a = file::add_row(&door, &client.id, &kind, "2026-11-01", fields(&[(&field, "Bowl".into())]), &s).unwrap();
    // A row written by another device, not yet in this list.
    let b = format!("id = \"b-row\"\nkind = \"{kind}\"\nschema = 1\nwhen = \"2026-11-02\"\n[fields]\n{field} = \"Cup\"\n");
    door.write(&file::row_path(&client.id, &kind, "b-row"), b.as_bytes(), Expect::Any).unwrap();
    let rows = file::rows(&door, &client.id).unwrap().items;
    assert_eq!(rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["b-row", a.id.as_str()], "newest first");
    door.damage(&file::rows_path(&client.id));
    assert_eq!(file::rows(&door, &client.id).unwrap().items.len(), 2, "read from the rows");
    assert_eq!(file::rebuild_rows(&door, &client.id).unwrap(), 2);
}

/// A tie file keeps what this version does not know through every change
/// (`refresh_said`, a row removed, Same as…), reads `[shown]` over what the
/// event said, and an event absent on this device removes or rewrites nothing.
#[test]
fn a_tie_keeps_what_it_does_not_know_and_outlives_an_absent_event() {
    use super::address::Address;
    use super::ties::{self, Said, Sources};
    let door = Memory::new();
    let path = config_file("tiekeys");
    let client = record::make(&door, "", &[], Billing::default()).unwrap();
    let kind = template::add_kind(&path, "Session").unwrap().id;
    let field = template::add_field(&path, &kind, "Notes", "text").unwrap().id;
    let s = settings(&path);
    let row = file::add_row(&door, &client.id, &kind, "2026-11-03", fields(&[(&field, "x".into())]), &s).unwrap();
    let at = Address::Row { client: client.id.clone(), kind: kind.clone(), row: row.id.clone() };
    ties::tie(&door, &at, "sioul:event/e-1", &Said { day: Some("2026-11-03".parse().unwrap()), title: "Appointment".into(), ..Said::default() }).unwrap();
    let tie_path = door.paths().into_iter().find(|p| p.contains("/ties/")).unwrap();
    let text = door.read_text(&tie_path).unwrap().unwrap().0;
    assert!(text.contains("format = 1"), "{text}");
    // A newer Sioul's key and table, and the real words over a neutral event.
    door.write(&tie_path, format!("{text}future = \"kept\"\n\n[shown]\ntitle = \"Facial, Marie Exemple\"\n\n[later]\nflag = true\n").as_bytes(), Expect::Any).unwrap();
    // Made twice: the file there stays as it is.
    ties::tie(&door, &at, "sioul:event/e-1", &Said::default()).unwrap();
    ties::refresh_said(&door, &at, "sioul:event/e-1", &Said { day: Some("2026-11-04".parse().unwrap()), title: "Appointment".into(), ..Said::default() }).unwrap();
    let read = ties::ties_of(&door, &client.id).unwrap().items;
    assert_eq!((read[0].words(), read[0].title.as_str(), read[0].day.map(|d| d.to_string())), ("Facial, Marie Exemple", "Appointment", Some("2026-11-04".into())));
    let kept = |door: &Memory| {
        let p = door.paths().into_iter().find(|p| p.contains("/ties/")).unwrap();
        let t = door.read_text(&p).unwrap().unwrap().0;
        assert!(t.contains("future = \"kept\"") && t.contains("[later]") && t.contains("Facial, Marie Exemple"), "{t}");
    };
    kept(&door);
    // An event absent on this device: the index lists the tie from its day and title, and nothing is written.
    let before: Vec<_> = door.paths().iter().map(|p| (p.clone(), door.read(p).unwrap())).collect();
    let clients = record::list(&door).unwrap().items;
    let index = ties::Index::build(&door, &clients, &Sources::default());
    let seen = index.clients_of("sioul:event/e-1");
    assert_eq!(seen, vec![(client.id.clone(), Some(at.uri()))]);
    assert_eq!(index.of_client(&client.id)[0].day.map(|d| d.to_string()), Some("2026-11-04".into()));
    let after: Vec<_> = door.paths().iter().map(|p| (p.clone(), door.read(p).unwrap())).collect();
    assert_eq!(before, after, "an absent event rewrites nothing");
    // A row removed, then Same as…: the tie moves with every key it holds.
    file::remove_row(&door, &client.id, &kind, &row.id).unwrap();
    kept(&door);
    let other = record::make(&door, "", &[], Billing::default()).unwrap();
    let joined = super::keep::same_as(&door, &other.id, &client.id).unwrap();
    kept(&door);
    assert_eq!(ties::ties_of(&door, &joined.id).unwrap().items.len(), 1);
}

/// The kinds' ids in their order, and their places.
fn places(s: &Settings) -> Vec<(String, u32)> {
    s.kinds().into_iter().map(|(id, k)| (id.clone(), k.place)).collect()
}

fn ids(s: &Settings) -> String {
    places(s).into_iter().map(|(id, _)| id).collect::<Vec<_>>().join(" ")
}

/// A kind and a field moved by one: two places change hands, in one write undone by one Undo that
/// takes back nothing else; places equal or missing are numbered again; the ends stay.
#[test]
fn a_kind_and_a_field_move_by_one() {
    let path = config_file("moves");
    for name in ["A", "B", "C"] {
        template::add_kind(&path, name).unwrap();
    }
    let s = settings(&path);
    assert_eq!(ids(&s), "a b c");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!((template::move_kind(&path, "a", true).unwrap(), template::move_kind(&path, "c", false).unwrap()), (None, None));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "at its end: nothing written");
    assert!(template::move_kind(&path, "gone", true).is_err());

    let done = template::move_kind(&path, "c", true).unwrap().unwrap();
    let now = settings(&path);
    assert_eq!(places(&now), [("a".into(), 1), ("c".into(), 2), ("b".into(), 3)]);
    assert!(now.kinds_version > s.kinds_version);
    // A field added to one of them meanwhile outlives the Undo.
    template::add_field(&path, "b", "What", "line").unwrap();
    let back = template::undo(&path, &done).unwrap();
    let undone = settings(&path);
    assert_eq!((ids(&undone), undone.kind["b"].field.len()), ("a b c".into(), 1));
    template::undo(&path, &back).unwrap();
    assert_eq!(ids(&settings(&path)), "a c b", "and back again");

    // Equal places, and none at all: numbered again, no two equal.
    let write = |places: [&str; 4]| {
        let kinds: String = ["a", "b", "c", "d"].iter().zip(places).map(|(id, place)| format!("[clients.kind.{id}]\nname = \"{id}\"\n{place}\n")).collect();
        std::fs::write(&path, format!("# Mine.\n{kinds}")).unwrap();
    };
    for start in [["place = 2"; 4], [""; 4], ["", "place = 1", "place = 1", "place = 7"], ["place = 3", "place = 3", "place = 5", "place = 9"]] {
        write(start);
        let before = std::fs::read_to_string(&path).unwrap();
        let done = template::move_kind(&path, "c", true).unwrap().unwrap();
        assert_eq!(places(&settings(&path)), [("a".into(), 1), ("c".into(), 2), ("b".into(), 3), ("d".into(), 4)], "{start:?}");
        assert!(std::fs::read_to_string(&path).unwrap().contains("# Mine."), "its comments kept");
        template::undo(&path, &done).unwrap();
        let (was, is): (Settings, Settings) = (Settings::of(&toml::from_str::<toml::Value>(&before).unwrap()["clients"]), settings(&path));
        assert_eq!(is.kind, was.kind, "{start:?}: as it was");
    }

    // A field among its kind's own, one removed among them as the window lists it.
    std::fs::write(&path, "").unwrap();
    template::add_kind(&path, "Visit").unwrap();
    for name in ["One", "Two", "Three"] {
        template::add_field(&path, "visit", name, "line").unwrap();
    }
    template::remove_field(&path, "visit", "two").unwrap();
    let order = |path: &std::path::Path| settings(path).kind["visit"].fields().into_iter().map(|(id, _)| id.clone()).collect::<Vec<_>>().join(" ");
    template::move_field(&path, "visit", "three", true).unwrap().unwrap();
    assert_eq!(order(&path), "one three two");
    let done = template::move_field(&path, "visit", "three", true).unwrap().unwrap();
    assert_eq!(order(&path), "three one two");
    template::undo(&path, &done).unwrap();
    assert_eq!((order(&path).as_str(), template::move_field(&path, "visit", "two", false).unwrap()), ("one three two", None));
}

/// Two devices each move a kind before they exchange, each place travelling on its own: neither
/// loses a kind, both show one order, and the next move leaves no two places equal.
#[test]
fn two_moves_on_two_devices_leave_one_order() {
    let base = config_file("moves-base");
    for name in ["A", "B", "C", "D"] {
        template::add_kind(&base, name).unwrap();
    }
    let text = std::fs::read_to_string(&base).unwrap();
    let was = places(&settings(&base));
    // The moves of two devices, then each place as the one that changed it says, the second where both did.
    let both = |first: (&str, bool), second: (&str, bool)| {
        let on = |name: &str, (kind, up): (&str, bool)| {
            let path = config_file(name);
            std::fs::write(&path, &text).unwrap();
            template::move_kind(&path, kind, up).unwrap();
            settings(&path)
        };
        let (a, b) = (on("moves-a", first), on("moves-b", second));
        let mut met = a.clone();
        for (id, place) in &was {
            if b.kind[id].place != *place {
                met.kind.get_mut(id).unwrap().place = b.kind[id].place;
            }
        }
        met
    };
    assert_eq!(ids(&both(("b", true), ("d", true))), "b a d c", "two moves apart: both kept");
    assert_eq!(ids(&both(("b", true), ("b", true))), "b a c d", "the same move twice is one");
    let met = both(("b", true), ("b", false));
    assert_eq!(places(&met), [("a".into(), 2), ("c".into(), 2), ("b".into(), 3), ("d".into(), 4)], "each kind is there, two places equal");
    let path = config_file("moves-met");
    let kinds: String = met.kind.iter().map(|(id, k)| format!("[clients.kind.{id}]\nname = \"{id}\"\nplace = {}\n", k.place)).collect();
    std::fs::write(&path, kinds).unwrap();
    template::move_kind(&path, "d", true).unwrap().unwrap();
    assert_eq!(places(&settings(&path)), [("a".into(), 1), ("c".into(), 2), ("d".into(), 3), ("b".into(), 4)]);
}

/// The default among the kinds appointments make changes hands in one write, and its Undo gives it back.
#[test]
fn the_default_kind_changes_hands_whole() {
    let path = config_file("default");
    for name in ["A", "B"] {
        let id = template::add_kind(&path, name).unwrap().id;
        template::set_kind(&path, &id, &template::KindChange { appointments: Some(true), ..Default::default() }).unwrap();
    }
    let default = || {
        let s = settings(&path);
        let marked: Vec<String> = s.kind.iter().filter(|(_, k)| k.default).map(|(id, _)| id.clone()).collect();
        (marked.join(" "), super::view::session_kind(&s).map(|(id, _)| id.clone()).unwrap_or_default())
    };
    assert_eq!(default(), (String::new(), "a".into()), "none chosen: the first");
    let to = |id: &str| template::set_kind(&path, id, &template::KindChange { default: Some(true), ..Default::default() }).unwrap();
    to("a");
    let version = settings(&path).kinds_version;
    let done = to("b");
    assert_eq!((default(), settings(&path).kinds_version), (("b".into(), "b".into()), version + 1));
    template::undo(&path, &done).unwrap();
    assert_eq!(default(), ("a".into(), "a".into()), "its Undo gives it back to the one that had it");
}

/// The default mark given by another device to a third kind before an Undo: that choice stands, one
/// kind alone has it.
#[test]
fn an_undo_gives_the_default_mark_back_only_while_nobody_else_has_it() {
    for (had, made, third) in [("a", "b", "c"), ("b", "a", "c"), ("c", "b", "a")] {
        let path = config_file(&format!("default-undo-{had}"));
        for name in ["A", "B", "C"] {
            template::add_kind(&path, name).unwrap();
        }
        let to = |id: &str, on: bool| template::set_kind(&path, id, &template::KindChange { default: Some(on), ..Default::default() }).unwrap();
        let marked = || settings(&path).kind.into_iter().filter(|(_, k)| k.default).map(|(id, _)| id).collect::<Vec<_>>();
        to(had, true);
        let done = to(made, true);
        // What an exchange brings: the mark on the third, beside the one made here.
        let text = std::fs::read_to_string(&path).unwrap();
        let head = format!("[clients.kind.{third}]\n");
        assert!(text.contains(&head), "{text}");
        std::fs::write(&path, text.replace(&head, &format!("{head}default = true\n"))).unwrap();
        template::undo(&path, &done).unwrap();
        assert_eq!(marked(), [third]);
    }
}

/// A number and an amount made words read the same on the page, in the search and in an export:
/// with the unit, the euros. What is typed there since has none.
#[test]
fn a_figure_made_words_reads_alike_everywhere() {
    let path = config_file("figure-words");
    template::add_kind(&path, "Visit").unwrap();
    for (name, kind) in [("Time", "number"), ("Price", "amount"), ("Note", "line")] {
        template::add_field(&path, "visit", name, kind).unwrap();
    }
    template::set_field(&path, "visit", "time", &template::FieldChange { unit: Some("min".into()), ..Default::default() }).unwrap();
    let door = Memory::new();
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
    let row = file::add_row(&door, &client.id, "visit", "2026-11-03", fields(&[("time", 45.0.into()), ("price", "65.00".into())]), &settings(&path)).unwrap();
    template::retype_field(&path, "visit", "time", "line").unwrap();
    let price = template::retype_field(&path, "visit", "price", "text").unwrap();
    let now = settings(&path);
    let value = |row: &file::Row, field: &str| row.value(now.kind.get("visit"), field);
    assert_eq!((value(&row, "time"), value(&row, "price")), (Value::Line("45 min".into()), Value::Text("65.00 €".into())));
    // Another field saved: the same still.
    let save = |field: &str, text: &str| file::change_row(&door, &client.id, "visit", &row.id, &RowChange { fields: vec![(field.into(), Some(text.into()))], ..Default::default() }, &now).unwrap();
    assert_eq!(value(&save("note", "Hedge"), "price"), Value::Text("65.00 €".into()));
    let clients = record::list(&door).unwrap().items;
    for words in ["45 min", "65.00 €"] {
        assert_eq!(super::search::search(&door, &clients, &[], &now, &str::to_string, words).unwrap().items.len(), 1, "{words}");
    }
    let out = super::keep::export(&door, &client.id, &now, &crate::clients::Clients::default(), &[], &|id| id.to_string()).unwrap();
    let rows: serde_json::Value = serde_json::from_slice(&out.files.last().unwrap().1).unwrap();
    assert_eq!(rows["rows"][0]["fields"], serde_json::json!({ "Time": "45 min", "Price": "65.00 €", "Note": "Hedge" }));
    assert_eq!(value(&save("price", "12.50"), "price"), Value::Text("12.50".into()), "typed as words since");
    template::undo(&path, &price).unwrap();
    assert_eq!((settings(&path).kind["visit"].field["price"].unit.as_str(), row.value(settings(&path).kind.get("visit"), "price")), ("", Value::Amount(crate::money::Money(6500))));
}

/// An Undo puts back what its change wrote and nothing else: what another device brought to the same
/// folder or kind since stays, and what it changed there is not taken back.
#[test]
fn an_undo_puts_back_only_what_it_changed() {
    let path = config_file("undo-keys");
    let text = "# Mine.\n[clients.folder.consents]\nname = \"Consents\"\nplace = 1\n[clients.kind.visit]\nname = \"Visit\"\nplace = 1\n[clients.kind.visit.field.time]\nname = \"Time\" # How long.\ntype = \"number\"\nunit = \"min\"\nplace = 1\n[clients.kind.visit.field.skin]\nname = \"Skin\"\ntype = \"choice\"\nplace = 2\n[clients.kind.visit.field.skin.choice.dry]\nname = \"Dry\"\n";
    let field = |f: &template::FieldChange| template::set_field(&path, "visit", "time", f).unwrap();
    let kind = |k: &template::KindChange| template::set_kind(&path, "visit", k).unwrap();
    type Change<'a> = Box<dyn Fn() -> template::Evolved + 'a>;
    let changes: Vec<(&str, Change)> = vec![
        ("unit", Box::new(|| field(&template::FieldChange { unit: Some("h".into()), ..Default::default() }))),
        ("shown", Box::new(|| field(&template::FieldChange { shown: Some(true), ..Default::default() }))),
        ("field health", Box::new(|| field(&template::FieldChange { health: Some(true), ..Default::default() }))),
        ("type", Box::new(|| template::retype_field(&path, "visit", "time", "line").unwrap())),
        ("field name", Box::new(|| template::rename_field(&path, "visit", "time", "Hours").unwrap())),
        ("field removed", Box::new(|| template::remove_field(&path, "visit", "time").unwrap())),
        ("field added", Box::new(|| template::add_field(&path, "visit", "More", "line").unwrap())),
        ("choice name", Box::new(|| template::rename_choice(&path, "visit", "skin", "dry", "Very dry").unwrap())),
        ("choice removed", Box::new(|| template::archive_choice(&path, "visit", "skin", "dry").unwrap())),
        ("choice added", Box::new(|| template::add_choice(&path, "visit", "skin", "Calm").unwrap())),
        ("kind name", Box::new(|| template::rename_kind(&path, "visit", "Call").unwrap())),
        ("kind removed", Box::new(|| template::archive_kind(&path, "visit").unwrap())),
        ("kind settings", Box::new(|| kind(&template::KindChange { health: Some(true), appointments: Some(true), line: Some("{time}".into()), ..Default::default() }))),
        ("folder name", Box::new(|| template::rename_folder(&path, "consents", "Signed").unwrap())),
        ("folder removed", Box::new(|| template::remove_folder(&path, "consents").unwrap())),
        ("folder health", Box::new(|| template::mark_folder(&path, "consents", true).unwrap())),
    ];
    for (name, change) in &changes {
        std::fs::write(&path, text).unwrap();
        let was = settings(&path);
        let done = change();
        assert_ne!((&settings(&path).kind, &settings(&path).folder), (&was.kind, &was.folder), "{name}");
        // What an exchange brings meanwhile: a field, a choice, another name for a field, another place.
        let brought = std::fs::read_to_string(&path).unwrap() + "[clients.kind.visit.field.allergies]\nname = \"Allergies\"\n[clients.kind.visit.field.skin.choice.oily]\nname = \"Oily\"\n";
        std::fs::write(&path, brought.replace("name = \"Skin\"", "name = \"Skin today\"").replace("name = \"Consents\"\nplace = 1", "name = \"Consents\"\nplace = 4")).unwrap();
        let mut expected = was.clone();
        let fields = &mut expected.kind.get_mut("visit").unwrap().field;
        fields.insert("allergies".into(), template::FieldDef { name: "Allergies".into(), ..Default::default() });
        let skin = fields.get_mut("skin").unwrap();
        skin.name = "Skin today".into();
        skin.choice.insert("oily".into(), template::ChoiceDef { name: "Oily".into(), ..Default::default() });
        if *name != "folder name" {
            expected.folder.get_mut("consents").unwrap().place = 4;
        }
        let redo = template::undo(&path, &done).unwrap();
        let now = settings(&path);
        assert_eq!((&now.kind, &now.folder), (&expected.kind, &expected.folder), "{name}");
        assert!(std::fs::read_to_string(&path).unwrap().contains("# Mine."));
        // And back again.
        template::undo(&path, &redo).unwrap();
        assert_ne!((&settings(&path).kind, &settings(&path).folder), (&expected.kind, &expected.folder), "{name}");
    }
    // What the change left was itself changed since: it stays, said so, nothing written.
    std::fs::write(&path, text).unwrap();
    let done = field(&template::FieldChange { unit: Some("h".into()), ..Default::default() });
    let added = template::add_kind(&path, "Call").unwrap();
    field(&template::FieldChange { unit: Some("s".into()), ..Default::default() });
    template::add_field(&path, "call", "What", "line").unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    for done in [&done, &added] {
        assert_eq!(template::undo(&path, done), Err(template::CHANGED_SINCE.to_string()));
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    // Two changed, one of them since: the other goes back.
    std::fs::write(&path, text).unwrap();
    let done = field(&template::FieldChange { unit: Some("h".into()), shown: Some(true), ..Default::default() });
    field(&template::FieldChange { unit: Some("s".into()), ..Default::default() });
    template::undo(&path, &done).unwrap();
    let time = settings(&path).kind["visit"].field["time"].clone();
    assert_eq!((time.unit.as_str(), time.shown), ("s", false));
}

/// Folders, kinds, fields and choices written inline by hand are changed as the others, lose nothing
/// by it, and no Undo takes out what it did not add.
#[test]
fn parts_written_inline_change_like_the_others() {
    let path = config_file("inline");
    let inside = "[clients.kind.visit]\nname = \"Visit\"\n[clients.kind.visit.field]\nwhat = { name = \"What\", place = 1 } # Mine.\nskin = { name = \"Skin\", type = \"choice\", place = 2, choice = { dry = { name = \"Dry\", place = 1 } } }\n";
    let whole = "[clients]\nfolder = { consents = { name = \"Consents\", place = 1 } }\nkind = { visit = { name = \"Visit\", place = 1, field = { what = { name = \"What\", place = 1 }, skin = { name = \"Skin\", type = \"choice\", place = 2, choice = { dry = { name = \"Dry\", place = 1 } } } } } }\n";
    let top = "clients = { kind = { visit = { name = \"Visit\", field = { what = { name = \"What\", place = 1 }, skin = { name = \"Skin\", type = \"choice\", place = 2, choice = { dry = { name = \"Dry\", place = 1 } } } } } } }\n";
    for text in [inside, whole, top] {
        std::fs::write(&path, text).unwrap();
        let was = settings(&path);
        assert_eq!(was.kind["visit"].field["skin"].choice.len(), 1);
        let order = || settings(&path).kind["visit"].fields().into_iter().map(|(id, _)| id.clone()).collect::<Vec<_>>().join(" ");
        let moved = template::move_field(&path, "visit", "skin", true).unwrap().expect("moved");
        assert_eq!(order(), "skin what");
        template::undo(&path, &moved).unwrap();
        assert_eq!(settings(&path).kind, was.kind, "{text}");
        let done = [
            template::add_field(&path, "visit", "Time", "number").unwrap(),
            template::set_field(&path, "visit", "what", &template::FieldChange { shown: Some(true), ..Default::default() }).unwrap(),
            template::add_choice(&path, "visit", "skin", "Calm").unwrap(),
            template::add_kind(&path, "Call").unwrap(),
            template::move_kind(&path, "call", true).unwrap().expect("moved"),
            template::add_folder(&path, "Signed", "").unwrap(),
        ];
        let now = settings(&path);
        let visit = &now.kind["visit"];
        assert_eq!((now.kind.len(), visit.field.len(), visit.field["what"].shown, visit.field["skin"].choice.len(), now.folder.len()), (2, 3, true, 2, was.folder.len() + 1), "{text}");
        for one in done.iter().rev() {
            template::undo(&path, one).unwrap();
        }
        assert_eq!((settings(&path).kind, settings(&path).folder), (was.kind, was.folder), "{text}");
        // A start by trade beside them.
        template::start_from(&path, "beauty", "en").unwrap();
        assert!(settings(&path).kind.contains_key("treatment") && settings(&path).kind["visit"].field.len() == 2);
    }
    // What is there and is no table is not written over.
    let odd = "[clients.kind.visit]\nname = \"Visit\"\nfield = \"see my notebook\"\n";
    std::fs::write(&path, odd).unwrap();
    assert!(template::add_field(&path, "visit", "Time", "number").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), odd);
}

/// A change of type that would make what is written say something else is refused, nothing written;
/// an amount made a number keeps its euros.
#[test]
fn a_type_that_would_change_what_is_written_is_refused() {
    let path = config_file("retype");
    template::add_kind(&path, "Visit").unwrap();
    for (name, kind) in [("Skin", "choice"), ("Said", "text"), ("Time", "duration"), ("Dose", "number"), ("Price", "amount")] {
        template::add_field(&path, "visit", name, kind).unwrap();
    }
    template::set_field(&path, "visit", "dose", &template::FieldChange { unit: Some("µg".into()), ..Default::default() }).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    for (field, to) in [("skin", "line"), ("skin", "number"), ("said", "line"), ("said", "choice"), ("time", "amount"), ("time", "number"), ("dose", "amount"), ("dose", "duration"), ("price", "yes-no")] {
        let why = template::retype_field(&path, "visit", field, to).unwrap_err();
        assert!(why.contains("Add a new field instead"), "{field} to {to}: {why}");
    }
    assert!(template::retype_field(&path, "visit", "gone", "line").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "nothing written");
    template::retype_field(&path, "visit", "skin", "choices").unwrap();
    let done = template::retype_field(&path, "visit", "price", "number").unwrap();
    let field = |id: &str| settings(&path).kind["visit"].field[id].clone();
    assert_eq!((field("skin").kind, field("price").unit.as_str()), (template::FieldType::Choices, "€"));
    template::undo(&path, &done).unwrap();
    assert_eq!((field("price").kind, field("price").unit.as_str(), field("price").retyped), (template::FieldType::Amount, "", 0));
}

/// A field shown in a record's line or not: its mark, and the kind's own words for a line where it has some.
#[test]
fn a_field_is_shown_or_not_in_the_line() {
    let path = config_file("shown");
    let (_, written) = template::start_from(&path, "beauty", "en").unwrap();
    assert!(written.contains(&"kind.treatment".to_string()));
    let kind = || settings(&path).kind["treatment"].clone();
    let show = |field: &str, on: bool| template::set_field(&path, "treatment", field, &template::FieldChange { shown: Some(on), ..Default::default() }).unwrap();
    let shows = || kind().fields().into_iter().filter(|(id, _)| kind().shows(id)).map(|(id, _)| id.clone()).collect::<Vec<_>>().join(" ");
    assert_eq!(shows(), "services price");
    show("skin", true);
    assert_eq!((kind().line.as_str(), shows().as_str()), ("{services} · {price} · {skin}", "services skin price"));
    show("skin", true);
    assert_eq!(kind().line, "{services} · {price} · {skin}", "named once");
    let done = show("services", false);
    assert_eq!((kind().line.as_str(), kind().field["services"].shown), ("{price} · {skin}", false));
    template::undo(&path, &done).unwrap();
    assert_eq!(shows(), "services skin price");
    for field in ["services", "price", "skin"] {
        show(field, false);
    }
    assert_eq!((kind().line.as_str(), shows().as_str()), ("", ""), "none left: no words either");
    // Words of one's own around a field go with it; words that name removed fields alone give way.
    template::set_kind(&path, "treatment", &template::KindChange { line: Some("Done: {services} · {price} / {skin}".into()), ..Default::default() }).unwrap();
    show("services", false);
    assert_eq!(kind().line, "{price} / {skin}");
    template::remove_field(&path, "treatment", "price").unwrap();
    template::remove_field(&path, "treatment", "skin").unwrap();
    show("products", true);
    assert_eq!((kind().line.as_str(), shows().as_str()), ("", "products"));
}

/// An attachment added taken out by its Undo: whole, its bytes and its text
/// with it, while it is as the adding left it; one moved since stays. An
/// agent's Undo names it by its path in the store and takes the same way.
#[test]
fn an_attachment_added_is_taken_out_by_its_undo() {
    let door = Memory::new();
    let s = Settings::default();
    let client = record::make(&door, "", &[], Billing::default()).unwrap();
    let said = |id: &str| file::part_text(&door, &file::attachment_paths(&client.id, id).1).unwrap().unwrap();
    let add = |name: &str| file::attach(&door, &client.id, name, "", "", "application/pdf", b"%PDF", &s).unwrap().id;
    let (one, two, three) = (add("one.pdf"), add("two.pdf"), add("three.pdf"));
    file::set_pdf_text(&door, &client.id, &one, "words").unwrap();
    assert!(file::unattach(&door, &client.id, &one, &said(&one)).unwrap());
    assert!(door.paths().iter().all(|p| !p.contains(&one)), "nothing of it stays: {:?}", door.paths());
    let left = said(&two);
    file::move_attachment(&door, &client.id, &two, "consents", &s).unwrap();
    assert!(!file::unattach(&door, &client.id, &two, &left).unwrap(), "moved since: it stays");
    assert_eq!(file::attachment_bytes(&door, &client.id, &two).unwrap(), b"%PDF");
    assert!(file::attachment_there(&door, &client.id, &two).unwrap());
    assert!(!file::attachment_there(&door, &client.id, &one).unwrap(), "taken out: not « changed since »");
    assert!(!file::attachment_there(&door, "c-0", &two).unwrap(), "its client erased");

    let path = record::undo_attachment_path(&client.id, &three);
    let named = record::undone_record(&path).expect("an Undo's path names an attachment");
    assert_eq!(crate::changes::kinds_of_file(&path, None, None), [crate::changes::Kind::Clients]);
    for other in ["sioul-store:data/clients/../files/x.meta.toml", "sioul-store:data/clients/c-1/files/x", "sioul-store:data/clients/c-1/notes/x.md", "data/clients/c-1/files/x.meta.toml"] {
        assert_eq!(record::undone_record(std::path::Path::new(other)), None, "{other}");
    }
    let left = said(&three);
    assert!(record::put_back(&door, &named, None, Some("other")).is_ok_and(|done| !done), "changed since: it stays");
    assert!(record::put_back(&door, &named, None, Some(&left)).unwrap());
    assert!(door.paths().iter().all(|p| !p.contains(&three)));
}

/// A folder, a kind and a field marked: `consents` with `signed` in it, `care`, the kind `visit`
/// with its field `skin`; each mark on its own.
fn marked(what: &str) -> Settings {
    let health = |name: &str| if what == name { "health = true\n" } else { "" };
    let text = format!(
        "folders_version = 1\nkinds_version = 1\n[folder.consents]\nname = \"Consents\"\n{}[folder.signed]\nname = \"Signed\"\nparent = \"consents\"\n[kind.visit]\nname = \"Visit\"\n{}[kind.visit.field.skin]\nname = \"Skin\"\ntype = \"line\"\n{}[kind.visit.field.what]\nname = \"What\"\ntype = \"line\"\n",
        health("folder"),
        health("kind"),
        health("field"),
    );
    Settings::of(&toml::from_str(&text).unwrap())
}

/// A health mark taken off a note, a record or an attachment goes over the version read: one
/// changed since is refused, the mark and the change both as they were. Set on, it goes over
/// whatever is there. Either way, the client's file holds health, or no longer, at once.
#[test]
fn a_health_mark_goes_over_what_was_read_and_counts_at_once() {
    use super::address::Address;
    let door = Memory::new();
    let s = marked("");
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
    let note = file::write_note(&door, &client, &file::Note { text: "Calm.\n".into(), ..Default::default() }, &s).unwrap();
    let row = file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("what", "Hedge".into())]), &s).unwrap();
    let pdf = file::attach(&door, &client, "Plan.pdf", "", "", "application/pdf", b"%PDF", &s).unwrap();
    let read = |what: &Address| match what {
        Address::Note { note, .. } => file::note(&door, &client, note).unwrap().map(|n| (n.health, n.generation)).unwrap(),
        Address::Row { row, .. } => file::row(&door, &client, "visit", row).unwrap().map(|r| (r.health, r.generation)).unwrap(),
        _ => file::attachments(&door, &client).unwrap().items.first().map(|a| (a.health, a.generation)).unwrap(),
    };
    let change = |what: &Address| match what {
        Address::Note { .. } => file::write_note(&door, &client, &file::Note { text: "Changed.\n".into(), generation: 0, ..file::note(&door, &client, &note.id).unwrap().unwrap() }, &s).map(|_| ()),
        Address::Row { .. } => file::change_row(&door, &client, "visit", &row.id, &RowChange { fields: vec![("what".into(), Some("Path".into()))], ..Default::default() }, &s).map(|_| ()),
        _ => file::change_attachment(&door, &client, &pdf.id, &|a| a.name = "Plan 2.pdf".into()).map(|_| ()),
    };
    for what in [Address::Note { client: client.clone(), note: note.id.clone() }, Address::Row { client: client.clone(), kind: "visit".into(), row: row.id.clone() }, Address::File { client: client.clone(), file: pdf.id.clone() }] {
        assert!(!file::holds_health(&door, &client, &s).unwrap());
        let (_, before) = read(&what);
        change(&what).unwrap();
        let (health, now) = read(&what);
        assert!(!health && now != before);
        file::set_health(&door, &what, true, before, &s).unwrap();
        assert!(read(&what).0 && file::holds_health(&door, &client, &s).unwrap(), "{what:?}");
        assert_eq!(file::set_health(&door, &what, false, now, &s), Err(super::Error::Changed), "taken off over the marked one alone");
        file::set_health(&door, &what, false, read(&what).1, &s).unwrap();
        assert!(!read(&what).0);
    }
    assert_eq!(file::note(&door, &client, &note.id).unwrap().unwrap().text, "Changed.\n");
    // A new record marked as it is made, in one write.
    let new = file::add_row_marked(&door, &client, "visit", "2026-11-04", fields(&[("what", "Gate".into())]), true, &s).unwrap();
    assert!(new.health && file::row(&door, &client, "visit", &new.id).unwrap().unwrap().health && !s.kind["visit"].health);
}

/// What a folder, a kind or a field marked makes health: what is in it, or in a folder in it,
/// every record of the kind, a record where the field holds something; a client's own folder as
/// the template's; nothing else, and no longer once the mark is off.
#[test]
fn a_mark_of_the_template_reaches_what_uses_it() {
    let door = Memory::new();
    let plain = marked("");
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
    let holds = |s: &Settings| file::holds_health(&door, &client, s).unwrap();
    let row = file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("what", "Hedge".into())]), &plain).unwrap();
    let note = file::write_note(&door, &client, &file::Note { text: "x".into(), ..Default::default() }, &plain).unwrap();
    assert_eq!(["folder", "kind", "field"].map(|what| holds(&marked(what))), [false, true, false], "a record of the kind alone");
    file::change_row(&door, &client, "visit", &row.id, &RowChange { fields: vec![("skin".into(), Some("Dry".into()))], ..Default::default() }, &plain).unwrap();
    assert!(holds(&marked("field")) && !holds(&plain));
    file::change_row(&door, &client, "visit", &row.id, &RowChange { fields: vec![("skin".into(), None)], ..Default::default() }, &plain).unwrap();
    assert!(!holds(&marked("field")), "emptied");
    for folder in ["consents", "signed"] {
        let now = file::note(&door, &client, &note.id).unwrap().unwrap();
        file::write_note(&door, &client, &file::Note { folder: folder.into(), ..now }, &plain).unwrap();
        assert!(holds(&marked("folder")) && !holds(&plain), "{folder}");
    }
    file::remove_note(&door, &client, &note.id).unwrap();
    let pdf = file::attach(&door, &client, "Plan.pdf", "signed", "", "application/pdf", b"%PDF", &marked("folder")).unwrap();
    assert!(!pdf.health && holds(&marked("folder")) && !holds(&plain), "one attached in a folder of a marked one: by it alone");
    // A folder of this client's alone.
    let other = record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap().id;
    file::write_note(&door, &other, &file::Note { folder: "x-rays".into(), text: "x".into(), ..Default::default() }, &plain).unwrap();
    let own = |health: bool| record::change(&door, &other, &record::Change { own_folders: vec![("x-rays".into(), Some(template::FolderDef { name: "X-rays".into(), health, ..Default::default() }))], ..Default::default() }).unwrap();
    own(false);
    assert!(!file::holds_health(&door, &other, &plain).unwrap());
    own(true);
    assert!(file::holds_health(&door, &other, &plain).unwrap());
}

/// What is made while its kind, a field it fills or its folder is marked takes no mark of its own:
/// once that mark is off, the new ones and the older ones are alike, none of them health.
#[test]
fn a_mark_of_the_template_is_written_on_nothing() {
    for what in ["kind", "field", "folder"] {
        let door = Memory::new();
        let (on, off) = (marked(what), marked(""));
        let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
        let add = |s: &Settings| file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("skin", "Dry".into())]), s).unwrap();
        let attach = |s: &Settings| file::attach(&door, &client, "Plan.pdf", "consents", "", "application/pdf", b"%PDF", s).unwrap();
        assert!(!add(&off).health && !attach(&off).health);
        assert!(!add(&on).health && !attach(&on).health, "{what}");
        assert!(file::holds_health(&door, &client, &on).unwrap(), "{what}");
        assert!(!file::holds_health(&door, &client, &off).unwrap(), "{what}: unmarked, none is");
        // The person's own tick is theirs.
        assert!(file::add_row_marked(&door, &client, "visit", "2026-11-04", fields(&[("skin", "Dry".into())]), true, &on).unwrap().health);
        assert!(file::holds_health(&door, &client, &off).unwrap(), "{what}");
    }
}

/// A note and an attachment put in a folder before it was marked, then filed in one that is not:
/// each takes the mark with it, one alone or all that the folder holds. From a marked folder to
/// one in it, they need none of their own.
#[test]
fn what_leaves_a_marked_folder_stays_health() {
    let door = Memory::new();
    let (on, off) = (marked("folder"), marked(""));
    for whole in [false, true] {
        let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
        let note = file::write_note(&door, &client, &file::Note { folder: "consents".into(), text: "x".into(), ..Default::default() }, &off).unwrap().id;
        let pdf = file::attach(&door, &client, "Plan.pdf", "consents", "", "application/pdf", b"%PDF", &off).unwrap().id;
        let own = || (file::note(&door, &client, &note).unwrap().unwrap().health, file::attachments(&door, &client).unwrap().items[0].health);
        let go = |from: &str, to: &str| {
            if whole {
                assert_eq!(emptied(&door, &client, from, to, &on), 2);
            } else {
                file::move_attachment(&door, &client, &pdf, to, &on).unwrap();
            }
        };
        assert!(!file::move_keeps_health(&door, &client, "consents", "signed", &on).unwrap() && file::move_keeps_health(&door, &client, "consents", "", &on).unwrap());
        go("consents", "signed");
        assert_eq!(own(), (false, false), "still health by its folder");
        go("signed", "");
        assert_eq!(own(), (whole, true));
        assert!(file::holds_health(&door, &client, &off).unwrap());
    }
}

/// A note and an attachment moved out of a folder this device does not know take no mark: its doubt
/// would be one on the devices that know the folder is not marked. Into such a folder, out of a
/// marked one, they take it.
#[test]
fn what_leaves_an_unknown_folder_takes_no_mark() {
    let door = Memory::new();
    let (on, off) = (marked("folder"), marked(""));
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
    let note = file::write_note(&door, &client, &file::Note { folder: "plans".into(), text: "x".into(), ..Default::default() }, &off).unwrap().id;
    let pdf = file::attach(&door, &client, "Plan.pdf", "plans", "", "application/pdf", b"%PDF", &off).unwrap().id;
    let own = || (file::note(&door, &client, &note).unwrap().unwrap().health, file::attachments(&door, &client).unwrap().items[0].health);
    assert!(file::holds_health(&door, &client, &on).unwrap() && !file::move_keeps_health(&door, &client, "plans", "", &on).unwrap());
    assert_eq!(emptied(&door, &client, "plans", "", &on), 2);
    assert_eq!((own(), file::holds_health(&door, &client, &on).unwrap()), ((false, false), false));
    file::move_attachment(&door, &client, &pdf, "consents", &on).unwrap();
    file::move_attachment(&door, &client, &pdf, "plans", &on).unwrap();
    assert_eq!(own(), (false, true));
}

/// A folder added, or brought by a start, whose id a client's file names already while this
/// template has none: what it holds stays health, the folder marked; for an agent, refused.
#[test]
fn a_folder_the_files_already_name_is_marked() {
    let door = Memory::new();
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
    let note = |folder: &str| file::write_note(&door, &client, &file::Note { folder: folder.into(), text: "x".into(), ..Default::default() }, &Settings::default()).unwrap();
    let path = config_file("folder-named");
    template::start_from(&path, "beauty", "en").unwrap();
    let plain = settings(&path).folder.into_iter().find(|(_, f)| !f.health).map(|(id, _)| id).expect("a folder no start marks");
    note(&plain);
    note("letters");
    record::change(&door, &client, &record::Change { own_folders: vec![("x-rays".into(), Some(template::FolderDef { name: "X-rays".into(), parent: "scans".into(), ..Default::default() }))], ..Default::default() }).unwrap();
    note("x-rays");
    let used = file::in_use(&door).unwrap();
    assert_eq!(used.folders, [plain.as_str(), "letters", "scans"].map(str::to_string).into());
    let path = config_file("folder-named-again");
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    for name in ["Letters", "Scans"] {
        assert_eq!(template::add_folder_beside(&path, name, "", &used, template::Named::Refuse), Err(template::FOLDER_NAMED.to_string()));
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), before);
    }
    template::add_folder_beside(&path, "Plans", "", &used, template::Named::Refuse).unwrap();
    template::add_folder_beside(&path, "Letters", "", &used, template::Named::Mark).unwrap();
    let (_, _, said) = template::start_from_beside(&path, "beauty", "en", &used).unwrap();
    let now = settings(&path);
    assert_eq!([now.folder["plans"].health, now.folder["letters"].health, now.folder[&plain].health], [false, true, true]);
    assert_eq!(said, [now.folder[&plain].name.clone()]);
    assert!(file::holds_health(&door, &client, &now).unwrap());
}

/// The same of a kind of record and of a field, added by hand or brought by a start: what the
/// records fill stays health, what was added marked and said; for an agent, refused.
#[test]
fn a_kind_or_a_field_the_records_already_fill_is_marked() {
    let door = Memory::new();
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
    file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("skin", "eczema".into())]), &marked("field")).unwrap();
    let used = file::in_use(&door).unwrap();
    assert_eq!(used.records, [("visit".to_string(), ["skin".to_string()].into())].into());
    let path = config_file("kind-named");
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    let refuse = template::Named::Refuse;
    assert_eq!(template::add_kind_beside(&path, "Visit", &used, refuse), Err(template::KIND_NAMED.to_string()));
    assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), before);
    template::add_kind_beside(&path, "Order", &used, refuse).unwrap();
    template::add_kind_beside(&path, "Visit", &used, template::Named::Mark).unwrap();
    assert!(settings(&path).kind["visit"].health && !settings(&path).kind["order"].health);
    // The kind's mark taken off by the person: the field's doubt is its own.
    template::set_kind(&path, "visit", &template::KindChange { health: Some(false), ..Default::default() }).unwrap();
    assert_eq!(template::add_field_beside(&path, "visit", "Skin", "line", &used, refuse), Err(template::FIELD_NAMED.to_string()));
    template::add_field_beside(&path, "visit", "Time", "number", &used, refuse).unwrap();
    template::add_field_beside(&path, "visit", "Skin", "line", &used, template::Named::Mark).unwrap();
    let now = settings(&path);
    assert!(now.kind["visit"].field["skin"].health && !now.kind["visit"].field["time"].health);
    assert!(file::holds_health(&door, &client, &now).unwrap());
    // A start: its kind, and its field no start marks, each said.
    let path = config_file("kind-named-start");
    template::start_from(&path, "beauty", "en").unwrap();
    let (kind, field) = settings(&path).kind.into_iter().filter(|(_, k)| !k.health).find_map(|(id, k)| Some((id, k.field.into_iter().find(|(_, f)| !f.health)?.0))).expect("a field no start marks");
    let used = template::InUse { records: [(kind.clone(), [field.clone()].into())].into(), ..Default::default() };
    let path = config_file("kind-named-start-again");
    let (_, _, said) = template::start_from_beside(&path, "beauty", "en", &used).unwrap();
    let now = settings(&path).kind[&kind].clone();
    assert!(now.health && now.field[&field].health);
    assert_eq!(said, [now.name.clone(), format!("{} · {}", now.name, now.field[&field].name)]);
}

/// What only another version names, kept beside until the person settles it, is in use as well:
/// the folder, the kind and the field it alone holds are each marked when they are added.
#[test]
fn what_another_version_alone_names_is_in_use() {
    let door = Memory::new();
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
    let s = marked("");
    let copy = |path: &str, from: &str, to: &str| {
        let text = file::part_text(&door, path).unwrap().unwrap();
        assert!(text.contains(from), "{text}");
        let (stem, extension) = path.rsplit_once('.').unwrap();
        door.write_copy(&format!("{stem} (conflict 2026-11-05 16.05).{extension}"), text.replacen(from, to, 1).as_bytes()).unwrap();
    };
    let row = file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("what", "Calm".into())]), &s).unwrap().id;
    copy(&file::row_path(&client, "visit", &row), "what = ", "skin = ");
    let note = file::write_note(&door, &client, &file::Note { folder: "consents".into(), text: "x".into(), ..Default::default() }, &s).unwrap().id;
    copy(&file::note_path(&client, &note), "consents", "letters");
    let pdf = file::attach(&door, &client, "Plan.pdf", "consents", "", "application/pdf", b"%PDF", &s).unwrap().id;
    copy(&file::attachment_paths(&client, &pdf).1, "consents", "plans");
    let used = file::in_use(&door).unwrap();
    assert_eq!(used.folders, ["consents", "letters", "plans"].map(str::to_string).into());
    assert_eq!(used.records["visit"], ["skin", "what"].map(str::to_string).into());
}

/// What this device's template does not have, or does not read, cannot be told free of a mark: the
/// folder of a note or an attachment, the one it is in, a record's kind, a field it fills. In the
/// other version of each too. A folder of the client's own is known.
#[test]
fn what_the_template_cannot_tell_counts_as_health() {
    let plain = marked("");
    let without = |change: &dyn Fn(&mut Settings)| {
        let mut s = plain.clone();
        change(&mut s);
        s
    };
    let unread = |from: &str, to: &str| {
        let text = "folders_version = 1\nkinds_version = 1\n[folder.consents]\nname = \"Consents\"\nplace = 1\n[folder.signed]\nname = \"Signed\"\nparent = \"consents\"\n[kind.visit]\nname = \"Visit\"\nplace = 1 # kind\n[kind.visit.field.skin]\nname = \"Skin\"\ntype = \"line\"\n";
        assert!(text.contains(from));
        Settings::of(&toml::from_str(&text.replacen(from, to, 1)).unwrap())
    };
    let cases: Vec<(&str, &str, Settings)> = vec![
        ("no template", "note", Settings::default()),
        ("no template", "file", Settings::default()),
        ("no template", "row", Settings::default()),
        ("no folder", "note", without(&|s| drop(s.folder.remove("signed")))),
        ("no folder", "file", without(&|s| drop(s.folder.remove("signed")))),
        ("no parent", "note", without(&|s| drop(s.folder.remove("consents")))),
        ("no kind", "row", without(&|s| drop(s.kind.remove("visit")))),
        ("no field", "row", without(&|s| drop(s.kind.get_mut("visit").unwrap().field.remove("skin")))),
        ("a folder that does not read", "note", unread("place = 1", "place = \"x\"")),
        ("a kind that does not read", "row", unread("place = 1 # kind", "place = \"x\"")),
    ];
    for (why, what, s) in &cases {
        let door = Memory::new();
        let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
        let path = match *what {
            "note" => file::note_path(&client, &file::write_note(&door, &client, &file::Note { folder: "signed".into(), text: "x".into(), ..Default::default() }, &plain).unwrap().id),
            "file" => file::attachment_paths(&client, &file::attach(&door, &client, "Plan.pdf", "signed", "", "application/pdf", b"%PDF", &plain).unwrap().id).1,
            _ => file::row_path(&client, "visit", &file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("skin", "Dry".into())]), &plain).unwrap().id),
        };
        assert!(!file::holds_health(&door, &client, &plain).unwrap(), "{what}");
        assert!(file::holds_health(&door, &client, s).unwrap(), "{why}: {what}");
        // The same as the other version of a part that is plain itself.
        let (stem, extension) = path.rsplit_once('.').unwrap();
        let text = file::part_text(&door, &path).unwrap().unwrap();
        door.write_copy(&format!("{stem} (conflict 2026-11-05 16.05).{extension}"), text.as_bytes()).unwrap();
        assert!(!super::copies::hold_health(&door, &client, &plain, &BTreeMap::new()).unwrap(), "{what}");
        assert!(super::copies::hold_health(&door, &client, s, &BTreeMap::new()).unwrap(), "{why}: {what}, its other version");
    }
    // At the file's root, or in a folder of the client's own, nothing is unknown; nor by a version
    // that went back while the template is whole.
    let door = Memory::new();
    let client = record::make(&door, "Robin Exemple", &[], Billing::default()).unwrap().id;
    file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("skin", "Dry".into())]), &Settings { kinds_version: 6, ..plain.clone() }).unwrap();
    assert!(!file::holds_health(&door, &client, &Settings { kinds_version: 5, ..plain.clone() }).unwrap());
    file::remove_row(&door, &client, "visit", &file::rows(&door, &client).unwrap().items[0].id).unwrap();
    record::change(&door, &client, &record::Change { own_folders: vec![("x-rays".into(), Some(template::FolderDef { name: "X-rays".into(), ..Default::default() }))], ..Default::default() }).unwrap();
    for folder in ["", "x-rays"] {
        file::write_note(&door, &client, &file::Note { folder: folder.into(), text: "x".into(), ..Default::default() }, &plain).unwrap();
    }
    assert!(!file::holds_health(&door, &client, &Settings::default()).unwrap());
}

/// A folder renamed here, marked health by another device meanwhile: undoing the name leaves the mark.
#[test]
fn undoing_a_folder_s_name_leaves_its_mark() {
    let path = config_file("undo-mark");
    let id = template::add_folder(&path, "Consents", "").unwrap().id;
    let renamed = template::rename_folder(&path, &id, "Signed").unwrap();
    template::mark_folder(&path, &id, true).unwrap();
    template::undo(&path, &renamed).unwrap();
    let folder = settings(&path).folder[&id].clone();
    assert_eq!((folder.name.as_str(), folder.health), ("Consents", true));
}

/// A folder, a kind or a field marked, or one a start marks: the question of the health
/// profession has its place from then on, also once the mark is off or undone.
#[test]
fn a_mark_of_the_template_gives_the_question_its_place() {
    let asked = |path: &std::path::Path| {
        let config: crate::config::Config = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        crate::settings::for_view("clients", &config, &crate::i18n::Translator::new("en"), &[], None).iter().any(|s| s.key == crate::settings::HEALTH_PROFESSION)
    };
    type Mark = fn(&std::path::Path, bool) -> template::Evolved;
    let marks: [(&str, Mark); 3] = [
        ("folder", |path, on| template::mark_folder(path, "consents", on).unwrap()),
        ("kind", |path, on| template::set_kind(path, "visit", &template::KindChange { health: Some(on), ..Default::default() }).unwrap()),
        ("field", |path, on| template::set_field(path, "visit", "skin", &template::FieldChange { health: Some(on), ..Default::default() }).unwrap()),
    ];
    for (what, mark) in marks {
        let path = config_file(&format!("asks-{what}"));
        template::add_folder(&path, "Consents", "").unwrap();
        template::add_kind(&path, "Visit").unwrap();
        template::add_field(&path, "visit", "Skin", "line").unwrap();
        assert!(!asked(&path), "{what}");
        mark(&path, true);
        assert!(asked(&path), "{what}");
        mark(&path, false);
        assert!(asked(&path), "{what}: unmarked");
        let again = mark(&path, true);
        template::undo(&path, &again).unwrap();
        assert!(asked(&path), "{what}: undone");
    }
    let path = config_file("asks-start");
    template::start_from(&path, "care", "en").unwrap();
    let by_it: Vec<String> = settings(&path).folder.into_iter().filter(|(_, f)| f.health).map(|(id, _)| id).collect();
    assert!(!by_it.is_empty() && asked(&path) && !settings(&path).protect.health_marked, "the start sets nothing of the person's");
    for (id, kind) in settings(&path).kind {
        template::set_kind(&path, &id, &template::KindChange { health: Some(false), ..Default::default() }).unwrap();
        for field in kind.field.keys() {
            template::set_field(&path, &id, field, &template::FieldChange { health: Some(false), ..Default::default() }).unwrap();
        }
    }
    for id in by_it {
        template::mark_folder(&path, &id, false).unwrap();
    }
    assert!(asked(&path), "its marks taken off");
}

/// A note, a record or an attachment marked on one device while another changed it: the two
/// versions stand side by side; while they do the mark counts, and whichever is chosen it stays,
/// until the person takes it off. Each choice is undone to the letter.
#[test]
fn a_mark_made_on_one_of_two_devices_stays() {
    use super::copies::{self, Choice};
    let s = marked("");
    for (copy_marked, choice) in [(true, Choice::Leave), (true, Choice::Use), (false, Choice::Use), (false, Choice::Leave), (false, Choice::Both)] {
        for part in ["note", "row", "file"] {
            if choice == Choice::Both && part != "note" {
                continue;
            }
            let door = Memory::new();
            let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap().id;
            let path = match part {
                "note" => file::note_path(&client, &file::write_note(&door, &client, &file::Note { title: "Visit".into(), text: "Calm.\n".into(), ..Default::default() }, &s).unwrap().id),
                "row" => file::row_path(&client, "visit", &file::add_row(&door, &client, "visit", "2026-11-03", fields(&[("what", "Calm.".into())]), &s).unwrap().id),
                _ => file::attachment_paths(&client, &file::attach(&door, &client, "Calm.", "", "", "application/pdf", b"%PDF", &s).unwrap().id).1,
            };
            let plain = file::part_text(&door, &path).unwrap().unwrap();
            let marked = match part {
                "note" => plain.replace("made:", "health: true\nmade:"),
                "row" => plain.replace("schema =", "health = true\nschema ="),
                _ => plain.replace("health = false", "health = true"),
            };
            assert_ne!(plain, marked);
            let (ours, theirs) = if copy_marked { (plain.replace("Calm.", "Tense."), marked) } else { (marked, plain.replace("Calm.", "Tense.")) };
            door.write(&path, ours.as_bytes(), Expect::Any).unwrap();
            let (stem, extension) = path.rsplit_once('.').unwrap();
            let copy = format!("{stem} (conflict 2026-11-05 16.05).{extension}");
            door.write_copy(&copy, theirs.as_bytes()).unwrap();
            let case = format!("{part} {copy_marked} {choice:?}");
            assert!(file::holds_health(&door, &client, &s).unwrap(), "{case}: while both stand");
            let done = copies::settle(&door, &copy, choice).unwrap();
            assert!(file::holds_health(&door, &client, &s).unwrap(), "{case}");
            if choice == Choice::Both {
                assert!(file::notes(&door, &client).unwrap().items.iter().all(|n| n.health), "{case}");
            } else {
                let now = file::part_text(&door, &path).unwrap().unwrap();
                assert!(now.contains("health") && !now.contains("health = false") && now.contains(if (choice == Choice::Use) == copy_marked { "Calm." } else { "Tense." }), "{case}: {now}");
            }
            assert!(copies::unsettle(&door, &done).unwrap(), "{case}");
            assert_eq!((file::part_text(&door, &path).unwrap().unwrap(), door.read_copy(&copy).unwrap()), (ours, Some(theirs.into_bytes())), "{case}");
        }
    }
}

/// A store that refuses to write what ends with `refused`, the rest as `Memory` does.
struct Full {
    inner: Memory,
    refused: std::sync::Mutex<&'static str>,
}

impl Door for Full {
    fn read(&self, path: &str) -> Result<Option<Opened>, Error> {
        self.inner.read(path)
    }
    fn write(&self, path: &str, bytes: &[u8], expect: Expect) -> Result<u64, Error> {
        let refused = *self.refused.lock().unwrap();
        if !refused.is_empty() && path.ends_with(refused) {
            return Err(Error::Io("no room".into()));
        }
        self.inner.write(path, bytes, expect)
    }
    fn remove(&self, path: &str) -> Result<bool, Error> {
        self.inner.remove(path)
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, Error> {
        self.inner.list(folder)
    }
    fn folders(&self, under: &str) -> Result<Vec<String>, Error> {
        self.inner.folders(under)
    }
    fn purge(&self, path: &str) -> Result<bool, Error> {
        self.inner.purge(path)
    }
    fn purge_under(&self, folder: &str) -> Result<usize, Error> {
        self.inner.purge_under(folder)
    }
}

/// A file that can't be added whole leaves nothing of it: not its bytes alone, not a description
/// said as not added. One from a site says so, and only it.
#[test]
fn a_file_not_added_whole_leaves_nothing() {
    let door = Full { inner: Memory::new(), refused: std::sync::Mutex::new("") };
    let client = record::make(&door, "Marie Exemple", &[], Billing::default()).unwrap();
    let s = Settings { folders_version: 1, ..Default::default() };
    let files = || door.list(&format!("{}/files", record::folder(&client.id))).unwrap();
    for refused in [".meta.toml", "/client.toml"] {
        *door.refused.lock().unwrap() = refused;
        assert!(file::attach(&door, &client.id, "Plan.pdf", "", "", "application/pdf", b"%PDF", &s).is_err(), "{refused}");
        assert_eq!(files(), Vec::<String>::new(), "{refused}");
    }
    *door.refused.lock().unwrap() = "";
    file::attach(&door, &client.id, "Plan.pdf", "", "", "application/pdf", b"%PDF", &s).unwrap();
    file::attach_from_site(&door, &client.id, "Order.pdf", "", "application/pdf", b"%PDF", &s).unwrap();
    let marks: Vec<(String, bool)> = { let mut all: Vec<_> = file::attachments(&door, &client.id).unwrap().items.into_iter().map(|a| (a.name, a.from_site)).collect(); all.sort(); all };
    assert_eq!(marks, [("Order.pdf".to_string(), true), ("Plan.pdf".to_string(), false)]);
}
