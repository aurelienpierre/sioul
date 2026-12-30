// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « In writing » in the window (docs/written-kit.md; `sioul_core::phrases`):
//! what « Your details » shows of it (WrittenKit.qml), and what « Sentence ▾ »
//! (PhraseButton.qml) and the attachments' menus offer where one writes. Each
//! verb reads or writes files on the acts' worker (`act_off` "written-kit").

use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, config_path, load_config, say, tr};
use serde_json::{Value, json};
use sioul_core::callcard;
use sioul_core::config::{Config, SettingValue};
use sioul_core::phrases::{self, Inserts};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `act_off` "written-kit": `verb` "read" {to}, "start" {folder}, "choose" {part, path},
/// "call" {uid} ({call}: whether the task is one), "show" {path} ({text, problem}: a sentence, or the sheet for "", to show in
/// large letters), "confirm" {uid} ({draft, problem}: a draft that
/// says in writing what a call said), "phrase" {path, draft, account, name} ({text, said, problem}), "sheet" {account} ({file,
/// problem}). What the first three answer is `shown`'s, with what went wrong. The second value:
/// a setting that travels was written.
pub(crate) fn call(qt: &QtThread, shared: &Arc<Shared>, verb: &str, asked: &Value) -> (Value, bool) {
    let text = |key: &str| asked[key].as_str().unwrap_or_default().trim().to_string();
    match verb {
        "phrase" => (phrase(shared, &text("path"), &text("draft"), &text("account"), &text("name")), false),
        "show" => (show(shared, &text("path")), false),
        "sheet" => (sheet(&text("account")).map_or_else(|problem| json!({ "file": "", "problem": problem }), |file| json!({ "file": file.display().to_string(), "problem": "" })), false),
        "call" => (json!({ "call": crate::work::loaded(shared).tasks.iter().any(|t| t.uid == text("uid") && t.kind == callcard::CALL) }), false),
        "confirm" => (confirm(qt, shared, &text("uid")).map_or_else(|problem| json!({ "draft": "", "problem": problem }), |draft| json!({ "draft": draft, "problem": "" })), false),
        "start" | "choose" => {
            let done = if verb == "start" { start(&text("folder")) } else { choose(&text("part"), &text("path")) };
            let mut now = shown(&load_config(), "");
            match &done {
                Ok(said) => now["said"] = json!(said),
                Err(problem) => now["problem"] = json!(problem),
            }
            (now, done.is_ok())
        }
        _ => (shown(&load_config(), &text("to")), false),
    }
}

fn root(config: &Config) -> Option<PathBuf> {
    config.notes_root_path()
}

/// What there is: `{notes (a notes folder), set (either said), sheet: {path, there, uri}, phrases:
/// {path, there, count}, list: [{path, name}], folder (offered to start in), first (nobody of `to`
/// is known yet), said, problem}`.
pub(crate) fn shown(config: &Config, to: &str) -> Value {
    let root = root(config);
    let (sheet, folder) = (config.written.sheet(), config.written.phrases());
    let there = |path: &Option<String>, folder: bool| root.as_deref().zip(path.as_deref()).is_some_and(|(root, path)| exists(root, path, folder));
    let list = root.as_deref().zip(folder.as_deref()).map(|(root, folder)| phrases::list(root, folder, sheet.as_deref())).unwrap_or_default();
    json!({
        "notes": root.is_some(),
        "set": sheet.is_some() || folder.is_some(),
        "sheet": { "path": sheet, "there": there(&sheet, false), "uri": sheet.as_deref().map(sioul_core::notes::uri_of) },
        "phrases": { "path": folder, "there": there(&folder, true), "count": list.len() },
        "list": list,
        "folder": phrases::starting(tr().language()).folder,
        "first": sheet.is_some() && nobody_known(to),
        "said": "",
        "problem": "",
    })
}

fn exists(root: &Path, path: &str, folder: bool) -> bool {
    if folder { root.join(path).present_dir() } else { sioul_core::notes::Listed::at(root, path).is_some_and(|l| l.kind == sioul_core::notes::NoteKind::Text) }
}

/// Whether `to` (a mail's recipients as typed) names someone, and none of them, nor their
/// organisation, is anyone the person dealt with yet (`spam::vouched`: written to, on a card, a
/// site, a contract): the sheet comes first among what may be attached then.
fn nobody_known(to: &str) -> bool {
    let addresses: Vec<String> = sioul_core::compose::split_addresses(to).iter().filter_map(|a| sioul_core::compose::address_of(a)).collect();
    if addresses.is_empty() {
        return false;
    }
    let dealings = sioul_core::spam::vouched::current();
    addresses.iter().all(|a| dealings.of(a).is_none())
}

/// The starting texts written into `folder`, and the two settings said: both, so that a part
/// chosen before by hand is kept, only where it said nothing.
fn start(folder: &str) -> Result<String, String> {
    let config = load_config();
    let root = root(&config).ok_or_else(|| tr().text("written-no-notes", None))?;
    let done = phrases::start(&sioul_core::config::state_dir(), &root, folder, tr().language())?;
    if config.written.sheet().is_none() {
        set("sheet", &done.sheet)?;
    }
    if config.written.phrases().is_none() {
        set("phrases", &done.phrases)?;
    }
    Ok(say("written-started", &[("folder", sioul_core::notes::normalize(folder).unwrap_or_default())]))
}

/// A part said by hand: a note that is there, a folder that is there; "" for none.
fn choose(part: &str, path: &str) -> Result<String, String> {
    let folder = match part {
        "sheet" => false,
        "phrases" => true,
        _ => return Err(format!("{part}?")),
    };
    if path.is_empty() {
        return set(part, "").map(|()| String::new());
    }
    let root = root(&load_config()).ok_or_else(|| tr().text("written-no-notes", None))?;
    let gone = || say("written-not-there", &[("path", path.to_string())]);
    let path = sioul_core::notes::normalize(path).ok_or_else(gone)?;
    // « Ma fiche » typed without its ending is that note.
    let path = if !folder && !exists(&root, &path, false) { format!("{path}.md") } else { path };
    if !exists(&root, &path, folder) {
        return Err(gone());
    }
    set(part, &path).map(|()| String::new())
}

fn set(part: &str, path: &str) -> Result<(), String> {
    sioul_core::config::set_value(&config_path(), &format!("written.{part}"), &SettingValue::Text(path.to_string()))
}

/// A sentence's words, or the sheet's (`path` ""), as they are read on the screen by someone else:
/// filled with what is known, without the marks of Markdown (`phrases::plain`).
fn show(shared: &Arc<Shared>, path: &str) -> Value {
    if !path.is_empty() {
        let mut said = phrase(shared, path, "", "", "");
        said["text"] = json!(phrases::plain(said["text"].as_str().unwrap_or_default()));
        return said;
    }
    let config = load_config();
    match root(&config).zip(config.written.sheet()).map(|(root, path)| phrases::words(&root, &path)) {
        Some(Ok(words)) => json!({ "text": phrases::plain(&Inserts::own(&config, "").fill(&words).0), "problem": "" }),
        Some(Err(problem)) => json!({ "text": "", "problem": problem }),
        None => json!({ "text": "", "problem": tr().text("written-none", None) }),
    }
}

/// A sentence's words, filled for the mail `draft` ("" elsewhere) leaving from `account`, for
/// `name` where no draft says whom.
fn phrase(shared: &Arc<Shared>, path: &str, draft: &str, account: &str, name: &str) -> Value {
    let config = load_config();
    let words = config.written.phrases().and_then(|folder| {
        // One of the folder's own notes alone, never any note by its path.
        let root = root(&config)?;
        phrases::list(&root, &folder, config.written.sheet().as_deref()).into_iter().find(|p| p.path == path).map(|p| phrases::words(&root, &p.path))
    });
    let words = match words {
        Some(Ok(words)) => words,
        Some(Err(problem)) => return json!({ "text": "", "said": "", "problem": problem }),
        None => return json!({ "text": "", "said": "", "problem": say("written-not-there", &[("path", path.to_string())]) }),
    };
    // A conversation with a number no card knows is titled by it: a number is nobody's name.
    let name = if name.chars().any(char::is_alphabetic) { name } else { "" };
    let mut inserts = Inserts { to_name: name.to_string(), ..Inserts::own(&config, account) };
    if let Some(draft) = Some(draft).filter(|d| !d.is_empty()).and_then(sioul_core::compose::Draft::by_id) {
        inserts = inserts.of_draft(&draft, &crate::work::loaded(shared), sioul_core::zone::now().date(), tr());
    }
    let (text, missing) = inserts.fill(&words);
    json!({ "text": text, "said": phrases::to_fill_words(&missing, tr()), "problem": "" })
}

/// What a task's card shows « For the call » (`callcard::of`), `related` being the task's own ties
/// already read; None for a task that is no call: no file is read for it.
pub(crate) fn card_of(config: &Config, loaded: &sioul_core::links::Loaded, task: &sioul_core::tasks::Task) -> Option<callcard::CallCard> {
    if task.kind != callcard::CALL {
        return None;
    }
    let letters = config.places().and_then(|p| sioul_core::letters::Letters::load_at(&p).ok()).map(|l| l.list).unwrap_or_default();
    let contracts = config.records_root().and_then(|root| sioul_core::contracts::Contracts::load(&root).ok()).map(|c| c.list).unwrap_or_default();
    let opening = root(config).and_then(|root| callcard::opening_of(&root, &config.written, &|_| true, tr()));
    callcard::of(task, &callcard::tied(&loaded.world(), task), &letters, &contracts, loaded, &Inserts::own(config, ""), opening.as_deref(), tr())
}

/// What a call said, confirmed in writing: a draft to the people the task involves, tied to it.
/// Never sent by itself; sending it does nothing to the task (`Draft::for_task` stays empty).
fn confirm(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> Result<String, String> {
    let config = load_config();
    let loaded = crate::work::loaded(shared);
    crate::work::draft_about_task(qt, shared, uid, |draft, task| {
        let inserts = Inserts::own(&config, &draft.account).of_draft(draft, &loaded, sioul_core::zone::now().date(), tr());
        // The day is the call's, whatever else the draft is tied to.
        let inserts = Inserts { date: String::new(), ..inserts };
        (draft.subject, draft.body) = callcard::confirmation(task, root(&config).as_deref(), &config.written, inserts, &loaded, tr());
    })
}

/// The sheet as a PDF of the note as it is now, for one mail or one letter: among the files drafts
/// hold of their own (`handed::Incoming`), so that it goes with the draft that takes it, or is
/// tidied away a day after nothing holds it.
fn sheet(account: &str) -> Result<PathBuf, String> {
    let config = load_config();
    let root = root(&config).ok_or_else(|| tr().text("written-no-notes", None))?;
    let path = config.written.sheet().ok_or_else(|| tr().text("written-none", None))?;
    if !exists(&root, &path, false) {
        return Err(say("written-not-there", &[("path", path)]));
    }
    let profile = sioul_core::persons::here();
    let (name, pdf) = phrases::sheet_file(&root, &path, &Inserts::own(&config, account), tr().language(), &crate::writing::context(&profile))?;
    sioul_core::handed::Incoming::here().keep(&name, &pdf)
}
