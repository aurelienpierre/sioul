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
//! views' own writers are never followed by a second remake. Ties, contacts
//! and persons said here make the Porch, the budgets and the mailbox again
//! the same way (`Heard::views`), the Porch reading them.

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
    /// The Porch, the budgets and the mailbox (`backend::show`) made again
    /// once the burst settles (`settle`), unless they were asked since: the
    /// Porch reads the kind (ties fold mail into projects, the address book
    /// and the persons decide who is known), and its writers here ask no
    /// views (an agent's tie, a project's routes tied again, a sync's
    /// contacts). Since the minute no longer makes them whatever (perf plan
    /// of 24 December 2026, change 3; review 44, R44-1).
    pub views: bool,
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
        // The mailbox, its drafts and the Porch: made again by the window's mail writers as they
        // write (a fetch, a move, a draft saved as it is typed); from elsewhere, by `arrived`.
        Kind::Mail | Kind::Drafts => (false, false, false),
        // Settings: the window's Settings page makes what they shape again as it writes
        // (`change_setting`); from elsewhere, by `arrived` (`settings_arrived`).
        Kind::Hours | Kind::Looks | Kind::Language | Kind::Devices | Kind::Settings => (false, false, false),
    };
    // The tie index reads the persons, papers, letters, money, agendas and sites beside `loaded`.
    let ties = loaded || matches!(kind, Kind::Persons | Kind::Papers | Kind::Letters | Kind::Money | Kind::Agendas | Kind::Sites | Kind::Issued | Kind::Clients);
    Heard { signal, agenda, loaded, ties, views: porch_reads(kind) }
}

/// The kinds the Porch reads that its writers do not make again as they
/// write (`Heard::views`, and `remade` from elsewhere): the ties
/// (`World::load`'s projects with their ties), the address book and the
/// persons (`porch::Senders`: who is known, trusted, in which lane).
pub(crate) fn porch_reads(kind: Kind) -> bool {
    matches!(kind, Kind::Links | Kind::Contacts | Kind::Persons)
}

/// The window listens, from its start: each kind said becomes what its views need.
pub(crate) fn listen(qt: &QtThread, shared: &Arc<Shared>) {
    // Items named by their writer (`changes::said_of`), or one that only its
    // own cards show (a box of a task's notes ticked, `changes::said_item`):
    // the cards that show one of them read it again (`items_changed`),
    // whatever the lists show; the views of the kind hear its own word.
    let (cards, told) = (Mutex::new(qt.clone()), Arc::clone(shared));
    sioul_core::changes::listen_items(move |kind, ids| {
        // The kept reading reads the items named again alone (`sioul_core::kept::Told`).
        if let Ok(mut said) = told.told.lock() {
            said.named(kind, ids);
        }
        if let Ok(qt) = cards.lock() {
            items_heard(&qt, &told, kind, Some(ids));
        }
    });
    let (qt, shared) = (Mutex::new(qt.clone()), Arc::clone(shared));
    sioul_core::changes::listen(move |kind| {
        if let Ok(mut said) = shared.told.lock() {
            said.said(kind);
        }
        let heard = heard(kind);
        // The Porch's own inputs settle too: its views made again once, unless asked since (`still_due`).
        if (settled(kind) || heard.views)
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

/// Items said changed and not told to their cards yet: by kind, those named
/// (None: every card of the kind reads again), gathered until the window's
/// thread tells them (`items_heard`).
pub(crate) type ItemsSaid = BTreeMap<Kind, Option<BTreeSet<String>>>;

/// Named items beyond this, for one kind in one turn of the window's
/// thread, make every card of the kind read again: a long sync's items are
/// not carried one by one to every card.
pub(crate) const ITEMS_NAMED: usize = 64;

/// How long the items said are gathered before their cards are told (design
/// §3.3): a long sync's writes make one word per kind a gathering, never one
/// a turn of the window's thread.
pub(crate) const ITEMS_GATHER: std::time::Duration = std::time::Duration::from_millis(150);

/// `ids` of `kind` (None: every item) gathered for their cards, and told on
/// the window's thread `ITEMS_GATHER` after the first, one word per kind,
/// however many writes said them meanwhile. One thread per gathering, none at rest.
pub(crate) fn items_heard(qt: &QtThread, shared: &Arc<Shared>, kind: Kind, ids: Option<&[String]>) {
    if let Some(ids) = ids {
        keep_said(shared, ids);
    }
    let Ok(mut said) = shared.items_said.lock() else { return };
    let first = said.is_empty();
    gather(said.entry(kind).or_insert_with(|| Some(BTreeSet::new())), ids);
    drop(said);
    if first {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("changes-items", move || {
            std::thread::sleep(ITEMS_GATHER);
            let _ = qt.queue(move |mut sioul| {
                let said = shared.items_said.lock().map(|mut said| std::mem::take(&mut *said)).unwrap_or_default();
                for (kind, ids) in said {
                    sioul.as_mut().items_changed(cxx_qt_lib::QString::from(kind.id()), cxx_qt_lib::QString::from(&items_word(ids.as_ref())));
                }
            });
        });
    }
}

/// `ids` (None: every item) added to what waits for a kind's cards; past
/// `ITEMS_NAMED`, every card of the kind.
pub(crate) fn gather(waiting: &mut Option<BTreeSet<String>>, ids: Option<&[String]>) {
    match (waiting.as_mut(), ids) {
        (Some(named), Some(ids)) => {
            named.extend(ids.iter().cloned());
            if named.len() > ITEMS_NAMED {
                *waiting = None;
            }
        }
        _ => *waiting = None,
    }
}

/// The word the cards read (`items_changed`): the items' names as a JSON
/// list; `[]` for every card of the kind.
pub(crate) fn items_word(ids: Option<&BTreeSet<String>>) -> String {
    serde_json::to_string(&ids.map(|named| named.iter().collect::<Vec<_>>()).unwrap_or_default()).unwrap_or_else(|_| "[]".to_string())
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
        Kind::Clients => sioul.as_mut().clients_changed(),
        Kind::Calendars | Kind::Contacts | Kind::Notes | Kind::Accounts | Kind::Mail | Kind::Drafts => {}
        Kind::Hours | Kind::Looks | Kind::Language | Kind::Devices | Kind::Settings => {}
    }
}

/// The kinds whose views in the window are made again by their writers
/// there, never by their word: the accounts and every other setting (the
/// Settings page, `change_setting`), mail and drafts (the mail's own jobs,
/// and a draft saved as it is typed must make nothing again). Said by
/// another program or another device, they reach their views through `arrived`.
#[cfg(test)]
pub(crate) fn made_by_their_writers(kind: Kind) -> bool {
    matches!(kind, Kind::Accounts | Kind::Mail | Kind::Drafts) || kind.of_settings()
}

/// The kinds a setting's change may say (`changes::config_kinds`): when they
/// come from elsewhere, the pages showing settings read them again
/// (`config_changed`), beside what `remade` makes again.
pub(crate) fn told_as_settings(kind: Kind) -> bool {
    kind.of_settings() || matches!(kind, Kind::Accounts | Kind::Sites | Kind::Topics | Kind::Agendas | Kind::Mail)
}

/// What settings changed elsewhere need beyond the Rust-made views, on the
/// window's thread: the time's mode read again for the hours (what the time
/// is for now, what the Porch asks), the reading's and the tags' looks for
/// the looks, the device's kind for the devices; and the pages showing
/// settings read them again (`config_changed`).
fn settings_arrived(qt: &QtThread, shared: &Arc<Shared>, kinds: &BTreeSet<Kind>) {
    let told: Vec<Kind> = kinds.iter().copied().filter(|kind| told_as_settings(*kind)).collect();
    if told.is_empty() {
        return;
    }
    if told.contains(&Kind::Devices) {
        crate::devicekind::name_in_words();
    }
    // An optional feature switched by an agent or another device: what the window hides read
    // again (review 16 R16-1: the Health page kept the doses until Sioul started again).
    if told.contains(&Kind::Settings) {
        crate::backend::features_now(qt);
    }
    // The hours: what now is for made again off the window's thread, shown when made (`nowkept`).
    if told.contains(&Kind::Hours) {
        crate::nowkept::ask(qt, shared);
    }
    let word = config_word(&told);
    // The looks read here, on the listener's thread, never in the window's closure (io-threads
    // audit #3: each read the configuration on the window's thread).
    // The window's font, when an agent chose one (MCP's `edit_config`), added here first (`face_ready`).
    let looks = told.contains(&Kind::Looks).then(|| {
        // Not once Sioul is closing (`Shared::closing`, set as `flush` begins): the application
        // Qt's font list needs may be going while this thread runs (review 86 R86-4).
        if !shared.closing.load(Ordering::SeqCst) {
            crate::backend::face_ready();
        }
        (crate::backend::reading_json(), crate::backend::tag_looks_json())
    });
    let _ = qt.queue(move |mut sioul| {
        for kind in told {
            match kind {
                Kind::Looks => {
                    if let Some((reading, tags)) = &looks {
                        sioul.as_mut().set_reading(cxx_qt_lib::QString::from(reading));
                        sioul.as_mut().set_tag_looks(cxx_qt_lib::QString::from(tags));
                    }
                }
                Kind::Devices => sioul.as_mut().set_device_kind(cxx_qt_lib::QString::from(crate::devicekind::kind().word())),
                _ => {}
            }
        }
        // Once, whatever came: an open panel reads its rows again once (the configuration
        // from another device says ten kinds, and the panel read them ten times: the review of live-refresh-2).
        sioul.as_mut().config_changed(cxx_qt_lib::QString::from(word));
    });
}

/// The kind `config_changed` says for what came: the one kind, or `settings` for several.
pub(crate) fn config_word(told: &[Kind]) -> &'static str {
    match told {
        [one] => one.id(),
        _ => Kind::Settings.id(),
    }
}

/// The kinds a store of the sharing holds (`sioul_sync::share`'s names);
/// one this table does not know is said, and makes every view again: never
/// nothing (the sharing's own test walks every store, `every_kind_from_every_source_reaches_a_view`).
pub(crate) fn kinds_of(store: &str) -> Vec<Kind> {
    known_kinds_of(store).unwrap_or_else(|| {
        eprintln!("sioul: the sharing wrote {store}, which no view is known to show: every view is made again");
        Kind::ALL.to_vec()
    })
}

/// The kinds a store of the sharing holds, every store named: None for a
/// store this table does not know. An empty list is a store no view made
/// in Rust or told by a kind shows: its pages read it again on `shared_in`.
pub(crate) fn known_kinds_of(store: &str) -> Option<Vec<Kind>> {
    use sioul_sync::share;
    Some(match store {
        share::PERSONS => vec![Kind::Persons],
        // The settings, whichever changed: what each agenda is, the accounts, the sites, the
        // topics, the hours, the looks, the language, the devices, mail's and the others.
        "config/config.toml" => vec![Kind::Agendas, Kind::Accounts, Kind::Sites, Kind::Topics, Kind::Hours, Kind::Looks, Kind::Language, Kind::Devices, Kind::Mail, Kind::Settings],
        // Who is known, blocked, safe, neutral or restricted: the Porch and the mailbox judge again.
        "config/known-senders.txt" | "config/blocked-senders.txt" | "config/safe-senders.txt" | "config/neutral-senders.txt" | "config/restricted-senders.txt" => vec![Kind::Mail],
        // Your word on mail's topics, as your other devices said it.
        share::TOPICS | share::TOPICS_TABLE => vec![Kind::Topics],
        "data/links.toml" => vec![Kind::Links],
        "notes/sioul-cases.toml" | "notes/sioul-projects.toml" => vec![Kind::Projects],
        // Drafts, invoices, their lives and journals; the client profiles.
        // The invoices' folder holds drafts and records alike: both are said when it arrives.
        share::INVOICES => vec![Kind::Invoices, Kind::Issued],
        share::CLIENTS => vec![Kind::Invoices],
        // Clients' files, each whole.
        share::CLIENT_FILES_STORE => vec![Kind::Clients],
        // Mail's drafts, written on another device: the mailbox's drafts and the Porch.
        "data/drafts/" => vec![Kind::Drafts],
        // The supplies' list and every device's movements.
        share::SUPPLIES | share::SUPPLY_MOVES => vec![Kind::Supplies],
        // The medicines' boxes and their movements: a supply's card; the Health page reads its
        // lines again on `shared_in`.
        share::HEALTH_SUPPLIES | share::HEALTH_SUPPLY_MOVES => vec![Kind::Supplies],
        // Your rules and what they did, as your other devices keep them.
        share::RULES | share::RULES_ACTS => vec![Kind::Rules],
        "notes/sioul-budgets.toml" | "notes/sioul-bank.toml" | "notes/sioul-contracts.toml" | share::MOVEMENTS | "state/money.toml" => vec![Kind::Money],
        "notes/sioul-papers.toml" | "files/papers/" => vec![Kind::Papers],
        // The paper letters' list, shared on its own beside the notes folder, their records and their scans.
        share::LETTERS_LIST | share::LETTERS_RECORDS | share::LETTERS_FILES => vec![Kind::Letters],
        // The notes folder, paper letters and notes' own links in it.
        "files/notes/" => vec![Kind::Notes, Kind::Letters, Kind::Links],
        // This device's own calendars and address books, as your other devices keep them.
        "data/calendars/local/" | "state/dav/local/" => vec![Kind::Calendars, Kind::Agendas],
        // Who takes a child's meeting and its kind, as your other devices keep them: its card and its stand-ins.
        share::MEETING_LINES => vec![Kind::Calendars],
        // Your own time around meetings with others, which the agenda's expander, the plan and the
        // meeting's card read; and the time spent (`timelog`), which the plan reads into each task
        // (the review of live-refresh-2, 14 December 2026: they told no view).
        share::OWN_TIME | "data/time/" | "data/time/running.toml" => vec![Kind::Calendars],
        // The turns that ended, which the plan reads for what waits for a turn, and Now's « Done this week ».
        share::TURNS => vec![Kind::Calendars],
        // The tasks in the background, which the plan and Now read.
        share::BACKGROUND => vec![Kind::Calendars],
        // How long your own ways take, which the plan reads.
        share::TRAVEL => vec![Kind::Calendars],
        // Where the person is now: a device in use writes it every three minutes, so no kind says it.
        // The plan and Now follow when the place changed (`work::place_moved`): after an exchange
        // (`arrived_exchange`), else at the window's minute.
        share::WHERE => Vec::new(),
        "data/contacts/local/" => vec![Kind::Contacts],
        // Two cards said not to be the same person: the duplicates the contacts offer.
        share::APART => vec![Kind::Contacts],
        // The lists you left (the Reader's offer to leave one), and the conflicts set aside (the
        // overlaps' warnings), shared since the sync audit (review of 22 December 2026, F-SA1).
        share::UNSUBSCRIBED => vec![Kind::Mail],
        share::SET_ASIDE => vec![Kind::Calendars],
        // What the Porch keeps of your word, the shielded addresses, the spam filter's table and
        // every device's word on spam: the Porch and the mailbox judge again.
        "state/porch.toml" | "state/shield/" | share::SPAM_TABLE | share::SPAM_LABELS | share::SPAM_MOVED | share::SPAM_FLAGGED => vec![Kind::Mail],
        // Read again by their own pages on `shared_in`, or where they are used (no view made in Rust
        // shows them): health, the record of sleep (the Health page's link, the record's view),
        // the days' reviews, the day's state, do-not-disturb, others' keys, the notices' words,
        // the phones' calls, messages and texts.
        "config/dnd-people.toml"
        | "data/health.toml"
        // A medicine's meals, repeats and prescription or not: the Health page's own.
        | share::MEDICINE_EXTRAS
        | "data/health-days.toml"
        | share::GESTURES
        // The Bookmarks page reads its list again (`BookmarksPage.qml`).
        | share::BOOKMARKS_STORE
        | share::BOOKMARK_FOLDERS
        | share::SLEEP
        // A watch's readings: the Health page's line of them reads them again (`HealthPage.qml`).
        | share::READINGS
        // Where your contacts' addresses are: the map, the cards and the events draw them again
        // (`places_changed`, said after the window's exchange).
        | share::PLACES
        | "state/health-state.toml"
        | "state/health-doses.toml"
        | "state/health-reminders.toml"
        | "state/health-back.toml"
        | "data/reviews/"
        | "state/today.toml"
        | "state/quiet.toml"
        | "state/stopped.toml"
        | "state/do-not-disturb.toml"
        | "data/pgp/others/"
        | share::CERTIFICATES
        | "data/pgp/cards/"
        // A mail signature's pictures: read when a message, its preview or the form is drawn.
        | share::SIGNATURES
        | share::NOTICES
        | share::CALLS_LOG
        | share::CALLS_SEEN
        | share::PHONE_MESSAGES_LOG
        | share::PHONE_MESSAGES_SEEN
        | share::PHONE_MESSAGES_LIVE
        | share::PHONE_MESSAGES_ASK
        | share::PHONE_MESSAGES_OUTCOME
        | share::TEXTS_LOG
        | share::TEXTS_SEND
        | share::TEXTS_OUTCOME
        | share::TEXTS_MARKS => Vec::new(),
        _ => return None,
    })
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
        // The hours and any other setting: as the window's own Settings page makes them again (`change_setting`).
        pim: any(&[Kind::Calendars, Kind::Contacts, Kind::Agendas, Kind::Hours, Kind::Settings]),
        // The Porch says the declarations and the invoices not paid yet; it makes the mailbox and its drafts in the same look.
        // What each device is for decides what reaches it now. The ties, the address book and the
        // persons decide a message's project, who is known and its lane (`porch_reads`; review 44, R44-1:
        // an agent's tie or contact waited up to an hour once the minute no longer made the views whatever).
        views: any(&[Kind::Money, Kind::Accounts, Kind::Projects, Kind::Papers, Kind::Letters, Kind::Sites, Kind::Invoices, Kind::Issued, Kind::Mail, Kind::Drafts, Kind::Hours, Kind::Devices, Kind::Settings, Kind::Links, Kind::Contacts, Kind::Persons]),
        // Contacts too: an office's card says the hours its tasks follow (`opening`).
        // Supplies: another device's movements may make a supply low, its task to resupply due (`supplies::upkeep`).
        // The hours: the plan fills them by kind.
        work: any(&[Kind::Calendars, Kind::Contacts, Kind::Notes, Kind::Links, Kind::Projects, Kind::Supplies, Kind::Hours, Kind::Settings]),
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
    views: AtomicI64,
}

impl Asked {
    /// The Porch, the budgets and the mailbox asked now (`backend::show`), or
    /// sure to be within a moment (a mail report's gathering): a making that
    /// begins after this reads every write said before it.
    pub(crate) fn views_now(&self) {
        self.views.store(now_ms(), Ordering::Release);
    }

    /// When the views were last asked (ms since 1970; 0 never): the minute's
    /// net counts its five minutes from there (`nowkept::views_due`).
    pub(crate) fn views_at(&self) -> i64 {
        self.views.load(Ordering::Acquire)
    }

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
/// reach that were last asked before it (`pim`, `work`, `views`, ms). A view
/// asked at the same time or after shows them all already (its job reads
/// afresh). The agenda, the contacts and the tasks for the kinds that signal
/// nothing (`settled`), as from elsewhere; the Porch's views for the kinds it
/// reads (`porch_reads`), and only those: a tie said here makes the Porch
/// again, never the plan (its own writers ask that, as before).
pub(crate) fn still_due(kinds: &BTreeSet<Kind>, said_at: i64, pim: i64, work: i64, views: i64) -> Remade {
    let own: BTreeSet<Kind> = kinds.iter().copied().filter(|kind| settled(*kind)).collect();
    let need = remade(&own);
    let porch = kinds.iter().any(|kind| porch_reads(*kind));
    Remade { pim: need.pim && pim < said_at, views: porch && views < said_at, work: need.work && work < said_at }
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
            let due = still_due(&kinds, last, shared.asked.pim.load(Ordering::Acquire), shared.asked.work.load(Ordering::Acquire), shared.asked.views.load(Ordering::Acquire));
            if due.views {
                crate::backend::show(&qt, &shared);
            }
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

/// What came of one kind from elsewhere: the items named (`Some(empty)`:
/// none named; None: not known, so every card of the kind reads again), and
/// whether only their cards show it (a box of a task's notes ticked by an
/// agent, `changes::said_item`): then no view of the kind is made again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Came {
    pub ids: Option<BTreeSet<String>>,
    pub cards_only: bool,
}

impl Came {
    /// The kind alone, no item named (another program's word without names).
    pub(crate) fn kind() -> Came {
        Came { ids: Some(BTreeSet::new()), cards_only: false }
    }

    /// The kind, its items not known (the sharing, an earlier version put back): every card of the kind reads again.
    pub(crate) fn unknown() -> Came {
        Came { ids: None, cards_only: false }
    }
}

/// What another program said of `kind` since the window last read it, from
/// its lines beside the stamp (`changes::ids_since`): the items named, and
/// whether only their cards show it (every line said so). No line: the kind
/// alone; lines lost: every card.
pub(crate) fn came_of(lines: Option<Vec<sioul_core::changes::IdsLine>>) -> Came {
    match lines {
        None => Came::unknown(),
        Some(lines) if lines.is_empty() => Came::kind(),
        Some(lines) => Came { cards_only: lines.iter().all(|line| line.cards), ids: Some(lines.into_iter().flat_map(|line| line.ids).collect()) },
    }
}

/// These kinds came from elsewhere (the sharing, another program): each
/// said, as its own writer would, and the Rust-made views made again.
pub(crate) fn arrived(qt: &QtThread, shared: &Arc<Shared>, kinds: &BTreeSet<Kind>) {
    arrived_came(qt, shared, &kinds.iter().map(|kind| (*kind, Came::kind())).collect());
}

/// What came from elsewhere, by kind: each kind said, as its own writer
/// would, with the items it named (their cards read them again), and the
/// Rust-made views made again for the kinds whose views show it; a change
/// for its items' cards alone makes no view again.
pub(crate) fn arrived_came(qt: &QtThread, shared: &Arc<Shared>, came: &BTreeMap<Kind, Came>) {
    let kinds = said_came(qt, shared, came);
    if kinds.is_empty() {
        return;
    }
    make_again(qt, shared, remade(&kinds));
    after_came(qt, shared, &kinds);
}

/// Each kind of `came` said, as its own writer would, the items' cards told;
/// the kinds whose views show the change (not those for cards alone).
fn said_came(qt: &QtThread, shared: &Arc<Shared>, came: &BTreeMap<Kind, Came>) -> BTreeSet<Kind> {
    for (kind, what) in came {
        let ids: Vec<String> = what.ids.iter().flatten().cloned().collect();
        if what.cards_only {
            // A box of a task's notes ticked elsewhere: what shows its notes from the plan's read reads them from its file (`work::fresher_notes`).
            if *kind == Kind::Calendars {
                sioul_core::timeline::note_written();
                if let Ok(mut ticked) = shared.ticked.lock() {
                    for id in &ids {
                        ticked.insert(id.clone(), sioul_core::timeline::written());
                    }
                }
            }
            items_heard(qt, shared, *kind, Some(ids.as_slice()));
            continue;
        }
        sioul_core::changes::said_of(*kind, &ids);
        if what.ids.is_none() {
            items_heard(qt, shared, *kind, None);
        }
    }
    came.iter().filter(|(_, what)| !what.cards_only).map(|(kind, _)| *kind).collect()
}

/// The Rust-made views `remade` names asked once each, the work from a fresh read.
fn make_again(qt: &QtThread, shared: &Arc<Shared>, remade: Remade) {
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
}

/// What follows the views for kinds come from elsewhere: the mailbox's
/// topics, the rules' and papers' settling, the settings' pages.
fn after_came(qt: &QtThread, shared: &Arc<Shared>, kinds: &BTreeSet<Kind>) {
    // The mailbox's rows carry their topic.
    if kinds.contains(&Kind::Topics) {
        crate::mail::show_mail(qt, shared);
    }
    // What another device's rules did or undid, and papers kept unchecked: settled here (`arrivals`).
    if kinds.contains(&Kind::Rules) || kinds.contains(&Kind::Papers) {
        crate::arrivals::settle(qt, shared);
    }
    // Settings: the time's mode, the looks, the device's kind, and the pages showing settings.
    settings_arrived(qt, shared, kinds);
}

/// What the sharing wrote here, said by kind, each once; which items it
/// wrote is not known, so every open card of those kinds reads again.
pub(crate) fn arrived_stores(qt: &QtThread, shared: &Arc<Shared>, written: &BTreeSet<String>) {
    arrived_came(qt, shared, &kinds_written(written).into_iter().map(|kind| (kind, Came::unknown())).collect());
}

/// What the window's own exchange wrote, as `arrived_stores` says it, the
/// notes named by their paths in the notes (`notes`, from the exchange's
/// files: `notes_named`): their cards read them, and the kept reading reads
/// them alone, with no walk of the notes after it (item 16, 25 December
/// 2026: « notes » said without names after every exchange made a phone
/// walk its 3 044 folders, 7 to 11 s each). Notes written but none named
/// stay said without names: walked, as before.
///
/// Every view is made again, whatever it wrote (the Porch reads stores no
/// kind names), and asked here alone, once: asked by the exchange before and
/// after this too, each exchange that brought something made the plan two or
/// three times on a phone, half a second each (30 December 2026).
///
/// But where the person is, written alone: every three minutes by each device
/// in use, mostly to say that it still sees the same place. The plan and Now
/// are then made again only when the place changed (`work::place_moved`).
pub(crate) fn arrived_exchange(qt: &QtThread, shared: &Arc<Shared>, written: &BTreeSet<String>, notes: &[String]) {
    if place_alone(written) {
        crate::work::place_moved(qt, shared);
        return;
    }
    let kinds = said_came(qt, shared, &came_of_exchange(written, notes));
    make_again(qt, shared, Remade { pim: true, views: true, work: true });
    after_came(qt, shared, &kinds);
}

/// Whether an exchange wrote where the person is and nothing else.
fn place_alone(written: &BTreeSet<String>) -> bool {
    !written.is_empty() && written.iter().all(|store| store == sioul_sync::share::WHERE)
}

/// Each kind an exchange wrote, the notes with their names when known (`arrived_exchange`).
pub(crate) fn came_of_exchange(written: &BTreeSet<String>, notes: &[String]) -> BTreeMap<Kind, Came> {
    kinds_written(written)
        .into_iter()
        .map(|kind| {
            let came = if kind == Kind::Notes && !notes.is_empty() { Came { ids: Some(notes.iter().cloned().collect()), cards_only: false } } else { Came::unknown() };
            (kind, came)
        })
        .collect()
}

/// The notes among the files an exchange wrote (`share::Outcome::paths`),
/// by their paths in the notes under `root` (`/` between folders, as
/// `kept::Told` names them); files elsewhere left out.
pub(crate) fn notes_named(root: Option<&std::path::Path>, paths: &BTreeSet<std::path::PathBuf>) -> Vec<String> {
    let Some(root) = root else { return Vec::new() };
    paths
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .filter(|relative| !relative.as_os_str().is_empty())
        .map(|relative| relative.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/"))
        .collect()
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
    brought_into(&sioul_core::changes::stamps_dir(), written);
}

/// `brought`, its stamps in `dir`.
fn brought_into(dir: &std::path::Path, written: &BTreeSet<String>) {
    brought_through(dir, written, |kind| sioul_core::changes::brought_in(dir, kind));
}

/// `brought_into`, each kind handed to `bring`, which says whether the
/// window's listener in this process took it (else it was stamped for the
/// window of another process). The views' stamp, which the watcher of this
/// process's window or of the other's hears alike, is written for what the
/// Porch reads that is no kind (review 44, R44-1), and for a kind taken here
/// whose word (`heard`) leaves the views as they were: its writers in the
/// window ask them, an exchange asks nothing (review 46, R46-2: a dose's
/// alarm brought a sender made trusted, and the phone's Porch waited for the
/// minute's net). Never for kinds stamped: their own stamps make the views
/// there (`arrived_came`), and a second ask could make a second making.
fn brought_through(dir: &std::path::Path, written: &BTreeSet<String>, bring: impl Fn(Kind) -> bool) {
    let mut views = written.iter().any(|store| porch_alone_reads(store));
    for kind in kinds_written(written) {
        if bring(kind) && views_unheard(kind) {
            views = true;
        }
    }
    if views {
        let _ = sioul_core::changes::stamp_views_in(dir);
    }
}

/// Whether the views (the Porch, the budgets, the mailbox: `remade`, and the
/// mailbox's topics) read `kind`, and its word in the window (`heard`) does not
/// make them again.
fn views_unheard(kind: Kind) -> bool {
    (remade(&BTreeSet::from([kind])).views || kind == Kind::Topics) && !heard(kind).views
}

/// The stores no kind names (`known_kinds_of` gives them none) that the
/// Porch reads as it is made (`backend::compute`): the people always let
/// through (`everywhere::People`, the matrix's « Always through ») and the
/// notices' words (`notices::apply_mail`). The window's own exchange makes the
/// views again whenever it wrote anything; an exchange beside it stamps them
/// (`brought`).
pub(crate) fn porch_alone_reads(store: &str) -> bool {
    store == "config/dnd-people.toml" || store == sioul_sync::share::NOTICES
}

/// A kind's stamp: its file's time and size (`changes::stamped_in`).
#[cfg(test)]
type Stamps = BTreeMap<Kind, (std::time::SystemTime, u64)>;

/// The kinds whose stamp changed between two looks: written again, or
/// stamped for the first time.
#[cfg(test)]
pub(crate) fn stamps_changed(before: &Stamps, now: &Stamps) -> BTreeSet<Kind> {
    now.iter().filter(|(kind, stamp)| before.get(kind) != Some(stamp)).map(|(kind, _)| *kind).collect()
}

/// Every stamp of the folder by its name (`changes::listed_in`): the kinds' and the agents' journal's.
type Listed = BTreeMap<String, (std::time::SystemTime, u64)>;

/// The names whose stamp changed between two looks.
pub(crate) fn names_changed(before: &Listed, now: &Listed) -> BTreeSet<String> {
    now.iter().filter(|(name, stamp)| before.get(*name) != Some(stamp)).map(|(name, _)| name.clone()).collect()
}

/// What another program said since the last look, from the stamps that
/// moved (`changed`): each kind with the items its lines name
/// (`changes::ids_since`, read from `offsets`, which move on).
pub(crate) fn came_from_stamps(dir: &std::path::Path, changed: &BTreeSet<String>, offsets: &mut BTreeMap<Kind, u64>) -> BTreeMap<Kind, Came> {
    Kind::ALL
        .into_iter()
        .filter(|kind| changed.contains(kind.id()))
        .map(|kind| {
            let offset = offsets.get(&kind).copied().unwrap_or(0);
            let (lines, next) = sioul_core::changes::ids_since(dir, kind, offset);
            offsets.insert(kind, next);
            (kind, came_of(lines))
        })
        .collect()
}

/// Folders of the notes watched at most: past it, the notes are not watched
/// (a notes folder that big shows another program's changes when its view
/// is next read, as before), and the log says so once.
pub(crate) const MOST_FOLDERS: usize = 4096;

/// A folder watched for other programs' changes: the kind its files hold,
/// the folder their names are taken from (the notes' root: a note is named
/// by its path there; a calendar's or an address book's item by its file's
/// whole path), and its files as last seen (their time and size).
#[derive(Debug, Clone)]
pub(crate) struct Seen {
    pub kind: Kind,
    pub root: Option<std::path::PathBuf>,
    pub files: BTreeMap<String, (std::time::SystemTime, u64)>,
}

/// What the disk's watcher found of one kind and has not said yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Found {
    /// Each file's names, one group per file: a note's path in the notes; an
    /// item's path and its UID. A file one of whose names Sioul told is its own.
    pub files: Vec<Vec<String>>,
    /// A file made or gone, a folder made or gone, or a calendar's or an
    /// address book's item: the lists change. A note's text alone reaches
    /// its card alone, never the plan (the review of live-refresh-2: agents
    /// writing reports under the notes made the Tasks job read everything
    /// again every second or two).
    pub listed: bool,
    /// A folder of the notes made past `MOST_FOLDERS`, left unwatched
    /// (`Disk::left_out`): what it holds no name will say, so the notes are
    /// said without names too, and walked once (review 50, R50-7). Every
    /// other folder made or gone is named (`notes::folder_named`, among
    /// `files`) and looked at once by the kept reading (review 52, R52-1:
    /// until then a folder no note named walked the notes, and so did most
    /// folders made or removed with their notes).
    pub folders: bool,
    /// When the watch was told of the first change and of the last (ms).
    pub first: i64,
    pub last: i64,
}

/// Files changed on the disk by another program (an editor on a note, a
/// drive's app syncing the notes, a tool writing a calendar's folder):
/// this device's plain folders of the notes (their notes alone, `is_note`) and of
/// its calendars and address books, watched by the stamps' watcher
/// (`Told`), each folder told of a change compared with what was seen of
/// it. What changed is said once quiet (`DISK_QUIET`, `DISK_MOST`), so
/// that what Sioul's own writers said meanwhile (here, or another program's
/// stamps) is never said twice (`said_here`).
#[derive(Debug, Default)]
pub(crate) struct Disk {
    pub folders: BTreeMap<std::path::PathBuf, Seen>,
    pub pending: BTreeMap<Kind, Found>,
    /// Folders made below since they were first listed: listed again once
    /// watched, so that a file written before the watch is not missed.
    pub fresh: BTreeSet<std::path::PathBuf>,
    /// Folders never watched, nor anything below them: Sioul's papers and
    /// letters kept in the notes, which their own writers say.
    pub skip: BTreeSet<std::path::PathBuf>,
    /// Folders of the notes made once `MOST_FOLDERS` were watched, left
    /// unwatched: while any is, the watch no longer answers for the notes
    /// (`full`, `notes_answered`; review 50, R50-7). Each is said once, when
    /// first left out, and named gone when its parent no longer lists it;
    /// never « made » again at each listing of its parent (review 52, R52-3:
    /// every return to the front walked a phone's notes).
    pub left_out: BTreeSet<std::path::PathBuf>,
}

/// A change found on the disk is said once quiet this long (two looks)…
pub(crate) const DISK_QUIET: i64 = 2 * LOOK_MS;
/// …or this long after its first, whatever: a long burst (agents writing reports) makes one word in ten seconds at most.
pub(crate) const DISK_MOST: i64 = 10 * LOOK_MS;

/// Whether `name` is a note the watcher names: every file the notes hold
/// (`notes::kind_of_file`: Markdown and `.txt`, pictures, PDFs, sounds,
/// office documents), as the kept reading reads them and the Notes page
/// shows them; never Sioul's lists beside the notes (`sioul-*.toml`), which
/// their own writers say. Until review 50 (R50-3) Markdown alone: since the
/// watch's names are the kept reading's list of what another program wrote
/// there, a PDF saved by a browser or a `.txt` note from another app waited
/// for the hourly walk.
fn is_note(name: &str) -> bool {
    sioul_core::notes::kind_of_file(name).is_some()
}

/// A folder's files and the folders in it, as the disk holds them now: hidden
/// names and files half written (`.new`, `.tmp`) left out; of a notes
/// folder (`notes`), its notes alone (`is_note`), and none of the folders
/// the notes' walk leaves out (`notes::skipped_name`: `node_modules`, `target`).
fn listed_folder(dir: &std::path::Path, notes: bool) -> (BTreeMap<String, (std::time::SystemTime, u64)>, Vec<std::path::PathBuf>) {
    listing(dir, notes).unwrap_or_default()
}

/// `listed_folder`, none when the folder could not be listed.
fn listing(dir: &std::path::Path, notes: bool) -> Option<(BTreeMap<String, (std::time::SystemTime, u64)>, Vec<std::path::PathBuf>)> {
    use crate::files::Probe as _;
    let (mut files, mut folders) = (BTreeMap::new(), Vec::new());
    let entries = crate::files::read_dir(dir).ok()?;
    for entry in entries.filter_map(Result::ok) {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else { continue };
        if name.starts_with('.') || name.ends_with(".new") || name.ends_with(".tmp") {
            continue;
        }
        let path = entry.path();
        // A folder by its listing's entry (a link alone asked of the disk): each entry was
        // asked apart before, then asked again for its time (perf, 16 December 2026).
        let folder = entry.file_type().is_ok_and(|kind| if kind.is_symlink() { path.present_dir() } else { kind.present_dir() });
        if folder {
            if notes && sioul_core::notes::skipped_name(&name) {
                continue;
            }
            folders.push(path);
        } else if (!notes || is_note(&name))
            && let Ok(meta) = entry.metadata()
            && let Ok(time) = meta.modified()
        {
            files.insert(name, (time, meta.len()));
        }
    }
    Some((files, folders))
}

/// What another program's files are named by, for the cards (`changes::said_of`'s names):
/// a note by its path in the notes, `/` between folders; an item by its file's path and its UID.
fn disk_ids(seen: &Seen, dir: &std::path::Path, name: &str) -> Vec<String> {
    let path = dir.join(name);
    match (&seen.root, seen.kind) {
        (Some(root), Kind::Notes) => path.strip_prefix(root).map(|rel| vec![rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")]).unwrap_or_default(),
        _ => {
            let text = crate::files::read_to_string(&path).ok();
            sioul_core::vdir::item_ids(&path, text.as_deref())
        }
    }
}

/// The changes between what was seen of a folder and what it holds `now`,
/// noted pending for its kind (told at `woke`, ms): each file written, made
/// or gone, named; made or gone, the lists change (`Found::listed`), as
/// any change of a calendar's or an address book's item does.
fn note_changes(pending: &mut BTreeMap<Kind, Found>, seen: &Seen, dir: &std::path::Path, now: &BTreeMap<String, (std::time::SystemTime, u64)>, woke: i64) {
    let written: Vec<&String> = now.iter().filter(|(name, stamp)| seen.files.get(*name).is_some_and(|was| was != *stamp)).map(|(name, _)| name).collect();
    let made_or_gone: Vec<&String> = now.keys().filter(|name| !seen.files.contains_key(*name)).chain(seen.files.keys().filter(|name| !now.contains_key(*name))).collect();
    if written.is_empty() && made_or_gone.is_empty() {
        return;
    }
    let found = pending.entry(seen.kind).or_insert_with(|| Found { first: woke, last: woke, ..Found::default() });
    found.last = found.last.max(woke);
    found.listed |= !made_or_gone.is_empty() || seen.kind != Kind::Notes;
    for name in written.into_iter().chain(made_or_gone) {
        found.files.push(disk_ids(seen, dir, name));
    }
}

/// A folder of the notes made or gone, `dir`, named in what is pending
/// (told at `woke`, ms) by its path in the notes and a `/`
/// (`notes::folder_named`, as Sioul's own acts name theirs): the kept
/// reading looks at it once, never walks the notes for it; the lists change.
fn note_folder(pending: &mut BTreeMap<Kind, Found>, seen: &Seen, dir: &std::path::Path, woke: i64) {
    let Some(relative) = seen.root.as_ref().and_then(|root| dir.strip_prefix(root).ok()).map(|rel| rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")).filter(|rel| !rel.is_empty()) else { return };
    let found = pending.entry(Kind::Notes).or_insert_with(|| Found { first: woke, last: woke, ..Found::default() });
    found.last = found.last.max(woke);
    found.listed = true;
    found.files.push(vec![sioul_core::notes::folder_named(&relative)]);
}

impl Disk {
    /// The folders to watch: the notes' root and every folder below it but
    /// hidden ones and those of `skip` (Sioul's papers and letters kept
    /// there), at most `MOST_FOLDERS`; each calendar's and address book's
    /// folder of this device; a sealed folder never (only Sioul writes there,
    /// and says so). Each listed once, as it is now: what is there is not
    /// news. On Linux and Android alone (inotify): on Windows a folder
    /// watched cannot be renamed or moved while Sioul runs, and each look
    /// opens every file of a folder told; macOS tells of nothing. There,
    /// another program's files show when their view is next read, as before.
    ///
    /// `walked`: the local index's walk of the same notes folder, made a
    /// moment ago (`Kept::notes_walked`): its folders and its notes' times
    /// taken from it, the folder not walked a second time at start.
    pub(crate) fn plan(notes: Option<std::path::PathBuf>, collections: Vec<(Kind, std::path::PathBuf)>, skip: BTreeSet<std::path::PathBuf>, walked: Option<&sioul_core::notes::Walk>) -> Disk {
        let mut disk = Disk { skip, ..Disk::default() };
        if !cfg!(any(target_os = "linux", target_os = "android")) {
            return disk;
        }
        let plain = |dir: &std::path::Path| !crate::files::is_sealed(dir);
        if let Some(root) = notes.as_ref().filter(|root| plain(root.as_path()))
            && let Some(walk) = walked
        {
            let skipped = |dir: &std::path::Path| disk.skip.iter().any(|skip| dir.starts_with(skip));
            let mut by_dir: BTreeMap<std::path::PathBuf, BTreeMap<String, (std::time::SystemTime, u64)>> = BTreeMap::new();
            by_dir.insert(root.clone(), BTreeMap::new());
            for folder in &walk.folders {
                let dir = root.join(folder);
                if !skipped(&dir) {
                    by_dir.entry(dir).or_default();
                }
            }
            for file in walk.files.iter().filter(|f| is_note(&f.name)) {
                let Some(dir) = file.path.parent().filter(|dir| !skipped(dir)) else { continue };
                if let Some(meta) = &file.metadata
                    && let Ok(time) = meta.modified()
                {
                    by_dir.entry(dir.to_path_buf()).or_default().insert(file.name.clone(), (time, meta.len()));
                }
            }
            if by_dir.len() > MOST_FOLDERS {
                eprintln!("sioul: more than {MOST_FOLDERS} folders of notes: another program's changes to them show when their view is next read");
            } else {
                for (dir, files) in by_dir {
                    disk.folders.insert(dir, Seen { kind: Kind::Notes, root: Some(root.clone()), files });
                }
            }
        } else if let Some(root) = notes.filter(|root| plain(root.as_path())) {
            let mut todo = vec![root.clone()];
            while let Some(dir) = todo.pop() {
                if disk.folders.len() >= MOST_FOLDERS {
                    eprintln!("sioul: more than {MOST_FOLDERS} folders of notes: another program's changes to them show when their view is next read");
                    disk.folders.retain(|_, seen| seen.kind != Kind::Notes);
                    break;
                }
                let (files, below) = listed_folder(&dir, true);
                todo.extend(below.into_iter().filter(|folder| !disk.skip.contains(folder)));
                disk.folders.insert(dir, Seen { kind: Kind::Notes, root: Some(root.clone()), files });
            }
        }
        for (kind, dir) in collections.into_iter().filter(|(_, dir)| plain(dir.as_path())) {
            let (files, _) = listed_folder(&dir, false);
            disk.folders.insert(dir, Seen { kind, root: None, files });
        }
        disk
    }

    /// The folders watched.
    pub(crate) fn places(&self) -> BTreeSet<std::path::PathBuf> {
        self.folders.keys().cloned().collect()
    }

    /// A folder of the notes left unwatched (`left_out`): the watch does not answer for the notes.
    pub(crate) fn full(&self) -> bool {
        !self.left_out.is_empty()
    }

    /// This plan made again as `new` (a calendar made, the notes' folder
    /// moved): what was pending is kept, and each folder in both is compared
    /// between what was seen and what `new` listed, so that nothing written
    /// meanwhile is taken for what was already there (the review of
    /// live-refresh-2, 14 December 2026).
    pub(crate) fn replanned(self, mut new: Disk, woke: i64) -> Disk {
        new.pending = self.pending;
        for (dir, was) in &self.folders {
            if let Some(now) = new.folders.get(dir).map(|seen| seen.files.clone()) {
                note_changes(&mut new.pending, was, dir, &now, woke);
            }
        }
        new
    }

    /// The changes quiet since `DISK_QUIET` or found `DISK_MOST` ago, taken
    /// (`now`, ms): Sioul's own writers' words have come meanwhile.
    pub(crate) fn take_due(&mut self, now: i64) -> BTreeMap<Kind, Found> {
        let due: Vec<Kind> = self.pending.iter().filter(|(_, found)| now - found.last >= DISK_QUIET || now - found.first >= DISK_MOST).map(|(kind, _)| *kind).collect();
        due.into_iter().filter_map(|kind| Some((kind, self.pending.remove(&kind)?))).collect()
    }

    /// The folders told of a change (`all`: every folder), each compared with
    /// what was seen of it (`note_changes`): a notes folder made below is
    /// watched from now on and listed again once watched (`fresh`), its
    /// notes pending; one gone is let go, its notes gone. Each folder of the
    /// notes made or gone is named (`note_folder`), empty or not, so the kept
    /// reading looks at it once rather than walk the notes (review 52,
    /// R52-1). A notes folder that cannot be listed while it is still there
    /// stays as seen, its notes not taken for gone. `woke`: when the watch
    /// was told (ms).
    pub(crate) fn told(&mut self, folders: &BTreeSet<std::path::PathBuf>, all: bool, woke: i64) {
        let looked: Vec<std::path::PathBuf> = if all { self.folders.keys().cloned().collect() } else { folders.iter().filter(|dir| self.folders.contains_key(*dir)).cloned().collect() };
        let mut todo = looked;
        while let Some(dir) = todo.pop() {
            let Some(seen) = self.folders.get(&dir).cloned() else { continue };
            let notes = seen.kind == Kind::Notes;
            // A folder gone lists as empty (its files gone); one of the notes still there that will
            // not list (a passing refusal) is left as it was seen.
            let Some((now, below)) = listing(&dir, notes).or_else(|| (!notes || !crate::files::is_dir(&dir)).then(Default::default)) else { continue };
            note_changes(&mut self.pending, &seen, &dir, &now, woke);
            if let Some(kept) = self.folders.get_mut(&dir) {
                kept.files = now;
            }
            if !notes {
                continue;
            }
            // Folders gone below (moved, removed): let go, and every folder under them, each named
            // gone; their notes are gone.
            let gone: Vec<std::path::PathBuf> = self.folders.keys().filter(|folder| folder.parent() == Some(dir.as_path()) && !below.contains(*folder)).cloned().collect();
            for folder in gone {
                let under: Vec<(std::path::PathBuf, Seen)> = self.folders.iter().filter(|(kept, _)| kept.starts_with(&folder)).map(|(kept, seen)| (kept.clone(), seen.clone())).collect();
                for (kept, was) in &under {
                    note_changes(&mut self.pending, was, kept, &BTreeMap::new(), woke);
                    note_folder(&mut self.pending, was, kept, woke);
                }
                self.folders.retain(|kept, _| !kept.starts_with(&folder));
                self.fresh.retain(|kept| !kept.starts_with(&folder));
                self.left_out.retain(|kept| !kept.starts_with(&folder));
            }
            // A folder left unwatched gone below: named gone, and the watch may answer again.
            let gone_out: Vec<std::path::PathBuf> = self.left_out.iter().filter(|folder| folder.parent() == Some(dir.as_path()) && !below.contains(*folder)).cloned().collect();
            for folder in gone_out {
                self.left_out.retain(|kept| !kept.starts_with(&folder));
                note_folder(&mut self.pending, &seen, &folder, woke);
            }
            let made: Vec<std::path::PathBuf> = below.into_iter().filter(|folder| !self.folders.contains_key(folder) && !self.skip.contains(folder) && !self.left_out.contains(folder)).collect();
            for folder in made {
                note_folder(&mut self.pending, &seen, &folder, woke);
                if self.folders.len() >= MOST_FOLDERS {
                    // Not watched: what another program writes there is not named, so the notes are
                    // looked at as where no watch answers for them, and walked once now. Kept apart,
                    // so that the next listing of its parent does not find it made again (R52-3).
                    if self.left_out.is_empty() {
                        eprintln!("sioul: more than {MOST_FOLDERS} folders watched: another program's changes to the notes show when they are next walked");
                    }
                    self.left_out.insert(folder);
                    if let Some(found) = self.pending.get_mut(&Kind::Notes) {
                        found.folders = true;
                    }
                    continue;
                }
                // A folder made below (or moved in): its notes are new, read at once, and again once watched.
                self.folders.insert(folder.clone(), Seen { kind: Kind::Notes, root: seen.root.clone(), files: BTreeMap::new() });
                self.fresh.insert(folder.clone());
                todo.push(folder);
            }
        }
    }
}

/// A look's least time apart (`watch`).
pub(crate) const LOOK_MS: i64 = 1000;

/// Names told to the cards this long ago or less are Sioul's own (`said_here`).
const SAID_HERE_MS: i64 = 30_000;

/// Names told to their cards (`items_heard`), kept a few seconds with when
/// (ms): the disk's watcher leaves out what Sioul's own writers said.
pub(crate) type SaidHere = BTreeMap<String, i64>;

/// `ids` told now, kept for the disk's watcher; the old ones dropped once many.
fn keep_said(shared: &Shared, ids: &[String]) {
    let Ok(mut here) = shared.said_here.lock() else { return };
    let now = now_ms();
    for id in ids {
        here.insert(id.clone(), now);
    }
    if here.len() > 4 * ITEMS_NAMED * 16 {
        here.retain(|_, at| now - *at < SAID_HERE_MS);
    }
}

/// Another program's files changed on the disk, said once quiet
/// (`Disk::take_due`): the files one of whose names Sioul's own writers
/// told around that time left out (`others_only`: the window's writes,
/// another program's stamps, a box of a task's notes ticked); the items'
/// cards told; the Rust-made views made again for their kinds, a note's
/// text alone excepted (`Found::listed`), unless one was asked after the
/// watch was told (`still_due`: the sharing's own arrival, say, made them
/// again already).
pub(crate) fn disk_arrived(qt: &QtThread, shared: &Arc<Shared>, due: BTreeMap<Kind, Found>) {
    let here: SaidHere = shared.said_here.lock().map(|said| said.clone()).unwrap_or_default();
    let mut remake = Remade::default();
    for (kind, found) in due {
        let names = others_only(found.files, &here, found.first);
        // A folder of the notes left unwatched past the most: the notes said without names,
        // walked once (review 50, R50-7); every other folder is named (review 52, R52-1).
        let folders = kind == Kind::Notes && found.folders;
        if names.is_empty() && !folders {
            continue;
        }
        // The kept reading reads them alone at its next update (`sioul_core::kept::Told`): the
        // watch's names are the list of what other programs changed, so that a look at
        // everything need not walk the notes (item 16, 25 December 2026). Until then they
        // reached the cards alone, and the reading waited for its next walk.
        if let Ok(mut told) = shared.told.lock() {
            told_of_disk(&mut told, kind, &names, folders);
        }
        eprintln!("sioul: changes: another program wrote {} of {} here, named to the reading{}", names.len(), kind.id(), if folders { ", and a folder left unwatched" } else { "" });
        if !names.is_empty() {
            items_heard(qt, shared, kind, Some(names.as_slice()));
        }
        if !found.listed {
            continue;
        }
        let need = still_due(&[kind].into_iter().collect(), found.first, shared.asked.pim.load(Ordering::Acquire), shared.asked.work.load(Ordering::Acquire), shared.asked.views.load(Ordering::Acquire));
        remake.pim |= need.pim;
        remake.work |= need.work;
        // A card of the address book written by another program: who is known on the Porch.
        remake.views |= need.views;
    }
    if remake.views {
        crate::backend::show(qt, shared);
    }
    if remake.work {
        if let Ok(mut cache) = shared.loaded.lock() {
            *cache = None;
        }
        crate::work::show_work(qt, shared);
    }
    if remake.pim {
        crate::pim::show_pim(qt, shared);
    }
}

/// What the watch found of `kind` said to the kept reading (`disk_arrived`):
/// the kind said and its `names` named, a pair as the window's own
/// listeners say them (`listen`, `listen_items`), so that a word said
/// without names before the next update still counts as one
/// (`Told::unnamed`: the said outnumber the named). Review 50, R50-5: the
/// watch named without saying, and its names masked a word without names
/// (a PDF saved into the notes, a folder made by Sioul), whose walk waited
/// for the hourly net. `folders`: a folder left unwatched (`Found::folders`),
/// said without names: the kind is walked.
pub(crate) fn told_of_disk(told: &mut sioul_core::kept::Told, kind: Kind, names: &[String], folders: bool) {
    if !names.is_empty() {
        told.said(kind);
        told.named(kind, names);
    }
    if folders {
        told.said(kind);
    }
}

/// The names of the files among `files` (one group of names each) that
/// Sioul's own writers did not tell from two looks before `first` on (ms,
/// when the watch was told of the first change): another program's alone.
/// A file is Sioul's own when any of its names was told (a tick names its
/// task by its UID, the file by its path: the review of live-refresh-2). A
/// file Sioul told well before and changed again since is another's.
pub(crate) fn others_only(files: Vec<Vec<String>>, here: &SaidHere, first: i64) -> Vec<String> {
    let own = |name: &String| here.get(name).is_some_and(|at| *at >= first - 2 * LOOK_MS);
    let mut names: Vec<String> = files.into_iter().filter(|names| !names.iter().any(&own)).flatten().collect();
    names.sort();
    names.dedup();
    names
}

/// Whether the watch answers for the notes (`Shared::notes_watched`): its
/// plan holds the notes' folders (none on a system with no watch, past
/// `MOST_FOLDERS`, or a sealed notes folder) and no folder made since was
/// left unwatched for want of room (`Disk::full`), `watches` says each is
/// watched, and no folder it leaves out lies in the notes (Sioul's papers'
/// and letters' folders kept there before the lists moved: their writers
/// say papers and letters, not the notes' names), as `present` finds them.
/// A look at everything then walks no note: the watch names what another
/// program writes there (`disk_arrived`).
pub(crate) fn notes_answered(disk: &Disk, watches: impl Fn(&std::path::Path) -> bool, present: impl Fn(&std::path::Path) -> bool) -> bool {
    if disk.full() {
        return false;
    }
    let notes: Vec<(&std::path::PathBuf, &Seen)> = disk.folders.iter().filter(|(_, seen)| seen.kind == Kind::Notes).collect();
    let roots: BTreeSet<&std::path::PathBuf> = notes.iter().filter_map(|(_, seen)| seen.root.as_ref()).collect();
    let left_out = disk.skip.iter().any(|skip| roots.iter().any(|root| skip.starts_with(root) && skip != *root) && present(skip));
    !notes.is_empty() && notes.iter().all(|(dir, _)| watches(dir)) && !left_out
}

/// The folders the disk's watcher watches now: the notes' root (from the
/// settings), but the papers' and letters' folders kept there, and this
/// device's calendars and address books.
fn disk_now(shared: &Shared) -> Disk {
    let config = crate::backend::load_config();
    let collections = [(Kind::Calendars, sioul_core::vdir::Kind::Calendars), (Kind::Contacts, sioul_core::vdir::Kind::Contacts)]
        .into_iter()
        .flat_map(|(kind, of)| sioul_core::vdir::every_collection(of).into_iter().map(move |c| (kind, c.dir)))
        .collect();
    let notes = config.notes_root_path();
    let mut skip: BTreeSet<std::path::PathBuf> = [config.papers_folder(), config.letters_folder()].into_iter().collect();
    if let Some(root) = &notes {
        skip.extend([root.join(sioul_core::papers::FOLDER), root.join(sioul_core::letters::FOLDER)]);
    }
    // The local index's walk of the notes made a moment ago (the start's), taken rather than
    // walking the folder again; none when its lock is held or the walk is older.
    let walked = notes.as_deref().and_then(|root| shared.kept.try_lock().ok().and_then(|kept| kept.notes_walked(root, WALK_FRESH)));
    Disk::plan(notes, collections, skip, walked.as_deref())
}

/// How recent the local index's walk of the notes must be for the watch's plan to take it (`disk_now`).
const WALK_FRESH: std::time::Duration = std::time::Duration::from_secs(30);

/// Whether what came from another program makes the disk's folders planned
/// again: the agendas or the settings (a calendar made or taken out, the
/// notes' folder moved), or an address book's word naming no card (an
/// address book made or taken out: `vdir::collection_said`). An item
/// written never does: each contact a sync writes walked the whole notes
/// again (the review of live-refresh-2).
pub(crate) fn replans(came: &BTreeMap<Kind, Came>) -> bool {
    came.iter().any(|(kind, what)| match kind {
        Kind::Agendas | Kind::Settings => true,
        Kind::Contacts => !what.cards_only && what.ids.as_ref().is_none_or(BTreeSet::is_empty),
        _ => false,
    })
}

/// While the window shows, the stamps another program leaves (the command
/// line, `sioul mcp`) looked at: a kind stamped again arrived, with the
/// items its lines name, and the agents' journal moved is read for Undo
/// (`agents::Journal`). Those of before the window started are not news.
/// Where the system tells of changes in their folder (`share::Told`:
/// inotify, `ReadDirectoryChangesW` on Windows; a sealed folder where its
/// changes are written, `files::change_places`; a folder not made yet, from
/// the nearest one above it, `changes::watch_places`), looked at when told,
/// and once a minute whatever; elsewhere, every second as before. Hidden,
/// every watch let go and nothing read until the window shows again (a
/// phone's Sioul put away: `share::wait_shown`), so that the window shown
/// again looks at once. On a phone too: a program reaching its files (an
/// agent over USB, the background service's steps) leaves the same stamps.
pub(crate) fn watch(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("changes-watch", move || {
        let dir = sioul_core::changes::stamps_dir();
        let mut before = sioul_core::changes::listed_in(&dir);
        // What other programs named before this window started is not news: its views read afresh.
        sioul_core::changes::ids_start(&dir);
        let mut offsets: BTreeMap<Kind, u64> = BTreeMap::new();
        // What an AI agent changed: said with Undo, what it changed while the window was closed first.
        let mut journal = crate::agents::Journal::open(&qt, &shared);
        let mut told = crate::share::Told::new();
        let mut watched = false;
        let mut looked = std::time::Instant::now();
        // Files changed on the disk by another program: the folders, planned at the first
        // look (and again when the agendas, the address books or the settings change), only where
        // the system tells of changes; looked at again whole once shown again.
        let mut disk = Disk::default();
        let (mut planned, mut away) = (false, false);
        loop {
            if let Some(told) = told.as_mut().filter(|_| watched) {
                // A change found on the disk is said a look later: then a second at most.
                told.wait(if disk.pending.is_empty() { std::time::Duration::from_secs(60) } else { std::time::Duration::from_millis(LOOK_MS.unsigned_abs()) });
            }
            let woke = now_ms();
            // Never two looks within a second (other sealed files share the folders watched).
            std::thread::sleep(std::time::Duration::from_secs(1).saturating_sub(looked.elapsed()));
            looked = std::time::Instant::now();
            if !crate::share::window_shown() {
                // Nothing held open nor left unanswered while hidden (review of 0.3.0, W5).
                if let Some(told) = told.as_mut() {
                    told.let_go();
                }
                watched = false;
                away = true;
                // Nothing read until shown again: no look on a clock while away.
                crate::share::wait_shown(std::time::Duration::from_secs(3600));
                continue;
            }
            if told.is_some() && !planned {
                // What was pending is kept, and what changed meanwhile found (`Disk::replanned`).
                disk = std::mem::take(&mut disk).replanned(disk_now(&shared), woke);
                planned = true;
            }
            // Watched before the look: a stamp written after it is told. A
            // folder not made yet, from the nearest one above it (`watch_places`).
            if let Some(told) = told.as_mut() {
                let places = sioul_core::changes::watch_places(&dir);
                let mut all = places.clone();
                all.extend(disk.places());
                told.watch(&all);
                // A folder of the disk's not watched (the system's limit) makes no look on a clock.
                watched = !places.is_empty() && places.iter().all(|place| told.watches(place));
                // Whether it answers for the notes now: every folder of theirs watched (none over
                // `MOST_FOLDERS`, none the system refused). Kept while hidden: shown again, every
                // folder is listed again (`away`), what changed meanwhile named (item 16).
                shared.notes_watched.store(notes_answered(&disk, |dir| told.watches(dir), |dir| crate::files::is_dir(dir)), Ordering::SeqCst);
                let mut heard = told.take_told();
                // Folders made below, watched now: listed again, what was written before their watch found.
                heard.folders.extend(std::mem::take(&mut disk.fresh));
                // The notes' folders told of a change: the exchange lists them again at its next
                // look, a note written in place by another program included, without waiting for
                // its whole listing (`share::told_folders`).
                let notes_told: Vec<std::path::PathBuf> = disk.folders.iter().filter(|(dir, seen)| seen.kind == Kind::Notes && (heard.all || heard.folders.contains(*dir))).map(|(dir, _)| dir.clone()).collect();
                if !notes_told.is_empty() {
                    sioul_sync::share::told_folders(&notes_told);
                    // Out of the notes' listing kept for the sharing's first look too (`Kept::notes_told`):
                    // waited for, on this thread of the watch's own, never taken as unchanged.
                    if let Ok(mut kept) = shared.kept.lock() {
                        kept.notes_told(&notes_told);
                    }
                }
                // Shown again: what changed while away, every folder looked at.
                let back = std::mem::take(&mut away);
                let relisting = std::time::Instant::now();
                disk.told(&heard.folders, heard.all || back, woke);
                // Its cost on a phone, where each folder's listing takes milliseconds (item 16).
                if back || heard.all {
                    eprintln!("sioul-perf: changes: every folder watched listed again ({}): {} folders in {} ms", if back { "shown again" } else { "the system's count of changes lost" }, disk.folders.len(), relisting.elapsed().as_millis());
                }
            }
            let now = sioul_core::changes::listed_in(&dir);
            let changed = names_changed(&before, &now);
            before = now;
            if !changed.is_empty() {
                let came = came_from_stamps(&dir, &changed, &mut offsets);
                if replans(&came) {
                    planned = false;
                }
                arrived_came(&qt, &shared, &came);
                if changed.contains(sioul_core::changes::JOURNAL) {
                    journal.heard(&qt, &shared);
                }
                // What the Porch reads that is no kind, brought beside the window (`brought`).
                if changed.contains(sioul_core::changes::VIEWS) {
                    crate::backend::show(&qt, &shared);
                }
            }
            let due = disk.take_due(now_ms());
            if !due.is_empty() {
                disk_arrived(&qt, &shared, due);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 16 R16-1: settings changed by an agent or another device (a feature switched)
    /// make the window read its features again, so the Health page never keeps doses that are
    /// no longer reminded; a feature's key is said as `Settings`.
    #[test]
    fn a_feature_switched_elsewhere_is_read_again() {
        assert_eq!(sioul_core::changes::config_kinds("features"), &[Kind::Settings]);
        let source = include_str!("changes.rs");
        let arrived = source.split("fn settings_arrived(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(arrived.contains("told.contains(&Kind::Settings)") && arrived.contains("features_now(qt)"), "{arrived}");
    }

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
        let settings = [Kind::Agendas, Kind::Accounts, Kind::Sites, Kind::Topics, Kind::Hours, Kind::Looks, Kind::Language, Kind::Devices, Kind::Mail, Kind::Settings];
        assert_eq!(kinds, [Kind::Persons, Kind::Papers, Kind::Money].into_iter().chain(settings).collect());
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

    /// The invoices' folder of the sharing is named by its one constant (`share::INVOICES`,
    /// review 61 R61-7): the sharing's whole folders, the kinds said when it arrives and what
    /// the window does after an exchange never spell it out, so that none of them misses it if
    /// it moves.
    #[test]
    fn the_invoices_folder_is_named_once() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let literal = ["\"data/", "invoices/\""].concat();
        for file in ["../sioul-sync/src/share.rs", "src/changes.rs", "src/share.rs"] {
            let text = std::fs::read_to_string(dir.join(file)).unwrap();
            let code = text.split("\nmod tests {").next().unwrap().split("#[cfg(test)]\nmod tests").next().unwrap();
            let named: Vec<&str> = code.lines().filter(|l| l.contains(&literal) && !l.trim_start().starts_with("//")).collect();
            let allowed = usize::from(file.ends_with("sioul-sync/src/share.rs"));
            assert_eq!(named.len(), allowed, "{file}: {named:?}");
            assert!(named.iter().all(|l| l.contains("pub const INVOICES")), "{file}: {named:?}");
        }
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
        let here = share.split("\nfn exchange_counting(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (after, brought) = (here.find("exchanged(hours, outcome, began);").unwrap(), here.find("crate::changes::brought(&outcome.written)").expect("exchange_here says what it wrote"));
        assert!(after < brought, "after `exchanged` (F-SA2)");
        let core = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sioul-core/src/changes.rs")).unwrap();
        let brought_in = core.split("fn brought_to(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(!brought_in.contains("said("), "never through `said`: no rule's signal for another device's records (F-SA2)");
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
            let rust_made = matches!(kind, Kind::Calendars | Kind::Contacts | Kind::Notes) || made_by_their_writers(kind);
            assert_eq!(h.signal, !rust_made, "{kind:?}");
            let alone: BTreeSet<Kind> = [kind].into_iter().collect();
            let r = remade(&alone);
            assert!(h.signal || r.pim || r.views || r.work || told_as_settings(kind), "{kind:?} reaches no view when it comes from elsewhere");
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
        // An office's card arrived: its tasks follow its hours, the plan made again; who is known on the Porch (R44-1).
        assert_eq!(remade(&[Kind::Contacts].into_iter().collect()), Remade { pim: true, views: true, work: true });
        // A draft saved as it is typed tells its views only: nothing read again, the day never planned again (the review of phase 3, F7).
        assert_eq!(heard(Kind::Invoices), Heard { signal: true, agenda: false, loaded: false, ties: false, views: false });
        // An issued record, a life or a journal empties the tie index too, which reads them; still no store read again (R15).
        assert_eq!(heard(Kind::Issued), Heard { signal: true, agenda: false, loaded: false, ties: true, views: false });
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
        assert_eq!(still_due(&calendars, 100, 100, 100, 100), Remade::default());
        // A rule wrote a task, nobody asked: the tasks and the agenda; never the Porch, which reads no task.
        assert_eq!(still_due(&calendars, 100, 50, 50, 0), Remade { pim: true, views: false, work: true });
        // A contact written while the plan and the Porch were made again after it: the agenda and the contacts alone.
        let contacts: BTreeSet<Kind> = [Kind::Contacts].into_iter().collect();
        assert_eq!(still_due(&contacts, 100, 50, 150, 150), Remade { pim: true, views: false, work: false });
        // A note: the notes and the tasks' pages, never the agenda.
        let notes: BTreeSet<Kind> = [Kind::Notes].into_iter().collect();
        assert_eq!(still_due(&notes, 100, 0, 0, 0), Remade { pim: false, views: false, work: true });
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
    /// A new kind that reaches nothing fails here. The kinds whose window
    /// writers make their views themselves (`made_by_their_writers`: the
    /// accounts, mail, drafts) reach no view when said in the window, and
    /// every other source reaches theirs.
    ///
    /// Every store the sharing keeps, in both layouts of the lists and with
    /// every part on, is named in its table (`known_kinds_of`): a new store
    /// fails here until it says which kinds it holds, or that its pages read
    /// it again themselves (the table had a silent default before 13
    /// December 2026: the drafts and the senders' lists told no view).
    #[test]
    fn every_kind_from_every_source_reaches_a_view() {
        for kind in Kind::ALL {
            let h = heard(kind);
            let in_window = h.signal || h.agenda || settled(kind);
            assert!(in_window || made_by_their_writers(kind), "{kind:?} said in the window reaches no view");
            let alone: BTreeSet<Kind> = [kind].into_iter().collect();
            let r = remade(&alone);
            assert!(h.signal || r.pim || r.views || r.work || told_as_settings(kind), "{kind:?} from another program or device reaches no view");
            // The settle covers exactly the kinds that signal nothing in the window.
            assert_eq!(settled(kind), !h.signal && !h.agenda && !made_by_their_writers(kind), "{kind:?}");
        }
        // Every list the sharing keeps says a kind when another device wrote it: none falls to nothing.
        for store in sioul_sync::share::LISTS {
            assert!(!kinds_of(store).is_empty(), "{store}: the sharing wrote it and no view hears");
        }
        assert_eq!(kinds_of(sioul_sync::share::LETTERS_LIST), [Kind::Letters], "letters from another device reach their page");
        // Every store of both layouts, every part on: named.
        let roots = sioul_sync::share::Roots { config: "config".into(), data: "data".into(), state: "state".into() };
        let config = sioul_core::config::Config { notes_root: Some("notes".into()), ..Default::default() };
        let moved = sioul_core::config::Config { storage: sioul_core::storage::Storage { moved: 1, from: "notes".into(), ..Default::default() }, papers: sioul_core::config::PaperSettings { folder: Some("/papers".into()) }, letters: sioul_core::config::LetterSettings { folder: Some("/letters".into()), inbox: None, ..Default::default() }, ..config.clone() };
        let mut names: BTreeSet<String> = BTreeSet::new();
        for layout in [&config, &moved] {
            names.extend(sioul_sync::share::stores_of(layout, &roots, &|_| true).into_iter().map(|store| store.name));
        }
        assert!(names.len() > 40, "the sharing's stores, listed: {names:?}");
        let unknown: Vec<&String> = names.iter().filter(|name| known_kinds_of(name).is_none()).collect();
        assert!(unknown.is_empty(), "stores the sharing writes that no view is known to show (name their kinds in `known_kinds_of`): {unknown:?}");
        assert_eq!(kinds_of("data/drafts/"), [Kind::Drafts], "drafts from another device reach the mailbox");
        // Regression (the review of live-refresh-2): your own time around meetings and the time
        // spent, which the agenda and the plan read, reach them from another device.
        for store in [sioul_sync::share::OWN_TIME, "data/time/", "data/time/running.toml", sioul_sync::share::BACKGROUND] {
            assert_eq!(kinds_of(store), [Kind::Calendars], "{store}");
        }
        assert_eq!(kinds_of("config/blocked-senders.txt"), [Kind::Mail], "the senders' lists: the Porch judges again");
        assert_eq!(kinds_of("state/a-store-from-a-later-version/"), Kind::ALL.to_vec(), "a store no table knows: every view, never nothing");
        writers_say_their_kinds();
        programs_tell_the_window();
        cards_hear_their_items();
    }

    /// The text of the function that starts with `head` in `text` (its first
    /// line's own indentation closes it), or "" when there is none.
    fn body_of(text: &str, head: &str) -> String {
        let Some(at) = text.find(head) else { return String::new() };
        let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
        let indent: String = text[line..at].chars().take_while(|c| c.is_whitespace()).collect();
        let end = text[at..].find(&format!("\n{indent}}}\n")).map_or(text.len(), |end| at + end);
        text[at..end].to_string()
    }

    /// The guard's writers (live refresh, 13 December 2026): every kind has
    /// its doors, the one place each of its stores is written through, and
    /// each door says its kind once written. A new kind fails until its door
    /// is named here; a door that stops saying its kind fails; the settings'
    /// kinds are said by the configuration's one writer for the keys that
    /// changed (`changes::config_kinds`). The raw writers around the vdir's
    /// doors are guarded by `agenda::tests::no_writer_of_an_event_goes_around_the_rule`.
    fn writers_say_their_kinds() {
        let core = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sioul-core/src");
        let source = |file: &str| std::fs::read_to_string(core.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let doors: &[(Kind, &str, &str)] = &[
            (Kind::Persons, "persons.rs", "pub fn save("),
            (Kind::Agendas, "vdir.rs", "fn collection_said("),
            (Kind::Calendars, "vdir.rs", "fn counted_as("),
            // State files the agenda and the plan read beside the calendars (the review of live-refresh-2).
            // Your own time's every write: `set` → `update` → `try_update` → `set_locked` (below).
            (Kind::Calendars, "own_time.rs", "pub fn try_update("),
            (Kind::Calendars, "meeting_lines.rs", "fn write("),
            (Kind::Contacts, "vdir.rs", "fn counted_as("),
            (Kind::Papers, "papers.rs", "pub fn save("),
            (Kind::Letters, "letters.rs", "pub fn save("),
            (Kind::Money, "budget.rs", "fn write_ledger("),
            (Kind::Money, "bank.rs", "pub fn save("),
            (Kind::Money, "contracts.rs", "pub fn save("),
            (Kind::Notes, "notes.rs", "pub fn write("),
            (Kind::Links, "links.rs", "pub fn save("),
            (Kind::Projects, "projects.rs", "fn write_doc("),
            (Kind::Topics, "topics/labels.rs", "pub fn append("),
            (Kind::Invoices, "invoice/mod.rs", "pub fn save_draft("),
            (Kind::Issued, "invoice/series.rs", "pub fn save("),
            (Kind::Supplies, "supplies.rs", "fn change_as("),
            (Kind::Rules, "wiring/store.rs", "pub fn change<R>("),
            (Kind::Clients, "clients/record.rs", "pub fn change("),
            (Kind::Mail, "maildir.rs", "pub fn store("),
            (Kind::Mail, "maildir.rs", "pub fn set_flags("),
            (Kind::Mail, "maildir.rs", "pub fn move_into("),
            (Kind::Drafts, "compose.rs", "pub fn save("),
            (Kind::Drafts, "compose.rs", "pub fn discard("),
        ];
        for &(kind, file, head) in doors {
            let body = body_of(&source(file), head);
            assert!(!body.is_empty(), "{file}: no {head}");
            assert!(body.contains("changes::said") && body.contains(&format!("Kind::{kind:?}")), "{file} {head} writes {kind:?} and says it not");
        }
        // Your own time has one write, which says it: `set` and `update` go through `try_update`,
        // and the write itself (`set_locked`) is called there alone (review 38 R38-9 made the chain).
        let own = source("own_time.rs");
        let own = &own[..own.find("#[cfg(test)]\nmod tests").unwrap_or(own.len())];
        assert!(body_of(own, "pub fn set(").contains("update(") && body_of(own, "pub fn update(").contains("try_update("), "own_time.rs: set and update write through try_update");
        assert_eq!(own.matches("set_locked(").count(), 2, "own_time.rs: set_locked, its definition and its one call in try_update");
        assert!(body_of(own, "pub fn try_update(").contains("set_locked("), "own_time.rs: try_update writes through set_locked");
        // The configuration's one writer says the kinds of what changed; every settings' kind is one a key says.
        let config = body_of(&source("config.rs"), "pub(crate) fn write_document(");
        assert!(config.contains("changed_kinds(") && config.contains("crate::changes::said(kind)"), "the configuration's writer says what changed");
        let keyed: BTreeSet<Kind> = ["account", "site", "topic", "agenda", "window", "theme", "language", "device", "mail", "a-key-of-a-later-version"].iter().flat_map(|key| sioul_core::changes::config_kinds(key).iter().copied()).collect();
        for kind in Kind::ALL {
            let door = doors.iter().any(|(of, _, _)| *of == kind) || keyed.contains(&kind);
            assert!(door, "{kind:?}: name its door (the place that writes it and says it) in this table");
        }
    }

    /// Every program that writes Sioul's files tells the window: the window
    /// listens (`changes::listen`), a program without one stamps
    /// (`changes::stamp_for_the_window`): the command line and `sioul mcp`,
    /// and a phone's background service. A new program fails until placed.
    fn programs_tell_the_window() {
        let crates = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        let read = |path: &std::path::Path| std::fs::read_to_string(path).unwrap_or_default();
        let mut mains: Vec<std::path::PathBuf> = Vec::new();
        for entry in std::fs::read_dir(&crates).unwrap().flatten() {
            let src = entry.path().join("src");
            mains.push(src.join("main.rs"));
            if let Ok(bins) = std::fs::read_dir(src.join("bin")) {
                mains.extend(bins.flatten().map(|bin| bin.path()));
            }
        }
        mains.retain(|path| std::fs::metadata(path).is_ok());
        let named: Vec<String> = mains.iter().map(|path| path.strip_prefix(&crates).unwrap_or(path).to_string_lossy().replace('\\', "/")).collect();
        let mut sorted = named.clone();
        sorted.sort();
        assert_eq!(sorted, ["sioul-app/src/main.rs", "sioul-cli/src/main.rs"], "a new program: say how it tells the window (it listens, or it stamps)");
        assert!(read(&crates.join("sioul-app/src/main.rs")).contains("sioul_app::run()"), "the window");
        assert!(read(&crates.join("sioul-app/src/backend.rs")).contains("crate::changes::listen(&self.qt_thread(), &self.shared())"), "the window listens");
        assert!(read(&crates.join("sioul-cli/src/main.rs")).contains("sioul_core::changes::stamp_for_the_window()"), "the command line and `sioul mcp` stamp");
        let service = body_of(&read(&crates.join("sioul-app/src/steps.rs")), "pub extern \"C\" fn sioul_steps_in_service(");
        assert!(service.contains("stamp_for_the_window()"), "a phone's background service stamps");
    }

    /// The views of items hear their items' word: every kind whose writes name
    /// their items (`vdir::item_ids`, `notes::write`, a draft's id) has a card
    /// that reads its item again on `items_changed` for that kind; the pages
    /// of settings hear `config_changed`.
    fn cards_hear_their_items() {
        let qml = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml");
        let read = |file: &str| std::fs::read_to_string(qml.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        for (kind, cards) in [(Kind::Calendars, &["TaskPanel.qml", "EventCard.qml"][..]), (Kind::Contacts, &["ThingCard.qml"][..]), (Kind::Notes, &["NotesPage.qml"][..])] {
            for &card in cards {
                let text = read(card);
                let heard = text.split("function onItemsChanged(kind, keys)").nth(1).unwrap_or_default();
                assert!(heard.contains(&format!("\"{}\"", kind.id())), "{card} reads its {kind:?} item again on items_changed");
            }
        }
        assert!(read("SettingsPanel.qml").contains("function onConfigChanged("), "settings changed elsewhere reach their page");
    }

    /// Live refresh (13 December 2026): what another program said of a kind
    /// comes with the items its lines name (`came_of`): a write the lists
    /// show makes the views again and names its items for their cards; a
    /// tick for its cards alone makes no view again; no line is the kind
    /// alone; lines lost are every card. Read through the stamps' folder as
    /// the watcher reads it, a kind whose stamp did not move yet waits for
    /// it, and its place in the lines moves on.
    #[test]
    fn what_another_program_named_reaches_its_cards() {
        use sioul_core::changes::IdsLine;
        assert_eq!(came_of(None), Came::unknown());
        assert_eq!(came_of(Some(Vec::new())), Came::kind());
        let edit = IdsLine { ids: vec!["/c/t.ics".into(), "t".into()], cards: false };
        let tick = IdsLine { ids: vec!["u".into()], cards: true };
        assert_eq!(came_of(Some(vec![tick.clone()])), Came { ids: Some(["u".to_string()].into_iter().collect()), cards_only: true });
        let both = came_of(Some(vec![edit, tick]));
        assert!(!both.cards_only, "one write the lists show: the views too");
        assert_eq!(both.ids.map(|ids| ids.len()), Some(3));
        let dir = std::env::temp_dir().join(format!("sioul-came-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        sioul_core::changes::note_ids_in(&dir, Kind::Calendars, &["/c/t.ics".into(), "t".into()], false).unwrap();
        sioul_core::changes::stamp_in(&dir, Kind::Calendars).unwrap();
        // Named, its stamp not written yet: it waits for it.
        sioul_core::changes::note_ids_in(&dir, Kind::Contacts, &["/b/c.vcf".into()], false).unwrap();
        let changed = names_changed(&Listed::new(), &sioul_core::changes::listed_in(&dir));
        let mut offsets = BTreeMap::new();
        let came = came_from_stamps(&dir, &changed, &mut offsets);
        assert_eq!(came.keys().copied().collect::<Vec<_>>(), [Kind::Calendars]);
        assert!(came[&Kind::Calendars].ids.as_ref().is_some_and(|ids| ids.contains("t") && ids.contains("/c/t.ics")), "{came:?}");
        assert!(!came[&Kind::Calendars].cards_only);
        assert!(offsets[&Kind::Calendars] > 0, "its place moved on");
        assert!(remade(&came.keys().copied().collect()).work, "the tasks made again for an edit the lists show");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live refresh (13 December 2026): an agent's draft (`draft_message`,
    /// `draft_reply` save it through `Draft::save`, which says `Drafts`) or
    /// another program's mail moved (`Mail`) reaches the mailbox, its
    /// drafts and the Porch (`backend::show` makes them in one look); in the
    /// window, the mail's own writers make them, and a draft saved as it is
    /// typed makes nothing again.
    #[test]
    fn an_agent_s_draft_reaches_the_mailbox_and_the_porch() {
        for kind in [Kind::Mail, Kind::Drafts] {
            assert_eq!(heard(kind), Heard::default(), "{kind:?} in the window: its writers make its views");
            assert!(made_by_their_writers(kind) && !settled(kind));
            assert_eq!(remade(&[kind].into_iter().collect()), Remade { pim: false, views: true, work: false }, "{kind:?} from elsewhere: the mailbox and the Porch");
        }
        let dir = std::env::temp_dir().join(format!("sioul-draft-stamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        sioul_core::changes::note_ids_in(&dir, Kind::Drafts, &["d-1".into()], false).unwrap();
        sioul_core::changes::stamp_in(&dir, Kind::Drafts).unwrap();
        let came = came_from_stamps(&dir, &names_changed(&Listed::new(), &sioul_core::changes::listed_in(&dir)), &mut BTreeMap::new());
        assert_eq!(came.get(&Kind::Drafts), Some(&Came { ids: Some(["d-1".to_string()].into_iter().collect()), cards_only: false }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live refresh (13 December 2026): settings have kinds (the hours, the
    /// looks, the language, the devices, any other setting), said by the
    /// configuration's one writer for the keys that changed
    /// (`config::write_document`, `changes::config_kinds`). From another
    /// program (an agent's `hours`, `edit_config`, `devices`) or device they
    /// reach the views they shape and the pages showing settings
    /// (`config_changed`); in the window, the Settings page makes them itself.
    #[test]
    fn a_setting_changed_elsewhere_reaches_the_views_showing_it() {
        let settings = [Kind::Hours, Kind::Looks, Kind::Language, Kind::Devices, Kind::Settings];
        for kind in settings {
            assert!(kind.of_settings() && made_by_their_writers(kind) && told_as_settings(kind), "{kind:?}");
            assert_eq!(heard(kind), Heard::default(), "{kind:?}: the Settings page makes its views itself");
        }
        // The hours: what the time is for, the plan, the agenda, the Porch's asks.
        assert_eq!(remade(&[Kind::Hours].into_iter().collect()), Remade { pim: true, views: true, work: true });
        // The looks and the language: the window's own values, nothing made in Rust again.
        assert_eq!(remade(&[Kind::Looks, Kind::Language].into_iter().collect()), Remade::default());
        assert_eq!(remade(&[Kind::Devices].into_iter().collect()), Remade { pim: false, views: true, work: false });
        // Every kind a setting may say is told to the pages showing settings.
        for key in ["account", "site", "topic", "agenda", "window", "theme", "language", "device", "mail", "planning", "a-key-of-a-later-version"] {
            for kind in sioul_core::changes::config_kinds(key) {
                assert!(told_as_settings(*kind), "{key}: {kind:?} reaches no page of settings");
            }
        }
        assert!(sioul_core::changes::config_kinds("format").is_empty(), "the settings' format mark shows nowhere");
        // Said once whatever came (the configuration from another device holds ten kinds).
        assert_eq!((config_word(&[Kind::Hours]), config_word(&[Kind::Hours, Kind::Looks, Kind::Agendas])), ("hours", "settings"));
        // The window's own writers listen to their own words.
        let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml").join("SettingsPanel.qml")).unwrap();
        assert!(source.contains("function onConfigChanged("), "Settings' panel reads its rows again when they change elsewhere");
    }

    /// Live refresh (13 December 2026): a phone's window listens to the
    /// stamps as a computer's does (it returned at once before: "a phone has
    /// no other program writing Sioul's files"), so that an agent reaching
    /// the phone's files over USB, or the background service's steps (a
    /// process of their own, which now stamp what they write), show while
    /// Sioul is on the screen. Put away, the watcher waits to be shown again
    /// (`share::wait_shown`): no look on a clock, and every watch let go.
    #[test]
    fn a_phone_listens_to_the_stamps() {
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        let body = |text: &str, head: &str| text.split(head).nth(1).and_then(|rest| rest.split("\n}\n").next()).map(str::to_string).unwrap_or_default();
        let watch = body(&source("changes.rs"), "pub(crate) fn watch(");
        assert!(!watch.is_empty() && !watch.contains("android"), "a phone's window watches the stamps: {watch}");
        let hidden = watch.split("if !crate::share::window_shown() {").nth(1).and_then(|rest| rest.split("continue;").next()).unwrap_or_default();
        assert!(hidden.contains("told.let_go()") && hidden.contains("crate::share::wait_shown("), "put away: every watch let go, and no clock but being shown again");
        let service = body(&source("steps.rs"), "pub extern \"C\" fn sioul_steps_in_service()");
        assert!(service.contains("sioul_core::changes::stamp_for_the_window()"), "the background service stamps what it writes");
    }

    /// Live refresh (13 December 2026): files changed on the disk by another
    /// program (an editor on a note, a drive's app, a tool writing a
    /// calendar's folder) are seen by the folder the system told of
    /// (`Disk::told`): the notes' Markdown and their folders but hidden ones
    /// and Sioul's papers and letters, this device's calendars; a note named
    /// by its path in the notes, a calendar's item by its file and UID; a
    /// folder made below watched, listed again once watched, its notes new;
    /// one removed let go and its notes gone; said once quiet (`take_due`),
    /// every folder looked at when the window is shown again. A note's text
    /// alone reaches its card alone (`Found::listed`).
    /// The watch's plan made from the local index's walk of the notes (the
    /// start's, `Kept::notes_walked`) is the plan made by listing the folder
    /// itself: the same folders watched, the same notes and times, the
    /// folders to skip left out (16 December 2026: one walk at start, not two).
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn the_watch_s_plan_from_the_index_s_walk_is_the_plan_listed() {
        let base = std::env::temp_dir().join(format!("sioul-disk-walked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let notes = base.join("notes");
        for dir in [notes.join("sub/deeper"), notes.join(".hidden"), notes.join("papers"), notes.join("empty")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (path, text) in [("a.md", "a"), ("sub/b.md", "b"), ("sub/deeper/c.md", "c"), (".hidden/d.md", "d"), ("papers/id.md", "id"), ("sub/picture.png", "png")] {
            std::fs::write(notes.join(path), text).unwrap();
        }
        let skip: BTreeSet<std::path::PathBuf> = [notes.join("papers")].into_iter().collect();
        let walk = sioul_core::notes::Vault::walk(&notes);
        let listed = Disk::plan(Some(notes.clone()), Vec::new(), skip.clone(), None);
        let walked = Disk::plan(Some(notes.clone()), Vec::new(), skip.clone(), Some(&walk));
        // From the one listing of the folder the index makes at start (`notes::RawListing`) too.
        let from_listing = sioul_core::notes::RawListing::walk(&notes).walk_of_notes().unwrap();
        let shared = Disk::plan(Some(notes.clone()), Vec::new(), skip, Some(&from_listing));
        let view = |disk: &Disk| disk.folders.iter().map(|(dir, seen)| (dir.clone(), seen.files.clone())).collect::<BTreeMap<_, _>>();
        assert_eq!(view(&walked), view(&listed));
        assert_eq!(view(&shared), view(&listed));
        assert!(!walked.folders.contains_key(&notes.join("papers")) && walked.folders.contains_key(&notes.join("empty")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn a_file_changed_by_another_program_is_seen_by_its_folder() {
        let base = std::env::temp_dir().join(format!("sioul-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (notes, cal) = (base.join("notes"), base.join("cal"));
        for dir in [notes.join("sub"), notes.join(".hidden"), notes.join("papers"), cal.clone()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(notes.join("a.md"), "a").unwrap();
        std::fs::write(notes.join("sub/b.md"), "b").unwrap();
        std::fs::write(notes.join(".hidden/c.md"), "c").unwrap();
        std::fs::write(notes.join("papers/id.md"), "papers").unwrap();
        let ics = |uid: &str, summary: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{summary}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        std::fs::write(cal.join("one.ics"), ics("one-uid", "One")).unwrap();
        let skip: BTreeSet<std::path::PathBuf> = [notes.join("papers")].into_iter().collect();
        let mut disk = Disk::plan(Some(notes.clone()), vec![(Kind::Calendars, cal.clone())], skip, None);
        assert_eq!(disk.places(), [notes.clone(), notes.join("sub"), cal.clone()].into_iter().collect::<BTreeSet<_>>(), "hidden folders and Sioul's papers left out");
        assert!(disk.pending.is_empty(), "what is there is not news");
        // A note's text written by another program: its card alone, no list changed.
        std::fs::write(notes.join("sub/b.md"), "b, changed elsewhere").unwrap();
        // Sioul's own lists beside the notes are never named (their writers say them).
        std::fs::write(notes.join("sioul-budgets.toml"), "x = 1").unwrap();
        disk.told(&[notes.join("sub"), notes.clone()].into(), false, 1_000);
        assert_eq!(disk.pending.get(&Kind::Notes), Some(&Found { files: vec![vec!["sub/b.md".to_string()]], listed: false, folders: false, first: 1_000, last: 1_000 }));
        // A folder made below with its note: watched, its note new, the list changed; listed again once watched.
        std::fs::create_dir(notes.join("new")).unwrap();
        std::fs::write(notes.join("new/d.md"), "d").unwrap();
        disk.told(&[notes.clone()].into(), false, 1_500);
        assert!(disk.folders.contains_key(&notes.join("new")) && disk.fresh.contains(&notes.join("new")));
        let found = &disk.pending[&Kind::Notes];
        assert!(found.files.contains(&vec!["new/d.md".to_string()]) && found.listed && (found.first, found.last) == (1_000, 1_500));
        std::fs::write(notes.join("new/e.md"), "e, before its watch").unwrap();
        let fresh: BTreeSet<std::path::PathBuf> = std::mem::take(&mut disk.fresh);
        disk.told(&fresh, false, 1_600);
        assert!(disk.pending[&Kind::Notes].files.contains(&vec!["new/e.md".to_string()]), "written before its watch: found");
        // A folder removed: let go, its notes gone.
        std::fs::remove_dir_all(notes.join("sub")).unwrap();
        disk.told(&[notes.clone()].into(), false, 1_700);
        assert!(!disk.folders.contains_key(&notes.join("sub")));
        assert!(disk.pending[&Kind::Notes].files.iter().filter(|names| names == &&vec!["sub/b.md".to_string()]).count() >= 2, "written, then gone");
        // A calendar's item written: its path and its UID, for the event's card and the task's; the lists change.
        std::fs::write(cal.join("one.ics"), ics("one-uid", "One, moved elsewhere")).unwrap();
        disk.told(&[cal.clone()].into(), false, 2_000);
        assert_eq!(disk.pending[&Kind::Calendars], Found { files: vec![vec![cal.join("one.ics").display().to_string(), "one-uid".to_string()]], listed: true, folders: false, first: 2_000, last: 2_000 });
        // Said once quiet (two looks), or ten seconds after the first whatever.
        assert!(disk.take_due(3_699).is_empty(), "the notes were told of last at 1.7 s");
        assert_eq!(disk.take_due(3_700).keys().copied().collect::<Vec<_>>(), [Kind::Notes]);
        assert_eq!(disk.take_due(4_000).keys().copied().collect::<Vec<_>>(), [Kind::Calendars]);
        let mut busy = Disk { pending: [(Kind::Notes, Found { files: vec![], listed: true, folders: false, first: 0, last: 9_500 })].into_iter().collect(), ..Disk::default() };
        assert!(busy.take_due(9_999).is_empty() && busy.take_due(DISK_MOST).contains_key(&Kind::Notes), "a long burst says itself every ten seconds");
        // Shown again: every folder looked at.
        std::fs::write(notes.join("a.md"), "a, changed while away").unwrap();
        disk.told(&BTreeSet::new(), true, 5_000);
        assert!(disk.pending[&Kind::Notes].files.contains(&vec!["a.md".to_string()]));
        // Planned again (a calendar made): what was pending stays, what changed meanwhile is found.
        std::fs::write(notes.join("new/d.md"), "d, written while planned again").unwrap();
        let again = Disk::plan(Some(notes.clone()), vec![(Kind::Calendars, cal.clone())], BTreeSet::new(), None);
        let disk = disk.replanned(again, 6_000);
        let found = &disk.pending[&Kind::Notes];
        assert!(found.files.contains(&vec!["a.md".to_string()]) && found.files.contains(&vec!["new/d.md".to_string()]), "{found:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Review 52, R52-1: every folder of the notes made or gone is named by
    /// its path and a `/` (`notes::folder_named`), empty or not, so that the
    /// kept reading looks at it once and never walks the notes for it
    /// (`Found::folders` stays false): a folder made alone, its note written
    /// through a hidden name and found when the folder is listed again once
    /// watched (`fresh`); an empty folder made, then removed; a folder
    /// renamed with an empty folder inside; a folder removed with its note,
    /// told as inotify tells it (the folder itself and its parent, the folder
    /// listed first, gone). A folder still there that will not list keeps
    /// what was seen of it. Until then each of these walked a phone's notes.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn every_folder_made_or_gone_is_named() {
        use std::os::unix::fs::PermissionsExt as _;
        let notes = std::env::temp_dir().join(format!("sioul-disk-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&notes);
        std::fs::create_dir_all(notes.join("trip/days")).unwrap();
        std::fs::create_dir_all(notes.join("trip/photos")).unwrap();
        std::fs::write(notes.join("trip/days/one.md"), "one").unwrap();
        let mut disk = Disk::plan(Some(notes.clone()), Vec::new(), BTreeSet::new(), None);
        let due = |disk: &mut Disk, woke: i64| disk.take_due(woke + DISK_MOST).remove(&Kind::Notes);
        let names = |found: &Found| found.files.iter().flatten().cloned().collect::<BTreeSet<String>>();
        let set = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<BTreeSet<String>>();
        // A folder made alone: named at once, before its first note lands through a hidden name.
        std::fs::create_dir(notes.join("work")).unwrap();
        disk.told(&[notes.clone()].into(), false, 1_000);
        std::fs::write(notes.join("work/.plan.md.tmp"), "plan").unwrap();
        std::fs::rename(notes.join("work/.plan.md.tmp"), notes.join("work/plan.md")).unwrap();
        let fresh = std::mem::take(&mut disk.fresh);
        disk.told(&fresh, false, 1_100);
        let found = due(&mut disk, 1_100).expect("a folder made, then its note");
        assert!(found.listed && !found.folders && names(&found) == set(&["work/", "work/plan.md"]), "{found:?}");
        // An empty folder made, then removed.
        std::fs::create_dir(notes.join("empty")).unwrap();
        disk.told(&[notes.clone()].into(), false, 20_000);
        disk.fresh.clear();
        let found = due(&mut disk, 20_000).expect("an empty folder made");
        assert!(found.listed && !found.folders && names(&found) == set(&["empty/"]), "{found:?}");
        std::fs::remove_dir(notes.join("empty")).unwrap();
        disk.told(&[notes.clone(), notes.join("empty")].into(), false, 40_000);
        let found = due(&mut disk, 40_000).expect("an empty folder removed");
        assert!(!found.folders && names(&found) == set(&["empty/"]), "{found:?}");
        // A folder renamed with an empty folder inside: every name, from and to.
        std::fs::rename(notes.join("trip"), notes.join("voyage")).unwrap();
        disk.told(&[notes.clone(), notes.join("trip")].into(), false, 60_000);
        disk.fresh.clear();
        let found = due(&mut disk, 60_000).expect("a folder renamed");
        assert!(!found.folders, "{found:?}");
        assert_eq!(names(&found), set(&["trip/", "trip/days/", "trip/photos/", "trip/days/one.md", "voyage/", "voyage/days/", "voyage/photos/", "voyage/days/one.md"]));
        // A folder removed with its note, as inotify tells it: the folder itself and its parent.
        std::fs::remove_dir_all(notes.join("work")).unwrap();
        disk.told(&[notes.clone(), notes.join("work")].into(), false, 80_000);
        let found = due(&mut disk, 80_000).expect("a folder removed with its note");
        assert!(!found.folders && names(&found) == set(&["work/", "work/plan.md"]), "{found:?}");
        // A folder still there that will not list (a passing refusal): left as seen, nothing said.
        let days = notes.join("voyage/days");
        std::fs::set_permissions(&days, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read_dir(&days).is_err() {
            disk.told(&[days.clone()].into(), false, 100_000);
            assert!(due(&mut disk, 100_000).is_none(), "a folder that will not list: nothing taken for gone");
            assert!(disk.folders[&days].files.contains_key("one.md"));
        }
        std::fs::set_permissions(&days, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&notes);
    }

    /// Review 50, R50-7: past `MOST_FOLDERS` a folder made is not watched,
    /// and the watch says so: it no longer answers for the notes, which are
    /// then looked at as where no watch answers for them, and walked once.
    /// Review 52, R52-3: that folder is kept apart (`Disk::left_out`), so a
    /// later listing of its parent (each return to the front lists every
    /// folder) does not find it made again and walk the notes each time;
    /// gone, it is named gone and the watch answers again.
    #[test]
    fn past_the_most_folders_the_watch_no_longer_answers_for_the_notes() {
        let notes = std::env::temp_dir().join(format!("sioul-disk-full-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&notes);
        std::fs::create_dir_all(&notes).unwrap();
        let mut disk = Disk::default();
        disk.folders.insert(notes.clone(), Seen { kind: Kind::Notes, root: Some(notes.clone()), files: BTreeMap::new() });
        for i in 1..MOST_FOLDERS {
            disk.folders.insert(std::path::PathBuf::from(format!("/elsewhere/calendar-{i}")), Seen { kind: Kind::Calendars, root: None, files: BTreeMap::new() });
        }
        assert!(notes_answered(&disk, |_| true, |_| true), "every folder watched, room for none more");
        std::fs::create_dir(notes.join("research")).unwrap();
        disk.told(&[notes.clone()].into(), false, 1_000);
        assert!(disk.full() && !disk.folders.contains_key(&notes.join("research")) && disk.left_out.contains(&notes.join("research")), "made past the most: not watched");
        assert!(!notes_answered(&disk, |_| true, |_| true), "the watch no longer answers for the notes");
        let found = disk.take_due(1_000 + DISK_MOST).remove(&Kind::Notes).expect("said once");
        assert!(found.folders && found.files == [vec!["research/".to_string()]], "walked once, and named: {found:?}");
        disk.told(&[notes.clone()].into(), false, 20_000);
        assert!(disk.pending.is_empty(), "listed again, not made again: {:?}", disk.pending);
        std::fs::remove_dir(notes.join("research")).unwrap();
        disk.told(&[notes.clone()].into(), false, 40_000);
        let found = disk.take_due(40_000 + DISK_MOST).remove(&Kind::Notes).expect("gone");
        assert!(!found.folders && found.files == [vec!["research/".to_string()]], "{found:?}");
        assert!(!disk.full() && notes_answered(&disk, |_| true, |_| true), "nothing left unwatched: answered again");
        let _ = std::fs::remove_dir_all(&notes);
    }

    /// Review 50, R50-5: the watch's names come with their word, as the
    /// window's listeners pair them, so that a word said without names in
    /// the same update (a PDF saved into the notes) still asks its walk; the
    /// watch's names alone ask none.
    #[test]
    fn the_watch_s_names_never_mask_a_word_said_without_names() {
        let mut told = sioul_core::kept::Told::default();
        told_of_disk(&mut told, Kind::Notes, &["report.md".to_string()], false);
        assert!(!told.unnamed(Kind::Notes) && told.names(Kind::Notes).any(|n| n == "report.md"), "the watch's names alone: read by name");
        // A download into the notes said without names, then the watch's names again.
        told.said(Kind::Notes);
        told_of_disk(&mut told, Kind::Notes, &["report-2.md".to_string()], false);
        assert!(told.unnamed(Kind::Notes), "the word without names still counts");
        // The window's own listeners' pair, beside the watch's: named, no walk.
        let mut paired = sioul_core::kept::Told::default();
        paired.said(Kind::Calendars);
        paired.named(Kind::Calendars, &["/c/x.ics".to_string()]);
        told_of_disk(&mut paired, Kind::Calendars, &["/c/y.ics".to_string()], false);
        assert!(!paired.unnamed(Kind::Calendars));
        // Folders no name says: walked, with or without names; nothing found, nothing said.
        let mut folders = sioul_core::kept::Told::default();
        told_of_disk(&mut folders, Kind::Notes, &[], true);
        assert!(folders.unnamed(Kind::Notes));
        let mut both = sioul_core::kept::Told::default();
        told_of_disk(&mut both, Kind::Notes, &["voyage/days/one.md".to_string()], true);
        assert!(both.unnamed(Kind::Notes) && both.names(Kind::Notes).count() == 1);
        let mut none = sioul_core::kept::Told::default();
        told_of_disk(&mut none, Kind::Notes, &[], false);
        assert!(none.is_empty());
    }

    /// Review 50, R50-3: the watch names every file the notes hold, as the
    /// kept reading reads them (`notes::kind_of_file`): `.txt` notes,
    /// pictures, PDFs, sounds and office documents, not Markdown alone; never
    /// Sioul's lists beside the notes, an editor's backup or a hidden file. A
    /// `.txt` note written again by another program is named.
    #[test]
    fn the_watch_names_every_file_the_notes_hold() {
        let dir = std::env::temp_dir().join(format!("sioul-watch-kinds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["a.txt", "b.pdf", "c.toml", "d.md", "e.mp3", "f.odt", "g.png", "sioul-budgets.toml", "h.md~", ".i.md"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        for folder in ["sub", "node_modules", "target"] {
            std::fs::create_dir(dir.join(folder)).unwrap();
        }
        let (files, below) = listed_folder(&dir, true);
        assert_eq!(files.keys().map(String::as_str).collect::<Vec<_>>(), ["a.txt", "b.pdf", "d.md", "e.mp3", "f.odt", "g.png"]);
        assert_eq!(below, [dir.join("sub")], "the folders the notes' walk leaves out are not watched (review 50, R50-13)");
        let (all, _) = listed_folder(&dir, false);
        assert!(all.contains_key("c.toml") && all.contains_key("sioul-budgets.toml"), "a calendar's folder keeps every file but hidden ones");
        let seen = Seen { kind: Kind::Notes, root: Some(dir.clone()), files: files.clone() };
        let mut now = files.clone();
        now.insert("a.txt".to_string(), (std::time::SystemTime::UNIX_EPOCH, 99));
        let mut pending = BTreeMap::new();
        note_changes(&mut pending, &seen, &dir, &now, 1_000);
        assert_eq!(pending.get(&Kind::Notes).map(|found| (found.files.clone(), found.listed)), Some((vec![vec!["a.txt".to_string()]], false)), "a text note written again: named, no list changed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Regression (the review of live-refresh-2, 14 December 2026): a file is
    /// Sioul's own when any of its names was told. A box of a task's notes
    /// ticked names the task by its UID; the disk's watcher names the file by
    /// its path and UID, and took the path for another program's, which made
    /// the plan and the agenda again after every tick. A name Sioul told
    /// long before and changed again since is another's.
    #[test]
    fn a_file_one_of_whose_names_sioul_told_is_its_own() {
        let here: SaidHere = [("t-uid".to_string(), 4_900), ("x.md".to_string(), 1_000)].into_iter().collect();
        let ticked = vec!["/c/list/t.ics".to_string(), "t-uid".to_string()];
        let files = vec![ticked, vec!["x.md".to_string()], vec!["y.md".to_string()]];
        assert_eq!(others_only(files, &here, 5_000), ["x.md", "y.md"], "the ticked task's file is Sioul's own; x.md was told long before");
        // A tick says every name of its item, its file's path too, for its cards alone.
        sioul_core::config::stand_ins_only();
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, "lr2-tick", "Ticks", None, &["VTODO"]).unwrap();
        let item = calendar.dir.join("t.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t-uid\r\nSUMMARY:Pack\r\nDESCRIPTION:- [x] Passport\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let ((), cards) = sioul_core::changes::heard_cards(|| sioul_core::changes::for_its_cards(Kind::Calendars, "t-uid", || sioul_core::vdir::write_item(&item, text).unwrap()));
        assert_eq!(cards, [(Kind::Calendars, vec![item.display().to_string(), "t-uid".to_string()])]);
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(calendar.state_path());
    }

    /// The disk's folders are planned again on the agendas, the settings or
    /// an address book made, never on an item written (the review of live-refresh-2).
    #[test]
    fn an_item_written_elsewhere_plans_no_folder_again() {
        let one = |kind: Kind, came: Came| -> BTreeMap<Kind, Came> { [(kind, came)].into_iter().collect() };
        let named = Came { ids: Some(["/b/c.vcf".to_string(), "c".to_string()].into_iter().collect()), cards_only: false };
        assert!(!replans(&one(Kind::Contacts, named.clone())), "a contact written");
        assert!(!replans(&one(Kind::Calendars, Came::kind())), "a meeting's own lines");
        assert!(replans(&one(Kind::Contacts, Came::kind())), "an address book made");
        assert!(replans(&one(Kind::Agendas, Came::kind())) && replans(&one(Kind::Settings, Came::kind())));
        assert!(!replans(&one(Kind::Notes, named)));
    }

    /// Items said in a burst are gathered for one word per kind: past
    /// `ITEMS_NAMED`, every card of the kind (`[]`), and that stays so.
    #[test]
    fn many_items_make_every_card_read_again() {
        let mut waiting = Some(BTreeSet::new());
        gather(&mut waiting, Some(&["a".to_string()][..]));
        assert_eq!(items_word(waiting.as_ref()), "[\"a\"]");
        let many: Vec<String> = (0..=ITEMS_NAMED).map(|n| n.to_string()).collect();
        gather(&mut waiting, Some(many.as_slice()));
        assert_eq!(waiting, None, "past ITEMS_NAMED: every card");
        gather(&mut waiting, Some(&["b".to_string()][..]));
        assert_eq!(waiting, None, "every card stays every card");
        assert_eq!(items_word(None), "[]");
        let mut one = Some(BTreeSet::new());
        gather(&mut one, None);
        assert_eq!(one, None, "not known: every card");
    }

    /// Review 44, R44-1: the Porch's own inputs that change without a views
    /// ask (an agent's tie, a project's routes tied again, a contact an agent
    /// adds, a person written by another process or the phone's background
    /// step) make the Porch, the budgets and the mailbox again, from every
    /// source, within the settle, since the minute no longer makes them
    /// whatever (change 3). One assertion per kind and source.
    #[test]
    fn the_porch_s_own_inputs_make_its_views_again_from_every_source() {
        // It writes no person nor tie: it reads `retie_project`'s source, which names
        // `LocalLinks::add_all(`; the guard over tests that write them matches that text
        // (test_locks_tests.rs), so the lock is held as every such test holds it.
        let _people = crate::test_locks::people();
        let one = |kind: Kind| -> BTreeSet<Kind> { [kind].into_iter().collect() };
        for kind in [Kind::Links, Kind::Contacts, Kind::Persons] {
            // From another program or device (`arrived_came`, the stamps' watch, the sharing).
            assert!(remade(&one(kind)).views, "{kind:?} from elsewhere: the Porch made again");
            // Said in this process (a thread of the window's, the background step's exchange here).
            assert!(heard(kind).views && porch_reads(kind), "{kind:?} said here: the Porch made again once settled");
            // Settled with the Porch not asked since: due; asked at or after: not.
            assert!(still_due(&one(kind), 100, 200, 200, 50).views, "{kind:?}: nobody asked the views since");
            assert!(!still_due(&one(kind), 100, 0, 0, 100).views, "{kind:?}: the views asked at the write: no second making");
        }
        // A tie said here makes the Porch again, never the plan nor the agenda (its writers ask those).
        assert_eq!(still_due(&one(Kind::Links), 100, 0, 0, 0), Remade { pim: false, views: true, work: false });
        // A person: the Porch; its agenda follows its own word (`heard`).
        assert_eq!(still_due(&one(Kind::Persons), 100, 0, 0, 0), Remade { pim: false, views: true, work: false });
        // A contact written here by a writer that asked nothing: everything that shows it.
        assert_eq!(still_due(&one(Kind::Contacts), 100, 0, 0, 0), Remade { pim: true, views: true, work: true });
        // Nothing the Porch does not read makes it again here.
        for kind in Kind::ALL.into_iter().filter(|kind| !porch_reads(*kind)) {
            assert!(!heard(kind).views, "{kind:?}");
            assert!(!still_due(&one(kind), 100, 0, 0, 0).views, "{kind:?}");
        }
        // Whatever a kind said here makes again, from elsewhere it makes again too.
        for kind in Kind::ALL {
            assert!(!heard(kind).views || remade(&one(kind)).views, "{kind:?}");
        }
        // The listener settles the Porch's kinds; the settle and the disk's watch ask the views when due.
        let source = include_str!("changes.rs");
        let listen = source.split("pub(crate) fn listen(qt: &QtThread, shared: &Arc<Shared>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(listen.contains("if (settled(kind) || heard.views)") && listen.contains("settle(&qt, &shared, kind);"), "{listen}");
        let settle = source.split("\nfn settle(qt: &QtThread, shared: &Arc<Shared>, kind: Kind) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(settle.contains("shared.asked.views.load(Ordering::Acquire)") && settle.contains("if due.views {\n                crate::backend::show(&qt, &shared);"), "{settle}");
        let disk = source.split("pub(crate) fn disk_arrived(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(disk.contains("remake.views |= need.views;") && disk.contains("if remake.views {\n        crate::backend::show(qt, shared);"), "{disk}");
        // `show` says when it was asked, before it may wait for a hidden window; a mail report says it before its gathering.
        let backend = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/backend.rs")).unwrap();
        let show = backend.split("pub(crate) fn show(qt: &QtThread, shared: &Arc<Shared>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(show.trim_start().starts_with("// Asked now") && show.contains("shared.asked.views_now();") && show.find("shared.asked.views_now();") < show.find("HIDDEN.load"), "{show}");
        let reported = backend.split("\nfn reported(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (tied, asked, gathered) = (reported.find("tie_github(&arrived);").unwrap(), reported.find("shared.asked.views_now();").expect("the report's views said asked"), reported.find("settled(&shared.reports_settling, REPORTS_GATHER, move || show(&later, &views));").unwrap());
        assert!(tied < asked && asked < gathered, "GitHub's ties, then the views said asked, then asked");
        // A project's routes changed: the mail tied to it, then the Porch made again.
        let retie = backend.split("\nfn retie_project(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(retie.contains("if sioul_core::links::LocalLinks::add_all(&path, &ties.links[before..]).unwrap_or(false) {\n            show(&qt, &shared);"), "{retie}");
        assert!(backend.contains("retie_project(qt, shared, project.to_string());"));
        // « Always through » changed in its setup page: the Porch made again here, beside the
        // exchange that tells the other devices (review 46, R46-3).
        let dnd = backend.split("fn dnd_change(self: Pin<&mut Self>, verb: &QString, json: &QString) -> QString {").nth(1).and_then(|rest| rest.split("\n    }\n").next()).unwrap();
        assert!(dnd.contains("if changed {\n            let (qt, shared) = (self.qt_thread(), self.shared());\n            show(&qt, &shared);"), "{dnd}");
    }

    /// Where the person is, written by each device in use every three minutes to say that it still
    /// sees the same place, makes no view again by itself: an exchange that brought nothing else
    /// asks only whether the place changed (`work::place_moved`); one that brought more makes every
    /// view again, as any.
    #[test]
    fn where_the_person_is_makes_no_view_again_by_itself() {
        use sioul_sync::share::{OWN_TIME, WHERE};
        let wrote = |stores: &[&str]| -> BTreeSet<String> { stores.iter().map(|s| (*s).to_string()).collect() };
        assert_eq!(known_kinds_of(WHERE), Some(Vec::new()));
        assert!(place_alone(&wrote(&[WHERE])));
        assert!(!place_alone(&wrote(&[])) && !place_alone(&wrote(&[WHERE, OWN_TIME])) && !place_alone(&wrote(&[OWN_TIME])));
        let source = include_str!("changes.rs");
        let exchange = source.split("pub(crate) fn arrived_exchange(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let alone = exchange.find("if place_alone(written) {\n        crate::work::place_moved(qt, shared);\n        return;").expect("the place alone");
        assert!(alone < exchange.find("make_again(").unwrap(), "{exchange}");
    }

    /// Review 44, R44-1: the people let through whatever (« Always through »,
    /// `config/dnd-people.toml`) and the notices' words (`state/notices/`), which
    /// the Porch reads and no kind names, brought by an exchange beside the
    /// window's own (the phone's background step, an alarm's), leave the views'
    /// stamp, and the window's watcher makes its views again when it moved.
    #[test]
    fn what_the_porch_alone_reads_brought_beside_the_window_makes_its_views_again() {
        for store in ["config/dnd-people.toml", sioul_sync::share::NOTICES] {
            assert!(porch_alone_reads(store), "{store}");
            assert_eq!(known_kinds_of(store), Some(Vec::new()), "{store}: no kind (no settings' page told, nothing else made again)");
        }
        for store in ["state/today.toml", "data/health.toml", "data/links.toml", "config/config.toml", sioul_sync::share::CALLS_LOG] {
            assert!(!porch_alone_reads(store), "{store}");
        }
        let dir = std::env::temp_dir().join(format!("sioul-views-stamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let written = |stores: &[&str]| -> BTreeSet<String> { stores.iter().map(|s| s.to_string()).collect() };
        brought_into(&dir, &written(&["state/today.toml"]));
        assert!(!sioul_core::changes::listed_in(&dir).contains_key(sioul_core::changes::VIEWS), "nothing the Porch alone reads: no stamp");
        let before = sioul_core::changes::listed_in(&dir);
        brought_into(&dir, &written(&["config/dnd-people.toml"]));
        assert!(names_changed(&before, &sioul_core::changes::listed_in(&dir)).contains(sioul_core::changes::VIEWS), "the people let through: the views' stamp");
        // Past the coarsest clock of a file's time (Windows': about 16 ms).
        std::thread::sleep(std::time::Duration::from_millis(50));
        let before = sioul_core::changes::listed_in(&dir);
        brought_into(&dir, &written(&[sioul_sync::share::NOTICES, "state/today.toml"]));
        assert!(names_changed(&before, &sioul_core::changes::listed_in(&dir)).contains(sioul_core::changes::VIEWS), "the notices' words: the views' stamp written again");
        assert!(came_from_stamps(&dir, &[sioul_core::changes::VIEWS.to_string()].into_iter().collect(), &mut BTreeMap::new()).is_empty(), "the views' stamp is no kind");
        let _ = std::fs::remove_dir_all(&dir);
        // The watcher hears it and makes the views again.
        let source = include_str!("changes.rs");
        let watch = source.split("pub(crate) fn watch(qt: &QtThread, shared: &Arc<Shared>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(watch.contains("if changed.contains(sioul_core::changes::VIEWS) {\n                    crate::backend::show(&qt, &shared);"), "{watch}");
        let brought = source.split("pub(crate) fn brought(written: &BTreeSet<String>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(brought.contains("brought_into(&sioul_core::changes::stamps_dir(), written);"), "{brought}");
    }

    /// Review 46, R46-2: an exchange run in the window's own process (a dose's
    /// alarm, a time note's action, on a phone) hands its kinds to this
    /// window's listener, whose word makes no views for most of them; the
    /// views' stamp then, which this window's watcher hears. A sender made
    /// trusted (`config/safe-senders.txt`, Mail) or a topic taken here writes
    /// it; the same store stamped for another process's window does not (its
    /// kind's stamp makes the views there); a kind whose word makes the views
    /// itself (Links) and one the views do not read (Supplies) write none.
    #[test]
    fn what_an_exchange_in_the_window_s_process_brought_makes_its_views_again() {
        let dir = std::env::temp_dir().join(format!("sioul-views-brought-here-{}", std::process::id()));
        let written = |stores: &[&str]| -> BTreeSet<String> { stores.iter().map(|s| s.to_string()).collect() };
        let views = |dir: &std::path::Path| sioul_core::changes::listed_in(dir).contains_key(sioul_core::changes::VIEWS);
        // No window listening here: each kind stamped for the other process's window, no views' stamp.
        let _ = std::fs::remove_dir_all(&dir);
        brought_through(&dir, &written(&["config/safe-senders.txt"]), |kind| {
            let _ = sioul_core::changes::stamp_in(&dir, kind);
            false
        });
        assert!(sioul_core::changes::listed_in(&dir).contains_key(Kind::Mail.id()), "the kind stamped");
        assert!(!views(&dir), "stamped: no views' stamp beside it");
        // The window listening in this process: said to it, and the views' stamp.
        for (store, kind, stamped) in [("config/safe-senders.txt", Kind::Mail, true), (sioul_sync::share::TOPICS, Kind::Topics, true), ("data/links.toml", Kind::Links, false), (sioul_sync::share::SUPPLIES, Kind::Supplies, false)] {
            let _ = std::fs::remove_dir_all(&dir);
            let taken = std::sync::Mutex::new(Vec::new());
            brought_through(&dir, &written(&[store]), |kind| {
                taken.lock().unwrap().push(kind);
                true
            });
            assert_eq!(*taken.lock().unwrap(), [kind], "{store}: said to the window here");
            assert_eq!(views(&dir), stamped, "{store}: the views' stamp");
            assert!(!sioul_core::changes::listed_in(&dir).contains_key(kind.id()), "{store}: never the kind's stamp too");
        }
        assert!(heard(Kind::Links).views && !heard(Kind::Mail).views, "the premise: Links' word makes the views, Mail's does not");
        let _ = std::fs::remove_dir_all(&dir);
        // The real path hands each kind to sioul-core's `brought_in`, which says whether it was taken.
        let source = include_str!("changes.rs");
        let into = source.split("fn brought_into(dir: &std::path::Path, written: &BTreeSet<String>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(into.contains("brought_through(dir, written, |kind| sioul_core::changes::brought_in(dir, kind));"), "{into}");
    }

    /// Regression (live refresh, 13 December 2026): the agents' journal was
    /// looked at every two seconds (agents.rs) and each change remade the
    /// agenda, the contacts and the tasks whatever it was. Now its stamp sits
    /// beside the kinds' (`changes::JOURNAL`), the watcher reads it from the
    /// same listing when told, and the journal serves Undo alone: agents.rs
    /// sleeps nowhere, and an agent's change is offered quietly.
    #[test]
    fn the_agents_journal_is_told_never_polled() {
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        let agents = source("agents.rs");
        assert!(!agents.contains("sleep("), "the journal read on a clock again");
        let quietly = agents.split("pub(crate) fn heard_from_agent(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap_or_default();
        assert!(quietly.contains("offer_back_quietly") && !quietly.contains("refresh("), "an agent's change remakes nothing itself: {quietly}");
        assert!(source("changes.rs").contains("journal.heard(&qt, &shared)"));
        let dir = std::env::temp_dir().join(format!("sioul-journal-stamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let before = sioul_core::changes::listed_in(&dir);
        sioul_core::changes::stamp_journal_in(&dir).unwrap();
        assert!(names_changed(&before, &sioul_core::changes::listed_in(&dir)).contains(sioul_core::changes::JOURNAL));
        let _ = std::fs::remove_dir_all(&dir);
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

    /// The window's exchange says its notes by their names (item 16, 25
    /// December 2026): the kept reading reads them alone and no walk of the
    /// notes follows; another device's notes written with none named stay
    /// said without names. The notes are its files under the notes' root.
    #[test]
    fn the_window_s_exchange_names_its_notes() {
        let root = std::path::PathBuf::from("/vault");
        let paths: BTreeSet<std::path::PathBuf> = [root.join("flat").join("lease.md"), root.join("plan.md"), std::path::PathBuf::from("/data/calendars/local/x.ics"), root.clone()].into_iter().collect();
        let mut named = notes_named(Some(root.as_path()), &paths);
        named.sort();
        assert_eq!(named, ["flat/lease.md", "plan.md"], "the notes alone, `/` between folders, the root itself left out");
        assert!(notes_named(None, &paths).is_empty(), "no notes folder: none");
        let written: BTreeSet<String> = ["files/notes/", "data/persons.toml"].into_iter().map(String::from).collect();
        let came = came_of_exchange(&written, &named);
        assert_eq!(came[&Kind::Notes], Came { ids: Some(named.iter().cloned().collect()), cards_only: false });
        assert_eq!((came[&Kind::Letters].clone(), came[&Kind::Persons].clone()), (Came::unknown(), Came::unknown()), "the other kinds as before");
        assert_eq!(came_of_exchange(&written, &[])[&Kind::Notes], Came::unknown(), "none named: said without names, walked");
        // Wired: the exchange's files under the notes' root, and the watch's names, reach the kept reading.
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        let share = source("share.rs");
        assert!(share.contains("crate::changes::arrived_exchange(&qt, &shared, &outcome.written, &crate::changes::notes_named(notes_root.as_deref(), &outcome.paths));"));
        assert!(!share.contains("crate::changes::arrived_stores(&qt, &shared, &outcome.written);"), "never said without names");
        // The plan and the agenda asked there alone, once an exchange: asked before and after it
        // too, one exchange made the plan two or three times (30 December 2026).
        let window = share.split("\nfn exchange_now(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(!window.contains("show_work(") && !window.contains("show_pim("), "asked by `arrived_exchange` alone");
        let changes = source("changes.rs");
        let disk = changes.split("pub(crate) fn disk_arrived(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (told, cards) = (disk.find("told_of_disk(&mut told, kind, &names").expect("the watch's names reach the kept reading"), disk.find("items_heard(qt, shared, kind, Some(names.as_slice()));").unwrap());
        assert!(told < cards, "{disk}");
        let work = source("work.rs");
        assert!(work.contains("kept.notes_watched = shared.notes_watched.load(Ordering::SeqCst);"));
        let watch = changes.split("pub(crate) fn watch(").nth(1).unwrap();
        assert!(watch.contains("shared.notes_watched.store(notes_answered(&disk, |dir| told.watches(dir), |dir| crate::files::is_dir(dir)), Ordering::SeqCst);"));
    }

    /// The watch answers for the notes only when it holds their folders and
    /// watches each, and leaves none of them out: none planned (a system
    /// without a watch, a folder too big, a sealed one), one the system
    /// refused, or Sioul's papers kept in the notes (their writers do not name
    /// the notes), and a look at everything walks them as before.
    #[test]
    fn the_watch_answers_for_the_notes_only_when_it_watches_every_folder() {
        let root = std::path::PathBuf::from("/vault");
        let seen = |kind: Kind| Seen { kind, root: (kind == Kind::Notes).then(|| root.clone()), files: BTreeMap::new() };
        let mut disk = Disk::default();
        assert!(!notes_answered(&disk, |_| true, |_| true), "no folder of the notes planned");
        disk.folders.insert(std::path::PathBuf::from("/cal"), seen(Kind::Calendars));
        assert!(!notes_answered(&disk, |_| true, |_| true), "a calendar's folder alone");
        disk.folders.insert(root.clone(), seen(Kind::Notes));
        disk.folders.insert(root.join("flat"), seen(Kind::Notes));
        assert!(notes_answered(&disk, |_| true, |_| true));
        assert!(!notes_answered(&disk, |dir| dir != root.join("flat").as_path(), |_| true), "one refused by the system");
        assert!(notes_answered(&disk, |dir| dir != std::path::Path::new("/cal"), |_| true), "a calendar's folder is not the notes'");
        // Sioul's papers' folder in the notes, left out of the watch: there, not answered; not there, answered.
        disk.skip.insert(root.join("papers"));
        disk.skip.insert(std::path::PathBuf::from("/elsewhere/Papers"));
        assert!(!notes_answered(&disk, |_| true, |dir| dir == root.join("papers").as_path()), "the papers in the notes");
        assert!(notes_answered(&disk, |_| true, |dir| dir != root.join("papers").as_path()), "no papers' folder in the notes; one elsewhere");
    }
}
