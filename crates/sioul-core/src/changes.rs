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
}

impl Kind {
    pub const ALL: [Kind; 18] = [Kind::Persons, Kind::Agendas, Kind::Calendars, Kind::Contacts, Kind::Papers, Kind::Letters, Kind::Money, Kind::Notes, Kind::Links, Kind::Sites, Kind::Projects, Kind::Accounts, Kind::Topics, Kind::Invoices, Kind::Issued, Kind::Supplies, Kind::Rules, Kind::Clients];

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
        }
    }
}

type Listener = Box<dyn Fn(Kind) + Send + Sync>;

static LISTENER: OnceLock<Listener> = OnceLock::new();

type ItemListener = Box<dyn Fn(Kind, &str) + Send + Sync>;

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
}

/// The window's ear, set once as it starts; whether it was the first.
pub fn listen(listener: impl Fn(Kind) + Send + Sync + 'static) -> bool {
    LISTENER.set(Box::new(listener)).is_ok()
}

/// The window's ear for single items (`said_item`), set once as it starts;
/// whether it was the first.
pub fn listen_items(listener: impl Fn(Kind, &str) + Send + Sync + 'static) -> bool {
    ITEM_LISTENER.set(Box::new(listener)).is_ok()
}

/// `kind` changed: said to the window, when one listens; else, in a
/// program that leaves stamps, stamped. Called by the one place that writes
/// that kind, after it wrote. Inside `for_its_cards` for that kind, the
/// item's word instead (`said_item`).
pub fn said(kind: Kind) {
    if let Some(uid) = ITEM.with(|item| item.borrow().as_ref().filter(|(of, _)| *of == kind).map(|(_, uid)| uid.clone())) {
        said_item(kind, &uid);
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
    if let Some(listener) = LISTENER.get() {
        listener(kind);
    } else if STAMPS.load(Ordering::Relaxed) {
        // Nothing is lost when it cannot be written: the window reads it all again at its next look.
        let _ = stamp_in(&stamps_dir(), kind);
    }
}

/// One item of `kind`, `uid`, changed in a way that only its own cards show
/// (a box of its notes' checklist ticked: no list, plan, board, timeline or
/// agenda reads a task's notes): the window has the cards that show that
/// item read it again (`listen_items`), and makes no view of the kind again.
/// A program without a window stamps the whole kind, as the window cannot
/// tell one item of another program's from another yet (docs/client.md,
/// "Every view shows a change at once").
pub fn said_item(kind: Kind, uid: &str) {
    for raised in rules_kinds(kind) {
        crate::wiring::signals::raise(raised);
    }
    HEARD_ITEMS.with(|heard| {
        if let Some(heard) = heard.borrow_mut().as_mut() {
            heard.push((kind, uid.to_string()));
        }
    });
    if let Some(listener) = ITEM_LISTENER.get() {
        listener(kind, uid);
    } else if let Some(listener) = LISTENER.get() {
        listener(kind);
    } else if STAMPS.load(Ordering::Relaxed) {
        let _ = stamp_in(&stamps_dir(), kind);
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
pub fn brought_in(dir: &Path, kind: Kind) {
    brought_to(LISTENER.get().is_some(), dir, kind);
}

/// `brought_in`, whether a window listens in this process given.
fn brought_to(listening: bool, dir: &Path, kind: Kind) {
    if listening {
        said(kind);
    } else {
        // Nothing is lost when it cannot be written: the window reads it all again at its next start.
        let _ = stamp_in(dir, kind);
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
    let Ok(entries) = crate::files::read_dir(dir) else { return BTreeMap::new() };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let kind = Kind::ALL.iter().copied().find(|kind| name.to_str() == Some(kind.id()))?;
            let meta = entry.metadata().ok()?;
            Some((kind, (meta.modified().ok()?, meta.len())))
        })
        .collect()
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
        let ((), said_here) = heard(|| brought_to(false, &dir, Kind::Topics));
        assert!(said_here.is_empty(), "nobody listens here: {said_here:?}");
        assert_eq!(stamped_in(&dir).keys().copied().collect::<Vec<_>>(), [Kind::Topics], "stamped for the other process's window");
        let other = std::env::temp_dir().join(format!("sioul-brought-heard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&other);
        let ((), said_here) = heard(|| brought_to(true, &other, Kind::Agendas));
        assert_eq!(said_here, [Kind::Agendas], "said to the window listening in this process");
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
        assert_eq!(said(&|| write("language = \"fr\"\n\n[[account]]\nid = \"home\"\n")), [], "the same accounts: nothing said of them");
        for c in crate::vdir::every_collection(crate::vdir::Kind::Calendars).into_iter().chain(crate::vdir::every_collection(crate::vdir::Kind::Contacts)).filter(|c| c.account == "changes-test") {
            let _ = std::fs::remove_dir_all(&c.dir);
            let _ = std::fs::remove_file(c.state_path());
        }
        let _ = std::fs::remove_dir_all(&root);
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

