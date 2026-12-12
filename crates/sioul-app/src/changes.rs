// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The window's change signals (docs/client.md, "Every view shows a change
//! at once"): each kind of object says it changed from the one place that
//! writes it (`sioul_core::changes`), and here that word becomes what the
//! views showing that kind need, on the window's thread:
//!
//! - a signal for the views that read the kind themselves: `persons_changed`,
//!   `agendas_changed`, `papers_changed`, `letters_changed`, `money_changed`,
//!   `links_changed`, `sites_changed`, `projects_changed`, `topics_changed`,
//!   `invoices_changed` (drafts, invoices and client profiles: nothing else
//!   reads them, so a draft saved as it is typed never makes the day again);
//! - the agenda made again where the kind has dates or names in it and its
//!   writers do not ask (persons' names, papers, letters, money).
//!
//! The views made in Rust (tasks, the agenda, contacts, notes, the Porch,
//! budgets, accounts) are made again by the window's own writers, as they
//! write. What came from elsewhere makes them again here (`arrived`): what
//! the sharing wrote, and what another program wrote (the command line, the
//! agents' tools), which leaves a stamp per kind (`watch`). A burst of writes
//! of one kind makes one signal.
//!
//! Tasks, events, contacts and notes written in the window by a writer that
//! is not their view's (a rule, an upkeep, the calendars' sync, Undo) are
//! gathered and make their views again once the burst settles (`settle`),
//! unless a view was made again since the last of them (`Asked`): the
//! views' own writers are never followed by a second remake.

use crate::backend::{QtThread, Shared};
use sioul_core::changes::Kind;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The kinds whose word is on its way to the window's thread.
static PENDING: AtomicU32 = AtomicU32::new(0);

/// What the window does when a kind changed, here or elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Heard {
    /// Its views that read it themselves are told (its signal).
    pub signal: bool,
    /// The agenda made again: the kind has dates or names in it.
    pub agenda: bool,
    /// What the pages read their links, notes and projects from (`Shared::loaded`) read again.
    pub loaded: bool,
    /// The tie index (`Shared::ties`) made again: it reads this kind's store beside `loaded`.
    pub ties: bool,
}

impl Heard {
    /// Whether the cards' lists of ties ask again (`ties_read`): the tie
    /// index reads `kind`'s store, so an open card's ties may read otherwise,
    /// and its own signal does not make them ask (`links_changed` does).
    pub(crate) fn tells_cards(self, kind: Kind) -> bool {
        self.ties && kind != Kind::Links
    }
}

/// What a kind's own word does in the window (`said` here).
pub(crate) fn heard(kind: Kind) -> Heard {
    let (signal, agenda, loaded) = match kind {
        Kind::Persons | Kind::Papers | Kind::Letters | Kind::Money => (true, true, false),
        Kind::Agendas | Kind::Sites => (true, false, false),
        // The topic list and its menus read again; the mailbox, its rows' topics, made again by its writers.
        Kind::Topics => (true, false, false),
        Kind::Links | Kind::Projects => (true, false, true),
        // Drafts, invoices and client profiles: their views read them again, nothing else does (the review of phase 3, F7).
        Kind::Invoices => (true, false, false),
        // An issued record, a life or a journal: the same views, and the tie index, which reads the issued invoices (the second review of phase 3, R15).
        Kind::Issued => (true, false, false),
        // The Supplies page and an open card read them again.
        Kind::Supplies => (true, false, false),
        // The Rules page reads them again; what a rule made says its own kind as it is written.
        Kind::Rules => (true, false, false),
        // Clients and their files: their view (its signal, `emit`) and the tie index, which reads their ties.
        Kind::Clients => (true, false, false),
        // Made in Rust by their writers as they write.
        Kind::Calendars | Kind::Contacts | Kind::Notes | Kind::Accounts => (false, false, false),
    };
    // The tie index reads the persons, papers, letters, money, agendas and sites beside `loaded`.
    let ties = loaded || matches!(kind, Kind::Persons | Kind::Papers | Kind::Letters | Kind::Money | Kind::Agendas | Kind::Sites | Kind::Issued | Kind::Clients);
    Heard { signal, agenda, loaded, ties }
}

/// The window listens, from its start: each kind said becomes what its views need.
pub(crate) fn listen(qt: &QtThread, shared: &Arc<Shared>) {
    // One item that only its own cards show (a box of a task's notes ticked,
    // `changes::said_item`): those cards read it again (`item_changed`), and
    // no list, plan or agenda is made again.
    let cards = Mutex::new(qt.clone());
    sioul_core::changes::listen_items(move |kind, uid| {
        let Ok(qt) = cards.lock() else { return };
        let (kind, uid) = (kind.id().to_string(), uid.to_string());
        let _ = qt.queue(move |mut sioul| sioul.as_mut().item_changed(cxx_qt_lib::QString::from(&kind), cxx_qt_lib::QString::from(&uid)));
    });
    let (qt, shared) = (Mutex::new(qt.clone()), Arc::clone(shared));
    sioul_core::changes::listen(move |kind| {
        let heard = heard(kind);
        if settled(kind)
            && let Ok(qt) = qt.lock()
        {
            settle(&qt, &shared, kind);
        }
        if heard.loaded
            && let Ok(mut cache) = shared.loaded.lock()
        {
            *cache = None;
        }
        if heard.ties
            && let Ok(mut kept) = shared.ties.lock()
        {
            *kept = None;
        }
        if !heard.signal && !heard.agenda {
            return;
        }
        if PENDING.fetch_or(kind.bit(), Ordering::AcqRel) & kind.bit() != 0 {
            return;
        }
        let Ok(qt) = qt.lock() else { return };
        let (later, shared) = (qt.clone(), Arc::clone(&shared));
        // On the window's thread, never inside the writer's file lock.
        let _ = qt.queue(move |mut sioul| {
            PENDING.fetch_and(!kind.bit(), Ordering::AcqRel);
            if heard.signal {
                emit(sioul.as_mut(), kind);
            }
            if heard.tells_cards(kind) {
                sioul.as_mut().ties_read();
            }
            if heard.agenda {
                crate::agenda::show_agenda(&later, &shared);
            }
        });
    });
}

fn emit(mut sioul: std::pin::Pin<&mut crate::backend::qobject::Sioul>, kind: Kind) {
    match kind {
        Kind::Persons => sioul.as_mut().persons_changed(),
        Kind::Agendas => sioul.as_mut().agendas_changed(),
        Kind::Papers => sioul.as_mut().papers_changed(),
        Kind::Letters => sioul.as_mut().letters_changed(),
        Kind::Money => sioul.as_mut().money_changed(),
        Kind::Links => sioul.as_mut().links_changed(),
        Kind::Sites => sioul.as_mut().sites_changed(),
        Kind::Projects => sioul.as_mut().projects_changed(),
        Kind::Topics => {
            sioul.as_mut().topics_changed();
            // The tags' looks are kept in the same settings (docs/looks.md).
            sioul.as_mut().set_tag_looks(cxx_qt_lib::QString::from(&crate::backend::tag_looks_json()));
        }
        Kind::Invoices | Kind::Issued => sioul.as_mut().invoices_changed(),
        Kind::Supplies => sioul.as_mut().supplies_changed(),
        Kind::Rules => sioul.as_mut().rules_changed(),
        // The clients' view adds its signal here.
        Kind::Clients => {}
        Kind::Calendars | Kind::Contacts | Kind::Notes | Kind::Accounts => {}
    }
}

/// The kinds a store of the sharing holds (`sioul_sync::share`'s names).
pub(crate) fn kinds_of(store: &str) -> Vec<Kind> {
    match store {
        sioul_sync::share::PERSONS => vec![Kind::Persons],
        // The settings: what each agenda is, the accounts, the sites.
        "config/config.toml" => vec![Kind::Agendas, Kind::Accounts, Kind::Sites, Kind::Topics],
        // Your word on mail's topics, as your other devices said it.
        sioul_sync::share::TOPICS | sioul_sync::share::TOPICS_TABLE => vec![Kind::Topics],
        "data/links.toml" => vec![Kind::Links],
        "notes/sioul-cases.toml" | "notes/sioul-projects.toml" => vec![Kind::Projects],
        // Drafts, invoices, their lives and journals; the client profiles.
        // The invoices' folder holds drafts and records alike: both are said when it arrives.
        "data/invoices/" => vec![Kind::Invoices, Kind::Issued],
        "notes/sioul-clients.toml" => vec![Kind::Invoices],
        // The supplies' list and every device's movements.
        sioul_sync::share::SUPPLIES | sioul_sync::share::SUPPLY_MOVES => vec![Kind::Supplies],
        // Your rules and what they did, as your other devices keep them.
        sioul_sync::share::RULES | sioul_sync::share::RULES_ACTS => vec![Kind::Rules],
        "notes/sioul-budgets.toml" | "notes/sioul-bank.toml" | "notes/sioul-contracts.toml" | sioul_sync::share::MOVEMENTS => vec![Kind::Money],
        "notes/sioul-papers.toml" | "files/papers/" => vec![Kind::Papers],
        // The paper letters' list, shared on its own beside the notes folder: its page and the agenda.
        sioul_sync::share::LETTERS_LIST => vec![Kind::Letters],
        // The notes folder, paper letters and notes' own links in it.
        "files/notes/" => vec![Kind::Notes, Kind::Letters, Kind::Links],
        // This device's own calendars and address books, as your other devices keep them.
        "data/calendars/local/" | "state/dav/local/" => vec![Kind::Calendars, Kind::Agendas],
        // Who takes a child's meeting and its kind, as your other devices keep them: its card and its stand-ins.
        sioul_sync::share::MEETING_LINES => vec![Kind::Calendars],
        "data/contacts/local/" => vec![Kind::Contacts],
        _ => Vec::new(),
    }
}

/// What the Rust-made views need when these kinds came from elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Remade {
    /// The agenda and the contacts (`pim::show_pim`).
    pub pim: bool,
    /// The Porch, budgets and accounts (`backend::show`).
    pub views: bool,
    /// The tasks, the notes and the plan (`work::show_work`), from a fresh read.
    pub work: bool,
}

pub(crate) fn remade(kinds: &BTreeSet<Kind>) -> Remade {
    let any = |of: &[Kind]| of.iter().any(|k| kinds.contains(k));
    Remade {
        pim: any(&[Kind::Calendars, Kind::Contacts, Kind::Agendas]),
        // The Porch says the declarations and the invoices not paid yet.
        views: any(&[Kind::Money, Kind::Accounts, Kind::Projects, Kind::Papers, Kind::Letters, Kind::Sites, Kind::Invoices, Kind::Issued]),
        // Contacts too: an office's card says the hours its tasks follow (`opening`).
        // Supplies: another device's movements may make a supply low, its task to resupply due (`supplies::upkeep`).
        work: any(&[Kind::Calendars, Kind::Contacts, Kind::Notes, Kind::Links, Kind::Projects, Kind::Supplies]),
    }
}

/// The kinds whose views are made in Rust and whose word, in the window,
/// signals nothing (`heard`): a writer that is not their view's own is caught
/// by the settle.
pub(crate) fn settled(kind: Kind) -> bool {
    matches!(kind, Kind::Calendars | Kind::Contacts | Kind::Notes)
}

/// A burst of writes is quiet this long after its last change before its views are made again…
pub(crate) const SETTLE: std::time::Duration = std::time::Duration::from_millis(250);
/// …and waits at most this long in all, so that a long sync shows as it goes.
pub(crate) const SETTLE_MOST: std::time::Duration = std::time::Duration::from_secs(2);

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// When the Rust-made views were last asked to be made again (ms since 1970).
#[derive(Debug, Default)]
pub(crate) struct Asked {
    pim: AtomicI64,
    work: AtomicI64,
}

impl Asked {
    /// The agenda and the contacts asked now (`pim::show_pim`).
    pub(crate) fn pim_now(&self) {
        self.pim.store(now_ms(), Ordering::Release);
    }

    /// The tasks, the notes and the plan asked now (`work::show_work`).
    pub(crate) fn work_now(&self) {
        self.work.store(now_ms(), Ordering::Release);
    }
}

/// The kinds said in the window and not shown yet: since when (ms), the last (ms), and whether a settle waits for them.
#[derive(Debug, Default)]
pub(crate) struct Settle {
    kinds: BTreeSet<Kind>,
    first: i64,
    last: i64,
    waiting: bool,
}

/// What `kinds`, said last at `said_at` (ms), still need: the views they
/// reach that were last asked before it (`pim`, `work`, ms). A view asked at
/// the same time or after shows them all already (its job reads afresh).
pub(crate) fn still_due(kinds: &BTreeSet<Kind>, said_at: i64, pim: i64, work: i64) -> Remade {
    let need = remade(kinds);
    Remade { pim: need.pim && pim < said_at, views: false, work: need.work && work < said_at }
}

/// A burst over: quiet since `SETTLE` (`now - last`), or waited `SETTLE_MOST` since its first (ms).
pub(crate) fn settled_now(first: i64, last: i64, now: i64) -> bool {
    now - last >= SETTLE.as_millis() as i64 || now - first >= SETTLE_MOST.as_millis() as i64
}

/// `kind` said in the window: gathered, and once the burst settles, the
/// views it reaches made again, those no writer made again since. One thread
/// per burst, none at rest.
fn settle(qt: &QtThread, shared: &Arc<Shared>, kind: Kind) {
    let now = now_ms();
    {
        let Ok(mut pending) = shared.settle.lock() else { return };
        if pending.kinds.is_empty() {
            pending.first = now;
        }
        pending.kinds.insert(kind);
        pending.last = now;
        if pending.waiting {
            return;
        }
        pending.waiting = true;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("changes-settle", move || {
        loop {
            std::thread::sleep(SETTLE);
            let Ok(mut pending) = shared.settle.lock() else { return };
            // A remake running now shows what it writes itself: its end is waited for, then compared.
            if !settled_now(pending.first, pending.last, now_ms()) || shared.work_job.busy() || shared.pim_job.busy() {
                continue;
            }
            let kinds = std::mem::take(&mut pending.kinds);
            let last = pending.last;
            pending.waiting = false;
            drop(pending);
            let due = still_due(&kinds, last, shared.asked.pim.load(Ordering::Acquire), shared.asked.work.load(Ordering::Acquire));
            if due.work {
                if let Ok(mut cache) = shared.loaded.lock() {
                    *cache = None;
                }
                crate::work::show_work(&qt, &shared);
            }
            if due.pim {
                crate::pim::show_pim(&qt, &shared);
            }
            return;
        }
    });
}

/// These kinds came from elsewhere (the sharing, another program): each
/// said, as its own writer would, and the Rust-made views made again.
pub(crate) fn arrived(qt: &QtThread, shared: &Arc<Shared>, kinds: &BTreeSet<Kind>) {
    if kinds.is_empty() {
        return;
    }
    for kind in kinds {
        sioul_core::changes::said(*kind);
    }
    let remade = remade(kinds);
    if remade.work {
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        crate::work::show_work(qt, shared);
    }
    if remade.pim {
        crate::pim::show_pim(qt, shared);
    }
    if remade.views {
        crate::backend::show(qt, shared);
    }
    // The mailbox's rows carry their topic.
    if kinds.contains(&Kind::Topics) {
        crate::mail::show_mail(qt, shared);
    }
    // What another device's rules did or undid, and papers kept unchecked: settled here (`arrivals`).
    if kinds.contains(&Kind::Rules) || kinds.contains(&Kind::Papers) {
        crate::arrivals::settle(qt, shared);
    }
}

/// What the sharing wrote here, said by kind, each once.
pub(crate) fn arrived_stores(qt: &QtThread, shared: &Arc<Shared>, written: &BTreeSet<String>) {
    arrived(qt, shared, &kinds_written(written));
}

/// The kinds the stores an exchange wrote hold, each once.
pub(crate) fn kinds_written(written: &BTreeSet<String>) -> BTreeSet<Kind> {
    written.iter().flat_map(|store| kinds_of(store)).collect()
}

/// What an exchange beside the window's own wrote (`share::exchange_here`: a
/// phone's background step, an alarm's, the time notes'): each kind said to
/// the window of this process, or stamped for the window of the other
/// (`sioul_core::changes::brought_in`), which `watch` hears as it hears the
/// command line's. Until 12 December 2026 it said nothing: a phone's open
/// window kept the tags' looks, the topics and the rest as they were at its
/// start, the step having written the files and the shared memory first.
pub(crate) fn brought(written: &BTreeSet<String>) {
    let dir = sioul_core::changes::stamps_dir();
    for kind in kinds_written(written) {
        sioul_core::changes::brought_in(&dir, kind);
    }
}

/// A kind's stamp: its file's time and size (`changes::stamped_in`).
type Stamps = BTreeMap<Kind, (std::time::SystemTime, u64)>;

/// The kinds whose stamp changed between two looks: written again, or
/// stamped for the first time.
pub(crate) fn stamps_changed(before: &Stamps, now: &Stamps) -> BTreeSet<Kind> {
    now.iter().filter(|(kind, stamp)| before.get(kind) != Some(stamp)).map(|(kind, _)| *kind).collect()
}

/// While the window shows, the stamps another program leaves (the command
/// line, `sioul mcp`) looked at: a kind stamped again arrived. Those of
/// before the window started are not news. Where the system tells of
/// changes in their folder (`share::Told`: inotify, `ReadDirectoryChangesW` on Windows; a sealed folder where
/// its changes are written, `files::change_places`; a folder not made yet,
/// from the nearest one above it, `changes::watch_places`), looked at when
/// told, and once a minute whatever; elsewhere, every second as before. Hidden, every watch let go, a second's wait and nothing read, so
/// that the window shown again looks within a second. On a phone the other
/// program is the background step (`:steps`, `brought`): what another device
/// changed reaches the open window as soon as the step wrote it (until 12
/// December 2026 a phone's window watched nothing, "no other program writing
/// Sioul's files", and showed the looks and lists of its start).
pub(crate) fn watch(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("changes-watch", move || {
        let dir = sioul_core::changes::stamps_dir();
        let mut before = sioul_core::changes::stamped_in(&dir);
        let mut told = crate::share::Told::new();
        let mut watched = false;
        let mut looked = std::time::Instant::now();
        loop {
            if let Some(told) = told.as_mut().filter(|_| watched) {
                told.wait(std::time::Duration::from_secs(60));
            }
            // Never two looks within a second (other sealed files share the folders watched).
            std::thread::sleep(std::time::Duration::from_secs(1).saturating_sub(looked.elapsed()));
            looked = std::time::Instant::now();
            if !crate::share::window_shown() {
                // Nothing held open nor left unanswered while hidden (review of 0.3.0, W5).
                if let Some(told) = told.as_mut() {
                    told.let_go();
                }
                watched = false;
                continue;
            }
            // Watched before the look: a stamp written after it is told. A
            // folder not made yet, from the nearest one above it (`watch_places`).
            if let Some(told) = told.as_mut() {
                let places = sioul_core::changes::watch_places(&dir);
                watched = !places.is_empty() && told.watch(&places);
            }
            let now = sioul_core::changes::stamped_in(&dir);
            let kinds = stamps_changed(&before, &now);
            before = now;
            arrived(&qt, &shared, &kinds);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// While they look at nothing (a phone's Sioul put away, no sharing set
    /// up), both watchers let every watch go: no folder held open nor a
    /// watch's answer left on Windows' port (a folder removed meanwhile left
    /// "delete pending"): review of 0.3.0, W5. The loops run for the window's
    /// life; their branches that look at nothing are read here.
    #[test]
    fn hidden_the_watchers_hold_no_folder() {
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        for (file, hidden) in [("share.rs", "if !shown || here.folder_path().is_none()"), ("changes.rs", "if !crate::share::window_shown() {")] {
            let text = source(file);
            let at = text.find(hidden).unwrap_or_else(|| panic!("{file}: {hidden}"));
            let end = text[at..].find("continue;").unwrap_or_else(|| panic!("{file}: the hidden branch ends"));
            assert!(text[at..at + end].contains("told.let_go()"), "{file}: every watch let go while hidden");
        }
    }

    /// The sharing's stores say their kinds, each once whatever came with
    /// it; another device's settings say the agendas, the accounts and the sites.
    #[test]
    fn what_another_device_brought_is_said_by_kind() {
        let written: BTreeSet<String> = ["data/persons.toml", "config/config.toml", "data/health.toml", "notes/sioul-bank.toml", "files/papers/"].into_iter().map(String::from).collect();
        let kinds: BTreeSet<Kind> = written.iter().flat_map(|s| kinds_of(s)).collect();
        assert_eq!(kinds, [Kind::Persons, Kind::Agendas, Kind::Papers, Kind::Money, Kind::Sites, Kind::Accounts, Kind::Topics].into_iter().collect());
        assert_eq!(kinds_of(sioul_sync::share::TOPICS), [Kind::Topics], "your word on topics, from another device");
        assert_eq!(kinds_of("state/today.toml"), []);
        assert!(kinds_of("data/calendars/local/").contains(&Kind::Calendars));
        assert!(kinds_of("files/notes/").contains(&Kind::Letters), "letters live in the notes folder");
        assert_eq!((kinds_of("data/invoices/"), kinds_of("notes/sioul-clients.toml")), (vec![Kind::Invoices, Kind::Issued], vec![Kind::Invoices]));
        // The supplies and another device's movements of them: the page reads them again, the plan is made again.
        assert_eq!((kinds_of(sioul_sync::share::SUPPLIES), kinds_of(sioul_sync::share::SUPPLY_MOVES)), (vec![Kind::Supplies], vec![Kind::Supplies]));
        assert!(remade(&[Kind::Supplies].into_iter().collect()).work, "a supply low now may want its task to resupply");
        // Your rules and what they did on another device: the Rules page reads them again.
        assert_eq!((kinds_of(sioul_sync::share::RULES), kinds_of(sioul_sync::share::RULES_ACTS)), (vec![Kind::Rules], vec![Kind::Rules]));
    }

    /// What an exchange beside the window brought reaches the window (the
    /// sync audit of 12 December 2026): the background step's and the
    /// alarms' exchange (`share::exchange_here`) say each kind it wrote
    /// (`brought`), the settings among them the topics, whose word reads the
    /// tags' looks again (`emit`); and a phone's window watches the stamps
    /// the step leaves, as a computer's watches the command line's. Before,
    /// a phone's open window showed the looks of its start.
    #[test]
    fn what_the_background_step_brought_reaches_the_open_window() {
        let written: BTreeSet<String> = ["config/config.toml"].into_iter().map(String::from).collect();
        assert!(kinds_written(&written).contains(&Kind::Topics), "the settings say the topics, and with them the looks");
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        let share = source("share.rs");
        let here = share.split("pub(crate) fn exchange_here(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(here.contains("crate::changes::brought(&outcome.written)"), "exchange_here says what it wrote");
        let changes = source("changes.rs");
        let watch = changes.split("pub(crate) fn watch(").nth(1).and_then(|rest| rest.split("crate::spawn_named").next()).unwrap();
        assert!(!watch.contains("target_os = \"android\""), "a phone's window watches the step's stamps too");
        let emit = changes.split("fn emit(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let topics = emit.split("Kind::Topics =>").nth(1).unwrap();
        assert!(topics.split("Kind::Invoices").next().unwrap().contains("set_tag_looks"), "the topics' word reads the looks again");
    }

    /// Each kind reaches its views: a signal for the views that read it
    /// themselves, the agenda for those with dates or names in it; what came
    /// from elsewhere makes the Rust-made views again.
    #[test]
    fn each_kind_reaches_its_views() {
        for kind in Kind::ALL {
            let h = heard(kind);
            let rust_made = matches!(kind, Kind::Calendars | Kind::Contacts | Kind::Notes | Kind::Accounts);
            assert_eq!(h.signal, !rust_made, "{kind:?}");
            let alone: BTreeSet<Kind> = [kind].into_iter().collect();
            let r = remade(&alone);
            assert!(h.signal || r.pim || r.views || r.work, "{kind:?} reaches no view when it comes from elsewhere");
        }
        assert!(heard(Kind::Papers).agenda && heard(Kind::Money).agenda && heard(Kind::Persons).agenda, "dates and names in the agenda");
        // The tie index reads these beside what the pages read: made again when they change.
        for kind in [Kind::Persons, Kind::Papers, Kind::Letters, Kind::Money, Kind::Agendas, Kind::Sites, Kind::Links, Kind::Projects] {
            assert!(heard(kind).ties, "{kind:?}");
            // An open card's ties may read otherwise: its list asks again, by `links_changed` for a tie itself.
            assert_eq!(heard(kind).tells_cards(kind), kind != Kind::Links, "{kind:?}");
        }
        assert!(!heard(Kind::Invoices).tells_cards(Kind::Invoices) && !heard(Kind::Calendars).tells_cards(Kind::Calendars), "nothing the tie index reads");
        let calendars: BTreeSet<Kind> = [Kind::Calendars].into_iter().collect();
        assert_eq!(remade(&calendars), Remade { pim: true, views: false, work: true });
        // An office's card arrived: its tasks follow its hours, the plan made again.
        assert_eq!(remade(&[Kind::Contacts].into_iter().collect()), Remade { pim: true, views: false, work: true });
        // A draft saved as it is typed tells its views only: nothing read again, the day never planned again (the review of phase 3, F7).
        assert_eq!(heard(Kind::Invoices), Heard { signal: true, agenda: false, loaded: false, ties: false });
        // An issued record, a life or a journal empties the tie index too, which reads them; still no store read again (R15).
        assert_eq!(heard(Kind::Issued), Heard { signal: true, agenda: false, loaded: false, ties: true });
        let invoices: BTreeSet<Kind> = [Kind::Invoices].into_iter().collect();
        assert!(!remade(&invoices).work);
    }

    /// A stamp written again is a kind arrived; one unchanged is not; the
    /// first stamp of a kind counts.
    #[test]
    fn a_stamp_written_again_is_an_arrival() {
        let at = |s: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s);
        let before: Stamps = [(Kind::Calendars, (at(1), 13)), (Kind::Notes, (at(1), 13))].into_iter().collect();
        let now: Stamps = [(Kind::Calendars, (at(2), 13)), (Kind::Notes, (at(1), 13)), (Kind::Links, (at(2), 13))].into_iter().collect();
        assert_eq!(stamps_changed(&before, &now), [Kind::Calendars, Kind::Links].into_iter().collect());
        assert!(stamps_changed(&now, &now).is_empty());
    }

    /// Tasks, events, contacts and notes written in the window by a writer
    /// that made no view again (a rule, an upkeep, the sync, Undo) make their
    /// views again once the burst settles; the views' own writers, which made
    /// them again at or after their last write, are never followed by a second remake.
    #[test]
    fn a_write_no_view_made_again_is_shown_once_settled() {
        let calendars: BTreeSet<Kind> = [Kind::Calendars].into_iter().collect();
        // The task page's own writer: asked at the write's millisecond, nothing more.
        assert_eq!(still_due(&calendars, 100, 100, 100), Remade::default());
        // A rule wrote a task, nobody asked: the tasks and the agenda.
        assert_eq!(still_due(&calendars, 100, 50, 50), Remade { pim: true, views: false, work: true });
        // A contact written while the plan was made again after it: the agenda and the contacts alone.
        let contacts: BTreeSet<Kind> = [Kind::Contacts].into_iter().collect();
        assert_eq!(still_due(&contacts, 100, 50, 150), Remade { pim: true, views: false, work: false });
        // A note: the notes and the tasks' pages, never the agenda.
        let notes: BTreeSet<Kind> = [Kind::Notes].into_iter().collect();
        assert_eq!(still_due(&notes, 100, 0, 0), Remade { pim: false, views: false, work: true });
        // A burst settles once quiet for SETTLE, or after SETTLE_MOST whatever.
        let (quiet, most) = (SETTLE.as_millis() as i64, SETTLE_MOST.as_millis() as i64);
        assert!(!settled_now(0, 0, quiet - 1));
        assert!(settled_now(0, 0, quiet));
        assert!(!settled_now(0, most - 10, most - 1), "still writing, not waited long enough");
        assert!(settled_now(0, most - 10, most), "a long sync shows as it goes");
        assert!(SETTLE_MOST <= std::time::Duration::from_secs(2));
    }

    /// Every kind, from every source, reaches a view: said in the window
    /// (its signal, the agenda, or the settle), from another program or
    /// device (`arrived`: its signal, and the Rust-made views by `remade`).
    /// A new kind that reaches nothing fails here. Accounts alone reach no
    /// view when said in the window: their settings page makes the views again
    /// itself (the next step of docs/client.md, "Every view shows a change at once").
    #[test]
    fn every_kind_from_every_source_reaches_a_view() {
        for kind in Kind::ALL {
            let h = heard(kind);
            let in_window = h.signal || h.agenda || settled(kind);
            assert!(in_window || kind == Kind::Accounts, "{kind:?} said in the window reaches no view");
            let alone: BTreeSet<Kind> = [kind].into_iter().collect();
            let r = remade(&alone);
            assert!(h.signal || r.pim || r.views || r.work, "{kind:?} from another program or device reaches no view");
            // The settle covers exactly the kinds that signal nothing in the window.
            assert_eq!(settled(kind), !h.signal && !h.agenda && kind != Kind::Accounts, "{kind:?}");
        }
        // Every list the sharing keeps says a kind when another device wrote it: none falls to nothing.
        for store in sioul_sync::share::LISTS {
            assert!(!kinds_of(store).is_empty(), "{store}: the sharing wrote it and no view hears");
        }
        assert_eq!(kinds_of(sioul_sync::share::LETTERS_LIST), [Kind::Letters], "letters from another device reach their page");
    }

    /// Regression (live refresh, 12 December 2026): an agent's task edit, in
    /// `sioul mcp`'s process, is a Calendars stamp; the window's watcher,
    /// told of the stamps' folder, sees it at its next look and makes the
    /// tasks (the open task panel listens to them) and the agenda (an open
    /// event card) again. The closest testable form of "within a second": the
    /// stamp is seen at the first look after it, with nothing else to wait for.
    #[test]
    fn an_agent_s_task_edit_shows_in_the_open_view_within_a_second() {
        let dir = std::env::temp_dir().join(format!("sioul-live-refresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let before = sioul_core::changes::stamped_in(&dir);
        // The agent's process says its write: a task is a calendar's item.
        sioul_core::changes::stamp_in(&dir, Kind::Calendars).unwrap();
        let kinds = stamps_changed(&before, &sioul_core::changes::stamped_in(&dir));
        assert_eq!(kinds, [Kind::Calendars].into_iter().collect());
        let r = remade(&kinds);
        assert!(r.work && r.pim, "the tasks and the agenda made again");
        assert!(!r.views, "the Porch and budgets are not made again for a task");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
