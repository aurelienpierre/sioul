// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Notes: a folder of Markdown files, read the way Obsidian reads a vault.
//!
//! - **Links between notes**: `[[wikilinks]]` (`[[note]]`, `[[note#heading]]`,
//!   `[[note|shown as]]`, found by name anywhere in the vault) and ordinary
//!   Markdown links (`[text](../admin/letters.md#2)`, relative to the note).
//! - **Links to everything else**: `mid:` for a message (RFC 2392), `sioul:`
//!   for a task, an event, a contact, a draft (`links`), web addresses, files.
//! - **Links that come back**: every note that links to this one.
//! - **Tags**: `#tag` in the text, and `tags:` in the front matter.
//! - **Front matter**: the YAML block at the top, read for `title`, `tags`,
//!   `aliases` and links (`task:`, `event:`, `mail:` …).
//! - **Checkboxes**: `- [ ] line`, ready to become tasks.
//!
//! The folder is yours (the notes folder, docs/notes-folder.md). Sioul reads it,
//! and writes only the notes you write or make from it.

#[allow(unused_imports)]
use crate::files::Probe as _;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Folders never read: tools' own, and hidden ones.
const SKIPPED: &[&str] = &["node_modules", "target", ".git", ".obsidian", ".trash"];

/// Whether a file or folder of the notes named `name` is never read: a
/// hidden one, or a tool's own folder (`SKIPPED`). The walk and the
/// window's watch leave out the same ones (review 50, R50-13: the watch
/// watched `node_modules` and `target`, and counted them toward its most).
pub fn skipped_name(name: &str) -> bool {
    name.starts_with('.') || SKIPPED.contains(&name)
}

/// Sioul's own folders (settings, data, state, cache; a mounted store's too) that lie under a
/// notes folder at `root`: never notes, since Sioul's own records lie there, whatever their
/// names (on Windows and macOS no dot hides them under the home). None when the root itself
/// lies inside them: the person's own choice, after the trade-off the window shows.
pub fn own_folders_beneath(root: &Path) -> Vec<PathBuf> {
    let at = crate::sealed::files::normal(root);
    let tops = crate::sealed::files::sioul_folders();
    if tops.iter().any(|top| at.starts_with(top)) {
        return Vec::new();
    }
    tops.into_iter().filter(|top| top.starts_with(&at)).collect()
}

/// Whether `path` is one of `own` (`own_folders_beneath`) or lies inside it.
pub fn in_own_folders(own: &[PathBuf], path: &Path) -> bool {
    !own.is_empty() && {
        let path = crate::sealed::files::normal(path);
        own.iter().any(|top| path.starts_with(top))
    }
}

/// A link found in a note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct NoteLink {
    /// Another note: `sioul:note/<path>`; else the address as written (`mid:…`, `sioul:task/…`, `https://…`).
    pub target: String,
    /// "#heading" in the target, without the "#".
    pub anchor: String,
    /// The link's text.
    pub text: String,
    /// Its line, from 1.
    pub line: usize,
}

/// A checkbox line: `- [ ] call the CAF`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Checkbox {
    pub line: usize,
    pub done: bool,
    pub text: String,
}

/// What a file of the vault is: a Markdown note, or a picture, a PDF, a
/// sound (an audio memo) kept beside the notes, read here and linked the
/// same way; or an office document (a text, a spreadsheet, a presentation,
/// a book: one a site offered and you filed in Notes, docs/sites.md,
/// "Downloads"), named and tied like any note, opened in another program.
/// Any other file is not a note.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteKind {
    #[default]
    Text,
    Image,
    Pdf,
    Audio,
    Document,
}

/// The office documents Notes show (`NoteKind::Document`): LibreOffice's,
/// Microsoft Office's, RTF and EPUB. Never a program.
pub const DOCUMENTS: &[&str] = &["odt", "ods", "odp", "odg", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "rtf", "epub"];

/// The largest text file that is a note (2 MiB): read whole each time the
/// notes are loaded, a larger one would slow every load. A file a site
/// offers above it is not filed in Notes (docs/sites.md, "Downloads").
pub const TEXT_NOTE_BYTES: u64 = 2 * 1024 * 1024;

/// The kind of a file by its extension; None for files the vault leaves out:
/// a name without an extension, an office suite's lock ("~$report.docx"),
/// an editor's backup ("plan.md~"), and every kind not named here. Text notes are Markdown, whether named `.md` (Obsidian's way)
/// or `.txt` (Nextcloud Notes' default, Markdown all the same).
pub fn kind_of_file(name: &str) -> Option<NoteKind> {
    let last = name.rsplit('/').next().unwrap_or(name);
    if last.starts_with("~$") || last.ends_with('~') {
        return None;
    }
    let extension = last.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())?.1.to_lowercase();
    Some(match extension.as_str() {
        "md" | "txt" => NoteKind::Text,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" => NoteKind::Image,
        "pdf" => NoteKind::Pdf,
        "mp3" | "ogg" | "oga" | "opus" | "m4a" | "aac" | "wav" | "flac" | "webm" | "3gp" | "amr" => NoteKind::Audio,
        other if DOCUMENTS.contains(&other) => NoteKind::Document,
        _ => return None,
    })
}

/// A text note's name without its extension: "letters.md" and "letters.txt"
/// both give "letters"; any other name is given back as it is.
pub fn text_stem(name: &str) -> &str {
    for extension in [".md", ".txt"] {
        let cut = name.len().saturating_sub(extension.len());
        if name.len() > extension.len() && name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(extension) {
            return &name[..cut];
        }
    }
    name
}

/// A folder of the notes as Sioul names it beside the notes' own names
/// (`changes::said_of`, the window's watch): its path in the notes and a
/// `/` ("admin/letters/"). The kept reading looks at such a name once, as a
/// folder: there, it is among the notes' folders; gone, it leaves them with
/// what was below it (`kept`). Review 52, R52-1 and R52-4: a folder made,
/// renamed, moved or removed was said without names, which walked the notes
/// whole, seconds on a phone.
pub fn folder_named(path: &str) -> String {
    format!("{}/", path.trim_end_matches('/'))
}

/// The names of a folder moved from `path` to `new_path` and of what it
/// held, for `changes::said_of`: the folder and each folder below it, from
/// and to (`folder_named`), and each note moved, from and to.
fn moved_names(vault: &Vault, path: &str, new_path: &str, moved: &[(String, String)]) -> Vec<String> {
    let prefix = format!("{path}/");
    let mut names = vec![folder_named(path), folder_named(new_path)];
    for folder in &vault.folders {
        if let Some(rest) = folder.strip_prefix(&prefix) {
            names.push(folder_named(folder));
            names.push(folder_named(&format!("{new_path}/{rest}")));
        }
    }
    for (from, to) in moved {
        names.push(from.clone());
        names.push(to.clone());
    }
    names
}

/// One note, as the index knows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Note {
    /// Its place in the vault, with "/": "admin/letters.md".
    pub path: String,
    /// Markdown, or a picture, a PDF, a sound.
    pub kind: NoteKind,
    /// The front matter's title, else the first heading, else the file's name.
    pub title: String,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub links: Vec<NoteLink>,
    pub checkboxes: Vec<Checkbox>,
    /// The front matter, key by key, each value as a list.
    pub front: BTreeMap<String, Vec<String>>,
    /// Last changed, Unix seconds.
    pub modified: i64,
    /// When it was made, Unix seconds: its front matter's `created`, else
    /// its `date`, when it reads as a date (`front_made`); else the day its
    /// file was made on this device, when the system says it (`Vault::open`,
    /// `Births`); else not known. Never the day it was last changed.
    pub created: Option<i64>,
}

impl Note {
    /// Its address for links: "sioul:note/admin/letters.md".
    pub fn uri(&self) -> String {
        uri_of(&self.path)
    }

    /// Its file name without ".md" or ".txt".
    pub fn stem(&self) -> &str {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        text_stem(name)
    }

    /// Its folder in the vault, "" at the root.
    pub fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }
}

/// Moves a note (or a picture, a PDF, a sound) into the vault's `.trash`,
/// as Obsidian does: out of sight, never lost. Returns where it went.
pub fn trash(root: &Path, path: &str) -> Result<String, String> {
    let path = normalize(path).ok_or_else(|| format!("{path}: outside the notes"))?;
    let mut target = format!(".trash/{path}");
    let mut n = 2;
    while root.join(&target).present() {
        let (stem, extension) = path.rsplit_once('.').unwrap_or((&path, ""));
        target = if extension.is_empty() { format!(".trash/{stem} {n}") } else { format!(".trash/{stem} {n}.{extension}") };
        n += 1;
    }
    let to = root.join(&target);
    if let Some(parent) = to.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    crate::files::rename(root.join(&path), &to).map_err(|e| format!("{path}: {e}"))?;
    Births::moved(&root.join(&path), &to);
    // Named, gone from the notes (the trash is hidden: never named, never read).
    crate::changes::said_of(crate::changes::Kind::Notes, std::slice::from_ref(&path));
    crate::wiring::signals::raise("note");
    Ok(target)
}

/// Puts back a note from the trash, where it was.
pub fn untrash(root: &Path, trashed: &str, path: &str) -> Result<(), String> {
    let relative = normalize(path).ok_or_else(|| format!("{path}: outside the notes"))?;
    let to = root.join(&relative);
    // Only from the vault's own trash.
    let from = normalize(trashed).filter(|t| t.starts_with(".trash/")).ok_or_else(|| format!("{trashed}: outside the notes"))?;
    if to.present() {
        return Err(format!("{path}: taken again"));
    }
    crate::files::rename(root.join(&from), &to).map_err(|e| format!("{path}: {e}"))?;
    Births::moved(&root.join(&from), &to);
    crate::changes::said_of(crate::changes::Kind::Notes, std::slice::from_ref(&relative));
    Ok(())
}

/// A note renamed: its file gets `name` (its extension kept), in the same
/// folder, and the notes that link to it follow: `[[old]]`, `![[old.png]]`,
/// Markdown links by path, `sioul:note/` addresses. Returns its new path and
/// the notes changed.
pub fn rename(vault: &Vault, path: &str, name: &str) -> Result<(String, Vec<String>), String> {
    rename_telling(vault, path, name, &mut |_| {})
}

/// `rename`, `before` told just before the file moves of each note that will, from and to: what has to
/// be kept for what follows, should Sioul stop in between. Not called when nothing moves.
pub fn rename_telling(vault: &Vault, path: &str, name: &str, before: &mut dyn FnMut(&[(String, String)])) -> Result<(String, Vec<String>), String> {
    let note = vault.note(path).ok_or_else(|| format!("{path}: no such note"))?;
    let clean: String = name.trim().chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']') && !c.is_control()).collect();
    // Nothing hidden: a name starting with a dot would take the note out of the list.
    let clean = text_stem(clean.trim().trim_start_matches('.')).trim().to_string();
    if clean.is_empty() {
        return Err(format!("{path}: a note needs a name"));
    }
    let clean = not_a_device(clean);
    let extension = path.rsplit_once('.').map_or("md", |(_, e)| e);
    let folder = note.folder();
    let file = format!("{clean}.{extension}");
    let new_path = if folder.is_empty() { file.clone() } else { format!("{folder}/{file}") };
    if new_path == path {
        return Ok((new_path, Vec::new()));
    }
    if vault.root.join(&new_path).present() {
        return Err(format!("{new_path}: taken"));
    }
    before(&[(path.to_string(), new_path.clone())]);
    crate::files::rename(vault.root.join(path), vault.root.join(&new_path)).map_err(|e| format!("{path}: {e}"))?;
    Births::moved(&vault.root.join(path), &vault.root.join(&new_path));
    // Both its names: the notes changed below name themselves (`write`).
    crate::changes::said_of(crate::changes::Kind::Notes, &[path.to_string(), new_path.clone()]);
    // The ways other notes name it, and what they say now.
    let old_name = path.rsplit('/').next().unwrap_or(path);
    let old_stem = if note.kind == NoteKind::Text { text_stem(old_name) } else { old_name };
    let new_stem = if note.kind == NoteKind::Text { clean.as_str() } else { file.as_str() };
    let mut changed = Vec::new();
    for other in vault.notes.iter().filter(|n| n.kind == NoteKind::Text && n.path != path) {
        let Ok(text) = crate::files::read_to_string(vault.root.join(&other.path)) else { continue };
        let mut next = text.clone();
        for (old, new) in [
            (format!("[[{old_stem}]]"), format!("[[{new_stem}]]")),
            (format!("[[{old_stem}|"), format!("[[{new_stem}|")),
            (format!("[[{old_stem}#"), format!("[[{new_stem}#")),
            (format!("[[{}]]", text_stem(path)), format!("[[{}]]", text_stem(&new_path))),
            (uri_of(path), uri_of(&new_path)),
            (format!("]({})", encode_path(&relative(other.folder(), path))), format!("]({})", encode_path(&relative(other.folder(), &new_path)))),
            (format!("](<{}>)", relative(other.folder(), path)), format!("](<{}>)", relative(other.folder(), &new_path))),
        ] {
            next = next.replace(&old, &new);
        }
        if next != text {
            write(&vault.root, &other.path, &next).map_err(|e| format!("{}: {e}", other.path))?;
            changed.push(other.path.clone());
        }
    }
    Ok((new_path, changed))
}

/// A folder's name made safe on every system: no slash, nothing hidden.
fn folder_name(name: &str) -> Result<String, String> {
    let clean: String = name.trim().chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']')).collect();
    let clean = clean.trim().trim_start_matches('.').trim().to_string();
    if clean.is_empty() { Err(format!("{name}: a folder needs a name")) } else { Ok(not_a_device(clean)) }
}

/// A name Windows keeps for a device ("CON", "NUL", "AUX", "PRN", "COM1",
/// "LPT1"…, whatever follows its first dot) taken out of its way with a "_"
/// before that dot: "Nul.md" would write to no file there, "aux.txt.md" too
/// ("aux_.txt.md" does not), and notes travel between systems.
fn not_a_device(name: String) -> String {
    let at = name.find('.').unwrap_or(name.len());
    let base = name[..at].trim().to_ascii_lowercase();
    let numbered = base.len() == 4 && (base.starts_with("com") || base.starts_with("lpt")) && base.as_bytes()[3].is_ascii_digit();
    if numbered || matches!(base.as_str(), "con" | "prn" | "aux" | "nul") { format!("{}_{}", &name[..at], &name[at..]) } else { name }
}

/// A new folder in `parent` ("" for the top); returns its path.
pub fn make_folder(root: &Path, parent: &str, name: &str) -> Result<String, String> {
    let name = folder_name(name)?;
    let parent = normalize(parent).unwrap_or_default();
    let path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
    if root.join(&path).present() {
        return Err(format!("{path}: taken"));
    }
    crate::files::create_dir_all(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    crate::changes::said_of(crate::changes::Kind::Notes, &[folder_named(&path)]);
    Ok(path)
}

/// A folder renamed in place, its notes with it; the notes that name them by
/// their path follow (`[[folder/note]]`, Markdown links, `sioul:note/`
/// addresses). Returns its new path and each note moved, from and to.
pub fn rename_folder(vault: &Vault, path: &str, name: &str) -> Result<(String, Vec<(String, String)>), String> {
    rename_folder_telling(vault, path, name, &mut |_| {})
}

/// `rename_folder`, `before` told as `rename_telling` tells it.
pub fn rename_folder_telling(vault: &Vault, path: &str, name: &str, before: &mut dyn FnMut(&[(String, String)])) -> Result<(String, Vec<(String, String)>), String> {
    let path = normalize(path).ok_or_else(|| format!("{path}: outside the notes"))?;
    let name = folder_name(name)?;
    let new_path = match path.rsplit_once('/') {
        Some((parent, _)) => format!("{parent}/{name}"),
        None => name,
    };
    if new_path == path {
        return Ok((new_path, Vec::new()));
    }
    if vault.root.join(&new_path).present() {
        return Err(format!("{new_path}: taken"));
    }
    let moved = moved_with(vault, &path, &new_path);
    before(&moved);
    crate::files::rename(vault.root.join(&path), vault.root.join(&new_path)).map_err(|e| format!("{path}: {e}"))?;
    Births::moved(&vault.root.join(&path), &vault.root.join(&new_path));
    // Every name it changed, its folders' too: read by name, never a walk (the notes changed below name themselves).
    crate::changes::said_of(crate::changes::Kind::Notes, &moved_names(vault, &path, &new_path, &moved));
    for other in vault.notes.iter().filter(|n| n.kind == NoteKind::Text) {
        let here = moved.iter().find(|(from, _)| *from == other.path).map_or(other.path.clone(), |(_, to)| to.clone());
        let Ok(text) = crate::files::read_to_string(vault.root.join(&here)) else { continue };
        let mut next = text.clone();
        for (from, to) in &moved {
            for (old, new) in [
                (format!("[[{}]]", text_stem(from)), format!("[[{}]]", text_stem(to))),
                (format!("[[{}|", text_stem(from)), format!("[[{}|", text_stem(to))),
                (uri_of(from), uri_of(to)),
                (format!("]({})", encode_path(&relative(other.folder(), from))), format!("]({})", encode_path(&relative(other.folder(), to)))),
            ] {
                next = next.replace(&old, &new);
            }
        }
        if next != text {
            write(&vault.root, &here, &next)?;
        }
    }
    Ok((new_path, moved))
}

/// The notes of a folder that goes from `path` to `new_path`, each from and to.
fn moved_with(vault: &Vault, path: &str, new_path: &str) -> Vec<(String, String)> {
    let prefix = format!("{path}/");
    vault.notes.iter().filter_map(|n| n.path.strip_prefix(&prefix).map(|rest| (n.path.clone(), format!("{new_path}/{rest}")))).collect()
}

/// Notes moved by Sioul, each from and to (paths in the vault), their files
/// in place already: the text notes that name them follow (`[[folder/note]]`,
/// `sioul:note/` addresses, Markdown links by relative path), and a moved
/// note's own relative links to the notes that stayed are written from its
/// new folder. A short `[[note]]` names a note wherever it is and stays.
/// Returns the notes changed, at their new paths.
fn follow_moves(vault: &Vault, moves: &[(String, String)]) -> Result<Vec<String>, String> {
    let mut changed = Vec::new();
    for other in vault.notes.iter().filter(|n| n.kind == NoteKind::Text) {
        let here = moves.iter().find(|(from, _)| *from == other.path).map_or(other.path.clone(), |(_, to)| to.clone());
        let (was_in, now_in) = (other.folder(), here.rsplit_once('/').map_or("", |(folder, _)| folder));
        let Ok(text) = crate::files::read_to_string(vault.root.join(&here)) else { continue };
        let mut next = text.clone();
        let link = |folder: &str, target: &str| [format!("]({})", encode_path(&relative(folder, target))), format!("](<{}>)", relative(folder, target))];
        for (from, to) in moves {
            for (old, new) in [
                (format!("[[{}]]", text_stem(from)), format!("[[{}]]", text_stem(to))),
                (format!("[[{}|", text_stem(from)), format!("[[{}|", text_stem(to))),
                (format!("[[{}#", text_stem(from)), format!("[[{}#", text_stem(to))),
                (uri_of(from), uri_of(to)),
            ] {
                next = next.replace(&old, &new);
            }
            for (old, new) in link(was_in, from).into_iter().zip(link(now_in, to)) {
                next = next.replace(&old, &new);
            }
        }
        if was_in != now_in {
            for stayed in vault.notes.iter().filter(|n| !moves.iter().any(|(from, _)| *from == n.path)) {
                for (old, new) in link(was_in, &stayed.path).into_iter().zip(link(now_in, &stayed.path)) {
                    next = next.replace(&old, &new);
                }
            }
        }
        if next != text {
            write(&vault.root, &here, &next).map_err(|e| format!("{here}: {e}"))?;
            changed.push(here);
        }
    }
    Ok(changed)
}

/// A folder moved into another (`parent`, "" for the first level), with
/// everything it holds; the notes naming its notes follow (`follow_moves`).
/// Refused into itself or one of its own folders, onto a name taken there.
/// Returns its new path and each note moved, from and to.
pub fn move_folder(vault: &Vault, path: &str, parent: &str) -> Result<(String, Vec<(String, String)>), String> {
    move_folder_telling(vault, path, parent, &mut |_| {})
}

/// `move_folder`, `before` told as `rename_telling` tells it.
pub fn move_folder_telling(vault: &Vault, path: &str, parent: &str, before: &mut dyn FnMut(&[(String, String)])) -> Result<(String, Vec<(String, String)>), String> {
    let path = normalize(path).filter(|p| !p.is_empty()).ok_or_else(|| format!("{path}: outside the notes"))?;
    let parent = if parent.trim().is_empty() { String::new() } else { normalize(parent).ok_or_else(|| format!("{parent}: outside the notes"))? };
    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
    let new_path = if parent.is_empty() { name } else { format!("{parent}/{name}") };
    if new_path == path {
        return Ok((new_path, Vec::new()));
    }
    if parent == path || parent.starts_with(&format!("{path}/")) {
        return Err(format!("{path}: cannot go inside itself"));
    }
    if !crate::files::is_dir(vault.root.join(&path)) {
        return Err(format!("{path}: no such folder"));
    }
    if !parent.is_empty() && !crate::files::is_dir(vault.root.join(&parent)) {
        return Err(format!("{parent}: no such folder"));
    }
    if vault.root.join(&new_path).present() {
        return Err(format!("{new_path}: taken"));
    }
    let moved = moved_with(vault, &path, &new_path);
    before(&moved);
    crate::files::rename(vault.root.join(&path), vault.root.join(&new_path)).map_err(|e| format!("{path}: {e}"))?;
    Births::moved(&vault.root.join(&path), &vault.root.join(&new_path));
    crate::changes::said_of(crate::changes::Kind::Notes, &moved_names(vault, &path, &new_path, &moved));
    follow_moves(vault, &moved)?;
    Ok((new_path, moved))
}

/// A note (or a picture, a PDF, a sound) moved into another folder (`folder`,
/// "" for the notes' own), its name kept; the notes naming it follow, and
/// its own relative links are written from its new folder (`follow_moves`).
/// Refused into a folder that is not there, onto a name taken there.
/// Returns its new path and the notes changed.
pub fn move_note(vault: &Vault, path: &str, folder: &str) -> Result<(String, Vec<String>), String> {
    move_note_telling(vault, path, folder, &mut |_| {})
}

/// `move_note`, `before` told as `rename_telling` tells it.
pub fn move_note_telling(vault: &Vault, path: &str, folder: &str, before: &mut dyn FnMut(&[(String, String)])) -> Result<(String, Vec<String>), String> {
    let note = vault.note(path).ok_or_else(|| format!("{path}: no such note"))?;
    let folder = if folder.trim().is_empty() { String::new() } else { normalize(folder).ok_or_else(|| format!("{folder}: outside the notes"))? };
    if !folder.is_empty() && !crate::files::is_dir(vault.root.join(&folder)) {
        return Err(format!("{folder}: no such folder"));
    }
    let name = note.path.rsplit('/').next().unwrap_or(&note.path).to_string();
    let new_path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
    if new_path == note.path {
        return Ok((new_path, Vec::new()));
    }
    if vault.root.join(&new_path).present() {
        return Err(format!("{new_path}: taken"));
    }
    before(&[(note.path.clone(), new_path.clone())]);
    crate::files::rename(vault.root.join(&note.path), vault.root.join(&new_path)).map_err(|e| format!("{path}: {e}"))?;
    Births::moved(&vault.root.join(&note.path), &vault.root.join(&new_path));
    crate::changes::said_of(crate::changes::Kind::Notes, &[note.path.clone(), new_path.clone()]);
    let changed = follow_moves(vault, &[(note.path.clone(), new_path.clone())])?;
    Ok((new_path, changed))
}

/// An empty folder taken out; one holding anything stays, with why.
pub fn remove_folder(root: &Path, path: &str) -> Result<(), String> {
    let path = normalize(path).filter(|p| !p.is_empty()).ok_or_else(|| format!("{path}: outside the notes"))?;
    let full = root.join(&path);
    let empty = crate::files::read_dir(&full).map_err(|e| format!("{path}: {e}"))?.next().is_none();
    if !empty {
        return Err(format!("{path}: not empty"));
    }
    crate::files::remove_dir(&full).map_err(|e| format!("{path}: {e}"))?;
    crate::changes::said_of(crate::changes::Kind::Notes, &[folder_named(&path)]);
    Ok(())
}

/// What a folder of notes holds, everything below it: its notes (text), its
/// other files (pictures, PDFs, sounds, documents, anything else), and the
/// folders inside it. What deleting it asks about (question 22 of the views'
/// redesign, 22 December 2026).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Holds {
    pub notes: usize,
    pub files: usize,
    pub folders: usize,
}

impl Holds {
    pub fn is_empty(&self) -> bool {
        self.notes + self.files + self.folders == 0
    }
}

/// Every file and every folder under `path`, deepest folders last, as vault paths; hidden ones too.
fn everything_under(root: &Path, path: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    let mut stack = vec![root.join(path)];
    while let Some(dir) = stack.pop() {
        let entries = crate::files::read_dir(&dir).map_err(|e| format!("{path}: {e}"))?;
        // Every entry read, or none: one passed over would stay in a folder about to go (review-1 N1).
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", relative_in(root, &dir)))?;
            let at = entry.path();
            let kind = entry.file_type().map_err(|e| format!("{}: {e}", relative_in(root, &at)))?;
            if kind.present_dir() {
                folders.push(relative_in(root, &at));
                stack.push(at);
            } else {
                files.push(relative_in(root, &at));
            }
        }
    }
    // The deepest first when they are taken out.
    folders.sort_by_key(|f| std::cmp::Reverse(f.matches('/').count()));
    Ok((files, folders))
}

/// What the folder at `path` holds (`Holds`).
pub fn folder_holds(root: &Path, path: &str) -> Result<Holds, String> {
    let path = normalize(path).filter(|p| !p.is_empty()).ok_or_else(|| format!("{path}: outside the notes"))?;
    let (files, folders) = everything_under(root, &path)?;
    let notes = files.iter().filter(|f| kind_of_file(f) == Some(NoteKind::Text)).count();
    Ok(Holds { notes, files: files.len() - notes, folders: folders.len() })
}

/// A folder of notes deleted with what it holds (question 22, accepted 16
/// December 2026): each file goes to the vault's trash one by one, as a note
/// deleted alone does (`trash`: never lost, the rules told of each), then the
/// folders left empty, the deepest first, and the folder itself. Returns what
/// went where, for one Undo (`untrash_folder`). All or nothing: a file that
/// cannot move, or a folder that cannot go (a file written into it meanwhile
/// by a sync, a `.DS_Store`), stops it there, every file that moved is put
/// back and the folder stays (review-1 N1), so nothing is left in the trash
/// without an Undo, and the plain files' server has nothing to be told.
pub fn trash_folder(root: &Path, path: &str) -> Result<TrashedFolder, FolderKept> {
    trash_folder_with(root, path, |dir| crate::files::remove_dir(dir))
}

/// Why a folder's delete stopped and everything went back (`trash_folder`):
/// the reason, and the files that could not come back (their place taken
/// meanwhile, by a sync in that moment), by their place in the trash, so that
/// the window names them apart rather than say everything stayed (review-3 N3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderKept {
    pub why: String,
    /// The vault paths in `.trash` of what stayed there; empty when all came back.
    pub left: Vec<String>,
}

impl std::fmt::Display for FolderKept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.left.is_empty() { write!(f, "{}", self.why) } else { write!(f, "{}; still in the trash: {}", self.why, self.left.join(", ")) }
    }
}

impl FolderKept {
    fn of(why: String) -> FolderKept {
        FolderKept { why, left: Vec::new() }
    }
}

/// `trash_folder`, each emptied folder taken out by `remove` (a test makes it fail).
fn trash_folder_with(root: &Path, path: &str, remove: impl Fn(&Path) -> std::io::Result<()>) -> Result<TrashedFolder, FolderKept> {
    let path = normalize(path).filter(|p| !p.is_empty()).ok_or_else(|| FolderKept::of(format!("{path}: outside the notes")))?;
    let (files, folders) = everything_under(root, &path).map_err(FolderKept::of)?;
    let mut trashed = TrashedFolder { path: path.clone(), files: Vec::new(), folders: folders.clone() };
    // Each folder by its name, as it is once the delete ends or stops (each file names itself, `trash`).
    let named: Vec<String> = folders.iter().chain(std::iter::once(&path)).map(|folder| folder_named(folder)).collect();
    for file in files {
        match trash(root, &file) {
            Ok(to) => trashed.files.push((to, file)),
            Err(e) => {
                let left = put_back(root, &trashed).into_iter().map(|(from, _)| from).collect();
                return Err(FolderKept { why: e, left });
            }
        }
    }
    for folder in folders.iter().chain(std::iter::once(&path)) {
        if let Err(e) = remove(&root.join(folder)) {
            // Everything back where it was, the folders made again as needed; what cannot come
            // back (its place taken meanwhile) stays in the trash, named apart.
            let why = format!("{folder}: {e}");
            crate::changes::said_of(crate::changes::Kind::Notes, &named);
            let left = put_back(root, &trashed).into_iter().map(|(from, _)| from).collect();
            return Err(FolderKept { why, left });
        }
    }
    crate::changes::said_of(crate::changes::Kind::Notes, &named);
    Ok(trashed)
}

/// A folder of notes deleted with what it held: the folder, each file's place
/// in the trash and in the notes (trashed, path), and the folders inside it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrashedFolder {
    pub path: String,
    pub files: Vec<(String, String)>,
    pub folders: Vec<String>,
}

/// A folder deleted with `trash_folder` put back: the folder made again, each
/// file back where it was, its folders made as needed. What cannot come back
/// (its place taken since) stays in the trash and is said.
pub fn untrash_folder(root: &Path, trashed: &TrashedFolder) -> Result<(), String> {
    let problems: Vec<String> = put_back(root, trashed).into_iter().map(|(_, problem)| problem).collect();
    if problems.is_empty() { Ok(()) } else { Err(problems.join("; ")) }
}

/// `untrash_folder`'s acts: each file that could not come back, by its place
/// in the trash, with why.
fn put_back(root: &Path, trashed: &TrashedFolder) -> Vec<(String, String)> {
    let Some(folder) = normalize(&trashed.path).filter(|p| !p.is_empty()) else { return vec![(String::new(), format!("{}: outside the notes", trashed.path))] };
    if let Err(e) = crate::files::create_dir_all(root.join(&folder)) {
        return trashed.files.iter().map(|(from, _)| (from.clone(), format!("{folder}: {e}"))).collect();
    }
    let mut made = vec![folder_named(&folder)];
    for inside in &trashed.folders {
        if let Some(inside) = normalize(inside).filter(|i| i.starts_with(&format!("{folder}/"))) {
            let _ = crate::files::create_dir_all(root.join(&inside));
            made.push(folder_named(&inside));
        }
    }
    // The folders made again by their names, empty ones too (each file names itself, `untrash`).
    crate::changes::said_of(crate::changes::Kind::Notes, &made);
    let mut problems = Vec::new();
    for (from, file) in &trashed.files {
        if let Some(parent) = root.join(file).parent() {
            let _ = crate::files::create_dir_all(parent);
        }
        if let Err(e) = untrash(root, from, file) {
            problems.push((from.clone(), e));
        }
    }
    problems
}

/// The path from a note's folder to another note: "../admin/lease.md".
fn relative(from_folder: &str, to: &str) -> String {
    let from: Vec<&str> = from_folder.split('/').filter(|p| !p.is_empty()).collect();
    let to_parts: Vec<&str> = to.split('/').collect();
    let common = from.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = std::iter::repeat_n("..", from.len() - common).collect();
    parts.extend(&to_parts[common..]);
    parts.join("/")
}

/// A picture's width and height from its first bytes: PNG, GIF, JPEG, WebP.
pub fn image_size(path: &Path) -> Option<(u32, u32)> {
    picture_size(&crate::files::read_head(path, 256 * 1024).ok()?)
}

/// A picture's type ("image/png") by its first bytes, for the four kinds
/// `picture_size` reads; `None` for any other (an SVG, which may load more).
pub fn picture_type(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if head.starts_with(b"GIF8") {
        Some("image/gif")
    } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else if head.starts_with(&[0xff, 0xd8]) {
        Some("image/jpeg")
    } else {
        None
    }
}

/// `image_size` of bytes in memory (a message's picture never touches the disk).
pub fn picture_size(head: &[u8]) -> Option<(u32, u32)> {
    let be16 = |b: &[u8], at: usize| b.get(at..at + 2).map(|x| u32::from(u16::from_be_bytes([x[0], x[1]])));
    let le16 = |b: &[u8], at: usize| b.get(at..at + 2).map(|x| u32::from(u16::from_le_bytes([x[0], x[1]])));
    let be32 = |b: &[u8], at: usize| b.get(at..at + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(head, 16)?, be32(head, 20)?));
    }
    if head.starts_with(b"GIF8") {
        return Some((le16(head, 6)?, le16(head, 8)?));
    }
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        return match head.get(12..16)? {
            b"VP8X" => {
                let three = |at: usize| head.get(at..at + 3).map(|x| u32::from(x[0]) | u32::from(x[1]) << 8 | u32::from(x[2]) << 16);
                Some((three(24)? + 1, three(27)? + 1))
            }
            b"VP8 " => Some((le16(head, 26)? & 0x3fff, le16(head, 28)? & 0x3fff)),
            b"VP8L" => {
                let bits = head.get(21..25).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))?;
                Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            _ => None,
        };
    }
    if head.starts_with(&[0xff, 0xd8]) {
        // The first frame header (SOF0 to SOF15, but not DHT, JPG or DAC) holds the size.
        let mut at = 2;
        while at + 9 < head.len() {
            if head[at] != 0xff {
                at += 1;
                continue;
            }
            let marker = head[at + 1];
            if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
                return Some((be16(head, at + 7)?, be16(head, at + 5)?));
            }
            at += 2 + usize::try_from(be16(head, at + 2)?).ok()?;
        }
    }
    None
}

/// A note's address for links.
pub fn uri_of(path: &str) -> String {
    format!("sioul:note/{}", encode_path(path))
}

/// The vault path of a note's address, when it is one.
pub fn path_of(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("sioul:note/")?;
    let path = decode(rest.split('#').next().unwrap_or(rest));
    // Addresses written before October 2026 carried each byte of an accented
    // name as a letter of its own ("SantÃ©" for "Santé"): read as meant.
    let bytes: Option<Vec<u8>> = path.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect();
    Some(bytes.filter(|b| b.iter().any(|&x| x >= 0x80)).and_then(|b| String::from_utf8(b).ok()).unwrap_or(path))
}

/// Spaces and the few characters a URI cannot hold, percent-encoded; "/" and
/// the letters of every language kept as they are (an IRI, RFC 3987), so that
/// `decode` gives the same path back ("Santé/impôts.md").
pub fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if matches!(c, ' ' | '"' | '#' | '%' | '<' | '>' | '?' | '[' | ']' | '\\' | '^' | '`' | '{' | '|' | '}') || c.is_control() {
            for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A file's address for the window (a picture, a PDF): "file:///home/…", and
/// "file:///C:/Users/…" on Windows, with "/" between its parts and what an
/// address cannot hold ("#", "?", "%", spaces) percent-encoded.
pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy();
    // Windows writes "C:\Users\…" (or "\\?\C:\…"); elsewhere "\" belongs to a name.
    let text = if cfg!(windows) { text.replace('\\', "/").trim_start_matches("//?/").to_string() } else { text.to_string() };
    match text {
        // A share of another computer: "file://server/share/…".
        share if share.starts_with("//") => format!("file:{}", encode_path(&share)),
        rooted if rooted.starts_with('/') => format!("file://{}", encode_path(&rooted)),
        drive => format!("file:///{}", encode_path(&drive)),
    }
}

/// Percent-decoding, as links in Markdown write spaces ("my%20note.md").
pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// The front matter: the lines between a first "---" and the next, read as
/// simple YAML (`key: value`, `key: [a, b]`, `key:` then `- item` lines).
/// Returns it, and the line where the text starts.
pub fn front_matter(text: &str) -> (BTreeMap<String, Vec<String>>, usize) {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let all: Vec<&str> = text.lines().collect();
    if all.first().map(|l| l.trim_end()) != Some("---") {
        return (out, 0);
    }
    let Some(end) = all.iter().skip(1).position(|l| matches!(l.trim_end(), "---" | "...")) else { return (BTreeMap::new(), 0) };
    let mut key: Option<String> = None;
    for line in &all[1..=end] {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let (Some(item), Some(k)) = (trimmed.strip_prefix("- "), key.as_ref()) {
            out.entry(k.clone()).or_default().push(unquote(item));
            continue;
        }
        let Some((k, value)) = trimmed.split_once(':') else { continue };
        let k = k.trim().to_lowercase();
        let value = value.trim();
        key = Some(k.clone());
        let entry = out.entry(k).or_default();
        if let Some(list) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            entry.extend(list.split(',').map(unquote).filter(|v| !v.is_empty()));
        } else if !value.is_empty() {
            entry.push(unquote(value));
        }
    }
    (out, end + 2)
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    let quoted = value.len() >= 2 && ((value.starts_with('"') && value.ends_with('"')) || (value.starts_with('\'') && value.ends_with('\'')));
    if quoted { value[1..value.len() - 1].to_string() } else { value.to_string() }
}

/// Front matter keys whose values are links. `case: housing`, a project by
/// its id alone, is how notes written before the name changed say it; a
/// `project:` key is left alone, as many vaults use it for their own ends.
pub const FRONT_LINKS: &[&str] = &["task", "tasks", "event", "events", "mail", "mails", "contact", "contacts", "draft", "drafts", "links", "related", "case"];

/// Reads one note's text: its title, tags, links and checkboxes. Links are
/// kept as written; `Vault` resolves those that point at notes.
pub fn read(path: &str, text: &str) -> Note {
    let (front, body_start) = front_matter(text);
    let mut note = Note { path: path.to_string(), front: front.clone(), ..Note::default() };
    note.tags.extend(front.get("tags").into_iter().flatten().chain(front.get("tag").into_iter().flatten()).map(|t| t.trim_start_matches('#').to_string()));
    note.aliases.extend(front.get("aliases").into_iter().flatten().chain(front.get("alias").into_iter().flatten()).cloned());
    for key in FRONT_LINKS {
        for value in front.get(*key).into_iter().flatten() {
            let target = if *key == "case" && !value.contains(':') { crate::links::project_uri(value) } else { value.clone() };
            note.links.push(NoteLink { target, anchor: String::new(), text: key.to_string(), line: 1 });
        }
    }
    let mut fenced = false;
    for (n, line) in text.lines().enumerate().skip(body_start) {
        let number = n + 1;
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        if note.title.is_empty()
            && let Some(heading) = trimmed.strip_prefix("# ")
        {
            note.title = heading.trim().to_string();
        }
        if let Some(checkbox) = checkbox(trimmed, number) {
            note.checkboxes.push(checkbox);
        }
        let plain = without_code(line);
        links_in(&plain, number, &mut note.links);
        for tag in tags_in(&plain) {
            if !note.tags.contains(&tag) {
                note.tags.push(tag);
            }
        }
    }
    if let Some(title) = front.get("title").and_then(|t| t.first()) {
        note.title = title.clone();
    }
    if note.title.is_empty() {
        note.title = note.stem().to_string();
    }
    // The zone is asked only of a note that says a date.
    if front.contains_key("created") || front.contains_key("date") {
        note.created = front_made(&front, &crate::zone::current());
    }
    note
}

/// A date of a note's front matter, as the files write them (the budgets'
/// files read the same forms, `budget::dates`): a day (`2026-10-05`), a
/// moment with its offset (`2026-10-05T09:12:00+02:00`, `2026-10-05T07:12Z`),
/// or a moment of the clock (`2026-10-05T09:12`, `2026-10-05 09:12`), read
/// in `zone`, as is a day (its midnight). Unix seconds; None for anything
/// else ("5 October", "soon").
pub fn front_moment(value: &str, zone: &jiff::tz::TimeZone) -> Option<i64> {
    let value = value.trim();
    if let Ok(at) = value.parse::<jiff::Timestamp>() {
        return Some(at.as_second());
    }
    let local = value.parse::<jiff::civil::DateTime>().ok().or_else(|| value.parse::<jiff::civil::Date>().ok().map(|day| day.to_datetime(jiff::civil::Time::midnight())))?;
    local.to_zoned(zone.clone()).ok().map(|at| at.timestamp().as_second())
}

/// When a note was made, by its own front matter: `created`, else `date`,
/// the first that reads as a date (`front_moment`).
pub fn front_made(front: &BTreeMap<String, Vec<String>>, zone: &jiff::tz::TimeZone) -> Option<i64> {
    ["created", "date"].iter().find_map(|key| front.get(*key).and_then(|values| values.first()).and_then(|value| front_moment(value, zone)))
}

/// When a file was made on this device, as its system says it (Linux's
/// `statx`, Windows, macOS); None where it does not know it (Android, some
/// folders). Unix seconds.
pub fn born(metadata: &crate::files::Metadata) -> Option<i64> {
    metadata.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_secs()).ok()).filter(|s| *s > 0)
}

/// The days notes were made, as Sioul's own writes found them. A note
/// written again is written whole beside its place, then moved in
/// (`write`): the system then dates its file as made that moment. The day
/// the file it replaces was made is kept here, by the file's place, so that
/// a note saved today was not "made" today (`Vault::open` takes the
/// earliest). Moved by Sioul (`rename`, `rename_folder`, `trash`,
/// `untrash`), its day follows it. This device's own: `notes-made.toml` in
/// the state folder, never shared (another device's files have days of
/// their own). A file another program writes again the same way (a sync
/// program bringing a new version) is not known here: made, for this
/// device, when that version arrived.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Births {
    /// A file's full path → Unix seconds.
    #[serde(default)]
    pub made: BTreeMap<String, i64>,
}

impl Births {
    /// Where they are kept.
    pub fn path() -> PathBuf {
        crate::config::state_dir().join("notes-made.toml")
    }

    /// As kept, or none.
    pub fn read() -> Births {
        crate::files::read_to_string(Births::path()).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    /// The day `file` was made, as kept.
    pub fn of(&self, file: &Path) -> Option<i64> {
        self.made.get(&file.to_string_lossy().to_string()).copied()
    }

    /// Changed under their own lock, then written, the places no longer
    /// there left out. Nothing is lost but this memory when it cannot be
    /// written: the day falls back to the file's own.
    fn change(change: impl FnOnce(&mut Births)) {
        let path = Births::path();
        // A memory only (above): written without its lock, a day kept may
        // fall back to the file's own.
        crate::filelock::with_lock_or_unlocked(&crate::config::state_dir().join("notes-made"), || {
            let mut births = Births::read();
            let before = births.clone();
            change(&mut births);
            births.made.retain(|file, _| Path::new(file).present());
            if births != before {
                if let Some(parent) = path.parent() {
                    let _ = crate::files::create_dir_all(parent);
                }
                if let Ok(text) = toml::to_string(&births) {
                    let _ = crate::files::write(&path, text);
                }
            }
        });
    }

    /// `file` is about to be replaced by a new one: the day it was made is
    /// kept, or an earlier one already kept.
    fn keep(file: &Path) {
        let Some(day) = crate::files::metadata(file).ok().as_ref().and_then(born) else { return };
        let key = file.to_string_lossy().to_string();
        Births::change(|births| {
            let kept = births.made.entry(key).or_insert(day);
            *kept = (*kept).min(day);
        });
    }

    /// A file or a folder moved from `from` to `to`: the days kept follow.
    fn moved(from: &Path, to: &Path) {
        let (from, to) = (from.to_string_lossy().to_string(), to.to_string_lossy().to_string());
        if !Births::path().present() {
            return;
        }
        Births::change(|births| {
            // Below it, whichever separator its place was joined with ("C:\notes\admin/x.md").
            let below = |key: &str| key.strip_prefix(from.as_str()).is_some_and(|rest| rest.starts_with(['/', std::path::MAIN_SEPARATOR]));
            let moving: Vec<String> = births.made.keys().filter(|k| **k == from || below(k)).cloned().collect();
            for key in moving {
                if let Some(day) = births.made.remove(&key) {
                    births.made.insert(format!("{to}{}", &key[from.len()..]), day);
                }
            }
        });
    }
}

/// `- [ ] text`, `* [x] text`, `1. [ ] text`.
fn checkbox(line: &str, number: usize) -> Option<Checkbox> {
    let rest = line.strip_prefix(['-', '*', '+']).map(str::trim_start).or_else(|| {
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        (digits > 0).then(|| line[digits..].strip_prefix(['.', ')'])).flatten().map(str::trim_start)
    })?;
    let (mark, text) = (rest.get(..3)?, rest.get(3..)?);
    let done = match mark {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let text = text.trim();
    (!text.is_empty()).then(|| Checkbox { line: number, done, text: text.to_string() })
}

/// A line with its `inline code` blanked, so links and tags inside are not taken.
fn without_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
            out.push(' ');
        } else {
            out.push(if in_code { ' ' } else { c });
        }
    }
    out
}

/// Wikilinks and Markdown links in a line.
fn links_in(line: &str, number: usize, out: &mut Vec<NoteLink>) {
    // [[target#anchor|text]], and ![[embedded]].
    let mut rest = line;
    while let Some(open) = rest.find("[[") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("]]") else { break };
        let inner = &after[..close];
        let (target, text) = inner.split_once('|').map_or((inner, inner), |(t, x)| (t, x));
        let (target, anchor) = target.split_once('#').unwrap_or((target, ""));
        if !target.trim().is_empty() || !anchor.is_empty() {
            out.push(NoteLink { target: format!("wiki:{}", target.trim()), anchor: anchor.trim().to_string(), text: text.trim().to_string(), line: number });
        }
        rest = &after[close + 2..];
    }
    // [text](target "title"), [text](<target with spaces>).
    let bytes = line.as_bytes();
    let mut i = 0;
    while let Some(found) = line[i..].find("](") {
        let close_text = i + found;
        let Some(open_text) = line[..close_text].rfind('[') else {
            i = close_text + 2;
            continue;
        };
        let start = close_text + 2;
        let (target, end) = if bytes.get(start) == Some(&b'<') {
            match line[start + 1..].find('>') {
                Some(e) => (&line[start + 1..start + 1 + e], start + 1 + e + 1),
                None => break,
            }
        } else {
            let mut depth = 0;
            let mut end = None;
            for (k, c) in line[start..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' if depth == 0 => {
                        end = Some(start + k);
                        break;
                    }
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            (line[start..end].split(" \"").next().unwrap_or(""), end)
        };
        let target = target.trim();
        if !target.is_empty() {
            let (target, anchor) = match target.split_once('#') {
                Some((t, a)) if !t.contains(':') || t.starts_with("sioul:note/") => (t, a),
                _ => (target, ""),
            };
            out.push(NoteLink { target: target.to_string(), anchor: decode(anchor), text: line[open_text + 1..close_text].trim().to_string(), line: number });
        }
        i = end.max(start);
    }
    // Bare addresses written as they are: <mid:…>, sioul:…
    for word in line.split_whitespace() {
        let word = word.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | ',' | ';' | '.'));
        if (word.starts_with("mid:") || word.starts_with("sioul:")) && !out.iter().any(|l| l.line == number && l.target == word) {
            out.push(NoteLink { target: word.to_string(), anchor: String::new(), text: String::new(), line: number });
        }
    }
}

/// `#tag` and `#nested/tag`: after a space or at the start, not all digits, not a heading.
fn tags_in(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c != '#' || (i > 0 && !chars[i - 1].is_whitespace()) {
            continue;
        }
        let tag: String = chars[i + 1..].iter().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/')).collect();
        if !tag.is_empty() && !tag.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '/') && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

/// Every note of a vault, with what links where.
/// A file of the notes as a walk found it (`Vault::walk`), not read yet.
#[derive(Debug, Clone)]
pub struct Listed {
    pub path: PathBuf,
    /// Its path in the notes, `/` between folders.
    pub relative: String,
    /// Its file's name.
    pub name: String,
    pub kind: NoteKind,
    /// What the walk's listing said of it: when it changed and was made, its size.
    pub metadata: Option<crate::files::Metadata>,
}

/// The notes folder as one walk found it.
#[derive(Debug, Clone, Default)]
pub struct Walk {
    pub files: Vec<Listed>,
    /// Every folder, empty ones too, as `Vault::folders`.
    pub folders: Vec<String>,
}

/// A path under `root` as the notes name it: `/` between folders.
fn relative_in(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/")
}

impl Listed {
    /// The file at `relative` under `root` as a walk would list it (`Vault::walk`'s
    /// rules: a file, of a kind the notes hold, in no hidden or tools' folder);
    /// none otherwise. One look at one file: a note named by its writer.
    pub fn at(root: &Path, relative: &str) -> Option<Listed> {
        let parts: Vec<&str> = relative.split('/').collect();
        if parts.iter().any(|part| part.is_empty() || part.starts_with('.') || SKIPPED.contains(part)) || crate::storage::is_own_list(Path::new(relative)) {
            return None;
        }
        let name = parts.last()?.to_string();
        let kind = kind_of_file(&name)?;
        let path = parts.iter().fold(root.to_path_buf(), |path, part| path.join(part));
        if in_own_folders(&own_folders_beneath(root), &path) {
            return None;
        }
        let metadata = crate::files::symlink_metadata(&path).ok().filter(|m| m.file_type().present_file())?;
        Some(Listed { path, relative: relative.to_string(), name, kind, metadata: Some(metadata) })
    }

    /// Its note as its text says (`read`), not dated yet; a picture, a PDF
    /// or a sound by its name. None when a text's file does not read.
    pub fn parsed(&self) -> Option<Note> {
        if self.kind == NoteKind::Text {
            let text = crate::files::read_to_string(&self.path).ok()?;
            Some(read(&self.relative, &text))
        } else {
            let title = self.name.rsplit_once('.').map_or(self.name.as_str(), |(stem, _)| stem).to_string();
            Some(Note { path: self.relative.clone(), kind: self.kind, title, ..Note::default() })
        }
    }

    /// When its file was last changed, Unix seconds (0 unknown), as the walk's look says.
    pub fn modified_secs(&self) -> i64 {
        self.metadata.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
    }

    /// When its file was made, as the walk's look says (`born`).
    pub fn born_secs(&self) -> Option<i64> {
        self.metadata.as_ref().and_then(born)
    }

    /// `note` with when it was last changed and made, from the walk's look
    /// at its file and the days kept (`Births`): its own front matter's day first.
    pub fn dated(&self, note: Note, root: &Path, births: &Births) -> Note {
        dated_at(note, self.modified_secs(), self.born_secs(), root, births)
    }
}

/// `note` dated: changed at `modified`, its file made at `born` (Unix
/// seconds), or an earlier day kept when Sioul wrote it again (`births`);
/// its own front matter's day first. The kept index dates a note it keeps
/// so, from the numbers its last look took (`kept`).
pub fn dated_at(mut note: Note, modified: i64, born: Option<i64>, root: &Path, births: &Births) -> Note {
    note.modified = modified;
    if note.created.is_none() {
        // Its file's day, or an earlier one kept when Sioul wrote it again.
        let kept = births.of(&root.join(&note.path));
        note.created = match (born, kept) {
            (Some(file), Some(kept)) => Some(file.min(kept)),
            (file, kept) => file.or(kept),
        };
    }
    note
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Vault {
    pub root: PathBuf,
    pub notes: Vec<Note>,
    /// Every folder, empty ones too: "admin", "admin/letters".
    pub folders: Vec<String>,
}

/// One listing of the notes folder (16 December 2026): every entry of every
/// folder, its kind, a file's metadata, and each folder's own, made once by
/// whichever of its readers walks first, then handed to the others as a
/// value: the local index (`walk_of_notes`, the notes as `Vault::walk` finds
/// them), the window's watch (from that walk), and the sharing's first look
/// at the notes (each folder's time, entries and files). Hidden folders and
/// tools' own (`node_modules`, `target`) are not gone into, as none of its
/// readers goes into them; links are never followed.
#[derive(Debug, Clone, Default)]
pub struct RawListing {
    pub root: PathBuf,
    pub dirs: BTreeMap<PathBuf, RawDir>,
}

/// One folder of a `RawListing`.
#[derive(Debug, Clone, Default)]
pub struct RawDir {
    /// What the folder itself said when listed (its time read before its entries).
    pub metadata: Option<crate::files::Metadata>,
    /// Whether it read whole: its listing and every entry's kind.
    pub whole: bool,
    pub entries: Vec<RawEntry>,
}

/// One entry of a folder: its name as the system gave it, its kind, and a file's metadata from the listing.
#[derive(Debug, Clone)]
pub struct RawEntry {
    pub name: std::ffi::OsString,
    pub kind: RawKind,
    pub metadata: Option<crate::files::Metadata>,
}

/// What an entry is, as its folder's listing says (a link never followed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    Folder,
    File,
    Link,
    Other,
}

impl RawListing {
    /// The folder at `root` listed now, once.
    pub fn walk(root: &Path) -> RawListing {
        let mut listing = RawListing { root: root.to_path_buf(), dirs: BTreeMap::new() };
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let metadata = crate::files::metadata(&dir).ok();
            let mut raw = RawDir { metadata, whole: true, entries: Vec::new() };
            match crate::files::read_dir(&dir) {
                Err(_) => raw.whole = false,
                Ok(entries) => {
                    for entry in entries {
                        let Ok(entry) = entry else {
                            raw.whole = false;
                            continue;
                        };
                        let Ok(kind) = entry.file_type() else {
                            raw.whole = false;
                            continue;
                        };
                        let name = entry.file_name();
                        let kind = if kind.is_symlink() {
                            RawKind::Link
                        } else if kind.present_dir() {
                            RawKind::Folder
                        } else if kind.present_file() {
                            RawKind::File
                        } else {
                            RawKind::Other
                        };
                        let metadata = (kind == RawKind::File).then(|| entry.metadata().ok()).flatten();
                        let text = name.to_string_lossy();
                        if kind == RawKind::Folder && !text.starts_with('.') && !matches!(&*text, "node_modules" | "target") {
                            stack.push(entry.path());
                        }
                        raw.entries.push(RawEntry { name, kind, metadata });
                    }
                }
            }
            listing.dirs.insert(dir, raw);
        }
        listing
    }

    /// A file's metadata as its folder's listing gave it.
    pub fn file(&self, path: &Path) -> Option<&crate::files::Metadata> {
        let (dir, name) = (path.parent()?, path.file_name()?);
        self.dirs.get(dir)?.entries.iter().find(|e| e.kind == RawKind::File && e.name.as_os_str() == name)?.metadata.as_ref()
    }

    /// The folder `dir` taken out, as a change there was told: its readers list it themselves again.
    pub fn forget(&mut self, dir: &Path) {
        self.dirs.remove(dir);
    }

    /// The notes as `Vault::walk` finds them, from this listing, nothing asked
    /// of the disk; none when a folder it would go into is not in it (taken
    /// out, `forget`): then the folder is walked itself.
    pub fn walk_of_notes(&self) -> Option<Walk> {
        let root = &self.root;
        let own = own_folders_beneath(root);
        let mut walk = Walk::default();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let listed = self.dirs.get(&dir)?;
            for entry in &listed.entries {
                let name = entry.name.to_string_lossy().to_string();
                if name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
                    continue;
                }
                let path = dir.join(&entry.name);
                match entry.kind {
                    // Sioul's own folders under the root are never notes (`own_folders_beneath`).
                    RawKind::Folder if in_own_folders(&own, &path) => {}
                    RawKind::Folder => {
                        walk.folders.push(relative_in(root, &path));
                        stack.push(path);
                    }
                    RawKind::File => {
                        if let Some(file_kind) = kind_of_file(&name)
                            && !crate::storage::is_own_list(Path::new(&relative_in(root, &path)))
                        {
                            walk.files.push(Listed { relative: relative_in(root, &path), metadata: entry.metadata.clone(), path, name, kind: file_kind });
                        }
                    }
                    RawKind::Link | RawKind::Other => {}
                }
            }
        }
        Some(walk)
    }
}

impl Vault {
    /// Reads every Markdown file under `root`, and lists the pictures, PDFs
    /// and sounds beside them; hidden folders and tools' own are skipped.
    /// When each was last changed and made come with the one look at its
    /// file the list already takes (`DirEntry::metadata`: one `statx` on
    /// Linux gives both).
    pub fn open(root: &Path) -> Vault {
        let births = Births::read();
        let walk = Vault::walk(root);
        let notes = walk.files.iter().filter_map(|file| Some(file.dated(file.parsed()?, root, &births))).collect();
        Vault::of_notes(root, notes, walk.folders)
    }

    /// The files and folders under `root` as `open` finds them, no file read:
    /// the kept index's look at the notes (docs/database.md, "The local index").
    pub fn walk(root: &Path) -> Walk {
        // Sioul's own folders under the root are never notes: its records lie there.
        let own = own_folders_beneath(root);
        let mut walk = Walk::default();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = crate::files::read_dir(&dir) else { continue };
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if skipped_name(&name) {
                    continue;
                }
                let Ok(kind) = entry.file_type() else { continue };
                if kind.present_dir() && in_own_folders(&own, &path) {
                    continue;
                }
                if kind.present_dir() {
                    walk.folders.push(relative_in(root, &path));
                    stack.push(path);
                } else if kind.present_file()
                    && let Some(file_kind) = kind_of_file(&name)
                    && !crate::storage::is_own_list(Path::new(&relative_in(root, &path)))
                {
                    walk.files.push(Listed { relative: relative_in(root, &path), metadata: entry.metadata().ok(), path, name, kind: file_kind });
                }
            }
        }
        walk
    }

    /// The notes of `root` in their one order, their links made into vault
    /// paths (`resolve_all`).
    pub fn of_notes(root: &Path, notes: Vec<Note>, folders: Vec<String>) -> Vault {
        let mut vault = Vault::unresolved(root, notes, folders);
        vault.resolve_all();
        vault
    }

    /// `of_notes` before its links are made into vault paths: sorted by
    /// path, case aside, then as written (two notes whose names differ by
    /// case alone keep one order whatever the disk lists first).
    pub fn unresolved(root: &Path, mut notes: Vec<Note>, mut folders: Vec<String>) -> Vault {
        // Each key made once, not at each comparison.
        notes.sort_by_cached_key(|n| (n.path.to_lowercase(), n.path.clone()));
        folders.sort_by_cached_key(|f| (f.to_lowercase(), f.clone()));
        Vault { root: root.to_path_buf(), notes, folders }
    }

    /// Links to notes, made into vault paths: "wiki:letters" and "../admin/letters.md" → "sioul:note/admin/letters.md".
    fn resolve_all(&mut self) {
        let resolved: Vec<Vec<NoteLink>> = self.notes.iter().map(|note| self.resolved_links(note)).collect();
        for (note, links) in self.notes.iter_mut().zip(resolved) {
            note.links = links;
        }
    }

    /// A note's links, those to notes made into vault paths (`resolve_all`,
    /// one note): what they become reads only the notes' paths and aliases
    /// (`resolve`), so a note whose text alone changed is resolved alone.
    pub fn resolved_links(&self, note: &Note) -> Vec<NoteLink> {
        note.links
            .iter()
            .map(|link| {
                let mut link = link.clone();
                if let Some(path) = self.resolve(note.folder(), &link.target) {
                    link.target = uri_of(&path);
                }
                link
            })
            .collect()
    }

    /// The vault path a link from a note in `folder` points at, when it is a note.
    pub fn resolve(&self, folder: &str, target: &str) -> Option<String> {
        if let Some(name) = target.strip_prefix("wiki:") {
            return self.by_name(folder, name);
        }
        if let Some(path) = path_of(target) {
            return self.notes.iter().any(|n| n.path == path).then_some(path);
        }
        if target.contains(':') || target.starts_with('/') {
            return None;
        }
        let decoded = decode(target);
        let joined = normalize(&if folder.is_empty() { decoded.clone() } else { format!("{folder}/{decoded}") })?;
        let candidates = [joined.clone(), format!("{joined}.md"), format!("{joined}.txt")];
        candidates.into_iter().find(|c| self.notes.iter().any(|n| &n.path == c))
    }

    /// Obsidian's rule for `[[name]]`: a path that ends with it, the same
    /// folder first, then the shortest path; an alias otherwise.
    fn by_name(&self, folder: &str, name: &str) -> Option<String> {
        let wanted = text_stem(name.trim()).to_lowercase();
        if wanted.is_empty() {
            return None;
        }
        let matches = |n: &&Note| {
            let path = n.path.to_lowercase();
            let path = text_stem(&path);
            path == wanted || path.ends_with(&format!("/{wanted}"))
        };
        let mut found: Vec<&Note> = self.notes.iter().filter(matches).collect();
        if found.is_empty() {
            found = self.notes.iter().filter(|n| n.aliases.iter().any(|a| a.to_lowercase() == wanted)).collect();
        }
        found.sort_by_key(|n| (n.folder() != folder, n.path.matches('/').count(), n.path.len()));
        found.first().map(|n| n.path.clone())
    }

    pub fn note(&self, path: &str) -> Option<&Note> {
        self.notes.iter().find(|n| n.path == path)
    }

    /// The notes that link to this one, with the line of each link.
    pub fn backlinks(&self, path: &str) -> Vec<(&Note, &NoteLink)> {
        let uri = uri_of(path);
        self.notes.iter().filter(|n| n.path != path).flat_map(|n| n.links.iter().filter(|l| l.target == uri).map(move |l| (n, l))).collect()
    }

    /// The notes of `kinds` found by `query`: those whose title, path and
    /// tags hold every word, case and accents aside; then, with `texts` (how
    /// a text note's text is read, `search_text`), the text notes whose title,
    /// path, tags and text hold them together. Found by their name first,
    /// then by their text, each newest first (last changed); one found by its
    /// text carries the line that holds the words (`line_holding`). A note
    /// whose text does not read is found by its name alone. An empty query
    /// finds every note of `kinds`. The window, `sioul notes` and the agents'
    /// `search_notes` all ask this.
    pub fn find<'a>(&'a self, query: &str, kinds: Kinds, texts: Option<&dyn Fn(&Note) -> Option<String>>) -> Vec<Found<'a>> {
        let words = query_words(query);
        let (mut by_name, mut by_text) = (Vec::new(), Vec::new());
        for note in self.notes.iter().filter(|n| kinds.keeps(n.kind)) {
            let name = folded(&format!("{} {} {}", note.title, note.path, note.tags.join(" ")));
            let left: Vec<&str> = words.iter().map(String::as_str).filter(|w| !name.contains(w)).collect();
            if left.is_empty() {
                by_name.push(Found { note, by: FoundBy::Name, line: String::new() });
                continue;
            }
            let Some(read) = texts.filter(|_| note.kind == NoteKind::Text) else { continue };
            if let Some(line) = read(note).and_then(|text| line_holding(&text, &left)) {
                by_text.push(Found { note, by: FoundBy::Text, line });
            }
        }
        for found in [&mut by_name, &mut by_text] {
            found.sort_by(|a, b| b.note.modified.cmp(&a.note.modified).then_with(|| a.note.path.cmp(&b.note.path)));
        }
        by_name.extend(by_text);
        by_name
    }

    /// Whether a note of `kinds` is one the search finds by its name alone
    /// (a PDF, a sound): the window then says so under what it found.
    pub fn names_only(&self, kinds: Kinds) -> bool {
        self.notes.iter().any(|n| kinds.keeps(n.kind) && matches!(n.kind, NoteKind::Pdf | NoteKind::Audio))
    }

    /// A note's Markdown with its `[[wikilinks]]` made ordinary links to the
    /// notes they find (`sioul:note/…`), so they can be rendered and followed;
    /// one that finds nothing stays as typed. Code is left alone.
    pub fn with_links(&self, folder: &str, body: &str) -> String {
        let mut out = String::with_capacity(body.len());
        let mut fenced = false;
        for line in body.split_inclusive('\n') {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
            }
            if fenced || !line.contains("[[") {
                out.push_str(line);
                continue;
            }
            let mut rest = line;
            while let Some(open) = rest.find("[[") {
                let after = &rest[open + 2..];
                let Some(close) = after.find("]]") else { break };
                let inner = &after[..close];
                let (target, shown) = inner.split_once('|').unwrap_or((inner, inner));
                let (name, anchor) = target.split_once('#').unwrap_or((target, ""));
                // An embed (![[…]]): a picture shows, sized to the page; anything else is a link.
                let embed = open > 0 && rest[..open].ends_with('!');
                let start = if embed { open - 1 } else { open };
                out.push_str(&rest[..start]);
                match self.by_name(folder, name) {
                    Some(path) if embed && self.note(&path).is_some_and(|n| n.kind == NoteKind::Image) => {
                        out.push_str(&self.picture(&path));
                    }
                    Some(path) => {
                        let anchor = if anchor.is_empty() { String::new() } else { format!("#{}", encode_path(anchor)) };
                        out.push_str(&format!("[{}](<{}{anchor}>)", shown.trim(), uri_of(&path)));
                    }
                    None => out.push_str(&rest[start..open + 2 + close + 2]),
                }
                rest = &after[close + 2..];
            }
            out.push_str(rest);
        }
        out
    }

    /// A picture of the vault as HTML, at most 560 pixels wide.
    fn picture(&self, path: &str) -> String {
        let file = self.root.join(path);
        let url = file_url(&file);
        match image_size(&file) {
            Some((width, height)) if width > 0 => {
                let shown = width.min(560);
                format!("<img src=\"{url}\" width=\"{shown}\" height=\"{}\">", u64::from(height) * u64::from(shown) / u64::from(width))
            }
            _ => format!("<img src=\"{url}\" width=\"560\">"),
        }
    }

    /// Where a note's file is.
    pub fn file(&self, path: &str) -> Option<PathBuf> {
        let normal = normalize(path)?;
        Some(self.root.join(normal))
    }
}

/// What the Notes page's Type keeps: text notes, sounds, PDFs, the others
/// (pictures and office documents), or several of them at once (22 December
/// 2026: several ticked show what is of any one of them); none ticked,
/// every type (`Kinds::All`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kinds(u8);

#[allow(non_upper_case_globals)]
impl Kinds {
    /// Every type: none ticked.
    pub const All: Kinds = Kinds(0);
    pub const Text: Kinds = Kinds(1);
    pub const Sound: Kinds = Kinds(2);
    pub const Pdf: Kinds = Kinds(4);
    pub const Other: Kinds = Kinds(8);
    /// Each type ticked alone, by the window's word for it.
    const EACH: [(Kinds, &'static str); 4] = [(Kinds::Text, "text"), (Kinds::Sound, "sound"), (Kinds::Pdf, "pdf"), (Kinds::Other, "other")];

    /// By the window's words for them, separated by commas ("text,pdf"; one
    /// alone as before); any other word is passed over; none, every type.
    pub fn named(name: &str) -> Kinds {
        let bits = name.split(',').map(str::trim).filter_map(|word| Kinds::EACH.iter().find(|(_, w)| *w == word)).fold(0, |bits, (k, _)| bits | k.0);
        // Every type ticked is every type.
        Kinds(if bits == 15 { 0 } else { bits })
    }

    /// The window's words for it, separated by commas; "all" for every type.
    pub fn name(self) -> String {
        if self.0 == 0 {
            return "all".to_string();
        }
        Kinds::EACH.iter().filter(|(k, _)| self.0 & k.0 != 0).map(|(_, w)| *w).collect::<Vec<_>>().join(",")
    }

    /// Whether a note of `kind` shows: of any type ticked, or none ticked.
    pub fn keeps(self, kind: NoteKind) -> bool {
        let of = match kind {
            NoteKind::Text => Kinds::Text,
            NoteKind::Audio => Kinds::Sound,
            NoteKind::Pdf => Kinds::Pdf,
            NoteKind::Image | NoteKind::Document => Kinds::Other,
        };
        self.0 == 0 || self.0 & of.0 != 0
    }
}

/// How a note was found: by its title, path or tags, or by its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FoundBy {
    Name,
    Text,
}

/// A note the search found, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<'a> {
    pub note: &'a Note,
    pub by: FoundBy,
    /// Found by its text: the line that holds the words, as written, on one
    /// line and cut around the first of them (`cut_line`); outside words, to
    /// be shown as plain text. Else empty.
    pub line: String,
}

/// A text, its case and accents aside (`text::fold_char`, one character for
/// one). Most of a note's characters are ASCII: those are lowered as they
/// are, all at once when the whole text is, the others folded one by one
/// (folding is most of the search's time: docs/tasks.md, "Notes").
fn folded(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        out.push(if c.is_ascii() { c.to_ascii_lowercase() } else { crate::text::fold_char(c) });
    }
    out
}

/// The words of a query, folded.
pub fn query_words(query: &str) -> Vec<String> {
    query.split_whitespace().map(folded).collect()
}

/// A text note's text as the search reads it: its file's first
/// `TEXT_NOTE_BYTES` (a larger one is searched that far), its bytes that are
/// no UTF-8 as "�". None when the file does not read now (gone, closed to
/// this user, a drive not plugged in): nothing is asked of the person. The
/// notes folder holds plain files only: notes the sharing seals travel
/// sealed between devices and are written here plain (docs/database.md).
pub fn search_text(file: &Path) -> Option<String> {
    let bytes = crate::files::read_head(file, TEXT_NOTE_BYTES as usize).ok()?;
    Some(String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// The line of `text` to show for `words` (folded) when `text` holds them
/// all: the first line that holds them all, else the first that holds the
/// first of them; cut around the first word found in it. None when the text
/// does not hold every word.
pub fn line_holding(text: &str, words: &[&str]) -> Option<String> {
    let whole = folded(text);
    if !words.iter().all(|w| whole.contains(w)) {
        return None;
    }
    let lines: Vec<(&str, String)> = text.lines().map(|line| (line, folded(line))).collect();
    let (line, low) = lines.iter().find(|(_, low)| words.iter().all(|w| low.contains(w))).or_else(|| lines.iter().find(|(_, low)| words.first().is_some_and(|w| low.contains(w))))?;
    let at = words.iter().filter_map(|w| low.find(w)).min().map_or(0, |byte| low[..byte].chars().count());
    Some(cut_line(line, at))
}

/// How many characters of a line the list shows, and how many before the word.
const LINE_SHOWN: usize = 90;
const LINE_BEFORE: usize = 30;

/// A line on one line (tabs and other control characters made spaces), its
/// blanks at both ends left out, cut to about `LINE_SHOWN` characters, the
/// character at `at` in view with some before it; a cut side ends at a
/// space and says "…".
pub fn cut_line(line: &str, at: usize) -> String {
    let chars: Vec<char> = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let first = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(chars.len());
    let last = chars.iter().rposition(|c| !c.is_whitespace()).map_or(first, |i| i + 1);
    let chars = &chars[first..last];
    let at = at.saturating_sub(first).min(chars.len());
    if chars.len() <= LINE_SHOWN {
        return chars.iter().collect();
    }
    let mut start = at.saturating_sub(LINE_BEFORE).min(chars.len().saturating_sub(LINE_SHOWN));
    // At a word's start: after a space, unless none is near.
    if start > 0 && !chars[start - 1].is_whitespace() {
        start = (start..at).find(|&i| chars[i - 1].is_whitespace()).unwrap_or(start);
    }
    let mut end = (start + LINE_SHOWN).min(chars.len());
    if end < chars.len() && !chars[end].is_whitespace() {
        end = (at.max(start) + 1..end).rev().find(|&i| chars[i].is_whitespace()).unwrap_or(end);
    }
    let shown: String = chars[start..end].iter().collect();
    format!("{}{}{}", if start > 0 { "…" } else { "" }, shown.trim(), if end < chars.len() { "…" } else { "" })
}

/// A heading of a text note, for its outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Heading {
    /// 1 for `#`, to 6 for `######`; 1 and 2 for the underlined forms.
    pub level: u8,
    /// Its words as the note shows them (`**marks**` and links leave their
    /// words), on one line; outside words, to be shown as plain text.
    pub text: String,
    /// Its line in the file, from 1 (the front matter counted).
    pub line: usize,
}

/// A text note's headings, in order: `#` to `######` at a line's start, and
/// the two underlined forms (a line of text over a line of `=` or of `-`),
/// read as the note is drawn (pulldown-cmark, as `compose::markdown_html`,
/// with its options): never in code (fenced or indented), a quote or a list,
/// nor in the front matter; an empty one left out.
pub fn outline(text: &str) -> Vec<Heading> {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let (_, body_start) = front_matter(text);
    let offset: usize = text.split_inclusive('\n').take(body_start).map(str::len).sum();
    let body = &text[offset.min(text.len())..];
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut out = Vec::new();
    // Quotes, lists and footnotes around, and the heading being read: its level, line and words.
    let mut inside = 0usize;
    let mut reading: Option<(u8, usize, String)> = None;
    for (event, range) in Parser::new_ext(body, options).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::FootnoteDefinition(_)) => inside += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::FootnoteDefinition) => inside = inside.saturating_sub(1),
            Event::Start(Tag::Heading { level, .. }) if inside == 0 => {
                let line = text[..offset + range.start].matches('\n').count() + 1;
                reading = Some((level as u8, line, String::new()));
            }
            Event::Text(words) | Event::Code(words) => {
                if let Some((_, _, text)) = reading.as_mut() {
                    text.push_str(&words);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some((_, _, text)) = reading.as_mut() {
                    text.push(' ');
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, line, words)) = reading.take() {
                    let text = words.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !text.is_empty() {
                        out.push(Heading { level, text, line });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Which date the Notes page's dated lists go by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dated {
    /// Last changed (`Note::modified`).
    Changed,
    /// Made (`Note::created`).
    Created,
}

/// A group of a dated list (`When::rank` gives their order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// After today: a date its front matter says, or a clock ahead.
    After,
    Today,
    /// This week, from its Monday, before today.
    Week,
    /// This month, before this week.
    Month,
    /// This year, before this month.
    Year,
    /// A year before this one.
    In(i16),
    /// Not known: last.
    Unknown,
}

impl When {
    /// Its place among the groups: after today first, then today and back
    /// in time, the latest year first, not known last.
    pub fn rank(self) -> (u8, i32) {
        match self {
            When::After => (0, 0),
            When::Today => (1, 0),
            When::Week => (2, 0),
            When::Month => (3, 0),
            When::Year => (4, 0),
            When::In(year) => (5, -i32::from(year)),
            When::Unknown => (6, 0),
        }
    }

    /// The window's word for it: "after", "today", "week", "month", "year",
    /// the year itself ("2025"), "unknown".
    pub fn key(self) -> String {
        match self {
            When::After => "after".into(),
            When::Today => "today".into(),
            When::Week => "week".into(),
            When::Month => "month".into(),
            When::Year => "year".into(),
            When::In(year) => year.to_string(),
            When::Unknown => "unknown".into(),
        }
    }
}

/// The group of a moment (Unix seconds) seen from `now`, in `now`'s zone.
pub fn when(at: Option<i64>, now: &jiff::Zoned) -> When {
    let Some(day) = at.filter(|s| *s > 0).and_then(|s| jiff::Timestamp::from_second(s).ok()).map(|t| t.to_zoned(now.time_zone().clone()).date()) else { return When::Unknown };
    let today = now.date();
    let monday = today.checked_sub(jiff::Span::new().days(i64::from(today.weekday().to_monday_zero_offset()))).unwrap_or(today);
    if day > today {
        When::After
    } else if day == today {
        When::Today
    } else if day >= monday {
        When::Week
    } else if (day.year(), day.month()) == (today.year(), today.month()) {
        When::Month
    } else if day.year() == today.year() {
        When::Year
    } else {
        When::In(day.year())
    }
}

/// Notes as a dated list: by when each was last changed or made, newest
/// first, under their groups (`when`), the groups in order, those not known
/// last; an empty group is not given.
pub fn dated<'a>(notes: impl IntoIterator<Item = &'a Note>, by: Dated, now: &jiff::Zoned) -> Vec<(When, Vec<&'a Note>)> {
    let date = |n: &Note| match by {
        Dated::Changed => Some(n.modified).filter(|s| *s > 0),
        Dated::Created => n.created,
    };
    let mut all: Vec<&Note> = notes.into_iter().collect();
    all.sort_by(|a, b| date(b).cmp(&date(a)).then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase())));
    let mut out: Vec<(When, Vec<&Note>)> = Vec::new();
    for note in all {
        let group = when(date(note), now);
        match out.iter_mut().find(|(g, _)| *g == group) {
            Some((_, notes)) => notes.push(note),
            None => out.push((group, vec![note])),
        }
    }
    out.sort_by_key(|(group, _)| group.rank());
    out
}

/// "a/./b/../c.md" → "a/c.md"; None when it leaves the vault.
pub fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            // On Windows "C:" leads to another drive when joined ("sioul:note/C:/…"
            // from someone else's task), and "note.md:x" to a hidden stream.
            other if cfg!(windows) && other.contains(':') => return None,
            other => parts.push(other),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// A file name for a new note from its title: the title itself, without what
/// file systems refuse.
pub fn file_name(title: &str) -> String {
    let clean: String = title.trim().chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']') || c.is_control() { '-' } else { c }).collect();
    let clean = clean.trim_matches(['.', ' ', '-']).to_string();
    format!("{}.md", if clean.is_empty() { "Note".to_string() } else { not_a_device(clean) })
}

/// Writes a note next to its place, then moves it in.
pub fn write(root: &Path, path: &str, text: &str) -> Result<PathBuf, String> {
    let relative = normalize(path).ok_or_else(|| format!("{path}: outside the notes"))?;
    if kind_of_file(&relative) != Some(NoteKind::Text) {
        return Err(format!("{path}: not a Markdown file"));
    }
    let target = root.join(&relative);
    if let Some(parent) = target.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let extension = target.extension().and_then(|e| e.to_str()).unwrap_or("md");
    let temporary = target.with_extension(format!("{extension}.new"));
    crate::files::write(&temporary, text).map_err(|e| format!("{}: {e}", temporary.display()))?;
    // A new file takes its place: the day the one it replaces was made is kept (`Births`).
    if target.present() {
        Births::keep(&target);
    }
    crate::files::rename(&temporary, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    // A note's writes, its links among them: every view of notes and ties reads them again, and its open note.
    crate::changes::said_of(crate::changes::Kind::Notes, std::slice::from_ref(&relative));
    // The notes' signal for the rules (`wiring::signals`).
    crate::wiring::signals::raise("note");
    Ok(target)
}

/// A note's text written whole over its file (`files::write_whole`: the
/// bytes beside, put on the disk, then renamed over), its file's permissions
/// kept as they were: a tick of its checklist (the Notes page,
/// `checklist::ticked`) changes one character and nothing else of the file.
/// Only an existing note: a missing one is not made by a tick.
pub fn write_whole(root: &Path, path: &str, text: &str) -> Result<PathBuf, String> {
    let relative = normalize(path).ok_or_else(|| format!("{path}: outside the notes"))?;
    if kind_of_file(&relative) != Some(NoteKind::Text) {
        return Err(format!("{path}: not a Markdown file"));
    }
    let target = root.join(&relative);
    let permissions = crate::files::metadata(&target).map_err(|e| format!("{}: {e}", target.display()))?.permissions();
    let extension = target.extension().and_then(|e| e.to_str()).unwrap_or("md");
    let temporary = target.with_extension(format!("{extension}.new"));
    Births::keep(&target);
    crate::files::write_whole(&target, &temporary, text).map_err(|e| format!("{}: {e}", target.display()))?;
    // `write_whole` makes the file the person's alone: a note keeps what it had.
    let _ = crate::files::set_permissions(&target, permissions);
    crate::changes::said_of(crate::changes::Kind::Notes, std::slice::from_ref(&relative));
    crate::wiring::signals::raise("note");
    Ok(target)
}

/// Why a tick of a note's checklist was not written (`tick`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TickRefused {
    /// The file is not as it was shown (another app, the sharing, an agent
    /// changed it), or that line holds no item of the checklist now.
    Changed,
    /// It could not be written: the system's words.
    Failed(String),
}

impl From<crate::filelock::LockRefused> for TickRefused {
    fn from(refused: crate::filelock::LockRefused) -> TickRefused {
        TickRefused::Failed(refused.to_string())
    }
}

/// A box of a note's checklist ticked (the Notes page reads the note and
/// ticks it): under the notes' lock (`with_lock_in`), the file read as bytes
/// and refused unless `shown` says it is still the text that was shown, the
/// item on `line` (from 0) given `mark` (`checklist::ticked`, the writer the
/// agents' `check_item` uses too: one character, the rest byte for byte, its
/// line endings and a byte-order mark included), then written whole
/// (`write_whole`). Returns the text before and after, for Undo (`untick`).
pub fn tick(state: &Path, root: &Path, path: &str, line: usize, mark: impl FnOnce(crate::checklist::Mark) -> crate::checklist::Mark, shown: impl FnOnce(&str) -> bool) -> Result<(String, String), TickRefused> {
    let relative = normalize(path).filter(|p| kind_of_file(p) == Some(NoteKind::Text)).ok_or(TickRefused::Changed)?;
    let file = root.join(relative);
    with_lock_in(state, || {
        let current = crate::files::read(&file).ok().and_then(|bytes| String::from_utf8(bytes).ok()).ok_or(TickRefused::Changed)?;
        if !shown(&current) {
            return Err(TickRefused::Changed);
        }
        let item = crate::checklist::items(&current).into_iter().find(|i| i.line == line).ok_or(TickRefused::Changed)?;
        let after = crate::checklist::ticked(&current, line, mark(item.mark)).map_err(|_| TickRefused::Changed)?;
        if after != current {
            write_whole(root, path, &after).map_err(TickRefused::Failed)?;
        }
        Ok((current, after))
    })
}

/// A tick undone (`tick`'s Undo): the note written back as `before`, only
/// while its file is still `after`, byte for byte; a change since (another
/// tick, another app) is never undone, `Changed`.
pub fn untick(state: &Path, root: &Path, path: &str, before: &str, after: &str) -> Result<(), TickRefused> {
    let relative = normalize(path).ok_or(TickRefused::Changed)?;
    let file = root.join(relative);
    with_lock_in(state, || {
        if crate::files::read(&file).ok().as_deref() != Some(after.as_bytes()) {
            return Err(TickRefused::Changed);
        }
        write_whole(root, path, before).map(drop).map_err(TickRefused::Failed)
    })
}

/// One writer at a time among Sioul's own writers of notes: the window and
/// an agent (`sioul mcp`) each read a note again, change it and write it with
/// this held, so that neither writes an older copy over the other's change,
/// and two new notes never take one name. An advisory lock (`filelock`) on
/// one hidden file of Sioul's state folder (`.notes.lock`), not one beside
/// each note: the notes folder is yours, and a sync app or another editor
/// would carry or show a lock file in each of its folders.
pub fn with_lock<T: crate::filelock::Refusable>(f: impl FnOnce() -> T) -> T {
    with_lock_in(&crate::config::state_dir(), f)
}

/// `with_lock`, its lock in `state` (the tests' own folder).
pub fn with_lock_in<T: crate::filelock::Refusable>(state: &Path, f: impl FnOnce() -> T) -> T {
    crate::filelock::with_lock(&state.join("notes"), f)
}

/// A new note in `folder`, its file named after `name` (`free_path`), holding
/// `text`; the free name found and taken under the notes' lock (`with_lock`):
/// two writers making "Plan" at once make "Plan.md" and "Plan 2.md", and
/// neither is written over. Returns its path in the notes.
pub fn create(root: &Path, folder: &str, name: &str, text: &str) -> Result<String, String> {
    create_in(&crate::config::state_dir(), root, folder, name, text)
}

/// `create`, the lock in `state`.
pub fn create_in(state: &Path, root: &Path, folder: &str, name: &str, text: &str) -> Result<String, String> {
    with_lock_in(state, || {
        let path = free_path(root, folder, name);
        write(root, &path, text).map(|_| path)
    })
}

/// A free path for a new note in `folder`: "Title.md", else "Title 2.md"…
pub fn free_path(root: &Path, folder: &str, title: &str) -> String {
    let name = file_name(title);
    let stem = name.trim_end_matches(".md").to_string();
    let join = |file: &str| if folder.is_empty() { file.to_string() } else { format!("{}/{file}", folder.trim_matches('/')) };
    let mut path = join(&name);
    let mut n = 2;
    while root.join(&path).present() {
        path = join(&format!("{stem} {n}.md"));
        n += 1;
    }
    path
}

/// A new note's text: front matter with its links, a title, then the body.
pub fn new_text(title: &str, front: &[(&str, Vec<String>)], body: &str) -> String {
    let mut out = String::new();
    let filled: Vec<&(&str, Vec<String>)> = front.iter().filter(|(_, v)| !v.is_empty()).collect();
    if !filled.is_empty() {
        out.push_str("---\n");
        for (key, values) in filled {
            if values.len() == 1 {
                out.push_str(&format!("{key}: {}\n", yaml_value(&values[0])));
            } else {
                out.push_str(&format!("{key}:\n"));
                for value in values {
                    out.push_str(&format!("  - {}\n", yaml_value(value)));
                }
            }
        }
        out.push_str("---\n\n");
    }
    out.push_str(&format!("# {}\n\n", title.trim()));
    if !body.trim().is_empty() {
        out.push_str(body.trim_end());
        out.push('\n');
    }
    out
}

/// The text with `uri` among its front matter's `links`; the front matter is
/// made when there is none. Everything else stays as written.
pub fn add_front_link(text: &str, uri: &str) -> String {
    add_front_in(text, FRONT_LINKS, "links", uri)
}

/// The text with `value` added to its front matter's list `key` (a tag
/// under `tags`), as `add_front_link` adds a link; the text as it was when
/// the list holds it already. A rule's tag on a note (`wiring::kept`).
pub fn add_front_item(text: &str, key: &str, value: &str) -> String {
    add_front_in(text, &[key], key, value)
}

/// The text with `uri` added to its front matter's list `key` unless one of `keys` holds it already.
fn add_front_in(text: &str, keys: &[&str], key: &str, uri: &str) -> String {
    let (front, start) = front_matter(text);
    if keys.iter().any(|k| front.get(*k).is_some_and(|values| values.iter().any(|v| v == uri))) {
        return text.to_string();
    }
    let item = format!("  - {}", yaml_value(uri));
    if start == 0 {
        return format!("---\n{key}:\n{item}\n---\n\n{text}");
    }
    let lines: Vec<&str> = text.lines().collect();
    let close = start - 1;
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let at = (1..close).find(|&i| !lines[i].starts_with([' ', '\t']) && lines[i].split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key)));
    match at {
        // `links:` then its items: one more after the last.
        Some(i) if lines[i].split_once(':').is_some_and(|(_, v)| v.trim().is_empty()) => {
            let mut j = i + 1;
            while j < close && lines[j].trim_start().starts_with("- ") {
                j += 1;
            }
            out.insert(j, item);
        }
        // `links: a` or `links: [a, b]`: written again as a list.
        Some(i) => {
            let mut block = vec![format!("{key}:")];
            block.extend(front.get(key).into_iter().flatten().map(|v| format!("  - {}", yaml_value(v))));
            block.push(item);
            out.splice(i..=i, block);
        }
        None => out.splice(close..close, [format!("{key}:"), item]).for_each(drop),
    }
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

/// The text without the front matter links `same` picks, and whether there
/// were any. A link written in the text itself is left: it is the note's words.
pub fn remove_front_link(text: &str, same: impl Fn(&str) -> bool) -> (String, bool) {
    remove_front_in(text, FRONT_LINKS, same)
}

/// The text without `value` in its front matter's list `key`, and whether
/// it was there: `add_front_item`'s way back.
pub fn remove_front_item(text: &str, key: &str, value: &str) -> (String, bool) {
    remove_front_in(text, &[key], |v| v == value)
}

/// The text without the values `same` picks in the front matter lists `keys`.
fn remove_front_in(text: &str, keys: &[&str], same: impl Fn(&str) -> bool) -> (String, bool) {
    let (_, start) = front_matter(text);
    if start == 0 {
        return (text.to_string(), false);
    }
    let close = start - 1;
    let lines: Vec<&str> = text.lines().collect();
    let mut kept: Vec<String> = vec![lines[0].to_string()];
    let mut removed = false;
    let mut key = String::new();
    for line in &lines[1..close] {
        let trimmed = line.trim();
        if let Some(item) = trimmed.strip_prefix("- ") {
            if keys.contains(&key.as_str()) && same(&unquote(item)) {
                removed = true;
                continue;
            }
        } else if let Some((k, value)) = trimmed.split_once(':') {
            key = k.trim().to_lowercase();
            let value = value.trim();
            if keys.contains(&key.as_str()) && !value.is_empty() {
                if let Some(list) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                    let all: Vec<String> = list.split(',').map(unquote).filter(|v| !v.is_empty()).collect();
                    let left: Vec<String> = all.iter().filter(|v| !same(v)).cloned().collect();
                    if left.len() != all.len() {
                        removed = true;
                        if !left.is_empty() {
                            kept.push(format!("{key}: [{}]", left.iter().map(|v| yaml_value(v)).collect::<Vec<_>>().join(", ")));
                        }
                        continue;
                    }
                } else if same(&unquote(value)) {
                    removed = true;
                    continue;
                }
            }
        }
        kept.push(line.to_string());
    }
    if !removed {
        return (text.to_string(), false);
    }
    // A link key left without items goes too.
    let mut tidy: Vec<String> = Vec::new();
    for (i, line) in kept.iter().enumerate() {
        let lone = line.trim_end().strip_suffix(':').is_some_and(|k| keys.contains(&k.trim().to_lowercase().as_str()) && !line.starts_with([' ', '\t']));
        if lone && !kept.get(i + 1).is_some_and(|next| next.trim_start().starts_with("- ")) {
            continue;
        }
        tidy.push(line.clone());
    }
    let rest: Vec<&str> = lines[close..].to_vec();
    // Nothing left in the front matter: it goes, with the empty line after it.
    let mut out: Vec<String> = if tidy.len() == 1 {
        let after: Vec<String> = rest[1..].iter().map(|l| l.to_string()).collect();
        after.into_iter().skip_while(|l| l.trim().is_empty()).collect()
    } else {
        tidy.into_iter().chain(rest.iter().map(|l| l.to_string())).collect()
    };
    if out.is_empty() {
        out.push(String::new());
    }
    let mut joined = out.join("\n");
    if text.ends_with('\n') && !joined.ends_with('\n') {
        joined.push('\n');
    }
    (joined, true)
}

/// A YAML scalar, quoted when it would not read back as written; on one
/// line, as a line break would start another key of the front matter.
/// Where a note's body starts, in bytes: after its front matter and the
/// line that closes it (`front_matter`'s line, counted in bytes, its line
/// endings kept); 0 without one.
pub fn body_start(text: &str) -> usize {
    let (_, line) = front_matter(text);
    text.split_inclusive('\n').take(line).map(str::len).sum()
}

/// A note's body: its text after the front matter, as written.
pub fn body_of(text: &str) -> &str {
    &text[body_start(text)..]
}

/// The text with `body` after its front matter, which stays byte for byte
/// (an agent's change of a note's body, as the Notes page saves a note).
pub fn with_body(text: &str, body: &str) -> String {
    format!("{}{body}", &text[..body_start(text)])
}

/// The text with its front matter's `key` set to `values` (one value on
/// its line, several as a list under it), or taken out when `values` is
/// empty: the key's lines and the items below them replaced where they
/// were, the other keys, their comments and the body as written. A front
/// matter is made when there is none and a value is given; a front matter
/// left without a key keeps its two lines.
pub fn with_front(text: &str, key: &str, values: &[String]) -> String {
    let key = key.trim().to_lowercase();
    let rendered: Vec<String> = match values {
        [] => Vec::new(),
        [one] => vec![format!("{key}: {}", yaml_value(one))],
        many => std::iter::once(format!("{key}:")).chain(many.iter().map(|v| format!("  - {}", yaml_value(v)))).collect(),
    };
    let (_, start) = front_matter(text);
    if start == 0 {
        if rendered.is_empty() {
            return text.to_string();
        }
        return format!("---\n{}\n---\n\n{text}", rendered.join("\n"));
    }
    // The front matter's lines alone; the body after them stays byte for byte.
    let end = body_start(text);
    let lines: Vec<&str> = text[..end].lines().collect();
    let close = start - 1;
    let mut out: Vec<String> = vec![lines[0].to_string()];
    let mut placed = false;
    let mut i = 1;
    while i < close {
        let line = lines[i];
        let named = !line.starts_with([' ', '\t']) && !line.trim_start().starts_with('#') && !line.trim_start().starts_with("- ") && line.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(&key));
        if !named {
            out.push(line.to_string());
            i += 1;
            continue;
        }
        // The key's line, and the items that belong to it.
        i += 1;
        while i < close && !lines[i].trim().is_empty() && (lines[i].starts_with([' ', '\t']) || lines[i].trim_start().starts_with("- ")) {
            i += 1;
        }
        if !placed {
            out.extend(rendered.iter().cloned());
            placed = true;
        }
    }
    if !placed {
        out.extend(rendered.iter().cloned());
    }
    out.push(lines[close].to_string());
    let mut joined = out.join("\n");
    joined.push('\n');
    joined.push_str(&text[end..]);
    joined
}

fn yaml_value(value: &str) -> String {
    let value: String = value.chars().filter(|c| !c.is_control()).collect();
    let value = value.as_str();
    let plain = !value.is_empty() && !value.starts_with([' ', '-', '[', '{', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@', '`']) && !value.contains(": ") && !value.contains(" #") && !value.ends_with(':');
    if plain { value.to_string() } else { format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"")) }
}

#[cfg(test)]
#[path = "notes_find_tests.rs"]
mod find_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Sioul's own folders under a notes folder are never walked, whatever their names (its
    /// records lie there: a letter's text, the record of where secrets go): a notes folder that
    /// holds Sioul's data folder lists its own notes and nothing of Sioul's, by the walk or by a
    /// path; a notes folder inside Sioul's own folders (the person's own choice) is walked whole.
    #[test]
    fn the_notes_walk_passes_over_sioul_s_own_folders() {
        crate::config::stand_ins_only();
        let data = crate::config::data_dir();
        let holder = data.parent().unwrap().to_path_buf();
        let id = std::process::id();
        let mine = holder.join(format!("notes-walk-{id}.md"));
        let records = data.join(format!("records-walk-{id}"));
        let theirs = records.join("letter.txt");
        std::fs::create_dir_all(&records).unwrap();
        std::fs::write(&mine, "# Mine\n").unwrap();
        std::fs::write(&theirs, "A letter's text.").unwrap();
        assert!(own_folders_beneath(&holder).contains(&crate::sealed::files::normal(&data)));
        let walked = Vault::walk(&holder);
        assert!(walked.files.iter().any(|f| f.path == mine), "the notes folder's own note");
        assert!(walked.files.iter().all(|f| !f.path.starts_with(&data)), "nothing of Sioul's own folders");
        let name = data.file_name().unwrap().to_string_lossy().to_string();
        assert!(walked.folders.iter().all(|f| f != &name), "not even its name among the folders");
        assert!(Listed::at(&holder, &format!("{name}/records-walk-{id}/letter.txt")).is_none(), "nor by its path");
        // The person's own choice of a notes folder inside Sioul's: walked whole.
        assert!(own_folders_beneath(&records).is_empty());
        assert!(Vault::walk(&records).files.iter().any(|f| f.path == theirs));
        let _ = std::fs::remove_file(&mine);
        let _ = std::fs::remove_dir_all(&records);
    }

    /// An agent's change of a note's front matter, key by key, and of its
    /// body (step 8 of the plan of 12 December 2026): the key's lines and
    /// items replaced where they were, one value on its line and several as
    /// a list, a key taken out with its items, a front matter made when
    /// there is none; the other keys, their comments and the body byte for
    /// byte, its CRLF line endings kept; read back as written.
    #[test]
    fn a_note_s_front_matter_and_body_are_written_apart() {
        let text = "---\ntitle: Letters\n# my comment\ntags:\n  - admin\n  - post\naliases: [Mail]\n---\r\n\r\n# Letters\r\n\r\nWords.\r\n";
        assert_eq!(body_of(text), "\r\n# Letters\r\n\r\nWords.\r\n");
        let tagged = with_front(text, "tags", &["home".to_string()]);
        assert_eq!(tagged, "---\ntitle: Letters\n# my comment\ntags: home\naliases: [Mail]\n---\n\r\n# Letters\r\n\r\nWords.\r\n");
        assert_eq!(read("a.md", &tagged).tags, ["home"]);
        let listed = with_front(&tagged, "Aliases", &["Mail".to_string(), "Post: letters".to_string()]);
        assert_eq!(front_matter(&listed).0["aliases"], ["Mail", "Post: letters"], "{listed}");
        assert!(listed.contains("aliases:\n  - Mail\n  - \"Post: letters\"\n---"), "{listed}");
        let untitled = with_front(&listed, "title", &[]);
        assert!(!untitled.contains("title:") && untitled.contains("# my comment"), "{untitled}");
        assert_eq!(body_of(&untitled), body_of(text), "the body as it was");
        let added = with_front(&untitled, "created", &["2026-12-14".to_string()]);
        assert!(added.contains("aliases:\n  - Mail\n  - \"Post: letters\"\ncreated: 2026-12-14\n---"), "{added}");
        let bare = "# Plain\n\nNo front matter.\n";
        assert_eq!(with_front(bare, "tags", &[]), bare, "nothing to take out");
        let made = with_front(bare, "tags", &["home".to_string()]);
        assert_eq!(made, "---\ntags: home\n---\n\n# Plain\n\nNo front matter.\n");
        assert_eq!(body_of(&made), "\n# Plain\n\nNo front matter.\n");
        let rewritten = with_body(&tagged, "# Letters\n\nOther words.\n");
        assert_eq!(rewritten, "---\ntitle: Letters\n# my comment\ntags: home\naliases: [Mail]\n---\n# Letters\n\nOther words.\n");
        assert_eq!(with_body(bare, "New.\n"), "New.\n", "no front matter: the body is the text");
    }

    /// The notes as one listing of the folder gives them (`RawListing`, the
    /// one made at start and handed to the folder's other readers) are those
    /// `Vault::walk` finds: every note and folder, hidden ones and tools'
    /// own left out, a link never followed; a folder taken out of the listing
    /// (told of a change) makes it walk again.
    #[test]
    fn the_notes_from_one_listing_are_those_walked() {
        let root = std::env::temp_dir().join(format!("sioul-raw-listing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["admin/old", ".obsidian", "node_modules/x", "empty", "letters"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for (path, text) in [("plan.md", "plan"), ("admin/lease.md", "lease"), ("admin/old/2020.txt", "old"), ("admin/scan.png", "png"), (".obsidian/app.json", "{}"), ("node_modules/x/a.md", "a"), ("notes~", "backup"), ("admin/seal.toml", "seal"), ("letters/2026-10-02-00ab12ef.txt", "a scan's text"), ("letters/mine.txt", "mine")] {
            std::fs::write(root.join(path), text).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("admin"), root.join("linked")).unwrap();
        let view = |walk: &Walk| {
            let mut files: Vec<(String, Option<u64>)> = walk.files.iter().map(|f| (f.relative.clone(), f.metadata.as_ref().map(crate::files::Metadata::len))).collect();
            let mut folders = walk.folders.clone();
            files.sort();
            folders.sort();
            (files, folders)
        };
        let listing = RawListing::walk(&root);
        assert_eq!(view(&listing.walk_of_notes().unwrap()), view(&Vault::walk(&root)));
        let texts: Vec<String> = Vault::walk(&root).files.into_iter().map(|f| f.relative).filter(|p| p.starts_with("letters/")).collect();
        assert_eq!(texts, ["letters/mine.txt"], "the text read from a letter's scan is no note");
        assert!(Listed::at(&root, "letters/2026-10-02-00ab12ef.txt").is_none() && Listed::at(&root, "letters/mine.txt").is_some());
        assert!(listing.file(&root.join("admin/lease.md")).is_some_and(|m| m.len() == 5), "a file's metadata from its folder's listing");
        assert!(listing.dirs.get(&root.join("admin")).is_some_and(|d| d.metadata.is_some() && d.whole), "each folder's own");
        let mut told = listing.clone();
        told.forget(&root.join("admin"));
        assert!(told.walk_of_notes().is_none(), "a folder told of a change: walked again");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A tick and an untick change one byte and keep every other byte of the
    /// file (CRLF, a byte-order mark, no last line break, its permissions); a
    /// file changed since it was shown is refused, nothing written; a box in a
    /// block of code is never ticked; Undo puts the file back only while it
    /// is as the tick left it.
    #[test]
    fn a_tick_is_byte_exact_and_refused_on_a_changed_file() {
        use crate::checklist::{Mark, toggled};
        let dir = std::env::temp_dir().join(format!("sioul-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (root, state) = (dir.join("notes"), dir.join("state"));
        std::fs::create_dir_all(root.join("admin")).unwrap();
        std::fs::create_dir_all(&state).unwrap();
        let text = "\u{feff}# Doctor\r\n\r\nBring:\r\n- [ ] Carte Vitale\r\n  - [x] Old results\r\n\r\n```\r\n- [ ] in code\r\n```\r\n1. [ ] Ask about the dose";
        let file = root.join("admin/Doctor.md");
        std::fs::write(&file, text).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
        let shown = |t: &str| t == text;
        let (before, after) = tick(&state, &root, "admin/Doctor.md", 3, toggled, shown).unwrap();
        assert_eq!(before, text);
        let written = std::fs::read(&file).unwrap();
        assert_eq!(written, after.as_bytes());
        assert_eq!(written.len(), text.len());
        assert_eq!(written.iter().zip(text.as_bytes()).filter(|(a, b)| a != b).count(), 1, "one byte");
        assert!(after.contains("- [x] Carte Vitale\r\n") && after.starts_with('\u{feff}') && after.ends_with("dose"));
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&file).unwrap().permissions()) & 0o777, 0o644, "its permissions kept");
        assert!(!root.join("admin/Doctor.md.new").exists(), "nothing left beside");
        // Unticked: back to the file as it was, byte for byte; a nested and a numbered item too.
        let (_, back) = tick(&state, &root, "admin/Doctor.md", 3, toggled, |t| t == after).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), text.as_bytes());
        assert_eq!(back, text);
        let (_, nested) = tick(&state, &root, "admin/Doctor.md", 4, toggled, shown).unwrap();
        assert!(nested.contains("  - [ ] Old results\r\n"));
        let (_, numbered) = tick(&state, &root, "admin/Doctor.md", 9, |_| Mark::Skipped, |t| t == nested).unwrap();
        assert!(numbered.ends_with("1. [-] Ask about the dose"));
        std::fs::write(&file, text).unwrap();
        // Changed underneath since it was shown: refused, the file untouched.
        std::fs::write(&file, format!("{text}\r\nA line another app added.")).unwrap();
        assert_eq!(tick(&state, &root, "admin/Doctor.md", 3, toggled, shown), Err(TickRefused::Changed));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), format!("{text}\r\nA line another app added."));
        std::fs::write(&file, text).unwrap();
        // A box in a block of code, a line that is no item, a missing note, a path out of the notes: refused.
        for line in [7, 0, 2, 99] {
            assert_eq!(tick(&state, &root, "admin/Doctor.md", line, toggled, shown), Err(TickRefused::Changed), "line {line}");
        }
        assert_eq!(std::fs::read(&file).unwrap(), text.as_bytes());
        assert_eq!(tick(&state, &root, "admin/Gone.md", 3, toggled, shown), Err(TickRefused::Changed));
        assert_eq!(tick(&state, &root, "../outside.md", 3, toggled, shown), Err(TickRefused::Changed));
        // Undo: put back while the file is as the tick left it; never over a change since.
        let (before, after) = tick(&state, &root, "admin/Doctor.md", 3, toggled, shown).unwrap();
        untick(&state, &root, "admin/Doctor.md", &before, &after).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), text.as_bytes());
        let (before, after) = tick(&state, &root, "admin/Doctor.md", 3, toggled, shown).unwrap();
        std::fs::write(&file, format!("{after}\r\nTyped since.")).unwrap();
        assert_eq!(untick(&state, &root, "admin/Doctor.md", &before, &after), Err(TickRefused::Changed));
        assert!(std::fs::read_to_string(&file).unwrap().ends_with("Typed since."), "a change since is never undone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folders_made_renamed_taken_out() {
        let root = std::env::temp_dir().join(format!("sioul-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("admin")).unwrap();
        std::fs::write(root.join("admin/lease.md"), "# Lease\n").unwrap();
        std::fs::write(root.join("index.md"), "See [[admin/lease]] and sioul:note/admin/lease.md.\n").unwrap();
        assert_eq!(make_folder(&root, "admin", "letters").unwrap(), "admin/letters");
        assert!(make_folder(&root, "", "admin").is_err(), "taken");
        let vault = Vault::open(&root);
        assert_eq!(vault.folders, vec!["admin".to_string(), "admin/letters".into()]);
        let (new, moved) = rename_folder(&vault, "admin", "papers").unwrap();
        assert_eq!((new.as_str(), moved), ("papers", vec![("admin/lease.md".to_string(), "papers/lease.md".to_string())]));
        let index = std::fs::read_to_string(root.join("index.md")).unwrap();
        assert!(index.contains("[[papers/lease]]") && index.contains(&uri_of("papers/lease.md")), "{index}");
        assert!(remove_folder(&root, "papers").is_err(), "it holds a note");
        remove_folder(&root, "papers/letters").unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder that holds something (question 22, 22 December 2026): what it
    /// holds counted (notes, other files, folders, hidden ones too); deleted,
    /// each file in the vault's trash under its own path, the folders gone;
    /// one Undo puts every file back, its folders made again; a folder that
    /// is not one of the notes' is refused.
    #[test]
    fn a_folder_that_holds_something_goes_to_the_trash_and_comes_back() {
        let root = std::env::temp_dir().join(format!("sioul-folder-trash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("works/kitchen/old")).unwrap();
        std::fs::write(root.join("works/plumber.md"), "# Plumber\n").unwrap();
        std::fs::write(root.join("works/kitchen/sizes.md"), "2.40 m\n").unwrap();
        std::fs::write(root.join("works/kitchen/plan.pdf"), "%PDF-1.4\n").unwrap();
        std::fs::write(root.join("works/kitchen/.hidden"), "x").unwrap();
        std::fs::write(root.join("keep.md"), "stays\n").unwrap();
        assert_eq!(folder_holds(&root, "works").unwrap(), Holds { notes: 2, files: 2, folders: 2 });
        assert!(folder_holds(&root, "works/kitchen/old").unwrap().is_empty());
        assert!(folder_holds(&root, "../elsewhere").is_err() && trash_folder(&root, "").is_err(), "outside the notes, or the notes themselves");
        let trashed = trash_folder(&root, "works").unwrap();
        assert_eq!(trashed.files.len(), 4, "each file on its own");
        assert!(!root.join("works").exists(), "the folder gone");
        assert!(root.join(".trash/works/kitchen/sizes.md").exists() && root.join(".trash/works/plumber.md").exists(), "in the trash, under its path");
        assert!(root.join("keep.md").exists(), "nothing else touched");
        untrash_folder(&root, &trashed).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("works/kitchen/sizes.md")).unwrap(), "2.40 m\n", "back where it was");
        assert!(root.join("works/kitchen/plan.pdf").exists() && root.join("works/kitchen/.hidden").exists() && root.join("works/plumber.md").exists());
        assert!(!root.join(".trash/works/plumber.md").exists());
        assert_eq!(folder_holds(&root, "works").unwrap(), Holds { notes: 2, files: 2, folders: 2 }, "its empty folder too");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder whose delete stops after its files went to the trash (review-1
    /// N1, T1): a file written into it meanwhile (a sync), or a folder that will
    /// not go, puts every file back where it was, the stray file kept, nothing
    /// left in the trash; a file that cannot move puts back those before it.
    #[test]
    fn a_folder_s_delete_that_stops_late_puts_everything_back() {
        let root = std::env::temp_dir().join(format!("sioul-folder-stops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fill = || {
            std::fs::create_dir_all(root.join("works/kitchen")).unwrap();
            std::fs::write(root.join("works/plumber.md"), "# Plumber\n").unwrap();
            std::fs::write(root.join("works/kitchen/sizes.md"), "2.40 m\n").unwrap();
            std::fs::write(root.join("works/kitchen/plan.pdf"), "%PDF-1.4\n").unwrap();
        };
        let all_back = |why: &str| {
            assert_eq!(std::fs::read_to_string(root.join("works/kitchen/sizes.md")).unwrap(), "2.40 m\n", "{why}");
            assert!(root.join("works/plumber.md").exists() && root.join("works/kitchen/plan.pdf").exists(), "{why}");
            assert!(!root.join(".trash/works/plumber.md").exists() && !root.join(".trash/works/kitchen/sizes.md").exists(), "{why}: nothing of it in the trash");
        };
        // A sync writes a file into the folder between the files' move and the folders' removal.
        fill();
        let stray = root.join("works/.sync-in-progress");
        let late = trash_folder_with(&root, "works", |dir| {
            if dir == root.join("works") {
                std::fs::write(&stray, "x").unwrap();
            }
            std::fs::remove_dir(dir)
        });
        assert!(late.is_err(), "the folder stays: {late:?}");
        all_back("a file written meanwhile");
        assert!(stray.exists(), "the newcomer kept");
        let _ = std::fs::remove_file(&stray);
        // A folder inside that will not go.
        let refused = trash_folder_with(&root, "works", |dir| if dir.ends_with("kitchen") { Err(std::io::Error::other("refused")) } else { std::fs::remove_dir(dir) });
        assert!(refused.as_ref().is_err_and(|e| e.why.contains("works/kitchen") && e.why.contains("refused") && e.left.is_empty()), "{refused:?}");
        all_back("a folder that will not go");
        // Review-3 N3: a file put back in that moment by a sync takes the place of the one in the
        // trash: it stays there, named apart (by its place in the trash), never said as back.
        let retaken = trash_folder_with(&root, "works", |dir| {
            if dir == root.join("works") {
                std::fs::write(root.join("works/plumber.md"), "# From the server\n").unwrap();
                return Err(std::io::Error::other("not empty"));
            }
            std::fs::remove_dir(dir)
        });
        let kept = retaken.unwrap_err();
        assert_eq!(kept.left, vec![".trash/works/plumber.md".to_string()], "{kept:?}");
        assert!(root.join(".trash/works/plumber.md").exists());
        std::fs::remove_file(root.join(".trash/works/plumber.md")).unwrap();
        std::fs::write(root.join("works/plumber.md"), "# Plumber\n").unwrap();
        // Then it goes whole, and comes back whole.
        let trashed = trash_folder(&root, "works").unwrap();
        assert!(!root.join("works").exists());
        untrash_folder(&root, &trashed).unwrap();
        all_back("Undo");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder moved into another, then back to the first level, and a note
    /// moved alone: the notes naming them by path, by address and by a
    /// relative Markdown link follow; a moved note's own relative link to a
    /// note that stayed still leads to it; a short `[[name]]` stays; refused
    /// into itself, into a folder that is not there, onto a name taken.
    #[test]
    fn folders_and_notes_move_with_their_links() {
        let root = std::env::temp_dir().join(format!("sioul-moves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("admin")).unwrap();
        std::fs::create_dir_all(root.join("archive")).unwrap();
        std::fs::write(root.join("admin/lease.md"), "# Lease\nSee [index](../index.md).\n").unwrap();
        std::fs::write(root.join("index.md"), "[[admin/lease]], [[lease]], sioul:note/admin/lease.md, [l](admin/lease.md).\n").unwrap();
        let vault = Vault::open(&root);
        let (new, moved) = move_folder(&vault, "admin", "archive").unwrap();
        assert_eq!((new.as_str(), moved), ("archive/admin", vec![("admin/lease.md".to_string(), "archive/admin/lease.md".to_string())]));
        let index = std::fs::read_to_string(root.join("index.md")).unwrap();
        assert!(index.contains("[[archive/admin/lease]]") && index.contains("[[lease]]") && index.contains(&uri_of("archive/admin/lease.md")) && index.contains("](archive/admin/lease.md)"), "{index}");
        let lease = std::fs::read_to_string(root.join("archive/admin/lease.md")).unwrap();
        assert!(lease.contains("](../../index.md)"), "its own link still leads to the index: {lease}");
        assert!(move_folder(&Vault::open(&root), "archive", "archive/admin").is_err(), "into itself");
        assert!(move_folder(&Vault::open(&root), "archive/admin", "nowhere").is_err(), "no such folder");
        // Back to the first level.
        let (new, _) = move_folder(&Vault::open(&root), "archive/admin", "").unwrap();
        assert_eq!(new, "admin");
        assert!(std::fs::read_to_string(root.join("admin/lease.md")).unwrap().contains("](../index.md)"));
        // A note alone.
        let (new, changed) = move_note(&Vault::open(&root), "admin/lease.md", "archive").unwrap();
        assert_eq!(new, "archive/lease.md");
        assert!(changed.contains(&"index.md".to_string()), "{changed:?}");
        let index = std::fs::read_to_string(root.join("index.md")).unwrap();
        assert!(index.contains("[[archive/lease]]") && index.contains("](archive/lease.md)"), "{index}");
        std::fs::write(root.join("lease.md"), "# Another\n").unwrap();
        assert!(move_note(&Vault::open(&root), "archive/lease.md", "").is_err(), "taken");
        assert!(move_note(&Vault::open(&root), "archive/lease.md", "nowhere").is_err(), "no such folder");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_note_renamed_takes_its_links_along() {
        let dir = std::env::temp_dir().join(format!("sioul-rename-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("admin")).unwrap();
        std::fs::write(dir.join("admin/lease.md"), "# Lease\n").unwrap();
        std::fs::write(dir.join("plan.md"), "See [[lease]], [[lease|the lease]], [[lease#signed]] and [the file](admin/lease.md).\n").unwrap();
        std::fs::write(dir.join("admin/other.md"), "Also <sioul:note/admin/lease.md> and [here](lease.md).\n").unwrap();
        let vault = Vault::open(&dir);
        let (path, changed) = rename(&vault, "admin/lease.md", "Lease 2026").unwrap();
        assert_eq!(path, "admin/Lease 2026.md");
        assert_eq!(changed.len(), 2);
        let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
        assert_eq!(read("plan.md"), "See [[Lease 2026]], [[Lease 2026|the lease]], [[Lease 2026#signed]] and [the file](admin/Lease%202026.md).\n");
        assert_eq!(read("admin/other.md"), "Also <sioul:note/admin/Lease%202026.md> and [here](Lease%202026.md).\n");
        // To the trash, out of the notes, and back.
        let trashed = trash(&dir, &path).unwrap();
        assert_eq!(trashed, ".trash/admin/Lease 2026.md");
        assert!(Vault::open(&dir).note(&path).is_none());
        assert!(untrash(&dir, "../elsewhere.md", "back.md").is_err(), "only from the vault's trash");
        untrash(&dir, &trashed, &path).unwrap();
        assert!(Vault::open(&dir).note(&path).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What `run` said of the notes: every word with names (a word without
    /// them walks the notes), and those names together.
    fn notes_named<R>(run: impl FnOnce() -> R) -> (R, std::collections::BTreeSet<String>) {
        let ((out, ids), kinds) = crate::changes::heard(|| crate::changes::heard_ids(run));
        let said = kinds.iter().filter(|kind| **kind == crate::changes::Kind::Notes).count();
        let named: Vec<&Vec<String>> = ids.iter().filter(|(kind, _)| *kind == crate::changes::Kind::Notes).map(|(_, names)| names).collect();
        assert_eq!(said, named.len(), "every word of the notes names what it changed: {ids:?}");
        (out, named.into_iter().flatten().cloned().collect())
    }

    /// Review 52, R52-4: Sioul's own acts on the notes' structure name every
    /// path they changed, a folder by its path and a `/` (`folder_named`),
    /// so that the window's reading reads those alone and never walks the
    /// notes for them: a folder made, a note renamed and moved, a folder
    /// renamed with an empty folder inside, one moved with its note, an empty
    /// one removed, a note trashed and put back, a folder deleted with what
    /// it holds and put back.
    #[test]
    fn structural_acts_name_what_they_changed() {
        let root = std::env::temp_dir().join(format!("sioul-acts-named-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("trip/photos")).unwrap();
        std::fs::write(root.join("trip/day.md"), "# Day\n").unwrap();
        std::fs::write(root.join("index.md"), "See [[trip/day]].\n").unwrap();
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<std::collections::BTreeSet<String>>();
        let (made, said) = notes_named(|| make_folder(&root, "", "archive").unwrap());
        assert_eq!((made.as_str(), said), ("archive", names(&["archive/"])));
        let (_, said) = notes_named(|| rename(&Vault::open(&root), "trip/day.md", "First day").unwrap());
        assert_eq!(said, names(&["trip/day.md", "trip/First day.md", "index.md"]), "both its names, and the note whose link followed");
        let (_, said) = notes_named(|| move_note(&Vault::open(&root), "trip/First day.md", "archive").unwrap());
        assert_eq!(said, names(&["trip/First day.md", "archive/First day.md", "index.md"]));
        let (_, said) = notes_named(|| rename_folder(&Vault::open(&root), "trip", "voyage").unwrap());
        assert_eq!(said, names(&["trip/", "voyage/", "trip/photos/", "voyage/photos/"]), "the empty folder carried along named too");
        let (_, said) = notes_named(|| move_folder(&Vault::open(&root), "archive", "voyage").unwrap());
        assert_eq!(said, names(&["archive/", "voyage/archive/", "archive/First day.md", "voyage/archive/First day.md", "index.md"]));
        let ((), said) = notes_named(|| remove_folder(&root, "voyage/photos").unwrap());
        assert_eq!(said, names(&["voyage/photos/"]));
        let (trashed, said) = notes_named(|| trash(&root, "voyage/archive/First day.md").unwrap());
        assert_eq!(said, names(&["voyage/archive/First day.md"]), "gone from the notes; the trash, hidden, is never named");
        let ((), said) = notes_named(|| untrash(&root, &trashed, "voyage/archive/First day.md").unwrap());
        assert_eq!(said, names(&["voyage/archive/First day.md"]));
        let (deleted, said) = notes_named(|| trash_folder(&root, "voyage").unwrap());
        assert_eq!(said, names(&["voyage/archive/First day.md", "voyage/archive/", "voyage/"]));
        let ((), said) = notes_named(|| untrash_folder(&root, &deleted).unwrap());
        assert_eq!(said, names(&["voyage/archive/First day.md", "voyage/archive/", "voyage/"]));
        assert_eq!(folder_named("a/b/"), "a/b/");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pictures_pdfs_sounds_and_office_documents_are_notes_too() {
        let dir = std::env::temp_dir().join(format!("sioul-media-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("memos")).unwrap();
        std::fs::write(dir.join("plan.md"), "# Plan\n\n![[scan.png]] and [[memo.ogg]]\n").unwrap();
        // A PNG's first bytes: 1200 × 300.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(1200u32.to_be_bytes());
        png.extend(300u32.to_be_bytes());
        png.extend([8, 2, 0, 0, 0]);
        std::fs::write(dir.join("scan.png"), &png).unwrap();
        std::fs::write(dir.join("memos/memo.ogg"), b"OggS").unwrap();
        std::fs::write(dir.join("form.pdf"), b"%PDF-1.7").unwrap();
        // Nextcloud Notes writes `.txt` by default: Markdown all the same.
        std::fs::write(dir.join("shopping.txt"), "Shopping\n\n- [ ] bread\n").unwrap();
        // An office document: named, tied, opened elsewhere.
        std::fs::write(dir.join("budget.ods"), "a spreadsheet").unwrap();
        // Any other file is not a note: Sioul's own lists, files being written, an office suite's lock, a backup, a system's own, a calendar, a contact.
        std::fs::write(dir.join("~draft.md"), "# A draft\n").unwrap();
        for left in ["data.csv", "sioul-projects.toml", "sioul-cases.toml.before-rename", "plan.md.new", "statement.pdf.crdownload", "~$report.docx", "plan.md~", "desktop.ini", "Makefile", "event.ics", "someone.vcf", "setup.exe"] {
            std::fs::write(dir.join(left), "left out").unwrap();
        }
        let vault = Vault::open(&dir);
        let kinds: Vec<(&str, NoteKind)> = vault.notes.iter().map(|n| (n.path.as_str(), n.kind)).collect();
        assert_eq!(kinds, vec![("budget.ods", NoteKind::Document), ("form.pdf", NoteKind::Pdf), ("memos/memo.ogg", NoteKind::Audio), ("plan.md", NoteKind::Text), ("scan.png", NoteKind::Image), ("shopping.txt", NoteKind::Text), ("~draft.md", NoteKind::Text)]);
        assert_eq!(vault.note("budget.ods").map(|n| n.title.as_str()), Some("budget"));
        // A program is never an office document.
        assert!(DOCUMENTS.iter().all(|d| !crate::links::is_program(&format!("a.{d}"))));
        assert_eq!(vault.note("shopping.txt").map(|n| n.stem()), Some("shopping"));
        assert_eq!(vault.resolve("", "wiki:shopping").as_deref(), Some("shopping.txt"));
        assert!(write(&dir, "shopping.txt", "Shopping\n\n- [x] bread\n").is_ok(), "a .txt note is written back as it is");
        assert!(write(&dir, "data.csv", "x").is_err());
        assert_eq!(vault.note("memos/memo.ogg").map(|n| n.title.as_str()), Some("memo"));
        assert_eq!(image_size(&dir.join("scan.png")), Some((1200, 300)));
        let body = vault.with_links("", "![[scan.png]] and [[memo.ogg]]");
        assert!(body.contains("width=\"560\" height=\"140\""), "{body}");
        assert!(body.contains("[memo.ogg](<sioul:note/memos/memo.ogg>)"), "{body}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn front_links_come_and_go() {
        let bare = "# Plan\n\nText.\n";
        let with = add_front_link(bare, "sioul:task/abc");
        assert_eq!(with, "---\nlinks:\n  - sioul:task/abc\n---\n\n# Plan\n\nText.\n");
        assert_eq!(read("plan.md", &with).front["links"], vec!["sioul:task/abc"]);
        let two = add_front_link(&with, "mid:x@example.org");
        assert_eq!(read("plan.md", &two).front["links"], vec!["sioul:task/abc", "mid:x@example.org"]);
        assert_eq!(add_front_link(&two, "mid:x@example.org"), two, "a link is added once");
        let inline = "---\ntags: [a]\nlinks: [sioul:task/abc]\n---\n# T\n";
        let grown = add_front_link(inline, "sioul:event/e");
        assert_eq!(read("t.md", &grown).front["links"], vec!["sioul:task/abc", "sioul:event/e"]);
        assert!(grown.contains("tags: [a]"), "{grown}");
        let (less, removed) = remove_front_link(&two, |v| v == "sioul:task/abc");
        assert!(removed);
        assert_eq!(read("plan.md", &less).front["links"], vec!["mid:x@example.org"]);
        let (none, _) = remove_front_link(&less, |v| v == "mid:x@example.org");
        assert_eq!(none, bare, "an empty front matter goes");
        let (kept, removed) = remove_front_link("---\ntags: [a]\nevent: sioul:event/e\n---\n# T\n", |v| v == "sioul:event/e");
        assert!(removed);
        assert_eq!(kept, "---\ntags: [a]\n---\n# T\n");
    }

    const LETTERS: &str = "---\ntitle: Outbox\ntags: [admin, letters]\naliases:\n  - Letters\ntask: sioul:task/form\n---\n\n# Every letter\n\n\
        See [the plan](../plan/plan.md#october) and [[Overview]], or [[plan#Money|money]].\n\
        From <mid:abc@caf.example>, about #housing and #health/care, not #1453 nor `#code`.\n\
        - [ ] Call the CAF\n- [x] Print the form\n```\n[[not a link]]\n```\n";

    fn vault() -> Vault {
        let mut notes = vec![
            read("admin/letters.md", LETTERS),
            read("plan/plan.md", "# The plan\n\nBack to [[Letters]].\n"),
            read("Overview.md", "# Overview\n"),
            read("old/Overview.md", "# Old overview\n"),
        ];
        notes.sort_by(|a, b| a.path.cmp(&b.path));
        let mut vault = Vault { root: PathBuf::from("/vault"), notes, folders: Vec::new() };
        vault.resolve_all();
        vault
    }

    #[test]
    fn reads_a_note() {
        let note = read("admin/letters.md", LETTERS);
        assert_eq!(note.title, "Outbox");
        assert_eq!(note.tags, vec!["admin", "letters", "housing", "health/care"]);
        assert_eq!(note.aliases, vec!["Letters"]);
        assert_eq!(note.checkboxes, vec![Checkbox { line: 13, done: false, text: "Call the CAF".into() }, Checkbox { line: 14, done: true, text: "Print the form".into() }]);
        let targets: Vec<&str> = note.links.iter().map(|l| l.target.as_str()).collect();
        assert_eq!(targets, vec!["sioul:task/form", "wiki:Overview", "wiki:plan", "../plan/plan.md", "mid:abc@caf.example"]);
        assert_eq!(note.links[3].anchor, "october");
        assert_eq!((note.links[2].anchor.as_str(), note.links[2].text.as_str()), ("Money", "money"));
    }

    #[test]
    fn links_resolve_and_come_back() {
        let vault = vault();
        let letters = vault.note("admin/letters.md").unwrap();
        let targets: Vec<&str> = letters.links.iter().map(|l| l.target.as_str()).collect();
        // [[Overview]]: the shortest path wins over old/Overview.md.
        assert_eq!(targets, vec!["sioul:task/form", "sioul:note/Overview.md", "sioul:note/plan/plan.md", "sioul:note/plan/plan.md", "mid:abc@caf.example"]);
        // [[Letters]] finds the note by its alias.
        let back: Vec<&str> = vault.backlinks("admin/letters.md").iter().map(|(n, _)| n.path.as_str()).collect();
        assert_eq!(back, vec!["plan/plan.md"]);
        assert_eq!(vault.backlinks("plan/plan.md").len(), 2);
        assert_eq!(vault.find("outbox ADMIN", Kinds::All, None).len(), 1);
        // Several types ticked (22 December 2026): read from the page's words, any of them shows; every one ticked is every type.
        let both = Kinds::named("pdf, text");
        assert!(both.keeps(NoteKind::Text) && both.keeps(NoteKind::Pdf) && !both.keeps(NoteKind::Audio) && !both.keeps(NoteKind::Image));
        assert_eq!((both.name(), Kinds::named("text").name(), Kinds::named("").name(), Kinds::named("nonsense").name()), ("text,pdf".to_string(), "text".to_string(), "all".to_string(), "all".to_string()));
        assert_eq!(Kinds::named("text,sound,pdf,other"), Kinds::All);
        assert!(Kinds::named("other").keeps(NoteKind::Document) && Kinds::All.keeps(NoteKind::Audio));
        assert_eq!(vault.with_links("admin", "See [[plan#Money|money]] and [[nowhere]].\n"), "See [money](<sioul:note/plan/plan.md#Money>) and [[nowhere]].\n");
        assert_eq!(normalize("a/../../b"), None);
    }

    #[test]
    fn new_notes() {
        let text = new_text("Meeting: CAF", &[("event", vec!["sioul:event/abc".into()]), ("tags", vec![])], "Notes here.");
        assert_eq!(text, "---\nevent: sioul:event/abc\n---\n\n# Meeting: CAF\n\nNotes here.\n");
        let note = read("Meeting- CAF.md", &text);
        assert_eq!((note.title.as_str(), note.links[0].target.as_str()), ("Meeting: CAF", "sioul:event/abc"));
        assert_eq!(file_name("Meeting: CAF / 5 Oct"), "Meeting- CAF - 5 Oct.md");
        assert_eq!(path_of(&uri_of("admin/my letters.md")).as_deref(), Some("admin/my letters.md"));
        // Names Windows keeps for its devices: "Nul.md" would be written nowhere there.
        assert_eq!((file_name("Nul"), file_name("com1"), file_name("Console")), ("Nul_.md".to_string(), "com1_.md".to_string(), "Console.md".to_string()));
        assert_eq!(file_name("aux.txt"), "aux_.txt.md", "the name before its first dot is what Windows reads");
        #[cfg(windows)]
        assert_eq!(normalize("C:/Windows/win.ini"), None, "another drive is outside the notes");
        // A line break in a link stays out of the front matter.
        assert_eq!(add_front_link("# T\n", "sioul:task/a\ntitle: x"), "---\nlinks:\n  - \"sioul:task/atitle: x\"\n---\n\n# T\n");
        // Accented names keep their address and come back as they were; so do addresses written before ("SantÃ©").
        assert_eq!(uri_of("Santé/impôts 2025#1.md"), "sioul:note/Santé/impôts%202025%231.md");
        assert_eq!(path_of(&uri_of("Santé/impôts 2025#1.md")).as_deref(), Some("Santé/impôts 2025#1.md"));
        assert_eq!(path_of("sioul:note/Sant\u{c3}\u{a9}.md").as_deref(), Some("Santé.md"));
        // Files as addresses for the window, on every system.
        #[cfg(unix)]
        assert_eq!(file_url(Path::new("/tmp/a b/x#1%.png")), "file:///tmp/a%20b/x%231%25.png");
        #[cfg(windows)]
        assert_eq!(file_url(Path::new(r"C:\Users\a b\x#1.png")), "file:///C:/Users/a%20b/x%231.png");
    }
}
