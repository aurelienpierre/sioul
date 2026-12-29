// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The door through paths (`files`) and the move: invented data only, in
//! folders of their own, the fixed test key. Each test mounts a store of its
//! own over its own folders, so that tests running at once never meet.

use super::files::{self, File, OpenOptions};
use super::*;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn scratch(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("sioul-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

fn mounted(base: &Path) -> (Arc<Store>, files::Mounted) {
    let store = Arc::new(Store::create(&Folders::under(base), &RootKey::test(), Options::default()).unwrap());
    let guard = files::mount(store.clone());
    (store, guard)
}

/// Every plain file under `dir`, with its path below it.
fn plain_files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            if entry.file_type().unwrap().is_dir() {
                stack.push(entry.path());
            } else {
                out.push(entry.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_path_under_sioul_s_folders_is_sealed_and_any_other_is_the_system_s() {
    let base = scratch("route");
    let (store, _mounted) = mounted(&base.join("profile"));
    let config = base.join("profile/config/config.toml");
    files::write(&config, "name = \"Lise Martin\"\n").unwrap();
    assert!(std::fs::metadata(&config).is_err(), "nothing in clear at its place");
    assert_eq!(files::read_to_string(&config).unwrap(), "name = \"Lise Martin\"\n");
    assert_eq!(store.read_text(&LogicalPath::new("config/config.toml").unwrap()).unwrap().unwrap().0, "name = \"Lise Martin\"\n");
    assert!(files::exists(&config) && files::is_file(&config) && files::is_dir(base.join("profile/config")));
    assert!(files::is_sealed(&config));
    for file in plain_files(&base.join("profile")) {
        let bytes = std::fs::read(base.join("profile").join(&file)).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("Lise"), "{file} holds a name in clear");
        assert!(!file.contains("config.toml"), "{file}: a name in clear");
    }
    // Outside Sioul's folders: the system's file, as before.
    let note = base.join("notes/Lise.md");
    files::create_dir_all(note.parent().unwrap()).unwrap();
    files::write(&note, "# Lise\n").unwrap();
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "# Lise\n");
    assert!(!files::is_sealed(&note));
    assert!(!files::inside_sioul(&base.join("notes")));
    // Absent is "not found"; what stays in clear stays so.
    assert_eq!(files::read(base.join("profile/config/none.toml")).unwrap_err().kind(), std::io::ErrorKind::NotFound);
    let sound = base.join("profile/cache/sounds/bell.wav");
    files::create_dir_all(sound.parent().unwrap()).unwrap();
    files::write(&sound, b"RIFF").unwrap();
    assert_eq!(std::fs::read(&sound).unwrap(), b"RIFF", "what Qt plays by its path stays in clear");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn folders_handles_renames_and_listings_through_paths() {
    let base = scratch("handles");
    let (_store, _mounted) = mounted(&base);
    let books = base.join("data/calendars/perso");
    assert!(!files::exists(&books));
    assert_eq!(files::read_dir(&books).err().map(|e| e.kind()), Some(std::io::ErrorKind::NotFound));
    files::create_dir_all(&books).unwrap();
    assert!(files::is_dir(&books), "made in this process");
    assert_eq!(files::read_dir(&books).unwrap().count(), 0);
    {
        let mut file = File::create(books.join("1.ics")).unwrap();
        file.write_all(b"BEGIN:VCALENDAR\n").unwrap();
        file.write_all(b"END:VCALENDAR\n").unwrap();
    }
    assert_eq!(files::read_to_string(books.join("1.ics")).unwrap(), "BEGIN:VCALENDAR\nEND:VCALENDAR\n", "sealed when let go");
    {
        let mut log = OpenOptions::new().create(true).append(true).open(base.join("state/log.txt")).unwrap();
        writeln!(log, "one").unwrap();
    }
    {
        let mut log = OpenOptions::new().create(true).append(true).open(base.join("state/log.txt")).unwrap();
        writeln!(log, "two").unwrap();
        log.flush().unwrap();
    }
    assert_eq!(files::read_to_string(base.join("state/log.txt")).unwrap(), "one\ntwo\n");
    let mut file = File::open(base.join("state/log.txt")).unwrap();
    file.seek(SeekFrom::Start(4)).unwrap();
    let mut rest = String::new();
    file.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "two\n");
    assert!(file.write_all(b"x").is_err(), "opened to be read");
    assert!(File::create_new(base.join("state/log.txt")).is_err());
    let meta = files::metadata(base.join("state/log.txt")).unwrap();
    assert!(meta.is_file() && meta.len() == 8 && meta.modified().is_ok());
    // A file and a folder under other names.
    files::rename(books.join("1.ics"), books.join("2.ics")).unwrap();
    assert!(!files::exists(books.join("1.ics")) && files::exists(books.join("2.ics")));
    files::rename(&books, base.join("data/calendars/work")).unwrap();
    assert!(!files::exists(&books));
    assert_eq!(files::read_to_string(base.join("data/calendars/work/2.ics")).unwrap(), "BEGIN:VCALENDAR\nEND:VCALENDAR\n");
    let names: Vec<String> = files::read_dir(base.join("data/calendars")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(names, ["work"]);
    let top: Vec<String> = files::read_dir(base.join("data")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(top, ["calendars"], "the store's own folder is never listed");
    files::copy(base.join("data/calendars/work/2.ics"), base.join("data/calendars/work/3.ics")).unwrap();
    files::remove_file(base.join("data/calendars/work/2.ics")).unwrap();
    assert_eq!(files::remove_file(base.join("data/calendars/work/2.ics")).unwrap_err().kind(), std::io::ErrorKind::NotFound);
    files::remove_dir_all(base.join("data/calendars")).unwrap();
    assert!(!files::exists(base.join("data/calendars/work/3.ics")) && !files::is_dir(base.join("data/calendars")));
    let _ = std::fs::remove_dir_all(&base);
}

/// Names that are not ASCII, in the profile's own path as in what it holds
/// (a Windows account whose name holds an "é" puts it in every folder of
/// Sioul's), come back as written: sealed or in clear, read, listed and as
/// text, never as Windows-1252 read from UTF-8 ("Ã©", issue #5). Run on the
/// three systems of the CI, Windows among them, where paths travel as UTF-16.
#[test]
fn names_with_accents_come_back_as_written() {
    let base = scratch("accents").join("Données été");
    let (_store, _mounted) = mounted(&base.join("profil"));
    let sent = base.join("profil/data/mail/acc/.[Gmail].Messages envoyés/cur");
    let message = sent.join("été.eml");
    files::create_dir_all(&sent).unwrap();
    files::write(&message, "Subject: Réunion d'été\n").unwrap();
    assert!(files::is_sealed(&message));
    assert_eq!(files::read_to_string(&message).unwrap(), "Subject: Réunion d'été\n");
    let names = |folder: &Path| files::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().expect("a name in Unicode")).collect::<Vec<_>>();
    assert_eq!(names(&sent), ["été.eml"]);
    assert_eq!(names(&base.join("profil/data/mail/acc")), [".[Gmail].Messages envoyés"]);
    let listed = files::read_dir(&sent).unwrap().next().unwrap().unwrap().path();
    assert_eq!(listed, message, "the listed path, as written");
    assert_eq!(listed.to_str(), message.to_str(), "as text, the same letters");
    // Outside Sioul's folders: the system's file, its name as written.
    let notes = base.join("Notes à côté");
    let note = notes.join("Données.md");
    files::create_dir_all(&notes).unwrap();
    files::write(&note, "# Été\n").unwrap();
    assert!(!files::is_sealed(&note));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "# Été\n");
    assert_eq!(names(&notes), ["Données.md"]);
    let system: Vec<String> = std::fs::read_dir(&notes).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(system, ["Données.md"], "the system lists it by the same name");
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
}

/// A listing names each entry as `std::fs::read_dir` does: the folder's path
/// as the caller wrote it, joined with the entry's name, never the spelling
/// the door routes by. On Windows that spelling made each `/` of a folder
/// joined from a setting a `\`, and the text of a listed message's path no
/// longer matched the one its readers join (a row's key, a link's address:
/// Windows CI, 28 November 2026). The same check holds on every system with
/// a `.` part and a doubled separator, which the routing takes out
/// everywhere: the system's folder, a sealed folder with its file and a
/// process file in clear beside it, the folder above it, and one of the four
/// folders.
#[test]
fn a_listing_names_its_entries_as_the_caller_wrote_the_folder() {
    let base = scratch("spelling");
    let (_store, _mounted) = mounted(&base.join("profile"));
    files::write(base.join("profile/data/calendars/perso/1.ics"), "BEGIN:VCALENDAR\n").unwrap();
    files::write(base.join("profile/data/calendars/perso/sync.pid"), "1").unwrap();
    assert!(base.join("profile/data/calendars/perso/sync.pid").exists() && !base.join("profile/data/calendars/perso/1.ics").exists());
    std::fs::create_dir_all(base.join("notes")).unwrap();
    std::fs::write(base.join("notes/a.md"), "# A\n").unwrap();
    // As a setting or a test's folder spells it: a `.` part, a doubled separator, and on Windows a `/` beside each `\`.
    let spelled = |rel: &str| base.join(format!(".//{rel}"));
    let listed = |folder: &Path| {
        let mut paths: Vec<std::ffi::OsString> = files::read_dir(folder).unwrap().map(|e| e.unwrap().path().into_os_string()).collect();
        paths.sort();
        paths
    };
    let joined = |folder: &Path, names: &[&str]| names.iter().map(|name| folder.join(name).into_os_string()).collect::<Vec<_>>();
    let notes = spelled("notes");
    let system: Vec<std::ffi::OsString> = std::fs::read_dir(&notes).unwrap().map(|e| e.unwrap().path().into_os_string()).collect();
    assert_eq!(listed(&notes), system, "the system's folder, as the standard library lists it");
    assert_eq!(listed(&notes), joined(&notes, &["a.md"]));
    let perso = spelled("profile/data/calendars/perso");
    assert_eq!(listed(&perso), joined(&perso, &["1.ics", "sync.pid"]), "a sealed file and a process file in clear beside it");
    let calendars = spelled("profile/data/calendars");
    assert_eq!(listed(&calendars), joined(&calendars, &["perso"]), "a folder of the store");
    let data = spelled("profile/data");
    assert_eq!(listed(&data), joined(&data, &["calendars"]), "one of the four folders");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_profile_s_plain_files_are_moved_in_and_later_plain_files_set_aside() {
    let base = scratch("move");
    let plain = |rel: &str, bytes: &[u8]| {
        let place = base.join(rel);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(place, bytes).unwrap();
    };
    plain("config/config.toml", b"[account]\nname = \"Lise Martin\"\n");
    plain("config/.config.toml.lock", b"");
    // A Maildir message as the system names it: its flags after "!2," on Windows, where a ":" would make a stream of an empty file.
    let message = format!("data/mail/lise/INBOX/cur/1700000000.M1P2.host{}2,S", crate::maildir::INFO);
    plain(&message, b"Subject: loyer\n\nmutuelle\n");
    plain("data/records/health.toml", b"[[day]]\n");
    plain("state/porch.toml", b"seen = 3\n");
    plain("cache/sounds/bell.wav", b"RIFF");
    plain("cache/mail-index/index.json", &vec![b'x'; 40 << 20]);
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let moved = store.move_plain_files().unwrap();
    assert_eq!(moved.files, 5, "{moved:?}");
    assert_eq!(moved.set_aside, 0);
    let left = plain_files(&base).into_iter().filter(|f| !f.contains("/sealed/") && !f.starts_with("config/store.toml")).collect::<Vec<_>>();
    assert_eq!(left, ["cache/sounds/bell.wav", "config/.profile.lock", "config/.store-create.lock"], "only what stays in clear by rule (the configuration's old lock file, named after it, taken away)");
    let store = Arc::new(store);
    let _mounted = files::mount(store.clone());
    assert_eq!(files::read_to_string(base.join(&message)).unwrap(), "Subject: loyer\n\nmutuelle\n");
    assert_eq!(files::read(base.join("cache/mail-index/index.json")).unwrap().len(), 40 << 20, "a large file streamed in");
    assert_eq!(store.moved().unwrap().len(), 4);
    // Run again: nothing left to move.
    assert_eq!(store.move_plain_files().unwrap(), Moved::default());
    // An older Sioul still running, another program or a backup put back by hand
    // wrote plain files beside the store: never read as the profile's, set aside at
    // the next start, never sealed over the current files (third check: D24 reverted).
    plain("config/config.toml", b"# an older Sioul's defaults\n");
    plain("state/new.toml", b"older = true\n");
    assert_eq!(files::read_to_string(base.join("config/config.toml")).unwrap(), "[account]\nname = \"Lise Martin\"\n", "never read as current");
    assert!(!files::exists(base.join("state/new.toml")));
    let moved = store.move_plain_files().unwrap();
    assert_eq!((moved.files, moved.set_aside), (0, 2), "{moved:?}");
    assert_eq!(files::read_to_string(base.join("config/config.toml")).unwrap(), "[account]\nname = \"Lise Martin\"\n", "the sealed configuration stays");
    assert!(!files::exists(base.join("state/new.toml")));
    let aside = moved.aside_folder.unwrap();
    assert_eq!(store.read_text(&LogicalPath::new(&format!("{aside}/state/new.toml")).unwrap()).unwrap().unwrap().0, "older = true\n");
    assert_eq!(store.read_text(&LogicalPath::new(&format!("{aside}/config/config.toml")).unwrap()).unwrap().unwrap().0, "# an older Sioul's defaults\n");
    assert!(!base.join("state/new.toml").exists() && !base.join("state/sealed-moving").exists(), "nothing left in clear");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_move_stopped_half_way_goes_on_and_loses_nothing() {
    let base = scratch("move-again");
    for i in 0..6 {
        let place = base.join(format!("state/reminded/{i}.toml"));
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(place, format!("n = {i}\n")).unwrap();
    }
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    // As if a move had sealed one file and stopped before its plain copy went.
    store.write(&LogicalPath::new("state/reminded/3.toml").unwrap(), b"n = 3\n", How::default()).unwrap();
    let moved = store.move_plain_files().unwrap();
    assert_eq!(moved.files, 6);
    let versions = store.versions(&LogicalPath::new("state/reminded/3.toml").unwrap()).unwrap();
    assert_eq!(versions.len(), 1, "the same content is not sealed twice: {versions:?}");
    for i in 0..6 {
        assert_eq!(store.read_text(&LogicalPath::new(&format!("state/reminded/{i}.toml")).unwrap()).unwrap().unwrap().0, format!("n = {i}\n"));
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_export_writes_every_file_in_clear_in_its_layout() {
    let base = scratch("export");
    let (store, _mounted) = mounted(&base.join("profile"));
    files::write(base.join("profile/config/config.toml"), "a = 1\n").unwrap();
    files::write(base.join("profile/data/calendars/perso/1.ics"), "BEGIN:VCALENDAR\n").unwrap();
    files::write(base.join("profile/data/clients/c1/notes.md"), "a client's words\n").unwrap();
    store.append_line(&LogicalPath::new("state/mcp/said.jsonl").unwrap(), "{\"n\":1}", How::default()).unwrap();
    store.append_line(&LogicalPath::new("state/mcp/said.jsonl").unwrap(), "{\"n\":2}", How::default()).unwrap();
    let out = base.join("out");
    let (written, damaged) = files::export(&store, &out, &|path| !path.as_str().starts_with("data/clients/")).unwrap();
    assert_eq!((written, damaged.len()), (3, 0));
    assert_eq!(std::fs::read_to_string(out.join("config/config.toml")).unwrap(), "a = 1\n");
    assert_eq!(std::fs::read_to_string(out.join("data/calendars/perso/1.ics")).unwrap(), "BEGIN:VCALENDAR\n");
    assert_eq!(std::fs::read_to_string(out.join("state/mcp/said.jsonl")).unwrap(), "{\"n\":1}\n{\"n\":2}\n");
    assert!(!out.join("data/clients").exists(), "left out when asked");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_notes_folder_placed_inside_sioul_s_folders_is_sealed_and_outside_stays_in_clear() {
    let base = scratch("placed");
    let (store, _mounted) = mounted(&base.join("profile"));
    // Inside: the trade-off taken. Its notes are sealed, read and written through the same calls.
    let inside = base.join("profile/data/Notes");
    assert!(files::inside_sioul(&inside), "a mounted store's folders count as Sioul's");
    files::create_dir_all(inside.join("Admin")).unwrap();
    files::write(inside.join("Admin/Loyer.md"), "# Loyer\n").unwrap();
    assert!(std::fs::metadata(inside.join("Admin/Loyer.md")).is_err(), "nothing in clear");
    assert_eq!(files::read_to_string(inside.join("Admin/Loyer.md")).unwrap(), "# Loyer\n");
    assert_eq!(store.read_text(&LogicalPath::new("data/Notes/Admin/Loyer.md").unwrap()).unwrap().unwrap().0, "# Loyer\n");
    let listed: Vec<String> = files::read_dir(&inside).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(listed, ["Admin"]);
    // Outside (the default): in clear, for Obsidian, Nextcloud Notes and the system.
    let outside = base.join("Documents/Notes");
    files::create_dir_all(outside.join("Admin")).unwrap();
    files::write(outside.join("Admin/Loyer.md"), "# Loyer\n").unwrap();
    assert_eq!(std::fs::read_to_string(outside.join("Admin/Loyer.md")).unwrap(), "# Loyer\n");
    assert!(!files::inside_sioul(&outside));
    // Moved out of Sioul's folders: in clear again.
    files::rename(&inside, base.join("Documents/Moved")).unwrap();
    assert_eq!(std::fs::read_to_string(base.join("Documents/Moved/Admin/Loyer.md")).unwrap(), "# Loyer\n");
    assert!(!files::exists(inside.join("Admin/Loyer.md")));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_file_renamed_while_still_open_lands_whole_and_its_old_name_stays_gone() {
    let base = scratch("open-rename");
    let (_store, _mounted) = mounted(&base);
    let temporary = base.join("data/time/.~2026-09.toml.1-1.tmp");
    let target = base.join("data/time/2026-09.toml");
    // Written beside, then renamed while still open: as the system allows.
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary).unwrap();
    file.write_all(b"[[session]]\n").unwrap();
    files::rename(&temporary, &target).unwrap();
    drop(file);
    assert_eq!(files::read_to_string(&target).unwrap(), "[[session]]\n");
    assert!(!files::exists(&temporary), "the old name does not come back when the file is let go");
    // Made and listed before it is let go.
    let mut other = File::create(base.join("data/time/2026-10.toml")).unwrap();
    other.write_all(b"x").unwrap();
    let names: Vec<String> = files::read_dir(base.join("data/time")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert!(names.contains(&"2026-10.toml".to_string()), "{names:?}");
    drop(other);
    // A lock file of a sealed folder lives at its opaque place: nothing named in clear (third check).
    let lock = base.join("state/share/exchange.lock");
    OpenOptions::new().create(true).truncate(false).write(true).open(&lock).unwrap();
    assert!(files::exists(&lock) && !std::fs::exists(&lock).unwrap(), "a lock's file is the system's, at its opaque place");
    let _ = std::fs::remove_dir_all(&base);
}

/// After the move, every calendar item the sync knows (`dav.rs`'s
/// `send_known` takes a file it does not find for one deleted here, and sends
/// `DELETE`) is found where it was: a plain one moved in, one in a calendar
/// linked from another disk, one whose name holds a `\\`. So the sync sends no
/// `DELETE` after the move (review-finish F1, F7).
#[cfg(unix)]
#[test]
fn after_the_move_a_calendar_sync_finds_every_item_it_knows() {
    let base = scratch("sync-after-move");
    let profile = base.join("profile");
    let elsewhere = base.join("other-disk/cal");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("linked.ics"), "BEGIN:VCALENDAR\n").unwrap();
    let home = profile.join("data/calendars/acct/home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("plain.ics"), "BEGIN:VCALENDAR\n").unwrap();
    std::fs::write(home.join("odd\\name.ics"), "BEGIN:VCALENDAR\n").unwrap();
    std::os::unix::fs::symlink(&elsewhere, profile.join("data/calendars/acct/work")).unwrap();
    let known = [home.join("plain.ics"), home.join("odd\\name.ics"), profile.join("data/calendars/acct/work/linked.ics")];
    let store = Arc::new(Store::create(&Folders::under(&profile), &RootKey::test(), Options::default()).unwrap());
    let _mounted = files::mount(store.clone());
    let moved = store.move_plain_files().unwrap();
    for item in &known {
        assert!(files::metadata(item).is_ok(), "{} reads as gone after the move: the sync would delete it on its server ({moved:?})", item.display());
    }
    assert!(!home.join("plain.ics").exists(), "the plain item moved in");
    let names: Vec<String> = files::read_dir(&home).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert!(names.contains(&"plain.ics".to_string()) && names.contains(&"odd\\name.ics".to_string()), "{names:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// A voice memo recorded while the notes folder is sealed waits in clear in
/// Sioul's data folder (`memos-recording/`), never in the cache, which is
/// emptied: the move leaves it, and the window seals it into the notes
/// (review-finish G8).
#[test]
fn a_memo_being_recorded_stays_in_clear_outside_the_cache() {
    assert!(files::stays_plain(Root::Data, Path::new("memos-recording/2026-11-27 18.40.ogg")));
    assert!(!files::stays_plain(Root::Data, Path::new("notes/memos/2026-11-27 18.40.ogg")));
    assert!(!files::stays_plain(Root::Cache, Path::new("memos-recording/2026-11-27 18.40.ogg")), "only the data folder's");
    // The window's log on Windows, read after a hang without Sioul; nothing else of the state folder.
    assert!(files::stays_plain(Root::State, Path::new("log/sioul.log")));
    assert!(!files::stays_plain(Root::State, Path::new("task-writes.json")));
    assert!(!files::stays_plain(Root::Data, Path::new("log/sioul.log")), "only the state folder's");
    let base = scratch("memo-recording");
    std::fs::create_dir_all(base.join("data/memos-recording")).unwrap();
    std::fs::write(base.join("data/memos-recording/m.ogg"), b"OggS").unwrap();
    let store = Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    store.move_plain_files().unwrap();
    assert_eq!(std::fs::read(base.join("data/memos-recording/m.ogg")).unwrap(), b"OggS", "left where Qt records it");
    let _ = std::fs::remove_dir_all(&base);
}

/// The lock files of the layout before the store (`.<name>.lock` beside a
/// file, an account's `state/dav/<id>.lock`) name in clear what they lock: the
/// move takes them away once empty and held by nobody, and this version keeps
/// such locks at opaque places, nothing named on the disk (third check).
#[test]
fn locks_named_after_what_they_lock_leave_the_disk() {
    let base = scratch("old-locks");
    let plain = |rel: &str, bytes: &[u8]| {
        let place = base.join(rel);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(place, bytes).unwrap();
    };
    plain(&format!("data/mail/acct/Archives/cur/1.M1{}2,S", crate::maildir::INFO), b"Subject: x\n\n");
    plain("data/mail/acct/Archives/.uidlist.lock", b"");
    plain("state/dav/acct-home.lock", b"");
    plain("state/remind.lock", b"");
    plain("cache/sounds/.bell.wav.lock", b"");
    let held = std::fs::OpenOptions::new().write(true).open(base.join("state/remind.lock")).unwrap();
    held.try_lock().unwrap();
    let store = Arc::new(Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap());
    let _mounted = files::mount(store.clone());
    store.move_plain_files().unwrap();
    let on_disk = |rel: &str| base.join(rel).exists();
    let gone = (!on_disk("data/mail/acct/Archives/.uidlist.lock"), !on_disk("state/dav/acct-home.lock"));
    let kept = (on_disk("state/remind.lock"), on_disk("cache/sounds/.bell.wav.lock"));
    // Taken again through the door: at its opaque place.
    let again = base.join("data/mail/acct/Archives/.uidlist.lock");
    let opened = OpenOptions::new().create(true).truncate(false).write(true).open(&again).map(|_| ());
    let named = again.exists();
    drop(held);
    let _ = std::fs::remove_dir_all(&base);
    assert_eq!(gone, (true, true), "named after a mail folder and an account: taken away");
    assert_eq!(kept, (true, true), "one held (a running watcher's), and one beside what stays in clear by rule: kept");
    assert!(opened.is_ok() && !named, "a lock taken now names nothing on the disk");
}

/// A sealed folder is nowhere on the disk under its own name, so a watch of
/// the system (inotify) on it failed and the sharing's watcher looked at
/// every shared file every two seconds. Its change places exist, and a file
/// written into the folder, a new one or a replaced one, changes a file
/// inside one of them: a watch there hears it.
#[test]
fn a_sealed_folder_s_changes_show_in_its_change_places() {
    let base = scratch("change-places");
    let (_store, _mounted) = mounted(&base.join("profile"));
    let folder = base.join("profile/data/calendars/perso");
    files::write(folder.join("1.ics"), "BEGIN:VCALENDAR\n").unwrap();
    assert!(!folder.join("1.ics").exists(), "nothing under its own name on the disk");
    let places = files::change_places(&folder);
    assert!(!places.is_empty() && places.iter().all(|place| place.is_dir()), "{places:?}");
    let stamps = || -> std::collections::BTreeMap<PathBuf, (std::time::SystemTime, u64)> {
        places
            .iter()
            .flat_map(|place| std::fs::read_dir(place).unwrap().flatten())
            .filter_map(|entry| entry.metadata().ok().filter(|m| m.is_file()).map(|m| (entry.path(), (m.modified().unwrap(), m.len()))))
            .collect()
    };
    for write in [|folder: &Path| files::write(folder.join("2.ics"), "BEGIN:VCALENDAR\n"), |folder: &Path| files::write(folder.join("1.ics"), "BEGIN:VCALENDAR\nEND:VCALENDAR\n")] {
        let before = stamps();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(&folder).unwrap();
        let after = stamps();
        assert!(after.iter().any(|(path, stamp)| before.get(path) != Some(stamp)), "a write shows in {places:?}");
    }
    // The system's own folders are themselves; a folder outside Sioul's too.
    let outside = base.join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    assert_eq!(files::change_places(&outside), vec![outside.clone()]);
    let _ = std::fs::remove_dir_all(&base);
}

/// A pass asks the disk once per folder, not three times per file
/// (perf, 16 December 2026: the reminders' minute read every task through
/// paths, each read asking its folder's list twice and its place once,
/// about three thousand `stat`s each minute at rest). Each file read in a
/// pass gives the same content as without one, a change this process makes
/// during the pass is read at once, and a change of another process (its
/// own store over the same folders) at the next pass.
#[test]
fn a_pass_asks_the_disk_once_per_folder_not_at_each_file() {
    let base = scratch("pass-counted");
    let (_store, _mounted) = mounted(&base);
    let folder = base.join("data/calendars/acc/perso");
    files::create_dir_all(&folder).unwrap();
    let names: Vec<PathBuf> = (0..40).map(|n| folder.join(format!("{n:03}.ics"))).collect();
    for (n, path) in names.iter().enumerate() {
        files::write(path, format!("BEGIN:VCALENDAR\nSUMMARY:Rendez-vous {n}\nEND:VCALENDAR\n")).unwrap();
    }
    let read_all = |pass: &files::Pass| -> Vec<String> {
        let mut seen = Vec::new();
        for entry in pass.read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            pass.metadata(&path).unwrap();
            seen.push(pass.read_to_string(&path).unwrap());
        }
        seen.sort();
        seen
    };
    // What the same calls cost without a pass: counted by one that keeps nothing.
    let without = files::Pass::keeping_nothing();
    let plain = read_all(&without);
    assert!(without.asked() >= 3 * names.len() as u64, "each file asked of the disk: {}", without.asked());
    // In a pass: a few looks for the folder and its parents, whatever the files.
    let pass = files::Pass::new();
    assert_eq!(read_all(&pass), plain, "the same content");
    assert!(pass.asked() <= 12, "a pass asks the disk per folder, not per file: {} (without: {})", pass.asked(), without.asked());
    // The calls given no pass read as before.
    let mut before: Vec<String> = names.iter().map(|path| files::read_to_string(path).unwrap()).collect();
    before.sort();
    assert_eq!(before, plain);
    // A change by this process during the pass: read at once.
    let pass = files::Pass::new();
    assert_eq!(pass.read_to_string(&names[0]).unwrap(), plain[0]);
    files::write(&names[0], "BEGIN:VCALENDAR\nSUMMARY:Changé\nEND:VCALENDAR\n").unwrap();
    assert!(pass.read_to_string(&names[0]).unwrap().contains("Changé"), "its own change, in the same pass");
    // A change by another process (another store over the same folders): seen at the next pass.
    let other = Store::open(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap();
    let logical = LogicalPath::new("data/calendars/acc/perso/001.ics").unwrap();
    assert!(pass.read_to_string(&names[1]).unwrap().contains("Rendez-vous 1"));
    other.write(&logical, b"BEGIN:VCALENDAR\nSUMMARY:Ailleurs\nEND:VCALENDAR\n", How::default()).unwrap();
    assert!(files::Pass::new().read_to_string(&names[1]).unwrap().contains("Ailleurs"), "another process's change: seen at the next pass");
    assert!(files::read_to_string(&names[1]).unwrap().contains("Ailleurs"), "and by a call given no pass");
    let _ = std::fs::remove_dir_all(&base);
}

/// The store counts what the disk was asked by the code that called the
/// door and its thread, and says the busiest callers in one line, emptied
/// once said (`Store::asks_line`, read with SIOUL_STORE_COUNTS): how the
/// start's storm of `stat`s is traced to its callers without a stack.
#[test]
fn the_store_counts_the_disk_s_asks_by_their_caller() {
    let base = scratch("asks-counted");
    let (store, _mounted) = mounted(&base);
    let file = base.join("data/calendars/acc/perso/001.ics");
    files::create_dir_all(file.parent().unwrap()).unwrap();
    files::write(&file, "BEGIN:VCALENDAR\nEND:VCALENDAR\n").unwrap();
    let _ = store.asks_line();
    let (asked, line) = std::thread::Builder::new()
        .name("asker".into())
        .spawn(move || {
            let line = line!(); files::metadata(&file).unwrap();
            (file, line)
        })
        .unwrap()
        .join()
        .unwrap();
    let said = store.asks_line().expect("something asked");
    assert!(said.starts_with("sioul-perf: store asks: "), "{said}");
    let place = format!("files_tests.rs:{line} ");
    assert!(said.contains(&place), "the caller named ({place}): {said}");
    assert!(said.contains("(asker "), "its thread named: {said}");
    assert_eq!(store.asks_line(), None, "emptied once said");
    drop(asked);
    let _ = std::fs::remove_dir_all(&base);
}

/// A folder's time comes from the identities its list was found current
/// with, asked of the disk no more; a folder holding only folders is asked
/// once per pass (the start's storm, 16 December 2026: each listing asked
/// every folder below it for its time, two stats each).
#[test]
fn a_folder_s_time_is_taken_from_what_the_store_keeps() {
    let base = scratch("changed-kept");
    let (store, _mounted) = mounted(&base);
    let folder = LogicalPath::new("data/mail/acc/INBOX/cur").unwrap();
    store.write(&LogicalPath::new("data/mail/acc/INBOX/cur/1.eml").unwrap(), b"Subject: Rendez-vous\n\nBonjour", How::default()).unwrap();
    let from_disk = store.folder_changed_ms(&folder);
    assert!(from_disk > 0);
    let pass = files::Pass::new();
    let via = super::pass::Via::of(Some(&pass));
    assert_eq!(store.folder_changed_ms_in(&folder, via), from_disk, "the same time");
    let after_first = pass.asked();
    for _ in 0..5 {
        assert_eq!(store.folder_changed_ms_in(&folder, via), from_disk);
    }
    assert_eq!(pass.asked(), after_first, "asked no more in the pass");
    // A folder with no list of its own (it holds folders alone): asked once per pass.
    let parent = LogicalPath::new("data/mail/acc/INBOX").unwrap();
    let before = pass.asked();
    for _ in 0..5 {
        store.folder_changed_ms_in(&parent, via);
    }
    assert!(pass.asked() - before <= 2, "once: {}", pass.asked() - before);
    let _ = std::fs::remove_dir_all(&base);
}

/// A folder's time read from its parent's listing is the folder's own, once
/// a file was added inside it and once one was taken out: Windows keeps it
/// in the parent's index and updates it there lazily (CI, 16 December 2026:
/// the calendars' stamp did not move when an item was taken out).
#[test]
fn a_folder_s_time_from_its_parent_s_listing_is_the_folder_s_own() {
    let base = scratch("folder-time");
    let inner = base.join("calendar");
    std::fs::create_dir_all(&inner).unwrap();
    let listed = || -> std::time::SystemTime {
        let entry = files::read_dir(&base).unwrap().map(Result::unwrap).find(|e| e.file_name() == "calendar").unwrap();
        entry.metadata().unwrap().modified().unwrap()
    };
    let own = || std::fs::metadata(&inner).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    std::fs::write(inner.join("item.ics"), "BEGIN:VCALENDAR\nEND:VCALENDAR\n").unwrap();
    assert_eq!(listed(), own(), "a file added inside");
    std::thread::sleep(std::time::Duration::from_millis(50));
    std::fs::remove_file(inner.join("item.ics")).unwrap();
    assert_eq!(listed(), own(), "a file taken out");
    let _ = std::fs::remove_dir_all(&base);
}

/// The sharing's state made again when lost (`files.json`, the base of its
/// files' part, `remote-times.toml`) keeps no earlier versions: written again and again, one copy stays, where
/// its other state files keep their two (`memory.json`, `remote.toml`,
/// `wanted.toml`). The earlier versions an older Sioul kept of `files.json`
/// go at its next write (29 December 2026: three copies of a computer's
/// `files.json`, 72 MB).
#[test]
fn the_sharing_s_state_keeps_no_earlier_versions() {
    let base = scratch("sharing-state");
    let (store, _mounted) = mounted(&base);
    let logical = |name: &str| LogicalPath::new(&format!("state/share/{name}")).unwrap();
    // As an older Sioul wrote it: each write kept the one before.
    for n in 0..3 {
        store.write(&logical("files.json"), format!("{{\"older\": {n}}}").as_bytes(), How::default()).unwrap();
    }
    assert_eq!(store.versions(&logical("files.json")).unwrap().len(), 3);
    for name in ["files.json", "files-base.jsonl", "memory.json", "remote.toml", "remote-times.toml", "wanted.toml"] {
        let place = base.join("state/share").join(name);
        for n in 0..4 {
            files::write_whole(&place, &place.with_extension("new"), format!("{{\"n\": {n}}}")).unwrap();
        }
        assert_eq!(store.versions(&logical(name)).unwrap().len(), if matches!(name, "files.json" | "files-base.jsonl" | "remote-times.toml") { 1 } else { 3 }, "{name}");
        assert_eq!(files::read_to_string(&place).unwrap(), "{\"n\": 3}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A file of lines for the door's tests: in clear (a folder of the system's)
/// or in a store mounted over the test's own folders.
fn lines_at(name: &str, sealed: bool) -> (PathBuf, PathBuf, Option<(Arc<Store>, files::Mounted)>) {
    let base = scratch(&format!("{name}-{}", if sealed { "sealed" } else { "clear" }));
    if sealed {
        let mounted = mounted(&base);
        let path = base.join("state/share/changes.jsonl");
        (base, path, Some(mounted))
    } else {
        let dir = base.join("plain");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("changes.jsonl");
        (base, path, None)
    }
}

fn changes_logical() -> LogicalPath {
    LogicalPath::new("state/share/changes.jsonl").unwrap()
}

/// The blob of a file of lines' first copy, at its current generation.
fn lines_blob(store: &Store) -> PathBuf {
    let generation = store.stat(&changes_logical()).unwrap().unwrap().generation;
    store.blob_place(&changes_logical(), format::Role::Lines, generation, 0)
}

fn read_back(path: &Path) -> Vec<String> {
    files::read_lines(path).unwrap().expect("there").lines
}

#[test]
fn lines_appended_are_read_back_in_order() {
    for sealed in [false, true] {
        let (base, path, store) = lines_at("lines-order", sealed);
        assert_eq!(files::read_lines(&path).unwrap(), None, "sealed {sealed}: not there");
        files::append_lines(&path, &["{\"n\":1}", "{\"n\":2}"]).unwrap();
        files::append_lines(&path, &["{\"n\":3}"]).unwrap();
        files::append_lines(&path, &[]).unwrap();
        let read = files::read_lines(&path).unwrap().unwrap();
        assert_eq!(read.lines, ["{\"n\":1}", "{\"n\":2}", "{\"n\":3}"], "sealed {sealed}");
        assert!(!read.damaged);
        let refused = files::append_lines(&path, &["{\"n\":4}", "two\nlines"]).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput, "sealed {sealed}");
        assert_eq!(read_back(&path).len(), 3, "sealed {sealed}: none written for a call refused");
        match &store {
            Some((store, _)) => {
                assert_eq!(store.stat(&changes_logical()).unwrap().unwrap().kind, Kind::Lines);
                assert!(plain_files(&base).iter().all(|f| !f.contains("changes")), "no name in clear");
                assert!(std::fs::metadata(&path).is_err(), "nothing in clear at its place");
            }
            None => {
                assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"n\":1}\n{\"n\":2}\n{\"n\":3}\n");
                #[cfg(unix)]
                assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&path).unwrap().permissions()) & 0o777, 0o600, "yours alone");
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn a_last_line_cut_short_is_not_read_and_the_next_append_cuts_it() {
    for sealed in [false, true] {
        let (base, path, store) = lines_at("lines-cut", sealed);
        files::append_lines(&path, &["a", "b"]).unwrap();
        // A write cut short: bytes without a line end at the end, by hand.
        let place = match &store {
            Some((store, _)) => lines_blob(store),
            None => path.clone(),
        };
        let mut file = std::fs::OpenOptions::new().append(true).open(&place).unwrap();
        file.write_all(if sealed { b"3 AAAAAAAA".as_slice() } else { b"{\"n\":3,\"set\"".as_slice() }).unwrap();
        drop(file);
        assert_eq!(read_back(&path), ["a", "b"], "sealed {sealed}: a line without its end is not a line");
        files::append_lines(&path, &["c"]).unwrap();
        assert_eq!(read_back(&path), ["a", "b", "c"], "sealed {sealed}: the cut piece cut first");
        if !sealed {
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\nb\nc\n");
            // A cut piece longer than what is read back at once (64 KiB).
            std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(&vec![b'x'; 70 << 10]).unwrap();
            assert_eq!(read_back(&path), ["a", "b", "c"]);
            files::append_lines(&path, &["d"]).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\nb\nc\nd\n");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn a_whole_file_found_where_lines_are_kept_is_read_and_then_appended_to() {
    for sealed in [false, true] {
        let (base, path, store) = lines_at("lines-whole", sealed);
        // Written whole, as the move seals every file (in a store), or as the way back in clear writes it.
        match &store {
            Some((store, _)) => {
                store.write(&changes_logical(), b"a\nb\ncut sh", How::default()).unwrap();
            }
            None => std::fs::write(&path, b"a\nb\ncut sh").unwrap(),
        }
        // In clear, a last piece without its end is an append cut short: no line, and the next append cuts it. In a
        // store, a file written whole becomes lines with every piece kept, the last one too (written by the move as
        // it was, it is a line there): read before that append as it is after it.
        let there: &[&str] = if sealed { &["a", "b", "cut sh"] } else { &["a", "b"] };
        assert_eq!(read_back(&path), there, "sealed {sealed}: read whole and split");
        files::append_lines(&path, &["c"]).unwrap();
        assert_eq!(read_back(&path), [there, &["c"]].concat(), "sealed {sealed}: the lines read before, then the new one");
        if let Some((store, _)) = &store {
            assert_eq!(store.stat(&changes_logical()).unwrap().unwrap().kind, Kind::Lines, "a file of lines from then on");
            // Written anew over a file written whole: the same.
            store.write(&LogicalPath::new("state/share/other.jsonl").unwrap(), b"x\n", How::default()).unwrap();
            let other = base.join("state/share/other.jsonl");
            files::rewrite_lines(&other, &other.with_extension("new"), &["y", "z"]).unwrap();
            assert_eq!(read_back(&other), ["y", "z"]);
            assert_eq!(store.stat(&LogicalPath::new("state/share/other.jsonl").unwrap()).unwrap().unwrap().kind, Kind::Lines);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// What the door reads of a file written whole in a store is, piece for
/// piece, what the store's own conversion makes of it: an empty line, a
/// carriage return, a last piece without its end, no line at all.
#[test]
fn a_whole_sealed_file_reads_as_the_lines_it_becomes() {
    for (n, whole) in ["first\n\nwith a return\r\nlast without its end", "one\ntwo\n", "\n", "", "alone"].into_iter().enumerate() {
        let (base, path, store) = lines_at(&format!("lines-becomes-{n}"), true);
        let (store, _mounted) = store.as_ref().unwrap();
        store.write(&changes_logical(), whole.as_bytes(), How::default()).unwrap();
        let before = read_back(&path);
        let body = whole.strip_suffix('\n').unwrap_or(whole);
        let pieces: Vec<&str> = if whole.is_empty() { Vec::new() } else { body.split('\n').collect() };
        assert_eq!(before, pieces, "case {n}: every piece");
        files::append_lines(&path, &["added"]).unwrap();
        let after = read_back(&path);
        assert_eq!(after.split_last().map(|(last, rest)| (last.as_str(), rest)), Some(("added", before.as_slice())), "case {n}");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn lines_rewritten_are_whole_or_nothing() {
    for sealed in [false, true] {
        let (base, path, store) = lines_at("lines-rewrite", sealed);
        let beside = path.with_file_name(".changes.jsonl.new");
        files::append_lines(&path, &["a", "b", "c"]).unwrap();
        files::rewrite_lines(&path, &beside, &["head", "1"]).unwrap();
        assert_eq!(read_back(&path), ["head", "1"], "sealed {sealed}");
        assert!(!files::exists(&beside), "sealed {sealed}: nothing left beside");
        assert_eq!(files::rewrite_lines(&path, &beside, &["x", "y\nz"]).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(read_back(&path), ["head", "1"], "sealed {sealed}: a call refused writes nothing");
        // Cut short: in a store before its record (whole or nothing); in clear, written beside and never renamed.
        match &store {
            Some(_) => {
                super::disk::CRASH.with(|c| c.set(Some((super::disk::Step::BeforeJournal, 0))));
                assert!(files::rewrite_lines(&path, &beside, &["other", "2"]).is_err());
                super::disk::CRASH.with(|c| c.set(None));
            }
            None => std::fs::write(&beside, b"other\n2").unwrap(),
        }
        assert_eq!(read_back(&path), ["head", "1"], "sealed {sealed}: the old lines whole");
        files::append_lines(&path, &["2"]).unwrap();
        files::rewrite_lines(&path, &beside, &["head 2", "1"]).unwrap();
        assert_eq!(read_back(&path), ["head 2", "1"], "sealed {sealed}: written anew after a cut");
        let _ = std::fs::remove_dir_all(&base);
    }
}

#[test]
fn a_line_that_does_not_open_is_said_damaged() {
    for sealed in [false, true] {
        let (base, path, store) = lines_at("lines-damaged", sealed);
        files::append_lines(&path, &["one", "two", "three"]).unwrap();
        // One byte of the middle line changed on the disk.
        let place = match &store {
            Some((store, _)) => lines_blob(store),
            None => path.clone(),
        };
        let mut lines: Vec<String> = std::fs::read_to_string(&place).unwrap().lines().map(str::to_string).collect();
        let middle = lines.len() - 2;
        let mut chars: Vec<char> = lines[middle].chars().collect();
        let at = chars.len() - 2;
        chars[at] = if chars[at] == 'A' { 'B' } else { 'A' };
        lines[middle] = chars.into_iter().collect();
        std::fs::write(&place, lines.join("\n") + "\n").unwrap();
        let read = files::read_lines(&path).unwrap().unwrap();
        if sealed {
            assert!(read.damaged, "a line that does not open is said");
            assert_eq!(read.lines, ["one", "three"], "the others given");
        } else {
            // A text file has no check of its own: the caller's numbering finds a gap.
            assert!(!read.damaged);
            assert_eq!(read.lines.len(), 3);
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}

// Files of lines through the calls every other file is read and written with.

/// A sealed log of two lines, appended.
fn sealed_log(name: &str) -> (PathBuf, PathBuf, Arc<Store>, files::Mounted) {
    let base = scratch(name);
    let (store, mounted) = mounted(&base);
    let path = base.join("state/calls/log/phone-a.jsonl");
    files::append_lines(&path, &["{\"at\":1}", "{\"at\":2}"]).unwrap();
    (base, path, store, mounted)
}

fn log_entry(store: &Store) -> Entry {
    store.stat(&LogicalPath::new("state/calls/log/phone-a.jsonl").unwrap()).unwrap().unwrap()
}

const TWO: &str = "{\"at\":1}\n{\"at\":2}\n";

/// Every reader of a log goes on reading it as the text it was, with the
/// calls it always used: what they say of its size and time is that text's.
#[test]
fn a_file_of_lines_reads_as_its_text_through_every_call() {
    let (base, path, store, _mounted) = sealed_log("log-reads");
    assert_eq!(files::read_to_string(&path).unwrap(), TWO);
    assert_eq!(files::read(&path).unwrap(), TWO.as_bytes());
    assert_eq!(files::Pass::new().read_to_string(&path).unwrap(), TWO);
    assert_eq!(files::metadata(&path).unwrap().len(), TWO.len() as u64);
    let (bytes, meta) = files::read_with_metadata(&path).unwrap();
    assert_eq!((bytes.as_slice(), meta.len()), (TWO.as_bytes(), TWO.len() as u64));
    let (bytes, meta) = crate::filelock::read_whole_with(&path).unwrap();
    assert_eq!((bytes.len() as u64, bytes.as_slice()), (meta.len(), TWO.as_bytes()));
    assert_eq!(files::read_head(&path, 9).unwrap(), b"{\"at\":1}\n"[..9].to_vec());
    assert_eq!(files::read_range(&path, 9, 100).unwrap(), b"{\"at\":2}\n");
    assert_eq!(files::read_with(&store, &path).unwrap(), TWO.as_bytes());
    let mut text = String::new();
    File::open(&path).unwrap().read_to_string(&mut text).unwrap();
    assert_eq!(text, TWO);
    let copy = base.join("state/kept/phone-a");
    files::copy(&path, &copy).unwrap();
    assert_eq!(files::read_to_string(&copy).unwrap(), TWO, "copied: another file, written whole");
    let listed: Vec<u64> = files::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().metadata().unwrap().len()).collect();
    assert_eq!(listed, [TWO.len() as u64]);
    let _ = std::fs::remove_dir_all(&base);
}

/// Whatever call writes a log whole, it stays a file of lines, its text what was written.
#[test]
fn a_log_written_whole_through_any_call_stays_a_file_of_lines() {
    let new = "{\"at\":2}\n{\"at\":3}\n";
    type Way = (&'static str, fn(&Path, &str));
    let ways: [Way; 6] = [
        ("write", |path, text| files::write(path, text).unwrap()),
        ("write_whole", |path, text| files::write_whole(path, &path.with_extension("new"), text).unwrap()),
        ("a handle made anew", |path, text| File::create(path).unwrap().write_all(text.as_bytes()).unwrap()),
        ("a handle, in pieces", |path, text| {
            let mut file = File::create(path).unwrap();
            for piece in text.as_bytes().chunks(4) {
                file.write_all(piece).unwrap();
            }
            file.sync_all().unwrap();
        }),
        ("a rename over it", |path, text| {
            let beside = path.with_file_name(".beside");
            files::write(&beside, text).unwrap();
            files::rename(&beside, path).unwrap();
            assert!(!files::exists(&beside));
        }),
        ("a copy over it", |path, text| {
            let from = path.parent().unwrap().parent().unwrap().join("from");
            files::write(&from, text).unwrap();
            files::copy(&from, path).unwrap();
        }),
    ];
    for (n, (way, write)) in ways.into_iter().enumerate() {
        let (base, path, store, _mounted) = sealed_log(&format!("log-writes-{n}"));
        write(&path, new);
        assert_eq!(files::read_to_string(&path).unwrap(), new, "{way}");
        let entry = log_entry(&store);
        assert_eq!((entry.kind, entry.size, entry.versions), (Kind::Lines, new.len() as u64, 0), "{way}");
        files::append_lines(&path, &["{\"at\":4}"]).unwrap();
        assert_eq!(files::read_to_string(&path).unwrap(), format!("{new}{{\"at\":4}}\n"), "{way}: appended to after");
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// A handle opened to append on a file of lines adds lines, its generation
/// the same: nothing sealed whole again. What does not end a line is taken
/// all the same, as a line of its own.
#[test]
fn a_handle_opened_to_append_on_a_file_of_lines_appends_a_line() {
    let (base, path, store, _mounted) = sealed_log("log-append");
    let before = log_entry(&store);
    let blob = store.blob_place(&before.path, format::Role::Lines, before.generation, 0);
    let on_disk = std::fs::read(&blob).unwrap();
    let mut file = OpenOptions::new().create(true).append(true).open(&path).unwrap();
    file.write_all(b"{\"at\":3}\n{\"at\":4}\n").unwrap();
    file.write_all(b"{\"at\":5}\n").unwrap();
    drop(file);
    let after = log_entry(&store);
    assert_eq!((after.kind, after.generation), (Kind::Lines, before.generation), "the same file, grown");
    assert!(std::fs::read(&blob).unwrap().starts_with(&on_disk), "added at its end on the disk");
    assert_eq!(files::read_to_string(&path).unwrap(), format!("{TWO}{{\"at\":3}}\n{{\"at\":4}}\n{{\"at\":5}}\n"));
    crate::calls::append_private(&path, "{\"at\":6}\n").unwrap();
    assert_eq!(log_entry(&store).generation, before.generation, "a writer that knows nothing of lines too");
    assert_eq!(files::read_to_string(&path).unwrap().lines().count(), 6);
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"no end").unwrap();
    drop(file);
    assert!(files::read_to_string(&path).unwrap().ends_with("{\"at\":6}\nno end\n"));
    assert_eq!(log_entry(&store).kind, Kind::Lines);
    let _ = std::fs::remove_dir_all(&base);
}

/// A log with a line that does not open reads by no call that gives its
/// text, and no handle appends to a text it could not read; its lines that
/// open are given by `read_lines` alone, which says it.
#[test]
fn a_damaged_log_reads_by_no_call_that_gives_its_text() {
    let (base, path, store, _mounted) = sealed_log("log-damaged");
    let blob = store.blob_place(&log_entry(&store).path, format::Role::Lines, 1, 0);
    let mut lines: Vec<String> = std::fs::read_to_string(&blob).unwrap().lines().map(str::to_string).collect();
    lines[2] = format!("1 {}", "A".repeat(60));
    std::fs::write(&blob, lines.join("\n") + "\n").unwrap();
    let refused = |e: std::io::Error| assert_eq!(e.kind(), std::io::ErrorKind::InvalidData, "{e}");
    refused(files::read(&path).unwrap_err());
    refused(files::read_to_string(&path).unwrap_err());
    refused(files::read_with_metadata(&path).unwrap_err());
    refused(files::read_head(&path, 4).unwrap_err());
    refused(files::read_range(&path, 0, 4).unwrap_err());
    refused(File::open(&path).unwrap_err());
    refused(OpenOptions::new().append(true).open(&path).unwrap_err());
    refused(files::copy(&path, base.join("state/kept/phone-a")).unwrap_err());
    let read = files::read_lines(&path).unwrap().unwrap();
    assert_eq!((read.lines, read.damaged), (vec!["{\"at\":2}".to_string()], true));
    // Exported, it is said, its other lines written.
    let to = base.join("exported");
    let (written, damaged) = files::export(&store, &to, &|_| true).unwrap();
    assert_eq!((written, damaged), (1, vec!["state/calls/log/phone-a.jsonl".to_string()]));
    assert_eq!(std::fs::read_to_string(to.join("state/calls/log/phone-a.jsonl")).unwrap(), "{\"at\":2}\n");
    let _ = std::fs::remove_dir_all(&base);
}
