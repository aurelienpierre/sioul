// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What changed, said by the one place that writes each kind of object
//! (docs/client.md, "Every view shows a change at once"): the persons'
//! store when it is written (`Persons::save`), a calendar's or an address
//! book's item at the vdir's one door (`vdir::counted`), and so on for each
//! kind. The window listens (`listen`, once, as it starts) and tells every
//! view that shows that kind. A program without a window (the command
//! line, the agents' tools) has nobody listening: it leaves a stamp per
//! kind instead (`stamp_for_the_window`, `$XDG_STATE_HOME/sioul/changes/`),
//! which the window watches; what another device brought, the sharing says.
//!
//! A change may name the items it touched (`said_of`: a task's or an event's
//! file and UID, a note's path): the window then has the cards that show
//! one of them read it again (`listen_items`), and another program leaves
//! the names as a line beside its stamp (`<kind>.ids`, `note_ids_in`), which
//! the window reads once the stamp moved (`ids_since`). No new watch and no
//! polling: the same stamp tells of both.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// A kind of object whose views read it again when it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// The persons of `persons.toml` (docs/persons.md).
    Persons,
    /// What each agenda is (`[agenda.calendars]`: its role, its person, its
    /// area; its stand-ins, rhythms, sets and exceptions), your availabilities
    /// (`[[agenda.availabilities]]`, and the single share of before,
    /// `[agenda.availability]`), and the calendars themselves (made, renamed,
    /// recoloured, removed, left).
    Agendas,
    /// A calendar's item: an event, a task, a time block.
    Calendars,
    /// An address book's item: a contact card; and the address books.
    Contacts,
    /// The wallet's papers (`sioul-papers.toml`).
    Papers,
    /// Paper letters (`letters/letters.toml`).
    Letters,
    /// Money: budgets and their lines, bank accounts and movements, contracts.
    Money,
    /// A note of the notes folder.
    Notes,
    /// Ties between things (`links.toml`; a note's or an item's own links).
    Links,
    /// Your sites (`[[site]]`).
    Sites,
    /// Projects (`sioul-projects.toml`): their routes, time and invoices too.
    Projects,
    /// Mail and calendar accounts (`[[account]]`).
    Accounts,
    /// Mail's topics: the list (`[[topic]]`) and your word on messages and
    /// senders (`topics::labels`' logs).
    Topics,
    /// Invoices: their drafts, records, life and journals, and the client
    /// profiles (`sioul-clients.toml`). Told to the views that show them
    /// alone: a draft saved as it is typed never makes the day again.
    Invoices,
    /// An issued invoice's record, a life (payments, sent, declared) or a
    /// numbering journal: what the ties, the Time page and the books read. A
    /// draft says `Invoices` alone, so that saving one as it is typed reads
    /// nothing again (the second review of phase 3, R15).
    Issued,
    /// Supplies (`sioul-supplies.toml`) and their movements (`sioul-supplies-moves/`).
    Supplies,
    /// Your rules (`rules.toml`) and what they did (`rules/acts/`).
    Rules,
    /// Clients and their files (`clients`): a record, a part of a file, a tie.
    Clients,
    /// Mail as this device keeps it (`maildir`: a message stored, its flags
    /// changed, moved into another folder) and what the Porch makes of it
    /// (the senders' lists, the shield, the spam filter's word).
    Mail,
    /// Drafts and the outbox (`compose::Draft::save`, `discard`).
    Drafts,
    /// Your hours (`[[window]]`, work's and your own admin's), the offices'
    /// hours you keep, days off, vacations and quiet times: what the time is
    /// for now, the plan, what the Porch asks.
    Hours,
    /// How Sioul looks: the theme, reading, colours, the places' names and
    /// the tags' looks.
    Looks,
    /// The language and the words Sioul looks for (`[words]`).
    Language,
    /// What each device is and does (`[device.<id>]`, `device_kind`).
    Devices,
    /// Any other setting of the configuration (`config_kinds`): its pages
    /// read it again, and the views it may shape are made again.
    Settings,
}

impl Kind {
    pub const ALL: [Kind; 25] = [
        Kind::Persons,
        Kind::Agendas,
        Kind::Calendars,
        Kind::Contacts,
        Kind::Papers,
        Kind::Letters,
        Kind::Money,
        Kind::Notes,
        Kind::Links,
        Kind::Sites,
        Kind::Projects,
        Kind::Accounts,
        Kind::Topics,
        Kind::Invoices,
        Kind::Issued,
        Kind::Supplies,
        Kind::Rules,
        Kind::Clients,
        Kind::Mail,
        Kind::Drafts,
        Kind::Hours,
        Kind::Looks,
        Kind::Language,
        Kind::Devices,
        Kind::Settings,
    ];

    /// Its place among the kinds, for a set of them as bits.
    pub fn bit(self) -> u32 {
        1 << (self as u32)
    }

    /// Its name, its stamp's file name.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Persons => "persons",
            Kind::Agendas => "agendas",
            Kind::Calendars => "calendars",
            Kind::Contacts => "contacts",
            Kind::Papers => "papers",
            Kind::Letters => "letters",
            Kind::Money => "money",
            Kind::Notes => "notes",
            Kind::Links => "links",
            Kind::Sites => "sites",
            Kind::Projects => "projects",
            Kind::Accounts => "accounts",
            Kind::Topics => "topics",
            Kind::Invoices => "invoices",
            Kind::Issued => "issued",
            Kind::Supplies => "supplies",
            Kind::Rules => "rules",
            Kind::Clients => "clients",
            Kind::Mail => "mail",
            Kind::Drafts => "drafts",
            Kind::Hours => "hours",
            Kind::Looks => "looks",
            Kind::Language => "language",
            Kind::Devices => "devices",
            Kind::Settings => "settings",
        }
    }

    /// Whether it is a kind of the configuration's alone (`config_kinds`),
    /// whose views a changed setting reaches.
    pub fn of_settings(self) -> bool {
        matches!(self, Kind::Hours | Kind::Looks | Kind::Language | Kind::Devices | Kind::Settings)
    }
}

/// The kinds a top-level key of the configuration holds, for its one writer
/// (`config::write_document`) to say those whose keys changed: the lists
/// (accounts, sites, topics), what each agenda is and your availabilities
/// (`[agenda]`), your hours, the looks, the language, the devices, mail's
/// settings; the settings' format mark shows nowhere; any other key is
/// `Settings`, never nothing.
pub fn config_kinds(key: &str) -> &'static [Kind] {
    match key {
        "account" => &[Kind::Accounts],
        "site" | "site_order" => &[Kind::Sites],
        "topic" | "topics_day_one" => &[Kind::Topics],
        "agenda" => &[Kind::Agendas],
        "window" | "office_hours" | "time_off" | "vacations" | "quiet" => &[Kind::Hours],
        "theme" | "reading" | "places_named" | "screen_colours" | "calmer_colours" | "looks" | "keys" => &[Kind::Looks],
        "language" | "words" => &[Kind::Language],
        "device" | "device_kind" => &[Kind::Devices],
        "mail" | "spam" | "history_weeks" | "fetch_minutes" | "known_senders" | "blocked_senders" | "filed_words" => &[Kind::Mail],
        "format" => &[],
        _ => &[Kind::Settings],
    }
}

/// The kinds a file of Sioul's holds, by where it is and its name: what
/// putting it back raw (Undo of an agent's change) tells the views. A
/// calendar's or an address book's item by its root; the configuration by
/// the keys that differ between the text `now` and the text it goes `back`
/// to (`config_kinds`); Sioul's lists, papers, letters, drafts, invoices and
/// notes by their names and folders; a file no kind names is `Settings`,
/// never nothing.
pub fn kinds_of_file(path: &Path, now: Option<&str>, back: Option<&str>) -> Vec<Kind> {
    if crate::clients::record::undone_record(path).is_some() {
        return vec![Kind::Clients];
    }
    if path.starts_with(crate::vdir::Kind::Calendars.root()) {
        return vec![Kind::Calendars];
    }
    if path.starts_with(crate::vdir::Kind::Contacts.root()) {
        return vec![Kind::Contacts];
    }
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    if name == "config.toml" {
        let doc = |text: Option<&str>| text.and_then(|text| text.parse::<toml_edit::DocumentMut>().ok());
        let Some(back) = doc(back) else { return vec![Kind::Settings] };
        return crate::config::changed_kinds(doc(now).as_ref(), &back).into_iter().collect();
    }
    let in_folder = |folder: &str| path.components().any(|part| part.as_os_str() == folder);
    match name {
        crate::persons::FILE => vec![Kind::Persons],
        crate::own_time::FILE | crate::meeting_lines::FILE | crate::ways::FILE | crate::whereabouts::FILE => vec![Kind::Calendars],
        crate::papers::MANIFEST => vec![Kind::Papers],
        crate::budget::LEDGER | crate::bank::MANIFEST | crate::contracts::MANIFEST | crate::movements::STORE => vec![Kind::Money],
        crate::projects::FILE | crate::projects::OLD_FILE => vec![Kind::Projects],
        crate::supplies::FILE => vec![Kind::Supplies],
        crate::clients::FILE => vec![Kind::Invoices],
        crate::wiring::store::FILE => vec![Kind::Rules],
        "links.toml" => vec![Kind::Links],
        _ if in_folder(crate::letters::FOLDER) => vec![Kind::Letters],
        _ if in_folder(crate::papers::FOLDER) => vec![Kind::Papers],
        _ if in_folder("drafts") => vec![Kind::Drafts],
        _ if in_folder("invoices") => vec![Kind::Invoices, Kind::Issued],
        _ if name.ends_with(".md") => vec![Kind::Notes],
        _ => vec![Kind::Settings],
    }
}

type Listener = Box<dyn Fn(Kind) + Send + Sync>;

static LISTENER: OnceLock<Listener> = OnceLock::new();

type ItemListener = Box<dyn Fn(Kind, &[String]) + Send + Sync>;

static ITEM_LISTENER: OnceLock<ItemListener> = OnceLock::new();

/// This program leaves stamps for the window (`stamp_for_the_window`).
static STAMPS: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// What this thread said, while a test asks (`heard`).
    static HEARD: RefCell<Option<Vec<Kind>>> = const { RefCell::new(None) };
    /// The one item this thread writes for its own cards alone, and its kind
    /// (`for_its_cards`): that kind's word becomes the item's while it runs.
    static ITEM: RefCell<Option<(Kind, String)>> = const { RefCell::new(None) };
    /// What this thread said of single items, while a test asks (`heard_items`).
    static HEARD_ITEMS: RefCell<Option<Vec<(Kind, String)>>> = const { RefCell::new(None) };
    /// The items this thread named with their kind (`said_of`), while a test asks (`heard_ids`).
    static HEARD_IDS: RefCell<Option<Vec<(Kind, Vec<String>)>>> = const { RefCell::new(None) };
    /// The names of items said for their cards alone (`said_item`, `for_its_cards`), while a test asks (`heard_cards`).
    static HEARD_CARDS: RefCell<Option<Vec<(Kind, Vec<String>)>>> = const { RefCell::new(None) };
}

/// The window's ear, set once as it starts; whether it was the first.
pub fn listen(listener: impl Fn(Kind) + Send + Sync + 'static) -> bool {
    LISTENER.set(Box::new(listener)).is_ok()
}

/// The window's ear for items (`said_of`, `said_item`), set once as it
/// starts; whether it was the first. It hears the kind and the items'
/// names, for the cards that show one of them.
pub fn listen_items(listener: impl Fn(Kind, &[String]) + Send + Sync + 'static) -> bool {
    ITEM_LISTENER.set(Box::new(listener)).is_ok()
}

/// `kind` changed: said to the window, when one listens; else, in a
/// program that leaves stamps, stamped. Called by the one place that writes
/// that kind, after it wrote. Inside `for_its_cards` for that kind, the
/// item's word instead (`said_item`).
pub fn said(kind: Kind) {
    said_of(kind, &[]);
}

/// `kind` changed, and among it the items `ids` (a calendar's item: its
/// file's path and its UID; a note: its path in the notes): the views of the
/// kind are told as `said` tells them, and the cards that show one of the
/// items read it again (`listen_items`), whatever the lists show. In a
/// program that leaves stamps, the names go as a line beside the stamp
/// (`note_ids_in`), written before it. No names: `said`.
pub fn said_of(kind: Kind, ids: &[String]) {
    if let Some(uid) = ITEM.with(|item| item.borrow().as_ref().filter(|(of, _)| *of == kind).map(|(_, uid)| uid.clone())) {
        // The item's every name kept (its file's path too), so that the disk's
        // watcher knows the file for Sioul's own (the review of live-refresh-2, 14 December 2026).
        let mut names = ids.to_vec();
        if !names.contains(&uid) {
            names.push(uid.clone());
        }
        for_cards_alone(kind, &uid, &names);
        return;
    }
    // The rules' signal of the types this kind of file holds (`wiring::signals`): money's
    // movements and contracts, invoices issued, supplies, whoever wrote them.
    for raised in rules_kinds(kind) {
        crate::wiring::signals::raise(raised);
    }
    HEARD.with(|heard| {
        if let Some(heard) = heard.borrow_mut().as_mut() {
            heard.push(kind);
        }
    });
    if !ids.is_empty() {
        HEARD_IDS.with(|heard| {
            if let Some(heard) = heard.borrow_mut().as_mut() {
                heard.push((kind, ids.to_vec()));
            }
        });
    }
    if let Some(listener) = LISTENER.get() {
        listener(kind);
        if !ids.is_empty()
            && let Some(items) = ITEM_LISTENER.get()
        {
            items(kind, ids);
        }
    } else if STAMPS.load(Ordering::Relaxed) {
        // Nothing is lost when it cannot be written: the window reads it all again at its next look.
        let dir = stamps_dir();
        if !ids.is_empty() {
            let _ = note_ids_in(&dir, kind, ids, false);
        }
        let _ = stamp_in(&dir, kind);
    }
}

/// One item of `kind`, `uid`, changed in a way that only its own cards show
/// (a box of its notes' checklist ticked: no list, plan, board, timeline or
/// agenda reads a task's notes): the window has the cards that show that
/// item read it again (`listen_items`), and makes no view of the kind again.
/// A program without a window stamps the kind with the item's line marked
/// for its cards alone (`note_ids_in`), so that the window makes no view of
/// the kind again either (docs/client.md, "Every view shows a change at once").
pub fn said_item(kind: Kind, uid: &str) {
    for_cards_alone(kind, uid, &[uid.to_string()]);
}

/// `said_item` with every name the write gave the item (`names`: its UID,
/// its file's path), so that each of them reaches its cards and is known
/// for Sioul's own write, never another program's.
fn for_cards_alone(kind: Kind, uid: &str, names: &[String]) {
    for raised in rules_kinds(kind) {
        crate::wiring::signals::raise(raised);
    }
    HEARD_ITEMS.with(|heard| {
        if let Some(heard) = heard.borrow_mut().as_mut() {
            heard.push((kind, uid.to_string()));
        }
    });
    HEARD_CARDS.with(|heard| {
        if let Some(heard) = heard.borrow_mut().as_mut() {
            heard.push((kind, names.to_vec()));
        }
    });
    if let Some(listener) = ITEM_LISTENER.get() {
        listener(kind, names);
    } else if let Some(listener) = LISTENER.get() {
        listener(kind);
    } else if STAMPS.load(Ordering::Relaxed) {
        let dir = stamps_dir();
        let _ = note_ids_in(&dir, kind, names, true);
        let _ = stamp_in(&dir, kind);
    }
}

/// `run`, whose writes of one item of `kind`, `uid`, only that item's own
/// cards show: the word its writer says of `kind` on this thread is the
/// item's (`said_item`), so that the views listing the kind are not made
/// again; any other kind said meanwhile is said as usual. Put back as it
/// was when `run` ends, however it ends.
pub fn for_its_cards<R>(kind: Kind, uid: &str, run: impl FnOnce() -> R) -> R {
    struct Back(Option<(Kind, String)>);
    impl Drop for Back {
        fn drop(&mut self) {
            let before = self.0.take();
            ITEM.with(|item| *item.borrow_mut() = before);
        }
    }
    let _back = Back(ITEM.with(|item| item.borrow_mut().replace((kind, uid.to_string()))));
    run()
}

/// `kind` brought by an exchange that runs beside the window's own (a
/// phone's background step in its process `:steps`, a dose's alarm, the
/// time notes' exchange): said to the window of this process when one
/// listens, else stamped in `dir` (`stamps_dir`) for the window of another
/// process, which watches the stamps (sioul-app's `changes::watch`). Until
/// 12 December 2026 such an exchange said nothing: a phone's open window
/// kept the tags' looks, the topics and every other kind as they were at
/// its start, while the files held what another device had changed.
/// Said to the listener alone, never through `said`: what another device's
/// records brought raises no rule's signal here (the review of 22 December
/// 2026, F-SA2: `said` now raises the rules' signals, which belong to the
/// writer of the records, as `arrived_came` does in the window).
/// Whether a listener of this process took it (true), or it was stamped
/// (false): the window of this process hears no stamp of it then, and the
/// caller makes up for what its word alone leaves undone (sioul-app's
/// `changes::brought_into`, review 46, R46-2).
pub fn brought_in(dir: &Path, kind: Kind) -> bool {
    brought_to(LISTENER.get().map(|l| l.as_ref()), dir, kind)
}

/// `brought_in`, the window's listener in this process given (none: stamped).
fn brought_to(listener: Option<&(dyn Fn(Kind) + Send + Sync)>, dir: &Path, kind: Kind) -> bool {
    if let Some(listener) = listener {
        listener(kind);
        true
    } else {
        // Nothing is lost when it cannot be written: the window reads it all again at its next start.
        let _ = stamp_in(dir, kind);
        false
    }
}

/// A program without a window (the command line, `sioul mcp`) says what it
/// changes by a stamp per kind, which the window watches: called once, as it starts.
pub fn stamp_for_the_window() {
    STAMPS.store(true, Ordering::Relaxed);
}

/// Where the stamps are: `$XDG_STATE_HOME/sioul/changes/`, this device's own.
pub fn stamps_dir() -> PathBuf {
    crate::config::state_dir().join("changes")
}

/// `kind` stamped in `dir`: its file written anew, its time now.
pub fn stamp_in(dir: &Path, kind: Kind) -> std::io::Result<()> {
    crate::files::create_dir_all(dir)?;
    crate::files::write(dir.join(kind.id()), jiff::Timestamp::now().as_millisecond().to_string())
}

/// Each kind's stamp in `dir` as it is now: its file's time and size; a kind
/// never stamped is left out. One listing of the folder, its entries' own
/// times and sizes: each kind's file was asked apart, eighteen calls each
/// second while the window shows and the folder is not watched (perf/idle,
/// 12 December 2026), each an opening of a file on Windows.
pub fn stamped_in(dir: &Path) -> BTreeMap<Kind, (std::time::SystemTime, u64)> {
    listed_in(dir).into_iter().filter_map(|(name, stamp)| Some((Kind::ALL.iter().copied().find(|kind| name == kind.id())?, stamp))).collect()
}

/// Every stamp in `dir`, by its file's name: the kinds', the agents'
/// journal's (`JOURNAL`) and the views' (`VIEWS`), from the one listing of
/// the folder; the names' lines (`<kind>.ids`) and hidden names left out.
pub fn listed_in(dir: &Path) -> BTreeMap<String, (std::time::SystemTime, u64)> {
    let Ok(entries) = crate::files::read_dir(dir) else { return BTreeMap::new() };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            if name.starts_with('.') || !(name == JOURNAL || name == VIEWS || Kind::ALL.iter().any(|kind| name == kind.id())) {
                return None;
            }
            let meta = entry.metadata().ok()?;
            Some((name, (meta.modified().ok()?, meta.len())))
        })
        .collect()
}

/// The stamp an agent's change said with Undo leaves (`agentwrites::note`),
/// beside the kinds': the window reads the journal when it moved, never on a clock.
pub const JOURNAL: &str = "agents";

/// The agents' journal stamped in `dir` (`JOURNAL`): its file written anew.
pub fn stamp_journal_in(dir: &Path) -> std::io::Result<()> {
    crate::files::create_dir_all(dir)?;
    crate::files::write(dir.join(JOURNAL), jiff::Timestamp::now().as_millisecond().to_string())
}

/// The stamp of what the Porch and the mailbox read that is no kind of its
/// own (the people always let through, `config/dnd-people.toml`; the
/// notices' words, `state/notices/`), beside the kinds': an exchange beside
/// the window's own leaves it when it brought one of them (sioul-app's
/// `changes::brought`), and the window's watcher makes its views again when
/// it moved, whichever process wrote it (review 44, R44-1).
pub const VIEWS: &str = "views";

/// The views' stamp written in `dir` (`VIEWS`): its file written anew.
pub fn stamp_views_in(dir: &Path) -> std::io::Result<()> {
    crate::files::create_dir_all(dir)?;
    crate::files::write(dir.join(VIEWS), jiff::Timestamp::now().as_millisecond().to_string())
}

/// One write's items, as a program without a window names them beside its
/// stamp: a line of `<kind>.ids` (`note_ids_in`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IdsLine {
    /// The items' names: a calendar's item's path and UID, a note's path.
    pub ids: Vec<String>,
    /// Only their cards show it (`said_item`): no view of the kind is made again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cards: bool,
}

/// Where a kind's items' lines are kept, beside its stamp.
pub fn ids_path(dir: &Path, kind: Kind) -> PathBuf {
    dir.join(format!("{}.ids", kind.id()))
}

/// Read, the lines are started again past this (the window, `ids_since`):
/// a burst of writes leaves little behind.
pub const IDS_KEPT: usize = 16 * 1024;

/// Past this, a program writes no more names (no window read them for long:
/// the command line or `sioul mcp` alone, a phone's background service for
/// weeks): the file stays this big at most, and the window that reads it so
/// full has every card of the kind read again (`ids_since`).
pub const IDS_MOST: u64 = 256 * 1024;

/// `ids` of `kind` written in `dir`, one line, under the file's lock: before
/// the stamp, so that a window that sees the stamp moved finds them.
/// `cards`: only their cards show the change (`said_item`).
pub fn note_ids_in(dir: &Path, kind: Kind, ids: &[String], cards: bool) -> Result<(), String> {
    crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = ids_path(dir, kind);
    let line = serde_json::to_string(&IdsLine { ids: ids.to_vec(), cards }).map_err(|e| e.to_string())? + "\n";
    crate::filelock::with_lock(&path, || {
        if crate::files::metadata(&path).is_ok_and(|m| m.len() >= IDS_MOST) {
            return Ok(());
        }
        crate::calls::append_private(&path, &line)
    })
}

/// The lines of `kind` in `dir` past `offset` (bytes), oldest first, and the
/// offset to read from next: read under the file's lock, and the file started
/// again once it holds more than `IDS_KEPT` (all of it was read). None for
/// the lines when some were lost (the file shorter than `offset`, or it does
/// not read): every card of the kind then reads again.
pub fn ids_since(dir: &Path, kind: Kind, offset: u64) -> (Option<Vec<IdsLine>>, u64) {
    let path = ids_path(dir, kind);
    // No line ever written: nothing to lock nor read.
    if offset == 0 && crate::files::metadata(&path).is_err() {
        return (Some(Vec::new()), 0);
    }
    let read: Result<(Option<Vec<IdsLine>>, u64), String> = crate::filelock::with_lock(&path, || {
        let text = match crate::files::read_to_string(&path) {
            Ok(text) => text,
            Err(_) if offset == 0 => return Ok((Some(Vec::new()), 0)),
            Err(_) => return Ok((None, 0)),
        };
        let len = text.len() as u64;
        // Full, names may have been left out: every card.
        let lines = (offset <= len && len < IDS_MOST).then(|| text.get(usize::try_from(offset).unwrap_or(usize::MAX)..).unwrap_or_default().lines().filter_map(|line| serde_json::from_str(line).ok()).collect());
        if text.len() > IDS_KEPT {
            crate::files::write(&path, "").map_err(|e| format!("{}: {e}", path.display()))?;
            return Ok((lines, 0));
        }
        Ok((lines, len))
    });
    read.unwrap_or((None, offset))
}

/// The lines of every kind in `dir` started again, as the window starts:
/// what other programs said before it is not news (its views read afresh).
pub fn ids_start(dir: &Path) {
    for kind in Kind::ALL {
        let path = ids_path(dir, kind);
        if crate::files::metadata(&path).is_ok_and(|m| !m.is_empty()) {
            let _: Result<(), String> = crate::filelock::with_lock(&path, || crate::files::write(&path, "").map_err(|e| e.to_string()));
        }
    }
}

/// Where a watch hears a stamp written in `dir` (`files::change_places`),
/// each place that is not made yet replaced by the nearest folder above it
/// that is: a profile where no other program ever stamped has no `changes`
/// folder, the system could not watch it, and the window looked at every
/// stamp every second (perf/idle, 12 December 2026). Watched above, the
/// folder's making is told, and the next watch takes the folder itself.
pub fn watch_places(dir: &Path) -> std::collections::BTreeSet<PathBuf> {
    use crate::files::Probe as _;
    crate::files::change_places(dir)
        .into_iter()
        .map(|place| {
            let mut at = place.as_path();
            while !at.present_dir() {
                let Some(above) = at.parent() else { break };
                at = above;
            }
            at.to_path_buf()
        })
        .collect()
}

/// What `run` said on this thread, in order (tests: a writer says its kind).
pub fn heard<R>(run: impl FnOnce() -> R) -> (R, Vec<Kind>) {
    let before = HEARD.with(|heard| heard.borrow_mut().replace(Vec::new()));
    let out = run();
    let said = HEARD.with(|heard| std::mem::replace(&mut *heard.borrow_mut(), before)).unwrap_or_default();
    (out, said)
}

/// What `run` said on this thread: the kinds (`heard`) and the single items
/// (`said_item`), each in order.
pub fn heard_items<R>(run: impl FnOnce() -> R) -> (R, Vec<Kind>, Vec<(Kind, String)>) {
    let before = HEARD_ITEMS.with(|heard| heard.borrow_mut().replace(Vec::new()));
    let (out, kinds) = heard(run);
    let items = HEARD_ITEMS.with(|heard| std::mem::replace(&mut *heard.borrow_mut(), before)).unwrap_or_default();
    (out, kinds, items)
}

/// What `run` said on this thread for items' cards alone, each with every
/// name it gave its item, in order.
pub fn heard_cards<R>(run: impl FnOnce() -> R) -> (R, Vec<(Kind, Vec<String>)>) {
    let before = HEARD_CARDS.with(|heard| heard.borrow_mut().replace(Vec::new()));
    let out = run();
    let cards = HEARD_CARDS.with(|heard| std::mem::replace(&mut *heard.borrow_mut(), before)).unwrap_or_default();
    (out, cards)
}

/// What `run` named on this thread with its kind (`said_of`), in order.
pub fn heard_ids<R>(run: impl FnOnce() -> R) -> (R, Vec<(Kind, Vec<String>)>) {
    let before = HEARD_IDS.with(|heard| heard.borrow_mut().replace(Vec::new()));
    let out = run();
    let ids = HEARD_IDS.with(|heard| std::mem::replace(&mut *heard.borrow_mut(), before)).unwrap_or_default();
    (out, ids)
}

/// The rules' types (`wiring::declare`) a kind of file holds, for their signal.
fn rules_kinds(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Money => &["movement", "contract"],
        Kind::Invoices | Kind::Issued => &["invoice"],
        Kind::Supplies => &["supply"],
        Kind::Projects => &["project"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A writer's word is heard on its own thread alone, nested asks each
    /// hearing their own; the kinds are distinct bits.
    #[test]
    fn what_is_said_is_heard_where_it_was_said() {
        let ((inner, ()), outer) = heard(|| {
            said(Kind::Persons);
            let inner = heard(|| said(Kind::Agendas));
            std::thread::spawn(|| said(Kind::Persons)).join().unwrap();
            (inner.1, ())
        });
        assert_eq!(outer, [Kind::Persons]);
        assert_eq!(inner, [Kind::Agendas]);
        let bits: Vec<u32> = Kind::ALL.iter().map(|k| k.bit()).collect();
        assert!(bits.iter().enumerate().all(|(i, b)| bits.iter().skip(i + 1).all(|c| b & c == 0)));
        let ids: std::collections::BTreeSet<&str> = Kind::ALL.iter().map(|k| k.id()).collect();
        assert_eq!(ids.len(), Kind::ALL.len(), "each kind its own stamp");
    }

    /// A program without a window stamps each kind it changes; the window
    /// sees a stamp written again, and nothing for a kind never stamped.
    #[test]
    fn a_stamp_says_a_kind_changed_elsewhere() {
        let dir = std::env::temp_dir().join(format!("sioul-stamps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(stamped_in(&dir).is_empty());
        stamp_in(&dir, Kind::Calendars).unwrap();
        let first = stamped_in(&dir);
        assert_eq!(first.keys().copied().collect::<Vec<_>>(), [Kind::Calendars]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        stamp_in(&dir, Kind::Calendars).unwrap();
        stamp_in(&dir, Kind::Notes).unwrap();
        let again = stamped_in(&dir);
        assert_ne!(again[&Kind::Calendars], first[&Kind::Calendars], "written again: another time or size");
        assert!(again.contains_key(&Kind::Notes));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The stamps read from one listing say each kind stamped and nothing
    /// else: a file that names no kind, a lock, a folder are left out.
    #[test]
    fn stamps_come_from_one_listing_of_kinds_alone() {
        let dir = std::env::temp_dir().join(format!("sioul-stamps-listed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        stamp_in(&dir, Kind::Rules).unwrap();
        stamp_in(&dir, Kind::Persons).unwrap();
        std::fs::write(dir.join("not-a-kind"), "1").unwrap();
        std::fs::write(dir.join(".rules.lock"), "").unwrap();
        std::fs::create_dir_all(dir.join("calendars-folder")).unwrap();
        let stamped = stamped_in(&dir);
        assert_eq!(stamped.keys().copied().collect::<Vec<_>>(), [Kind::Persons, Kind::Rules]);
        assert_eq!(stamped[&Kind::Rules].1, std::fs::metadata(dir.join(Kind::Rules.id())).unwrap().len(), "the file's own size");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stamps folder not made yet is watched from the nearest folder
    /// above it that is (its making is told there); once made, the folder
    /// itself. Unwatched, the window looked at every stamp each second.
    #[test]
    fn a_stamps_folder_not_made_yet_is_watched_from_above() {
        let base = std::env::temp_dir().join(format!("sioul-stamps-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let dir = base.join("state").join("changes");
        // The door's spelling of a path (on Windows, `\` for each `/`), as it gives places back.
        let only = |path: &Path| std::collections::BTreeSet::from([crate::files::normal(path)]);
        assert_eq!(watch_places(&dir), only(&base), "two levels not made yet: the nearest made");
        std::fs::create_dir_all(base.join("state")).unwrap();
        assert_eq!(watch_places(&dir), only(&base.join("state")));
        stamp_in(&dir, Kind::Notes).unwrap();
        assert_eq!(watch_places(&dir), only(&dir), "made: the folder itself");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// What an exchange beside the window brought (a phone's background
    /// step): with no window listening in this process, a stamp for the
    /// window of the other process; with one listening, said to it and
    /// stamped nowhere (12 December 2026: a phone's window kept the looks of
    /// its start while the step had written the computer's).
    #[test]
    fn what_a_step_brought_is_stamped_for_the_window_of_another_process() {
        let dir = std::env::temp_dir().join(format!("sioul-brought-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (took, said_here) = heard(|| brought_to(None, &dir, Kind::Topics));
        assert!(said_here.is_empty() && !took, "nobody listens here: {said_here:?}");
        assert_eq!(stamped_in(&dir).keys().copied().collect::<Vec<_>>(), [Kind::Topics], "stamped for the other process's window");
        let other = std::env::temp_dir().join(format!("sioul-brought-heard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&other);
        let told = std::sync::Mutex::new(Vec::new());
        let listener = |kind: Kind| told.lock().unwrap().push(kind);
        let (took, said_here) = heard(|| brought_to(Some(&listener), &other, Kind::Agendas));
        assert_eq!(*told.lock().unwrap(), [Kind::Agendas], "said to the window listening in this process");
        assert!(took, "said to be taken here, for the caller to make up for what the word leaves undone (R46-2)");
        assert!(said_here.is_empty(), "never through `said`: no rule's signal raised for another device's records (F-SA2)");
        assert!(stamped_in(&other).is_empty(), "and never stamped twice");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    /// Each kind's one writer says it, once written: a calendar made and its
    /// item written and taken out, an address book's card, a paper, a tie, a
    /// note, a budget, an account; a configuration written with the same
    /// accounts says none.
    #[test]
    fn every_writer_says_its_kind() {
        crate::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-changes-writers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let said = |run: &dyn Fn()| heard(run).1;
        let calendar = crate::vdir::create(crate::vdir::Kind::Calendars, "changes-test", "Said", None, &["VEVENT", "VTODO"]).unwrap();
        let item = calendar.dir.join("said.ics");
        assert_eq!(said(&|| crate::vdir::write_item(&item, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:said\r\nSUMMARY:Said\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap()), [Kind::Calendars]);
        assert_eq!(said(&|| crate::vdir::remove_item(&item).unwrap()), [Kind::Calendars]);
        assert_eq!(said(&|| crate::vdir::rename_collection(&calendar, "Said again").unwrap()), [Kind::Agendas]);
        let book = crate::vdir::create(crate::vdir::Kind::Contacts, "changes-test", "Book", None, &[]).unwrap();
        assert_eq!(said(&|| crate::vdir::write_item(&book.dir.join("c.vcf"), "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:c\r\nFN:Camille Exemple\r\nEND:VCARD\r\n").unwrap()), [Kind::Contacts]);
        assert_eq!(said(&|| crate::papers::Wallet::change(&root, |_| ()).unwrap()), [Kind::Papers]);
        let links = root.join("links.toml");
        assert_eq!(said(&|| { crate::links::LocalLinks::add_all(&links, &[crate::links::Edge { from: "sioul:task/a".into(), to: "sioul:note/b.md".into(), how: "link".into() }]).unwrap(); }), [Kind::Links]);
        assert_eq!(said(&|| { crate::notes::write(&root, "said.md", "# Said\n").unwrap(); }), [Kind::Notes]);
        let ledger = root.join(crate::budget::LEDGER);
        assert_eq!(said(&|| { crate::budget::save_budget(&ledger, "", &crate::budget::BudgetEdit { title: "Food".into(), period: "month".into(), ..Default::default() }).unwrap(); }), [Kind::Money]);
        let config = root.join("config.toml");
        std::fs::write(&config, "language = \"en\"\n").unwrap();
        let write = |text: &str| crate::config::write_document(&config, &text.parse().unwrap()).unwrap();
        assert_eq!(said(&|| write("language = \"en\"\n\n[[account]]\nid = \"home\"\n")), [Kind::Accounts]);
        assert_eq!(said(&|| write("language = \"fr\"\n\n[[account]]\nid = \"home\"\n")), [Kind::Language], "the same accounts: nothing said of them; the language that changed, said");
        assert_eq!(said(&|| write("language = \"fr\"\n\n[[account]]\nid = \"home\"\n")), [], "nothing changed: nothing said");
        for c in crate::vdir::every_collection(crate::vdir::Kind::Calendars).into_iter().chain(crate::vdir::every_collection(crate::vdir::Kind::Contacts)).filter(|c| c.account == "changes-test") {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Live refresh (13 December 2026): every item's write names it for its
    /// cards (`said_of`): a calendar's item by its path and its UID, an
    /// address book's card the same, a note by its path in the notes; the
    /// kind is said as before, and a write that names nothing (`said`)
    /// names nothing.
    #[test]
    fn a_write_names_its_item_for_its_cards() {
        crate::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-changes-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let calendar = crate::vdir::create(crate::vdir::Kind::Calendars, "changes-ids-test", "Named", None, &["VTODO"]).unwrap();
        let item = calendar.dir.join("named.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:named-task\r\nSUMMARY:Named\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let ((kinds, ()), ids) = heard_ids(|| {
            let ((), kinds) = heard(|| crate::vdir::write_item(&item, text).unwrap());
            (kinds, ())
        });
        assert_eq!(kinds, [Kind::Calendars]);
        assert_eq!(ids, [(Kind::Calendars, vec![item.display().to_string(), "named-task".to_string()])], "its path, as the agenda keys it, and its UID, as a task's card knows it");
        let ((), ids) = heard_ids(|| crate::vdir::remove_item(&item).unwrap());
        assert_eq!(ids, [(Kind::Calendars, vec![item.display().to_string()])], "taken out: its path alone");
        let ((), ids) = heard_ids(|| {
            crate::notes::write(&root, "folder/named.md", "# Named\n").unwrap();
        });
        assert_eq!(ids, [(Kind::Notes, vec!["folder/named.md".to_string()])]);
        let ((), ids) = heard_ids(|| said(Kind::Money));
        assert!(ids.is_empty(), "nothing named: no item word");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(calendar.state_path());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Live refresh (13 December 2026): mail and drafts have kinds of their
    /// own, said at their doors: a message stored and its flags changed
    /// (`maildir`), a draft saved, named by its id, and discarded
    /// (`compose::Draft`). Another program's fetch, move or draft then reaches
    /// the window's mailbox and Porch through its stamp; before, nothing said them.
    #[test]
    fn mail_and_drafts_say_their_kinds() {
        crate::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-changes-mail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let raw = b"Message-ID: <said@example.org>\r\nSubject: Said\r\n\r\nSaid.\r\n";
        let fetched = crate::maildir::Fetched { origin: crate::card::ImapOrigin { validity: 1, uid: 7 }, flags: String::new(), received: None, raw: &raw[..] };
        let (stored, kinds) = heard(|| crate::maildir::store(&root, &fetched).unwrap());
        assert_eq!(kinds, [Kind::Mail], "a message stored");
        let (_, kinds) = heard(|| crate::maildir::set_flags(&stored, "S").unwrap());
        assert_eq!(kinds, [Kind::Mail], "its flags changed");
        let mut draft = crate::compose::Draft::new("");
        draft.subject = "Said".into();
        let ((), ids) = heard_ids(|| {
            draft.save().unwrap();
        });
        assert_eq!(ids, [(Kind::Drafts, vec![draft.id.clone()])], "a draft saved, named by its id");
        let ((), kinds) = heard(|| draft.discard());
        assert_eq!(kinds, [Kind::Drafts], "a draft discarded");
        assert_eq!((Kind::Mail.id(), Kind::Drafts.id()), ("mail", "drafts"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Regression (the review of live-refresh-2, 14 December 2026): the state
    /// files the agenda and the plan read beside the calendars say their kind
    /// once written, as their stores do. An agent's `update_event` that sets a
    /// meeting's own time (before, after, its reminder) wrote `own-time.toml`
    /// alone and said nothing, so nothing showed it; Sioul's own lines of
    /// meetings the same. A write that changes nothing says nothing.
    #[test]
    fn the_state_the_agenda_reads_says_its_kind() {
        crate::config::stand_ins_only();
        let dir = crate::config::data_dir().join(format!("changes-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let own = dir.join(crate::own_time::FILE);
        let margins = crate::own_time::Own { before: 15, after: 5, ..Default::default() };
        let (written, ids) = heard_ids(|| crate::own_time::set(&own, "meeting-1", Some(margins.clone())).unwrap());
        assert!(written);
        assert_eq!(ids, [(Kind::Calendars, vec!["meeting-1".to_string()])], "the meeting named for its card");
        let (again, kinds) = heard(|| crate::own_time::set(&own, "meeting-1", Some(margins.clone())).unwrap());
        assert!(!again && kinds.is_empty(), "the same: nothing said");
        let lines = dir.join(crate::meeting_lines::FILE);
        let ((), kinds) = heard(|| {
            crate::meeting_lines::add(&lines, "child-1", &[(String::new(), "X-SIOUL-TAKEN-BY;CN=Sam:mailto:sam@example.org".to_string())]).unwrap();
        });
        assert_eq!(kinds, [Kind::Calendars], "Sioul's own lines of a meeting");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Regression (the review of live-refresh-2, 14 December 2026): Undo of
    /// an agent's change puts its files back raw, which said no kind: a theme
    /// an agent set stayed after Undo. The configuration now goes back
    /// through its one writer (`config::write_document`), which says the
    /// kinds of what changed, and every file says its kinds by its place and
    /// name (`kinds_of_file`), which the window tells as if they came from elsewhere.
    #[test]
    fn undo_says_the_kinds_of_what_it_puts_back() {
        crate::config::stand_ins_only();
        let dir = crate::config::data_dir().join(format!("changes-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        let (light, dark) = ("language = \"en\"\ntheme = \"light\"\n", "language = \"en\"\ntheme = \"dark\"\n");
        std::fs::write(&config, dark).unwrap();
        let said = crate::agentwrites::Said { at: 1, line: "An AI agent made Sioul dark.".into(), files: vec![crate::agentwrites::FileChange { path: config.clone(), before: Some(light.into()), after: Some(dark.into()) }] };
        assert_eq!(said.kinds().into_iter().collect::<Vec<_>>(), [Kind::Looks]);
        let (back, kinds) = heard(|| said.put_back());
        assert!(back);
        assert_eq!(kinds, [Kind::Looks], "through the configuration's writer");
        assert_eq!(std::fs::read_to_string(&config).unwrap(), light);
        let named = |path: &str| kinds_of_file(&dir.join(path), None, Some(""));
        assert_eq!(named(crate::persons::FILE), [Kind::Persons]);
        assert_eq!(named(crate::own_time::FILE), [Kind::Calendars]);
        assert_eq!(named(crate::budget::LEDGER), [Kind::Money]);
        assert_eq!(named("letters/letters.toml"), [Kind::Letters]);
        assert_eq!(named("drafts/d-1.toml"), [Kind::Drafts]);
        assert_eq!(named("admin/lease.md"), [Kind::Notes]);
        assert_eq!(named("a-file-no-kind-names.bin"), [Kind::Settings], "never nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A program without a window writes no more names past `IDS_MOST` (no
    /// window read them for long), and a window that reads the file so full
    /// has every card of the kind read again (the review of live-refresh-2).
    #[test]
    fn the_names_file_stays_bounded() {
        let dir = std::env::temp_dir().join(format!("sioul-stamps-bounded-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = ids_path(&dir, Kind::Notes);
        std::fs::write(&path, "x".repeat(usize::try_from(IDS_MOST).unwrap())).unwrap();
        note_ids_in(&dir, Kind::Notes, &["a.md".into()], false).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), IDS_MOST, "full: nothing more written");
        assert_eq!(ids_since(&dir, Kind::Notes, 0).0, None, "read so full: every card");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another program names its items beside its stamp (`note_ids_in`), a
    /// line each write, marked when only their cards show it; the window
    /// reads the lines past its place (`ids_since`), starts the file again
    /// once read past `IDS_KEPT`, says lost lines as such (every card), and
    /// starts every file again as it starts (`ids_start`). The lines' file is
    /// no stamp: the listing gives the kinds' stamps and the agents' journal's alone.
    #[test]
    fn another_program_names_its_items_beside_its_stamp() {
        let dir = std::env::temp_dir().join(format!("sioul-stamps-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(ids_since(&dir, Kind::Calendars, 0), (Some(Vec::new()), 0), "nothing yet");
        note_ids_in(&dir, Kind::Calendars, &["/c/a.ics".into(), "a".into()], false).unwrap();
        stamp_in(&dir, Kind::Calendars).unwrap();
        note_ids_in(&dir, Kind::Calendars, &["t".into()], true).unwrap();
        let (lines, offset) = ids_since(&dir, Kind::Calendars, 0);
        assert_eq!(lines, Some(vec![IdsLine { ids: vec!["/c/a.ics".into(), "a".into()], cards: false }, IdsLine { ids: vec!["t".into()], cards: true }]));
        assert_eq!(ids_since(&dir, Kind::Calendars, offset), (Some(Vec::new()), offset), "read already: nothing new");
        note_ids_in(&dir, Kind::Calendars, &["b".into()], false).unwrap();
        let (lines, _) = ids_since(&dir, Kind::Calendars, offset);
        assert_eq!(lines, Some(vec![IdsLine { ids: vec!["b".into()], cards: false }]), "only what came after");
        assert_eq!(ids_since(&dir, Kind::Calendars, u64::MAX).0, None, "lost lines: every card reads again");
        // A long burst: read whole, then started again.
        let many: Vec<String> = (0..IDS_KEPT / 8).map(|n| format!("item-{n}")).collect();
        note_ids_in(&dir, Kind::Notes, &many, false).unwrap();
        let (lines, offset) = ids_since(&dir, Kind::Notes, 0);
        assert_eq!(lines.map(|l| l[0].ids.len()), Some(many.len()));
        assert_eq!(offset, 0, "started again once read");
        assert_eq!(std::fs::metadata(ids_path(&dir, Kind::Notes)).unwrap().len(), 0);
        // The listing: the kinds' stamps and the journal's, never the lines' files.
        stamp_journal_in(&dir).unwrap();
        let listed: Vec<String> = listed_in(&dir).into_keys().collect();
        assert_eq!(listed, ["agents", "calendars"]);
        assert_eq!(stamped_in(&dir).keys().copied().collect::<Vec<_>>(), [Kind::Calendars], "the journal is no kind");
        // The views' stamp (review 44, R44-1): listed beside them, no kind either, and no kind's name.
        assert!(Kind::ALL.iter().all(|kind| kind.id() != VIEWS && kind.id() != JOURNAL));
        stamp_views_in(&dir).unwrap();
        let listed: Vec<String> = listed_in(&dir).into_keys().collect();
        assert_eq!(listed, ["agents", "calendars", "views"]);
        assert_eq!(stamped_in(&dir).keys().copied().collect::<Vec<_>>(), [Kind::Calendars], "the views' stamp is no kind");
        // The window starts: what came before is not news.
        ids_start(&dir);
        assert_eq!(ids_since(&dir, Kind::Calendars, 0), (Some(Vec::new()), 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live refresh (13 December 2026): the configuration's one writer says
    /// the kinds of the top-level keys that changed, each once: the hours,
    /// the looks, the language, the devices, mail's settings, an agenda's
    /// settings or availabilities; a key no kind names is `Settings`, never
    /// nothing; the settings' format mark alone says nothing.
    #[test]
    fn a_setting_written_says_the_kind_of_what_changed() {
        let doc = |text: &str| -> toml_edit::DocumentMut { text.parse().unwrap() };
        let before = doc("language = \"en\"\ntheme = \"light\"\n\n[[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"12:00\"\n");
        let changed = |after: &str| crate::config::changed_kinds(Some(&before), &doc(after)).into_iter().collect::<Vec<_>>();
        assert_eq!(changed("language = \"en\"\ntheme = \"light\"\n\n[[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"13:00\"\n"), [Kind::Hours]);
        assert_eq!(changed("language = \"en\"\ntheme = \"dark\"\n\n[[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"12:00\"\n"), [Kind::Looks]);
        assert_eq!(changed("language = \"fr\"\ntheme = \"light\"\nformat = 3\n\n[[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"12:00\"\n"), [Kind::Language], "the format mark alone says nothing");
        let more = "language = \"en\"\ntheme = \"light\"\n\n[[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"12:00\"\n\n[device.desk]\nname = \"Desk\"\n\n[agenda]\nbetween = 5\n\n[mail]\nthreads = true\n\n[planning]\nlighter = true\n";
        assert_eq!(changed(more), [Kind::Agendas, Kind::Mail, Kind::Devices, Kind::Settings], "each kind once, by its key");
        assert_eq!(crate::config::changed_kinds(None, &doc("theme = \"dark\"\n")).into_iter().collect::<Vec<_>>(), [Kind::Looks], "no file before: what it holds");
        // Regression (the 0.5.2 train's run, 13 December 2026): a change in a table below a
        // key (an availability, a device's own table) is that key's: a table's own text
        // leaves its sub-tables out, and an availability written told no view.
        let agenda = doc("[agenda]\nbetween = 5\n\n[[agenda.availabilities]]\nid = \"one\"\n\n[device.desk]\nname = \"Desk\"\n");
        let below = |after: &str| crate::config::changed_kinds(Some(&agenda), &doc(after)).into_iter().collect::<Vec<_>>();
        assert_eq!(below("[agenda]\nbetween = 5\n\n[[agenda.availabilities]]\nid = \"one\"\n\n[[agenda.availabilities]]\nid = \"two\"\n\n[device.desk]\nname = \"Desk\"\n"), [Kind::Agendas], "an availability added");
        assert_eq!(below("[agenda]\nbetween = 5\n\n[[agenda.availabilities]]\nid = \"one\"\n\n[device.desk]\nname = \"Desk at home\"\n"), [Kind::Devices], "a device's own table");
        assert_eq!(below("[agenda]\nbetween = 5\n\n[[agenda.availabilities]]\nid = \"one\"\n\n[device.desk]\nname = \"Desk\"\n"), [], "nothing changed below");
        assert_eq!(config_kinds("a-key-of-a-later-version"), [Kind::Settings]);
        assert!(Kind::ALL.iter().filter(|kind| kind.of_settings()).count() == 5);
    }

    /// A box of a task's notes ticked (the task card, 12 December 2026): its
    /// write says that one item, never the whole kind, so that the window
    /// has its cards read it again and makes no list, plan or agenda again;
    /// another kind said meanwhile is that kind's word, and once the scope is
    /// left (by a panic too) a write says its kind again.
    #[test]
    fn a_write_for_its_cards_says_its_item_alone() {
        crate::config::stand_ins_only();
        let calendar = crate::vdir::create(crate::vdir::Kind::Calendars, "changes-item-test", "Items", None, &["VTODO"]).unwrap();
        let item = calendar.dir.join("ticked.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:ticked\r\nSUMMARY:Pack\r\nDESCRIPTION:- [x] Passport\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let ((), kinds, items) = heard_items(|| for_its_cards(Kind::Calendars, "ticked", || crate::vdir::write_item(&item, text).unwrap()));
        assert_eq!(kinds, [], "no view of the kind made again");
        assert_eq!(items, [(Kind::Calendars, "ticked".to_string())]);
        let ((), kinds, items) = heard_items(|| for_its_cards(Kind::Calendars, "ticked", || said(Kind::Links)));
        assert_eq!((kinds, items), (vec![Kind::Links], vec![]), "another kind: its own word");
        let left = std::panic::catch_unwind(|| for_its_cards(Kind::Calendars, "ticked", || -> u8 { panic!("a writer that panics") }));
        assert!(left.is_err());
        let ((), kinds, items) = heard_items(|| crate::vdir::write_item(&item, text).unwrap());
        assert_eq!((kinds, items), (vec![Kind::Calendars], vec![]), "out of the scope: the kind's word again");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(calendar.state_path());
    }
}

