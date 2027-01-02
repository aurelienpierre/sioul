// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The folders of the stores that keep them in a tree (docs/qt-quick.md,
//! "The folder tree"): the notes folder, the letters' states, each mail
//! address's server. `folders` reads a tree as the window's shows it;
//! `change_folder` makes, renames, moves and deletes a folder as its line's
//! menu does; `move_note` puts a note into a folder, as a drop on the tree.
//! Bookmarks keep their own folder tools (`bookmarks`, `update_bookmark`).

use super::access;
use super::items::say_in_window;
use super::tools::{Answer, Args, Tool, object};
use super::write::may_write;
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::consent::Consent;
use sioul_core::letters::{Letters, State};
use sioul_core::links::{LocalLinks, Loaded};
use sioul_core::notes::{self, Vault};

pub const TOOLS: [Tool; 3] = [
    Tool {
        name: "folders",
        title: "A folder tree",
        description: "The folders of one store, as its tree in Sioul's window shows them: `notes` (the folders of the notes folder, as \"admin/letters\"), `letters` (the person's own folders under each state: received, sent, draft), or `mail` (each address's folders on its server: the server's name, which change_folder and update_message take, the name as read, what it is for, and whether a copy is kept here; `account` gives one address alone). A folder of notes inside a project closed to agents, and the addresses kept from agents, are left out and counted. Read-only.",
        writes: false,
        idempotent: true,
        open_world: false,
        schema: || {
            object(
                json!({
                    "store": { "type": "string", "enum": ["notes", "letters", "mail"] },
                    "account": { "type": "string", "description": "With mail: one address's id (accounts are listed by profile)." },
                }),
                &["store"],
            )
        },
        run: folders,
    },
    Tool {
        name: "change_folder",
        title: "Make, rename, move or delete a folder",
        description: "Only when the person asked: makes, renames, moves or deletes one folder, as its line's menu in the tree does. `store` notes, letters or mail; `act` make (`name`, inside `into`, the first level when \"\"), rename (`folder` to `name`), move (`folder` into `into`, \"\" for the first level, with all it holds), delete (`folder`). Letters: `state` (received, sent, draft) says which tree; a folder deleted keeps its letters, which go up to the state's own level, never lost. Notes: what names the notes moved follows (by path, by address, by relative link) and so do Sioul's own ties; the tasks that link to its notes follow them, as in Sioul's window; a folder deleted with notes in it goes to the notes' trash (.trash), each file under its own path. Mail: `account` and the folder by its server name (folders gives it); done on the server at once, its folders inside with it, never a folder with a purpose (inbox, sent, drafts, archive, junk, trash), a folder deleted only when empty; a server that refuses changes nothing, and nothing is kept to try later. Said in Sioul's window. A folder made, renamed or moved goes back by the reverse act; one deleted does not come back by making it again: the letters it held stay at the state's level, the notes in the notes' trash. Nothing else changes.",
        writes: true,
        idempotent: false,
        open_world: true,
        schema: || {
            object(
                json!({
                    "store": { "type": "string", "enum": ["notes", "letters", "mail"] },
                    "act": { "type": "string", "enum": ["make", "rename", "move", "delete"] },
                    "folder": { "type": "string", "description": "The folder acted on: a path for notes and letters (\"admin/letters\"), the server's name for mail." },
                    "name": { "type": "string", "description": "make, rename: the new folder's name, one level, no \"/\"." },
                    "into": { "type": "string", "description": "make, move: the folder it goes inside; \"\" for the first level." },
                    "state": { "type": "string", "enum": ["received", "sent", "draft"], "description": "Letters: which state's tree." },
                    "account": { "type": "string", "description": "Mail: the address's id." },
                }),
                &["store", "act"],
            )
        },
        run: change_folder,
    },
    Tool {
        name: "move_note",
        title: "Move a note into a folder",
        description: "Only when the person asked: moves one note (or a picture, a PDF, a sound of the notes folder), by its path or sioul:note/ address, into `folder` (\"\" for the notes' own folder), its name kept, as a drop on the tree does. What names it follows (by path, by address, by relative link), its own relative links are written from its new folder, and Sioul's own ties follow; the tasks that link to it follow it, as in Sioul's window. Said in Sioul's window; moving it back undoes it. Nothing else changes.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || {
            object(
                json!({
                    "note": { "type": "string", "description": "Its path in the notes folder, or its sioul:note/ address." },
                    "folder": { "type": "string", "description": "A folder of the notes folder, as \"admin/letters\"; \"\" for the notes' own." },
                }),
                &["note", "folder"],
            )
        },
        run: move_note,
    },
];

/// A text argument given as it is, "" included (`Args::text` reads "" as none).
fn raw_text(args: &Args, name: &str) -> Result<Option<String>, String> {
    match args.raw(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(one_line(text.trim()))),
        Some(_) => Err(format!("“{name}” is a text.")),
    }
}

/// Whether a folder of notes, and every note in it, may be read and written for an agent.
fn notes_open(consent: &Consent, vault: &Vault, folder: &str) -> bool {
    let prefix = format!("{folder}/");
    consent.allows_projects(consent.note_projects(folder).iter().map(String::as_str))
        && vault.notes.iter().filter(|n| n.path.starts_with(&prefix)).all(|n| consent.allows_note(&n.path))
}

fn folders(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    match args.needed("store")?.as_str() {
        "notes" => {
            let root = s.config.notes_root_path().ok_or_else(|| s.tr.text("error-no-store", None))?;
            let vault = Vault::open(&root);
            let (shown, kept): (Vec<&String>, Vec<&String>) = vault.folders.iter().partition(|f| notes_open(&consent, &vault, f));
            let mut text = shown.iter().map(|f| f.to_string()).collect::<Vec<_>>().join("\n");
            if !kept.is_empty() {
                text.push_str(&format!("\n({} folder{} kept from agents left out.)", kept.len(), if kept.len() == 1 { "" } else { "s" }));
            }
            Ok(Answer { text, data: json!({ "folders": shown, "kept_from_agents": kept.len() }) })
        }
        "letters" => {
            let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
            let letters = Letters::load_at(&places)?;
            let states: Vec<Value> = State::ALL.iter().map(|st| json!({ "state": st.id(), "folders": letters.folders_in(*st) })).collect();
            let text = states.iter().map(|st| format!("{}: {}", st["state"].as_str().unwrap_or(""), st["folders"].as_array().map(|f| f.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default())).collect::<Vec<_>>().join("\n");
            Ok(Answer { text, data: json!({ "states": states }) })
        }
        "mail" => {
            let wanted = args.line("account")?;
            let mut kept = 0;
            let mut out = Vec::new();
            for account in s.config.accounts.iter().filter(|a| wanted.as_deref().is_none_or(|w| w == a.id)) {
                if consent.keeps_account(&account.id) {
                    kept += 1;
                    continue;
                }
                let listed: Vec<Value> = sioul_sync::mailbox::folders(&account.id)
                    .iter()
                    .map(|f| json!({ "name": f.name, "shown": f.display, "for": format!("{:?}", f.role).to_lowercase(), "kept_here": !account.skip_folders.contains(&f.name) }))
                    .collect();
                out.push(json!({ "account": account.id, "folders": listed }));
            }
            if wanted.is_some() && out.is_empty() && kept == 0 {
                return Err(format!("No address “{}”.", one_line(wanted.as_deref().unwrap_or(""))));
            }
            let text = out.iter().map(|a| format!("{}: {}", a["account"].as_str().unwrap_or(""), a["folders"].as_array().map(|f| f.iter().filter_map(|f| f["shown"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default())).collect::<Vec<_>>().join("\n");
            Ok(Answer { text, data: json!({ "accounts": out, "kept_from_agents": kept }) })
        }
        other => Err(format!("No store “{}”: notes, letters or mail.", one_line(other))),
    }
}

/// The tasks that link to the notes moved follow them to their new paths, as
/// the window's `work::retarget_note` makes them (the owner's decision of 28
/// December 2026: an agent may move a note or a folder tied to a task): each
/// task's links written over its file as it is now, sent at the next sync. A
/// task of a list that can only be read keeps its link as it is. Only a
/// link's address changes, whoever the task is open to. Every task that can
/// follow does; how many could not (their file not read again or not
/// written), never which: a task an agent cannot see is never named.
fn tasks_follow(loaded: &Loaded, moved: &[(String, String)]) -> usize {
    let pairs: Vec<(String, String)> = moved.iter().filter(|(from, to)| from != to).map(|(from, to)| (notes::uri_of(from), notes::uri_of(to))).collect();
    if pairs.is_empty() {
        return 0;
    }
    let zone = sioul_core::zone::current();
    let mut stuck = 0;
    for task in loaded.tasks.iter().filter(|t| !t.read_only && t.links.iter().any(|l| pairs.iter().any(|(from, _)| *from == l.uri))) {
        let path = std::path::Path::new(&task.key);
        let Some((text, now)) = crate::files::read_to_string(path).ok().and_then(|text| sioul_core::tasks::task_of_text(&text, &zone).map(|now| (text, now))) else {
            stuck += 1;
            continue;
        };
        let mut edit = sioul_core::tasks::TaskEdit::of(&now);
        for link in edit.links.iter_mut() {
            if let Some((_, to)) = pairs.iter().find(|(from, _)| *from == link.uri) {
                link.uri = to.clone();
            }
        }
        match sioul_core::tasks::apply(&text, &edit, &zone, &sioul_core::zone::now()) {
            Ok(written) if written != text => {
                if sioul_core::vdir::write_item(path, &written).is_err() {
                    stuck += 1;
                }
            }
            Ok(_) => {}
            Err(_) => stuck += 1,
        }
    }
    stuck
}

/// A move's sentence, with how many tasks could not follow it (`tasks_follow`): they keep their old link.
fn said_with_stuck(s: &Session, said: String, stuck: usize) -> String {
    if stuck == 0 {
        return said;
    }
    let mut args = sioul_core::i18n::args();
    args.set("n", stuck);
    format!("{said} {}", s.tr.text("note-tasks-not-followed", Some(&args)))
}

/// The clients' own ties to things whose address changed (`moved`), followed to the new one: how
/// many did, and what to say when they could not, never whose.
pub(super) fn clients_follow(s: &Session, moved: &[(String, String)]) -> (usize, String) {
    match sioul_core::clients::linked::follow_here(moved) {
        Ok(followed) => (followed, String::new()),
        Err(e) => {
            eprintln!("sioul: clients: the ties to a note moved keep its old name: {e}");
            (0, format!(" {}", s.tr.text("note-clients-not-followed", None)))
        }
    }
}

/// Sioul's own ties to the notes moved, and the clients' (`clients_follow`), followed to their new
/// paths; what to say of those that could not.
fn ties_follow(s: &Session, moved: &[(String, String)]) -> String {
    if moved.is_empty() {
        return String::new();
    }
    let pairs: Vec<(String, String)> = moved.iter().map(|(from, to)| (notes::uri_of(from), notes::uri_of(to))).collect();
    let _ = LocalLinks::change(&LocalLinks::default_path(), |ties| {
        let mut changed = false;
        for edge in ties.links.iter_mut() {
            for end in [&mut edge.from, &mut edge.to] {
                if let Some((_, to)) = pairs.iter().find(|(from, _)| from == end) {
                    *end = to.clone();
                    changed = true;
                }
            }
        }
        changed
    });
    clients_follow(s, &pairs).1
}

fn change_folder(s: &Session, args: &Args) -> Result<Answer, String> {
    let act = args.needed("act")?;
    let folder = raw_text(args, "folder")?.unwrap_or_default();
    let name = args.line("name")?.unwrap_or_default();
    let into = raw_text(args, "into")?.unwrap_or_default();
    if act != "make" && folder.is_empty() {
        return Err(format!("{act} needs “folder”."));
    }
    if matches!(act.as_str(), "make" | "rename") && name.is_empty() {
        return Err(format!("{act} needs “name”."));
    }
    if !matches!(act.as_str(), "make" | "rename" | "move" | "delete") {
        return Err(format!("No act “{}”: make, rename, move or delete.", one_line(&act)));
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let said = match args.needed("store")?.as_str() {
        "notes" => notes_act(s, &loaded, &consent, &act, &folder, &name, &into)?,
        "letters" => letters_act(s, &act, &folder, &name, &into, args.line("state")?.as_deref().unwrap_or("received"))?,
        "mail" => mail_act(s, &consent, &act, &folder, &name, &into, &args.needed("account")?)?,
        other => return Err(format!("No store “{}”: notes, letters or mail.", one_line(other))),
    };
    say_in_window(said.clone(), Vec::new());
    Ok(Answer { text: said, data: json!({ "done": act }) })
}

/// What an agent's act took out of or moved in the notes, told to the
/// plain files' sharing as the window's own acts are (16p): taken out or
/// moved on the server too at its next step, never fetched back as new. Not
/// noted (its lock refused, said in the log), the next step finds the file
/// gone here and there still, and fetches it back: nothing is lost.
pub(super) fn plain_deleted(state: &std::path::Path, path: &std::path::Path) {
    if let Err(refused) = sioul_sync::plain::deleted_by_sioul(state, path) {
        eprintln!("Plain sync: {refused}");
    }
}

/// A folder or a file an agent moved or renamed in the notes, told as `plain_deleted` is.
pub(super) fn plain_moved(state: &std::path::Path, from: &std::path::Path, to: &std::path::Path) {
    if let Err(refused) = sioul_sync::plain::moved_by_sioul(state, from, to) {
        eprintln!("Plain sync: {refused}");
    }
}

fn notes_act(s: &Session, loaded: &Loaded, consent: &Consent, act: &str, folder: &str, name: &str, into: &str) -> Result<String, String> {
    let root = s.config.notes_root_path().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let state = sioul_core::config::state_dir();
    let vault = Vault::open(&root);
    let leaf = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    for place in [folder, into].iter().filter(|p| !p.is_empty()) {
        if !notes_open(consent, &vault, place) {
            return Err(access::kept("This folder"));
        }
    }
    // Written where it goes: its projects, or none at the first level (things outside projects).
    let at = if act == "make" || act == "move" { into } else { folder };
    may_write(consent, &if at.is_empty() { Vec::new() } else { consent.note_projects(at).into_iter().collect::<Vec<_>>() })?;
    match act {
        "make" => {
            let made = notes::make_folder(&root, into, name)?;
            Ok(s.say("tree-folder-made", &[("name", leaf(&made))]))
        }
        "rename" => {
            let (new_path, moved) = notes::with_lock(|| notes::rename_folder(&vault, folder, name))?;
            plain_moved(&state, &root.join(folder), &root.join(&new_path));
            let left = ties_follow(s, &moved);
            let stuck = tasks_follow(loaded, &moved);
            Ok(said_with_stuck(s, s.say("tree-folder-renamed", &[("from", leaf(folder)), ("to", leaf(&new_path))]), stuck) + &left)
        }
        "move" => {
            let (new_path, moved) = notes::with_lock(|| notes::move_folder(&vault, folder, into))?;
            plain_moved(&state, &root.join(folder), &root.join(&new_path));
            let left = ties_follow(s, &moved);
            let stuck = tasks_follow(loaded, &moved);
            Ok(said_with_stuck(s, s.say("tree-folder-moved", &[("name", leaf(folder))]), stuck) + &left)
        }
        _ => {
            // An empty folder goes; one that holds something goes to the notes' trash file by file, as in the window.
            if notes::remove_folder(&root, folder).is_err() {
                let trashed = notes::trash_folder(&root, folder).map_err(|kept| kept.to_string())?;
                // Taken out by Sioul: out of the server's plain files too, each file, as the window does.
                for (_, file) in &trashed.files {
                    plain_deleted(&state, &root.join(file));
                }
            }
            Ok(s.say("tree-folder-deleted", &[("name", leaf(folder))]))
        }
    }
}

fn letters_act(s: &Session, act: &str, folder: &str, name: &str, into: &str, state: &str) -> Result<String, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let state = State::of(state).ok_or_else(|| format!("No state “{}”: received, sent or draft.", one_line(state)))?;
    let join = |parent: &str, leaf: &str| if parent.is_empty() { leaf.to_string() } else { format!("{parent}/{leaf}") };
    let leaf = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    match act {
        "make" => {
            let made = Letters::load_at(&places)?.make_folder(state, &join(into, name))?;
            Ok(s.say("tree-folder-made", &[("name", leaf(&made))]))
        }
        "rename" => {
            let parent = folder.rsplit_once('/').map_or("", |(p, _)| p);
            Letters::try_change_at(&places, |letters| letters.move_folder(state, folder, &join(parent, name)))?;
            Ok(s.say("tree-folder-renamed", &[("from", leaf(folder)), ("to", name.to_string())]))
        }
        "move" => {
            Letters::try_change_at(&places, |letters| letters.move_folder(state, folder, &join(into, &leaf(folder))))?;
            Ok(s.say("tree-folder-moved", &[("name", leaf(folder))]))
        }
        _ => {
            // Written even when a letter could not move: those moved before it are where the list says.
            let (out, left) = Letters::try_change_at(&places, |letters| Ok(letters.delete_folder(state, folder)))??;
            Ok(if left > 0 {
                s.say("letters-folder-kept", &[("name", leaf(folder))])
            } else if out.is_empty() {
                s.say("tree-folder-deleted", &[("name", leaf(folder))])
            } else {
                s.say("letters-folder-emptied", &[("name", leaf(folder))])
            })
        }
    }
}

fn mail_act(s: &Session, consent: &Consent, act: &str, folder: &str, name: &str, into: &str, account: &str) -> Result<String, String> {
    let account = s.config.account(account).cloned().ok_or_else(|| format!("No address “{}”.", one_line(account)))?;
    if consent.keeps_account(&account.id) {
        return Err(access::kept("This address"));
    }
    let password = sioul_sync::secret::password(&account).map_err(|e| e.sentence(&s.tr, &account.id))?;
    let shown = |name: &str| sioul_sync::mailbox::folders(&account.id).into_iter().find(|f| f.name == name).map_or_else(|| name.to_string(), |f| f.display);
    let failed = |e: sioul_sync::SyncError| e.sentence(&s.tr, &account.id);
    match act {
        "make" => {
            // Made inside another by its server name and the separator the server lists (`create_folder`).
            sioul_sync::mailbox::create_folder(&account, &password, name, into).map_err(failed)?;
            Ok(s.say("folder-made", &[("name", name.to_string())]))
        }
        "rename" => {
            let before = shown(folder);
            sioul_sync::mailbox::rename_folder(&account, &password, folder, sioul_sync::mailbox::Place::Named(name)).map_err(failed)?;
            Ok(s.say("tree-folder-renamed", &[("from", before), ("to", name.to_string())]))
        }
        "move" => {
            let before = shown(folder);
            sioul_sync::mailbox::rename_folder(&account, &password, folder, sioul_sync::mailbox::Place::Into(into)).map_err(failed)?;
            Ok(s.say("tree-folder-moved", &[("name", before)]))
        }
        _ => {
            let before = shown(folder);
            sioul_sync::mailbox::delete_folder(&account, &password, folder).map_err(|e| match e {
                sioul_sync::SyncError::Message(m) if m == sioul_sync::mailbox::NOT_EMPTY => s.say("folder-not-empty", &[("name", before.clone())]),
                e => failed(e),
            })?;
            Ok(s.say("folder-deleted", &[("name", before)]))
        }
    }
}

fn move_note(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = s.config.notes_root_path().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let given = args.needed("note")?;
    let path = given.strip_prefix("sioul:note/").map(notes::decode).unwrap_or(given);
    let folder = raw_text(args, "folder")?.unwrap_or_default();
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let vault = Vault::open(&root);
    if !consent.allows_note(&path) || (!folder.is_empty() && !notes_open(&consent, &vault, &folder)) {
        return Err(access::kept("This note"));
    }
    may_write(&consent, &consent.note_projects(if folder.is_empty() { &path } else { &folder }).into_iter().collect::<Vec<_>>())?;
    let (new_path, changed) = notes::with_lock(|| notes::move_note(&vault, &path, &folder))?;
    if new_path != path {
        plain_moved(&sioul_core::config::state_dir(), &root.join(&path), &root.join(&new_path));
    }
    let left = ties_follow(s, &[(path.clone(), new_path.clone())]);
    let stuck = tasks_follow(&loaded, &[(path.clone(), new_path.clone())]);
    let said = said_with_stuck(s, s.say("note-moved", &[("title", notes::text_stem(path.rsplit('/').next().unwrap_or(&path)).to_string())]), stuck) + &left;
    say_in_window(said.clone(), Vec::new());
    Ok(Answer { text: format!("{said} <{}>", notes::uri_of(&new_path)), data: json!({ "uri": notes::uri_of(&new_path), "path": new_path, "changed": changed }) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A task that cannot follow a moved note (its file gone or not
    /// written) is counted, never named, and the others still follow; a
    /// task of a list only read keeps its link and counts for nothing; a
    /// move to the same place follows nothing.
    #[test]
    fn a_task_that_cannot_follow_is_counted() {
        let link = sioul_core::tasks::Link { uri: notes::uri_of("housing/lease.md"), label: String::new(), rel: String::new() };
        let gone = std::env::temp_dir().join(format!("sioul-follow-gone-{}", std::process::id())).join("gone.ics");
        let task = |key: &std::path::Path, read_only: bool| sioul_core::tasks::Task { key: key.display().to_string(), links: vec![link.clone()], read_only, ..sioul_core::tasks::Task::default() };
        let loaded = Loaded { tasks: vec![task(&gone, false), task(&gone, true)], ..Loaded::default() };
        let moved = [("housing/lease.md".to_string(), "housing/papers/lease.md".to_string())];
        assert_eq!(tasks_follow(&loaded, &moved), 1, "the one whose file is gone; the read-only one keeps its link");
        assert_eq!(tasks_follow(&loaded, &[("housing/lease.md".to_string(), "housing/lease.md".to_string())]), 0, "no move");
    }
}
