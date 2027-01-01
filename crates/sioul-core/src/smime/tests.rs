// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! S/MIME's tests, on messages signed by OpenSSL (tools/smime-fixtures.py), which checked each
//! good one itself.

use super::*;

macro_rules! mail {
    ($name:literal) => {
        &include_bytes!(concat!("../../tests/fixtures/smime/", $name, ".eml"))[..]
    };
}

const ROOT: &[u8] = include_bytes!("../../tests/fixtures/smime/root.pem");
const UNKNOWN_ROOT: &[u8] = include_bytes!("../../tests/fixtures/smime/unknown-root.pem");
const UNKNOWN: &[u8] = include_bytes!("../../tests/fixtures/smime/jeanne-unknown.pem");

/// The tests' authority alone, recognised.
fn known() -> Certificates {
    Certificates { authorities: anchors(&pems(ROOT)), ..Certificates::default() }
}

fn one(raw: &[u8], certificates: &Certificates) -> Signature {
    let (_, seen) = open(raw, certificates).expect("an S/MIME message");
    assert!(!seen.encrypted && seen.signatures.len() == 1, "{seen:?}");
    seen.signatures.into_iter().next().unwrap()
}

fn found(raw: &[u8]) -> (Found, bool) {
    let signature = one(raw, &known());
    (signature.found, signature.author)
}

fn replaced(raw: &[u8], from: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(raw.to_vec()).unwrap();
    assert!(text.contains(from));
    text.replacen(from, to, 1).into_bytes()
}

/// A folder of the test's own, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn root(name: &str) -> Folder {
    let folder = std::env::temp_dir().join(format!("sioul-smime-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    Folder(folder)
}

/// An address written in the holder's name alone, which no limit of its authority covers: read as
/// from an unknown authority.
#[test]
fn an_address_in_the_holder_s_name_is_not_vouched_for() {
    let one = one(mail!("legacy"), &known());
    assert_eq!((one.found, one.author, one.recognised), (Found::Unknown, false, false));
}

#[test]
fn a_good_signature_confirms_its_author() {
    for (name, raw) in [
        ("detached", mail!("good")),
        ("inside", mail!("inside")),
        ("inside, streamed in BER", mail!("inside-stream")),
        ("RSA-PSS", mail!("pss")),
        ("ECDSA P-256", mail!("p256")),
        ("the address in capitals", mail!("upper")),
        ("a certificate expired since", mail!("expired-since")),
    ] {
        assert_eq!(found(raw), (Found::Signed, true), "{name}");
    }
    let signature = one(mail!("good"), &known());
    let certificate = signature.certificate.unwrap();
    assert_eq!(certificate.holder(), "Jeanne Martin <jeanne@example.org>");
    assert_eq!((certificate.authority.as_str(), certificate.checked.as_str(), signature.recognised), ("Example Mail CA", "individual", true));
    assert_eq!(certificate.until, 4_070_908_800, "2099-01-01");
}

#[test]
fn a_signature_that_proves_less_says_so() {
    for (name, raw, expected) in [
        ("another address's certificate", mail!("another-address"), Found::Other),
        ("an authority nobody knows", mail!("unknown"), Found::Unknown),
        ("an authority for sites alone", mail!("tls-only"), Found::Unknown),
        ("the certificate between is missing", mail!("no-between"), Found::Unknown),
        ("an authority that limits its addresses", mail!("narrow"), Found::Unknown),
        ("expired when it arrived", mail!("not-valid"), Found::NotValid),
        ("SHA-1", mail!("sha1"), Found::Old),
        ("a short key", mail!("small-key"), Found::Old),
        ("no signed attributes", mail!("no-attributes"), Found::Unread),
        ("a detached signature with a content of its own", mail!("carries-content"), Found::Unread),
    ] {
        assert_eq!(found(raw), (expected, false), "{name}");
    }
    // Two addresses in From: it is signed by one of them, and nobody is its author.
    assert_eq!(found(mail!("two-senders")), (Found::Signed, false));
    let (_, both) = open(mail!("two-signers"), &known()).unwrap();
    let mut said: Vec<(Found, bool)> = both.signatures.iter().map(|s| (s.found, s.author)).collect();
    said.sort_by_key(|(_, author)| !author);
    assert_eq!(said, [(Found::Signed, true), (Found::Other, false)]);
}

#[test]
fn a_message_changed_on_the_way_does_not_match() {
    assert_eq!(found(&replaced(mail!("good"), "14:00", "15:00")), (Found::Bad, false));
    // Lines ended otherwise by a server on the way: the same message.
    let lf = String::from_utf8(mail!("good").to_vec()).unwrap().replace("\r\n", "\n");
    assert_eq!(found(lf.as_bytes()), (Found::Signed, true));
    // Another sender: the signature holds, and names someone else.
    assert_eq!(found(&replaced(mail!("good"), "From: Jeanne Martin <jeanne@example.org>", "From: Paul <paul@example.org>")), (Found::Other, false));
}

#[test]
fn only_a_signature_over_the_whole_message_counts() {
    // A part beside the signed one: nothing is said of the message.
    let more = replaced(mail!("good"), "\r\n--b1--\r\n", "\r\n--b1\r\nContent-Type: text/plain\r\n\r\nPay here instead.\r\n--b1--\r\n");
    assert!(open(&more, &known()).is_none());
    // Signed, then put inside another message.
    let good = String::from_utf8(mail!("good").to_vec()).unwrap();
    let (head, body) = good.split_once("MIME-Version: 1.0\r\n").unwrap();
    let wrapped = format!("{head}MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"o\"\r\n\r\n--o\r\n{body}\r\n--o\r\nContent-Type: text/plain\r\n\r\nPay here instead.\r\n--o--\r\n");
    assert!(open(wrapped.as_bytes(), &known()).is_none());
}

#[test]
fn a_text_inside_its_signature_is_read() {
    let words = |raw: &[u8]| mail_parser::MessageParser::default().parse(raw).unwrap().body_text(0).unwrap().trim().to_string();
    for raw in [mail!("inside"), mail!("inside-stream")] {
        let (opened, _) = open(raw, &known()).unwrap();
        let opened = opened.expect("its text");
        assert_eq!(words(&opened), "Le rendez-vous est à 14:00.\r\nÀ demain.");
        assert_eq!(inside(raw).as_deref(), Some(&opened[..]), "read the same way without a check");
    }
    assert!(inside(mail!("good")).is_none() && inside(mail!("encrypted")).is_none());
    // Headers written inside are none of the message's.
    let read = String::from_utf8(as_it_reads(b"From: a@example.org\r\nContent-Type: application/pkcs7-mime\r\n\r\n", 61, b"From: b@example.org\r\nContent-Type: text/plain\r\nAuthentication-Results: x; dkim=pass\r\n\r\nHello\r\n", &[])).unwrap();
    assert_eq!(read, "From: a@example.org\r\nMIME-Version: 1.0\r\nContent-Type: text/plain\r\n\r\nHello\r\n");
}

/// What a list, a tooltip, a search and an agent read of a message whose text is inside its
/// signature: its words, and no attachment.
#[test]
fn every_reader_sees_the_text_inside_its_signature() {
    let raw = mail!("inside");
    let card = crate::card::Card::from_bytes(raw).unwrap();
    assert!(card.excerpt.contains("14:00") && card.attachments.is_empty(), "{card:?}");
    let read = crate::reading::read_bytes(raw).unwrap();
    assert!(read.attachments.is_empty() && !read.parts.is_empty());
    assert!(matches!(crate::reading::start_of(raw), crate::reading::Start::Words(words) if words.starts_with("Le rendez-vous")));
    assert_eq!(crate::reading::start_of(mail!("encrypted")), crate::reading::Start::Encrypted);
}

#[test]
fn an_encrypted_message_says_so() {
    let (opened, seen) = open(mail!("encrypted"), &known()).unwrap();
    assert!(opened.is_none() && seen.encrypted && seen.signatures.is_empty());
}

#[test]
fn a_certificate_kept_counts_from_its_second_message() {
    let folder = root("kept");
    let load = || Certificates { authorities: anchors(&pems(ROOT)), ..Certificates::load_at(folder.path()) };
    let read = |raw: &[u8]| {
        let (_, seen) = open(raw, &load()).unwrap();
        learn_at(folder.path(), raw, &seen, "2026-09-30");
        (seen.signatures[0].found, seen.signatures[0].author)
    };
    assert_eq!(read(mail!("unknown")), (Found::Unknown, false), "nothing before it");
    assert_eq!(read(mail!("unknown")), (Found::Unknown, false), "the same message again proves no more");
    assert_eq!(read(mail!("unknown-again")), (Found::Signed, true), "the same certificate as before");
    // Another certificate of the same unknown authority is a new one.
    assert_eq!(found(mail!("unknown-renewed")).0, Found::Unknown);
    let kept = load().kept;
    assert_eq!((kept.len(), kept[0].since.as_str(), kept[0].chosen, &kept[0].serves[..]), (1, "2026-09-30", false, &["jeanne@example.org".to_string()][..]));
    // It serves the address it came for alone, whatever else it names.
    let path = folder.path().join(format!("{}.toml", kept[0].certificate.fingerprint));
    let text = std::fs::read_to_string(&path).unwrap().replace("jeanne@example.org", "bank@example.org");
    std::fs::write(&path, text).unwrap();
    assert_eq!(one(mail!("unknown-again"), &load()).author, false);
    remove_at(folder.path(), &kept[0].certificate.fingerprint).unwrap();
    assert!(load().kept.is_empty());
    assert!(remove_at(folder.path(), "../pgp/own/x").is_err());
}

#[test]
fn a_certificate_between_is_kept_for_a_later_message() {
    let folder = root("between");
    let load = || Certificates { authorities: anchors(&pems(ROOT)), ..Certificates::load_at(folder.path()) };
    assert_eq!(one(mail!("no-between"), &load()).found, Found::Unknown);
    let (_, seen) = open(mail!("good"), &load()).unwrap();
    learn_at(folder.path(), mail!("good"), &seen, "2026-09-30");
    assert_eq!(one(mail!("no-between"), &load()).recognised, true);
    // An unknown authority's are not kept.
    let (_, seen) = open(mail!("unknown"), &load()).unwrap();
    learn_at(folder.path(), mail!("unknown"), &seen, "2026-09-30");
    assert_eq!(load().between.len(), 1);
}

#[test]
fn a_chosen_certificate_counts_at_once() {
    let folder = root("chosen");
    let load = || Certificates::load_at(folder.path());
    let kept = import_at(folder.path(), UNKNOWN, Answer::None, "2026-10-01").unwrap();
    assert_eq!(kept[0].addresses, ["jeanne@example.org"]);
    assert_eq!(one(mail!("unknown"), &load()).author, true);
    // An authority chosen: whoever it vouches for.
    assert_eq!(one(mail!("unknown-renewed"), &load()).found, Found::Unknown);
    let Err(NotKept::Authorities(asked)) = import_at(folder.path(), &pems(UNKNOWN_ROOT)[0], Answer::None, "2026-10-01") else { panic!("asked first") };
    assert_eq!(asked[0].name, "Unknown Root");
    assert_eq!(one(mail!("unknown-renewed"), &load()).found, Found::Unknown);
    import_at(folder.path(), &pems(UNKNOWN_ROOT)[0], Answer::Authority, "2026-10-01").unwrap();
    let renewed = one(mail!("unknown-renewed"), &load());
    assert!(renewed.recognised && renewed.author);
    assert_eq!(import_at(folder.path(), b"not a certificate", Answer::None, "2026-10-01"), Err(NotKept::Nothing));
}

/// The sender may write a « Received » line of their own below the servers': the day a certificate
/// is judged on is the first line's.
#[test]
fn the_day_a_message_arrived_is_its_first_line_s() {
    let raw = replaced(mail!("good"), "Date: ", "Received: from a by b; Wed, 1 Mar 2006 09:00:00 +0000\r\nDate: ");
    let message = mail_parser::MessageParser::default().parse(&raw).unwrap();
    assert_eq!(arrival(&message), jiff::civil::date(2026, 9, 30).at(9, 0, 0, 0).in_tz("UTC").unwrap().timestamp().as_second());
}

/// A signed text sent again long after it was signed proves nobody wrote this message.
#[test]
fn a_text_signed_long_before_is_no_author_s() {
    let raw = replaced(mail!("good"), "30 Sep 2026 09:00:00", "30 Nov 2026 09:00:00");
    let signature = one(&raw, &known());
    assert_eq!((signature.found, signature.author, signature.made.is_some()), (Found::Signed, false, true));
    let line = crate::view::smime_line(&open(&raw, &known()).unwrap().1, &crate::i18n::Translator::new("en"));
    assert!(!line.fine && !line.author && line.line.contains("far from the day it arrived"), "{}", line.line);
    assert_eq!(one(mail!("good"), &known()).made, None);
}

/// A certificate no longer kept is not brought back by the next message; its file chosen again does.
#[test]
fn a_certificate_no_longer_kept_stays_so() {
    let folder = root("refused");
    let load = || Certificates { authorities: anchors(&pems(ROOT)), ..Certificates::load_at(folder.path()) };
    let learn = |raw: &[u8]| learn_at(folder.path(), raw, &open(raw, &load()).unwrap().1, "2026-09-30");
    learn(mail!("unknown"));
    remove_at(folder.path(), &load().kept[0].certificate.fingerprint).unwrap();
    learn(mail!("unknown-again"));
    assert!(load().kept.is_empty());
    assert_eq!(one(mail!("unknown-again"), &load()).found, Found::Unknown);
    import_at(folder.path(), UNKNOWN, Answer::None, "2026-10-01").unwrap();
    assert_eq!(load().kept.len(), 1);
    assert!(one(mail!("unknown-again"), &load()).author);
}

/// A certificate no longer kept confirms nobody, its authority recognised all the same; its file
/// chosen again does.
#[test]
fn a_certificate_no_longer_kept_confirms_nobody() {
    let folder = root("refused-recognised");
    let load = || Certificates { authorities: anchors(&pems(ROOT)), ..Certificates::load_at(folder.path()) };
    let good = one(mail!("good"), &load());
    assert!(good.recognised && good.author && !good.refused);
    let certificate = good.certificate.unwrap();
    learn_at(folder.path(), mail!("good"), &open(mail!("good"), &load()).unwrap().1, "2026-09-30");
    remove_at(folder.path(), &certificate.fingerprint).unwrap();
    let (_, seen) = open(mail!("good"), &load()).unwrap();
    let signature = &seen.signatures[0];
    assert_eq!((signature.found, signature.author, signature.recognised, signature.refused, signature.kept.as_str()), (Found::Unknown, false, false, true, ""));
    let line = crate::view::smime_line(&seen, &crate::i18n::Translator::new("en"));
    assert!(!line.author && !line.fine && line.line.contains("stopped keeping"), "{}", line.line);
    assert!(!line.certificates[0].lines.iter().any(|l| l.contains("not recognised")), "nothing said of its authority: {:?}", line.certificates[0].lines);
    // Another certificate of the same authority still counts.
    assert!(one(mail!("p256"), &load()).author);
    import_at(folder.path(), pem(&certificate.der).as_bytes(), Answer::None, "2026-10-01").unwrap();
    assert!(one(mail!("good"), &load()).author);
}

/// A certificate someone made for themselves, which says it may vouch for others (`openssl req
/// -x509`): the person says whether it is theirs, for their address alone, or an authority.
#[test]
fn a_certificate_made_by_its_holder_is_kept_as_theirs() {
    let folder = root("self-made");
    let load = || Certificates::load_at(folder.path());
    let text = mail!("self-made");
    let certificate = one(text, &load()).certificate.unwrap();
    assert!(certificate.ca && certificate.may_be_own() && !certificate.for_email);
    let file = pem(&certificate.der);
    let Err(NotKept::Authorities(asked)) = import_at(folder.path(), file.as_bytes(), Answer::None, "2026-10-01") else { panic!("asked first") };
    assert!(asked[0].may_be_own() && !one(text, &load()).author);
    // Theirs: for their address alone, never for who they vouch for.
    import_at(folder.path(), file.as_bytes(), Answer::Own, "2026-10-01").unwrap();
    let kept = load();
    assert_eq!((kept.kept.len(), kept.kept[0].role, &kept.kept[0].serves[..], kept.authorities.len()), (1, Role::Sender, &["lou@example.org".to_string()][..], 0));
    assert!(one(text, &kept).author);
    let given = one(mail!("self-made-gives"), &kept);
    assert_eq!((given.found, given.recognised, given.author), (Found::Unknown, false, false));
    let mine = own::Mine { certificates: load(), own: Vec::new() };
    assert!(mine.for_address("lou@example.org", arrival(&mail_parser::MessageParser::default().parse(text).unwrap())).is_some(), "mail may be encrypted to them");
    // An authority, asked for: whoever it vouches for; and no message it signs changes that.
    import_at(folder.path(), file.as_bytes(), Answer::Authority, "2026-10-02").unwrap();
    assert!(one(mail!("self-made-gives"), &load()).author);
    learn_at(folder.path(), text, &open(text, &load()).unwrap().1, "2026-10-03");
    assert!(one(mail!("self-made-gives"), &load()).author);
    // And its holder's own mail is confirmed, and may be encrypted to them.
    assert!(one(text, &load()).author);
    let mine = own::Mine { certificates: load(), own: Vec::new() };
    assert!(mine.for_address("lou@example.org", arrival(&mail_parser::MessageParser::default().parse(text).unwrap())).is_some());
    assert!(mine.for_address("ana@example.org", arrival(&mail_parser::MessageParser::default().parse(text).unwrap())).is_none(), "its own addresses alone");
    // One without an address is an authority alone.
    let Err(NotKept::Authorities(asked)) = import_at(folder.path(), UNKNOWN_ROOT, Answer::Own, "2026-10-01") else { panic!("nobody's own") };
    assert!(!asked[0].may_be_own());
}

/// A binary part inside a signed text keeps each of its bytes; its head reads.
#[test]
fn a_binary_part_keeps_its_bytes() {
    let raw = b"From: a@example.org\r\nSubject: S\r\n\r\nx";
    let content = b"Content-Type: application/octet-stream\nContent-Transfer-Encoding: binary\nSubject: Inside\n\n\x01\n\x02\r\n\x03";
    let read = as_it_reads(raw, crate::pgp::header_end(raw), content, &[]);
    assert!(read.ends_with(b"\r\n\r\n\x01\n\x02\r\n\x03"), "{}", String::from_utf8_lossy(&read));
    assert!(!String::from_utf8_lossy(&read).contains("Inside"));
}

/// Someone's certificate with the authority that made it: theirs is kept, and that authority
/// vouches for nobody else.
#[test]
fn someone_s_certificate_brings_no_authority() {
    let folder = root("with-root");
    let both = [UNKNOWN, UNKNOWN_ROOT].concat();
    let kept = import_at(folder.path(), &both, Answer::None, "2026-10-01").unwrap();
    assert_eq!(kept.iter().map(|c| c.addresses.clone()).collect::<Vec<_>>(), [["jeanne@example.org"]]);
    let load = Certificates::load_at(folder.path());
    assert!(all_in(folder.path()).iter().all(|k| k.role != Role::Authority));
    assert_eq!(one(mail!("unknown-renewed"), &load).found, Found::Unknown);
}

/// A signature taken from another message, a file behind it, sent as an attachment of a message
/// that would read as confirmed: no signature; and a signature under another name is no file.
#[test]
fn a_file_in_the_signature_s_place_is_never_signed() {
    let good = mail!("good");
    let own = "application/pkcs7-signature; name=\"smime.p7s\"";
    let zip = replaced(good, own, "application/zip; name=\"invoice.zip\"");
    assert_eq!(found(&zip), (Found::default(), false));
    // The same signature, more bytes behind it.
    use base64::Engine;
    let text = String::from_utf8(good.to_vec()).unwrap();
    let at = text.find("filename=\"smime.p7s\"").unwrap();
    let start = at + text[at..].find("\n\n").or_else(|| text[at..].find("\r\n\r\n")).unwrap();
    let end = start + text[start..].find("--b1--").unwrap();
    let engine = base64::engine::general_purpose::STANDARD;
    let mut bytes = engine.decode(text[start..end].split_whitespace().collect::<String>()).unwrap();
    let with = |bytes: &[u8]| format!("{}\r\n\r\n{}\r\n{}", &text[..start], engine.encode(bytes), &text[end..]).into_bytes();
    assert_eq!(found(&with(&bytes)).0, Found::Signed);
    bytes.extend_from_slice(b"PK\x03\x04 a whole file");
    assert_eq!(found(&with(&bytes)), (Found::default(), false));
    let named = replaced(&replaced(good, "name=\"smime.p7s\"", "name=\"contract.pdf\""), "filename=\"smime.p7s\"", "filename=\"contract.pdf\"");
    assert_eq!(found(&named).0, Found::Signed);
    assert!(crate::reading::read_bytes(&named).unwrap().attachments.is_empty());
}

#[test]
fn the_shipped_authorities_are_read() {
    let shipped = pems(SHIPPED.as_bytes());
    assert!(shipped.len() >= 80 && anchors(&shipped).len() == shipped.len(), "{}", shipped.len());
    assert!(shipped.iter().all(|der| Certificate::read(der).is_some_and(|c| !c.authority.is_empty())));
}

/// The line of the message's full head, and the certificate's details.
#[test]
fn a_signature_is_said_in_a_line() {
    let tr = crate::i18n::Translator::new("fr");
    let said = |raw: &[u8]| {
        let (_, seen) = open(raw, &known()).unwrap();
        crate::view::smime_line(&seen, &tr)
    };
    let good = said(mail!("good"));
    assert_eq!((good.line.as_str(), good.fine, good.author, good.author_by), ("Signé par Jeanne Martin <jeanne@example.org>", true, true, "smime"));
    let certificate = &good.certificates[0];
    assert!(!certificate.kept && certificate.lines.iter().any(|l| l.ends_with("Example Mail CA")) && certificate.lines.iter().any(|l| l.contains("1er janvier 2099")), "{certificate:?}");
    let bad = said(&replaced(mail!("good"), "14:00", "15:00"));
    assert_eq!((bad.line.as_str(), bad.fine, bad.author, bad.author_by), ("La signature ne correspond pas au courriel", false, false, ""));
    assert!(said(mail!("unknown")).certificates[0].lines.contains(&"Autorité non reconnue".to_string()));
    let sealed = said(mail!("encrypted"));
    assert!(sealed.encrypted && !sealed.fine && sealed.line.contains("pour un certificat qui n’est pas ici"));
}

/// A stranger's bytes: cut anywhere, changed anywhere, nested without end, they are read or
/// not, and nothing breaks nor waits.
#[test]
fn hostile_bytes_are_refused_quickly() {
    let started = std::time::Instant::now();
    let message = mail_parser::MessageParser::default().parse(mail!("inside")).unwrap();
    let der = message.parts[0].contents().to_vec();
    let wrap = |der: &[u8]| {
        use base64::Engine;
        format!("From: a@example.org\r\nMIME-Version: 1.0\r\nContent-Type: application/pkcs7-mime; smime-type=signed-data\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n", base64::engine::general_purpose::STANDARD.encode(der)).into_bytes()
    };
    for cut in 0..der.len() {
        if let Some((_, seen)) = open(&wrap(&der[..cut]), &known()) {
            assert!(!seen.signatures.iter().any(|s| s.found == Found::Signed), "cut at {cut}");
        }
    }
    for at in (0..der.len()).step_by(3) {
        let mut changed = der.clone();
        changed[at] ^= 0x41;
        let _ = open(&wrap(&changed), &known());
    }
    let mut deep = vec![];
    for _ in 0..10_000 {
        deep.extend_from_slice(&[0x30, 0x80]);
    }
    assert!(ber::read(&deep).is_none());
    let many: Vec<u8> = std::iter::once([0x30, 0x80]).chain((0..600_000).map(|_| [0x05, 0x00])).chain(std::iter::once([0, 0])).flatten().collect();
    assert!(ber::read(&many).is_none());
    assert!(ber::read(&[0x30, 0x84, 0xff, 0xff, 0xff, 0xff]).is_none());
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}
