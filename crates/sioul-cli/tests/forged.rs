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
        "language = \"en\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"owner@example.org\"\nhost = \"imap.example.invalid\"\nmaildir = \"{}\"\ntrusted_authserv_ids = [\"mx.example.org\"]\n{chosen_line}\n[words]\nlanguages = [\"fr\"]\ncountries = []\n\n[words.brands.brands]\nadd = {{ Exemple = [\"exemple.example\"] }}\n",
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
    assert!(said(&scan).contains("no forged message to move"), "{}", said(&scan));
    assert_eq!(labels(root), "", "no word written");
}

/// Where this device keeps its forged moves, for `sioul forged undo`.
fn moves_kept(root: &Path) -> PathBuf {
    root.join("state/sioul/forged/moved.jsonl")
}

/// The configuration as written now.
fn config(root: &Path) -> String {
    std::fs::read_to_string(root.join("config/sioul/config.toml")).unwrap()
}

/// What a scan without --move says and does (review of the second build,
/// SF7): what would move, with its line (borrowed identity, where it comes
/// from, its folder) and where it would go; never a message whose domain's
/// check alone failed, nor Junk's, nor a friend's; nothing moved, noted or
/// said in the person's name.
#[test]
fn a_dry_run_says_what_would_move_and_changes_nothing() {
    let home = home("dry", Some(CHOSEN));
    let root = &home.0;
    store_forged(root, "", 1, 1, "fake@web.example");
    store_forged(root, ".Junk", 4, 1, "junk@web.example");
    store(root, "", 1, 2, "Authentication-Results: mx.example.org; dmarc=fail (p=reject) header.from=atelier.example\r\nFrom: Atelier <news@atelier.example>\r\nMessage-ID: <dmarc@atelier.example>\r\nSubject: Nouvelles\r\n\r\nx\r\n");
    store(root, "", 1, 3, "From: Jeanne <jeanne@friend.example>\r\nMessage-ID: <hello@friend.example>\r\nSubject: Dimanche\r\n\r\nx\r\n");
    let scan = sioul(root, &["forged", "scan"]);
    let out = said(&scan);
    assert!(scan.status.success(), "{out}");
    assert!(out.contains("one forged message to move"), "the borrowed identity alone: {out}");
    // A domain's check alone, on a domain that is no known identity's, is « Non confirmé », never forged (16 December 2026).
    assert!(!out.contains("One more is forged"), "the domain's check alone: {out}");
    assert!(out.contains("says it is Exemple; comes from web.example") && out.contains("INBOX"), "{out}");
    assert!(out.contains("With --move, these would go into “INBOX.Usurpations”."), "{out}");
    assert!(!out.contains("atelier.example") && !out.contains("friend.example"), "{out}");
    assert!(!moves_kept(root).exists() && !root.join("state/sioul/spam/moved").exists(), "nothing noted");
    assert_eq!(labels(root), "", "nothing said");
}

/// No folder chosen: `scan --move` says how to choose one and moves
/// nothing, asking no server nor keyring.
#[test]
fn with_no_folder_chosen_nothing_moves() {
    let home = home("none", None);
    let root = &home.0;
    store_forged(root, "", 1, 1, "fake@web.example");
    let scan = sioul(root, &["forged", "scan", "--move"]);
    let out = said(&scan);
    assert!(scan.status.success(), "{out}");
    assert!(out.contains("one forged message to move") && out.contains("No folder is chosen for forged mail on this account") && out.contains("sioul forged folder home"), "{out}");
    assert!(!moves_kept(root).exists(), "nothing noted");
    assert_eq!(labels(root), "");
}

/// A move that cannot reach the server (here, no keyring) fails and says
/// so, noting no move, here nor for the other devices, and no word.
#[test]
fn a_move_that_cannot_happen_notes_nothing() {
    let home = home("unmoved", Some(CHOSEN));
    let root = &home.0;
    store_forged(root, "", 1, 1, "fake@web.example");
    let scan = sioul(root, &["forged", "scan", "--move"]);
    assert!(!scan.status.success(), "{}", said(&scan));
    assert!(!moves_kept(root).exists(), "nothing kept for undo");
    assert!(!root.join("state/sioul/spam/moved").exists(), "nothing noted for the other devices");
    assert_eq!(labels(root), "");
}

/// `sioul forged undo`: nothing kept, nothing to do; a move kept whose
/// message has not come here yet is said, and kept for later.
#[test]
fn undo_moves_back_only_what_it_finds() {
    let home = home("undo", Some(CHOSEN));
    let root = &home.0;
    let none = sioul(root, &["forged", "undo"]);
    assert!(none.status.success() && said(&none).contains("Nothing to move back."), "{}", said(&none));
    std::fs::create_dir_all(moves_kept(root).parent().unwrap()).unwrap();
    let file = root.join("mail/home/.Usurpations/cur/1791360000.U2-9.sioul");
    let kept = format!("{{\"at\":1791360100,\"account\":\"home\",\"from\":\"INBOX\",\"message_id\":\"later@web.example\",\"file\":{},\"scan\":true}}\n", serde_json::to_string(&file).unwrap());
    std::fs::write(moves_kept(root), &kept).unwrap();
    let undo = sioul(root, &["forged", "undo"]);
    let out = said(&undo);
    assert!(!undo.status.success(), "{out}");
    assert!(out.contains("not on this device yet") && out.contains("Nothing was moved back."), "{out}");
    assert!(std::fs::read_to_string(moves_kept(root)).unwrap().contains("later@web.example"), "kept for later");
}

/// `sioul forged folder`, as the window chooses (review of the second
/// build, SF7): the folders that could hold forged mail; one chosen by
/// either name, written in the account's settings and marked at once; never
/// a folder with another purpose; a name that would be Junk refused before
/// anything is made; a name typed that the server has, used.
#[test]
fn the_folder_is_chosen_and_never_made_to_be_refused() {
    let home = home("folder", None);
    let root = &home.0;
    let listed = sioul(root, &["forged", "folder", "home"]);
    let out = said(&listed);
    assert!(listed.status.success() && out.contains("No folder is chosen for forged mail yet"), "{out}");
    assert!(out.contains("  Usurpations") && out.contains("  Club") && !out.contains("  Junk") && !out.contains("  Archive"), "{out}");
    let junk = sioul(root, &["forged", "folder", "home", "--use", "Junk"]);
    assert!(!junk.status.success() && said(&junk).contains("already has a purpose"), "{}", said(&junk));
    let spam = sioul(root, &["forged", "folder", "home", "--create", "Spam"]);
    assert!(!spam.status.success() && said(&spam).contains("already has a purpose"), "{}", said(&spam));
    assert!(!config(root).contains("forged_folder"), "nothing written");
    let club = sioul(root, &["forged", "folder", "home", "--use", "Club"]);
    assert!(club.status.success() && said(&club).contains("“INBOX.Club”"), "{}", said(&club));
    assert!(config(root).contains("forged_folder = \"INBOX.Club\""), "{}", config(root));
    let folders = std::fs::read_to_string(root.join("state/sioul/sync/home.folders.toml")).unwrap();
    assert!(folders.contains("name = \"INBOX.Club\"\ndisplay = \"Club\"\nrole = \"forged\""), "marked at once: {folders}");
    let made = sioul(root, &["forged", "folder", "home", "--create", "Usurpations"]);
    assert!(made.status.success(), "there already: used, nothing made: {}", said(&made));
    assert!(config(root).contains("forged_folder = \"INBOX.Usurpations\""), "{}", config(root));
}

/// `sioul forged genuine` on a message outside the folder for forged mail:
/// the person's word, written for every device, with no server nor keyring
/// asked; its sender's domain, proven by nothing, lets nothing pass.
#[test]
fn genuine_outside_the_folder_is_the_word_alone() {
    let home = home("genuine", Some(CHOSEN));
    let root = &home.0;
    let file = store_forged(root, "", 1, 1, "fake@web.example");
    let first = sioul(root, &["forged", "scan"]);
    assert!(said(&first).contains("one forged message to move"), "{}", said(&first));
    let before = config(root);
    let genuine = sioul(root, &["forged", "genuine", file.to_str().unwrap()]);
    assert!(genuine.status.success(), "{}", said(&genuine));
    assert!(said(&genuine).contains("is said genuine, on all your devices") && !said(&genuine).contains("back in the inbox"), "it never left: {}", said(&genuine));
    let words = labels(root);
    assert!(words.contains("\"message_id\":\"fake@web.example\"") && words.contains("\"source\":\"genuine\""), "{words}");
    assert_eq!(config(root), before, "nothing vouched for an unproven sender");
    // Said, the next scan finds nothing to move.
    let scan = sioul(root, &["forged", "scan"]);
    assert!(said(&scan).contains("no forged message to move"), "{}", said(&scan));
}
