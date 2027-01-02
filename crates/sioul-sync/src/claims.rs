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
//! how often it looks again (`every`: the pace asked of it, or the pace its
//! passes really come at when slower, `Logbook::pace`) and since when it
//! answers without a break (`up`); its claims: an object's UID, when it was claimed (`at`),
//! when the act was done (`done`), and the work itself (`work`, sealed with
//! the page) so that another device can do it if this one goes away; and, of
//! each other device that holds claims, the last version of its page this
//! one read (`seen`: that page's `beat`), its acknowledgement. A device that
//! may act on what the others act on writes its page at each of its passes.
//!
//! No device ever compares another device's times with its own clock: each
//! keeps, for every other page, when it first read that page's current beat
//! (on its own clock, `Book::heard`, kept in its own copy, never shared), and
//! judges how long ago that device spoke from it; a time a page states (a
//! claim, a "done") is aged on that page's own clock, from its beat, plus the
//! time since that beat was first read here (`age`). Clocks hours apart then
//! read alike: a device whose clock runs ahead counts as gone once its beat
//! stops changing for its lapse, as any other.
//!
//! How every device reads the logbook (`standing`):
//! - an object done by any device within `DONE_KEPT` (and since the time
//!   the one who asks gives, `Want::after`) is done: never again;
//! - a claim holds while its device answers (its beat first read here within
//!   `lapse` of its `every`) and for `most` at the longest after it was made;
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

/// The slowest pace a device says it looks at, from the time between its
/// own passes (`Logbook::pace`), as a multiple of the pace asked of it, and
/// at most: a longer gap is a silence (asleep, the lid closed), not its pace;
/// a laptop opened once after an hour and a half closed would otherwise
/// have the others wait three hours for it.
const PACE_TIMES: i64 = 4;
const PACE_MOST: i64 = 2 * 3600;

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
    /// When this version of the page (its `beat`) was first read here, on
    /// this device's clock; for this device's own page, its beat. Never
    /// written into the page: each reader keeps its own (`Kept::heard`).
    #[serde(skip)]
    pub heard: i64,
}

/// This device's own copy of its page, with what it keeps of the others
/// (`Logbook::kept`, never shared).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    book: Book,
    /// Of each other device, the beat of its page last read here, and when
    /// that beat was first read (this device's clock).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    heard: BTreeMap<String, Heard>,
    /// When this device last wrote its page (its clock, as it was: its beat
    /// may be ahead of it after a clock set back).
    #[serde(default)]
    wrote: i64,
    /// When it last passed (its clock): the time between two passes is its pace.
    #[serde(default)]
    passed: i64,
}

/// Another device's page as last read here: its beat, first read then.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Heard {
    beat: i64,
    at: i64,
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
    /// A "done" counts only from then on (this device's clock): one older
    /// is of another round (an automatic reply a day later, for a rule that
    /// answers once a day); 0, any.
    pub after: i64,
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

/// How long before `now` (this device's clock) `book`'s device did what its
/// page dates `t` (its own clock): from `t` to its beat on its clock, then
/// the time since that beat was first read here. Never one clock against
/// the other; a page's delay on its way only makes it look younger.
pub fn age(book: &Book, t: i64, now: i64) -> i64 {
    (book.beat - t) + (now - book.heard)
}

/// Whether a device answers, as its page reads at `now`: its beat first
/// read here within its `lapse`, whatever its clock says.
pub fn answering(book: &Book, now: i64) -> bool {
    book.beat != 0 && now - book.heard <= lapse(book.every)
}

/// Whether another device's claim still holds its object at `now`.
fn holds(book: &Book, claim: &Claim, now: i64) -> bool {
    claim.done == 0 && answering(book, now) && age(book, claim.at, now) <= most(book.every)
}

/// Whether a "done" of `book` still counts at `now`, and was done at
/// `after` or later (this device's clock; 0: whenever).
fn done_counts(book: &Book, claim: &Claim, after: i64, now: i64) -> bool {
    claim.done != 0 && age(book, claim.done, now) <= DONE_KEPT && now - age(book, claim.done, now) >= after
}

/// Whether every other device that answers acknowledged `own`'s claim made
/// at `at`, at `now`: it read a version of this page made at or after the
/// claim. A device that answers but does not hear this one (its sync broken
/// one way) is waited for: it hears nobody, so it acts alone on what it
/// claims, and its "done" comes here.
pub fn acknowledged(books: &[Book], own: &Book, at: i64, now: i64) -> bool {
    books.iter().filter(|b| b.device != own.device && answering(b, now)).all(|other| other.seen.get(&own.device).is_some_and(|seen| *seen >= at))
}

/// Where `object` stands for `device`, as every page of the logbook says at
/// `now`, a "done" counting from `after` on (`Want::after`).
pub fn standing(books: &[Book], device: &str, object: &str, after: i64, now: i64) -> Standing {
    if let Some(book) = books.iter().find(|b| b.claims.iter().any(|c| c.object == object && done_counts(b, c, after, now))) {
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
    /// when it can (it claims it at its next pass); with what to add to a
    /// time that page states to have it on this device's clock (its beat
    /// first read here, less the beat).
    pub orphans: Vec<(String, serde_json::Value, i64)>,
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
    crate::share::write_atomically(&path, sealed(pad)?.as_bytes())
}

/// This device's page changed for one pass at `now`, without writing it.
/// - After a silence the others may have stopped waiting for (`silent`), or
///   a claim near the end of its `most` (at the pace `every` its last page
///   said, or the one it says now when shorter): its claims made anew,
///   behind whatever the others claimed since.
/// - Its claims on what it no longer wants given back; its "done" past
///   `DONE_KEPT` dropped.
/// - What it wants and has not claimed, claimed (whoever holds it: the
///   earliest claim wins), each with its work as given; one done here
///   since the want's `after` is not claimed again.
/// - Of each other device that holds claims, the version of its page read
///   now (`seen`).
/// - Every claim kept, then the newest "done", `MOST` in all.
///
/// Returns whether anything changed.
fn change(own: &mut Book, others: &[Book], wanted: &[Want], silent: bool, every: i64, now: i64) -> bool {
    let before = (own.claims.clone(), own.seen.clone());
    for claim in own.claims.iter_mut().filter(|c| c.done == 0) {
        if silent || now - claim.at > most(every) - CARRY - SKEW || claim.at - now > SKEW {
            claim.at = now;
        }
    }
    let mine = own.clone();
    own.claims.retain(|c| if c.done == 0 { wanted.iter().any(|w| w.object == c.object) } else { done_counts(&mine, c, 0, now) });
    for want in wanted {
        if let Some(claim) = own.claims.iter_mut().find(|c| c.object == want.object && c.done == 0) {
            claim.work.clone_from(&want.work);
        } else if !mine.claims.iter().any(|c| c.object == want.object && done_counts(&mine, c, want.after, now)) {
            own.claims.push(Claim { object: want.object.clone(), at: now, done: 0, work: want.work.clone() });
        }
    }
    own.seen = others.iter().filter(|b| b.claims.iter().any(|c| c.done == 0)).map(|b| (b.device.clone(), b.beat)).collect();
    if own.claims.len() > MOST {
        own.claims.sort_by_key(|c| (c.done != 0, std::cmp::Reverse(c.done.max(c.at))));
        own.claims.truncate(MOST);
    }
    (own.claims.clone(), own.seen.clone()) != before
}

/// Whether this device comes back at `now` from a silence the others may
/// have stopped waiting for: its last page written more than the `lapse` of
/// the pace that page said, less `CARRY`, ago (its own clock, as it was when
/// it wrote), or its clock set back since.
fn silent(kept: &Kept, now: i64) -> bool {
    let wrote = if kept.wrote != 0 { kept.wrote } else { kept.book.beat };
    wrote != 0 && (now - wrote > lapse(kept.book.every) - CARRY - SKEW || wrote - now > SKEW)
}

/// Each other page's `heard`: when its current beat was first read here
/// (`Kept::heard`, `now` for a beat not read before); the devices no longer
/// in the logbook forgotten. A time ahead of this clock (set back since)
/// starts again from `now`.
fn hear(heard: &mut BTreeMap<String, Heard>, others: &mut [Book], now: i64) {
    heard.retain(|device, _| others.iter().any(|b| &b.device == device));
    for book in others.iter_mut() {
        let last = heard.entry(book.device.clone()).or_insert(Heard { beat: book.beat, at: now });
        if last.beat != book.beat || last.at > now {
            *last = Heard { beat: book.beat, at: now };
        }
        book.heard = last.at;
    }
}

impl Logbook {
    /// This device's own copy of its page, with what it keeps of the
    /// others; the folder's copy of its page when that one is later (its
    /// state folder restored from an older backup), what it keeps of the
    /// others kept.
    fn own(&self, books: &[Book]) -> Kept {
        let kept = crate::files::read_to_string(&self.kept).ok().and_then(|text| serde_json::from_str::<Kept>(&text).ok()).filter(|k| k.book.device == self.device);
        let folder = books.iter().find(|b| b.device == self.device);
        let mut kept = match (kept, folder) {
            (Some(kept), Some(folder)) if folder.beat > kept.book.beat => Kept { book: folder.clone(), ..kept },
            (Some(kept), _) => kept,
            (None, Some(folder)) => Kept { book: folder.clone(), ..Kept::default() },
            (None, None) => Kept { book: Book { device: self.device.clone(), ..Book::default() }, ..Kept::default() },
        };
        kept.book.heard = kept.book.beat;
        kept
    }

    /// The pace this device says it looks at (`Book::every`), at a pass at
    /// `now`: the one asked of it (`Logbook::every`), or slower, the time
    /// since its last pass when its passes come further apart (a phone whose
    /// steps the system stretches); a slower pace said once comes back down
    /// by halves. A pass right after another (another account's, the same
    /// round) or after a silence longer than `PACE_TIMES` the pace asked
    /// (`PACE_MOST` at most) says nothing of it.
    /// Whether this pass counts for the pace.
    fn pace(&self, kept: &Kept, now: i64) -> (i64, bool) {
        let said = if kept.book.every > 0 { kept.book.every } else { self.every };
        let gap = now - kept.passed;
        if kept.passed != 0 && (0..BEAT_AT_MOST).contains(&gap) {
            return (said, false);
        }
        let coming_down = (said + self.every) / 2;
        let gap = if kept.passed != 0 && gap <= (PACE_TIMES * self.every).min(PACE_MOST) { gap } else { 0 };
        (self.every.max(gap).max(coming_down), true)
    }

    /// Its own copy written (never shared).
    fn save(&self, kept: &Kept) -> Result<(), String> {
        if let Some(parent) = self.kept.parent() {
            let _ = crate::files::create_dir_all(parent);
        }
        let plain = serde_json::to_string(&Kept { book: Book { pad: String::new(), ..kept.book.clone() }, ..kept.clone() }).map_err(|e| e.to_string())?;
        crate::files::write(&self.kept, plain).map_err(|e| e.to_string())
    }

    /// The page written at `now`: its own copy first, then the folder's.
    /// Back from a silence (`silent`), or new, it answers again from `now` on.
    fn keep(&self, kept: &mut Kept, silent: bool, now: i64) -> Result<(), String> {
        let own = &mut kept.book;
        if own.beat == 0 || own.up == 0 || silent {
            own.up = now;
        }
        own.format = FORMAT;
        own.name = self.name.clone();
        if own.every <= 0 {
            own.every = self.every;
        }
        own.beat = if own.beat == 0 { now } else { now.max(own.beat + 1) };
        own.heard = own.beat;
        kept.wrote = now;
        self.save(kept)?;
        write(&self.folder, &self.key, &kept.book)
    }

    /// One pass of this device over `wanted`, every object it intends to act
    /// on (all of them, not only this pass's: a claim on an object no longer
    /// wanted is given back): when each other page's beat was first read
    /// noted (`hear`); its pace (`pace`); its page changed (`change`), then
    /// written when it changed or it was written `BEAT_AT_MOST` ago (a device
    /// that may act on what the others act on says at each pass that it
    /// answers, so that they wait for its word), its own copy at each pass;
    /// where each wanted object stands after it, and the others' work left
    /// behind (`Passed::orphans`).
    pub fn pass(&self, wanted: &[Want], now: i64) -> Result<Passed, String> {
        let books = read(&self.folder, &self.key);
        let mut kept = self.own(&books);
        let mut others: Vec<Book> = books.into_iter().filter(|b| b.device != self.device).collect();
        hear(&mut kept.heard, &mut others, now);
        let silent = kept.book.beat != 0 && silent(&kept, now);
        let (every, counts) = self.pace(&kept, now);
        let said = if kept.book.every > 0 { kept.book.every } else { every };
        let changed = change(&mut kept.book, &others, wanted, silent, said.min(every), now);
        let last = if kept.wrote != 0 { kept.wrote } else { kept.book.beat };
        let due = now - last >= BEAT_AT_MOST || now < last;
        let wrote = changed || due || kept.book.name != self.name || kept.book.every != every;
        if counts {
            kept.passed = now;
        }
        if wrote {
            kept.book.every = every;
            self.keep(&mut kept, silent, now)?;
        } else {
            self.save(&kept)?;
        }
        let mut all = others;
        all.push(kept.book);
        let standing = wanted.iter().map(|w| (w.object.clone(), standing(&all, &self.device, &w.object, w.after, now))).collect();
        let orphans = orphans(&all, &self.device, wanted, now);
        Ok(Passed { standing, wrote, orphans })
    }

    /// `objects` done here at `now`, said in the logbook before the act
    /// itself: a device that stops between the two leaves them done, never
    /// done twice. Their work goes with the claim.
    pub fn done(&self, objects: &[String], now: i64) -> Result<(), String> {
        let books = read(&self.folder, &self.key);
        let mut kept = self.own(&books);
        for object in objects {
            match kept.book.claims.iter_mut().find(|c| &c.object == object && c.done == 0) {
                Some(claim) => {
                    claim.done = now;
                    claim.work = None;
                }
                None => kept.book.claims.push(Claim { object: object.clone(), at: now, done: now, work: None }),
            }
        }
        self.keep(&mut kept, false, now)
    }
}

/// The work of the claims that no longer hold, on objects nobody did since
/// they were claimed and nobody else holds, that `device` does not claim
/// itself, each with its page's clock to this one's (`Passed::orphans`).
fn orphans(books: &[Book], device: &str, wanted: &[Want], now: i64) -> Vec<(String, serde_json::Value, i64)> {
    let mut out: Vec<(String, serde_json::Value, i64)> = Vec::new();
    for book in books.iter().filter(|b| b.device != device) {
        for claim in book.claims.iter().filter(|c| c.done == 0 && !holds(book, c, now)) {
            let Some(work) = &claim.work else { continue };
            let object = claim.object.as_str();
            // Claimed then, on this device's clock: a "done" before it was of another round.
            let claimed = now - age(book, claim.at, now);
            let taken = wanted.iter().any(|w| w.object == object)
                || books.iter().any(|b| b.claims.iter().any(|c| c.object == object && (done_counts(b, c, claimed, now) || (b.device != device && holds(b, c, now)))))
                || out.iter().any(|(o, _, _)| o == object);
            if !taken {
                out.push((object.to_string(), work.clone(), book.heard - book.beat));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "claims_tests.rs"]
mod tests;
