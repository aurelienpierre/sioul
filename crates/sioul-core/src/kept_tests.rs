// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The kept reading against a full read, on stand-in folders: a change
//! said by its writer, by the exchange, said by nobody (found by its
//! stamp), a file removed, a store of the index changed, a program writing
//! while the window reads; and the time of one task changed, before and
//! after. The stand-in folders are shared with the other tests running
//! meanwhile: what is compared is this test's own calendars, address book,
//! notes and drafts; the tie index, which reads every store, is compared
//! with a build from the same reading.

use super::*;
use crate::vdir;

/// One test's own place: a calendar, an address book, a notes folder, and
/// the configuration that names the notes.
struct Place {
    calendar: Collection,
    book: Collection,
    notes: PathBuf,
    config: Config,
    /// What this test's things are called by: their UIDs and drafts' ids start so.
    mark: String,
}

impl Place {
    fn new(name: &str) -> Place {
        crate::config::stand_ins_only();
        let mark = format!("kept-{name}-{}", std::process::id());
        let calendar = vdir::create(vdir::Kind::Calendars, vdir::LOCAL, &format!("{mark} calendar"), None, &["VEVENT", "VTODO"]).unwrap();
        let book = vdir::create(vdir::Kind::Contacts, vdir::LOCAL, &format!("{mark} book"), None, &[]).unwrap();
        let notes = std::env::temp_dir().join(format!("sioul-{mark}-notes"));
        let _ = std::fs::remove_dir_all(&notes);
        std::fs::create_dir_all(notes.join("flat")).unwrap();
        let config: Config = toml::from_str(&format!("case_store = \"{}\"\n", notes.display().to_string().replace('\\', "/"))).unwrap();
        Place { calendar, book, notes, config, mark }
    }

    fn task(&self, uid: &str, title: &str, link: Option<&str>) -> PathBuf {
        let path = self.calendar.dir.join(format!("{}-{uid}.ics", self.mark));
        let link = link.map(|l| format!("LINK;VALUE=URI;LINKREL=related:{l}\r\n")).unwrap_or_default();
        std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:{}-{uid}\r\nSUMMARY:{title}\r\n{link}END:VTODO\r\nEND:VCALENDAR\r\n", self.mark)).unwrap();
        path
    }

    fn event(&self, uid: &str, title: &str) -> PathBuf {
        let path = self.calendar.dir.join(format!("{}-{uid}.ics", self.mark));
        std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{}-{uid}\r\nSUMMARY:{title}\r\nDTSTART:20261201T100000Z\r\nDTEND:20261201T110000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", self.mark)).unwrap();
        path
    }

    fn card(&self, uid: &str, name: &str, email: &str) -> PathBuf {
        let path = self.book.dir.join(format!("{}-{uid}.vcf", self.mark));
        std::fs::write(&path, format!("BEGIN:VCARD\r\nVERSION:4.0\r\nUID:{}-{uid}\r\nFN:{name}\r\nEMAIL:{email}\r\nEND:VCARD\r\n", self.mark)).unwrap();
        path
    }

    fn note(&self, path: &str, text: &str) -> PathBuf {
        let file = self.notes.join(path);
        // A note in a folder: its folders made first (`archive/day.md`).
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(&file, text).unwrap();
        file
    }

    /// What this test's own things are, in a reading: its tasks, events,
    /// cards, notes and drafts, the budget's lines and the projects.
    fn own(&self, loaded: &Loaded) -> String {
        let in_calendar = |key: &str| Path::new(key).parent() == Some(self.calendar.dir.as_path());
        let tasks: Vec<&Task> = loaded.tasks.iter().filter(|t| in_calendar(&t.key)).collect();
        let events: Vec<&EventRef> = loaded.events.iter().filter(|e| in_calendar(&e.key)).collect();
        let contacts: Vec<&Contact> = loaded.contacts.iter().filter(|c| c.uid.starts_with(&self.mark)).collect();
        let drafts: Vec<&Draft> = loaded.drafts.iter().filter(|d| d.id.starts_with(&self.mark)).collect();
        let notes = loaded.vault.as_deref().map(|v| (v.root.clone(), v.notes.clone(), v.folders.clone()));
        format!("{tasks:#?}\n{events:#?}\n{contacts:#?}\n{notes:#?}\n{drafts:#?}\n{:#?}\n{:#?}", loaded.budget, loaded.projects)
    }

    /// This test's things as kept equal to a full read's, the tasks' marks included.
    fn same(&self, kept: &Loaded, said: &str) {
        let fresh = Loaded::read(&self.config);
        let (kept, fresh) = (self.own(kept), self.own(&fresh));
        assert!(kept == fresh, "{said}: kept and read apart\nkept:\n{kept}\nread:\n{fresh}");
    }

    fn told_calendar(&self, paths: &[&Path]) -> Told {
        let mut told = Told::default();
        told.said(Kind::Calendars);
        told.named(Kind::Calendars, &paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>());
        told
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.calendar.dir);
        let _ = std::fs::remove_dir_all(&self.book.dir);
        let _ = std::fs::remove_dir_all(&self.notes);
    }
}

/// The tie index kept equal to one built from scratch from the same
/// reading. The stores it reads (persons, ties, settings…) are shared with
/// the tests running meanwhile, which write them: a try counts only when no
/// file of theirs moved between the kept index and the build (CI of 25
/// December 2026: another test's person, written in between, set the two
/// apart three tries running). Each try makes both again.
fn ties_same(kept: &mut Kept, config: &Config, loaded: &Arc<Loaded>, said: &str) -> Arc<Built> {
    let mut shared: Vec<PathBuf> = SourcePart::ALL.iter().flat_map(|part| source_paths(*part, config)).collect();
    shared.extend([crate::persons::Persons::default_path(), crate::links::LocalLinks::default_path(), crate::config::default_path()]);
    let mut last = String::new();
    let mut counted = 0;
    for _ in 0..40 {
        let before = stamps(&shared);
        let (built, _) = kept.ties(config, loaded, Vec::new(), &Told::default());
        let sources = Sources::read(config, loaded);
        let fresh = crate::ties::TieIndex::build(&loaded.world(), &sources);
        let still = stamps(&shared) == before;
        match built.index.differs(&fresh) {
            None => return built,
            Some(apart) if still => {
                last = apart;
                counted += 1;
                if counted == 3 {
                    break;
                }
            }
            Some(apart) => last = format!("{apart} (a shared store moved meanwhile)"),
        }
        // Made again whole from the same reading: the next try compares two fresh ones too.
        kept.ties = None;
    }
    panic!("{said}: the kept index differs from a build: {last}");
}

/// The notes looked at away from the lock, as the window does after an
/// update that asks it (`check_notes`); whether something moved.
fn notes_looked(kept: &mut Kept) -> bool {
    let shared = std::sync::Mutex::new(std::mem::take(kept));
    let moved = check_notes(&shared);
    *kept = shared.into_inner().unwrap();
    moved
}

/// Every kind said without names: a look at their files, as `Told::everything`
/// asks, without its look at the settings' file, which other tests write meanwhile.
fn looks() -> Told {
    let mut told = Told::default();
    for kind in [Kind::Calendars, Kind::Contacts, Kind::Notes, Kind::Drafts, Kind::Mail] {
        told.said(kind);
    }
    told
}

/// Kept as on a phone: the notes looked at away from the lock (`check_notes`).
fn away() -> Kept {
    Kept { notes_away: true, ..Kept::new() }
}

/// A file's time set an hour back: its stamp can be trusted at once.
fn settled(path: &Path) {
    std::fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
}

/// The owner's bug of 23 December 2026: the busy blocks of an availability's
/// mirror showed in the Agenda's « Liste » as « Occupé », beside each event
/// they copy. The kept reading, which the window's lists and searches read,
/// leaves a mirror's events out as soon as the settings name it, and takes
/// them back once they no longer do; its tasks are untouched.
#[test]
fn a_mirror_s_busy_blocks_are_never_among_the_events() {
    let place = Place::new("mirror");
    place.event("block", "Busy");
    place.task("errand", "Post the letter", None);
    let mirrored: Config = toml::from_str(&format!(
        "case_store = \"{}\"\n\n[[agenda.availabilities]]\nid = \"for-sam\"\n\n[[agenda.availabilities.mirrors]]\naccount = \"{}\"\ncalendar = \"{}\"\n",
        place.notes.display().to_string().replace('\\', "/"),
        place.calendar.account,
        place.calendar.id
    ))
    .unwrap();
    let in_calendar = |loaded: &Loaded| loaded.events.iter().filter(|e| Path::new(&e.key).parent() == Some(place.calendar.dir.as_path())).count();
    let mut kept = away();
    let (seen, _) = kept.refresh(&mirrored, &Told::everything(), &BTreeSet::new());
    assert_eq!(in_calendar(&seen), 0, "a mirror's block is no event of yours");
    assert!(seen.tasks.iter().any(|t| t.uid == format!("{}-errand", place.mark)), "its tasks stay");
    let (plain, _) = kept.refresh(&place.config, &looks(), &BTreeSet::new());
    assert_eq!(in_calendar(&plain), 1, "no longer a mirror: its event is one again");
}

/// The memory line's count (`Kept::weight`): nothing before the first
/// reading; after it, this test's calendar files, card and note among those
/// counted, the texts kept beside what was made of them, one reading held.
#[test]
fn what_the_reading_kept_holds_is_counted() {
    let place = Place::new("weight");
    place.task("rent", "Pay the rent", None);
    place.event("dentist", "Dentist");
    place.card("mina", "Mina Okafor", "mina@landlord.example");
    place.note("flat/lease.md", "# Lease\n");
    let mut kept = Kept::new();
    assert_eq!(kept.weight(), Weight::default(), "nothing read yet");
    let (first, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let weight = kept.weight();
    assert!(weight.calendar_files >= 2 && weight.calendar_text > 100, "{weight:?}");
    assert!(weight.card_files >= 1 && weight.card_text > 20 && weight.notes >= 1, "{weight:?}");
    // The reading handed out, and the one kept: two handles at least to one reading.
    assert!(weight.readings >= 2, "{weight:?}");
    drop(first);
    assert_eq!(kept.weight().readings, weight.readings - 1, "the handle handed out let go");
}

/// A change said by its writer (`changes::said_of`, a task's file named):
/// that file alone is read again, and the reading and the index equal a
/// full read's; nothing else is read.
#[test]
fn a_change_said_by_its_writer_reads_that_file_alone() {
    let place = Place::new("said");
    let rent = place.task("rent", "Pay the rent", None);
    place.task("iban", "Find the IBAN", None);
    place.event("dentist", "Dentist");
    place.card("mina", "Mina Okafor", "mina@landlord.example");
    place.note("flat/lease.md", "# Lease\n");
    let mut kept = away();
    let (first, done) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    assert!(done.whole, "the first reading is whole");
    place.same(&first, "first");
    ties_same(&mut kept, &place.config, &first, "first");

    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Pay the rent", "Pay the rent today").replace("END:VTODO", "LINK;VALUE=URI;LINKREL=related:sioul:note/flat/lease.md\r\nEND:VTODO")).unwrap();
    let (after, done) = kept.refresh(&place.config, &place.told_calendar(&[rent.as_path()]), &BTreeSet::new());
    assert!(!done.whole);
    assert_eq!(done.files, 1, "the file named, alone");
    place.same(&after, "a task said changed");
    let built = ties_same(&mut kept, &place.config, &after, "a task said changed");
    let rent_uri = crate::links::task_uri(&format!("{}-rent", place.mark));
    let node = built.index.node(&rent_uri).expect("the task is in the index");
    assert!(built.index.ties_of(node).any(|s| built.index.address(s.other) == "sioul:note/flat/lease.md"), "its new tie");
}

/// The exchange's files (`share::Outcome::paths`): read again alone, the
/// same as a writer's word.
#[test]
fn a_change_the_exchange_wrote_is_read_again() {
    let place = Place::new("exchange");
    let rent = place.task("rent", "Pay the rent", None);
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Pay the rent", "Rent paid by the other device")).unwrap();
    let told = Told { files: BTreeSet::from([rent.clone()]), ..Told::default() };
    let (after, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert_eq!(done.files, 1);
    place.same(&after, "a task the exchange wrote");
    assert!(after.tasks.iter().any(|t| t.title == "Rent paid by the other device"));
}

/// A change nobody said (another program, a sync app): found at the next
/// look by its stamp, a file written again with the same size within the
/// same second included; the files whose stamps stayed are not read.
#[test]
fn a_change_nobody_said_is_found_by_its_stamp() {
    let place = Place::new("unsaid");
    let rent = place.task("rent", "Pay the rent", None);
    for i in 0..20 {
        place.task(&format!("other-{i}"), "Another task", None);
    }
    let lease = place.note("flat/lease.md", "# Lease\n\nSigned.\n");
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    // Nothing said: nothing read, the same reading.
    let (quiet, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!((done.whole, done.files), (false, 0), "{done:?}");
    place.same(&quiet, "nothing changed");
    // The same size, at once: the stamp's identity or its doubt (written under two seconds ago) tells it.
    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Pay the rent", "Pay the tent")).unwrap();
    std::fs::write(&lease, "# Lease\n\nBroken.\n").unwrap();
    let (_, done) = kept.refresh(&place.config, &looks(), &BTreeSet::new());
    assert!(done.files >= 1 && done.notes_look_due, "the task by its stamp; the notes asked a look: {done:?}");
    assert!(notes_looked(&mut kept), "the note's stamp moved");
    let (after, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(done.files, 1, "the note alone: {done:?}");
    place.same(&after, "two files changed, said by nobody");
    assert!(after.tasks.iter().any(|t| t.title == "Pay the tent"));
}

/// A file removed, said or not: its things leave the reading and the index.
#[test]
fn a_file_removed_leaves_the_reading_and_the_index() {
    let place = Place::new("removed");
    let rent = place.task("rent", "Pay the rent", Some("sioul:note/flat/lease.md"));
    let dentist = place.event("dentist", "Dentist");
    let card = place.card("mina", "Mina Okafor", "mina@landlord.example");
    let lease = place.note("flat/lease.md", "# Lease\n");
    // Written an hour ago: on a slow machine, one written now is read once more by name
    // two seconds later, found gone there, and the look below has nothing left to say.
    settled(&lease);
    let mut kept = away();
    let (first, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    ties_same(&mut kept, &place.config, &first, "first");
    std::fs::remove_file(&rent).unwrap();
    let (after, _) = kept.refresh(&place.config, &place.told_calendar(&[rent.as_path()]), &BTreeSet::new());
    place.same(&after, "a task removed, said");
    let built = ties_same(&mut kept, &place.config, &after, "a task removed, said");
    assert!(built.index.node(&crate::links::task_uri(&format!("{}-rent", place.mark))).is_none(), "gone from the index");
    for file in [&dentist, &card, &lease] {
        std::fs::remove_file(file).unwrap();
    }
    kept.refresh(&place.config, &looks(), &BTreeSet::new());
    assert!(notes_looked(&mut kept), "a note gone");
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    place.same(&after, "an event, a card and a note removed, said by nobody");
    ties_same(&mut kept, &place.config, &after, "an event, a card and a note removed");
}

/// A store the index reads beside the reading (the persons, the papers:
/// sealed on a sealed profile) written by nobody that says it: its stamp
/// moved, it is read again, and the index names the person anew.
#[test]
fn a_store_of_the_index_changed_is_read_again() {
    // The persons' file is shared: the other test that adds a person there waits.
    let _people = crate::test_locks::people();
    let place = Place::new("stores");
    place.task("rent", "Pay the rent", None);
    let mut kept = away();
    let (first, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    ties_same(&mut kept, &place.config, &first, "first");
    let path = crate::persons::Persons::default_path();
    let id = format!("{}-leo", place.mark);
    // Through the store's lock, as Sioul's writers: two tests reading then writing it bare
    // lost each other's person (`kept::` run alone, 25 December 2026: « Léo » never read).
    crate::persons::change(&path, |persons| {
        persons.persons.retain(|p| p.id != id);
        persons.persons.push(crate::persons::Person { id: id.clone(), name: "Léo".into(), relation: "child".into(), ..Default::default() });
    })
    .unwrap();
    // Nothing said: the next reading is the same, and its index reads the persons again by their stamp.
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    let (built, made) = kept.ties(&place.config, &after, Vec::new(), &Told::default());
    assert!(!made.whole, "updated, not made again: {made:?}");
    assert_eq!(built.index.named(&crate::links::person_uri(&id)).map(|n| n.title.clone()), Some("Léo".to_string()));
    ties_same(&mut kept, &place.config, &after, "a person added");
    crate::persons::change(&path, |persons| persons.persons.retain(|p| p.id != id)).unwrap();
}

/// A store the index alone reads, said changed while the reading stays
/// (the window keeps its reading when the persons change): the same
/// reading's index is updated, not handed back as it was.
#[test]
fn a_store_said_changed_updates_the_same_reading_s_index() {
    // The persons' file is shared: a person added by the other test between the two
    // indexes below would move its stamp, and the kept index would be made again.
    let _people = crate::test_locks::people();
    let place = Place::new("said-store");
    place.task("rent", "Pay the rent", None);
    let mut kept = away();
    let (reading, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let (first, _) = kept.ties(&place.config, &reading, Vec::new(), &Told::default());
    let (again, made) = kept.ties(&place.config, &reading, Vec::new(), &Told::default());
    assert!(Arc::ptr_eq(&first, &again) && !made.made, "nothing said: the index kept is handed back");
    let path = crate::persons::Persons::default_path();
    let id = format!("{}-noa", place.mark);
    crate::persons::change(&path, |persons| persons.persons.push(crate::persons::Person { id: id.clone(), name: "Noa".into(), relation: "partner".into(), ..Default::default() })).unwrap();
    let mut told = Told::default();
    told.said(Kind::Persons);
    let (updated, made) = kept.ties(&place.config, &reading, Vec::new(), &told);
    assert!(made.made && !made.whole, "{made:?}");
    assert_eq!(updated.index.named(&crate::links::person_uri(&id)).map(|n| n.title.clone()), Some("Noa".to_string()));
    crate::persons::change(&path, |persons| persons.persons.retain(|p| p.id != id)).unwrap();
}

/// Another process writing (the phone's background step, `sioul mcp`)
/// while the window reads: every update in between gives a reading made of
/// whole files, never a half, and once the writer stops, a look gives the
/// full read's reading. An update never waits for a file's lock either.
#[test]
fn another_process_writing_while_the_window_reads() {
    let place = Place::new("background");
    let paths: Vec<PathBuf> = (0..12).map(|i| place.task(&format!("bg-{i}"), "Written by the window", None)).collect();
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writer = {
        let (paths, stop) = (paths.clone(), Arc::clone(&stop));
        crate::thread_names::spawn_named("kept-writer", move || {
            let mut round = 0;
            while !stop.load(std::sync::atomic::Ordering::SeqCst) || round < 3 {
                for (i, path) in paths.iter().enumerate() {
                    let text: Vec<String> = std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| if l.starts_with("SUMMARY:") { format!("SUMMARY:Written by the background {round}-{i}") } else { l.to_string() }).collect();
                    // Whole files only, as Sioul's writers place them (written beside, then renamed).
                    let next = path.with_extension("new");
                    let _ = std::fs::write(&next, text.join("\r\n") + "\r\n");
                    let _ = std::fs::rename(&next, path);
                }
                round += 1;
            }
        })
    };
    for _ in 0..30 {
        let (reading, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
        let own = reading.tasks.iter().filter(|t| Path::new(&t.key).parent() == Some(place.calendar.dir.as_path())).count();
        assert_eq!(own, paths.len(), "every task read whole at every update");
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    writer.join().unwrap();
    let (last, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    place.same(&last, "after the other process stopped");
    ties_same(&mut kept, &place.config, &last, "after the other process stopped");

    // A file's lock held by another process's writer: the update does not wait for it.
    let held = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (go, ready) = std::sync::mpsc::channel();
    let holder = {
        let (path, held) = (paths[0].clone(), Arc::clone(&held));
        crate::thread_names::spawn_named("kept-lock", move || {
            let _ = crate::filelock::with_lock(&path, || {
                let _ = go.send(());
                std::thread::sleep(Duration::from_secs(3));
                held.store(false, std::sync::atomic::Ordering::SeqCst);
                Ok::<(), String>(())
            });
        })
    };
    ready.recv().unwrap();
    kept.refresh(&place.config, &place.told_calendar(&[paths[0].as_path()]), &BTreeSet::new());
    assert!(held.load(std::sync::atomic::Ordering::SeqCst), "the update ended while the lock was still held");
    holder.join().unwrap();
}

/// Files waiting ten seconds to be deleted (`mail::hidden_pim` in the
/// window) are left out as the window's full read leaves them, and come
/// back when they no longer wait.
#[test]
fn files_waiting_to_be_deleted_are_left_out() {
    let place = Place::new("hidden");
    let rent = place.task("rent", "Pay the rent", None);
    let mut kept = away();
    let hidden = BTreeSet::from([rent.clone()]);
    let (reading, _) = kept.refresh(&place.config, &Told::default(), &hidden);
    assert!(!reading.tasks.iter().any(|t| t.key == rent.display().to_string()));
    let (reading, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(reading.tasks.iter().any(|t| t.key == rent.display().to_string()));
}

/// The kinds said in the window are heard twice when they name items
/// (`changes::listen` and `listen_items`): only one said without names
/// makes a look at every file.
#[test]
fn a_kind_said_with_names_is_not_a_look() {
    let mut told = Told::default();
    told.said(Kind::Calendars);
    told.named(Kind::Calendars, &["/a/b.ics".into(), "uid-1".into()]);
    assert!(!told.unnamed(Kind::Calendars) && told.any(Kind::Calendars));
    told.said(Kind::Calendars);
    assert!(told.unnamed(Kind::Calendars), "said once without names");
    let mut all = Told::default();
    all.add(&told);
    assert_eq!(all, told);
    assert!(Told::everything().any(Kind::Persons) && !Told::default().any(Kind::Persons));
}

/// The time of one task changed, before (everything read and the index
/// built again, as until December 2026) and after (kept), on a profile of a
/// few thousand things; said with `sioul-perf` lines. A bench: run on
/// demand (`cargo test -p sioul-core --lib kept::tests::one_task_changed_bench -- --ignored --nocapture`).
#[test]
#[ignore]
fn one_task_changed_bench() {
    let place = Place::new("bench");
    let mut rent = PathBuf::new();
    for i in 0..1500 {
        let path = place.task(&format!("t{i}"), &format!("Task {i}"), (i % 3 == 0).then_some("sioul:note/flat/lease.md"));
        if i == 0 {
            rent = path;
        }
    }
    for i in 0..600 {
        place.event(&format!("e{i}"), &format!("Event {i}"));
    }
    for i in 0..400 {
        place.card(&format!("c{i}"), &format!("Person {i}"), &format!("p{i}@example.net"));
    }
    for i in 0..500 {
        place.note(&format!("n{i}.md"), &format!("# Note {i}\n\n[[lease]] and [a task](sioul:task/{}-t{i}).\n", place.mark));
    }
    place.note("flat/lease.md", "# Lease\n");
    let mut kept = away();
    let (first, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    kept.ties(&place.config, &first, Vec::new(), &Told::default());

    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Task 0", "Task zero")).unwrap();
    let before = Instant::now();
    let read = Loaded::read(&place.config);
    let built = Built::of(&place.config, &read);
    let before = before.elapsed();
    eprintln!("sioul-perf: bench: one task changed, everything read and the index built: {} ms ({} ties)", before.as_millis(), built.index.len());

    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Task zero", "Task 0")).unwrap();
    let after = Instant::now();
    let (reading, done) = kept.refresh(&place.config, &place.told_calendar(&[rent.as_path()]), &BTreeSet::new());
    let (built, made) = kept.ties(&place.config, &reading, Vec::new(), &Told::default());
    let after = after.elapsed();
    eprintln!("{}", done.line(&reading));
    eprintln!("{}", made.line(&built));
    eprintln!("sioul-perf: bench: one task changed, kept: {} ms ({} ties)", after.as_millis(), built.index.len());
    place.same(&reading, "the bench");
}

/// A restart from the copy kept at the last run: its first update gives
/// the full read's reading at once, no file looked at, and the look after
/// it finds nothing to read again.
#[test]
fn a_restart_from_the_kept_copy_gives_the_full_read_s_reading() {
    let place = Place::new("restart");
    place.task("rent", "Pay the rent", Some("sioul:note/flat/lease.md"));
    place.event("dentist", "Dentist");
    place.card("mina", "Mina Okafor", "mina@landlord.example");
    place.note("flat/lease.md", "# Lease\n\n[[rent]] and [the task](sioul:task/x).\n");
    let mut kept = away();
    let (first, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let bytes = kept.snapshot().expect("a copy");
    let mut again = Kept::restore(&bytes).expect("the copy reads back");
    again.notes_away = true;
    assert!(again.restored());
    let (restored, done) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(done.restored && !done.whole && done.files == 0, "{done:?}");
    assert_eq!(place.own(&restored), place.own(&first), "the copy's reading is the last run's");
    place.same(&restored, "restored from the copy");
    let (looked, done) = again.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    assert!(!done.restored);
    place.same(&looked, "the look after the restart");
    ties_same(&mut again, &place.config, &looked, "the index after the restart");
}

/// A change made while Sioul was stopped (another device's sync, an
/// editor): the first reading is the copy's, and the look right after it
/// finds the change by its stamp.
#[test]
fn a_change_missed_while_stopped_is_found_after_a_restart() {
    let place = Place::new("missed");
    let rent = place.task("rent", "Pay the rent", None);
    let lease = place.note("flat/lease.md", "# Lease\n");
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let bytes = kept.snapshot().unwrap();
    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Pay the rent", "Rent paid while away")).unwrap();
    std::fs::remove_file(&lease).unwrap();
    place.note("flat/new.md", "# New\n");
    let mut again = Kept::restore(&bytes).unwrap();
    again.notes_away = true;
    let (first, _) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(first.tasks.iter().any(|t| t.title == "Pay the rent"), "the copy's reading first");
    let (_, done) = again.refresh(&place.config, &looks(), &BTreeSet::new());
    assert!(done.files >= 1 && done.notes_look_due, "{done:?}");
    assert!(notes_looked(&mut again), "a note gone, one made");
    let (looked, _) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    place.same(&looked, "the changes missed, found by the look");
    assert!(looked.tasks.iter().any(|t| t.title == "Rent paid while away"));
}

/// A copy of another format is never read; one of another build is read,
/// its notes read again at the first update after the one that shows the
/// copy (once after an install), which the window asks right after it
/// (`kept_look_due`; review 50, R50-4: they settled without a move; review
/// 54, R54-2), and once read by this build nothing more moves.
#[test]
fn a_copy_of_another_build_is_read_its_notes_read_again() {
    assert!(Kept::restore(b"{}").is_none());
    assert!(Kept::restore(b"not a copy").is_none());
    let place = Place::new("build");
    let lease = place.note("flat/lease.md", "# Lease\n");
    settled(&lease);
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let text = String::from_utf8(kept.snapshot().unwrap()).unwrap();
    let other = text.replace(&format!("\"version\":\"{}\"", env!("CARGO_PKG_VERSION")), "\"version\":\"0.0.1\"");
    let format = text.replace("\"format\":1", "\"format\":999");
    assert!(Kept::restore(format.as_bytes()).is_none(), "another format");
    let mut again = Kept::restore(other.as_bytes()).expect("another build's copy reads");
    again.notes_away = true;
    let (first, done) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(done.restored);
    place.same(&first, "another build's copy");
    // As on a phone after an install (review 52, R52-2): the look the restored update asks begins,
    // the update the window asks right after it reads the note by name while the look walks, and
    // the walk is handed in after it (something always moved since the last run): read once, not
    // once more after the walk, under the lock.
    let known = again.notes_look_begins().expect("a notes folder");
    let walk = Vault::walk(&known.root);
    let (_, during) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(during.files, 1, "the one note, read again by this build: {during:?}");
    again.notes_looked_away(known.root.clone(), Some(walk), BTreeSet::new());
    assert!(again.handed.is_some());
    let (read, after) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(after.files, 0, "the walk handed in after it: not read again: {after:?}");
    place.same(&read, "read again by this build");
    assert!(!notes_looked(&mut again), "read by this build: nothing moves any more");
    // Read at the look that follows the restored update, with no look away from the lock asked first.
    let mut other = Kept::restore(other.as_bytes()).unwrap();
    other.notes_away = true;
    other.refresh(&place.config, &Told::default(), &BTreeSet::new());
    let (_, done) = other.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    assert!(done.files >= 1 && other.rebuild.is_empty(), "{done:?}");
}

/// A look at the notes when nothing changed reads no note and hands
/// nothing in; one note changed is read again alone; a note named by its
/// writer, made or gone, is read alone without a walk.
#[test]
fn a_look_with_nothing_changed_reads_no_note() {
    let place = Place::new("notes-look");
    let mut files = Vec::new();
    for i in 0..30 {
        files.push(place.note(&format!("n{i}.md"), &format!("# Note {i}\n\n[[n{}]]\n", (i + 1) % 30)));
    }
    files.push(place.note("flat/lease.md", "# Lease\n"));
    for file in &files {
        settled(file);
    }
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let (_, done) = kept.refresh(&place.config, &looks(), &BTreeSet::new());
    assert!(done.notes_look_due, "a look asks the notes' look away from the lock");
    assert!(!notes_looked(&mut kept), "nothing moved: nothing handed in");
    let (quiet, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(done.files, 0, "{done:?}");
    place.same(&quiet, "nothing changed");

    // One note changed: read again alone.
    std::fs::write(&files[3], "# Note 3, changed\n\n[[lease]]\n").unwrap();
    assert!(notes_looked(&mut kept));
    let (after, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(done.files, 1, "{done:?}");
    place.same(&after, "one note changed");

    // Named by its writer: made in a new folder, then gone, no walk.
    let mut told = Told::default();
    told.said(Kind::Notes);
    told.named(Kind::Notes, &["work/plan.md".to_string()]);
    std::fs::create_dir_all(place.notes.join("work")).unwrap();
    place.note("work/plan.md", "# Plan\n");
    let (after, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert_eq!(done.files, 1, "{done:?}");
    place.same(&after, "a note made, named");
    std::fs::remove_file(place.notes.join("work/plan.md")).unwrap();
    let (after, _) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert!(after.vault.as_deref().is_some_and(|v| !v.notes.iter().any(|n| n.path == "work/plan.md")), "gone");
}

/// One message come into one folder: that folder alone is read again, and
/// the index equals one made of every folder (`MailIndex::build_ranked`).
#[test]
// A folder's time is set through File::open, which Windows refuses for a folder.
#[cfg_attr(windows, ignore = "a folder's time cannot be set through File::open on Windows")]
fn a_mail_folder_changed_is_read_again_alone() {
    crate::config::stand_ins_only();
    let base = std::env::temp_dir().join(format!("sioul-kept-mail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let an_hour_ago = SystemTime::now() - Duration::from_secs(3600);
    let put = |folder: &str, name: &str, id: &str| {
        let dir = base.join(folder).join("cur");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(base.join(folder).join("new")).unwrap();
        std::fs::write(dir.join(format!("{name}.U1-1.sioul{}2,S", crate::maildir::INFO)), format!("Message-ID: <{id}>\r\nFrom: A <a@example.org>\r\nSubject: Hello {name}\r\n\r\nBody\r\n")).unwrap();
    };
    let settle = |folder: &str| {
        for part in ["cur", "new"] {
            std::fs::File::open(base.join(folder).join(part)).unwrap().set_modified(an_hour_ago).unwrap();
        }
    };
    put("", "1", "one@example.org");
    put(".Archives", "2", "two@example.org");
    settle("");
    settle(".Archives");
    let roots = [crate::mailindex::Root { account: format!("kept-{}", std::process::id()), path: base.clone(), folders: Vec::new() }];
    let mut kept = away();
    assert_eq!(kept.look_mail(&roots, true, &crate::files::Pass::new()), 2);
    assert_eq!(format!("{:?}", kept.mail), format!("{:?}", MailIndex::build_ranked(&roots)));
    assert_eq!(kept.look_mail(&roots, false, &crate::files::Pass::new()), 0, "nothing moved: nothing read");
    put(".Archives", "3", "three@example.org");
    assert_eq!(kept.look_mail(&roots, false, &crate::files::Pass::new()), 1, "the archive alone");
    assert_eq!(format!("{:?}", kept.mail), format!("{:?}", MailIndex::build_ranked(&roots)));
    assert!(kept.mail.get("three@example.org").is_some());
    let _ = std::fs::remove_dir_all(&base);
}

/// The update's line says where its time went, kind by kind, counts and times only.
#[test]
fn the_kept_line_says_the_time_of_each_kind() {
    let line = Refreshed { restored: true, ..Refreshed::default() }.line(&Loaded::default());
    for kind in ["calendars 0 ms", "cards 0 ms", "notes 0 ms", "drafts 0 ms", "mail 0 ms", "budget, projects and links 0 ms", "assembled 0 ms", "from the copy kept"] {
        assert!(line.contains(kind), "{kind}: {line}");
    }
}

/// A start from the copy dates and resolves no note (the copy holds them
/// as the last reading had them), and gives a full read's reading; an
/// update that changes no note shares the notes and the mail with the
/// reading before it instead of copying them. A copy kept before the notes
/// were in it reads too, its notes resolved once.
#[test]
fn a_restored_start_and_quiet_updates_make_nothing_again() {
    let place = Place::new("assembled");
    place.task("rent", "Pay the rent", None);
    for i in 0..20 {
        settled(&place.note(&format!("n{i}.md"), &format!("# Note {i}\n\n[[n{}]] [[lease]]\n", (i + 1) % 20)));
    }
    settled(&place.note("flat/lease.md", "# Lease\n"));
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let bytes = kept.snapshot().unwrap();
    let mut again = Kept::restore(&bytes).unwrap();
    again.notes_away = true;
    assert!(!again.resolution.is_empty() && again.made_vault.is_some(), "the notes as made, from the copy");
    let (first, done) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(done.restored);
    place.same(&first, "restored, nothing resolved again");
    // A task said changed: the notes and the mail are the same as the reading before's.
    let rent = place.calendar.dir.join(format!("{}-rent.ics", place.mark));
    std::fs::write(&rent, std::fs::read_to_string(&rent).unwrap().replace("Pay the rent", "Pay the rent now")).unwrap();
    let (second, _) = again.refresh(&place.config, &place.told_calendar(&[rent.as_path()]), &BTreeSet::new());
    assert!(matches!((&first.vault, &second.vault), (Some(a), Some(b)) if Arc::ptr_eq(a, b)), "the notes shared");
    assert!(Arc::ptr_eq(&first.mail, &second.mail), "the mail shared");
    place.same(&second, "a task changed, the notes shared");
    // A copy kept before the notes were in it: read, the notes made and resolved once.
    // Taken after the task changed: a restored copy trusts what it kept until the
    // window's look at every stamp, which this reading does not ask.
    let bytes = again.snapshot().unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("vault");
    object.remove("resolution");
    let older = serde_json::to_vec(&value).unwrap();
    let mut old = Kept::restore(&older).expect("an older copy reads");
    old.notes_away = true;
    let (from_old, _) = old.refresh(&place.config, &Told::default(), &BTreeSet::new());
    place.same(&from_old, "from a copy without the notes made");
}

/// The safety floor is long where the system tells of other programs'
/// changes, and a minute elsewhere (perf, 16 December 2026: the notes'
/// folder stamped whole each minute at rest, with a watch on it).
#[test]
fn every_file_is_looked_at_often_only_where_no_watch_hears_changes() {
    let watched = cfg!(any(target_os = "linux", target_os = "android"));
    assert_eq!(LOOK_EVERY >= std::time::Duration::from_secs(600), watched);
    assert!(LOOK_EVERY >= std::time::Duration::from_secs(60));
}

/// The notes are read by their names; the folder is walked whole only at
/// the first look of a run, when they are said without names, by the
/// hourly net, and at a look at everything on a computer whose notes no
/// watch answers for (item 16, 25 December 2026: a phone walked its 3 044
/// folders after every exchange). A note written in place and named by
/// nobody waits for the net where the watch answers for the notes.
#[test]
fn the_notes_are_walked_only_where_nothing_names_them() {
    let place = Place::new("notes-named");
    let lease = place.note("flat/lease.md", "# Lease\n");
    let plan = place.note("plan.md", "# Plan\n");
    settled(&lease);
    settled(&plan);
    // A computer whose watch answers for the notes.
    let mut kept = Kept { notes_watched: true, ..Kept::new() };
    let (_, done) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    assert_eq!(done.notes_walk, Some(NotesWalk::First), "{done:?}");
    // Written in place by another program, said by nobody: a look at everything walks nothing.
    let (quiet, done, tries) = everything_looked(&mut kept, &place.config, |i| std::fs::write(&plan, format!("# Plan {i}\n")).unwrap());
    assert_eq!((done.notes_walk, done.notes_named), (None, 0), "{done:?}");
    // A try read whole (the settings moved) read the plan as written then.
    let read = if tries == 0 { "Plan".to_string() } else { format!("Plan {}", tries - 1) };
    assert!(quiet.vault.as_deref().is_some_and(|v| v.notes.iter().any(|n| n.path == "plan.md" && n.title == read)), "not read: nobody named it");
    // Named by the window's watch: read alone, no walk.
    let mut told = Told::default();
    told.named(Kind::Notes, &["plan.md".to_string()]);
    let (named, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert_eq!((done.notes_walk, done.notes_named, done.files), (None, 1, 1), "{done:?}");
    place.same(&named, "a note named by the watch");
    // Said without names: walked.
    let mut told = Told::default();
    told.said(Kind::Notes);
    let (_, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert_eq!(done.notes_walk, Some(NotesWalk::Unnamed), "{done:?}");
    // The net: an hour after the last walk, said or not (a minute's look never walks).
    // By the wall clock (review 50, R50-12: `Instant` stops while a phone sleeps); a clock set
    // back an hour or more walks once, a smaller step back nothing.
    let in_an_hour = SystemTime::now() + NOTES_LOOK_EVERY + Duration::from_secs(1);
    assert_eq!(kept.notes_walk_due(&Told::default(), in_an_hour), Some(NotesWalk::Net));
    assert_eq!(kept.notes_walk_due(&Told::everything(), SystemTime::now() + Duration::from_secs(60)), None);
    assert_eq!(kept.notes_walk_due(&Told::default(), SystemTime::now() - NOTES_LOOK_EVERY - Duration::from_secs(60)), Some(NotesWalk::Net));
    assert_eq!(kept.notes_walk_due(&Told::default(), SystemTime::now() - Duration::from_secs(5)), None);
    // A walk finds a note written in place, said by nobody (the net, or the first look of a run).
    std::fs::write(&lease, "# Lease, renewed\n").unwrap();
    kept.notes_looked = None;
    let (walked, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(done.notes_walk, Some(NotesWalk::First), "{done:?}");
    place.same(&walked, "a walk finds the note written in place");
    let (_, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(done.notes_walk, None, "the net counts from its walk: {done:?}");
    // No watch on a computer (macOS, Windows, a folder too big): a look at everything walks, as
    // before, and the net comes each `LOOK_EVERY`.
    kept.notes_watched = false;
    assert_eq!(kept.notes_walk_due(&Told::default(), SystemTime::now() + LOOK_EVERY + Duration::from_secs(1)), Some(NotesWalk::Net));
    let (_, done, _) = everything_looked(&mut kept, &place.config, |_| {});
    assert_eq!(done.notes_walk, Some(NotesWalk::Everything), "{done:?}");
    let (_, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!(done.notes_walk, None, "{done:?}");
    // A phone, watched or not: a look at everything never walks its notes (seconds there).
    let mut phone = away();
    phone.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let (_, done, _) = everything_looked(&mut phone, &place.config, |_| {});
    assert!(!done.notes_look_due && done.notes_walk.is_none(), "{done:?}");
    // The first look of a run, from the copy kept: one walk asked away from the lock, then none.
    let mut again = Kept::restore(&phone.snapshot().unwrap()).unwrap();
    again.notes_away = true;
    let (_, done) = again.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(done.notes_look_due && done.notes_walk == Some(NotesWalk::First), "{done:?}");
    let (_, done) = again.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    assert!(!done.notes_look_due, "asked once: {done:?}");
}

/// A look at everything (`Told::everything`) that read nothing whole: the
/// settings' file, which other tests write meanwhile, taken as it is just
/// before, and the look tried again in the rare case it moved in between;
/// `before` runs before each try, given its number. The reading, its
/// update, and how many tries read everything whole first.
fn everything_looked(kept: &mut Kept, config: &Config, mut before: impl FnMut(usize)) -> (Arc<Loaded>, Refreshed, usize) {
    for i in 0..5 {
        before(i);
        kept.config = Stamp::read(&crate::config::default_path());
        kept.config_sure = true;
        let (loaded, done) = kept.refresh(config, &Told::everything(), &BTreeSet::new());
        if !done.whole {
            return (loaded, done, i);
        }
    }
    panic!("the settings' file moved at every try");
}

/// Why the notes were walked, and how many were named, are in the update's line.
#[test]
fn the_kept_line_says_how_the_notes_were_read() {
    let named = Refreshed { notes_named: 3, ..Refreshed::default() }.line(&Loaded::default());
    assert!(named.contains("notes: 3 named;"), "{named}");
    let walked = Refreshed { notes_walk: Some(NotesWalk::Net), ..Refreshed::default() }.line(&Loaded::default());
    assert!(walked.contains("notes: 0 named, walked (the net);"), "{walked}");
    let asked = Refreshed { notes_walk: Some(NotesWalk::First), notes_look_due: true, ..Refreshed::default() }.line(&Loaded::default());
    assert!(asked.contains("notes: 0 named, a walk asked away from the lock (the first look);"), "{asked}");
}

/// A note read within two seconds of its write is read once more at the
/// next look, but it moved nothing: the walk is handed in, no plan is made
/// again (item 16: a phone said « something moved » at every look). One
/// still under two seconds old stays a move; a stamp that moved, a file
/// made or gone, a folder made or gone move; a file never stamped is read
/// again without a move.
#[test]
fn a_note_read_too_soon_settles_without_a_move() {
    let place = Place::new("settling");
    let lease = place.note("flat/lease.md", "# Lease\n");
    // Its time half a minute ahead: read now, whatever this machine's speed, it is not trusted yet.
    std::fs::File::options().write(true).open(&lease).unwrap().set_modified(SystemTime::now() + Duration::from_secs(30)).unwrap();
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let known = kept.notes_known().unwrap();
    assert!(!known.files["flat/lease.md"].1, "read right after its write: not trusted yet");
    let walk = Vault::walk(&place.notes);
    let soon = notes_compared(&known, &walk, SystemTime::now());
    let later = notes_compared(&known, &walk, SystemTime::now() + Duration::from_secs(60));
    assert_eq!((soon.doubtful, soon.moved()), (1, true), "{soon:?}");
    assert_eq!((later.settling, later.moved(), later.hand()), (1, false, true), "{later:?}");
    assert!(later.words().starts_with("nothing moved (") && later.words().contains("1 settling"), "{}", later.words());
    // Every other class against the same knowledge.
    let mut other = walk.clone();
    other.folders.push("trip".to_string());
    other.files.push(Listed { path: place.notes.join("new.md"), relative: "new.md".into(), name: "new.md".into(), kind: crate::notes::NoteKind::Text, metadata: None });
    let found = notes_compared(&known, &other, SystemTime::now() + Duration::from_secs(60));
    assert_eq!((found.made, found.folders, found.moved()), (1, 1, true), "{found:?}");
    let gone = notes_compared(&known, &crate::notes::Walk { files: Vec::new(), folders: walk.folders.clone() }, SystemTime::now());
    assert_eq!((gone.gone, gone.moved()), (1, true), "{gone:?}");
    let unstamped_known = NotesKnown { root: known.root.clone(), files: BTreeMap::from([("flat/lease.md".to_string(), (None, false))]), folders: known.folders.clone() };
    let mut unstamped_walk = walk.clone();
    unstamped_walk.files[0].metadata = None;
    let unstamped = notes_compared(&unstamped_known, &unstamped_walk, SystemTime::now());
    assert_eq!((unstamped.unstamped, unstamped.moved(), unstamped.hand()), (1, false, true), "{unstamped:?}");
    assert_eq!(notes_compared(&unstamped_known, &walk, SystemTime::now()).changed, 1, "stamped now, not then");
    // The whole round, as the stamps will be trusted: the look moves nothing (no plan made
    // again) and hands the walk in; the next update reads the note once more.
    let shared = std::sync::Mutex::new(std::mem::take(&mut kept));
    assert!(!check_notes_after(&shared, Duration::from_secs(60)), "settling is no move");
    let mut kept = shared.into_inner().unwrap();
    // By name, not as the walk (review 50, R50-1): a walk applied later would be older than what is read meanwhile.
    assert!(kept.handed.is_none() && kept.settle.contains("flat/lease.md"), "handed in by name, to be read once more");
    assert!(kept.named_since.is_none(), "nothing handed in against what was known: names no longer noted");
    let (after, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!((done.files, done.notes_settled), (0, 1), "{done:?}");
    assert!(done.line(&after).contains("notes: 0 named, 1 settled;"), "{}", done.line(&after));
    place.same(&after, "read once more");
}

/// Review 50, R50-6: a note read within two seconds of its write is not
/// trusted yet; walks come once an hour now, so the first update past those
/// two seconds reads it once more by name. A program that wrote it again in
/// the same second, the same size and time, nobody naming it (the watch takes
/// it for Sioul's own write), is read then, not an hour later; then trusted,
/// it is read no more.
#[test]
fn a_note_read_too_soon_is_read_again_at_the_next_update() {
    let place = Place::new("unsure");
    let lease = place.note("flat/lease.md", "# Lease A\n");
    settled(&lease);
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    // Written 300 ms ago and named: read at once, not trusted yet. The machine has 1.7 s for the
    // writes and the update below (review 52, R52-7: a loaded runner, an antivirus on each write).
    let written = SystemTime::now() - Duration::from_millis(300);
    let rewrite = |text: &str| {
        std::fs::write(&lease, text).unwrap();
        std::fs::File::options().write(true).open(&lease).unwrap().set_modified(written).unwrap();
    };
    rewrite("# Lease B\n");
    let mut told = Told::default();
    told.said(Kind::Notes);
    told.named(Kind::Notes, &["flat/lease.md".to_string()]);
    kept.refresh(&place.config, &told, &BTreeSet::new());
    assert!(!kept.notes["flat/lease.md"].sure, "read within two seconds of its write (this machine took over 1.7 s to write and read one note)");
    // Written again in the same second by another program, the same size and time, named by nobody.
    rewrite("# Lease C\n");
    // Past two seconds after the write's time, however long the steps above took.
    std::thread::sleep(Duration::from_millis(1800));
    let (after, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!((done.notes_walk, done.files, done.notes_settled), (None, 0, 1), "{done:?}");
    assert!(after.vault.as_deref().is_some_and(|v| v.notes.iter().any(|n| n.path == "flat/lease.md" && n.title == "Lease C")), "the second write read");
    assert!(kept.notes["flat/lease.md"].sure, "trusted from now on");
    place.same(&after, "read once more, past two seconds");
    let (_, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!((done.files, done.notes_settled), (0, 0), "trusted: read no more: {done:?}");
}

/// Review 50, R50-1: on a phone a walk of the notes takes seconds, and is
/// handed in after the notes read by name meanwhile. Applied, it is older
/// than they are: a note the exchange brought meanwhile stays (it used to
/// leave the page for an hour), a note removed meanwhile does not come back,
/// and the folders go with them.
#[test]
fn a_walk_handed_in_late_keeps_what_was_read_by_name_meanwhile() {
    let place = Place::new("late-walk");
    let lease = place.note("flat/lease.md", "# Lease\n");
    let old = place.note("old.md", "# Old\n");
    settled(&lease);
    settled(&old);
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    // A look away from the lock begins, and walks the folder before the writes below.
    let known = kept.notes_look_begins().expect("a notes folder");
    let walk = Vault::walk(&known.root);
    // Meanwhile a note is brought in a new folder and another removed, each named and read at once.
    std::fs::create_dir_all(place.notes.join("work")).unwrap();
    place.note("work/plan.md", "# Plan\n");
    std::fs::remove_file(&old).unwrap();
    let mut told = Told::default();
    told.said(Kind::Notes);
    told.named(Kind::Notes, &["work/plan.md".to_string(), "old.md".to_string()]);
    let (read, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert_eq!((done.notes_walk, done.files), (None, 2), "{done:?}");
    place.same(&read, "read by name");
    // The walk made before them handed in, as a phone hands it in (something always moved since the last run).
    kept.notes_looked_away(known.root.clone(), Some(walk), BTreeSet::new());
    assert!(kept.handed.is_some());
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    let vault = after.vault.as_deref().unwrap();
    assert!(vault.notes.iter().any(|n| n.path == "work/plan.md") && vault.folders.contains(&"work".to_string()), "the note brought meanwhile stays: {:?}", vault.folders);
    assert!(!vault.notes.iter().any(|n| n.path == "old.md"), "the note removed meanwhile does not come back");
    place.same(&after, "a walk handed in late");
    // A walk made here since (a reading made whole where it walks here: a computer's) is newer:
    // a late one is not taken.
    let known = kept.notes_look_begins().unwrap();
    let stale = Vault::walk(&known.root);
    let mut settings = Told::default();
    settings.said(Kind::Settings);
    kept.notes_away = false;
    let (_, done) = kept.refresh(&place.config, &settings, &BTreeSet::new());
    assert_eq!((done.whole, done.notes_walk), (true, Some(NotesWalk::First)), "{done:?}");
    kept.notes_looked_away(known.root.clone(), Some(stale), BTreeSet::new());
    assert!(kept.handed.is_none() && kept.named_since.is_none(), "a walk older than the one made here is not taken");
}

/// Review 50, R50-9: on a phone a reading made whole for a setting (one
/// changed on the computer, brought by the exchange) no longer walks the
/// notes under the kept reading's lock: no setting changes what a note
/// says, so they are carried across as read, with a look away from the lock
/// still under way and the names read meanwhile; read whole, the rest equals
/// a full read. A computer still walks them there (a millisecond or two).
#[test]
fn a_phone_s_reading_made_whole_for_a_setting_does_not_walk_its_notes() {
    let place = Place::new("whole-phone");
    let lease = place.note("flat/lease.md", "# Lease\n");
    settled(&lease);
    place.task("rent", "Pay the rent", Some("sioul:note/flat/lease.md"));
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let known = kept.notes_look_begins().unwrap();
    let walk = Vault::walk(&known.root);
    // A note made and named while the look runs, then a setting said: made whole.
    place.note("plan.md", "# Plan\n");
    let mut told = Told::default();
    told.named(Kind::Notes, &["plan.md".to_string()]);
    told.said(Kind::Settings);
    let (whole, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert!(done.whole && done.notes_walk.is_none() && !done.notes_look_due, "no walk, here or asked: {done:?}");
    assert_eq!(done.notes_named, 1, "{done:?}");
    place.same(&whole, "made whole, the notes carried across");
    ties_same(&mut kept, &place.config, &whole, "the index made whole beside the notes carried");
    // The look under way still hands its walk in, and the note named meanwhile stays.
    kept.notes_looked_away(known.root.clone(), Some(walk), BTreeSet::new());
    assert!(kept.handed.is_some(), "carried across: still taken");
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    place.same(&after, "the late walk applied after a reading made whole");
    assert!(after.vault.as_deref().is_some_and(|v| v.notes.iter().any(|n| n.path == "plan.md")));
}

/// A note gone by its name takes the folders it emptied out of the notes'
/// folders (the exchange removes them): the page does not keep them until
/// the next walk. A folder still there stays.
#[test]
fn a_note_gone_by_name_takes_its_emptied_folders() {
    let place = Place::new("gone-folders");
    std::fs::create_dir_all(place.notes.join("trip/days")).unwrap();
    let day = place.note("trip/days/one.md", "# Day one\n");
    place.note("flat/lease.md", "# Lease\n");
    let mut kept = away();
    let (first, _) = kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    assert!(first.vault.as_deref().is_some_and(|v| v.folders.contains(&"trip/days".to_string())));
    std::fs::remove_file(&day).unwrap();
    std::fs::remove_dir(place.notes.join("trip/days")).unwrap();
    std::fs::remove_dir(place.notes.join("trip")).unwrap();
    let mut told = Told::default();
    told.named(Kind::Notes, &["trip/days/one.md".to_string()]);
    let (after, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
    assert_eq!(done.notes_walk, None, "{done:?}");
    let folders = after.vault.as_deref().map(|v| v.folders.clone()).unwrap_or_default();
    assert!(!folders.iter().any(|f| f.starts_with("trip")) && folders.contains(&"flat".to_string()), "{folders:?}");
    place.same(&after, "a note and its folders gone, named");
}

/// What `run` said, as the window's listeners tell it to the kept reading
/// (`changes::listen`, `listen_items`): each kind said, and the names given.
fn told_by(run: impl FnOnce()) -> Told {
    let (((), ids), kinds) = crate::changes::heard(|| crate::changes::heard_ids(run));
    let mut told = Told::default();
    for kind in kinds {
        told.said(kind);
    }
    for (kind, names) in ids {
        told.named(kind, &names);
    }
    told
}

/// Review 52, R52-4: Sioul's own acts on the notes' structure name what
/// they changed, a folder by its path and a `/` (`notes::folder_named`),
/// and the kept reading reads those names alone, a folder by one look: a
/// folder made empty, a note moved into it, a folder renamed with an empty
/// one inside, an empty one removed, a folder deleted with its note and put
/// back. None walks the notes (each did, said without names: 7 to 11 s on a
/// phone), and each reading equals a full read. A folder named gone takes
/// what was below it out, notes included.
#[test]
fn the_notes_structural_acts_are_read_by_name() {
    let place = Place::new("acts");
    std::fs::create_dir_all(place.notes.join("trip/photos")).unwrap();
    let day = place.note("trip/day.md", "# Day\n");
    settled(&day);
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let read = |kept: &mut Kept, told: Told, said: &str| -> Arc<Loaded> {
        assert!(!told.unnamed(Kind::Notes) && told.names(Kind::Notes).next().is_some(), "{said}: named");
        let (after, done) = kept.refresh(&place.config, &told, &BTreeSet::new());
        assert_eq!((done.whole, done.notes_walk, done.notes_look_due), (false, None, false), "{said}: no walk: {done:?}");
        place.same(&after, said);
        after
    };
    let folders = |loaded: &Arc<Loaded>| loaded.vault.as_deref().map(|v| v.folders.clone()).unwrap_or_default();
    let root = place.notes.clone();
    let after = read(&mut kept, told_by(|| {
        crate::notes::make_folder(&root, "", "archive").unwrap();
    }), "an empty folder made");
    assert!(folders(&after).contains(&"archive".to_string()), "{:?}", folders(&after));
    let vault = after.vault.clone().unwrap();
    let after = read(&mut kept, told_by(|| {
        crate::notes::move_note(&vault, "trip/day.md", "archive").unwrap();
    }), "a note moved");
    let vault = after.vault.clone().unwrap();
    let after = read(&mut kept, told_by(|| {
        crate::notes::rename_folder(&vault, "trip", "voyage").unwrap();
    }), "a folder renamed with an empty one inside");
    assert!(folders(&after).contains(&"voyage/photos".to_string()) && !folders(&after).iter().any(|f| f.starts_with("trip")), "{:?}", folders(&after));
    let after = read(&mut kept, told_by(|| crate::notes::remove_folder(&root, "voyage/photos").unwrap()), "an empty folder removed");
    assert!(!folders(&after).contains(&"voyage/photos".to_string()));
    let mut deleted = None;
    read(&mut kept, told_by(|| deleted = Some(crate::notes::trash_folder(&root, "archive").unwrap())), "a folder deleted with its note");
    let after = read(&mut kept, told_by(|| crate::notes::untrash_folder(&root, &deleted.unwrap()).unwrap()), "and put back");
    assert!(after.vault.as_deref().is_some_and(|v| v.notes.iter().any(|n| n.path == "archive/day.md")));
    // Removed by another program, named by its folder alone: its notes go with it.
    std::fs::remove_dir_all(root.join("archive")).unwrap();
    let mut told = Told::default();
    told.said(Kind::Notes);
    told.named(Kind::Notes, &[crate::notes::folder_named("archive")]);
    let after = read(&mut kept, told, "a folder gone, named");
    assert!(after.vault.as_deref().is_some_and(|v| !v.notes.iter().any(|n| n.path.starts_with("archive/"))));
}

/// Review 54, R54-1: a folder named while it cannot be looked at for another reason than its
/// absence (a passing error of a phone's shared storage, a sealed store closed) keeps its notes
/// in the reading, and its name is read again at the next update, which finds it there; gone
/// (not found) or no longer a folder, it leaves with its notes, as before.
#[test]
fn a_folder_that_cannot_be_looked_at_keeps_its_notes() {
    let place = Place::new("folder-unread");
    settled(&place.note("archive/day.md", "# Day\n"));
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let root = place.notes.clone();
    let holds = |kept: &Kept| kept.notes.contains_key("archive/day.md") && kept.folders.contains(&"archive".to_string());
    assert!(holds(&kept));
    kept.reread_folder_with(&root, "archive", |_| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "refused")));
    assert!(holds(&kept), "a look refused takes nothing out");
    assert!(kept.settle.contains("archive/"), "its name read again at the next update");
    kept.reread_folder_with(&root, "archive", |_| Err(std::io::Error::new(std::io::ErrorKind::Other, "store closed")));
    assert!(holds(&kept));
    // The next update reads the name again, the folder there: everything stays, nothing waits.
    let (after, done) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert_eq!((done.whole, done.notes_walk), (false, None), "no walk: {done:?}");
    assert!(holds(&kept) && !kept.settle.contains("archive/"), "read again and found");
    assert!(after.vault.as_deref().is_some_and(|v| v.notes.iter().any(|n| n.path == "archive/day.md")));
    // Not found, or not a folder: gone with its notes.
    kept.reread_folder_with(&root, "archive", |_| Ok(false));
    assert!(!holds(&kept) && !kept.notes.contains_key("archive/day.md"), "a file in its place: gone");
    let mut told = Told::default();
    told.said(Kind::Notes);
    told.named(Kind::Notes, &["archive/day.md".to_string()]);
    kept.refresh(&place.config, &told, &BTreeSet::new());
    assert!(holds(&kept), "named again: back");
    kept.reread_folder_with(&root, "archive", |_| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "gone")));
    assert!(!holds(&kept) && !kept.settle.contains("archive/"), "not found: gone, nothing waits");
}

/// Review 52, R52-5 and R52-6, on a phone's kept reading. The names read
/// while a look ran stay noted after its walk is applied only while a later
/// look runs (its walk is older than they are), and stop being noted once
/// none does (they grew until the next look). A look that ends with nothing
/// moved drops a walk still waiting from an earlier one: what that walk saw
/// is no longer on the disk (a file made and removed meanwhile, named by
/// nobody), and applied it would bring it back until the next walk, an hour.
#[test]
fn a_waiting_walk_is_dropped_when_a_later_look_finds_nothing_moved() {
    let place = Place::new("waiting-walk");
    settled(&place.note("flat/lease.md", "# Lease\n"));
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    // A look walks, a note is named and read meanwhile, the walk is handed in.
    let known = kept.notes_look_begins().unwrap();
    let walk = Vault::walk(&known.root);
    settled(&place.note("plan.md", "# Plan\n"));
    let mut told = Told::default();
    told.said(Kind::Notes);
    told.named(Kind::Notes, &["plan.md".to_string()]);
    kept.refresh(&place.config, &told, &BTreeSet::new());
    kept.notes_looked_away(known.root.clone(), Some(walk), BTreeSet::new());
    // A second look begins before that walk is applied: the name stays noted after it.
    let second = kept.notes_look_begins().unwrap();
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(kept.named_since.as_ref().is_some_and(|names| names.contains("plan.md")), "a look under way: still noted");
    place.same(&after, "the first walk applied, a look under way");
    kept.notes_looked_away(second.root.clone(), Some(Vault::walk(&second.root)), BTreeSet::new());
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(kept.named_since.is_none(), "applied with no look under way: no longer noted");
    place.same(&after, "the second walk applied");
    // A look walks while a file exists that nobody names; its walk waits.
    let known = kept.notes_look_begins().unwrap();
    let ghost = place.note("ghost.pdf", "%PDF-1.4\n");
    let walk = Vault::walk(&known.root);
    kept.notes_looked_away(known.root.clone(), Some(walk), BTreeSet::new());
    assert!(kept.handed.is_some());
    // Removed before that walk is applied, named by nobody: the next look finds nothing moved.
    std::fs::remove_file(&ghost).unwrap();
    assert!(!notes_looked(&mut kept), "nothing moved against what is known");
    assert!(kept.handed.is_none() && kept.named_since.is_none(), "the waiting walk dropped");
    let (after, _) = kept.refresh(&place.config, &Told::default(), &BTreeSet::new());
    assert!(after.vault.as_deref().is_some_and(|v| !v.notes.iter().any(|n| n.path == "ghost.pdf")), "the file made and removed does not come back");
    place.same(&after, "a waiting walk dropped");
}

/// The task's file written again under another title, its stamp trusted at
/// once, and the reading updated: something read since the last copy. Never
/// by the settings' file, which other tests write meanwhile (`looks`): it
/// moved, everything is read whole and the last copy's time forgotten.
fn retitled(kept: &mut Kept, place: &Place, title: &str) {
    let path = place.task("rent", title, None);
    settled(&path);
    let (_, done) = kept.refresh(&place.config, &looks(), &BTreeSet::new());
    assert!(done.files > 0, "{done:?}");
}

/// The copy for the next start is written at most every ten minutes while
/// things change (`SAVE_EVERY`: thirty seconds until 29 December 2026, 1.5 MB
/// sealed after nearly every update on a computer), at once the first time,
/// and at once when Sioul is put away or closes (`snapshot_now`) if anything
/// was read since the last copy; never when nothing was.
#[test]
fn the_kept_index_is_written_at_most_every_ten_minutes_and_at_once_when_put_away() {
    assert_eq!(SAVE_EVERY, Duration::from_secs(600));
    let place = Place::new("copy-pace");
    let path = place.task("rent", "Pay the rent", None);
    settled(&path);
    let mut kept = away();
    kept.refresh(&place.config, &Told::everything(), &BTreeSet::new());
    let start = Instant::now();
    assert!(kept.snapshot_due_at(start, false).is_some(), "the first copy at once");
    retitled(&mut kept, &place, "Pay the rent today");
    assert!(kept.snapshot_due_at(start + Duration::from_secs(30), false).is_none(), "thirty seconds on: not yet");
    assert!(kept.snapshot_due_at(start + SAVE_EVERY - Duration::from_secs(1), false).is_none(), "nor a moment before ten minutes");
    assert!(kept.snapshot_due_at(start + SAVE_EVERY, false).is_some(), "ten minutes on");
    retitled(&mut kept, &place, "Rent paid");
    let later = start + SAVE_EVERY + Duration::from_secs(60);
    assert!(kept.snapshot_due_at(later, false).is_none(), "a minute after the last copy: not yet");
    assert!(kept.snapshot_due_at(later, true).is_some(), "put away, or closing: at once");
    assert!(kept.snapshot_due_at(later + Duration::from_secs(1), true).is_none(), "nothing read since: nothing written");
}
