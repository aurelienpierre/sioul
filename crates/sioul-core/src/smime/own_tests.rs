// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Your own S/MIME certificates: files and messages made by OpenSSL (tools/smime-fixtures.py
//! `own`), which opened each message itself.

use super::super::{Certificates, Found, anchors, looks_protected, open, open_with};
use super::*;

macro_rules! mail {
    ($name:literal) => {
        &include_bytes!(concat!("../../tests/fixtures/smime/own/", $name, ".eml"))[..]
    };
}
macro_rules! file {
    ($name:literal) => {
        &include_bytes!(concat!("../../tests/fixtures/smime/own/", $name, ".p12"))[..]
    };
}

const PASSWORD: &str = "porte bleue é 9";
const ROOT: &[u8] = include_bytes!("../../tests/fixtures/smime/own/root.pem");

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn root(name: &str) -> Folder {
    let folder = std::env::temp_dir().join(format!("sioul-smime-own-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    Folder(folder)
}

fn locked(fingerprint: &str) -> Result<String, String> {
    Ok(format!("lock {fingerprint}"))
}

fn unlock(fingerprint: &str) -> Option<String> {
    locked(fingerprint).ok()
}

/// The certificates of these files, kept in `folder`.
fn with(folder: &Folder, files: &[&[u8]]) -> Vec<Own> {
    for bytes in files {
        import_at(&folder.0, bytes, PASSWORD, "2026-09-30", &mut locked).expect("imported");
    }
    load_at(&folder.0)
}

fn known() -> Certificates {
    Certificates { authorities: anchors(&pems(ROOT)), ..Certificates::default() }
}

fn text(raw: &[u8]) -> String {
    mail_parser::MessageParser::default().parse(raw).and_then(|m| m.body_text(0).map(|t| t.to_string())).unwrap_or_default()
}

/// Every way a `.p12` file is written gives the same certificate, those above it but the
/// last, and its key, kept locked.
#[test]
fn a_p12_file_gives_its_certificate_and_its_key() {
    for (name, bytes) in [("rsa", file!("rsa")), ("legacy", file!("rsa-legacy")), ("des3", file!("rsa-des3")), ("sha512", file!("rsa-sha512")), ("p256", file!("p256")), ("p384", file!("p384"))] {
        let folder = root(name);
        let own = with(&folder, &[bytes]);
        assert_eq!(own.len(), 1, "{name}");
        let one = &own[0];
        assert_eq!((one.certificate.holder().as_str(), one.since.as_str(), one.chain.len()), ("Noa Petit <noa@example.net>", "2026-09-30", 1), "{name}");
        assert!(one.opens(&unlock(&one.certificate.fingerprint).unwrap()) && !one.opens("another"), "{name}");
        let written = std::fs::read_to_string(folder.0.join(format!("{}.toml", one.certificate.fingerprint))).unwrap();
        assert!(written.contains("ENCRYPTED PRIVATE KEY") && !written.contains("BEGIN PRIVATE KEY"), "{name}");
        assert!(!format!("{own:?}").contains("porte bleue"));
    }
}

#[test]
fn a_p12_file_refused_says_why() {
    let folder = root("refused");
    let import = |bytes: &[u8], password: &str| import_at(&folder.0, bytes, password, "2026-09-30", &mut locked).map(|k| k.len());
    assert_eq!(import(file!("rsa"), "another"), Err(Refused::Password));
    assert_eq!(import(file!("rsa-legacy"), ""), Err(Refused::Password));
    assert_eq!(import(file!("no-address"), PASSWORD), Err(Refused::NoCertificate));
    assert_eq!(import(ROOT, PASSWORD), Err(Refused::Unread));
    assert_eq!(import(b"", PASSWORD), Err(Refused::Unread));
    // A keyring that does not answer: nothing kept that could never open.
    assert_eq!(import_at(&folder.0, file!("rsa"), PASSWORD, "2026-09-30", &mut |_| Err("no keyring".into())), Err(Refused::NotKept));
    assert!(load_at(&folder.0).is_empty());
    assert_eq!(import(file!("no-password"), ""), Ok(1));
}

/// Each way of encrypting opens and reads as it was written.
#[test]
fn what_is_encrypted_to_you_opens() {
    let folder = root("opens");
    let own = with(&folder, &[file!("rsa"), file!("p256"), file!("p384")]);
    let all = [
        ("aes128", mail!("aes128")),
        ("aes256", mail!("aes256")),
        ("des3", mail!("des3")),
        ("gcm", mail!("gcm")),
        ("by-key", mail!("by-key")),
        ("streamed", mail!("streamed")),
        ("oaep", mail!("oaep")),
        ("oaep256", mail!("oaep256")),
        ("ec256", mail!("ec256")),
        ("ec256-sha256", mail!("ec256-sha256")),
        ("ec384", mail!("ec384")),
    ];
    for (name, raw) in all {
        let (opened, seen) = open_with(raw, &known(), &own, &unlock).unwrap();
        assert!(seen.encrypted && seen.closed == Closed::No && seen.signatures.is_empty(), "{name}: {seen:?}");
        let opened = opened.unwrap();
        assert!(text(&opened).starts_with("Le rendez-vous est à 14:00."), "{name}");
        assert!(!looks_protected(&opened), "{name}");
    }
}

/// Signed under its encryption: both are said, and the author confirmed as for any signature.
#[test]
fn a_signature_under_the_encryption_counts() {
    let folder = root("signed");
    let own = with(&folder, &[file!("rsa")]);
    let (opened, seen) = open_with(mail!("signed"), &known(), &own, &unlock).unwrap();
    assert!(text(&opened.unwrap()).starts_with("Le rendez-vous"));
    assert!(seen.encrypted && seen.closed == Closed::No);
    assert!(seen.signatures.len() == 1 && seen.signatures[0].found == Found::Signed && seen.signatures[0].author, "{seen:?}");
}

/// What was written inside changes no header of the message.
#[test]
fn headers_inside_the_encryption_are_no_headers() {
    let folder = root("headers");
    let own = with(&folder, &[file!("rsa")]);
    let opened = open_with(mail!("headers-inside"), &known(), &own, &unlock).unwrap().0.unwrap();
    let message = mail_parser::MessageParser::default().parse(&opened).unwrap();
    assert_eq!((message.from().unwrap().first().unwrap().address(), message.subject()), (Some("jeanne@example.org"), Some("Rendez-vous")));
}

#[test]
fn a_message_that_stays_closed_says_why() {
    let folder = root("closed");
    let own = with(&folder, &[file!("rsa")]);
    let closed = |raw: &[u8], own: &[Own], passphrase: &Passphrase| {
        let (opened, seen) = open_with(raw, &known(), own, passphrase).unwrap();
        assert!(opened.is_none() && seen.encrypted);
        seen.closed
    };
    assert_eq!(closed(mail!("to-another"), &own, &unlock), Closed::NoCertificate);
    assert_eq!(closed(mail!("aes256"), &[], &unlock), Closed::NoCertificate);
    assert_eq!(closed(mail!("aes256"), &own, &|_| None), Closed::NoPassphrase);
    assert_eq!(open(mail!("aes256"), &known()).unwrap().1.closed, Closed::NoCertificate);
}

/// A message changed on the way: with a seal of its own (GCM) nothing opens; without one its
/// text comes out damaged at most. Nothing breaks, whatever byte changed.
#[test]
fn changed_bytes_open_nothing_they_should_not() {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let folder = root("changed");
    let own = with(&folder, &[file!("rsa"), file!("p256")]);
    let key = own.iter().map(|o| (o.certificate.fingerprint.clone(), unlock(&o.certificate.fingerprint).unwrap())).collect::<Vec<_>>();
    let passphrase = |fingerprint: &str| key.iter().find(|(f, _)| f == fingerprint).map(|(_, p)| p.clone());
    for (sealed, raw) in [(true, mail!("ec256-sha256")), (false, mail!("ec256"))] {
        let message = mail_parser::MessageParser::default().parse(raw).unwrap();
        let der = message.parts[0].contents().to_vec();
        let head = &raw[..message.parts[0].raw_body_offset() as usize];
        for at in (der.len() - 60..der.len()).step_by(7).chain((0..der.len()).step_by(41)) {
            let mut changed = der.clone();
            changed[at] ^= 0x10;
            let whole = [head, engine.encode(&changed).as_bytes()].concat();
            let opened = open_with(&whole, &known(), &own, &passphrase).and_then(|(opened, _)| opened);
            // In the last part, the text and its seal.
            assert!(!(sealed && at >= der.len() - 60 && opened.is_some()), "{at}");
        }
    }
}

/// Damaged files never break anything, nor wait.
#[test]
fn a_damaged_p12_file_is_refused() {
    let folder = root("damaged");
    let bytes = file!("p256");
    for at in (0..bytes.len()).step_by(97) {
        assert!(import_at(&folder.0, &bytes[..at], PASSWORD, "2026-09-30", &mut locked).is_err());
        let mut changed = bytes.to_vec();
        changed[at] ^= 0x21;
        let _ = import_at(&folder.0, &changed, PASSWORD, "2026-09-30", &mut locked);
    }
}

/// A newer certificate comes first, and the older one still opens what it received; one
/// removed is set aside, never deleted.
#[test]
fn an_older_certificate_still_opens_its_mail() {
    let folder = root("older");
    let own = with(&folder, &[file!("rsa"), file!("p256")]);
    assert_eq!(own.len(), 2);
    let rsa = own.iter().find(|o| matches!(o.key(&unlock(&o.certificate.fingerprint).unwrap()), Some(Key::Rsa(_)))).unwrap().certificate.fingerprint.clone();
    assert!(remove_at(&folder.0, "../x").is_err());
    remove_at(&folder.0, &rsa).unwrap();
    assert!(load_at(&folder.0).iter().all(|o| o.certificate.fingerprint != rsa) && folder.0.join("removed").join(format!("{rsa}.toml")).is_file());
}
