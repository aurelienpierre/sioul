// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One device at a time for an act on one object (docs/rules.md, "Claims on
//! objects"): the shared logbook in which a device says which objects it
//! intends to act on before it acts, so that the others leave them alone.
//!
//! The leases (`lease`) keep a whole part of the work on one computer (the
//! doses, the invoices, the notices). Some acts are on one object at a time
//! and run on whichever device fetches first: an automatic reply to a
//! sender, today. Each device writes its own page of the logbook into the
//! leases' folder, as one more part (`leases/objects/<device>.lease`, `PART`):
//! one writer per file, sealed with the sharing's key and bound to its
//! device, carried by the sync app and by Sioul's own pull and send exactly
//! as the leases are, never read by a Sioul that does not know it (an older
//! one reads the parts it knows by name, and acts as before).
//!
//! A page says the device (the sharing's own id, `share::Here::id`, a UUID
//! made once per machine), its name, when it last said it is there (`beat`)
//! and how often it looks again while it holds claims (`every`), and its
//! claims: an object's UID, when it was claimed (`at`), when an exchange of
//! this device carried the claim (`published`), when the act was done (`done`).
//! The objects are named by their addresses, never by a word of them: a
//! sender by a digest (`sioul_core::wiring::fetch::sender_key`), a message by
//! `mid:<Message-ID>#arrives-<account>`, a task, an event or a contact by its
//! UID, a note by its path.
//!
//! How every device reads the logbook (`standing`):
//! - an object done by any device within `DONE_KEPT` is done: never again;
//! - a claim holds while its device is responding (its beat within `silent`
//!   of its `every`) and for `LAPSE` after its device last said so (half an
//!   hour, the number asked for, renewed at each beat as the leases are);
//! - among the claims that hold, the earliest made wins, ties to the smaller
//!   device id; the others wait, and claim nothing (`Free` again only once
//!   the winner's claim no longer holds);
//! - the winner acts only once its claim was carried by one of its exchanges
//!   (`published`) and `SETTLE` went by since: by then every claim made before
//!   it, and every act done, has had time to come through the sync.
//!
//! Two devices may write a claim on one object before either sees the
//! other's: the folder is not a lock server. Neither acts before `SETTLE`
//! after its claim went out, so the one whose claim is earliest acts and the
//! other sees that claim, or its "done", before it may act, as long as the
//! sync carries a file within half of `SETTLE` (docs/rules.md says the bound
//! and what is left beyond it). A device that went silent for longer than
//! the others wait for it (asleep, offline) claims its objects again when
//! it comes back (`returning`), and acts only after settling anew: another
//! device may have taken them over meanwhile.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The part of the leases' folder the logbook lives in: `leases/objects/`.
pub const PART: &str = "objects";
/// What a page of the logbook says it is: an older or newer form is read
/// alike, its fields unknown passed over.
pub const FORMAT: u32 = 1;
/// How long a claim holds after its device last said it holds it: half an
/// hour (the word of 10 December 2026, "more than 30 min ago").
pub const LAPSE: i64 = 30 * 60;
/// How long a claim waits, once an exchange carried it, before its device
/// acts: twice the time a sync is taken to carry a file to every device.
pub const SETTLE: i64 = 5 * 60;
/// How far apart two devices' clocks are taken to be.
pub const SKEW: i64 = 2 * 60;
/// How long a "done" stays in the logbook: long enough for the record of
/// acts to come everywhere, so that a late device does not act again; less
/// than a day, the shortest period of an automatic reply.
pub const DONE_KEPT: i64 = 12 * 3600;
/// A device's page is written again for its beat alone at most this often.
pub const BEAT_AT_MOST: i64 = 60;
/// How often a computer looks again while it holds claims, at least: the
/// mail's watcher reports every five minutes, new mail or not.
pub const COMPUTER_EVERY: i64 = 5 * 60;
/// The most claims and "done" a page keeps: the newest (a page stays under
/// the folder's small files' limit, `share::SMALL_FILE`).
const MOST: usize = 200;

/// A device's page of the logbook.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    #[serde(default)]
    pub format: u32,
    /// The sharing's id of the device (`share::Here::id`).
    pub device: String,
    /// Its name, to say where ("Handled on …").
    #[serde(default)]
    pub name: String,
    /// When it last said it is there and holds its claims (Unix seconds, its clock).
    #[serde(default)]
    pub beat: i64,
    /// How often it looks again while it holds claims (seconds).
    #[serde(default)]
    pub every: i64,
    #[serde(default)]
    pub claims: Vec<Claim>,
    /// The file's size changed at each writing (`share::pad_for`): read by nobody.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pad: String,
}

/// A claim on one object, or its "done".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// The object's UID, by its address.
    pub object: String,
    /// Claimed then (Unix seconds, its device's clock).
    pub at: i64,
    /// An exchange of its device carried it then; 0 not yet.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub published: i64,
    /// Done then; 0 while it is only claimed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub done: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// Where an object stands for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Nobody holds it: this device may claim it.
    Free,
    /// Claimed here, not settled yet: wait.
    Settling,
    /// Claimed here first, settled: act now.
    Act,
    /// Another device holds it first: its name. Wait: it is free again if
    /// that claim lapses or that device stops responding.
    Elsewhere(String),
    /// A device acted on it already: its name (this device's own too). Never again.
    Done(String),
}

/// How long a device that looks again every `every` seconds may stay
/// silent before the others stop waiting for it: two of its looks and the
/// clocks' skew.
pub fn silent(every: i64) -> i64 {
    2 * every.max(60) + SKEW
}

/// Whether a device answers, as its page says at `now`: its beat within
/// `silent` of its `every`, and within the lapse; a beat far ahead of `now`
/// (a clock set wrong) never holds anything for good.
pub fn responding(book: &Book, now: i64) -> bool {
    let since = now - book.beat;
    since <= silent(book.every).min(LAPSE) && since >= -LAPSE
}

/// Whether another device's claim still holds its object at `now`.
fn holds(book: &Book, claim: &Claim, now: i64) -> bool {
    claim.done == 0 && responding(book, now)
}

/// Whether a "done" still counts at `now`.
fn done_counts(claim: &Claim, now: i64) -> bool {
    claim.done != 0 && now - claim.done <= DONE_KEPT && claim.done - now <= LAPSE
}

/// Where `object` stands for `device`, as every page of the logbook says at `now`.
pub fn standing(books: &[Book], device: &str, object: &str, now: i64) -> Standing {
    if let Some(book) = books.iter().find(|b| b.claims.iter().any(|c| c.object == object && done_counts(c, now))) {
        return Standing::Done(book.name.clone());
    }
    let mine = books.iter().filter(|b| b.device == device).flat_map(|b| b.claims.iter()).find(|c| c.object == object && c.done == 0);
    // Every claim that holds, this device's own whatever its beat (it is here to act).
    let first = books
        .iter()
        .flat_map(|b| b.claims.iter().filter(move |c| c.object == object).map(move |c| (b, c)))
        .filter(|(b, c)| if b.device == device { c.done == 0 } else { holds(b, c, now) })
        .min_by(|(a, ca), (b, cb)| (ca.at, &a.device).cmp(&(cb.at, &b.device)));
    match (mine, first) {
        (_, Some((book, _))) if book.device != device => Standing::Elsewhere(book.name.clone()),
        (Some(claim), _) if claim.published != 0 && now - claim.published >= SETTLE => Standing::Act,
        (Some(_), _) => Standing::Settling,
        (None, _) => Standing::Free,
    }
}

/// This device's page and its place in the logbook, with how it reads the others.
#[derive(Debug, Clone)]
pub struct Logbook {
    /// The sharing folder.
    pub folder: PathBuf,
    pub key: [u8; 32],
    /// This device's id in the sharing (`share::Here::id`).
    pub device: String,
    /// Its name, as the others will say it.
    pub name: String,
    /// How often it looks again while it holds claims (seconds).
    pub every: i64,
    /// When its last exchange ran (its own entry's `imported`,
    /// `devices::Entry::imported`): a claim made before it went out with it.
    pub exchanged: i64,
}

/// One device's page, as `pass` leaves it, and where each wanted object stands.
#[derive(Debug, Clone, Default)]
pub struct Passed {
    pub standing: BTreeMap<String, Standing>,
    /// The page was written.
    pub wrote: bool,
}

fn folder_of(folder: &Path) -> PathBuf {
    folder.join("leases").join(PART)
}

fn bound(device: &str) -> String {
    format!("claims{}{PART}{}{device}", '\u{1f}', '\u{1f}')
}

/// Every page of the logbook that reads, in the folder and in what was
/// fetched from the server (`remote::overlay`): of two copies of one page,
/// the later beat's, the folder's on a tie.
pub fn read(folder: &Path, key: &[u8; 32]) -> Vec<Book> {
    let mut by: BTreeMap<String, Book> = BTreeMap::new();
    for dir in std::iter::once(folder.to_path_buf()).chain(crate::remote::overlay(folder)) {
        for book in read_in(&dir, key) {
            match by.get(&book.device) {
                Some(kept) if kept.beat >= book.beat => {}
                _ => {
                    by.insert(book.device.clone(), book);
                }
            }
        }
    }
    by.into_values().collect()
}

fn read_in(folder: &Path, key: &[u8; 32]) -> Vec<Book> {
    let Ok(entries) = crate::files::read_dir(folder_of(folder)) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "lease"))
        .filter_map(|path| {
            let device = path.file_stem()?.to_string_lossy().to_string();
            // Never read past the folder's small files' limit.
            let text = crate::share::read_small(&path)?;
            let plain = crate::share::open(key, &bound(&device), text.trim())?;
            let book: Book = serde_json::from_slice(&plain).ok()?;
            // A page names the device whose file it is, or it is no page.
            (book.device == device).then_some(book)
        })
        .collect()
}

/// A page sealed into its file, its size changed from the one there.
fn write(folder: &Path, key: &[u8; 32], book: &Book) -> Result<(), String> {
    let path = folder_of(folder).join(format!("{}.lease", book.device));
    let sealed = |pad: usize| serde_json::to_vec(&Book { pad: ".".repeat(pad), ..book.clone() }).map(|plain| crate::share::seal(key, &bound(&book.device), &plain)).map_err(|e| e.to_string());
    let pad = crate::share::pad_for(&path, |pad| sealed(pad).map_or(0, |s| s.len() as u64));
    crate::share::write_atomically(&path, sealed(pad)?.as_bytes())
}

/// Whether a device whose last beat was `beat` comes back from a silence
/// the others may have stopped waiting for (`silent`, `LAPSE`), with half
/// of `SETTLE` for its page to have come to them.
pub fn returning(beat: i64, every: i64, now: i64) -> bool {
    beat != 0 && (now - beat > silent(every).min(LAPSE) - SETTLE / 2 || beat - now > SKEW)
}

/// This device's page changed for one pass, without writing it: its claims
/// on what it no longer wants given back, made anew after a silence
/// (`returning`), published by the exchange that ran since, made on what it
/// wants and nobody holds; its "done" past `DONE_KEPT` dropped, the newest
/// `MOST` kept. Returns whether anything changed.
fn change(own: &mut Book, others: &[Book], logbook: &Logbook, wanted: &[String], now: i64) -> bool {
    let before = own.claims.clone();
    if returning(own.beat, own.every.max(logbook.every), now) {
        for claim in own.claims.iter_mut().filter(|c| c.done == 0) {
            claim.at = now;
            claim.published = 0;
        }
    }
    own.claims.retain(|c| if c.done == 0 { wanted.contains(&c.object) } else { done_counts(c, now) });
    for object in wanted {
        if own.claims.iter().any(|c| &c.object == object) {
            continue;
        }
        let mut all: Vec<Book> = others.to_vec();
        all.push(own.clone());
        if standing(&all, &logbook.device, object, now) == Standing::Free {
            own.claims.push(Claim { object: object.clone(), at: now, published: 0, done: 0 });
        }
    }
    for claim in own.claims.iter_mut().filter(|c| c.done == 0 && c.published == 0 && logbook.exchanged > c.at) {
        claim.published = logbook.exchanged;
    }
    if own.claims.len() > MOST {
        own.claims.sort_by_key(|c| std::cmp::Reverse(c.done.max(c.at)));
        own.claims.truncate(MOST);
    }
    own.claims != before
}

impl Logbook {
    /// One pass of this device over `wanted`, every object it intends to act
    /// on (all of them, not only this pass's: a claim on an object no longer
    /// wanted is given back): its page changed (`change`), then written when
    /// it changed or when it holds claims and its beat is `BEAT_AT_MOST` old;
    /// where each wanted object stands after it.
    pub fn pass(&self, wanted: &[String], now: i64) -> Result<Passed, String> {
        let books = read(&self.folder, &self.key);
        let (mine, others): (Vec<Book>, Vec<Book>) = books.into_iter().partition(|b| b.device == self.device);
        let mut own = mine.into_iter().next().unwrap_or_else(|| Book { device: self.device.clone(), ..Book::default() });
        let changed = change(&mut own, &others, self, wanted, now);
        let holding = own.claims.iter().any(|c| c.done == 0);
        let due = holding && (now - own.beat >= BEAT_AT_MOST || now < own.beat);
        let wrote = changed || due || (holding && (own.name != self.name || own.every != self.every));
        if wrote {
            own.format = FORMAT;
            own.name = self.name.clone();
            own.every = self.every;
            own.beat = now;
            write(&self.folder, &self.key, &own)?;
        }
        let mut all = others;
        all.push(own);
        let stands = wanted.iter().map(|object| (object.clone(), standing(&all, &self.device, object, now))).collect();
        Ok(Passed { standing: stands, wrote })
    }

    /// `objects` done here at `now`, said in the logbook before the act
    /// itself: a device that stops between the two leaves them done, never
    /// done twice.
    pub fn done(&self, objects: &[String], now: i64) -> Result<(), String> {
        let mut own = read(&self.folder, &self.key).into_iter().find(|b| b.device == self.device).unwrap_or_else(|| Book { device: self.device.clone(), ..Book::default() });
        for object in objects {
            match own.claims.iter_mut().find(|c| &c.object == object && c.done == 0) {
                Some(claim) => claim.done = now,
                None => own.claims.push(Claim { object: object.clone(), at: now, published: 0, done: now }),
            }
        }
        own.format = FORMAT;
        own.name = self.name.clone();
        own.every = self.every;
        own.beat = now;
        write(&self.folder, &self.key, &own)
    }
}

#[cfg(test)]
#[path = "claims_tests.rs"]
mod tests;
