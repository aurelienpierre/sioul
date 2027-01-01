// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Your own S/MIME certificates, and what is encrypted to them.
//!
//! - A certificate and its key come from a `.p12` file (`.pfx`), as an authority or a mail
//!   program gives one. They are kept in `~/.local/share/sioul/smime-own/<fingerprint>.toml`:
//!   the certificate and those above it in clear, its key encrypted (PBES2: PBKDF2 and
//!   AES-256) with a passphrase of Sioul's making that the system's keyring holds
//!   (`sioul-sync` asks it), so that nothing is asked at each message. On a sealed profile a
//!   copy of that passphrase is kept beside it, as an OpenPGP key's (`pgp.rs`). Never shared
//!   with another device by Sioul: the file is imported there too.
//! - An older certificate still opens the mail it once received: none is dropped when a
//!   newer one comes.
//! - What is opened: `EnvelopedData` and `AuthEnvelopedData` (RFC 5652, RFC 5083), the key
//!   given by RSA (PKCS #1 v1.5, OAEP) or by ECDH on P-256 and P-384 (RFC 5753), the text in
//!   AES (CBC, GCM) or triple DES. A wrong RSA padding gives another key at random, never an
//!   answer of its own (RFC 3218): every failure is said the same way.
//! - What is written: a detached signature in SHA-256 with those above the certificate, and
//!   AES-256 (GCM when every recipient's program announced it, else CBC), its key given by
//!   RSA (PKCS #1 v1.5, which every program reads) or by ECDH with a key made for the message.

use super::ber::{self, Node};
use super::{Certificate, MAX_CERTIFICATES, folder, oid, pem, pems, today};
use crate::files::Probe as _;
use aes::cipher::{BlockDecrypt, BlockDecryptMut, BlockEncryptMut, KeyInit, KeyIvInit, block_padding::Pkcs7, generic_array::GenericArray};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

/// A file larger than this is no certificate's.
const MAX_FILE: usize = 4 * 1024 * 1024;
/// More rounds of a password's derivation than this: refused, a file could ask for hours.
const MOST_ROUNDS: u32 = 10_000_000;
/// The rounds of the key kept here; its passphrase holds 192 random bits already.
const ROUNDS: u32 = 100_000;
/// More recipients than this are not looked at.
const MOST_RECIPIENTS: usize = 2_000;

mod id {
    pub const ENCRYPTED: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 7, 6];
    pub const KEY_BAG: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 12, 10, 1, 1];
    pub const SHROUDED_BAG: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 12, 10, 1, 2];
    pub const CERTIFICATE_BAG: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 12, 10, 1, 3];
    /// PKCS #12's own encryptions, `…1.12.1.<n>`: 3 and 4 triple DES, 5 and 6 RC2.
    pub const PBE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 12, 1];
    pub const PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 5, 13];
    pub const PBKDF2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 5, 12];
    pub const HMAC_SHA1: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 2, 7];
    pub const HMAC_SHA256: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 2, 9];
    pub const HMAC_SHA384: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 2, 10];
    pub const HMAC_SHA512: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 2, 11];
    pub const DES3: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 3, 7];
    pub const RSA_OAEP: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 1, 1, 7];
    /// NIST's AES, `2.16.840.1.101.3.4.1.<n>`.
    pub const AES: &[u8] = &[0x60, 0x86, 0x48, 1, 0x65, 3, 4, 1];
    pub const P256: &[u8] = &[0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7];
    pub const P384: &[u8] = &[0x2b, 0x81, 4, 0, 34];
    /// ECDH's standard key agreements: with SHA-1, then with SHA-2 (`1.3.132.1.11.<n>`).
    pub const ECDH_SHA1: &[u8] = &[0x2b, 0x81, 5, 0x10, 0x86, 0x48, 0x3f, 0, 2];
    pub const ECDH_SHA2: &[u8] = &[0x2b, 0x81, 4, 1, 11];
}

/// What stopped a `.p12` file from being taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Its password is another one.
    Password,
    /// Not a certificate's file, damaged, or made in a way Sioul does not read.
    Unread,
    /// It holds no certificate with its key, or one that names no address.
    NoCertificate,
    /// It was read and could not be kept.
    NotKept,
}

/// A certificate's own key.
pub enum Key {
    Rsa(Box<rsa::PrivateKey>),
    P256(p256::SecretKey),
    P384(p384::SecretKey),
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a key")
    }
}

/// A certificate of yours, its key still locked.
#[derive(Debug, Clone)]
pub struct Own {
    pub certificate: Certificate,
    /// The certificates above it, sent with a signature.
    pub chain: Vec<Vec<u8>>,
    /// The day it was imported.
    pub since: String,
    /// Its key (PKCS #8, encrypted).
    locked: Vec<u8>,
}

/// How a certificate of yours is written.
#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    #[serde(default)]
    since: String,
    certificate: String,
    #[serde(default)]
    chain: String,
    /// "ENCRYPTED PRIVATE KEY", in PEM.
    key: String,
}

const FORMAT: u32 = 1;

fn own_folder() -> PathBuf {
    folder().with_file_name("smime-own")
}

/// Gives the passphrase of the key of the certificate `fingerprint`, when it is known.
pub type Passphrase<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Your certificates, the newest first.
pub fn load() -> Vec<Own> {
    load_at(&own_folder())
}

pub(crate) fn load_at(root: &Path) -> Vec<Own> {
    let Ok(entries) = crate::files::read_dir(root) else { return Vec::new() };
    let paths = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')));
    let mut own: Vec<Own> = paths.filter_map(|path| read_at(&path)).collect();
    own.sort_by(|a, b| (b.certificate.from, &b.certificate.fingerprint).cmp(&(a.certificate.from, &a.certificate.fingerprint)));
    own
}

fn read_at(path: &Path) -> Option<Own> {
    use pki_types::pem::PemObject;
    let record: Record = toml::from_str(&crate::files::read_to_string(path).ok()?).ok()?;
    let certificate = Certificate::read(pems(record.certificate.as_bytes()).first()?)?;
    path.file_stem().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(&certificate.fingerprint)).then_some(())?;
    // `pki-types` knows no encrypted key's label: read under another's.
    let (_, locked) = <(pki_types::pem::SectionKind, Vec<u8>)>::pem_slice_iter(relabelled(&record.key).as_bytes()).next()?.ok()?;
    Some(Own { certificate, chain: pems(record.chain.as_bytes()), since: record.since, locked })
}

const LABEL: &str = "ENCRYPTED PRIVATE KEY";

fn relabelled(text: &str) -> String {
    text.replace(LABEL, "PRIVATE KEY")
}

impl Own {
    /// Its key, opened with its passphrase.
    pub fn key(&self, passphrase: &str) -> Option<Key> {
        key_of(&shrouded(&self.locked, passphrase)?)
    }

    /// Whether it opens with `passphrase`.
    pub fn opens(&self, passphrase: &str) -> bool {
        self.key(passphrase).is_some()
    }
}

/// Keeps the certificates of a `.p12` file, opened with its `password`, each key encrypted
/// anew with the passphrase `lock` gives for its certificate, by its fingerprint (`lock` keeps
/// it in the keyring; an error keeps nothing). The certificates kept.
pub fn import(bytes: &[u8], password: &str, lock: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<Vec<Certificate>, Refused> {
    import_at(&own_folder(), bytes, password, &today(), lock)
}

pub(crate) fn import_at(root: &Path, bytes: &[u8], password: &str, today: &str, lock: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<Vec<Certificate>, Refused> {
    let (keys, certificates) = in_p12(bytes, password)?;
    let certificates: Vec<Certificate> = certificates.iter().filter_map(|der| Certificate::read(der)).collect();
    let mut kept = Vec::new();
    for written in &keys {
        let Some(key) = key_of(written) else { continue };
        let public = key.public();
        // A renewed certificate may keep its key: each of them is kept.
        for certificate in certificates.iter().filter(|c| !c.addresses.is_empty() && public_of(&c.der).is_some_and(|p| p == public)) {
        let passphrase = lock(&certificate.fingerprint).map_err(|_| Refused::NotKept)?;
        let chain: String = above(certificate, &certificates).iter().map(|der| pem(der)).collect();
        let locked = shroud(written, &passphrase).ok_or(Refused::NotKept)?;
        let record = Record { format: FORMAT, since: today.to_string(), certificate: pem(&certificate.der), chain, key: super::pem_of(LABEL, &locked) };
        let text = format!("# Sioul: your S/MIME certificate and its key, encrypted; the system's keyring keeps the passphrase (docs/client.md, \"S/MIME\").\n{}", toml::to_string(&record).map_err(|_| Refused::NotKept)?);
        crate::files::create_dir_all(root).map_err(|_| Refused::NotKept)?;
        crate::pgp::write_key(&root.join(format!("{}.toml", certificate.fingerprint)), text.as_bytes()).map_err(|_| Refused::NotKept)?;
        kept.push(certificate.clone());
        }
    }
    if kept.is_empty() { Err(Refused::NoCertificate) } else { Ok(kept) }
}

/// The certificates above `certificate` among `all`, one after the other; the last, that
/// vouches for itself, left out: who reads the signature has it, or does not trust it.
fn above(certificate: &Certificate, all: &[Certificate]) -> Vec<Vec<u8>> {
    let mut chain: Vec<Vec<u8>> = Vec::new();
    let mut at = certificate;
    while let Some(next) = all.iter().find(|c| c.ca && c.subject_der == at.issuer_der && c.issuer_der != c.subject_der && !chain.contains(&c.der)) {
        chain.push(next.der.clone());
        at = next;
    }
    chain
}

/// Sets a certificate of yours aside, in `smime-own/removed/`, never deleted: its key opens
/// the mail it received.
pub fn remove(fingerprint: &str) -> Result<(), String> {
    remove_at(&own_folder(), fingerprint)
}

pub(crate) fn remove_at(root: &Path, fingerprint: &str) -> Result<(), String> {
    if fingerprint.len() != 64 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("not a certificate's fingerprint: {fingerprint}"));
    }
    let aside = root.join("removed");
    crate::files::create_dir_all(&aside).map_err(|e| e.to_string())?;
    for name in [format!("{fingerprint}.toml"), format!("{fingerprint}.passphrase")] {
        if root.join(&name).present() {
            crate::files::rename(root.join(&name), aside.join(&name)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn copy_path(root: &Path, fingerprint: &str) -> PathBuf {
    root.join(format!("{}.passphrase", fingerprint.chars().filter(char::is_ascii_hexdigit).collect::<String>()))
}

/// A copy of a key's passphrase kept beside it on a sealed profile, as `pgp::keep_passphrase_copy`:
/// `Ok(false)` on a profile in clear, that keeps none.
pub fn keep_passphrase_copy(fingerprint: &str, passphrase: &str) -> Result<bool, String> {
    let path = copy_path(&own_folder(), fingerprint);
    if !crate::files::is_sealed(&path) {
        return Ok(false);
    }
    crate::files::create_dir_all(own_folder()).map_err(|e| e.to_string())?;
    crate::files::write(&path, passphrase).map(|()| true).map_err(|e| format!("{}: {e}", path.display()))
}

/// That copy; none on a profile in clear.
pub fn passphrase_copy(fingerprint: &str) -> Option<String> {
    let path = copy_path(&own_folder(), fingerprint);
    if !crate::files::is_sealed(&path) {
        return None;
    }
    crate::files::read_to_string(&path).ok().filter(|p| !p.is_empty())
}

// ---- A .p12 file (PKCS #12, RFC 7292) ----

/// Whether these bytes are a `.p12` file's: its version, 3, then what it holds.
pub fn looks_p12(bytes: &[u8]) -> bool {
    bytes.len() <= MAX_FILE && ber::read(bytes).is_some_and(|tree| tree.parts.first().is_some_and(|v| v.tag == ber::INTEGER && v.body == [3]))
}

/// The keys (PKCS #8, in clear) and the certificates of a `.p12` file.
fn in_p12(bytes: &[u8], password: &str) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>), Refused> {
    if bytes.len() > MAX_FILE {
        return Err(Refused::Unread);
    }
    let tree = ber::read(bytes).ok_or(Refused::Unread)?;
    let sealed = tree.is(ber::SEQUENCE).and_then(|t| t.parts.get(1)).ok_or(Refused::Unread)?;
    let safes = data_of(sealed).ok_or(Refused::Unread)?;
    // Its seal, made from the password: another password is said as such. One Sioul cannot
    // check leaves that to what follows.
    if let Some(false) = tree.parts.get(2).and_then(|mac| seal_holds(mac, &safes, password)) {
        return Err(Refused::Password);
    }
    let list = ber::read(&safes).ok_or(Refused::Unread)?;
    let (mut keys, mut certificates) = (Vec::new(), Vec::new());
    for part in &list.parts {
        let kind = part.parts.first().ok_or(Refused::Unread)?.body;
        let content = if kind == id::ENCRYPTED {
            let inner = part.parts.get(1).and_then(|w| w.parts.first()).and_then(|d| d.parts.get(1)).ok_or(Refused::Unread)?;
            let [_, method, text] = &inner.parts[..] else { return Err(Refused::Unread) };
            unlocked(method, &implicit(text).ok_or(Refused::Unread)?, password)?
        } else {
            data_of(part).ok_or(Refused::Unread)?
        };
        // A wrong password whose padding looked right by chance gives no list at all.
        let bags = ber::read(&content).ok_or(Refused::Password)?;
        for bag in &bags.parts {
            let [kind, wrapped, ..] = &bag.parts[..] else { continue };
            let Some(value) = wrapped.is(0xa0).and_then(|w| w.parts.first()) else { continue };
            match kind.body {
                id::KEY_BAG => keys.push(value.whole.to_vec()),
                id::SHROUDED_BAG => {
                    let [method, text] = &value.parts[..] else { return Err(Refused::Unread) };
                    keys.push(unlocked(method, &text.octets().ok_or(Refused::Unread)?, password)?);
                }
                id::CERTIFICATE_BAG if certificates.len() < MAX_CERTIFICATES => {
                    if let Some(der) = value.parts.get(1).and_then(|w| w.parts.first()).and_then(Node::octets) {
                        certificates.push(der.into_owned());
                    }
                }
                _ => {}
            }
        }
    }
    Ok((keys, certificates))
}

/// The bytes a `ContentInfo` of plain data holds.
fn data_of(info: &Node) -> Option<Vec<u8>> {
    let [kind, wrapped] = &info.parts[..] else { return None };
    (kind.body == oid::DATA).then_some(())?;
    Some(wrapped.is(0xa0)?.parts.first()?.octets()?.into_owned())
}

/// The octets of a value whose tag is its field's (`[0]`), in one piece or several.
fn implicit(node: &Node) -> Option<Vec<u8>> {
    match node.tag {
        0x80 => Some(node.body.to_vec()),
        0xa0 => {
            let mut whole = Vec::with_capacity(node.body.len());
            for part in &node.parts {
                whole.extend_from_slice(&part.octets()?);
            }
            Some(whole)
        }
        _ => None,
    }
}

fn number(node: &Node) -> Option<u32> {
    let body = node.is(ber::INTEGER)?.body;
    (!body.is_empty() && body.len() <= 5).then(|| body.iter().fold(0u64, |sum, b| (sum << 8) | u64::from(*b))).and_then(|n| u32::try_from(n).ok())
}

/// A password as PKCS #12 counts it: UTF-16, high byte first, its closing zero included.
fn wide(password: &str) -> Vec<u8> {
    password.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_be_bytes).collect()
}

/// Whether the seal of the file holds; none for a kind Sioul does not check.
fn seal_holds(mac: &Node, content: &[u8], password: &str) -> Option<bool> {
    let info = mac.parts.first()?;
    let method = info.parts.first()?.parts.first()?.body;
    let expected = info.parts.get(1)?.octets()?;
    let salt = mac.parts.get(1)?.octets()?;
    let rounds = mac.parts.get(2).map_or(Some(1), number).filter(|r| (1..=MOST_ROUNDS).contains(r))?;
    let (algorithm, length) = match method {
        oid::SHA1 => (ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, 20),
        oid::SHA256 => (ring::hmac::HMAC_SHA256, 32),
        oid::SHA384 => (ring::hmac::HMAC_SHA384, 48),
        oid::SHA512 => (ring::hmac::HMAC_SHA512, 64),
        _ => return None,
    };
    let holds = |password: &[u8]| {
        let key = match method {
            oid::SHA1 => derived::<sha1::Sha1>(3, 64, password, &salt, rounds, length),
            oid::SHA256 => derived::<sha2::Sha256>(3, 64, password, &salt, rounds, length),
            oid::SHA384 => derived::<sha2::Sha384>(3, 128, password, &salt, rounds, length),
            _ => derived::<sha2::Sha512>(3, 128, password, &salt, rounds, length),
        };
        ring::hmac::verify(&ring::hmac::Key::new(algorithm, &key), content, &expected).is_ok()
    };
    // No password is written in two ways: nothing at all, or its closing zero alone.
    Some(holds(&wide(password)) || (password.is_empty() && holds(&[])))
}

/// PKCS #12's own derivation (RFC 7292, appendix B.2): `purpose` 1 a key, 2 a first block, 3
/// a seal's key; `block` the hash's block.
fn derived<D: Digest>(purpose: u8, block: usize, password: &[u8], salt: &[u8], rounds: u32, length: usize) -> Vec<u8> {
    let filled = |bytes: &[u8]| -> Vec<u8> { bytes.iter().copied().cycle().take(if bytes.is_empty() { 0 } else { bytes.len().div_ceil(block) * block }).collect() };
    let mut input = filled(salt);
    input.extend(filled(password));
    let mut out = Vec::with_capacity(length + 64);
    while out.len() < length {
        let mut hash = D::new().chain_update(vec![purpose; block]).chain_update(&input).finalize();
        for _ in 1..rounds {
            hash = D::digest(&hash);
        }
        out.extend_from_slice(&hash);
        // Each block of the input, plus this round's bytes, plus one.
        let more: Vec<u8> = hash.iter().copied().cycle().take(block).collect();
        for part in input.chunks_mut(block) {
            let mut carry = 1u16;
            for (at, by) in part.iter_mut().zip(&more).rev() {
                let sum = u16::from(*at) + u16::from(*by) + carry;
                *at = sum as u8;
                carry = sum >> 8;
            }
        }
    }
    out.truncate(length);
    out
}

/// What `method` (an algorithm and its settings) encrypted with `password`.
fn unlocked(method: &Node, text: &[u8], password: &str) -> Result<Vec<u8>, Refused> {
    let [kind, settings] = &method.parts[..] else { return Err(Refused::Unread) };
    let (cipher, key, iv) = if kind.body == id::PBES2 { pbes2(settings, password) } else { pbe(kind.body, settings, password) }.ok_or(Refused::Unread)?;
    cipher.open(&key, &iv, text).ok_or(Refused::Password)
}

/// PKCS #12's own encryptions: the cipher, its key and its first block.
fn pbe(kind: &[u8], settings: &Node, password: &str) -> Option<(Cipher, Vec<u8>, Vec<u8>)> {
    let (cipher, length) = match kind.strip_prefix(id::PBE)? {
        [3] => (Cipher::Des3, 24),
        [4] => (Cipher::Des3, 16),
        [5] => (Cipher::Rc2, 16),
        [6] => (Cipher::Rc2, 5),
        _ => return None,
    };
    let [salt, rounds] = &settings.parts[..] else { return None };
    let (salt, rounds) = (salt.octets()?, number(rounds).filter(|r| (1..=MOST_ROUNDS).contains(r))?);
    let password = wide(password);
    let mut key = derived::<sha1::Sha1>(1, 64, &password, &salt, rounds, length);
    if cipher == Cipher::Des3 && length == 16 {
        key.extend_from_within(..8);
    }
    Some((cipher, key, derived::<sha1::Sha1>(2, 64, &password, &salt, rounds, 8)))
}

/// PBES2 (RFC 8018) with PBKDF2: the cipher, its key and its first block.
fn pbes2(settings: &Node, password: &str) -> Option<(Cipher, Vec<u8>, Vec<u8>)> {
    let [derive, encrypt] = &settings.parts[..] else { return None };
    (derive.parts.first()?.body == id::PBKDF2).then_some(())?;
    let given = derive.parts.get(1)?;
    let (salt, rounds) = (given.parts.first()?.octets()?, number(given.parts.get(1)?).filter(|r| *r <= MOST_ROUNDS)?);
    let hash = match given.parts.iter().find(|p| p.tag == ber::SEQUENCE).and_then(|p| p.parts.first()).map(|i| i.body) {
        None | Some(id::HMAC_SHA1) => ring::pbkdf2::PBKDF2_HMAC_SHA1,
        Some(id::HMAC_SHA256) => ring::pbkdf2::PBKDF2_HMAC_SHA256,
        Some(id::HMAC_SHA384) => ring::pbkdf2::PBKDF2_HMAC_SHA384,
        Some(id::HMAC_SHA512) => ring::pbkdf2::PBKDF2_HMAC_SHA512,
        Some(_) => return None,
    };
    let cipher = Cipher::of(encrypt.parts.first()?.body).filter(|c| !matches!(c, Cipher::Gcm(_)))?;
    let iv = encrypt.parts.get(1)?.octets()?.into_owned();
    let mut key = vec![0; cipher.key_length()];
    ring::pbkdf2::derive(hash, NonZeroU32::new(rounds)?, &salt, password.as_bytes(), &mut key);
    Some((cipher, key, iv))
}

/// A key as Sioul keeps it: `EncryptedPrivateKeyInfo`, opened.
fn shrouded(locked: &[u8], passphrase: &str) -> Option<Vec<u8>> {
    let tree = ber::read(locked)?;
    let [method, text] = &tree.parts[..] else { return None };
    unlocked(method, &text.octets()?, passphrase).ok()
}

/// The key `written` (PKCS #8) encrypted with `passphrase` as Sioul keeps it.
fn shroud(written: &[u8], passphrase: &str) -> Option<Vec<u8>> {
    let (mut salt, mut iv, mut key) = ([0u8; 16], [0u8; 16], [0u8; 32]);
    random(&mut salt)?;
    random(&mut iv)?;
    ring::pbkdf2::derive(ring::pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(ROUNDS)?, &salt, passphrase.as_bytes(), &mut key);
    let text = cbc::Encryptor::<aes::Aes256>::new_from_slices(&key, &iv).ok()?.encrypt_padded_vec_mut::<Pkcs7>(written);
    let hash = seq(&[tlv(ber::OID, id::HMAC_SHA256), vec![5, 0]]);
    let derive = seq(&[tlv(ber::OID, id::PBKDF2), seq(&[tlv(ber::OCTETS, &salt), integer(ROUNDS), hash])]);
    let encrypt = seq(&[tlv(ber::OID, &aes_id(42)), tlv(ber::OCTETS, &iv)]);
    Some(seq(&[seq(&[tlv(ber::OID, id::PBES2), seq(&[derive, encrypt])]), tlv(ber::OCTETS, &text)]))
}

fn random(bytes: &mut [u8]) -> Option<()> {
    use ring::rand::SecureRandom;
    ring::rand::SystemRandom::new().fill(bytes).ok()
}

fn aes_id(last: u8) -> Vec<u8> {
    [id::AES, &[last]].concat()
}

// ---- DER, as little as is written here ----

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    ber::length(&mut out, body.len());
    out.extend_from_slice(body);
    out
}

fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
    tlv(ber::SEQUENCE, &parts.concat())
}

fn integer(value: u32) -> Vec<u8> {
    let mut body: Vec<u8> = value.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect();
    if body.first().is_none_or(|b| *b >= 0x80) {
        body.insert(0, 0);
    }
    tlv(ber::INTEGER, &body)
}

// ---- Keys ----

/// The key a PKCS #8 text holds.
fn key_of(written: &[u8]) -> Option<Key> {
    let tree = ber::read(written)?;
    let [_, method, text, ..] = &tree.is(ber::SEQUENCE)?.parts[..] else { return None };
    let text = text.octets()?;
    match method.parts.first()?.body {
        oid::RSA => {
            let tree = ber::read(&text)?;
            let part = |at: usize| Some(tree.parts.get(at)?.is(ber::INTEGER)?.body);
            // Each number in the room of the modulus, which is public: no secret's length shows.
            let room = u32::try_from(part(1)?.len()).ok()?.checked_mul(8)?;
            let number = |at: usize| rsa::BoxedUint::from_be_slice(part(at)?, room).ok();
            // Every key that is right is taken, one whose two primes are not of the same length included.
            let key = rsa::PrivateKey::from_components_with_wide_primes(number(1)?, number(2)?, number(3)?, vec![number(4)?, number(5)?]).ok()?;
            Some(Key::Rsa(Box::new(key)))
        }
        oid::EC_KEY => {
            let tree = ber::read(&text)?;
            let scalar = tree.parts.get(1)?.octets()?;
            match method.parts.get(1)?.body {
                id::P256 => Some(Key::P256(p256::SecretKey::from_slice(&scalar).ok()?)),
                id::P384 => Some(Key::P384(p384::SecretKey::from_slice(&scalar).ok()?)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A public key, to be held against another: an RSA key's modulus, a curve's point.
#[derive(PartialEq, Eq)]
enum Public {
    Rsa(Vec<u8>),
    Point(Vec<u8>),
}

impl Key {
    fn public(&self) -> Public {
        use rsa::traits::PublicKeyParts;
        match self {
            Key::Rsa(key) => Public::Rsa(key.n_bytes().to_vec()),
            Key::P256(key) => Public::Point(key.public_key().to_sec1_bytes().to_vec()),
            Key::P384(key) => Public::Point(key.public_key().to_sec1_bytes().to_vec()),
        }
    }

    /// What this key and `point` agree on (ECDH).
    fn agreed(&self, point: &[u8]) -> Option<Vec<u8>> {
        match self {
            Key::P256(key) => Some(p256::ecdh::diffie_hellman(key.to_nonzero_scalar(), p256::PublicKey::from_sec1_bytes(point).ok()?.as_affine()).raw_secret_bytes().to_vec()),
            Key::P384(key) => Some(p384::ecdh::diffie_hellman(key.to_nonzero_scalar(), p384::PublicKey::from_sec1_bytes(point).ok()?.as_affine()).raw_secret_bytes().to_vec()),
            Key::Rsa(_) => None,
        }
    }
}

/// The key a certificate holds: its kind, its curve, its bits.
fn key_in<'a>(certificate: &Node<'a>) -> Option<(&'a [u8], Option<&'a [u8]>, &'a [u8])> {
    let fields = &certificate.parts.first()?.parts;
    // After the number, the method, the issuer, the dates and the holder.
    let key = fields.get(if fields.first()?.tag == 0xa0 { 6 } else { 5 })?;
    let method = &key.parts.first()?.parts;
    Some((method.first()?.body, method.get(1).map(|c| c.body), key.parts.get(1)?.is(ber::BITS)?.body.get(1..)?))
}

/// The public key of the certificate `der`; a point written whole, as [`Key::public`] writes it.
fn public_of(der: &[u8]) -> Option<Public> {
    let tree = ber::read(der)?;
    let (kind, curve, bits) = key_in(&tree)?;
    if kind == oid::RSA {
        let modulus = ber::read(bits)?.parts.first()?.body.iter().skip_while(|b| **b == 0).copied().collect();
        return Some(Public::Rsa(modulus));
    }
    let whole = match curve? {
        id::P256 => p256::PublicKey::from_sec1_bytes(bits).ok()?.to_sec1_bytes().to_vec(),
        id::P384 => p384::PublicKey::from_sec1_bytes(bits).ok()?.to_sec1_bytes().to_vec(),
        _ => return None,
    };
    Some(Public::Point(whole))
}

// ---- Ciphers ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cipher {
    /// AES in CBC, its key's bytes.
    Cbc(usize),
    Gcm(usize),
    Des3,
    Rc2,
}

impl Cipher {
    fn of(oid: &[u8]) -> Option<Cipher> {
        if oid == id::DES3 {
            return Some(Cipher::Des3);
        }
        Some(match oid.strip_prefix(id::AES)? {
            [2] => Cipher::Cbc(16),
            [22] => Cipher::Cbc(24),
            [42] => Cipher::Cbc(32),
            [6] => Cipher::Gcm(16),
            [26] => Cipher::Gcm(24),
            [46] => Cipher::Gcm(32),
            _ => return None,
        })
    }

    fn key_length(self) -> usize {
        match self {
            Cipher::Cbc(length) | Cipher::Gcm(length) => length,
            Cipher::Des3 => 24,
            Cipher::Rc2 => 16,
        }
    }

    /// The text in clear, its padding taken off; none when the key is not its own.
    fn open(self, key: &[u8], iv: &[u8], text: &[u8]) -> Option<Vec<u8>> {
        macro_rules! cbc {
            ($cipher:ty) => {
                cbc::Decryptor::<$cipher>::new_from_slices(key, iv).ok()?.decrypt_padded_vec_mut::<Pkcs7>(text).ok()
            };
        }
        match self {
            Cipher::Cbc(16) => cbc!(aes::Aes128),
            Cipher::Cbc(24) => cbc!(aes::Aes192),
            Cipher::Cbc(_) => cbc!(aes::Aes256),
            Cipher::Des3 => cbc!(des::TdesEde3),
            Cipher::Rc2 => {
                // RC2 with fewer bits than its key's bytes would give is not made by PKCS #12.
                let rc2 = rc2::Rc2::new_with_eff_key_len(key, key.len() * 8);
                use aes::cipher::InnerIvInit;
                cbc::Decryptor::inner_iv_slice_init(rc2, iv).ok()?.decrypt_padded_vec_mut::<Pkcs7>(text).ok()
            }
            Cipher::Gcm(_) => None,
        }
    }

    /// The same for GCM, `beside` authenticated with it and `tag` its seal.
    fn open_sealed(self, key: &[u8], nonce: &[u8], text: &[u8], beside: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
        use aes_gcm::aead::{Aead, Payload};
        (nonce.len() == 12 && tag.len() == 16).then_some(())?;
        let sealed = [text, tag].concat();
        let payload = Payload { msg: &sealed, aad: beside };
        let nonce = GenericArray::from_slice(nonce);
        match self {
            Cipher::Gcm(16) => aes_gcm::Aes128Gcm::new_from_slice(key).ok()?.decrypt(nonce, payload).ok(),
            Cipher::Gcm(24) => aes_gcm::AesGcm::<aes::Aes192, aes::cipher::consts::U12>::new_from_slice(key).ok()?.decrypt(nonce, payload).ok(),
            Cipher::Gcm(_) => aes_gcm::Aes256Gcm::new_from_slice(key).ok()?.decrypt(nonce, payload).ok(),
            _ => None,
        }
    }
}

/// AES's key wrap, undone (RFC 3394).
fn unwrapped(with: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    if text.len() < 24 || !text.len().is_multiple_of(8) {
        return None;
    }
    let round = |block: &mut [u8; 16]| -> Option<()> {
        let block = GenericArray::from_mut_slice(block);
        match with.len() {
            16 => aes::Aes128::new_from_slice(with).ok()?.decrypt_block(block),
            24 => aes::Aes192::new_from_slice(with).ok()?.decrypt_block(block),
            32 => aes::Aes256::new_from_slice(with).ok()?.decrypt_block(block),
            _ => return None,
        }
        Some(())
    };
    let (first, rest) = text.split_at(8);
    let mut first: [u8; 8] = first.try_into().ok()?;
    let mut rest = rest.to_vec();
    let count = rest.len() / 8;
    for turn in (0..6).rev() {
        for at in (0..count).rev() {
            let step = (count * turn + at + 1) as u64;
            let mut block = [0u8; 16];
            block[..8].copy_from_slice(&(u64::from_be_bytes(first) ^ step).to_be_bytes());
            block[8..].copy_from_slice(&rest[at * 8..at * 8 + 8]);
            round(&mut block)?;
            first.copy_from_slice(&block[..8]);
            rest[at * 8..at * 8 + 8].copy_from_slice(&block[8..]);
        }
    }
    (first == [0xa6; 8]).then_some(rest)
}

// ---- What is encrypted to you ----

/// Why a message stays closed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Closed {
    /// It opened, or is not encrypted.
    #[default]
    No,
    /// None of your certificates here is among those it was encrypted to.
    NoCertificate,
    /// The passphrase of the certificate's key did not come (the keyring does not answer).
    NoPassphrase,
    /// Encrypted in a way Sioul does not read, or damaged.
    Unread,
}

/// How many of a message's entries for one of your certificates are tried.
const MOST_TRIES: usize = 4;

/// The text of an encrypted message (`tree`: its `ContentInfo`), opened with one of `own`.
pub(super) fn opened(tree: &Node, own: &[Own], passphrase: &Passphrase) -> Result<Vec<u8>, Closed> {
    let kind = tree.parts.first().ok_or(Closed::Unread)?.body;
    let parts = &tree.parts.get(1).and_then(|w| w.is(0xa0)).and_then(|w| w.parts.first()).ok_or(Closed::Unread)?.parts;
    let at = parts.iter().position(|p| p.tag == ber::SET).ok_or(Closed::Unread)?;
    let [recipients, content, after @ ..] = &parts[at..] else { return Err(Closed::Unread) };
    let [_, method, text] = &content.parts[..] else { return Err(Closed::Unread) };
    let cipher = method.parts.first().and_then(|m| Cipher::of(m.body)).ok_or(Closed::Unread)?;
    let text = implicit(text).ok_or(Closed::Unread)?;
    let mut why = Closed::NoCertificate;
    // Each of your keys opened once, and tried on a few entries at most: a message may name one of
    // your certificates thousands of times.
    let mut keys: std::collections::HashMap<&str, (Option<Key>, usize)> = std::collections::HashMap::new();
    for (mine, recipient) in recipients.parts.iter().take(MOST_RECIPIENTS).flat_map(|r| own.iter().map(move |o| (o, r))) {
        let Some(given) = given_to(recipient, &mine.certificate) else { continue };
        let (key, tried) = keys.entry(&mine.certificate.fingerprint).or_insert_with(|| (passphrase(&mine.certificate.fingerprint).and_then(|p| mine.key(&p)), 0));
        *tried += 1;
        if *tried > MOST_TRIES {
            continue;
        }
        let Some(key) = key else {
            why = Closed::NoPassphrase;
            continue;
        };
        why = Closed::Unread;
        let Some(session) = given.key(key, cipher.key_length()) else { continue };
        let clear = if kind == oid::AUTH_ENVELOPED {
            let settings = method.parts.get(1).ok_or(Closed::Unread)?;
            let nonce = settings.parts.first().and_then(Node::octets).ok_or(Closed::Unread)?;
            // The attributes authenticated beside the text, as a set of their own.
            let beside = after.iter().find(|p| p.tag == 0xa1).map(|p| p.der(ber::SET)).unwrap_or_default();
            let tag = after.iter().find(|p| p.tag == ber::OCTETS).ok_or(Closed::Unread)?.body;
            cipher.open_sealed(&session, &nonce, &text, &beside, tag)
        } else {
            method.parts.get(1).and_then(Node::octets).and_then(|iv| cipher.open(&session, &iv, &text))
        };
        if let Some(clear) = clear {
            return Ok(clear);
        }
    }
    Err(why)
}

/// The message's key as it was given to one certificate.
struct Given<'n, 'a> {
    method: &'n Node<'a>,
    text: std::borrow::Cow<'a, [u8]>,
    /// For a curve: the sender's point for this message, and what it was mixed with.
    point: Option<&'a [u8]>,
    mixed: Option<std::borrow::Cow<'a, [u8]>>,
}

/// Whether `who` (an issuer and a number, or a key's identifier under the tag `by_key`) is `certificate`.
fn is_for(who: &Node, by_key: u8, certificate: &Certificate) -> bool {
    match &who.parts[..] {
        [issuer, serial] if who.tag == ber::SEQUENCE => certificate.issuer_der == issuer.whole && certificate.serial == serial.body,
        // A key's identifier: alone, or with a date after it.
        [identifier, ..] if who.tag == by_key => !certificate.key.is_empty() && identifier.body == certificate.key,
        _ => who.tag == by_key & !0x20 && !certificate.key.is_empty() && who.body == certificate.key,
    }
}

/// What `recipient` (RFC 5652, RecipientInfo) gives to `certificate`.
fn given_to<'n, 'a>(recipient: &'n Node<'a>, certificate: &Certificate) -> Option<Given<'n, 'a>> {
    if recipient.tag == ber::SEQUENCE {
        let [_, who, method, text] = &recipient.parts[..] else { return None };
        return is_for(who, 0xa0, certificate).then(|| text.octets()).flatten().map(|text| Given { method, text, point: None, mixed: None });
    }
    // Agreed on by two keys of a curve.
    let recipient = recipient.is(0xa1)?;
    let point = recipient.parts.get(1)?.is(0xa0)?.parts.first()?.is(0xa1)?.parts.get(1)?.is(ber::BITS)?.body.get(1..)?;
    let mixed = recipient.parts.iter().skip(2).find(|p| p.tag == 0xa1).and_then(|p| p.parts.first()).and_then(Node::octets);
    let mut last = recipient.parts.iter().skip(2).filter(|p| p.tag == ber::SEQUENCE);
    let (method, each) = (last.next()?, last.next()?);
    let mine = each.parts.iter().take(MOST_RECIPIENTS).find(|r| r.parts.first().is_some_and(|who| is_for(who, 0xa0, certificate)))?;
    Some(Given { method, text: mine.parts.get(1)?.octets()?, point: Some(point), mixed })
}

/// A message's key opened by an RSA key.
type Opens = fn(&rsa::PrivateKey, &[u8]) -> rsa::Result<Vec<u8>>;

/// An encrypted number in `size` bytes: a program may leave out the zeros it starts with.
fn as_long_as(size: usize, text: &[u8]) -> Vec<u8> {
    let number = &text[text.iter().take_while(|b| **b == 0).count()..];
    [vec![0; size.saturating_sub(number.len())], number.to_vec()].concat()
}

impl Given<'_, '_> {
    /// The message's key, of `length` bytes.
    fn key(&self, key: &Key, length: usize) -> Option<Vec<u8>> {
        let method = self.method.parts.first()?.body;
        match key {
            Key::Rsa(key) => {
                // Another key when the padding is wrong, and nothing said of it.
                let mut other = vec![0; length];
                random(&mut other)?;
                // Each of these blinds the key's own numbers, and a wrong padding gives another text.
                let found = if method == oid::RSA {
                    use rsa::traits::PublicKeyParts;
                    key.pkcs1v15_decrypt(&as_long_as(key.size(), &self.text))
                } else if method == id::RSA_OAEP {
                    self.oaep()?(key, &self.text)
                } else {
                    return None;
                };
                Some(found.ok().filter(|k| k.len() == length).unwrap_or(other))
            }
            _ => {
                let wrap = self.method.parts.get(1)?;
                let (size, bits) = match wrap.parts.first()?.body.strip_prefix(id::AES)? {
                    [5] => (16, 128u32),
                    [25] => (24, 192),
                    [45] => (32, 256),
                    _ => return None,
                };
                let shared = key.agreed(self.point?)?;
                let info = mixing(wrap.whole, self.mixed.as_deref(), bits);
                let with = if method == id::ECDH_SHA1 {
                    stretched::<sha1::Sha1>(&shared, &info, size)
                } else {
                    match method.strip_prefix(id::ECDH_SHA2)? {
                        [1] => stretched::<sha2::Sha256>(&shared, &info, size),
                        [2] => stretched::<sha2::Sha384>(&shared, &info, size),
                        [3] => stretched::<sha2::Sha512>(&shared, &info, size),
                        _ => return None,
                    }
                };
                unwrapped(&with, &self.text).filter(|k| k.len() == length)
            }
        }
    }

    /// What opens it by OAEP's settings: its hash, and its mask's, SHA-1 when they are not said.
    fn oaep(&self) -> Option<Opens> {
        use rsa::sha2::{Sha256, Sha384, Sha512};
        use sha1_oaep::Sha1;
        let settings = self.method.parts.get(1);
        let field = |tag: u8| settings.and_then(|s| s.parts.iter().find(|p| p.tag == tag)).and_then(|p| p.parts.first());
        let hash = field(0xa0).and_then(|h| h.parts.first()).map_or(oid::SHA1, |h| h.body);
        let mask = field(0xa1).and_then(|m| m.parts.get(1)).and_then(|h| h.parts.first()).map_or(oid::SHA1, |h| h.body);
        // A label would be mixed in: no mail program writes one.
        if field(0xa2).and_then(|l| l.parts.get(1)).is_some_and(|l| !l.body.is_empty()) {
            return None;
        }
        Some(match (hash, mask) {
            (oid::SHA1, oid::SHA1) => |key, text| key.oaep_decrypt::<Sha1>(text),
            (oid::SHA256, oid::SHA256) => |key, text| key.oaep_decrypt::<Sha256>(text),
            (oid::SHA256, oid::SHA1) => |key, text| key.decrypt(rsa::Oaep::<Sha256, Sha1>::new_with_mgf_hash(), text),
            (oid::SHA384, oid::SHA384) => |key, text| key.oaep_decrypt::<Sha384>(text),
            (oid::SHA512, oid::SHA512) => |key, text| key.oaep_decrypt::<Sha512>(text),
            _ => return None,
        })
    }
}

/// A shared secret made into a key (ANSI X9.63, SEC 1 §3.6.1).
fn stretched<D: Digest>(secret: &[u8], info: &[u8], length: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for turn in 1u32.. {
        out.extend_from_slice(&D::new().chain_update(secret).chain_update(turn.to_be_bytes()).chain_update(info).finalize());
        if out.len() >= length {
            break;
        }
    }
    out.truncate(length);
    out
}

// ---- What you sign and encrypt ----

/// What S/MIME has here: others' certificates, and yours.
#[derive(Default)]
pub struct Mine {
    pub certificates: super::Certificates,
    pub own: Vec<Own>,
}

impl Mine {
    pub fn load() -> Mine {
        Mine { certificates: super::Certificates::load(), own: load() }
    }

    /// Your certificate that signs for `address` at `now`, the newest.
    pub fn signs_for(&self, address: &str, now: i64) -> Option<&Own> {
        self.own.iter().find(|o| o.certificate.signs && o.certificate.names(address) && o.certificate.valid_at(now))
    }

    /// Your certificate that reads what is encrypted to `address`, the newest.
    pub fn reads_for(&self, address: &str, now: i64) -> Option<&Certificate> {
        self.own.iter().map(|o| &o.certificate).find(|c| c.names(address) && takes(c, now))
    }

    /// The certificate to encrypt to `address` with, yours for an address of yours, and
    /// whether its holder's program reads AES-GCM.
    pub fn for_address(&self, address: &str, now: i64) -> Option<(&Certificate, bool)> {
        let mut kept: Vec<_> = self.certificates.kept.iter().filter(|k| k.serves(address) && takes(&k.certificate, now)).collect();
        kept.sort_by_key(|k| std::cmp::Reverse(k.certificate.from));
        self.reads_for(address, now).map(|c| (c, true)).or_else(|| kept.first().map(|k| (&k.certificate, k.gcm)))
    }

    /// Whether `draft`, from `address`, can go signed (`sign`) and encrypted (`encrypt`) with S/MIME.
    pub fn serves(&self, draft: &crate::compose::Draft, address: &str, sign: bool, encrypt: bool, now: i64) -> bool {
        let recipients = draft.recipients();
        (!sign || self.signs_for(address, now).is_some()) && (!encrypt || (!recipients.is_empty() && recipients.iter().all(|r| self.for_address(r, now).is_some())))
    }

    /// Whether `draft` goes out with S/MIME: a message has one protection, OpenPGP's when it
    /// can do all that is asked, S/MIME's when it alone can. `card_here`: whether this device
    /// signs with a security key.
    pub fn takes(&self, draft: &crate::compose::Draft, address: &str, keys: &crate::pgp::Keys, card_here: bool, now: i64) -> bool {
        let signs = keys.own_for(address).is_some_and(|own| card_here || own.place == crate::pgp::Place::Here);
        let openpgp = (!draft.sign || signs) && (!draft.encrypt || draft.recipients().iter().all(|r| keys.for_address(r).is_some()));
        (draft.sign || draft.encrypt) && !openpgp && self.serves(draft, address, draft.sign, draft.encrypt, now)
    }
}

/// Whether a message's key may be given to this certificate now.
fn takes(certificate: &Certificate, now: i64) -> bool {
    certificate.enciphers && certificate.valid_at(now) && to_encrypt(certificate).is_some()
}

/// How a message goes out with S/MIME: signed, encrypted, or both, signed first.
pub struct Sealing<'a> {
    pub sign: Option<(&'a Own, Key)>,
    /// To's and Cc's certificates, and yours: the message that goes to them and to Sent.
    pub encrypt_to: Vec<&'a Certificate>,
    /// Each Bcc recipient's address, and the certificates of its own copy (theirs and yours).
    pub bcc: Vec<(String, Vec<&'a Certificate>)>,
    /// AES-GCM, which every program that receives it announced; else AES-CBC.
    pub gcm: bool,
}

/// `entity` signed (CMS, detached): its signed attributes say its type, the moment `when`,
/// its digest, and the ciphers Sioul reads.
pub fn sign(entity: &[u8], own: &Own, key: &Key, when: i64) -> Option<Vec<u8>> {
    let sha256 = seq(&[tlv(ber::OID, oid::SHA256)]);
    let time = jiff::Timestamp::from_second(when).ok()?.to_zoned(jiff::tz::TimeZone::UTC).strftime("%y%m%d%H%M%SZ").to_string();
    let reads: Vec<Vec<u8>> = [46, 42, 6, 2].iter().map(|last| seq(&[tlv(ber::OID, &aes_id(*last))])).collect();
    let attribute = |id: &[u8], value: Vec<u8>| seq(&[tlv(ber::OID, id), tlv(ber::SET, &value)]);
    let attributes = set(vec![
        attribute(oid::CONTENT_TYPE, tlv(ber::OID, oid::DATA)),
        attribute(oid::SIGNING_TIME, tlv(0x17, time.as_bytes())),
        attribute(oid::MESSAGE_DIGEST, tlv(ber::OCTETS, &sha2::Sha256::digest(entity))),
        attribute(oid::CAPABILITIES, seq(&reads)),
    ]);
    let (method, signature) = signature_of(key, &sha2::Sha256::digest(tlv(ber::SET, &attributes)))?;
    let certificates: Vec<u8> = std::iter::once(&own.certificate.der).chain(&own.chain).flatten().copied().collect();
    let signer = seq(&[integer(1), named(&own.certificate), sha256.clone(), tlv(0xa0, &attributes), method, tlv(ber::OCTETS, &signature)]);
    let signed = seq(&[integer(1), tlv(ber::SET, &sha256), seq(&[tlv(ber::OID, oid::DATA)]), tlv(0xa0, &certificates), tlv(ber::SET, &signer)]);
    Some(seq(&[tlv(ber::OID, oid::SIGNED), tlv(0xa0, &signed)]))
}

/// A signature of `digest` (SHA-256) by `key`, and the name of its method.
fn signature_of(key: &Key, digest: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    use p256::ecdsa::signature::hazmat::PrehashSigner;
    let curve = || seq(&[tlv(ber::OID, oid::ECDSA_SHA256)]);
    Some(match key {
        Key::Rsa(key) => {
            // Blinded; SHA-256's name goes before the digest (RFC 8017, §9.2).
            (seq(&[tlv(ber::OID, oid::RSA), vec![5, 0]]), key.pkcs1v15_sign_prehash::<rsa::sha2::Sha256>(digest).ok()?)
        }
        Key::P256(key) => {
            let signature: p256::ecdsa::Signature = p256::ecdsa::SigningKey::from(key).sign_prehash(digest).ok()?;
            (curve(), signature.to_der().as_bytes().to_vec())
        }
        Key::P384(key) => {
            let signature: p384::ecdsa::Signature = p384::ecdsa::SigningKey::from(key).sign_prehash(digest).ok()?;
            (curve(), signature.to_der().as_bytes().to_vec())
        }
    })
}

/// A certificate as a message names it: its issuer and its number.
fn named(certificate: &Certificate) -> Vec<u8> {
    seq(&[certificate.issuer_der.clone(), tlv(ber::INTEGER, &certificate.serial)])
}

/// The parts of a set, in the order DER wants.
fn set(mut parts: Vec<Vec<u8>>) -> Vec<u8> {
    parts.sort();
    parts.concat()
}

/// Someone's public key, a message's key to be given to it.
enum Theirs {
    Rsa(Box<rsa::PublicKey>),
    P256(p256::PublicKey),
    P384(p384::PublicKey),
}

/// The public key a message can be encrypted to; none for a kind Sioul does not write, or
/// an RSA key too short.
fn to_encrypt(certificate: &Certificate) -> Option<Theirs> {
    if certificate.rsa.is_some_and(|bits| bits < 2048) {
        return None;
    }
    let tree = ber::read(&certificate.der)?;
    let (kind, curve, bits) = key_in(&tree)?;
    if kind == oid::RSA {
        let tree = ber::read(bits)?;
        let part = |at: usize| Some(rsa::BoxedUint::from_be_slice_vartime(tree.parts.get(at)?.is(ber::INTEGER)?.body));
        return Some(Theirs::Rsa(Box::new(rsa::PublicKey::new(part(0)?, part(1)?).ok()?)));
    }
    match curve? {
        id::P256 => Some(Theirs::P256(p256::PublicKey::from_sec1_bytes(bits).ok()?)),
        id::P384 => Some(Theirs::P384(p384::PublicKey::from_sec1_bytes(bits).ok()?)),
        _ => None,
    }
}

/// `entity` encrypted to each of `to`, its text once: AES-256, in GCM or in CBC. The
/// `ContentInfo`, and its `smime-type`.
pub fn encrypt(entity: &[u8], to: &[&Certificate], gcm: bool) -> Option<(Vec<u8>, &'static str)> {
    let mut session = [0u8; 32];
    random(&mut session)?;
    let mut given = Vec::new();
    let mut agreed = false;
    for certificate in to {
        let public = to_encrypt(certificate)?;
        agreed |= !matches!(public, Theirs::Rsa(_));
        given.push(give(&session, certificate, &public)?);
    }
    if given.is_empty() {
        return None;
    }
    let recipients = tlv(ber::SET, &set(given));
    let text = |method: Vec<u8>, sealed: &[u8]| seq(&[tlv(ber::OID, oid::DATA), method, tlv(0x80, sealed)]);
    let (kind, name, inner) = if gcm {
        use aes_gcm::aead::Aead;
        let mut nonce = [0u8; 12];
        random(&mut nonce)?;
        let mut sealed = aes_gcm::Aes256Gcm::new_from_slice(&session).ok()?.encrypt(GenericArray::from_slice(&nonce), entity).ok()?;
        let tag = sealed.split_off(sealed.len() - 16);
        let method = seq(&[tlv(ber::OID, &aes_id(46)), seq(&[tlv(ber::OCTETS, &nonce), integer(16)])]);
        (oid::AUTH_ENVELOPED, "authEnveloped-data", seq(&[integer(0), recipients, text(method, &sealed), tlv(ber::OCTETS, &tag)]))
    } else {
        let mut iv = [0u8; 16];
        random(&mut iv)?;
        let sealed = cbc::Encryptor::<aes::Aes256>::new_from_slices(&session, &iv).ok()?.encrypt_padded_vec_mut::<Pkcs7>(entity);
        let method = seq(&[tlv(ber::OID, &aes_id(42)), tlv(ber::OCTETS, &iv)]);
        (oid::ENVELOPED, "enveloped-data", seq(&[integer(if agreed { 2 } else { 0 }), recipients, text(method, &sealed)]))
    };
    Some((seq(&[tlv(ber::OID, kind), tlv(0xa0, &inner)]), name))
}

/// The message's key given to one certificate (RFC 5652, RecipientInfo).
fn give(session: &[u8], certificate: &Certificate, public: &Theirs) -> Option<Vec<u8>> {
    let mut rng = p256::elliptic_curve::rand_core::OsRng;
    // The sender's key for this message alone, and what it agrees on with theirs.
    let (point, shared) = match public {
        Theirs::Rsa(key) => {
            let text = key.pkcs1v15_encrypt(session).ok()?;
            return Some(seq(&[integer(0), named(certificate), seq(&[tlv(ber::OID, oid::RSA), vec![5, 0]]), tlv(ber::OCTETS, &text)]));
        }
        Theirs::P256(key) => {
            let mine = p256::ecdh::EphemeralSecret::random(&mut rng);
            (mine.public_key().to_sec1_bytes().to_vec(), mine.diffie_hellman(key).raw_secret_bytes().to_vec())
        }
        Theirs::P384(key) => {
            let mine = p384::ecdh::EphemeralSecret::random(&mut rng);
            (mine.public_key().to_sec1_bytes().to_vec(), mine.diffie_hellman(key).raw_secret_bytes().to_vec())
        }
    };
    let wrap = seq(&[tlv(ber::OID, &aes_id(45))]);
    let with = stretched::<sha2::Sha256>(&shared, &mixing(&wrap, None, 256), 32);
    let method = seq(&[tlv(ber::OID, &[id::ECDH_SHA2, &[1]].concat()), wrap]);
    let sender = tlv(0xa0, &tlv(0xa1, &[seq(&[tlv(ber::OID, oid::EC_KEY)]), tlv(ber::BITS, &[&[0][..], &point].concat())].concat()));
    let each = seq(&[seq(&[named(certificate), tlv(ber::OCTETS, &wrapped(&with, session)?)])]);
    Some(tlv(0xa1, &[integer(3), sender, method, each].concat()))
}

/// What two keys' secret is mixed with (RFC 5753, ECC-CMS-SharedInfo).
fn mixing(wrap: &[u8], beside: Option<&[u8]>, bits: u32) -> Vec<u8> {
    let mut info = vec![wrap.to_vec()];
    info.extend(beside.map(|b| tlv(0xa0, &tlv(ber::OCTETS, b))));
    info.push(tlv(0xa2, &tlv(ber::OCTETS, &bits.to_be_bytes())));
    seq(&info)
}

/// AES-256's key wrap (RFC 3394).
fn wrapped(with: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    use aes::cipher::BlockEncrypt;
    let cipher = aes::Aes256::new_from_slice(with).ok()?;
    let (mut first, mut rest) = ([0xa6u8; 8], key.to_vec());
    let count = rest.len() / 8;
    for turn in 0..6 {
        for at in 0..count {
            let mut block = [0u8; 16];
            block[..8].copy_from_slice(&first);
            block[8..].copy_from_slice(&rest[at * 8..at * 8 + 8]);
            cipher.encrypt_block(GenericArray::from_mut_slice(&mut block));
            first = (u64::from_be_bytes(block[..8].try_into().ok()?) ^ (count * turn + at + 1) as u64).to_be_bytes();
            rest[at * 8..at * 8 + 8].copy_from_slice(&block[8..]);
        }
    }
    Some([&first[..], &rest].concat())
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
