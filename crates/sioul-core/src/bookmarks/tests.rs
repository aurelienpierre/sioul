// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The bookmarks' list, folders and export, on the door in memory and on a sealed store.

use super::*;
use crate::clients::door::{Memory, Sealed};

fn exercise(door: &dyn Door) {
    assert_eq!(list(door).unwrap(), Listed::default());
    let web = add(door, New { address: Some("https://list.example/hosts".into()), folder: " Santé / Hébergeurs ".into(), categories: vec!["HDS".into(), "hds".into(), " ".into()], ..New::default() }).unwrap();
    assert!(valid_id(&web.id) && web.uri().starts_with("sioul:bookmark/"));
    assert_eq!((web.title.as_str(), web.folder.as_str(), web.categories.clone()), ("list.example/hosts", "Santé/Hébergeurs", vec!["HDS".to_string()]));
    let pdf = add(door, New { file: Some(("Référentiel v2.pdf".into(), b"%PDF-1.7 bytes".to_vec(), "The text of the norm.".into())), folder: "Santé".into(), ..New::default() }).unwrap();
    assert_eq!(pdf.title, "Référentiel v2.pdf");
    assert_eq!(door.read(&file_path(&pdf.id)).unwrap().unwrap().bytes, b"%PDF-1.7 bytes");
    // Neither or both: refused; an address that is not the web's: refused.
    assert!(add(door, New::default()).is_err());
    assert_eq!(add(door, New { address: Some("file:///etc/passwd".into()), ..New::default() }), Err(Error::Refused("a web address")));
    add_folder(door, "Lectures/Vide").unwrap();
    let listed = list(door).unwrap();
    assert_eq!(listed.bookmarks.len(), 2);
    assert_eq!(listed.folders, ["Lectures", "Lectures/Vide", "Santé", "Santé/Hébergeurs"]);
    // Renamed with what it holds.
    rename_folder(door, "Santé", "Health").unwrap();
    assert_eq!(get(door, &web.id).unwrap().folder, "Health/Hébergeurs");
    assert!(rename_folder(door, "Health", "Health/Inside").is_err(), "into itself");
    let changed = change(door, &web.id, Edit { title: Some("Liste des hébergeurs".into()), note: Some("To read.".into()), ..Edit::default() }).unwrap();
    assert_eq!((changed.title.as_str(), changed.note.as_str()), ("Liste des hébergeurs", "To read."));
    assert_eq!(remove_folder(door, "Health", false), Err(Error::Refused("the folder holds bookmarks")));
    remove(door, &pdf.id).unwrap();
    assert!(door.read(&file_path(&pdf.id)).unwrap().is_none());
    assert_eq!(get(door, &pdf.id), Err(Error::NotFound));
    assert_eq!(remove_folder(door, "Health", true).unwrap(), 1);
    assert!(list(door).unwrap().bookmarks.is_empty());
}

#[test]
fn the_list_on_both_doors() {
    exercise(&Memory::new());
    let (base, store) = crate::clients::door::sealed_store("bookmarks");
    exercise(&Sealed::here_only(store));
    let _ = crate::files::remove_dir_all(base);
}

/// A bookmark's file that does not read is passed over and counted, never the end of the list.
#[test]
fn an_unreadable_entry_is_counted() {
    let door = Memory::new();
    let kept = add(&door, New { address: Some("https://a.example/".into()), ..New::default() }).unwrap();
    door.write("data/bookmarks/marks/aaaaaaaaaaaaaaaa.toml", b"id = [", Expect::Any).unwrap();
    let listed = list(&door).unwrap();
    assert_eq!((listed.bookmarks.len(), listed.unread, listed.bookmarks[0].id.clone()), (1, 1, kept.id));
}

/// The export writes the tree in clear, by the person's names, never over a file.
#[test]
fn the_export_writes_the_tree() {
    let door: std::sync::Arc<dyn Door> = std::sync::Arc::new(Memory::new());
    let a = add(door.as_ref(), New { title: "Liste: hébergeurs".into(), address: Some("https://list.example/hosts".into()), folder: "Santé".into(), ..New::default() }).unwrap();
    add(door.as_ref(), New { title: "Liste: hébergeurs".into(), address: Some("https://list.example/other".into()), folder: "Santé".into(), ..New::default() }).unwrap();
    let mut run = capture::Run::start(door.clone(), &a.id, capture::How::Page, None, "test").unwrap();
    run.page(&mhtml::make("https://list.example/hosts", "<title>L</title><p>Some text of the page.</p>", &[]), "https://list.example/hosts").unwrap();
    let to = std::env::temp_dir().join(format!("sioul-bookmarks-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&to);
    let done = export(door.as_ref(), &to).unwrap();
    assert_eq!(done.bookmarks, 2);
    assert!(to.join("Santé/Liste- hébergeurs/bookmark.toml").exists());
    assert!(to.join("Santé/Liste- hébergeurs (2)/bookmark.toml").exists());
    // Which of the two same titles takes " (2)" follows the list's order: the capture is in one of them.
    let captured: Vec<_> = ["Santé/Liste- hébergeurs", "Santé/Liste- hébergeurs (2)"].iter().flat_map(|f| std::fs::read_dir(to.join(f)).unwrap().filter_map(Result::ok).filter(|e| e.path().is_dir()).collect::<Vec<_>>()).collect();
    assert_eq!(captured.len(), 1);
    assert!(captured[0].path().join("001.md").exists() && captured[0].path().join("001.html.gz").exists());
    let _ = std::fs::remove_dir_all(&to);
}

#[test]
fn ids_name_nothing_else() {
    let id = new_id();
    assert!(valid_id(&id), "{id}");
    assert_eq!(id_of(&format!("sioul:bookmark/{id}")), Some(id.clone()));
    for bad in ["", "../x", "AAAAAAAAAAAAAAAA", "aaaa", "sioul:bookmark/../../x"] {
        assert!(id_of(bad).is_none(), "{bad}");
    }
    assert_eq!(crate::links::kind_of(&uri(&id)), crate::links::Kind::Bookmark);
}

/// A bookmark taken out from its card and put back by « Annuler » (card-unity step 12): every
/// file it had comes back under its id, its file's bytes, its text, a capture's archive and
/// record, as they were; the list holds it again; put back twice, the second is refused; what
/// is kept for the Undo reads back from its JSON whole.
#[test]
fn a_bookmark_taken_out_is_put_back_whole() {
    let memory = Memory::new();
    {
        let door: &dyn Door = &memory;
        let pdf = add(door, New { file: Some(("Lease.pdf".into(), b"%PDF bytes".to_vec(), "The lease.".into())), folder: "Home".into(), note: "Signed".into(), ..New::default() }).unwrap();
        let web = add(door, New { address: Some("https://news.example/a".into()), ..New::default() }).unwrap();
        let capture = format!("{FOLDER}/captures/{}/20261225-1200", web.id);
        door.write_unversioned(&format!("{capture}/001.html.gz"), b"gz bytes", Expect::Absent).unwrap();
        door.write(&format!("{capture}/capture.toml"), b"id = 1", Expect::Any).unwrap();
        let taken = take(door, &web.id).unwrap();
        assert_eq!(get(door, &web.id), Err(Error::NotFound));
        assert!(door.read(&format!("{capture}/001.html.gz")).unwrap().is_none(), "its captures go with it");
        assert_eq!(taken.files.len(), 3, "{:?}", taken.files.iter().map(|f| &f.0).collect::<Vec<_>>());
        assert_eq!(taken.files.last().unwrap().0, mark_path(&web.id), "its own last");
        let kept = Taken::of_json(&taken.to_json()).unwrap();
        assert_eq!(kept, taken);
        put_back(door, &kept).unwrap();
        assert_eq!(get(door, &web.id).unwrap(), web);
        assert_eq!(door.read(&format!("{capture}/001.html.gz")).unwrap().unwrap().bytes, b"gz bytes");
        assert_eq!(door.read(&format!("{capture}/capture.toml")).unwrap().unwrap().bytes, b"id = 1");
        assert!(put_back(door, &kept).is_err(), "never over a bookmark there");
        let file = take(door, &pdf.id).unwrap();
        put_back(door, &file).unwrap();
        assert_eq!((door.read(&file_path(&pdf.id)).unwrap().unwrap().bytes, get(door, &pdf.id).unwrap().note), (b"%PDF bytes".to_vec(), "Signed".to_string()));
        assert_eq!(list(door).unwrap().bookmarks.len(), 2);
        assert!(Taken::of_json(&serde_json::json!({ "id": "../x", "files": [] })).is_none());
        assert!(put_back(door, &Taken { id: "bbbbbbbbbbbbbbbb".into(), files: vec![("data/notes/x.md".into(), b"x".to_vec())] }).is_err(), "only the bookmarks' own files");
    }
}
