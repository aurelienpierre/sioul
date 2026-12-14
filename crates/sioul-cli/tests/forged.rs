// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! `sioul forged`, run by the real program (docs/porch.md, "Forged mail"):
//! what a scan finds and what it writes, with and without `--move`, in a
//! home made for the test (its XDG folders and HOME there, each marked a
//! stand-in), an account of invented addresses on reserved domains (RFC
//! 2606) whose mail lies in its Maildir as a sync leaves it, and its folders
//! as its server last listed them. No server is reached, no keyring opened
//! (`sioul-sync`'s feature `no-keyring` in tests): what would need one fails
//! and says so.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const FOLDERS: [(&str, &str); 5] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"), ("HOME", "home")];

/// The folder a forged-mail test chooses, as its server names it.
const CHOSEN: &str = "INBOX.Usurpations";

/// A home, taken away with everything in it once the test ends.
struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A home with the account "home" (owner@example.org on an invented
/// server), whose folder for forged mail is `chosen`, and the identity
/// "Exemple" in its words, writing from exemple.example; its folders as last
/// listed: the inbox, the archive, Junk, "Usurpations" (for forged mail when
/// chosen) and "Club".
fn home(name: &str, chosen: Option<&str>) -> Home {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("sioul-forged-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (_, folder) in FOLDERS {
        std::fs::create_dir_all(root.join(folder)).unwrap();
        std::fs::write(root.join(folder).join(".sioul-stand-in"), "A folder made for Sioul's tests.").unwrap();
    }
    let maildir = root.join("mail/home");
    std::fs::create_dir_all(&maildir).unwrap();
    let chosen_line = chosen.map(|f| format!("forged_folder = \"{f}\"\n")).unwrap_or_default();
    let config = format!(
        "language = \"en\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"owner@example.org\"\nhost = \"imap.example.invalid\"\nmaildir = \"{}\"\n{chosen_line}\n[words]\nlanguages = [\"fr\"]\ncountries = []\n\n[words.brands.brands]\nadd = {{ Exemple = [\"exemple.example\"] }}\n",
        maildir.display().to_string().replace('\\', "\\\\")
    );
    std::fs::create_dir_all(root.join("config/sioul")).unwrap();
    std::fs::write(root.join("config/sioul/config.toml"), config).unwrap();
    let role = |name: &str| if chosen == Some(name) { "forged" } else { "other" };
    let folders = format!(
        "[[folder]]\nname = \"INBOX\"\ndisplay = \"INBOX\"\nrole = \"inbox\"\nlocal = \"\"\n\n[[folder]]\nname = \"INBOX.Archive\"\ndisplay = \"Archive\"\nrole = \"archive\"\nlocal = \".Archive\"\n\n[[folder]]\nname = \"INBOX.Junk\"\ndisplay = \"Junk\"\nrole = \"junk\"\nlocal = \".Junk\"\n\n[[folder]]\nname = \"INBOX.Usurpations\"\ndisplay = \"Usurpations\"\nrole = \"{}\"\nlocal = \".Usurpations\"\n\n[[folder]]\nname = \"INBOX.Club\"\ndisplay = \"Club\"\nrole = \"{}\"\nlocal = \".Club\"\n",
        role("INBOX.Usurpations"),
        role("INBOX.Club")
    );
    std::fs::create_dir_all(root.join("state/sioul/sync")).unwrap();
    std::fs::write(root.join("state/sioul/sync/home.folders.toml"), folders).unwrap();
    Home(root)
}

/// A message that borrows the identity "Exemple" (its subject's tag) from
/// web.example, stored in the folder `local` ("" for the inbox) as a sync
/// stores it, its UIDVALIDITY and UID in its name. Returns its file.
fn store_forged(root: &Path, local: &str, validity: u32, uid: u32, id: &str) -> PathBuf {
    store(root, local, validity, uid, &format!("From: service client <client@web.example>\r\nMessage-ID: <{id}>\r\nSubject: [SAS-EXEMPLE] Votre domaine expire\r\n\r\nRenouvelez votre abonnement.\r\n"))
}

fn store(root: &Path, local: &str, validity: u32, uid: u32, text: &str) -> PathBuf {
    let folder = root.join("mail/home").join(local);
    for sub in ["cur", "new", "tmp"] {
        std::fs::create_dir_all(folder.join(sub)).unwrap();
    }
    let file = folder.join("new").join(format!("1791360000.U{validity}-{uid}.sioul"));
    std::fs::write(&file, text).unwrap();
    file
}

/// Moves into the folder for forged mail, as another device's log of moves keeps them (`ForgedMove`).
fn moved_before(root: &Path, ids: &[&str]) {
    let log = root.join("state/sioul/spam/moved");
    std::fs::create_dir_all(&log).unwrap();
    let lines: String = ids.iter().map(|id| format!("{{\"at\":1791360100,\"account\":\"home\",\"folder\":\"INBOX\",\"message_id\":\"{id}\",\"forged\":\"{CHOSEN}\"}}\n")).collect();
    std::fs::write(log.join("other-device.jsonl"), lines).unwrap();
}

/// Every line of every device's label log in the home.
fn labels(root: &Path) -> String {
    let folder = root.join("state/sioul/spam/labels");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).collect();
    files.sort();
    files.iter().map(|f| std::fs::read_to_string(f).unwrap_or_default()).collect()
}

/// The program, in the home: no session bus (no keyring reached).
fn sioul(root: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sioul"));
    command.arg("--config").arg(root.join("config/sioul/config.toml")).args(["--language", "en"]).args(args);
    for (variable, folder) in FOLDERS {
        command.env(variable, root.join(folder));
    }
    command.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}", root.join("no-bus").display()));
    command.env_remove("XDG_RUNTIME_DIR").env_remove("SIOUL_TEST_STORE_KEY");
    command.stdin(Stdio::null()).output().unwrap()
}

fn said(output: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

/// A copy found outside the folder of a message moved before, on any
/// device, is no word of yours (review of the second build, SF1): a second
/// copy of a moved fake come into the inbox while the first lies in the
/// folder, a fake kept in the archive, what `sioul forged undo` put back.
/// `scan --move` moves none of them again and writes nothing of them: they
/// stay forged, marked where they are.
#[test]
fn a_copy_found_again_is_never_your_word() {
    let home = home("copy", Some(CHOSEN));
    let root = &home.0;
    store_forged(root, "", 1, 1, "x@web.example");
    store_forged(root, ".Usurpations", 2, 1, "x@web.example");
    store_forged(root, ".Archive", 3, 1, "kept@web.example");
    store_forged(root, "", 1, 2, "undone@web.example");
    moved_before(root, &["x@web.example", "kept@web.example", "undone@web.example"]);
    let scan = sioul(root, &["forged", "scan", "--move"]);
    assert!(scan.status.success(), "{}", said(&scan));
    assert!(said(&scan).contains("no forged message"), "{}", said(&scan));
    assert_eq!(labels(root), "", "no word written");
}
