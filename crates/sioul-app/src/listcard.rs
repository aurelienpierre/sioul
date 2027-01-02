// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The list cards on the phone's home screen (docs/android.md, "The list
//! card"): each shows one note, or one task's notes, its boxes ticked by a
//! tap. Which card shows what belongs to this phone alone; it is kept, with
//! the words each card draws, in one of Java's sealed files (`kept`,
//! `list-cards.json`), written here only:
//!
//! ```text
//! {"v": 1,
//!  "words": {"choose": "…"},
//!  "cards": {"12": {"key": "note/Errands.md", "title": "Errands",
//!                   "stamp": "…", "rows": [{"kind": "item", "depth": 0,
//!                   "text": "bread", "line": 3, "mark": "open"}],
//!                   "line": "", "more": "", "fixed": false}}}
//! ```
//!
//! Java draws it (HomeCardList.java) without Rust, and hands each tap here
//! (`sioul_list_card`). A tap on a box changes one character of the file, by
//! the writers every other tick goes through (`notes::tick`,
//! `work::check_file`), and only while the text is still the one drawn
//! (`stamp`), or is that text with the boxes ticked from a card since
//! (`OWN`: several taps before the card is drawn again); changed by anyone
//! else, nothing is written and the card shows it as it is now. Two taps on
//! one row within `TWICE_MS` are a double tap: the first tick taken back, the
//! note opened there. Nothing is ever written from what a card holds: the
//! file is read again at each tick.

use crate::backend::tr;
use serde_json::{Map, Value, json};
use sioul_core::checklist::toggled;
use sioul_core::notecard::Rows;
use sioul_core::{notes, tasks};
use std::ffi::c_char;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The cards' file, among Java's sealed files on a phone, in the state folder elsewhere.
const FILE: &str = "list-cards.json";
/// Two taps on one row no further apart are a double tap: Android's own is
/// 300 ms, and a tap takes a moment to be handed over.
const TWICE_MS: i64 = 400;
/// How long a sentence said once stays ("changed elsewhere").
const SAID_MS: i64 = 60_000;
/// How long after a tick the other devices are told: a list is ticked several boxes in a row.
const TELL_AFTER: Duration = Duration::from_secs(4);
/// The notes a chooser offers at most; the search looks among them all.
const OFFERED: usize = 2_000;

/// What a card shows: a note by its path in the notes, or a task by its UID.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Shown {
    Note(String),
    Task(String),
}

impl Shown {
    /// From its key: `note/<path>`, `task/<uid>`.
    fn of(key: &str) -> Option<Shown> {
        match key.split_once('/')? {
            ("note", path) => notes::normalize(path).filter(|p| notes::kind_of_file(p) == Some(notes::NoteKind::Text)).map(Shown::Note),
            ("task", uid) if !uid.is_empty() => Some(Shown::Task(uid.to_string())),
            _ => None,
        }
    }

    fn key(&self) -> String {
        match self {
            Shown::Note(path) => format!("note/{path}"),
            Shown::Task(uid) => format!("task/{uid}"),
        }
    }
}

/// What a card's note or task holds now.
struct Read {
    title: String,
    text: String,
    rows: Rows,
    /// It can only be read: its boxes open it, none is ticked.
    fixed: bool,
    file: PathBuf,
}

/// The notes folder.
#[cfg(not(test))]
fn notes_root() -> Option<PathBuf> {
    crate::backend::load_config().notes_root_path()
}

/// The tests' own: no other test's settings change under them.
#[cfg(test)]
fn notes_root() -> Option<PathBuf> {
    Some(sioul_core::config::state_dir().join("list-card-notes"))
}

/// The note or the task as its file is now; none when it is gone. `file`: the
/// task's file as last known, looked for among every list only when it is not there.
fn read(shown: &Shown, file: &str) -> Option<Read> {
    match shown {
        Shown::Note(path) => {
            let file = notes_root()?.join(path);
            let text = crate::files::read_to_string(&file).ok()?;
            let title = notes::read(path, &text).title;
            Some(Read { rows: sioul_core::notecard::note_rows(&text, &title), title, text, fixed: false, file })
        }
        Shown::Task(uid) => {
            let zone = sioul_core::zone::current();
            let here = Some(file).filter(|f| !f.is_empty()).and_then(|f| crate::files::read_to_string(f).ok()).and_then(|text| tasks::task_of_text(&text, &zone)).filter(|t| t.uid == *uid);
            // Whether it can be written is its list's word, not its file's: read with every list the first time.
            let task = match here {
                Some(task) => tasks::Task { key: file.to_string(), ..task },
                None => tasks::all(&zone).into_iter().find(|t| t.uid == *uid)?,
            };
            Some(Read { rows: sioul_core::notecard::rows(&task.notes, false), title: task.title, text: task.notes, fixed: task.read_only, file: PathBuf::from(task.key) })
        }
    }
}

/// A card as it is drawn, from what was kept of it (`before`: its file, its
/// "fixed", a sentence said a moment ago) and what it shows now.
fn drawn(shown: &Shown, before: &Value, now: Option<Read>, now_ms: i64) -> Value {
    let Some(now) = now else {
        let word = if matches!(shown, Shown::Note(_)) { "list-card-gone" } else { "list-card-gone-task" };
        return json!({ "key": shown.key(), "title": before["title"].as_str().unwrap_or_default(), "stamp": "", "rows": [], "line": tr().text(word, None), "more": "", "fixed": true, "gone": true });
    };
    let said = before["said_at"].as_i64().filter(|at| (0..SAID_MS).contains(&(now_ms - at))).map(|at| (before["line"].clone(), at));
    let empty = if now.rows.rows.is_empty() { tr().text("list-card-empty", None) } else { String::new() };
    let mut card = json!({
        "key": shown.key(),
        "title": now.title,
        "stamp": crate::work::text_stamp(&now.text),
        "rows": now.rows.rows,
        "line": empty,
        "more": if now.rows.more { tr().text("list-card-more", None) } else { String::new() },
        "fixed": now.fixed || (matches!(shown, Shown::Task(_)) && before["file"].as_str().is_some_and(|f| Path::new(f) == now.file) && before["fixed"] == true && before["gone"] != true),
    });
    if matches!(shown, Shown::Task(_)) {
        card["file"] = json!(now.file);
    }
    if let Some((line, at)) = said {
        card["line"] = line;
        card["said_at"] = json!(at);
    }
    card
}

/// The cards kept: {"12": {…}}.
type Cards = Map<String, Value>;

/// One change at a time in this process; `changing`'s lock holds the window's and the background's apart.
static WRITING: Mutex<()> = Mutex::new(());
/// The cards' files as last looked at (`looked`): their times and sizes.
static FILES: Mutex<Vec<(PathBuf, Option<(std::time::SystemTime, u64)>)>> = Mutex::new(Vec::new());

/// The cards as kept; none without a file. One that does not read is an error, never no card.
fn kept() -> Result<Cards, String> {
    let Some(text) = crate::kept::read_checked(FILE)? else { return Ok(Cards::new()) };
    let mut kept = serde_json::from_str::<Value>(&text).map_err(|e| format!("{FILE}: {e}"))?;
    kept.get_mut("cards").and_then(Value::as_object_mut).map(std::mem::take).ok_or_else(|| format!("{FILE}: no cards in it"))
}

/// The cards changed by `change`, written and drawn when they are not as they were. Read, changed
/// and written under one lock, the window's process and the background's alike; cards that can't
/// be read are left as they are.
fn changing(draw: bool, change: impl FnOnce(&mut Cards)) {
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let changed = sioul_core::filelock::with_lock(&sioul_core::config::state_dir().join(FILE), || -> Result<bool, String> {
        let before = kept()?;
        let mut cards = before.clone();
        for (from, to) in MOVES.lock().unwrap_or_else(PoisonError::into_inner).drain(..) {
            followed(&mut cards, &from, &to);
        }
        change(&mut cards);
        if cards.is_empty() && !before.is_empty() {
            crate::kept::remove(FILE)?;
        } else if cards != before {
            let whole = json!({ "v": 1, "words": { "choose": tr().text("list-card-choose", None) }, "cards": cards });
            crate::kept::write(FILE, &whole.to_string())?;
        }
        note_files(&cards);
        Ok(cards != before)
    });
    if let Err(e) = &changed {
        eprintln!("sioul: list cards: {e}");
    }
    if draw || changed == Ok(true) {
        crate::homecard::draw();
    }
}

/// Where a card's note or task is on the disk, as far as the card knows.
fn file_of(card: &Value) -> Option<PathBuf> {
    match Shown::of(card["key"].as_str()?)? {
        Shown::Note(path) => notes_root().map(|root| root.join(path)),
        Shown::Task(_) => card["file"].as_str().map(PathBuf::from),
    }
}

fn time_and_size(file: &Path) -> Option<(std::time::SystemTime, u64)> {
    let metadata = crate::files::metadata(file).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

fn note_files(cards: &Cards) {
    let files = cards.values().filter_map(file_of).map(|f| {
        let seen = time_and_size(&f);
        (f, seen)
    }).collect();
    *FILES.lock().unwrap_or_else(PoisonError::into_inner) = files;
}

/// Every card made again from its note or task as it is now.
fn made_again(cards: &mut Cards, now_ms: i64) {
    for card in cards.values_mut() {
        let Some(shown) = card["key"].as_str().and_then(Shown::of) else { continue };
        *card = drawn(&shown, card, read(&shown, card["file"].as_str().unwrap_or_default()), now_ms);
    }
}

/// Whether a card is placed: on a phone (or with SIOUL_HOME_CARD set), and its file is there. Asked
/// of the disk each time: another process places the first card.
fn on() -> bool {
    crate::homecard::on() && crate::kept::exists(FILE)
}

/// The notes or the tasks changed, or another device's changes came in: the
/// cards made again on a thread of their own, drawn only when one changed.
/// No card placed, nothing.
pub(crate) fn soon() {
    static ASKED: AtomicBool = AtomicBool::new(false);
    if !crate::homecard::on() || ASKED.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::spawn_named("listcard", || {
        ASKED.store(false, Ordering::SeqCst);
        let _ = std::panic::catch_unwind(here);
    });
}

/// `soon`, on this thread (a background step's, once it fetched).
pub(crate) fn here() {
    if on() {
        changing(false, |cards| made_again(cards, now_ms()));
    }
}

/// The window's minute: made again only when a card's own file is not as last
/// seen (another app wrote it), or a sentence said once has been read.
pub(crate) fn tick() {
    if !crate::homecard::on() {
        return;
    }
    let same = {
        let files = FILES.lock().unwrap_or_else(PoisonError::into_inner);
        !files.is_empty() && !SAID.load(Ordering::Relaxed) && files.iter().all(|(file, seen)| time_and_size(file) == *seen)
    };
    if !same {
        SAID.store(false, Ordering::Relaxed);
        soon();
    }
}

/// A sentence said once stands on a card: the next minute takes it away.
static SAID: AtomicBool = AtomicBool::new(false);

/// The notes renamed since the cards were last read, in order: followed by whoever reads them next.
static MOVES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// A note renamed or moved in Sioul: its card follows it (`work::retarget_note`).
pub(crate) fn moved(from: &str, to: &str) {
    if !on() {
        return;
    }
    MOVES.lock().unwrap_or_else(PoisonError::into_inner).push((from.to_string(), to.to_string()));
    // Off the window's thread, which waits a second at most for a lock the background may hold longer.
    crate::spawn_named("listcard", || changing(false, |_| {}));
}

fn followed(cards: &mut Cards, from: &str, to: &str) {
    let (from, to) = (Shown::Note(from.to_string()).key(), Shown::Note(to.to_string()).key());
    for card in cards.values_mut().filter(|c| c["key"] == from.as_str()) {
        card["key"] = json!(to);
    }
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// What takes a tick back: the double tap's.
enum Back {
    Note { path: String, before: String, after: String },
    Task { file: PathBuf, uid: String, words: String, was: sioul_core::checklist::Mark },
}

struct Last {
    card: String,
    line: usize,
    at: i64,
    back: Option<Back>,
}

/// The last tap on a box, for a second one soon after it.
static LAST: Mutex<Option<Last>> = Mutex::new(None);
/// How many ticks were made: the exchange after one waits for the last.
static TICKS: AtomicU64 = AtomicU64::new(0);

/// Whether a tap at `at` is the second of a double tap on the same row.
fn twice(last: Option<&Last>, card: &str, line: usize, at: i64) -> bool {
    last.is_some_and(|l| l.card == card && l.line == line && (0..=TWICE_MS).contains(&(at - l.at)))
}

/// A box tapped: ticked or unticked in its file while its text is as the card
/// showed it, then the card made again. The second of a double tap takes the
/// first back and answers {"open": true}: Java opens the note at that line.
fn tapped(id: &str, line: usize, stamp: &str, at: i64) -> Value {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if twice(last.as_ref(), id, line, at) {
        if let Some(back) = last.take().and_then(|l| l.back) {
            took_back(back);
        }
        changing(true, |cards| made_again(cards, now_ms()));
        return json!({ "open": true });
    }
    *last = Some(Last { card: id.to_string(), line, at, back: None });
    let Some(card) = kept().ok().and_then(|cards| cards.get(id).cloned()) else { return json!({}) };
    let Some(shown) = card["key"].as_str().and_then(Shown::of) else { return json!({}) };
    let ticked = tick_in(&shown, &card, line, stamp);
    let refused = match ticked {
        Ok(back) => {
            TICKS.fetch_add(1, Ordering::SeqCst);
            if let Some(last) = last.as_mut() {
                last.back = back;
            }
            None
        }
        Err(why) => Some(why),
    };
    drop(last);
    changing(true, |cards| {
        made_again(cards, now_ms());
        if let Some(why) = &refused
            && let Some(card) = cards.get_mut(id)
            && card["gone"] != true
        {
            card["line"] = json!(why);
            card["said_at"] = json!(now_ms());
            SAID.store(true, Ordering::Relaxed);
        }
    });
    json!({ "ticked": refused.is_none() })
}

/// The texts the ticks from the cards made of one note or task (`key`), by their stamps, each from
/// the one before it: a tap is handed here one at a time, and comes with the stamp last drawn.
struct Own {
    key: String,
    stamps: Vec<String>,
}

static OWN: Mutex<Option<Own>> = Mutex::new(None);

/// Whether the text stamped `current` is the one a card showed (`drawn`), boxes ticked from a card apart.
fn still(key: &str, current: &str, drawn: &str) -> bool {
    let own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    current == drawn || own.as_ref().is_some_and(|own| own.key == key && own.stamps.last().is_some_and(|last| last == current) && own.stamps.iter().any(|s| s == drawn))
}

/// A tick from a card (or one taken back) made `after` of `before`.
fn ticked_here(key: String, before: &str, after: &str) {
    let (before, after) = (crate::work::text_stamp(before), crate::work::text_stamp(after));
    let mut own = OWN.lock().unwrap_or_else(PoisonError::into_inner);
    match own.as_mut() {
        Some(own) if own.key == key && own.stamps.last() == Some(&before) => own.stamps.push(after),
        _ => *own = Some(Own { key, stamps: vec![before, after] }),
    }
}

/// `work::check_file` from a card, its text noted as the card's own (`OWN`).
fn check_task(file: &Path, uid: &str, line: usize, state: &str, shown: impl FnOnce(&str, &sioul_core::checklist::Item) -> bool) -> Result<Option<crate::work::Ticked>, String> {
    let mut before = String::new();
    let ticked = crate::work::check_file(file, uid, line, state, |notes, item| {
        before = notes.to_string();
        shown(notes, item)
    })?;
    if let Some(after) = ticked.as_ref().and_then(|t| sioul_core::checklist::ticked(&before, line, t.now).ok()) {
        ticked_here(Shown::Task(uid.to_string()).key(), &before, &after);
    }
    Ok(ticked)
}

/// The tick in the file: what takes it back, or why nothing was written.
fn tick_in(shown: &Shown, card: &Value, line: usize, stamp: &str) -> Result<Option<Back>, String> {
    let changed = || tr().text("list-card-changed", None);
    match shown {
        Shown::Note(path) => {
            let root = notes_root().ok_or_else(|| tr().text("error-no-store", None))?;
            match notes::tick(&sioul_core::config::state_dir(), &root, path, line, toggled, |current| still(&shown.key(), &crate::work::text_stamp(current), stamp)) {
                Ok((before, after)) => {
                    ticked_here(shown.key(), &before, &after);
                    Ok(Some(Back::Note { path: path.clone(), before, after }))
                }
                Err(notes::TickRefused::Changed) => Err(changed()),
                Err(notes::TickRefused::Failed(e)) => Err(e),
            }
        }
        Shown::Task(uid) => {
            if card["fixed"] == true {
                return Err(tr().text("task-read-only", None));
            }
            let file = PathBuf::from(card["file"].as_str().unwrap_or_default());
            let ticked = check_task(&file, uid, line, "toggle", |notes, _| still(&shown.key(), &crate::work::text_stamp(notes), stamp)).map_err(|_| changed())?;
            Ok(ticked.map(|t| Back::Task { file, uid: uid.clone(), words: t.words, was: t.was }))
        }
    }
}

fn took_back(back: Back) {
    match back {
        Back::Note { path, before, after } => {
            if let Some(root) = notes_root() {
                if notes::untick(&sioul_core::config::state_dir(), &root, &path, &before, &after).is_ok() {
                    ticked_here(Shown::Note(path).key(), &after, &before);
                }
            }
        }
        Back::Task { file, uid, words, was } => {
            let line = crate::files::read_to_string(&file)
                .ok()
                .and_then(|text| tasks::task_of_text(&text, &sioul_core::zone::current()))
                .and_then(|t| sioul_core::checklist::items(&t.notes).into_iter().find(|i| i.text == words))
                .map(|i| i.line);
            if let Some(line) = line {
                let _ = check_task(&file, &uid, line, was.id(), |_, item| item.text == words);
            }
        }
    }
}

/// What a chooser offers: the notes, the last changed first, then the open
/// tasks whose notes hold a list to tick: [{key, title, where}].
fn offered() -> Vec<Value> {
    let mut out: Vec<(std::time::SystemTime, Value)> = Vec::new();
    if let Some(root) = notes_root() {
        let listing = notes::RawListing::walk(&root);
        for (dir, listed) in &listing.dirs {
            let Ok(folder) = dir.strip_prefix(&root) else { continue };
            let folder = folder.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            if folder.split('/').any(|f| f.starts_with('.')) {
                continue;
            }
            for entry in listed.entries.iter().filter(|e| e.kind == notes::RawKind::File) {
                let name = entry.name.to_string_lossy();
                if name.starts_with('.') || notes::kind_of_file(&name) != Some(notes::NoteKind::Text) {
                    continue;
                }
                let path = if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") };
                let at = entry.metadata.as_ref().and_then(|m| m.modified().ok()).unwrap_or(std::time::UNIX_EPOCH);
                out.push((at, json!({ "key": Shown::Note(path).key(), "title": notes::text_stem(&name), "where": folder })));
            }
        }
    }
    out.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut offered: Vec<Value> = out.into_iter().map(|(_, note)| note).take(OFFERED).collect();
    let task = tr().text("list-card-a-task", None);
    offered.extend(
        tasks::all(&sioul_core::zone::current())
            .into_iter()
            .filter(|t| t.status.is_open() && !sioul_core::checklist::items(&t.notes).is_empty())
            .map(|t| json!({ "key": Shown::Task(t.uid).key(), "title": t.title, "where": task })),
    );
    offered
}

/// One card given its note or task, by a chooser or by "Put on the home screen".
fn show(id: &str, key: &str) -> Value {
    let Some(shown) = Shown::of(key) else { return json!({}) };
    if id.parse::<i64>().is_err() {
        return json!({});
    }
    // A file that does not open for good would leave every card without its list: put aside, the
    // other cards choose theirs again. Not one that could not be read this once (Android's store of
    // keys busy): looked at again for two seconds.
    for wait in [100, 300, 600, 1000] {
        if kept().is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(wait));
    }
    let aside = {
        let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        sioul_core::filelock::with_lock(&sioul_core::config::state_dir().join(FILE), || if kept().is_err() { crate::kept::set_aside(FILE) } else { Ok(()) })
    };
    if let Err(e) = aside {
        eprintln!("sioul: list cards: {e}");
    }
    changing(true, |cards| {
        cards.insert(id.to_string(), drawn(&shown, &Value::Null, read(&shown, ""), now_ms()));
    });
    json!({ "shown": true })
}

/// What Java asks (HomeCardList.java), as JSON: {"do": "tap", "card", "line",
/// "stamp", "at"}, {"do": "told"} (the other devices, a moment after the last
/// tick), {"do": "choose"} (what a chooser offers, with its words), {"do":
/// "show", "card", "key"}, {"do": "gone", "cards": […]}.
fn asked(asked: &Value, hours: &crate::hours::Hours) -> Value {
    let id = asked["card"].as_i64().map(|n| n.to_string()).unwrap_or_default();
    match asked["do"].as_str().unwrap_or_default() {
        "tap" => match asked["line"].as_u64().and_then(|n| usize::try_from(n).ok()) {
            Some(line) => tapped(&id, line, asked["stamp"].as_str().unwrap_or_default(), asked["at"].as_i64().unwrap_or_else(now_ms)),
            None => json!({}),
        },
        "told" => {
            let made = TICKS.load(Ordering::SeqCst);
            std::thread::sleep(TELL_AFTER);
            // Another box ticked meanwhile: its own turn tells both.
            if TICKS.load(Ordering::SeqCst) == made {
                let _ = crate::share::exchange_here(hours, false);
                here();
            }
            json!({})
        }
        "choose" => json!({ "items": offered(), "search": tr().text("list-card-search", None), "none": tr().text("list-card-none", None), "title": tr().text("list-card-choose-title", None) }),
        "show" => show(&id, asked["key"].as_str().unwrap_or_default()),
        "gone" => {
            let gone: Vec<String> = asked["cards"].as_array().into_iter().flatten().filter_map(Value::as_i64).map(|n| n.to_string()).collect();
            changing(false, |cards| cards.retain(|id, _| !gone.contains(id)));
            json!({})
        }
        _ => json!({}),
    }
}

/// `asked`, from Java (HomeCardList.java), Sioul's window running or not.
/// Blocks (files, an exchange): never on Android's main thread.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `question` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_list_card(hours: *const std::ffi::c_void, question: *const c_char) -> *mut c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: as the caller promises.
    let question = unsafe { crate::alarms::key_of(question) };
    let answer = std::panic::catch_unwind(|| serde_json::from_str::<Value>(&question).map(|q| asked(&q, &hours).to_string()).unwrap_or_default()).unwrap_or_else(|_| {
        eprintln!("Sioul: a list card's question broke");
        String::new()
    });
    crate::alarms::handed(answer)
}

/// "Put on the home screen" for a note or a task's checklist (`key`: "note/…",
/// "task/…"): the launcher asked to place a card that shows it; an empty key
/// asks only whether it can. Whether it was asked.
pub(crate) fn pin(key: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        (key.is_empty() || Shown::of(key).is_some()) && crate::steps::java("pin-list", &json!({ "key": key }).to_string())["ok"].as_bool().unwrap_or(false)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = key;
        false
    }
}

/// What a tap on a list card opens (`homecard::tap`): the note at a line of its file, or the task.
pub(crate) fn opens(key: &str, line: i64) -> Option<(&'static str, String, String)> {
    match Shown::of(key)? {
        Shown::Note(path) => {
            let uri = notes::uri_of(&path);
            Some(("note", if line >= 0 { format!("{uri}#:{line}") } else { uri }, path))
        }
        Shown::Task(uid) => Some(("task", sioul_core::links::task_uri(&uid), uid)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests that write a card's file, one after the other.
    static ONE: Mutex<()> = Mutex::new(());

    const NOTE: &str = "# Errands\n\n- [ ] bread\n- [ ] milk\n";

    /// A notes folder holding `Errands.md`, in this test's own Sioul.
    fn notes_folder() -> PathBuf {
        let root = notes_root().unwrap();
        crate::files::create_dir_all(&root).unwrap();
        crate::files::write(root.join("Errands.md"), NOTE).unwrap();
        root
    }

    fn card(id: &str) -> Value {
        kept().unwrap().get(id).cloned().unwrap_or(Value::Null)
    }

    fn marks(id: &str) -> Vec<String> {
        card(id)["rows"].as_array().unwrap().iter().filter_map(|r| r["mark"].as_str().map(str::to_string)).collect()
    }

    /// A card's whole life: placed on a note, a box ticked by a tap and in the file at once, a
    /// double tap that leaves the file as it was and opens the note, a change made elsewhere
    /// that refuses the tick and is shown, a rename followed, the note gone said.
    #[test]
    fn a_card_ticks_its_note_and_never_writes_over_a_change() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let root = notes_folder();
        let file = root.join("Errands.md");
        let text = || crate::files::read_to_string(&file).unwrap();
        assert_eq!(show("7", "note/Errands.md"), json!({ "shown": true }));
        assert_eq!((card("7")["title"].as_str(), marks("7")), (Some("Errands"), vec!["open".to_string(), "open".to_string()]), "the title is said above, not in the rows");
        let stamp = card("7")["stamp"].as_str().unwrap().to_string();

        assert_eq!(tapped("7", 2, &stamp, 1_000), json!({ "ticked": true }));
        assert_eq!(text(), NOTE.replace("- [ ] bread", "- [x] bread"), "one character");
        assert_eq!(marks("7"), ["done", "open"]);

        // Another row soon after is its own tick; the same row soon after, a double tap.
        let stamp = card("7")["stamp"].as_str().unwrap().to_string();
        assert_eq!(tapped("7", 3, &stamp, 1_200), json!({ "ticked": true }));
        assert_eq!(tapped("7", 3, &stamp, 1_500), json!({ "open": true }));
        assert_eq!(text(), NOTE.replace("- [ ] bread", "- [x] bread"), "taken back, byte for byte");
        // Taps further apart are two ticks.
        let stamp = card("7")["stamp"].as_str().unwrap().to_string();
        assert_eq!(tapped("7", 2, &stamp, 5_000), json!({ "ticked": true }));
        assert_eq!(text(), NOTE);

        // Changed elsewhere since it was drawn: nothing written, the card shows it and says so, once.
        let stamp = card("7")["stamp"].as_str().unwrap().to_string();
        let longer = format!("{NOTE}- [ ] eggs\n");
        crate::files::write(&file, &longer).unwrap();
        assert_eq!(tapped("7", 2, &stamp, 9_000), json!({ "ticked": false }));
        assert_eq!(text(), longer);
        assert_eq!((marks("7").len(), card("7")["line"].as_str().unwrap().is_empty()), (3, false));
        changing(false, |cards| made_again(cards, now_ms() + SAID_MS + 1));
        assert_eq!(card("7")["line"], "", "said once");

        // Renamed in Sioul: followed; gone: said, and no box is left to tap. (`moved` and
        // `here` do nothing where no card can be placed, as on this computer: what they call.)
        let look_again = || changing(false, |cards| made_again(cards, now_ms()));
        crate::files::rename(&file, root.join("Shopping.md")).unwrap();
        // Renamed twice, then read: in their order.
        for (from, to) in [("Errands.md", "List.md"), ("List.md", "Shopping.md")] {
            MOVES.lock().unwrap().push((from.to_string(), to.to_string()));
        }
        changing(false, |_| {});
        look_again();
        assert_eq!((card("7")["key"].as_str(), marks("7").len()), (Some("note/Shopping.md"), 3));
        crate::files::remove_file(root.join("Shopping.md")).unwrap();
        look_again();
        assert_eq!((card("7")["gone"].as_bool(), card("7")["title"].as_str(), marks("7").len()), (Some(true), Some("Errands"), 0));

        // The card taken off the home screen: forgotten.
        let hours = crate::hours::Hours::default();
        asked(&json!({ "do": "gone", "cards": [7] }), &hours);
        assert_eq!(card("7"), Value::Null);
        assert!(!on());
    }

    /// Several boxes tapped before the card is drawn again, each with the stamp it showed: every one
    /// is ticked; once someone else changed the note, none with that stamp is.
    #[test]
    fn boxes_tapped_in_a_row_are_all_ticked() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let file = notes_folder().join("Errands.md");
        let text = || crate::files::read_to_string(&file).unwrap();
        show("8", "note/Errands.md");
        let stamp = card("8")["stamp"].as_str().unwrap().to_string();
        assert_eq!(tapped("8", 2, &stamp, 1_000), json!({ "ticked": true }));
        assert_eq!(tapped("8", 3, &stamp, 2_000), json!({ "ticked": true }));
        assert_eq!(text(), NOTE.replace("[ ]", "[x]"));
        // A double tap on the second: taken back, and the first box still answers.
        assert_eq!(tapped("8", 3, &stamp, 2_200), json!({ "open": true }));
        assert_eq!(tapped("8", 2, &stamp, 4_000), json!({ "ticked": true }));
        assert_eq!(text(), NOTE);
        crate::files::write(&file, format!("{NOTE}- [ ] eggs\n")).unwrap();
        assert_eq!(tapped("8", 2, &stamp, 6_000), json!({ "ticked": false }));
        assert_eq!(text(), format!("{NOTE}- [ ] eggs\n"));
        changing(false, |cards| cards.clear());
    }

    /// The cards' file there and not read: left as it is by every change; chosen again by the
    /// person, put aside first, never written over.
    #[test]
    fn cards_that_do_not_read_are_never_written_over() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        notes_folder();
        let (file, aside) = (sioul_core::config::state_dir().join(FILE), sioul_core::config::state_dir().join(format!("{FILE}.unread")));
        for broken in [&b"\xff\xfe"[..], b"[]", b"{\"v\": 1, \"cards\": {\"9\""] {
            crate::files::write(&file, broken).unwrap();
            changing(false, |cards| cards.clear());
            changing(true, |cards| {
                cards.insert("1".into(), json!({}));
            });
            assert_eq!(crate::files::read(&file).unwrap(), broken);
            show("9", "note/Errands.md");
            assert_eq!(crate::files::read(&aside).unwrap(), broken);
            assert_eq!(card("9")["title"], "Errands");
        }
        crate::files::remove_file(&aside).unwrap();
        changing(false, |cards| cards.clear());
        assert!(!file.exists(), "no card, no file");
    }

    #[test]
    fn a_card_never_shows_a_file_outside_the_notes() {
        assert_eq!(Shown::of("note/../../etc/passwd"), None);
        assert_eq!(Shown::of("note/photo.png"), None);
        assert_eq!(Shown::of("mail/x"), None);
        assert_eq!(Shown::of("task/"), None);
        assert_eq!(Shown::of("note/a/b.md").unwrap().key(), "note/a/b.md");
    }

    #[test]
    fn a_tap_opens_its_line() {
        assert_eq!(opens("note/a b.md", 4), Some(("note", format!("{}#:4", notes::uri_of("a b.md")), "a b.md".to_string())));
        assert_eq!(opens("note/a.md", -1), Some(("note", notes::uri_of("a.md"), "a.md".to_string())));
        assert_eq!(opens("task/u1", 2), Some(("task", sioul_core::links::task_uri("u1"), "u1".to_string())));
    }

    /// A task's checklist ticked from its card, its box alone changed; a list that can only be read, never.
    #[test]
    fn a_card_ticks_a_task_s_checklist() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let file = sioul_core::config::state_dir().join("task.ics");
        crate::files::write(&file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nBEGIN:VTODO\r\nUID:u1\r\nSUMMARY:Shop\r\nDESCRIPTION:- [ ] bread\\n- [ ] milk\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let shown = Shown::Task("u1".to_string());
        let read_now = || read(&shown, file.to_str().unwrap());
        let mut before = drawn(&shown, &Value::Null, read_now(), 0);
        assert_eq!((before["title"].as_str(), before["rows"].as_array().unwrap().len()), (Some("Shop"), 2));
        let stamp = before["stamp"].as_str().unwrap().to_string();
        let back = tick_in(&shown, &before, 1, &stamp).unwrap().unwrap();
        assert!(crate::files::read_to_string(&file).unwrap().contains("- [ ] bread\\n- [x] milk"));
        // Another box before the card is drawn again: with the stamp it still shows.
        let first = tick_in(&shown, &before, 0, &stamp).unwrap().unwrap();
        assert!(crate::files::read_to_string(&file).unwrap().contains("- [x] bread\\n- [x] milk"));
        took_back(first);
        took_back(back);
        assert!(crate::files::read_to_string(&file).unwrap().contains("- [ ] bread\\n- [ ] milk"));
        // Another writer's change: refused with that stamp, even once ticked from the card.
        let theirs = crate::files::read_to_string(&file).unwrap().replace("milk", "oat milk");
        crate::files::write(&file, &theirs).unwrap();
        assert!(tick_in(&shown, &before, 0, &stamp).is_err(), "changed since that stamp");
        let now = drawn(&shown, &before, read_now(), 0)["stamp"].as_str().unwrap().to_string();
        tick_in(&shown, &before, 0, &now).unwrap().unwrap();
        assert!(tick_in(&shown, &before, 0, &stamp).is_err(), "not one of this card's");
        before["fixed"] = json!(true);
        assert!(tick_in(&shown, &before, 0, &stamp).is_err(), "a list that can only be read");
        assert_eq!(drawn(&shown, &before, read_now(), 0)["fixed"], true);
        assert!(offered().iter().all(|o| o["key"].as_str().is_some_and(|k| Shown::of(k).is_some())));
    }
}
