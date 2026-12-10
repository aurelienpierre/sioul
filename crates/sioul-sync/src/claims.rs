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
//! made once per machine), its name, when it last wrote its page (`beat`),
//! how often it looks again (`every`) and since when it answers without a
//! break (`up`); its claims: an object's UID, when it was claimed (`at`),
//! when the act was done (`done`), and the work itself (`work`, sealed with
//! the page) so that another device can do it if this one goes away; and, of
//! each other device that holds claims, the last version of its page this
//! one read (`seen`: that page's `beat`), its acknowledgement. A device that
//! may act on what the others act on writes its page at each of its passes.
//!
//! How every device reads the logbook (`standing`):
//! - an object done by any device within `DONE_KEPT` is done: never again;
//! - a claim holds while its device answers (its beat within `lapse` of its
//!   `every`) and for `most` at the longest after it was made;
//! - among the claims that hold, the earliest made wins, ties to the smaller
//!   device id; the others wait;
//! - the winner acts only once every other device that answers acknowledged
//!   a version of its page that holds the claim (`acknowledged`), and once it
//!   has answered for `CARRY` without a break.
//!
//! Why this keeps an act to one device, whatever the sync's delay: a device
//! acknowledges a page only by writing its own, which holds its own claims
//! as they stand then. If two devices that hear each other claim one object,
//! each acts only on the other's acknowledgement, and that acknowledgement
//! carries the other's claim (then the earliest wins, on both) or comes after
//! the other read the first's claim (then it claimed behind it, or it acted
//! already and its page says "done"). A slow sync only makes the act later.
//! A device that hears nobody (its sync broken one way) acts alone; the
//! others, which hear it, wait for an acknowledgement that does not come,
//! and find its "done".
//!
//! What a logbook in a synced folder cannot hold (docs/rules.md says it):
//! - a device that acts and then stops before its page leaves it (switched
//!   off, out of battery), for longer than the others wait for it (`lapse`):
//!   another device that owes the same may act too. Its own claims never act
//!   later than `CARRY` before its lapse on its own clock (`change`: past it,
//!   it claims anew, behind the others), and a phone sends its page as soon
//!   as it wrote it, to keep this narrow;
//! - two devices just turned on (or back from a long silence) whose pages
//!   take longer than `CARRY` to reach each other;
//! - two devices that both stop hearing each other for longer than `lapse`
//!   while both still run.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The part of the leases' folder the logbook lives in: `leases/objects/`.
pub const PART: &str = "objects";
/// What a page of the logbook says it is: an older or newer form is read
/// alike, its fields unknown passed over.
pub const FORMAT: u32 = 2;
/// How long the others wait for a device that says nothing more, at the
/// least: three quarters of an hour (the half hour asked for on 10 December
/// 2026, and a quarter of an hour for a phone, which looks every fifteen
/// minutes and acknowledges at its next look). A device that looks less
/// often is waited for longer (`lapse`).
pub const LAPSE: i64 = 45 * 60;
/// How long a page is taken to need to reach the other devices: a sync
/// app's lag, a computer at rest pulling every ten minutes, a phone at its
/// step. A device acts only once it has answered this long without a break,
/// and stops acting on a claim this long before the others stop waiting.
pub const CARRY: i64 = 15 * 60;
/// How far apart two devices' clocks are taken to be.
pub const SKEW: i64 = 2 * 60;
/// How long a "done" stays in the logbook: longer than an act may stay
/// owed (a day: `filters::OWED_FOR`) and a claim may hold, so that a device
/// coming back from a night away never acts again on what another did.
pub const DONE_KEPT: i64 = 26 * 3600;
/// A device's page is written again for its beat alone at most this often.
pub const BEAT_AT_MOST: i64 = 60;
/// How often a computer looks again, at least: the mail's watcher reports
/// every five minutes, new mail or not (more when its pace is slower).
pub const COMPUTER_EVERY: i64 = 5 * 60;
/// The most claims and "done" a page keeps: every claim, then the newest
/// "done" (a page stays under the folder's small files' limit).
const MOST: usize = 200;
/// A page's plain text at most, before its seal: the works of the oldest
/// claims are left out past it (they can no longer be taken over, only done
/// here), so that the sealed page stays under `share::SMALL_FILE`.
const PAGE_MOST: usize = 40 << 10;

/// The page was written since the last ask (`take_written`): a phone sends
/// it at once, not at its next step.
static WRITTEN: AtomicBool = AtomicBool::new(false);

/// Whether this process wrote its page of the logbook since the last ask.
pub fn take_written() -> bool {
    WRITTEN.swap(false, Ordering::Relaxed)
}

/// A device's page of the logbook.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Book {
    #[serde(default)]
    pub format: u32,
    /// The sharing's id of the device (`share::Here::id`).
    pub device: String,
    /// Its name, to say where ("Handled on …").
    #[serde(default)]
    pub name: String,
    /// When it last wrote its page (Unix seconds, its clock): the page's version.
    #[serde(default)]
    pub beat: i64,
    /// How often it looks again (seconds).
    #[serde(default)]
    pub every: i64,
    /// Since when it answers without a break (Unix seconds, its clock): it
    /// acts only `CARRY` after, once its page has reached the others and
    /// theirs it (just turned on, back from a night away).
    #[serde(default)]
    pub up: i64,
    #[serde(default)]
    pub claims: Vec<Claim>,
    /// Of each other device that holds claims, the `beat` of its page as
    /// last read here: what this device acknowledges.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seen: BTreeMap<String, i64>,
    /// The file's size changed at each writing (`share::pad_for`): read by nobody.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pad: String,
}

/// A claim on one object, or its "done".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Claim {
    /// The object's UID, by its address.
    pub object: String,
    /// Claimed then (Unix seconds, its device's clock).
    pub at: i64,
    /// Done then; 0 while it is only claimed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub done: i64,
    /// What is to be done, for another device to do it if this one goes
    /// away; none once done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<serde_json::Value>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// An object a device intends to act on, with the work for another device.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub object: String,
    pub work: Option<serde_json::Value>,
}

/// Where an object stands for one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Nobody claims it, this device neither.
    Free,
    /// Claimed here first, not acknowledged yet by every device that must: wait.
    Waiting,
    /// Claimed here first, acknowledged: act now.
    Act,
    /// Another device holds it first: its name. Wait: it is this one's if
    /// that claim lapses.
    Elsewhere(String),
    /// A device acted on it already: its name (this device's own too). Never again.
    Done(String),
}

/// How long the others wait for a device that looks every `every` seconds
/// and says nothing more: `LAPSE`, or two of its looks and the carrying.
pub fn lapse(every: i64) -> i64 {
    LAPSE.max(2 * every.max(60) + CARRY + SKEW)
}

/// The longest a claim holds after it was made, however its device answers:
/// a device that keeps writing its page but can never act (its sync broken
/// one way) holds nobody back for longer.
pub fn most(every: i64) -> i64 {
    2 * lapse(every)
}

/// Whether a device answers, as its page says at `now`: its beat within its
/// `lapse`; a beat far ahead of `now` (a clock set wrong) holds nothing.
pub fn answering(book: &Book, now: i64) -> bool {
    let since = now - book.beat;
    book.beat != 0 && since <= lapse(book.every) && since >= -SKEW
}

/// Whether another device's claim still holds its object at `now`.
fn holds(book: &Book, claim: &Claim, now: i64) -> bool {
    claim.done == 0 && answering(book, now) && (-SKEW..=most(book.every)).contains(&(now - claim.at))
}

/// Whether a "done" still counts at `now`.
fn done_counts(claim: &Claim, now: i64) -> bool {
    claim.done != 0 && now - claim.done <= DONE_KEPT && claim.done - now <= LAPSE
}

/// Whether every other device that answers acknowledged `own`'s claim made
/// at `at`, at `now`: it read a version of this page made at or after the
/// claim. A device that answers but does not hear this one (its sync broken
/// one way) is waited for: it hears nobody, so it acts alone on what it
/// claims, and its "done" comes here.
pub fn acknowledged(books: &[Book], own: &Book, at: i64, now: i64) -> bool {
    books.iter().filter(|b| b.device != own.device && answering(b, now)).all(|other| other.seen.get(&own.device).is_some_and(|seen| *seen >= at))
}

/// Where `object` stands for `device`, as every page of the logbook says at `now`.
pub fn standing(books: &[Book], device: &str, object: &str, now: i64) -> Standing {
    if let Some(book) = books.iter().find(|b| b.claims.iter().any(|c| c.object == object && done_counts(c, now))) {
        return Standing::Done(book.name.clone());
    }
    let own = books.iter().find(|b| b.device == device);
    let mine = own.and_then(|b| b.claims.iter().find(|c| c.object == object && c.done == 0));
    // Every claim that holds, this device's own whatever its beat (it is here to act).
    let first = books
        .iter()
        .flat_map(|b| b.claims.iter().filter(move |c| c.object == object).map(move |c| (b, c)))
        .filter(|(b, c)| if b.device == device { c.done == 0 } else { holds(b, c, now) })
        .min_by(|(a, ca), (b, cb)| (ca.at, &a.device).cmp(&(cb.at, &b.device)));
    match (own, mine, first) {
        (_, _, Some((book, _))) if book.device != device => Standing::Elsewhere(book.name.clone()),
        (Some(own), Some(claim), _) if now - own.up >= CARRY && acknowledged(books, own, claim.at, now) => Standing::Act,
        (_, Some(_), _) => Standing::Waiting,
        _ => Standing::Free,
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
    /// How often it looks again (seconds).
    pub every: i64,
    /// This device's own copy of its page (`$XDG_STATE_HOME/sioul/filters/claims.json`,
    /// never shared): what it wrote, whatever copy a sync app put back in the folder.
    pub kept: PathBuf,
}

/// One device's pass, as `pass` leaves it.
#[derive(Debug, Clone, Default)]
pub struct Passed {
    /// Where each wanted object stands.
    pub standing: BTreeMap<String, Standing>,
    /// The page was written.
    pub wrote: bool,
    /// The work of another device's claim that no longer holds, undone
    /// anywhere and claimed by nobody else: for this device to take over
    /// when it can (it claims it at its next pass).
    pub orphans: Vec<(String, serde_json::Value)>,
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

/// A page sealed into its file, its size changed from the one there; the
/// works of the oldest claims left out while it is too long.
fn write(folder: &Path, key: &[u8; 32], book: &Book) -> Result<(), String> {
    let mut book = book.clone();
    let plain = |b: &Book| serde_json::to_vec(b).map_err(|e| e.to_string());
    let mut order: Vec<usize> = (0..book.claims.len()).filter(|i| book.claims[*i].work.is_some()).collect();
    order.sort_by_key(|i| book.claims[*i].at);
    let mut order = order.into_iter();
    while plain(&book)?.len() > PAGE_MOST {
        let Some(i) = order.next() else { break };
        book.claims[i].work = None;
    }
    let path = folder_of(folder).join(format!("{}.lease", book.device));
    let sealed = |pad: usize| plain(&Book { pad: ".".repeat(pad), ..book.clone() }).map(|plain| crate::share::seal(key, &bound(&book.device), &plain));
    let pad = crate::share::pad_for(&path, |pad| sealed(pad).map_or(0, |s| s.len() as u64));
    crate::share::write_atomically(&path, sealed(pad)?.as_bytes())?;
    WRITTEN.store(true, Ordering::Relaxed);
    Ok(())
}

/// This device's page changed for one pass at `now`, without writing it.
/// - After a silence the others may have stopped waiting for (its last beat
///   more than its `lapse` less `CARRY` ago), or a claim near the end of its
///   `most`: its claims made anew, behind whatever the others claimed since.
/// - Its claims on what it no longer wants given back; its "done" past
///   `DONE_KEPT` dropped.
/// - What it wants and has not claimed, claimed (whoever holds it: the
///   earliest claim wins), each with its work as given.
/// - Of each other device that holds claims, the version of its page read
///   now (`seen`).
/// - Every claim kept, then the newest "done", `MOST` in all.
///
/// Returns whether anything changed.
fn change(own: &mut Book, others: &[Book], logbook: &Logbook, wanted: &[Want], now: i64) -> bool {
    let before = (own.claims.clone(), own.seen.clone());
    let every = logbook.every;
    let silent = own.beat != 0 && was_silent(own, every, now);
    for claim in own.claims.iter_mut().filter(|c| c.done == 0) {
        if silent || now - claim.at > most(every) - CARRY - SKEW || claim.at - now > SKEW {
            claim.at = now;
        }
    }
    own.claims.retain(|c| if c.done == 0 { wanted.iter().any(|w| w.object == c.object) } else { done_counts(c, now) });
    for want in wanted {
        match own.claims.iter_mut().find(|c| c.object == want.object && c.done == 0) {
            Some(claim) => claim.work.clone_from(&want.work),
            // Done here already: never claimed again while that "done" counts.
            None if own.claims.iter().any(|c| c.object == want.object && done_counts(c, now)) => {}
            None => own.claims.push(Claim { object: want.object.clone(), at: now, done: 0, work: want.work.clone() }),
        }
    }
    own.seen = others.iter().filter(|b| b.claims.iter().any(|c| c.done == 0)).map(|b| (b.device.clone(), b.beat)).collect();
    if own.claims.len() > MOST {
        own.claims.sort_by_key(|c| (c.done != 0, std::cmp::Reverse(c.done.max(c.at))));
        own.claims.truncate(MOST);
    }
    (own.claims.clone(), own.seen.clone()) != before
}

/// Whether `own` comes back at `now` from a silence the others may have
/// stopped waiting for (its last beat more than its `lapse` less `CARRY`
/// ago), or from a clock set back.
fn was_silent(own: &Book, every: i64, now: i64) -> bool {
    now - own.beat > lapse(own.every.max(every)) - CARRY - SKEW || own.beat - now > SKEW
}

impl Logbook {
    /// This device's page: its own copy, else the folder's.
    fn own(&self, books: &[Book]) -> Book {
        crate::files::read_to_string(&self.kept)
            .ok()
            .and_then(|text| serde_json::from_str::<Book>(&text).ok())
            .filter(|b| b.device == self.device)
            .or_else(|| books.iter().find(|b| b.device == self.device).cloned())
            .unwrap_or_else(|| Book { device: self.device.clone(), ..Book::default() })
    }

    /// The page written: its own copy first, then the folder's.
    fn keep(&self, own: &mut Book, now: i64) -> Result<(), String> {
        if own.beat == 0 || own.up == 0 || was_silent(own, self.every, now) {
            own.up = now;
        }
        own.format = FORMAT;
        own.name = self.name.clone();
        own.every = self.every;
        own.beat = if own.beat == 0 { now } else { now.max(own.beat + 1) };
        if let Some(parent) = self.kept.parent() {
            let _ = crate::files::create_dir_all(parent);
        }
        let plain = serde_json::to_string(&Book { pad: String::new(), ..own.clone() }).map_err(|e| e.to_string())?;
        crate::files::write(&self.kept, plain).map_err(|e| e.to_string())?;
        write(&self.folder, &self.key, own)
    }

    /// One pass of this device over `wanted`, every object it intends to act
    /// on (all of them, not only this pass's: a claim on an object no longer
    /// wanted is given back): its page changed (`change`), then written when
    /// it changed or its beat is `BEAT_AT_MOST` old (a device that may act on
    /// what the others act on says at each pass that it answers, so that
    /// they wait for its word); where each wanted object stands after it,
    /// and the others' work left behind (`Passed::orphans`).
    pub fn pass(&self, wanted: &[Want], now: i64) -> Result<Passed, String> {
        let books = read(&self.folder, &self.key);
        let mut own = self.own(&books);
        let others: Vec<Book> = books.into_iter().filter(|b| b.device != self.device).collect();
        let changed = change(&mut own, &others, self, wanted, now);
        let due = now - own.beat >= BEAT_AT_MOST || now < own.beat;
        let wrote = changed || due || own.name != self.name || own.every != self.every;
        if wrote {
            self.keep(&mut own, now)?;
        }
        let mut all = others;
        all.push(own);
        let standing = wanted.iter().map(|w| (w.object.clone(), standing(&all, &self.device, &w.object, now))).collect();
        let orphans = orphans(&all, &self.device, wanted, now);
        Ok(Passed { standing, wrote, orphans })
    }

    /// `objects` done here at `now`, said in the logbook before the act
    /// itself: a device that stops between the two leaves them done, never
    /// done twice. Their work goes with the claim.
    pub fn done(&self, objects: &[String], now: i64) -> Result<(), String> {
        let books = read(&self.folder, &self.key);
        let mut own = self.own(&books);
        for object in objects {
            match own.claims.iter_mut().find(|c| &c.object == object && c.done == 0) {
                Some(claim) => {
                    claim.done = now;
                    claim.work = None;
                }
                None => own.claims.push(Claim { object: object.clone(), at: now, done: now, work: None }),
            }
        }
        self.keep(&mut own, now)
    }
}

/// The work of the claims that no longer hold, on objects nobody did and
/// nobody else holds, that `device` does not claim itself.
fn orphans(books: &[Book], device: &str, wanted: &[Want], now: i64) -> Vec<(String, serde_json::Value)> {
    let mut out: Vec<(String, serde_json::Value)> = Vec::new();
    for book in books.iter().filter(|b| b.device != device) {
        for claim in book.claims.iter().filter(|c| c.done == 0 && !holds(book, c, now)) {
            let Some(work) = &claim.work else { continue };
            let object = claim.object.as_str();
            let taken = wanted.iter().any(|w| w.object == object)
                || books.iter().any(|b| b.claims.iter().any(|c| c.object == object && (done_counts(c, now) || (b.device != device && holds(b, c, now)))))
                || out.iter().any(|(o, _)| o == object);
            if !taken {
                out.push((object.to_string(), work.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "claims_tests.rs"]
mod tests;
