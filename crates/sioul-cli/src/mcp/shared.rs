// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every field of what the phones share, of the notes and of the sites, read
//! and written by agents (step 8 of the plan of 12 December 2026; docs/mcp.md,
//! "Every field"): each type's whole record (`record`, from its table,
//! `sioul_core::fields`), and the tools that write what Sioul keeps of it:
//! a text's conversation read or archived and a draft of an agent's
//! (`update_text`, `update_text_draft`), the Porch's word on a text, a call
//! or a phone's message (`update_call`, `update_phone_message`), a note's
//! front matter, body and name (`update_note`), a site's settings (`sites`,
//! `add_site`, `update_site`). The bookmarks' are with theirs
//! (`bookmarks.rs`), a device's with the devices tool (`settings.rs`).
//!
//! Each write goes through the path the window takes and is said in the
//! window with Undo. Nothing sends a text, and nothing writes the phone's own
//! records: a text, a call and a message are what the phone shared.

use super::access;
use super::settings::{change_and_say, told, writable_config};
use super::tools::{Answer, Args, Tool, object};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::config::SettingValue;
use sioul_core::fields::{self as table, Access};
use sioul_core::links::{self, LocalLinks, Loaded};
use sioul_core::notes::{self, Note, NoteKind, Vault};
use sioul_core::tasks::{self, TaskEdit};
use std::path::{Path, PathBuf};

/// A record as agents read it (`fields`): `value`, its struct as serde
/// writes it, with `facts` beside; every field its table gives agents, one
/// serde leaves out when empty given empty; internal fields and keys the
/// table does not know taken out; masked as every answer is (`masked`: what
/// Settings ▸ AI agents keeps masked now, `mask::of`), so that a record
/// given back changes nothing.
pub(super) fn record(kind: &str, value: Value, facts: Vec<(&str, Value)>, masked: super::mask::Mask) -> Map<String, Value> {
    let mut map = match value {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    for (name, fact) in facts {
        map.insert(name.to_string(), fact);
    }
    let fields = table::table(kind).unwrap_or_default();
    map.retain(|key, _| fields.iter().any(|f| f.name == *key && f.access != Access::Internal));
    for field in fields.iter().filter(|f| f.access != Access::Internal) {
        if !map.contains_key(&field.name) {
            map.insert(field.name.clone(), empty_of(&field.shape));
        }
    }
    match super::mask::json_as(Value::Object(map), masked) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// A field's value when its struct says nothing of it, by its Rust type.
fn empty_of(shape: &str) -> Value {
    match shape.replace(' ', "").as_str() {
        "i8" | "i16" | "i32" | "u16" => json!(0),
        other => super::fields::default_of(other),
    }
}

/// The `fields` given, required: what a tool of these changes.
fn fields_needed(args: &Args, what: &str, reader: &str) -> Result<Map<String, Value>, String> {
    super::fields::given(args)?.ok_or_else(|| format!("“fields” is needed: what changes of the {what}, as `fields` of {reader} gives them."))
}

// ---------------------------------------------------------------- the tools

pub const TOOLS: [Tool; 8] = [
    Tool {
        name: "update_text",
        title: "Mark a text",
        description: "Marks one text of the person's phones; it changes what Sioul keeps of it, by its address (sioul:text/…, in the `fields` of each message `texts` gives): `fields` read (true: its conversation read up to it, on every device), archived (its conversation out of the Texts list until a newer text comes, or back), mark (the Porch's word: dismissed, read or done). The text itself is the phone's: never changed, and nothing sends a text. Only when the person asked; said in Sioul's window with Undo.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || object(json!({ "text": { "type": "string", "description": "Its address, sioul:text/…" }, "fields": super::fields::schema_read_by("text", "texts") }), &["text", "fields"]),
        run: super::phone::update_text,
    },
    Tool {
        name: "update_text_draft",
        title: "Change a draft text",
        description: "Rewrites one draft an agent left in the Texts page; it changes the draft alone, by its id (`texts` gives a conversation's drafts): `fields` to (one person's number: the draft goes into that conversation) and body (its words). It stays a draft, NEVER sent: the person reads it in the Texts page, then sends it or discards it. Said with Undo.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || object(json!({ "draft": { "type": "string", "description": "Its id, as `texts` gives it." }, "fields": super::fields::schema_read_by("text-draft", "texts' drafts") }), &["draft", "fields"]),
        run: super::phone::update_text_draft,
    },
    Tool {
        name: "update_call",
        title: "Mark a call",
        description: "Marks one call of the person's phones; it changes the Porch's word on it, by its address (sioul:call/…, as `calls` gives it): `fields` mark, dismissed (gone from the Porch of every device, as its Dismiss does) or done (settled). A call has no read state, and its own facts are the phone's: never changed. Only when the person asked; said in Sioul's window with Undo.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || object(json!({ "call": { "type": "string", "description": "Its address, sioul:call/…" }, "fields": super::fields::schema_read_by("call", "calls") }), &["call", "fields"]),
        run: super::phone::update_call,
    },
    Tool {
        name: "update_phone_message",
        title: "Mark a message from the phone",
        description: "Marks one message another app of the person's phone notified; it changes the Porch's word on it, by its id (in the `fields` `phone_messages` gives): `fields` mark, dismissed, read or done, as the Porch's buttons say it on every device. The message is the phone's, never changed, and nothing answers it. Only when the person asked; said in Sioul's window with Undo.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || object(json!({ "message": { "type": "string", "description": "Its `id`, as phone_messages gives it." }, "fields": super::fields::schema_read_by("phone-message", "phone_messages") }), &["message", "fields"]),
        run: super::phone::update_phone_message,
    },
    Tool {
        name: "update_note",
        title: "Change a note",
        description: "Writes one note of the notes folder; it changes the note, by its address (sioul:note/…) or path, as the Notes page does: `fields` front (its front matter key by key, each a list of texts; null takes a key out; the other keys and their comments kept), body (its text after the front matter, written whole) and path (a new name in its own folder: the notes, tasks and ties that name it follow). The fields as `read_note` gives them in its `fields`. Under the notes' lock, never over a change made meanwhile; said in Sioul's window with Undo.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || object(json!({ "note": { "type": "string", "description": "Its address (sioul:note/…) or its path in the notes folder." }, "fields": super::fields::schema_read_by("note", "read_note") }), &["note", "fields"]),
        run: update_note,
    },
    Tool {
        name: "sites",
        title: "Sites",
        description: "The person's sites kept open in Sioul (a bank's or an office's secure mailbox, a chat, video calls…), in their order, each with its sioul:site/ address and the essential, then in `fields`, by the `groups` asked for, every field the Sites page shows and sets. A site kept for someone of the household the person has not opened to agents is left out, and counted.",
        writes: false,
        idempotent: true,
        open_world: false,
        schema: || object(json!({}), &[]),
        run: sites,
    },
    Tool {
        name: "add_site",
        title: "Add a site",
        description: "Adds one site to the Sites page, as its Add dialog does: `name`, `url` (https only), and in `fields` any other field `sites` gives (type, area, categories, announced_by, real time, muted…). It changes config.toml (the sealed store's), reaches the other devices with the settings, and is said in Sioul's window with Undo. Only when the person asked; say it first.",
        writes: true,
        idempotent: false,
        open_world: false,
        schema: || object(json!({ "name": { "type": "string" }, "url": { "type": "string", "description": "https://…" }, "fields": super::fields::schema_read_by("site", "sites") }), &["name", "url"]),
        run: add_site,
    },
    Tool {
        name: "update_site",
        title: "Change a site",
        description: "Changes one site's fields, by its address (sioul:site/…) or id, as the Sites page sets them: `fields` as `sites` gives them (person: whom it is opened for, a person open to agents or \"\" for the person). It changes config.toml (the sealed store's), reaches the other devices with the settings, and is said in Sioul's window with Undo. Only when the person asked; say the change first.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || object(json!({ "site": { "type": "string", "description": "Its address (sioul:site/…) or id." }, "fields": super::fields::schema_read_by("site", "sites") }), &["site", "fields"]),
        run: update_site,
    },
];

// ---------------------------------------------------------------- notes

/// A note's whole record (`read_note`'s `fields`, update_note): the note as
/// the index reads it, its address, and its body after its front matter,
/// masked as any text given to agents; "" for a picture, a PDF or a sound.
pub(super) fn note_record(vault: &Vault, note: &Note, masked: super::mask::Mask) -> Map<String, Value> {
    let body = match note.kind {
        NoteKind::Text => vault.file(&note.path).and_then(|file| crate::files::read_to_string(file).ok()).map(|text| super::mask::text_as(notes::body_of(&text), masked)).unwrap_or_default(),
        _ => String::new(),
    };
    record("note", serde_json::to_value(note).unwrap_or(Value::Null), vec![("uri", json!(note.uri())), ("body", json!(body))], masked)
}

/// A note's front matter as `fields` asks it: each key, and its values (none: the key taken out).
fn front_asked(value: &Value) -> Result<Vec<(String, Vec<String>)>, String> {
    let Value::Object(keys) = value else {
        return Err("“front” is an object: each key of the front matter and its values, a list of texts; null or [] takes a key out.".into());
    };
    let mut out = Vec::new();
    for (key, values) in keys {
        let key = key.trim().to_lowercase();
        if key.is_empty() || key.starts_with(['-', '#']) || key.chars().any(|c| c == ':' || c.is_control()) {
            return Err(format!("“{}” is no key of a front matter.", one_line(&key)));
        }
        let values: Vec<String> = match values {
            Value::Null => Vec::new(),
            Value::String(one) => vec![one.clone()],
            Value::Array(many) => many.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(|| format!("“front.{key}” holds texts alone."))).collect::<Result<Vec<String>, String>>()?,
            _ => return Err(format!("“front.{key}” is a text or a list of texts; null takes it out.")),
        };
        out.push((key, values));
    }
    Ok(out)
}

/// The text notes whose words may name `path` (by its name, as written or as
/// a link writes it, or by its address), with their text now: what a rename
/// may change in them, kept for Undo.
fn naming(vault: &Vault, path: &str) -> Vec<(PathBuf, String)> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = notes::text_stem(name).to_string();
    let (encoded, uri) = (notes::encode_path(&stem), notes::uri_of(path));
    vault
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::Text && n.path != path)
        .filter_map(|n| {
            let file = vault.root.join(&n.path);
            crate::files::read_to_string(&file).ok().filter(|text| text.contains(&stem) || text.contains(&encoded) || text.contains(&uri)).map(|text| (file, text))
        })
        .collect()
}

/// What names a renamed note by its address follows it, as the window's
/// rename does: the tasks' links (their files), and the ties Sioul keeps
/// itself. Each file changed, as it was before and after, the clients' own ties among them; and
/// what to say when those could not follow.
fn retarget(s: &Session, loaded: &Loaded, old_uri: &str, new_uri: &str) -> Result<(Vec<FileChange>, String), String> {
    let zone = sioul_core::zone::current();
    let now = sioul_core::zone::now();
    let mut files = Vec::new();
    for task in loaded.tasks.iter().filter(|t| !t.read_only && t.links.iter().any(|l| l.uri == old_uri)) {
        let file = PathBuf::from(&task.key);
        let Ok(before) = crate::files::read_to_string(&file) else { continue };
        let Some(read) = tasks::task_of_text(&before, &zone) else { continue };
        let mut edit = TaskEdit::of(&read);
        for link in edit.links.iter_mut().filter(|l| l.uri == old_uri) {
            link.uri = new_uri.to_string();
        }
        let after = tasks::apply(&before, &edit, &zone, &now)?;
        if after != before {
            sioul_core::vdir::write_item(&file, &after)?;
            files.push(FileChange { path: file, before: Some(before), after: Some(after) });
        }
    }
    let path = LocalLinks::default_path();
    let before = crate::files::read_to_string(&path).ok();
    let moved = LocalLinks::change(&path, |ties| {
        let mut moved = false;
        for edge in ties.links.iter_mut() {
            for end in [&mut edge.from, &mut edge.to] {
                if *end == old_uri {
                    *end = new_uri.to_string();
                    moved = true;
                }
            }
        }
        moved
    })?;
    if moved {
        files.push(FileChange::of(&path, before));
    }
    let (followed, left) = super::folders::clients_follow(s, &[(old_uri.to_string(), new_uri.to_string())]);
    if followed > 0 {
        files.push(sioul_core::clients::linked::followed_change(old_uri, new_uri));
    }
    Ok((files, left))
}

pub fn update_note(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed("note")?;
    let path = notes::path_of(&wanted).unwrap_or_else(|| wanted.trim_start_matches('/').to_string());
    let given = fields_needed(args, "note", "read_note")?;
    let loaded = Loaded::read(&s.config);
    let vault = loaded.vault.as_ref().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let note = vault.note(&path).cloned().ok_or_else(|| s.say("note-not-found", &[("path", one_line(&path))]))?;
    let consent = access::of(s, &loaded);
    if !consent.allows_note(&note.path) {
        return Err(access::kept("This note"));
    }
    let record = note_record(vault, &note, super::mask::of(s));
    let changes = super::fields::changed("note", &record, &given)?;
    if changes.is_empty() {
        return Ok(Answer { text: told(None), data: json!({ "note": note.uri(), "changed": false, "fields": record }) });
    }
    // Each value read before anything is written.
    let front = match changes.get("front") {
        Some(value) => front_asked(value)?,
        None => Vec::new(),
    };
    let body = match changes.get("body") {
        None => None,
        Some(Value::String(body)) => Some(body.clone()),
        Some(_) => return Err("“body” is text.".into()),
    };
    let name = match changes.get("path") {
        None => None,
        Some(Value::String(asked)) => {
            let asked = notes::path_of(asked).unwrap_or_else(|| asked.trim().trim_start_matches('/').to_string());
            let (folder, name) = asked.rsplit_once('/').unwrap_or(("", asked.as_str()));
            if folder != note.folder() {
                return Err(format!("A note is renamed in its own folder, as the Notes page renames one: “{}” is another folder. The person moves a note to another folder in their notes folder.", one_line(folder)));
            }
            Some(name.to_string())
        }
        Some(_) => return Err("“path” is the note's path in the notes folder, as text.".into()),
    };
    let text_note = note.kind == NoteKind::Text;
    if !text_note && (!front.is_empty() || body.is_some()) {
        return Err("A picture, a PDF, a sound or a document has no front matter nor body to write: its file is its own.".into());
    }
    if !text_note && name.is_some() {
        return Err("A picture, a PDF, a sound or a document is renamed in the Notes page: Undo here puts back texts alone.".into());
    }
    let root = vault.root.clone();
    let file = root.join(&note.path);
    let original = crate::files::read_to_string(&file).map_err(|e| format!("{}: {e}", note.path))?;
    // Its front matter and body, read again and written with the notes' lock held: a change made meanwhile is kept.
    if !front.is_empty() || body.is_some() {
        notes::with_lock(|| -> Result<(), String> {
            let current = crate::files::read_to_string(&file).map_err(|e| format!("{}: {e}", note.path))?;
            if current != original {
                return Err("The note changed while it was read (the window, another device, another program): read it again, then change it.".into());
            }
            let mut text = current.clone();
            for (key, values) in &front {
                text = notes::with_front(&text, key, values);
            }
            if let Some(body) = &body {
                text = notes::with_body(&text, body);
            }
            if text != current {
                notes::write(&root, &note.path, &text)?;
            }
            Ok(())
        })?;
    }
    let mut files = Vec::new();
    let mut new_path = note.path.clone();
    let mut left = String::new();
    if let Some(name) = &name {
        let others = naming(vault, &note.path);
        let (renamed, _) = notes::with_lock(|| notes::rename(vault, &note.path, name))?;
        new_path = renamed;
        if new_path != note.path {
            // Told to the plain files' sharing as the window's rename tells it: a move, never
            // a note gone here and a new one (review 6, R6-4).
            super::folders::plain_moved(&sioul_core::config::state_dir(), &root.join(&note.path), &root.join(&new_path));
            let written = crate::files::read_to_string(root.join(&new_path)).ok();
            files.push(FileChange { path: file.clone(), before: Some(original.clone()), after: None });
            files.push(FileChange { path: root.join(&new_path), before: None, after: written });
            for (other, before) in others {
                let after = crate::files::read_to_string(&other).ok();
                if after.as_deref() != Some(before.as_str()) {
                    files.push(FileChange { path: other, before: Some(before), after });
                }
            }
            let (followed, unfollowed) = retarget(s, &loaded, &notes::uri_of(&note.path), &notes::uri_of(&new_path))?;
            files.extend(followed);
            left = unfollowed;
        }
    }
    if new_path == note.path {
        files.push(FileChange::of(&file, Some(original)));
    }
    files.retain(|f| f.before != f.after);
    let line = (!files.is_empty()).then(|| {
        if new_path == note.path { s.say("agent-note-changed", &[("title", one_line(&note.title))]) } else { s.say("agent-note-renamed", &[("title", one_line(&note.title)), ("path", one_line(&new_path))]) + &left }
    });
    if let Some(line) = &line {
        super::items::say_in_window(line.clone(), files);
    }
    let after = Loaded::read(&s.config);
    let record = after.vault.as_ref().and_then(|v| v.note(&new_path).map(|n| Value::Object(note_record(v, n, super::mask::of(s))))).unwrap_or(Value::Null);
    Ok(Answer { text: told(line.clone()), data: json!({ "note": notes::uri_of(&new_path), "changed": line.is_some(), "fields": record }) })
}

// ---------------------------------------------------------------- sites

/// A site's whole record (`sites`' `fields`): what the Sites page shows and sets of it.
fn site_record(site: &sioul_core::sites::Site, local: &LocalLinks, masked: super::mask::Mask) -> Map<String, Value> {
    // Whom it is opened for (« Ouvert pour »): a tie kept on this device, "" for the person (review 51–53 R5153-13).
    let person = sioul_core::persons::site_for(local, &site.id).unwrap_or_default();
    record("site", serde_json::to_value(site).unwrap_or(Value::Null), vec![("uri", json!(links::site_uri(&site.id))), ("person", json!(person))], masked)
}

/// Whom a site is to be opened for, as `update_site` was given it: a person of the household
/// open to agents, by id or address, or "" for the person themself. Its id, or why not.
fn site_person_asked(value: &Value) -> Result<String, String> {
    let text = value.as_str().ok_or("“person” is text: a person's id or address, or \"\" for the person themself.")?.trim();
    let id = text.strip_prefix("sioul:person/").unwrap_or(text).to_string();
    if id.is_empty() {
        return Ok(id);
    }
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    match persons.get(&id) {
        Some(p) if p.agents => Ok(id),
        Some(_) => Err(access::kept("This person")),
        None => Err(format!("No person “{}”: persons gives those open to agents.", one_line(&id))),
    }
}

/// The person's sites an agent may see, and how many are kept: a site tied to someone of the household kept from agents is theirs.
fn open_sites(s: &Session) -> (Vec<sioul_core::sites::Site>, usize) {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let (open, kept): (Vec<sioul_core::sites::Site>, Vec<sioul_core::sites::Site>) = sioul_core::sites::sites(&s.config).into_iter().partition(|site| consent.allows(&links::site_uri(&site.id)));
    (open, kept.len())
}

pub fn sites(s: &Session, _args: &Args) -> Result<Answer, String> {
    let (open, kept) = open_sites(s);
    let mut lines = Vec::new();
    let mut out = Vec::new();
    let local = LocalLinks::load(&LocalLinks::default_path());
    for site in &open {
        let categories = if site.categories.is_empty() { String::new() } else { format!(" · {}", site.categories.join(", ")) };
        lines.push(format!("{} · {} · {} · for {}{categories}  <{}>", one_line(&site.name), sioul_core::sites::host_of(&site.url), site.kind, site.area.id(), links::site_uri(&site.id)));
        out.push(json!({ "uri": links::site_uri(&site.id), "fields": site_record(site, &local, super::mask::of(s)) }));
    }
    if lines.is_empty() {
        lines.push("No site here yet: the person adds them in the Sites page.".to_string());
    }
    lines.extend(access::left_out(kept));
    Ok(Answer { text: lines.iter().map(|l| one_line(l)).collect::<Vec<_>>().join("\n"), data: json!({ "sites": out, "kept_from_agents": kept }) })
}

/// The settings a site's fields write, each checked first: its key in its
/// `[[site]]` table (a type is `site`), and its value, as the Sites page writes it.
pub(super) fn site_settings(changes: &Map<String, Value>) -> Result<Vec<(String, SettingValue)>, String> {
    let text = |key: &str, value: &Value| value.as_str().map(|t| t.trim().to_string()).ok_or_else(|| format!("“{key}” is text."));
    let texts = |key: &str, value: &Value| -> Result<Vec<String>, String> {
        match value {
            Value::Null => Ok(Vec::new()),
            Value::Array(items) => items.iter().map(|v| v.as_str().map(|t| t.trim().to_string()).ok_or_else(|| format!("“{key}” is a list of texts."))).collect::<Result<Vec<String>, String>>().map(|all| all.into_iter().filter(|t| !t.is_empty()).collect()),
            _ => Err(format!("“{key}” is a list of texts.")),
        }
    };
    let mut out = Vec::new();
    for (key, value) in changes {
        let setting = match key.as_str() {
            "realtime" | "muted" | "background" | "microphone" | "camera" | "screen" | "clipboard" | "discard" => SettingValue::Bool(value.as_bool().ok_or_else(|| format!("“{key}” is true or false."))?),
            "name" => SettingValue::Text(one_line(&text(key, value)?)),
            "url" => {
                let url = text(key, value)?;
                if !url.starts_with("https://") || sioul_core::sites::host_of(&url).is_empty() || url.contains(char::is_whitespace) {
                    return Err("“url” is an https:// address: a site's sign-in never travels in clear.".into());
                }
                SettingValue::Text(url)
            }
            "kind" => {
                let kind = text(key, value)?.to_lowercase();
                if !sioul_core::sites::TYPES.contains(&kind.as_str()) {
                    return Err(format!("“kind” is one of {}.", sioul_core::sites::TYPES.join(", ")));
                }
                SettingValue::Text(kind)
            }
            "area" => {
                let area = text(key, value)?;
                if area.is_empty() {
                    SettingValue::Text(String::new())
                } else {
                    SettingValue::Text(sioul_core::areas::Area::parse(&area).ok_or_else(|| "“area” is work, admin, household or leisure, joined by + (admin+leisure); \"\" as its type goes.".to_string())?.id())
                }
            }
            "categories" => SettingValue::Texts(texts(key, value)?),
            "announced_by" => {
                let domains: Vec<String> = texts(key, value)?.into_iter().map(|d| d.trim_start_matches('@').to_lowercase()).collect();
                if domains.iter().any(|d| d.contains(char::is_whitespace) || !d.contains('.')) {
                    return Err("“announced_by” holds domains, as example.org.".into());
                }
                SettingValue::Texts(domains)
            }
            _ => return Err(format!("“{}” is not a site's setting.", one_line(key))),
        };
        out.push((if key == "kind" { "site".to_string() } else { key.clone() }, setting));
    }
    Ok(out)
}

/// A site's settings written into `path`, each as the Sites page writes it (`config::set_value`, `site.<id>.<key>`).
pub(super) fn site_written(path: &Path, id: &str, settings: &[(String, SettingValue)]) -> Result<(), String> {
    for (key, value) in settings {
        sioul_core::config::set_value(path, &format!("site.{id}.{key}"), value)?;
    }
    Ok(())
}

pub fn update_site(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed_line("site")?;
    let id = wanted.strip_prefix("sioul:site/").unwrap_or(&wanted).to_string();
    let given = fields_needed(args, "site", "sites")?;
    let (open, kept) = open_sites(s);
    let Some(site) = open.iter().find(|site| site.id == id) else {
        return Err(if kept > 0 { access::kept("This site, if it is one,") } else { format!("No site “{}”: `sites` gives them, each by its address.", one_line(&id)) });
    };
    let ties = LocalLinks::default_path();
    let record = site_record(site, &LocalLinks::load(&ties), super::mask::of(s));
    let mut changes = super::fields::changed("site", &record, &given)?;
    if changes.is_empty() {
        return Ok(Answer { text: told(None), data: json!({ "site": links::site_uri(&id), "changed": false, "fields": record }) });
    }
    // Whom it is opened for: a tie of this device's, written apart from config.toml.
    let person = changes.remove("person").map(|value| site_person_asked(&value)).transpose()?;
    let line = s.say("agent-site-changed", &[("site", one_line(&site.name))]);
    // Its fields in config.toml and its person's tie, one change with one Undo (review 55–56 R56-7).
    let mut steps: Vec<(std::path::PathBuf, Box<dyn FnOnce() -> Result<(), String> + '_>)> = Vec::new();
    if !changes.is_empty() {
        let settings = site_settings(&changes)?;
        let path = writable_config(s)?;
        let (at, id) = (path.clone(), id.clone());
        steps.push((path, Box::new(move || site_written(&at, &id, &settings))));
    }
    if let Some(person) = person {
        let (at, id) = (ties.clone(), id.clone());
        steps.push((ties.clone(), Box::new(move || LocalLinks::change(&at, |local| sioul_core::persons::tie_site(local, &id, &person)).map(|_| ()))));
    }
    let said = super::settings::changes_and_say(steps, &line)?;
    Ok(Answer { text: told(said.clone()), data: json!({ "site": links::site_uri(&id), "changed": said.is_some() }) })
}

pub fn add_site(s: &Session, args: &Args) -> Result<Answer, String> {
    let name = args.needed_line("name")?;
    let url = args.needed_line("url")?;
    let given = super::fields::given(args)?.unwrap_or_default();
    if given.contains_key("name") || given.contains_key("url") {
        return Err("“name” and “url” are given as arguments, not in `fields` too (given twice).".into());
    }
    // The fields over a new site's: read only ones refused, as for a site that is.
    let mut changes = super::fields::changed("site", &Map::new(), &given)?;
    // Whom it is opened for: a tie of this device's, made once the site is.
    let person = changes.remove("person").map(|value| site_person_asked(&value)).transpose()?.filter(|p| !p.is_empty());
    let mut settings = site_settings(&json!({ "url": url.clone() }).as_object().cloned().unwrap_or_default())?;
    settings.extend(site_settings(&changes)?);
    let base = sioul_core::config::slug(&name);
    let base = if base.is_empty() { "site".to_string() } else { base };
    let id = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|id| s.config.site(id).is_none()).unwrap_or(base);
    let path = writable_config(s)?;
    let line = s.say("agent-site-made", &[("site", one_line(&name))]);
    let said = change_and_say(
        &path,
        || -> Result<(), String> {
            sioul_core::config::add_site_as(&path, &id, &name, &url, "", "", &[], &[])?;
            site_written(&path, &id, &settings)
        },
        |_| line.clone(),
    )?;
    if let Some(person) = person {
        let ties = LocalLinks::default_path();
        change_and_say(&ties, || LocalLinks::change(&ties, |local| sioul_core::persons::tie_site(local, &id, &person)), |_| line.clone())?;
    }
    Ok(Answer { text: told(said.clone()), data: json!({ "site": links::site_uri(&id), "id": id, "changed": said.is_some() }) })
}
