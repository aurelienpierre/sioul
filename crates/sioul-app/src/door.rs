// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The door for Java (docs/android.md, "Java's files"): what the phone's Java
//! reads and writes of Sioul's own files, it reads and writes through Rust,
//! in the processes where Rust is loaded (the window's, the background
//! step's, the notifications' listener). Through `crate::files`, so that a
//! file of a sealed profile is read and written sealed, and one of a profile
//! in clear as before: Java never names a file by its place on the disk.
//!
//! Only the profile's four folders are reached: any other path is refused,
//! so that the door never becomes a way to read or write anywhere else in
//! the app's storage. Java's own files (its preferences, the doses' alarms,
//! its sealed copies in `Kept.java`) are not reached here.
//!
//! `android/main.cpp` calls `sioul_android_read` and `sioul_android_write`
//! from `Door.java`'s natives; the functions below are what they do, and
//! what the tests check on a computer against a sealed store.

use std::io;
use std::path::Path;

/// Whether `path` lies inside one of the profile's four folders (or a store
/// mounted in this process, a test's): the only places the door reaches.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn reachable(path: &Path) -> bool {
    path.is_absolute() && crate::files::inside_sioul(path) && !path.components().any(|c| matches!(c, std::path::Component::ParentDir))
}

fn refused(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("{}: outside Sioul's folders", path.display()))
}

/// A file of Sioul's, whole: `Ok(None)` when there is none.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    if !reachable(path) {
        return Err(refused(path));
    }
    match crate::files::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether `path` lies inside one of `folders` (absolute, no `..`): what a
/// read alone may reach.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn inside(folders: &sioul_core::sealed::Folders, path: &Path) -> bool {
    path.is_absolute()
        && !path.components().any(|c| matches!(c, std::path::Component::ParentDir))
        && [&folders.config, &folders.data, &folders.state, &folders.cache].iter().any(|root| path.starts_with(root))
}

/// A file of Sioul's read alone, for a phone's USB diagnosis (`UsbFiles.java`,
/// `?through=vault`; review 17 R17-2): in a process where nothing of Sioul's
/// start ran (no security key listened for, no putting back in clear
/// finished, no store kept for the process), and writing nothing. A sealed
/// profile's store is opened for this read alone with the key `key` gives
/// (the keyring's, read quietly), and dropped after it, so that a store put
/// back in clear since is never read stale; a profile in clear is read from
/// the disk. `Ok(None)` when there is no such file.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn read_alone(folders: &sioul_core::sealed::Folders, path: &Path, key: impl FnOnce(&sioul_core::sealed::Folders) -> Result<sioul_core::sealed::RootKey, String>) -> io::Result<Option<Vec<u8>>> {
    if !inside(folders, path) {
        return Err(refused(path));
    }
    let sealed = sioul_core::sealed::Store::id(folders).map_err(|e| io::Error::other(e.to_string()))?.is_some();
    let read = if sealed {
        let key = key(folders).map_err(|why| io::Error::new(io::ErrorKind::PermissionDenied, format!("the store's key is not had: {why}")))?;
        let store = std::sync::Arc::new(sioul_core::sealed::Store::open(folders, &key, sioul_core::sealed::Options::for_profile("usb")).map_err(|e| io::Error::other(e.to_string()))?);
        sioul_core::sealed::files::read_with(&store, path)
    } else {
        // In clear: the door leaves it to the system's file, as its own reads do (check-store-door).
        crate::files::read(path)
    };
    match read {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// What does not work and needs fixing (docs/issues.md), whole, for a phone's
/// USB diagnosis (`UsbFiles.java`, `/issues` and `/issues.json`): the list of
/// Settings ▸ Problems, in plain text or as the agents' tool gives it. Read
/// as `read_alone` reads a file, nothing written; a sealed profile's store is
/// reached by its paths for this read alone, and let go after it. `Err` when
/// its key is not had: never an empty list in its place.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn issues_alone(folders: &sioul_core::sealed::Folders, json: bool, key: impl FnOnce(&sioul_core::sealed::Folders) -> Result<sioul_core::sealed::RootKey, String>) -> io::Result<Vec<u8>> {
    let sealed = sioul_core::sealed::Store::id(folders).map_err(|e| io::Error::other(e.to_string()))?.is_some();
    let _mounted = if sealed {
        let key = key(folders).map_err(|why| io::Error::new(io::ErrorKind::PermissionDenied, format!("the store's key is not had: {why}")))?;
        let store = sioul_core::sealed::Store::open(folders, &key, sioul_core::sealed::Options::for_profile("usb")).map_err(|e| io::Error::other(e.to_string()))?;
        Some(sioul_core::sealed::files::mount(std::sync::Arc::new(store)))
    } else {
        None
    };
    let config = sioul_core::config::Config::load(&folders.config.join("config.toml")).unwrap_or_default();
    let tr = sioul_core::i18n::Translator::new(&config.language.clone().unwrap_or_else(|| "en".to_string()));
    let now = jiff::Timestamp::now().as_second();
    let lists = sioul_sync::issues::lists(&folders.state, &config, "all", now).map_err(io::Error::other)?;
    let open = |issue: &sioul_core::issues::Issue| issue.state != sioul_core::issues::State::Closed;
    Ok(if json { format!("{}\n", sioul_sync::issues::json(&tr, &lists, open)) } else { sioul_sync::issues::text(&tr, &lists, open) }.into_bytes())
}

/// A file of Sioul's written whole, as Sioul writes its own (beside, then in
/// place; in a store one sealed write): a reader finds the old content or the
/// new, never half.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if !reachable(path) {
        return Err(refused(path));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let beside = path.with_file_name(format!(".{name}.door"));
    crate::files::write_whole(path, &beside, bytes)
}

/// The bytes read, as one boxed slice for Java, no copy of them left
/// unwiped (review 18 R18-9): `into_boxed_slice` reallocates, and frees the
/// first buffer unwiped, when the vector holds more room than bytes; then
/// they are copied and the vector wiped.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn handed(mut read: Vec<u8>) -> Box<[u8]> {
    if read.capacity() == read.len() {
        return read.into_boxed_slice();
    }
    let boxed: Box<[u8]> = Box::from(&read[..]);
    zeroize::Zeroize::zeroize(&mut read);
    boxed
}

#[cfg(target_os = "android")]
mod android {
    use std::ffi::{CStr, c_char};
    use std::path::Path;

    fn path_of(path: *const c_char) -> Option<std::path::PathBuf> {
        if path.is_null() {
            return None;
        }
        // SAFETY: the caller gives a zero-terminated text valid for the call.
        let text = unsafe { CStr::from_ptr(path) }.to_str().ok()?;
        Some(Path::new(text).to_path_buf())
    }

    /// A file of Sioul's read for Java: 0 and the bytes (`*bytes`, `*len`,
    /// given back to `sioul_android_bytes_free`), 1 when there is none, 2 when
    /// it could not be read (refused, not open yet, damaged): Java then keeps
    /// what it had.
    ///
    /// # Safety
    /// `path` is a zero-terminated text valid for the call; `bytes` and `len`
    /// point to writable places.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sioul_android_read(path: *const c_char, bytes: *mut *mut u8, len: *mut usize) -> i32 {
        if bytes.is_null() || len.is_null() {
            return 2;
        }
        let Some(path) = path_of(path) else { return 2 };
        match super::read(&path) {
            Ok(Some(read)) => {
                let boxed = super::handed(read);
                // SAFETY: both point to writable places, as the caller promises.
                unsafe {
                    *len = boxed.len();
                    *bytes = Box::into_raw(boxed).cast::<u8>();
                }
                0
            }
            Ok(None) => 1,
            Err(e) => {
                eprintln!("sioul: Java's door: {e}");
                2
            }
        }
    }

    /// What a read alone needs (`sioul_android_read_alone`, review 17 R17-2), in a
    /// process where Sioul's start never runs (the USB provider's `:files`): the
    /// keyring reached through Java, to read the store's key quietly, and nothing
    /// else: no security key listened for, no putting back in clear finished, no
    /// store opened for the process. Called once by android/main.cpp.
    ///
    /// # Safety
    /// `vm` is the process's JavaVM and `context` a global reference to the
    /// application's Context, never released; called once.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sioul_android_init_reader(vm: *mut std::ffi::c_void, context: *mut std::ffi::c_void) -> bool {
        // A panic here: its words cleared before any log, as in Sioul's other processes.
        sioul_core::crashlog::hook_panics_said();
        // SAFETY: as the caller promises.
        // Tried again at the next read when it fails (review 18 R18-9): main.cpp keeps only a success.
        match unsafe { sioul_sync::android::init_for_a_read(vm, context) } {
            Ok(()) => true,
            Err(e) => {
                eprintln!("Sioul: Android's keyring is not available to read through the store (tried again at the next read): {e}");
                false
            }
        }
    }

    /// A file of Sioul's read alone for Java's USB diagnosis (`super::read_alone`):
    /// the same answers as `sioul_android_read`.
    ///
    /// # Safety
    /// As `sioul_android_read`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sioul_android_read_alone(path: *const c_char, bytes: *mut *mut u8, len: *mut usize) -> i32 {
        if bytes.is_null() || len.is_null() {
            return 2;
        }
        let Some(path) = path_of(path) else { return 2 };
        let folders = sioul_core::sealed::Folders::of_profile();
        match super::read_alone(&folders, &path, |folders| sioul_sync::storekey::root_key(folders).map_err(|e| format!("{e:?}"))) {
            Ok(Some(read)) => {
                let boxed = super::handed(read);
                // SAFETY: both point to writable places, as the caller promises.
                unsafe {
                    *len = boxed.len();
                    *bytes = Box::into_raw(boxed).cast::<u8>();
                }
                0
            }
            Ok(None) => 1,
            Err(e) => {
                eprintln!("sioul: a read through the store over USB: {e}");
                2
            }
        }
    }

    /// What does not work, for Java's USB diagnosis (`super::issues_alone`): 0
    /// and the bytes, 2 when the store is closed or could not be read.
    ///
    /// # Safety
    /// `bytes` and `len` point to writable places.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sioul_android_issues_alone(json: bool, bytes: *mut *mut u8, len: *mut usize) -> i32 {
        if bytes.is_null() || len.is_null() {
            return 2;
        }
        let folders = sioul_core::sealed::Folders::of_profile();
        match super::issues_alone(&folders, json, |folders| sioul_sync::storekey::root_key(folders).map_err(|e| format!("{e:?}"))) {
            Ok(read) => {
                let boxed = super::handed(read);
                // SAFETY: both point to writable places, as the caller promises.
                unsafe {
                    *len = boxed.len();
                    *bytes = Box::into_raw(boxed).cast::<u8>();
                }
                0
            }
            Err(e) => {
                eprintln!("sioul: the problems read over USB: {e}");
                2
            }
        }
    }

    /// Bytes `sioul_android_read` gave, wiped and let go.
    ///
    /// # Safety
    /// `bytes` and `len` are what `sioul_android_read` gave, given back once.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sioul_android_bytes_free(bytes: *mut u8, len: usize) {
        if bytes.is_null() {
            return;
        }
        // SAFETY: made by `Box::into_raw` of a boxed slice of `len` bytes, given back once.
        let mut boxed = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(bytes, len)) };
        zeroize::Zeroize::zeroize(&mut boxed[..]);
    }

    /// A file of Sioul's written whole for Java: whether it was.
    ///
    /// # Safety
    /// `path` is a zero-terminated text valid for the call; `bytes` points to
    /// `len` readable bytes (or is null when `len` is 0).
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn sioul_android_write(path: *const c_char, bytes: *const u8, len: usize) -> bool {
        let Some(path) = path_of(path) else { return false };
        let content: &[u8] = if len == 0 || bytes.is_null() {
            &[]
        } else {
            // SAFETY: `len` readable bytes, as the caller promises.
            unsafe { std::slice::from_raw_parts(bytes, len) }
        };
        match super::write(&path, content) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("sioul: Java's door: {e}");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Review 18 R18-9: the bytes handed to Java are the bytes read, whether
    /// the vector held more room or not; the vector with room is wiped.
    #[test]
    fn the_bytes_handed_are_the_bytes_read_and_no_copy_is_left_unwiped() {
        let mut roomy = Vec::with_capacity(64);
        roomy.extend_from_slice(b"secret");
        assert_eq!(&*handed(roomy), b"secret");
        assert_eq!(&*handed(b"exact".to_vec().into_boxed_slice().into_vec()), b"exact");
        let source = include_str!("door.rs");
        let android = &source[source.find("mod android {").unwrap()..];
        assert!(!android.contains(&["read.into_boxed_", "slice()"].concat()), "every read handed through `handed`");
    }

    use super::*;
    use sioul_core::sealed::{Folders, Options, RootKey, Store};

    /// A stand-in profile's four folders, sealed under the tests' key and mounted here.
    fn sealed(name: &str) -> (std::path::PathBuf, sioul_core::sealed::files::Mounted) {
        let base = std::env::temp_dir().join(format!("sioul-door-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folders = Folders { config: base.join("config"), data: base.join("data"), state: base.join("state"), cache: base.join("cache") };
        for f in [&folders.config, &folders.data, &folders.state, &folders.cache] {
            std::fs::create_dir_all(f).unwrap();
        }
        let store = Store::create_with(&folders, &sioul_core::sealed::new_id(), &RootKey::from_bytes([7u8; 32]), Options::for_profile("test")).unwrap();
        let mounted = sioul_core::sealed::files::mount(std::sync::Arc::new(store));
        (base, mounted)
    }

    #[test]
    fn java_reads_and_writes_a_sealed_file_through_the_door() {
        let (base, _mounted) = sealed("rw");
        let asked = base.join("state/texts/asked.json");
        assert_eq!(read(&asked).unwrap(), None, "none yet: Java keeps what it had");
        write(&asked, br#"{"given":3,"of":4}"#).unwrap();
        assert_eq!(read(&asked).unwrap().as_deref(), Some(&br#"{"given":3,"of":4}"#[..]));
        // Sealed on the disk: no file by that name, no byte of it in clear anywhere under the folders.
        assert!(!asked.exists(), "the name is opaque on the disk");
        let mut clear = Vec::new();
        for entry in walk(&base) {
            if std::fs::read(&entry).is_ok_and(|b| b.windows(7).any(|w| w == b"\"given\"")) {
                clear.push(entry);
            }
        }
        assert!(clear.is_empty(), "nothing in clear: {clear:?}");
        // Written again whole: the new content, never half.
        write(&asked, b"{}").unwrap();
        assert_eq!(read(&asked).unwrap().as_deref(), Some(&b"{}"[..]));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_door_reaches_nothing_outside_sioul_s_folders() {
        let (base, _mounted) = sealed("out");
        for path in [base.join("dose-alarms.json"), base.join("state/../dose-alarms.json"), std::path::PathBuf::from("state/texts/asked.json"), std::path::PathBuf::from("/etc/hostname")] {
            assert_eq!(read(&path).map_err(|e| e.kind()), Err(io::ErrorKind::PermissionDenied), "{}", path.display());
            assert_eq!(write(&path, b"x").map_err(|e| e.kind()), Err(io::ErrorKind::PermissionDenied), "{}", path.display());
        }
        assert!(!base.join("dose-alarms.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Review 17 R17-2: a read alone opens the store for itself, with nothing
    /// mounted in the process, and reads what Sioul wrote sealed; a store put
    /// back in clear is read from the disk at the next read, never stale; a
    /// path outside the four folders is refused; a key that is not had says so.
    #[test]
    fn a_read_alone_opens_the_store_for_itself_and_is_never_stale() {
        let base = std::env::temp_dir().join(format!("sioul-door-alone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folders = Folders::under(&base);
        for f in [&folders.config, &folders.data, &folders.state, &folders.cache] {
            std::fs::create_dir_all(f).unwrap();
        }
        let key = || RootKey::from_bytes([7u8; 32]);
        let settings = folders.config.join("config.toml");
        {
            let store = Store::create_with(&folders, &sioul_core::sealed::new_id(), &key(), Options::for_profile("test")).unwrap();
            let _mounted = sioul_core::sealed::files::mount(std::sync::Arc::new(store));
            write(&settings, b"language = \"fr\"\n").unwrap();
        }
        // Unmounted: nothing of the store is held by this process any more.
        assert!(!settings.exists(), "sealed on the disk");
        assert_eq!(read_alone(&folders, &settings, |_| Ok(key())).unwrap().as_deref(), Some(&b"language = \"fr\"\n"[..]));
        assert_eq!(read_alone(&folders, &folders.state.join("none.json"), |_| Ok(key())).unwrap(), None);
        let refused = read_alone(&folders, &folders.config.join("config.toml"), |_| Err("locked".to_string())).unwrap_err();
        assert!(refused.to_string().contains("locked"), "{refused}");
        for outside in [base.join("dose-alarms.json"), folders.config.join("../../dose-alarms.json"), std::path::PathBuf::from("config.toml")] {
            assert_eq!(read_alone(&folders, &outside, |_| Ok(key())).map_err(|e| e.kind()), Err(io::ErrorKind::PermissionDenied), "{}", outside.display());
        }
        // Put back in clear (no store any more): the next read reads the disk.
        let _ = std::fs::remove_dir_all(&base);
        for f in [&folders.config, &folders.data, &folders.state, &folders.cache] {
            std::fs::create_dir_all(f).unwrap();
        }
        std::fs::write(&settings, b"language = \"en\"\n").unwrap();
        assert_eq!(read_alone(&folders, &settings, |_| panic!("no key asked in clear")).unwrap().as_deref(), Some(&b"language = \"en\"\n"[..]));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The problems read over USB come from the sealed store, opened for the
    /// read alone; a key that is not had is refused, never an empty list; in
    /// clear on the disk, not a word of them.
    #[test]
    fn the_problems_are_read_from_the_sealed_store_or_said_closed() {
        use sioul_core::issues::{Issues, List, Part, Report};
        let base = std::env::temp_dir().join(format!("sioul-door-issues-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folders = Folders::under(&base);
        for f in [&folders.config, &folders.data, &folders.state, &folders.cache] {
            std::fs::create_dir_all(f).unwrap();
        }
        let key = || RootKey::from_bytes([7u8; 32]);
        {
            let store = Store::create_with(&folders, &sioul_core::sealed::new_id(), &key(), Options::for_profile("test")).unwrap();
            let _mounted = sioul_core::sealed::files::mount(std::sync::Arc::new(store));
            let issues = Issues::begin(&List::path(&folders.state), "window");
            issues.failed(Report { part: Part::Mail, code: "sync-error-login".into(), op: "fetch".into(), account: "home".into(), host: "imap.example.org:993".into(), words: "Invalid credentials".into(), ..Report::default() });
            assert!(issues.close(), "{:?}", issues.unsaved());
        }
        let text = String::from_utf8(issues_alone(&folders, false, |_| Ok(key())).unwrap()).unwrap();
        assert!(text.contains("imap.example.org:993") && text.contains("Invalid credentials"), "{text}");
        let json: serde_json::Value = serde_json::from_slice(&issues_alone(&folders, true, |_| Ok(key())).unwrap()).unwrap();
        assert_eq!(json["issues"][0]["scope"]["account"], "home", "{json}");
        let closed = issues_alone(&folders, false, |_| Err("locked".to_string())).unwrap_err();
        assert!(closed.to_string().contains("locked"), "{closed}");
        assert!(walk(&base).iter().all(|f| !std::fs::read(f).unwrap_or_default().windows(12).any(|w| w == b"example.org:")), "nothing in clear on the disk");
        let _ = std::fs::remove_dir_all(&base);
    }

    fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    out.extend(walk(&path));
                } else {
                    out.push(path);
                }
            }
        }
        out
    }
}
