// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The tasks' door (docs/extensions.md, "Where tasks go"): the sets of tasks
//! an extension brought (GitHub's issues assigned to the person, a pupil's
//! homework), written into task lists of the person's own, one chosen for
//! each set, which their server then carries to every device.
//!
//! For each item, in this order (`take`), the contacts' door's order:
//!
//! 1. **A task already marked for it**, in any list: Sioul's mark on it,
//!    `X-SIOUL-EXTENSION:<mark>` (`super::cards::MARK_LINE`), the mark made
//!    from the extension's id and the item's (`super::item_mark`), or a UID
//!    of that mark (a task the door made, whose server dropped the line).
//! 2. **Else a task of the set's list that is the same item by proof
//!    alone**: a link (`X-SIOUL-LINK`, `LINK` or `URL`) equal to the item's
//!    address or one of its other addresses (`also`), compared as addresses
//!    (`address_key`). One: it is **bound** (the mark and the state line
//!    written on it, its UID, file and every other line kept). Several: the
//!    one that is not a step of another, then the oldest. **A title never
//!    binds.** This is how the tasks the core's own GitHub connector made
//!    (UID `github:owner/repo#12`) are adopted: their UIDs, steps, ties and
//!    time stay theirs.
//! 3. **Else a new task**, only for an item still open: its UID the mark,
//!    its file named from it, its title, the service's text with a last line
//!    saying where it comes from, its state, its dates, its link, the
//!    extension's name as its category, the area suggested, the project the
//!    person's routes give `[<context>] <title>`.
//!
//! What the service owns, and what the person owns:
//!
//! - **The state follows the service only when the service's state
//!   changes**: the door keeps the service's last word in its own line,
//!   `X-SIOUL-EXTENSION-STATE:<mark> <open|done|dropped|gone> <what it
//!   keeps>` (`STATE_LINE`), and writes `STATUS` (and `COMPLETED`) only when
//!   the word it is given differs from that one. A task ticked done while
//!   the item is open stays done; closed there, it is done here; reopened,
//!   open again. **Binding never changes a status**: it records the word as
//!   it is now. A task the core's GitHub connector made has its last word in
//!   `X-SIOUL-GITHUB` (`CORE_WORD`), read once as the door's.
//! - **The title, the text and the dates follow the service only while they
//!   are still what Sioul wrote last** (hashes of them in the state line): a
//!   task renamed keeps its name, a date set keeps its date, notes written
//!   keep their words.
//! - **Never touched**: steps, the project, the kind, the estimate, the
//!   time, blocks, ties, contacts, checklists, reminders, costs, the area
//!   once written, every line the door did not write.
//! - **Labels, people assigned, why it is the person's and the hint of
//!   project** live in the state line alone, shown in the task's card in a
//!   section of the extension's name; never categories, never contacts.
//! - **Gone**: in a set the reply calls whole, an open task of that set
//!   (by its state line) whose item is in no set brought this time gets the
//!   word `gone`: dropped here unless already closed, once. **Nothing is
//!   ever deleted.**
//! - **Nothing is written when nothing would change.** One writer: every
//!   task goes through `vdir::write_item`, never into a list the person only
//!   reads. A task once made or bound stays in its list: another list chosen
//!   for its set takes only the new ones.

use super::reply::{ItemState, TaskItem, TaskSet, When};
use crate::files::Probe as _;
use crate::{lines, vdir};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub use super::cards::MARK_LINE;
/// The door's own line on a task: the mark, the service's last word, and
/// what the door keeps of the item (`Kept`, as escaped JSON).
pub const STATE_LINE: &str = "X-SIOUL-EXTENSION-STATE";
/// The core's own GitHub connector's line of GitHub's last word on the
/// tasks it made (`open`, `completed`, `not_planned`, `duplicate`, `gone`):
/// read once as the door's last word when such a task is bound, never written.
pub const CORE_WORD: &str = "X-SIOUL-GITHUB";
/// The most a task the door writes weighs.
pub const MOST_FILE_BYTES: usize = 256 << 10;
/// A task's file larger than this is never read here: neither found marked nor bound.
const READ_MOST: u64 = 1 << 20;

/// Why a set's tasks were not written: one word, said by the window in its
/// own sentence and in the extension's log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The list chosen is gone, or can no longer receive them (read only,
    /// kept by a service that drops Sioul's lines): nothing written.
    ListGone,
}

impl Problem {
    pub fn word(self) -> &'static str {
        match self {
            Self::ListGone => "list-gone",
        }
    }
}

/// What a refresh did with one set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Done {
    /// The items the set holds.
    pub items: usize,
    /// New tasks made in the set's list.
    pub made: usize,
    /// Tasks of the person's own found the same item by their link, and bound.
    pub bound: usize,
    /// Tasks already marked that the service changed.
    pub updated: usize,
    /// Tasks as the service last left them, or items written by an earlier set.
    pub unchanged: usize,
    /// Open tasks of a whole set whose item is no longer brought: let go.
    pub gone: usize,
    /// Items already closed with no task here: none made.
    pub closed: usize,
    /// Marked tasks in a list the person only reads now: left.
    pub left: usize,
    /// Tasks the door refused, or that could not be read or written.
    pub refused: usize,
    /// An item whose task's file name is taken by a task that is not it: left out.
    pub clash: usize,
}

/// The service's last word on a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Word {
    Open,
    Done,
    Dropped,
    Gone,
}

impl Word {
    pub fn written(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Done => "done",
            Self::Dropped => "dropped",
            Self::Gone => "gone",
        }
    }

    fn read(text: &str) -> Option<Word> {
        match text {
            "open" => Some(Self::Open),
            "done" => Some(Self::Done),
            "dropped" => Some(Self::Dropped),
            "gone" => Some(Self::Gone),
            _ => None,
        }
    }

    /// The core's GitHub connector's word (`CORE_WORD`), as the door's.
    fn of_core(text: &str) -> Option<Word> {
        match text {
            "open" => Some(Self::Open),
            "completed" => Some(Self::Done),
            "not_planned" | "duplicate" => Some(Self::Dropped),
            "gone" => Some(Self::Gone),
            _ => None,
        }
    }

    fn of(state: ItemState) -> Word {
        match state {
            ItemState::Open => Self::Open,
            ItemState::Done => Self::Done,
            ItemState::Dropped => Self::Dropped,
        }
    }
}

/// Hashes of what the door wrote last on a task, one per field it may
/// follow; "" when it wrote nothing there that the service may change
/// again (a task it only bound keeps its person's own).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrote {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub due: String,
}

/// What the door keeps of an item on its task, beside the mark and the word.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// The set that brought it last (`super::set_key`).
    #[serde(default)]
    pub set: String,
    #[serde(default)]
    pub wrote: Wrote,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assigned: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub context: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
}

/// The door's line for `mark`: its word and what it keeps.
fn state_line(mark: &str, word: Word, kept: &Kept) -> String {
    let json = serde_json::to_string(kept).unwrap_or_else(|_| "{}".into());
    format!("{STATE_LINE}:{}", lines::escape(&format!("{mark} {} {json}", word.written())))
}

/// A state line read: its mark, word and what it keeps.
fn read_state(line: &str) -> Option<(String, Word, Kept)> {
    let value = lines::unescape(lines::value(line).trim());
    let mut parts = value.splitn(3, ' ');
    let mark = parts.next()?.to_string();
    let word = Word::read(parts.next()?)?;
    let kept = parts.next().and_then(|json| serde_json::from_str(json).ok()).unwrap_or_default();
    Some((mark, word, kept))
}

/// What a task says of where it comes from, for its card: the extension,
/// the service's last word, and what the door keeps (labels, people
/// assigned, why, the hint of project, the item's address). None for a task
/// no extension's door wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct About {
    pub extension: String,
    pub word: Word,
    pub kept: Kept,
}

/// Where a task comes from, from one of its lines: none unless it is the
/// door's line (`STATE_LINE`) with a mark of an extension's.
pub fn about_line(line: &str) -> Option<About> {
    if lines::raw_name(line) != STATE_LINE {
        return None;
    }
    let (mark, word, kept) = read_state(line)?;
    let extension = super::uid_mark(&mark)?.extension;
    Some(About { extension, word, kept })
}

/// Where a task comes from, from its text (`About`).
pub fn about(text: &str) -> Option<About> {
    lines::unfold(text).iter().find_map(|l| about_line(l))
}

/// A text's hash, as the state line keeps what the door wrote.
fn said(text: &str) -> String {
    vdir::content_hash(text.as_bytes())
}

/// An address as items and links are compared: scheme and host in lower
/// case, no fragment, one trailing `/` aside.
pub fn address_key(address: &str) -> String {
    let address = address.trim();
    let address = address.split('#').next().unwrap_or("");
    let (scheme, rest) = match address.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => return address.trim_end_matches('/').to_string(),
    };
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    let path = path.strip_suffix('/').unwrap_or(path);
    format!("{scheme}://{}{path}", host.to_ascii_lowercase())
}

/// Whether a list may receive an extension's tasks: one of the person's
/// that takes tasks and that they may write, never a subscribed calendar,
/// and never one kept by a service that drops Sioul's own lines (Google
/// Tasks: `capabilities::task_losses`), since the mark and the state live there.
pub fn writable(list: &vdir::Collection, config: &crate::config::Config) -> bool {
    use crate::capabilities::{Provider, provider_of_collection};
    list.kind == vdir::Kind::Calendars
        && list.takes("VTODO")
        && !list.read_only
        && list.account != vdir::SUBSCRIBED
        && list.dir.present_dir()
        && provider_of_collection(config.account(&list.account), list) != Provider::GoogleTasks
}

/// The task list a place names ("account/id"), when this device holds it.
pub fn list_at(place: &str) -> Option<vdir::Collection> {
    crate::tasks::lists().into_iter().find(|c| format!("{}/{}", c.account, c.id) == place)
}

/// The words the door writes in the person's language.
pub struct Words {
    /// The last line of a task's notes: "From GitHub, through Sioul: …".
    pub from: String,
}

/// A task of the extension's found in a list.
#[derive(Debug, Clone)]
struct Held {
    path: PathBuf,
    writable: bool,
    /// Its state line for this mark, when it has one.
    state: Option<(Word, Kept)>,
}

/// A task of a chosen list that no item holds yet, by its link.
#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    /// Its list's folder.
    dir: PathBuf,
    step: bool,
    created: i64,
    /// Sioul's own GitHub connector made it and last said it open (`CORE_WORD`).
    core_open: bool,
    /// Its links' addresses, compared as addresses.
    addresses: Vec<String>,
}

/// What the lists hold for an extension: its tasks by mark, in any list
/// (the first found kept), and the chosen lists' other tasks by the
/// addresses of their links.
#[derive(Debug, Default)]
struct Found {
    held: BTreeMap<String, Held>,
    candidates: Vec<Candidate>,
    by_address: BTreeMap<String, Vec<usize>>,
}

/// A task file's lines, when it is one this door reads (a task, not too large).
fn read_task(path: &Path) -> Option<(String, Vec<String>)> {
    if crate::files::metadata(path).map_or(true, |m| !m.present_file() || m.len() > READ_MOST) {
        return None;
    }
    let text = crate::files::read_to_string(path).ok()?;
    let unfolded = lines::unfold(&text);
    unfolded.iter().any(|l| lines::name(l) == "BEGIN" && lines::value(l).trim().eq_ignore_ascii_case("VTODO")).then_some((text, unfolded))
}

/// The lines of a task's first VTODO, its alarms aside.
fn own_lines(unfolded: &[String]) -> Vec<&String> {
    let mut depth = 0usize;
    let mut inside = false;
    let mut out = Vec::new();
    for line in unfolded {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_ascii_uppercase();
        if name == "BEGIN" {
            if inside {
                depth += 1;
            } else if value == "VTODO" {
                inside = true;
            }
            continue;
        }
        if name == "END" && inside {
            if depth == 0 {
                break;
            }
            depth -= 1;
            continue;
        }
        if inside && depth == 0 {
            out.push(line);
        }
    }
    out
}

/// The first value of a property among a task's own lines, unescaped; "" when none.
fn first_text(own: &[&String], name: &str) -> String {
    own.iter().find(|l| lines::name(l) == name).map(|l| lines::unescape(lines::value(l).trim())).unwrap_or_default()
}

/// The first line of a property among a task's own lines, as written; "" when none.
fn first_line(own: &[&String], name: &str) -> String {
    own.iter().find(|l| lines::name(l) == name).map(|l| l.to_string()).unwrap_or_default()
}

/// The addresses of a task's links and `URL` lines.
fn link_addresses(own: &[&String]) -> Vec<String> {
    own.iter().filter(|l| matches!(lines::name(l).as_str(), "LINK" | "URL")).map(|l| address_key(lines::value(l))).filter(|a| a.contains("://")).collect()
}

fn scan(extension: &str, chosen: &BTreeSet<PathBuf>, config: &crate::config::Config) -> Found {
    let key = super::tasks_key(extension);
    let ours = |mark: &str| super::uid_mark(mark).is_some_and(|m| m.extension == extension && m.agenda == key);
    let mut lists = crate::tasks::lists();
    // The chosen lists first, so that a mark on two tasks is the one there.
    lists.sort_by_key(|l| !chosen.contains(&l.dir));
    let mut found = Found::default();
    for list in lists {
        let can_write = writable(&list, config);
        let is_chosen = chosen.contains(&list.dir);
        for path in list.items() {
            let Some((text, unfolded)) = read_task(&path) else { continue };
            let own = own_lines(&unfolded);
            let uid = first_text(&own, "UID");
            let mut marks: Vec<String> = own.iter().filter(|l| lines::raw_name(l) == MARK_LINE).map(|l| lines::value(l).trim().to_string()).chain(std::iter::once(uid.clone())).filter(|m| ours(m)).collect();
            marks.dedup();
            if !marks.is_empty() {
                for mark in marks {
                    let state = own.iter().filter(|l| lines::raw_name(l) == STATE_LINE).filter_map(|l| read_state(l)).find(|(m, ..)| *m == mark).map(|(_, word, kept)| (word, kept));
                    found.held.entry(mark).or_insert_with(|| Held { path: path.clone(), writable: can_write, state });
                }
            } else if is_chosen {
                let at = found.candidates.len();
                let addresses = link_addresses(&own);
                if addresses.is_empty() {
                    continue;
                }
                for address in addresses.clone() {
                    let list = found.by_address.entry(address).or_default();
                    if list.last() != Some(&at) {
                        list.push(at);
                    }
                }
                let task = crate::tasks::task_of_text(&text, &jiff::tz::TimeZone::UTC);
                let step = task.as_ref().is_some_and(|t| t.parent().is_some());
                let created = task.as_ref().map_or(i64::MAX, |t| t.created);
                let core_open = uid.starts_with("github:") && own.iter().any(|l| lines::raw_name(l) == CORE_WORD && lines::value(l).trim() == "open");
                found.candidates.push(Candidate { path, dir: list.dir.clone(), step, created, core_open, addresses });
            }
        }
    }
    found
}

/// The task that is this item by its link, in any list chosen for the
/// extension's sets, among those no other item took: one of the set's own
/// list (`dir`) first, then not a step, then the oldest, then the first by file.
fn pick(found: &Found, taken: &BTreeSet<usize>, item: &TaskItem, dir: &Path) -> Option<usize> {
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    for address in std::iter::once(&item.address).chain(item.also.iter()).filter(|a| !a.is_empty()) {
        for &at in found.by_address.get(&address_key(address)).into_iter().flatten() {
            if !taken.contains(&at) {
                reached.insert(at);
            }
        }
    }
    reached.into_iter().min_by(|a, b| {
        let (a, b) = (&found.candidates[*a], &found.candidates[*b]);
        (a.dir != dir, a.step, a.created, &a.path).cmp(&(b.dir != dir, b.step, b.created, &b.path))
    })
}

/// A moment in UTC, as iCalendar writes it.
fn utc(at: i64) -> String {
    jiff::Timestamp::from_second(at).map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default()
}

/// A start or due line from what the item gives; "" for none.
fn when_line(name: &str, when: Option<When>) -> String {
    match when {
        None => String::new(),
        Some(When::Day(day)) => format!("{name};VALUE=DATE:{}", day.strftime("%Y%m%d")),
        Some(When::At(at)) => format!("{name}:{}", utc(at)),
    }
}

/// The notes the door writes for an item: its text and the line saying
/// where it comes from; "" when the item has no text.
fn notes_of(item: &TaskItem, words: &Words) -> String {
    if item.text.is_empty() { String::new() } else { format!("{}\n\n{}", item.text, words.from) }
}

/// The status lines of a word, the closing written for one done.
fn status_lines(word: Word, item: &TaskItem, now: i64) -> Vec<String> {
    match word {
        Word::Open => vec!["STATUS:NEEDS-ACTION".into()],
        Word::Done => vec!["STATUS:COMPLETED".into(), format!("COMPLETED:{}", utc(item.closed.unwrap_or(now))), "PERCENT-COMPLETE:100".into()],
        Word::Dropped | Word::Gone => vec!["STATUS:CANCELLED".into()],
    }
}

/// What the door keeps of an item now, with what it wrote.
fn kept_of(item: &TaskItem, set: &str, wrote: Wrote) -> Kept {
    Kept { set: set.to_string(), wrote, labels: item.labels.clone(), assigned: item.assigned.clone(), why: item.why.clone(), context: item.context.clone(), address: item.address.clone() }
}

/// A new task for an item (the module's step 3), in its set's list.
fn new_task(extension: &str, item: &TaskItem, mark: &str, set: &str, words: &Words, project: Option<&str>, now: i64) -> String {
    let stamp = utc(now);
    let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".into(), "PRODID:-//Sioul//Sioul//EN".into(), "BEGIN:VTODO".into()];
    out.push(format!("UID:{mark}"));
    out.push(format!("DTSTAMP:{stamp}"));
    out.push(format!("CREATED:{stamp}"));
    out.push(format!("SUMMARY:{}", lines::escape(&item.title)));
    let notes = notes_of(item, words);
    if !notes.is_empty() {
        out.push(format!("DESCRIPTION:{}", lines::escape(&notes)));
    }
    let word = Word::of(item.state);
    out.extend(status_lines(word, item, now));
    let (start, due) = (when_line("DTSTART", item.start), when_line("DUE", item.due));
    out.extend([start.clone(), due.clone()].into_iter().filter(|l| !l.is_empty()));
    let category = super::category(extension);
    if !item.address.is_empty() {
        let label = if item.context.is_empty() { category.clone() } else { item.context.clone() };
        out.push(crate::tasks::link_line(&crate::tasks::Link { uri: item.address.clone(), label, rel: "related".into() }));
    }
    out.push(format!("CATEGORIES:{}", lines::escape(&category)));
    if !item.area.is_empty() {
        out.push(format!("X-SIOUL-AREA:{}", item.area.to_ascii_uppercase()));
    }
    if let Some(project) = project {
        out.push(crate::tasks::project_line(project));
    }
    out.push(format!("{MARK_LINE}:{mark}"));
    let wrote = Wrote { title: said(&item.title), text: said(&notes), start: said(&start), due: said(&due) };
    out.push(state_line(mark, word, &kept_of(item, set, wrote)));
    out.extend(["END:VTODO".to_string(), "END:VCALENDAR".to_string()]);
    lines::fold(&out)
}

/// One field the service may change while it is still what Sioul wrote:
/// the line it holds now (`now`, its value `shown`), the line wanted (""
/// none), and the hash of what Sioul wrote last ("" when the person's own).
/// Whether to write it, and the hash kept now.
fn follow(shown: &str, wanted_shown: &str, wrote: &str, ours: bool) -> (bool, String) {
    if shown == wanted_shown {
        // As the service says: the door's own from now on when Sioul made the task.
        return (false, if ours || !wrote.is_empty() { said(wanted_shown) } else { String::new() });
    }
    if !wrote.is_empty() && said(shown) == wrote {
        return (true, said(wanted_shown));
    }
    // The person's own: left as it is, and never followed again.
    (false, String::new())
}

/// What the door changes on a task already there, found by its mark or
/// bound now (the module's rules): the mark when it lacks it, the status when
/// the service's word changed since the one kept, the title, notes and dates
/// while they are what Sioul wrote, and the state line. None when nothing
/// would change.
fn updated(text: &str, item: &TaskItem, mark: &str, set: &str, state: Option<&(Word, Kept)>, words: &Words, now: i64) -> Option<String> {
    let unfolded = lines::unfold(text);
    let own = own_lines(&unfolded);
    let uid = first_text(&own, "UID");
    let core = own.iter().find(|l| lines::raw_name(l) == CORE_WORD).and_then(|l| Word::of_core(lines::value(l).trim()));
    // Sioul made it: the door, or the core's GitHub connector before it.
    let ours = uid == mark || core.is_some();
    let last = state.map(|(word, _)| *word).or(core);
    let wrote = state.map(|(_, kept)| kept.wrote.clone()).unwrap_or_default();
    let word = Word::of(item.state);
    let mut dropped: BTreeSet<&'static str> = BTreeSet::new();
    let mut added: Vec<String> = Vec::new();
    if !own.iter().any(|l| lines::raw_name(l) == MARK_LINE && lines::value(l).trim() == mark) {
        added.push(format!("{MARK_LINE}:{mark}"));
    }
    // The status only when the service's word changed since the last one: never at a binding.
    if last.is_some_and(|last| last != word) {
        dropped.extend(["STATUS", "COMPLETED", "PERCENT-COMPLETE"]);
        added.extend(status_lines(word, item, now));
    }
    // The title.
    let (write, title) = follow(&first_text(&own, "SUMMARY"), &item.title, &wrote.title, ours);
    if write {
        dropped.insert("SUMMARY");
        added.push(format!("SUMMARY:{}", lines::escape(&item.title)));
    }
    // The notes.
    let notes = notes_of(item, words);
    let (write, text_said) = follow(&first_text(&own, "DESCRIPTION"), &notes, &wrote.text, ours);
    if write {
        dropped.insert("DESCRIPTION");
        if !notes.is_empty() {
            added.push(format!("DESCRIPTION:{}", lines::escape(&notes)));
        }
    }
    // The dates, as the lines Sioul writes them.
    let mut dates = Vec::new();
    for (name, when, wrote) in [("DTSTART", item.start, &wrote.start), ("DUE", item.due, &wrote.due)] {
        let wanted = when_line(name, when);
        let (write, kept) = follow(&first_line(&own, name), &wanted, wrote, ours);
        if write {
            dropped.insert(name);
            if !wanted.is_empty() {
                added.push(wanted);
            }
        }
        dates.push(kept);
    }
    let kept = kept_of(item, set, Wrote { title, text: text_said, start: dates[0].clone(), due: dates[1].clone() });
    let line = state_line(mark, word, &kept);
    let ours_line = |l: &str| lines::raw_name(l) == STATE_LINE && read_state(l).is_some_and(|(m, ..)| m == mark);
    // The door's line as it is, once: nothing else to write, nothing written.
    let same = own.iter().filter(|l| ours_line(l.as_str())).count() == 1 && own.iter().any(|l| **l == line);
    if same && added.is_empty() {
        return None;
    }
    added.push(line);
    let at = jiff::Timestamp::from_second(now).ok()?.to_zoned(jiff::tz::TimeZone::UTC);
    crate::tasks::replace_lines(text, |l| dropped.contains(lines::name(l).as_str()) || ours_line(l), added, &at).ok()
}

/// An open task let go: its item is no longer brought by a whole set (the
/// word `gone`, once), dropped unless already closed here. None when it is
/// not open by its last word.
fn let_go(text: &str, mark: &str, kept: &Kept, now: i64) -> Option<String> {
    let unfolded = lines::unfold(text);
    let own = own_lines(&unfolded);
    let open = own.iter().find(|l| lines::name(l) == "STATUS").is_none_or(|l| matches!(lines::value(l).trim().to_ascii_uppercase().as_str(), "NEEDS-ACTION" | "IN-PROCESS"));
    let mut added = vec![state_line(mark, Word::Gone, kept)];
    if open {
        added.push("STATUS:CANCELLED".into());
    }
    let at = jiff::Timestamp::from_second(now).ok()?.to_zoned(jiff::tz::TimeZone::UTC);
    let ours_line = |l: &str| lines::raw_name(l) == STATE_LINE && read_state(l).is_some_and(|(m, ..)| m == mark);
    crate::tasks::replace_lines(text, |l| ours_line(l) || (open && lines::name(l) == "STATUS"), added, &at).ok()
}

/// What a refresh does for one item, planned before anything is written.
enum Act {
    /// Written by an earlier set of the reply.
    Earlier,
    Unchanged,
    Left,
    Write { path: PathBuf, text: String, bound: bool },
    Make { path: PathBuf, text: String },
    Closed,
    Clash,
    Refused,
}

/// What a refresh did, set by set, in the reply's order: for each set that
/// has a list chosen, what was written, or why nothing was.
pub type Taken = Vec<(String, Result<Done, Problem>)>;

/// The sets of a reply written through the tasks' door (the module's
/// rules), each into the list `places` names for it ("account/id"; a set not
/// named there is not brought). `project_of` gives the project the person's
/// routes give a subject (`[<context>] <title>`), for a new task alone.
/// Nothing is written when nothing differs.
pub fn take(extension: &str, sets: &[TaskSet], places: &BTreeMap<String, String>, config: &crate::config::Config, words: &Words, project_of: &dyn Fn(&str) -> Option<String>, now: i64) -> Taken {
    // Each set's list, when it can receive tasks.
    let mut lists: BTreeMap<&str, Result<vdir::Collection, Problem>> = BTreeMap::new();
    for set in sets {
        if let Some(place) = places.get(&set.id) {
            lists.insert(&set.id, list_at(place).filter(|l| writable(l, config)).ok_or(Problem::ListGone));
        }
    }
    let chosen: BTreeSet<PathBuf> = lists.values().filter_map(|l| l.as_ref().ok()).map(|l| l.dir.clone()).collect();
    if lists.is_empty() {
        return Vec::new();
    }
    let found = scan(extension, &chosen, config);
    // The items brought this time, by mark: those of every set that has a list chosen.
    let brought: BTreeSet<String> = sets.iter().filter(|s| lists.contains_key(s.id.as_str())).flat_map(|s| s.items.iter().map(|i| super::item_mark(extension, &i.id))).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut taken_candidates: BTreeSet<usize> = BTreeSet::new();
    let mut out: Taken = Vec::new();
    let mut written: BTreeSet<PathBuf> = BTreeSet::new();
    for set in sets {
        let Some(list) = lists.get(set.id.as_str()) else { continue };
        let list = match list {
            Ok(list) => list,
            Err(problem) => {
                out.push((set.id.clone(), Err(*problem)));
                continue;
            }
        };
        let key = super::set_key(extension, &set.id);
        let mut done = Done { items: set.items.len(), ..Done::default() };
        let mut acts: Vec<Act> = Vec::with_capacity(set.items.len());
        for item in &set.items {
            let mark = super::item_mark(extension, &item.id);
            if !seen.insert(mark.clone()) {
                acts.push(Act::Earlier);
                continue;
            }
            let act = if let Some(there) = found.held.get(&mark) {
                if !there.writable {
                    Act::Left
                } else {
                    match crate::files::read_to_string(&there.path) {
                        Err(_) => Act::Refused,
                        Ok(text) => match updated(&text, item, &mark, &key, there.state.as_ref(), words, now) {
                            None => Act::Unchanged,
                            Some(text) => Act::Write { path: there.path.clone(), text, bound: false },
                        },
                    }
                }
            } else if let Some(at) = pick(&found, &taken_candidates, item, &list.dir) {
                taken_candidates.insert(at);
                let path = found.candidates[at].path.clone();
                match crate::files::read_to_string(&path) {
                    Err(_) => Act::Refused,
                    Ok(text) => match updated(&text, item, &mark, &key, None, words, now) {
                        None => Act::Unchanged,
                        Some(text) => Act::Write { path, text, bound: true },
                    },
                }
            } else if item.state != ItemState::Open {
                Act::Closed
            } else {
                let path = list.dir.join(super::event_file(&mark));
                if path.present() {
                    Act::Clash
                } else {
                    let subject = if item.context.is_empty() { item.title.clone() } else { format!("[{}] {}", item.context, item.title) };
                    let text = new_task(extension, item, &mark, &key, words, project_of(&subject).as_deref(), now);
                    if text.len() > MOST_FILE_BYTES { Act::Refused } else { Act::Make { path, text } }
                }
            };
            acts.push(act);
        }
        for act in acts {
            match act {
                Act::Earlier | Act::Unchanged => done.unchanged += 1,
                Act::Left => done.left += 1,
                Act::Closed => done.closed += 1,
                Act::Clash => done.clash += 1,
                Act::Refused => done.refused += 1,
                Act::Write { path, text, bound } => match vdir::write_item(&path, &text) {
                    Ok(()) => {
                        written.insert(path);
                        if bound { done.bound += 1 } else { done.updated += 1 }
                    }
                    Err(why) => {
                        eprintln!("sioul: extensions: {extension}: a task not written: {why}");
                        done.refused += 1;
                    }
                },
                Act::Make { path, text } => match vdir::write_item(&path, &text) {
                    Ok(()) => {
                        written.insert(path);
                        done.made += 1;
                    }
                    Err(why) => {
                        eprintln!("sioul: extensions: {extension}: a task not made: {why}");
                        done.refused += 1;
                    }
                },
            }
        }
        // Gone: in a whole set, its open tasks whose item no set brings now.
        if set.whole {
            for (mark, there) in &found.held {
                let Some((Word::Open, kept)) = there.state.as_ref() else { continue };
                if kept.set != key || brought.contains(mark) || !there.writable || written.contains(&there.path) {
                    continue;
                }
                let Some(text) = crate::files::read_to_string(&there.path).ok().and_then(|text| let_go(&text, mark, kept, now)) else { continue };
                match vdir::write_item(&there.path, &text) {
                    Ok(()) => {
                        written.insert(there.path.clone());
                        done.gone += 1;
                    }
                    Err(why) => {
                        eprintln!("sioul: extensions: {extension}: a task not let go: {why}");
                        done.refused += 1;
                    }
                }
            }
        }
        out.push((set.id.clone(), Ok(done)));
    }
    // The tasks Sioul's own GitHub connector made and left open, in a list the reply writes
    // into, that no item of a set given a place is (unassigned, or closed before the move):
    // when every such set is whole, no longer the person's, as the connector itself would
    // have said, once, in its own line. GitHub's extension alone: another extension's sets
    // say nothing of GitHub's issues. Nothing else of them is touched; none is deleted.
    //
    // And, whole or not, a second task of one issue: one the connector made, on a device that
    // still runs it, of an issue whose own task the door had already made or bound (its item
    // held by its mark in another file) while the move had not reached that device. It is never
    // bound (the mark is held), so it would stay open beside the door's until the issue left
    // every set, then be dropped rather than done: let go the same way, once (the GitHub review
    // of 3 December 2026, M1).
    let brought_sets: Vec<&TaskSet> = sets.iter().filter(|s| lists.contains_key(s.id.as_str())).collect();
    if extension == crate::github::EXTENSION && !brought_sets.is_empty() {
        let addresses_of = |i: &TaskItem| std::iter::once(i.address.clone()).chain(i.also.iter().cloned()).filter(|a| !a.is_empty()).map(|a| address_key(&a)).collect::<Vec<_>>();
        let every_whole = brought_sets.iter().all(|s| s.whole);
        let addresses: BTreeSet<String> = brought_sets.iter().flat_map(|s| s.items.iter()).flat_map(addresses_of).collect();
        let doubled: BTreeSet<String> = sets.iter().flat_map(|s| s.items.iter()).filter(|i| found.held.contains_key(&super::item_mark(extension, &i.id))).flat_map(addresses_of).collect();
        let mut let_go_now = 0;
        for (at, candidate) in found.candidates.iter().enumerate() {
            if !candidate.core_open || taken_candidates.contains(&at) || written.contains(&candidate.path) {
                continue;
            }
            let double = candidate.addresses.iter().any(|a| doubled.contains(a));
            let no_longer_brought = every_whole && !candidate.addresses.iter().any(|a| addresses.contains(a));
            if !double && !no_longer_brought {
                continue;
            }
            let Some(text) = crate::files::read_to_string(&candidate.path).ok().and_then(|text| core_gone(&text, now)) else { continue };
            match vdir::write_item(&candidate.path, &text) {
                Ok(()) => let_go_now += 1,
                Err(why) => eprintln!("sioul: extensions: {extension}: a task of the connector not let go: {why}"),
            }
        }
        if let Some((_, Ok(done))) = out.iter_mut().find(|(_, result)| result.is_ok()) {
            done.gone += let_go_now;
        }
    }
    out
}

/// A task Sioul's own GitHub connector made and left open, whose issue no
/// set brings any longer: its own word `gone`, and dropped unless the
/// person already closed it (the connector's own rule). None when it is not
/// open by that word.
fn core_gone(text: &str, now: i64) -> Option<String> {
    let unfolded = lines::unfold(text);
    let own = own_lines(&unfolded);
    if !own.iter().any(|l| lines::raw_name(l) == CORE_WORD && lines::value(l).trim() == "open") {
        return None;
    }
    let open = own.iter().find(|l| lines::name(l) == "STATUS").is_none_or(|l| matches!(lines::value(l).trim().to_ascii_uppercase().as_str(), "NEEDS-ACTION" | "IN-PROCESS"));
    let mut added = vec![format!("{CORE_WORD}:gone")];
    if open {
        added.push("STATUS:CANCELLED".into());
    }
    let at = jiff::Timestamp::from_second(now).ok()?.to_zoned(jiff::tz::TimeZone::UTC);
    crate::tasks::replace_lines(text, |l| lines::raw_name(l) == CORE_WORD || (open && lines::name(l) == "STATUS"), added, &at).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::{event_file, item_mark, reply::refresh_reply};
    use crate::vdir::{Kind, LOCAL};
    use serde_json::json;

    const NOW: i64 = 1_795_000_000;

    fn words() -> Words {
        Words { from: "From Github, through Sioul.".into() }
    }

    fn list(name: &str) -> vdir::Collection {
        crate::config::stand_ins_only();
        vdir::create(Kind::Calendars, LOCAL, name, None, &["VTODO"]).unwrap()
    }

    fn config() -> crate::config::Config {
        crate::config::Config::default()
    }

    /// An item as an extension hands it (invented data), with `more` keys.
    fn item(id: &str, more: serde_json::Value) -> serde_json::Value {
        let number = id.rsplit('#').next().unwrap_or("1");
        let mut item = json!({ "id": id, "title": format!("Issue {number}"), "state": "open", "address": format!("https://github.com/octo--org/project/issues/{number}"), "context": "octo--org/project", "labels": ["bug"], "assigned": ["octo--dev"], "why": "assigned", "area": "work" });
        for (key, value) in more.as_object().unwrap() {
            item[key] = value.clone();
        }
        item
    }

    /// The sets of a reply, read as Sioul reads them.
    fn sets(sets: serde_json::Value) -> Vec<TaskSet> {
        refresh_reply(&json!({ "tasks": sets }).to_string()).unwrap().tasks
    }

    fn one_set(items: serde_json::Value) -> Vec<TaskSet> {
        sets(json!([{ "id": "assigned", "name": "Assigned to you", "whole": true, "items": items }]))
    }

    fn places(list: &vdir::Collection, ids: &[&str]) -> BTreeMap<String, String> {
        ids.iter().map(|id| (id.to_string(), format!("{}/{}", list.account, list.id))).collect()
    }

    /// The door run for `ext`: each test an extension of its own, so that the
    /// marks of one never meet another's in the lists every test shares.
    fn run(ext: &str, sets: &[TaskSet], places: &BTreeMap<String, String>, now: i64) -> Taken {
        take(ext, sets, places, &config(), &words(), &|_| None, now)
    }

    fn done(taken: &Taken, set: &str) -> Done {
        taken.iter().find(|(id, _)| id == set).unwrap().1.unwrap()
    }

    /// Every file of a folder, by name, with its text.
    fn files(dir: &Path) -> BTreeMap<String, String> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "ics")).map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read_to_string(e.path()).unwrap())).collect()
    }

    fn task_at(path: &Path) -> crate::tasks::Task {
        crate::tasks::task_of_text(&std::fs::read_to_string(path).unwrap(), &jiff::tz::TimeZone::UTC).unwrap()
    }

    /// The unfolded lines of a file but its stamps.
    fn lines_of(text: &str) -> Vec<String> {
        lines::unfold(text).into_iter().filter(|l| !matches!(lines::name(l).as_str(), "DTSTAMP" | "LAST-MODIFIED" | "SEQUENCE")).collect()
    }

    /// A task the core's GitHub connector made, as it wrote it (invented data).
    fn core_task(list: &vdir::Collection, number: u32, word: &str, status: &str) -> PathBuf {
        let path = list.dir.join(format!("github-octo-project-{number}.ics"));
        std::fs::write(
            &path,
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VTODO\r\nUID:github:octo--org/project#{number}\r\nDTSTAMP:20261001T100000Z\r\nCREATED:20261001T100000Z\r\nSUMMARY:Issue {number}\r\nSTATUS:{status}\r\nX-SIOUL-GITHUB:{word}\r\nX-SIOUL-GITHUB-REASON:assign\r\nX-SIOUL-LINK;LINKREL=related;LABEL=octo--org/project #{number};VALUE=URI:https://github.com/octo--org/project/issues/{number}\r\nX-SIOUL-REFID:octo\r\nEND:VTODO\r\nEND:VCALENDAR\r\n"
            ),
        )
        .unwrap();
        path
    }

    /// A new task carries its fields; the same reply again writes nothing.
    #[test]
    fn a_new_task_carries_its_fields_and_the_same_reply_writes_nothing() {
        const EXT: &str = "t-a-new-task-carries-its-field";
        let list = list("Tasks new");
        let reply = one_set(json!([item("octo--org/project#12", json!({ "text": "Steps to reproduce.", "due": "2026-11-25" }))]));
        let taken = take(EXT, &reply, &places(&list, &["assigned"]), &config(), &words(), &|subject| (subject == "[octo--org/project] Issue 12").then(|| "octo".to_string()), NOW);
        assert_eq!(done(&taken, "assigned").made, 1);
        let mark = item_mark(EXT, "octo--org/project#12");
        let path = list.dir.join(event_file(&mark));
        let task = task_at(&path);
        assert_eq!((task.uid.as_str(), task.title.as_str(), task.status), (mark.as_str(), "Issue 12", crate::tasks::Status::NeedsAction));
        assert_eq!(task.notes, "Steps to reproduce.\n\nFrom Github, through Sioul.");
        assert_eq!((task.due.as_str(), task.area.as_str(), task.projects.clone()), ("2026-11-25", "work", vec!["octo".to_string()]));
        assert_eq!(task.links[0].uri, "https://github.com/octo--org/project/issues/12");
        assert_eq!(task.categories, vec![crate::extensions::category(EXT)]);
        let about = about(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!((about.extension.as_str(), about.word, about.kept.labels.clone(), about.kept.assigned.clone(), about.kept.why.as_str(), about.kept.context.as_str()), (EXT, Word::Open, vec!["bug".to_string()], vec!["octo--dev".to_string()], "assigned", "octo--org/project"));
        let before = files(&list.dir);
        let again = run(EXT, &reply, &places(&list, &["assigned"]), NOW + 600);
        assert_eq!((done(&again, "assigned").unchanged, done(&again, "assigned").made), (1, 0));
        assert_eq!(files(&list.dir), before, "nothing written when nothing changes");
        // An item already closed with no task here: none made.
        let closed = run(EXT, &one_set(json!([item("octo--org/project#13", json!({ "state": "done" }))])), &places(&list, &["assigned"]), NOW);
        assert_eq!(done(&closed, "assigned").closed, 1);
        assert_eq!(files(&list.dir).len(), 1);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The core's own task is bound by its address: its UID, file and every
    /// line kept, the mark and the state line alone added, no status changed.
    #[test]
    fn a_task_the_core_made_is_bound_by_its_address_and_keeps_everything() {
        const EXT: &str = "t-a-task-the-core-made-is-boun";
        let list = list("Tasks core");
        let path = core_task(&list, 12, "open", "NEEDS-ACTION");
        let before = std::fs::read_to_string(&path).unwrap();
        let reply = one_set(json!([item("octo--org/project#12", json!({ "also": ["https://github.com/octo--org/project/pull/12"] }))]));
        let taken = run(EXT, &reply, &places(&list, &["assigned"]), NOW);
        assert_eq!((done(&taken, "assigned").bound, done(&taken, "assigned").made), (1, 0));
        assert_eq!(files(&list.dir).len(), 1, "no task doubled");
        let after = std::fs::read_to_string(&path).unwrap();
        let (old, new) = (lines_of(&before), lines_of(&after));
        let gained: Vec<&String> = new.iter().filter(|l| !old.contains(l)).collect();
        let lost: Vec<&String> = old.iter().filter(|l| !new.contains(l)).collect();
        assert!(lost.is_empty(), "nothing of the task taken: {lost:?}");
        assert_eq!(gained.len(), 2, "{gained:?}");
        assert!(gained.iter().any(|l| lines::raw_name(l) == MARK_LINE) && gained.iter().any(|l| lines::raw_name(l) == STATE_LINE));
        assert_eq!(task_at(&path).uid, "github:octo--org/project#12");
        // The next refresh writes nothing; then the title follows GitHub (Sioul wrote it).
        assert_eq!(done(&run(EXT, &reply, &places(&list, &["assigned"]), NOW + 60), "assigned").unchanged, 1);
        let renamed = one_set(json!([item("octo--org/project#12", json!({ "title": "Crash when exporting" }))]));
        assert_eq!(done(&run(EXT, &renamed, &places(&list, &["assigned"]), NOW + 120), "assigned").updated, 1);
        assert_eq!(task_at(&path).title, "Crash when exporting");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The core's last word is read once: a task the core closed whose item
    /// is still closed stays as it is; a task the person ticked done stays
    /// done while the item is open.
    #[test]
    fn the_core_s_last_word_is_read_once() {
        const EXT: &str = "t-the-core-s-last-word-is-read";
        let list = list("Tasks core word");
        let closed = core_task(&list, 1, "completed", "COMPLETED");
        let ticked = core_task(&list, 2, "open", "COMPLETED");
        let reply = one_set(json!([item("octo--org/project#1", json!({ "state": "done" })), item("octo--org/project#2", json!({}))]));
        run(EXT, &reply, &places(&list, &["assigned"]), NOW);
        assert_eq!(task_at(&closed).status, crate::tasks::Status::Completed);
        assert_eq!(task_at(&ticked).status, crate::tasks::Status::Completed, "ticked done here, open there: stays done");
        assert_eq!(about(&std::fs::read_to_string(&ticked).unwrap()).unwrap().word, Word::Open);
        // Reopened there: the item's word changed since the last one: open here again.
        let reopened = one_set(json!([item("octo--org/project#1", json!({})), item("octo--org/project#2", json!({}))]));
        run(EXT, &reopened, &places(&list, &["assigned"]), NOW + 60);
        assert_eq!(task_at(&closed).status, crate::tasks::Status::NeedsAction);
        assert_eq!(task_at(&ticked).status, crate::tasks::Status::Completed, "its word did not change");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The state follows the service only when its word changes: closed
    /// there, done here with its date; dropped there, dropped here.
    #[test]
    fn the_state_follows_the_service_only_when_it_changes() {
        const EXT: &str = "t-the-state-follows-the-servic";
        let list = list("Tasks state");
        let one = |state: &str| {
            let closed = if state == "open" { serde_json::Value::Null } else { json!("2026-11-21T09:00:00Z") };
            one_set(json!([item("octo--org/project#5", json!({ "state": state, "closed": closed }))]))
        };
        run(EXT, &one("open"), &places(&list, &["assigned"]), NOW);
        let path = list.dir.join(event_file(&item_mark(EXT, "octo--org/project#5")));
        // Dropped here by the person while open there: stays dropped.
        let text = std::fs::read_to_string(&path).unwrap();
        let zone = jiff::tz::TimeZone::UTC;
        let at = jiff::Timestamp::from_second(NOW).unwrap().to_zoned(zone.clone());
        std::fs::write(&path, crate::tasks::set_status(&text, crate::tasks::Status::Cancelled, &zone, &at).unwrap()).unwrap();
        assert_eq!(done(&run(EXT, &one("open"), &places(&list, &["assigned"]), NOW + 60), "assigned").unchanged, 1);
        assert_eq!(task_at(&path).status, crate::tasks::Status::Cancelled);
        // Closed as done there: done here, GitHub's date.
        run(EXT, &one("done"), &places(&list, &["assigned"]), NOW + 120);
        let task = task_at(&path);
        assert_eq!(task.status, crate::tasks::Status::Completed);
        assert_eq!(task.completed, Some("2026-11-21T09:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second()));
        run(EXT, &one("dropped"), &places(&list, &["assigned"]), NOW + 180);
        assert_eq!(task_at(&path).status, crate::tasks::Status::Cancelled);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The title, the notes and the dates follow the service while they are
    /// Sioul's; renamed, dated or written by the person, they stay the person's.
    #[test]
    fn what_the_person_changed_stays_as_changed() {
        const EXT: &str = "t-what-the-person-changed-stay";
        let list = list("Tasks changed by the person");
        let reply = |title: &str, text: &str, due: &str| one_set(json!([item("octo--org/project#7", json!({ "title": title, "text": text, "due": due }))]));
        run(EXT, &reply("First", "Body", "2026-11-25"), &places(&list, &["assigned"]), NOW);
        let path = list.dir.join(event_file(&item_mark(EXT, "octo--org/project#7")));
        // The service changes them: they follow.
        run(EXT, &reply("Second", "Body two", "2026-11-26"), &places(&list, &["assigned"]), NOW + 60);
        let task = task_at(&path);
        assert_eq!((task.title.as_str(), task.due.as_str()), ("Second", "2026-11-26"));
        assert!(task.notes.starts_with("Body two"));
        // The person renames it, writes notes, sets a date: the person's from now on.
        let text = std::fs::read_to_string(&path).unwrap();
        let at = jiff::Timestamp::from_second(NOW).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
        let mine = crate::tasks::replace_lines(&text, |l| matches!(lines::name(l).as_str(), "SUMMARY" | "DESCRIPTION" | "DUE"), vec!["SUMMARY:My name".into(), "DESCRIPTION:My notes".into(), "DUE;VALUE=DATE:20261201".into()], &at).unwrap();
        std::fs::write(&path, &mine).unwrap();
        run(EXT, &reply("Third", "Body three", "2026-11-27"), &places(&list, &["assigned"]), NOW + 120);
        let task = task_at(&path);
        assert_eq!((task.title.as_str(), task.notes.as_str(), task.due.as_str()), ("My name", "My notes", "2026-12-01"));
        // Its labels follow all the same, in the door's line.
        run(EXT, &one_set(json!([item("octo--org/project#7", json!({ "title": "Fourth", "labels": ["export"] }))])), &places(&list, &["assigned"]), NOW + 180);
        assert_eq!(about(&std::fs::read_to_string(&path).unwrap()).unwrap().kept.labels, vec!["export".to_string()]);
        assert_eq!(task_at(&path).title, "My name");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A task the person made by hand with the item's link is bound, its
    /// title, status and every line kept; a title alone never binds; several
    /// with the link: the one that is not a step, then the oldest.
    #[test]
    fn a_task_made_by_hand_is_bound_by_its_link_never_by_its_title() {
        const EXT: &str = "t-a-task-made-by-hand-is-bound";
        let list = list("Tasks hand");
        let write = |file: &str, lines: &str| {
            let path = list.dir.join(file);
            std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VTODO\r\n{lines}END:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
            path
        };
        let titled = write("a.ics", "UID:a\r\nCREATED:20261001T100000Z\r\nSUMMARY:Issue 3\r\nSTATUS:NEEDS-ACTION\r\n");
        let step = write("b.ics", "UID:b\r\nCREATED:20261001T100000Z\r\nSUMMARY:Look at it\r\nRELATED-TO;RELTYPE=PARENT:x\r\nURL:https://GitHub.com/octo--org/project/issues/3/\r\n");
        let older = write("c.ics", "UID:c\r\nCREATED:20261002T100000Z\r\nSUMMARY:Mine\r\nSTATUS:COMPLETED\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:https://github.com/octo--org/project/pull/3#top\r\n");
        let newer = write("d.ics", "UID:d\r\nCREATED:20261003T100000Z\r\nSUMMARY:Mine too\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:https://github.com/octo--org/project/issues/3\r\n");
        let reply = one_set(json!([item("octo--org/project#3", json!({ "also": ["https://github.com/octo--org/project/pull/3"] }))]));
        let taken = run(EXT, &reply, &places(&list, &["assigned"]), NOW);
        assert_eq!((done(&taken, "assigned").bound, done(&taken, "assigned").made), (1, 0));
        let mark = item_mark(EXT, "octo--org/project#3");
        // Read unfolded: a line as long as the mark's is folded where it is written.
        let marked = |p: &Path| lines::unfold(&std::fs::read_to_string(p).unwrap()).iter().any(|l| l.contains(&mark));
        assert!(marked(&older) && !marked(&newer) && !marked(&step) && !marked(&titled), "the oldest that is not a step, by its link");
        let task = task_at(&older);
        assert_eq!((task.title.as_str(), task.status), ("Mine", crate::tasks::Status::Completed), "binding changes no status, no title");
        // The title of a task bound by hand never follows the service.
        run(EXT, &one_set(json!([item("octo--org/project#3", json!({ "title": "Renamed there" }))])), &places(&list, &["assigned"]), NOW + 60);
        assert_eq!(task_at(&older).title, "Mine");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// Gone: in a whole set, an open task whose item is no longer brought is
    /// dropped, once; one closed here stays as it is; a set not whole lets
    /// nothing go; nothing is ever deleted.
    #[test]
    fn an_item_no_longer_brought_is_let_go_once_and_never_deleted() {
        const EXT: &str = "t-an-item-no-longer-brought-is";
        let list = list("Tasks gone");
        run(EXT, &one_set(json!([item("octo--org/project#1", json!({})), item("octo--org/project#2", json!({}))])), &places(&list, &["assigned"]), NOW);
        let first = list.dir.join(event_file(&item_mark(EXT, "octo--org/project#1")));
        let second = list.dir.join(event_file(&item_mark(EXT, "octo--org/project#2")));
        // Not whole: absence proves nothing.
        let partial = sets(json!([{ "id": "assigned", "name": "A", "items": [item("octo--org/project#2", json!({}))] }]));
        assert_eq!(done(&run(EXT, &partial, &places(&list, &["assigned"]), NOW + 60), "assigned").gone, 0);
        assert_eq!(task_at(&first).status, crate::tasks::Status::NeedsAction);
        // Whole, and the item in a set without a list: let go.
        let whole = sets(json!([{ "id": "assigned", "name": "A", "whole": true, "items": [item("octo--org/project#2", json!({}))] }, { "id": "mentioned", "name": "M", "whole": true, "items": [item("octo--org/project#1", json!({}))] }]));
        assert_eq!(done(&run(EXT, &whole, &places(&list, &["assigned"]), NOW + 120), "assigned").gone, 1);
        assert_eq!(task_at(&first).status, crate::tasks::Status::Cancelled);
        assert_eq!(about(&std::fs::read_to_string(&first).unwrap()).unwrap().word, Word::Gone);
        assert_eq!(done(&run(EXT, &whole, &places(&list, &["assigned"]), NOW + 180), "assigned").gone, 0, "once");
        assert!(first.exists() && second.exists());
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The move: an issue closed as completed between the connector's last
    /// run and the extension's first is done here, with GitHub's date, never
    /// let go as gone; one closed as not planned is dropped; one still open
    /// and handed is bound as it is.
    #[test]
    fn an_issue_closed_between_the_connector_and_the_extension_is_done_not_gone() {
        const EXT: &str = "t-an-issue-closed-between-the";
        let list = list("Tasks closed meanwhile");
        let completed = core_task(&list, 30, "open", "NEEDS-ACTION");
        let dropped = core_task(&list, 31, "open", "NEEDS-ACTION");
        let open = core_task(&list, 32, "open", "NEEDS-ACTION");
        let first = one_set(json!([
            item("octo--org/project#30", json!({ "state": "done", "closed": "2026-11-21T09:00:00Z" })),
            item("octo--org/project#31", json!({ "state": "dropped", "closed": "2026-11-21T10:00:00Z" })),
            item("octo--org/project#32", json!({}))
        ]));
        let done_now = done(&run(EXT, &first, &places(&list, &["assigned"]), NOW), "assigned");
        assert_eq!((done_now.bound, done_now.gone, done_now.made), (3, 0, 0));
        let task = task_at(&completed);
        assert_eq!((task.status, task.completed), (crate::tasks::Status::Completed, Some("2026-11-21T09:00:00Z".parse::<jiff::Timestamp>().unwrap().as_second())));
        assert_eq!(about(&std::fs::read_to_string(&completed).unwrap()).unwrap().word, Word::Done);
        assert_eq!(task_at(&dropped).status, crate::tasks::Status::Cancelled);
        assert_eq!(task_at(&open).status, crate::tasks::Status::NeedsAction);
        // The next run, the closed ones no longer handed (past the ninety days): nothing let go, nothing changed.
        let later = one_set(json!([item("octo--org/project#32", json!({}))]));
        let before = std::fs::read_to_string(&completed).unwrap();
        assert_eq!(done(&run(EXT, &later, &places(&list, &["assigned"]), NOW + 60), "assigned").gone, 0, "a task done stays done: gone touches open ones alone");
        assert_eq!(std::fs::read_to_string(&completed).unwrap(), before);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// The connector's old task whose issue no whole set brings any longer
    /// (unassigned before the move) is let go once, in its own line; a set
    /// not whole lets nothing go.
    #[test]
    fn an_old_task_of_the_connector_no_longer_brought_is_let_go_once() {
        // GitHub's own extension alone lets the connector's tasks go.
        const EXT: &str = crate::github::EXTENSION;
        let list = list("Tasks connector gone");
        let kept = core_task(&list, 20, "open", "NEEDS-ACTION");
        let left = core_task(&list, 21, "open", "NEEDS-ACTION");
        let another = one_set(json!([item("octo--org/project#99", json!({}))]));
        assert_eq!(done(&run("t-another-extension", &another, &places(&list, &["assigned"]), NOW), "assigned").gone, 0, "another extension's whole set says nothing of GitHub's issues");
        assert_eq!(task_at(&left).status, crate::tasks::Status::NeedsAction);
        let partial = sets(json!([{ "id": "assigned", "name": "A", "items": [item("octo--org/project#20", json!({}))] }]));
        run(EXT, &partial, &places(&list, &["assigned"]), NOW);
        assert_eq!(task_at(&left).status, crate::tasks::Status::NeedsAction, "absence proves nothing");
        let whole = one_set(json!([item("octo--org/project#20", json!({}))]));
        assert_eq!(done(&run(EXT, &whole, &places(&list, &["assigned"]), NOW + 60), "assigned").gone, 1);
        assert_eq!(task_at(&left).status, crate::tasks::Status::Cancelled);
        assert!(std::fs::read_to_string(&left).unwrap().contains("X-SIOUL-GITHUB:gone"));
        assert_eq!(task_at(&kept).status, crate::tasks::Status::NeedsAction);
        assert_eq!(done(&run(EXT, &whole, &places(&list, &["assigned"]), NOW + 120), "assigned").gone, 0, "once");
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A task the connector made on a device that still runs it, of an issue
    /// the door already made a task of here (the move not yet there), is let
    /// go once, whole set or not: never a second open task of one issue left
    /// beside the door's until it is dropped as gone (the GitHub review of 3
    /// December 2026, M1). The door's own task, and every other line of the
    /// connector's, stay as they are; nothing is deleted.
    #[test]
    fn a_second_task_the_connector_made_during_the_move_is_let_go_once() {
        const EXT: &str = crate::github::EXTENSION;
        let list = list("Tasks connector doubled");
        // Not whole: absence would prove nothing, but the item is held by its mark.
        let reply = sets(json!([{ "id": "assigned", "name": "A", "items": [item("octo--org/project#77", json!({}))] }]));
        assert_eq!(done(&run(EXT, &reply, &places(&list, &["assigned"]), NOW), "assigned").made, 1);
        let ours = list.dir.join(event_file(&item_mark(EXT, "octo--org/project#77")));
        let ours_before = std::fs::read_to_string(&ours).unwrap();
        // The phone's connector, before the switch reached it, made its own task of the same issue.
        let doubled = core_task(&list, 77, "open", "NEEDS-ACTION");
        let taken = run(EXT, &reply, &places(&list, &["assigned"]), NOW + 60);
        assert_eq!((done(&taken, "assigned").gone, done(&taken, "assigned").made), (1, 0));
        let text = std::fs::read_to_string(&doubled).unwrap();
        assert!(text.contains("X-SIOUL-GITHUB:gone") && text.contains("UID:github:octo--org/project#77") && text.contains("X-SIOUL-REFID:octo"), "its own line, the rest kept: {text}");
        assert_eq!(task_at(&doubled).status, crate::tasks::Status::Cancelled);
        assert_eq!(std::fs::read_to_string(&ours).unwrap(), ours_before, "the door's own task untouched");
        assert_eq!(task_at(&ours).status, crate::tasks::Status::NeedsAction);
        // Once: the next run writes nothing to it.
        let after = std::fs::read_to_string(&doubled).unwrap();
        assert_eq!(done(&run(EXT, &reply, &places(&list, &["assigned"]), NOW + 120), "assigned").gone, 0);
        assert_eq!(std::fs::read_to_string(&doubled).unwrap(), after);
        // A connector's task the door has no task of yet is bound by its link, as at the move, never let go.
        let unbound = core_task(&list, 78, "open", "NEEDS-ACTION");
        let two = sets(json!([{ "id": "assigned", "name": "A", "items": [item("octo--org/project#77", json!({})), item("octo--org/project#78", json!({}))] }]));
        assert_eq!(done(&run(EXT, &two, &places(&list, &["assigned"]), NOW + 180), "assigned").bound, 1);
        assert_eq!(task_at(&unbound).status, crate::tasks::Status::NeedsAction);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// An item two sets hand is one task, in the first set's list; a set
    /// whose list is gone writes nothing and says so; a set not brought
    /// writes nothing.
    #[test]
    fn an_item_of_two_sets_is_one_task_and_a_gone_list_takes_nothing() {
        const EXT: &str = "t-an-item-of-two-sets-is-one-t";
        let first = list("Tasks two sets");
        let other = list("Tasks other set");
        let both = sets(json!([{ "id": "assigned", "name": "A", "items": [item("octo--org/project#9", json!({}))] }, { "id": "mentioned", "name": "M", "items": [item("octo--org/project#9", json!({})), item("octo--org/project#10", json!({}))] }]));
        let mut chosen = places(&first, &["assigned"]);
        chosen.insert("mentioned".into(), format!("{}/{}", other.account, other.id));
        let taken = run(EXT, &both, &chosen, NOW);
        assert_eq!((done(&taken, "assigned").made, done(&taken, "mentioned").made, done(&taken, "mentioned").unchanged), (1, 1, 1));
        assert_eq!((files(&first.dir).len(), files(&other.dir).len()), (1, 1));
        // Not brought: nothing written for it.
        let only = run(EXT, &both, &places(&first, &["assigned"]), NOW + 60);
        assert_eq!(only.len(), 1);
        chosen.insert("mentioned".into(), "local/nowhere".into());
        let gone = run(EXT, &both, &chosen, NOW + 120);
        assert_eq!(gone.iter().find(|(id, _)| id == "mentioned").unwrap().1, Err(Problem::ListGone));
        let _ = std::fs::remove_dir_all(&first.dir);
        let _ = std::fs::remove_dir_all(&other.dir);
    }

    /// A task the person keeps in the list of another set brought, with the
    /// item's link, is bound there: no second task in the first set's list.
    #[test]
    fn a_linked_task_in_another_chosen_list_is_bound_not_doubled() {
        const EXT: &str = "t-a-linked-task-in-another-list";
        let first = list("Tasks first set");
        let second = list("Tasks second set");
        let path = second.dir.join("mine.ics");
        std::fs::write(&path, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:mine-40\r\nSUMMARY:Mine\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:https://github.com/octo--org/project/issues/40\r\nEND:VTODO\r\nEND:VCALENDAR\r\n").unwrap();
        let both = sets(json!([{ "id": "assigned", "name": "A", "items": [item("octo--org/project#40", json!({}))] }, { "id": "mentioned", "name": "M", "items": [item("octo--org/project#40", json!({}))] }]));
        let mut chosen = places(&first, &["assigned"]);
        chosen.insert("mentioned".into(), format!("{}/{}", second.account, second.id));
        let taken = run(EXT, &both, &chosen, NOW);
        assert_eq!((done(&taken, "assigned").bound, done(&taken, "assigned").made), (1, 0));
        assert!(files(&first.dir).is_empty(), "nothing made in the first set's list");
        assert!(lines::unfold(&std::fs::read_to_string(&path).unwrap()).iter().any(|l| l.contains(&item_mark(EXT, "octo--org/project#40"))));
        let _ = std::fs::remove_dir_all(&first.dir);
        let _ = std::fs::remove_dir_all(&second.dir);
    }

    /// Lines of the person's own, steps and ties are never touched; the door
    /// cannot write outside its list whatever the ids.
    #[test]
    fn the_door_touches_only_its_own_lines_and_its_own_folder() {
        const EXT: &str = "t-the-door-touches-only-its-ow";
        let list = list("Tasks own lines");
        let path = core_task(&list, 4, "open", "NEEDS-ACTION");
        let mut text = std::fs::read_to_string(&path).unwrap();
        text = text.replace("END:VTODO", "X-SIOUL-ESTIMATE-FIRST:30\r\nESTIMATED-DURATION:PT30M\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:mid:abc@example.org\r\nCATEGORIES:Mine\r\nEND:VTODO");
        std::fs::write(&path, &text).unwrap();
        run(EXT, &one_set(json!([item("octo--org/project#4", json!({ "title": "Retitled", "labels": ["x"] }))])), &places(&list, &["assigned"]), NOW);
        let after = lines_of(&std::fs::read_to_string(&path).unwrap());
        for kept in ["X-SIOUL-ESTIMATE-FIRST:30", "ESTIMATED-DURATION:PT30M", "X-SIOUL-LINK;LINKREL=related;VALUE=URI:mid:abc@example.org", "CATEGORIES:Mine", "X-SIOUL-REFID:octo", "X-SIOUL-GITHUB-REASON:assign"] {
            assert!(after.iter().any(|l| l == kept), "{kept} kept");
        }
        for id in ["../../x", "a/b\\c", "\r\nBEGIN:VTODO"] {
            run(EXT, &one_set(json!([item(id, json!({ "address": null }))])), &places(&list, &["assigned"]), NOW);
        }
        assert!(files(&list.dir).keys().all(|name| (name.starts_with("github-") || name.starts_with(&format!("{EXT}-"))) && name.trim_end_matches(".ics").bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')));
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    #[test]
    fn addresses_compare_as_addresses() {
        assert_eq!(address_key("HTTPS://GitHub.com/Octo/project/issues/3/#c1"), "https://github.com/Octo/project/issues/3");
        assert_ne!(address_key("https://github.com/octo--org/project/issues/3"), address_key("https://github.com/octo--org/project/issues/30"));
        assert_eq!(address_key("https://github.com/x?a=1"), "https://github.com/x?a=1");
    }

    /// A dry run of the move on a copy of a real profile, to prove "bind,
    /// never copy": the copy's own GitHub list, handed back as the GitHub
    /// extension would hand it (each task's own link and its connector's last
    /// word), the door run on the copy, and numbers alone said. Run only by
    /// hand, with every XDG folder inside the copy that SIOUL_DRY_RUN_COPY
    /// names: `cargo test --release -p sioul-core --lib dry_run_on_a_copy -- --ignored --nocapture`.
    #[test]
    #[ignore = "a dry run on a copy of a real profile, by hand"]
    fn dry_run_on_a_copy() {
        let copy = PathBuf::from(std::env::var("SIOUL_DRY_RUN_COPY").expect("SIOUL_DRY_RUN_COPY names the copy"));
        for dir in [crate::config::config_dir(), crate::config::data_dir(), crate::config::state_dir()] {
            assert!(dir.starts_with(&copy), "refused: {} is not inside the copy", dir.display());
        }
        let config = crate::config::Config::load(&crate::config::config_dir().join("config.toml")).unwrap_or_default();
        let list = crate::tasks::lists().into_iter().find(|l| l.account == vdir::LOCAL && l.id == "github").expect("the copy has a GitHub list");
        let before = files(&list.dir);
        let mut items = Vec::new();
        let mut skipped = 0;
        for (name, text) in &before {
            let Some(task) = crate::tasks::task_of_text(text, &jiff::tz::TimeZone::UTC) else { continue };
            let word = lines::unfold(text).iter().find(|l| lines::raw_name(l) == CORE_WORD).map(|l| lines::value(l).trim().to_string()).unwrap_or_default();
            let state = match word.as_str() {
                "open" => "open",
                "completed" => "done",
                "not_planned" | "duplicate" => "dropped",
                _ => {
                    skipped += 1;
                    continue;
                }
            };
            let Some(link) = task.links.iter().map(|l| l.uri.clone()).find(|u| u.starts_with("https://github.com/")) else {
                skipped += 1;
                continue;
            };
            let parts: Vec<&str> = link.trim_start_matches("https://github.com/").split('/').collect();
            let (owner, repo, number) = (parts[0], parts[1], parts.get(3).copied().unwrap_or(""));
            let other = if link.contains("/pull/") { link.replace("/pull/", "/issues/") } else { link.replace("/issues/", "/pull/") };
            let _ = name;
            items.push(json!({ "id": format!("{owner}/{repo}#{number}"), "title": task.title, "address": link, "also": [other], "state": state, "context": format!("{owner}/{repo}"), "why": "assigned", "area": "work" }));
        }
        let handed = items.len();
        let reply = sets(json!([{ "id": "assigned", "name": "Assigned to you", "items": items }]));
        let places: BTreeMap<String, String> = [("assigned".to_string(), "local/github".to_string())].into();
        let now = jiff::Timestamp::now().as_second();
        let taken = take("github", &reply, &places, &config, &words(), &|_| None, now);
        let result = done(&taken, "assigned");
        let after = files(&list.dir);
        let changed: Vec<&String> = after.iter().filter(|(name, text)| before.get(*name) != Some(*text)).map(|(name, _)| name).collect();
        let new: Vec<&String> = after.keys().filter(|name| !before.contains_key(*name)).collect();
        println!("dry run: {} task files in the GitHub list, {handed} handed back as items ({skipped} passed over: gone or no link)", before.len());
        println!("dry run: bound {}, made {}, changed {}, unchanged {}, refused {}, names taken {}", result.bound, result.made, result.updated, result.unchanged, result.refused, result.clash);
        println!("dry run: files changed {}, files new {}", changed.len(), new.len());
        if let Some(name) = changed.first() {
            let (old, now) = (lines::unfold(&before[*name]), lines::unfold(&after[*name]));
            let names = |from: &[String], without: &[String]| from.iter().filter(|l| !without.contains(l)).map(|l| lines::raw_name(l)).collect::<Vec<_>>();
            println!("dry run: one task (its title \u{2026}): lines added {:?}, lines taken {:?}", names(&now, &old), names(&old, &now));
        }
        // The same reply again: nothing more is written.
        let again = done(&take("github", &reply, &places, &config, &words(), &|_| None, now + 60), "assigned");
        println!("dry run: a second refresh: bound {}, changed {}, unchanged {}", again.bound, again.updated, again.unchanged);
        assert_eq!(result.made, 0, "bind, never copy");
    }
}
