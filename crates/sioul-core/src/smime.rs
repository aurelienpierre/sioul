// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! S/MIME (RFC 8551), read and checked: who signed a message, and whether that is its
//! sender. Your own certificates, which open what is encrypted to them, sign and encrypt, are
//! in `own`.
//!
//! - **Nothing of the network**: no revocation list, no OCSP, no missing certificate fetched,
//!   whatever address a certificate names. Whoever made the certificate chose those addresses.
//! - **One answer for the whole message**: a signature counts when the message's root is
//!   `multipart/signed` with exactly the signed part and its signature, or the form that
//!   carries its text inside. A signed part under another layer says nothing.
//! - **What is shown is what was signed**: for the inside form, the very bytes checked. A
//!   detached signature that brings a content of its own is not counted, nor one without
//!   signed attributes.
//! - **Judged on the day it arrived** (`arrival`): a message does not turn bad when its
//!   certificate expires.
//! - **Within bounds**: strangers wrote these bytes (`MAX_SIGNATURE`, `MAX_CERTIFICATES`,
//!   `MAX_SIGNERS`, and `ber`'s depth and count).
//!
//! The structures are read by the small reader below (`ber`), which takes BER as mail
//! programs stream it; the signatures and the chains are checked by `webpki` with `ring`, as
//! every TLS connection of Sioul is.

pub mod own;

use crate::files::Probe as _;
use crate::pgp::{canonical, kind_of, message_mark, outer_headers, sole_sender, write_key};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use webpki::ring as algorithms;
use pki_types::{CertificateDer, SignatureVerificationAlgorithm, TrustAnchor, UnixTime};

/// A detached signature larger than this is left unread.
const MAX_SIGNATURE: usize = 1024 * 1024;
/// More certificates carried than this: left unread.
const MAX_CERTIFICATES: usize = 64;
/// More signers than this: left unread.
const MAX_SIGNERS: usize = 4;

/// The authorities Mozilla trusts to vouch for e-mail addresses (tools/email-authorities.py):
/// never those of the web's sites, another list.
const SHIPPED: &str = include_str!("../data/email-authorities.pem");
/// The same list as the system keeps it, current between two versions of Sioul, with what an
/// administrator added (Fedora and its family).
#[cfg(target_os = "linux")]
const SYSTEM: &str = "/etc/pki/ca-trust/extracted/pem/email-ca-bundle.pem";

mod oid {
    pub const DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 7, 1];
    pub const SIGNED: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 7, 2];
    pub const ENVELOPED: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 7, 3];
    pub const AUTH_ENVELOPED: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 9, 16, 1, 23];
    pub const CONTENT_TYPE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 9, 3];
    pub const MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 9, 4];
    pub const EMAIL_ADDRESS: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 9, 1];
    pub const SIGNING_TIME: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 9, 5];
    pub const CAPABILITIES: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 9, 15];
    pub const AES256_GCM: &[u8] = &[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 1, 46];
    pub const MD5: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 2, 5];
    pub const SHA1: &[u8] = &[0x2b, 14, 3, 2, 26];
    pub const SHA256: &[u8] = &[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 1];
    pub const SHA384: &[u8] = &[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 2];
    pub const SHA512: &[u8] = &[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 2, 3];
    pub const RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 1];
    /// md5WithRSAEncryption, then sha1WithRSAEncryption.
    pub const RSA_MD5: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 4];
    pub const RSA_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 5];
    pub const RSA_PSS: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 10];
    pub const RSA_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 11];
    pub const RSA_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 12];
    pub const RSA_SHA512: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 13];
    pub const EC_KEY: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1];
    pub const ECDSA_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 1];
    pub const ECDSA_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
    pub const ECDSA_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 3];
    pub const ED25519: &[u8] = &[0x2b, 0x65, 0x70];
    pub const COMMON_NAME: &[u8] = &[0x55, 4, 3];
    pub const ORGANISATION: &[u8] = &[0x55, 4, 10];
    pub const SUBJECT_NAMES: &[u8] = &[0x55, 0x1d, 17];
    pub const KEY_IDENTIFIER: &[u8] = &[0x55, 0x1d, 14];
    pub const KEY_USAGE: &[u8] = &[0x55, 0x1d, 15];
    pub const USES: &[u8] = &[0x55, 0x1d, 37];
    pub const BASIC_CONSTRAINTS: &[u8] = &[0x55, 0x1d, 19];
    pub const POLICIES: &[u8] = &[0x55, 0x1d, 32];
    /// emailProtection, as an extended key usage.
    pub const FOR_EMAIL: &[u8] = &[0x2b, 6, 1, 5, 5, 7, 3, 4];
    /// 2.23.140.1.5: the CA/Browser Forum's S/MIME policies, their type then their generation after it.
    pub const SMIME_POLICY: &[u8] = &[0x67, 0x81, 0x0c, 1, 5];
}

/// BER and DER, as little as S/MIME and its certificates need: lengths that are said or not,
/// strings in pieces; read into a tree that borrows from the bytes.
mod ber {
    use std::borrow::Cow;

    /// Deeper than this, or with more parts than this, nothing is read.
    const DEEPEST: usize = 32;
    const MOST: usize = 400_000;

    pub const INTEGER: u8 = 0x02;
    pub const BITS: u8 = 0x03;
    pub const OCTETS: u8 = 0x04;
    pub const OID: u8 = 0x06;
    pub const SEQUENCE: u8 = 0x30;
    pub const SET: u8 = 0x31;

    #[derive(Debug)]
    pub struct Node<'a> {
        pub tag: u8,
        /// As it came, its tag and its length included.
        pub whole: &'a [u8],
        /// Its content, when it is not made of parts.
        pub body: &'a [u8],
        pub parts: Vec<Node<'a>>,
    }

    /// The one value `bytes` hold; what follows it (a file's padding) is left out.
    pub fn read(bytes: &[u8]) -> Option<Node<'_>> {
        let mut left = MOST;
        node(bytes, 0, &mut left).map(|(node, _)| node)
    }

    /// The one value `bytes` hold, nothing after it but the blank end of a file.
    pub fn read_alone(bytes: &[u8]) -> Option<Node<'_>> {
        let mut left = MOST;
        let (node, length) = node(bytes, 0, &mut left)?;
        bytes[length..].iter().all(|b| matches!(b, 0 | b'\r' | b'\n' | b' ')).then_some(node)
    }

    /// The value at the start of `bytes`, and how long it is.
    fn node<'a>(bytes: &'a [u8], depth: usize, left: &mut usize) -> Option<(Node<'a>, usize)> {
        if depth > DEEPEST || *left == 0 {
            return None;
        }
        *left -= 1;
        let (tag, first) = (*bytes.first()?, *bytes.get(1)?);
        // A tag of several bytes: nothing read here has one.
        if tag & 0x1f == 0x1f {
            return None;
        }
        let made = tag & 0x20 != 0;
        let (start, length) = match first {
            0..=0x7f => (2, Some(usize::from(first))),
            0x80 => (2, None),
            0x81..=0x84 => {
                let more = usize::from(first & 0x7f);
                (2 + more, Some(bytes.get(2..2 + more)?.iter().fold(0usize, |sum, b| (sum << 8) | usize::from(*b))))
            }
            _ => return None,
        };
        let mut parts = Vec::new();
        if let Some(length) = length {
            let end = start.checked_add(length)?;
            let body = bytes.get(start..end)?;
            let mut at = 0;
            while made && at < body.len() {
                let (part, long) = node(&body[at..], depth + 1, left)?;
                parts.push(part);
                at += long;
            }
            return Some((Node { tag, whole: &bytes[..end], body, parts }, end));
        }
        // No length said: its parts until two zeros.
        if !made {
            return None;
        }
        let mut at = start;
        while bytes.get(at..at + 2)? != [0, 0] {
            let (part, long) = node(&bytes[at..], depth + 1, left)?;
            parts.push(part);
            at += long;
        }
        Some((Node { tag, whole: &bytes[..at + 2], body: &bytes[start..at], parts }, at + 2))
    }

    /// The bytes that say a length, as short as can be.
    pub fn length(out: &mut Vec<u8>, length: usize) {
        if length < 0x80 {
            out.push(length as u8);
        } else {
            let bytes: Vec<u8> = length.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect();
            out.push(0x80 | bytes.len() as u8);
            out.extend(bytes);
        }
    }

    impl<'a> Node<'a> {
        pub fn is(&self, tag: u8) -> Option<&Self> {
            (self.tag == tag).then_some(self)
        }

        /// The bytes of a string of octets, in one piece or several.
        pub fn octets(&self) -> Option<Cow<'a, [u8]>> {
            match self.tag {
                OCTETS => Some(Cow::Borrowed(self.body)),
                0x24 => {
                    let mut whole = Vec::with_capacity(self.body.len());
                    for part in &self.parts {
                        whole.extend_from_slice(&part.octets()?);
                    }
                    Some(Cow::Owned(whole))
                }
                _ => None,
            }
        }

        /// The same value in DER, its lengths said, as short as can be; `tag` in its tag's place.
        pub fn der(&self, tag: u8) -> Vec<u8> {
            let body: Cow<[u8]> = if self.tag & 0x20 == 0 { Cow::Borrowed(self.body) } else { Cow::Owned(self.parts.iter().flat_map(|part| part.der(part.tag)).collect()) };
            let mut out = vec![tag];
            length(&mut out, body.len());
            out.extend_from_slice(&body);
            out
        }
    }
}

use ber::Node;

/// What a certificate says, for who reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Certificate {
    /// Its SHA-256 fingerprint, in hexadecimal.
    pub fingerprint: String,
    /// The name it carries, "" when it carries only an address.
    pub name: String,
    pub organisation: String,
    /// The addresses it names, lowercase.
    pub addresses: Vec<String>,
    /// Who issued it.
    pub authority: String,
    /// Valid from and until, in seconds since 1970.
    pub from: i64,
    pub until: i64,
    /// What its authority checked, as its policy says: "mailbox", "organisation", "sponsor"
    /// (a person within an organisation), "individual"; "" when it does not say.
    pub checked: String,
    /// It may vouch for other certificates.
    pub ca: bool,
    #[serde(skip)]
    signs: bool,
    /// Its key may be given a message's key (keyEncipherment, keyAgreement).
    #[serde(skip)]
    enciphers: bool,
    /// Its authority made it for e-mail (emailProtection).
    #[serde(skip)]
    for_email: bool,
    /// Its address stands in its holder's name alone, where no authority's limits are looked at.
    #[serde(skip)]
    named_alone: bool,
    /// The bits of its RSA key; none for another kind.
    #[serde(skip)]
    rsa: Option<usize>,
    #[serde(skip)]
    issuer_der: Vec<u8>,
    #[serde(skip)]
    subject_der: Vec<u8>,
    #[serde(skip)]
    serial: Vec<u8>,
    /// Its key's identifier, the other way a signature names its certificate.
    #[serde(skip)]
    key: Vec<u8>,
    #[serde(skip)]
    pub der: Vec<u8>,
}

impl Certificate {
    /// The certificate `der` holds.
    pub fn read(der: &[u8]) -> Option<Certificate> {
        let root = ber::read(der)?;
        let mut fields = root.is(ber::SEQUENCE)?.parts.first()?.is(ber::SEQUENCE)?.parts.iter().peekable();
        fields.next_if(|f| f.tag == 0xa0);
        let serial = fields.next()?.is(ber::INTEGER)?.body.to_vec();
        fields.next()?;
        let issuer = fields.next()?.is(ber::SEQUENCE)?;
        let [from, until] = &fields.next()?.is(ber::SEQUENCE)?.parts[..] else { return None };
        let subject = fields.next()?.is(ber::SEQUENCE)?;
        let key = fields.next()?.is(ber::SEQUENCE)?;
        let mut read = Certificate {
            fingerprint: crate::invoice::kept::sha256(root.whole),
            name: named(subject, oid::COMMON_NAME).unwrap_or_default(),
            organisation: named(subject, oid::ORGANISATION).unwrap_or_default(),
            authority: named(issuer, oid::COMMON_NAME).or_else(|| named(issuer, oid::ORGANISATION)).unwrap_or_default(),
            from: moment(from)?,
            until: moment(until)?,
            signs: true,
            enciphers: true,
            rsa: rsa_bits(key),
            issuer_der: issuer.whole.to_vec(),
            subject_der: subject.whole.to_vec(),
            serial,
            der: root.whole.to_vec(),
            ..Certificate::default()
        };
        let extensions = fields.find(|f| f.tag == 0xa3).and_then(|f| f.parts.first());
        for extension in extensions.map(|e| e.parts.iter()).into_iter().flatten() {
            let (Some(id), Some(value)) = (extension.parts.first(), extension.parts.last().and_then(Node::octets)) else { continue };
            let Some(value) = ber::read(&value) else { continue };
            match id.body {
                oid::SUBJECT_NAMES => read.addresses.extend(value.parts.iter().filter(|n| n.tag == 0x81).filter_map(|n| address(n.body))),
                oid::KEY_IDENTIFIER => read.key = value.body.to_vec(),
                oid::KEY_USAGE => {
                    let bits = value.body.get(1).copied().unwrap_or_default();
                    (read.signs, read.enciphers) = (bits & 0xc0 != 0, bits & 0x28 != 0);
                }
                oid::USES => read.for_email = value.parts.iter().any(|u| u.body == oid::FOR_EMAIL),
                oid::BASIC_CONSTRAINTS => read.ca = value.parts.first().is_some_and(|p| p.tag == 1 && p.body.first().is_some_and(|b| *b != 0)),
                oid::POLICIES => {
                    let kind = value.parts.iter().filter_map(|p| p.parts.first()?.body.strip_prefix(oid::SMIME_POLICY)?.first().copied()).next();
                    read.checked = kind.and_then(|k| ["mailbox", "organisation", "sponsor", "individual"].get(usize::from(k).checked_sub(1)?)).copied().unwrap_or_default().to_string();
                }
                _ => {}
            }
        }
        // The older way, the address in the holder's name: no authority's limits are checked on it.
        if read.addresses.is_empty() {
            read.named_alone = true;
            read.addresses.extend(value_of(subject, oid::EMAIL_ADDRESS).and_then(|n| address(n.body)));
        }
        if read.addresses.iter().any(|a| a.eq_ignore_ascii_case(read.name.trim())) {
            read.name.clear();
        }
        Some(read)
    }

    /// Whether it names `address`.
    pub fn names(&self, address: &str) -> bool {
        self.addresses.iter().any(|a| a.eq_ignore_ascii_case(address.trim()))
    }

    fn vouches_for_itself(&self) -> bool {
        self.issuer_der == self.subject_der
    }

    /// Whether one that says it may vouch for others may be someone's own all the same, as
    /// `openssl req -x509` makes them: it vouches for itself, names an address, and its key may
    /// sign or open mail.
    pub fn may_be_own(&self) -> bool {
        self.vouches_for_itself() && !self.addresses.is_empty() && (self.signs || self.enciphers)
    }

    fn valid_at(&self, when: i64) -> bool {
        self.from <= when && when <= self.until
    }

    /// Who it says signed: "Jeanne Martin <jeanne@example.org>", or what it has of it.
    pub fn holder(&self) -> String {
        let name = if self.name.is_empty() { &self.organisation } else { &self.name };
        match (name.is_empty(), self.addresses.first()) {
            (false, Some(address)) => format!("{name} <{address}>"),
            (true, Some(address)) => address.clone(),
            _ => name.clone(),
        }
    }
}

/// An address of a certificate: letters of the Internet's mail alone, never a control nor a space.
fn address(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    (text.len() <= 254 && text.contains('@') && text.chars().all(|c| c.is_ascii_graphic())).then(|| text.to_ascii_lowercase())
}

/// The value named `id` in a certificate's name.
fn value_of<'n, 'a>(name: &'n Node<'a>, id: &[u8]) -> Option<&'n Node<'a>> {
    name.parts.iter().flat_map(|set| set.parts.iter()).find(|pair| pair.parts.first().is_some_and(|i| i.body == id)).and_then(|pair| pair.parts.get(1))
}

/// The same, as words: one line, bounded, without what would hide or turn them.
fn named(name: &Node, id: &[u8]) -> Option<String> {
    let value = value_of(name, id)?;
    let text = if value.tag == 0x1e {
        String::from_utf16_lossy(&value.body.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(value.body).to_string()
    };
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '<' | '>');
    let text: String = text.chars().map(|c| if hidden(c) { ' ' } else { c }).take(120).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

/// A certificate's date, in seconds since 1970.
fn moment(node: &Node) -> Option<i64> {
    let text = std::str::from_utf8(node.body).ok()?;
    let (year, rest) = match node.tag {
        0x17 => {
            let year: i16 = text.get(..2)?.parse().ok()?;
            (if year < 50 { 2000 + year } else { 1900 + year }, text.get(2..)?)
        }
        0x18 => (text.get(..4)?.parse().ok()?, text.get(4..)?),
        _ => return None,
    };
    let two = |at: usize| rest.get(at..at + 2).and_then(|t| t.parse::<i8>().ok());
    let date = jiff::civil::DateTime::new(year, two(0)?, two(2)?, two(4)?, two(6)?, two(8).unwrap_or(0), 0).ok()?;
    Some(date.to_zoned(jiff::tz::TimeZone::UTC).ok()?.timestamp().as_second())
}

/// The bits of an RSA key, from a certificate's public key.
fn rsa_bits(key: &Node) -> Option<usize> {
    if key.parts.first()?.parts.first()?.body != oid::RSA {
        return None;
    }
    let bits = key.parts.get(1)?.is(ber::BITS)?.body.get(1..)?;
    let modulus = ber::read(bits)?.parts.first()?.body.iter().skip_while(|b| **b == 0).copied().collect::<Vec<u8>>();
    Some(modulus.len() * 8 - modulus.first()?.leading_zeros() as usize)
}

/// What a signature proved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Found {
    /// Good, by a certificate recognised or kept that names an address the message is from.
    Signed,
    /// Good, by a certificate recognised or kept that names another address.
    Other,
    /// Good, by a certificate no authority Sioul knows vouches for, and not kept before; or by
    /// one the person stopped keeping.
    Unknown,
    /// Its certificate was not valid on the day the message arrived.
    NotValid,
    /// It does not match the message.
    Bad,
    /// Made in a way that proves nothing any more (SHA-1, MD5, a short RSA key).
    Old,
    /// Not checked: past the bounds, or in a shape Sioul does not count.
    #[default]
    Unread,
}

/// One signature of a message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Signature {
    pub found: Found,
    /// It proves who wrote the message: [`Found::Signed`], by the message's one sender.
    pub author: bool,
    /// Its certificate, when it was found.
    pub certificate: Option<Certificate>,
    /// An authority Sioul knows vouches for the certificate.
    pub recognised: bool,
    /// The day the certificate was kept, "" when it is not.
    pub kept: String,
    /// The person stopped keeping its certificate: it proves nobody, whoever vouches for it.
    pub refused: bool,
    /// The signer's program reads AES-GCM, as the signature announces.
    #[serde(skip)]
    gcm: bool,
    /// When it was made (seconds since 1970), when that is long before or after the message arrived.
    pub made: Option<i64>,
}

/// What S/MIME says of a message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Seen {
    pub encrypted: bool,
    /// Why it stays closed, when it is encrypted and did not open.
    pub closed: own::Closed,
    pub signatures: Vec<Signature>,
    /// The certificates of authorities the signatures carried, kept once one of them is recognised.
    #[serde(skip)]
    carried: Vec<Vec<u8>>,
}

/// Whether a message might be signed or encrypted with S/MIME, as its own headers say: cheap,
/// before anything is read.
pub fn looks_protected(raw: &[u8]) -> bool {
    raw[..crate::pgp::header_end(raw)].windows(5).any(|w| w.eq_ignore_ascii_case(b"pkcs7"))
}

/// Whether a message is encrypted with S/MIME, at its root. Nothing is opened.
pub fn is_encrypted(raw: &[u8]) -> bool {
    let encrypted = || {
        let message = mail_parser::MessageParser::default().parse(raw)?;
        let root = message.parts.first()?;
        matches!(kind_of(root).0.as_str(), "application/pkcs7-mime" | "application/x-pkcs7-mime").then_some(())?;
        let kind = ber::read(root.contents())?.is(ber::SEQUENCE)?.parts.first()?.body.to_vec();
        Some(kind == oid::ENVELOPED || kind == oid::AUTH_ENVELOPED)
    };
    looks_protected(raw) && encrypted().unwrap_or(false)
}

/// Opens an S/MIME message, `certificates` known: the message as it reads, when its text is
/// inside its signature, and what was found; none when it is not one. An encrypted one stays closed.
pub fn open(raw: &[u8], certificates: &Certificates) -> Option<(Option<Vec<u8>>, Seen)> {
    open_with(raw, certificates, &[], &|_| None)
}

/// [`open`], an encrypted message opened with your certificates `own`, whose keys open with
/// what `passphrase` gives. Encryption counts at the message's root alone; what is under it may
/// be signed, and is checked the same way.
pub fn open_with(raw: &[u8], certificates: &Certificates, own: &[own::Own], passphrase: &own::Passphrase) -> Option<(Option<Vec<u8>>, Seen)> {
    if !looks_protected(raw) {
        return None;
    }
    let mark = message_mark(raw);
    let (body, bytes) = {
        let message = mail_parser::MessageParser::default().parse(raw)?;
        let root = message.parts.first()?;
        if !matches!(kind_of(root).0.as_str(), "application/pkcs7-mime" | "application/x-pkcs7-mime") {
            return signed(raw, &mark, certificates);
        }
        (root.raw_body_offset() as usize, root.contents().to_vec())
    };
    let tree = ber::read(&bytes)?;
    let id = tree.is(ber::SEQUENCE)?.parts.first()?.is(ber::OID)?.body;
    if id != oid::ENVELOPED && id != oid::AUTH_ENVELOPED {
        return signed(raw, &mark, certificates);
    }
    let content = match own::opened(&tree, own, passphrase) {
        Ok(content) => content,
        Err(closed) => return Some((None, Seen { encrypted: true, closed, ..Seen::default() })),
    };
    let clear = as_it_reads(raw, body, &content, &[]);
    let (inside, seen) = looks_protected(&clear).then(|| signed(&clear, &mark, certificates)).flatten().unwrap_or_default();
    Some((Some(inside.unwrap_or(clear)), Seen { encrypted: true, ..seen }))
}

/// A signed message (its mark `mark`), checked: [`open`] without what encryption adds.
fn signed(raw: &[u8], mark: &str, certificates: &Certificates) -> Option<(Option<Vec<u8>>, Seen)> {
    let message = mail_parser::MessageParser::default().parse(raw)?;
    let root = message.parts.first()?;
    let (kind, protocol) = kind_of(root);
    let when = arrival(&message);
    let judge = Judge { senders: senders(&message), sole: sole_sender(raw), when, mark: mark.to_string(), certificates };
    if matches!(kind.as_str(), "application/pkcs7-mime" | "application/x-pkcs7-mime") {
        let bytes = root.contents();
        let tree = ber::read(bytes)?;
        let signed = Signed::of(&tree)?;
        let content = signed.content.as_ref()?;
        let seen = judge.seen(&signed, &[content]);
        return Some((Some(as_it_reads(raw, root.raw_body_offset() as usize, content, &[])), seen));
    }
    if kind == "multipart/signed" && matches!(protocol.as_str(), "application/pkcs7-signature" | "application/x-pkcs7-signature") {
        // The signed part and its signature, nothing beside: a third part would read as signed.
        let [part, signature] = root.sub_parts()?.iter().filter_map(|&id| message.parts.get(id as usize)).collect::<Vec<_>>()[..] else { return None };
        let data = canonical(raw.get(part.raw_header_offset() as usize..part.raw_end_offset() as usize)?);
        // The line break before the boundary is the boundary's: checked with and without it.
        let ways = [&data[..], data.strip_suffix(b"\r\n").unwrap_or(&data)];
        let unread = || Seen { signatures: vec![Signature::default()], ..Seen::default() };
        let bytes = signature.contents();
        if bytes.len() > MAX_SIGNATURE {
            return Some((None, unread()));
        }
        // A signature by its type, and nothing more in it: a file sent there would be read as signed.
        let Some(tree) = is_signature(signature).then(|| ber::read_alone(bytes)).flatten() else { return Some((None, unread())) };
        let Some(signed) = Signed::of(&tree).filter(|s| s.content.is_none()) else { return Some((None, unread())) };
        return Some((None, judge.seen(&signed, &ways)));
    }
    None
}

/// Whether its name says it signs a document: « contract.pdf.p7s ». Any other name is only what the sender called it.
fn of_document(part: &mail_parser::MessagePart<'_>) -> bool {
    use mail_parser::MimeHeaders;
    part.attachment_name().and_then(|name| name.rsplit_once('.')).is_some_and(|(stem, last)| last.eq_ignore_ascii_case("p7s") && Path::new(stem).extension().is_some())
}

fn is_signature(part: &mail_parser::MessagePart<'_>) -> bool {
    matches!(kind_of(part).0.as_str(), "application/pkcs7-signature" | "application/x-pkcs7-signature")
}

/// The part of a signed message that is its signature, whatever the name it gives itself:
/// nothing that was attached. One named after a document (« contract.pdf.p7s ») stays shown.
pub fn signature_part<'m, 'x>(message: &'m mail_parser::Message<'x>) -> Option<&'m mail_parser::MessagePart<'x>> {
    let root = message.parts.first()?;
    let (kind, protocol) = kind_of(root);
    if kind != "multipart/signed" || !matches!(protocol.as_str(), "application/pkcs7-signature" | "application/x-pkcs7-signature") {
        return None;
    }
    message.parts.get(*root.sub_parts()?.get(1)? as usize).filter(|part| is_signature(part) && !of_document(part))
}

/// A message whose text is inside its signature, as it reads: nothing is checked here. For
/// what reads a message's words (a list, a search, an agent). None for any other.
pub fn inside(raw: &[u8]) -> Option<Vec<u8>> {
    if !looks_protected(raw) {
        return None;
    }
    let message = mail_parser::MessageParser::default().parse(raw)?;
    let root = message.parts.first()?;
    matches!(kind_of(root).0.as_str(), "application/pkcs7-mime" | "application/x-pkcs7-mime").then_some(())?;
    let tree = ber::read(root.contents())?;
    let content = Signed::of(&tree)?.content?;
    Some(as_it_reads(raw, root.raw_body_offset() as usize, &content, &[]))
}

/// A message as everything that reads its words takes it: its text out of its signature when
/// it is inside ([`inside`]), or out of an OpenPGP armor that encrypts nothing
/// ([`crate::pgp::unsealed`]), else as it came.
pub fn plain(raw: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    inside(raw).or_else(|| crate::pgp::unsealed(raw)).map_or(std::borrow::Cow::Borrowed(raw), std::borrow::Cow::Owned)
}

/// The message's own headers, then what was inside with its content's headers alone: a sender
/// or a check's result written inside is no header of the message. `too`: the other headers, in
/// lower case, taken from inside.
pub(crate) fn as_it_reads(raw: &[u8], body: usize, content: &[u8], too: &[&str]) -> Vec<u8> {
    // The head's line ends made whole; the body as it came: a binary part in it may hold any byte.
    let blank = |at: usize| content[at..].starts_with(b"\n") || content[at..].starts_with(b"\r\n");
    let end = if blank(0) { 0 } else { content.iter().enumerate().find(|(at, b)| **b == b'\n' && blank(at + 1)).map_or(content.len(), |(at, _)| at + 1) };
    let head = canonical(&content[..end]);
    let mut out = outer_headers(raw, body);
    let mut keep = false;
    for line in head.split_inclusive(|b| *b == b'\n') {
        if !line.starts_with(b" ") && !line.starts_with(b"\t") {
            let name = String::from_utf8_lossy(line.split(|b| *b == b':').next().unwrap_or_default()).trim().to_ascii_lowercase();
            // A line with no colon is no header: what is folded under it would be read as one.
            keep = line.contains(&b':') && (name.starts_with("content-") || too.contains(&name.as_str()));
        }
        if keep {
            out.extend_from_slice(line);
        }
    }
    out.extend_from_slice(b"\r\n");
    let rest = &content[end..];
    out.extend_from_slice(rest.strip_prefix(b"\r\n").or_else(|| rest.strip_prefix(b"\n")).unwrap_or(rest));
    out
}

/// The day a message arrived: its provider's own line at the top, else the day it says it was
/// written, else now.
fn arrival(message: &mail_parser::Message<'_>) -> i64 {
    // The first line of the head: `mail-parser` would give the last, which the sender may have written.
    let head = crate::headers::RawHeaders::parse(message.raw_message());
    let received = head.first("Received").and_then(|line| line.rsplit(';').next()).and_then(|date| mail_parser::DateTime::parse_rfc822(date.trim())).map(|d| d.to_timestamp());
    received.or_else(|| message.date().map(mail_parser::DateTime::to_timestamp)).unwrap_or_else(|| jiff::Timestamp::now().as_second())
}

/// Every address a message says it is from.
fn senders(message: &mail_parser::Message<'_>) -> Vec<String> {
    message.from().map(|from| from.iter().filter_map(|a| a.address().map(|a| a.trim().to_string())).collect()).unwrap_or_default()
}

/// A signature's structure (RFC 5652, SignedData).
struct Signed<'n, 'a> {
    /// What it signs, when it carries it.
    content: Option<std::borrow::Cow<'a, [u8]>>,
    certificates: Vec<&'n [u8]>,
    signers: Vec<&'n Node<'a>>,
}

impl<'n, 'a> Signed<'n, 'a> {
    fn of(tree: &'n Node<'a>) -> Option<Self> {
        let [id, wrapped] = &tree.is(ber::SEQUENCE)?.parts[..] else { return None };
        if id.body != oid::SIGNED {
            return None;
        }
        let parts = &wrapped.is(0xa0)?.parts.first()?.is(ber::SEQUENCE)?.parts;
        let inner = parts.get(2)?.is(ber::SEQUENCE)?;
        // Anything but plain data (a timestamp, another signature) is not a message.
        if inner.parts.first()?.body != oid::DATA {
            return None;
        }
        let content = match inner.parts.get(1) {
            Some(wrapped) => Some(wrapped.is(0xa0)?.parts.first()?.octets()?),
            None => None,
        };
        let certificates = parts[3..].iter().find(|p| p.tag == 0xa0).map(|p| p.parts.iter().filter(|c| c.tag == ber::SEQUENCE).map(|c| c.whole).collect()).unwrap_or_default();
        let signers = parts.last()?.is(ber::SET)?.parts.iter().collect();
        Some(Signed { content, certificates, signers })
    }
}

/// What a signature is held against.
struct Judge<'c> {
    senders: Vec<String>,
    sole: Option<String>,
    when: i64,
    mark: String,
    certificates: &'c Certificates,
}

impl Judge<'_> {
    /// Each signature of `signed` over one of `ways` (the same bytes, as they may have been signed).
    fn seen(&self, signed: &Signed, ways: &[&[u8]]) -> Seen {
        if signed.certificates.len() > MAX_CERTIFICATES || signed.signers.len() > MAX_SIGNERS {
            return Seen { signatures: vec![Signature::default()], ..Seen::default() };
        }
        let carried: Vec<Certificate> = signed.certificates.iter().filter_map(|der| Certificate::read(der)).collect();
        let mut signatures: Vec<Signature> = signed.signers.iter().map(|signer| self.signature(signer, &carried, ways).unwrap_or_default()).collect();
        // Signed by nobody: said as a signature not checked, never as nothing.
        if signatures.is_empty() {
            signatures.push(Signature::default());
        }
        // The certificates between a recognised signer and its authority, for a later message without them.
        let carried = if signatures.iter().any(|s| s.recognised) { carried.into_iter().filter(|c| c.ca && !c.vouches_for_itself()).map(|c| c.der).collect() } else { Vec::new() };
        Seen { signatures, carried, ..Seen::default() }
    }

    /// One signer (RFC 5652, SignerInfo); none when it is in no shape to be checked.
    fn signature(&self, signer: &Node, carried: &[Certificate], ways: &[&[u8]]) -> Option<Signature> {
        let mut fields = signer.is(ber::SEQUENCE)?.parts.iter().skip(1).peekable();
        let who = fields.next()?;
        let digest = fields.next()?.parts.first()?.body;
        let attributes = fields.next_if(|f| f.tag == 0xa0);
        let method = fields.next()?.parts.first()?.body;
        let signature = fields.next()?.octets()?;
        // By its issuer and its number, or by its key's identifier.
        let named = |c: &&Certificate| match &who.parts[..] {
            [issuer, serial] if who.tag == ber::SEQUENCE => c.issuer_der == issuer.whole && c.serial == serial.body,
            _ => who.tag == 0x80 && !c.key.is_empty() && c.key == who.body,
        };
        let certificate = carried.iter().chain(self.certificates.kept.iter().map(|k| &k.certificate)).find(named)?;
        let said = |found| Signature { found, certificate: Some(certificate.clone()), ..Signature::default() };
        if matches!(digest, oid::MD5 | oid::SHA1) || matches!(method, oid::RSA_MD5 | oid::RSA_SHA1 | oid::ECDSA_SHA1) || certificate.rsa.is_some_and(|bits| bits < 2048) {
            return Some(said(Found::Old));
        }
        let attributes = attributes?;
        let one = |id: &[u8]| {
            let mut found = attributes.parts.iter().filter(|a| a.parts.first().is_some_and(|i| i.body == id));
            let values = &found.next()?.parts.get(1)?.is(ber::SET)?.parts;
            (found.next().is_none() && values.len() == 1).then(|| &values[0])
        };
        if one(oid::CONTENT_TYPE)?.is(ber::OID)?.body != oid::DATA || !certificate.signs {
            return None;
        }
        let signed_digest = one(oid::MESSAGE_DIGEST)?.octets()?;
        let mut matches = false;
        for way in ways {
            matches |= digest_of(digest, way)? == *signed_digest;
        }
        let candidates = methods(method, digest)?;
        let der = CertificateDer::from(certificate.der.as_slice());
        let end = webpki::EndEntityCert::try_from(&der).ok()?;
        let signed_bytes = attributes.der(ber::SET);
        if !matches || !candidates.iter().any(|way| end.verify_signature(*way, &signed_bytes, &signature).is_ok()) {
            return Some(said(Found::Bad));
        }
        if !certificate.valid_at(self.when) {
            return Some(said(Found::NotValid));
        }
        // One the person stopped keeping proves nobody, its authority recognised or not.
        let refused = self.certificates.refused.contains(&certificate.fingerprint);
        let recognised = !refused && certificate.for_email && !certificate.named_alone && self.recognised(&end, carried);
        let kept = self.certificates.kept.iter().find(|k| !refused && k.certificate.der == certificate.der);
        // Kept from another message than this one, or chosen: the same as before, for the
        // addresses it was kept for alone.
        let before = kept.is_some_and(|k| k.message != self.mark);
        let speaks = |address: &str| certificate.names(address) && (recognised || kept.is_some_and(|k| k.serves(address)));
        let from = self.senders.iter().any(|a| speaks(a));
        let found = match (recognised || before, from) {
            (false, _) => Found::Unknown,
            (true, true) => Found::Signed,
            (true, false) => Found::Other,
        };
        // What the signer's program reads (RFC 8551, SMIMECapabilities).
        let gcm = one(oid::CAPABILITIES).is_some_and(|list| list.parts.iter().filter_map(|c| c.parts.first()).any(|c| c.body == oid::AES256_GCM));
        // A signature made long before the message arrived was made for another message: its text may
        // be sent again by anyone, under any subject.
        let made = one(oid::SIGNING_TIME).and_then(moment);
        let sent_again = made.is_some_and(|made| (self.when - made).abs() > SIGNED_LONG_BEFORE);
        let author = found == Found::Signed && !sent_again && self.sole.as_deref().is_some_and(speaks);
        Some(Signature { found, author, recognised, refused, kept: kept.map(|k| k.since.clone()).unwrap_or_default(), certificate: Some(certificate.clone()), gcm, made: made.filter(|_| sent_again) })
    }

    /// Whether an authority trusted for e-mail vouches for the certificate, on the day the
    /// message arrived, through the certificates it carries or those kept. An authority that
    /// limits the addresses it vouches for is not recognised: `webpki` cannot check those limits.
    fn recognised(&self, end: &webpki::EndEntityCert, carried: &[Certificate]) -> bool {
        let between: Vec<CertificateDer> = carried.iter().filter(|c| c.ca).map(|c| c.der.as_slice()).chain(self.certificates.between.iter().map(Vec::as_slice)).map(CertificateDer::from).collect();
        let Ok(when) = u64::try_from(self.when) else { return false };
        let when = UnixTime::since_unix_epoch(std::time::Duration::from_secs(when));
        end.verify_for_usage(webpki::ALL_VERIFICATION_ALGS, &self.certificates.authorities, &between, when, webpki::KeyUsage::required_if_present(oid::FOR_EMAIL), None, None).is_ok()
    }
}

/// The digest named `id` of `bytes`.
fn digest_of(id: &[u8], bytes: &[u8]) -> Option<Vec<u8>> {
    use sha2::Digest;
    match id {
        oid::SHA256 => Some(sha2::Sha256::digest(bytes).to_vec()),
        oid::SHA384 => Some(sha2::Sha384::digest(bytes).to_vec()),
        oid::SHA512 => Some(sha2::Sha512::digest(bytes).to_vec()),
        _ => None,
    }
}

/// The ways a signature of this method may be checked; none for one Sioul does not know.
fn methods(method: &[u8], digest: &[u8]) -> Option<Vec<&'static dyn SignatureVerificationAlgorithm>> {
    Some(match (method, digest) {
        (oid::RSA, oid::SHA256) | (oid::RSA_SHA256, _) => vec![algorithms::RSA_PKCS1_2048_8192_SHA256],
        (oid::RSA, oid::SHA384) | (oid::RSA_SHA384, _) => vec![algorithms::RSA_PKCS1_2048_8192_SHA384],
        (oid::RSA, oid::SHA512) | (oid::RSA_SHA512, _) => vec![algorithms::RSA_PKCS1_2048_8192_SHA512],
        (oid::RSA_PSS, oid::SHA256) => vec![algorithms::RSA_PSS_2048_8192_SHA256_LEGACY_KEY],
        (oid::RSA_PSS, oid::SHA384) => vec![algorithms::RSA_PSS_2048_8192_SHA384_LEGACY_KEY],
        (oid::RSA_PSS, oid::SHA512) => vec![algorithms::RSA_PSS_2048_8192_SHA512_LEGACY_KEY],
        (oid::ECDSA_SHA256, _) | (oid::EC_KEY, oid::SHA256) => vec![algorithms::ECDSA_P256_SHA256, algorithms::ECDSA_P384_SHA256],
        (oid::ECDSA_SHA384, _) | (oid::EC_KEY, oid::SHA384) => vec![algorithms::ECDSA_P256_SHA384, algorithms::ECDSA_P384_SHA384],
        (oid::ED25519, _) => vec![algorithms::ED25519],
        _ => return None,
    })
}

/// A signature made further than this from the day its message arrived (seconds) says nothing of who sent it.
const SIGNED_LONG_BEFORE: i64 = 7 * 86_400;

/// How a certificate came to be kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Someone's own, for their address.
    Sender,
    /// An authority the person chose to recognise.
    Authority,
    /// An authority's, between a signer and an authority: it completes later messages.
    Between,
    /// One the person stopped keeping: no message brings it back, only its file chosen again.
    Refused,
}

/// A certificate's file (`smime/<fingerprint>.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    format: u32,
    role: Role,
    /// The addresses it was kept for: the only ones it serves.
    #[serde(default)]
    addresses: Vec<String>,
    /// The day it was kept.
    #[serde(default)]
    since: String,
    /// The message that brought it, as its mark; "" when the person chose it.
    #[serde(default)]
    message: String,
    /// Its holder's program reads AES-GCM.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    gcm: bool,
    /// The certificate, in PEM.
    certificate: String,
}

/// The format of a certificate's file.
const FORMAT: u32 = 1;
/// No more certificates of authorities kept than this.
const MOST_BETWEEN: usize = 200;

/// A certificate kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kept {
    #[serde(flatten)]
    pub certificate: Certificate,
    pub role: Role,
    /// The addresses it serves.
    pub serves: Vec<String>,
    pub since: String,
    /// Chosen by the person, not brought by a message.
    pub chosen: bool,
    #[serde(skip)]
    gcm: bool,
    #[serde(skip)]
    message: String,
}

impl Kept {
    fn serves(&self, address: &str) -> bool {
        self.serves.iter().any(|a| a.eq_ignore_ascii_case(address.trim()))
    }
}

/// The certificates Sioul knows.
#[derive(Default)]
pub struct Certificates {
    /// The authorities recognised: the system's or Mozilla's list, and those chosen.
    authorities: Vec<TrustAnchor<'static>>,
    /// Others' certificates, kept for their addresses; an authority chosen that may be someone's own among them.
    pub kept: Vec<Kept>,
    between: Vec<Vec<u8>>,
    /// Those the person stopped keeping, by fingerprint.
    refused: Vec<String>,
}

fn today() -> String {
    jiff::Zoned::now().date().to_string()
}

fn folder() -> PathBuf {
    crate::config::data_dir().join("smime")
}

/// The authorities recognised on this device, those chosen left aside; read once.
fn recognised() -> &'static [TrustAnchor<'static>] {
    static LIST: OnceLock<Vec<TrustAnchor<'static>>> = OnceLock::new();
    LIST.get_or_init(|| {
        #[cfg(target_os = "linux")]
        if let Ok(bytes) = crate::files::read(Path::new(SYSTEM)) {
            let anchors = anchors(&pems(&bytes));
            if !anchors.is_empty() {
                return anchors;
            }
        }
        anchors(&pems(SHIPPED.as_bytes()))
    })
}

fn anchors(certificates: &[Vec<u8>]) -> Vec<TrustAnchor<'static>> {
    certificates.iter().filter_map(|der| webpki::anchor_from_trusted_cert(&CertificateDer::from(der.as_slice())).ok().map(|a| a.to_owned())).collect()
}

/// The certificates written in `text` as PEM.
fn pems(text: &[u8]) -> Vec<Vec<u8>> {
    use pki_types::pem::PemObject;
    CertificateDer::pem_slice_iter(text).filter_map(Result::ok).map(|der| der.to_vec()).collect()
}

impl Certificates {
    /// Those of this device.
    pub fn load() -> Certificates {
        let mut read = Certificates::load_at(&folder());
        read.authorities.extend_from_slice(recognised());
        read
    }

    /// Those kept in the folder `root` alone.
    pub fn load_at(root: &Path) -> Certificates {
        let mut read = Certificates::default();
        for kept in all_in(root) {
            match kept.role {
                Role::Sender => read.kept.push(kept),
                Role::Between => read.between.push(kept.certificate.der),
                // One that may be someone's own too, chosen by the person: theirs for the addresses
                // it names, as `webpki` takes no authority's certificate for a signer's.
                Role::Authority => {
                    read.authorities.extend(anchors(&[kept.certificate.der.clone()]));
                    if kept.chosen && kept.certificate.may_be_own() {
                        read.kept.push(Kept { serves: kept.certificate.addresses.clone(), ..kept });
                    }
                }
                Role::Refused => read.refused.push(kept.certificate.fingerprint),
            }
        }
        read
    }
}

/// Every certificate kept, by its holder's name; those between left out.
pub fn list() -> Vec<Kept> {
    let mut kept: Vec<Kept> = all_in(&folder()).into_iter().filter(|k| !matches!(k.role, Role::Between | Role::Refused)).collect();
    kept.sort_by_cached_key(|k| (k.role == Role::Authority, k.certificate.holder().to_lowercase(), k.certificate.from));
    kept
}

fn all_in(root: &Path) -> Vec<Kept> {
    let Ok(entries) = crate::files::read_dir(root) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
    paths.sort();
    paths.iter().filter_map(|path| kept_at(path)).collect()
}

/// The certificate a file keeps; none when its name is not its certificate's own.
fn kept_at(path: &Path) -> Option<Kept> {
    let record: Record = toml::from_str(&crate::files::read_to_string(path).ok()?).ok()?;
    let certificate = Certificate::read(pems(record.certificate.as_bytes()).first()?)?;
    path.file_stem().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(&certificate.fingerprint)).then_some(())?;
    let serves = record.addresses.into_iter().filter(|a| certificate.names(a)).collect();
    Some(Kept { serves, role: record.role, since: record.since, chosen: record.message.is_empty(), gcm: record.gcm, message: record.message, certificate })
}

fn keep(root: &Path, certificate: &Certificate, role: Role, addresses: Vec<String>, since: &str, message: &str, gcm: Option<bool>) -> Result<(), String> {
    let path = root.join(format!("{}.toml", certificate.fingerprint));
    let mut record = Record { format: FORMAT, role, addresses, since: since.to_string(), message: message.to_string(), gcm: gcm.unwrap_or_default(), certificate: pem(&certificate.der) };
    let known = kept_at(&path);
    // What the person decided, no message changes: one refused, or an authority chosen.
    if known.as_ref().is_some_and(|k| matches!(k.role, Role::Refused | Role::Authority)) && !message.is_empty() {
        return Ok(());
    }
    if let Some(known) = known.filter(|k| k.role != Role::Refused) {
        // Known already: it keeps its first day and its message; chosen since, it is chosen.
        if known.role == role && (known.chosen || !message.is_empty()) && record.addresses.iter().all(|a| known.serves(a)) {
            if gcm.is_none_or(|gcm| gcm == known.gcm) {
                return Ok(());
            }
            // Its holder's program changed: all else stays as it was kept.
            (record.addresses, record.since, record.message) = (known.serves.clone(), known.since.clone(), known.message.clone());
        }
        if gcm.is_none() {
            record.gcm = known.gcm;
        }
        // An address more, from a message: the message counts for the new address only, so that
        // the certificate proves nothing by the message that brought it.
        record.addresses.extend(known.serves.into_iter().filter(|a| !record.addresses.iter().any(|b| b.eq_ignore_ascii_case(a))).collect::<Vec<_>>());
        if known.chosen {
            record.message.clear();
        }
    }
    crate::files::create_dir_all(root).map_err(|e| e.to_string())?;
    let text = format!("# Sioul: a certificate of S/MIME mail, and the addresses it serves (docs/client.md, \"S/MIME\").\n{}", toml::to_string(&record).map_err(|e| e.to_string())?);
    write_key(&path, text.as_bytes())
}

/// A certificate in PEM.
pub fn pem(der: &[u8]) -> String {
    pem_of("CERTIFICATE", der)
}

fn pem_of(label: &str, der: &[u8]) -> String {
    use base64::Engine;
    let text = base64::engine::general_purpose::STANDARD.encode(der);
    let lines: Vec<&str> = text.as_bytes().chunks(64).filter_map(|line| std::str::from_utf8(line).ok()).collect();
    format!("-----BEGIN {label}-----\n{}\n-----END {label}-----\n", lines.join("\n"))
}

/// Keeps what a message read brought, when its sender's domain vouches for it (the caller
/// says so): the certificate of a good signature that names the message's one sender, for
/// that address, and the authorities' certificates between a recognised one and its authority.
pub fn learn(raw: &[u8], seen: &Seen) {
    learn_at(&folder(), raw, seen, &today());
}

fn learn_at(root: &Path, raw: &[u8], seen: &Seen, today: &str) {
    let Some(sender) = sole_sender(raw) else { return };
    let mark = message_mark(raw);
    for signature in &seen.signatures {
        let Some(certificate) = signature.certificate.as_ref().filter(|c| c.names(&sender)) else { continue };
        if matches!(signature.found, Found::Signed | Found::Unknown | Found::Other) {
            let _ = keep(root, certificate, Role::Sender, vec![sender.to_ascii_lowercase()], today, &mark, Some(signature.gcm));
        }
    }
    let known = all_in(root).into_iter().filter(|k| k.role == Role::Between).count();
    for certificate in seen.carried.iter().take(MOST_BETWEEN.saturating_sub(known)).filter_map(|der| Certificate::read(der)) {
        if !root.join(format!("{}.toml", certificate.fingerprint)).present_file() {
            let _ = keep(root, &certificate, Role::Between, Vec::new(), today, &mark, None);
        }
    }
}

/// Why a file's certificates were not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotKept {
    /// None for e-mail in it, or it does not read.
    Nothing,
    /// Authorities alone: whoever holds one is believed for every address, so the person is asked
    /// first. Those that may be someone's own ([`Certificate::may_be_own`]) may be kept as such instead.
    Authorities(Vec<Certificate>),
    /// They could not be written.
    Unwritten(String),
}

/// What the person answered on a file of authorities alone ([`NotKept::Authorities`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Answer {
    /// Not asked yet.
    #[default]
    None,
    /// Someone's own, for the addresses it names alone.
    Own,
    /// An authority recognised from now on.
    Authority,
}

/// Keeps the certificates of a file the person chose (PEM, DER, or a `.p7c`): someone's for
/// the addresses it names, one that vouches for itself included. The certificates it brings
/// above theirs complete it, but for the authority itself, never recognised in passing. A file
/// of authorities alone: kept as the person answered (`answer`), else `NotKept::Authorities`.
/// The certificates kept.
pub fn import(bytes: &[u8], answer: Answer) -> Result<Vec<Certificate>, NotKept> {
    import_at(&folder(), bytes, answer, &today())
}

fn import_at(root: &Path, bytes: &[u8], answer: Answer, today: &str) -> Result<Vec<Certificate>, NotKept> {
    let read: Vec<Certificate> = in_file(bytes).iter().filter_map(|der| Certificate::read(der)).collect();
    let own = Certificate::vouches_for_itself;
    // One that vouches for itself and may vouch for others is someone's only when it signs mail
    // itself, or once the person said so; else the person is asked.
    let someone = |c: &Certificate| !c.addresses.is_empty() && (!c.ca || own(c) && c.for_email && !c.named_alone || answer == Answer::Own && c.may_be_own());
    let someones = read.iter().any(someone);
    let only_between = read.iter().all(|c| c.ca && !own(c));
    if !someones && answer != Answer::Authority {
        let asked: Vec<Certificate> = read.into_iter().filter(|c| c.ca && (own(c) || only_between)).collect();
        return Err(if asked.is_empty() { NotKept::Nothing } else { NotKept::Authorities(asked) });
    }
    let mut kept = Vec::new();
    for certificate in read {
        let role = match certificate.ca {
            _ if someone(&certificate) => Role::Sender,
            false => continue,
            true if someones && own(&certificate) => continue,
            true if !someones && (own(&certificate) || only_between) => Role::Authority,
            true => Role::Between,
        };
        let addresses = if role == Role::Sender { certificate.addresses.clone() } else { Vec::new() };
        keep(root, &certificate, role, addresses, today, "", None).map_err(NotKept::Unwritten)?;
        if role != Role::Between {
            kept.push(certificate);
        }
    }
    if kept.is_empty() { Err(NotKept::Nothing) } else { Ok(kept) }
}

/// The certificates of a file, as they are written in it.
fn in_file(bytes: &[u8]) -> Vec<Vec<u8>> {
    if bytes.len() > MAX_SIGNATURE {
        return Vec::new();
    }
    let written = pems(bytes);
    if !written.is_empty() {
        return written;
    }
    let Some(tree) = ber::read(bytes) else { return Vec::new() };
    match Signed::of(&tree) {
        Some(signed) => signed.certificates.iter().take(MAX_CERTIFICATES).map(|der| der.to_vec()).collect(),
        None => vec![tree.whole.to_vec()],
    }
}

/// Stops keeping the certificate `fingerprint`.
pub fn remove(fingerprint: &str) -> Result<(), String> {
    remove_at(&folder(), fingerprint)
}

fn remove_at(root: &Path, fingerprint: &str) -> Result<(), String> {
    if fingerprint.len() != 64 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("not a certificate's fingerprint: {fingerprint}"));
    }
    let path = root.join(format!("{}.toml", fingerprint.to_ascii_lowercase()));
    let Some(kept) = kept_at(&path) else { return crate::files::remove_file(&path).map_err(|e| e.to_string()) };
    // Written, not taken away: the next message it signs would bring it back.
    let record = Record { format: FORMAT, role: Role::Refused, addresses: Vec::new(), since: today(), message: String::new(), gcm: kept.gcm, certificate: pem(&kept.certificate.der) };
    let text = format!("# Sioul: a certificate no longer kept, so that no message brings it back (docs/client.md, \"S/MIME\").\n{}", toml::to_string(&record).map_err(|e| e.to_string())?);
    write_key(&path, text.as_bytes())
}

#[cfg(test)]
#[path = "smime/tests.rs"]
mod tests;
