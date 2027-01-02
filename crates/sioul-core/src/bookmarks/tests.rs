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
    assert_eq!(std::fs::read_to_string(to.join("bookmarks.html")).unwrap().matches("<A HREF=").count(), 2, "for a browser");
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

/// A folder renamed onto one that is there merges into it, and its Undo
/// takes back exactly what it brought: its own bookmarks and folders go
/// back, the other folder keeps its own, and a bookmark put there since stays.
#[test]
fn a_merged_folder_is_put_back_exactly() {
    let door = Memory::new();
    let mark = |name: &str, folder: &str| add(&door, New { address: Some(format!("https://{name}.example.org/")), folder: folder.into(), ..New::default() }).unwrap().id;
    let own: Vec<String> = (0..3).map(|n| mark(&format!("own{n}"), "Banque")).collect();
    let theirs: Vec<String> = (0..5).map(|n| mark(&format!("theirs{n}"), "Bank")).collect();
    let deeper = mark("deeper", "Banque/Old");
    add_folder(&door, "Bank/Kept").unwrap();
    add_folder(&door, "Banque/Empty").unwrap();
    let folder_of = |id: &str| get(&door, id).unwrap().folder;
    let before = list(&door).unwrap().folders;
    let moved = rename_folder(&door, "Banque", "Bank").unwrap();
    assert_eq!((moved.marks.len(), moved.folders.clone(), moved.there.clone()), (4, vec!["Banque/Empty".to_string()], vec!["Bank/Kept".to_string()]));
    assert!(own.iter().chain(&theirs).all(|id| folder_of(id) == "Bank") && folder_of(&deeper) == "Bank/Old", "merged");
    let since = mark("since", "Bank");
    rename_folder_back(&door, &moved).unwrap();
    assert!(own.iter().all(|id| folder_of(id) == "Banque") && folder_of(&deeper) == "Banque/Old", "its own back");
    assert!(theirs.iter().all(|id| folder_of(id) == "Bank"), "the other's stay");
    assert_eq!(folder_of(&since), "Bank", "put there since: stays");
    assert_eq!(list(&door).unwrap().folders, before, "the folders as they were");
    // A rename to a free name, then back: the same tree.
    let moved = rename_folder(&door, "Banque", "Archive/Banque").unwrap();
    assert_eq!(folder_of(&deeper), "Archive/Banque/Old");
    rename_folder_back(&door, &moved).unwrap();
    assert_eq!((folder_of(&deeper), list(&door).unwrap().folders), ("Banque/Old".to_string(), before));
}

/// Another writer's folder that comes while a folder is renamed, between the
/// read of the bookmarks and the write of the folders, is still there after.
#[test]
fn a_folder_that_comes_during_a_rename_stays() {
    struct Meanwhile(Memory);
    impl Door for Meanwhile {
        fn read(&self, path: &str) -> Result<Option<crate::clients::door::Opened>, crate::clients::Error> {
            self.0.read(path)
        }
        fn write(&self, path: &str, bytes: &[u8], expect: Expect) -> Result<u64, crate::clients::Error> {
            // The exchange writes the other device's folder as the bookmark moves.
            if path.contains("/marks/") && bytes.windows(4).any(|w| w == b"Home") {
                self.0.write(&folders_path(), b"format = 1\n[[folder]]\npath = \"Town\"\ncolour = \"red\"\n[[folder]]\npath = \"Came meanwhile\"\n", Expect::Any)?;
            }
            self.0.write(path, bytes, expect)
        }
        fn remove(&self, path: &str) -> Result<bool, crate::clients::Error> {
            self.0.remove(path)
        }
        fn list(&self, folder: &str) -> Result<Vec<String>, crate::clients::Error> {
            self.0.list(folder)
        }
        fn folders(&self, under: &str) -> Result<Vec<String>, crate::clients::Error> {
            self.0.folders(under)
        }
        fn purge(&self, path: &str) -> Result<bool, crate::clients::Error> {
            self.0.purge(path)
        }
        fn purge_under(&self, folder: &str) -> Result<usize, crate::clients::Error> {
            self.0.purge_under(folder)
        }
    }
    let door = Meanwhile(Memory::new());
    add_folder(&door, "Town").unwrap();
    add(&door, New { address: Some("https://a.example/".into()), folder: "Town".into(), ..New::default() }).unwrap();
    rename_folder(&door, "Town", "Home").unwrap();
    assert_eq!(list(&door).unwrap().folders, ["Came meanwhile", "Home"]);
    // What a later version says of a folder follows it.
    assert!(text_now(&door, &folders_path()).unwrap().unwrap().contains("colour = \"red\""));
}

/// What a later version of Sioul writes in a bookmark stays when this one changes it.
#[test]
fn a_later_version_s_fields_stay() {
    let door = Memory::new();
    let mark = add(&door, New { address: Some("https://a.example/".into()), ..New::default() }).unwrap();
    let text = text_now(&door, &file_of(&mark.id)).unwrap().unwrap();
    door.write(&file_of(&mark.id), format!("{text}colour = \"red\"\n").as_bytes(), Expect::Any).unwrap();
    change(&door, &mark.id, Edit { note: Some("Read".into()), ..Edit::default() }).unwrap();
    let text = text_now(&door, &file_of(&mark.id)).unwrap().unwrap();
    assert!(text.contains("colour = \"red\"") && text.contains("Read"), "{text}");
}

/// A large import taken back, a folder removed with all it holds: the folder of the bookmarks is
/// looked at once for the other versions beside them, and what went is noted once.
#[test]
fn many_bookmarks_removed_list_the_folder_once() {
    use std::cell::RefCell;
    thread_local! {
        static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }
    struct Counting(Memory);
    impl Door for Counting {
        fn read(&self, path: &str) -> Result<Option<crate::clients::door::Opened>, crate::clients::Error> {
            self.0.read(path)
        }
        fn write(&self, path: &str, bytes: &[u8], expect: Expect) -> Result<u64, crate::clients::Error> {
            if path.ends_with(TAKEN_OUT) {
                ASKED.with_borrow_mut(|asked| asked.push(TAKEN_OUT.into()));
            }
            self.0.write(path, bytes, expect)
        }
        fn remove(&self, path: &str) -> Result<bool, crate::clients::Error> {
            self.0.remove(path)
        }
        fn list(&self, folder: &str) -> Result<Vec<String>, crate::clients::Error> {
            self.0.list(folder)
        }
        fn folders(&self, under: &str) -> Result<Vec<String>, crate::clients::Error> {
            self.0.folders(under)
        }
        fn purge(&self, path: &str) -> Result<bool, crate::clients::Error> {
            self.0.purge(path)
        }
        fn purge_under(&self, folder: &str) -> Result<usize, crate::clients::Error> {
            self.0.purge_under(folder)
        }
        fn copies(&self, under: &str) -> Result<Vec<String>, crate::clients::Error> {
            if under.ends_with("/marks") {
                ASKED.with_borrow_mut(|asked| asked.push("marks".into()));
            }
            Ok(Vec::new())
        }
    }
    let door = Counting(Memory::new());
    let page: String = (0..20).map(|n| format!("<DT><A HREF=\"https://site{n}.example.org/\">Site {n}</A>")).collect();
    let imported = browser::import(&door, &format!("<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p>{page}</DL><p>")).unwrap();
    assert_eq!((imported.added.len(), browser::take_back(&door, &imported).unwrap()), (20, 0));
    assert_eq!(ASKED.take(), [TAKEN_OUT, "marks"]);
    for n in 0..3 {
        add(&door, New { address: Some(format!("https://site{n}.example.org/")), folder: "Town".into(), ..New::default() }).unwrap();
    }
    assert_eq!(remove_folder(&door, "Town", true).unwrap(), 3);
    assert_eq!(ASKED.take(), [TAKEN_OUT, "marks"]);
    assert!(list(&door).unwrap().bookmarks.is_empty());
}

/// A large removal (an import undone): each bookmark is noted as taken out on purpose,
/// whatever room their files and captures ask for.
#[test]
fn a_large_removal_notes_every_bookmark() {
    let door = Memory::default();
    let paths: Vec<String> = (0..4_100).flat_map(|n| [format!("captures/m{n}/"), format!("files/m{n}/"), format!("marks/m{n}.toml")]).collect();
    say_taken_out(&door, &paths);
    let text = door.read_text(&format!("{FOLDER}/{TAKEN_OUT}")).unwrap().unwrap().0;
    assert_eq!(taken_out(&text).iter().filter(|path| path.starts_with("marks/")).count(), 4_100);
    // One more removed before any exchange: the first ones stay noted.
    say_taken_out(&door, &["captures/one/".into(), "files/one/".into(), "marks/one.toml".into()]);
    let text = door.read_text(&format!("{FOLDER}/{TAKEN_OUT}")).unwrap().unwrap().0;
    assert_eq!(taken_out(&text).iter().filter(|path| path.starts_with("marks/")).count(), 4_101);
    // Full of bookmarks, the last capture of one is noted all the same.
    say_taken_out(&door, &(0..12_000).map(|n| format!("marks/n{n}.toml")).collect::<Vec<_>>());
    say_taken_out(&door, &["captures/last/".into()]);
    let text = door.read_text(&format!("{FOLDER}/{TAKEN_OUT}")).unwrap().unwrap().0;
    assert!(taken_out(&text).contains(&"captures/last/".to_string()));
}
