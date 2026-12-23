// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Notes page's lists behind the window (docs/tasks.md, "Notes"): Show
//! (by folder, by when each was last changed, by when each was made) and
//! Type (every type, text, sound, PDF, other), both kept on this device as
//! they were left; and the search, the notes' names answered at once, their
//! texts read off the window's thread after a pause in typing. Each answer
//! carries the number of the question it answers, and fills the list only
//! while that question is the last one asked and no answer made after it is
//! shown (`Gate`): a slower earlier answer never fills a later list.

use crate::backend::{QtThread, Shared};
use cxx_qt_lib::QString;
use serde::Serialize;
use sioul_core::compose::Block;
use sioul_core::links::Loaded;
use sioul_core::notes::{self, Dated, Found, FoundBy, Kinds, Note, NoteKind, Vault};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How many notes « Changed lately » lists.
const RECENT: usize = 30;

/// The order of the notes' list, beside the tree of folders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Show {
    /// By title: the page as it starts. Kept as "folder", the name it had
    /// while this order was the tree itself.
    #[default]
    Title,
    /// One list by when each note was last changed, under quiet headings.
    Changed,
    /// One list by when each note was made (`Note::created`).
    Created,
}

impl Show {
    pub(crate) fn named(name: &str) -> Show {
        match name {
            "changed" => Show::Changed,
            "created" => Show::Created,
            _ => Show::Title,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Show::Title => "folder",
            Show::Changed => "changed",
            Show::Created => "created",
        }
    }
}

/// One question of the page: the words typed, Show and Type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    pub query: String,
    pub show: Show,
    pub kinds: Kinds,
    /// The days' folder (`Loaded::days_folder`): its days' pages open « La journée »
    /// and stay out of « Changed lately »; "" for none known.
    pub days: String,
}

impl Asked {
    fn searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether the texts have anything to add: words typed, of a type with text notes.
    fn reads_texts(&self) -> bool {
        self.searching() && self.kinds.keeps(sioul_core::notes::NoteKind::Text)
    }
}

/// A note as a row of the list.
#[derive(Debug, Serialize)]
pub(crate) struct NoteRow {
    pub path: String,
    pub title: String,
    /// "text", "image", "pdf", "audio", "document".
    pub kind: NoteKind,
    /// Its folder in the vault, "" at the root.
    pub folder: String,
    pub tags: Vec<String>,
    pub modified: i64,
    /// When it was made, when known.
    pub created: Option<i64>,
    /// Found by a search: by its "name" (title, path, tags) or its "text".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<FoundBy>,
    /// Found by its text: the line that holds the words, plain text.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// A day's page of « La journée » (`days`): its day, which the window opens there; "" otherwise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub day: String,
}

impl NoteRow {
    fn of(n: &Note) -> NoteRow {
        NoteRow { path: n.path.clone(), title: n.title.clone(), kind: n.kind, folder: n.folder().to_string(), tags: n.tags.clone(), modified: n.modified, created: n.created, by: None, line: String::new(), day: String::new() }
    }

    fn found(found: Found) -> NoteRow {
        NoteRow { by: Some(found.by), line: found.line, ..NoteRow::of(found.note) }
    }
}

/// A group of a dated list: "today", "week", "month", "year", a year
/// ("2025"), "after", "unknown" (`notes::When::key`), and its notes.
#[derive(Debug, Serialize)]
pub(crate) struct Group {
    pub when: String,
    pub notes: Vec<NoteRow>,
}

/// The page's lists, as JSON for the window (the property `notes`).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NotesShown {
    /// No notes folder: none is set.
    pub missing: bool,
    /// "folder", "changed", "created".
    pub show: &'static str,
    /// "all", or the types ticked, separated by commas: "text", "sound", "pdf", "other" ("text,pdf").
    #[serde(rename = "type")]
    pub kinds: String,
    /// The words this answer is for ("" when nothing is searched).
    pub query: String,
    /// The number of the question it answers.
    pub question: u64,
    /// Words typed and the notes' texts not looked in yet: the list says it is still looking.
    pub looking: bool,
    /// Something searched, and a PDF or a sound of the type is in the notes:
    /// they are found by their names only, and the list says so.
    pub names_only: bool,
    /// Searching: what was found, by name then by text. By title: every
    /// note of the type. Else empty.
    pub notes: Vec<NoteRow>,
    /// Nothing searched: the notes of the type changed last (`RECENT`), in any order chosen.
    pub recent: Vec<NoteRow>,
    /// Every folder, empty ones too, whatever is listed: the tree's lines.
    pub folders: Vec<String>,
    /// Last changed and Created: the dated list's groups, in order.
    pub groups: Vec<Group>,
}

/// What the page lists for `asked`: what pure work makes, from the notes as
/// read; `texts` reads a text note's text, when the search may look in it.
/// The day a note is the page of (« La journée »): its name a date, in the
/// days' folder (`days`, "/" between folders); None otherwise.
pub(crate) fn day_of(path: &str, days: &str) -> Option<String> {
    // Both in composed form (review 28 R28-15): « Journées » given back decomposed by a sync application.
    let (path, days) = (sioul_core::days::nfc(path), sioul_core::days::nfc(days.trim_matches('/')));
    if days.is_empty() {
        return None;
    }
    let name = path.strip_prefix(days.as_str())?.strip_prefix('/')?;
    let stem = name.strip_suffix(".md")?;
    stem.parse::<jiff::civil::Date>().ok().filter(|d| d.to_string() == stem).map(|d| d.to_string())
}

/// `listing`, the days' pages marked with their day (`NoteRow::day`) and
/// kept out of « Changed lately » and the dated lists: written days form one
/// group, their folder, and never fill those lists (bullet journal phase 2).
pub(crate) fn listing(vault: Option<&Vault>, asked: &Asked, texts: Option<&dyn Fn(&Note) -> Option<String>>, now: &jiff::Zoned) -> NotesShown {
    let mut shown = listed(vault, asked, texts, now);
    let mark = |rows: &mut Vec<NoteRow>| {
        for row in rows.iter_mut() {
            row.day = day_of(&row.path, &asked.days).unwrap_or_default();
        }
    };
    mark(&mut shown.notes);
    shown.recent.retain(|r| day_of(&r.path, &asked.days).is_none());
    for group in &mut shown.groups {
        group.notes.retain(|r| day_of(&r.path, &asked.days).is_none());
    }
    shown.groups.retain(|g| !g.notes.is_empty());
    shown
}

fn listed(vault: Option<&Vault>, asked: &Asked, texts: Option<&dyn Fn(&Note) -> Option<String>>, now: &jiff::Zoned) -> NotesShown {
    let mut shown = NotesShown { show: asked.show.name(), kinds: asked.kinds.name(), query: asked.query.clone(), ..NotesShown::default() };
    let Some(vault) = vault else {
        shown.missing = true;
        return shown;
    };
    shown.folders = vault.folders.clone();
    if asked.searching() {
        shown.notes = vault.find(&asked.query, asked.kinds, texts).into_iter().map(NoteRow::found).collect();
        shown.names_only = vault.names_only(asked.kinds);
        return shown;
    }
    let kept: Vec<&Note> = vault.notes.iter().filter(|n| asked.kinds.keeps(n.kind)).collect();
    let mut recent = kept.clone();
    recent.sort_by_key(|n| std::cmp::Reverse(n.modified));
    shown.recent = recent.into_iter().take(RECENT).map(NoteRow::of).collect();
    match asked.show {
        Show::Title => {
            let mut by_title = kept;
            by_title.sort_by_cached_key(|n| (n.title.to_lowercase(), n.path.to_lowercase()));
            shown.notes = by_title.into_iter().map(NoteRow::of).collect();
        }
        Show::Changed | Show::Created => {
            let by = if asked.show == Show::Changed { Dated::Changed } else { Dated::Created };
            shown.groups = notes::dated(kept, by, now).into_iter().map(|(when, notes)| Group { when: when.key(), notes: notes.into_iter().map(NoteRow::of).collect() }).collect();
        }
    }
    shown
}

/// The page's questions and the answers that may fill its list.
pub(crate) struct Gate {
    /// The last question asked.
    question: AtomicU64,
    /// The last answer begun: each answer's ticket is later than every one before it.
    ticket: AtomicU64,
    /// The latest ticket shown.
    shown: AtomicU64,
}

impl Gate {
    pub(crate) const fn new() -> Gate {
        Gate { question: AtomicU64::new(0), ticket: AtomicU64::new(0), shown: AtomicU64::new(0) }
    }

    /// A new question (words typed, Show or Type changed): its number.
    pub(crate) fn ask(&self) -> u64 {
        self.question.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// The last question asked.
    pub(crate) fn current(&self) -> u64 {
        self.question.load(Ordering::SeqCst)
    }

    /// An answer begins: its ticket.
    pub(crate) fn ticket(&self) -> u64 {
        self.ticket.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Whether the answer to `question` begun under `ticket` fills the list
    /// now: it answers the last question asked, and no answer begun after
    /// it is shown. Admitted, it is the latest shown.
    pub(crate) fn admits(&self, question: u64, ticket: u64) -> bool {
        question == self.current() && self.shown.fetch_max(ticket, Ordering::SeqCst) < ticket
    }
}

/// The window's one page of notes.
static GATE: Gate = Gate::new();

/// What the page asks now, as kept (`WorkState`).
fn asked(shared: &Shared) -> Asked {
    shared.work.lock().map(|state| Asked { query: state.notes_query.clone(), show: Show::named(&state.notes_show), kinds: Kinds::named(&state.notes_type), days: String::new() }).unwrap_or_default()
}

/// The answer to `question`, to the window, through the gate.
fn publish(qt: &QtThread, question: u64, ticket: u64, mut shown: NotesShown, looking: bool) {
    shown.question = question;
    shown.looking = looking;
    let json = crate::backend::json(&shown);
    let _ = qt.queue(move |mut sioul| {
        if GATE.admits(question, ticket) {
            sioul.as_mut().set_notes(QString::from(&json));
        }
    });
}

/// The question asked now answered by the notes' names, at once; the texts
/// to follow when words are typed (`search_texts`).
fn answer_names(qt: &QtThread, shared: &Arc<Shared>, question: u64) -> Asked {
    let ticket = GATE.ticket();
    let loaded = crate::work::loaded(shared);
    let asked = Asked { days: loaded.days_folder.clone(), ..asked(shared) };
    let shown = listing(loaded.vault.as_deref(), &asked, None, &sioul_core::zone::now());
    publish(qt, question, ticket, shown, asked.reads_texts());
    asked
}

/// The question asked now answered with the notes' texts, on a thread of
/// its own; it stops reading as soon as another question is asked. Texts
/// are read again at each search, never kept: the notes are read whole at
/// each load already, and a phone's memory would hold them twice
/// (docs/tasks.md, "Notes").
fn answer_texts(qt: &QtThread, shared: &Arc<Shared>, question: u64) {
    let asked = asked(shared);
    if !asked.reads_texts() {
        return;
    }
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("notesview", move || {
        let ticket = GATE.ticket();
        let loaded = crate::work::loaded(&shared);
        let asked = Asked { days: loaded.days_folder.clone(), ..asked };
        let root: PathBuf = loaded.vault.as_deref().map(|v| v.root.clone()).unwrap_or_default();
        let read = |n: &Note| (GATE.current() == question).then(|| notes::search_text(&root.join(&n.path))).flatten();
        let shown = listing(loaded.vault.as_deref(), &asked, Some(&read), &sioul_core::zone::now());
        if GATE.current() == question {
            publish(&qt, question, ticket, shown, false);
        }
    });
}

/// Words typed in the search: a new question, answered by the names at once.
pub(crate) fn search(qt: &QtThread, shared: &Arc<Shared>, query: &str) {
    if let Ok(mut state) = shared.work.lock() {
        state.notes_query = query.to_string();
    }
    answer_names(qt, shared, GATE.ask());
}

/// A pause in typing: the texts of the question asked last.
pub(crate) fn search_texts(qt: &QtThread, shared: &Arc<Shared>) {
    answer_texts(qt, shared, GATE.current());
}

/// Show and Type chosen: kept on this device, never shared, and the list
/// made again; with words typed, the texts looked in at once.
pub(crate) fn set_view(qt: &QtThread, shared: &Arc<Shared>, show: &str, kinds: &str) {
    // Written by the view's writer, never here (`viewstate`).
    let kept = shared.work.lock().ok().map(|mut state| {
        state.notes_show = Show::named(show).name().to_string();
        state.notes_type = Kinds::named(kinds).name().to_string();
        shared.view_writer.copy(&state)
    });
    shared.view_writer.keep(kept);
    let question = GATE.ask();
    answer_names(qt, shared, question);
    answer_texts(qt, shared, question);
}

/// The notes read again (a change here or elsewhere): the list made again
/// for the question asked now, without asking a new one; with words typed,
/// the whole answer, texts with it, comes once made.
pub(crate) fn relist(qt: &QtThread, shared: &Arc<Shared>, loaded: &Loaded) {
    let asked = Asked { days: loaded.days_folder.clone(), ..asked(shared) };
    let question = GATE.current();
    if asked.reads_texts() {
        answer_texts(qt, shared, question);
        return;
    }
    let ticket = GATE.ticket();
    publish(qt, question, ticket, listing(loaded.vault.as_deref(), &asked, None, &sioul_core::zone::now()), false);
}

/// A heading of the outline as the window shows it.
#[derive(Debug, Serialize)]
pub(crate) struct OutlineRow {
    pub level: u8,
    pub text: String,
    /// Its line in the file, from 1: where the editor puts its cursor.
    pub line: usize,
    /// Drawn in the note as it is read; the title's heading is not (it is
    /// shown above the text): pressed, the note goes to its top.
    pub drawn: bool,
    /// The block of the note as read that it starts (`place_headings`):
    /// pressed, the reading view goes to it. None while the note is edited.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<usize>,
}

/// A text note's outline as it shows, its links made links first (`Vault::with_links`),
/// so that a heading's words are those drawn; `title_line` is the line of the
/// heading left out of the drawn text, 0 for none.
pub(crate) fn outline_of(vault: &Vault, folder: &str, text: &str, title_line: usize) -> Vec<OutlineRow> {
    notes::outline(&vault.with_links(folder, text)).into_iter().map(|h| OutlineRow { drawn: h.line != title_line, level: h.level, text: h.text, line: h.line, block: None }).collect()
}

/// A text note as the page reads it: its blocks (`compose::note_blocks`, its
/// checklist's boxes links that tick them, `sioul-check:<line in the file>`)
/// and its outline, each drawn heading with its block. Its front matter is not
/// shown, nor a first heading saying its title (shown above the text); its
/// `[[links]]` are made links (`Vault::with_links`).
pub(crate) fn shown(vault: &Vault, note: &Note, text: &str) -> (Vec<Block>, Vec<OutlineRow>) {
    let (_, body_start) = notes::front_matter(text);
    let blank = text.lines().skip(body_start).take_while(|l| l.trim().is_empty()).count();
    let mut body_lines: Vec<&str> = text.lines().skip(body_start + blank).collect();
    let mut title_line = 0;
    if body_lines.first().is_some_and(|l| l.trim_start().strip_prefix("# ").is_some_and(|h| h.trim() == note.title)) {
        body_lines.remove(0);
        title_line = body_start + blank + 1;
    }
    // Its checklist's boxes ticked while it is read, each by its line in the file (`compose::note_blocks`).
    let boxes = sioul_core::compose::NoteBoxes::of(text, body_start + blank + usize::from(title_line > 0));
    let blocks = sioul_core::compose::note_blocks(&vault.with_links(note.folder(), &body_lines.join("\n")), &boxes);
    let mut outline = outline_of(vault, note.folder(), text, title_line);
    place_headings(&mut outline, &blocks, body_start + blank + 1 + usize::from(title_line > 0));
    (blocks, outline)
}

/// Each drawn heading of `rows` given the block it starts among `blocks`, cut
/// from the note's text from its line `first` on (its front matter, the blank
/// lines after it and the title's heading left out): a heading at the top
/// level always starts one (`compose::markdown_blocks`).
pub(crate) fn place_headings(rows: &mut [OutlineRow], blocks: &[Block], first: usize) {
    for row in rows.iter_mut().filter(|r| r.drawn) {
        row.block = blocks.binary_search_by_key(&row.line, |b| b.line + first - 1).ok();
    }
}

/// A note's blocks as the window reads them, each with a key that finds it
/// again when the note is read anew (its HTML's fingerprint, and how many
/// blocks before it say the same): the reading view keeps the block at its
/// top where it was (ListPlace.qml).
pub(crate) fn blocks_json(blocks: Vec<Block>) -> serde_json::Value {
    use std::hash::{Hash, Hasher};
    let mut seen: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    let rows = blocks.into_iter().map(|block| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        block.html.hash(&mut hasher);
        let print = hasher.finish();
        let same = seen.entry(print).or_default();
        *same += 1;
        serde_json::json!({ "html": block.html, "kind": block.kind, "end": block.end, "picture": block.picture, "key": format!("{print:016x}-{same}") })
    });
    serde_json::Value::Array(rows.collect())
}

/// The outline of the text being written in the note at `path`, as JSON.
pub(crate) fn outline_json(shared: &Shared, path: &str, text: &str) -> String {
    let loaded = crate::work::loaded(shared);
    let Some(vault) = loaded.vault.as_deref() else { return "[]".into() };
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    crate::backend::json(&outline_of(vault, folder, text, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> Vault {
        let at = |s: &str| jiff::civil::date(2026, 11, s.parse().unwrap()).at(12, 0, 0, 0).to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second();
        let mut notes = vec![
            Note { path: "admin/Lease.md".into(), title: "Lease".into(), modified: at("10"), created: Some(at("1")), ..Note::default() },
            Note { path: "memos/Lease call.ogg".into(), title: "Lease call".into(), kind: NoteKind::Audio, modified: at("17"), ..Note::default() },
            Note { path: "home/Soup.md".into(), title: "Soup".into(), modified: at("18"), created: Some(at("18")), ..Note::default() },
            Note { path: "home/recipes/Bread.md".into(), title: "Bread".into(), modified: at("2"), ..Note::default() },
        ];
        notes.sort_by(|a, b| a.path.cmp(&b.path));
        Vault { root: PathBuf::from("/vault"), notes, folders: vec!["admin".into(), "empty".into(), "home".into(), "home/recipes".into(), "memos".into()] }
    }

    fn now() -> jiff::Zoned {
        jiff::civil::date(2026, 11, 18).at(15, 0, 0, 0).to_zoned(jiff::tz::TimeZone::UTC).unwrap()
    }

    /// The window's answers: the question's number, still looking while
    /// words are typed and the texts not looked in yet, the names-only line;
    /// every folder in each answer, for the tree beside the list; the dated
    /// lists under their groups, with what changed lately.
    #[test]
    fn notes_answers_the_window_receives() {
        let vault = vault();
        let mut asked = Asked { query: "lease".into(), ..Asked::default() };
        let names = listing(Some(&vault), &asked, None, &now());
        assert_eq!((names.query.as_str(), names.names_only), ("lease", true));
        assert_eq!(names.notes.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(), vec!["memos/Lease call.ogg", "admin/Lease.md"], "newest first");
        assert!(asked.reads_texts(), "words typed: the texts follow");
        let text = |n: &Note| Some(if n.path == "home/Soup.md" { "Ask the landlord about the lease.".to_string() } else { String::new() });
        let whole = listing(Some(&vault), &asked, Some(&text), &now());
        let rows: Vec<(&str, Option<FoundBy>, &str)> = whole.notes.iter().map(|r| (r.path.as_str(), r.by, r.line.as_str())).collect();
        assert_eq!(rows[2], ("home/Soup.md", Some(FoundBy::Text), "Ask the landlord about the lease."));
        let json: serde_json::Value = serde_json::from_str(&crate::backend::json(&NotesShown { question: 7, looking: true, ..whole })).unwrap();
        assert_eq!((json["question"].as_u64(), json["looking"].as_bool(), json["namesOnly"].as_bool(), json["type"].as_str()), (Some(7), Some(true), Some(true), Some("all")));
        assert_eq!(json["notes"][2]["by"], "text");
        assert!(json["notes"][0].get("line").is_none(), "found by its name: no line");
        // A type with no text: nothing to read, nothing to say about the names.
        asked.kinds = Kinds::Sound;
        assert!(!asked.reads_texts());
        asked.kinds = Kinds::Text;
        assert!(!listing(Some(&vault), &asked, None, &now()).names_only);
        // Every folder whatever is listed, the words typed, the type or the order.
        assert_eq!(names.folders.len(), 5);
        asked.query.clear();
        asked.kinds = Kinds::All;
        let folders = listing(Some(&vault), &asked, None, &now());
        assert_eq!(folders.folders.len(), 5);
        assert_eq!(folders.recent[0].path, "home/Soup.md");
        // Several types ticked: what is of any of them (22 December 2026), said back as the page asked them.
        asked.kinds = Kinds::named("sound,text");
        assert!(asked.kinds.keeps(sioul_core::notes::NoteKind::Text) && asked.kinds.keeps(sioul_core::notes::NoteKind::Audio) && !asked.kinds.keeps(sioul_core::notes::NoteKind::Pdf));
        assert_eq!(listing(Some(&vault), &asked, None, &now()).kinds, "text,sound");
        asked.kinds = Kinds::Text;
        let texts = listing(Some(&vault), &asked, None, &now());
        assert_eq!(texts.folders.len(), 5);
        assert_eq!(texts.notes.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), vec!["Bread", "Lease", "Soup"], "by title");
        // Dated: by when made, not known last.
        asked.show = Show::Created;
        let dated = listing(Some(&vault), &asked, None, &now());
        assert_eq!((dated.folders.len(), dated.recent[0].path.as_str()), (5, "home/Soup.md"));
        let groups = dated.groups;
        let shape: Vec<(&str, Vec<&str>)> = groups.iter().map(|g| (g.when.as_str(), g.notes.iter().map(|n| n.path.as_str()).collect())).collect();
        assert_eq!(shape, vec![("today", vec!["home/Soup.md"]), ("month", vec!["admin/Lease.md"]), ("unknown", vec!["home/recipes/Bread.md"])]);
        assert!(listing(None, &asked, None, &now()).missing);
    }

    /// Bullet journal phase 2: a day's page is found by a search and opens
    /// « La journée » at its day; written days stay out of « Changed lately »
    /// and the dated lists; a note named like a date elsewhere is a note.
    #[test]
    fn days_pages_form_one_group_and_open_their_day() {
        let mut vault = vault();
        vault.notes.push(Note { path: "Journées/2026-11-18.md".into(), title: "2026-11-18".into(), modified: 1_795_000_000_000, ..Note::default() });
        vault.notes.push(Note { path: "home/2026-11-17.md".into(), title: "2026-11-17".into(), modified: 1, ..Note::default() });
        let asked = Asked { days: "Journées".into(), ..Asked::default() };
        let shown = listing(Some(&vault), &asked, None, &now());
        assert!(shown.recent.iter().all(|r| r.path != "Journées/2026-11-18.md"), "not in Changed lately");
        let by_title = shown.notes.iter().find(|r| r.path == "Journées/2026-11-18.md").unwrap();
        assert_eq!(by_title.day, "2026-11-18");
        assert_eq!(shown.notes.iter().find(|r| r.path == "home/2026-11-17.md").unwrap().day, "", "elsewhere: a note");
        let dated = listing(Some(&vault), &Asked { show: Show::Changed, ..asked.clone() }, None, &now());
        assert!(dated.groups.iter().flat_map(|g| &g.notes).all(|r| r.day.is_empty() && r.path != "Journées/2026-11-18.md"));
        let found = listing(Some(&vault), &Asked { query: "2026-11-18".into(), ..asked }, None, &now());
        assert_eq!(found.notes.iter().find(|r| r.path == "Journées/2026-11-18.md").map(|r| r.day.as_str()), Some("2026-11-18"), "a search finds it and opens its day");
        assert_eq!(day_of("Journées/2026-11-18 (conflict 2026-11-18 16.05).md", "Journées"), None);
        assert_eq!(day_of("Journal/Jours/2026-11-18.md", "Journal/Jours"), Some("2026-11-18".into()));
        // A folder given back decomposed by a sync application still reads as the days' (review 28 R28-15).
        assert_eq!(day_of("Journe\u{301}es/2026-11-18.md", "Journées"), Some("2026-11-18".into()));
    }

    /// A slower earlier answer never fills a later list; an answer begun
    /// before the one shown, to the same question, neither.
    #[test]
    fn notes_answers_belong_to_their_question() {
        let gate = Gate::new();
        let first = gate.ask();
        let (names, texts) = (gate.ticket(), gate.ticket());
        assert!(gate.admits(first, names), "the names, at once");
        let second = gate.ask();
        let later = gate.ticket();
        assert!(!gate.admits(first, texts), "the first question's texts, come late: dropped");
        assert!(gate.admits(second, later));
        let (begun, after) = (gate.ticket(), gate.ticket());
        assert!(gate.admits(second, after));
        assert!(!gate.admits(second, begun), "begun before the one shown");
    }

    /// The outline as the window shows it: a link's words, the title's heading not drawn.
    #[test]
    fn notes_outline_as_shown() {
        let vault = Vault { notes: vec![Note { path: "Overview.md".into(), title: "Overview".into(), ..Note::default() }], ..vault() };
        let rows = outline_of(&vault, "", "# Plan\n\n## See [[Overview|the overview]]\n\n## Money\n", 1);
        let shape: Vec<(u8, &str, usize, bool)> = rows.iter().map(|h| (h.level, h.text.as_str(), h.line, h.drawn)).collect();
        assert_eq!(shape, vec![(1, "Plan", 1, false), (2, "See the overview", 3, true), (2, "Money", 5, true)]);
    }

    /// A note as read: its front matter and title's heading not drawn, each
    /// drawn heading with the block it starts, the blocks keyed apart when
    /// two say the same.
    #[test]
    fn notes_headings_find_their_blocks() {
        let vault = Vault { notes: vec![Note { path: "Overview.md".into(), title: "Overview".into(), ..Note::default() }], ..vault() };
        let note = Note { path: "Plan.md".into(), title: "Plan".into(), ..Note::default() };
        let text = "---\ntags: [home]\n---\n\n# Plan\n\nWords.\n\n## See [[Overview|the overview]]\n\n- one\n- two\n\n---\n\n## Money\nUnderlined\n----------\n\n---\n";
        let (blocks, outline) = shown(&vault, &note, text);
        let kinds: Vec<&str> = blocks.iter().map(|b| b.kind.as_str()).collect();
        assert_eq!(kinds, vec!["p", "h2", "ul", "li", "hr", "h2", "h2", "hr"]);
        let placed: Vec<(&str, bool, Option<usize>)> = outline.iter().map(|h| (h.text.as_str(), h.drawn, h.block)).collect();
        assert_eq!(placed, vec![("Plan", false, None), ("See the overview", true, Some(1)), ("Money", true, Some(5)), ("Underlined", true, Some(6))]);
        assert!(blocks[1].html.contains("the overview</a>"), "{}", blocks[1].html);
        let json = blocks_json(blocks);
        let keys: Vec<&str> = json.as_array().unwrap().iter().map(|b| b["key"].as_str().unwrap()).collect();
        assert!(keys[4].ends_with("-1") && keys[7].ends_with("-2") && keys[4][..16] == keys[7][..16], "two rules, one fingerprint: {keys:?}");
        assert_eq!((json[2]["kind"].as_str(), json[2]["end"].as_str(), json[3]["kind"].as_str()), (Some("ul"), Some("li"), Some("li")));
        assert_eq!(json[0]["picture"], false);
        // No title's heading: every heading drawn, from the text's first line.
        let (blocks, outline) = shown(&vault, &Note { title: "Other".into(), ..note }, "# Plan\nWords.\n");
        assert_eq!((blocks.len(), outline[0].drawn, outline[0].block), (2, true, Some(0)));
    }
}
