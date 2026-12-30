// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A copy in clear of what Sioul keeps on this device (docs/store.md, "The
//! export"): every file written out under a folder the person chooses, in
//! the layout Sioul has always used, each in its standard format. One rule
//! for the command line (`sioul store export`) and the window (Settings ▸
//! the store's page, "A copy in clear"):
//!
//! - the folder is empty and lies outside Sioul's four folders;
//! - a client's file goes only when asked (`--clients`, or the box ticked);
//! - the copy of an OpenPGP key's passphrase a sealed profile keeps beside
//!   the key never goes, so that a key and what opens it are never in clear
//!   side by side (the key itself goes, still encrypted);
//! - health and the person's own keys go (it is their copy);
//! - a file that does not open is counted and skipped.

use super::{Folders, LogicalPath, Store};
use std::path::Path;

/// What a copy in clear wrote and left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exported {
    /// Files written in clear.
    pub written: usize,
    /// Clients' files left out (the box not ticked).
    pub clients_left: usize,
    /// Copies of keys' passphrases left out (always).
    pub passphrases_left: usize,
    /// Files that did not open, skipped (`sioul store check` names them).
    pub damaged: Vec<String>,
}

/// Why a folder cannot take the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// Inside Sioul's own folders, or holding one of them.
    Inside,
    /// It holds files already.
    NotEmpty,
}

/// Whether a path holds a client's bytes, wherever they live: the clients'
/// files (`data/clients/`), this device's notes about them (`state/clients/`),
/// and anything of the sharing's that keeps a copy of one, its earlier
/// versions above all (`state/share/history/clients/files/clients/…`): any
/// part named `clients` below `state/share/`. Each is written out, printed or
/// listed only when asked (the review of the finish, 1).
///
/// A copy set aside keeps its rule: what a start sets aside lies at
/// `data/set-aside/<day>/<its logical path>` (`sealed::moving`), so the rule
/// reads what follows the day, as many times as it is nested (the re-review, R4).
pub fn holds_client_bytes(path: &LogicalPath) -> bool {
    let mut text = path.as_str();
    while let Some(rest) = text.strip_prefix("data/set-aside/") {
        let Some((_, below)) = rest.split_once('/') else { return false };
        text = below;
    }
    let within = |folder: &str| text == folder || text.starts_with(&format!("{folder}/"));
    within("data/clients") || within("state/clients") || (within("state/share") && text.split('/').any(|part| part == "clients"))
}

/// The copy of an OpenPGP key's passphrase that a sealed profile keeps beside
/// the key (`pgp::keep_passphrase_copy`), in `pgp/own/` or set aside with its
/// key in `pgp/removed/`, or an S/MIME key's (`smime-own/`): never written out, the key itself going still
/// encrypted (review of batch-12-04c, S1).
pub fn passphrase_copy(path: &LogicalPath) -> bool {
    let text = path.as_str();
    (text.contains("/pgp/own/") || text.contains("/pgp/removed/") || text.contains("/smime-own/")) && text.ends_with(".passphrase")
}

/// Whether `to` may take a copy in clear: empty (or not there yet), and
/// outside the profile's four folders, none of them inside it.
pub fn check_folder(profile: &Folders, to: &Path) -> Result<(), Refused> {
    let to = super::files::normal(to);
    if [&profile.config, &profile.data, &profile.state, &profile.cache].iter().map(|f| super::files::normal(f)).any(|f| to.starts_with(&f) || f.starts_with(&to)) {
        return Err(Refused::Inside);
    }
    if std::fs::read_dir(&to).is_ok_and(|mut d| d.next().is_some()) {
        return Err(Refused::NotEmpty);
    }
    Ok(())
}

/// Every file of the profile's `store` written in clear under `to` (checked
/// first: `check_folder`), clients' files only with `clients`, the keys'
/// passphrases never; `progress` told (done, of) as it goes.
pub fn export_profile(store: &Store, to: &Path, clients: bool, progress: &dyn Fn(usize, usize)) -> Result<Exported, String> {
    check_folder(store.profile(), to).map_err(|refused| match refused {
        Refused::Inside => "the folder lies inside Sioul's own folders".to_string(),
        Refused::NotEmpty => "the folder is not empty".to_string(),
    })?;
    let clients_left = std::cell::Cell::new(0usize);
    let passphrases_left = std::cell::Cell::new(0usize);
    let keep = |path: &LogicalPath| {
        if passphrase_copy(path) {
            passphrases_left.set(passphrases_left.get() + 1);
            return false;
        }
        if !clients && holds_client_bytes(path) {
            clients_left.set(clients_left.get() + 1);
            return false;
        }
        true
    };
    let (written, damaged) = super::files::export_told(store, to, &keep, progress).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(Exported { written, clients_left: clients_left.get(), passphrases_left: passphrases_left.get(), damaged })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sealed::{How, Options, RootKey};

    fn scratch(name: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!("sioul-export-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    /// A copy in clear into a folder the person chose: each file at its
    /// path, in clear; clients' files only when asked; a key's passphrase
    /// never; each left out counted; the progress told to the end; a folder
    /// not empty, or inside Sioul's, refused before anything is written.
    #[test]
    fn a_copy_in_clear_goes_to_a_chosen_folder_with_its_counts() {
        let base = scratch("chosen");
        let folders = Folders::under(&base.join("profile"));
        let store = Store::create(&folders, &RootKey::from_bytes([21u8; 32]), Options::default()).unwrap();
        let put = |path: &str, bytes: &[u8]| store.write(&LogicalPath::new(path).unwrap(), bytes, How::default()).unwrap();
        put("config/config.toml", b"language = \"fr\"\n");
        put("data/calendars/home/1.ics", b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n");
        put("data/clients/c1/client.md", b"# A client\n");
        put("state/share/history/clients/files/clients/c1/client.md", b"# A client, before\n");
        put("data/pgp/own/ABCD.asc", b"-----BEGIN PGP PRIVATE KEY BLOCK-----\n");
        put("data/pgp/own/ABCD.passphrase", b"secret words");
        let to = base.join("copy");
        let told = std::cell::RefCell::new(Vec::new());
        let done = export_profile(&store, &to, false, &|d, of| told.borrow_mut().push((d, of))).unwrap();
        assert_eq!(done, Exported { written: 3, clients_left: 2, passphrases_left: 1, damaged: Vec::new() });
        assert_eq!(std::fs::read(to.join("config/config.toml")).unwrap(), b"language = \"fr\"\n", "in clear, at its path");
        assert!(to.join("data/calendars/home/1.ics").is_file() && to.join("data/pgp/own/ABCD.asc").is_file());
        assert!(!to.join("data/clients").exists() && !to.join("data/pgp/own/ABCD.passphrase").exists());
        assert_eq!(told.borrow().last(), Some(&(6, 6)), "the progress told to the end");
        // The folder now holds files: refused, nothing more written.
        assert_eq!(check_folder(&folders, &to), Err(Refused::NotEmpty));
        assert!(export_profile(&store, &to, true, &|_, _| {}).is_err());
        assert_eq!(check_folder(&folders, &folders.data.join("copy")), Err(Refused::Inside));
        assert_eq!(check_folder(&folders, &base), Err(Refused::Inside), "a folder holding Sioul's own");
        // Clients' files when asked; the passphrase still never.
        let with_clients = export_profile(&store, &base.join("copy-clients"), true, &|_, _| {}).unwrap();
        assert_eq!((with_clients.written, with_clients.clients_left, with_clients.passphrases_left), (5, 0, 1));
        assert!(base.join("copy-clients/data/clients/c1/client.md").is_file());
        drop(store);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn clients_bytes_are_found_wherever_they_live() {
        let is = |p: &str| holds_client_bytes(&LogicalPath::new(p).unwrap());
        assert!(is("data/clients/c1/client.md") && is("state/clients/c1.toml") && is("state/share/history/clients/x"));
        assert!(is("data/set-aside/2026-12-09/data/clients/c1/client.md"), "set aside, the same rule");
        assert!(!is("data/records/a.toml") && !is("state/share/history/notes/x"));
        assert!(passphrase_copy(&LogicalPath::new("data/pgp/removed/AB.passphrase").unwrap()));
        assert!(!passphrase_copy(&LogicalPath::new("data/pgp/own/AB.asc").unwrap()));
        for (path, copy) in [("data/smime-own/AB.passphrase", true), ("data/smime-own/removed/AB.passphrase", true), ("data/smime-own/AB.toml", false)] {
            assert_eq!(passphrase_copy(&LogicalPath::new(path).unwrap()), copy, "{path}");
        }
    }
}
