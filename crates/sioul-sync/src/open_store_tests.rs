// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sealed store opened without Sioul (docs/store-format.md): a store made
//! here, opened by `tools/open-store.py` with a way back, gives the very files
//! `sioul store export` writes. The two are written apart, so that a change
//! of the format the note does not say fails here.
//!
//! It needs Python with PyNaCl: "Fast tests" installs it and sets
//! `SIOUL_OPEN_STORE_TEST`, where its absence is a failure; elsewhere the
//! test says it did not run.

use super::*;
use sioul_core::sealed::{How, LogicalPath, export::export_profile};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PASSPHRASE: &str = "quatre mots à moi, longs";

fn python_there() -> bool {
    if Command::new("python3").args(["-c", "import nacl, tomllib"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
        return true;
    }
    assert!(std::env::var_os("SIOUL_OPEN_STORE_TEST").is_none(), "python3 with PyNaCl (python3-nacl) is needed here");
    eprintln!("open_store_tests: not run, python3 with PyNaCl (python3-nacl) is not here");
    false
}

/// The script run with a secret on its input: whether it exited with 0, its output, what it said.
fn run(base: &Path, args: &[&str], secret: &[u8]) -> (Option<i32>, String, String) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/open-store.py");
    let mut child = Command::new("python3").arg("-B").arg(script).arg(base).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // A run refused before it asks closes its input: that is its answer, below.
    let _ = child.stdin.take().unwrap().write_all(secret);
    let out = child.wait_with_output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string())
}

/// Every file under `folder`, by its path there.
fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(at) = waiting.pop() {
        for entry in std::fs::read_dir(&at).unwrap().map(|e| e.unwrap().path()) {
            if entry.is_dir() {
                waiting.push(entry);
            } else {
                found.insert(entry.strip_prefix(folder).unwrap().to_string_lossy().to_string(), std::fs::read(&entry).unwrap());
            }
        }
    }
    found
}

/// The sealed files of a root, by what they start with.
fn sealed_starting(root: &Path, start: &[u8]) -> Vec<PathBuf> {
    tree(&root.join("sealed")).into_iter().filter(|(_, bytes)| bytes.starts_with(start)).map(|(path, _)| root.join("sealed").join(path)).collect()
}

/// A clear header's start: its role and its copy (docs/store-format.md, "A blob").
fn header(role: u8, copy: u8) -> Vec<u8> {
    [b"sioul-sealed\n".as_slice(), &[1, role, copy]].concat()
}

#[test]
fn a_store_opens_without_sioul_from_its_written_format() {
    if !python_there() {
        return;
    }
    let base = std::env::temp_dir().join(format!("sioul-open-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let profile = base.join("profile");
    let folders = Folders::under(&profile);
    let key = RootKey::generate();
    let store = Store::create(&folders, &key, Options::default()).unwrap();
    keep_passphrase_way(&folders, &key, PASSPHRASE, "").unwrap();
    let code = make_recovery_code(&folders, &key).unwrap();

    let at = |path: &str| LogicalPath::new(path).unwrap();
    let put = |path: &str, bytes: &[u8], how: How| store.write(&at(path), bytes, how).unwrap();
    put("config/config.toml", b"language = \"fr\"\n", How::default());
    put("data/calendars/maison/été.ics", b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n", How::default());
    put("data/empty.toml", b"", How::default());
    // Many pieces, compressed and not; earlier versions; a twin; a file removed, one renamed.
    let noise: Vec<u8> = (0..60_000u32).flat_map(|n| n.wrapping_mul(2_654_435_761).to_le_bytes()).collect();
    put("data/papers/scan.pdf", &noise, How::default());
    put("cache/picture.bin", &noise, How { uncompressed: true, ..How::default() });
    for n in 0..4 {
        put("data/records/people.toml", format!("n = {n}\n").as_bytes(), How::only_here());
    }
    put("data/records/gone.toml", b"n = 1\n", How::default());
    store.remove(&at("data/records/gone.toml"), sioul_core::sealed::Expect::Any).unwrap();
    put("data/records/before.toml", b"n = 2\n", How::default());
    store.rename(&at("data/records/before.toml"), &at("data/records/after.toml"), sioul_core::sealed::Expect::Any).unwrap();
    for n in 0..5 {
        store.append_line(&at("state/calls/log/desk.jsonl"), &format!("{{\"n\":{n}}}"), How::only_here()).unwrap();
    }
    // Enough changes for the folder's journal to be folded into its manifest, and some after.
    for n in 0..530 {
        store.set_attrs(&at("config/config.toml"), &[("n", Some(&n.to_string()))]).unwrap();
    }
    put("config/rules.toml", b"# after the fold\n", How::default());
    put("data/clients/c1/client.md", b"# Someone made up\n", How::default());
    put("data/pgp/own/ABCD.passphrase", b"never written out", How::default());

    let ours = base.join("ours");
    let done = export_profile(&store, &ours, true, &|_, _| {}).unwrap();
    assert!(done.damaged.is_empty(), "{done:?}");
    let ours = tree(&ours);
    assert!(ours.len() >= 10 && ours["data/papers/scan.pdf"] == noise, "{:?}", ours.keys());
    let sealed = tree(&profile);

    // With each way back, and with the key itself: the same files, byte for byte.
    let typed = code.to_lowercase().replace('-', " ").replace('0', "o");
    let ways: [(&str, &[&str], &[u8]); 3] = [("passphrase", &["--secret-stdin"], PASSPHRASE.as_bytes()), ("code", &["--code", "--secret-stdin"], typed.as_bytes()), ("key", &["--key-stdin"], key.bytes())];
    for (name, args, secret) in ways {
        let to = base.join(name);
        let (exit, _, said) = run(&profile, &[args, &["--clients", "--to", to.to_str().unwrap()]].concat(), secret);
        assert_eq!(exit, Some(0), "{name}: {said}");
        assert!(!said.contains("made again"), "{name}: {said}");
        assert_eq!(tree(&to), ours, "{name}");
    }
    assert_eq!(tree(&profile), sealed, "the profile is never written");

    // Clients' files left out unless asked, passphrases always, and said.
    let (exit, listed, said) = run(&profile, &["--secret-stdin", "--list"], PASSPHRASE.as_bytes());
    let expected: Vec<&String> = ours.keys().filter(|p| !p.contains("clients")).collect();
    let mut listed: Vec<&str> = listed.lines().collect();
    listed.sort_unstable();
    assert_eq!((exit, listed), (Some(0), expected.iter().map(|p| p.as_str()).collect()), "{said}");
    assert!(said.contains("1 clients' files left out") && said.contains("1 kept passphrases"), "{said}");

    // Refused: another passphrase, a folder that is not empty, the profile's own.
    let to = |name: &str| base.join(name).to_string_lossy().to_string();
    assert_eq!(run(&profile, &["--secret-stdin", "--to", &to("wrong")], b"another passphrase").0, Some(2));
    assert_eq!(run(&profile, &["--secret-stdin", "--to", &to("code")], PASSPHRASE.as_bytes()).0, Some(2));
    assert_eq!(run(&profile, &["--secret-stdin", "--to", &to("profile/data/copy")], PASSPHRASE.as_bytes()).0, Some(2));
    assert!(!base.join("wrong").exists() && !profile.join("data/copy").exists());

    // The first copy of a file kept twice damaged: its second is read. Every
    // list lost (manifests, journals, the roots' lists): made again from the files.
    let mut broken = 0;
    for place in sealed_starting(&folders.data, &header(1, 0)) {
        let mut bytes = std::fs::read(&place).unwrap();
        if bytes.len() < 1000 {
            // The small files of `data`: `people.toml` alone among them has a second copy.
            let last = bytes.len() - 1;
            bytes[last] ^= 1;
            std::fs::write(&place, bytes).unwrap();
            broken += 1;
        }
    }
    assert!(broken > 3, "{broken}");
    let (exit, _, said) = run(&profile, &["--key-stdin", "--clients", "--to", &to("damaged")], key.bytes());
    let damaged = tree(&base.join("damaged"));
    assert_eq!(exit, Some(1), "{said}");
    assert_eq!(damaged["data/records/people.toml"], b"n = 3\n", "{said}");
    assert!(!damaged.contains_key("data/records/after.toml") && said.contains("data/records/after.toml: no copy of it opens"), "{said}");

    for root in [&folders.config, &folders.state, &folders.cache] {
        for start in [header(2, 0), header(2, 1), header(5, 0), header(5, 1), b"sioul-lines 1 3 ".to_vec()] {
            for place in sealed_starting(root, &start) {
                std::fs::remove_file(place).unwrap();
            }
        }
    }
    let (_, _, said) = run(&profile, &["--key-stdin", "--clients", "--to", &to("listless")], key.bytes());
    assert!(said.contains("config: its list does not read, made again from its files."), "{said}");
    let listless = tree(&base.join("listless"));
    for path in ours.keys().filter(|p| !p.starts_with("data/")) {
        assert_eq!(listless.get(path), ours.get(path), "{path}: {said}");
    }
    drop(store);
    let _ = std::fs::remove_dir_all(&base);
}
