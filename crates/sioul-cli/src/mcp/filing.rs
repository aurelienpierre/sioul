// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Papers and letters filed by an agent (docs/mcp.md, "Papers and letters"),
//! as the window files them, through the core's own code: a paper goes into
//! the wallet (`papers::Wallet`), its file copied into the papers' folder
//! under a free name (`Wallet::keep_file`); a letter goes into the letters
//! (`letters::Letters`), its scan read as the Letters page reads one (the
//! scan's text layer, else OCR) and filed under its state, the person's own
//! folder and its year (`Letters::file_into`). With `move`, the source is
//! taken away once its copy is whole. Ties are written as `link` writes
//! them. Each change is said in the window with Undo of the list it wrote.
//!
//! Consent holds as for every write (`access`): a paper or a letter goes
//! only where agents may write (its projects open; in none, while things
//! outside projects are open), never one that would be kept from agents
//! once written (someone of the household kept from agents, a health paper
//! of someone whose health is closed, a holder that names no one).

use super::access;
use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::write;
use crate::Session;
use jiff::civil::Date;
use serde_json::{Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::letters::{self, Letter, Letters, State};
use sioul_core::links::{self, Kind, Loaded};
use sioul_core::money::Money;
use sioul_core::papers::{self, Paper, Wallet};
use std::path::{Path, PathBuf};

/// The file an agent names, checked before anything reads it (review of
/// 12 December 2026, blockers 2 and 3): one regular file, given whole (`~/`
/// for the home folder), never a link, checked again once resolved; never
/// among Sioul's own folders nor in its sealed store, whatever the store's
/// door would answer (a sealed file is refused, never decrypted); never in
/// a hidden folder (`~/.ssh`, `~/.gnupg`, `~/.config`…); only in Downloads,
/// the Desktop, Documents, the notes folder (a note kept from agents
/// refused) or the letters' inbox; never a file that is already a paper's
/// or a letter's. `move` only for a file in Downloads or the letters'
/// inbox, and a scan in the inbox is always moved, so that the inbox does
/// not read it again. Returns the file, resolved.
fn source_file(s: &Session, args: &Args, consent: &sioul_core::consent::Consent, moving: bool) -> Result<Option<PathBuf>, String> {
    use sioul_core::config;
    use std::path::Component;
    let Some(text) = args.text("file")? else { return Ok(None) };
    let shown = crate::one_line(&text);
    let not_a_file = || format!("“{shown}” is not a file on this computer: give the whole path of one file, as /home/…/letter.pdf.");
    let refused = |why: &str| format!("“{shown}” is not filed for an agent: {why}");
    // The home folders: HOME, else Windows' own (USERPROFILE), which holds no HOME of its own.
    let homes: Vec<PathBuf> = ["HOME", "USERPROFILE"].into_iter().filter_map(std::env::var_os).filter(|h| !h.is_empty()).map(PathBuf::from).collect();
    let home = homes.first().cloned().ok_or("No home folder is known here.")?;
    let given = match text.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(&text),
    };
    if !given.is_absolute() {
        return Err(not_a_file());
    }
    // Sioul's own folders, as named and as resolved (a folder reached through a link).
    let own: Vec<PathBuf> = [config::config_dir(), config::data_dir(), config::state_dir(), config::cache_dir()].into_iter().flat_map(|d| [crate::files::canonicalize(&d).unwrap_or_else(|_| d.clone()), d]).collect();
    let among_own = |p: &Path| own.iter().any(|d| p.starts_with(d)) || crate::files::is_sealed(p) || crate::files::inside_sioul(p);
    let hidden = |p: &Path| p.components().any(|c| matches!(c, Component::Normal(n) if n.to_string_lossy().starts_with('.')));
    let regular = |p: &Path| crate::files::symlink_metadata(p).ok().map(|m| (m.file_type().is_symlink(), crate::files::Probe::present_file(p)));
    for (path, after) in [(given.clone(), false), (PathBuf::new(), true)] {
        let path = if after { crate::files::canonicalize(&given).map_err(|_| not_a_file())? } else { path };
        if among_own(&path) {
            return Err(refused("it is among Sioul's own files, which an agent never reads that way."));
        }
        if hidden(&path) {
            return Err(refused("it lies in a hidden folder."));
        }
        match regular(&path) {
            Some((true, _)) => return Err(refused("it is a link; give the file itself.")),
            Some((false, true)) => {}
            _ => return Err(not_a_file()),
        }
    }
    let real = crate::files::canonicalize(&given).map_err(|_| not_a_file())?;
    let resolved = |p: PathBuf| crate::files::canonicalize(&p).unwrap_or(p);
    // Downloads: the system's own, and the one under each home folder by its usual name.
    let downloads: Vec<PathBuf> = std::iter::once(config::downloads_dir()).chain(homes.iter().map(|h| h.join("Downloads"))).map(resolved).collect();
    let inboxes: Vec<PathBuf> = s.config.letters_inboxes().into_iter().map(resolved).collect();
    let notes = s.config.notes_root_path().map(resolved);
    let mut allowed = downloads.clone();
    allowed.push(resolved(sioul_core::storage::documents(notes.as_deref())));
    // The Desktop and Documents under each home folder by their usual names: where the system's
    // own (Windows' and macOS's known folders) are elsewhere, or a home said apart (the tests').
    for home in &homes {
        allowed.extend(["Desktop", "Documents"].map(|name| resolved(home.join(name))));
    }
    allowed.extend(inboxes.iter().cloned());
    allowed.extend(notes.iter().cloned());
    if !allowed.iter().any(|d| real.starts_with(d)) {
        return Err(refused("an agent files only what lies in Downloads, the Desktop, Documents, the notes folder or the letters' inbox."));
    }
    // A note kept from agents is not read through a letter or a paper.
    if let Some(rest) = notes.as_deref().and_then(|n| real.strip_prefix(n).ok())
        && !consent.allows_note(&rest.to_string_lossy().replace('\\', "/"))
    {
        return Err(access::kept("This file"));
    }
    // Already a paper's or a letter's: changed through update_paper or update_letter, never filed twice.
    if let Some(places) = s.config.places() {
        let wallet = Wallet::load_at(&places).unwrap_or_default();
        let letters = Letters::load_at(&places).unwrap_or_default();
        let papers = wallet.papers.iter().filter_map(|p| wallet.file_path(p));
        let scans = letters.list.iter().filter(|l| !l.file.is_empty()).map(|l| letters.file_path(l));
        if papers.chain(scans).map(resolved).any(|f| f == real) {
            return Err(refused("it is already a paper's or a letter's file; update_paper or update_letter change those."));
        }
    }
    let in_inbox = inboxes.iter().any(|i| real.starts_with(i));
    if moving && !(downloads.iter().any(|d| real.starts_with(d)) || in_inbox) {
        return Err(refused("move is only for a file in Downloads or the letters' inbox; without move, it is copied."));
    }
    if in_inbox && !moving {
        return Err(refused("a scan in the letters' inbox is filed with move: true, so that the inbox does not read it again."));
    }
    Ok(Some(real))
}

/// Whether two files hold the same bytes: a copy checked whole before its source goes.
fn same_bytes(a: &Path, b: &Path) -> bool {
    match (crate::files::read(a), crate::files::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// A day given, cleared ("" or "none"), or left as it is (absent).
fn day_change(args: &Args, name: &str) -> Result<Option<Option<Date>>, String> {
    match args.raw(name) {
        None => Ok(None),
        Some(Value::String(t)) if t.trim().is_empty() || t.trim() == "none" => Ok(Some(None)),
        Some(_) => Ok(Some(args.date(name)?)),
    }
}

/// The list's file as it is before a change, for the window's Undo.
fn before(path: &Path) -> (PathBuf, Option<String>) {
    (path.to_path_buf(), crate::files::read_to_string(path).ok())
}

fn undo_of(was: (PathBuf, Option<String>)) -> Vec<FileChange> {
    let change = FileChange::of(&was.0, was.1);
    if change.before == change.after { Vec::new() } else { vec![change] }
}

/// The projects (by id or address) and addresses given, checked as `link`
/// checks them, each once.
fn ties_of(args: &Args, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Vec<String>, String> {
    let mut ties: Vec<String> = args.list("projects")?.into_iter().map(|p| if p.contains(':') { p } else { links::project_uri(&p) }).collect();
    ties.extend(args.list("links")?);
    write::known_all(world, consent, &ties)
}

/// A paper's kind by its id; refused when Sioul knows no such kind.
fn paper_kind(args: &Args) -> Result<Option<papers::Kind>, String> {
    let Some(id) = args.text("kind")? else { return Ok(None) };
    let kind = papers::Kind::of(&id);
    if kind.id() != id {
        let all: Vec<&str> = papers::Kind::ALL.iter().map(|k| k.id()).collect();
        return Err(format!("“kind” is one of {}; not “{}”.", all.join(", "), crate::one_line(&id)));
    }
    Ok(Some(kind))
}

/// What is said when what an agent would write would be kept from it.
const FOR_A_KEPT_PERSON: &str = "It would be kept from agents once written: it is for someone of the household the person keeps from agents, a health paper of someone whose health is closed to agents, or its holder names no one Sioul knows (leave holder empty for the person's own). Nothing was written.";

pub fn add_paper(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let title = args.needed_line("title")?;
    let kind = paper_kind(args)?.unwrap_or_default();
    let issued = args.date("issued")?;
    let until = args.date("until")?.or_else(|| issued.and_then(|d| papers::usual_end(kind, d)));
    let holder = args.line("holder")?.unwrap_or_default();
    let notes = args.body("notes")?;
    let moving = args.flag("move")?;
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let source = source_file(s, args, &consent, moving)?;
    let ties = ties_of(args, &world, &consent)?;
    write::may_write(&consent, &write::projects_among(&ties))?;
    let wallet = Wallet::load_at(&places)?;
    let taken: Vec<String> = wallet.papers.iter().map(|p| p.id.clone()).collect();
    let id = sioul_core::projects::new_id(&title, &taken);
    let mut paper = Paper { id: id.clone(), kind, title: title.clone(), issued, until, holder, notes, added: Some(sioul_core::zone::now().date()), ..Paper::default() };
    let mut all = wallet.papers.clone();
    all.push(paper.clone());
    if access::kept_for_persons_in(s, &loaded.local, &all, &[]).contains(&links::paper_uri(&id)) {
        return Err(FOR_A_KEPT_PERSON.into());
    }
    // The file copied whole into the papers' folder under a free name, as the window keeps one.
    let mut moved = false;
    if let Some(source) = &source {
        let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let named = wallet.keep_file(source, &name)?;
        let target = wallet.docs.path_of(&named);
        if moving && target != *source {
            if !same_bytes(source, &target) {
                return Err(format!("The copy of “{}” in the papers' folder is not whole: the source was kept, nothing written in the wallet.", source.display()));
            }
            crate::files::remove_file(source).map_err(|e| format!("{}: {e}", source.display()))?;
            moved = true;
        }
        paper.file = named;
    }
    let was = before(&places.records.join(papers::MANIFEST));
    let id = Wallet::change_at(&places, |w| w.put(paper.clone()))?;
    let uri = links::paper_uri(&id);
    for tie in &ties {
        write::tie(s, &loaded, tie, &uri)?;
    }
    say_in_window(s.say("agent-paper-made", &[("title", title.clone())]), undo_of(was));
    let file = paper.file.clone();
    let mut text = format!("Paper “{}” added to the wallet: <{uri}>.", crate::one_line(&title));
    if !file.is_empty() {
        text.push_str(&format!(" Its file: {file}{}.", if moved { ", moved there" } else { ", copied there" }));
    }
    Ok(Answer { text, data: json!({ "paper": uri, "file": file, "moved": moved, "tied": ties }) })
}

pub fn update_paper(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let given = args.needed("paper")?;
    let id = if given.contains(':') { links::id_of(&given) } else { given };
    let uri = links::paper_uri(&id);
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let wallet = Wallet::load_at(&places)?;
    let old = wallet.get(&id).cloned().ok_or_else(|| format!("No paper is at <{uri}>: papers gives their addresses."))?;
    if !consent.allows(&uri) {
        return Err(access::kept("This paper"));
    }
    let mut paper = old.clone();
    if let Some(title) = args.line("title")? {
        paper.title = title;
    }
    if let Some(kind) = paper_kind(args)? {
        paper.kind = kind;
    }
    if let Some(issued) = day_change(args, "issued")? {
        paper.issued = issued;
    }
    if let Some(until) = day_change(args, "until")? {
        paper.until = until;
    }
    if args.has("holder") {
        paper.holder = args.line("holder")?.unwrap_or_default();
    }
    if args.has("notes") {
        paper.notes = args.body("notes")?;
    }
    // A new end: a new renewal to plan, as the window does.
    if paper.until != old.until {
        paper.renewal = String::new();
    }
    if paper == old {
        return Ok(Answer { text: "Nothing to change: give title, kind, issued, until, holder or notes.".into(), data: json!({ "paper": uri, "changed": false }) });
    }
    let all: Vec<Paper> = wallet.papers.iter().map(|p| if p.id == id { paper.clone() } else { p.clone() }).collect();
    if access::kept_for_persons_in(s, &loaded.local, &all, &[]).contains(&uri) {
        return Err(FOR_A_KEPT_PERSON.into());
    }
    let was = before(&places.records.join(papers::MANIFEST));
    Wallet::change_at(&places, |w| w.put(paper.clone()))?;
    say_in_window(s.say("agent-paper-changed", &[("title", paper.title.clone())]), undo_of(was));
    Ok(Answer { text: format!("Paper “{}” changed: <{uri}>.", crate::one_line(&paper.title)), data: json!({ "paper": uri, "changed": true }) })
}

/// A letter's kind by its id; refused when Sioul knows no such kind.
fn letter_kind(args: &Args) -> Result<Option<letters::Kind>, String> {
    let Some(id) = args.text("kind")? else { return Ok(None) };
    let kind = letters::Kind::of(&id);
    if kind.id() != id {
        return Err(format!("“kind” is one of formal-notice, decision, tax-notice, reminder, bill, appointment, acknowledgment, attestation, contract, other; not “{}”.", crate::one_line(&id)));
    }
    Ok(Some(kind))
}

fn letter_state(args: &Args) -> Result<Option<State>, String> {
    let Some(id) = args.text("state")? else { return Ok(None) };
    State::of(&id).map(Some).ok_or_else(|| format!("“state” is received, sent or draft; not “{}”.", crate::one_line(&id)))
}

/// The project given (by id or address), checked as `link` checks it: open to agents.
fn letter_project(args: &Args, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Option<String>, String> {
    let Some(given) = args.text("project")? else { return Ok(None) };
    let uri = if given.contains(':') { given } else { links::project_uri(&given) };
    let uri = write::known(world, consent, &uri)?;
    if links::kind_of(&uri) != Kind::Project {
        return Err("“project” is a project's id or address (list_projects gives them).".into());
    }
    Ok(Some(links::id_of(&uri)))
}

/// The task given for a letter's date (`sioul:task/…`), checked as `link` checks it: its UID.
fn letter_task(args: &Args, world: &links::World, consent: &sioul_core::consent::Consent) -> Result<Option<String>, String> {
    let Some(given) = args.text("task")? else { return Ok(None) };
    let uri = write::known(world, consent, &given)?;
    if links::kind_of(&uri) != Kind::Task {
        return Err("“task” is a task's address, sioul:task/….".into());
    }
    Ok(Some(uri))
}

/// What an agent gives of a letter, over what its scan says.
fn read_fields(args: &Args, letter: &mut Letter) -> Result<(), String> {
    let r = &mut letter.reading;
    if let Some(sender) = args.line("sender")? {
        r.sender = sender;
    }
    if let Some(kind) = letter_kind(args)? {
        r.kind = kind;
    }
    match args.raw("amount") {
        None => {}
        // "none" (or nothing): no amount, whatever was read.
        Some(Value::String(t)) if t.trim().is_empty() || t.trim() == "none" => r.amount = None,
        Some(_) => r.amount = args.decimal("amount", -1e9, 1e9)?.map(Money::from_units),
    }
    if let Some(dated) = day_change(args, "date")? {
        r.dated = dated;
    }
    if let Some(deadline) = day_change(args, "deadline")? {
        r.deadline = deadline;
    }
    if args.has("notes") {
        r.why = args.body("notes")?;
    }
    if args.has("reference") {
        r.reference = args.line("reference")?.unwrap_or_default();
    }
    Ok(())
}

pub fn add_letter(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let state = letter_state(args)?.unwrap_or_default();
    let folder = args.line("folder")?.unwrap_or_default();
    let moving = args.flag("move")?;
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let source = source_file(s, args, &consent, moving)?.ok_or("“file” is needed: the whole path of the letter's scan or PDF.")?;
    let ties = ties_of(args, &world, &consent)?;
    let task = letter_task(args, &world, &consent)?;
    let given_project = letter_project(args, &world, &consent)?;
    let letters_now = Letters::load_at(&places)?;
    let (id, came) = letters::scan_id(&source);
    let scan = letters::scan_source(&source);
    if let Some(known) = letters_now.list.iter().find(|l| l.id == id || l.source == scan) {
        return Err(format!("This scan is a letter already: <{}>. update_letter changes it.", links::letter_uri(&known.id)));
    }
    let received = args.date("received")?.unwrap_or(came);
    // Read as the Letters page reads a scan: its text layer, else OCR; what the agent gives counts over it.
    let looked = sioul_core::words::Words::of(&s.config);
    let read = sioul_sync::ocr::text_of(&source, &sioul_core::config::cache_dir().join("ocr").join(&id), &looked.ocr.tesseract);
    let mut letter = Letter { id: id.clone(), source: scan, received: Some(received), state, ..Letter::default() };
    let text = match read {
        Ok(text) => {
            letter.reading = letters::read(&looked, &text, received);
            // The reading understands letters received: of one sent or a draft, the person's own,
            // only its reference counts (an amount, a date asked or a sender read there would be the person's figures).
            if state != State::Received {
                letter.reading = letters::Reading { reference: letter.reading.reference.clone(), dated: letter.reading.dated, ..letters::Reading::default() };
            }
            text
        }
        Err(sioul_sync::ocr::Unread::Failed(e)) => {
            letter.problem = e;
            String::new()
        }
        Err(sioul_sync::ocr::Unread::Missing(_)) => String::new(),
    };
    read_fields(args, &mut letter)?;
    if !letter.reading.sender.is_empty() {
        letter.problem.clear();
    }
    // Its project: the one given; else the reading's guess, only when open to agents.
    letter.project = given_project.unwrap_or_else(|| letters::project_of(&text, &letter.reading.sender, &loaded.projects).filter(|p| consent.is_open(p)).unwrap_or_default());
    let mut projects = write::projects_among(&ties);
    if !letter.project.is_empty() {
        projects.push(letter.project.clone());
    }
    write::may_write(&consent, &projects)?;
    if access::kept_for_persons_in(s, &loaded.local, &[], &[(id.clone(), letter.reading.addressee.clone())]).contains(&links::letter_uri(&id)) {
        return Err("This letter would be kept from agents once written: its address block names someone of the household the person keeps from agents. Nothing was written.".into());
    }
    // Something to do while received or a draft; done once sent, unless said.
    letter.status = if args.has("done") { if args.flag("done")? { "done" } else { "new" } } else if state == State::Sent { "done" } else { "new" }.into();
    if let Some(task) = &task {
        letter.task = links::id_of(task);
    }
    let was = before(&Letters::folder(&places.records).join(letters::MANIFEST));
    // Nothing inside the letters' folder moves unless asked (`source_file` asks it for the inbox).
    letters::folder_path(&folder)?;
    let letter = Letters::try_change_at(&places, |all| {
        // Moved: named where it is, then filed (renamed, or copied whole then removed).
        // Copied: placed whole in the letters' folder under a free name, then filed.
        if moving {
            letter.file = all.docs.named(&source);
        } else {
            crate::files::create_dir_all(&all.docs.folder).map_err(|e| format!("{}: {e}", all.docs.folder.display()))?;
            let name = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let names = |n: u32| sioul_core::downloads::numbered(&name, n, sioul_core::downloads::Numbering::Paren);
            let placed = sioul_core::filelock::place_new(&source, &all.docs.folder, &names, false).map_err(|e| format!("{}: {e}", source.display()))?;
            letter.file = all.docs.named(&placed);
        }
        all.file_into(&mut letter, state, &folder)?;
        if !text.is_empty() {
            let _ = all.save_text(&id, &text);
        }
        all.put(letter.clone());
        Ok(letter.clone())
    })?;
    let uri = links::letter_uri(&id);
    let mut tied = ties.clone();
    tied.extend(task);
    for tie in &tied {
        write::tie(s, &loaded, tie, &uri)?;
    }
    let sender = if letter.reading.sender.is_empty() { "?".to_string() } else { letter.reading.sender.clone() };
    say_in_window(s.say("agent-letter-made", &[("sender", sender.clone())]), undo_of(was));
    Ok(Answer { text: letter_said(&letter, &uri, if moving { "moved there" } else { "copied there" }), data: letter_json(&letter, &uri, &tied) })
}

fn letter_said(letter: &Letter, uri: &str, how: &str) -> String {
    let r = &letter.reading;
    let mut said = vec![format!("Letter from {} ({}, {}) filed: <{uri}>. Its scan: {}, {how}.", if r.sender.is_empty() { "a sender not read" } else { r.sender.as_str() }, r.kind.id(), letter.state.id(), letter.file)];
    if let Some(dated) = r.dated {
        said.push(format!("Dated {dated}."));
    }
    if let Some(deadline) = r.deadline {
        said.push(format!("Asked by {deadline}."));
    }
    if !letter.project.is_empty() {
        said.push(format!("In the project {}.", letter.project));
    }
    if !letter.problem.is_empty() {
        said.push(format!("Its scan could not be read: {}.", crate::one_line(&letter.problem)));
    }
    said.join(" ")
}

fn letter_json(letter: &Letter, uri: &str, tied: &[String]) -> Value {
    let r = &letter.reading;
    json!({
        "letter": uri, "file": letter.file, "state": letter.state.id(), "status": letter.status, "sender": r.sender, "kind": r.kind.id(),
        "date": r.dated.map(|d| d.to_string()), "deadline": r.deadline.map(|d| d.to_string()), "received": letter.received.map(|d| d.to_string()),
        "amount": r.amount.map(|a| a.cents() as f64 / 100.0), "project": letter.project, "task": if letter.task.is_empty() { Value::Null } else { json!(links::task_uri(&letter.task)) }, "tied": tied,
    })
}

pub fn update_letter(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let given = args.needed("letter")?;
    let id = if given.contains(':') { links::id_of(&given) } else { given };
    let uri = links::letter_uri(&id);
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let now = Letters::load_at(&places)?;
    let old = now.get(&id).cloned().ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
    if !consent.allows_projects([old.project.as_str()]) || consent.keeps_for_persons(&uri) {
        return Err(access::kept("This letter"));
    }
    let state = letter_state(args)?;
    let folder = args.line("folder")?;
    let project = letter_project(args, &world, &consent)?;
    let task = letter_task(args, &world, &consent)?;
    let mut changed = old.clone();
    read_fields(args, &mut changed)?;
    if let Some(project) = project {
        changed.project = project;
    } else if args.raw("project").is_some_and(|v| v.as_str().is_some_and(|t| t.trim().is_empty())) {
        changed.project = String::new();
    }
    write::may_write(&consent, &[changed.project.clone()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>())?;
    if args.has("done") {
        changed.status = if args.flag("done")? { "done" } else { "new" }.into();
    }
    if let Some(task) = &task {
        changed.task = links::id_of(task);
    }
    let was = before(&Letters::folder(&places.records).join(letters::MANIFEST));
    let moves = state.is_some_and(|st| st != old.state) || folder.as_ref().is_some_and(|f| *f != now.folder_of(&old));
    if changed == old && !moves {
        return Ok(Answer { text: "Nothing to change: give state, folder, sender, kind, amount, date, deadline, notes, project, done or task.".into(), data: json!({ "letter": uri, "changed": false }) });
    }
    let letter = Letters::try_change_at(&places, |all| {
        let mut letter = changed.clone();
        // The file as the list says now (another change meanwhile); the move code files it.
        if let Some(current) = all.get(&id) {
            letter.file = current.file.clone();
        }
        if moves {
            let folder = folder.clone().unwrap_or_else(|| all.folder_of(&letter));
            let to = state.unwrap_or(letter.state);
            if to == State::Sent && letter.state == State::Draft && !letter.markdown.is_empty() {
                // A written draft sent: frozen as the window's "Mark as sent" freezes it (docs/letters.md).
                all.put(letter.clone());
                letter = super::written::freeze(s, all, &id)?;
                if folder != all.folder_of(&letter) {
                    all.file_into(&mut letter, to, &folder)?;
                }
            } else {
                all.file_into(&mut letter, to, &folder)?;
            }
        }
        all.put(letter.clone());
        Ok(letter)
    })?;
    if let Some(task) = &task {
        write::tie(s, &loaded, task, &uri)?;
    }
    let sender = if letter.reading.sender.is_empty() { "?".to_string() } else { letter.reading.sender.clone() };
    say_in_window(s.say("agent-letter-changed", &[("sender", sender)]), undo_of(was));
    Ok(Answer { text: letter_said(&letter, &uri, if moves { "moved there" } else { "where it was" }), data: letter_json(&letter, &uri, &task.into_iter().collect::<Vec<_>>()) })
}
