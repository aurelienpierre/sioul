// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Paper letters, for the window (docs/porch.md, "Paper letters"): the scans
//! dropped in the inbox folder, and those linked where they are, read in the
//! background (no notification: they wait for the window, as mail does), then
//! each a card on the Letters page: who, what, how much, by when; a task for
//! its date, its appointment in the agenda, its scan filed with its project;
//! the letters filed after, by year. The place is there before any scan: the
//! folder they go to, opened, added to or linked from the page, and whether
//! this computer reads them (`reader`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, json, load_config, say, tr};
use serde::Serialize;
use sioul_core::letters::{Letter, Letters};
use sioul_core::storage::Places;
use sioul_core::tasks::{Link, TaskEdit};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

static BUSY: Mutex<()> = Mutex::new(());
/// Why scans could not be read lately (no OCR program): said on the cards' place.
static MISSING: Mutex<String> = Mutex::new(String::new());
/// Whether this computer reads scans, and when that was asked: "" when it
/// does, else how to install what reads them. None until the first tick asks.
static READER: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);
/// How long an answer about the reading programs holds: one installed meanwhile is seen within it.
const READER_FRESH: std::time::Duration = std::time::Duration::from_secs(600);

const SCANS: &[&str] = &["pdf", "png", "jpg", "jpeg", "tif", "tiff", "webp"];

/// The inbox: the folder chosen, else `inbox` in the letters' folder (`Config::letters_inbox`).
pub(crate) fn inbox() -> Option<PathBuf> {
    load_config().letters_inbox()
}

/// What installs the programs that read scans, when this computer lacks them
/// (as last asked, `tick`); "" when it reads them, on a phone, or not asked yet.
pub(crate) fn reader_hint() -> String {
    if cfg!(target_os = "android") {
        return String::new();
    }
    let missing = MISSING.lock().map(|m| m.clone()).unwrap_or_default();
    if !missing.is_empty() {
        return missing;
    }
    READER.lock().ok().and_then(|r| r.as_ref().map(|(_, said)| said.clone())).unwrap_or_default()
}

/// The id a scan's letter gets when it is read (`tick`), and the day it
/// came: the day of its file's time, then a digest of its name, size and
/// time (`source_of`). Known before the reading, so that a file a site
/// offered, filed as a letter, opens its letter once read (`downloads`).
pub(crate) fn letter_id(path: &Path) -> (String, jiff::civil::Date) {
    sioul_core::letters::scan_id(path)
}

fn source_of(path: &Path) -> String {
    sioul_core::letters::scan_source(path)
}

/// The scans in the inbox not read yet, read; off the window's thread. A
/// phone reads none (docs/porch.md, "Paper letters"): a computer does, and the
/// cards it makes reach the phone with your notes.
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {
    if cfg!(target_os = "android") {
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("letters", move || {
        let Some(_busy) = crate::backend::one_at_a_time(&BUSY) else { return };
        let config = load_config();
        // Letters switched off (Settings ▸ Features, docs/features.md): no scan read; read once it is on.
        if !sioul_core::features::on(&config, sioul_core::features::Feature::Letters) {
            return;
        }
        let looked = sioul_core::words::Words::of(&config);
        // Whether reading works here, said on the Porch before any scan comes; asked again every ten minutes.
        let stale = READER.lock().map(|r| r.as_ref().is_none_or(|(at, _)| at.elapsed() >= READER_FRESH)).unwrap_or(false);
        if stale {
            let said = if sioul_sync::ocr::reads_here() { String::new() } else { sioul_sync::ocr::install_hint(&looked.ocr.tesseract) };
            let changed = READER.lock().map(|mut r| {
                let changed = r.as_ref().is_none_or(|(_, before)| *before != said);
                *r = Some((std::time::Instant::now(), said));
                changed
            });
            if changed.unwrap_or(false) {
                let _ = qt.queue(|mut sioul| sioul.as_mut().letters_changed());
            }
        }
        // The arrival folder, and the old one in the notes folder while it is there (`letters_inboxes`).
        let Some(places) = config.places() else { return };
        let read: Vec<crate::files::ReadDir> = config.letters_inboxes().iter().filter_map(|inbox| crate::files::read_dir(inbox).ok()).collect();
        if read.is_empty() {
            return;
        }
        let scans: Vec<PathBuf> = read.into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).collect();
        let projects = sioul_core::projects::ProjectStore::load(&places.records).map(|s| s.projects).unwrap_or_default();
        let ocr = |path: &Path, id: &str| sioul_sync::ocr::text_of(path, &sioul_core::config::cache_dir().join("ocr").join(id), &looked.ocr.tesseract);
        // The household as its store has it when each scan is read.
        let addressee = |text: &str| sioul_core::persons::letter_addressee(text, &sioul_core::persons::Persons::default_path(), &config, &crate::persons::papers_of(&config));
        let taken = read_inbox(&places, &scans, &looked, &projects, &addressee, &ocr) > 0;
        // The scans linked where they are, read the same way.
        let linked = read_linked(&places, &looked, &projects, &addressee, &ocr);
        if taken || linked > 0 {
            let _ = qt.queue(|mut sioul| sioul.as_mut().letters_changed());
            let _ = shared;
        }
    });
}

/// What the letters already know of a scan in the inbox (`known_as`).
#[derive(Debug, PartialEq, Eq)]
enum Known {
    /// No letter of theirs is this scan: it is read into a letter of its own.
    New,
    /// A letter was read from it as it is now (the same name, size and time).
    Read,
    /// A scan linked where it is, from the inbox, not read yet: `read_linked` reads it into that letter.
    Linked,
    /// A letter that names this very file and holds no trace of its reading
    /// (a list written by another program, or by hand): that letter, by its id.
    Traceless(String),
}

/// Where a file is, as the system names it: two spellings of one place are one place.
fn place_of(path: &Path) -> PathBuf {
    crate::files::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// What `letters` know of the scan at `scan` (its `source`, the day it came:
/// `letter_id`). A scan is one letter: the one read from it as it is now;
/// else one that names this very place and holds no trace of a reading yet
/// (no `source`), as long as it is linked (read into that letter at a coming
/// minute), or still waiting and dated the scan's own day. Absence proves
/// nothing, and never lost comes before never doubled: a letter done with,
/// of another day, or read from that place when it held other bytes (the
/// file touched, or another scan put there under the same name) does not
/// stand for it, and the scan is read as a letter of its own.
fn known_as(letters: &Letters, scan: &Path, source: &str, day: jiff::civil::Date) -> Known {
    if letters.list.iter().any(|l| l.source == source) {
        return Known::Read;
    }
    let here = place_of(scan);
    let mut traceless = letters.list.iter().filter(|l| l.source.is_empty() && place_of(&letters.file_path(l)) == here);
    if traceless.clone().any(|l| l.linked) {
        return Known::Linked;
    }
    traceless.find(|l| l.status != "done" && l.received == Some(day)).map_or(Known::New, |l| Known::Traceless(l.id.clone()))
}

/// The scans of the inbox (`scans`, among other files) that no letter
/// stands for yet (`known_as`), read by `read` (a file and the letter's id:
/// its text; whom it is for, by `addressee`), then added to the letters as the file holds them then, each
/// checked again there; a letter that names its scan without a trace of its
/// reading takes that scan's trace, nothing else of it changed (what it says
/// counts until you correct it). One still being written waits; a missing
/// program leaves them unread, said on the page (`MISSING`). How many
/// letters were added or given their trace.
fn read_inbox(places: &Places, scans: &[PathBuf], looked: &sioul_core::words::Words, projects: &[sioul_core::projects::Project], addressee: &dyn Fn(&str) -> String, read: &dyn Fn(&Path, &str) -> Result<String, sioul_sync::ocr::Unread>) -> usize {
    let Ok(letters) = Letters::load_at(places) else { return 0 };
    // Read first (seconds each), then added to the letters as the file holds them then.
    let mut found: Vec<(Letter, PathBuf)> = Vec::new();
    let mut traced: Vec<(String, PathBuf, jiff::civil::Date)> = Vec::new();
    for path in scans.iter().filter(|p| p.present_file() && p.extension().is_some_and(|e| SCANS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))) {
        // A file still being written (a scanner, a sync) is read, or its trace taken, next time.
        if crate::files::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() < 20) {
            continue;
        }
        let source = source_of(path);
        let (id, received) = letter_id(path);
        match known_as(&letters, path, &source, received) {
            Known::Read | Known::Linked => continue,
            Known::Traceless(_) => {
                traced.push((source, path.clone(), received));
                continue;
            }
            Known::New => {}
        }
        let mut letter = Letter { id: id.clone(), file: places.letters.named(path), source, received: Some(received), status: "new".into(), ..Letter::default() };
        match read(path, &id) {
            Ok(text) => {
                letter.reading = sioul_core::letters::read(looked, &text, received);
                letter.reading.addressee = addressee(&text);
                // The reading's guess only where no project is chosen: one you chose on a linked scan stays.
                if letter.project.trim().is_empty() {
                    letter.project = sioul_core::letters::project_of(&text, &letter.reading.sender, projects).unwrap_or_default();
                }
                let _ = letters.save_text(&id, &text);
                if let Ok(mut missing) = MISSING.lock() {
                    missing.clear();
                }
            }
            Err(sioul_sync::ocr::Unread::Missing(hint)) => {
                // Kept, unread: it can still be filed by hand; read once a program is there.
                if let Ok(mut missing) = MISSING.lock() {
                    *missing = hint;
                }
                continue;
            }
            Err(sioul_sync::ocr::Unread::Failed(e)) => letter.problem = e,
        }
        found.push((letter, path.clone()));
    }
    if found.is_empty() && traced.is_empty() {
        return 0;
    }
    // Over the letters as they are now: one may have come for the same scan meanwhile (a link, another reading).
    Letters::change_at(places, |letters| {
        let mut n = 0;
        for (source, path, day) in traced {
            if let Known::Traceless(of) = known_as(letters, &path, &source, day)
                && let Some(mut letter) = letters.get(&of).cloned()
            {
                letter.source = source;
                letters.put(letter);
                n += 1;
            }
        }
        for (letter, path) in found {
            if known_as(letters, &path, &letter.source, letter.received.unwrap_or_else(|| sioul_core::zone::now().date())) == Known::New {
                letters.put(letter);
                n += 1;
            }
        }
        n
    })
    .unwrap_or(0)
}

/// The scans linked where they are (`link`) not read yet, read by `read`
/// (a file and the letter's id: its text), as the inbox's are, each written
/// over the letters as they are then; one still being written, or gone, waits.
/// A missing program stops them all, said on the page (`MISSING`). Whom each is for, by
/// `addressee`, as the inbox's. How many were read.
fn read_linked(places: &Places, looked: &sioul_core::words::Words, projects: &[sioul_core::projects::Project], addressee: &dyn Fn(&str) -> String, read: &dyn Fn(&Path, &str) -> Result<String, sioul_sync::ocr::Unread>) -> usize {
    let Ok(letters) = Letters::load_at(places) else { return 0 };
    let mut done: Vec<Letter> = Vec::new();
    for letter in letters.list.iter().filter(|l| l.linked && l.source.is_empty()) {
        let path = letters.file_path(letter);
        let young = crate::files::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() < 20);
        if !path.present_file() || young {
            continue;
        }
        let mut letter = letter.clone();
        match read(&path, &letter.id) {
            Ok(text) => {
                let received = letter.received.unwrap_or_else(|| sioul_core::zone::now().date());
                letter.reading = sioul_core::letters::read(looked, &text, received);
                letter.reading.addressee = addressee(&text);
                // The reading's guess only where no project is chosen: one you chose on a linked scan stays.
                if letter.project.trim().is_empty() {
                    letter.project = sioul_core::letters::project_of(&text, &letter.reading.sender, projects).unwrap_or_default();
                }
                let _ = letters.save_text(&letter.id, &text);
                if let Ok(mut missing) = MISSING.lock() {
                    missing.clear();
                }
            }
            Err(sioul_sync::ocr::Unread::Missing(hint)) => {
                if let Ok(mut missing) = MISSING.lock() {
                    *missing = hint;
                }
                break;
            }
            Err(sioul_sync::ocr::Unread::Failed(e)) => letter.problem = e,
        }
        letter.source = source_of(&path);
        done.push(letter);
    }
    let n = done.len();
    if n > 0 {
        let written = Letters::change_at(places, |letters| {
            for letter in done {
                // Still linked and unread there (not filed or taken out meanwhile).
                let Some(mut now) = letters.get(&letter.id).filter(|l| l.linked && l.source.is_empty()).cloned() else { continue };
                // Over the letter as it is now: what was said of it, or chosen, before it was read stays.
                now.take_reading(&letter.reading);
                (now.source, now.problem) = (letter.source, letter.problem);
                if now.project.trim().is_empty() {
                    now.project = letter.project;
                }
                letters.put(now);
            }
        });
        if written.is_err() {
            return 0;
        }
    }
    n
}

/// Scans chosen elsewhere on this computer (a JSON array of `file://`
/// addresses, or of paths), linked where they are: each a letter of its own,
/// read like the others at a coming minute (`read_linked`), never copied,
/// never moved when filed (`Letter::linked`). What happened, in a sentence;
/// and the addresses that name no file Sioul could read later (a phone's
/// documents, `chosen::linkable`), said, which the window offers to add as
/// copies instead.
pub(crate) fn link(files: &str) -> (String, Vec<String>) {
    let Some(places) = load_config().places() else { return (tr().text("papers-no-store", None), Vec::new()) };
    let chosen: Vec<String> = serde_json::from_str(files).unwrap_or_default();
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut elsewhere: Vec<String> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    for url in chosen.iter().filter(|u| !u.trim().is_empty()) {
        match crate::chosen::linkable(url) {
            Some(path) => paths.push(path),
            None => {
                said.push(say("letters-link-phone", &[("name", crate::chosen::shown_name(url))]));
                elsewhere.push(url.clone());
            }
        }
    }
    said.insert(0, link_in(&places, &paths));
    (said.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "), elsewhere)
}

/// `link`, into the letters kept at `places`.
fn link_in(places: &Places, paths: &[PathBuf]) -> String {
    let mut chosen: Vec<Letter> = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !path.extension().is_some_and(|e| SCANS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str())) {
            problems.push(say("letters-add-not-scan", &[("name", name)]));
            continue;
        }
        if !path.present_file() {
            problems.push(say("letters-link-missing", &[("name", name)]));
            continue;
        }
        // Where it is, as the system names it: two ways to one file are one letter.
        let path = crate::files::canonicalize(path).unwrap_or_else(|_| path.clone());
        let file = path.display().to_string();
        let received = crate::files::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| jiff::Timestamp::try_from(t).ok()).map(|t| t.to_zoned(sioul_core::zone::current()).date()).unwrap_or_else(|| sioul_core::zone::now().date());
        let id = format!("{received}-{:08x}", file.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)));
        chosen.push(Letter { id, file, received: Some(received), status: "new".into(), linked: true, ..Letter::default() });
    }
    let linked = Letters::change_at(places, |letters| {
        let mut n = 0usize;
        for letter in chosen {
            // Already a letter: linked before, or read from the inbox where it lies (one place, one letter).
            let here = place_of(Path::new(&letter.file));
            if letters.list.iter().any(|l| l.file == letter.file || l.id == letter.id || place_of(&letters.file_path(l)) == here) {
                continue;
            }
            letters.put(letter);
            n += 1;
        }
        n
    });
    let mut said: Vec<String> = Vec::new();
    match linked {
        Ok(0) => {}
        Ok(n) => said.push(tr().text("letters-linked", Some(&tr().counted(n)))),
        Err(e) => said.push(e),
    }
    said.extend(problems);
    said.join(" ")
}

#[derive(Serialize)]
struct LetterView {
    id: String,
    sender: String,
    /// What it is about (`letterrecord::subject_shown`); "" when nothing says it.
    subject: String,
    /// Whether « Correct… » is offered (`letterrecord::corrects`).
    corrects: bool,
    kind: &'static str,
    kind_label: String,
    received: String,
    /// What it says, a sentence each: what it asks, by when, registered, your number.
    lines: Vec<String>,
    /// Its scan, where it is on this computer.
    file: String,
    deadline: String,
    appointment: bool,
    task: String,
    project: String,
    problem: String,
    /// Linked where it is (`Letter::linked`): it stays there.
    linked: bool,
    /// Its scan is no longer where the letter says: moved or deleted, said calmly.
    gone: bool,
    /// Linked, not read yet: read at a coming minute.
    waiting: bool,
    /// Whom it is for, by person id ("me" for you): its ties, else its addressee (docs/persons.md).
    persons: Vec<String>,
    /// Its tags, each shown with its look (docs/looks.md).
    tags: Vec<String>,
    /// Received, sent or a draft (`letters::State`).
    state: &'static str,
    /// The person's own folder it is in, as `a/b`; "" for none (`Letters::folder_of`).
    folder: String,
    /// Written in Sioul (a Markdown source beside its PDF): it opens in the letters' editor.
    written: bool,
    /// The person's number with the sender, as read: a reply's "your reference".
    reference: String,
    /// Whether it waits on the Porch (`Letter::waits_on_porch`): received and
    /// not done, its own state alone; one dealt with stays on this page, filed.
    porch: bool,
}

/// The letters filed in one year, the newest first.
#[derive(Serialize)]
struct FiledYear {
    year: String,
    letters: Vec<LetterView>,
}

#[derive(Serialize)]
struct ProjectChoice {
    id: String,
    title: String,
}

#[derive(Serialize, Default)]
struct View {
    inbox: String,
    /// The letters waiting, then those filed, by year, the newest first.
    letters: Vec<LetterView>,
    filed: Vec<FiledYear>,
    projects: Vec<ProjectChoice>,
    /// No OCR program, and scans waiting: how to install one.
    missing: String,
    /// No OCR program, before any scan: how to install one ("" when this computer reads scans, or not known yet).
    reader: String,
    /// Whom a letter may be for, {id, name}, you first (its card's "For").
    choices: Vec<serde_json::Value>,
    /// The states, {id, label, folders}, in their order: the tree's first
    /// lines, each with the person's own folders inside it, as `a/b`
    /// (`Letters::folders_in`), under it (FolderTree.qml).
    states: Vec<serde_json::Value>,
    /// The person's own folders of every state, each as `a/b`, sorted: the Move dialog's (`Letters::folders`).
    folders: Vec<String>,
    /// The letters' list read: until then (no letters' folder known yet, or a
    /// list that does not read this minute), the page's tree keeps the line
    /// it was left on rather than judge it gone (FolderTree.qml, `ready`).
    read: bool,
}

/// A letter's task as its row and its card say it (`task`), by the id this
/// device knows it by: Sioul's UID, or the id a list that keeps no UID gave
/// it (`Letter::task_elsewhere`), so that "Its task" opens the task that is
/// here (review of 679f96a, later 2); "" when the tasks known here (`tasks`,
/// None before the first read: as the letter says) hold it not, so that the
/// row offers "A task for that date" again rather than open a task that is
/// not here (review of e5bd27b, later 2).
pub(crate) fn task_shown(letter: &Letter, tasks: Option<&[sioul_core::tasks::Task]>) -> String {
    match tasks {
        Some(tasks) => found_task(letter, tasks).map(|t| t.uid.clone()).unwrap_or_default(),
        None => letter.task.clone(),
    }
}

/// The letter's task among `tasks`: by its UID, or by the id a list that
/// keeps no UID gave it (`Letter::task_in`'s rule).
fn found_task<'a>(letter: &Letter, tasks: &'a [sioul_core::tasks::Task]) -> Option<&'a sioul_core::tasks::Task> {
    letter.task_of(tasks)
}

/// A task on disk made for this letter elsewhere, whose letters.toml has
/// not come yet: one that links the letter's scan as filed (`describedby`,
/// `dated::links_scan`, read on every device relative to the notes folder
/// `root`). Adopted rather than a second made (review of 679f96a, later 1).
fn adoptable<'a>(letter: &Letter, tasks: &'a [sioul_core::tasks::Task], root: &Path) -> Option<&'a sioul_core::tasks::Task> {
    let scan = letter.file.replace('\\', "/");
    if !letter.task.is_empty() || scan.is_empty() {
        return None;
    }
    tasks.iter().find(|t| t.links.iter().any(|l| l.rel == "describedby" && sioul_core::dated::links_scan(l.uri.trim(), &scan, root)))
}

/// Its task taken out of the letters that name it, once that task is
/// deleted here (its ten seconds to undo over: `mail::perform`): the letter's
/// date asked is drawn again, and its row offers a task for it. Nothing
/// written when no letter names it. Whether any was.
pub(crate) fn untie_task(root: &Path, uid: &str) -> Result<bool, String> {
    // By Sioul's UID, or by the id a list that keeps no UID gave it here (review of 679f96a, later 2).
    let names = |l: &Letter| !l.task.is_empty() && (l.task == uid || (!l.task_elsewhere.is_empty() && l.task_elsewhere == uid));
    if uid.is_empty() || !Letters::load(root)?.list.iter().any(names) {
        return Ok(false);
    }
    Letters::try_change(root, |letters| {
        let tied: Vec<Letter> = letters.list.iter().filter(|l| names(l)).cloned().collect();
        for mut letter in tied {
            letter.task.clear();
            letter.task_elsewhere.clear();
            letters.put(letter);
        }
        Ok(true)
    })
}

/// The tasks a row of letters may trust to say a letter's task: the plan's,
/// while it is current (`PlanShown::current`: no write since it was read).
/// After any write (a task just made for a letter among them) none, so that
/// the row says the letter's own task until the plan is made again, never ""
/// for a task the plan has not read yet (review of 21436bf, M1).
fn tasks_trusted(plan: Option<Arc<crate::work::PlanShown>>) -> Option<Arc<sioul_core::links::Loaded>> {
    trusted_if(plan, crate::work::PlanShown::current)
}

/// `tasks_trusted`, whether a plan is current asked of `current` (the
/// tests', which other tests' writes would make flaky through the stamp).
fn trusted_if(plan: Option<Arc<crate::work::PlanShown>>, current: impl Fn(&crate::work::PlanShown) -> bool) -> Option<Arc<sioul_core::links::Loaded>> {
    plan.filter(|p| current(p)).map(|p| Arc::clone(p.loaded()))
}

/// A file just removed (its text, read before): when it held a task, the
/// letters naming that task are untied (`untie_task`), by the task's own UID
/// (`tasks::task_of_text`), never another component's (an alarm's UID, RFC
/// 9074); an event or a time block unties nothing (review of 21436bf, later
/// 4). Whether any letter was.
pub(crate) fn untie_removed(root: &Path, text: &str) -> bool {
    sioul_core::tasks::task_of_text(text, &sioul_core::zone::current()).is_some_and(|task| untie_task(root, &task.uid).unwrap_or(false))
}

/// The letters not done with, then those filed by year, as JSON; each
/// letter's task as the tasks known here say it (`task_shown`, the plan's
/// while current: nothing read here).
pub(crate) fn view() -> String {
    view_hiding(&std::collections::BTreeSet::new())
}

/// `view`, its chooser of persons without those whose Delete waits for Undo's
/// seconds (`hidden`, their addresses: `mail::hidden_later`, review 62 R62-10).
pub(crate) fn view_hiding(hidden: &std::collections::BTreeSet<String>) -> String {
    let mut view = View {
        inbox: inbox().map(|p| p.display().to_string()).unwrap_or_default(),
        missing: MISSING.lock().map(|m| m.clone()).unwrap_or_default(),
        reader: READER.lock().ok().and_then(|r| r.as_ref().map(|(_, said)| said.clone())).unwrap_or_default(),
        ..View::default()
    };
    match load_config().places() {
        Some(places) => fill(&mut view, &places, tasks_trusted(crate::work::plan_shown()), hidden),
        None => view.states = states(None),
    }
    json(&view)
}

/// The states in their order, each {id, label, folders}: its words in your
/// language, and the person's own folders inside it (none before the list
/// is read): the tree of the Letters page.
fn states(letters: Option<&Letters>) -> Vec<serde_json::Value> {
    sioul_core::letters::State::ALL
        .iter()
        .map(|st| {
            let folders = letters.map(|l| l.folders_in(*st)).unwrap_or_default();
            serde_json::json!({ "id": st.id(), "label": tr().text(&format!("letters-state-{}", st.id()), None), "folders": folders })
        })
        .collect()
}

/// The letters of the notes folder `root` into `view`: waiting, then filed by
/// year; each one's task as `known` says it (`task_shown`).
fn fill(view: &mut View, places: &Places, known: Option<Arc<sioul_core::links::Loaded>>, hidden: &std::collections::BTreeSet<String>) {
    view.states = states(None);
    let Ok(letters) = Letters::load_at(places) else { return };
    view.read = true;
    view.states = states(Some(&letters));
    view.folders = letters.folders();
    let today = sioul_core::zone::now().date();
    // Whom each is for (docs/persons.md): its ties, else its address block's name.
    let config = load_config();
    let (store, local, own) = (crate::persons::store(), sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path()), crate::persons::own_names(&config));
    view.choices = crate::persons::paper_choices(&store, hidden);
    let projects = sioul_core::projects::ProjectStore::load(&places.records).map(|s| s.projects).unwrap_or_default();
    view.projects = projects.iter().filter(|c| c.is_current()).map(|c| ProjectChoice { id: c.id.clone(), title: c.title.clone() }).collect();
    let mut filed: std::collections::BTreeMap<i16, Vec<(jiff::civil::Date, LetterView)>> = std::collections::BTreeMap::new();
    for letter in letters.list.iter() {
        let r = &letter.reading;
        let day = |d: jiff::civil::Date| tr().day_in(d, today);
        let mut lines = Vec::new();
        let (persons, for_line) = crate::persons::letter_persons(&store, &local, &own, letter);
        if !for_line.is_empty() {
            lines.push(for_line);
        }
        if let Some(amount) = r.amount {
            lines.push(say("letter-amount", &[("amount", tr().money(amount))]));
        }
        if let Some(deadline) = r.deadline {
            lines.push(deadline_line(day(deadline), &r.why));
        }
        if let Some((date, time)) = r.appointment {
            let when = match time {
                Some((h, m)) => format!("{} {h:02}:{m:02}", day(date)),
                None => day(date),
            };
            lines.push(say("letter-appointment", &[("when", when)]));
        }
        if r.registered {
            lines.push(tr().text("letter-registered", None));
        }
        if let Some(dated) = r.dated {
            lines.push(say("letter-dated", &[("date", day(dated))]));
        }
        if !r.reference.is_empty() {
            lines.push(say("letter-reference", &[("reference", r.reference.clone())]));
        }
        // Answered by a letter written here: said, so that it can be filed as done.
        if let Some(answer) = letters.answer_to(&letter.id, &local) {
            lines.push(match answer.reading.dated {
                Some(sent) if answer.state == sioul_core::letters::State::Sent => say("letter-answered-on", &[("date", day(sent))]),
                _ if answer.state == sioul_core::letters::State::Sent => tr().text("letter-answered", None),
                _ => tr().text("letter-answer-draft", None),
            });
        }
        let file = letters.file_path(letter);
        let shown = LetterView {
            id: letter.id.clone(),
            sender: if r.sender.is_empty() { tr().text("letter-unknown-sender", None) } else { r.sender.clone() },
            subject: crate::letterrecord::subject_shown(letter),
            corrects: crate::letterrecord::corrects(letter),
            kind: r.kind.id(),
            kind_label: tr().text(&format!("letter-kind-{}", r.kind.id()), None),
            received: letter.received.map(day).unwrap_or_default(),
            lines,
            file: file.display().to_string(),
            deadline: r.deadline.map(|d| d.to_string()).unwrap_or_default(),
            appointment: r.appointment.is_some(),
            task: task_shown(letter, known.as_ref().map(|l| l.tasks.as_slice())),
            project: letter.project.clone(),
            problem: letter.problem.clone(),
            linked: letter.linked,
            gone: !file.present_file(),
            waiting: letter.linked && letter.source.is_empty() && letter.problem.is_empty(),
            persons,
            tags: letter.tags.clone(),
            state: letter.state.id(),
            folder: letters.folder_of(letter),
            written: !letter.markdown.is_empty(),
            reference: r.reference.clone(),
            porch: letter.waits_on_porch(),
        };
        if letter.status == "done" {
            let date = r.dated.or(letter.received).unwrap_or(today);
            filed.entry(date.year()).or_default().push((date, shown));
        } else {
            view.letters.push(shown);
        }
    }
    view.filed = filed
        .into_iter()
        .rev()
        .map(|(year, mut letters)| {
            letters.sort_by(|a, b| b.0.cmp(&a.0));
            FiledYear { year: year.to_string(), letters: letters.into_iter().map(|(_, l)| l).collect() }
        })
        .collect();
}

/// A letter's date asked, in words, with the words that set it when it has any.
pub(crate) fn deadline_line(day: String, why: &str) -> String {
    if why.trim().is_empty() { say("letter-deadline-alone", &[("date", day)]) } else { say("letter-deadline", &[("date", day), ("why", why.to_string())]) }
}

/// One letter of the list at `places` changed under the file's lock, over the
/// letters as they are then: the letter as it was before.
fn with_letter_at(places: &Places, id: &str, change: impl FnOnce(&mut Letters, &mut Letter) -> Result<(), String>) -> Result<Letter, String> {
    Letters::try_change_at(places, |letters| {
        let was = letters.get(id).cloned().ok_or_else(|| tr().text("papers-gone", None))?;
        let mut letter = was.clone();
        change(letters, &mut letter)?;
        letters.put(letter);
        Ok(was)
    })
}

fn with_letter(id: &str, change: impl FnOnce(&mut Letters, &mut Letter) -> Result<String, String>) -> String {
    let result = (|| {
        let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
        // Read, changed and written under the file's lock: over the letters as they are then.
        Letters::try_change_at(&places, |letters| {
            let mut letter = letters.get(id).cloned().ok_or_else(|| tr().text("papers-gone", None))?;
            let said = change(letters, &mut letter)?;
            letters.put(letter);
            Ok(said)
        })
    })();
    match result {
        Ok(said) => said,
        Err(e) => e,
    }
}

/// The letter's own task whose deletion waits for its Undo (`removed`): its file.
fn deleted_task_of(letter: &Letter, all: &[sioul_core::tasks::Task], removed: &std::collections::BTreeSet<std::path::PathBuf>) -> Option<std::path::PathBuf> {
    all.iter().filter(|t| letter.task_in(std::slice::from_ref(*t))).map(|t| std::path::PathBuf::from(&t.key)).find(|path| removed.contains(path))
}

/// The tasks read, less those whose deletion waits for its Undo (`removed`: `mail::hidden_pim`).
fn here_but(tasks: &[sioul_core::tasks::Task], removed: &std::collections::BTreeSet<std::path::PathBuf>) -> Vec<sioul_core::tasks::Task> {
    tasks.iter().filter(|t| !removed.contains(Path::new(&t.key))).cloned().collect()
}

/// Whether a letter needs a task made for its date: none named, or the one
/// it names in none of this device's lists (deleted, `Letter::task_in`). A
/// task there is never made twice, whatever a row says of it before the plan
/// is made again, and a double press makes one (review of 21436bf, M1).
fn needs_task(letter: &Letter, tasks: &[sioul_core::tasks::Task]) -> bool {
    !letter.task_in(tasks)
}

/// A task for its date, in your usual list, tied to its scan and its project;
/// nothing when the letter's task is there already (`needs_task`), and the
/// task another device made for it adopted (`adoptable`). A task whose
/// deletion waits for its Undo counts as gone: the press makes the new one at
/// once, the deletion still unties the old (review of 679f96a, later 5), and
/// that deletion is done then, its Undo gone, so that it never gives two tasks
/// for one scan (review of ab7daa4, later 16).
pub(crate) fn make_task(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> String {
    let removed = crate::mail::hidden_pim(shared).0;
    // The scans' folder, which a task's link to its scan is read from.
    let root = load_config().places().map(|places| places.letters.base);
    with_letter(id, |letters, letter| {
        let all = sioul_core::tasks::all(&sioul_core::zone::current());
        let tasks = here_but(&all, &removed);
        if !needs_task(letter, &tasks) {
            return Ok(String::new());
        }
        if let Some(old) = deleted_task_of(letter, &all, &removed) {
            crate::mail::remove_now(qt, shared, &old);
        }
        // Filed first: the task's link holds where the scan stays.
        letters.file_away(letter)?;
        if let Some(found) = root.as_deref().and_then(|root| adoptable(letter, &tasks, root)) {
            letter.task = found.uid.clone();
            return Ok(String::new());
        }
        let r = &letter.reading;
        let amount = r.amount.map(|a| tr().money(a)).unwrap_or_default();
        let title = say(&format!("letter-task-{}", r.kind.id()), &[("sender", r.sender.clone()), ("amount", amount)]);
        let notes = [r.why.clone(), if r.reference.is_empty() { String::new() } else { say("letter-reference", &[("reference", r.reference.clone())]) }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
        let scan = crate::backend::file_url(&letters.file_path(letter));
        let edit = TaskEdit {
            title: title.trim().to_string(),
            notes,
            due: r.deadline.map(|d| d.to_string()).unwrap_or_default(),
            estimate: 20,
            projects: if letter.project.is_empty() { Vec::new() } else { vec![letter.project.clone()] },
            links: vec![Link { uri: scan, label: tr().text("letter-scan", None), rel: "describedby".into() }],
            ..TaskEdit::default()
        };
        let list = sioul_core::tasks::default_list().map(|l| format!("{}/{}", l.account, l.id));
        let uid = match list {
            Some(list) => crate::work::create_task(qt, shared, &edit, &list)?,
            None => crate::work::no_list()?,
        };
        letter.task = uid;
        Ok(String::new())
    })
}

/// Its appointment in the agenda, an hour long, tied to its scan (filed first, so the tie holds).
/// One made for it before is said instead, on whatever day it is (`event_there`): an appointment
/// put right since never gives two events.
pub(crate) fn make_event(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> String {
    let held = load_config().places().and_then(|places| Letters::load_at(&places).ok()).and_then(|l| Some((l.get(id)?.clone(), l)));
    if let Some((letter, letters)) = held {
        let removed = crate::mail::hidden_pim(shared).0;
        let there = event_there(&letters, &letter, &sioul_core::agenda::event_refs(), &|key| removed.contains(Path::new(key)));
        if !there.is_empty() {
            return there;
        }
    }
    let filed = with_letter(id, |letters, letter| letters.file_away(letter).map(|()| String::new()));
    if !filed.is_empty() {
        return filed;
    }
    let letter = load_config().places().and_then(|places| Letters::load_at(&places).ok()).and_then(|l| Some((l.get(id)?.clone(), l)));
    let Some((letter, letters)) = letter else { return tr().text("papers-gone", None) };
    let Some((date, time)) = letter.reading.appointment else { return String::new() };
    crate::pim::save_event(qt, shared, "", &event_of(&letters, &letter, date, time).to_string(), "").err().unwrap_or_default()
}

/// The event made for a letter's appointment already (`dated::event_made`), in words: its title,
/// its day and its hour, and that it is changed there when they are not the appointment's (an
/// appointment without an hour: its day alone); "" for none.
fn event_there(letters: &Letters, letter: &Letter, events: &[sioul_core::agenda::EventRef], gone: &dyn Fn(&str) -> bool) -> String {
    let Some((date, time)) = letter.reading.appointment else { return String::new() };
    let zone = sioul_core::zone::current();
    let from = sioul_core::timeline::midnight(date, &zone);
    let to = date.tomorrow().map_or(from, |next| sioul_core::timeline::midnight(next, &zone));
    // One tied by hand counts within an hour of the appointment: another of that day is not it.
    let near = match time.and_then(|(h, m)| date.at(h, m, 0, 0).to_zoned(zone.clone()).ok()) {
        Some(at) => (at.timestamp().as_second() - 3_600, at.timestamp().as_second() + 3_601),
        None => (from, to),
    };
    // One that lasts the whole day has no hour to compare: the day's own.
    let whole_day: Vec<sioul_core::agenda::EventRef> = events.iter().filter(|e| e.all_day).cloned().collect();
    let Some(event) = sioul_core::dated::event_made(letters, letter, events, Some(near), gone).or_else(|| sioul_core::dated::event_made(letters, letter, &whole_day, Some((from, to)), gone)) else { return String::new() };
    let start = jiff::Timestamp::from_second(event.start).map(|t| t.to_zoned(zone)).ok();
    let on = start.as_ref().map_or(date, |t| t.date());
    let at = start.filter(|_| !event.all_day).map(|t| (t.hour(), t.minute()));
    let day = tr().day_in(on, sioul_core::zone::now().date());
    let day = at.map_or(day.clone(), |(h, m)| format!("{day}, {h:02}:{m:02}"));
    let same = on == date && (time.is_none() || at == time);
    say(if same { "letter-event-there" } else { "letter-event-other-time" }, &[("title", event.summary.clone()), ("day", day)])
}

/// The event form "Into the agenda" saves for a letter's appointment on
/// `date` (at `time`): an hour long, or to the end of the day for one at
/// 23:00 or later, or the whole day; its scan's link, and the letter's
/// address labelled with its sender ("A letter" without one), so that the
/// event stands for the letter's appointment on every device
/// (`dated::letter_event`) and its tie reads by name (review of part 4, later
/// 11); in the letter's project, as its task is (`make_task`), so that what
/// the project keeps from agents keeps the event too (re-check of 857c39e, §3.4).
pub(crate) fn event_of(letters: &Letters, letter: &Letter, date: jiff::civil::Date, time: Option<(i8, i8)>) -> serde_json::Value {
    let (start, end, all_day) = match time {
        Some((h, m)) if h >= 23 => (format!("{date}T{h:02}:{m:02}"), format!("{date}T23:59"), false),
        Some((h, m)) => (format!("{date}T{h:02}:{m:02}"), format!("{date}T{:02}:{m:02}", h + 1), false),
        None => (date.to_string(), date.to_string(), true),
    };
    let sender = letter.reading.sender.trim();
    let label = if sender.is_empty() { tr().text("letter-unknown-sender", None) } else { sender.to_string() };
    serde_json::json!({
        "title": say("letter-event", &[("sender", letter.reading.sender.clone())]),
        "notes": letter.reading.why,
        "start": start,
        "end": end,
        "all_day": all_day,
        "links": [crate::backend::file_url(&letters.file_path(letter)), { "uri": sioul_core::links::letter_uri(&letter.id), "label": label }],
        "projects": if letter.project.is_empty() { Vec::new() } else { vec![letter.project.clone()] },
    })
}

/// Done with it: its project set, its scan filed in `letters/<year>/`; said
/// with Undo, which sets it waiting again (`undone_now`). What went wrong, else "".
pub(crate) fn done(qt: &QtThread, shared: &Arc<Shared>, id: &str, project: &str) -> String {
    let id = id.to_string();
    changed_with_undo(qt, shared, "letters-done-said", |places| done_now(places, &id, project), {
        let id = id.clone();
        move |places, was| undone_now(places, &id, was)
    })
}

/// `done` over the list at `places`: the letter as it was.
pub(crate) fn done_now(places: &Places, id: &str, project: &str) -> Result<Letter, String> {
    with_letter_at(places, id, |letters, letter| {
        if !project.is_empty() {
            letter.project = project.to_string();
        }
        letters.file_away(letter)?;
        letter.status = "done".into();
        Ok(())
    })
}

/// The Undo of `done_now`: the letter's state of being dealt with and its
/// project as they were, while it is still done; its scan stays where it was
/// filed, never moved twice.
pub(crate) fn undone_now(places: &Places, id: &str, was: &Letter) -> Result<(), String> {
    with_letter_at(places, id, |_, letter| {
        if letter.status != "done" {
            return Err(tr().text("undo-too-late", None));
        }
        letter.status = was.status.clone();
        letter.project = was.project.clone();
        Ok(())
    })
    .map(drop)
}

/// Moved to another state or folder of the person's own (`Letters::file_into`):
/// its scan moved there, never copied; a linked scan stays where it is. Said
/// with Undo, which moves it back (`unmoved_now`). What went wrong, else "".
pub(crate) fn move_to(qt: &QtThread, shared: &Arc<Shared>, id: &str, state: &str, folder: &str) -> String {
    let (id, state) = (id.to_string(), sioul_core::letters::State::of(state).unwrap_or_default());
    changed_with_undo(qt, shared, "letters-moved-said", |places| move_now(places, &id, state, folder), {
        let id = id.clone();
        move |places, (was, to): &(LetterPlace, LetterPlace)| unmoved_now(places, &id, was, to)
    })
}

/// Where a letter is among the letters: its state, and its folder of the person's own.
pub(crate) type LetterPlace = (sioul_core::letters::State, String);

/// `move_to` over the list at `places`: where it was, then where it is.
pub(crate) fn move_now(places: &Places, id: &str, state: sioul_core::letters::State, folder: &str) -> Result<(LetterPlace, LetterPlace), String> {
    let (mut from, mut to) = (LetterPlace::default(), LetterPlace::default());
    with_letter_at(places, id, |letters, letter| {
        from = (letter.state, letters.folder_of(letter));
        letters.file_into(letter, state, folder)?;
        to = (letter.state, letters.folder_of(letter));
        Ok(())
    })?;
    Ok((from, to))
}

/// The Undo of `move_now`: back to the state and the folder it was in, while
/// it is still where the move put it.
pub(crate) fn unmoved_now(places: &Places, id: &str, was: &LetterPlace, to: &LetterPlace) -> Result<(), String> {
    with_letter_at(places, id, |letters, letter| {
        if (letter.state, letters.folder_of(letter)) != *to {
            return Err(tr().text("undo-too-late", None));
        }
        letters.file_into(letter, was.0, &was.1)
    })
    .map(drop)
}

/// A letter's act made at the notes' places, then said (`line`) with
/// Undo, which runs `back` on what the act gave.
fn changed_with_undo<T: Send + Sync + 'static>(qt: &QtThread, shared: &Arc<Shared>, line: &str, act: impl FnOnce(&Places) -> Result<T, String>, back: impl Fn(&Places, &T) -> Result<(), String> + Send + Sync + 'static) -> String {
    let Some(places) = load_config().places() else { return tr().text("papers-no-store", None) };
    let was = match act(&places) {
        Ok(was) => was,
        Err(e) => return e,
    };
    crate::mail::offer_back(qt, shared, tr().text(line, None), move |_, _| match load_config().places() {
        Some(places) => back(&places, &was).err().unwrap_or_default(),
        None => tr().text("papers-no-store", None),
    });
    String::new()
}

/// A folder of the person's own made under a state's folder (`Letters::make_folder`), said with
/// Undo (the owner's decision of 28 December 2026: a folder's act has its Undo), which takes it
/// out again while no letter is in it; what went wrong, else "".
pub(crate) fn new_folder(qt: &QtThread, shared: &Arc<Shared>, state: &str, folder: &str) -> String {
    let Some(places) = load_config().places() else { return tr().text("papers-no-store", None) };
    let parsed = sioul_core::letters::State::of(state).unwrap_or_default();
    match Letters::load_at(&places).and_then(|letters| letters.make_folder(parsed, folder)) {
        Ok(made) => {
            let leaf = made.rsplit('/').next().unwrap_or(&made).to_string();
            let state = parsed.id().to_string();
            crate::mail::offer_back(qt, shared, say("tree-folder-made", &[("name", leaf)]), move |_, _| match load_config().places() {
                Some(places) => unmake_folder_now(&places, &state, &made).err().unwrap_or_default(),
                None => tr().text("papers-no-store", None),
            });
            String::new()
        }
        Err(e) => e,
    }
}

/// The Undo of a folder made (`new_folder`): taken out while no letter is in
/// it; one filed there since, or a file put there by hand, keeps it (too late).
pub(crate) fn unmake_folder_now(places: &Places, state: &str, folder: &str) -> Result<(), String> {
    let state = sioul_core::letters::State::of(state).ok_or_else(|| format!("{state}: no such state of letters"))?;
    Letters::try_change_at(places, |letters| {
        let inside = |f: &str| f == folder || f.starts_with(&format!("{folder}/"));
        if letters.list.iter().any(|l| l.state == state && !l.linked && inside(&letters.folder_of(l))) {
            return Err(tr().text("undo-too-late", None));
        }
        match letters.delete_folder(state, folder)? {
            (_, 0) => Ok(()),
            _ => Err(tr().text("undo-too-late", None)),
        }
    })
}

/// A folder of the person's own renamed or moved inside its state's folder
/// (`Letters::move_folder`), its letters with it, under the list's lock;
/// the sentence the status line says, or what went wrong.
pub(crate) fn move_folder_now(places: &Places, state: &str, from: &str, to: &str) -> Result<String, String> {
    let state = sioul_core::letters::State::of(state).ok_or_else(|| format!("{state}: no such state of letters"))?;
    Letters::try_change_at(places, |letters| letters.move_folder(state, from, to))?;
    let leaf = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let renamed = from.rsplit_once('/').map(|(p, _)| p) == to.rsplit_once('/').map(|(p, _)| p);
    Ok(if renamed {
        say("tree-folder-renamed", &[("from", leaf(from)), ("to", leaf(to))])
    } else {
        say("tree-folder-moved", &[("name", leaf(from))])
    })
}

/// A folder of the person's own taken out (`Letters::delete_folder`): its
/// letters up to their state's own level, never lost; the sentence the
/// status line says, or what went wrong.
#[cfg(test)]
pub(crate) fn delete_folder_now(places: &Places, state: &str, folder: &str) -> Result<String, String> {
    delete_folder_placed(places, state, folder).map(|(said, _)| said)
}

/// `delete_folder_now`, with where each letter it took out was (by id, its
/// folder), for its Undo (`undelete_folder_now`).
fn delete_folder_placed(places: &Places, state: &str, folder: &str) -> Result<(String, Vec<(String, String)>), String> {
    let state = sioul_core::letters::State::of(state).ok_or_else(|| format!("{state}: no such state of letters"))?;
    // The list written even when a letter could not move (its scan stays in the folder): the
    // letters moved before it are where the list says, and what stopped it is said.
    let (out, left, placed) = Letters::try_change_at(places, |letters| {
        let inside = |f: &str| f == folder || f.starts_with(&format!("{folder}/"));
        let placed: Vec<(String, String)> = letters.list.iter().filter(|l| l.state == state && !l.linked).map(|l| (l.id.clone(), letters.folder_of(l))).filter(|(_, f)| inside(f)).collect();
        Ok(letters.delete_folder(state, folder).map(|(out, left)| (out, left, placed)))
    })??;
    let name = folder.rsplit('/').next().unwrap_or(folder).to_string();
    let said = if left > 0 {
        say("letters-folder-kept", &[("name", name)])
    } else if out.is_empty() {
        say("tree-folder-deleted", &[("name", name)])
    } else {
        say("letters-folder-emptied", &[("name", name)])
    };
    Ok((said, placed.into_iter().filter(|(id, _)| out.contains(id)).collect()))
}

/// The Undo of a folder taken out: made again, and each letter it took out
/// filed back where it was, while it is still at its state's own level (one
/// filed elsewhere since stays there). A letter that cannot go back stays
/// where it is: the list is written with every other one filed back, and
/// what stopped it is said.
pub(crate) fn undelete_folder_now(places: &Places, state: &str, folder: &str, placed: &[(String, String)]) -> Result<(), String> {
    let state = sioul_core::letters::State::of(state).ok_or_else(|| format!("{state}: no such state of letters"))?;
    let failed = Letters::try_change_at(places, |letters| {
        letters.make_folder(state, folder)?;
        let mut list = std::mem::take(&mut letters.list);
        let mut failed = None;
        for letter in list.iter_mut().filter(|l| l.state == state && !l.linked) {
            let Some((_, was)) = placed.iter().find(|(id, _)| *id == letter.id) else { continue };
            if letters.folder_of(letter).is_empty()
                && let Err(e) = letters.file_into(letter, state, was)
            {
                failed = Some(e);
            }
        }
        letters.list = list;
        Ok(failed)
    })?;
    failed.map_or(Ok(()), Err)
}

/// `move_folder_now` on a thread of its own, said in the status line with
/// Undo, which moves it back the same way.
pub(crate) fn move_folder(qt: &QtThread, shared: &Arc<Shared>, state: &str, from: &str, to: &str) {
    let (qt, shared, state, from, to) = (qt.clone(), shared.clone(), state.to_string(), from.to_string(), to.to_string());
    crate::spawn_named("letters", move || {
        let Some(places) = load_config().places() else {
            crate::backend::tell(&qt, &shared, tr().text("papers-no-store", None));
            return;
        };
        match move_folder_now(&places, &state, &from, &to) {
            Ok(said) => crate::mail::offer_back(&qt, &shared, said, move |_, _| match load_config().places() {
                Some(places) => move_folder_now(&places, &state, &to, &from).err().unwrap_or_default(),
                None => tr().text("papers-no-store", None),
            }),
            Err(e) => crate::backend::tell(&qt, &shared, e),
        }
    });
}

/// `delete_folder_now` on a thread of its own, said in the status line with
/// Undo (`undelete_folder_now`).
pub(crate) fn delete_folder(qt: &QtThread, shared: &Arc<Shared>, state: &str, folder: &str) {
    let (qt, shared, state, folder) = (qt.clone(), shared.clone(), state.to_string(), folder.to_string());
    crate::spawn_named("letters", move || {
        let Some(places) = load_config().places() else {
            crate::backend::tell(&qt, &shared, tr().text("papers-no-store", None));
            return;
        };
        match delete_folder_placed(&places, &state, &folder) {
            Ok((said, placed)) => crate::mail::offer_back(&qt, &shared, said, move |_, _| match load_config().places() {
                Some(places) => undelete_folder_now(&places, &state, &folder, &placed).err().unwrap_or_default(),
                None => tr().text("papers-no-store", None),
            }),
            Err(e) => crate::backend::tell(&qt, &shared, e),
        }
    });
}

/// Its tags, as typed ("car, home"): each once, the letter's own set (docs/looks.md).
pub(crate) fn set_tags(id: &str, text: &str) -> String {
    with_letter(id, |_, letter| {
        letter.tags = sioul_core::looks::tags_written(text);
        Ok(String::new())
    })
}

/// The folder scans arrive in, made if it is not there yet; "" without one
/// (no folder chosen and no notes folder), or when it cannot be made.
pub(crate) fn folder() -> String {
    let Some(inbox) = inbox() else { return String::new() };
    if crate::files::create_dir_all(&inbox).is_err() {
        return String::new();
    }
    inbox.display().to_string()
}

/// One scan copied into `inbox` under a name free there, whole: itself,
/// else "scan (2).pdf", "scan (3).pdf"… (`filelock::place_new`: written
/// beside under a hidden name, then named, never over a file, so that the
/// reading never meets half a scan and a failure leaves nothing). Only the
/// kinds read as scans (`SCANS`). Returns where it is.
fn place_scan(source: &Path, inbox: &Path) -> Result<PathBuf, String> {
    let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let readable = source.extension().is_some_and(|e| SCANS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()));
    if !readable {
        return Err(say("letters-add-not-scan", &[("name", name)]));
    }
    let names = |n: u32| sioul_core::downloads::numbered(&name, n, sioul_core::downloads::Numbering::Paren);
    sioul_core::filelock::place_new(source, inbox, &names, false).map_err(|e| say("letters-add-failed", &[("name", name.clone()), ("detail", e.to_string())]))
}

/// One scan added to the folder scans arrive in (`place_scan`): each file
/// `add` is given, and a file a site offered, filed as a letter received
/// (`downloads`). Read at a coming minute, as a scanner's file is.
pub(crate) fn add_one(source: &Path) -> Result<PathBuf, String> {
    let Some(inbox) = inbox() else { return Err(tr().text("letters-no-folder", None)) };
    place_scan(source, &inbox)
}

/// Scans chosen on this computer (a JSON array of `file://` addresses, or of
/// paths; a phone's `content://` documents), copied into the folder they are
/// read from: what happened, in a sentence. The copy is read at a coming minute, as a scanner's file is; the
/// chosen file stays where it was.
pub(crate) fn add(files: &str) -> String {
    let Some(inbox) = inbox() else { return tr().text("letters-no-folder", None) };
    let chosen: Vec<String> = serde_json::from_str(files).unwrap_or_default();
    if let Err(e) = crate::files::create_dir_all(&inbox) {
        return say("letters-folder-failed", &[("folder", inbox.display().to_string()), ("detail", e.to_string())]);
    }
    let mut copied = 0usize;
    let mut problems: Vec<String> = Vec::new();
    for url in chosen.iter().filter(|u| !u.trim().is_empty()) {
        // A phone's document copied for it first (`chosen`), that copy gone once placed.
        match crate::chosen::take(url).and_then(|chosen| place_scan(chosen.path(), &inbox)) {
            Ok(_) => copied += 1,
            Err(e) => problems.push(e),
        }
    }
    let mut said: Vec<String> = Vec::new();
    if copied > 0 {
        said.push(tr().text("letters-added", Some(&tr().counted(copied))));
    }
    said.extend(problems);
    said.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{Letter, Letters, Link, event_there, place_scan, say, tr};
    use sioul_core::storage::Places;

    /// « Into the agenda » says the event made for the letter before, on the day it is on, rather
    /// than make a second one once the appointment was put right.
    #[test]
    fn an_appointment_put_right_makes_no_second_event() {
        let zone = sioul_core::zone::current();
        let day = |text: &str| text.parse::<jiff::civil::Date>().unwrap();
        let link = |uri: &str| Link { uri: uri.into(), ..Link::default() };
        let event = sioul_core::agenda::EventRef { key: "/c/e.ics".into(), summary: "Example clinic".into(), start: day("2026-12-02").at(9, 0, 0, 0).to_zoned(zone).unwrap().timestamp().as_second(), links: vec![link("file:///notes/letters/a.pdf"), link("sioul:letter/l1")], ..Default::default() };
        let letters = Letters { docs: Places::under(std::path::Path::new("/notes")).letters, root: "/notes".into(), ..Letters::default() };
        let there = |id: &str, on: &str, at: Option<(i8, i8)>, gone: bool| {
            let reading = sioul_core::letters::Reading { appointment: Some((day(on), at)), ..Default::default() };
            event_there(&letters, &Letter { id: id.into(), file: "letters/a.pdf".into(), reading, ..Letter::default() }, std::slice::from_ref(&event), &|_| gone)
        };
        let today = sioul_core::zone::now().date();
        let words = |key: &str| say(key, &[("title", "Example clinic".into()), ("day", format!("{}, 09:00", tr().day_in(day("2026-12-02"), today)))]);
        assert_eq!(there("l1", "2026-12-03", Some((9, 0)), false), words("letter-event-other-time"));
        assert_eq!(there("l1", "2026-12-02", Some((9, 0)), false), words("letter-event-there"));
        assert_eq!(there("l1", "2026-12-02", Some((14, 30)), false), words("letter-event-other-time"), "its hour alone moved");
        // Tied by hand, that day: the appointment's only within an hour of it.
        let by_hand = |at: (i8, i8), all_day: bool| {
            let reading = sioul_core::letters::Reading { appointment: Some((day("2026-12-02"), Some(at))), ..Default::default() };
            let train = sioul_core::agenda::EventRef { links: vec![link("sioul:letter/l1")], all_day, ..event.clone() };
            event_there(&letters, &Letter { id: "l1".into(), file: "letters/a.pdf".into(), reading, ..Letter::default() }, &[train], &|_| false)
        };
        assert_eq!((by_hand((14, 30), false), by_hand((9, 0), false)), (String::new(), words("letter-event-there")));
        assert!(!by_hand((14, 30), true).is_empty(), "the whole day: no second event");
        assert_eq!(there("l1", "2026-12-02", None, false), words("letter-event-there"), "no hour in the letter");
        assert_eq!((there("l1", "2026-12-03", None, true), there("l2", "2026-12-03", None, false)), (String::new(), String::new()));
    }

    /// Scans linked where they are (the Letters page's "Link scans…"): kept
    /// there, never copied, one letter each, twice linked once; a file that
    /// is no scan, or is not there, said; read at a coming minute like the
    /// others; moved or deleted afterwards, said calmly on its card.
    #[test]
    fn scans_are_linked_where_they_are() {
        use sioul_core::letters::Letters;
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-linked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, elsewhere) = (base.join("Notes"), base.join("Documents"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let scan = elsewhere.join("courrier.pdf");
        std::fs::write(&scan, b"%PDF stand-in").unwrap();
        std::fs::File::options().write(true).open(&scan).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).unwrap();
        std::fs::write(elsewhere.join("notes.txt"), "not a scan").unwrap();
        let said = super::link_in(&Places::under(&root), &[scan.clone(), elsewhere.join("notes.txt"), elsewhere.join("gone.pdf")]);
        assert!(said.contains("notes.txt") && said.contains("gone.pdf"), "{said}");
        let letters = Letters::load(&root).unwrap();
        assert_eq!(letters.list.len(), 1);
        let letter = &letters.list[0];
        let kept = std::fs::canonicalize(&scan).unwrap();
        assert_eq!((letter.linked, letters.file_path(letter), letter.status.as_str(), letter.source.as_str()), (true, kept.clone(), "new", ""), "where it is, unread");
        assert!(scan.is_file() && !Letters::folder(&root).join("inbox").exists(), "never copied");
        // Linked again: still one letter.
        assert_eq!(super::link_in(&Places::under(&root), std::slice::from_ref(&scan)), "");
        assert_eq!(Letters::load(&root).unwrap().list.len(), 1);
        // Read like the others, by the reading programs (stood in for here).
        let words = sioul_core::words::Words::builtin_ref();
        let read = |path: &std::path::Path, _: &str| -> Result<String, sioul_sync::ocr::Unread> {
            assert_eq!(path, kept.as_path());
            Ok("Caisse d'allocations familiales\nFacture\nMontant à payer : 86,40 €\nÀ payer avant le 30 novembre 2026".into())
        };
        let mut shown = super::View::default();
        super::fill(&mut shown, &Places::under(&root), None, &Default::default());
        assert_eq!((shown.letters.len(), shown.letters[0].linked, shown.letters[0].waiting, shown.letters[0].gone), (1, true, true, false), "waiting to be read");
        // What the person said of it before it was read stays as they said it.
        Letters::change(&root, |letters| {
            letters.list[0].reading.reference = "MINE-1".into();
            letters.list[0].confirm(sioul_core::letters::Field::Reference);
            letters.list[0].confirm(sioul_core::letters::Field::Amount);
        })
        .unwrap();
        assert_eq!(super::read_linked(&Places::under(&root), words, &[], &|_| "Léa MARTIN".into(), &read), 1);
        let read_back = Letters::load(&root).unwrap();
        let letter = &read_back.list[0];
        assert!(!letter.source.is_empty() && letter.linked && letter.problem.is_empty(), "{letter:?}");
        assert_eq!((letter.reading.reference.as_str(), letter.reading.amount, letter.reading.kind), ("MINE-1", None, sioul_core::letters::Kind::Bill));
        assert_eq!(letter.reading.addressee, "Léa MARTIN", "whom the household says it is for");
        assert_eq!(read_back.text(letter).lines().next(), Some("Caisse d'allocations familiales"));
        assert_eq!(super::read_linked(&Places::under(&root), words, &[], &sioul_core::letters::addressee_of, &read), 0, "read once");
        // Done: it stays where it is, among the letters filed, by its year.
        Letters::change(&root, |letters| {
            let mut done = letters.list[0].clone();
            letters.file_away(&mut done).unwrap();
            done.status = "done".into();
            letters.put(done);
        })
        .unwrap();
        assert_eq!(Letters::load(&root).unwrap().file_path(&Letters::load(&root).unwrap().list[0]), kept);
        let mut shown = super::View::default();
        super::fill(&mut shown, &Places::under(&root), None, &Default::default());
        assert!(shown.letters.is_empty());
        assert_eq!(shown.filed.iter().map(|y| (y.year.as_str(), y.letters.len())).collect::<Vec<_>>(), [(letter.reading.dated.or(letter.received).unwrap().year().to_string().as_str(), 1)]);
        assert!(!shown.filed[0].letters[0].gone && !shown.filed[0].letters[0].waiting);
        // Moved away since: its card says so, calmly.
        std::fs::rename(&scan, elsewhere.join("moved.pdf")).unwrap();
        let mut shown = super::View::default();
        super::fill(&mut shown, &Places::under(&root), None, &Default::default());
        assert!(shown.filed[0].letters[0].gone);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The tree's acts on a folder of letters, as the window asks them: a
    /// rename and a move said in the status line's words, the list saved
    /// with the letter's new place, then the folder deleted, its letter kept
    /// at the state's own level with its scan; an unknown state refused.
    #[test]
    fn a_folder_of_letters_is_renamed_moved_and_deleted_from_the_tree() {
        use sioul_core::letters::{Letter, Letters, State};
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-tree-acts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("Notes");
        std::fs::create_dir_all(&root).unwrap();
        let places = Places::under(&root);
        let letters = Letters::load_at(&places).unwrap();
        letters.make_folder(State::Received, "Bank").unwrap();
        std::fs::create_dir_all(&letters.docs.folder).unwrap();
        let scan = letters.docs.folder.join("scan.pdf");
        std::fs::write(&scan, b"%PDF stand-in").unwrap();
        Letters::change_at(&places, |letters| {
            let mut letter = Letter { id: "b1".into(), file: letters.docs.named(&scan), received: Some(jiff::civil::date(2026, 5, 6)), ..Letter::default() };
            letters.file_into(&mut letter, State::Received, "Bank").unwrap();
            letters.put(letter);
        })
        .unwrap();
        let renamed = super::move_folder_now(&places, "received", "Bank", "Banque").unwrap();
        assert_eq!(renamed, crate::backend::say("tree-folder-renamed", &[("from", "Bank".into()), ("to", "Banque".into())]));
        let folder = |places: &Places| {
            let letters = Letters::load_at(places).unwrap();
            letters.folder_of(letters.get("b1").unwrap())
        };
        assert_eq!(folder(&places), "Banque", "the list was saved with the letter's new place");
        let moved = super::move_folder_now(&places, "received", "Banque", "Money/Banque").unwrap();
        assert_eq!(moved, crate::backend::say("tree-folder-moved", &[("name", "Banque".into())]));
        assert_eq!(folder(&places), "Money/Banque");
        assert!(super::move_folder_now(&places, "nowhere", "Money", "Other").is_err());
        let deleted = super::delete_folder_now(&places, "received", "Money").unwrap();
        assert_eq!(deleted, crate::backend::say("letters-folder-emptied", &[("name", "Money".into())]));
        assert_eq!(folder(&places), "", "its letter stays, with no folder");
        let letters = Letters::load_at(&places).unwrap();
        assert!(letters.file_path(letters.get("b1").unwrap()).exists(), "its scan is where the list says");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// « Done, filed » and « Move… » have their Undo: the letter waits again
    /// with its project as it was, its scan left where it was filed; moved,
    /// it goes back to its state and folder. Too late once it was changed since.
    #[test]
    fn a_letter_filed_or_moved_is_put_back() {
        use sioul_core::letters::{Letter, Letters, State};
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-done-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("Notes");
        std::fs::create_dir_all(&root).unwrap();
        let places = Places::under(&root);
        let letters = Letters::load_at(&places).unwrap();
        std::fs::create_dir_all(&letters.docs.folder).unwrap();
        let scan = letters.docs.folder.join("scan.pdf");
        std::fs::write(&scan, b"%PDF stand-in").unwrap();
        Letters::change_at(&places, |letters| {
            letters.put(Letter { id: "h1".into(), status: "new".into(), project: "house".into(), file: letters.docs.named(&scan), received: Some(jiff::civil::date(2026, 5, 6)), ..Letter::default() });
        })
        .unwrap();
        let read = || Letters::load_at(&places).unwrap();
        let there = || {
            let letters = read();
            letters.file_path(letters.get("h1").unwrap()).is_file()
        };
        let was = super::done_now(&places, "h1", "garden").unwrap();
        assert_eq!((read().get("h1").unwrap().status.as_str(), read().get("h1").unwrap().project.as_str()), ("done", "garden"));
        super::undone_now(&places, "h1", &was).unwrap();
        assert_eq!((read().get("h1").unwrap().status.as_str(), read().get("h1").unwrap().project.as_str()), ("new", "house"));
        assert!(there(), "its scan is kept");
        assert!(super::undone_now(&places, "h1", &was).is_err(), "not done any more: too late");
        let (from, to) = super::move_now(&places, "h1", State::Received, "Health/Insurer").unwrap();
        assert_eq!((from.1.as_str(), to.1.as_str()), ("", "Health/Insurer"));
        super::unmoved_now(&places, "h1", &from, &to).unwrap();
        let letters = read();
        assert_eq!(letters.folder_of(letters.get("h1").unwrap()), "");
        assert!(there());
        assert!(super::unmoved_now(&places, "h1", &from, &to).is_err(), "moved since: too late");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Each act of the tree on a folder of letters has its Undo (the owner's
    /// decision of 28 December 2026): a move put back the same way; a folder
    /// taken out made again with its letter filed back where it was; a
    /// folder made taken out again while empty, kept (too late) once a
    /// letter is filed in it.
    #[test]
    fn a_folder_of_letters_act_is_undone() {
        use sioul_core::letters::{Letter, Letters, State};
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-tree-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("Notes");
        std::fs::create_dir_all(&root).unwrap();
        let places = Places::under(&root);
        let letters = Letters::load_at(&places).unwrap();
        letters.make_folder(State::Received, "Health/Insurer").unwrap();
        std::fs::create_dir_all(&letters.docs.folder).unwrap();
        let scan = letters.docs.folder.join("scan.pdf");
        std::fs::write(&scan, b"%PDF stand-in").unwrap();
        Letters::change_at(&places, |letters| {
            let mut letter = Letter { id: "h1".into(), file: letters.docs.named(&scan), received: Some(jiff::civil::date(2026, 5, 6)), ..Letter::default() };
            letters.file_into(&mut letter, State::Received, "Health/Insurer").unwrap();
            letters.put(letter);
        })
        .unwrap();
        let folder = |places: &Places| {
            let letters = Letters::load_at(places).unwrap();
            letters.folder_of(letters.get("h1").unwrap())
        };
        // A move, then its Undo: the reverse move.
        super::move_folder_now(&places, "received", "Health", "Care").unwrap();
        assert_eq!(folder(&places), "Care/Insurer");
        super::move_folder_now(&places, "received", "Care", "Health").unwrap();
        assert_eq!(folder(&places), "Health/Insurer");
        // Taken out, then put back: the folder made again, the letter where it was.
        let (_, placed) = super::delete_folder_placed(&places, "received", "Health").unwrap();
        assert_eq!(placed, [("h1".to_string(), "Health/Insurer".to_string())]);
        assert_eq!(folder(&places), "");
        super::undelete_folder_now(&places, "received", "Health", &placed).unwrap();
        assert_eq!(folder(&places), "Health/Insurer", "filed back where it was");
        let letters = Letters::load_at(&places).unwrap();
        assert!(letters.file_path(letters.get("h1").unwrap()).exists(), "its scan is where the list says");
        // A folder made, taken out by its Undo while empty; kept once a letter is in it.
        letters.make_folder(State::Received, "Empty").unwrap();
        super::unmake_folder_now(&places, "received", "Empty").unwrap();
        assert!(!Letters::load_at(&places).unwrap().folders_in(State::Received).contains(&"Empty".to_string()));
        assert!(super::unmake_folder_now(&places, "received", "Health").is_err(), "a letter in it: too late");
        assert_eq!(folder(&places), "Health/Insurer", "nothing changed");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The Letters page's tree (FolderTree.qml): the three states in their
    /// order, in the words of the language running, each with the person's
    /// own folders inside it alone, a folder made in a file manager among
    /// them and gone once removed there; a letter filed in a folder counts
    /// it under its state; a list that does not read gives the states alone,
    /// said not read.
    #[test]
    fn the_tree_gives_each_state_its_own_folders() {
        use sioul_core::letters::{Letter, Letters, State};
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("Notes");
        std::fs::create_dir_all(&root).unwrap();
        let places = Places::under(&root);
        let mut shown = super::View::default();
        super::fill(&mut shown, &places, None, &Default::default());
        assert!(shown.read, "no list yet reads as none");
        let words = |id: &str| crate::backend::tr().text(&format!("letters-state-{id}"), None);
        let ids: Vec<(String, String, usize)> = shown.states.iter().map(|st| (st["id"].as_str().unwrap().to_string(), st["label"].as_str().unwrap().to_string(), st["folders"].as_array().unwrap().len())).collect();
        assert_eq!(ids, [("received".to_string(), words("received"), 0), ("sent".to_string(), words("sent"), 0), ("draft".to_string(), words("draft"), 0)], "the states alone");
        let letters = Letters::load_at(&places).unwrap();
        letters.make_folder(State::Received, "Bank").unwrap();
        // Made in a file manager.
        std::fs::create_dir_all(letters.docs.folder.join("received").join("Health").join("Insurer")).unwrap();
        std::fs::create_dir_all(&letters.docs.folder).unwrap();
        let scan = letters.docs.folder.join("scan.pdf");
        std::fs::write(&scan, b"%PDF stand-in").unwrap();
        Letters::change_at(&places, |letters| {
            let mut letter = Letter { id: "t1".into(), file: letters.docs.named(&scan), received: Some(jiff::civil::date(2026, 5, 6)), status: "done".into(), ..Letter::default() };
            letter.reading.sender = "Town Hall".into();
            letters.file_into(&mut letter, State::Sent, "Civic").unwrap();
            letters.put(letter);
        })
        .unwrap();
        let mut shown = super::View::default();
        super::fill(&mut shown, &places, None, &Default::default());
        let folders = |i: usize| shown.states[i]["folders"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(folders(0), ["Bank", "Health", "Health/Insurer"]);
        assert_eq!(folders(1), ["Civic"]);
        assert!(folders(2).is_empty());
        assert_eq!(shown.folders, ["Bank", "Civic", "Health", "Health/Insurer"], "every state's, for the Move dialog");
        let filed = &shown.filed[0].letters[0];
        assert_eq!((filed.state, filed.folder.as_str()), ("sent", "Civic"), "the tree counts it under Sent, in Civic");
        std::fs::remove_dir_all(letters.docs.folder.join("received").join("Health")).unwrap();
        let mut shown = super::View::default();
        super::fill(&mut shown, &places, None, &Default::default());
        assert_eq!(shown.states[0]["folders"], serde_json::json!(["Bank"]), "removed in a file manager: gone");
        // A list that does not read this minute: the states alone, said not read, so that
        // the page keeps the line it was left on.
        let manifest = Letters::folder(&places.records).join(sioul_core::letters::MANIFEST);
        std::fs::write(&manifest, "not [ a list").unwrap();
        let mut shown = super::View::default();
        super::fill(&mut shown, &places, None, &Default::default());
        assert!(!shown.read);
        assert_eq!(shown.states.len(), 3);
        assert!(shown.states.iter().all(|st| st["folders"].as_array().is_some_and(Vec::is_empty)));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The Porch's rows of letters read the letter's own state (14 December
    /// 2026): a letter received and not done is a row; done, as preset G.4
    /// writes it once the task made for it is done, it leaves the Porch and
    /// stays on the Letters page among those filed; waiting again (the rule's
    /// Undo), it is a row again. A draft and a letter sent are the person's
    /// own: never a row, whatever their task.
    #[test]
    fn a_letter_done_leaves_the_porch_and_stays_here() {
        use sioul_core::letters::{Letter, Letters, Reading, State};
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-porch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("Notes");
        std::fs::create_dir_all(&root).unwrap();
        let places = Places::under(&root);
        let reading = |sender: &str| Reading { sender: sender.into(), deadline: Some(jiff::civil::date(2030, 1, 16)), ..Reading::default() };
        Letters::change_at(&places, |letters| {
            letters.put(Letter { id: "request".into(), status: "new".into(), task: "sioul-1".into(), received: Some(jiff::civil::date(2029, 12, 1)), reading: reading("Health insurer"), ..Letter::default() });
            letters.put(Letter { id: "reply".into(), status: "new".into(), task: "sioul-1".into(), state: State::Sent, received: Some(jiff::civil::date(2029, 12, 12)), reading: reading("Health insurer"), ..Letter::default() });
            letters.put(Letter { id: "draft".into(), status: "new".into(), state: State::Draft, received: Some(jiff::civil::date(2029, 12, 13)), reading: reading("Town hall"), ..Letter::default() });
        })
        .unwrap();
        let view = || {
            let mut shown = super::View::default();
            super::fill(&mut shown, &places, None, &Default::default());
            shown
        };
        let porch = |shown: &super::View| -> Vec<String> {
            let value: serde_json::Value = serde_json::from_str(&crate::backend::json(shown)).unwrap();
            crate::notices::letter_rows(&value).into_iter().map(|(row, _)| row["letter"]["id"].as_str().unwrap().to_string()).collect()
        };
        let waiting = |shown: &super::View| -> Vec<String> { shown.letters.iter().map(|l| l.id.clone()).collect() };
        let filed = |shown: &super::View| -> Vec<String> { shown.filed.iter().flat_map(|y| y.letters.iter().map(|l| l.id.clone())).collect() };
        let set = |status: &str| Letters::change_at(&places, |letters| letters.list.iter_mut().filter(|l| l.id == "request").for_each(|l| l.status = status.into())).unwrap();
        // Received and not done: a row; the reply sent and the draft wait on this page alone.
        let open = view();
        assert_eq!(porch(&open), ["request"]);
        assert_eq!(waiting(&open), ["request", "reply", "draft"]);
        // Done (the rule's act, or "Done, filed"): off the Porch, filed here.
        set("done");
        let done = view();
        assert!(porch(&done).is_empty(), "dealt with: off the Porch");
        assert_eq!(filed(&done), ["request"], "the letter stays on the Letters page");
        // Waiting again (the rule's Undo): a row again.
        set("new");
        assert_eq!(porch(&view()), ["request"]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A project chosen on a linked scan, before its reading or while it is
    /// read, stays: the reading's guess goes only where none is chosen.
    #[test]
    fn a_linked_scan_s_project_chosen_by_hand_stays() {
        use sioul_core::letters::Letters;
        use sioul_core::projects::Project;
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-chosen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, elsewhere) = (base.join("Notes"), base.join("Documents"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let projects = vec![Project { id: "caf".into(), title: "Caisse allocations familiales".into(), ..Project::default() }];
        let words = sioul_core::words::Words::builtin_ref();
        let text = "Caisse d'allocations familiales\nFacture\nMontant à payer : 86,40 €";
        let choose = |root: &std::path::Path| {
            Letters::change(root, |letters| {
                let mut letter = letters.list[0].clone();
                letter.project = "mine".into();
                letters.put(letter);
            })
            .unwrap();
        };
        for (name, before) in [("before.pdf", true), ("while.pdf", false)] {
            let scan = elsewhere.join(name);
            std::fs::write(&scan, format!("%PDF stand-in {name}")).unwrap();
            std::fs::File::options().write(true).open(&scan).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).unwrap();
            let _ = std::fs::remove_dir_all(Letters::folder(&root));
            super::link_in(&Places::under(&root), std::slice::from_ref(&scan));
            if before {
                choose(&root);
            }
            let read = |_: &std::path::Path, _: &str| -> Result<String, sioul_sync::ocr::Unread> {
                if !before {
                    choose(&root);
                }
                Ok(text.into())
            };
            assert_eq!(super::read_linked(&Places::under(&root), words, &projects, &sioul_core::letters::addressee_of, &read), 1);
            assert_eq!(Letters::load(&root).unwrap().list[0].project, "mine", "chosen {name}");
        }
        // None chosen: the reading's guess.
        let _ = std::fs::remove_dir_all(Letters::folder(&root));
        let scan = elsewhere.join("guess.pdf");
        std::fs::write(&scan, b"%PDF stand-in guess").unwrap();
        std::fs::File::options().write(true).open(&scan).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).unwrap();
        super::link_in(&Places::under(&root), std::slice::from_ref(&scan));
        assert_eq!(super::read_linked(&Places::under(&root), words, &projects, &sioul_core::letters::addressee_of, &|_, _| Ok(text.into())), 1);
        assert_eq!(Letters::load(&root).unwrap().list[0].project, "caf");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A scan in the inbox and its letter at once, as a list written by
    /// another program or by hand keeps it (the demo's: no trace of its
    /// reading, `source`): one letter on the Porch, never a second read
    /// beside it; the letter takes the scan's trace, what it says kept. A
    /// scan linked from the inbox before its reading: its letter alone,
    /// read once; linked after its reading there: still one. Never lost
    /// before never doubled: a letter done with, or of another day, or read
    /// when the file held other bytes, does not stand for the scan, which
    /// is read as a letter of its own.
    #[test]
    fn a_scan_and_its_letter_at_once_are_one_letter() {
        use sioul_core::letters::{Letter, Letters, Reading};
        sioul_core::config::stand_ins_only();
        let base = sioul_core::config::data_dir().join(format!("letters-twice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("Notes");
        let places = Places::under(&root);
        let inbox = places.letters.folder.join("inbox");
        std::fs::create_dir_all(&inbox).unwrap();
        let three_days = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86_400);
        let scan_at = |name: &str, bytes: &[u8], at: std::time::SystemTime| {
            let scan = inbox.join(name);
            std::fs::write(&scan, bytes).unwrap();
            std::fs::File::options().write(true).open(&scan).unwrap().set_modified(at).unwrap();
            scan
        };
        let words = sioul_core::words::Words::builtin_ref();
        let read = |_: &std::path::Path, _: &str| -> Result<String, sioul_sync::ocr::Unread> { Ok("Caisse d'allocations familiales\nVotre dossier : il manque une pièce.".into()) };
        let waiting = || {
            let mut shown = super::View::default();
            super::fill(&mut shown, &places, None, &Default::default());
            shown.letters.iter().map(|l| l.sender.clone()).collect::<Vec<_>>()
        };
        // The scan waiting in the inbox and its letter written beside it, without its trace.
        let scan = scan_at("housing-aid.pdf", b"%PDF housing", three_days);
        let (_, day) = super::letter_id(&scan);
        let written = Letter { id: "demo-letter-housing".into(), file: places.letters.named(&scan), received: Some(day), status: "new".into(), reading: Reading { sender: "Housing aid office".into(), ..Reading::default() }, ..Letter::default() };
        Letters::change_at(&places, |letters| letters.put(written.clone())).unwrap();
        assert_eq!(waiting(), ["Housing aid office"]);
        assert_eq!(super::read_inbox(&places, std::slice::from_ref(&scan), words, &[], &sioul_core::letters::addressee_of, &|_, _| panic!("read again beside its letter")), 1, "the letter takes the scan's trace");
        let letters = Letters::load_at(&places).unwrap();
        assert_eq!(letters.list.len(), 1);
        assert_eq!((letters.list[0].source.is_empty(), letters.list[0].reading.sender.as_str()), (false, "Housing aid office"), "what it says kept");
        assert_eq!(super::read_inbox(&places, std::slice::from_ref(&scan), words, &[], &sioul_core::letters::addressee_of, &read), 0, "known by its trace from then on");
        assert_eq!(waiting(), ["Housing aid office"], "one letter on the Porch");
        // A scan linked from the inbox, not read yet: read once, into its letter.
        let linked = scan_at("linked.pdf", b"%PDF linked", three_days);
        super::link_in(&places, std::slice::from_ref(&linked));
        assert_eq!(super::read_inbox(&places, std::slice::from_ref(&linked), words, &[], &sioul_core::letters::addressee_of, &|_, _| panic!("read beside its linked letter")), 0);
        assert_eq!(super::read_linked(&places, words, &[], &sioul_core::letters::addressee_of, &read), 1);
        assert_eq!(Letters::load_at(&places).unwrap().list.len(), 2);
        // A scan read from the inbox, then linked: still one letter.
        let read_first = scan_at("read-first.pdf", b"%PDF read first", three_days);
        assert_eq!(super::read_inbox(&places, std::slice::from_ref(&read_first), words, &[], &sioul_core::letters::addressee_of, &read), 1);
        assert_eq!(super::link_in(&places, std::slice::from_ref(&read_first)), "");
        assert_eq!(Letters::load_at(&places).unwrap().list.len(), 3);
        // Never lost: a letter done with, or of another day, without a trace, does not stand for the scan there.
        for (name, status, days) in [("done.pdf", "done", 0), ("other-day.pdf", "new", 1)] {
            let other = scan_at(name, name.as_bytes(), three_days);
            let (_, its_day) = super::letter_id(&other);
            let before = Letter { id: format!("by-hand-{name}"), file: places.letters.named(&other), received: Some(its_day - jiff::ToSpan::days(days)), status: status.into(), ..Letter::default() };
            Letters::change_at(&places, |letters| letters.put(before.clone())).unwrap();
            assert_eq!(super::read_inbox(&places, std::slice::from_ref(&other), words, &[], &sioul_core::letters::addressee_of, &read), 1, "{name} read as a letter of its own");
        }
        // Nor a letter read when the file held other bytes: the scan put there since is read too.
        let n = Letters::load_at(&places).unwrap().list.len();
        let replaced = scan_at("read-first.pdf", b"%PDF another letter under the same name", std::time::SystemTime::now() - std::time::Duration::from_secs(60));
        assert_eq!(super::read_inbox(&places, std::slice::from_ref(&replaced), words, &[], &|_| "Léa MARTIN".into(), &read), 1);
        assert_eq!(Letters::load_at(&places).unwrap().list.len(), n + 1);
        assert_eq!(Letters::load_at(&places).unwrap().list.iter().filter(|l| l.reading.addressee == "Léa MARTIN").count(), 1, "whom the household says it is for");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A scan added twice keeps both, under free names; a file that is no
    /// scan is refused; nothing half-written or hidden is left in the folder.
    #[test]
    fn a_scan_added_twice_keeps_both() {
        let base = std::env::temp_dir().join(format!("sioul-letters-free-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (folder, chosen) = (base.join("inbox"), base.join("chosen"));
        std::fs::create_dir_all(&chosen).unwrap();
        let scan = chosen.join("scan.pdf");
        std::fs::write(&scan, b"%PDF").unwrap();
        assert_eq!(place_scan(&scan, &folder).unwrap(), folder.join("scan.pdf"));
        assert_eq!(place_scan(&scan, &folder).unwrap(), folder.join("scan (2).pdf"));
        assert_eq!(place_scan(&scan, &folder).unwrap(), folder.join("scan (3).pdf"));
        assert!(scan.exists(), "the chosen file stays where it was");
        std::fs::write(chosen.join("photo"), b"x").unwrap();
        assert!(place_scan(&chosen.join("photo"), &folder).is_err(), "no scan's kind");
        let mut names: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, ["scan (2).pdf", "scan (3).pdf", "scan.pdf"]);
        std::fs::remove_dir_all(&base).unwrap();
    }
    /// A letter's task as its row and card say it: "" when the tasks known
    /// here hold it not (deleted, or a Google list's known here by another
    /// id), so that a task for that date is offered again; as the letter says
    /// before the first read (review of e5bd27b, later 2).
    #[test]
    fn a_letter_s_task_as_this_device_knows_it() {
        use super::task_shown;
        let task = sioul_core::tasks::Task { uid: "t2".into(), ..Default::default() };
        let letter = |task: &str| sioul_core::letters::Letter { task: task.into(), ..Default::default() };
        assert_eq!(task_shown(&letter("t1"), Some(std::slice::from_ref(&task))), "");
        assert_eq!(task_shown(&letter("t2"), Some(std::slice::from_ref(&task))), "t2");
        assert_eq!(task_shown(&letter("t1"), None), "t1", "nothing read yet");
        assert_eq!(task_shown(&letter(""), Some(&[])), "");
        // A Google list's task, by the id that list gave it (review of 21436bf, later 3).
        let google = sioul_core::letters::Letter { task: "t9".into(), task_elsewhere: "t2".into(), ..Default::default() };
        assert_eq!(task_shown(&google, Some(std::slice::from_ref(&task))), "t2", "the id this device knows it by (review of 679f96a, later 2)");
    }

    /// A task made elsewhere for a letter whose letters.toml has not come: the
    /// task on disk that links its scan is adopted, none made; one linking
    /// another scan is not; a task waiting for its deletion's Undo is gone
    /// (review of 679f96a, later 1 and later 5).
    #[test]
    fn a_task_made_elsewhere_for_a_letter_is_adopted() {
        use sioul_core::tasks::{Link, Task};
        let root = std::path::Path::new("/notes");
        let scan = |uid: &str, path: &str| Task { uid: uid.into(), key: format!("/lists/{uid}.ics"), links: vec![Link { uri: format!("file:///notes/{path}"), label: String::new(), rel: "describedby".into() }], ..Default::default() };
        let tasks = [scan("other", "letters/2026/2026-10-28 Bank bill.pdf"), scan("made", "letters/2026/2026-10-29 Water bill.pdf")];
        let letter = sioul_core::letters::Letter { file: "letters/2026/2026-10-29 Water bill.pdf".into(), ..Default::default() };
        assert_eq!(super::adoptable(&letter, &tasks, root).map(|t| t.uid.as_str()), Some("made"));
        let named = sioul_core::letters::Letter { task: "kept".into(), ..letter.clone() };
        assert!(super::adoptable(&named, &tasks, root).is_none(), "a letter naming its task adopts none");
        // Its deletion waiting for Undo: gone, a task made at once.
        let removed: std::collections::BTreeSet<std::path::PathBuf> = [std::path::PathBuf::from("/lists/made.ics")].into();
        let here = super::here_but(&tasks, &removed);
        assert!(super::adoptable(&letter, &here, root).is_none());
        let waiting = sioul_core::letters::Letter { task: "made".into(), ..Default::default() };
        assert!(super::needs_task(&waiting, &here) && !super::needs_task(&waiting, &tasks));
        // Its task made again, that deletion is done then (review of ab7daa4, later 16).
        assert_eq!(super::deleted_task_of(&waiting, &tasks, &removed), Some(std::path::PathBuf::from("/lists/made.ics")));
        assert_eq!(super::deleted_task_of(&waiting, &tasks, &Default::default()), None, "none waiting");
        let shared = crate::backend::Shared::default();
        crate::mail::wait_to_remove(&shared, std::path::PathBuf::from("/lists/made.ics"));
        assert!(crate::mail::pending_removal(&shared, std::path::Path::new("/lists/made.ics")).is_some(), "found among the works waiting");
        assert!(crate::mail::pending_removal(&shared, std::path::Path::new("/lists/other.ics")).is_none());
    }

    /// A deletion on the device that knows a Google list's task by Google's id
    /// unties the letter too (review of 679f96a, later 2).
    #[test]
    fn a_task_known_by_its_list_s_id_unties_its_letter() {
        use sioul_core::letters::{Letter, Letters};
        let root = std::env::temp_dir().join(format!("sioul-letters-elsewhere-untie-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Letters::change(&root, |letters| letters.put(Letter { id: "caf".into(), status: "new".into(), task: "sioul-1".into(), task_elsewhere: "g-17".into(), ..Default::default() })).unwrap();
        assert_eq!(super::untie_task(&root, "g-17"), Ok(true));
        let read = Letters::load(&root).unwrap();
        assert_eq!((read.get("caf").unwrap().task.as_str(), read.get("caf").unwrap().task_elsewhere.as_str()), ("", ""));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A letter's task is said as the letter names it until the plan is made
    /// again after a write (a task just made for it): a plan older than a write
    /// is no source to say it is gone (review of 21436bf, M1 and later 9).
    #[test]
    fn a_letter_s_task_is_said_as_written_until_the_plan_is_current() {
        sioul_core::config::stand_ins_only();
        let shared = crate::backend::Shared::default();
        crate::work::publish_now(&shared);
        // A write since the plan was read (the task made for the letter): the plan is not current.
        sioul_core::timeline::note_written();
        let trusted = super::tasks_trusted(crate::work::plan_shown());
        assert!(trusted.is_none(), "an older plan is not trusted");
        let letter = sioul_core::letters::Letter { task: "just-made".into(), ..Default::default() };
        assert_eq!(task_shown_of(&letter, trusted), "just-made", "said as written");
        // A current plan that lacks the task: gone, a task for that date offered again
        // (review of 679f96a, later 7; current asked here, never of the stamp other tests move).
        let current = super::trusted_if(crate::work::plan_shown(), |_| true);
        assert!(current.is_some(), "a current plan is trusted");
        assert_eq!(task_shown_of(&letter, current), "", "a current plan without it: gone");
        crate::work::forget_plan();
    }

    fn task_shown_of(letter: &sioul_core::letters::Letter, known: Option<std::sync::Arc<sioul_core::links::Loaded>>) -> String {
        super::task_shown(letter, known.as_ref().map(|l| l.tasks.as_slice()))
    }

    /// A letter whose task is in a list here gets none made again; one whose
    /// task is gone, or names none, gets one (review of 21436bf, M1).
    #[test]
    fn a_letter_s_task_is_made_once() {
        let there = sioul_core::tasks::Task { uid: "t1".into(), ..Default::default() };
        let letter = |task: &str| sioul_core::letters::Letter { task: task.into(), ..Default::default() };
        assert!(!super::needs_task(&letter("t1"), std::slice::from_ref(&there)), "its task there: none made");
        assert!(super::needs_task(&letter("t1"), &[]), "its task gone: one made");
        assert!(super::needs_task(&letter(""), std::slice::from_ref(&there)), "none named: one made");
    }

    /// A task deleted here is taken out of the letters that name it, those
    /// alone; nothing is written when none does (review of e5bd27b, later 6).
    #[test]
    fn a_deleted_task_frees_its_letter() {
        use sioul_core::letters::{Letter, Letters};
        let root = std::env::temp_dir().join(format!("sioul-letters-untie-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let letter = |id: &str, task: &str| Letter { id: id.into(), status: "new".into(), task: task.into(), ..Default::default() };
        Letters::change(&root, |letters| {
            letters.put(letter("caf", "t1"));
            letters.put(letter("bank", "t2"));
        })
        .unwrap();
        assert_eq!(super::untie_task(&root, "t1"), Ok(true));
        let read = Letters::load(&root).unwrap();
        assert_eq!((read.get("caf").unwrap().task.as_str(), read.get("bank").unwrap().task.as_str()), ("", "t2"));
        let file = Letters::folder(&root).join(sioul_core::letters::MANIFEST);
        let before = std::fs::read(&file).unwrap();
        assert_eq!(super::untie_task(&root, "nobody"), Ok(false));
        assert_eq!(std::fs::read(&file).unwrap(), before, "nothing written");
        let _ = std::fs::remove_dir_all(&root);
    }
    /// A removed file unties the letters naming its task by the task's own
    /// UID, even with an alarm's UID before it; an event and a time block
    /// untie nothing (review of 21436bf, later 4).
    #[test]
    fn a_removed_task_unties_by_its_own_uid() {
        use sioul_core::letters::{Letter, Letters};
        let root = std::env::temp_dir().join(format!("sioul-letters-removed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let letter = |id: &str, task: &str| Letter { id: id.into(), status: "new".into(), task: task.into(), ..Default::default() };
        Letters::change(&root, |letters| {
            letters.put(letter("caf", "task-1"));
            letters.put(letter("bank", "alarm-1"));
            letters.put(letter("rent", "block-1"));
        })
        .unwrap();
        let block = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:block-1\r\nDTSTART:20991023T090000Z\r\nDTEND:20991023T100000Z\r\nSUMMARY:Rent\r\n{}:rent-task\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", sioul_core::blocks::TASK);
        assert!(!super::untie_removed(&root, &block), "a time block unties nothing");
        let event = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:task-1\r\nDTSTART:20991023T090000Z\r\nDTEND:20991023T100000Z\r\nSUMMARY:Same id\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert!(!super::untie_removed(&root, event), "an event unties nothing");
        // An alarm's own UID before the task's (RFC 9074): the task's own unties.
        let task = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nBEGIN:VALARM\r\nUID:alarm-1\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nUID:task-1\r\nSUMMARY:Answer the CAF\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        assert!(super::untie_removed(&root, task));
        let read = Letters::load(&root).unwrap();
        assert_eq!([read.get("caf").unwrap().task.as_str(), read.get("bank").unwrap().task.as_str(), read.get("rent").unwrap().task.as_str()], ["", "alarm-1", "block-1"]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
