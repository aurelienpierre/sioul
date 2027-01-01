// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What links reach (`links::Loaded`) and the tie index (`ties::TieIndex`)
//! kept from one change to the next, each updated from what changed
//! (docs/database.md, "The local index", phase 1): until December 2026 both
//! were thrown away at every change and read again from every file, a task
//! changed costing a read of every task, event, contact, note, draft and
//! mailbox index, and of the sealed stores the index reads.
//!
//! - **The files stay the truth.** Nothing here is ever written anywhere:
//!   not to a file, the sharing nor a log line (it holds the sealed stores'
//!   ties, `ties`). A writer reads its file itself under its lock, as before.
//! - **Told first** (`Told`): the writers say the kind and the items they
//!   wrote (`changes::said_of`: a task's or an event's file and UID, a
//!   note's path), and the exchange the files it wrote; each file named is
//!   read again alone and its things replaced.
//! - **Then stamped** (`Stamp`): each file's size, time and identity (in the
//!   sealed store its generation, which every write changes; in clear its
//!   inode and change time), taken from the folder's listing as the file is
//!   read. A kind said with no item named, and everything at the window's
//!   start, when it comes back to the front and after an exchange
//!   (`Told::everything`), is looked at by its stamps: only the files whose
//!   stamp moved are read again. A file written less than two seconds before
//!   it was stamped is read again at the next look, its time not trusted yet.
//! - **The notes walked rarely** (`NotesWalk`): the notes folder is walked
//!   whole only at the first look of a run, when the notes are said without
//!   names, once an hour as a net, and at a look at everything on a computer
//!   whose notes no watch answers for. Elsewhere only the notes named are
//!   read: the writers', the exchange's and the window's watch's names are
//!   the list of what changed (25 December 2026: a phone walked its 3 044
//!   folders after every exchange, 7 to 11 s each). A note read within two
//!   seconds of its write is read once more by name at the first update
//!   past those two seconds (`settle`), as a walk would have read it.
//! - **Rebuilt** when the configuration or the time zone changed, at the
//!   first reading, and for the tie index when more than `BOUND` things
//!   changed at once or two things share a key.
//!
//! The rule every test checks: after any sequence of changes, what is kept
//! equals what a full read gives (`Loaded::read`, `TieIndex::build`),
//! order included (`kept_tests`).
//!
//! The window holds one, behind a lock no thread of the window's own ever
//! takes: the window reads the `Arc<Loaded>` and the `Arc<Built>` it
//! publishes, never waits for an update, and no store's lock is held while
//! one runs.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::agenda::EventRef;
use crate::changes::Kind as Said;
use crate::compose::Draft;
use crate::config::Config;
use crate::contacts::Contact;
use crate::links::{BudgetRef, Loaded, LocalLinks};
use crate::mailindex::MailIndex;
use crate::notes::{Births, Listed, Note, NoteLink, Vault};
use crate::projects::Project;
use crate::tasks::Task;
use crate::ties::{Built, Changed, Gates, Parts, SourcePart, Sources, TextSource};
use crate::vdir::Collection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// A file written less than this before it was stamped is read again at
/// the next look: a file system may keep its time to the second, or two.
const SURE: Duration = Duration::from_secs(2);

/// More things than this changed at once: the tie index is built again
/// whole rather than part by part (a sync's first run, a folder moved).
pub const BOUND: usize = 512;

/// Every file is looked at by its stamp at least this often, said or not:
/// what a writer forgot to say, or a program no watch hears, shows within it.
/// Ten minutes where the system tells of other programs' changes (inotify on
/// Linux and Android: the window's `changes::watch` hears the notes, this
/// device's calendars, the stamps the command line and the agents' server
/// leave), a minute elsewhere (where the window looks at everything at each
/// update anyway). Until 16 December 2026 a minute everywhere: some 2 000
/// files stamped each minute at rest, the notes' half a second of it.
pub const LOOK_EVERY: Duration = if cfg!(any(target_os = "linux", target_os = "android")) { Duration::from_secs(600) } else { Duration::from_secs(60) };

/// The notes folder is walked whole at least this often, as a net, where
/// the window's watch answers for the notes (`Kept::notes_watched`: it names
/// what another program wrote there) and on a phone (`Kept::notes_away`,
/// where a walk takes seconds: never at each look at everything, watched or
/// not). Elsewhere every `LOOK_EVERY`, and at each look at everything.
pub const NOTES_LOOK_EVERY: Duration = Duration::from_secs(3600);

/// Why the notes folder is walked whole at an update (`Refreshed::notes_walk`):
/// never at each minute, only for one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotesWalk {
    /// The first look of this run (after the copy kept), or everything read whole.
    First,
    /// The notes said changed without their names (a writer that could not name them).
    Unnamed,
    /// The net: `NOTES_LOOK_EVERY` since the last walk (`LOOK_EVERY` where nothing answers for the notes).
    Net,
    /// A look at everything on a computer whose notes no watch answers for (macOS,
    /// Windows, a notes folder too big to watch): a walk there takes milliseconds.
    Everything,
    /// No note nor folder known yet (an empty notes folder): walked, as there is nothing to walk.
    Empty,
}

impl NotesWalk {
    /// Its words in the update's line.
    pub fn word(self) -> &'static str {
        match self {
            NotesWalk::First => "the first look",
            NotesWalk::Unnamed => "said without names",
            NotesWalk::Net => "the net",
            NotesWalk::Everything => "a look at everything, not watched",
            NotesWalk::Empty => "none known yet",
        }
    }
}

/// The Porch's checks are kept at most this long across readings: what they
/// say of a message may change with the time (`porch::Gate`).
const GATE_KEPT: Duration = Duration::from_secs(300);

/// What tells that a file changed, without reading it: its size, its time,
/// and its identity (`filelock::identity`: in the sealed store, its
/// generation, which every write changes; in clear, its inode and the time
/// it last changed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    identity: (u64, i128),
}

impl Stamp {
    /// A file's stamp from what a look at it said.
    pub fn of(path: &Path, metadata: &crate::files::Metadata) -> Stamp {
        Stamp { len: metadata.len(), modified: metadata.modified().ok(), identity: crate::filelock::identity(path, metadata) }
    }

    /// A file's stamp, looked at now; none when it is not there.
    pub fn read(path: &Path) -> Option<Stamp> {
        crate::files::metadata(path).ok().map(|m| Stamp::of(path, &m))
    }

    /// Whether it can be trusted from `now` on: written at least `SURE` before.
    pub fn sure_at(&self, now: SystemTime) -> bool {
        self.modified.is_some_and(|m| now.duration_since(m).is_ok_and(|d| d >= SURE))
    }
}

/// What a group of files says, without reading them (`stamps`): each
/// file's stamp, none for one that is not there; a folder's files below it.
pub type Stamps = Vec<(PathBuf, Option<Stamp>)>;

/// The stamps of `paths`: a file's own, a folder's files' below it (four
/// levels at most), in one order.
pub fn stamps(paths: &[PathBuf]) -> Stamps {
    stamps_in(paths, &crate::files::Pass::new())
}

/// `stamps`, in a pass (`files::Pass`): each folder's list asked of the
/// disk once, and a folder's files stamped from its listing, never one
/// `metadata` each.
pub fn stamps_in(paths: &[PathBuf], pass: &crate::files::Pass) -> Stamps {
    fn into(path: &Path, meta: std::io::Result<crate::files::Metadata>, depth: usize, out: &mut Stamps, pass: &crate::files::Pass) {
        match meta {
            Ok(meta) if meta.present_dir() => {
                if depth >= 4 {
                    return;
                }
                let listed = pass.read_dir(path).map(|entries| entries.filter_map(Result::ok).collect::<Vec<_>>()).unwrap_or_default();
                let mut below: Vec<(PathBuf, std::io::Result<crate::files::Metadata>)> = listed
                    .into_iter()
                    .map(|e| {
                        // A link listed is followed, as `metadata` follows it.
                        let path = e.path();
                        let meta = match e.file_type() {
                            Ok(kind) if kind.is_symlink() => pass.metadata(&path),
                            _ => e.metadata(),
                        };
                        (path, meta)
                    })
                    .collect();
                below.sort_by(|a, b| a.0.cmp(&b.0));
                for (path, meta) in below {
                    into(&path, meta, depth + 1, out, pass);
                }
            }
            Ok(meta) => out.push((path.to_path_buf(), Some(Stamp::of(path, &meta)))),
            Err(_) => out.push((path.to_path_buf(), None)),
        }
    }
    let mut out = Vec::new();
    for path in paths {
        into(path, pass.metadata(path), 0, &mut out, pass);
    }
    out
}

/// Whether every stamp can be trusted from `now` on (`Stamp::sure_at`); a file not there can.
fn all_sure(stamps: &Stamps, now: SystemTime) -> bool {
    stamps.iter().all(|(_, stamp)| stamp.is_none_or(|s| s.sure_at(now)))
}

/// A part read whole from a few files, with their stamps when it was read.
#[derive(Debug, Clone, Default)]
struct Piece<T> {
    value: T,
    stamps: Stamps,
    sure: bool,
    read: bool,
}

impl<T> Piece<T> {
    /// Read again (`read`) when `forced`, never read, or its files' stamps
    /// moved or could not be trusted; whether it was.
    fn refresh(&mut self, paths: &[PathBuf], forced: bool, read: impl FnOnce() -> T) -> bool {
        let now = stamps(paths);
        if self.read && !forced && self.sure && now == self.stamps {
            return false;
        }
        self.value = read();
        self.sure = all_sure(&now, SystemTime::now());
        self.stamps = now;
        self.read = true;
        true
    }
}

/// A calendar's file as read: its task, its event (a file may hold both),
/// its stamp, and its text, kept for the next start (`Snapshot`).
#[derive(Debug, Clone)]
struct CalFile {
    stamp: Option<Stamp>,
    sure: bool,
    text: Option<String>,
    task: Option<Task>,
    event: Option<EventRef>,
}

/// An address book's file as read, its text kept for the next start.
#[derive(Debug, Clone)]
struct CardFile {
    stamp: Option<Stamp>,
    sure: bool,
    text: Option<String>,
    contact: Option<Contact>,
}

/// A file of the notes as the last look found it, and its note as its text said.
#[derive(Debug, Clone)]
struct NoteFile {
    path: PathBuf,
    name: String,
    kind: crate::notes::NoteKind,
    /// When its file was last changed and made, Unix seconds (`notes::dated_at`).
    modified: i64,
    born: Option<i64>,
    stamp: Option<Stamp>,
    sure: bool,
    parsed: Option<Note>,
}

impl NoteFile {
    /// A file as a walk listed it, its note read now.
    fn read(listed: &Listed, stamp: Option<Stamp>, now: SystemTime) -> NoteFile {
        NoteFile {
            path: listed.path.clone(),
            name: listed.name.clone(),
            kind: listed.kind,
            modified: listed.modified_secs(),
            born: listed.born_secs(),
            sure: stamp.is_some_and(|s| s.sure_at(now)),
            stamp,
            parsed: listed.parsed(),
        }
    }
}

/// A draft's file as read.
#[derive(Debug, Clone)]
struct DraftFile {
    stamp: Option<Stamp>,
    sure: bool,
    modified: Option<SystemTime>,
    draft: Option<Draft>,
}

/// A mail folder as read (`mailindex::Entry::of_folder`): its messages, and
/// the stamps of its `cur` and `new`, whose times move with any message
/// come, gone, moved or flagged.
#[derive(Debug, Clone)]
struct MailFolder {
    stamps: Stamps,
    sure: bool,
    entries: Vec<crate::mailindex::Entry>,
}

/// What was said changed since the last update (`changes::listen` and
/// `changes::listen_items` in the window; the exchange's files).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    /// Each kind said, how many times.
    said: BTreeMap<Said, u32>,
    /// Each kind's items named, how many times, and their names: a file's
    /// path, a UID, a note's path in the notes, a draft's id.
    named: BTreeMap<Said, (u32, BTreeSet<String>)>,
    /// Files written by the exchange: read again whatever their stamps say.
    pub files: BTreeSet<PathBuf>,
    /// Everything looked at by its stamps.
    pub all: bool,
}

impl Told {
    /// Everything looked at by its stamps: the window's start, Sioul back
    /// to the front, after an exchange, and where no watch tells of other
    /// programs' changes.
    pub fn everything() -> Told {
        Told { all: true, ..Told::default() }
    }

    /// `kind` said (`changes::listen`).
    pub fn said(&mut self, kind: Said) {
        *self.said.entry(kind).or_default() += 1;
    }

    /// Items of `kind` named (`changes::listen_items`). In the window a kind
    /// said with names is heard twice, once without them (`listen`) and once
    /// with (`listen_items`): `unnamed` compares the counts.
    pub fn named(&mut self, kind: Kind, ids: &[String]) {
        let named = self.named.entry(kind).or_default();
        named.0 += 1;
        named.1.extend(ids.iter().cloned());
    }

    /// Whether `kind` was said at least once without naming its items: its files are looked at.
    pub fn unnamed(&self, kind: Kind) -> bool {
        self.said.get(&kind).copied().unwrap_or(0) > self.named.get(&kind).map_or(0, |n| n.0)
    }

    /// Whether `kind` was said at all, named or not, or everything is looked at.
    pub fn any(&self, kind: Kind) -> bool {
        self.all || self.heard(kind)
    }

    /// Whether `kind` itself was said, named or not.
    pub fn heard(&self, kind: Kind) -> bool {
        self.said.contains_key(&kind) || self.named.contains_key(&kind)
    }

    /// The names said of `kind`'s items.
    pub fn names(&self, kind: Kind) -> impl Iterator<Item = &String> + '_ {
        self.named.get(&kind).into_iter().flat_map(|n| n.1.iter())
    }

    /// Nothing said.
    pub fn is_empty(&self) -> bool {
        !self.all && self.said.is_empty() && self.named.is_empty() && self.files.is_empty()
    }

    /// `other` said too.
    pub fn add(&mut self, other: &Told) {
        for (kind, n) in &other.said {
            *self.said.entry(*kind).or_default() += n;
        }
        for (kind, (n, ids)) in &other.named {
            let named = self.named.entry(*kind).or_default();
            named.0 += n;
            named.1.extend(ids.iter().cloned());
        }
        self.files.extend(other.files.iter().cloned());
        self.all |= other.all;
    }
}

/// The kinds `changes` says (`changes::Kind`), under the name this module reads best.
pub type Kind = Said;

/// How much an update read, and where its time went, for the `sioul-perf` line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Refreshed {
    /// Read whole: the first reading without a kept copy, the configuration or the time zone changed.
    pub whole: bool,
    /// Made from the copy kept at the last run (`Kept::restore`), no file looked at yet:
    /// the window asks a look at every file's stamp at once after it.
    pub restored: bool,
    /// Files read again: a calendar's, an address book's, a note, a draft, a mail folder.
    pub files: usize,
    /// Parts read whole again: the budget's lines, the projects, `links.toml`, the notes' days.
    pub pieces: usize,
    pub took: Duration,
    /// Files and folders whose stamps were taken, and the time of that alone (no file read).
    pub stamped: usize,
    pub stamping: Duration,
    /// The notes are to be looked at by their stamps, away from every lock
    /// (`check_notes`): what was said asks a look, which the update itself
    /// never makes (a phone's notes folder takes seconds to stamp).
    pub notes_look_due: bool,
    /// Notes named this update (by their writers, the exchange, the window's watch), read again alone.
    pub notes_named: usize,
    /// Notes read once more by name, to be trusted: read within `SURE` of
    /// their write, or handed in by a look away from the lock (`settle`).
    /// Not among `files`: nothing moved for them.
    pub notes_settled: usize,
    /// Why the notes were walked whole here, or asked to be away from the lock
    /// (`notes_look_due`); none when only the notes named were read.
    pub notes_walk: Option<NotesWalk>,
    /// Where it went: each kind's look and reads, then the reading made of them.
    pub calendars: Duration,
    pub cards: Duration,
    pub notes: Duration,
    pub drafts: Duration,
    pub mail: Duration,
    /// The budget's lines, the projects, `links.toml`.
    pub small: Duration,
    /// The reading made of what is kept (the tasks' marks, the notes dated and resolved, the copies).
    pub assembled: Duration,
}

impl Refreshed {
    /// Its line: counts and times only.
    pub fn line(&self, loaded: &Loaded) -> String {
        let ms = |d: Duration| d.as_millis();
        format!(
            "sioul-perf: kept: everything updated in {} ms{}: {} files and {} parts read again, {} stamped in {} ms (calendars {} ms, cards {} ms, notes {} ms, drafts {} ms, mail {} ms, budget, projects and links {} ms, assembled {} ms); notes: {} named{}{}; {} tasks, {} events, {} contacts, {} notes, {} drafts, {} messages",
            ms(self.took),
            if self.whole {
                ", read whole"
            } else if self.restored {
                ", from the copy kept"
            } else {
                ""
            },
            self.files,
            self.pieces,
            self.stamped,
            ms(self.stamping),
            ms(self.calendars),
            ms(self.cards),
            ms(self.notes),
            ms(self.drafts),
            ms(self.mail),
            ms(self.small),
            ms(self.assembled),
            self.notes_named,
            if self.notes_settled > 0 { format!(", {} settled", self.notes_settled) } else { String::new() },
            match self.notes_walk {
                None => String::new(),
                Some(why) if self.notes_look_due => format!(", a walk asked away from the lock ({})", why.word()),
                Some(why) => format!(", walked ({})", why.word()),
            },
            loaded.tasks.len(),
            loaded.events.len(),
            loaded.contacts.len(),
            loaded.vault.as_deref().map_or(0, |v| v.notes.len()),
            loaded.drafts.len(),
            loaded.mail.len()
        )
    }
}

/// The tie index as kept: its parts, the stores it read with their stamps,
/// the reading it was made for, and what was said since.
struct KeptTies {
    sources: Sources,
    stamps: BTreeMap<SourcePart, (Stamps, bool)>,
    parts: Parts,
    gate: Option<(Instant, Arc<crate::porch::Gate>)>,
    /// The reading it was made from: the next update compares with it (`Changed::between`).
    of: Arc<Loaded>,
    built: Arc<Built>,
    /// What was said since it was made, and whether the mail's index or the money was read again.
    told: Told,
    mail: bool,
    money: bool,
}

/// Everything links reach and the tie index, kept and updated (the module's doc).
#[derive(Default)]
pub struct Kept {
    zone: String,
    day: Option<jiff::civil::Date>,
    config: Option<Stamp>,
    config_sure: bool,
    calendars: Vec<Collection>,
    cal: BTreeMap<PathBuf, CalFile>,
    books: Vec<Collection>,
    cards: BTreeMap<PathBuf, CardFile>,
    notes_root: Option<PathBuf>,
    notes: BTreeMap<String, NoteFile>,
    folders: Vec<String>,
    births: Piece<Births>,
    /// Notes read again since the last assembly: their links are resolved again.
    reparsed: BTreeSet<String>,
    /// Each note's links as last resolved, and the paths and aliases they were resolved among.
    resolved: BTreeMap<String, Vec<NoteLink>>,
    resolution: Vec<(String, Vec<String>)>,
    drafts: BTreeMap<PathBuf, DraftFile>,
    /// The mail's roots as configured, each folder by its root and its name there, in the order found.
    mail_roots: String,
    mail_folders: BTreeMap<(PathBuf, String), MailFolder>,
    mail_order: Vec<(PathBuf, String)>,
    mail: Arc<MailIndex>,
    /// The parts of the last reading, made again only when what they are made of changed:
    /// the tasks marked and the events (with what waited to be deleted then, and the persons'
    /// stamp the marks read), the cards, the notes dated and resolved, the drafts.
    made_tasks: Option<(Vec<Task>, Vec<EventRef>)>,
    made_hidden: BTreeSet<PathBuf>,
    made_persons: Option<Stamp>,
    /// The availabilities' mirrors the events were made without (`availability::mirror_places_of`).
    made_mirrors: Vec<(String, String)>,
    made_contacts: Option<Vec<Contact>>,
    made_vault: Option<Arc<Vault>>,
    made_drafts: Option<Vec<Draft>>,
    /// What was read again since the last reading was made, by kind.
    dirty_cal: bool,
    dirty_cards: bool,
    dirty_notes: bool,
    dirty_drafts: bool,
    budget: Piece<Vec<BudgetRef>>,
    projects: Piece<Vec<Project>>,
    local: Piece<LocalLinks>,
    loaded: Option<Arc<Loaded>>,
    ties: Option<KeptTies>,
    /// When every file was last looked at by its stamp.
    looked: Option<Instant>,
    /// Made from the copy kept at the last run, not updated yet (`restore`).
    restored: bool,
    /// A walk of the notes made away from the lock (`check_notes`), for the next update.
    handed: Option<(PathBuf, crate::notes::Walk)>,
    /// The notes read by name since a look away from the lock took what was
    /// known (`notes_look_begins`): its walk is older than they are, so they
    /// are read again by name once it is applied (review 50, R50-1: a phone's
    /// walk handed in late put back a note removed meanwhile and took out one
    /// the exchange had just brought, for an hour). None while no look runs
    /// and no walk waits (closed once a walk handed in is applied and no look
    /// runs, or a look ends with nothing to hand in), or once a walk made here
    /// replaced what it was made against (that walk is then not taken).
    named_since: Option<BTreeSet<String>>,
    /// A look away from the lock under way (`notes_look_begins` to
    /// `notes_looked_away`; one at a time, the window's `notes_checks`): the
    /// names read meanwhile stay noted after a waiting walk is applied, as
    /// that look's own walk will be older than they are (review 52, R52-5).
    looking: bool,
    /// Notes a look away from the lock found only to be read once more (read
    /// within `SURE` of their write, or without a stamp): handed in by name,
    /// not as a walk, and read at the next update.
    settle: BTreeSet<String>,
    /// Notes parsed by another build of Sioul (the copy it kept: `restore`):
    /// read again by name by this one at the first update that looks (not the
    /// one that gives the copy at once; the window asks that one right after
    /// it, `kept_look_due`), a parse that changed may tie a note otherwise.
    /// Review 50, R50-4: marked « not trusted yet » until then, they settled
    /// without a move and waited for an unrelated update. Not noted for a
    /// walk handed in later (`named_since`): review 52, R52-2, a phone read
    /// every note twice under the lock after an install.
    rebuild: BTreeSet<String>,
    /// The notes' last walk made here, its folder and when: handed to the
    /// window's watch when it plans its folders (`notes_walked`), rather than
    /// a second walk of the same folder at start.
    walked: Option<(Instant, PathBuf, Arc<crate::notes::Walk>)>,
    /// The listing that walk was made from (`notes::RawListing`): every file
    /// of the notes folder and each folder's time, for the sharing's first
    /// look (`notes_listing`); a folder told of a change taken out of it.
    listing: Option<(Instant, Arc<crate::notes::RawListing>)>,
    /// The notes are looked at away from the lock (`check_notes`), never by an
    /// update: where stamping them takes seconds (a phone's shared storage).
    /// Elsewhere (a computer's disk: a millisecond or two) an update looks at them itself.
    pub notes_away: bool,
    /// The window's watch answers for the notes (sioul-app's `changes::Disk`:
    /// inotify on every folder of the notes, each listed again when the window
    /// comes back): what another program writes there is named, so a look at
    /// everything does not walk them. Set by the window before each update.
    pub notes_watched: bool,
    /// When the notes folder was last walked whole, here or asked away from
    /// the lock (`NotesWalk`); none at the start of a run. By the wall clock:
    /// `Instant` stops while a phone sleeps (review 50, R50-12, the lesson of
    /// R49-1), and the net is an hour of the day, not of awake time.
    notes_looked: Option<SystemTime>,
    /// The stamps taken by the update under way, and their time.
    stamped: usize,
    stamping: Duration,
    /// Something read or assembled since the copy was last kept (`snapshot_due`), and when it was.
    unsaved: bool,
    saved: Option<Instant>,
}

/// The notes as read, carried across a reading made whole on a phone for a
/// setting alone (`Kept::refresh`; review 50, R50-9): their files, folders
/// and days, their links as resolved, and the looks away from the lock under
/// way with what they hand in. Nothing else is: the rest is read whole.
struct NotesCarried {
    root: Option<PathBuf>,
    notes: BTreeMap<String, NoteFile>,
    folders: Vec<String>,
    births: Piece<Births>,
    resolved: BTreeMap<String, Vec<NoteLink>>,
    resolution: Vec<(String, Vec<String>)>,
    vault: Option<Arc<Vault>>,
    handed: Option<(PathBuf, crate::notes::Walk)>,
    named_since: Option<BTreeSet<String>>,
    settle: BTreeSet<String>,
    rebuild: BTreeSet<String>,
    looked: Option<SystemTime>,
}

impl NotesCarried {
    fn take(kept: &mut Kept) -> NotesCarried {
        NotesCarried {
            root: kept.notes_root.take(),
            notes: std::mem::take(&mut kept.notes),
            folders: std::mem::take(&mut kept.folders),
            births: std::mem::take(&mut kept.births),
            resolved: std::mem::take(&mut kept.resolved),
            resolution: std::mem::take(&mut kept.resolution),
            vault: kept.made_vault.take(),
            handed: kept.handed.take(),
            named_since: kept.named_since.take(),
            settle: std::mem::take(&mut kept.settle),
            rebuild: std::mem::take(&mut kept.rebuild),
            looked: kept.notes_looked.take(),
        }
    }

    fn put(self, kept: &mut Kept) {
        kept.notes_root = self.root;
        kept.notes = self.notes;
        kept.folders = self.folders;
        kept.births = self.births;
        kept.resolved = self.resolved;
        kept.resolution = self.resolution;
        kept.made_vault = self.vault;
        kept.handed = self.handed;
        kept.named_since = self.named_since;
        kept.settle = self.settle;
        kept.rebuild = self.rebuild;
        kept.notes_looked = self.looked;
    }
}

/// A time zone by its name, as compared between updates.
fn zone_name(zone: &jiff::tz::TimeZone) -> String {
    zone.iana_name().map_or_else(|| format!("{zone:?}"), str::to_string)
}

/// The files the books and the budget's lines are made from (`movements::books`' own stamp).
fn money_paths(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join(crate::budget::LEDGER),
        root.join(crate::bank::MANIFEST),
        root.join(crate::contracts::MANIFEST),
        crate::letters::Letters::folder(root).join(crate::letters::MANIFEST),
        crate::movements::Store::path(root),
    ]
}

/// A calendar's file from its text (read now, or kept): its task when its
/// calendar holds tasks (`tasks::read`), its event (`agenda::event_refs`).
fn calendar_file(path: &Path, calendar: &Collection, stamp: Option<Stamp>, sure: bool, text: Option<String>, zone: &jiff::tz::TimeZone) -> CalFile {
    let task = text.as_deref().filter(|_| calendar.holds("VTODO")).and_then(|text| crate::tasks::of_file(path, text, calendar, zone));
    let event = text.as_deref().filter(|text| text.to_ascii_uppercase().contains("BEGIN:VEVENT")).and_then(|text| crate::agenda::event_ref(text, &path.display().to_string(), zone));
    CalFile { stamp, sure, text, task, event }
}

/// A calendar's file read now.
fn calendar_read(path: &Path, calendar: &Collection, stamp: Option<Stamp>, now: SystemTime, zone: &jiff::tz::TimeZone) -> CalFile {
    calendar_file(path, calendar, stamp, stamp.is_some_and(|s| s.sure_at(now)), crate::files::read_to_string(path).ok(), zone)
}

/// An address book's file read now.
fn card_read(path: &Path, book: &Collection, stamp: Stamp, now: SystemTime) -> CardFile {
    let text = crate::files::read_to_string(path).ok();
    let contact = text.as_deref().and_then(|text| crate::contacts::of_text(path, text, book));
    CardFile { sure: stamp.sure_at(now), stamp: Some(stamp), text, contact }
}

/// An item of a calendar or an address book named by a writer: its file
/// when the name is a path, else none (a UID).
fn named_path(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    path.is_absolute().then(|| path.to_path_buf())
}

/// What the reading kept holds in memory (`Kept::weight`), for the window's
/// memory line: the calendars' and address books' files with the bytes of
/// their texts (kept for the next start's copy, beside what was made of
/// them), the notes, the mail's folders and their messages, and how many
/// readings are held at once (`readings`: this one, and the window's and the
/// tie index's own handles to it or to an older one).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Weight {
    pub calendar_files: usize,
    pub calendar_text: usize,
    pub card_files: usize,
    pub card_text: usize,
    pub notes: usize,
    pub mail_folders: usize,
    pub mail_entries: usize,
    /// Handles to the last reading (`Arc::strong_count`), 0 when none is made.
    pub readings: usize,
    /// Whether the tie index holds an older reading than the last one (`KeptTies::of`).
    pub ties_older: bool,
}

impl Kept {
    /// Nothing kept yet: the first update reads everything, unless a copy is restored first.
    /// The notes' walk of `root` made here within `fresh`, if any
    /// (`walked`): what another reader of the same folder takes rather than
    /// walking it again (the window's watch, at start).
    pub fn notes_walked(&self, root: &Path, fresh: Duration) -> Option<Arc<crate::notes::Walk>> {
        self.walked.as_ref().filter(|(at, of, _)| of.as_path() == root && at.elapsed() < fresh).map(|(_, _, walk)| Arc::clone(walk))
    }

    /// What it holds now (`Weight`): counts and the texts' bytes, read under
    /// the caller's lock, nothing read from the disk.
    pub fn weight(&self) -> Weight {
        let text = |t: &Option<String>| t.as_ref().map_or(0, String::len);
        Weight {
            calendar_files: self.cal.len(),
            calendar_text: self.cal.values().map(|f| text(&f.text)).sum(),
            card_files: self.cards.len(),
            card_text: self.cards.values().map(|f| text(&f.text)).sum(),
            notes: self.notes.len(),
            mail_folders: self.mail_folders.len(),
            mail_entries: self.mail_folders.values().map(|f| f.entries.len()).sum(),
            readings: self.loaded.as_ref().map_or(0, Arc::strong_count),
            ties_older: self.ties.as_ref().is_some_and(|t| self.loaded.as_ref().is_some_and(|l| !Arc::ptr_eq(&t.of, l))),
        }
    }

    /// The notes folder's listing at `root` made here within `fresh`
    /// (`RawListing`): what the sharing's first look takes rather than
    /// listing the folder again.
    pub fn notes_listing(&self, root: &Path, fresh: Duration) -> Option<Arc<crate::notes::RawListing>> {
        self.listing.as_ref().filter(|(at, listing)| listing.root.as_path() == root && at.elapsed() < fresh).map(|(_, listing)| Arc::clone(listing))
    }

    /// Folders of the notes told of a change by the window's watch: taken out
    /// of the listing kept (`notes_listing`), so that its readers list them themselves.
    pub fn notes_told(&mut self, dirs: &[PathBuf]) {
        if let Some((_, listing)) = self.listing.as_mut() {
            let listing = Arc::make_mut(listing);
            for dir in dirs {
                listing.forget(dir);
            }
        }
    }

    pub fn new() -> Kept {
        Kept::default()
    }

    /// The reading last made, if any.
    pub fn loaded(&self) -> Option<Arc<Loaded>> {
        self.loaded.clone()
    }

    /// Made from the copy kept at the last run and not updated yet: its next
    /// update gives that reading at once, whatever was said meanwhile.
    pub fn restored(&self) -> bool {
        self.restored
    }

    /// Everything links reach as the files are now, read again only where
    /// `told` and the stamps say something changed; `hidden`, the files
    /// waiting ten seconds to be deleted (their tasks and events left out,
    /// as the window's reading leaves them). Equal to `Loaded::read` with
    /// those left out, but for `read_at`. Right after `restore`, what the
    /// copy kept, no file looked at: the caller looks at everything next
    /// (`Refreshed::restored`).
    pub fn refresh(&mut self, config: &Config, told: &Told, hidden: &BTreeSet<PathBuf>) -> (Arc<Loaded>, Refreshed) {
        // One pass: each folder's list asked of the disk once, not at each file (`files::Pass`).
        let pass = crate::files::Pass::new();
        let began = Instant::now();
        // A look at every file at least each `LOOK_EVERY`, said or not.
        let mut told = told.clone();
        told.all |= self.looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY);
        let told = &told;
        let read_at = SystemTime::now();
        let zone = crate::zone::current();
        let day = crate::zone::now().date();
        // The settings: as their writers say them, and at each look by the file's stamp (a hand edit).
        let config_stamp = Stamp::read(&crate::config::default_path());
        let settings_said = [Kind::Settings, Kind::Accounts, Kind::Agendas, Kind::Language, Kind::Sites].iter().any(|k| told.heard(*k));
        let config_moved = told.all && (config_stamp != self.config || !self.config_sure);
        let restored = std::mem::take(&mut self.restored);
        let whole = (self.loaded.is_none() && !restored) || zone_name(&zone) != self.zone || settings_said || config_moved;
        // Made whole on a phone for a setting alone: the notes as read are carried across.
        let mut notes_carried = false;
        if whole {
            // The tie index too: a setting may change what its stores say (the words, the agendas).
            let (away, watched, looking) = (self.notes_away, self.notes_watched, self.looking);
            // On a phone, walking the notes here holds this lock for seconds (review 50, R50-9: a
            // setting changed on the computer made the phone walk its 3 044 folders under it). No
            // setting changes what a note says, so when only the settings moved the notes are
            // carried across as read, and read again by their names and the net as at any update;
            // their folder changed, they are cleared below. A time zone changes their days, and a
            // first reading has none: read whole.
            let carried = (away && (self.loaded.is_some() || restored) && zone_name(&zone) == self.zone && !self.notes.is_empty()).then(|| NotesCarried::take(self));
            *self = Kept::default();
            self.notes_away = away;
            self.notes_watched = watched;
            // A look under way runs on: it ends here whatever this reading does (`notes_looked_away`).
            self.looking = looking;
            self.zone = zone_name(&zone);
            self.config = config_stamp;
            self.config_sure = config_stamp.is_none_or(|s| s.sure_at(read_at));
            if let Some(carried) = carried {
                carried.put(self);
                notes_carried = true;
            }
        }
        let mut refreshed = Refreshed { whole, restored: restored && !whole, ..Refreshed::default() };
        self.stamped = 0;
        self.stamping = Duration::ZERO;
        let look = |kind: Kind| whole || told.all || told.unnamed(kind);
        let mut step = Instant::now();

        // Calendars: every file by its stamp, or the files named alone.
        let mut cal_named: BTreeSet<PathBuf> = told.names(Kind::Calendars).filter_map(|n| named_path(n)).collect();
        cal_named.extend(told.files.iter().filter(|f| self.calendars.iter().any(|c| f.parent() == Some(c.dir.as_path()))).cloned());
        // UIDs alone, no file named with them (Sioul's writers name both, `vdir::item_ids`): found in what is kept.
        let uids: Vec<&String> = if cal_named.is_empty() { told.names(Kind::Calendars).filter(|n| named_path(n).is_none()).collect() } else { Vec::new() };
        // Said without names, or everything looked at: every file by its stamp.
        let mut cal_look = look(Kind::Calendars);
        // A UID named whose file is not known here: a new item, found by a look.
        for uid in &uids {
            match self.cal.iter().find(|(_, f)| f.task.as_ref().is_some_and(|t| t.uid == **uid) || f.event.as_ref().is_some_and(|e| e.uid == **uid)) {
                Some((path, _)) => {
                    cal_named.insert(path.clone());
                }
                None => cal_look = true,
            }
        }
        let files_before = refreshed.files;
        if cal_look {
            refreshed.files += self.look_calendars(whole, &cal_named, &zone, &pass);
        } else if !cal_named.is_empty() {
            match self.reread_calendars(&cal_named, &zone) {
                Some(read) => refreshed.files += read,
                None => refreshed.files += self.look_calendars(false, &cal_named, &zone, &pass),
            }
        }
        self.dirty_cal |= refreshed.files > files_before;
        refreshed.calendars = step.elapsed();
        step = Instant::now();

        // Address books, the same way.
        let mut card_named: BTreeSet<PathBuf> = told.names(Kind::Contacts).filter_map(|n| named_path(n)).collect();
        card_named.extend(told.files.iter().filter(|f| self.books.iter().any(|b| f.parent() == Some(b.dir.as_path()))).cloned());
        let card_uids = card_named.is_empty() && told.names(Kind::Contacts).any(|n| named_path(n).is_none());
        let files_before = refreshed.files;
        if look(Kind::Contacts) || card_uids {
            refreshed.files += self.look_cards(whole, &card_named, &pass);
        } else if !card_named.is_empty() {
            match self.reread_cards(&card_named) {
                Some(read) => refreshed.files += read,
                None => refreshed.files += self.look_cards(false, &card_named, &pass),
            }
        }
        self.dirty_cards |= refreshed.files > files_before;
        refreshed.cards = step.elapsed();
        step = Instant::now();

        // The notes: the notes named alone; every file by its stamp only for a walk (`NotesWalk`).
        let root = config.notes_root_path();
        if root != self.notes_root {
            self.notes.clear();
            self.folders.clear();
            self.resolved.clear();
            self.resolution.clear();
            self.notes_root = root.clone();
            self.notes_looked = None;
            // A walk made away from the lock of the folder before is never taken, nor its names.
            self.named_since = None;
            self.settle.clear();
            self.rebuild.clear();
            self.dirty_notes = true;
        }
        let files_before = refreshed.files;
        if let Some(root) = root.as_deref() {
            let mut named: BTreeSet<String> = told.names(Kind::Notes).cloned().collect();
            named.extend(told.files.iter().filter_map(|f| f.strip_prefix(root).ok()).map(|rel| rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")));
            refreshed.notes_named = named.len();
            // Another build's notes, read again by this one beside those named; not at the update
            // that gives the copy kept at once, which looks at nothing (`restore`). Read to parse
            // them again, not because they changed: their disk is no newer than a walk under way,
            // and what changes after it is named by its writer or the watch, so they are not read
            // again after that walk (`named_since`; review 52, R52-2).
            let rebuild: BTreeSet<String> = if refreshed.restored { BTreeSet::new() } else { std::mem::take(&mut self.rebuild).into_iter().filter(|relative| !named.contains(relative)).collect() };
            let handed = self.handed.take().filter(|(of, _)| of.as_path() == root).map(|(_, walk)| walk);
            let empty = self.notes.is_empty() && self.folders.is_empty() && handed.is_none();
            let walk = if whole && !notes_carried { Some(NotesWalk::First) } else { self.notes_walk_due(told, read_at) }.or(empty.then_some(NotesWalk::Empty));
            let here = (whole && !notes_carried) || empty || (!self.notes_away && walk.is_some());
            if walk.is_some() && (here || self.notes_away) {
                // Walked now, or asked now away from the lock: the net counts from here.
                self.notes_looked = Some(read_at);
                refreshed.notes_walk = walk;
            }
            if here {
                // The first reading, an empty folder, or a look where stamping the notes is quick: walked here.
                let began = Instant::now();
                // One listing of the folder, the notes' walk made from it, both kept a moment for
                // the folder's other readers (the window's watch, the sharing's first look).
                let listing = crate::notes::RawListing::walk(root);
                let walked = listing.walk_of_notes().unwrap_or_else(|| Vault::walk(root));
                self.stamped += walked.files.len() + walked.folders.len();
                self.stamping += began.elapsed();
                self.walked = Some((Instant::now(), root.to_path_buf(), Arc::new(walked.clone())));
                self.listing = Some((Instant::now(), Arc::new(listing)));
                let forced: BTreeSet<String> = named.union(&rebuild).cloned().collect();
                refreshed.files += self.apply_walk(walked, whole, &forced);
                // Newer than a walk running away from the lock: that one is not taken (`notes_looked_away`).
                self.named_since = None;
            } else if let Some(walked) = handed {
                // Walked away from the lock: only what moved is read. The walk is older than the
                // notes read by name since it began, and than this update's: those are read
                // again after it, as they are now (made, changed or gone, their folders with them).
                refreshed.files += self.apply_walk(walked, false, &rebuild);
                let mut again = named;
                again.extend(self.named_since.iter().flatten().cloned());
                refreshed.files += self.reread_notes(root, &again, true);
                // Read again as they are now: with no look under way nothing more will be handed
                // in against them, and they stop being noted (review 52, R52-5: the set grew with
                // every name read until the next look). A look under way keeps them: its walk is older.
                if !self.looking {
                    self.named_since = None;
                }
            } else {
                refreshed.files += self.reread_notes(root, &named, true);
                refreshed.files += self.reread_notes(root, &rebuild, false);
            }
            // Read within `SURE` of their write and trusted from now on: read once more by name,
            // as a walk would read them, now that walks come once an hour (review 50, R50-6: a
            // write by another program within two seconds of Sioul's, which the watch takes for
            // Sioul's own, waited for the net). No look at the disk to find them: what is kept.
            if !refreshed.restored {
                let due: Vec<String> = self.notes.iter().filter(|(_, file)| !file.sure && file.stamp.is_some_and(|stamp| stamp.sure_at(read_at))).map(|(relative, _)| relative.clone()).collect();
                self.settle.extend(due);
            }
            // Handed in by name, to be read once more (`settle`), but those this update read
            // already; not at the update that gives the copy kept at once, which looks at nothing.
            if !refreshed.restored && !self.settle.is_empty() {
                let settle: BTreeSet<String> = std::mem::take(&mut self.settle).into_iter().filter(|relative| !self.reparsed.contains(relative)).collect();
                refreshed.notes_settled += self.reread_notes(root, &settle, false);
            }
            // A walk of the notes asked where they are looked at away from every lock (`check_notes`).
            refreshed.notes_look_due = !here && self.notes_away && walk.is_some();
            if self.births.refresh(&[Births::path()], whole && !notes_carried, Births::read) {
                refreshed.pieces += 1;
                self.unsaved = true;
                self.dirty_notes = true;
            }
        }
        self.dirty_notes |= refreshed.files > files_before || refreshed.notes_settled > 0;
        refreshed.notes = step.elapsed();
        step = Instant::now();

        // Drafts: one folder, looked at whenever they are said.
        if whole || told.any(Kind::Drafts) || told.files.iter().any(|f| f.parent() == Some(Draft::folder().as_path())) {
            let read = self.look_drafts(whole);
            self.dirty_drafts |= read > 0;
            refreshed.files += read;
        }
        refreshed.drafts = step.elapsed();
        step = Instant::now();

        // The mail: each folder by the times of its `cur` and `new`, when mail or an account is said.
        let roots = crate::mailindex::MailIndex::roots_of(config);
        let roots_said = format!("{roots:?}");
        if whole || told.any(Kind::Mail) || roots_said != self.mail_roots {
            let forced = whole || roots_said != self.mail_roots;
            self.mail_roots = roots_said;
            refreshed.files += self.look_mail(&roots, forced, &pass);
        }
        refreshed.mail = step.elapsed();
        step = Instant::now();

        // The budget's lines, the projects, `links.toml`: a few stamps, looked at every time,
        // read again when they moved or their writers said so (a look at everything is these stamps).
        let records = config.records_root();
        // Files under the records' folder, none without one.
        fn under(records: Option<&Path>, of: impl Fn(&Path) -> Vec<PathBuf>) -> Vec<PathBuf> {
            records.map(of).unwrap_or_default()
        }
        let day_moved = self.day != Some(day);
        self.day = Some(day);
        if self.budget.refresh(&under(records.as_deref(), money_paths), whole || day_moved || told.heard(Kind::Money), || crate::links::budget_refs(records.as_deref(), config)) {
            refreshed.pieces += 1;
        }
        if self.projects.refresh(&under(records.as_deref(), |r: &Path| vec![r.join(crate::projects::FILE), r.join(crate::projects::OLD_FILE)]), whole || told.heard(Kind::Projects), || {
            records.as_deref().and_then(|r| crate::projects::ProjectStore::load(r).ok()).map(|s| s.projects).unwrap_or_default()
        }) {
            refreshed.pieces += 1;
        }
        if self.local.refresh(&[LocalLinks::default_path()], whole || told.heard(Kind::Links), || LocalLinks::load(&LocalLinks::default_path())) {
            refreshed.pieces += 1;
        }
        if let Some(ties) = self.ties.as_mut() {
            ties.told.add(told);
            ties.money |= day_moved;
        }
        refreshed.small = step.elapsed();
        step = Instant::now();

        let loaded = Arc::new(self.assemble(config, hidden, read_at));
        self.loaded = Some(Arc::clone(&loaded));
        if told.all || whole {
            self.looked = Some(began);
        }
        self.unsaved |= refreshed.files > 0 || refreshed.notes_settled > 0 || whole;
        refreshed.assembled = step.elapsed();
        refreshed.stamped = self.stamped;
        refreshed.stamping = self.stamping;
        refreshed.took = began.elapsed();
        (loaded, refreshed)
    }

    /// Why the notes folder is to be walked whole at this update, if it is
    /// (`NotesWalk`): said changed without names; the net, from the last walk
    /// (`NOTES_LOOK_EVERY` where the watch answers for the notes or on a
    /// phone, else `LOOK_EVERY`), the first look of a run included; a look at
    /// everything on a computer whose notes no watch answers for. Never at a
    /// look at everything otherwise: the notes named are the ones read.
    /// `now` by the wall clock; a clock set back by `every` or more counts as
    /// `every` gone by (a walk then, once), a smaller step back as nothing.
    fn notes_walk_due(&self, told: &Told, now: SystemTime) -> Option<NotesWalk> {
        if told.unnamed(Kind::Notes) {
            return Some(NotesWalk::Unnamed);
        }
        let every = if self.notes_watched || self.notes_away { NOTES_LOOK_EVERY } else { LOOK_EVERY };
        match self.notes_looked {
            None => return Some(NotesWalk::First),
            Some(at) if now.duration_since(at).unwrap_or_else(|back| back.duration()) >= every => return Some(NotesWalk::Net),
            Some(_) => {}
        }
        (told.all && !self.notes_watched && !self.notes_away).then_some(NotesWalk::Everything)
    }

    /// Every calendar's files looked at by their stamps; those that moved,
    /// could not be trusted, are `named`, or all when `forced` or the
    /// calendars themselves changed, read again. How many were read.
    fn look_calendars(&mut self, forced: bool, named: &BTreeSet<PathBuf>, zone: &jiff::tz::TimeZone, pass: &crate::files::Pass) -> usize {
        let began = Instant::now();
        let mut reading = Duration::ZERO;
        let calendars = crate::vdir::collections_in(crate::vdir::Kind::Calendars, pass);
        let all = forced || calendars != self.calendars;
        let now = SystemTime::now();
        let mut next = BTreeMap::new();
        let mut read = 0;
        for calendar in &calendars {
            for (path, meta) in calendar.items_with_metadata_in(pass) {
                self.stamped += 1;
                let stamp = Stamp::of(&path, &meta);
                let file = match self.cal.remove(&path) {
                    Some(file) if !all && file.sure && file.stamp == Some(stamp) && !named.contains(&path) => file,
                    _ => {
                        read += 1;
                        let at = Instant::now();
                        let file = calendar_read(&path, calendar, Some(stamp), now, zone);
                        reading += at.elapsed();
                        file
                    }
                };
                next.insert(path, file);
            }
        }
        // A file gone is a change too.
        read += self.cal.len().min(1);
        self.cal = next;
        self.calendars = calendars;
        self.stamping += began.elapsed().saturating_sub(reading);
        read
    }

    /// The calendars' files `named` read again alone; none when one is in no
    /// calendar known here (a look finds where it goes).
    fn reread_calendars(&mut self, named: &BTreeSet<PathBuf>, zone: &jiff::tz::TimeZone) -> Option<usize> {
        let now = SystemTime::now();
        let mut read = 0;
        for path in named {
            let calendar = self.calendars.iter().find(|c| path.parent() == Some(c.dir.as_path()))?.clone();
            if path.extension().is_none_or(|x| x != calendar.kind.extension()) {
                continue;
            }
            read += 1;
            match crate::files::metadata(path) {
                Ok(meta) => {
                    let file = calendar_read(path, &calendar, Some(Stamp::of(path, &meta)), now, zone);
                    self.cal.insert(path.clone(), file);
                }
                Err(_) => {
                    self.cal.remove(path);
                }
            }
        }
        Some(read)
    }

    /// Every address book's files looked at by their stamps (`look_calendars`).
    fn look_cards(&mut self, forced: bool, named: &BTreeSet<PathBuf>, pass: &crate::files::Pass) -> usize {
        let began = Instant::now();
        let mut reading = Duration::ZERO;
        let books = crate::vdir::collections_in(crate::vdir::Kind::Contacts, pass);
        let all = forced || books != self.books;
        let now = SystemTime::now();
        let mut next = BTreeMap::new();
        let mut read = 0;
        for book in &books {
            for (path, meta) in book.items_with_metadata_in(pass) {
                self.stamped += 1;
                let stamp = Stamp::of(&path, &meta);
                let file = match self.cards.remove(&path) {
                    Some(file) if !all && file.sure && file.stamp == Some(stamp) && !named.contains(&path) => file,
                    _ => {
                        read += 1;
                        let at = Instant::now();
                        let file = card_read(&path, book, stamp, now);
                        reading += at.elapsed();
                        file
                    }
                };
                next.insert(path, file);
            }
        }
        read += self.cards.len().min(1);
        self.cards = next;
        self.books = books;
        self.stamping += began.elapsed().saturating_sub(reading);
        read
    }

    /// The address books' files `named` read again alone (`reread_calendars`).
    fn reread_cards(&mut self, named: &BTreeSet<PathBuf>) -> Option<usize> {
        let now = SystemTime::now();
        let mut read = 0;
        for path in named {
            let book = self.books.iter().find(|b| path.parent() == Some(b.dir.as_path()))?.clone();
            if path.extension().is_none_or(|x| x != book.kind.extension()) {
                continue;
            }
            read += 1;
            match crate::files::metadata(path) {
                Ok(meta) => {
                    let file = card_read(path, &book, Stamp::of(path, &meta), now);
                    self.cards.insert(path.clone(), file);
                }
                Err(_) => {
                    self.cards.remove(path);
                }
            }
        }
        Some(read)
    }

    /// The notes `named` read again alone, each by one look at its file: a
    /// note made is added with the folders above it, a note gone taken out;
    /// a folder named (`notes::folder_named`) by one look at it (`reread_folder`).
    /// `noted`: read because something changed them, so read again after a
    /// walk handed in later, which is older (`named_since`); not those read
    /// only to be parsed again or trusted (`rebuild`, `settle`).
    fn reread_notes(&mut self, root: &Path, named: &BTreeSet<String>, noted: bool) -> usize {
        let now = SystemTime::now();
        let mut read = 0;
        for relative in named {
            read += 1;
            // A folder named (`notes::folder_named`): one look, never a walk (review 52, R52-1, R52-4).
            if let Some(folder) = relative.strip_suffix('/') {
                self.reread_folder(root, folder);
                if let Some(since) = self.named_since.as_mut().filter(|_| noted) {
                    since.insert(relative.clone());
                }
                continue;
            }
            match Listed::at(root, relative) {
                Some(listed) => {
                    let stamp = listed.metadata.as_ref().map(|m| Stamp::of(&listed.path, m));
                    // The folders above a note made: `Vault::folders` holds every one.
                    let parts: Vec<&str> = relative.split('/').collect();
                    let mut above = String::new();
                    for part in &parts[..parts.len().saturating_sub(1)] {
                        above = if above.is_empty() { (*part).to_string() } else { format!("{above}/{part}") };
                        if !self.folders.contains(&above) {
                            self.folders.push(above.clone());
                        }
                    }
                    self.notes.insert(relative.clone(), NoteFile::read(&listed, stamp, now));
                }
                None => {
                    self.notes.remove(relative);
                    // The folders above a note gone that are gone too (the exchange takes out the
                    // folders it emptied): out of `Vault::folders`, one look each, nearest first.
                    let parts: Vec<&str> = relative.split('/').collect();
                    for depth in (1..parts.len()).rev() {
                        let folder = parts[..depth].join("/");
                        if !self.folders.contains(&folder) || crate::files::metadata(&root.join(&folder)).is_ok_and(|m| m.present_dir()) {
                            break;
                        }
                        self.folders.retain(|f| *f != folder);
                    }
                }
            }
            self.reparsed.insert(relative.clone());
            // Read after a look away from the lock began: read again once its walk is applied.
            if let Some(since) = self.named_since.as_mut().filter(|_| noted) {
                since.insert(relative.clone());
            }
        }
        read
    }

    /// A folder of the notes named by its writer or the window's watch
    /// (`notes::folder_named`), looked at once: there, it joins the notes'
    /// folders with every folder above it; gone (or not one the walk lists:
    /// hidden, a tools' own, a link), it leaves them with every folder and
    /// note below it. An empty folder made, removed or carried along in a
    /// rename is known so without a walk of the notes.
    fn reread_folder(&mut self, root: &Path, folder: &str) {
        // As the walk sees it: a folder, not a link to one (`Vault::walk`).
        self.reread_folder_with(root, folder, |path| crate::files::symlink_metadata(path).map(|m| m.file_type().present_dir()));
    }

    /// `reread_folder` with its one look given: `stat` says whether the path is a folder, or why
    /// it could not be looked at. Gone only when it is not there (`NotFound`, a file above it) or
    /// not a folder; looked at in vain for another reason (a passing error of a phone's shared
    /// storage, a sealed store closed), its folder and its notes stay as they are and its name
    /// is read again at the next update (`settle`), as the watch keeps a folder that will not
    /// list while it is there (review 54, R54-1: a whole subtree out of the reading for an hour).
    fn reread_folder_with(&mut self, root: &Path, folder: &str, stat: impl Fn(&Path) -> std::io::Result<bool>) {
        let parts: Vec<&str> = folder.split('/').collect();
        let listed = !parts.iter().any(|part| part.is_empty() || crate::notes::skipped_name(part)) && !crate::notes::in_own_folders(&crate::notes::own_folders_beneath(root), &parts.iter().fold(root.to_path_buf(), |path, part| path.join(part)));
        let there = if listed {
            match stat(&parts.iter().fold(root.to_path_buf(), |path, part| path.join(part))) {
                Ok(dir) => dir,
                Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => false,
                Err(_) => {
                    self.settle.insert(crate::notes::folder_named(folder));
                    return;
                }
            }
        } else {
            false
        };
        if there {
            let mut above = String::new();
            for part in &parts {
                above = if above.is_empty() { (*part).to_string() } else { format!("{above}/{part}") };
                if !self.folders.contains(&above) {
                    self.folders.push(above.clone());
                }
            }
        } else {
            let below = format!("{folder}/");
            self.folders.retain(|kept| kept != folder && !kept.starts_with(&below));
            self.notes.retain(|relative, _| !relative.starts_with(&below));
        }
    }

    /// A walk of the notes (`Vault::walk`, made here or away from the lock):
    /// each file by its stamp, those that moved, could not be trusted, are
    /// `named`, or all when `forced`, read again.
    fn apply_walk(&mut self, walked: crate::notes::Walk, forced: bool, named: &BTreeSet<String>) -> usize {
        let now = SystemTime::now();
        let mut next = BTreeMap::new();
        let mut read = 0;
        for listed in walked.files {
            let stamp = listed.metadata.as_ref().map(|m| Stamp::of(&listed.path, m));
            let file = match self.notes.remove(&listed.relative) {
                Some(file) if !forced && file.sure && file.stamp == stamp && stamp.is_some() && !named.contains(&listed.relative) => file,
                _ => {
                    read += 1;
                    self.reparsed.insert(listed.relative.clone());
                    NoteFile::read(&listed, stamp, now)
                }
            };
            next.insert(listed.relative, file);
        }
        read += self.notes.len().min(1);
        self.notes = next;
        self.folders = walked.folders;
        read
    }

    /// What is known of the notes, for a look made away from the lock
    /// (`check_notes`): their root, each file's stamp and whether it can be
    /// trusted, the folders. None without a notes folder.
    pub fn notes_known(&self) -> Option<NotesKnown> {
        let root = self.notes_root.clone()?;
        Some(NotesKnown { root, files: self.notes.iter().map(|(relative, f)| (relative.clone(), (f.stamp, f.sure))).collect(), folders: self.folders.clone() })
    }

    /// What is known of the notes, taken by a look away from the lock
    /// (`check_notes`) as it begins: from now on the notes read by name are
    /// noted (`named_since`), to be read again after its walk, which they are
    /// newer than. A walk still waiting keeps the names noted since the look
    /// it came from: they are newer than that one too.
    pub fn notes_look_begins(&mut self) -> Option<NotesKnown> {
        let known = self.notes_known()?;
        if self.handed.is_none() || self.named_since.is_none() {
            self.named_since = Some(BTreeSet::new());
        }
        self.looking = true;
        Some(known)
    }

    /// A look away from the lock ended (`check_notes`): its walk, when
    /// something moved, handed in for the next update, unless the notes of
    /// `root` were walked here since it began (a reading made whole, an
    /// empty folder: newer than it) or `root` is no longer the notes' folder;
    /// the notes found only to be read once more (`settle`), handed in by name.
    /// Nothing moved: a walk still waiting from an earlier look is dropped.
    pub fn notes_looked_away(&mut self, root: PathBuf, walk: Option<crate::notes::Walk>, settle: BTreeSet<String>) {
        self.looking = false;
        if self.notes_root.as_deref() != Some(root.as_path()) {
            return;
        }
        self.settle.extend(settle);
        match walk {
            Some(walk) if self.named_since.is_some() => self.handed = Some((root, walk)),
            // Nothing moved against what was known as this look began, which lacked the moves of
            // a walk still waiting: those are no longer on the disk (a file made and removed since,
            // named by nobody), and that walk would bring it back until the next one, an hour
            // later (review 52, R52-6). Dropped; nothing will be handed in: names stop being noted.
            None => {
                self.handed = None;
                self.named_since = None;
            }
            // A walk made here since it began is newer: this one is not taken.
            Some(_) => {}
        }
    }

    /// The drafts' folder looked at: each file by its stamp.
    fn look_drafts(&mut self, forced: bool) -> usize {
        let now = SystemTime::now();
        let mut next = BTreeMap::new();
        let mut read = 0;
        for (path, meta) in Draft::listed() {
            self.stamped += 1;
            let stamp = Stamp::of(&path, &meta);
            let file = match self.drafts.remove(&path) {
                Some(file) if !forced && file.sure && file.stamp == Some(stamp) => file,
                _ => {
                    read += 1;
                    DraftFile { sure: stamp.sure_at(now), stamp: Some(stamp), modified: meta.modified().ok(), draft: Draft::load(&path) }
                }
            };
            next.insert(path, file);
        }
        read += self.drafts.len().min(1);
        self.drafts = next;
        read
    }

    /// Every mail folder of `roots` looked at by the stamps of its `cur` and
    /// `new`; those that moved, could not be trusted, or all when `forced`,
    /// read again (`mailindex::Entry::of_folder`), and the index made again
    /// of every folder's messages when one changed. How many folders were read.
    fn look_mail(&mut self, roots: &[crate::mailindex::Root], forced: bool, pass: &crate::files::Pass) -> usize {
        let began = Instant::now();
        let mut reading = Duration::ZERO;
        let now = SystemTime::now();
        let mut next = BTreeMap::new();
        let mut order = Vec::new();
        let mut read = 0;
        for root in roots {
            for local in crate::mailcache::folders_in(&root.path, pass) {
                let dir = if local.is_empty() { root.path.clone() } else { root.path.join(&local) };
                let stamps: Stamps = [dir.join("cur"), dir.join("new")].into_iter().map(|d| {
                    let stamp = pass.metadata(&d).ok().map(|m| Stamp::of(&d, &m));
                    (d, stamp)
                }).collect();
                let key = (root.path.clone(), local.clone());
                let folder = match self.mail_folders.remove(&key) {
                    Some(folder) if !forced && folder.sure && folder.stamps == stamps => folder,
                    _ => {
                        read += 1;
                        let sure = all_sure(&stamps, now);
                        let at = Instant::now();
                        let entries = crate::mailindex::Entry::of_folder(root, &local);
                        reading += at.elapsed();
                        MailFolder { stamps, sure, entries }
                    }
                };
                self.stamped += 2;
                order.push(key.clone());
                next.insert(key, folder);
            }
        }
        self.stamping += began.elapsed().saturating_sub(reading);
        let changed = read > 0 || !self.mail_folders.is_empty() || order != self.mail_order;
        self.mail_folders = next;
        self.mail_order = order;
        if changed {
            self.mail = Arc::new(MailIndex::of_entries(self.mail_order.iter().filter_map(|key| self.mail_folders.get(key)).flat_map(|folder| folder.entries.iter())));
            if let Some(ties) = self.ties.as_mut() {
                ties.mail = true;
            }
            self.unsaved = true;
        }
        read
    }

    /// The reading made of what is kept, in the order `Loaded::read` gives:
    /// each part made again only when what it is made of changed since the
    /// last reading (`dirty_*`, what waits to be deleted, the persons' stamp
    /// the tasks' marks read), else taken as it was; the notes and the mail
    /// shared with the last reading (`Arc`), the rest copied.
    fn assemble(&mut self, config: &Config, hidden: &BTreeSet<PathBuf>, read_at: SystemTime) -> Loaded {
        // Tasks and events: calendar by calendar, each one's files in their order (`vdir::Collection::items`).
        let persons = Stamp::read(&crate::persons::Persons::default_path());
        // Never the busy blocks of an availability's mirror among the events (`agenda::event_refs`).
        let mirrors = crate::availability::mirror_places_of(config);
        if self.made_tasks.is_none() || self.dirty_cal || *hidden != self.made_hidden || persons != self.made_persons || mirrors != self.made_mirrors {
            let (mut tasks, mut events) = (Vec::new(), Vec::new());
            for calendar in &self.calendars {
                let holds_tasks = calendar.holds("VTODO");
                let mirror = mirrors.iter().any(|(account, id)| calendar.account == *account && calendar.id == *id);
                for (path, file) in self.cal.range(calendar.dir.clone()..).take_while(|(path, _)| path.starts_with(&calendar.dir)) {
                    if path.parent() != Some(calendar.dir.as_path()) {
                        continue;
                    }
                    if holds_tasks && let Some(task) = &file.task {
                        tasks.push(task.clone());
                    }
                    if let Some(event) = file.event.as_ref().filter(|_| !mirror) {
                        events.push(event.clone());
                    }
                }
            }
            // Marked as the whole list says, then what waits to be deleted left out (as `work::read_loaded`).
            crate::tasks::mark_all_of(&mut tasks, &self.calendars, &crate::files::Pass::new());
            tasks.retain(|t| !hidden.contains(Path::new(&t.key)));
            events.retain(|e| !hidden.contains(Path::new(&e.key)));
            self.made_tasks = Some((tasks, events));
            self.made_hidden = hidden.clone();
            self.made_persons = persons;
            self.made_mirrors = mirrors;
            self.dirty_cal = false;
        }

        if self.made_contacts.is_none() || self.dirty_cards {
            let mut contacts = Vec::new();
            for book in &self.books {
                for (path, file) in self.cards.range(book.dir.clone()..).take_while(|(path, _)| path.starts_with(&book.dir)) {
                    if path.parent() == Some(book.dir.as_path())
                        && let Some(contact) = &file.contact
                    {
                        contacts.push(contact.clone());
                    }
                }
            }
            crate::contacts::sort_by_name(&mut contacts);
            self.made_contacts = Some(contacts);
            self.dirty_cards = false;
        }

        if self.notes_root.is_none() {
            self.made_vault = None;
        } else if self.made_vault.is_none() || self.dirty_notes {
            let root = self.notes_root.clone();
            let vault = root.map(|root| Arc::new(self.vault_of(&root)));
            self.made_vault = vault;
            self.dirty_notes = false;
        }
        self.reparsed.clear();

        if self.made_drafts.is_none() || self.dirty_drafts {
            self.made_drafts = Some(Draft::in_order(self.drafts.iter().filter_map(|(path, file)| Some((file.modified?, path.clone(), file.draft.clone()?))).collect()));
            self.dirty_drafts = false;
        }

        let (tasks, mut events) = self.made_tasks.clone().unwrap_or_default();
        // The person's own needs for each event, from their file as it is now (review 27 R27-8).
        crate::own_time::fill_own_needs(&mut events);
        // A meeting's place, from the person's own store too, as it is now.
        crate::meeting_lines::fill_place_cards(&mut events);
        let me = crate::persons::Persons::load(&crate::persons::Persons::default_path()).me;
        Loaded {
            tasks,
            events,
            contacts: self.made_contacts.clone().unwrap_or_default(),
            vault: self.made_vault.clone(),
            places: config.places(),
            drafts: self.made_drafts.clone().unwrap_or_default(),
            mail: Arc::clone(&self.mail),
            projects: self.projects.value.clone(),
            budget: self.budget.value.clone(),
            local: self.local.value.clone(),
            sites: crate::sites::sites(config),
            read_at: Some(read_at),
            // The person's places for « @ » (`capture::places_of`), read with the rest off the window's thread.
            my_places: crate::capture::places_of(&me),
            my_place_ids: crate::capture::label_ids(&me),
            days_folder: crate::days::folder_of(config.days_folder.as_deref().unwrap_or_default()).to_string_lossy().replace('\\', "/"),
        }
    }

    /// The notes as kept, dated and their links resolved (`Vault::open`'s
    /// reading): a note not read again keeps the links it was resolved to
    /// while the notes' paths and aliases stay.
    fn vault_of(&mut self, root: &Path) -> Vault {
        let notes: Vec<Note> = self.notes.values().filter_map(|file| Some(crate::notes::dated_at(file.parsed.clone()?, file.modified, file.born, root, &self.births.value))).collect();
        let mut vault = Vault::unresolved(root, notes, self.folders.clone());
        // Links are resolved among the notes' paths and aliases alone: while those stay, a note not read again keeps its own.
        let resolution: Vec<(String, Vec<String>)> = vault.notes.iter().map(|n| (n.path.clone(), n.aliases.clone())).collect();
        let same = resolution == self.resolution;
        let links: Vec<Vec<NoteLink>> = vault
            .notes
            .iter()
            .map(|note| match self.resolved.get(&note.path) {
                Some(links) if same && !self.reparsed.contains(&note.path) => links.clone(),
                _ => vault.resolved_links(note),
            })
            .collect();
        for (note, links) in vault.notes.iter_mut().zip(links) {
            note.links = links;
        }
        self.resolved = vault.notes.iter().map(|n| (n.path.clone(), n.links.clone())).collect();
        self.resolution = resolution;
        vault
    }

    /// The copy of what is kept, for the next run (`snapshot_path`): due when
    /// something was read since the last copy, at most once in `SAVE_EVERY`
    /// (and at once the first time). Its bytes, written by the caller off any
    /// lock (`save_snapshot`); none when not due.
    pub fn snapshot_due(&mut self) -> Option<Vec<u8>> {
        self.snapshot_due_at(Instant::now(), false)
    }

    /// The same at once, whenever the last copy was made, when something was
    /// read since: Sioul put away (Android may end it then) or closing.
    pub fn snapshot_now(&mut self) -> Option<Vec<u8>> {
        self.snapshot_due_at(Instant::now(), true)
    }

    /// `snapshot_due` at `now`; `at_once`, whenever the last copy was made (`snapshot_now`).
    pub fn snapshot_due_at(&mut self, now: Instant, at_once: bool) -> Option<Vec<u8>> {
        if !self.unsaved || self.loaded.is_none() || (!at_once && self.saved.is_some_and(|at| now.saturating_duration_since(at) < SAVE_EVERY)) {
            return None;
        }
        let bytes = self.snapshot()?;
        self.unsaved = false;
        self.saved = Some(now);
        Some(bytes)
    }

    /// What is kept, as the copy a next run starts from (`Snapshot`): the
    /// files' stamps and texts (calendars, address books), the notes as read,
    /// the drafts, the mail folders' messages. Never the tie index nor the
    /// stores it reads beside (persons, papers, health), which stay where
    /// they are sealed.
    pub fn snapshot(&self) -> Option<Vec<u8>> {
        let saved = |stamp: &Option<Stamp>| stamp.map(SavedStamp::from);
        let snapshot = Snapshot {
            format: SNAPSHOT_FORMAT,
            version: env!("CARGO_PKG_VERSION").to_string(),
            zone: self.zone.clone(),
            config: saved(&self.config),
            calendars: self.calendars.iter().map(SavedCollection::from).collect(),
            cal: self.cal.iter().map(|(path, f)| SavedFile { path: path.clone(), stamp: saved(&f.stamp), sure: f.sure, text: f.text.clone() }).collect(),
            books: self.books.iter().map(SavedCollection::from).collect(),
            cards: self.cards.iter().map(|(path, f)| SavedFile { path: path.clone(), stamp: saved(&f.stamp), sure: f.sure, text: f.text.clone() }).collect(),
            notes_root: self.notes_root.clone(),
            notes: self
                .notes
                .iter()
                .map(|(relative, f)| SavedNote { relative: relative.clone(), path: f.path.clone(), name: f.name.clone(), kind: f.kind, modified: f.modified, born: f.born, stamp: saved(&f.stamp), sure: f.sure, parsed: f.parsed.clone() })
                .collect(),
            folders: self.folders.clone(),
            vault: self.made_vault.as_deref().cloned(),
            resolution: self.resolution.clone(),
            births: self.births.value.clone(),
            births_stamps: self.births.stamps.iter().map(|(p, s)| (p.clone(), saved(s))).collect(),
            drafts: self.drafts.iter().map(|(path, f)| SavedDraft { path: path.clone(), stamp: saved(&f.stamp), sure: f.sure, modified: f.modified, draft: f.draft.clone() }).collect(),
            mail_roots: self.mail_roots.clone(),
            mail: self
                .mail_order
                .iter()
                .filter_map(|key| {
                    let folder = self.mail_folders.get(key)?;
                    Some(SavedFolder { root: key.0.clone(), local: key.1.clone(), stamps: folder.stamps.iter().map(|(p, s)| (p.clone(), saved(s))).collect(), sure: folder.sure, entries: folder.entries.clone() })
                })
                .collect(),
        };
        serde_json::to_vec(&snapshot).ok()
    }

    /// What a copy kept by an earlier run holds (`snapshot`), ready to give
    /// its reading at once (`refresh`, then a look at every file's stamp):
    /// none when it is of another format, or does not read. One kept by
    /// another build of Sioul is read, what it parsed (the notes, the mail)
    /// marked to be read again at the look that follows.
    /// Its calendars' and cards' texts are read as at a full read; nothing
    /// is looked at on the disk.
    pub fn restore(bytes: &[u8]) -> Option<Kept> {
        let snapshot: Snapshot = serde_json::from_slice(bytes).ok()?;
        if snapshot.format != SNAPSHOT_FORMAT {
            return None;
        }
        // Kept by another build: its reading still comes at once, and the notes and the mail
        // folders it parsed are read again by the look that follows (the calendars' and the
        // cards' texts are parsed here, by this build).
        let other_build = snapshot.version != env!("CARGO_PKG_VERSION");
        let zone = crate::zone::current();
        if zone_name(&zone) != snapshot.zone {
            return None;
        }
        let calendars: Vec<Collection> = snapshot.calendars.into_iter().map(Collection::from).collect();
        let books: Vec<Collection> = snapshot.books.into_iter().map(Collection::from).collect();
        let mut kept = Kept { zone: snapshot.zone, config: snapshot.config.map(Stamp::from), config_sure: true, ..Kept::default() };
        for file in snapshot.cal {
            // Its calendar as kept: a file of a calendar no longer kept is left for the look.
            let Some(calendar) = calendars.iter().find(|c| file.path.parent() == Some(c.dir.as_path())) else { continue };
            let read = calendar_file(&file.path, calendar, file.stamp.map(Stamp::from), file.sure, file.text, &zone);
            kept.cal.insert(file.path, read);
        }
        for file in snapshot.cards {
            let Some(book) = books.iter().find(|b| file.path.parent() == Some(b.dir.as_path())) else { continue };
            let contact = file.text.as_deref().and_then(|text| crate::contacts::of_text(&file.path, text, book));
            kept.cards.insert(file.path, CardFile { stamp: file.stamp.map(Stamp::from), sure: file.sure, text: file.text, contact });
        }
        kept.calendars = calendars;
        kept.books = books;
        kept.notes_root = snapshot.notes_root;
        for note in snapshot.notes {
            if other_build {
                kept.reparsed.insert(note.relative.clone());
                // Read again by name by this build at the update that follows (`rebuild`), its stamp
                // as trusted as it was: not « read too soon », which settles without a move.
                kept.rebuild.insert(note.relative.clone());
            }
            kept.notes.insert(note.relative, NoteFile { path: note.path, name: note.name, kind: note.kind, modified: note.modified, born: note.born, stamp: note.stamp.map(Stamp::from), sure: note.sure, parsed: note.parsed });
        }
        kept.folders = snapshot.folders;
        // The notes as the last run made them, its links resolved: nothing resolved again at the start.
        // Another build's: made again from the notes as parsed, and resolved again.
        match snapshot.vault.filter(|_| !other_build) {
            Some(vault) => {
                kept.resolved = vault.notes.iter().map(|n| (n.path.clone(), n.links.clone())).collect();
                kept.resolution = snapshot.resolution;
                kept.made_vault = Some(Arc::new(vault));
            }
            None => kept.dirty_notes = true,
        }
        kept.births = Piece { value: snapshot.births, stamps: snapshot.births_stamps.into_iter().map(|(p, s)| (p, s.map(Stamp::from))).collect(), sure: true, read: true };
        for draft in snapshot.drafts {
            kept.drafts.insert(draft.path, DraftFile { stamp: draft.stamp.map(Stamp::from), sure: draft.sure, modified: draft.modified, draft: draft.draft });
        }
        kept.mail_roots = snapshot.mail_roots;
        for folder in snapshot.mail {
            let key = (folder.root, folder.local);
            kept.mail_order.push(key.clone());
            kept.mail_folders.insert(key, MailFolder { stamps: folder.stamps.into_iter().map(|(p, s)| (p, s.map(Stamp::from))).collect(), sure: folder.sure && !other_build, entries: folder.entries });
        }
        kept.mail = Arc::new(MailIndex::of_entries(kept.mail_order.iter().filter_map(|key| kept.mail_folders.get(key)).flat_map(|folder| folder.entries.iter())));
        // Its first update gives this reading at once; the caller looks at every file next.
        kept.restored = true;
        kept.looked = Some(Instant::now());
        Some(kept)
    }

    /// The tie index of `loaded`, the reading this last gave (`refresh`):
    /// updated from what changed since the index was last made, part by
    /// part (`ties::Parts::update`), its stores read again where their
    /// stamps moved or their kind was said; made whole the first time, for
    /// another reading, or past `BOUND` changes. `texts`: the phones' texts
    /// the window reads (`Built::of_with`). `told`: what was said since the
    /// reading was made (a store the index alone reads, the persons, said
    /// without the reading being made again). The index and how it was made.
    pub fn ties(&mut self, config: &Config, loaded: &Arc<Loaded>, texts: Vec<TextSource>, told: &Told) -> (Arc<Built>, TiesMade) {
        let pass = crate::files::Pass::new();
        let began = Instant::now();
        let current = self.loaded.as_ref().is_some_and(|l| Arc::ptr_eq(l, loaded));
        if let Some(ties) = self.ties.as_ref().filter(|t| Arc::ptr_eq(&t.of, loaded) && told.is_empty()) {
            return (Arc::clone(&ties.built), TiesMade::default());
        }
        // Another reading than the last one (an older one a page still holds): made whole for
        // it alone, the index kept for the last reading left as it is.
        let kept = if current { self.ties.take() } else { None };
        let Some(mut ties) = kept else {
            // Made whole: its stores read, each with its stamps.
            let mut sources = Sources::default();
            let mut stamped: BTreeMap<SourcePart, (Stamps, bool)> = BTreeMap::new();
            let now = SystemTime::now();
            for part in SourcePart::ALL {
                // Stamped before it is read: a file written meanwhile is read again next time.
                let taken = stamps_in(&source_paths(part, config), &pass);
                sources.read_part(part, config, loaded);
                let sure = all_sure(&taken, now);
                stamped.insert(part, (taken, sure));
            }
            sources.texts = texts;
            let read_in = began.elapsed();
            let parts = Parts::of(&loaded.world(), &sources);
            let index = parts.assemble();
            let gate = Arc::new(crate::porch::Gate::load(config, crate::zone::now().timestamp().as_second()));
            let gates = Gates::with_gate(config, loaded, &sources, Arc::clone(&gate));
            let mut index = index;
            index.built_in = began.elapsed();
            let built = Arc::new(Built { index, gates, read_in });
            if current {
                self.ties = Some(KeptTies { sources, stamps: stamped, parts, gate: Some((Instant::now(), gate)), of: Arc::clone(loaded), built: Arc::clone(&built), told: Told::default(), mail: false, money: false });
            }
            return (built, TiesMade { made: true, whole: true, took: began.elapsed(), read_in, ..TiesMade::default() });
        };
        // Updated: the stores whose files moved or whose kind was said, then the parts.
        let mut changed = Changed::between(&ties.of, loaded);
        changed.mail = ties.mail;
        ties.told.add(told);
        let told = std::mem::take(&mut ties.told);
        let events_moved = !changed.events.is_empty();
        let mut read_again: BTreeSet<SourcePart> = BTreeSet::new();
        let now = SystemTime::now();
        for part in SourcePart::ALL {
            let taken = stamps_in(&source_paths(part, config), &pass);
            let (was, sure) = ties.stamps.get(&part).cloned().unwrap_or_default();
            // Said by its writers (a look at everything is made by the stamps here, not by reading every store).
            let said = |kinds: &[Kind]| kinds.iter().any(|k| told.heard(*k));
            let before = |p: SourcePart| read_again.contains(&p);
            let needed = !sure
                || taken != was
                || match part {
                    SourcePart::Money => ties.money || said(&[Kind::Money]),
                    SourcePart::Papers => said(&[Kind::Papers]),
                    SourcePart::Persons => before(SourcePart::Papers) || said(&[Kind::Persons, Kind::Agendas]),
                    SourcePart::Agendas => events_moved || before(SourcePart::Persons) || said(&[Kind::Agendas, Kind::Persons]),
                    SourcePart::Calls => !changed.tasks.is_empty() || changed.contacts || ties.money,
                    SourcePart::Invoices => said(&[Kind::Invoices, Kind::Issued]),
                    SourcePart::Clients => before(SourcePart::Invoices) || changed.contacts || events_moved || changed.projects || said(&[Kind::Clients, Kind::Invoices, Kind::Issued]),
                    // In the sealed store, which no stamp here reaches: read at each update, as every build did.
                    SourcePart::Bookmarks => true,
                    SourcePart::Supplies => said(&[Kind::Supplies]),
                    SourcePart::Letters => said(&[Kind::Letters]),
                    SourcePart::Contracts => said(&[Kind::Money]),
                    SourcePart::Sessions => said(&[Kind::Calendars]),
                };
            if needed {
                ties.sources.read_part(part, config, loaded);
                ties.stamps.insert(part, (taken.clone(), all_sure(&taken, now)));
                read_again.insert(part);
            }
        }
        changed.money = ties.money || read_again.contains(&SourcePart::Money);
        ties.sources.texts = texts;
        let read_in = began.elapsed();
        let world = loaded.world();
        let items = changed.tasks.len() + changed.events.len() + changed.notes.len() + changed.drafts.len();
        let remade = if items > BOUND {
            ties.parts = Parts::of(&world, &ties.sources);
            None
        } else {
            Some(ties.parts.update(&world, &ties.sources, &changed))
        };
        let mut index = ties.parts.assemble();
        index.built_in = began.elapsed();
        // The Porch's checks kept while what they read stays, for five minutes at most.
        let porch_said = [Kind::Mail, Kind::Contacts, Kind::Persons, Kind::Projects, Kind::Links, Kind::Topics, Kind::Accounts].iter().any(|k| told.heard(*k));
        let gate = match ties.gate.take() {
            Some((made, gate)) if !porch_said && made.elapsed() < GATE_KEPT => (made, gate),
            _ => (Instant::now(), Arc::new(crate::porch::Gate::load(config, crate::zone::now().timestamp().as_second()))),
        };
        let gates = Gates::with_gate(config, loaded, &ties.sources, Arc::clone(&gate.1));
        ties.gate = Some(gate);
        let built = Arc::new(Built { index, gates, read_in });
        ties.built = Arc::clone(&built);
        ties.of = Arc::clone(loaded);
        ties.mail = false;
        ties.money = false;
        self.ties = Some(ties);
        let made = TiesMade { made: true, whole: remade.is_none(), remade: remade.unwrap_or_default(), stores: read_again.len(), changed: items, took: began.elapsed(), read_in };
        (built, made)
    }
}

/// How the tie index was made (`Kept::ties`), for the `sioul-perf` line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TiesMade {
    /// Made or updated by this call; false when the index kept was current.
    pub made: bool,
    /// Made whole: the first time, another reading, past `BOUND`.
    pub whole: bool,
    pub remade: crate::ties::Remade,
    /// Stores read again (`SourcePart`).
    pub stores: usize,
    /// Things changed since the index was last made.
    pub changed: usize,
    pub took: Duration,
    /// Of which reading the stores.
    pub read_in: Duration,
}

impl TiesMade {
    /// Its line: counts and times only. Made whole, the line `ties::Built`
    /// has always said; updated, what was made again.
    pub fn line(&self, built: &Built) -> String {
        if self.whole {
            return format!("sioul-perf: ties: {} built in {} ms ({} ms reading their stores), about {} KB, {} things", built.index.len(), self.took.as_millis(), self.read_in.as_millis(), built.index.bytes() / 1024, built.index.things());
        }
        format!(
            "sioul-perf: ties: {} kept in {} ms ({} ms reading {} stores again): {} things changed, {} of {} items' ties made again{}{}{}, about {} KB, {} things",
            built.index.len(),
            self.took.as_millis(),
            self.read_in.as_millis(),
            self.stores,
            self.changed,
            self.remade.items,
            self.remade.of,
            if self.remade.all_items { " (all: what they read across things changed)" } else { "" },
            if self.remade.movements { ", the movements" } else { "" },
            if self.remade.mail { ", the mail" } else { "" },
            built.index.bytes() / 1024,
            built.index.things()
        )
    }
}

/// The files a store of the index is read from, looked at by their stamps
/// (`Kept::ties`): none for one read at each update.
fn source_paths(part: SourcePart, config: &Config) -> Vec<PathBuf> {
    let root = config.places().map(|p| p.records);
    let records = config.records_root();
    let at = |name: &str| root.as_deref().map(|r| vec![r.join(name)]).unwrap_or_default();
    match part {
        SourcePart::Money => root.as_deref().map(money_paths).unwrap_or_default(),
        SourcePart::Papers => at(crate::papers::MANIFEST),
        SourcePart::Persons => vec![crate::persons::Persons::default_path(), crate::config::default_path()],
        SourcePart::Agendas | SourcePart::Clients | SourcePart::Bookmarks => Vec::new(),
        SourcePart::Calls => vec![crate::calls::folder()],
        SourcePart::Invoices => vec![crate::invoice::folder()],
        SourcePart::Supplies => records.as_deref().map(|r| vec![r.join(crate::supplies::FILE), r.join("sioul-supplies-moves")]).unwrap_or_default(),
        SourcePart::Letters => root.as_deref().map(|r| vec![crate::letters::Letters::folder(r).join(crate::letters::MANIFEST)]).unwrap_or_default(),
        SourcePart::Contracts => at(crate::contracts::MANIFEST),
        SourcePart::Sessions => vec![crate::timelog::folder()],
    }
}

/// What is known of the notes (`Kept::notes_known`): their root, each
/// file's stamp and whether it can be trusted, the folders.
#[derive(Debug, Clone)]
pub struct NotesKnown {
    pub root: PathBuf,
    files: BTreeMap<String, (Option<Stamp>, bool)>,
    folders: Vec<String>,
}

/// What a walk of the notes (`Vault::walk`) finds other than what is known
/// (`notes_compared`), counted for the check's line (25 December 2026: a
/// phone's every look said « something moved » and made the plan again).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NotesMoved {
    /// Files whose stamp moved, or was taken now and not then (or then and not now).
    pub changed: usize,
    /// Files made, and files gone.
    pub made: usize,
    pub gone: usize,
    /// Folders made or gone.
    pub folders: usize,
    /// Files whose stamp stayed, read within `SURE` of their last write and
    /// trusted from now on: handed in by name to be read once more, but
    /// nothing moved.
    pub settling: usize,
    /// Files whose stamp stayed and is still under `SURE` old: a write in
    /// the same tick of the clock would not show, so they count as moved.
    pub doubtful: usize,
    /// Files whose stamp cannot be taken, now nor when known: handed in by
    /// name to be read again, never a move by themselves (a look can tell
    /// nothing new of them).
    pub unstamped: usize,
}

impl NotesMoved {
    /// Whether something moved: the plan is made again.
    pub fn moved(&self) -> bool {
        self.changed + self.made + self.gone + self.folders + self.doubtful > 0
    }

    /// Whether anything is handed in: the walk when something moved, else
    /// the names of the files to be read once more.
    pub fn hand(&self) -> bool {
        self.moved() || self.settling + self.unstamped > 0
    }

    /// Its words in the check's line: counts only.
    pub fn words(&self) -> String {
        let counts = format!(
            "{} changed, {} made, {} gone, {} folders made or gone, {} settling, {} still doubtful, {} without a stamp",
            self.changed, self.made, self.gone, self.folders, self.settling, self.doubtful, self.unstamped
        );
        if self.moved() { format!("something moved ({counts})") } else { format!("nothing moved ({counts})") }
    }
}

/// A walk of the notes against what is known (`NotesMoved`): each file's
/// stamp then and now, `now` the time a stamp is trusted from.
pub fn notes_compared(known: &NotesKnown, walk: &crate::notes::Walk, now: SystemTime) -> NotesMoved {
    notes_compared_named(known, walk, now).0
}

/// `notes_compared`, and the names of the notes only to be read once more
/// (settling, without a stamp): when nothing moved they are handed in by
/// name, not as the walk (`notes_looked_away`).
fn notes_compared_named(known: &NotesKnown, walk: &crate::notes::Walk, now: SystemTime) -> (NotesMoved, BTreeSet<String>) {
    let mut moved = NotesMoved::default();
    let mut settle = BTreeSet::new();
    let mut matched = 0;
    for listed in &walk.files {
        let stamp = listed.metadata.as_ref().map(|m| Stamp::of(&listed.path, m));
        let Some((was, sure)) = known.files.get(&listed.relative) else {
            moved.made += 1;
            continue;
        };
        matched += 1;
        match (was, stamp) {
            (None, None) => {
                moved.unstamped += 1;
                settle.insert(listed.relative.clone());
            }
            (Some(was), Some(now_stamp)) if *was == now_stamp => {
                if !sure {
                    if now_stamp.sure_at(now) {
                        moved.settling += 1;
                        settle.insert(listed.relative.clone());
                    } else {
                        moved.doubtful += 1;
                    }
                }
            }
            _ => moved.changed += 1,
        }
    }
    moved.gone = known.files.len().saturating_sub(matched);
    let walked: BTreeSet<&String> = walk.folders.iter().collect();
    let kept: BTreeSet<&String> = known.folders.iter().collect();
    moved.folders = walked.symmetric_difference(&kept).count();
    (moved, settle)
}

/// Whether a walk of the notes finds anything that moved (`NotesMoved::moved`).
pub fn notes_moved(known: &NotesKnown, walk: &crate::notes::Walk) -> bool {
    notes_compared(known, walk, SystemTime::now()).moved()
}

/// The notes looked at by their stamps away from every lock: what is known
/// taken under `kept`'s lock in a moment (`Kept::notes_look_begins`), the
/// folder walked without it (a phone's notes folder takes seconds), and,
/// for the next update to read them, the walk handed in when something
/// moved, else the names of the notes only to be read once more
/// (`NotesMoved::hand`; `Kept::notes_looked_away`). Whether something moved
/// (the caller then makes the plan again; notes only settling ask no plan).
/// Made when an update says so (`Refreshed::notes_look_due`): the first look
/// of a run, the notes said without names, the hourly net (`NotesWalk`).
pub fn check_notes(kept: &std::sync::Mutex<Kept>) -> bool {
    check_notes_after(kept, Duration::ZERO)
}

/// `check_notes`, a stamp trusted as it will be `ahead` from now (the tests' clock).
fn check_notes_after(kept: &std::sync::Mutex<Kept>, ahead: Duration) -> bool {
    let Some(known) = kept.lock().ok().and_then(|mut kept| kept.notes_look_begins()) else { return false };
    let began = Instant::now();
    let walk = Vault::walk(&known.root);
    let (found, settle) = notes_compared_named(&known, &walk, SystemTime::now() + ahead);
    eprintln!("sioul-perf: kept: the notes looked at away from the lock: {} files and {} folders stamped in {} ms, {}", walk.files.len(), walk.folders.len(), began.elapsed().as_millis(), found.words());
    // Always told, a walk or not: the names read meanwhile stop being noted when nothing is handed in.
    if let Ok(mut kept) = kept.lock() {
        kept.notes_looked_away(known.root, found.moved().then_some(walk), settle);
    }
    found.moved()
}

/// The copy's format: another one is not read, the reading made whole instead.
const SNAPSHOT_FORMAT: u32 = 1;

/// The copy is written at most this often while things change, and at once
/// when Sioul is put away or closes (`snapshot_now`). A copy older than the
/// last reading costs the next start a few more files read again by their
/// stamps, never a wrong reading. Thirty seconds until 29 December 2026:
/// written whole after nearly every update (1.5 MB sealed on a computer, up
/// to 6 MB a minute in clear on a phone).
pub const SAVE_EVERY: Duration = Duration::from_secs(600);

/// Where the copy of what is kept lives: the cache folder, which the sealed
/// store seals as every file of a sealed profile (`files::write`'s door),
/// and which nothing shares, syncs or backs up. In clear on a profile in clear,
/// as everything there.
pub fn snapshot_path() -> PathBuf {
    crate::config::cache_dir().join("kept.json")
}

/// The copy kept by an earlier run, if any (`Kept::restore` reads it).
pub fn read_snapshot() -> Option<Vec<u8>> {
    crate::files::read(snapshot_path()).ok()
}

/// The copy written whole beside, then renamed over the last (`filelock::replace`): never half a copy.
pub fn save_snapshot(bytes: &[u8]) -> Result<(), String> {
    let path = snapshot_path();
    if let Some(dir) = path.parent() {
        crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    crate::filelock::replace(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// A stamp as the copy keeps it (its identity's time as text: JSON has no 128-bit number).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct SavedStamp {
    len: u64,
    modified: Option<SystemTime>,
    number: u64,
    changed_hi: i64,
    changed_lo: u64,
}

impl From<Stamp> for SavedStamp {
    fn from(stamp: Stamp) -> SavedStamp {
        SavedStamp { len: stamp.len, modified: stamp.modified, number: stamp.identity.0, changed_hi: (stamp.identity.1 >> 64) as i64, changed_lo: stamp.identity.1 as u64 }
    }
}

impl From<SavedStamp> for Stamp {
    fn from(saved: SavedStamp) -> Stamp {
        Stamp { len: saved.len, modified: saved.modified, identity: (saved.number, (i128::from(saved.changed_hi) << 64) | i128::from(saved.changed_lo)) }
    }
}

/// A calendar or an address book as the copy keeps it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedCollection {
    kind: crate::vdir::Kind,
    account: String,
    id: String,
    dir: PathBuf,
    name: String,
    color: Option<String>,
    read_only: bool,
    components: Vec<String>,
}

impl From<&Collection> for SavedCollection {
    fn from(c: &Collection) -> SavedCollection {
        SavedCollection { kind: c.kind, account: c.account.clone(), id: c.id.clone(), dir: c.dir.clone(), name: c.name.clone(), color: c.color.clone(), read_only: c.read_only, components: c.components.clone() }
    }
}

impl From<SavedCollection> for Collection {
    fn from(c: SavedCollection) -> Collection {
        Collection { kind: c.kind, account: c.account, id: c.id, dir: c.dir, name: c.name, color: c.color, read_only: c.read_only, components: c.components }
    }
}

/// A calendar's or an address book's file: its stamp and its text.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedFile {
    path: PathBuf,
    stamp: Option<SavedStamp>,
    sure: bool,
    text: Option<String>,
}

/// A note as read, with what its file's look said.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedNote {
    relative: String,
    path: PathBuf,
    name: String,
    kind: crate::notes::NoteKind,
    modified: i64,
    born: Option<i64>,
    stamp: Option<SavedStamp>,
    sure: bool,
    parsed: Option<Note>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedDraft {
    path: PathBuf,
    stamp: Option<SavedStamp>,
    sure: bool,
    modified: Option<SystemTime>,
    draft: Option<Draft>,
}

/// A mail folder: its root and name, its `cur` and `new` stamps, its messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedFolder {
    root: PathBuf,
    local: String,
    stamps: Vec<(PathBuf, Option<SavedStamp>)>,
    sure: bool,
    entries: Vec<crate::mailindex::Entry>,
}

/// The copy of what is kept, for the next run (`Kept::snapshot`, `Kept::restore`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Snapshot {
    format: u32,
    /// Sioul's version: a copy of another build has what it parsed read again (`Kept::restore`).
    version: String,
    zone: String,
    config: Option<SavedStamp>,
    calendars: Vec<SavedCollection>,
    cal: Vec<SavedFile>,
    books: Vec<SavedCollection>,
    cards: Vec<SavedFile>,
    notes_root: Option<PathBuf>,
    notes: Vec<SavedNote>,
    folders: Vec<String>,
    /// The notes as the last reading had them, dated and resolved: a start
    /// from the copy dates and resolves nothing (`Kept::restore`). Absent
    /// from a copy kept before 16 December 2026: the notes resolved once.
    #[serde(default)]
    vault: Option<Vault>,
    /// The paths and aliases they were resolved among.
    #[serde(default)]
    resolution: Vec<(String, Vec<String>)>,
    births: Births,
    births_stamps: Vec<(PathBuf, Option<SavedStamp>)>,
    drafts: Vec<SavedDraft>,
    mail_roots: String,
    mail: Vec<SavedFolder>,
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
