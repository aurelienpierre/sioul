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
    let own = with(&folder, &[file!("rsa"), file!("p256"), file!("p384"), file!("uneven")]);
    let all = [
        ("aes128", mail!("aes128")),
        ("aes256", mail!("aes256")),
        ("des3", mail!("des3")),
        ("gcm", mail!("gcm")),
        ("by-key", mail!("by-key")),
        ("streamed", mail!("streamed")),
        ("oaep", mail!("oaep")),
        ("oaep256", mail!("oaep256")),
        ("oaep384", mail!("oaep384")),
        ("oaep512", mail!("oaep512")),
        ("oaep256-sha1", mail!("oaep256-sha1")),
        ("uneven", mail!("uneven")),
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

/// A message's key whose encrypted number starts with a zero, which the sender's program left
/// out or wrote twice, opens; one changed gives another key, and nothing says so.
#[test]
fn a_key_written_shorter_opens() {
    let folder = root("shorter");
    let own = with(&folder, &[file!("rsa")]);
    let key = own[0].key(&unlock(&own[0].certificate.fingerprint).unwrap()).unwrap();
    let Some(Theirs::Rsa(public)) = to_encrypt(&own[0].certificate) else { panic!("an RSA key") };
    let session = [7u8; 32];
    let text = std::iter::repeat_with(|| public.pkcs1v15_encrypt(&session).unwrap()).find(|text| text[0] == 0).unwrap();
    let method = seq(&[tlv(ber::OID, oid::RSA), vec![5, 0]]);
    let method = ber::read(&method).unwrap();
    let opened = |text: &[u8]| Given { method: &method, text: text.into(), point: None, mixed: None }.key(&key, 32).unwrap();
    for written in [&text[..], &text[1..], &[&[0], &text[..]].concat()] {
        assert_eq!(opened(written), session, "{}", written.len());
    }
    let mut changed = text.clone();
    changed[200] ^= 1;
    assert!(opened(&changed) != session && opened(&changed).len() == 32);
}

/// A message that names one of your certificates two thousand times: its key is opened once.
#[test]
fn a_certificate_named_many_times_opens_its_key_once() {
    fn wrap(tag: u8, body: &[u8]) -> Vec<u8> {
        let length = u32::try_from(body.len()).unwrap().to_be_bytes();
        [&[tag, 0x84][..], &length, body].concat()
    }
    let folder = root("many");
    let own = with(&folder, &[file!("rsa")]);
    let message = mail_parser::MessageParser::default().parse(mail!("aes256")).unwrap();
    let der = message.parts[0].contents().to_vec();
    let tree = ber::read(&der).unwrap();
    let parts = &tree.parts[1].parts[0].parts;
    let at = parts.iter().position(|p| p.tag == ber::SET).unwrap();
    let mine = parts[at].parts.iter().find(|r| given_to(r, &own[0].certificate).is_some()).unwrap().whole;
    // Every entry but its key's bytes: none opens it.
    let mut wrong = mine.to_vec();
    *wrong.last_mut().unwrap() ^= 1;
    let body: Vec<u8> = parts.iter().enumerate().flat_map(|(i, p)| if i == at { wrap(ber::SET, &wrong.repeat(2_000)) } else { p.whole.to_vec() }).collect();
    let many = wrap(0x30, &[tree.parts[0].whole.to_vec(), wrap(0xa0, &wrap(0x30, &body))].concat());
    let asked = std::cell::Cell::new(0);
    let answer = opened(&ber::read(&many).unwrap(), &own, &|f| {
        asked.set(asked.get() + 1);
        unlock(f)
    });
    assert!(!answer.is_ok_and(|text| String::from_utf8_lossy(&text).contains("rendez-vous")));
    assert_eq!(asked.get(), 1);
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

const NOW: i64 = 1_790_000_000;

/// Noa's certificates, and Paul's, kept as others' are.
fn mine(folder: &Folder, files: &[&[u8]]) -> Mine {
    let own = with(folder, files);
    // Inside `folder`, which takes it away with itself.
    let theirs = std::mem::ManuallyDrop::new(Folder(folder.0.join("paul")));
    let paul = with(&theirs, &[file!("paul")]);
    let kept = folder.0.join("others");
    super::super::import_at(&kept, pem(&paul[0].certificate.der).as_bytes(), super::super::Answer::None, "2026-09-30").unwrap();
    let mut certificates = Certificates::load_at(&kept);
    certificates.authorities = anchors(&pems(ROOT));
    Mine { certificates, own }
}

fn draft(to: &[&str]) -> crate::compose::Draft {
    let mut draft = crate::compose::Draft::new("me");
    draft.to = to.iter().map(|t| t.to_string()).collect();
    draft.subject = "Rendez-vous".into();
    draft.body = "Le rendez-vous est à 14:00. \n\n-- \nNoa".into();
    draft
}

fn sent(draft: &crate::compose::Draft, sealing: Sealing) -> crate::compose::Outgoing {
    let tr = crate::i18n::Translator::new("fr");
    let mut protection = crate::compose::Protection { smime: Some(sealing), ..Default::default() };
    crate::compose::build_with(draft, ("Noa Petit", "noa@example.net"), &tr, NOW, Some(&mut protection), None, None, None).unwrap()
}

/// Signed with each kind of key: read again as confirmed, and not once a word changed.
#[test]
fn what_you_sign_confirms_you() {
    for (name, bytes) in [("sign-rsa", file!("rsa")), ("sign-p256", file!("p256")), ("sign-p384", file!("p384"))] {
        let folder = root(name);
        let mine = mine(&folder, &[bytes]);
        let yours = mine.signs_for("NOA@example.net", NOW).unwrap();
        let key = yours.key(&unlock(&yours.certificate.fingerprint).unwrap()).unwrap();
        let out = sent(&draft(&["paul@example.org"]), Sealing { sign: Some((yours, key)), encrypt_to: vec![], bcc: vec![], gcm: false });
        let (_, seen) = open(&out.raw, &known()).unwrap();
        assert!(seen.signatures.len() == 1 && seen.signatures[0].found == Found::Signed && seen.signatures[0].author && !seen.encrypted, "{name}: {seen:?}");
        let changed = String::from_utf8(out.raw.clone()).unwrap().replace("14:00", "15:00").into_bytes();
        assert_eq!(open(&changed, &known()).unwrap().1.signatures[0].found, Found::Bad, "{name}");
        if let Ok(folder) = std::env::var("SIOUL_SMIME_OUT") {
            std::fs::write(Path::new(&folder).join(format!("{name}.eml")), &out.raw).unwrap();
        }
    }
}

/// Encrypted to someone and to you, each way: both read it, nobody else; Bcc has a copy of
/// its own, which names nobody.
#[test]
fn what_you_encrypt_opens_for_both() {
    for (name, bytes, gcm) in [("seal-rsa", file!("rsa"), false), ("seal-rsa-gcm", file!("rsa"), true), ("seal-p256", file!("p256"), false), ("seal-p384", file!("p384"), true)] {
        let folder = root(name);
        let mine = mine(&folder, &[bytes]);
        let paul = load_at(&folder.0.join("paul"));
        let yours = mine.signs_for("noa@example.net", NOW).unwrap();
        let key = yours.key(&unlock(&yours.certificate.fingerprint).unwrap()).unwrap();
        let (theirs, _) = mine.for_address("Paul@example.org", NOW).unwrap();
        let me = mine.reads_for("noa@example.net", NOW).unwrap();
        let mut draft = draft(&["Paul <paul@example.org>"]);
        draft.bcc = vec!["noa@example.net".into()];
        let out = sent(&draft, Sealing { sign: Some((yours, key)), encrypt_to: vec![theirs, me], bcc: vec![("noa@example.net".into(), vec![me])], gcm });
        assert!(super::super::is_encrypted(&out.raw) && crate::pgp::is_encrypted(&out.raw), "{name}");
        assert!(!String::from_utf8_lossy(&out.raw).contains("noa@example.net\r\nBcc"));
        for (who, own) in [("paul", &paul), ("noa", &mine.own)] {
            let (opened, seen) = open_with(&out.raw, &known(), own, &unlock).unwrap();
            assert!(opened.is_some(), "{name} {who}: {seen:?}");
            assert!(text(&opened.unwrap()).starts_with("Le rendez-vous est à 14:00."), "{name} {who}");
            assert!(seen.encrypted && seen.signatures[0].author, "{name} {who}: {seen:?}");
        }
        assert_eq!(out.apart.len(), 1);
        assert_eq!(open_with(&out.apart[0].raw, &known(), &paul, &unlock).unwrap().1.closed, Closed::NoCertificate);
        assert!(open_with(&out.apart[0].raw, &known(), &mine.own, &unlock).unwrap().0.is_some());
        if let Ok(folder) = std::env::var("SIOUL_SMIME_OUT") {
            std::fs::write(Path::new(&folder).join(format!("{name}.eml")), &out.raw).unwrap();
        }
    }
}

/// OpenPGP first; S/MIME when it alone can do all that is asked.
#[test]
fn one_protection_openpgp_first() {
    let folder = root("choice");
    let mine = mine(&folder, &[file!("rsa")]);
    let none = crate::pgp::Keys::default();
    let mut draft = draft(&["paul@example.org"]);
    assert!(!mine.takes(&draft, "noa@example.net", &none, true, NOW), "nothing asked");
    (draft.sign, draft.encrypt) = (true, true);
    assert!(mine.takes(&draft, "noa@example.net", &none, true, NOW));
    assert!(!mine.takes(&draft, "other@example.net", &none, true, NOW), "no certificate signs for it");
    let keys = |addresses: &[&str]| crate::pgp::Keys { own: addresses.iter().map(|a| sequoia_openpgp::cert::CertBuilder::general_purpose(Some(format!("X <{a}>"))).generate().unwrap().0).collect(), ..Default::default() };
    assert!(mine.takes(&draft, "noa@example.net", &keys(&["noa@example.net"]), true, NOW), "no key for Paul");
    assert!(!mine.takes(&draft, "noa@example.net", &keys(&["noa@example.net", "paul@example.org"]), true, NOW));
    draft.to.push("someone@example.org".into());
    assert!(!mine.takes(&draft, "noa@example.net", &none, true, NOW), "no certificate for one of them");
    // Past its last day, a certificate signs nothing more.
    assert!(mine.signs_for("noa@example.net", 9_000_000_000).is_none() && mine.for_address("paul@example.org", 9_000_000_000).is_none());
}

/// AES-GCM only once a program announced it, and its certificate otherwise as it was kept.
#[test]
fn what_a_program_reads_is_kept_with_its_certificate() {
    let folder = root("gcm");
    let mine = mine(&folder, &[file!("rsa")]);
    assert!(!mine.for_address("paul@example.org", NOW).unwrap().1);
    let paul = load_at(&folder.0.join("paul"));
    let key = paul[0].key(&unlock(&paul[0].certificate.fingerprint).unwrap()).unwrap();
    let tr = crate::i18n::Translator::new("en");
    let mut protection = crate::compose::Protection { smime: Some(Sealing { sign: Some((&paul[0], key)), encrypt_to: vec![], bcc: vec![], gcm: false }), ..Default::default() };
    let raw = crate::compose::build_with(&draft(&["noa@example.net"]), ("Paul Petit", "paul@example.org"), &tr, NOW, Some(&mut protection), None, None, None).unwrap().raw;
    let (_, seen) = open(&raw, &known()).unwrap();
    let kept = folder.0.join("others");
    super::super::learn_at(&kept, &raw, &seen, "2026-10-02");
    let after = Certificates::load_at(&kept);
    let one = &after.kept[0];
    assert!(one.gcm && one.since == "2026-09-30" && one.chosen, "{one:?}");
}
