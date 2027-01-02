// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Notes and papers in the shared folder, one file at a time (docs/database.md,
//! "Notes and papers"). Each file is compressed (gzip), sealed in pieces
//! (XChaCha20-Poly1305), and kept once under a name made from its content:
//! `blobs/<name>`. A record in the log says which content each file holds
//! (`share`): a change sends that file alone, and a content in two places is
//! sent once. Written once, under a hidden name then renamed: any sync app
//! carries a new file. The folder's server sees how big each is, never its
//! name nor what it holds.
//!
//! Two keys of its own, made from the records' key (HKDF-SHA-256): one seals
//! the pieces, one names the files; the records' key itself seals nothing here.
//!
//! Never a whole file in memory: read, compressed and sealed a piece at a
//! time, opened and written back the same way beside its place, and checked
//! against its record before it takes that place.

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// Files larger than this stay on their device.
pub const LARGEST: u64 = 64 << 20;
/// A sealed file no record points to any more is removed by its writer after
/// this long. A device needs a superseded content only between reading the
/// record that names it and the one that supersedes it, and a device back
/// after a long time reads both in one exchange and writes the latest: two
/// weeks is ample. Until 15 October 2026 it was 90 days, and some 25 to 45 MB
/// of one folder were replaced contents (docs/database.md, "Old
/// contents go"). Earlier versions kept by reference stay less long
/// (`history::SEALED_DAYS`), and a content used again is made fresh well
/// within it (`FRESH_DAYS`). Only once every device of the sharing keeps
/// them so too (`KEEPING`, `share::unused_days`): else `UNUSED_DAYS_BEFORE`.
pub const UNUSED_DAYS: i64 = 14;
/// How long they stay while a device of the sharing runs a Sioul from before
/// 15 October 2026 (its entry says no `KEEPING`): it makes a content it uses
/// again fresh only past 30 days, and keeps earlier versions by reference 60
/// days, both counting on 90. A phone of that kind under eDrive, which keeps
/// every sealed file it brought, putting back a version swept from the
/// server, would name a content that no device sends again.
pub const UNUSED_DAYS_BEFORE: i64 = 90;
/// What a device's sealed entry says of how it keeps sealed files
/// (`devices::Entry::keeping`), the latest this Sioul says: `KEEPING_FRESH`.
/// 0, unsaid: an older Sioul's 90, 30 and 60.
pub const KEEPING: u32 = KEEPING_FRESH;
/// From 15 October 2026: two weeks, made fresh past a week, earlier versions
/// by reference 12 days (`share::unused_days`).
pub const KEEPING_TWO_WEEKS: u32 = 1;
/// From 17 October 2026, the same, and a file another device took out kept
/// among its earlier versions as a copy, never by reference
/// (`history::keep_moved`): once every device that counts says so, the
/// content of a note or paper taken out leaves once each read past the round
/// that took it out, with the sweep's care (`share::removed_by_rounds`).
pub const KEEPING_MOVED: u32 = 2;
/// From 27 October 2026, the same, and its notes say each line read
/// (`share::Seen::lines`), and a content another device sealed that its own
/// change names again is made fresh whatever its age and taken as its own
/// (`share::fresh_again`), so that it sends it again where the server lost
/// it: once every device that counts says so, the content of a note or paper
/// taken out leaves as soon as each read that it was (`share::stands`). A
/// device saying 2 makes such a content fresh only past a week (`put`): one
/// it put back the day after its sweep would be sent again by none (the
/// check of 9684719, must-fix 2).
pub const KEEPING_FRESH: u32 = 3;
/// A content sealed in the folder longer ago than this and used again has
/// its file made fresh (`put`), so that its writer, which may not have read
/// the record using it again yet, never sweeps it from under that record
/// (`sweep` keeps a file made fresh within `UNUSED_DAYS`). Half of
/// `UNUSED_DAYS`: it must stay below it (it was 30 days, below 90).
pub const FRESH_DAYS: i64 = UNUSED_DAYS / 2;
/// What is sealed at once.
const PIECE: usize = 1 << 20;
/// What is opened is inflated this much at a time: never far past `LARGEST`.
const INFLATED: usize = 64 << 10;
/// How a sealed file begins.
const MAGIC: &[u8] = b"sioul-blob 1\n";
/// In a piece's length: the last one, which holds nothing and says the file ends there.
const END: u32 = 1 << 31;
/// A nonce and a tag around each piece.
const AROUND: usize = 24 + 16;

/// Why a content could not be had from the folder.
#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    /// Not there yet: the sync app has not brought it, or only its empty placeholder.
    Missing,
    /// There, but it does not open whole, or opens to another content: damaged.
    Broken,
    /// It could not be written here (a folder not writable, a name a folder takes here).
    Local(String),
    /// No room for it here, and some left free (`disk::kept_free`).
    Room,
}

/// The keys of sealed files, made from the records' key for this format: one
/// seals the pieces, one names the files.
fn keys(key: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let made = hkdf::Hkdf::<Sha256>::new(None, key);
    let (mut sealing, mut naming) = ([0u8; 32], [0u8; 32]);
    made.expand(b"sioul blobs 1: sealing", &mut sealing).expect("32 bytes is a length HKDF gives");
    made.expand(b"sioul blobs 1: naming", &mut naming).expect("32 bytes is a length HKDF gives");
    (sealing, naming)
}

/// A content's name in the folder: made with a key, so that it tells nothing
/// of the content to whoever lacks it (not even that two folders hold the same file).
/// Each content's name is made once for a key and kept (`NAMING`).
pub fn name(key: &[u8; 32], hash: &str) -> String {
    name_in(&mut NAMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner), key, hash)
}

/// `name`, with what is kept in hand.
fn name_in(naming: &mut Option<Naming>, key: &[u8; 32], hash: &str) -> String {
    let fingerprint: [u8; 32] = Sha256::digest(key).into();
    if naming.as_ref().is_none_or(|n| n.fingerprint != fingerprint) {
        let mac = <Hmac<Sha256> as Mac>::new_from_slice(&keys(key).1).expect("HMAC takes any key");
        *naming = Some(Naming { fingerprint, mac, names: std::collections::HashMap::new() });
    }
    let Some(naming) = naming.as_mut() else { unreachable!("set above") };
    if let Some(name) = naming.names.get(hash) {
        return name.clone();
    }
    let mut mac = naming.mac.clone();
    mac.update(hash.as_bytes());
    let made = hex(&mac.finalize().into_bytes());
    if naming.names.len() >= NAMES_KEPT {
        naming.names.clear();
    }
    naming.names.insert(hash.to_string(), made.clone());
    made
}

/// What `name` keeps for the key it was last given: the key's fingerprint
/// (its SHA-256, which tells nothing of it), the naming key's MAC keyed once,
/// and each content's name made, by its hash. An exchange names every
/// current content several times (what is current, what leaves, what the
/// server needs): with 2,000 notes, deriving the naming key and the MAC for
/// each took a third of the window's exchange at rest (11 November 2026).
struct Naming {
    fingerprint: [u8; 32],
    mac: Hmac<Sha256>,
    names: std::collections::HashMap<String, String>,
}

static NAMING: std::sync::Mutex<Option<Naming>> = std::sync::Mutex::new(None);

/// The names kept and the naming key's MAC let go (`NAMING`): sharing stopped here.
pub fn forget_names() {
    *NAMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// Whether names made with `key` are kept (`NAMING`), for tests.
#[cfg(test)]
pub(crate) fn names_kept_for(key: &[u8; 32]) -> bool {
    let fingerprint: [u8; 32] = Sha256::digest(key).into();
    NAMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|n| n.fingerprint == fingerprint)
}

/// Whether a name made with `key` is kept, for tests: made and looked for
/// without letting go of what is kept, which other tests fill for their own
/// keys at the same time.
#[cfg(test)]
pub(crate) fn a_name_made_is_kept(key: &[u8; 32], hash: &str) -> bool {
    let mut naming = NAMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let made = name_in(&mut naming, key, hash);
    naming.as_ref().is_some_and(|n| n.names.get(hash) == Some(&made))
}

/// Names kept at most (`Naming`): past them, they are made anew. Some
/// 200 bytes each.
const NAMES_KEPT: usize = 100_000;

pub fn path(folder: &Path, key: &[u8; 32], hash: &str) -> PathBuf {
    folder.join("blobs").join(name(key, hash))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    out
}

#[cfg(test)]
thread_local! {
    /// Files read through for their hash, in this test's thread.
    pub(crate) static HASHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A file's content hash (SHA-256) and size, read a piece at a time.
pub fn hash_file(path: &Path) -> std::io::Result<(String, u64)> {
    #[cfg(test)]
    HASHED.with(|n| n.set(n.get() + 1));
    let mut reading = Hashing { inner: crate::files::File::open(path)?, hasher: Sha256::new(), size: 0 };
    std::io::copy(&mut reading, &mut std::io::sink())?;
    Ok((hex(&reading.hasher.finalize()), reading.size))
}

/// What tells one copy of a file in the folder from another: its size, its
/// time, and, where the system says, its place on the disk and when that
/// changed (a copy brought again whole is another, even of the same size and time).
pub fn fingerprint(meta: &crate::files::Metadata) -> (u64, u64, u64) {
    let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
    #[cfg(unix)]
    let other = {
        meta.ino().wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (meta.ctime() as u64).wrapping_mul(1_000_000_000).wrapping_add(meta.ctime_nsec() as u64)
    };
    #[cfg(not(unix))]
    let other = meta.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
    (meta.len(), modified, other)
}

/// What passes through, hashed and counted.
struct Hashing<T> {
    inner: T,
    hasher: Sha256,
    size: u64,
}

impl<R: Read> Read for Hashing<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer)?;
        self.hasher.update(&buffer[..n]);
        self.size += n as u64;
        Ok(n)
    }
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buffer)?;
        self.hasher.update(&buffer[..n]);
        self.size += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// What a piece is bound to: its file, its place, and whether it is the end.
fn bound(name: &str, index: u64, end: bool) -> String {
    format!("blob\u{1f}{name}\u{1f}{index}{}", if end { "\u{1f}end" } else { "" })
}

/// As much as `reader` gives, up to `buffer`'s length.
fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

/// A file sealed into the folder, unless its content is there already (from
/// any device). `hash` is its content when gathered: read again here, a file
/// that changed meanwhile is not sent, the next look sends it. The size sealed
/// when written here; none when it was there. One there for long (`FRESH_DAYS`)
/// is made fresh: its writer does not take it out from under the record that
/// names it again, and a sync app carries the new time (eDrive sends a file
/// whose time changed), so that a copy taken out of the server comes back.
pub fn put(folder: &Path, key: &[u8; 32], source: &Path, hash: &str) -> Result<Option<u64>, String> {
    let target = path(folder, key, hash);
    if let Ok(meta) = crate::files::metadata(&target)
        && !meta.is_empty()
    {
        let old = meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > FRESH_DAYS as u64 * 86_400);
        if old {
            let _ = crate::files::File::options().write(true).open(&target).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        }
        return Ok(None);
    }
    seal_into(folder, key, source, hash).map(Some)
}

/// A sealed file of the folder made fresh, its time now, whatever its age: a
/// device naming again a content another device sealed (`share::fresh_again`),
/// so that its sync app sends it again (eDrive and Nextcloud send a file
/// whose time changed) and its writer, which may be sweeping it as taken out,
/// finds it used since (`share::stands`). Nothing when it is not there.
pub fn make_fresh(folder: &Path, key: &[u8; 32], hash: &str) {
    let target = path(folder, key, hash);
    let _ = crate::files::File::options().write(true).open(&target).and_then(|f| f.set_modified(std::time::SystemTime::now()));
}

/// A content sealed again over a copy in the folder that is damaged or cut
/// (not of the size it was sealed at), or gone: the size sealed.
pub fn put_again(folder: &Path, key: &[u8; 32], source: &Path, hash: &str) -> Result<u64, String> {
    seal_into(folder, key, source, hash)
}

fn seal_into(folder: &Path, key: &[u8; 32], source: &Path, hash: &str) -> Result<u64, String> {
    let target = path(folder, key, hash);
    let name = name(key, hash);
    let dir = folder.join("blobs");
    crate::share::private_dirs(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // A hidden name of its own: sync apps leave it alone until it is whole, and
    // two exchanges sealing one content never write into one file.
    let temporary = crate::share::temporary(&target);
    let sealed = (|| {
        let fail = |e: std::io::Error| format!("{}: {e}", temporary.display());
        let mut reading = Hashing { inner: crate::files::File::open(source).map_err(|e| format!("{}: {e}", source.display()))?, hasher: Sha256::new(), size: 0 };
        let mut packed = flate2::read::GzEncoder::new(&mut reading, flate2::Compression::default());
        let mut out = BufWriter::new(crate::share::new_private(&temporary).map_err(fail)?);
        out.write_all(MAGIC).map_err(fail)?;
        let cipher = XChaCha20Poly1305::new((&keys(key).0).into());
        let mut piece = vec![0u8; PIECE];
        let mut index = 0;
        loop {
            let n = fill(&mut packed, &mut piece).map_err(|e| format!("{}: {e}", source.display()))?;
            if n == 0 {
                break;
            }
            if packed.get_ref().size > LARGEST {
                return Err(format!("{}: changed while it was sealed", source.display()));
            }
            write_piece(&mut out, &cipher, &name, index, false, &piece[..n]).map_err(fail)?;
            index += 1;
        }
        write_piece(&mut out, &cipher, &name, index, true, &[]).map_err(fail)?;
        drop(packed);
        if hex(&reading.hasher.finalize()) != hash {
            return Err(format!("{}: changed while it was sealed", source.display()));
        }
        let file = out.into_inner().map_err(|e| fail(e.into_error()))?;
        file.sync_all().map_err(fail)?;
        let size = file.metadata().map_err(fail)?.len();
        crate::files::rename(&temporary, &target).map_err(|e| format!("{}: {e}", target.display()))?;
        Ok(size)
    })();
    if sealed.is_err() {
        let _ = crate::files::remove_file(&temporary);
    }
    sealed
}

/// A piece sealed and written: its length (its top bit set for the end), its nonce, what is sealed.
fn write_piece(out: &mut impl Write, cipher: &XChaCha20Poly1305, name: &str, index: u64, end: bool, plain: &[u8]) -> std::io::Result<()> {
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let sealed = cipher.encrypt(&nonce, Payload { msg: plain, aad: bound(name, index, end).as_bytes() }).map_err(|_| std::io::Error::other("sealing"))?;
    let length = (nonce.len() + sealed.len()) as u32 | if end { END } else { 0 };
    out.write_all(&length.to_be_bytes())?;
    out.write_all(&nonce)?;
    out.write_all(&sealed)
}

/// A content opened into `target` (a new hidden file beside the one it will
/// replace, `share::temporary`), and checked against its hash: whole and
/// right, or nothing (`target` removed). Never more than `LARGEST` bytes
/// written, whatever the file says. Opened from the folder, else from the
/// copy fetched from its server beside it (`remote::overlay`, brought by
/// `remote::fetch_wanted`): a copy fetched that does not open whole is taken
/// out there, and fetched again.
pub fn get(folder: &Path, key: &[u8; 32], hash: &str, target: &Path) -> Result<(), Fault> {
    get_unless(folder, key, hash, target, false)
}

/// As `get`, the folder's copy passed over as damaged when `damaged`: found
/// so before, and the same copy still (`share::receive`).
pub(crate) fn get_unless(folder: &Path, key: &[u8; 32], hash: &str, target: &Path, damaged: bool) -> Result<(), Fault> {
    let here = if damaged { Err(Fault::Broken) } else { get_from(folder, key, hash, target) };
    let Err(fault @ (Fault::Missing | Fault::Broken)) = here else { return here };
    let Some(fetched) = crate::remote::overlay(folder) else { return Err(fault) };
    match get_from(&fetched, key, hash, target) {
        Ok(()) => Ok(()),
        Err(Fault::Broken) => {
            let _ = crate::files::remove_file(path(&fetched, key, hash));
            Err(fault)
        }
        Err(Fault::Missing) => Err(fault),
        Err(other) => Err(other),
    }
}

pub(crate) fn get_from(folder: &Path, key: &[u8; 32], hash: &str, target: &Path) -> Result<(), Fault> {
    let opened = open_into(folder, key, hash, target);
    if opened.is_err() {
        let _ = crate::files::remove_file(target);
    }
    opened
}

/// Whether the sealed file at `path` (its name in `blobs/`) opens with `key`
/// to a content that begins with `prefix`: its first piece alone opened, and
/// inflated no further than `prefix` (a spam filter's table told by its
/// first bytes, `share::sweep_old_tables`). False for anything that does not
/// open so, a piece of another key, a file cut short, an empty placeholder.
pub(crate) fn begins_with(path: &Path, key: &[u8; 32], prefix: &[u8]) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    let Some(file) = present(path) else { return false };
    let mut reader = BufReader::new(file);
    if begins(&mut reader).is_err() {
        return false;
    }
    let mut length = [0u8; 4];
    if reader.read_exact(&mut length).is_err() {
        return false;
    }
    let length = u32::from_be_bytes(length);
    let (end, length) = (length & END != 0, (length & !END) as usize);
    if end || !(AROUND..=PIECE + AROUND).contains(&length) {
        return false;
    }
    let mut sealed = vec![0u8; length];
    if reader.read_exact(&mut sealed).is_err() {
        return false;
    }
    let (nonce, body) = sealed.split_at(24);
    let Ok(plain) = XChaCha20Poly1305::new((&keys(key).0).into()).decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad: bound(name, 0, false).as_bytes() }) else { return false };
    let mut first = vec![0u8; prefix.len()];
    flate2::read::GzDecoder::new(plain.as_slice()).read_exact(&mut first).is_ok() && first == prefix
}

/// The sealed file at `path` opens whole to the content `hash`, checked as
/// `get` checks it, nothing written: a copy fetched is kept only so
/// (`remote::fetch_wanted`).
pub fn check(path: &Path, key: &[u8; 32], hash: &str) -> Result<(), Fault> {
    let Some(file) = present(path) else { return Err(Fault::Missing) };
    let mut reader = BufReader::new(file);
    begins(&mut reader)?;
    unseal(reader, key, &name(key, hash), hash, std::io::sink(), &|e| Fault::Local(format!("{}: {e}", path.display()))).map(|_| ())
}

/// A sealed file there, opened; none when it is not, or only its empty
/// placeholder (files kept on demand), which is not a damaged one.
fn present(path: &Path) -> Option<crate::files::File> {
    let file = crate::files::File::open(path).ok()?;
    (file.metadata().map_or(0, |m| m.len()) > 0).then_some(file)
}

/// A sealed file begins as one does.
fn begins(reader: &mut impl Read) -> Result<(), Fault> {
    let mut magic = [0u8; MAGIC.len()];
    if reader.read_exact(&mut magic).is_err() || magic != MAGIC {
        return Err(Fault::Broken);
    }
    Ok(())
}

fn open_into(folder: &Path, key: &[u8; 32], hash: &str, target: &Path) -> Result<(), Fault> {
    let name = name(key, hash);
    let Some(file) = present(&folder.join("blobs").join(&name)) else { return Err(Fault::Missing) };
    let mut reader = BufReader::new(file);
    begins(&mut reader)?;
    let local = |e: std::io::Error| Fault::Local(format!("{}: {e}", target.display()));
    // Yours alone (0600 on Unix): it takes the place of the file here.
    let out = BufWriter::new(crate::share::new_private(target).map_err(local)?);
    let out = unseal(reader, key, &name, hash, out, &local)?;
    out.into_inner().map_err(|e| local(e.into_error()))?.sync_all().map_err(local)
}

/// A sealed file's pieces, past its beginning, opened into `out` and checked
/// against the content's hash: `out` given back once all of it opened whole and right.
fn unseal<W: Write>(mut reader: impl Read, key: &[u8; 32], name: &str, hash: &str, out: W, local: &dyn Fn(std::io::Error) -> Fault) -> Result<W, Fault> {
    let mut unpacked = flate2::write::GzDecoder::new(Hashing { inner: out, hasher: Sha256::new(), size: 0 });
    let cipher = XChaCha20Poly1305::new((&keys(key).0).into());
    // A write that fails on bad compressed data, or on data past its end, is
    // a damaged file; on anything else, a problem here.
    let fault = |e: std::io::Error| if matches!(e.kind(), std::io::ErrorKind::InvalidInput | std::io::ErrorKind::InvalidData | std::io::ErrorKind::WriteZero) { Fault::Broken } else { local(e) };
    let mut index = 0;
    loop {
        let mut length = [0u8; 4];
        // Cut short before its end: damaged (or still arriving, which a sync app never shows).
        reader.read_exact(&mut length).map_err(|_| Fault::Broken)?;
        let length = u32::from_be_bytes(length);
        let (end, length) = (length & END != 0, (length & !END) as usize);
        if !(AROUND..=PIECE + AROUND).contains(&length) {
            return Err(Fault::Broken);
        }
        let mut sealed = vec![0u8; length];
        reader.read_exact(&mut sealed).map_err(|_| Fault::Broken)?;
        let (nonce, body) = sealed.split_at(24);
        let plain = cipher.decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad: bound(name, index, end).as_bytes() }).map_err(|_| Fault::Broken)?;
        if end {
            break;
        }
        // Inflated a little at a time: a piece that inflates past the largest file is stopped there.
        for part in plain.chunks(INFLATED) {
            unpacked.write_all(part).map_err(fault)?;
            if unpacked.get_ref().size > LARGEST {
                return Err(Fault::Broken);
            }
        }
        index += 1;
    }
    // Nothing after the end.
    if reader.read(&mut [0u8; 1]).map_or(true, |n| n > 0) {
        return Err(Fault::Broken);
    }
    let Hashing { inner, hasher, .. } = unpacked.finish().map_err(fault)?;
    if hex(&hasher.finalize()) != hash {
        return Err(Fault::Broken);
    }
    Ok(inner)
}

/// The sealed files this device wrote that no record points to any more,
/// removed once that has lasted `UNUSED_DAYS`. `mine` holds when a record last
/// pointed to each (milliseconds), `used` the names records point to now, or
/// named lately. One whose file was made fresh lately (sealed again, named
/// again by another device) stays. `day_start`: today's midnight here
/// (milliseconds), by which the uses are said again (`restamp_due`).
pub fn sweep(folder: &Path, mine: &mut BTreeMap<String, i64>, used: &BTreeSet<String>, now_ms: i64, day_start: i64) {
    sweep_after(folder, mine, used, now_ms, UNUSED_DAYS, day_start);
}

/// Whether a sealed file in use, last said used at `last`, is said used
/// again now (`now_ms`), all in milliseconds: once a day, by the calendar
/// day here (`day_start`, today's midnight), every such file at the first
/// exchange of the day. The time counts in weeks, and the memory holding it
/// is written only when it changes (a computer's held 25 MB, rewritten at
/// every exchange for these times alone, 8 October 2026). Until 29 December
/// 2026 each file was said again 24 hours after its own last time: with
/// thousands of files said at every hour of the day, a few fell due at
/// nearly every exchange, and the memory was written whole for them each
/// minute. A use is known a day late at most, as before: past a day since
/// its last time it is said again whatever the day (a day of 25 hours, when
/// the clocks go back).
pub fn restamp_due(last: i64, now_ms: i64, day_start: i64) -> bool {
    let day = 86_400_000;
    last < day_start || now_ms - last >= day
}

/// As `sweep`, after `days` unused: `UNUSED_DAYS`, or `UNUSED_DAYS_BEFORE`
/// while a device of the sharing runs an older Sioul (`share::unused_days`).
pub fn sweep_after(folder: &Path, mine: &mut BTreeMap<String, i64>, used: &BTreeSet<String>, now_ms: i64, days: i64, day_start: i64) {
    let unused = days * 86_400_000;
    // Said used again once a day at most (`restamp_due`). So a content goes
    // a day early at most: `UNUSED_DAYS` less a day after its last use,
    // which earlier versions kept by reference stay within
    // (`history::SEALED_DAYS`).
    mine.retain(|name, last| {
        if used.contains(name) {
            if restamp_due(*last, now_ms, day_start) {
                *last = now_ms;
            }
            return true;
        }
        if now_ms - *last < unused {
            return true;
        }
        let path = folder.join("blobs").join(name);
        let fresh = crate::files::metadata(&path).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| (age.as_millis() as i64) < unused);
        if fresh {
            *last = now_ms;
            return true;
        }
        let _ = crate::files::remove_file(path);
        false
    });
}

/// The sealed files of the others' notes and papers this device waits for:
/// their records came, and the files they name are neither in the folder nor
/// fetched beside it yet (docs/database.md, "Sealed files fetched when
/// waited for"). The exchange says which (`share::exchange`), the pull's
/// fetch brings them from the folder's server (`remote::fetch_wanted`).
/// Kept in `share/wanted.toml` beside the sharing's memory, never shared;
/// none when nothing waits.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Wanted {
    /// By the sealed file's name in the folder (`name`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub blobs: BTreeMap<String, Want>,
    /// Sioul keeping the folder itself: the texts' media a computer lacks,
    /// by the sealed file's name, asked by the texts' page as it brings them
    /// (the window's `texts::fetch_media`), fetched by name as the others
    /// are (`remote`); never touched by the exchange, which asks `blobs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub media: BTreeMap<String, Want>,
    /// When a large one last came on a metered or slow connection (Unix seconds).
    #[serde(default)]
    pub large_at: i64,
}

/// A sealed file waited for.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Want {
    /// Its content's hash: the copy fetched is checked against it (`check`).
    #[serde(default)]
    pub hash: String,
    /// The file's size, as its record says it (bytes).
    #[serde(default)]
    pub size: u64,
    /// Waited for since (Unix seconds).
    #[serde(default)]
    pub since: i64,
    /// Fetches in a row that did not bring it whole, and none tried before `again` (Unix seconds).
    #[serde(default)]
    pub tries: u32,
    #[serde(default)]
    pub again: i64,
    /// The server's ETag of the copy that came whole and did not open to
    /// its content (`remote`): asked again only once the server's copy is
    /// another (its ETag, a few hundred bytes), never downloaded whole again
    /// while it stays the same. "" when none failed so. Until 16 December
    /// 2026 such a copy came down again after each backoff, an hour apart
    /// at most, for as long as it was waited for.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub seen: String,
    /// The server's ETag of the copy a cut download began (`remote`): what
    /// came of it is kept beside its place and the next try asks only the
    /// rest (`Range`, `If-Range`). "" when none was cut, or its ETag unsaid.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_etag: String,
}

impl Wanted {
    /// Beside the sharing's memory: `<state>/share/wanted.toml`.
    pub fn path(memory: &Path) -> PathBuf {
        memory.with_file_name("wanted.toml")
    }

    pub fn load(memory: &Path) -> Wanted {
        crate::files::read_to_string(Wanted::path(memory)).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    /// Changed under its lock (the exchange and the fetch, in two processes
    /// maybe), written only when it changed; taken out once nothing waits.
    pub fn change(memory: &Path, change: impl FnOnce(&mut Wanted)) -> Result<(), String> {
        let path = Wanted::path(memory);
        sioul_core::filelock::with_lock(&path, || {
            let before = Wanted::load(memory);
            let mut wanted = before.clone();
            change(&mut wanted);
            if wanted == before {
                return Ok(());
            }
            if wanted.blobs.is_empty() && wanted.media.is_empty() {
                return match crate::files::remove_file(&path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
                    _ => Ok(()),
                };
            }
            let text = toml::to_string(&wanted).map_err(|e| e.to_string())?;
            crate::share::write_atomically(&path, format!("# Sioul: the others' sealed notes and papers this device waits for (docs/database.md). Never shared.\n{text}").as_bytes())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-blobs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn temporary(base: &Path) -> PathBuf {
        crate::share::temporary(&base.join("scan.pdf"))
    }

    #[test]
    fn sealed_whole_and_opened_whole() {
        let base = scratch("whole");
        let folder = base.join("vault");
        let key = [3u8; 32];
        // Larger than a piece, and hard to compress: several pieces.
        let mut bytes = Vec::new();
        let mut x = 7u32;
        while bytes.len() < 2 * PIECE + 1000 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            bytes.extend_from_slice(&x.to_le_bytes());
        }
        let source = base.join("scan.pdf");
        std::fs::write(&source, &bytes).unwrap();
        let (hash, size) = hash_file(&source).unwrap();
        assert_eq!(size, bytes.len() as u64);
        let sealed_size = put(&folder, &key, &source, &hash).unwrap().unwrap();
        assert_eq!(std::fs::metadata(path(&folder, &key, &hash)).unwrap().len(), sealed_size);
        assert_eq!(put(&folder, &key, &source, &hash).unwrap(), None, "a content already there is not sealed again");
        let target = temporary(&base);
        get(&folder, &key, &hash, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), bytes);
        // Another key: nothing opens.
        let other = temporary(&base);
        assert_eq!(get(&folder, &[4u8; 32], &hash, &other), Err(Fault::Missing), "another key names it otherwise");
        let sealed = path(&folder, &key, &hash);
        std::fs::copy(&sealed, path(&folder, &[4u8; 32], &hash)).unwrap();
        assert_eq!(get(&folder, &[4u8; 32], &hash, &other), Err(Fault::Broken));
        assert!(!other.exists(), "nothing half written is left");
        // Damaged in the middle, cut short, longer than its end, emptied: never opened to something else.
        let whole = std::fs::read(&sealed).unwrap();
        let mut damaged = whole.clone();
        damaged[whole.len() / 2] ^= 0x40;
        for (bytes, fault) in [(damaged, Fault::Broken), (whole[..whole.len() - 50].to_vec(), Fault::Broken), ([whole.clone(), b"more".to_vec()].concat(), Fault::Broken), (Vec::new(), Fault::Missing)] {
            std::fs::write(&sealed, &bytes).unwrap();
            assert_eq!(get(&folder, &key, &hash, &temporary(&base)), Err(fault));
        }
        // Sealed again over a damaged copy: whole again.
        put_again(&folder, &key, &source, &hash).unwrap();
        get(&folder, &key, &hash, &temporary(&base)).unwrap();
        // The name says nothing of the content: not its hash, not what the records' key alone would make.
        assert!(!name(&key, &hash).contains(&hash[..16]));
        let mut plain = <Hmac<Sha256> as Mac>::new_from_slice(&key).unwrap();
        plain.update(hash.as_bytes());
        assert_ne!(name(&key, &hash), hex(&plain.finalize().into_bytes()));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A content's name, kept once made (`NAMING`), is the one made anew from
    /// the key (HKDF's naming key, HMAC-SHA-256, in hex), for each key alike:
    /// another key names it otherwise, and the first key's names come back
    /// the same after it.
    #[test]
    fn names_kept_are_the_names_made_for_their_key() {
        let made = |key: &[u8; 32], hash: &str| {
            let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&keys(key).1).unwrap();
            mac.update(hash.as_bytes());
            mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>()
        };
        let (one, two) = ([11u8; 32], [12u8; 32]);
        let hashes: Vec<String> = (0..50).map(|n| format!("{n:064x}")).collect();
        for _ in 0..2 {
            for hash in &hashes {
                assert_eq!(name(&one, hash), made(&one, hash));
                assert_eq!(name(&one, hash), made(&one, hash), "kept");
                assert_eq!(name(&two, hash), made(&two, hash), "another key");
                assert_ne!(name(&one, hash), name(&two, hash));
            }
        }
        assert_eq!(hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
    }

    /// A copy fetched is checked as `get` checks it, nothing written: whole
    /// and right, damaged, of another content, or only a placeholder.
    #[test]
    fn a_copy_is_checked_whole_without_being_written() {
        let base = scratch("check");
        let folder = base.join("vault");
        let key = [6u8; 32];
        let source = base.join("note.md");
        std::fs::write(&source, "a note\n".repeat(300)).unwrap();
        let (hash, _) = hash_file(&source).unwrap();
        put(&folder, &key, &source, &hash).unwrap();
        let sealed = path(&folder, &key, &hash);
        assert_eq!(check(&sealed, &key, &hash), Ok(()));
        assert_eq!(check(&sealed, &key, &"0".repeat(64)), Err(Fault::Broken), "another content");
        let whole = std::fs::read(&sealed).unwrap();
        let mut damaged = whole.clone();
        damaged[whole.len() - 30] ^= 0x01;
        std::fs::write(&sealed, &damaged).unwrap();
        assert_eq!(check(&sealed, &key, &hash), Err(Fault::Broken));
        std::fs::write(&sealed, b"").unwrap();
        assert_eq!(check(&sealed, &key, &hash), Err(Fault::Missing));
        assert_eq!(check(&base.join("none"), &key, &hash), Err(Fault::Missing));
        assert_eq!(std::fs::read_dir(folder.join("blobs")).unwrap().count(), 1, "nothing written beside");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_bomb_stops_at_the_largest_file() {
        let base = scratch("bomb");
        let folder = base.join("vault");
        let key = [5u8; 32];
        // A key holder's file: pieces of zeros that inflate a thousand times.
        let zeros = vec![0u8; 3 * PIECE];
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        for _ in 0..30 {
            packed.write_all(&zeros).unwrap();
        }
        let packed = packed.finish().unwrap();
        let hash = "0".repeat(64);
        let name = name(&key, &hash);
        let cipher = XChaCha20Poly1305::new((&keys(&key).0).into());
        let mut out = MAGIC.to_vec();
        for (index, piece) in packed.chunks(PIECE).enumerate() {
            write_piece(&mut out, &cipher, &name, index as u64, false, piece).unwrap();
        }
        write_piece(&mut out, &cipher, &name, packed.chunks(PIECE).count() as u64, true, &[]).unwrap();
        std::fs::create_dir_all(folder.join("blobs")).unwrap();
        std::fs::write(folder.join("blobs").join(&name), &out).unwrap();
        let target = temporary(&base);
        assert_eq!(get(&folder, &key, &hash, &target), Err(Fault::Broken));
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_file_changed_while_sealed_is_not_sent() {
        let base = scratch("changed");
        let folder = base.join("vault");
        let source = base.join("note.md");
        std::fs::write(&source, "before").unwrap();
        let (hash, _) = hash_file(&source).unwrap();
        std::fs::write(&source, "after, longer").unwrap();
        assert!(put(&folder, &[1u8; 32], &source, &hash).is_err());
        assert!(!path(&folder, &[1u8; 32], &hash).exists());
        assert_eq!(std::fs::read_dir(folder.join("blobs")).unwrap().count(), 0, "no hidden file left behind");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Two weeks unused, gone (90 days until 15 October 2026: this test's
    /// "recent" was 20 days, "unused" 100; the times now follow `UNUSED_DAYS`).
    #[test]
    fn unused_ones_go_after_two_weeks() {
        let base = scratch("sweep");
        let folder = base.join("vault");
        std::fs::create_dir_all(folder.join("blobs")).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(100 * 86_400);
        for name in ["used", "unused", "recent", "fresh", "just-past"] {
            std::fs::write(folder.join("blobs").join(name), "x").unwrap();
            if name != "fresh" {
                std::fs::File::options().write(true).open(folder.join("blobs").join(name)).unwrap().set_modified(old).unwrap();
            }
        }
        let day = 86_400_000;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        let mut mine: BTreeMap<String, i64> = [
            ("used".to_string(), now - 100 * day),
            ("unused".to_string(), now - 100 * day),
            ("recent".to_string(), now - (UNUSED_DAYS - 1) * day),
            ("fresh".to_string(), now - 100 * day),
            ("just-past".to_string(), now - UNUSED_DAYS * day - 1),
        ]
        .into();
        sweep(&folder, &mut mine, &["used".to_string()].into(), now, now);
        assert!(folder.join("blobs/used").exists() && folder.join("blobs/recent").exists());
        assert!(folder.join("blobs/fresh").exists(), "sealed or named again lately: kept");
        assert!(!folder.join("blobs/unused").exists());
        assert!(!folder.join("blobs/just-past").exists(), "two weeks and a moment: gone");
        assert_eq!(mine.get("used"), Some(&now));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A content used again is made fresh when it was sealed more than
    /// `FRESH_DAYS` ago, so that its writer's sweep, two weeks after its last
    /// use, never takes it from under the record using it again; a recent one
    /// is left as it is (its sync app has nothing to carry).
    #[test]
    fn a_content_used_again_is_made_fresh_within_the_sweeps_time() {
        const { assert!(FRESH_DAYS < UNUSED_DAYS && FRESH_DAYS > 0) };
        let base = scratch("fresh");
        let folder = base.join("vault");
        let key = [8u8; 32];
        let day = std::time::Duration::from_secs(86_400);
        for (n, age, touched) in [(1, FRESH_DAYS + 1, true), (2, FRESH_DAYS - 1, false)] {
            let source = base.join(format!("note-{n}.md"));
            std::fs::write(&source, format!("note {n}\n").repeat(50)).unwrap();
            let (hash, _) = hash_file(&source).unwrap();
            assert!(put(&folder, &key, &source, &hash).unwrap().is_some());
            let sealed = path(&folder, &key, &hash);
            let then = std::time::SystemTime::now() - day * age as u32;
            std::fs::File::options().write(true).open(&sealed).unwrap().set_modified(then).unwrap();
            assert_eq!(put(&folder, &key, &source, &hash).unwrap(), None, "there already: not sealed again");
            let modified = std::fs::metadata(&sealed).unwrap().modified().unwrap();
            assert_eq!(modified > then + day, touched, "sealed {age} days ago");
            // Made fresh, the sweep keeps it whatever its writer last knew of it.
            let mut mine: BTreeMap<String, i64> = [(name(&key, &hash), 0)].into();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
            sweep(&folder, &mut mine, &BTreeSet::new(), now, now);
            assert!(sealed.exists(), "sealed {age} days ago, used again: kept");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
