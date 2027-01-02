// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What an AI agent changed through `sioul mcp`, said in the window (25
//! October 2026): each change the line the window says and the files it
//! wrote, each as it was before and after, so that the window offers Undo
//! and puts them back only while they are still as the agent left them.
//! One line per change in `$XDG_STATE_HOME/sioul/mcp/said.jsonl`, yours
//! alone, never shared; the window reads what was added since it last
//! looked, and takes out what is older than 30 days. What it last said is
//! kept beside (`said.seen`, the newest change's time), so that changes an
//! agent made while the window was closed are said at its next start
//! (`unseen`; 8 December 2026: they were never said before).

#[allow(unused_imports)]
use crate::files::Probe as _;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Kept this long, then taken out by the window: 30 days.
pub const KEPT_MS: i64 = 30 * 86_400_000;

/// A file an agent wrote: its text before (None: there was none) and after (None: it is gone).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChange {
    pub path: PathBuf,
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}

impl FileChange {
    /// The file as it is now, beside what it was: what the change will say.
    pub fn of(path: &Path, before: Option<String>) -> FileChange {
        FileChange { path: path.to_path_buf(), before, after: crate::files::read_to_string(path).ok() }
    }

    /// A file an agent made that is no text (a filled PDF, 14 December
    /// 2026): none before; after, its SHA-256 behind `DIGEST`, so that Undo
    /// takes it away only while its bytes are those the agent left.
    pub fn made(path: &Path) -> FileChange {
        FileChange { path: path.to_path_buf(), before: None, after: digest(path).map(|d| format!("{DIGEST}{d}")) }
    }

    /// A file a change moved from `from` to `to`: Undo moves it back while its
    /// bytes are those moved and nothing took its place. A Sioul from before
    /// 30 December 2026 reads its `after` as a text the file does not hold,
    /// and puts nothing back.
    pub fn moved(from: &Path, to: &Path) -> FileChange {
        FileChange { path: to.to_path_buf(), before: None, after: digest(to).map(|d| format!("{MOVED}{d}:{}", from.display())) }
    }

    /// What a change wrote after `files`, added to them: a file written twice is as it was before
    /// the first and as it is after the last.
    pub fn joined(files: &mut Vec<FileChange>, more: Vec<FileChange>) {
        for change in more {
            match files.iter_mut().find(|f| f.path == change.path) {
                Some(found) => found.after = change.after,
                None => files.push(change),
            }
        }
    }

    /// Where the change took the file from, and its digest then, when it moved it.
    fn moved_from(&self) -> Option<(&str, &Path)> {
        let (digest, from) = self.after.as_deref()?.strip_prefix(MOVED)?.split_once(':')?;
        Some((digest, Path::new(from)))
    }

    /// Whether the file is still as the agent left it: its text, or its digest.
    fn as_left(&self) -> bool {
        if let Some((wanted, from)) = self.moved_from() {
            return digest(&self.path).as_deref() == Some(wanted) && !from.present();
        }
        // Made again from its source by whoever renders it: its source tells whether it changed.
        if self.after.as_deref() == Some(RENDERED) {
            return true;
        }
        match self.after.as_deref().and_then(|a| a.strip_prefix(DIGEST)) {
            Some(wanted) => digest(&self.path).as_deref() == Some(wanted),
            None => crate::files::read_to_string(&self.path).ok() == self.after,
        }
    }
}

/// What a change's `after` says of a collection the change made itself on
/// this device (the bins' agenda), its path being that collection's sync
/// state: the one explicit mark Undo deletes a collection by, once empty,
/// and only one of this device's own (`vdir::LOCAL`), never an account's
/// (review 26, R26-1: a missing state file is never read as « made »).
pub const MADE_COLLECTION: &str = "\u{0}made-collection";

impl FileChange {
    /// The mark of a collection this change made (`MADE_COLLECTION`); None
    /// for an account's, which no Undo ever deletes.
    pub fn made_collection(collection: &crate::vdir::Collection) -> Option<FileChange> {
        (collection.account == crate::vdir::LOCAL).then(|| FileChange { path: collection.state_path(), before: None, after: Some(MADE_COLLECTION.to_string()) })
    }

    /// A file this change rendered from a source it made too (`RENDERED`).
    pub fn rendered(path: &Path) -> FileChange {
        FileChange { path: path.to_path_buf(), before: None, after: Some(RENDERED.to_string()) }
    }

    /// Whether it is the mark of a collection the change made, not a file.
    fn marks_collection(&self) -> bool {
        self.after.as_deref() == Some(MADE_COLLECTION)
    }
}

/// What a change's `after` starts with for a file that is no text, its
/// SHA-256 following: a text never starts with a NUL.
pub const DIGEST: &str = "\u{0}sha256:";

/// What a change's `after` is for a file rendered from a source the same change made (a draft
/// letter's PDF): Undo takes it away with its source, however often it was rendered since.
pub const RENDERED: &str = "\u{0}rendered";

/// What a change's `after` starts with for a file it moved, its SHA-256
/// following, then ":" and where it was.
pub const MOVED: &str = "\u{0}moved-sha256:";

/// A file's SHA-256, in hexadecimal; None when it cannot be read.
fn digest(path: &Path) -> Option<String> {
    use sha2::Digest as _;
    let bytes = crate::files::read(path).ok()?;
    Some(sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

/// One change: when (ms), the line the window says, the files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub at: i64,
    pub line: String,
    #[serde(default)]
    pub files: Vec<FileChange>,
}

/// What an Undo came to (`Said::undo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undone {
    /// Something changed since, or could not be written: nothing is put back.
    Not,
    /// Put back whole.
    Whole,
    /// Put back, but a draft letter's PDF still shows the change undone: it
    /// could not be made again from its source.
    LetterBehind,
}

impl Said {
    /// Put back as `undo` does: whether it was.
    pub fn put_back(&self) -> bool {
        self.undo() != Undone::Not
    }

    /// Its files put back as they were, each only while it is as the agent
    /// left it (a sync, the person, changed none since): whether it was. Nothing
    /// is put back when one changed. The store of meetings' own lines
    /// (`meeting_lines`, a take or a kind on a child's meeting) is put back by
    /// its own writer, entry by entry, under its lock: another meeting's entry
    /// changed since stops nothing (third review of the organizer's door, R9).
    pub fn undo(&self) -> Undone {
        // The clients' ties that followed a note to its new name (`clients::linked::followed_change`)
        // follow it back once the rest is as it was.
        let followed: Vec<(String, String)> = self.files.iter().filter_map(crate::clients::linked::followed_back).collect();
        if !followed.is_empty() {
            let Ok(door) = crate::clients::door::opened() else { return Undone::Not };
            let rest: Vec<FileChange> = self.files.iter().filter(|f| crate::clients::linked::followed_back(f).is_none()).cloned().collect();
            let undone = if rest.is_empty() { Undone::Whole } else { Said { at: self.at, line: self.line.clone(), files: rest }.undo() };
            if undone != Undone::Not && let Err(e) = crate::clients::linked::follow(door.as_ref(), &followed) {
                eprintln!("sioul: agents: the clients' ties to a note put back keep its other name: {e}");
            }
            return undone;
        }
        // A client's record lives in the store (`clients::record::undo_path`): put back through its door.
        let client = |f: &FileChange| crate::clients::record::undone_record(&f.path);
        let clients: Vec<&FileChange> = self.files.iter().filter(|f| client(f).is_some()).collect();
        if !clients.is_empty() {
            let Ok(door) = crate::clients::door::opened() else { return Undone::Not };
            // Every file looked at first, those that are no record too: undone whole or not at all.
            let as_left = self.undoable() && clients.iter().all(|f| client(f).is_some_and(|path| door.read_text(&path).ok().map(|now| now.map(|(text, _)| text)) == Some(f.after.clone())));
            if !as_left {
                return Undone::Not;
            }
            for f in &clients {
                let path = client(f).unwrap_or_default();
                if !crate::clients::record::put_back(door.as_ref(), &path, f.before.as_deref(), f.after.as_deref()).unwrap_or(false) {
                    return Undone::Not;
                }
            }
            if clients.len() == self.files.len() {
                return Undone::Whole;
            }
            return Said { at: self.at, line: self.line.clone(), files: self.files.iter().filter(|f| client(f).is_none()).cloned().collect() }.undo();
        }
        // A collection this change made, by its explicit mark alone (`FileChange::made_collection`: the
        // bins' agenda, review 25 R25-12, review 26 R26-1): its items put back first, then the collection
        // deleted once empty, as the window's own Undo of it does. Only one of this device's own: an
        // account's collection is never deleted by an Undo (its server would lose it at the next sync).
        if self.files.iter().any(FileChange::marks_collection) {
            let made: Vec<crate::vdir::Collection> = self.files.iter().filter(|f| f.marks_collection()).filter_map(|f| crate::vdir::collection_of_state(&f.path)).filter(|c| c.account == crate::vdir::LOCAL).collect();
            let rest = Said { at: self.at, line: self.line.clone(), files: self.files.iter().filter(|f| !f.marks_collection()).cloned().collect() };
            let undone = rest.undo();
            if undone == Undone::Not {
                return undone;
            }
            for collection in &made {
                if !crate::vdir::holds_items(collection) {
                    let _ = crate::vdir::delete_collection(collection);
                }
            }
            return undone;
        }
        let store = |f: &FileChange| crate::meeting_lines::is_store(&f.path);
        // A file of the bookmarks' store (`bookmarks::UNDO_MARK`): through its door, which must be open.
        let in_bookmarks = |f: &FileChange| crate::bookmarks::store_path(&f.path).is_some();
        let door = if self.files.iter().any(in_bookmarks) {
            match crate::bookmarks::opened() {
                Ok(door) => Some(door),
                Err(_) => return Undone::Not,
            }
        } else {
            None
        };
        // As the agent left it: a bookmarks' file read through its door; any other file by
        // its text, or by its digest when it is no text (`FileChange::as_left`).
        let as_left = |f: &FileChange| -> bool {
            match (crate::bookmarks::store_path(&f.path), door.as_ref()) {
                (Some(path), Some(door)) => crate::bookmarks::text_now(door.as_ref(), path).ok().flatten() == f.after,
                _ => f.as_left(),
            }
        };
        if self.files.iter().any(|f| if store(f) { !crate::meeting_lines::as_left(&f.path, f.before.as_deref(), f.after.as_deref()) } else { !as_left(f) }) {
            return Undone::Not;
        }
        // An event among them through the one rule first (`agenda::guard`): one refused, none put back.
        if self.files.iter().filter(|f| !store(f) && !in_bookmarks(f)).any(|f| crate::agenda::guard(&f.path, f.before.as_deref().map_or(crate::agenda::Change::Delete, crate::agenda::Change::Write)).is_err()) {
            return Undone::Not;
        }
        // The store first: changed meanwhile between the look and its lock, nothing else is put back.
        for f in self.files.iter().filter(|f| store(f)) {
            if !crate::meeting_lines::put_back(&f.path, f.before.as_deref(), f.after.as_deref()).unwrap_or(false) {
                return Undone::Not;
            }
        }
        // The files moved, back where they were, before the list that names them there: one that
        // cannot go back sends the others again where the change left them, and nothing is put back.
        let store_again = || {
            for f in self.files.iter().filter(|f| store(f)) {
                let _ = crate::meeting_lines::put_back(&f.path, f.after.as_deref(), f.before.as_deref());
            }
        };
        let moved: Vec<(&Path, &Path)> = self.files.iter().filter_map(|f| f.moved_from().map(|(_, from)| (from, f.path.as_path()))).collect();
        for (at, (from, to)) in moved.iter().enumerate() {
            let made = from.parent().is_none_or(|folder| crate::files::create_dir_all(folder).is_ok());
            if !made || crate::filelock::move_whole(to, from).is_err() {
                for (from, to) in &moved[..at] {
                    let _ = crate::filelock::move_whole(from, to);
                }
                store_again();
                return Undone::Not;
            }
        }
        // One text that cannot be put back: those before it as the change left them again, and the
        // files moved too, so that nothing is half undone. Files that are no text, made by the
        // change, go last: nothing could bring their bytes back.
        let no_text = |f: &FileChange| f.after.as_deref().is_some_and(|a| a.starts_with(DIGEST) || a == RENDERED);
        let texts: Vec<&FileChange> = self.files.iter().filter(|f| !store(f) && f.moved_from().is_none() && !no_text(f)).collect();
        let write = |f: &FileChange, text: Option<&str>| -> Result<(), String> {
            if let (Some(path), Some(door)) = (crate::bookmarks::store_path(&f.path), door.as_ref()) {
                return match text {
                    Some(text) => door.write(path, text.as_bytes(), crate::clients::door::Expect::Any).map(drop).map_err(|e| e.to_string()),
                    // The folders made by the change: the tree says it holds none (`emptied`).
                    None if path == crate::bookmarks::folders_path() => door.write(path, crate::files::list_text(String::new()).as_bytes(), crate::clients::door::Expect::Any).map(drop).map_err(|e| e.to_string()),
                    None => door.remove(path).map(drop).map_err(|e| e.to_string()),
                };
            }
            match text {
                // The configuration through its one writer, which checks it and says the
                // kinds of what changed (a theme an agent set and Undo took back: `Looks`).
                Some(text) if is_config(&f.path) => text.parse::<toml_edit::DocumentMut>().map_err(|e| e.to_string()).and_then(|doc| crate::config::write_document(&f.path, &doc)),
                Some(text) => crate::vdir::write_item(&f.path, text).map_err(|e| e.to_string()),
                // A file of entries made by the change: it stays, and says that it holds none.
                None if emptied(&f.path).is_some() => crate::vdir::write_item(&f.path, &emptied(&f.path).unwrap_or_default()).map_err(|e| e.to_string()),
                // Gone already (made, then moved on by the same change): removed.
                None if !f.path.present() => Ok(()),
                // A draft message: discarded as the person discards one, its copy on the server too.
                None if f.path.parent() == Some(crate::compose::Draft::folder().as_path()) && f.path.extension().is_some_and(|x| x == "toml") => {
                    match crate::compose::Draft::load(&f.path) {
                        Some(draft) => draft.discard(),
                        None => return crate::files::remove_file(&f.path).map_err(|e| e.to_string()),
                    }
                    if f.path.present() { Err("a draft not removed".to_string()) } else { Ok(()) }
                }
                None => crate::vdir::remove_item(&f.path).map_err(|e| e.to_string()),
            }
        };
        for (at, f) in texts.iter().enumerate() {
            if write(f, f.before.as_deref()).is_err() {
                for done in &texts[..at] {
                    let _ = write(done, done.after.as_deref());
                }
                for (from, to) in &moved {
                    let _ = crate::filelock::move_whole(from, to);
                }
                store_again();
                return Undone::Not;
            }
        }
        for f in self.files.iter().filter(|f| !store(f) && f.moved_from().is_none() && no_text(f)) {
            if f.path.present() && crate::files::remove_file(&f.path).is_err() {
                eprintln!("sioul: agents: a file made by a change taken back could not be removed");
            }
        }
        // A turn the change had ended is open again: out of the record.
        crate::turns::put_back(&self.files);
        // A draft letter's source put back: its PDF follows.
        let sources: Vec<&Path> = texts.iter().filter(|f| f.before.is_some()).map(|f| f.path.as_path()).collect();
        let mut undone = Undone::Whole;
        if crate::letter::written::follow_sources(&sources).is_err() {
            eprintln!("sioul: agents: a draft letter put back could not be rendered again");
            undone = Undone::LetterBehind;
        }
        // The rules' list put back (an agent's rule undone): every view of rules told, as its own writer does.
        if self.files.iter().any(|f| f.path == crate::wiring::store::path()) {
            crate::changes::said(crate::changes::Kind::Rules);
        }
        undone
    }

    /// Whether Undo would put it back now, looked at and nothing written:
    /// it says its files, and each is still as the change left it. Undone
    /// once, or written since, it is not.
    pub fn undoable(&self) -> bool {
        !self.files.is_empty()
            && self.files.iter().all(|f| {
                if crate::clients::linked::followed_back(f).is_some() {
                    return crate::clients::door::opened().is_ok();
                }
                if let Some(path) = crate::clients::record::undone_record(&f.path) {
                    return crate::clients::door::opened().ok().and_then(|door| door.read_text(&path).ok()).is_some_and(|now| now.map(|(text, _)| text) == f.after);
                }
                if let Some(path) = crate::bookmarks::store_path(&f.path) {
                    return crate::bookmarks::opened().is_ok_and(|door| crate::bookmarks::text_now(door.as_ref(), path).ok().flatten() == f.after);
                }
                if f.marks_collection() {
                    return f.path.present();
                }
                if crate::meeting_lines::is_store(&f.path) {
                    return crate::meeting_lines::as_left(&f.path, f.before.as_deref(), f.after.as_deref());
                }
                f.as_left()
            })
    }

    /// The kinds its files hold, as putting them back changes them
    /// (`changes::kinds_of_file`): what Undo tells the views, which no
    /// writer of each store said when the files went back raw.
    pub fn kinds(&self) -> std::collections::BTreeSet<crate::changes::Kind> {
        self.files.iter().flat_map(|f| crate::changes::kinds_of_file(&f.path, f.after.as_deref(), f.before.as_deref())).collect()
    }
}

/// What a file of entries that the sharing carries holds once its first one is
/// taken back: one of Sioul's lists, the rules, the line « Where I stopped ».
/// None for any other file, which goes. Gone, such a file reads there as lost
/// or not read, and what was taken back would come back from the other devices.
fn emptied(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    if path == crate::stopped::Stopped::default_path() {
        return toml::to_string(&crate::stopped::Stopped { text: String::new(), at: jiff::Timestamp::now().as_second(), task: String::new() }).ok();
    }
    let lists = [crate::projects::FILE, crate::projects::OLD_FILE, crate::clients::FILE, crate::supplies::FILE, crate::budget::LEDGER, crate::bank::MANIFEST, crate::contracts::MANIFEST, crate::movements::STORE, crate::papers::MANIFEST, crate::letters::MANIFEST];
    (lists.contains(&name) || path == crate::wiring::store::path()).then(|| crate::files::list_text(String::new()))
}

/// Whether `path` is a configuration (`config.toml`): put back through its one writer.
fn is_config(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "config.toml")
}

pub fn path() -> PathBuf {
    crate::config::state_dir().join("mcp").join("said.jsonl")
}

/// A change written, for the window to say: its line, then the journal's
/// stamp beside the kinds' (`changes::JOURNAL`), which the window's watcher
/// is told of; the journal itself is never looked at on a clock.
pub fn note(said: &Said) -> Result<(), String> {
    let path = path();
    let line = serde_json::to_string(said).map_err(|e| e.to_string())? + "\n";
    crate::filelock::with_lock(&path, || crate::calls::append_private(&path, &line))?;
    crate::changes::stamp_journal_in(&crate::changes::stamps_dir()).map_err(|e| e.to_string())
}

/// What was added since `offset` bytes, and the new offset; from the start
/// when the file is shorter (taken out meanwhile).
pub fn since(offset: u64) -> (Vec<Said>, u64) {
    let path = path();
    let Ok(text) = crate::files::read_to_string(&path) else { return (Vec::new(), 0) };
    let len = text.len() as u64;
    let from = if offset > len { 0 } else { offset as usize };
    let added = text.get(from..).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    (added, len)
}

/// Where the window keeps the time of the newest change it said.
pub fn seen_path() -> PathBuf {
    crate::config::state_dir().join("mcp").join("said.seen")
}

/// The time (ms) of the newest change the window said; None when it never kept one.
pub fn seen(seen: &Path) -> Option<i64> {
    crate::files::read_to_string(seen).ok()?.trim().parse().ok()
}

/// The newest change said, at `at` (ms), kept for the next start.
pub fn mark_seen(seen: &Path, at: i64) -> Result<(), String> {
    if let Some(parent) = seen.parent() {
        crate::files::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    crate::files::write(seen, at.to_string()).map_err(|e| e.to_string())
}

/// The changes of `journal` newer than `seen` (ms), oldest first: what an
/// agent changed while the window was not there to say it.
pub fn unseen(journal: &Path, seen: i64) -> Vec<Said> {
    let Ok(text) = crate::files::read_to_string(journal) else { return Vec::new() };
    text.lines().filter_map(|l| serde_json::from_str::<Said>(l).ok()).filter(|s| s.at > seen).collect()
}

/// One line of what agents changed, for the list in Settings ▸ AI agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dated {
    /// When (ms), and the line the window said then.
    pub at: i64,
    pub line: String,
    /// Whether it can still be undone (`Said::undoable`).
    pub undo: bool,
}

/// The lines the list shows at most.
pub const LISTED: usize = 200;

/// What agents changed in the last 30 days, the latest first: this journal's
/// lines, and those of what they asked of mail (`asked`: when, the line),
/// which the window undoes only as it does it.
pub fn dated(said: &[Said], asked: Vec<(i64, String)>, now_ms: i64) -> Vec<Dated> {
    let mut all: Vec<(i64, String, Option<&Said>)> = said.iter().map(|s| (s.at, s.line.clone(), Some(s))).chain(asked.into_iter().map(|(at, line)| (at, line, None))).filter(|(at, line, _)| now_ms - at <= KEPT_MS && !line.trim().is_empty()).collect();
    // The latest written first among those of one moment.
    all.reverse();
    all.sort_by_key(|(at, _, _)| std::cmp::Reverse(*at));
    all.truncate(LISTED);
    all.into_iter().map(|(at, line, said)| Dated { at, line, undo: said.is_some_and(Said::undoable) }).collect()
}

/// Where the files a change took away are kept for its Undo, each in a folder named by its time.
fn set_aside_folder() -> PathBuf {
    path().with_file_name("taken-off")
}

/// A file a change takes away, moved among those kept for its Undo (`KEPT_MS`): what the change
/// says of it, which moves it back where it was.
pub fn set_aside(file: &Path) -> Result<FileChange, String> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let name = file.file_name().ok_or("no name")?;
    let folder = set_aside_folder().join(format!("{}-{}-{}", jiff::Timestamp::now().as_millisecond(), std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    crate::files::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let kept = folder.join(name);
    crate::filelock::move_whole(file, &kept).map_err(|e| e.to_string())?;
    Ok(FileChange::moved(file, &kept))
}

/// What is older than `KEPT_MS` taken out, with the files kept for its Undo; how many changes went.
pub fn trim(now_ms: i64) -> Result<usize, String> {
    for entry in crate::files::read_dir(set_aside_folder()).into_iter().flatten().flatten() {
        let made = entry.file_name().to_string_lossy().split('-').next().and_then(|at| at.parse::<i64>().ok());
        if made.is_some_and(|at| now_ms - at > KEPT_MS) {
            let _ = crate::files::remove_dir_all(entry.path());
        }
    }
    crate::calls::rewrite_lines(&path(), |line| serde_json::from_str::<Said>(line).is_ok_and(|s| now_ms - s.at > KEPT_MS))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an agent changed while the window was closed is found at the
    /// next start, from the newest change the window said; a month is kept.
    #[test]
    fn changes_made_while_the_window_was_closed_are_found() {
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-unseen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (journal, seen_file) = (dir.join("said.jsonl"), dir.join("said.seen"));
        let lines: String = [(1_000, "said"), (2_000, "while closed"), (3_000, "also while closed")].iter().map(|(at, line)| serde_json::to_string(&Said { at: *at, line: (*line).into(), files: Vec::new() }).unwrap() + "\n").collect();
        std::fs::write(&journal, lines).unwrap();
        assert_eq!(seen(&seen_file), None);
        mark_seen(&seen_file, 1_000).unwrap();
        let found: Vec<String> = unseen(&journal, seen(&seen_file).unwrap()).into_iter().map(|s| s.line).collect();
        assert_eq!(found, ["while closed", "also while closed"]);
        assert!(KEPT_MS >= 30 * 86_400_000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The list of Settings ▸ AI agents: the latest first, a month of them, mail's among them;
    /// Undo only where each file is still as the change left it, so the last change of a file
    /// first, then the one before it.
    #[test]
    fn the_list_says_what_can_still_be_undone() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-dated-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("one.ics");
        std::fs::write(&file, "three").unwrap();
        let change = |at: i64, line: &str, before: &str, after: &str| Said { at, line: line.into(), files: vec![FileChange { path: file.clone(), before: Some(before.into()), after: Some(after.into()) }] };
        let now = 100 * 86_400_000;
        let said = [change(now - KEPT_MS - 1, "old", "zero", "one"), change(now - 30, "first", "one", "two"), change(now - 10, "second", "two", "three"), Said { at: now - 5, line: "refused".into(), files: Vec::new() }];
        let list = || dated(&said, vec![(now - 20, "a message moved".into())], now).into_iter().map(|d| (d.line, d.undo)).collect::<Vec<_>>();
        let lines = |undo: [bool; 4]| ["refused", "second", "a message moved", "first"].map(String::from).into_iter().zip(undo).collect::<Vec<_>>();
        assert_eq!(list(), lines([false, true, false, false]));
        std::fs::write(&file, "two").unwrap();
        assert_eq!(list(), lines([false, false, false, true]), "the last undone, the one before can be");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 26 R26-1: Undo deletes a collection by its explicit mark alone, and only one of this
    /// device's own. An account's list whose state file was missing, renamed by an agent as
    /// `update_calendar` records it (its name, its colour, its state), is put back and never
    /// deleted nor marked for deletion on its server, empty as it is; no mark is ever made for an
    /// account's collection; the bins' agenda, made here by the change, goes once empty.
    #[test]
    fn undo_deletes_only_a_local_collection_the_change_made() {
        use crate::vdir::{Kind, LOCAL};
        crate::config::stand_ins_only();
        let pid = std::process::id();
        let found = |account: &str, id: &str| crate::vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id).unwrap();
        let (account, id) = (format!("acct{pid}"), format!("undo-account-{pid}"));
        crate::vdir::prepare(Kind::Calendars, &account, &id, "Shared list", None).unwrap();
        let list = found(&account, &id);
        let state = list.state_path();
        let _ = std::fs::remove_file(&state);
        let watched = [list.dir.join("displayname"), list.dir.join("color"), state.clone()];
        let before: Vec<Option<String>> = watched.iter().map(|p| std::fs::read_to_string(p).ok()).collect();
        crate::vdir::rename_collection(&list, "Renamed by an agent").unwrap();
        let files: Vec<FileChange> = watched.iter().zip(before).map(|(p, was)| FileChange::of(p, was)).collect();
        assert!(files.iter().any(|f| f.path == state && f.before.is_none() && f.after.is_some()), "the state was written by the rename");
        assert!(Said { at: 1, line: "renamed".into(), files }.put_back());
        assert!(list.dir.is_dir(), "an account's collection stays");
        assert!(!crate::vdir::State::load(&state).deleted, "never marked deleted for its server");
        assert_eq!(std::fs::read_to_string(list.dir.join("displayname")).unwrap(), "Shared list");
        assert!(FileChange::made_collection(&list).is_none(), "no mark for an account's");
        // The bins' agenda, this device's own, made by the change: deleted once its events are put back.
        let local = format!("undo-local-{pid}");
        crate::vdir::prepare(Kind::Calendars, LOCAL, &local, "Collections", None).unwrap();
        let agenda = found(LOCAL, &local);
        let event = agenda.dir.join("zz-bins.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:zz-bins\r\nDTSTART:20261201T040000Z\r\nSUMMARY:Zz\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(&event, text).unwrap();
        let mark = FileChange::made_collection(&agenda).unwrap();
        assert!(Said { at: 2, line: "bins".into(), files: vec![FileChange { path: event.clone(), before: None, after: Some(text.into()) }, mark] }.put_back());
        assert!(!event.exists() && !agenda.dir.exists(), "made here, emptied: gone");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// Put back only while every file is as the agent left it.
    #[test]
    fn a_change_is_put_back_only_as_left() {
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (edited, made) = (dir.join("e.ics"), dir.join("m.ics"));
        std::fs::write(&edited, "after").unwrap();
        std::fs::write(&made, "new").unwrap();
        let said = Said { at: 1, line: "An agent moved it.".into(), files: vec![FileChange { path: edited.clone(), before: Some("before".into()), after: Some("after".into()) }, FileChange { path: made.clone(), before: None, after: Some("new".into()) }] };
        std::fs::write(&made, "changed since").unwrap();
        assert!(!said.put_back(), "one changed since: nothing put back");
        assert_eq!(std::fs::read_to_string(&edited).unwrap(), "after");
        std::fs::write(&made, "new").unwrap();
        assert!(said.put_back());
        assert_eq!(std::fs::read_to_string(&edited).unwrap(), "before");
        assert!(!made.exists(), "one it made: gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The line « Where I stopped » and a list an agent made: taken back, their files stay and say
    /// that they hold nothing, so that the sharing takes it out elsewhere too.
    #[test]
    fn a_file_of_entries_taken_back_stays_and_holds_none() {
        let stopped: crate::stopped::Stopped = toml::from_str(&emptied(&crate::stopped::Stopped::default_path()).unwrap()).unwrap();
        assert!(stopped.text.is_empty() && stopped.task.is_empty() && stopped.at > 0);
        assert!(crate::wiring::store::Rules::parse(Path::new("rules.toml"), &emptied(&crate::wiring::store::path()).unwrap()).is_ok());
        assert_eq!((emptied(Path::new("/x/a.ics")), emptied(Path::new("/x/pgp/stopped.toml"))), (None, None));
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let list = dir.join(crate::contracts::MANIFEST);
        std::fs::write(&list, "[[contract]]\nid = \"a\"\n").unwrap();
        let said = Said { at: 1, line: "An agent made it.".into(), files: vec![FileChange::of(&list, None)] };
        assert!(said.put_back() && !said.undoable(), "once");
        assert_eq!(std::fs::read_to_string(&list).unwrap(), crate::files::list_text(String::new()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file that is no text an agent made (a filled PDF): taken away by
    /// Undo only while its bytes are those the agent left, by their digest.
    #[test]
    fn a_file_that_is_no_text_is_put_back_by_its_digest() {
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let made = dir.join("Form – filled.pdf");
        let bytes = b"%PDF-1.7\n%\xbb\xad\xc0\xde\n".to_vec();
        std::fs::write(&made, &bytes).unwrap();
        let change = FileChange::made(&made);
        assert!(change.before.is_none() && change.after.as_deref().is_some_and(|a| a.starts_with(DIGEST) && a.len() == DIGEST.len() + 64), "{change:?}");
        let said = Said { at: 1, line: "An agent filled a form.".into(), files: vec![change] };
        std::fs::write(&made, b"%PDF-1.7\nchanged by the person").unwrap();
        assert!(!said.put_back(), "changed since: kept");
        assert!(made.exists());
        std::fs::write(&made, &bytes).unwrap();
        assert!(said.put_back());
        assert!(!made.exists(), "as the agent left it: gone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file a change moved goes back where it was, with the list that names
    /// it; changed since, or its place taken, nothing is put back.
    #[test]
    fn a_file_moved_goes_back_where_it_was() {
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sent")).unwrap();
        let (from, to, list) = (dir.join("draft").join("a.pdf"), dir.join("sent").join("a.pdf"), dir.join("list.toml"));
        std::fs::write(&to, b"%PDF a").unwrap();
        std::fs::write(&list, "sent/a.pdf").unwrap();
        let change = FileChange::moved(&from, &to);
        let kept: FileChange = serde_json::from_str(&serde_json::to_string(&change).unwrap()).unwrap();
        let said = Said { at: 1, line: "An agent moved it.".into(), files: vec![FileChange { path: list.clone(), before: Some("draft/a.pdf".into()), after: Some("sent/a.pdf".into()) }, kept] };
        std::fs::write(&to, b"%PDF changed").unwrap();
        assert!(!said.put_back(), "changed since");
        std::fs::write(&to, b"%PDF a").unwrap();
        std::fs::create_dir_all(dir.join("draft")).unwrap();
        std::fs::write(&from, b"another").unwrap();
        assert!(!said.put_back(), "its place taken");
        assert_eq!((std::fs::read(&from).unwrap(), std::fs::read_to_string(&list).unwrap()), (b"another".to_vec(), "sent/a.pdf".to_string()));
        std::fs::remove_dir_all(dir.join("draft")).unwrap();
        assert!(said.put_back());
        assert_eq!((std::fs::read(&from).unwrap(), to.exists(), std::fs::read_to_string(&list).unwrap()), (b"%PDF a".to_vec(), false, "draft/a.pdf".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A change of two texts and a file moved, whose last text cannot be put back: all three stay
    /// as the change left them, never half undone.
    #[test]
    fn an_undo_that_fails_halfway_puts_nothing_back() {
        let dir = std::env::temp_dir().join(format!("sioul-agentwrites-half-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sent")).unwrap();
        let (from, to, list) = (dir.join("draft").join("a.pdf"), dir.join("sent").join("a.pdf"), dir.join("list.toml"));
        std::fs::write(&to, b"%PDF a").unwrap();
        std::fs::write(&list, "sent/a.pdf").unwrap();
        // A folder that is gone and whose name a file took: nothing can be written in it.
        std::fs::write(dir.join("away"), "a file").unwrap();
        let away = FileChange { path: dir.join("away").join("b.toml"), before: Some("b".into()), after: None };
        let said = Said { at: 1, line: "An agent moved it.".into(), files: vec![FileChange::moved(&from, &to), FileChange { path: list.clone(), before: Some("draft/a.pdf".into()), after: Some("sent/a.pdf".into()) }, away] };
        assert!(!said.put_back());
        assert_eq!((from.exists(), std::fs::read(&to).unwrap(), std::fs::read_to_string(&list).unwrap()), (false, b"%PDF a".to_vec(), "sent/a.pdf".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A take on a child's meeting (its line in the store of meetings' own
    /// lines) undone while another meeting's lines changed meanwhile: put
    /// back by the store's own writer, that entry alone, never "too late"
    /// for another's (the third review's R9).
    #[test]
    fn a_take_on_a_meeting_is_undone_by_its_entry() {
        crate::config::stand_ins_only();
        let dir = crate::config::data_dir().join(format!("agentwrites-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = dir.join(crate::meeting_lines::FILE);
        let line = |who: &str| vec![(String::new(), format!("X-SIOUL-TAKEN-BY;CN={who};PARTSTAT=ACCEPTED:mailto:{}@example.org", who.to_lowercase()))];
        crate::meeting_lines::add(&store, "child-1", &line("Sam")).unwrap();
        let before = std::fs::read_to_string(&store).ok();
        crate::meeting_lines::add(&store, "child-1", &line("Alex")).unwrap();
        let said = Said { at: 1, line: "Alex takes it.".into(), files: vec![FileChange::of(&store, before)] };
        crate::meeting_lines::add(&store, "child-2", &line("Sam")).unwrap();
        assert!(said.put_back(), "another meeting's change stops nothing");
        let kept = crate::meeting_lines::load(&store);
        assert!(kept.events["child-1"].lines("")[0].contains("CN=Sam") && kept.events.contains_key("child-2"), "{kept:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
