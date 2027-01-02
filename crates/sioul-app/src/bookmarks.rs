// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Bookmarks page and the capture bar on a computer
//! (BookmarksPage.qml, BookmarkView.qml, CaptureBar.qml; docs/bookmarks.md).
//! Everything goes through the core (`sioul_core::bookmarks`) and the
//! sealed store's door; the window only shows, asks, and drives the web
//! view: it loads a page, saves it as an archive into the held folder
//! (`cache/captures`, Chromium's file, in clear by rule while it is read),
//! and hands it here, where it is read, kept sealed and removed.
//!
//! A capture under way lives in this process (`RUNS`), by a key the window
//! keeps; one at a time per window, as the bar allows one.

use crate::backend::{QtThread, Shared, json, load_config, say, tr};
use cxx_qt_lib::QString;
use serde_json::{Value, json};
use sioul_core::bookmarks::{self, Edit, Error, New, capture};
use sioul_core::clients::door::Door;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, mpsc};

static RUNS: Mutex<Option<HashMap<String, capture::Run>>> = Mutex::new(None);

/// One call waiting for the bookmarks' thread: its ticket, what, with what, where the answer goes.
type Job = (i32, String, Value, QtThread, Arc<Shared>);

/// The bookmarks' own thread, made at the first call and kept: every call
/// opens the sealed store (a list read, a page's archive gzipped and
/// sealed, a PDF read by Tesseract, an export), never on the window's
/// thread (docs/store.md, "Threads"; review of the bookmarks, B1). One
/// thread, the calls in the order asked: a capture's pages and its end
/// never cross.
static WORKER: Mutex<Option<mpsc::Sender<Job>>> = Mutex::new(None);
static TICKETS: AtomicI32 = AtomicI32::new(0);

/// A call handed to the bookmarks' thread: its ticket, whose answer comes by
/// `bookmarks_answered(ticket, answer)` once made.
pub(crate) fn call(qt: &QtThread, shared: &Arc<Shared>, action: &str, args: &str) -> i32 {
    let ticket = TICKETS.fetch_add(1, Ordering::Relaxed) + 1;
    let args: Value = serde_json::from_str(args).unwrap_or(Value::Null);
    let mut worker = WORKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut job = Some((ticket, action.to_string(), args, qt.clone(), Arc::clone(shared)));
    if let Some(sender) = worker.as_ref() {
        match sender.send(job.take().expect("a job")) {
            Ok(()) => return ticket,
            Err(mpsc::SendError(back)) => job = Some(back),
        }
    }
    let (sender, jobs) = mpsc::channel::<Job>();
    let _ = sender.send(job.take().expect("a job"));
    if sioul_core::thread_names::try_spawn_named("bookmarks", move || work(&jobs)).is_ok() {
        *worker = Some(sender);
    }
    ticket
}

fn work(jobs: &mpsc::Receiver<Job>) {
    while let Ok((ticket, action, args, qt, shared)) = jobs.recv() {
        // A panic on bad data still answers: the window never waits for nothing.
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match action.as_str() {
            "folder" => folder_undone_by(&qt, &shared, &args),
            "import" => import_undone_by(&qt, &shared, &args),
            _ => answer(&action, &args),
        })).unwrap_or_else(|_| json(&json!({ "step": "error", "problem": tr().text("bookmarks-capture-not-saved", None) })));
        let _ = qt.queue(move |mut sioul| sioul.as_mut().bookmarks_answered(ticket, QString::from(&answer)));
    }
}

/// What one call answers, on the bookmarks' thread.
fn answer(action: &str, args: &Value) -> String {
    let text = |name: &str| args[name].as_str().unwrap_or_default().to_string();
    match action {
        "page" => page(&hidden_of(args)),
        "card" => card(&text("id")),
        "add" => add(&text("asked")),
        "change" => change(&text("id"), &text("asked")),
        "remove" => remove(&text("id")),
        "folder" => folder(&text("action"), &text("path"), &text("to"), args["with"].as_bool().unwrap_or(false)),
        "capture-start" => start(&text("bookmark"), &text("how"), &text("address")),
        "capture-left" => left(&text("bookmark")),
        "capture-resume" => resume(&text("bookmark"), &text("capture"), args["again"] == true),
        "capture-page" => page_saved(&text("run"), &text("path"), &text("shown")),
        "capture-skip" => skipped(&text("run")),
        "capture-go-on" => go_on(&text("run")),
        "capture-end" => end(&text("run"), &text("by")),
        "capture-set" => capture_set(&text("bookmark"), &text("id"), &text("what")),
        "capture-text" => capture_text(&text("bookmark"), &text("id")),
        "file-open" => file_open(&text("id")),
        "capture-drop" => {
            drop_held(&text("path"));
            String::new()
        }
        "export" => export(&text("folder")),
        _ => String::new(),
    }
}

fn words(e: &Error) -> String {
    // Why a capture is not taken up again: a sentence of its own.
    match e {
        Error::Refused(capture::NOT_ALL_HERE) => return tr().text("bookmarks-capture-not-all-here", None),
        Error::Refused(capture::ON_ELSEWHERE) => return tr().text("bookmarks-capture-on-elsewhere", None),
        Error::Refused(capture::IN_PART) => return tr().text("bookmarks-capture-in-part", None),
        Error::Refused(capture::NEXT_UNREADABLE) => return tr().text("bookmarks-capture-next-unreadable", None),
        Error::Refused(capture::UNREADABLE) => return tr().text("bookmarks-capture-unreadable", None),
        _ => {}
    }
    say(e.words(), &[("why", e.to_string())])
}

fn door() -> Result<Arc<dyn Door>, Error> {
    bookmarks::opened()
}

/// The addresses the window asked to leave out of the list (`args_hiding`).
fn hidden_of(args: &Value) -> std::collections::BTreeSet<String> {
    args["hidden"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

/// The list's call's arguments with the bookmarks whose removal waits for its Undo's seconds
/// (`hidden`, their addresses: `mail::hidden_later`), which the list leaves out meanwhile.
pub(crate) fn args_hiding(args: &str, hidden: &std::collections::BTreeSet<String>) -> String {
    let mut args: Value = serde_json::from_str(args).unwrap_or_else(|_| json!({}));
    if !args.is_object() {
        args = json!({});
    }
    args["hidden"] = json!(hidden);
    args.to_string()
}

/// The page's data: whether the store is open, the folders, every bookmark
/// with its last capture in a line, but those `hidden` (their addresses: a
/// removal waiting for its Undo's seconds). JSON.
pub(crate) fn page(hidden: &std::collections::BTreeSet<String>) -> String {
    let door = match door() {
        Ok(door) => door,
        Err(e) => return json(&json!({ "store": if e == Error::NoStore { "none" } else { "wait" }, "problem": words(&e), "folders": [], "bookmarks": [], "categories": [], "unread": 0 })),
    };
    match bookmarks::list(door.as_ref()) {
        Ok(mut listed) => {
            // A folder whose removal waits, with all it holds (`FolderUndo::Waiting`).
            let going: Vec<&str> = hidden.iter().filter_map(|address| address.strip_prefix(FOLDER_GOING)).collect();
            let gone = |folder: &str| going.iter().any(|path| bookmarks::under(folder, path));
            listed.folders.retain(|folder| !gone(folder));
            let rows: Vec<Value> = listed
                .bookmarks
                .iter()
                .filter(|mark| !hidden.contains(&mark.uri()) && !gone(&mark.folder))
                .map(|mark| {
                    let captures = capture::list(door.as_ref(), &mark.id).unwrap_or_default();
                    let last = captures.first().map(|c| capture_view(&c.record));
                    json!({
                        "id": mark.id, "uri": mark.uri(), "title": mark.title, "place": mark.place(),
                        "address": mark.address.clone().unwrap_or_default(), "file": mark.file.clone().unwrap_or_default(),
                        "folder": mark.folder, "categories": mark.categories, "note": mark.note, "links": mark.links,
                        "changed": mark.changed, "last": last,
                        "line": last.as_ref().map(|l| l["line"].as_str().unwrap_or_default().to_string()).unwrap_or_default(),
                    })
                })
                .collect();
            let categories: std::collections::BTreeSet<String> = listed.bookmarks.iter().flat_map(|b| b.categories.clone()).collect();
            json(&json!({ "store": "open", "problem": "", "folders": listed.folders, "bookmarks": rows, "categories": categories, "unread": listed.unread }))
        }
        Err(e) => json(&json!({ "store": "wait", "problem": words(&e), "folders": [], "bookmarks": [], "categories": [], "unread": 0 })),
    }
}

/// A capture as the window shows it: its line ("Captured 3 Dec · 35 pages"), its end, whether agents read it.
fn capture_view(record: &capture::Record) -> Value {
    let day = record.started.get(..10).unwrap_or_default().to_string();
    let line = say("bookmarks-captured-line", &[("day", day.clone()), ("pages", record.pages.len().to_string())]);
    let site = record.session.as_deref().and_then(|id| sioul_core::sites::sites(&load_config()).into_iter().find(|s| s.id == id).map(|s| s.name)).unwrap_or_default();
    json!({
        "id": record.id, "day": day, "started": record.started, "pages": record.pages.len(), "rows": record.rows(),
        "ended_by": record.ended_by.as_str(), "ended": tr().text(&format!("bookmarks-ended-{}", record.ended_by.as_str()), None),
        "signed": record.session.is_some(), "site": site, "open": record.open_to_agents(), "keep": record.keep,
        "bytes": record.pages.iter().map(|p| p.bytes.html + p.bytes.mhtml + p.bytes.md).sum::<u64>(),
        "line": line,
    })
}

/// One bookmark's card: the bookmark and all its captures. JSON, with `problem`.
pub(crate) fn card(id: &str) -> String {
    let outcome = (|| -> Result<Value, Error> {
        let door = door()?;
        let mark = bookmarks::get(door.as_ref(), id)?;
        let captures: Vec<Value> = capture::list(door.as_ref(), id)?.iter().map(|c| capture_view(&c.record)).collect();
        let text = if mark.file.is_some() { door.read_text(&bookmarks::file_text_path(id)).ok().flatten().map(|(t, _)| t).unwrap_or_default() } else { String::new() };
        Ok(json!({ "problem": "", "bookmark": mark, "uri": mark.uri(), "captures": captures, "file_text": text }))
    })();
    json(&outcome.unwrap_or_else(|e| json!({ "problem": words(&e) })))
}

/// A bookmark added from the form: `{title, address, folder, categories, note}` or `{file: path, …}`. JSON {id, problem}.
pub(crate) fn add(asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or(Value::Null);
    let field = |name: &str| asked[name].as_str().unwrap_or_default().trim().to_string();
    let categories: Vec<String> = field("categories").split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    let outcome = (|| -> Result<String, String> {
        let door = door().map_err(|e| words(&e))?;
        let mut new = New { title: field("title"), folder: field("folder"), categories, note: field("note"), ..New::default() };
        let file = field("file");
        if file.is_empty() {
            let address = field("address");
            let address = if address.contains("://") { address } else { format!("https://{address}") };
            if !bookmarks::web_address(&address) {
                return Err(tr().text("bookmarks-not-an-address", None));
            }
            new.address = Some(address);
        } else {
            new.file = Some(file_of(&file)?);
        }
        bookmarks::add(door.as_ref(), new).map(|m| m.id).map_err(|e| words(&e))
    })();
    match outcome {
        Ok(id) => json(&json!({ "id": id, "problem": "" })),
        Err(problem) => json(&json!({ "id": "", "problem": problem })),
    }
}

/// A bookmark changed from its card: `{title, folder, categories, note}`, each given set. "" or what went wrong.
pub(crate) fn change(id: &str, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or(Value::Null);
    let text = |name: &str| asked.get(name).and_then(Value::as_str).map(str::to_string);
    let edit = Edit {
        title: text("title"),
        folder: text("folder"),
        categories: text("categories").map(|c| c.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect()),
        note: text("note"),
        links: None,
    };
    match door().and_then(|door| bookmarks::change(door.as_ref(), id, edit)) {
        Ok(_) => String::new(),
        Err(e) => words(&e),
    }
}

/// A bookmark removed with its captures. "" or what went wrong.
pub(crate) fn remove(id: &str) -> String {
    door().and_then(|door| bookmarks::remove(door.as_ref(), id)).err().map(|e| words(&e)).unwrap_or_default()
}

// ---------------------------------------------------------------- the side card

// A bookmark on the one side card (card-unity step 12, the side cards' step 7): read whole, each
// field written alone (`bookmarks::Edit`), a web bookmark made from its address, removed once
// « Annuler »'s seconds are past (`remove_later`), its captures with it. Called by the forms'
// thread (`things`) and the Undo's timer, never the window's; the store's door is shared with
// the bookmarks' thread.

/// A bookmark as its side card reads it (`sheets::BOOKMARK`): its address or its file's name, its
/// title, folder, categories and note; for its block (`bookmark-captures`), its captures, newest
/// first, as the page shows them (`capture_view`), and its file's text.
pub(crate) fn record_of(mark: &bookmarks::Bookmark, captures: Vec<Value>, file_text: &str) -> Value {
    json!({
        "address": mark.address.clone().unwrap_or_default(), "file": mark.file.clone().unwrap_or_default(), "title": mark.title, "folder": mark.folder,
        "categories": mark.categories, "note": mark.note, "captures": captures, "file_text": file_text,
    })
}

/// Bookmark `id` as its side card reads it (`record_of`). I/O: the sealed store, off the window's thread.
pub(crate) fn card_record(id: &str) -> Result<Value, String> {
    let door = door().map_err(|e| words(&e))?;
    let mark = bookmarks::get(door.as_ref(), id).map_err(|e| words(&e))?;
    let captures: Vec<Value> = capture::list(door.as_ref(), id).map_err(|e| words(&e))?.iter().map(|c| capture_view(&c.record)).collect();
    let text = if mark.file.is_some() { door.read_text(&bookmarks::file_text_path(id)).ok().flatten().map(|(t, _)| t).unwrap_or_default() } else { String::new() };
    Ok(record_of(&mark, captures, &text))
}

/// The folders a bookmark is filed in, every one in use, each once: the whole list first ("").
/// I/O: the sealed store.
pub(crate) fn folder_choices() -> Vec<Value> {
    let folders = door().and_then(|door| bookmarks::list(door.as_ref())).map(|listed| listed.folders).unwrap_or_default();
    std::iter::once(json!({ "value": "", "word": tr().text("bookmarks-all", None) })).chain(folders.into_iter().map(|f| json!({ "value": f, "word": f }))).collect()
}

/// The categories the bookmarks have, each once. I/O: the sealed store.
pub(crate) fn category_choices() -> Vec<Value> {
    let listed = door().and_then(|door| bookmarks::list(door.as_ref())).map(|listed| listed.bookmarks).unwrap_or_default();
    listed.into_iter().flat_map(|b| b.categories).collect::<std::collections::BTreeSet<_>>().into_iter().map(|c| json!({ "value": c, "word": c })).collect()
}

/// One field of a bookmark's card as its writer takes it (`Edit`), alone: its title (never
/// emptied), its folder, its categories, its note; its address never (another address is another
/// bookmark).
pub(crate) fn edit_of(field: &str, value: &Value) -> Result<Edit, String> {
    let text = value.as_str().unwrap_or_default().to_string();
    match field {
        "title" if text.trim().is_empty() => Err(say("thing-not-made-empty", &[("field", tr().text("bookmarks-field-title", None))])),
        "title" => Ok(Edit { title: Some(text), ..Edit::default() }),
        "folder" => Ok(Edit { folder: Some(text), ..Edit::default() }),
        "categories" => Ok(Edit { categories: Some(value.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()), ..Edit::default() }),
        "note" => Ok(Edit { note: Some(text), ..Edit::default() }),
        _ => Err(tr().text("thing-gone", None)),
    }
}

/// One field of bookmark `id` written from its card. What went wrong in words. I/O: the sealed store.
pub(crate) fn write_field(id: &str, field: &str, value: &Value) -> Result<(), String> {
    let edit = edit_of(field, value)?;
    door().and_then(|door| bookmarks::change(door.as_ref(), id, edit)).map(|_| ()).map_err(|e| words(&e))
}

/// A file kept as a bookmark: its own name, its bytes, and a PDF's text read (OCR when it has
/// none), from its address (`file://…`) or its path. What went wrong in words. I/O: reads the
/// file; never on the window's thread.
fn file_of(file: &str) -> Result<(String, Vec<u8>, String), String> {
    let path = crate::backend::local_path(file);
    let bytes = crate::files::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
    let work = sioul_core::config::cache_dir().join("ocr").join("bookmark");
    let text = if name.to_ascii_lowercase().ends_with(".pdf") { sioul_sync::ocr::text_of(&path, &work, &[]).unwrap_or_default() } else { String::new() };
    Ok((name, bytes, text))
}

/// What a new bookmark's card makes: a file chosen on it (`file`, which stands in for the
/// address: a file's bookmark, the file kept in the store), else its address as typed
/// (« https:// » put before one typed without its scheme), refused in words when it is not the
/// web's; its title (its address's or its file's when none), folder, categories and note as
/// the card held them. I/O: a file chosen is read.
pub(crate) fn new_of(record: &Value) -> Result<New, String> {
    let text = |field: &str| record[field].as_str().unwrap_or_default().trim().to_string();
    let categories = record["categories"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let mut new = New { title: text("title"), folder: text("folder"), categories, note: text("note"), ..New::default() };
    let file = text("file");
    let address = text("address");
    // An address and a file both given: refused in words, never one of them dropped (review 90
    // R90-1), as `bookmarks::add` refuses them.
    if !file.is_empty() && !address.is_empty() {
        return Err(tr().text("bookmarks-address-or-file", None));
    }
    if !file.is_empty() {
        new.file = Some(file_of(&file)?);
        return Ok(new);
    }
    let address = if address.contains("://") { address } else { format!("https://{address}") };
    if !bookmarks::web_address(&address) {
        return Err(tr().text("bookmarks-not-an-address", None));
    }
    new.address = Some(address);
    Ok(new)
}

/// A new bookmark made from its side card (`new_of`): a web one, or a file's. Its id. I/O: the
/// sealed store, the file chosen.
pub(crate) fn card_make(record: &Value) -> Result<String, String> {
    let new = new_of(record)?;
    door().and_then(|door| bookmarks::add(door.as_ref(), new)).map(|mark| mark.id).map_err(|e| words(&e))
}

/// Bookmark `id` removed from its card: nothing is taken now, and nothing of it held in memory
/// (the owner's decision of 25 December 2026, review 51–53 R5153-10: a whole site's capture
/// copied for the Undo's seconds weighed about 110 MB, and a capture still running broke the
/// Undo). It leaves its list while its removal waits (`mail::hidden_later`), and is removed for
/// good once « Annuler »'s seconds are past (`remove_later`). What the Undo needs: its id.
pub(crate) fn card_take(id: &str) -> Result<Value, String> {
    if id.trim().is_empty() {
        return Err(tr().text("thing-gone", None));
    }
    Ok(json!({ "id": id }))
}

/// A bookmark whose removal was undone: nothing to write back, it was never taken out; its list
/// shows it again as it is read. Its id.
pub(crate) fn put_back(kept: &Value) -> Result<String, String> {
    kept["id"].as_str().filter(|id| !id.is_empty()).map(str::to_string).ok_or_else(|| tr().text("thing-gone", None))
}

/// Bookmark `id` removed for good once its Undo's seconds are past (`things::later_of`): a
/// capture of it still running is let go first, under the lock a page being saved holds, so
/// that nothing of it is written after its removal (no orphan files); then the bookmark with
/// its captures. What went wrong in words, else none. I/O: the sealed store, off the window's
/// thread (the Undo's timer).
pub(crate) fn remove_later(id: &str) -> Option<String> {
    let mine = format!("{id}/");
    if let Some(runs) = RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
        runs.retain(|key, _| !key.starts_with(&mine));
    }
    Some(remove(id)).filter(|problem| !problem.is_empty())
}

/// `folder` asked from the Bookmarks page's tree, said in the status line
/// with Undo where it can be put back (the owner's decision of 28 December
/// 2026: a folder's act has its Undo, never « the inverse act »): see
/// `folder_act` and `folder_undo`. "" or what went wrong.
fn folder_undone_by(qt: &QtThread, shared: &Arc<Shared>, args: &Value) -> String {
    let text = |name: &str| args[name].as_str().unwrap_or_default().trim().trim_matches('/').to_string();
    let (action, path, to, with) = (text("action"), text("path"), text("to"), args["with"].as_bool().unwrap_or(false));
    let going = |qt: &QtThread, shared: &Arc<Shared>, folder: &str| crate::mail::finish_hiding(qt, shared, &format!("{FOLDER_GOING}{folder}"));
    match door().and_then(|door| folder_acts(door.as_ref(), &folders_going(shared), &action, &path, &to, with)) {
        Ok(true) => finish_crossed(&folders_going(shared), &[&path, &to], &|folder| going(qt, shared, folder)),
        Ok(false) => {}
        Err(e) => return words(&e),
    }
    let undo = match door().and_then(|door| folder_act(door.as_ref(), &action, &path, &to, with)) {
        Ok(Some(undo)) => undo,
        Ok(None) => return String::new(),
        Err(e) => return words(&e),
    };
    let leaf = |p: &str| p.rsplit('/').next().unwrap_or(p).to_string();
    let parent = |p: &str| p.rsplit_once('/').map_or(String::new(), |(parent, _)| parent.to_string());
    let said = match &undo {
        FolderUndo::Unmake(made) => say("tree-folder-made", &[("name", leaf(made))]),
        FolderUndo::MoveBack(moved) if parent(&moved.from) == parent(&moved.to) => say("tree-folder-renamed", &[("from", leaf(&moved.from)), ("to", leaf(&moved.to))]),
        FolderUndo::MoveBack(moved) => say("tree-folder-moved", &[("name", leaf(&moved.from))]),
        FolderUndo::Remake(_) | FolderUndo::Waiting { .. } => say("tree-folder-deleted", &[("name", leaf(&path))]),
    };
    let later = match &undo {
        FolderUndo::Waiting { path, ids } => Some((path.clone(), ids.clone())),
        _ => None,
    };
    let put_back = move |qt: &QtThread, shared: &Arc<Shared>| {
        finish_crossed(&folders_going(shared), &undo.folders(), &|folder| going(qt, shared, folder));
        let back = door().and_then(|door| folder_undo(door.as_ref(), &undo)).err().map(|e| words(&e)).unwrap_or_default();
        // The page read again once an Undo put something back.
        let _ = qt.queue(|mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(r#"{"kind":"bookmark","id":""}"#)));
        back
    };
    match later {
        Some((path, ids)) => crate::mail::offer_back_then(qt, shared, said, format!("{FOLDER_GOING}{path}"), put_back, move |_| folder_gone(&path, &ids)),
        None => crate::mail::offer_back(qt, shared, said, put_back),
    }
    String::new()
}

/// A browser's bookmarks file (`file`, a path or a file:// address) read into
/// the bookmarks, said in the status line with Undo when it added some
/// (`browser::take_back`), else on the page. "" or the page's line. The
/// removals that wait and that the file crosses are finished first
/// (`import_crosses`).
fn import_undone_by(qt: &QtThread, shared: &Arc<Shared>, args: &Value) -> String {
    let file = crate::backend::local_path(args["file"].as_str().unwrap_or_default());
    let read = bookmarks::browser::text_of(&file).and_then(|text| {
        let door = door()?;
        for hides in import_crosses(&crate::mail::hidden_later(shared), &bookmarks::list(door.as_ref())?.bookmarks, &text) {
            crate::mail::finish_hiding(qt, shared, &hides);
        }
        bookmarks::browser::import(door.as_ref(), &text)
    });
    let done = match read {
        Ok(done) => done,
        Err(e) => return words(&e),
    };
    let said = done.said(tr());
    if done.added.is_empty() && done.folders.is_empty() {
        return said;
    }
    crate::mail::offer_back(qt, shared, said, move |qt, _| {
        let back = door().and_then(|door| bookmarks::browser::take_back(door.as_ref(), &done)).err().map(|e| words(&e)).unwrap_or_default();
        let _ = qt.queue(|mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(r#"{"kind":"bookmark","id":""}"#)));
        back
    });
    String::new()
}

/// What a folder whose removal waits is left out of the list by (`mail::hidden_later`),
/// before its path: under the bookmarks' own type, so that the page is read again once it is gone.
const FOLDER_GOING: &str = "sioul:bookmark/folder/";

/// The folders whose removal waits for its Undo's seconds.
fn folders_going(shared: &Shared) -> Vec<String> {
    crate::mail::hidden_later(shared).iter().filter_map(|address| address.strip_prefix(FOLDER_GOING)).map(str::to_string).collect()
}

/// An act on a folder that is one whose removal waits (`going`), holds it or
/// lies in it finishes that removal first (`finish`), its Undo gone: what
/// waits is known by its path alone, and once the folder is renamed, or made
/// again, the removal would miss what it was asked for, or take what is new.
fn finish_crossed(going: &[String], paths: &[&str], finish: &dyn Fn(&str)) {
    let paths: Vec<String> = paths.iter().map(|path| bookmarks::clean_folder(path)).filter(|path| !path.is_empty()).collect();
    for folder in going.iter().filter(|folder| paths.iter().any(|path| bookmarks::under(folder, path) || bookmarks::under(path, folder))) {
        finish(folder);
    }
}

/// Whether an act on a folder will do something, so that the removals it
/// crosses are finished first: refused, or a folder made that is there
/// already (but one whose removal waits, or one in it), it does nothing, and
/// what waits keeps its Undo.
fn folder_acts(door: &dyn Door, going: &[String], action: &str, path: &str, to: &str, with: bool) -> Result<bool, Error> {
    let (path, to) = (bookmarks::clean_folder(path), bookmarks::clean_folder(to));
    let gone = |folder: &str| going.iter().any(|waits| bookmarks::under(folder, waits));
    Ok(match action {
        "add" => !path.is_empty() && (gone(&path) || !bookmarks::list(door)?.folders.contains(&path)),
        "rename" => !path.is_empty() && !to.is_empty() && !bookmarks::under(&to, &path),
        // Refused while it holds a bookmark that stays.
        "remove" => with || !bookmarks::list(door)?.bookmarks.iter().any(|mark| bookmarks::under(&mark.folder, &path) && !gone(&mark.folder)),
        _ => false,
    })
}

/// The removals that wait (`hidden`, `mail::hidden_later`) and that a
/// browser's file crosses: a folder it puts something in, a bookmark it
/// holds in the same folder. Not finished before the file is read, they would
/// take what it brings: a bookmark still there is « already here » to it, and
/// its removal then goes on.
fn import_crosses(hidden: &std::collections::BTreeSet<String>, listed: &[bookmarks::Bookmark], html: &str) -> Vec<String> {
    let (links, folders) = bookmarks::browser::places(html);
    let brought = |mark: &bookmarks::Bookmark| mark.address.clone().is_some_and(|address| links.contains(&(address, mark.folder.clone())));
    let into = |waits: &str| folders.iter().chain(links.iter().map(|(_, folder)| folder)).any(|folder| bookmarks::under(folder, waits));
    hidden
        .iter()
        .filter(|hides| match hides.strip_prefix(FOLDER_GOING) {
            Some(folder) => into(folder),
            None => listed.iter().any(|mark| mark.uri() == **hides && brought(mark)),
        })
        .cloned()
        .collect()
}

/// A folder removed for good with the bookmarks it held when it was asked (`ids`), once its
/// Undo's seconds are past: each as `remove_later` removes one, but those moved elsewhere
/// meanwhile; then the folder, which stays when a bookmark came into it since. What went wrong
/// in words, else none. I/O: the sealed store, off the window's thread (the Undo's timer).
fn folder_gone(path: &str, ids: &[String]) -> Option<String> {
    let door = match door() {
        Ok(door) => door,
        Err(e) => return Some(words(&e)),
    };
    folder_removed(door.as_ref(), path, ids, &|id| remove_later(id))
}

fn folder_removed(door: &dyn Door, path: &str, ids: &[String], remove: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let listed = match bookmarks::list(door) {
        Ok(listed) => listed.bookmarks,
        Err(e) => return Some(words(&e)),
    };
    // Each one tried, whatever became of the one before; the first problem said.
    let problems: Vec<String> = listed.iter().filter(|mark| ids.contains(&mark.id) && bookmarks::under(&mark.folder, path)).filter_map(|mark| remove(&mark.id)).collect();
    let problem = problems.into_iter().next();
    match bookmarks::remove_folder(door, path, false) {
        // A bookmark in it still (one that came since, or could not be removed): the folder stays.
        Ok(_) | Err(Error::Refused(_)) => problem,
        Err(e) => problem.or_else(|| Some(words(&e))),
    }
}

/// What puts a folder act of the Bookmarks page back (`folder_act`).
#[derive(Debug, Clone, PartialEq)]
enum FolderUndo {
    /// A folder made: taken out again while it holds no bookmark.
    Unmake(String),
    /// A folder renamed or moved: what it took goes back, exactly
    /// (`bookmarks::rename_folder_back`); merged into a folder that was
    /// there, that folder keeps its own.
    MoveBack(bookmarks::FolderMoved),
    /// A folder taken out holding no bookmark: made again, with the folders that were inside it.
    Remake(Vec<String>),
    /// A folder taken out with its bookmarks: nothing is taken yet, it leaves the list with
    /// what it held then (`ids`) while Undo's seconds run (`folder_gone`).
    Waiting { path: String, ids: Vec<String> },
}

impl FolderUndo {
    /// The folders that putting the act back touches; none for a removal that waits, which takes nothing.
    fn folders(&self) -> Vec<&str> {
        match self {
            FolderUndo::Unmake(made) => vec![made],
            FolderUndo::MoveBack(moved) => vec![&moved.from, &moved.to],
            FolderUndo::Remake(below) => below.iter().map(String::as_str).collect(),
            FolderUndo::Waiting { .. } => Vec::new(),
        }
    }
}

/// A folder made, renamed or moved, or taken out on `door`, and what puts
/// it back: none for a folder made that was there already (nothing made).
/// One taken out with its bookmarks (asked first) is only named, and goes
/// once Undo's seconds are past (`folder_gone`), as one bookmark does.
fn folder_act(door: &dyn Door, action: &str, path: &str, to: &str, with: bool) -> Result<Option<FolderUndo>, Error> {
    let path = bookmarks::clean_folder(path);
    let inside = |f: &str| f == path || f.starts_with(&format!("{path}/"));
    match action {
        "add" => {
            let there = bookmarks::list(door)?.folders;
            let made = bookmarks::add_folder(door, &path)?;
            Ok((!there.contains(&made)).then_some(FolderUndo::Unmake(made)))
        }
        "rename" => bookmarks::rename_folder(door, &path, to).map(|moved| Some(FolderUndo::MoveBack(moved))),
        "remove" => {
            let listed = bookmarks::list(door)?;
            let ids: Vec<String> = listed.bookmarks.iter().filter(|b| inside(&b.folder)).map(|b| b.id.clone()).collect();
            if !ids.is_empty() && with {
                return Ok(Some(FolderUndo::Waiting { path, ids }));
            }
            let below: Vec<String> = listed.folders.into_iter().filter(|f| inside(f)).collect();
            bookmarks::remove_folder(door, &path, with)?;
            Ok(Some(FolderUndo::Remake(below)))
        }
        _ => Err(Error::Refused("an action")),
    }
}

/// A folder act put back on `door` (`FolderUndo`): a folder made and holding
/// a bookmark since stays (refused, said); the folders made again each,
/// the first problem said.
fn folder_undo(door: &dyn Door, undo: &FolderUndo) -> Result<(), Error> {
    match undo {
        FolderUndo::Unmake(made) => bookmarks::remove_folder(door, made, false).map(|_| ()),
        FolderUndo::MoveBack(moved) => bookmarks::rename_folder_back(door, moved),
        FolderUndo::Remake(below) => below.iter().map(|f| bookmarks::add_folder(door, f).map(|_| ())).fold(Ok(()), |first, made| first.and(made)),
        // Never taken: the list shows it again as it is read.
        FolderUndo::Waiting { .. } => Ok(()),
    }
}

/// A folder made, renamed, removed (with its bookmarks when `with`). "" or what went wrong.
pub(crate) fn folder(action: &str, path: &str, to: &str, with: bool) -> String {
    let outcome = door().and_then(|door| match action {
        "add" => bookmarks::add_folder(door.as_ref(), path).map(|_| ()),
        "rename" => bookmarks::rename_folder(door.as_ref(), path, to).map(|_| ()),
        "remove" => bookmarks::remove_folder(door.as_ref(), path, with).map(|_| ()),
        _ => Err(Error::Refused("an action")),
    });
    outcome.err().map(|e| words(&e)).unwrap_or_default()
}

/// While a whole website is captured from `start`, why the view may not go
/// to `address` ("" when it may): an address `capture::site_refusal` refuses
/// (not the web's, or a private one), or another host than the capture's
/// (`capture::site_host`). The view rejects such a main-frame navigation
/// before the browser sends it (BookmarkView.qml, `onNavigationRequested`):
/// a page of the site answering with a redirect to the local network, or a
/// script setting `location`, never reaches it with the signed-in profile
/// (review of 8 December 2026, S-C2). A name that resolves to a private
/// address is not caught here (no network asked).
pub(crate) fn navigation_refused(start: &str, address: &str) -> &'static str {
    if let Some(why) = capture::site_refusal(address) {
        return why;
    }
    if capture::site_host(address) != capture::site_host(start) {
        return "another site than the one captured";
    }
    ""
}

/// The folder the web view saves each page into, made yours alone: Chromium writes it by its path.
pub(crate) fn hold() -> String {
    let folder = sioul_core::config::cache_dir().join("captures");
    let mut builder = crate::files::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    let _ = builder.create(&folder);
    folder.to_string_lossy().to_string()
}

/// A page archive the bar no longer waits for (saved after Stop, or a save
/// that failed) removed at once: the whole page, in clear in the cache, never
/// left there (review of the bookmarks, S5). Only a file of the held folder.
pub(crate) fn drop_held(path: &str) {
    let held = std::path::Path::new(path);
    if held.parent().is_some_and(|p| p == std::path::Path::new(&hold())) {
        let _ = crate::files::remove_file(held);
    }
}

/// The held folder emptied of earlier saves (one capture at a time per
/// window: none of them is waited for), so that a page saved before Sioul
/// ended, or one a stop left, never stays in clear.
fn empty_held() {
    use crate::files::Probe;
    let folder = std::path::PathBuf::from(hold());
    for entry in crate::files::read_dir(&folder).into_iter().flatten().filter_map(Result::ok) {
        let path = entry.path();
        if path.present_file() {
            let _ = crate::files::remove_file(&path);
        }
    }
}

/// A capture started: `how` "page" or "follow"; its run's key, or what went wrong. JSON {run, problem, signed, site}.
pub(crate) fn start(bookmark: &str, how: &str, address: &str) -> String {
    empty_held();
    let how = match how {
        "follow" => capture::How::Follow,
        "site" => capture::How::Site,
        _ => capture::How::Page,
    };
    // A whole website: from the web only (in the person's own view, signed in where a pinned site is).
    if how == capture::How::Site
        && let Some(why) = capture::site_refusal(address)
    {
        return json(&json!({ "run": "", "problem": words(&Error::Refused(why)) }));
    }
    let sites = sioul_core::sites::sites(&load_config());
    let session = capture::session_of(&sites, address);
    let site = session.as_deref().and_then(|id| sites.iter().find(|s| s.id == id)).map(|s| s.name.clone()).unwrap_or_default();
    let engine = format!("Qt WebEngine {}", option_env!("QT_VERSION").unwrap_or("6"));
    match door().and_then(|door| capture::Run::start(door, bookmark, how, session.clone(), &engine)) {
        Ok(mut run) => {
            // Its device not written: it is offered again an hour after its last page, as another device's.
            let _ = run.made_on(&crate::supplies::device());
            let key = format!("{bookmark}/{}", run.record().id);
            RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(key.clone(), run);
            json(&json!({ "run": key, "problem": "", "signed": session.is_some(), "site": site }))
        }
        Err(e) => json(&json!({ "run": "", "problem": words(&e) })),
    }
}

/// Whether this window runs the capture `key` now.
fn runs(key: &str) -> bool {
    RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|runs| runs.contains_key(key))
}

/// The bookmark's last capture when it stopped before its end (`Record::can_go_on`), which the bar
/// offers to go on with: JSON {capture, page: the next one's number}; "{}" when there is none.
pub(crate) fn left(bookmark: &str) -> String {
    let last = door().ok().and_then(|door| capture::find(door.as_ref(), bookmark, "last").ok()).map(|found| found.record);
    match last.filter(|record| record.can_go_on(&crate::supplies::device()) && !runs(&format!("{bookmark}/{}", record.id))) {
        Some(record) => json(&json!({ "capture": record.id, "page": record.pages.len() + 1 })),
        None => "{}".to_string(),
    }
}

/// A capture taken up again where it stopped (`capture::Run::resume`). JSON {run, problem, how,
/// pages, next, address: its first page's}, or its end as `page_saved` says it when no page is left.
///
/// Refused because a file of its next page does not read, it says so (`again`): the bar then offers
/// to take that page again, which the person alone asks (`again` here).
pub(crate) fn resume(bookmark: &str, id: &str, again: bool) -> String {
    empty_held();
    let key = format!("{bookmark}/{id}");
    let outcome = door().and_then(|door| {
        let first = capture::find(door.as_ref(), bookmark, id)?.record.pages.first().map(|p| p.address.clone()).unwrap_or_default();
        if runs(&key) {
            return Err(Error::Refused("a capture under way"));
        }
        let session = capture::session_of(&sioul_core::sites::sites(&load_config()), &first);
        let take = if again { capture::Run::take_again } else { capture::Run::resume };
        take(door, bookmark, id, session, &crate::supplies::device()).map(|(run, next)| (run, next, first))
    });
    match outcome {
        Ok((run, None, _)) => json(&ended(run.record())),
        Ok((run, Some(next), first)) => {
            let how = if run.record().how == capture::How::Site { "site" } else { "follow" };
            let pages = run.record().pages.len();
            RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(key.clone(), run);
            json(&json!({ "run": key, "problem": "", "how": how, "pages": pages, "next": next, "address": first }))
        }
        Err(e) => json(&json!({ "run": "", "problem": words(&e), "again": matches!(e, Error::Refused(capture::NEXT_UNREADABLE)) })),
    }
}

fn with_run<T>(key: &str, work: impl FnOnce(&mut capture::Run) -> T) -> Option<T> {
    let mut runs = RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    runs.get_or_insert_with(HashMap::new).get_mut(key).map(work)
}

fn ended(record: &capture::Record) -> Value {
    let mut view = capture_view(record);
    view["step"] = json!("ended");
    view["capture"] = json!(record.id);
    view
}

/// The page saved at `path` (the held folder's) given to the run, then
/// removed. JSON {step: saved|challenge|unchanged|limit|ended|error, page, next, …}.
pub(crate) fn page_saved(key: &str, path: &str, shown: &str) -> String {
    let held = std::path::Path::new(path);
    let inside = held.parent().is_some_and(|p| p == std::path::Path::new(&hold()));
    let bytes = if inside { crate::files::read(held).ok() } else { None };
    if inside {
        let _ = crate::files::remove_file(held);
    }
    let Some(bytes) = bytes else { return json(&json!({ "step": "error", "problem": tr().text("bookmarks-capture-not-saved", None) })) };
    stepped(key, with_run(key, |run| run.page(&bytes, shown)))
}

/// A whole website's page skipped (its load failed twice): the next, or the end. JSON as `page_saved`.
pub(crate) fn skipped(key: &str) -> String {
    stepped(key, with_run(key, capture::Run::skip))
}

/// What a run said of a page, for the bar. JSON.
fn stepped(key: &str, outcome: Option<Result<capture::Step, Error>>) -> String {
    let answer = match outcome {
        None => json!({ "step": "error", "problem": tr().text("bookmarks-capture-gone", None) }),
        Some(Err(e)) => json!({ "step": "error", "problem": words(&e) }),
        Some(Ok(capture::Step::Saved { page, next })) => json!({ "step": "saved", "page": page, "next": next }),
        Some(Ok(capture::Step::Challenge)) => json!({ "step": "challenge" }),
        Some(Ok(capture::Step::Elsewhere)) => json!({ "step": "elsewhere" }),
        Some(Ok(capture::Step::Unchanged)) => json!({ "step": "unchanged" }),
        Some(Ok(capture::Step::Limit { pages })) => json!({ "step": "limit", "page": pages }),
        Some(Ok(capture::Step::Ended(record))) => {
            forget(key);
            ended(&record)
        }
    };
    json(&answer)
}

fn forget(key: &str) {
    if let Some(runs) = RUNS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_mut() {
        runs.remove(key);
    }
}

/// "Go on for 200 more": the next page's address ("" when there is none).
pub(crate) fn go_on(key: &str) -> String {
    with_run(key, capture::Run::go_on).flatten().unwrap_or_default()
}

/// The capture ended by the window (`by`: stop, limit, error, closed): what it kept. JSON as `page_saved`'s end.
pub(crate) fn end(key: &str, by: &str) -> String {
    let by = capture::EndedBy::parse(by).unwrap_or(capture::EndedBy::Closed);
    let outcome = with_run(key, |run| run.finish(by));
    forget(key);
    match outcome {
        Some(Ok(record)) => json(&ended(&record)),
        Some(Err(e)) => json(&json!({ "step": "error", "problem": words(&e) })),
        None => json(&json!({ "step": "error", "problem": tr().text("bookmarks-capture-gone", None) })),
    }
}

/// A capture's switch, keep, or removal (`what`: agents-open, agents-closed, keep, let-go, remove). "" or what went wrong.
pub(crate) fn capture_set(bookmark: &str, id: &str, what: &str) -> String {
    let outcome = door().and_then(|door| match what {
        "agents-open" => capture::set_agents(door.as_ref(), bookmark, id, true).map(|_| ()),
        "agents-closed" => capture::set_agents(door.as_ref(), bookmark, id, false).map(|_| ()),
        "keep" => capture::set_keep(door.as_ref(), bookmark, id, true).map(|_| ()),
        "let-go" => capture::set_keep(door.as_ref(), bookmark, id, false).map(|_| ()),
        "remove" => {
            // One under way ends there: it writes nothing more.
            forget(&format!("{bookmark}/{id}"));
            capture::remove(door.as_ref(), bookmark, id)
        }
        _ => Err(Error::Refused("an action")),
    });
    outcome.err().map(|e| words(&e)).unwrap_or_default()
}

/// A capture's text, every page, for Sioul's reader. JSON {text, problem}.
pub(crate) fn capture_text(bookmark: &str, id: &str) -> String {
    let outcome = door().and_then(|door| {
        let found = capture::find(door.as_ref(), bookmark, id)?;
        let mut text = String::new();
        for n in 1..=found.record.pages.len() {
            text.push_str(&capture::page_text(door.as_ref(), &found, n)?);
            text.push('\n');
        }
        Ok(text)
    });
    match outcome {
        Ok(text) => json(&json!({ "text": text, "problem": "" })),
        Err(e) => json(&json!({ "text": "", "problem": words(&e) })),
    }
}

/// A bookmark's file in clear for the desktop's own application, as a paper's
/// (`storegate::openable_bytes`). JSON {url, problem}.
fn file_open(id: &str) -> String {
    let outcome = door().and_then(|door| {
        let name = bookmarks::get(door.as_ref(), id)?.file.ok_or(Error::NotFound)?;
        let bytes = door.read(&bookmarks::file_path(id))?.ok_or(Error::NotFound)?;
        Ok(crate::storegate::openable_bytes(id, &name, &bytes.bytes))
    });
    match outcome {
        Ok(Some(copy)) => json(&json!({ "url": crate::backend::file_url(&copy), "problem": "" })),
        Ok(None) => json(&json!({ "url": "", "problem": tr().text("bookmarks-file-not-copied", None) })),
        Err(e) => json(&json!({ "url": "", "problem": words(&e) })),
    }
}

/// Every bookmark written in clear into `folder` (a path or a file:// address). JSON {line, problem}.
pub(crate) fn export(folder: &str) -> String {
    let folder = crate::backend::local_path(folder);
    match door().and_then(|door| bookmarks::export(door.as_ref(), &folder)) {
        Ok(done) => json(&json!({ "line": say("bookmarks-exported", &[("n", done.bookmarks.to_string()), ("files", done.files.to_string()), ("folder", folder.display().to_string())]), "problem": "" })),
        Err(e) => json(&json!({ "line": "", "problem": words(&e) })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every act of the three folder trees on a folder offers its Undo in
    /// the status line (the owner's decision of 28 December 2026, never
    /// « the inverse act undoes »): notes made, renamed, moved, deleted;
    /// letters' folders made, moved, deleted; bookmarks' folders made,
    /// renamed or moved, removed.
    #[test]
    fn every_folder_act_offers_its_undo() {
        let body = |source: &str, function: &str| -> String { source.split(function).nth(1).unwrap_or_else(|| panic!("{function}")).split("\n}\n").next().unwrap().to_string() };
        let (work, letters, bookmarks) = (include_str!("work.rs"), include_str!("letters.rs"), include_str!("bookmarks.rs"));
        for (source, function) in [
            (work, "pub(crate) fn make_folder("),
            (work, "pub(crate) fn rename_folder("),
            (work, "pub(crate) fn move_in_notes("),
            (work, "pub(crate) fn remove_folder("),
            (letters, "pub(crate) fn new_folder("),
            (letters, "pub(crate) fn move_folder("),
            (letters, "pub(crate) fn delete_folder("),
            (bookmarks, "fn folder_undone_by("),
        ] {
            assert!(body(source, function).contains("offer_back("), "{function} offers no Undo");
        }
        assert!(body(bookmarks, "fn work(").contains("folder_undone_by(&qt, &shared, &args)"), "the page's folder acts go through it");
    }

    /// Each act of the Bookmarks page's tree on a folder, then its Undo, on
    /// a door in memory: a folder made is taken out again, kept once a
    /// bookmark is in it, and a folder that was there has none; one renamed
    /// onto a folder there (a merge) gives back only what it brought; one
    /// moved goes back; one taken out empty is made again with the folders
    /// inside it; one taken out with its bookmarks waits for Undo's seconds,
    /// then goes with what it held, never with what came or left meanwhile.
    #[test]
    fn a_folder_of_bookmarks_act_is_undone() {
        let door = sioul_core::clients::door::Memory::new();
        let mark = |name: &str, folder: &str| bookmarks::add(&door, New { address: Some(format!("https://{name}.example.org/")), folder: folder.into(), ..New::default() }).unwrap().id;
        let folder_of = |id: &str| bookmarks::get(&door, id).unwrap().folder;
        let folders = || bookmarks::list(&door).unwrap().folders;
        let own: Vec<String> = (0..3).map(|n| mark(&format!("own{n}"), "Banque")).collect();
        let theirs: Vec<String> = (0..5).map(|n| mark(&format!("theirs{n}"), "Bank")).collect();
        let before = folders();
        // Renamed onto « Bank », there already: merged; its Undo takes back its own three alone.
        let undo = folder_act(&door, "rename", "Banque", "Bank", false).unwrap().expect("its Undo");
        assert!(own.iter().chain(&theirs).all(|id| folder_of(id) == "Bank"));
        folder_undo(&door, &undo).unwrap();
        assert!(own.iter().all(|id| folder_of(id) == "Banque"), "its own back");
        assert!(theirs.iter().all(|id| folder_of(id) == "Bank"), "the other's stay");
        assert_eq!(folders(), before);
        // Moved into another folder, then back.
        bookmarks::add_folder(&door, "Archive").unwrap();
        let before = folders();
        let undo = folder_act(&door, "rename", "/Banque/", "Archive/Banque", false).unwrap().expect("its Undo");
        assert_eq!(folder_of(&own[0]), "Archive/Banque");
        folder_undo(&door, &undo).unwrap();
        assert_eq!((folder_of(&own[0]), folders()), ("Banque".to_string(), before));
        // Made, then taken out again; made, a bookmark put in it: too late, it stays; there already: none.
        let undo = folder_act(&door, "add", "Taxes", "", false).unwrap().expect("its Undo");
        assert_eq!(undo, FolderUndo::Unmake("Taxes".into()));
        folder_undo(&door, &undo).unwrap();
        assert!(!folders().contains(&"Taxes".to_string()));
        let undo = folder_act(&door, "add", "Taxes", "", false).unwrap().expect("its Undo");
        let tax = mark("tax", "Taxes");
        assert!(folder_undo(&door, &undo).is_err(), "a bookmark in it: too late");
        assert_eq!(folder_of(&tax), "Taxes");
        assert_eq!(folder_act(&door, "add", "Bank", "", false).unwrap(), None, "there already: nothing made");
        // Taken out empty, then made again with the folder inside it.
        bookmarks::add_folder(&door, "Empty/Inner").unwrap();
        let before = folders();
        let undo = folder_act(&door, "remove", "Empty", "", false).unwrap().expect("its Undo");
        assert!(!folders().iter().any(|f| f.starts_with("Empty")));
        folder_undo(&door, &undo).unwrap();
        assert_eq!(folders(), before);
        // Taken out with its bookmarks (asked first): nothing gone yet, its Undo leaves all as it was.
        let moved = mark("moved", "Taxes/2025");
        let before = folders();
        let undo = folder_act(&door, "remove", "Taxes", "", true).unwrap().expect("its Undo");
        let FolderUndo::Waiting { path, ids } = undo.clone() else { panic!("{undo:?}") };
        assert_eq!((path.as_str(), ids.len()), ("Taxes", 2));
        folder_undo(&door, &undo).unwrap();
        assert_eq!((folder_of(&tax).as_str(), folders()), ("Taxes", before));
        // Undo's seconds past: gone, but the one moved out meanwhile; one that came since keeps the folder.
        let take = |id: &str| bookmarks::remove(&door, id).err().map(|e| e.to_string());
        bookmarks::change(&door, &moved, Edit { folder: Some("Archive".into()), ..Edit::default() }).unwrap();
        let since = mark("since", "Taxes");
        assert_eq!(folder_removed(&door, "Taxes", &ids, &take), None);
        assert!(bookmarks::get(&door, &tax).is_err());
        assert_eq!((folder_of(&moved).as_str(), folder_of(&since).as_str()), ("Archive", "Taxes"));
        assert_eq!(folder_removed(&door, "Taxes", &[since], &take), None);
        assert!(!folders().iter().any(|f| f.starts_with("Taxes")));
        // Refused (a bookmark in it, not asked): nothing done.
        assert!(folder_act(&door, "remove", "Bank", "", false).is_err());
        assert!(theirs.iter().all(|id| folder_of(id) == "Bank"));
    }

    /// A folder whose removal waits, then an act on it, on the folder that
    /// holds it or in it: that removal is finished first. Its bookmarks go
    /// with it, never kept under another name while the line said it was
    /// deleted; a new folder of the same name keeps what is put in it. An act
    /// elsewhere leaves the removal waiting, with its Undo.
    #[test]
    fn a_folder_act_finishes_the_removal_it_crosses() {
        let door = sioul_core::clients::door::Memory::new();
        let mark = |name: &str, folder: &str| bookmarks::add(&door, New { address: Some(format!("https://{name}.example.org/")), folder: folder.into(), ..New::default() }).unwrap().id;
        let take = |id: &str| bookmarks::remove(&door, id).err().map(|e| e.to_string());
        let removal = |folder: &str| {
            let Some(FolderUndo::Waiting { path, ids }) = folder_act(&door, "remove", folder, "", true).unwrap() else { panic!("{folder}: nothing waits") };
            (path, ids)
        };
        let act = |waits: &(String, Vec<String>), action: &str, path: &str, to: &str| {
            let done = std::cell::Cell::new(false);
            if folder_acts(&door, std::slice::from_ref(&waits.0), action, path, to, false).unwrap() {
                finish_crossed(std::slice::from_ref(&waits.0), &[path, to], &|folder| {
                    assert_eq!(folder_removed(&door, folder, &waits.1, &take), None);
                    done.set(true);
                });
            }
            (done.get(), folder_act(&door, action, path, to, false).unwrap_or_default())
        };
        // The folder above renamed.
        let (inside, beside) = (mark("inside", "P/A"), mark("beside", "P"));
        let waits = removal("P/A");
        // What is refused, or does nothing, takes nothing: a name that is none, a place inside
        // itself, a folder there already, one that holds a bookmark which stays.
        for (action, path, to) in [("rename", "P", "P/X"), ("rename", "P", " / "), ("add", "P", ""), ("add", "", ""), ("remove", "P", "")] {
            assert_eq!(act(&waits, action, path, to), (false, None), "{action} {path} {to}");
            assert!(bookmarks::get(&door, &inside).is_ok(), "{action} {path} {to}: its removal waits still");
        }
        assert!(act(&waits, "rename", "P", "Q").0);
        assert!(bookmarks::get(&door, &inside).is_err(), "gone, as said");
        assert_eq!(bookmarks::get(&door, &beside).unwrap().folder, "Q");
        assert!(!bookmarks::list(&door).unwrap().folders.contains(&"Q/A".to_string()));
        // Made again under the same name: the new one stays with what it holds.
        let old = mark("old", "Taxes");
        let waits = removal("Taxes");
        let (finished, undo) = act(&waits, "add", "Taxes", "");
        assert!(finished && undo == Some(FolderUndo::Unmake("Taxes".into())), "made anew");
        let new = mark("new", "Taxes");
        assert!(bookmarks::get(&door, &old).is_err() && bookmarks::get(&door, &new).is_ok());
        // Another moved into it; and an act elsewhere, « Taxes 2025 » being no folder of « Taxes ».
        let waits = removal("Taxes");
        assert!(act(&waits, "rename", "Q", "Taxes/Q").0);
        assert_eq!(bookmarks::get(&door, &beside).unwrap().folder, "Taxes/Q");
        let kept = mark("kept", "Rent");
        let waits = removal("Rent");
        assert!(!act(&waits, "add", "Rent 2025", "").0);
        assert!(bookmarks::get(&door, &kept).is_ok(), "waits still");
        // The page's acts and their Undo both go through it.
        let source = include_str!("bookmarks.rs");
        let body = source.split("fn folder_undone_by(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert_eq!(body.matches("finish_crossed(&folders_going(shared)").count(), 2);
    }

    /// A browser's file that holds a bookmark whose removal waits, alone or
    /// with its folder: that removal is finished first, and the file brings
    /// it again. Read before, it would be « already here », then go.
    #[test]
    fn an_import_finishes_the_removals_it_crosses() {
        let door = sioul_core::clients::door::Memory::new();
        let mark = |name: &str, folder: &str| bookmarks::add(&door, New { address: Some(format!("https://{name}.example.org/")), folder: folder.into(), ..New::default() }).unwrap();
        let (tax, alone, other) = (mark("tax", "Taxes"), mark("alone", ""), mark("other", "Rent"));
        let html = "<!DOCTYPE NETSCAPE-Bookmark-file-1><DL><p><DT><A HREF=\"https://alone.example.org/\">Alone</A><DT><H3>Taxes</H3><DL><p><DT><A HREF=\"https://tax.example.org/\">Tax</A></DL><p></DL><p>";
        let hidden: std::collections::BTreeSet<String> = [format!("{FOLDER_GOING}Taxes"), format!("{FOLDER_GOING}Rent"), alone.uri(), other.uri(), "sioul:note/1".into()].into();
        let crossed = import_crosses(&hidden, &bookmarks::list(&door).unwrap().bookmarks, html);
        assert_eq!(crossed.iter().cloned().collect::<std::collections::BTreeSet<_>>(), [format!("{FOLDER_GOING}Taxes"), alone.uri()].into());
        // Those two finished, then the file read: both are there, and stay.
        let take = |id: &str| bookmarks::remove(&door, id).err().map(|e| e.to_string());
        assert_eq!(folder_removed(&door, "Taxes", std::slice::from_ref(&tax.id), &take), None);
        assert_eq!(take(&alone.id), None);
        assert_eq!(bookmarks::browser::import(&door, html).unwrap().added.len(), 2);
        // The page's import goes through it, before it reads the file.
        let source = include_str!("bookmarks.rs");
        let body = source.split("fn import_undone_by(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(body.find("import_crosses(").unwrap() < body.find("browser::import(").unwrap());
    }

    /// A bookmark's side card (card-unity step 12): a new one's address takes « https:// » when
    /// typed without it, one not the web's is refused in words; its title, folder, categories
    /// and note as the card held them; a field changed is that field alone, its title never
    /// emptied, its address never; what the card reads holds every field its table places.
    #[test]
    fn a_bookmark_s_card_makes_and_changes_it_field_by_field() {
        sioul_core::config::stand_ins_only();
        let new = new_of(&json!({ "address": "library.example.org/hours", "title": "", "folder": "Town", "categories": ["Library", "Hours"], "note": "Closed on Mondays" })).unwrap();
        assert_eq!((new.address.as_deref(), new.folder.as_str(), new.categories.clone(), new.note.as_str()), (Some("https://library.example.org/hours"), "Town", vec!["Library".to_string(), "Hours".to_string()], "Closed on Mondays"));
        assert_eq!(new_of(&json!({ "address": "file:///etc/passwd" })).err(), Some(tr().text("bookmarks-not-an-address", None)));
        assert!(new_of(&json!({ "address": "" })).is_err(), "no address");
        // A file chosen on the new card stands in for the address: kept whole, by its own name.
        let folder = sioul_core::config::cache_dir().join("bookmark-file-test");
        crate::files::create_dir_all(&folder).unwrap();
        let path = folder.join("Lease 2026.txt");
        crate::files::write(&path, b"The lease").unwrap();
        // Its path as the system's chooser gives it, made a path by `backend::local_path` (as on every system).
        let file = new_of(&json!({ "address": "", "file": path.display().to_string(), "title": "", "folder": "Home", "categories": [] })).unwrap();
        assert_eq!((file.address.clone(), file.folder.as_str()), (None, "Home"), "no address made up");
        let (name, bytes, text) = file.file.clone().expect("its file");
        assert_eq!((name.as_str(), bytes.as_slice(), text.as_str()), ("Lease 2026.txt", b"The lease".as_slice(), ""));
        assert!(new_of(&json!({ "address": "", "file": folder.join("gone.txt").display().to_string() })).is_err(), "a file that cannot be read: refused, nothing made");
        // A title typed once the file is held is its title (review 90 R90-1).
        let titled = new_of(&json!({ "file": path.display().to_string(), "title": "Lease, signed" })).unwrap();
        assert_eq!((titled.title.as_str(), titled.address.clone(), titled.file.is_some()), ("Lease, signed", None, true));
        // An address and a file both given: refused in words, neither dropped.
        assert_eq!(new_of(&json!({ "address": "library.example.org", "file": path.display().to_string(), "title": "" })).err(), Some(tr().text("bookmarks-address-or-file", None)));
        let title = edit_of("title", &json!("Hours")).unwrap();
        assert_eq!((title.title.as_deref(), title.folder.is_none(), title.note.is_none(), title.categories.is_none()), (Some("Hours"), true, true, true), "one field alone");
        assert!(edit_of("title", &json!("  ")).is_err(), "never emptied");
        assert_eq!(edit_of("categories", &json!(["A", "B"])).unwrap().categories, Some(vec!["A".to_string(), "B".to_string()]));
        assert_eq!(edit_of("folder", &json!("")).unwrap().folder.as_deref(), Some(""), "back to the whole list");
        assert!(edit_of("address", &json!("https://other.example.org")).is_err(), "another address is another bookmark");
        let mark = bookmarks::Bookmark { format: 1, id: "aaaaaaaaaaaaaaaa".into(), title: "Hours".into(), address: Some("https://library.example.org/hours".into()), file: None, folder: "Town".into(), categories: Vec::new(), note: "Closed".into(), links: Vec::new(), made: String::new(), changed: String::new(), other: Default::default() };
        let record = record_of(&mark, vec![json!({ "id": "c1" })], "");
        let sheet = sioul_core::sheets::sheet("bookmark").unwrap();
        for spot in sheet.spots.iter().filter(|s| !s.only_new) {
            assert!(record.get(spot.field).is_some(), "“{}” is read: {record}", spot.field);
            assert!(edit_of(spot.field, &record[spot.field]).is_ok(), "“{}” is written", spot.field);
        }
        assert_eq!((record["address"].as_str(), record["captures"][0]["id"].as_str()), (Some("https://library.example.org/hours"), Some("c1")));
    }

    /// A bookmark's Delete on its card holds nothing in memory and takes nothing out at once: its
    /// removal waits for « Annuler »'s seconds (`things::later_of` → `remove_later`), which first
    /// lets go a capture of it still running, then removes it; meanwhile its list leaves it out
    /// (`args_hiding` → `page`), and Undo has nothing to write back (review 51–53 R5153-10).
    #[test]
    fn a_bookmark_s_removal_waits_for_its_undo_s_seconds() {
        sioul_core::config::stand_ins_only();
        let kept = card_take("aaaaaaaaaaaaaaaa").unwrap();
        assert_eq!(kept, json!({ "id": "aaaaaaaaaaaaaaaa" }), "no file, no copy");
        assert_eq!(put_back(&kept).unwrap(), "aaaaaaaaaaaaaaaa");
        assert!(card_take(" ").is_err() && put_back(&json!({})).is_err());
        let hidden: std::collections::BTreeSet<String> = [bookmarks::uri("aaaaaaaaaaaaaaaa")].into();
        let args: Value = serde_json::from_str(&args_hiding("{}", &hidden)).unwrap();
        assert_eq!(hidden_of(&args), hidden);
        assert_eq!(hidden_of(&serde_json::from_str(&args_hiding("not json", &hidden)).unwrap()), hidden);
        let code = include_str!("bookmarks.rs").split("#[cfg(test)]").next().unwrap();
        let body = |function: &str| code.split(function).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        let page = body("pub(crate) fn page(");
        assert!(page.contains(".filter(|mark| !hidden.contains(&mark.uri()) && !gone(&mark.folder))"), "{page}");
        let later = body("pub(crate) fn remove_later(");
        assert!(later.find("runs.retain(").unwrap() < later.find("remove(id)").unwrap(), "its capture let go first: {later}");
        assert!(!code.contains("bookmarks::take(") && !code.contains("Taken::"), "nothing of it copied");
    }

    /// A whole website's view goes nowhere but its own host on the web
    /// (review S-C2): a redirect or a script to the local network, to
    /// another host or to a scheme not the web's is refused; the same host,
    /// with or without `www.`, goes.
    #[test]
    fn a_whole_website_s_view_stays_on_its_host() {
        let start = "https://www.example.org/docs/";
        assert_eq!(navigation_refused(start, "https://example.org/docs/page-2"), "");
        assert_eq!(navigation_refused(start, "https://www.example.org/about"), "");
        for elsewhere in ["http://192.168.1.1/admin", "http://127.0.0.1:8080/", "http://router.lan/", "http://localhost/", "file:///etc/passwd", "https://example.com/", "https://evil.example.net/"] {
            assert_ne!(navigation_refused(start, elsewhere), "", "{elsewhere}");
        }
    }
}
