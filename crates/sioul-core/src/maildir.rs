// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Messages on disk: a Maildir (`new/` and `cur/`), or a plain folder of `.eml` files.
//!
//! Sioul writes what it fetches as a Maildir (<https://cr.yp.to/proto/maildir.html>),
//! so notmuch, mutt or any other reader can open the same folders. Each file
//! name carries where the message sits on the server, `U<uidvalidity>-<uid>`,
//! so the Porch knows what you have seen without opening the files.
//!
//! After the flags, two IMAP keywords (RFC 9051 §2.3.2) are kept as Dovecot
//! keeps them: a lowercase letter each, named in the folder's
//! `dovecot-keywords` file. They say what you, or a mail client, said of a
//! message: junk (`$Junk`), or not junk (`$NotJunk`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::card::{Card, ImapOrigin};

/// `$Junk`'s letter.
pub const JUNK: char = 'a';
/// `$NotJunk`'s letter.
pub const NOT_JUNK: char = 'b';
/// The keywords kept, by letter, as the folder's `dovecot-keywords` file numbers them (a is 0, b is 1).
pub const KEYWORDS: [(char, &str); 2] = [(JUNK, "$Junk"), (NOT_JUNK, "$NotJunk")];

/// The letter of an IMAP keyword Sioul keeps; none for the others. Case
/// does not matter: `$junk` is `$Junk` to IMAP servers.
pub fn keyword_letter(keyword: &str) -> Option<char> {
    KEYWORDS.iter().find(|(_, name)| name.eq_ignore_ascii_case(keyword)).map(|(letter, _)| *letter)
}

/// What a stored message's file name says of it, junk or not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keywords {
    /// `$Junk`.
    pub junk: bool,
    /// `$NotJunk`.
    pub not_junk: bool,
}

/// The keywords in a stored message's file name.
pub fn keywords_of(path: &Path) -> Keywords {
    let flags = flags_of(path);
    Keywords { junk: flags.contains(JUNK), not_junk: flags.contains(NOT_JUNK) }
}

/// The folder's `dovecot-keywords` file, which names the letters, written
/// once, when a letter is first kept there: Dovecot reads the same folder alike.
fn name_keywords(folder: &Path, flags: &str) {
    let file = folder.join("dovecot-keywords");
    if KEYWORDS.iter().any(|(letter, _)| flags.contains(*letter)) && !file.present() {
        let names: String = KEYWORDS.iter().enumerate().map(|(n, (_, name))| format!("{n} {name}\n")).collect();
        let _ = crate::files::write(file, names);
    }
}

/// What separates a message's unique name from its flags: ":" by the Maildir
/// convention, "!" on Windows, where ":" cannot be in a file name (mbsync does
/// the same). Both are read on every system.
pub const INFO: char = if cfg!(windows) { '!' } else { ':' };

/// "1759400000.U17-4521.sioul:2,FS" → "1759400000.U17-4521.sioul".
pub fn unique_part(name: &str) -> &str {
    name.split([':', '!']).next().unwrap_or(name)
}

/// The flags after ":2," or "!2,".
fn flags_part(name: &str) -> Option<&str> {
    name.split_once(":2,").or_else(|| name.split_once("!2,")).map(|(_, flags)| flags)
}
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Every message of a Maildir or folder, oldest first.
pub fn read_messages(dir: &Path) -> Vec<Card> {
    read_messages_where(dir, |_| true)
}

/// The messages whose server origin passes `keep`, oldest first; the others are not even read.
pub fn read_messages_where(dir: &Path, keep: impl Fn(Option<ImapOrigin>) -> bool) -> Vec<Card> {
    let maildir = [dir.join("new"), dir.join("cur")];
    let folders: Vec<PathBuf> = if maildir.iter().any(|d| d.present_dir()) {
        maildir.into_iter().filter(|d| d.present_dir()).collect()
    } else {
        vec![dir.to_path_buf()]
    };
    let mut cards: Vec<Card> = folders.iter().flat_map(|f| read_folder(f, &keep)).collect();
    cards.sort_by_key(|c| c.date.unwrap_or(0));
    cards
}

fn read_folder(folder: &Path, keep: &impl Fn(Option<ImapOrigin>) -> bool) -> Vec<Card> {
    let Ok(entries) = crate::files::read_dir(folder) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.present_file() && !is_hidden(p) && keep(origin_of(p)))
        .filter_map(|p| read_one(&p))
        .collect()
}

/// One message file as a card. While a `CardsKept` lives in this thread, a
/// message already read in it is not parsed again: the file's name less its
/// flags, its size and its time say it is the same (a message's content never
/// changes; its flags move it between `new/` and `cur/`).
pub fn read_one(path: &Path) -> Option<Card> {
    read_one_as(path, None, None)
}

/// `read_one`, what its folder's listing said of the file given (`meta`:
/// its key made from it, the disk not asked again), read in `pass`
/// (`files::Pass`): the Porch's making, which lists each folder (perf, 16
/// December 2026: a metadata and three stats more for each message).
pub fn read_one_listed(path: &Path, meta: &crate::files::Metadata, pass: &crate::files::Pass) -> Option<Card> {
    read_one_as(path, Some(meta), Some(pass))
}

fn read_one_as(path: &Path, meta: Option<&crate::files::Metadata>, pass: Option<&crate::files::Pass>) -> Option<Card> {
    let key = kept_key(path, meta);
    if let Some(mut card) = key.as_ref().and_then(|key| KEPT.with(|kept| kept.borrow().as_ref().and_then(|kept| kept.get(key).cloned()))) {
        card.path = Some(path.to_path_buf());
        card.origin = origin_of(path);
        return Some(card);
    }
    let raw = match pass {
        Some(pass) => pass.read(path),
        None => crate::files::read(path),
    }
    .ok()?;
    parsed_once();
    let mut card = Card::from_bytes(&raw)?;
    card.path = Some(path.to_path_buf());
    card.origin = origin_of(path);
    if let Some(key) = key {
        KEPT.with(|kept| {
            if let Some(kept) = kept.borrow_mut().as_mut() {
                kept.insert(key, card.clone());
            }
        });
    }
    Some(card)
}

/// `read_one`, with the start of the message's words (`Card::words_start`):
/// its file read and parsed once for both.
pub fn read_with_words(path: &Path) -> Option<(Card, String)> {
    // Within a look, the card may be read already.
    if KEPT.with(|kept| kept.borrow().is_some()) {
        return read_one(path).map(|card| {
            let words = card.words_start();
            (card, words)
        });
    }
    let raw = crate::files::read(path).ok()?;
    parsed_once();
    let (mut card, words) = Card::with_words(&raw)?;
    card.path = Some(path.to_path_buf());
    card.origin = origin_of(path);
    Some((card, words))
}

/// A message file's bytes as its card, its path and origin set: `read_one`
/// without the reading, for bytes read on a pool's thread (`porch`'s cards
/// read in parallel). Pure: nothing kept, nothing counted.
pub fn card_of_raw(path: &Path, raw: &[u8]) -> Option<Card> {
    let mut card = Card::from_bytes(raw)?;
    card.path = Some(path.to_path_buf());
    card.origin = origin_of(path);
    Some(card)
}

/// The card this thread read already of the file at `path` (`meta`, as its
/// folder's listing said) while a `CardsKept` lives, as `read_one_listed`
/// would give it without reading.
pub fn kept_listed(path: &Path, meta: &crate::files::Metadata) -> Option<Card> {
    let key = kept_key(path, Some(meta))?;
    let mut card = KEPT.with(|kept| kept.borrow().as_ref().and_then(|kept| kept.get(&key).cloned()))?;
    card.path = Some(path.to_path_buf());
    card.origin = origin_of(path);
    Some(card)
}

/// A card parsed on another thread (`card_of_raw`) taken as this thread's
/// own reading: counted as parsed here, and kept while a `CardsKept` lives,
/// as `read_one_listed` does with what it parses.
pub fn keep_listed(path: &Path, meta: &crate::files::Metadata, card: Option<&Card>) {
    parsed_once();
    if let Some(card) = card
        && let Some(key) = kept_key(path, Some(meta))
    {
        KEPT.with(|kept| {
            if let Some(kept) = kept.borrow_mut().as_mut() {
                kept.insert(key, card.clone());
            }
        });
    }
}

type KeptCards = std::collections::HashMap<(String, u64, u64, u64), Card>;

thread_local! {
    /// The cards read in this thread while a `CardsKept` lives.
    static KEPT: std::cell::RefCell<Option<KeptCards>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// Message files parsed whole in this thread: what the tests of every
    /// crate count (a refresh of Mail parses none).
    static PARSED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A message file parsed whole (`mailcache`), counted as `read_one` counts.
pub fn parsed_once() {
    PARSED.with(|n| n.set(n.get().saturating_add(1)));
}

/// How many message files this thread parsed whole, since `parses_reset`.
pub fn parses() -> u32 {
    PARSED.with(std::cell::Cell::get)
}

/// The count of parses started again, for a test or a measure.
pub fn parses_reset() {
    PARSED.with(|n| n.set(0));
}

/// A message file as `CardsKept` knows it: its name less its flags, its size,
/// its time (nanoseconds) and its inode (on Windows its file index:
/// `filelock::identity`). Not its inode's change time, which a change of its
/// flags moves (a rename): a message read, its flags moved, is the same.
fn kept_key(path: &Path, listed: Option<&crate::files::Metadata>) -> Option<(String, u64, u64, u64)> {
    if KEPT.with(|kept| kept.borrow().is_none()) {
        return None;
    }
    let asked;
    let meta = match listed {
        Some(meta) => meta,
        None => {
            asked = crate::files::metadata(path).ok()?;
            &asked
        }
    };
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64;
    // Its inode too: a message rewritten through `tmp/` and put in its place,
    // at the same size, its time set back (`sioul verify --again`), is another file.
    let (inode, _) = crate::filelock::identity(path, meta);
    Some((unique_part(path.file_name()?.to_str()?).to_string(), meta.len(), modified, inode))
}

/// While it lives, each message file this thread reads is parsed once
/// (`read_one`): one look at the mail (the Porch, then the money lines it
/// holds, each going through every message kept) parses each message once,
/// not once each. Nothing is kept once it ends: a card holds a few kilobytes,
/// and every message kept would stay in memory between looks. One begun
/// inside another changes nothing.
pub struct CardsKept(bool);

impl CardsKept {
    pub fn begin() -> CardsKept {
        let outer = KEPT.with(|kept| {
            let mut kept = kept.borrow_mut();
            let outer = kept.is_some();
            if !outer {
                *kept = Some(KeptCards::new());
            }
            outer
        });
        CardsKept(outer)
    }
}

impl Drop for CardsKept {
    fn drop(&mut self) {
        if !self.0 {
            KEPT.with(|kept| *kept.borrow_mut() = None);
        }
    }
}

fn is_hidden(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'))
}

/// `1759400000.U1700000000-4521.sioul:2,S` → validity 1700000000, UID 4521.
pub fn origin_of(path: &Path) -> Option<ImapOrigin> {
    let name = path.file_name()?.to_str()?;
    let unique = unique_part(name).split('.').find(|part| part.starts_with('U'))?;
    let (validity, uid) = unique[1..].split_once('-')?;
    Some(ImapOrigin { validity: validity.parse().ok()?, uid: uid.parse().ok()? })
}

/// A message fetched from the server, ready to be written.
pub struct Fetched<'a> {
    pub origin: ImapOrigin,
    /// The server's IMAP flags, as Maildir letters (`S` seen, `R` replied, `F` flagged…).
    pub flags: String,
    /// When the server received it (INTERNALDATE), as Unix seconds.
    pub received: Option<i64>,
    pub raw: &'a [u8],
}

/// Writes one message into a Maildir: first in `tmp/`, then moved, so a reader
/// never sees half a message. Mail without any flag goes to `new/`; mail with
/// some (read, flagged, a keyword kept) to `cur/` with its letters, as the
/// Maildir convention says, so that none is lost until the next sync.
pub fn store(root: &Path, message: &Fetched) -> std::io::Result<PathBuf> {
    for sub in ["tmp", "new", "cur"] {
        crate::files::create_dir_all(root.join(sub))?;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let unique = format!("{now}.U{}-{}.sioul", message.origin.validity, message.origin.uid);
    let temporary = root.join("tmp").join(&unique);
    let mut options = crate::files::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // Mail is yours alone, as mail servers keep it: not readable by the other
    // accounts of a shared computer, whatever the umask.
    #[cfg(unix)]
    {
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    file.write_all(message.raw)?;
    file.sync_all()?;
    // The file's date is the server's arrival date, which tools sorting by date expect.
    if let Some(seconds) = message.received.and_then(|s| u64::try_from(s).ok()) {
        file.set_modified(UNIX_EPOCH + Duration::from_secs(seconds))?;
    }
    drop(file);
    let target = if message.flags.is_empty() { root.join("new").join(unique) } else { root.join("cur").join(format!("{unique}{INFO}2,{}", sorted(&message.flags))) };
    name_keywords(root, &message.flags);
    crate::files::rename(&temporary, &target)?;
    // The mailbox and the Porch are told (`changes`): another program's fetch shows in the window.
    crate::changes::said(crate::changes::Kind::Mail);
    Ok(target)
}

/// The Maildir flags of a stored message, from its name, with the keywords'
/// letters: "FS", "Sb"; none in `new/`.
pub fn flags_of(path: &Path) -> String {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    flags_part(name).map_or_else(String::new, str::to_string)
}

/// Gives a stored message other flags: it is renamed in `cur/`, where every
/// message that has been seen or flagged lives. Returns where it is now.
pub fn set_flags(path: &Path, flags: &str) -> std::io::Result<PathBuf> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let unique = unique_part(name);
    let folder = path.parent().and_then(Path::parent).ok_or_else(|| std::io::Error::other("not in a Maildir"))?;
    let target = folder.join("cur").join(format!("{unique}{INFO}2,{}", sorted(flags)));
    if target != path {
        crate::files::create_dir_all(folder.join("cur"))?;
        name_keywords(folder, flags);
        crate::files::rename(path, &target)?;
        crate::changes::said(crate::changes::Kind::Mail);
    }
    Ok(target)
}

/// Where a stored message is now: its flags rename it, and a first reading
/// moves it from `new/` to `cur/`. The part of the name before ":2," never changes.
pub fn locate(path: &Path) -> Option<PathBuf> {
    if path.present_file() {
        return Some(path.to_path_buf());
    }
    let name = path.file_name()?.to_str()?;
    let unique = unique_part(name);
    let folder = path.parent()?.parent()?;
    ["cur", "new"].iter().find_map(|sub| {
        crate::files::read_dir(folder.join(sub))
            .ok()?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| unique_part(n) == unique))
    })
}

/// Whether a Maildir holds a message not read yet: one in `new/`, or one in
/// `cur/` without the S flag. Only names are read.
pub fn has_unread(dir: &Path) -> bool {
    let names = |sub: &str| crate::files::read_dir(dir.join(sub)).into_iter().flatten().filter_map(Result::ok).filter_map(|e| e.file_name().into_string().ok());
    names("new").any(|n| !n.starts_with('.')) || names("cur").any(|n| !n.starts_with('.') && !flags_part(&n).is_some_and(|f| f.contains('S')))
}

/// The Message-IDs of a Maildir's messages, from their headers only.
pub fn message_ids(dir: &Path) -> std::collections::BTreeSet<String> {
    read_messages(dir).into_iter().filter_map(|card| card.message_id).collect()
}

/// What this device keeps of an account's mail, forgotten when the account
/// is removed and you ask it (Microsoft's accounts, docs/microsoft.md): its
/// folder of mail when it is Sioul's own (`<data>/mail/<id>`; a folder you
/// chose with `maildir =` is yours and stays), and what the AI's reading kept
/// of it. The folders forgotten come back; an error says what could not be.
pub fn forget_account(account: &crate::config::Account) -> Result<Vec<PathBuf>, String> {
    let mut gone = forget_account_under(account, &crate::config::data_dir().join("mail"), &crate::shield::AiCache::path(&account.id))?;
    // What each message said, kept per folder (`mailcache`): a cache of that mail.
    for index in [crate::mailcache::account_dir(&account.id), crate::mailcache::older_account_dir(&account.id)].into_iter().flatten().filter(|dir| dir.present_dir()) {
        crate::files::remove_dir_all(&index).map_err(|e| format!("{}: {e}", index.display()))?;
        gone.push(index);
    }
    // What each reader of every message found in it (`mailpass`): a cache of that mail too.
    gone.extend(crate::mailpass::forget_account(&account.id));
    // Its messages on their way to a folder (`mailmoved`): none will come.
    let _ = crate::mailmoved::forget_account(&account.id, None);
    Ok(gone)
}

fn forget_account_under(account: &crate::config::Account, mail_root: &Path, ai_cache: &Path) -> Result<Vec<PathBuf>, String> {
    let mut gone = Vec::new();
    // One plain name, nothing that climbs out of the folder (`..`, a separator).
    let plain = matches!(Path::new(&account.id).components().collect::<Vec<_>>().as_slice(), [std::path::Component::Normal(_)]);
    if plain && account.maildir.is_none() {
        let folder = mail_root.join(&account.id);
        if folder.present_dir() && folder.parent() == Some(mail_root) {
            crate::files::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            gone.push(folder);
        }
    }
    if plain && ai_cache.present_file() {
        crate::files::remove_file(ai_cache).map_err(|e| format!("{}: {e}", ai_cache.display()))?;
        gone.push(ai_cache.to_path_buf());
    }
    Ok(gone)
}

/// The message file of the folder `dir` (`cur/`, `new/`) stored under `origin`, if one is.
pub fn holding(dir: &Path, origin: ImapOrigin) -> Option<PathBuf> {
    ["cur", "new"]
        .iter()
        .filter_map(|sub| crate::files::read_dir(dir.join(sub)).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| !is_hidden(p) && origin_of(p) == Some(origin))
}

/// `name` (a file's) with its U part (`U<validity>-<uid>`, the first) made
/// `to`'s and the flags left off: what a moved message's file is called in
/// its new folder, when it was stored and `.sioul` kept. None for a name
/// without a U part.
pub fn unique_for(name: &str, to: ImapOrigin) -> Option<String> {
    let mut changed = false;
    let parts: Vec<String> = unique_part(name)
        .split('.')
        .map(|part| {
            if !changed && part.starts_with('U') {
                changed = true;
                format!("U{}-{}", to.validity, to.uid)
            } else {
                part.to_string()
            }
        })
        .collect();
    changed.then(|| parts.join("."))
}

/// A message's file moved into the folder `dir` of a Maildir, under the
/// place its server gave it there (`to`: that folder's UIDVALIDITY and the
/// message's UID in it, RFC 4315's COPYUID or APPENDUID), with `flags`
/// (`new/` without any, as `store` does): its name changed by `unique_for`
/// alone, so that `origin_of` and `unique_part` read it as every version
/// does. One rename on the same disk; on another one (another address's
/// Maildir elsewhere), written in `dir`'s `tmp/` first, its time kept, moved
/// in, then the old file removed. The caller holds the account's fetch lock
/// and has made sure `dir` holds no file of `to` (`holding`). Returns where it is.
pub fn move_into(file: &Path, dir: &Path, to: ImapOrigin, flags: &str) -> std::io::Result<PathBuf> {
    let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| std::io::Error::other("not a message's file"))?;
    let unique = unique_for(name, to).ok_or_else(|| std::io::Error::other("not a file Sioul numbered"))?;
    for sub in ["tmp", "new", "cur"] {
        crate::files::create_dir_all(dir.join(sub))?;
    }
    let target = if flags.is_empty() { dir.join("new").join(&unique) } else { dir.join("cur").join(format!("{unique}{INFO}2,{}", sorted(flags))) };
    if origin_of(&target) != Some(to) || target.present() {
        return Err(std::io::Error::other("the new name does not say its place"));
    }
    name_keywords(dir, flags);
    match crate::files::rename(file, &target) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let temporary = dir.join("tmp").join(&unique);
            crate::files::copy(file, &temporary)?;
            if let Ok(time) = crate::files::metadata(file).and_then(|m| m.modified()) {
                crate::files::File::options().write(true).open(&temporary)?.set_modified(time)?;
            }
            crate::files::rename(&temporary, &target)?;
            crate::files::remove_file(file)?;
        }
        done => done?,
    }
    // Moved by another program (the command line, a phone's background step): the window's mailbox is told.
    crate::changes::said(crate::changes::Kind::Mail);
    Ok(target)
}

/// Maildir wants the flag letters in ASCII order.
fn sorted(flags: &str) -> String {
    let mut letters: Vec<char> = flags.chars().collect();
    letters.sort_unstable();
    letters.dedup();
    letters.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A moved message's file in its new folder: its U part alone changed,
    /// read by `origin_of` and `unique_part` as before, its time and bytes
    /// kept, `new/` without flags; a name another program wrote (no U part)
    /// is not moved, nor one whose place is taken.
    #[test]
    fn a_moved_file_takes_its_new_place() {
        let base = std::env::temp_dir().join(format!("sioul-maildir-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (inbox, archive) = (base.join("mail"), base.join("mail").join(".Archive"));
        let stored = store(&inbox, &Fetched { origin: ImapOrigin { validity: 7, uid: 4 }, flags: "S".into(), received: Some(1_777_000_000), raw: b"Message-ID: <a@example.org>\r\n\r\nHi\r\n" }).unwrap();
        let to = ImapOrigin { validity: 9, uid: 41 };
        let moved = move_into(&stored, &archive, to, "FS").unwrap();
        assert!(!stored.exists() && moved.parent() == Some(archive.join("cur").as_path()), "{moved:?}");
        let name = moved.file_name().unwrap().to_str().unwrap();
        assert!(name.ends_with(&format!(".U9-41.sioul{INFO}2,FS")), "{name}");
        assert_eq!(unique_part(name).split('.').next(), unique_part(stored.file_name().unwrap().to_str().unwrap()).split('.').next(), "when it was stored, kept");
        assert_eq!((origin_of(&moved), flags_of(&moved).as_str()), (Some(to), "FS"));
        assert_eq!(std::fs::metadata(&moved).unwrap().modified().unwrap(), UNIX_EPOCH + Duration::from_secs(1_777_000_000));
        assert_eq!(holding(&archive, to), Some(moved.clone()));
        assert_eq!(holding(&archive, ImapOrigin { validity: 9, uid: 42 }), None);
        // Without flags: `new/`, as a sync stores unread mail.
        let other = store(&inbox, &Fetched { origin: ImapOrigin { validity: 7, uid: 5 }, flags: String::new(), received: None, raw: b"Hi\r\n" }).unwrap();
        let unread = move_into(&other, &archive, ImapOrigin { validity: 9, uid: 42 }, "").unwrap();
        assert_eq!(unread.parent().unwrap(), archive.join("new"));
        // Its new name taken already, or a name without a U part: not moved.
        let third = store(&inbox, &Fetched { origin: ImapOrigin { validity: 7, uid: 6 }, flags: "S".into(), received: Some(1_777_000_000), raw: b"Hi\r\n" }).unwrap();
        let place = ImapOrigin { validity: 9, uid: 43 };
        let clash = archive.join("cur").join(format!("{}{INFO}2,S", unique_for(third.file_name().unwrap().to_str().unwrap(), place).unwrap()));
        std::fs::write(&clash, "Another").unwrap();
        assert!(move_into(&third, &archive, place, "S").is_err() && third.exists());
        assert_eq!(std::fs::read_to_string(&clash).unwrap(), "Another");
        let foreign = inbox.join("cur").join(format!("1777000000.M1P2.host{INFO}2,S"));
        std::fs::write(&foreign, "Hi").unwrap();
        assert!(move_into(&foreign, &archive, ImapOrigin { validity: 9, uid: 50 }, "S").is_err() && foreign.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Forgetting an address takes its folders' indexes with it (`mailcache`),
    /// a Maildir you chose staying where it is.
    #[test]
    fn forgetting_an_address_takes_its_indexes() {
        crate::config::stand_ins_only();
        let id = format!("forget-index-{}", std::process::id());
        let mine = crate::config::data_dir().join(format!("chosen-{id}"));
        for sub in ["tmp", "new", "cur"] {
            std::fs::create_dir_all(mine.join(sub)).unwrap();
        }
        std::fs::write(mine.join("cur").join(format!("1777000000.U1-1.sioul{INFO}2,S")), "Message-ID: <f@example.org>\r\nSubject: Hi\r\n\r\nHi\r\n").unwrap();
        crate::mailcache::folder(&id, &mine, "");
        let index = crate::mailcache::account_dir(&id).unwrap();
        assert!(index.is_dir());
        let mut account = crate::config::Account::imap(&id, "me@example.org", "imap.example.org", 993, crate::config::Security::Tls, None);
        account.maildir = Some(mine.display().to_string());
        let gone = forget_account(&account).unwrap();
        assert!(gone.contains(&index) && !index.exists(), "{gone:?}");
        assert!(mine.join("cur").is_dir(), "a Maildir you chose stays");
        let _ = std::fs::remove_dir_all(&mine);
    }

    /// An account's mail forgotten: Sioul's own folder of it and the AI's
    /// answers; never a folder you chose, nor anything outside the folder of
    /// mail an odd id could name.
    #[test]
    fn an_accounts_mail_is_forgotten_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("sioul-forget-{}", std::process::id()));
        let mail = root.join("mail");
        let cache = root.join("shield-work.toml");
        for folder in ["work/cur", "work/new", "other/cur"] {
            std::fs::create_dir_all(mail.join(folder)).unwrap();
        }
        std::fs::write(mail.join("work/cur/1:2,S"), "Subject: kept\r\n\r\nhello").unwrap();
        std::fs::write(&cache, "x").unwrap();
        let account = crate::config::Account::imap("work", "you@contoso.example", "outlook.office365.com", 993, crate::config::Security::Tls, None);
        assert_eq!(forget_account_under(&account, &mail, &cache).unwrap(), vec![mail.join("work"), cache.clone()]);
        assert!(!mail.join("work").exists() && mail.join("other").is_dir(), "that account's mail alone");
        // A folder you chose stays; an id that climbs out names nothing.
        let mut chosen = account.clone();
        chosen.id = "other".into();
        chosen.maildir = Some(mail.join("other").display().to_string());
        assert!(forget_account_under(&chosen, &mail, &root.join("none.toml")).unwrap().is_empty());
        let mut odd = account.clone();
        odd.id = "../mail".into();
        assert!(forget_account_under(&odd, &mail, &root.join("none.toml")).unwrap().is_empty());
        assert!(mail.join("other").is_dir());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn stores_and_reads_back_with_its_origin() {
        let root = std::env::temp_dir().join(format!("sioul-maildir-{}", std::process::id()));
        let raw = b"From: Jane <jane@example.org>\r\nSubject: Hello\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\n\r\nHi.\r\n";
        let unread = Fetched { origin: ImapOrigin { validity: 7, uid: 41 }, flags: String::new(), received: Some(1_790_000_000), raw };
        let read = Fetched { origin: ImapOrigin { validity: 7, uid: 42 }, flags: "SF".into(), received: None, raw };
        let first = store(&root, &unread).unwrap();
        let second = store(&root, &read).unwrap();
        assert!(first.starts_with(root.join("new")));
        assert!(second.to_str().unwrap().ends_with(&format!("{INFO}2,FS")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&first).unwrap().permissions().mode() & 0o777, 0o600, "yours alone");
        }
        let cards = read_messages(&root);
        assert_eq!(cards.len(), 2);
        assert!(cards.iter().any(|c| c.origin == Some(ImapOrigin { validity: 7, uid: 42 })));
        let newer = read_messages_where(&root, |o| o.is_some_and(|o| o.uid > 41));
        assert_eq!(newer.len(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn flags_rename_the_file() {
        let root = std::env::temp_dir().join(format!("sioul-flags-{}", std::process::id()));
        let raw = b"Subject: x\r\n\r\nx\r\n";
        let unread = store(&root, &Fetched { origin: ImapOrigin { validity: 3, uid: 9 }, flags: String::new(), received: None, raw }).unwrap();
        assert_eq!(flags_of(&unread), "");
        let read = set_flags(&unread, "SF").unwrap();
        assert!(read.starts_with(root.join("cur")) && flags_of(&read) == "FS");
        assert_eq!(origin_of(&read), Some(ImapOrigin { validity: 3, uid: 9 }));
        let unflagged = set_flags(&read, "S").unwrap();
        assert_eq!(flags_of(&unflagged), "S");
        // The old name still finds the message.
        assert_eq!(locate(&unread), Some(unflagged.clone()));
        assert_eq!(locate(&read), Some(unflagged));
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// `$Junk` and `$NotJunk` are kept in the file name, as Dovecot keeps
    /// keywords, from the first store: unread mail with one goes to `cur/`.
    #[test]
    fn junk_keywords_are_kept() {
        let root = std::env::temp_dir().join(format!("sioul-keywords-{}", std::process::id()));
        let raw = b"Subject: x\r\n\r\nx\r\n";
        assert_eq!((keyword_letter("$NotJunk"), keyword_letter("$junk"), keyword_letter("NonJunk")), (Some(NOT_JUNK), Some(JUNK), None));
        let plain = store(&root, &Fetched { origin: ImapOrigin { validity: 3, uid: 1 }, flags: String::new(), received: None, raw }).unwrap();
        assert!(plain.starts_with(root.join("new")) && !root.join("dovecot-keywords").exists());
        let said = store(&root, &Fetched { origin: ImapOrigin { validity: 3, uid: 2 }, flags: NOT_JUNK.to_string(), received: None, raw }).unwrap();
        assert!(said.starts_with(root.join("cur")), "unread, with its keyword: {}", said.display());
        assert_eq!(keywords_of(&said), Keywords { junk: false, not_junk: true });
        assert_eq!(std::fs::read_to_string(root.join("dovecot-keywords")).unwrap(), "0 $Junk\n1 $NotJunk\n");
        // Read, then said junk: the letters follow the flags, in ASCII order.
        let junked = set_flags(&said, &format!("S{JUNK}")).unwrap();
        assert_eq!(flags_of(&junked), format!("S{JUNK}"));
        assert_eq!(keywords_of(&junked), Keywords { junk: true, not_junk: false });
        assert_eq!(keywords_of(&plain), Keywords::default());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn origin_needs_the_sioul_pattern() {
        assert_eq!(origin_of(Path::new("cur/1759400000.U17-4521.sioul:2,S")), Some(ImapOrigin { validity: 17, uid: 4521 }));
        assert_eq!(origin_of(Path::new("01-bank.eml")), None);
        assert_eq!(origin_of(Path::new("cur/1759400000.M20P3.host:2,S")), None);
        // As Windows names them.
        assert_eq!(origin_of(Path::new("cur/1759400000.U17-4521.sioul!2,S")), Some(ImapOrigin { validity: 17, uid: 4521 }));
        assert_eq!(flags_of(Path::new("cur/1759400000.U17-4521.sioul!2,FS")), "FS");
    }

    /// A message read with what its folder's listing said of it (the
    /// Porch's making) is the card `read_one` gives, kept under the same key:
    /// read again by path in the same look, it is not parsed again.
    #[test]
    fn a_message_read_with_its_listing_is_the_card_read_by_path() {
        let dir = std::env::temp_dir().join(format!("sioul-cards-listed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cur")).unwrap();
        let path = dir.join("cur").join(format!("1759400000.U1700000000-2.sioul{INFO}2,S"));
        std::fs::write(&path, "From: a@example.org\r\nSubject: Rent receipt\r\nMessage-ID: <2@example.org>\r\n\r\nBody\r\n").unwrap();
        let _kept = CardsKept::begin();
        let pass = crate::files::Pass::new();
        let listed = crate::files::read_dir(dir.join("cur")).unwrap().filter_map(Result::ok).find(|e| e.path() == path).unwrap().metadata().unwrap();
        assert_eq!(read_one_listed(&path, &listed, &pass).unwrap().subject, "Rent receipt");
        let count = PARSED.with(std::cell::Cell::get);
        assert_eq!(read_one(&path).unwrap().subject, "Rent receipt");
        assert_eq!(PARSED.with(std::cell::Cell::get), count, "the same key: not parsed again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A message rewritten in its place within a look (written in `tmp/` and
    /// renamed over it, at the same size, its time set back, as `sioul verify
    /// --again` does) is another file: parsed again, never the card of the
    /// one it replaced (`kept_key`'s inode).
    #[test]
    fn a_message_rewritten_in_its_place_is_parsed_again_in_a_look() {
        let dir = std::env::temp_dir().join(format!("sioul-cards-rewritten-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let path = dir.join("cur").join(format!("1759400000.U1700000000-1.sioul{INFO}2,S"));
        std::fs::write(&path, "From: a@example.org\r\nSubject: Lunch on Friday\r\nMessage-ID: <1@example.org>\r\n\r\nBody\r\n").unwrap();
        let parsed = || PARSED.with(std::cell::Cell::get);
        let _kept = CardsKept::begin();
        assert_eq!(read_one(&path).unwrap().subject, "Lunch on Friday");
        let before = std::fs::metadata(&path).unwrap();
        let aside = dir.join("tmp").join("rewritten");
        std::fs::write(&aside, "From: a@example.org\r\nSubject: Lunch on Monday\r\nMessage-ID: <1@example.org>\r\n\r\nBody\r\n").unwrap();
        std::fs::File::options().write(true).open(&aside).unwrap().set_modified(before.modified().unwrap()).unwrap();
        std::fs::rename(&aside, &path).unwrap();
        let after = std::fs::metadata(&path).unwrap();
        assert_eq!((after.len(), after.modified().unwrap()), (before.len(), before.modified().unwrap()), "the same size and time");
        let count = parsed();
        assert_eq!(read_one(&path).unwrap().subject, "Lunch on Monday", "parsed again, not the card kept");
        assert_eq!(parsed() - count, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A message's card and the start of its words come from one parse, the same as read apart.
    #[test]
    fn a_card_and_its_words_are_read_from_one_parse() {
        let dir = std::env::temp_dir().join(format!("sioul-cards-words-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("cur")).unwrap();
        for (n, kind, body) in [(1, "text/html", "<table><tr><td>Code</td><td>482913</td></tr></table>"), (2, "text/plain", "Hello, a long enough line")] {
            let path = dir.join("cur").join(format!("175940000{n}.U1700000000-{n}.sioul{INFO}2,S"));
            std::fs::write(&path, format!("From: a@example.org\r\nSubject: Hello {n}\r\nContent-Type: {kind}\r\n\r\n{body}\r\n")).unwrap();
            let apart = read_one(&path).unwrap();
            let before = parses();
            let (card, words) = read_with_words(&path).unwrap();
            assert_eq!(parses() - before, 1);
            assert_eq!((&card.subject, &card.path, card.origin, &words), (&apart.subject, &apart.path, apart.origin, &apart.words_start()));
            assert!(n == 2 || words.starts_with("Code 482913"), "{words}");
            let _look = CardsKept::begin();
            assert_eq!(read_with_words(&path).unwrap().1, words, "the same within a look");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Whether the phone parses each message once (a question of 9
    /// October 2026): within one look at the mail (`CardsKept`), each message
    /// file is parsed once, however many passes read it, its flags moved
    /// meanwhile too; outside one, as before.
    #[test]
    fn each_message_is_parsed_once_in_a_look() {
        let dir = std::env::temp_dir().join(format!("sioul-cards-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["new", "cur", "tmp"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        for n in 0..3 {
            std::fs::write(dir.join("new").join(format!("17594000{n}.U1700000000-{n}.sioul")), format!("From: a@example.org\r\nSubject: Hello {n}\r\nMessage-ID: <{n}@example.org>\r\n\r\nBody {n}\r\n")).unwrap();
        }
        let parsed = || PARSED.with(std::cell::Cell::get);
        let before = parsed();
        {
            let _kept = CardsKept::begin();
            assert_eq!(read_messages(&dir).len(), 3);
            // Read, its flags moved: the same message.
            let first = dir.join("new").join("175940000.U1700000000-0.sioul");
            std::fs::rename(&first, dir.join("cur").join(format!("175940000.U1700000000-0.sioul{INFO}2,S"))).unwrap();
            let again = read_messages(&dir);
            assert_eq!(again.len(), 3);
            assert!(again.iter().any(|c| c.path.as_ref().is_some_and(|p| p.to_string_lossy().ends_with(&format!("{INFO}2,S"))) && c.subject == "Hello 0"), "its path as it is now");
            assert_eq!(parsed() - before, 3, "parsed once each");
        }
        assert_eq!(read_messages(&dir).len(), 3);
        assert_eq!(parsed() - before, 6, "nothing kept once the look ended");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
